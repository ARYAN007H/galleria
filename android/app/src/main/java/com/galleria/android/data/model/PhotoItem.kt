package com.galleria.android.data.model

import androidx.compose.runtime.Immutable
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

enum class PhotoFlag(val raw: String) {
    NONE("none"),
    PICK("pick"),
    REJECT("reject");

    companion object {
        fun fromRaw(raw: String?): PhotoFlag =
            entries.firstOrNull { it.raw.equals(raw, ignoreCase = true) } ?: NONE
    }
}

@Immutable
data class PhotoItem(
    val id: Long,
    val uriString: String,
    val displayName: String,
    val bucketName: String,
    val dateTakenMillis: Long,
    val width: Int,
    val height: Int,
    val sizeBytes: Long,
    val mimeType: String,
) {
    val aspectRatio: Float
        get() = if (width > 0 && height > 0) (width.toFloat() / height.toFloat()).coerceIn(0.35f, 3.0f) else 1f

    val monthYearLabel: String
        get() = MONTH_YEAR_FORMAT.get()?.format(Date(dateTakenMillis)) ?: ""

    val shortDateLabel: String
        get() = SHORT_DATE_FORMAT.get()?.format(Date(dateTakenMillis)) ?: ""

    companion object {
        private val MONTH_YEAR_FORMAT = object : ThreadLocal<SimpleDateFormat>() {
            override fun initialValue(): SimpleDateFormat = SimpleDateFormat("MMMM yyyy", Locale.getDefault())
        }
        private val SHORT_DATE_FORMAT = object : ThreadLocal<SimpleDateFormat>() {
            override fun initialValue(): SimpleDateFormat = SimpleDateFormat("MMM d, yyyy", Locale.getDefault())
        }
    }
}

@Immutable
data class ExifInfo(
    val cameraMake: String = "",
    val cameraModel: String = "",
    val lensModel: String = "",
    val focalLengthMm: String = "",
    val apertureF: String = "",
    val shutterSpeed: String = "",
    val iso: String = "",
    val dateTimeOriginal: String = "",
    val width: Int = 0,
    val height: Int = 0,
) {
    val cameraDisplay: String
        get() = cameraDisplayOrBlank.ifBlank { "Digital Camera" }

    val cameraDisplayOrBlank: String
        get() = when {
            cameraModel.isNotBlank() && cameraMake.isNotBlank() &&
                cameraModel.startsWith(cameraMake, ignoreCase = true) -> cameraModel.trim()
            cameraMake.isNotBlank() && cameraModel.isNotBlank() -> "$cameraMake $cameraModel".trim()
            cameraModel.isNotBlank() -> cameraModel.trim()
            else -> ""
        }

    val exposureSummary: String
        get() = listOfNotNull(
            focalLengthMm.takeIf { it.isNotBlank() },
            apertureF.takeIf { it.isNotBlank() },
            shutterSpeed.takeIf { it.isNotBlank() },
            iso.takeIf { it.isNotBlank() }?.let { "ISO $it" },
        ).joinToString("  ·  ")

    val megapixelsLabel: String
        get() = if (width > 0 && height > 0) {
            val mp = (width.toLong() * height.toLong()) / 1_000_000.0
            String.format(Locale.US, "%.1f MP · %d × %d", mp, width, height)
        } else {
            ""
        }
}

@Immutable
data class PhotoMeta(
    val uri: String,
    val rating: Int = 0,
    val flag: PhotoFlag = PhotoFlag.NONE,
    val isFavorite: Boolean = false,
    val developSettingsJson: String? = null,
    val updatedAt: Long = 0L,
) {
    val hasEdits: Boolean get() = !developSettingsJson.isNullOrBlank()
}
