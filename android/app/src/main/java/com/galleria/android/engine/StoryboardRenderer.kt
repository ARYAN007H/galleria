package com.galleria.android.engine

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import androidx.compose.runtime.Immutable
import java.io.ByteArrayOutputStream
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

enum class StoryboardTemplate(
    val label: String,
    val slotCount: Int,
    val canvasWidth: Int,
    val canvasHeight: Int,
    val carouselSlices: Int = 1,
) {
    DIPTYCH_H("Horizontal Diptych", 2, 2400, 1500),
    DIPTYCH_V("Vertical Diptych", 2, 1600, 2200),
    TRIPTYCH("Gallery Triptych", 3, 2700, 1400),
    ASYMMETRIC_HERO("Asymmetric Hero", 3, 2400, 1800),
    EDITORIAL_ZINE("Editorial Zine", 3, 2400, 1680),
    CAROUSEL_4_5("3-Slide 4:5 Carousel", 4, 3240, 1350, carouselSlices = 3),
    CONTACT_SHEET("Contact Sheet", 6, 2400, 1800),
}

@Immutable
data class StoryboardSlotRect(
    val index: Int,
    val x: Float,
    val y: Float,
    val width: Float,
    val height: Float,
)

@Immutable
data class SlotCropOffset(
    val panX: Float = 0f, // -1..1
    val panY: Float = 0f,
    val zoom: Float = 1f,
)

/** Pure storyboard geometry & 3-Slide 4:5 Instagram carousel slicer (unit-tested on JVM). */
object StoryboardLayoutMath {
    fun computeSlots(template: StoryboardTemplate, marginFrac: Float = 0.045f, gutterFrac: Float = 0.018f): List<StoryboardSlotRect> {
        val m = marginFrac.coerceIn(0f, 0.12f)
        val g = gutterFrac.coerceIn(0f, 0.05f)
        val innerW = 1f - 2f * m
        val footerReserve = if (template == StoryboardTemplate.EDITORIAL_ZINE || template == StoryboardTemplate.CONTACT_SHEET) 0.09f else 0f
        val innerH = 1f - 2f * m - footerReserve

        return when (template) {
            StoryboardTemplate.DIPTYCH_H -> {
                val w = (innerW - g) / 2f
                listOf(
                    StoryboardSlotRect(0, m, m, w, innerH),
                    StoryboardSlotRect(1, m + w + g, m, w, innerH),
                )
            }
            StoryboardTemplate.DIPTYCH_V -> {
                val h = (innerH - g) / 2f
                listOf(
                    StoryboardSlotRect(0, m, m, innerW, h),
                    StoryboardSlotRect(1, m, m + h + g, innerW, h),
                )
            }
            StoryboardTemplate.TRIPTYCH -> {
                val w = (innerW - 2f * g) / 3f
                (0..2).map { i -> StoryboardSlotRect(i, m + i * (w + g), m, w, innerH) }
            }
            StoryboardTemplate.ASYMMETRIC_HERO -> {
                val leftW = innerW * 0.58f
                val rightW = innerW - leftW - g
                val halfH = (innerH - g) / 2f
                listOf(
                    StoryboardSlotRect(0, m, m, leftW, innerH),
                    StoryboardSlotRect(1, m + leftW + g, m, rightW, halfH),
                    StoryboardSlotRect(2, m + leftW + g, m + halfH + g, rightW, halfH),
                )
            }
            StoryboardTemplate.EDITORIAL_ZINE -> {
                val leftW = innerW * 0.52f
                val rightW = innerW - leftW - g * 1.4f
                val topH = innerH * 0.54f
                val botH = innerH - topH - g
                listOf(
                    StoryboardSlotRect(0, m, m, leftW, innerH),
                    StoryboardSlotRect(1, m + leftW + g * 1.4f, m, rightW, topH),
                    StoryboardSlotRect(2, m + leftW + g * 1.4f, m + topH + g, rightW, botH),
                )
            }
            StoryboardTemplate.CAROUSEL_4_5 -> {
                // Seamless 3-slide panoramic editorial layout spanning 3240 x 1350 (3 x 1080x1350)
                val padY = 0.06f
                val h = 1f - padY * 2f
                listOf(
                    StoryboardSlotRect(0, 0.025f, padY, 0.36f, h),
                    StoryboardSlotRect(1, 0.405f, padY * 1.6f, 0.24f, h * 0.54f),
                    StoryboardSlotRect(2, 0.405f, padY * 1.6f + h * 0.58f, 0.24f, h * 0.42f),
                    StoryboardSlotRect(3, 0.665f, padY, 0.31f, h),
                )
            }
            StoryboardTemplate.CONTACT_SHEET -> {
                val cols = 3
                val rows = 2
                val w = (innerW - (cols - 1) * g) / cols
                val h = (innerH - (rows - 1) * g) / rows
                buildList {
                    var idx = 0
                    for (r in 0 until rows) {
                        for (c in 0 until cols) {
                            add(StoryboardSlotRect(idx++, m + c * (w + g), m + r * (h + g), w, h))
                        }
                    }
                }
            }
        }
    }

    /** Returns pixel crop bounds `(x, width)` for each 4:5 Instagram carousel slide. */
    fun computeCarouselSliceBounds(totalWidth: Int, sliceCount: Int): List<IntRange> {
        val count = sliceCount.coerceAtLeast(1)
        val sliceW = totalWidth / count
        return (0 until count).map { i ->
            val start = i * sliceW
            val end = if (i == count - 1) totalWidth else start + sliceW
            start until end
        }
    }
}

object StoryboardRenderer {
    fun renderSpread(
        template: StoryboardTemplate,
        slotBitmaps: List<Bitmap?>,
        slotOffsets: Map<Int, SlotCropOffset>,
        paper: PaperSwatch,
        colophonTitle: String,
        colophonSubtitle: String,
        scaleFactor: Float = 1f,
        marginFrac: Float = 0.045f,
        gutterFrac: Float = 0.018f,
        cornerRadius: Float = 0f,
    ): Bitmap {
        val w = (template.canvasWidth * scaleFactor).roundToInt().coerceAtLeast(320)
        val h = (template.canvasHeight * scaleFactor).roundToInt().coerceAtLeast(240)
        val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)
        canvas.drawColor(paper.bgColor)

        val slots = StoryboardLayoutMath.computeSlots(template, marginFrac = marginFrac, gutterFrac = gutterFrac)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
        val placeholderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = (paper.inkColor and 0x00FFFFFF) or 0x16000000
        }
        val radiusFrac = (cornerRadius.coerceIn(0f, 40f) / 100f) * 0.22f

        slots.forEach { slot ->
            val rect = RectF(
                slot.x * w,
                slot.y * h,
                (slot.x + slot.width) * w,
                (slot.y + slot.height) * h,
            )
            val cornerPx = radiusFrac * min(rect.width(), rect.height())
            val bmp = slotBitmaps.getOrNull(slot.index)
            if (bmp == null) {
                if (cornerPx > 0.5f) {
                    canvas.drawRoundRect(rect, cornerPx, cornerPx, placeholderPaint)
                } else {
                    canvas.drawRect(rect, placeholderPaint)
                }
            } else {
                val off = slotOffsets[slot.index] ?: SlotCropOffset()
                val baseScale = max(rect.width() / bmp.width.toFloat(), rect.height() / bmp.height.toFloat())
                val finalScale = baseScale * off.zoom.coerceIn(1f, 2.5f)
                val maxPanX = max(0f, (bmp.width * finalScale - rect.width()) / 2f)
                val maxPanY = max(0f, (bmp.height * finalScale - rect.height()) / 2f)
                val dx = rect.centerX() - (bmp.width * finalScale) / 2f + off.panX.coerceIn(-1f, 1f) * maxPanX
                val dy = rect.centerY() - (bmp.height * finalScale) / 2f + off.panY.coerceIn(-1f, 1f) * maxPanY

                val matrix = Matrix().apply {
                    postScale(finalScale, finalScale)
                    postTranslate(dx, dy)
                }
                canvas.save()
                if (cornerPx > 0.5f) {
                    val path = Path().apply { addRoundRect(rect, cornerPx, cornerPx, Path.Direction.CW) }
                    canvas.clipPath(path)
                } else {
                    canvas.clipRect(rect)
                }
                canvas.drawBitmap(bmp, matrix, paint)
                canvas.restore()
            }

            if (template == StoryboardTemplate.CONTACT_SHEET) {
                val numPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = paper.subtleInkColor
                    textSize = h * 0.017f
                    typeface = Typeface.MONOSPACE
                }
                canvas.drawText(String.format(java.util.Locale.US, "%02dA", slot.index + 1), rect.left, rect.bottom + h * 0.022f, numPaint)
            }
        }

        if (colophonTitle.isNotBlank() || colophonSubtitle.isNotBlank()) {
            val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = paper.inkColor
                textSize = h * 0.026f
                typeface = Typeface.create(Typeface.SERIF, Typeface.NORMAL)
            }
            val subPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = paper.subtleInkColor
                textSize = h * 0.016f
                typeface = Typeface.create(Typeface.SANS_SERIF, Typeface.NORMAL)
            }
            val y = h * 0.955f
            if (colophonTitle.isNotBlank()) {
                canvas.drawText(colophonTitle, w * 0.045f, y, titlePaint)
            }
            if (colophonSubtitle.isNotBlank()) {
                subPaint.textAlign = Paint.Align.RIGHT
                canvas.drawText(colophonSubtitle, w * 0.955f, y, subPaint)
            }
        }
        return out
    }

    fun sliceCarouselSlides(fullSpread: Bitmap, sliceCount: Int = 3): List<ByteArray> {
        val bounds = StoryboardLayoutMath.computeCarouselSliceBounds(fullSpread.width, sliceCount)
        return bounds.map { range ->
            val sliceW = (range.last - range.first + 1).coerceAtLeast(1)
            val slice = Bitmap.createBitmap(fullSpread, range.first, 0, sliceW, fullSpread.height)
            val out = ByteArrayOutputStream()
            slice.compress(Bitmap.CompressFormat.JPEG, 95, out)
            slice.recycle()
            out.toByteArray()
        }
    }
}
