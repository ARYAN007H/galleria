package com.galleria.android.data.mediastore

import android.content.ContentResolver
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.ContentObserver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import androidx.core.content.FileProvider
import androidx.exifinterface.media.ExifInterface
import com.galleria.android.data.model.ExifInfo
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.security.SecuritySanitizer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.io.File
import kotlin.math.max
import kotlin.math.roundToInt

class MediaStoreRepository(private val context: Context) {

    fun observeDevicePhotos(): Flow<List<PhotoItem>> = callbackFlow {
        val resolver = context.contentResolver
        val sendSnapshot: () -> Unit = {
            launch(Dispatchers.IO) {
                trySend(queryDevicePhotos(resolver))
            }
        }
        sendSnapshot()

        val observer = object : ContentObserver(Handler(Looper.getMainLooper())) {
            override fun onChange(selfChange: Boolean) {
                sendSnapshot()
            }
        }
        resolver.registerContentObserver(
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
            true,
            observer,
        )
        awaitClose {
            resolver.unregisterContentObserver(observer)
        }
    }.flowOn(Dispatchers.IO)

    suspend fun queryDevicePhotosOnce(): List<PhotoItem> = withContext(Dispatchers.IO) {
        queryDevicePhotos(context.contentResolver)
    }

    private fun queryDevicePhotos(resolver: ContentResolver): List<PhotoItem> {
        val collection = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL)
        } else {
            MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        }

        val projection = arrayOf(
            MediaStore.Images.Media._ID,
            MediaStore.Images.Media.DISPLAY_NAME,
            MediaStore.Images.Media.BUCKET_DISPLAY_NAME,
            MediaStore.Images.Media.DATE_TAKEN,
            MediaStore.Images.Media.DATE_MODIFIED,
            MediaStore.Images.Media.WIDTH,
            MediaStore.Images.Media.HEIGHT,
            MediaStore.Images.Media.SIZE,
            MediaStore.Images.Media.MIME_TYPE,
        )

        val sortOrder = "${MediaStore.Images.Media.DATE_TAKEN} DESC, ${MediaStore.Images.Media.DATE_MODIFIED} DESC"
        val items = ArrayList<PhotoItem>(256)

        runCatching {
            resolver.query(collection, projection, null, null, sortOrder)?.use { cursor ->
                val idCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media._ID)
                val nameCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.DISPLAY_NAME)
                val bucketCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.BUCKET_DISPLAY_NAME)
                val takenCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.DATE_TAKEN)
                val modCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.DATE_MODIFIED)
                val wCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.WIDTH)
                val hCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.HEIGHT)
                val sizeCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.SIZE)
                val mimeCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.MIME_TYPE)

                while (cursor.moveToNext()) {
                    val mime = cursor.getString(mimeCol) ?: "image/jpeg"
                    if (!SecuritySanitizer.isAllowedImageMime(mime)) continue
                    val id = cursor.getLong(idCol)
                    val uri = ContentUris.withAppendedId(collection, id)
                    val taken = cursor.getLong(takenCol).takeIf { it > 0L }
                        ?: (cursor.getLong(modCol).takeIf { it > 0L }?.times(1000L))
                        ?: System.currentTimeMillis()
                    items.add(
                        PhotoItem(
                            id = id,
                            uriString = uri.toString(),
                            displayName = cursor.getString(nameCol) ?: "IMG_$id",
                            bucketName = cursor.getString(bucketCol) ?: "Library",
                            dateTakenMillis = taken,
                            width = cursor.getInt(wCol),
                            height = cursor.getInt(hCol),
                            sizeBytes = cursor.getLong(sizeCol),
                            mimeType = mime,
                        ),
                    )
                }
            }
        }
        return items
    }

    suspend fun readExif(uriString: String): ExifInfo = withContext(Dispatchers.IO) {
        val uri = runCatching { Uri.parse(uriString) }.getOrNull()
        if (!SecuritySanitizer.isAllowedMediaUri(uri)) return@withContext ExifInfo()
        runCatching {
            context.contentResolver.openInputStream(uri!!)?.use { stream ->
                val exif = ExifInterface(stream)
                val make = exif.getAttribute(ExifInterface.TAG_MAKE).orEmpty().trim()
                val model = exif.getAttribute(ExifInterface.TAG_MODEL).orEmpty().trim()
                val lens = exif.getAttribute(ExifInterface.TAG_LENS_MODEL).orEmpty().trim()
                val focal = exif.getAttributeDouble(ExifInterface.TAG_FOCAL_LENGTH, -1.0)
                    .takeIf { it > 0.0 }
                    ?.let { "${it.roundToInt()}mm" }
                    .orEmpty()
                val aperture = exif.getAttributeDouble(ExifInterface.TAG_F_NUMBER, -1.0)
                    .takeIf { it > 0.0 }
                    ?.let { String.format(java.util.Locale.US, "f/%.1f", it) }
                    .orEmpty()
                val exp = exif.getAttributeDouble(ExifInterface.TAG_EXPOSURE_TIME, -1.0)
                    .takeIf { it > 0.0 }
                    ?.let { sec ->
                        if (sec >= 1.0) String.format(java.util.Locale.US, "%.1fs", sec)
                        else "1/${(1.0 / sec).roundToInt()}s"
                    }
                    .orEmpty()
                val iso = exif.getAttribute(ExifInterface.TAG_PHOTOGRAPHIC_SENSITIVITY)
                    ?: exif.getAttribute(ExifInterface.TAG_ISO_SPEED_RATINGS)
                    ?: ""
                val date = exif.getAttribute(ExifInterface.TAG_DATETIME_ORIGINAL).orEmpty()
                val w = exif.getAttributeInt(ExifInterface.TAG_IMAGE_WIDTH, 0)
                val h = exif.getAttributeInt(ExifInterface.TAG_IMAGE_LENGTH, 0)
                ExifInfo(
                    cameraMake = make,
                    cameraModel = model,
                    lensModel = lens,
                    focalLengthMm = focal,
                    apertureF = aperture,
                    shutterSpeed = exp,
                    iso = iso.trim(),
                    dateTimeOriginal = date,
                    width = w,
                    height = h,
                )
            } ?: ExifInfo()
        }.getOrDefault(ExifInfo())
    }

    suspend fun readBoundedBytes(uriString: String): ByteArray? = withContext(Dispatchers.IO) {
        val uri = runCatching { Uri.parse(uriString) }.getOrNull()
        if (!SecuritySanitizer.isAllowedMediaUri(uri)) return@withContext null
        runCatching {
            context.contentResolver.openInputStream(uri!!)?.use { input ->
                val out = ByteArrayOutputStream()
                val buf = ByteArray(16 * 1024)
                var total = 0L
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    total += read
                    if (total > SecuritySanitizer.MAX_IMAGE_IMPORT_BYTES) {
                        return@withContext null
                    }
                    out.write(buf, 0, read)
                }
                out.toByteArray()
            }
        }.getOrNull()
    }

    suspend fun decodeSampledBitmap(uriString: String, maxLongEdge: Int): Bitmap? =
        withContext(Dispatchers.IO) {
            val uri = runCatching { Uri.parse(uriString) }.getOrNull()
            if (!SecuritySanitizer.isAllowedMediaUri(uri)) return@withContext null
            val targetEdge = maxLongEdge.coerceIn(128, 4096)
            runCatching {
                val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                context.contentResolver.openInputStream(uri!!)?.use {
                    BitmapFactory.decodeStream(it, null, bounds)
                }
                val longest = max(bounds.outWidth, bounds.outHeight).coerceAtLeast(1)
                var sample = 1
                while (longest / (sample * 2) >= targetEdge) {
                    sample *= 2
                }
                val opts = BitmapFactory.Options().apply {
                    inSampleSize = sample
                    inPreferredConfig = Bitmap.Config.ARGB_8888
                }
                val decoded = context.contentResolver.openInputStream(uri)?.use {
                    BitmapFactory.decodeStream(it, null, opts)
                } ?: return@runCatching null

                val scale = targetEdge.toFloat() / max(decoded.width, decoded.height).toFloat()
                if (scale < 0.98f) {
                    val scaled = Bitmap.createScaledBitmap(
                        decoded,
                        (decoded.width * scale).roundToInt().coerceAtLeast(1),
                        (decoded.height * scale).roundToInt().coerceAtLeast(1),
                        true,
                    )
                    if (scaled !== decoded) decoded.recycle()
                    scaled
                } else {
                    decoded
                }
            }.getOrNull()
        }

    /** Saves rendered image bytes atomically into `Pictures/Galleria` via Scoped Storage MediaStore. */
    suspend fun saveImageToGallery(
        bytes: ByteArray,
        displayName: String,
        mimeType: String = "image/jpeg",
    ): Uri? = withContext(Dispatchers.IO) {
        val safeName = SecuritySanitizer.sanitizeFileName(displayName, "galleria_edit.jpg")
        val nowMs = System.currentTimeMillis()
        val nowSec = nowMs / 1000L
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, safeName)
            put(MediaStore.Images.Media.MIME_TYPE, mimeType)
            put(MediaStore.Images.Media.DATE_TAKEN, nowMs)
            put(MediaStore.Images.Media.DATE_ADDED, nowSec)
            put(MediaStore.Images.Media.DATE_MODIFIED, nowSec)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/Galleria")
                put(MediaStore.Images.Media.IS_PENDING, 1)
            }
        }
        val resolver = context.contentResolver
        val inserted = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
            ?: return@withContext null
        try {
            resolver.openOutputStream(inserted)?.use { out ->
                out.write(bytes)
                out.flush()
            } ?: throw IllegalStateException("Unable to open MediaStore output stream")
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                values.clear()
                values.put(MediaStore.Images.Media.IS_PENDING, 0)
                values.put(MediaStore.Images.Media.DATE_TAKEN, nowMs)
                values.put(MediaStore.Images.Media.DATE_MODIFIED, System.currentTimeMillis() / 1000L)
                resolver.update(inserted, values, null, null)
            }
            inserted
        } catch (_: Exception) {
            resolver.delete(inserted, null, null)
            null
        }
    }

    /** Writes to confined `cache/exports/` directory, prunes stale temp shares, and returns a scoped Share Intent. */
    suspend fun shareImageBytes(
        bytes: ByteArray,
        fileName: String,
        mimeType: String = "image/jpeg",
    ): Intent? = withContext(Dispatchers.IO) {
        runCatching {
            val exportDir = File(context.cacheDir, "exports")
            if (exportDir.exists()) {
                val cutoff = System.currentTimeMillis() - 30 * 60 * 1000L
                exportDir.listFiles()
                    ?.sortedByDescending { it.lastModified() }
                    ?.forEachIndexed { idx, file ->
                        if (idx >= 3 || file.lastModified() < cutoff) {
                            runCatching { file.delete() }
                        }
                    }
            }
            val outFile = SecuritySanitizer.confineToDirectory(exportDir, fileName)
            outFile.writeBytes(bytes)
            val contentUri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                outFile,
            )
            Intent(Intent.ACTION_SEND).apply {
                type = mimeType
                putExtra(Intent.EXTRA_STREAM, contentUri)
                clipData = android.content.ClipData.newRawUri("photograph", contentUri)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
        }.getOrNull()
    }
}
