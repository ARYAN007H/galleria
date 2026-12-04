package com.galleria.android.ui.darkroom

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.galleria.android.data.model.DevCropRect
import com.galleria.android.data.model.DevMask
import com.galleria.android.data.model.DevPoint
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaTokens
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * Precision Apple Photos / Lightroom-grade Crop Overlay:
 * - Maps 1:1 onto the exact fitted photograph bounds (never bleeds into letterbox space).
 * - Uses stable `pointerInput(Unit)` + `rememberUpdatedState` with locked active handle so
 *   dragging corners, edges, or interior is butter-smooth and never drops mid-gesture.
 * - Preserves locked aspect ratio mathematically during corner/edge dragging.
 * - Shows thick L-shaped corner brackets, centered edge bars, rule-of-thirds grid during drag,
 *   and fine 9x9 alignment grid while rotating with the Straighten dial.
 */
@Composable
fun CropStudioOverlay(
    rect: DevCropRect,
    imageWidth: Int,
    imageHeight: Int,
    lockedAspect: Float?,
    isStraightening: Boolean,
    stagePaddingDp: Float = 16f,
    tokens: GalleriaTokens,
    onRectChange: (DevCropRect) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val view = LocalView.current
    val padPx = with(density) { stagePaddingDp.dp.toPx() }
    val cornerHitPx = with(density) { 36.dp.toPx() }
    val edgeHitPx = with(density) { 26.dp.toPx() }

    var containerSize by remember { mutableStateOf(IntSize.Zero) }
    var activeHandle by remember { mutableStateOf(CropHandle.None) }

    val latestRect by rememberUpdatedState(rect)
    val latestImgW by rememberUpdatedState(imageWidth)
    val latestImgH by rememberUpdatedState(imageHeight)
    val latestAspect by rememberUpdatedState(lockedAspect)
    val latestOnRectChange by rememberUpdatedState(onRectChange)
    val latestOnCommit by rememberUpdatedState(onCommit)

    val isInteracting = activeHandle != CropHandle.None || isStraightening
    val scrimAlpha by animateFloatAsState(
        targetValue = if (isInteracting) 0.42f else 0.62f,
        animationSpec = tween(150),
        label = "cropScrimAlpha",
    )
    val gridAlpha by animateFloatAsState(
        targetValue = if (isInteracting) 0.58f else 0.22f,
        animationSpec = tween(140),
        label = "cropGridAlpha",
    )

    val bounds = remember(containerSize, imageWidth, imageHeight, padPx) {
        CropMath.computeImageFitRect(
            containerW = containerSize.width.toFloat().coerceAtLeast(1f),
            containerH = containerSize.height.toFloat().coerceAtLeast(1f),
            imageW = imageWidth,
            imageH = imageHeight,
            paddingPx = padPx,
        )
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .onSizeChanged { containerSize = it }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = { downPos ->
                        val currentBounds = CropMath.computeImageFitRect(
                            containerW = size.width.toFloat().coerceAtLeast(1f),
                            containerH = size.height.toFloat().coerceAtLeast(1f),
                            imageW = latestImgW,
                            imageH = latestImgH,
                            paddingPx = padPx,
                        )
                        val hit = CropMath.hitTestCropHandle(
                            touchX = downPos.x,
                            touchY = downPos.y,
                            rect = latestRect,
                            bounds = currentBounds,
                            cornerRadiusPx = cornerHitPx,
                            edgeThicknessPx = edgeHitPx,
                        )
                        activeHandle = hit
                        if (hit != CropHandle.None) {
                            performDialHaptic(view, DialHapticEvent.TICK)
                        }
                    },
                    onDrag = { change, dragAmount ->
                        val handle = activeHandle
                        if (handle == CropHandle.None) return@detectDragGestures
                        change.consume()
                        val currentBounds = CropMath.computeImageFitRect(
                            containerW = size.width.toFloat().coerceAtLeast(1f),
                            containerH = size.height.toFloat().coerceAtLeast(1f),
                            imageW = latestImgW,
                            imageH = latestImgH,
                            paddingPx = padPx,
                        )
                        val dx = dragAmount.x / currentBounds.width
                        val dy = dragAmount.y / currentBounds.height
                        val next = CropMath.applyCropDrag(
                            rect = latestRect,
                            handle = handle,
                            dx = dx,
                            dy = dy,
                            lockedAspect = latestAspect,
                            imageAspect = currentBounds.aspect,
                        )
                        latestOnRectChange(next)
                    },
                    onDragEnd = {
                        if (activeHandle != CropHandle.None) {
                            activeHandle = CropHandle.None
                            latestOnCommit()
                        }
                    },
                    onDragCancel = {
                        if (activeHandle != CropHandle.None) {
                            activeHandle = CropHandle.None
                            latestOnCommit()
                        }
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val l = bounds.left + rect.x0 * bounds.width
            val t = bounds.top + rect.y0 * bounds.height
            val cw = ((rect.x1 - rect.x0) * bounds.width).coerceAtLeast(24f)
            val ch = ((rect.y1 - rect.y0) * bounds.height).coerceAtLeast(24f)
            val r = l + cw
            val b = t + ch

            // Dim outside crop area within image bounds (and softly over stage)
            val scrimColor = if (tokens.isDark) {
                Color.Black.copy(alpha = scrimAlpha)
            } else {
                Color(0xFF0E1117).copy(alpha = scrimAlpha * 0.82f)
            }
            drawRect(scrimColor, Offset.Zero, Size(size.width, t.coerceAtLeast(0f)))
            drawRect(scrimColor, Offset(0f, b), Size(size.width, (size.height - b).coerceAtLeast(0f)))
            drawRect(scrimColor, Offset(0f, t), Size(l.coerceAtLeast(0f), ch))
            drawRect(scrimColor, Offset(r, t), Size((size.width - r).coerceAtLeast(0f), ch))

            // Fine 9x9 horizon alignment grid while straightening, else 3x3 rule-of-thirds grid
            val divisions = if (isStraightening) 9 else 3
            val gridStroke = if (isStraightening) 0.65.dp.toPx() else 0.9.dp.toPx()
            for (i in 1 until divisions) {
                val frac = i.toFloat() / divisions
                val isThird = isStraightening && (i == 3 || i == 6)
                val alpha = if (isThird) gridAlpha * 0.95f else gridAlpha * (if (isStraightening) 0.55f else 1f)
                val gx = l + cw * frac
                val gy = t + ch * frac
                drawLine(Color.White.copy(alpha = alpha), Offset(gx, t), Offset(gx, b), gridStroke)
                drawLine(Color.White.copy(alpha = alpha), Offset(l, gy), Offset(r, gy), gridStroke)
            }

            // Crisp outer frame border
            drawRect(
                color = Color.White.copy(alpha = 0.92f),
                topLeft = Offset(l, t),
                size = Size(cw, ch),
                style = Stroke(width = 1.4.dp.toPx()),
            )

            // Thick gallery L-shaped corner brackets
            val arm = minOf(22.dp.toPx(), cw * 0.28f, ch * 0.28f)
            val bracketStroke = 3.2.dp.toPx()
            val activeAccent = tokens.accent

            fun drawCorner(cx: Float, cy: Float, dirX: Float, dirY: Float, isHot: Boolean) {
                val col = if (isHot) activeAccent else Color.White
                drawLine(col, Offset(cx, cy), Offset(cx + dirX * arm, cy), bracketStroke, cap = StrokeCap.Round)
                drawLine(col, Offset(cx, cy), Offset(cx, cy + dirY * arm), bracketStroke, cap = StrokeCap.Round)
            }

            drawCorner(l, t, +1f, +1f, activeHandle == CropHandle.TopLeft)
            drawCorner(r, t, -1f, +1f, activeHandle == CropHandle.TopRight)
            drawCorner(l, b, +1f, -1f, activeHandle == CropHandle.BottomLeft)
            drawCorner(r, b, -1f, -1f, activeHandle == CropHandle.BottomRight)

            // Sleek centered edge pill bars
            val edgeBarLen = minOf(24.dp.toPx(), minOf(cw, ch) * 0.26f)
            val edgeStroke = 2.8.dp.toPx()
            val midX = (l + r) / 2f
            val midY = (t + b) / 2f
            drawLine(
                color = if (activeHandle == CropHandle.Top) activeAccent else Color.White,
                start = Offset(midX - edgeBarLen / 2f, t),
                end = Offset(midX + edgeBarLen / 2f, t),
                strokeWidth = edgeStroke,
                cap = StrokeCap.Round,
            )
            drawLine(
                color = if (activeHandle == CropHandle.Bottom) activeAccent else Color.White,
                start = Offset(midX - edgeBarLen / 2f, b),
                end = Offset(midX + edgeBarLen / 2f, b),
                strokeWidth = edgeStroke,
                cap = StrokeCap.Round,
            )
            drawLine(
                color = if (activeHandle == CropHandle.Left) activeAccent else Color.White,
                start = Offset(l, midY - edgeBarLen / 2f),
                end = Offset(l, midY + edgeBarLen / 2f),
                strokeWidth = edgeStroke,
                cap = StrokeCap.Round,
            )
            drawLine(
                color = if (activeHandle == CropHandle.Right) activeAccent else Color.White,
                start = Offset(r, midY - edgeBarLen / 2f),
                end = Offset(r, midY + edgeBarLen / 2f),
                strokeWidth = edgeStroke,
                cap = StrokeCap.Round,
            )
        }

        // Subtle live crop percentage badge while actively resizing
        AnimatedVisibility(
            visible = activeHandle != CropHandle.None,
            enter = fadeIn(tween(100)),
            exit = fadeOut(tween(150)),
            modifier = Modifier
                .align(Alignment.TopCenter)
                .padding(top = 8.dp),
        ) {
            val pctW = ((rect.x1 - rect.x0) * 100f).roundToInt()
            val pctH = ((rect.y1 - rect.y0) * 100f).roundToInt()
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color.Black.copy(alpha = 0.68f))
                    .border(1.dp, Color.White.copy(alpha = 0.16f), RoundedCornerShape(10.dp))
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = "${pctW}% × ${pctH}%",
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontFamily = GalleriaMonoFont,
                        fontSize = 10.5.sp,
                    ),
                    color = Color.White,
                )
            }
        }
    }
}

private enum class MaskDragMode {
    NONE,
    CENTER,
    RADIAL_RX,
    RADIAL_RY,
    LINEAR_START,
    LINEAR_END,
}

/**
 * Smooth image-bounds-aligned interactive mask overlay:
 * - Stable `pointerInput(mask.id)` + `rememberUpdatedState` (never drops drags mid-gesture).
 * - Radial: drag center pin to move, or drag cardinal ring handles to resize rx/ry independently.
 * - Linear: drag start or end pins to rotate/resize gradient, or midpoint pin to slide.
 */
@Composable
fun MaskStudioOverlay(
    mask: DevMask,
    imageWidth: Int,
    imageHeight: Int,
    stagePaddingDp: Float = 16f,
    tokens: GalleriaTokens,
    onMaskMove: (DevMask) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val firstComp = mask.components.firstOrNull() ?: return
    val shape = firstComp.shape
    val isLinear = shape.kind == "linear"
    val density = LocalDensity.current
    val padPx = with(density) { stagePaddingDp.dp.toPx() }
    val handleHitPx = with(density) { 30.dp.toPx() }

    var containerSize by remember { mutableStateOf(IntSize.Zero) }
    var dragMode by remember { mutableStateOf(MaskDragMode.NONE) }

    val latestMask by rememberUpdatedState(mask)
    val latestImgW by rememberUpdatedState(imageWidth)
    val latestImgH by rememberUpdatedState(imageHeight)
    val latestOnMaskMove by rememberUpdatedState(onMaskMove)
    val latestOnCommit by rememberUpdatedState(onCommit)

    val bounds = remember(containerSize, imageWidth, imageHeight, padPx) {
        CropMath.computeImageFitRect(
            containerW = containerSize.width.toFloat().coerceAtLeast(1f),
            containerH = containerSize.height.toFloat().coerceAtLeast(1f),
            imageW = imageWidth,
            imageH = imageHeight,
            paddingPx = padPx,
        )
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .onSizeChanged { containerSize = it }
            .pointerInput(mask.id) {
                detectDragGestures(
                    onDragStart = { down ->
                        val b = CropMath.computeImageFitRect(
                            size.width.toFloat().coerceAtLeast(1f),
                            size.height.toFloat().coerceAtLeast(1f),
                            latestImgW,
                            latestImgH,
                            padPx,
                        )
                        val s = latestMask.components.firstOrNull()?.shape ?: return@detectDragGestures
                        dragMode = if (s.kind == "linear") {
                            val sp = s.start ?: DevPoint(0.5f, 0.2f)
                            val ep = s.end ?: DevPoint(0.5f, 0.6f)
                            val sx = b.left + sp.x * b.width
                            val sy = b.top + sp.y * b.height
                            val ex = b.left + ep.x * b.width
                            val ey = b.top + ep.y * b.height
                            when {
                                hypot(down.x - sx, down.y - sy) <= handleHitPx -> MaskDragMode.LINEAR_START
                                hypot(down.x - ex, down.y - ey) <= handleHitPx -> MaskDragMode.LINEAR_END
                                else -> MaskDragMode.CENTER
                            }
                        } else {
                            val c = s.center ?: DevPoint(0.5f, 0.5f)
                            val rx = (s.rx ?: 0.30f) * b.width
                            val ry = (s.ry ?: 0.25f) * b.height
                            val cx = b.left + c.x * b.width
                            val cy = b.top + c.y * b.height
                            val nearXHandle = hypot(down.x - (cx + rx), down.y - cy) <= handleHitPx ||
                                hypot(down.x - (cx - rx), down.y - cy) <= handleHitPx
                            val nearYHandle = hypot(down.x - cx, down.y - (cy + ry)) <= handleHitPx ||
                                hypot(down.x - cx, down.y - (cy - ry)) <= handleHitPx
                            when {
                                nearXHandle -> MaskDragMode.RADIAL_RX
                                nearYHandle -> MaskDragMode.RADIAL_RY
                                else -> MaskDragMode.CENTER
                            }
                        }
                    },
                    onDrag = { change, dragAmount ->
                        if (dragMode == MaskDragMode.NONE) return@detectDragGestures
                        change.consume()
                        val b = CropMath.computeImageFitRect(
                            size.width.toFloat().coerceAtLeast(1f),
                            size.height.toFloat().coerceAtLeast(1f),
                            latestImgW,
                            latestImgH,
                            padPx,
                        )
                        val comp = latestMask.components.firstOrNull() ?: return@detectDragGestures
                        val s = comp.shape
                        val dx = dragAmount.x / b.width
                        val dy = dragAmount.y / b.height
                        val nx = ((change.position.x - b.left) / b.width).coerceIn(0.02f, 0.98f)
                        val ny = ((change.position.y - b.top) / b.height).coerceIn(0.02f, 0.98f)

                        val nextShape = if (s.kind == "linear") {
                            val sp = s.start ?: DevPoint(0.5f, 0.2f)
                            val ep = s.end ?: DevPoint(0.5f, 0.6f)
                            when (dragMode) {
                                MaskDragMode.LINEAR_START -> s.copy(start = DevPoint(nx, ny))
                                MaskDragMode.LINEAR_END -> s.copy(end = DevPoint(nx, ny))
                                else -> s.copy(
                                    start = DevPoint((sp.x + dx).coerceIn(0f, 1f), (sp.y + dy).coerceIn(0f, 1f)),
                                    end = DevPoint((ep.x + dx).coerceIn(0f, 1f), (ep.y + dy).coerceIn(0f, 1f)),
                                )
                            }
                        } else {
                            val c = s.center ?: DevPoint(0.5f, 0.5f)
                            when (dragMode) {
                                MaskDragMode.RADIAL_RX -> s.copy(rx = abs(nx - c.x).coerceIn(0.06f, 0.85f))
                                MaskDragMode.RADIAL_RY -> s.copy(ry = abs(ny - c.y).coerceIn(0.06f, 0.85f))
                                else -> s.copy(
                                    center = DevPoint(
                                        (c.x + dx).coerceIn(0.05f, 0.95f),
                                        (c.y + dy).coerceIn(0.05f, 0.95f),
                                    ),
                                )
                            }
                        }
                        val nextComps = listOf(comp.copy(shape = nextShape)) + latestMask.components.drop(1)
                        latestOnMaskMove(latestMask.copy(components = nextComps))
                    },
                    onDragEnd = {
                        dragMode = MaskDragMode.NONE
                        latestOnCommit()
                    },
                    onDragCancel = {
                        dragMode = MaskDragMode.NONE
                        latestOnCommit()
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val accent = tokens.accent
            val dashEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f), 0f)

            if (isLinear) {
                val sp = shape.start ?: DevPoint(0.5f, 0.2f)
                val ep = shape.end ?: DevPoint(0.5f, 0.6f)
                val sx = bounds.left + sp.x * bounds.width
                val sy = bounds.top + sp.y * bounds.height
                val ex = bounds.left + ep.x * bounds.width
                val ey = bounds.top + ep.y * bounds.height
                val mx = (sx + ex) / 2f
                val my = (sy + ey) / 2f

                // Gradient spine & transition indicator
                drawLine(accent.copy(alpha = 0.85f), Offset(sx, sy), Offset(ex, ey), 2.dp.toPx())
                drawLine(
                    color = Color.White.copy(alpha = 0.55f),
                    start = Offset(bounds.left, my),
                    end = Offset(bounds.right, my),
                    strokeWidth = 1.2.dp.toPx(),
                    pathEffect = dashEffect,
                )

                // Start & End draggable pins
                listOf(Offset(sx, sy), Offset(ex, ey)).forEach { pt ->
                    drawCircle(Color.White, radius = 7.dp.toPx(), center = pt)
                    drawCircle(accent, radius = 3.5.dp.toPx(), center = pt)
                }
                // Midpoint handle
                drawCircle(Color.White, radius = 9.dp.toPx(), center = Offset(mx, my))
                drawCircle(accent, radius = 5.dp.toPx(), center = Offset(mx, my))
            } else {
                val c = shape.center ?: DevPoint(0.5f, 0.5f)
                val cx = bounds.left + c.x * bounds.width
                val cy = bounds.top + c.y * bounds.height
                val rx = (shape.rx ?: 0.30f) * bounds.width
                val ry = (shape.ry ?: 0.25f) * bounds.height
                val featherFrac = ((shape.feather ?: 50f) / 100f).coerceIn(0.05f, 0.95f)
                val innerRx = rx * (1f - featherFrac)
                val innerRy = ry * (1f - featherFrac)

                // Outer ellipse boundary
                drawOval(
                    color = accent.copy(alpha = 0.9f),
                    topLeft = Offset(cx - rx, cy - ry),
                    size = Size(rx * 2f, ry * 2f),
                    style = Stroke(width = 1.8.dp.toPx()),
                )
                // Inner feather guide ellipse
                if (innerRx > 8f && innerRy > 8f) {
                    drawOval(
                        color = Color.White.copy(alpha = 0.52f),
                        topLeft = Offset(cx - innerRx, cy - innerRy),
                        size = Size(innerRx * 2f, innerRy * 2f),
                        style = Stroke(width = 1.1.dp.toPx(), pathEffect = dashEffect),
                    )
                }
                // 4 Cardinal resize handles
                val ringHandles = listOf(
                    Offset(cx + rx, cy),
                    Offset(cx - rx, cy),
                    Offset(cx, cy + ry),
                    Offset(cx, cy - ry),
                )
                ringHandles.forEach { pt ->
                    drawCircle(Color.White, radius = 5.5.dp.toPx(), center = pt)
                    drawCircle(accent, radius = 2.8.dp.toPx(), center = pt)
                }
                // Center move handle
                drawCircle(Color.White, radius = 9.dp.toPx(), center = Offset(cx, cy))
                drawCircle(accent, radius = 4.8.dp.toPx(), center = Offset(cx, cy))
            }
        }
    }
}
