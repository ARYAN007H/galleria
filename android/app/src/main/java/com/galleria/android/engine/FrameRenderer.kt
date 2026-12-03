package com.galleria.android.engine

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import androidx.compose.runtime.Immutable
import com.galleria.android.data.model.ExifInfo
import java.io.ByteArrayOutputStream
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

enum class FrameTemplate(val label: String, val subtitle: String) {
    LEICA_MINIMAL("Leica M", "Optical border & badge"),
    FUJI_RECIPE("Fujifilm", "Recipe tag & strip"),
    HASSELBLAD_6X6("Hasselblad", "6×6 square mat"),
    POLAROID_SX70("Polaroid", "Instant chin print"),
    MUSEUM_MAT("Museum Mat", "Archival double mat"),
    FILM_STRIP_35MM("35mm Strip", "Sprockets & code"),
    GALLERY_FLOATING("Floating", "Shadow-box print"),
    BORDERLESS("Borderless", "Full-bleed signature"),
}

enum class FrameAspect(val label: String, val ratio: Float?) {
    AUTO("Auto", null),
    PORTRAIT_4_5("4:5", 4f / 5f),
    SQUARE_1_1("1:1", 1f),
    CLASSIC_3_2("3:2", 3f / 2f),
    CINEMA_16_9("16:9", 16f / 9f),
}

@Immutable
data class PaperSwatch(
    val id: String,
    val label: String,
    val bgColor: Int,
    val inkColor: Int,
    val subtleInkColor: Int,
) {
    companion object {
        val ALL = listOf(
            PaperSwatch("white", "Archival White", 0xFFFFFFFF.toInt(), 0xFF14171F.toInt(), 0xFF6B7280.toInt()),
            PaperSwatch("cotton", "Warm Cotton", 0xFFF7F4EC.toInt(), 0xFF1F1B16.toInt(), 0xFF70685D.toInt()),
            PaperSwatch("cream", "Gallery Cream", 0xFFEFE9DC.toInt(), 0xFF231E18.toInt(), 0xFF756B5E.toInt()),
            PaperSwatch("obsidian", "Obsidian", 0xFF101216.toInt(), 0xFFF2F4F8.toInt(), 0xFF8C94A6.toInt()),
            PaperSwatch("slate", "Midnight", 0xFF161D29.toInt(), 0xFFF0F5FC.toInt(), 0xFF8BA0BD.toInt()),
        )
    }
}

@Immutable
data class SignatureStroke(
    val points: List<Pair<Float, Float>>, // normalized 0..1 inside signature pad box
)

@Immutable
data class WatermarkLayer(
    val id: String,
    val text: String = "",
    val isScript: Boolean = false,
    val fontStyle: String = "sans", // "sans" | "serif" | "script" | "mono"
    val inkMode: String = "auto",   // "auto" | "dark" | "light" | "accent"
    val signatureStrokes: List<SignatureStroke> = emptyList(),
    val x: Float = 0.5f,
    val y: Float = 0.88f,
    val scale: Float = 1.0f,
    val rotationDeg: Float = 0f,
    val opacity: Float = 0.85f,
    val useDarkInk: Boolean = true,
) {
    val isSignature: Boolean get() = signatureStrokes.isNotEmpty()
    val resolvedFontStyle: String get() = if (isScript && fontStyle == "sans") "script" else fontStyle
}

@Immutable
data class FrameConfig(
    val template: FrameTemplate = FrameTemplate.LEICA_MINIMAL,
    val aspect: FrameAspect = FrameAspect.AUTO,
    val paper: PaperSwatch = PaperSwatch.ALL.first(),
    val showCamera: Boolean = true,
    val showExposure: Boolean = true,
    val showDate: Boolean = false,
    val showBrandBadge: Boolean = true,
    val customCaption: String = "",
    val customCameraLabel: String = "",
    val customSpecsLabel: String = "",
    val paddingScale: Float = 1.0f,       // 0.0..2.0 (side & top border width)
    val bottomChinScale: Float = 1.0f,    // 0.2..2.0 (bottom EXIF chin height)
    val photoCornerRadius: Float = 0f,    // 0..48 (normalized corner rounding)
    val innerBorderWidth: Float = 0f,     // 0..12 (hairline/keyline border around photo)
    val shadowStrength: Float = 24f,      // 0..100 (print drop shadow opacity & blur)
    val exifFontScale: Float = 1.0f,      // 0.7..1.5
    val watermarks: List<WatermarkLayer> = emptyList(),
)

data class FrameCanvasGeometry(
    val canvasWidth: Int,
    val canvasHeight: Int,
    val photoLeft: Float,
    val photoTop: Float,
    val photoRight: Float,
    val photoBottom: Float,
    val footerTop: Float,
)

data class SnapResult(
    val x: Float,
    val y: Float,
    val snappedCenterX: Boolean,
    val snappedCenterY: Boolean,
)

/**
 * Pure layout & magnetic snap math for Frame Atelier (unit-tested on JVM without Android graphics).
 */
object FrameLayoutMath {
    fun computeGeometry(
        photoWidth: Int,
        photoHeight: Int,
        config: FrameConfig,
        outputLongEdge: Int = 2048,
    ): FrameCanvasGeometry {
        val pw = photoWidth.coerceAtLeast(1).toFloat()
        val ph = photoHeight.coerceAtLeast(1).toFloat()
        val photoRatio = (pw / ph).coerceIn(0.35f, 3.0f)
        val padFactor = config.paddingScale.coerceIn(0f, 2.0f)
        val chinFactor = config.bottomChinScale.coerceIn(0.2f, 2.0f)

        val (padSideFrac, padTopFrac, padBottomFrac) = when (config.template) {
            FrameTemplate.BORDERLESS -> Triple(0f, 0f, 0f)
            FrameTemplate.LEICA_MINIMAL -> Triple(0.055f, 0.055f, 0.145f)
            FrameTemplate.FUJI_RECIPE -> Triple(0.06f, 0.06f, 0.165f)
            FrameTemplate.HASSELBLAD_6X6 -> Triple(0.09f, 0.09f, 0.16f)
            FrameTemplate.POLAROID_SX70 -> Triple(0.065f, 0.065f, 0.24f)
            FrameTemplate.MUSEUM_MAT -> Triple(0.135f, 0.135f, 0.19f)
            FrameTemplate.FILM_STRIP_35MM -> Triple(0.05f, 0.115f, 0.145f)
            FrameTemplate.GALLERY_FLOATING -> Triple(0.11f, 0.11f, 0.155f)
        }

        val sSide = (padSideFrac * padFactor).coerceAtMost(0.30f)
        val sTop = (padTopFrac * padFactor).coerceAtMost(0.30f)
        val sBottom = (padBottomFrac * chinFactor).coerceAtMost(0.42f)

        val naturalRatio = when {
            config.aspect.ratio != null -> config.aspect.ratio
            config.template == FrameTemplate.HASSELBLAD_6X6 -> 1f
            config.template == FrameTemplate.POLAROID_SX70 -> 0.82f
            else -> {
                val estW = photoRatio + 2f * sSide
                val estH = 1f + sTop + sBottom
                (estW / estH).coerceIn(0.55f, 2.0f)
            }
        }

        val edge = outputLongEdge.coerceIn(320, 4096)
        val (cw, ch) = if (naturalRatio >= 1f) {
            edge to (edge / naturalRatio).roundToInt().coerceAtLeast(1)
        } else {
            (edge * naturalRatio).roundToInt().coerceAtLeast(1) to edge
        }

        val availLeft = cw * sSide
        val availTop = ch * sTop
        val availRight = cw * (1f - sSide)
        val availBottom = ch * (1f - sBottom)
        val availW = (availRight - availLeft).coerceAtLeast(1f)
        val availH = (availBottom - availTop).coerceAtLeast(1f)
        val availRatio = availW / availH

        val (drawW, drawH) = if (config.template == FrameTemplate.BORDERLESS) {
            cw.toFloat() to ch.toFloat()
        } else if (photoRatio > availRatio) {
            availW to (availW / photoRatio)
        } else {
            (availH * photoRatio) to availH
        }

        val left = availLeft + (availW - drawW) / 2f
        val top = availTop + (availH - drawH) / 2f

        return FrameCanvasGeometry(
            canvasWidth = cw,
            canvasHeight = ch,
            photoLeft = left,
            photoTop = top,
            photoRight = left + drawW,
            photoBottom = top + drawH,
            footerTop = max(top + drawH, availBottom),
        )
    }

    fun snapWatermarkPosition(
        x: Float,
        y: Float,
        threshold: Float = 0.028f,
    ): SnapResult {
        val clampedX = x.coerceIn(0.05f, 0.95f)
        val clampedY = y.coerceIn(0.05f, 0.95f)
        val snapX = abs(clampedX - 0.5f) < threshold
        val snapY = abs(clampedY - 0.5f) < threshold
        return SnapResult(
            x = if (snapX) 0.5f else clampedX,
            y = if (snapY) 0.5f else clampedY,
            snappedCenterX = snapX,
            snappedCenterY = snapY,
        )
    }
}

object FrameRenderer {
    fun renderFramedBitmap(
        photo: Bitmap,
        exif: ExifInfo,
        config: FrameConfig,
        outputLongEdge: Int = 1800,
    ): Bitmap {
        val geom = FrameLayoutMath.computeGeometry(photo.width, photo.height, config, outputLongEdge)
        val out = Bitmap.createBitmap(geom.canvasWidth, geom.canvasHeight, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)

        val bgColor = if (config.template == FrameTemplate.FILM_STRIP_35MM) {
            0xFF101114.toInt()
        } else {
            config.paper.bgColor
        }
        val inkColor = if (config.template == FrameTemplate.FILM_STRIP_35MM) {
            0xFFE8C88C.toInt()
        } else {
            config.paper.inkColor
        }
        val subtleInk = if (config.template == FrameTemplate.FILM_STRIP_35MM) {
            0xB3E8C88C.toInt()
        } else {
            config.paper.subtleInkColor
        }

        canvas.drawColor(bgColor)

        val photoRect = RectF(geom.photoLeft, geom.photoTop, geom.photoRight, geom.photoBottom)
        val cornerPx = if (config.template == FrameTemplate.BORDERLESS) {
            0f
        } else {
            (config.photoCornerRadius.coerceIn(0f, 48f) / 100f) * min(photoRect.width(), photoRect.height()) * 0.25f
        }

        // Configurable print drop shadow behind photograph
        val effShadow = when {
            config.template == FrameTemplate.BORDERLESS -> 0f
            config.template == FrameTemplate.GALLERY_FLOATING -> max(config.shadowStrength, 42f)
            else -> config.shadowStrength
        }.coerceIn(0f, 100f)

        if (effShadow > 1f) {
            val s = effShadow / 100f
            val shadowAlpha = (0x54 * s).roundToInt().coerceIn(8, 0x70)
            val shadowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = bgColor
                setShadowLayer(
                    max(4f, geom.canvasWidth * 0.028f * s),
                    0f,
                    geom.canvasHeight * 0.012f * s,
                    Color.argb(shadowAlpha, 0, 0, 0),
                )
            }
            if (cornerPx > 0.5f) {
                canvas.drawRoundRect(photoRect, cornerPx, cornerPx, shadowPaint)
            } else {
                canvas.drawRect(photoRect, shadowPaint)
            }
        }

        // Archival double bevel for Museum Mat
        if (config.template == FrameTemplate.MUSEUM_MAT) {
            val bevel = geom.canvasWidth * 0.008f
            val matRect = RectF(
                photoRect.left - bevel,
                photoRect.top - bevel,
                photoRect.right + bevel,
                photoRect.bottom + bevel,
            )
            val bevelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = max(2f, geom.canvasWidth * 0.002f)
                color = (inkColor and 0x00FFFFFF) or 0x26000000
            }
            if (cornerPx > 0.5f) {
                canvas.drawRoundRect(matRect, cornerPx + bevel * 0.5f, cornerPx + bevel * 0.5f, bevelPaint)
            } else {
                canvas.drawRect(matRect, bevelPaint)
            }
        }

        // Film strip sprockets for 35mm template
        if (config.template == FrameTemplate.FILM_STRIP_35MM) {
            val sprocketPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFECEEF3.toInt() }
            val holeW = geom.canvasWidth * 0.042f
            val holeH = geom.canvasHeight * 0.042f
            val gap = holeW * 1.85f
            val topY = (geom.photoTop - holeH) / 2f
            val botY = geom.photoBottom + (geom.canvasHeight - geom.photoBottom - holeH) * 0.35f
            var x = holeW * 0.7f
            while (x + holeW < geom.canvasWidth - holeW * 0.4f) {
                canvas.drawRoundRect(RectF(x, topY, x + holeW, topY + holeH), 6f, 6f, sprocketPaint)
                canvas.drawRoundRect(RectF(x, botY, x + holeW, botY + holeH), 6f, 6f, sprocketPaint)
                x += gap
            }
        }

        // Draw photograph (with optional rounded corners clip)
        val imgPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        canvas.save()
        if (cornerPx > 0.5f) {
            val clipPath = Path().apply {
                addRoundRect(photoRect, cornerPx, cornerPx, Path.Direction.CW)
            }
            canvas.clipPath(clipPath)
        } else if (config.template == FrameTemplate.BORDERLESS) {
            canvas.clipRect(photoRect)
        }

        if (config.template == FrameTemplate.BORDERLESS) {
            val scale = max(
                photoRect.width() / photo.width.toFloat(),
                photoRect.height() / photo.height.toFloat(),
            )
            val dx = photoRect.centerX() - (photo.width * scale) / 2f
            val dy = photoRect.centerY() - (photo.height * scale) / 2f
            val m = Matrix().apply {
                postScale(scale, scale)
                postTranslate(dx, dy)
            }
            canvas.drawBitmap(photo, m, imgPaint)
        } else {
            canvas.drawBitmap(photo, null, photoRect, imgPaint)
        }
        canvas.restore()

        // Inner keyline / fine border around photo
        if (config.template != FrameTemplate.BORDERLESS) {
            val keylineW = config.innerBorderWidth.coerceIn(0f, 12f)
            val strokePx = if (keylineW > 0.2f) {
                max(1.5f, (keylineW / 12f) * geom.canvasWidth * 0.008f)
            } else {
                max(1f, geom.canvasWidth * 0.0008f)
            }
            val keyAlpha = if (keylineW > 0.2f) 0x8C else 0x1E
            val keyPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = strokePx
                color = (inkColor and 0x00FFFFFF) or (keyAlpha shl 24)
            }
            if (cornerPx > 0.5f) {
                canvas.drawRoundRect(photoRect, cornerPx, cornerPx, keyPaint)
            } else {
                canvas.drawRect(photoRect, keyPaint)
            }
        }

        // Archival EXIF & Typography Footer
        if (config.template != FrameTemplate.BORDERLESS && (geom.canvasHeight - geom.photoBottom) > geom.canvasHeight * 0.04f) {
            drawFooterTypography(canvas, geom, exif, config, inkColor, subtleInk)
        }

        // Multi-layer watermarks & handwritten signatures
        config.watermarks.forEach { layer ->
            drawWatermarkLayer(canvas, geom, layer, inkColor)
        }

        return out
    }

    private fun drawFooterTypography(
        canvas: Canvas,
        geom: FrameCanvasGeometry,
        exif: ExifInfo,
        config: FrameConfig,
        inkColor: Int,
        subtleInk: Int,
    ) {
        val footerCenterY = geom.photoBottom + (geom.canvasHeight - geom.photoBottom) * 0.54f
        val fontScale = config.exifFontScale.coerceIn(0.7f, 1.5f)
        val baseUnit = min(geom.canvasWidth, geom.canvasHeight) * 0.022f * fontScale

        val cameraLine = config.customCameraLabel.trim().ifBlank { exif.cameraDisplayOrBlank }
        val primaryText = config.customCaption.trim().ifBlank {
            if (config.showCamera) cameraLine else ""
        }
        val exposureText = config.customSpecsLabel.trim().ifBlank { exif.exposureSummary }
        val secondaryParts = buildList {
            if (config.showExposure && exposureText.isNotBlank()) add(exposureText)
            if (config.showDate && exif.dateTimeOriginal.isNotBlank()) add(exif.dateTimeOriginal.take(10))
        }
        val secondaryText = secondaryParts.joinToString("   ·   ")

        if (primaryText.isBlank() && secondaryText.isBlank()) return

        val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = inkColor
            textSize = baseUnit * if (config.template == FrameTemplate.POLAROID_SX70) 1.25f else 1.05f
            typeface = when (config.template) {
                FrameTemplate.MUSEUM_MAT, FrameTemplate.HASSELBLAD_6X6 -> Typeface.create(Typeface.SERIF, Typeface.NORMAL)
                FrameTemplate.FILM_STRIP_35MM -> Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
                else -> Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            }
            letterSpacing = if (config.template == FrameTemplate.HASSELBLAD_6X6) 0.14f else 0.04f
        }
        val subPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = subtleInk
            textSize = baseUnit * 0.78f
            typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.NORMAL)
            letterSpacing = 0.06f
        }

        when (config.template) {
            FrameTemplate.LEICA_MINIMAL -> {
                val dotRadius = baseUnit * 0.40f
                val leftX = geom.photoLeft
                if (primaryText.isNotBlank()) {
                    val textStartX = if (config.showBrandBadge) {
                        val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFD93025.toInt() }
                        canvas.drawCircle(leftX + dotRadius, footerCenterY - dotRadius * 0.45f, dotRadius, dotPaint)
                        leftX + dotRadius * 3.1f
                    } else {
                        leftX
                    }
                    titlePaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(primaryText, textStartX, footerCenterY, titlePaint)
                }
                if (secondaryText.isNotBlank()) {
                    subPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(secondaryText, geom.photoRight, footerCenterY, subPaint)
                }
            }
            FrameTemplate.FUJI_RECIPE -> {
                titlePaint.textAlign = Paint.Align.LEFT
                subPaint.textAlign = Paint.Align.LEFT
                val x = geom.photoLeft
                if (primaryText.isNotBlank()) {
                    canvas.drawText(primaryText.uppercase(), x, footerCenterY - baseUnit * 0.25f, titlePaint)
                }
                if (secondaryText.isNotBlank()) {
                    canvas.drawText(secondaryText, x, footerCenterY + baseUnit * 0.85f, subPaint)
                }
            }
            else -> {
                titlePaint.textAlign = Paint.Align.CENTER
                subPaint.textAlign = Paint.Align.CENTER
                val cx = geom.canvasWidth / 2f
                if (primaryText.isNotBlank()) {
                    val y = if (secondaryText.isNotBlank()) footerCenterY - baseUnit * 0.25f else footerCenterY + baseUnit * 0.25f
                    canvas.drawText(primaryText, cx, y, titlePaint)
                }
                if (secondaryText.isNotBlank()) {
                    canvas.drawText(secondaryText, cx, footerCenterY + baseUnit * 0.9f, subPaint)
                }
            }
        }
    }

    private fun drawWatermarkLayer(
        canvas: Canvas,
        geom: FrameCanvasGeometry,
        layer: WatermarkLayer,
        paperInkColor: Int,
    ) {
        val cx = layer.x * geom.canvasWidth
        val cy = layer.y * geom.canvasHeight
        val alpha = (layer.opacity.coerceIn(0.05f, 1f) * 255f).roundToInt()
        val color = when (layer.inkMode) {
            "dark" -> Color.argb(alpha, 20, 23, 31)
            "light" -> Color.argb(alpha, 248, 250, 252)
            "accent" -> Color.argb(alpha, 217, 138, 62)
            else -> if (layer.useDarkInk) {
                (paperInkColor and 0x00FFFFFF) or (alpha shl 24)
            } else {
                Color.argb(alpha, 248, 250, 252)
            }
        }

        canvas.save()
        canvas.translate(cx, cy)
        canvas.rotate(layer.rotationDeg)
        val sc = layer.scale.coerceIn(0.3f, 3.0f)
        canvas.scale(sc, sc)

        if (layer.isSignature) {
            val boxW = geom.canvasWidth * 0.34f
            val boxH = boxW * 0.42f
            val strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                this.color = color
                style = Paint.Style.STROKE
                strokeWidth = max(3f, geom.canvasWidth * 0.0045f)
                strokeCap = Paint.Cap.ROUND
                strokeJoin = Paint.Join.ROUND
            }
            layer.signatureStrokes.forEach { stroke ->
                if (stroke.points.size >= 2) {
                    val path = Path()
                    stroke.points.forEachIndexed { idx, (nx, ny) ->
                        val px = (nx - 0.5f) * boxW
                        val py = (ny - 0.5f) * boxH
                        if (idx == 0) path.moveTo(px, py) else path.lineTo(px, py)
                    }
                    canvas.drawPath(path, strokePaint)
                }
            }
        } else if (layer.text.isNotBlank()) {
            val style = layer.resolvedFontStyle
            val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                this.color = color
                textSize = min(geom.canvasWidth, geom.canvasHeight) * 0.042f
                textAlign = Paint.Align.CENTER
                typeface = when (style) {
                    "script" -> Typeface.create(Typeface.SERIF, Typeface.ITALIC)
                    "serif" -> Typeface.create(Typeface.SERIF, Typeface.NORMAL)
                    "mono" -> Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
                    else -> Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
                }
                letterSpacing = when (style) {
                    "script" -> 0.03f
                    "mono" -> 0.16f
                    "serif" -> 0.08f
                    else -> 0.14f
                }
            }
            canvas.drawText(layer.text, 0f, textPaint.textSize * 0.35f, textPaint)
        }
        canvas.restore()
    }

    fun encodeJpeg(bitmap: Bitmap, quality: Int = 94): ByteArray {
        val out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, quality.coerceIn(60, 100), out)
        return out.toByteArray()
    }
}
