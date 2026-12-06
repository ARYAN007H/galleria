package com.galleria.android.ui.scanner

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.camera.core.ImageProxy
import com.galleria.android.security.SecuritySanitizer
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.common.GlobalHistogramBinarizer
import com.google.zxing.common.HybridBinarizer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * Offline, Play-Services-free QR code decoder powered by ZXing Core.
 * Supports live CameraX YUV_420_888 frames as well as saved Desktop PNG Recipe Cards
 * picked from the device gallery.
 */
object QrRecipeDecoder {
    private val hints: Map<DecodeHintType, Any> = mapOf(
        DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
        DecodeHintType.TRY_HARDER to true,
        DecodeHintType.ALSO_INVERTED to true,
        DecodeHintType.CHARACTER_SET to "UTF-8",
    )

    private fun newReader(): MultiFormatReader = MultiFormatReader().apply {
        setHints(hints)
    }

    /**
     * Decode a QR code from the Y (luma) plane of a CameraX [ImageProxy].
     * Handles arbitrary row strides cleanly across Qualcomm, Exynos, and MediaTek HALs.
     */
    fun decodeFromImageProxy(imageProxy: ImageProxy): String? {
        val width = imageProxy.width
        val height = imageProxy.height
        if (width <= 0 || height <= 0 || imageProxy.planes.isEmpty()) return null

        val yPlane = imageProxy.planes[0]
        val yBuffer = yPlane.buffer
        val rowStride = yPlane.rowStride
        val pixelStride = yPlane.pixelStride
        yBuffer.rewind()

        val lumaBytes = ByteArray(width * height)
        if (pixelStride == 1 && rowStride == width) {
            val readable = minOf(lumaBytes.size, yBuffer.remaining())
            yBuffer.get(lumaBytes, 0, readable)
        } else {
            val rowBuf = ByteArray(rowStride)
            val remainingStart = yBuffer.remaining()
            for (row in 0 until height) {
                val offset = row * rowStride
                if (offset >= remainingStart) break
                val toRead = minOf(rowStride, yBuffer.remaining())
                if (toRead <= 0) break
                yBuffer.get(rowBuf, 0, toRead)
                val dstRow = row * width
                if (pixelStride == 1) {
                    val copyLen = minOf(width, toRead)
                    System.arraycopy(rowBuf, 0, lumaBytes, dstRow, copyLen)
                } else {
                    for (col in 0 until width) {
                        val srcIdx = col * pixelStride
                        if (srcIdx < toRead) {
                            lumaBytes[dstRow + col] = rowBuf[srcIdx]
                        }
                    }
                }
            }
        }

        val source = PlanarYUVLuminanceSource(
            lumaBytes,
            width,
            height,
            0,
            0,
            width,
            height,
            false,
        )
        return decodeLuminanceSource(source)
    }

    /**
     * Decode a QR code from any [Bitmap] (e.g., a saved Desktop Recipe Card PNG or screenshot).
     * Tries the full image first, then falls back to the bottom-right quadrant where Galleria's
     * archival Recipe Card places the QR code.
     */
    fun decodeFromBitmap(bitmap: Bitmap): String? {
        val maxEdge = 1600
        val working = if (max(bitmap.width, bitmap.height) > maxEdge) {
            val scale = maxEdge.toFloat() / max(bitmap.width, bitmap.height).toFloat()
            Bitmap.createScaledBitmap(
                bitmap,
                (bitmap.width * scale).roundToInt().coerceAtLeast(1),
                (bitmap.height * scale).roundToInt().coerceAtLeast(1),
                true,
            )
        } else {
            bitmap
        }

        try {
            decodeBitmapRegion(working, 0, 0, working.width, working.height)?.let { return it }

            // Fallback crop for wide Galleria Recipe Cards (QR sits in the right half)
            if (working.width >= 320 && working.height >= 200) {
                val cropX = (working.width * 0.45f).roundToInt().coerceIn(0, working.width - 1)
                val cropY = (working.height * 0.30f).roundToInt().coerceIn(0, working.height - 1)
                val cropW = (working.width - cropX).coerceAtLeast(1)
                val cropH = (working.height - cropY).coerceAtLeast(1)
                decodeBitmapRegion(working, cropX, cropY, cropW, cropH)?.let { return it }
            }
            return null
        } finally {
            if (working !== bitmap && !working.isRecycled) {
                working.recycle()
            }
        }
    }

    /**
     * Safely decode a QR code from an Android Scoped Storage `content://` image URI.
     */
    suspend fun decodeFromUri(context: Context, uri: Uri): String? = withContext(Dispatchers.IO) {
        if (!SecuritySanitizer.isAllowedMediaUri(uri)) return@withContext null
        runCatching {
            // Bounds pass to prevent OOM on huge screenshots/photos
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            context.contentResolver.openInputStream(uri)?.use {
                BitmapFactory.decodeStream(it, null, bounds)
            }
            val rawMax = max(bounds.outWidth, bounds.outHeight)
            if (rawMax <= 0) return@withContext null

            var sample = 1
            while (rawMax / (sample * 2) >= 1600) {
                sample *= 2
            }
            val decodeOpts = BitmapFactory.Options().apply {
                inSampleSize = sample
                inPreferredConfig = Bitmap.Config.ARGB_8888
            }
            val bmp = context.contentResolver.openInputStream(uri)?.use {
                BitmapFactory.decodeStream(it, null, decodeOpts)
            } ?: return@withContext null
            try {
                decodeFromBitmap(bmp)
            } finally {
                if (!bmp.isRecycled) bmp.recycle()
            }
        }.getOrNull()
    }

    private fun decodeBitmapRegion(
        bitmap: Bitmap,
        x: Int,
        y: Int,
        width: Int,
        height: Int,
    ): String? {
        if (width <= 0 || height <= 0) return null
        val pixels = IntArray(width * height)
        bitmap.getPixels(pixels, 0, width, x, y, width, height)
        val source = RGBLuminanceSource(width, height, pixels)
        return decodeLuminanceSource(source)
    }

    private fun decodeLuminanceSource(source: LuminanceSource): String? {
        val reader = newReader()
        try {
            val result = reader.decodeWithState(BinaryBitmap(HybridBinarizer(source)))
            if (!result.text.isNullOrBlank()) return result.text
        } catch (_: Exception) {
            // Fall through to GlobalHistogramBinarizer
        } finally {
            reader.reset()
        }

        return try {
            val result = reader.decodeWithState(BinaryBitmap(GlobalHistogramBinarizer(source)))
            result.text?.takeIf { it.isNotBlank() }
        } catch (_: Exception) {
            null
        } finally {
            reader.reset()
        }
    }
}
