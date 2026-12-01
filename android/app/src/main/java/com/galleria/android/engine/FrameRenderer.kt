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
    LEICA_MINIMAL("Leica M", "Clean optical border & badge"),
    FUJI_RECIPE("Fujifilm", "Recipe tag & exposure strip"),
    HASSELBLAD_6X6("Hasselblad", "Medium format square mat"),
    POLAROID_SX70("Polaroid", "Classic instant chin"),
    MUSEUM_MAT("Museum Mat", "Deep archival double mat"),
    FILM_STRIP_35MM("35mm Strip", "Sprocket holes & frame code"),
    GALLERY_FLOATING("Floating", "Shadow-box wall print"),
    BORDERLESS("Borderless", "Full-bleed with watermark"),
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
    val signatureStrokes: List<SignatureStroke> = emptyList(),
    val x: Float = 0.5f,
    val y: Float = 0.88f,
    val scale: Float = 1.0f,
    val rotationDeg: Float = 0f,
    val opacity: Float = 0.85f,
    val useDarkInk: Boolean = true,
) {
    val isSignature: Boolean get() = signatureStrokes.isNotEmpty()
}

@Immutable
data class FrameConfig(
    val template: FrameTemplate = FrameTemplate.LEICA_MINIMAL,
    val aspect: FrameAspect = FrameAspect.AUTO,
    val paper: PaperSwatch = PaperSwatch.ALL.first(),
    val showCamera: Boolean = true,
    val showExposure: Boolean = true,
    val showDate: Boolean = false,
    val customCaption: String = "",
    val paddingScale: Float = 1.0f,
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
        val padFactor = config.paddingScale.coerceIn(0.5f, 1.8f)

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

        val sSide = (padSideFrac * padFactor).coerceAtMost(0.28f)
        val sTop = (padTopFrac * padFactor).coerceAtMost(0.28f)
        val sBottom = (padBottomFrac * padFactor).coerceAtMost(0.36f)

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

        // Subtle gallery shadow for Floating / Museum Mat
        if (config.template == FrameTemplate.GALLERY_FLOATING) {
            val shadowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = 0x24000000
                setShadowLayer(geom.canvasWidth * 0.025f, 0f, geom.canvasHeight * 0.012f, 0x38000000)
            }
            canvas.drawRect(photoRect, shadowPaint)
        } else if (config.template == FrameTemplate.MUSEUM_MAT) {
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
            canvas.drawRect(matRect, bevelPaint)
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

        // Draw photograph (center-cropped for borderless, exact aspect-fit otherwise)
        val imgPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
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
            canvas.save()
            canvas.clipRect(photoRect)
            canvas.drawBitmap(photo, m, imgPaint)
            canvas.restore()
        } else {
            canvas.drawBitmap(photo, null, photoRect, imgPaint)
        }

        // Archival EXIF & Typography Footer
        if (config.template != FrameTemplate.BORDERLESS) {
            drawFooterTypography(canvas, geom, exif, config, inkColor, subtleInk)
        }

        // Multi-layer watermarks & handwritten signatures
        config.watermarks.forEach { layer ->
            drawWatermarkLayer(canvas, geom, layer)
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
        val baseUnit = min(geom.canvasWidth, geom.canvasHeight) * 0.022f

        val primaryText = config.customCaption.takeIf { it.isNotBlank() }
            ?: if (config.showCamera) exif.cameraDisplay else ""
        val secondaryParts = buildList {
            if (config.showExposure && exif.exposureSummary.isNotBlank()) add(exif.exposureSummary)
            if (config.showDate && exif.dateTimeOriginal.isNotBlank()) add(exif.dateTimeOriginal.take(10))
        }
        val secondaryText = secondaryParts.joinToString("   ·   ")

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
                // Iconic red dot + left camera title, right exposure specs
                val dotRadius = baseUnit * 0.42f
                val leftX = geom.photoLeft
                if (primaryText.isNotBlank()) {
                    val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFD93025.toInt() }
                    canvas.drawCircle(leftX + dotRadius, footerCenterY - dotRadius * 0.45f, dotRadius, dotPaint)
                    titlePaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(primaryText, leftX + dotRadius * 3.1f, footerCenterY, titlePaint)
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
    ) {
        val cx = layer.x * geom.canvasWidth
        val cy = layer.y * geom.canvasHeight
        val alpha = (layer.opacity.coerceIn(0.05f, 1f) * 255f).roundToInt()
        val color = if (layer.useDarkInk) Color.argb(alpha, 20, 23, 31) else Color.argb(alpha, 248, 250, 252)

        canvas.save()
        canvas.translate(cx, cy)
        canvas.rotate(layer.rotationDeg)
        canvas.scale(layer.scale.coerceIn(0.3f, 3.0f), layer.scale.coerceIn(0.3f, 3.0f))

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
            val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                this.color = color
                textSize = min(geom.canvasWidth, geom.canvasHeight) * 0.042f
                textAlign = Paint.Align.CENTER
                typeface = if (layer.isScript) {
                    Typeface.create(Typeface.SERIF, Typeface.ITALIC)
                } else {
                    Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
                }
                letterSpacing = if (layer.isScript) 0.03f else 0.14f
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
