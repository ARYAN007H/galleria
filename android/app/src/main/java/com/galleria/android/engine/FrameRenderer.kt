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

enum class FrameTemplate(
    val label: String,
    val subtitle: String,
    val defaultPaperId: String,
    val defaultBorderWidth: Float,
    val defaultBottomChin: Float,
    val defaultAccentColor: Int,
) {
    LEICA_MINIMAL(
        label = "Leica M",
        subtitle = "Optical border & badge",
        defaultPaperId = "white",
        defaultBorderWidth = 36f,
        defaultBottomChin = 52f,
        defaultAccentColor = 0xFFC4382A.toInt(),
    ),
    FUJI_RECIPE(
        label = "Fujifilm",
        subtitle = "Recipe tag & strip",
        defaultPaperId = "obsidian",
        defaultBorderWidth = 30f,
        defaultBottomChin = 58f,
        defaultAccentColor = 0xFFC9A25B.toInt(),
    ),
    HASSELBLAD_6X6(
        label = "Hasselblad",
        subtitle = "6×6 square mat",
        defaultPaperId = "cotton",
        defaultBorderWidth = 44f,
        defaultBottomChin = 60f,
        defaultAccentColor = 0xFFC87E36.toInt(),
    ),
    POLAROID_SX70(
        label = "Polaroid",
        subtitle = "Instant chin print",
        defaultPaperId = "cotton",
        defaultBorderWidth = 34f,
        defaultBottomChin = 92f,
        defaultAccentColor = 0xFF8C7A5B.toInt(),
    ),
    MUSEUM_MAT(
        label = "Museum Mat",
        subtitle = "Archival double mat",
        defaultPaperId = "cream",
        defaultBorderWidth = 68f,
        defaultBottomChin = 44f,
        defaultAccentColor = 0xFF8D8475.toInt(),
    ),
    FILM_STRIP_35MM(
        label = "35mm Strip",
        subtitle = "Sprockets & code",
        defaultPaperId = "obsidian",
        defaultBorderWidth = 48f,
        defaultBottomChin = 24f,
        defaultAccentColor = 0xFFD97B34.toInt(),
    ),
    GALLERY_FLOATING(
        label = "Floating",
        subtitle = "Shadow-box print",
        defaultPaperId = "cream",
        defaultBorderWidth = 56f,
        defaultBottomChin = 36f,
        defaultAccentColor = 0xFFB5894F.toInt(),
    ),
    BORDERLESS(
        label = "Borderless",
        subtitle = "Full-bleed signature",
        defaultPaperId = "obsidian",
        defaultBorderWidth = 0f,
        defaultBottomChin = 0f,
        defaultAccentColor = 0xFFC9A25B.toInt(),
    ),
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
            PaperSwatch("white", "Warm Ivory", 0xFFFBF9F5.toInt(), 0xFF17171A.toInt(), 0xFF6B7280.toInt()),
            PaperSwatch("cotton", "Museum Cotton", 0xFFF4F1EA.toInt(), 0xFF1F1B16.toInt(), 0xFF70685D.toInt()),
            PaperSwatch("cream", "Linen Sand", 0xFFEAE3D5.toInt(), 0xFF231E18.toInt(), 0xFF756B5E.toInt()),
            PaperSwatch("obsidian", "Obsidian", 0xFF141519.toInt(), 0xFFF3EFE6.toInt(), 0xFF9BA3B4.toInt()),
            PaperSwatch("slate", "Darkroom Black", 0xFF0B0C10.toInt(), 0xFFE8C88C.toInt(), 0xFFA5936E.toInt()),
        )

        fun byId(id: String): PaperSwatch = ALL.firstOrNull { it.id == id } ?: ALL.first()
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
    val showDate: Boolean = true,
    val showBrandBadge: Boolean = true,
    val customCaption: String = "",
    val customCameraLabel: String = "",
    val customSpecsLabel: String = "",
    val borderWidth: Float = 36f,         // 0..100 (desktop parity: 0..14% uniform border)
    val bottomChinExtra: Float = 52f,     // 0..100 (desktop parity: 0..16% extra chin)
    val photoCornerRadius: Float = 0f,    // 0..40 (px @ 1200w)
    val innerBorderWidth: Float = 0f,     // 0..10 (keyline width)
    val shadowStrength: Float = 28f,      // 0..100 (print drop shadow opacity & blur)
    val paperGrain: Float = 14f,          // 0..100 (cotton paper fiber grain)
    val exifFontScale: Float = 1.0f,      // 0.7..1.5
    val watermarks: List<WatermarkLayer> = emptyList(),
) {
    /** Applies the desktop-parity default paper stock, border width, and chin height for [nextTemplate]. */
    fun withTemplateDefaults(nextTemplate: FrameTemplate): FrameConfig = copy(
        template = nextTemplate,
        paper = PaperSwatch.byId(nextTemplate.defaultPaperId),
        borderWidth = nextTemplate.defaultBorderWidth,
        bottomChinExtra = nextTemplate.defaultBottomChin,
        shadowStrength = when (nextTemplate) {
            FrameTemplate.BORDERLESS -> 0f
            FrameTemplate.GALLERY_FLOATING -> max(shadowStrength, 48f)
            else -> if (shadowStrength <= 1f) 28f else shadowStrength
        },
    )

    /** Resets only border/mat styling sliders back to the active template's balanced defaults. */
    fun resetBorderStyling(): FrameConfig = copy(
        borderWidth = template.defaultBorderWidth,
        bottomChinExtra = template.defaultBottomChin,
        photoCornerRadius = 0f,
        innerBorderWidth = 0f,
        shadowStrength = if (template == FrameTemplate.GALLERY_FLOATING) 52f else if (template == FrameTemplate.BORDERLESS) 0f else 28f,
        paperGrain = if (template == FrameTemplate.BORDERLESS) 0f else 14f,
    )
}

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
 * Pure desktop-parity layout & magnetic snap math for Frame Atelier (unit-tested on JVM).
 * Matches `src/lib/framing/frameEngine.ts#computeFrameLayout` so borders stay pixel-uniform
 * across every aspect ratio (including tall 9:20 wallpapers and ultrawide panoramas).
 */
object FrameLayoutMath {
    fun computeGeometry(
        photoWidth: Int,
        photoHeight: Int,
        config: FrameConfig,
        outputLongEdge: Int = 2048,
    ): FrameCanvasGeometry {
        val safeW = photoWidth.coerceAtLeast(1).toFloat()
        val safeH = photoHeight.coerceAtLeast(1).toFloat()
        val srcRatio = (safeW / safeH).coerceIn(0.25f, 4.0f)
        val edge = outputLongEdge.coerceIn(320, 4096).toFloat()

        if (config.template == FrameTemplate.BORDERLESS && config.aspect == FrameAspect.AUTO) {
            val scale = edge / max(safeW, safeH)
            val cw = (safeW * scale).roundToInt().coerceAtLeast(1)
            val ch = (safeH * scale).roundToInt().coerceAtLeast(1)
            return FrameCanvasGeometry(
                canvasWidth = cw,
                canvasHeight = ch,
                photoLeft = 0f,
                photoTop = 0f,
                photoRight = cw.toFloat(),
                photoBottom = ch.toFloat(),
                footerTop = ch.toFloat(),
            )
        }

        val isBorderless = config.template == FrameTemplate.BORDERLESS
        val borderFrac = if (isBorderless) 0f else (config.borderWidth.coerceIn(0f, 100f) / 100f) * 0.14f
        val chinFrac = if (isBorderless) 0f else (config.bottomChinExtra.coerceIn(0f, 100f) / 100f) * 0.16f

        if (config.aspect == FrameAspect.AUTO) {
            // Wrap cleanly around the photo's natural aspect ratio with pixel-identical top/left/right borders!
            val innerW = if (srcRatio >= 1f) {
                edge * (1f - borderFrac * 2f)
            } else {
                edge * (1f - borderFrac * 2f - chinFrac) * srcRatio
            }.coerceAtLeast(32f)
            val innerH = (innerW / srcRatio).coerceAtLeast(32f)
            val refSpan = max(innerW, innerH)
            val pad = (refSpan * borderFrac).roundToInt().toFloat()
            val chin = (refSpan * chinFrac).roundToInt().toFloat()

            val pw = innerW.roundToInt().coerceAtLeast(1)
            val ph = innerH.roundToInt().coerceAtLeast(1)
            val cw = (pw + (pad * 2f).roundToInt()).coerceAtLeast(1)
            val ch = (ph + (pad * 2f).roundToInt() + chin.roundToInt()).coerceAtLeast(1)

            return FrameCanvasGeometry(
                canvasWidth = cw,
                canvasHeight = ch,
                photoLeft = pad,
                photoTop = pad,
                photoRight = pad + pw,
                photoBottom = pad + ph,
                footerTop = pad + ph,
            )
        }

        // Locked output aspect ratio (4:5, 1:1, 3:2, 16:9)
        val targetRatio = config.aspect.ratio ?: 1f
        val (cw, ch) = if (targetRatio >= 1f) {
            edge.roundToInt() to (edge / targetRatio).roundToInt().coerceAtLeast(1)
        } else {
            (edge * targetRatio).roundToInt().coerceAtLeast(1) to edge.roundToInt()
        }

        val pad = (min(cw, ch) * borderFrac).roundToInt().toFloat()
        val chin = (ch * chinFrac).roundToInt().toFloat()
        val availW = (cw - pad * 2f).coerceAtLeast(32f)
        val availH = (ch - pad * 2f - chin).coerceAtLeast(32f)

        val (drawW, drawH) = if (isBorderless) {
            cw.toFloat() to ch.toFloat()
        } else {
            var w = availW
            var h = availW / srcRatio
            if (h > availH) {
                h = availH
                w = availH * srcRatio
            }
            w to h
        }

        val left = if (isBorderless) 0f else ((cw - drawW) / 2f).roundToInt().toFloat()
        val top = if (isBorderless) 0f else (pad + (availH - drawH) / 2f).roundToInt().toFloat()
        val pw = drawW.roundToInt().toFloat()
        val ph = drawH.roundToInt().toFloat()

        return FrameCanvasGeometry(
            canvasWidth = cw,
            canvasHeight = ch,
            photoLeft = left,
            photoTop = top,
            photoRight = left + pw,
            photoBottom = top + ph,
            footerTop = top + ph,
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
        photoTitle: String = "",
        draft: Boolean = false,
    ): Bitmap {
        val geom = FrameLayoutMath.computeGeometry(photo.width, photo.height, config, outputLongEdge)
        val out = Bitmap.createBitmap(geom.canvasWidth, geom.canvasHeight, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)

        val bgColor = if (config.template == FrameTemplate.FILM_STRIP_35MM) {
            0xFF111113.toInt()
        } else {
            config.paper.bgColor
        }
        val inkColor = if (config.template == FrameTemplate.FILM_STRIP_35MM) {
            0xFFE3B05C.toInt()
        } else {
            config.paper.inkColor
        }
        val subtleInk = if (config.template == FrameTemplate.FILM_STRIP_35MM) {
            0xB8E3B05C.toInt()
        } else {
            config.paper.subtleInkColor
        }

        // 1. Archival Paper Background
        canvas.drawColor(bgColor)

        // Subtle cotton paper grain texture (batched drawPoints for < 1ms speed)
        if (!draft && config.paperGrain > 0.5f && config.template != FrameTemplate.BORDERLESS) {
            val count = ((geom.canvasWidth.toLong() * geom.canvasHeight.toLong()) / 620L)
                .toInt()
                .coerceIn(200, 4800)
            val grainAlpha = ((config.paperGrain.coerceIn(0f, 100f) / 100f) * 0.055f * 255f)
                .roundToInt()
                .coerceIn(2, 24)
            val grainPaint = Paint().apply {
                color = (inkColor and 0x00FFFFFF) or (grainAlpha shl 24)
                strokeWidth = max(1.2f, geom.canvasWidth / 900f)
            }
            val pts = FloatArray(count * 2)
            var seed = 918273L
            val wMod = geom.canvasWidth.coerceAtLeast(1)
            val hMod = geom.canvasHeight.coerceAtLeast(1)
            for (i in 0 until count) {
                seed = (seed * 1664525L + 1013904223L) and 0xFFFFFFFFL
                pts[i * 2] = (seed % wMod).toFloat()
                seed = (seed * 1664525L + 1013904223L) and 0xFFFFFFFFL
                pts[i * 2 + 1] = (seed % hMod).toFloat()
            }
            canvas.drawPoints(pts, grainPaint)
        }

        val photoRect = RectF(geom.photoLeft, geom.photoTop, geom.photoRight, geom.photoBottom)
        val cornerPx = if (config.template == FrameTemplate.BORDERLESS) {
            0f
        } else {
            config.photoCornerRadius.coerceIn(0f, 40f) * (geom.canvasWidth / 1200f)
        }

        // 2. Template-specific decorative chrome BEFORE photo
        if (config.template == FrameTemplate.FILM_STRIP_35MM && geom.photoLeft >= 12f) {
            val holeW = max(10f, geom.canvasWidth * 0.022f)
            val holeH = max(14f, holeW * 1.45f)
            val pitch = holeH * 1.9f
            val leftX = (geom.photoLeft - holeW) * 0.5f
            val rightX = geom.photoRight + (geom.canvasWidth - geom.photoRight - holeW) * 0.5f
            val holePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF050507.toInt() }
            val holeStroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = max(1f, geom.canvasWidth * 0.0012f)
                color = 0x33FFFFFF
            }
            var y = pitch * 0.4f
            while (y < geom.canvasHeight - holeH) {
                val rL = RectF(leftX, y, leftX + holeW, y + holeH)
                val rR = RectF(rightX, y, rightX + holeW, y + holeH)
                canvas.drawRoundRect(rL, 3f, 3f, holePaint)
                canvas.drawRoundRect(rR, 3f, 3f, holePaint)
                canvas.drawRoundRect(rL, 3f, 3f, holeStroke)
                canvas.drawRoundRect(rR, 3f, 3f, holeStroke)
                y += pitch
            }
            if (geom.photoTop > 14f) {
                val codePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = (inkColor and 0x00FFFFFF) or 0xB8000000.toInt()
                    textSize = max(9f, geom.canvasWidth * 0.012f)
                    typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
                }
                val codeY = max(codePaint.textSize * 1.15f, geom.photoTop * 0.62f)
                codePaint.textAlign = Paint.Align.LEFT
                canvas.drawText("GALLERIA 400 · 36A", geom.photoLeft, codeY, codePaint)
                codePaint.textAlign = Paint.Align.RIGHT
                canvas.drawText("▶ 24A", geom.photoRight, codeY, codePaint)
            }
        }

        if (config.template == FrameTemplate.MUSEUM_MAT && min(geom.photoLeft, geom.photoTop) > 12f) {
            val inset = min(geom.photoLeft, geom.photoTop) * 0.45f
            val rulePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = max(1f, geom.canvasWidth * 0.0012f)
                color = (inkColor and 0x00FFFFFF) or 0x24000000
            }
            canvas.drawRect(inset, inset, geom.canvasWidth - inset, geom.canvasHeight - inset, rulePaint)
        }

        // 3. Configurable print drop shadow behind photograph
        val effShadow = when {
            config.template == FrameTemplate.BORDERLESS -> 0f
            config.template == FrameTemplate.GALLERY_FLOATING -> max(config.shadowStrength, 42f)
            else -> config.shadowStrength
        }.coerceIn(0f, 100f)

        if (effShadow > 1f) {
            val s = effShadow / 100f
            if (draft) {
                // Fast multi-layer translucent shadow during 120fps scrubbing (zero software blur lag)
                val offsetY = geom.canvasWidth * 0.008f * s
                val spread = geom.canvasWidth * 0.012f * s
                val fastShadow = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = Color.argb((0x2C * s).roundToInt().coerceIn(6, 0x3A), 0, 0, 0)
                }
                val sr = RectF(
                    photoRect.left - spread * 0.35f,
                    photoRect.top + offsetY * 0.4f,
                    photoRect.right + spread * 0.35f,
                    photoRect.bottom + offsetY + spread * 0.45f,
                )
                if (cornerPx > 0.5f) {
                    canvas.drawRoundRect(sr, cornerPx, cornerPx, fastShadow)
                } else {
                    canvas.drawRect(sr, fastShadow)
                }
            } else {
                val shadowAlpha = (0x4C * s).roundToInt().coerceIn(8, 0x66)
                val shadowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = bgColor
                    setShadowLayer(
                        max(4f, geom.canvasWidth * 0.025f * s),
                        0f,
                        geom.canvasWidth * 0.010f * s,
                        Color.argb(shadowAlpha, 0, 0, 0),
                    )
                }
                if (cornerPx > 0.5f) {
                    canvas.drawRoundRect(photoRect, cornerPx, cornerPx, shadowPaint)
                } else {
                    canvas.drawRect(photoRect, shadowPaint)
                }
            }
        }

        // Archival double bevel cutout for Museum Mat
        if (config.template == FrameTemplate.MUSEUM_MAT) {
            val bevel = max(3f, geom.canvasWidth * 0.0055f)
            val matRect = RectF(
                photoRect.left - bevel,
                photoRect.top - bevel,
                photoRect.right + bevel,
                photoRect.bottom + bevel,
            )
            val bevelFill = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.FILL
                color = 0xFFFFFFFF.toInt()
            }
            val bevelStroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                style = Paint.Style.STROKE
                strokeWidth = max(1.2f, geom.canvasWidth * 0.0014f)
                color = (inkColor and 0x00FFFFFF) or 0x26000000
            }
            if (cornerPx > 0.5f) {
                canvas.drawRoundRect(matRect, cornerPx + bevel * 0.4f, cornerPx + bevel * 0.4f, bevelFill)
                canvas.drawRoundRect(matRect, cornerPx + bevel * 0.4f, cornerPx + bevel * 0.4f, bevelStroke)
            } else {
                canvas.drawRect(matRect, bevelFill)
                canvas.drawRect(matRect, bevelStroke)
            }
        }

        // 4. Draw photograph (with optional rounded corners clip)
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

        // 5. Inner keyline / fine archival border around photograph (desktop parity: 0..10)
        val keylineW = config.innerBorderWidth.coerceIn(0f, 10f)
        if (config.template != FrameTemplate.BORDERLESS || keylineW > 0.1f) {
            val strokePx = if (keylineW > 0.1f) {
                max(1.5f, keylineW * (geom.canvasWidth / 800f))
            } else {
                max(1f, geom.canvasWidth * 0.0009f)
            }
            val keyAlpha = if (keylineW > 0.1f) 0xB8 else if (config.template == FrameTemplate.FILM_STRIP_35MM) 0x40 else 0x1F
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

        // 6. Archival EXIF & Editorial Typography Footer
        val chinHeight = geom.canvasHeight - geom.photoBottom
        if (config.template != FrameTemplate.BORDERLESS && chinHeight > max(20f, geom.canvasHeight * 0.032f)) {
            drawFooterTypography(
                canvas = canvas,
                geom = geom,
                exif = exif,
                config = config,
                inkColor = inkColor,
                subtleInk = subtleInk,
                photoTitle = photoTitle,
            )
        }

        // 7. Multi-layer watermarks & handwritten signatures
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
        photoTitle: String,
    ) {
        val chinHeight = (geom.canvasHeight - geom.photoBottom).coerceAtLeast(1f)
        val footerCenterY = geom.photoBottom + chinHeight * 0.54f
        val fontScale = config.exifFontScale.coerceIn(0.7f, 1.5f)
        val baseUnit = min(
            min(geom.canvasWidth, geom.canvasHeight) * 0.024f,
            chinHeight * 0.30f,
        ) * fontScale

        val cleanTitle = photoTitle.substringBeforeLast('.').replace('_', ' ').trim()
        val defaultCamForTemplate = when (config.template) {
            FrameTemplate.LEICA_MINIMAL -> "LEICA M"
            FrameTemplate.FUJI_RECIPE -> "FUJIFILM"
            FrameTemplate.HASSELBLAD_6X6 -> "HASSELBLAD"
            else -> cleanTitle
        }

        val resolvedCamera = config.customCameraLabel.trim().ifBlank {
            exif.cameraDisplayOrBlank.ifBlank { defaultCamForTemplate }
        }
        val resolvedSpecs = config.customSpecsLabel.trim().ifBlank { exif.exposureSummary }
        val dateText = exif.dateTimeOriginal.take(10).replace(':', '-').trim()

        val primaryText = config.customCaption.trim().ifBlank {
            when (config.template) {
                FrameTemplate.POLAROID_SX70,
                FrameTemplate.MUSEUM_MAT,
                FrameTemplate.HASSELBLAD_6X6,
                FrameTemplate.GALLERY_FLOATING -> cleanTitle.ifBlank { if (config.showCamera) resolvedCamera else "" }
                else -> if (config.showCamera) resolvedCamera else ""
            }
        }

        val secondaryParts = buildList {
            if (config.showExposure && resolvedSpecs.isNotBlank()) add(resolvedSpecs)
            if (config.showDate && dateText.isNotBlank()) add(dateText)
        }
        val secondaryText = secondaryParts.joinToString("  ·  ")

        val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = inkColor
            textSize = baseUnit * if (config.template == FrameTemplate.POLAROID_SX70) 1.32f else 1.05f
            typeface = when (config.template) {
                FrameTemplate.POLAROID_SX70 -> Typeface.create(Typeface.SERIF, Typeface.ITALIC)
                FrameTemplate.MUSEUM_MAT,
                FrameTemplate.HASSELBLAD_6X6,
                FrameTemplate.GALLERY_FLOATING -> Typeface.create(Typeface.SERIF, Typeface.NORMAL)
                FrameTemplate.FILM_STRIP_35MM -> Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
                else -> Typeface.create(Typeface.SANS_SERIF, Typeface.BOLD)
            }
            letterSpacing = if (config.template == FrameTemplate.HASSELBLAD_6X6) 0.10f else 0.03f
        }
        val subPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = subtleInk
            textSize = baseUnit * 0.74f
            typeface = Typeface.create(Typeface.MONOSPACE, Typeface.NORMAL)
            letterSpacing = 0.04f
        }

        when (config.template) {
            FrameTemplate.LEICA_MINIMAL -> {
                val leftX = geom.photoLeft
                val rightX = geom.photoRight
                val subLeft = config.customCaption.trim().ifBlank {
                    exif.lensModel.ifBlank { if (primaryText != cleanTitle) cleanTitle else "" }
                }

                if (primaryText.isNotBlank()) {
                    titlePaint.textAlign = Paint.Align.LEFT
                    val yPrimary = if (subLeft.isNotBlank()) footerCenterY - baseUnit * 0.22f else footerCenterY + baseUnit * 0.28f
                    canvas.drawText(primaryText, leftX, yPrimary, titlePaint)
                }
                if (subLeft.isNotBlank()) {
                    subPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(subLeft, leftX, footerCenterY + baseUnit * 0.80f, subPaint)
                }

                if (config.showBrandBadge) {
                    val dotRadius = max(5f, baseUnit * 0.42f)
                    val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                        color = config.template.defaultAccentColor
                    }
                    canvas.drawCircle(geom.canvasWidth / 2f, footerCenterY, dotRadius, dotPaint)
                }

                if (secondaryText.isNotBlank()) {
                    subPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(secondaryText, rightX, footerCenterY + baseUnit * 0.25f, subPaint)
                }
            }

            FrameTemplate.FUJI_RECIPE -> {
                val leftX = geom.photoLeft
                val rightX = geom.photoRight
                val stockPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = config.template.defaultAccentColor
                    textSize = baseUnit * 0.72f
                    typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
                    letterSpacing = 0.08f
                    textAlign = Paint.Align.LEFT
                }
                if (config.showBrandBadge) {
                    canvas.drawText("CLASSIC CHROME", leftX, footerCenterY - baseUnit * 0.28f, stockPaint)
                }
                if (primaryText.isNotBlank()) {
                    titlePaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(primaryText.uppercase(), leftX, footerCenterY + baseUnit * 0.78f, titlePaint)
                }
                val rightTop = if (config.showExposure && resolvedSpecs.isNotBlank()) resolvedSpecs else cleanTitle
                if (rightTop.isNotBlank()) {
                    subPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(rightTop, rightX, footerCenterY - baseUnit * 0.16f, subPaint)
                }
                val rightBot = config.customCaption.trim().ifBlank { if (config.showDate) dateText else "" }
                if (rightBot.isNotBlank() && rightBot != rightTop) {
                    subPaint.textAlign = Paint.Align.RIGHT
                    canvas.drawText(rightBot, rightX, footerCenterY + baseUnit * 0.80f, subPaint)
                }
            }

            FrameTemplate.FILM_STRIP_35MM -> {
                val stripLine = listOfNotNull(
                    if (config.showCamera && resolvedCamera.isNotBlank()) resolvedCamera else null,
                    if (config.showExposure && resolvedSpecs.isNotBlank()) resolvedSpecs else null,
                    cleanTitle.ifBlank { null },
                ).distinct().joinToString("  ·  ")
                if (stripLine.isNotBlank()) {
                    subPaint.color = inkColor
                    subPaint.textAlign = Paint.Align.LEFT
                    canvas.drawText(stripLine, geom.photoLeft, footerCenterY + baseUnit * 0.28f, subPaint)
                }
            }

            else -> {
                titlePaint.textAlign = Paint.Align.CENTER
                subPaint.textAlign = Paint.Align.CENTER
                val cx = geom.canvasWidth / 2f
                val subLine = buildList {
                    if (config.showCamera && resolvedCamera.isNotBlank() && resolvedCamera != primaryText) {
                        add(resolvedCamera)
                    }
                    if (secondaryText.isNotBlank()) add(secondaryText)
                }.joinToString("  /  ")

                val headline = primaryText.ifBlank {
                    if (config.template == FrameTemplate.POLAROID_SX70) "Untitled Study" else ""
                }
                if (headline.isNotBlank()) {
                    val y = if (subLine.isNotBlank()) footerCenterY - baseUnit * 0.22f else footerCenterY + baseUnit * 0.30f
                    canvas.drawText(headline, cx, y, titlePaint)
                }
                if (subLine.isNotBlank()) {
                    canvas.drawText(subLine, cx, footerCenterY + baseUnit * 0.86f, subPaint)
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
