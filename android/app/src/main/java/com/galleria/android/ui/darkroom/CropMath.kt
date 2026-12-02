package com.galleria.android.ui.darkroom

import com.galleria.android.data.model.DevCropRect
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

/** Exact pixel bounds of the fitted photograph inside the Darkroom canvas stage. */
data class ImageBounds(
    val left: Float,
    val top: Float,
    val right: Float,
    val bottom: Float,
) {
    val width: Float get() = (right - left).coerceAtLeast(1f)
    val height: Float get() = (bottom - top).coerceAtLeast(1f)
    val aspect: Float get() = width / height
}

enum class CropHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Left,
    Right,
    Top,
    Bottom,
    Move,
    None,
}

object CropMath {

    /**
     * Computes the exact pixel rectangle occupied by a `ContentScale.Fit` image inside
     * a container of `(containerW, containerH)` with optional inner breathing `paddingPx`
     * so corner crop handles stay easy to grab at image edges.
     */
    fun computeImageFitRect(
        containerW: Float,
        containerH: Float,
        imageW: Int,
        imageH: Int,
        paddingPx: Float = 0f,
    ): ImageBounds {
        val availW = (containerW - paddingPx * 2f).coerceAtLeast(1f)
        val availH = (containerH - paddingPx * 2f).coerceAtLeast(1f)
        val imgAspect = if (imageW > 0 && imageH > 0) imageW.toFloat() / imageH.toFloat() else 1f
        val boxAspect = availW / availH

        val drawW: Float
        val drawH: Float
        if (imgAspect > boxAspect) {
            drawW = availW
            drawH = availW / imgAspect
        } else {
            drawH = availH
            drawW = availH * imgAspect
        }
        val left = (containerW - drawW) / 2f
        val top = (containerH - drawH) / 2f
        return ImageBounds(left = left, top = top, right = left + drawW, bottom = top + drawH)
    }

    /**
     * Priority hit-test for crop handles:
     * 1. Closest corner within `cornerRadiusPx`
     * 2. Closest edge within `edgeThicknessPx`
     * 3. Interior pan (`Move`)
     */
    fun hitTestCropHandle(
        touchX: Float,
        touchY: Float,
        rect: DevCropRect,
        bounds: ImageBounds,
        cornerRadiusPx: Float,
        edgeThicknessPx: Float,
    ): CropHandle {
        val l = bounds.left + rect.x0 * bounds.width
        val t = bounds.top + rect.y0 * bounds.height
        val r = bounds.left + rect.x1 * bounds.width
        val b = bounds.top + rect.y1 * bounds.height

        val corners = listOf(
            CropHandle.TopLeft to hypot(touchX - l, touchY - t),
            CropHandle.TopRight to hypot(touchX - r, touchY - t),
            CropHandle.BottomLeft to hypot(touchX - l, touchY - b),
            CropHandle.BottomRight to hypot(touchX - r, touchY - b),
        )
        val nearestCorner = corners.minBy { it.second }
        if (nearestCorner.second <= cornerRadiusPx) {
            return nearestCorner.first
        }

        val withinY = touchY in (t - edgeThicknessPx * 0.5f)..(b + edgeThicknessPx * 0.5f)
        val withinX = touchX in (l - edgeThicknessPx * 0.5f)..(r + edgeThicknessPx * 0.5f)

        val edges = buildList {
            if (withinY) {
                add(CropHandle.Left to abs(touchX - l))
                add(CropHandle.Right to abs(touchX - r))
            }
            if (withinX) {
                add(CropHandle.Top to abs(touchY - t))
                add(CropHandle.Bottom to abs(touchY - b))
            }
        }
        val nearestEdge = edges.minByOrNull { it.second }
        if (nearestEdge != null && nearestEdge.second <= edgeThicknessPx) {
            return nearestEdge.first
        }

        if (touchX in l..r && touchY in t..b) {
            return CropHandle.Move
        }
        return CropHandle.None
    }

    /**
     * Returns the numeric aspect ratio (width / height) for a preset key, or null for "free".
     */
    fun aspectRatioFor(aspectKey: String, imageAspect: Float, portrait: Boolean): Float? {
        val base = when (aspectKey) {
            "free" -> return null
            "original" -> imageAspect.coerceAtLeast(0.1f)
            "1:1" -> 1f
            "4:5" -> 4f / 5f
            "3:2" -> 3f / 2f
            "16:9" -> 16f / 9f
            else -> return null
        }
        if (aspectKey == "1:1" || aspectKey == "original") return base
        val landscape = max(base, 1f / base)
        return if (portrait) 1f / landscape else landscape
    }

    /**
     * Computes a centered normalized crop rectangle matching `aspectKey` inside an image of `imageAspect`.
     */
    fun computeAspectCropRect(
        aspectKey: String,
        imageAspect: Float,
        portrait: Boolean = false,
    ): DevCropRect {
        val targetRatio = aspectRatioFor(aspectKey, imageAspect, portrait)
            ?: return DevCropRect(0f, 0f, 1f, 1f)
        val safeImgAspect = imageAspect.coerceAtLeast(0.1f)
        return if (targetRatio > safeImgAspect) {
            val normH = (safeImgAspect / targetRatio).coerceIn(0.12f, 1f)
            val margin = (1f - normH) / 2f
            DevCropRect(0f, margin, 1f, 1f - margin)
        } else {
            val normW = (targetRatio / safeImgAspect).coerceIn(0.12f, 1f)
            val margin = (1f - normW) / 2f
            DevCropRect(margin, 0f, 1f - margin, 1f)
        }
    }

    /**
     * Applies a normalized drag delta `(dx, dy)` for a locked `handle`, preserving `lockedAspect`
     * (in visual pixel space, converted via `imageAspect`) when non-null and strictly clamping
     * within `[0, 1]` with minimum side `minSize`.
     */
    fun applyCropDrag(
        rect: DevCropRect,
        handle: CropHandle,
        dx: Float,
        dy: Float,
        lockedAspect: Float?,
        imageAspect: Float,
        minSize: Float = 0.14f,
    ): DevCropRect {
        if (handle == CropHandle.None) return rect
        val safeImgAspect = imageAspect.coerceAtLeast(0.1f)

        if (handle == CropHandle.Move) {
            val rw = (rect.x1 - rect.x0).coerceIn(minSize, 1f)
            val rh = (rect.y1 - rect.y0).coerceIn(minSize, 1f)
            val nx0 = (rect.x0 + dx).coerceIn(0f, 1f - rw)
            val ny0 = (rect.y0 + dy).coerceIn(0f, 1f - rh)
            return DevCropRect(nx0, ny0, nx0 + rw, ny0 + rh)
        }

        if (lockedAspect == null) {
            return when (handle) {
                CropHandle.Left -> rect.copy(x0 = (rect.x0 + dx).coerceIn(0f, rect.x1 - minSize))
                CropHandle.Right -> rect.copy(x1 = (rect.x1 + dx).coerceIn(rect.x0 + minSize, 1f))
                CropHandle.Top -> rect.copy(y0 = (rect.y0 + dy).coerceIn(0f, rect.y1 - minSize))
                CropHandle.Bottom -> rect.copy(y1 = (rect.y1 + dy).coerceIn(rect.y0 + minSize, 1f))
                CropHandle.TopLeft -> rect.copy(
                    x0 = (rect.x0 + dx).coerceIn(0f, rect.x1 - minSize),
                    y0 = (rect.y0 + dy).coerceIn(0f, rect.y1 - minSize),
                )
                CropHandle.TopRight -> rect.copy(
                    x1 = (rect.x1 + dx).coerceIn(rect.x0 + minSize, 1f),
                    y0 = (rect.y0 + dy).coerceIn(0f, rect.y1 - minSize),
                )
                CropHandle.BottomLeft -> rect.copy(
                    x0 = (rect.x0 + dx).coerceIn(0f, rect.x1 - minSize),
                    y1 = (rect.y1 + dy).coerceIn(rect.y0 + minSize, 1f),
                )
                CropHandle.BottomRight -> rect.copy(
                    x1 = (rect.x1 + dx).coerceIn(rect.x0 + minSize, 1f),
                    y1 = (rect.y1 + dy).coerceIn(rect.y0 + minSize, 1f),
                )
                else -> rect
            }
        }

        // Aspect-locked drag: normWidth / normHeight must equal normRatio = lockedAspect / imageAspect
        val normRatio = (lockedAspect / safeImgAspect).coerceIn(0.08f, 12f)
        val minW = max(minSize, minSize * normRatio).coerceAtMost(0.95f)
        val minH = (minW / normRatio).coerceAtMost(0.95f)

        fun buildFromAnchor(
            anchorX: Float,
            anchorY: Float,
            dirX: Float, // +1 if moving right edge, -1 if moving left edge, 0 if centered
            dirY: Float, // +1 if moving bottom edge, -1 if moving top edge, 0 if centered
            desiredW: Float,
        ): DevCropRect {
            val maxWByX = when {
                dirX > 0f -> 1f - anchorX
                dirX < 0f -> anchorX
                else -> min(anchorX, 1f - anchorX) * 2f
            }
            val maxHByY = when {
                dirY > 0f -> 1f - anchorY
                dirY < 0f -> anchorY
                else -> min(anchorY, 1f - anchorY) * 2f
            }
            val maxW = min(maxWByX, maxHByY * normRatio).coerceAtLeast(minW)
            val w = desiredW.coerceIn(minW, maxW)
            val h = (w / normRatio).coerceAtLeast(minH)

            val x0 = when {
                dirX > 0f -> anchorX
                dirX < 0f -> anchorX - w
                else -> (anchorX - w / 2f).coerceIn(0f, 1f - w)
            }
            val y0 = when {
                dirY > 0f -> anchorY
                dirY < 0f -> anchorY - h
                else -> (anchorY - h / 2f).coerceIn(0f, 1f - h)
            }
            return DevCropRect(
                x0 = x0.coerceIn(0f, 1f - minW),
                y0 = y0.coerceIn(0f, 1f - minH),
                x1 = (x0 + w).coerceIn(minW, 1f),
                y1 = (y0 + h).coerceIn(minH, 1f),
            )
        }

        val curW = (rect.x1 - rect.x0).coerceAtLeast(minW)
        val curH = (rect.y1 - rect.y0).coerceAtLeast(minH)
        val cx = (rect.x0 + rect.x1) / 2f
        val cy = (rect.y0 + rect.y1) / 2f

        return when (handle) {
            CropHandle.TopLeft -> {
                val candW = if (abs(dx) >= abs(dy) * normRatio) curW - dx else (curH - dy) * normRatio
                buildFromAnchor(rect.x1, rect.y1, -1f, -1f, candW)
            }
            CropHandle.TopRight -> {
                val candW = if (abs(dx) >= abs(dy) * normRatio) curW + dx else (curH - dy) * normRatio
                buildFromAnchor(rect.x0, rect.y1, +1f, -1f, candW)
            }
            CropHandle.BottomLeft -> {
                val candW = if (abs(dx) >= abs(dy) * normRatio) curW - dx else (curH + dy) * normRatio
                buildFromAnchor(rect.x1, rect.y0, -1f, +1f, candW)
            }
            CropHandle.BottomRight -> {
                val candW = if (abs(dx) >= abs(dy) * normRatio) curW + dx else (curH + dy) * normRatio
                buildFromAnchor(rect.x0, rect.y0, +1f, +1f, candW)
            }
            CropHandle.Left -> buildFromAnchor(rect.x1, cy, -1f, 0f, curW - dx)
            CropHandle.Right -> buildFromAnchor(rect.x0, cy, +1f, 0f, curW + dx)
            CropHandle.Top -> buildFromAnchor(cx, rect.y1, 0f, -1f, (curH - dy) * normRatio)
            CropHandle.Bottom -> buildFromAnchor(cx, rect.y0, 0f, +1f, (curH + dy) * normRatio)
            else -> rect
        }
    }

    /**
     * Computes the exact minimum uniform zoom factor needed so a rotated rectangle of
     * aspect `imageAspect` rotated by `angleDeg` completely covers its unrotated bounding box
     * with zero exposed corner triangles (used for silky 120fps GPU straighten preview).
     */
    fun inscribedRotationScale(angleDeg: Float, imageAspect: Float): Float {
        val rad = Math.toRadians(abs(angleDeg).toDouble())
        if (rad < 1e-4) return 1f
        val c = abs(cos(rad)).toFloat()
        val s = abs(sin(rad)).toFloat()
        val a = imageAspect.coerceIn(0.2f, 5f)
        val scaleW = c + s / a
        val scaleH = c + s * a
        return max(scaleW, scaleH).coerceIn(1f, 2.5f)
    }
}
