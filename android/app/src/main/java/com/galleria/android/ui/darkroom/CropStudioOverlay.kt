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
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.galleria.android.data.model.DevBrushStroke
import com.galleria.android.data.model.DevCropRect
import com.galleria.android.data.model.DevMask
import com.galleria.android.data.model.DevPoint
import com.galleria.android.data.model.DevSpot
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaTokens
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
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

            val scrimColor = if (tokens.isDark) {
                Color.Black.copy(alpha = scrimAlpha)
            } else {
                Color(0xFF0E1117).copy(alpha = scrimAlpha * 0.82f)
            }
            drawRect(scrimColor, Offset.Zero, Size(size.width, t.coerceAtLeast(0f)))
            drawRect(scrimColor, Offset(0f, b), Size(size.width, (size.height - b).coerceAtLeast(0f)))
            drawRect(scrimColor, Offset(0f, t), Size(l.coerceAtLeast(0f), ch))
            drawRect(scrimColor, Offset(r, t), Size((size.width - r).coerceAtLeast(0f), ch))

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

            drawRect(
                color = Color.White.copy(alpha = 0.92f),
                topLeft = Offset(l, t),
                size = Size(cw, ch),
                style = Stroke(width = 1.4.dp.toPx()),
            )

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
    BRUSH_PAINT,
}

/**
 * Smooth image-bounds-aligned interactive mask overlay:
 * - Radial: drag center pin to move, or drag cardinal ring handles to resize rx/ry independently.
 * - Linear: drag start or end pins to rotate/resize gradient, or midpoint pin to slide.
 * - Brush: finger-paint smooth strokes directly onto the photograph (supports Add & Erase).
 * - AI / Range masks: displays a sleek status pill indicating active AI / Range mask selection.
 */
@Composable
fun MaskStudioOverlay(
    mask: DevMask,
    imageWidth: Int,
    imageHeight: Int,
    brushSize: Float = 0.06f,
    brushErase: Boolean = false,
    showMaskOverlay: Boolean = true,
    stagePaddingDp: Float = 16f,
    tokens: GalleriaTokens,
    onMaskMove: (DevMask) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val padPx = with(density) { stagePaddingDp.dp.toPx() }
    val handleHitPx = with(density) { 34.dp.toPx() }

    var containerSize by remember { mutableStateOf(IntSize.Zero) }
    var dragMode by remember { mutableStateOf(MaskDragMode.NONE) }
    var liveMask by remember(mask.id) { mutableStateOf(mask) }
    var liveBrushPos by remember { mutableStateOf<Offset?>(null) }
    var lastRenderDispatchMs by remember { mutableLongStateOf(0L) }

    // Keep local 120fps drag state synced with external edits (e.g. Undo / Invert / Feather dial)
    LaunchedEffect(mask) {
        if (dragMode == MaskDragMode.NONE) {
            liveMask = mask
        }
    }

    val activeComp = liveMask.components.firstOrNull() ?: return
    val shape = activeComp.shape
    val kind = shape.kind

    val latestLiveMask by rememberUpdatedState(liveMask)
    val latestImgW by rememberUpdatedState(imageWidth)
    val latestImgH by rememberUpdatedState(imageHeight)
    val latestBrushSize by rememberUpdatedState(brushSize)
    val latestBrushErase by rememberUpdatedState(brushErase)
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

    val isSpatialInteractive = kind == "radial" || kind == "linear" || kind == "brush"

    Box(
        modifier = modifier
            .fillMaxSize()
            .onSizeChanged { containerSize = it }
            .pointerInput(mask.id, kind) {
                if (!isSpatialInteractive) return@pointerInput
                detectDragGestures(
                    onDragStart = { down ->
                        val b = CropMath.computeImageFitRect(
                            size.width.toFloat().coerceAtLeast(1f),
                            size.height.toFloat().coerceAtLeast(1f),
                            latestImgW,
                            latestImgH,
                            padPx,
                        )
                        if (b.width <= 4f || b.height <= 4f) return@detectDragGestures
                        val cur = latestLiveMask
                        val comp = cur.components.firstOrNull() ?: return@detectDragGestures
                        val s = comp.shape
                        lastRenderDispatchMs = System.currentTimeMillis()
                        when (s.kind) {
                            "brush" -> {
                                dragMode = MaskDragMode.BRUSH_PAINT
                                liveBrushPos = down
                                val nx = ((down.x - b.left) / b.width).coerceIn(0f, 1f)
                                val ny = ((down.y - b.top) / b.height).coerceIn(0f, 1f)
                                val stroke = DevBrushStroke(
                                    points = listOf(DevPoint(nx, ny)),
                                    size = latestBrushSize,
                                    feather = s.feather ?: 50f,
                                    flow = 85f,
                                    density = 100f,
                                    erase = latestBrushErase,
                                )
                                val nextStrokes = (s.strokes ?: emptyList()) + stroke
                                val nextComps = listOf(comp.copy(shape = s.copy(strokes = nextStrokes))) + cur.components.drop(1)
                                val updated = cur.copy(components = nextComps)
                                liveMask = updated
                                latestOnMaskMove(updated)
                            }
                            "linear" -> {
                                val sp = s.start ?: DevPoint(0.5f, 0.2f)
                                val ep = s.end ?: DevPoint(0.5f, 0.6f)
                                val sx = b.left + sp.x * b.width
                                val sy = b.top + sp.y * b.height
                                val ex = b.left + ep.x * b.width
                                val ey = b.top + ep.y * b.height
                                dragMode = when {
                                    hypot(down.x - sx, down.y - sy) <= handleHitPx -> MaskDragMode.LINEAR_START
                                    hypot(down.x - ex, down.y - ey) <= handleHitPx -> MaskDragMode.LINEAR_END
                                    else -> MaskDragMode.CENTER
                                }
                            }
                            else -> {
                                val c = s.center ?: DevPoint(0.5f, 0.5f)
                                val rx = (s.rx ?: 0.30f) * b.width
                                val ry = (s.ry ?: 0.25f) * b.height
                                val cx = b.left + c.x * b.width
                                val cy = b.top + c.y * b.height
                                val nearXHandle = hypot(down.x - (cx + rx), down.y - cy) <= handleHitPx ||
                                    hypot(down.x - (cx - rx), down.y - cy) <= handleHitPx
                                val nearYHandle = hypot(down.x - cx, down.y - (cy + ry)) <= handleHitPx ||
                                    hypot(down.x - cx, down.y - (cy - ry)) <= handleHitPx
                                dragMode = when {
                                    nearXHandle -> MaskDragMode.RADIAL_RX
                                    nearYHandle -> MaskDragMode.RADIAL_RY
                                    else -> MaskDragMode.CENTER
                                }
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
                        if (b.width <= 4f || b.height <= 4f) return@detectDragGestures
                        val cur = latestLiveMask
                        val comp = cur.components.firstOrNull() ?: return@detectDragGestures
                        val s = comp.shape
                        val dx = dragAmount.x / b.width
                        val dy = dragAmount.y / b.height
                        val nx = ((change.position.x - b.left) / b.width).coerceIn(0.01f, 0.99f)
                        val ny = ((change.position.y - b.top) / b.height).coerceIn(0.01f, 0.99f)

                        if (dragMode == MaskDragMode.BRUSH_PAINT) {
                            liveBrushPos = change.position
                        }

                        val nextShape = when (dragMode) {
                            MaskDragMode.BRUSH_PAINT -> {
                                val existing = s.strokes ?: emptyList()
                                if (existing.isEmpty()) s else {
                                    val last = existing.last()
                                    val prev = last.points.lastOrNull()
                                    if (prev != null && hypot(nx - prev.x, ny - prev.y) < 0.006f) {
                                        return@detectDragGestures
                                    }
                                    val updatedLast = last.copy(points = (last.points + DevPoint(nx, ny)).takeLast(320))
                                    s.copy(strokes = existing.dropLast(1) + updatedLast)
                                }
                            }
                            MaskDragMode.LINEAR_START -> s.copy(start = DevPoint(nx, ny))
                            MaskDragMode.LINEAR_END -> s.copy(end = DevPoint(nx, ny))
                            MaskDragMode.RADIAL_RX -> {
                                val c = s.center ?: DevPoint(0.5f, 0.5f)
                                s.copy(rx = abs(nx - c.x).coerceIn(0.06f, 0.85f))
                            }
                            MaskDragMode.RADIAL_RY -> {
                                val c = s.center ?: DevPoint(0.5f, 0.5f)
                                s.copy(ry = abs(ny - c.y).coerceIn(0.06f, 0.85f))
                            }
                            else -> if (s.kind == "linear") {
                                val sp = s.start ?: DevPoint(0.5f, 0.2f)
                                val ep = s.end ?: DevPoint(0.5f, 0.6f)
                                s.copy(
                                    start = DevPoint((sp.x + dx).coerceIn(0f, 1f), (sp.y + dy).coerceIn(0f, 1f)),
                                    end = DevPoint((ep.x + dx).coerceIn(0f, 1f), (ep.y + dy).coerceIn(0f, 1f)),
                                )
                            } else {
                                val c = s.center ?: DevPoint(0.5f, 0.5f)
                                s.copy(
                                    center = DevPoint(
                                        (c.x + dx).coerceIn(0.05f, 0.95f),
                                        (c.y + dy).coerceIn(0.05f, 0.95f),
                                    ),
                                )
                            }
                        }
                        val nextComps = listOf(comp.copy(shape = nextShape)) + cur.components.drop(1)
                        val updated = cur.copy(components = nextComps)
                        // Instant 120fps overlay update
                        liveMask = updated

                        // Throttle heavy pixel render dispatch during active brush/handle drag so touch stays silky 120fps
                        val minIntervalMs = if (dragMode == MaskDragMode.BRUSH_PAINT) 75L else 48L
                        val now = System.currentTimeMillis()
                        if (now - lastRenderDispatchMs >= minIntervalMs) {
                            lastRenderDispatchMs = now
                            latestOnMaskMove(updated)
                        }
                    },
                    onDragEnd = {
                        val finalMask = latestLiveMask
                        dragMode = MaskDragMode.NONE
                        liveBrushPos = null
                        latestOnMaskMove(finalMask)
                        latestOnCommit()
                    },
                    onDragCancel = {
                        val finalMask = latestLiveMask
                        dragMode = MaskDragMode.NONE
                        liveBrushPos = null
                        latestOnMaskMove(finalMask)
                        latestOnCommit()
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            if (bounds.width <= 4f || bounds.height <= 4f) return@Canvas
            val accent = tokens.accent
            val rubyOverlay = Color(0xFFFF4D6D)
            val dashEffect = PathEffect.dashPathEffect(floatArrayOf(10f, 8f), 0f)

            when (kind) {
                "linear" -> {
                    val sp = shape.start ?: DevPoint(0.5f, 0.2f)
                    val ep = shape.end ?: DevPoint(0.5f, 0.6f)
                    val sx = bounds.left + sp.x * bounds.width
                    val sy = bounds.top + sp.y * bounds.height
                    val ex = bounds.left + ep.x * bounds.width
                    val ey = bounds.top + ep.y * bounds.height
                    val mx = (sx + ex) / 2f
                    val my = (sy + ey) / 2f

                    if (showMaskOverlay) {
                        val gradStart = Offset(sx, sy)
                        val gradEnd = Offset(ex, ey)
                        if (hypot(ex - sx, ey - sy) > 4f) {
                            val colors = if (liveMask.invert) {
                                listOf(Color.Transparent, rubyOverlay.copy(alpha = 0.26f))
                            } else {
                                listOf(rubyOverlay.copy(alpha = 0.26f), Color.Transparent)
                            }
                            drawRect(
                                brush = Brush.linearGradient(colors = colors, start = gradStart, end = gradEnd),
                                topLeft = Offset(bounds.left, bounds.top),
                                size = Size(bounds.width, bounds.height),
                            )
                        }
                    }

                    drawLine(accent.copy(alpha = 0.9f), Offset(sx, sy), Offset(ex, ey), 2.dp.toPx())
                    drawLine(
                        color = Color.White.copy(alpha = 0.6f),
                        start = Offset(bounds.left, my),
                        end = Offset(bounds.right, my),
                        strokeWidth = 1.2.dp.toPx(),
                        pathEffect = dashEffect,
                    )
                    listOf(Offset(sx, sy), Offset(ex, ey)).forEach { pt ->
                        drawCircle(Color.White, radius = 7.5.dp.toPx(), center = pt)
                        drawCircle(accent, radius = 3.8.dp.toPx(), center = pt)
                    }
                    drawCircle(Color.White, radius = 9.5.dp.toPx(), center = Offset(mx, my))
                    drawCircle(accent, radius = 5.dp.toPx(), center = Offset(mx, my))
                }
                "radial" -> {
                    val c = shape.center ?: DevPoint(0.5f, 0.5f)
                    val cx = bounds.left + c.x * bounds.width
                    val cy = bounds.top + c.y * bounds.height
                    val rx = (shape.rx ?: 0.30f) * bounds.width
                    val ry = (shape.ry ?: 0.25f) * bounds.height
                    val featherFrac = ((shape.feather ?: 50f) / 100f).coerceIn(0.05f, 0.95f)
                    val innerRx = rx * (1f - featherFrac)
                    val innerRy = ry * (1f - featherFrac)

                    if (showMaskOverlay && rx > 6f && ry > 6f) {
                        drawOval(
                            color = rubyOverlay.copy(alpha = if (liveMask.invert) 0.08f else 0.20f),
                            topLeft = Offset(cx - rx, cy - ry),
                            size = Size(rx * 2f, ry * 2f),
                        )
                    }

                    drawOval(
                        color = accent.copy(alpha = 0.92f),
                        topLeft = Offset(cx - rx, cy - ry),
                        size = Size(rx * 2f, ry * 2f),
                        style = Stroke(width = 1.8.dp.toPx()),
                    )
                    if (innerRx > 8f && innerRy > 8f) {
                        drawOval(
                            color = Color.White.copy(alpha = 0.55f),
                            topLeft = Offset(cx - innerRx, cy - innerRy),
                            size = Size(innerRx * 2f, innerRy * 2f),
                            style = Stroke(width = 1.1.dp.toPx(), pathEffect = dashEffect),
                        )
                    }
                    listOf(
                        Offset(cx + rx, cy),
                        Offset(cx - rx, cy),
                        Offset(cx, cy + ry),
                        Offset(cx, cy - ry),
                    ).forEach { pt ->
                        drawCircle(Color.White, radius = 6.dp.toPx(), center = pt)
                        drawCircle(accent, radius = 3.dp.toPx(), center = pt)
                    }
                    drawCircle(Color.White, radius = 9.5.dp.toPx(), center = Offset(cx, cy))
                    drawCircle(accent, radius = 5.dp.toPx(), center = Offset(cx, cy))
                }
                "brush" -> {
                    val strokes = shape.strokes ?: emptyList()
                    val dim = min(bounds.width, bounds.height)
                    if (showMaskOverlay) {
                        for (stroke in strokes) {
                            val pts = stroke.points
                            if (pts.isEmpty()) continue
                            val strokeCol = if (stroke.erase) {
                                Color.White.copy(alpha = 0.28f)
                            } else {
                                rubyOverlay.copy(alpha = 0.44f)
                            }
                            val widthPx = (stroke.size * dim * 1.65f).coerceIn(6f, maxOf(12f, dim * 0.45f))
                            if (pts.size == 1) {
                                val pt = pts.first()
                                drawCircle(
                                    color = strokeCol,
                                    radius = widthPx * 0.5f,
                                    center = Offset(bounds.left + pt.x * bounds.width, bounds.top + pt.y * bounds.height),
                                )
                            } else {
                                // Smooth quadratic midpoint Bezier spline for silky-fluid brush strokes
                                val path = Path()
                                var prevX = bounds.left + pts[0].x * bounds.width
                                var prevY = bounds.top + pts[0].y * bounds.height
                                path.moveTo(prevX, prevY)
                                for (i in 1 until pts.size) {
                                    val curX = bounds.left + pts[i].x * bounds.width
                                    val curY = bounds.top + pts[i].y * bounds.height
                                    val midX = (prevX + curX) * 0.5f
                                    val midY = (prevY + curY) * 0.5f
                                    path.quadraticTo(prevX, prevY, midX, midY)
                                    prevX = curX
                                    prevY = curY
                                }
                                path.lineTo(prevX, prevY)
                                drawPath(
                                    path = path,
                                    color = strokeCol,
                                    style = Stroke(width = widthPx, cap = StrokeCap.Round, join = StrokeJoin.Round),
                                )
                            }
                        }
                    }

                    // Live brush cursor halo while painting/erasing
                    liveBrushPos?.let { cursor ->
                        val curRadiusPx = (brushSize * dim * 0.82f).coerceIn(8f, maxOf(14f, dim * 0.28f))
                        drawCircle(
                            color = (if (brushErase) Color.White else rubyOverlay).copy(alpha = 0.16f),
                            radius = curRadiusPx,
                            center = cursor,
                        )
                        drawCircle(
                            color = if (brushErase) Color.White else accent,
                            radius = curRadiusPx,
                            center = cursor,
                            style = Stroke(width = 1.6.dp.toPx()),
                        )
                    }
                }
            }
        }

        val badgeText = when (kind) {
            "brush" -> if (brushErase) "ERASE BRUSH · DRAG TO ERASE" else "PAINT BRUSH · DRAG TO PAINT"
            "ai_subject" -> "SUBJECT MASK ACTIVE"
            "ai_sky" -> "SKY MASK ACTIVE"
            "ai_background" -> "BACKGROUND MASK ACTIVE"
            "luminance_range" -> "LUMINANCE RANGE ${shape.min?.roundToInt() ?: 20}–${shape.max?.roundToInt() ?: 80}%"
            "color_range" -> "COLOR RANGE HUE ${shape.hue?.roundToInt() ?: 210}°"
            else -> null
        }
        if (badgeText != null) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(start = 10.dp, top = 10.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color.Black.copy(alpha = 0.72f))
                    .border(1.dp, tokens.accent.copy(alpha = 0.45f), RoundedCornerShape(10.dp))
                    .padding(horizontal = 10.dp, vertical = 4.dp),
            ) {
                Text(
                    text = badgeText,
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontFamily = GalleriaMonoFont,
                        fontSize = 10.sp,
                        letterSpacing = 0.6.sp,
                    ),
                    color = Color.White,
                )
            }
        }
    }
}

/**
 * Interactive Tap/Drag Focus Reticle Overlay for AI Lens Blur:
 * Tap or drag anywhere on the photograph to set the optical focal plane `(focusX, focusY)`.
 * Decouples 120fps reticle movement from throttled render updates and guards against zero layout bounds.
 */
@Composable
fun LensBlurFocusOverlay(
    focusX: Float,
    focusY: Float,
    focalRange: Float,
    aiFocus: Boolean,
    imageWidth: Int,
    imageHeight: Int,
    stagePaddingDp: Float = 16f,
    tokens: GalleriaTokens,
    onFocusChange: (Float, Float) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val view = LocalView.current
    val padPx = with(density) { stagePaddingDp.dp.toPx() }
    var containerSize by remember { mutableStateOf(IntSize.Zero) }
    var isDraggingReticle by remember { mutableStateOf(false) }
    var liveFocusX by remember { mutableFloatStateOf(focusX) }
    var liveFocusY by remember { mutableFloatStateOf(focusY) }
    var lastDispatchMs by remember { mutableLongStateOf(0L) }

    LaunchedEffect(focusX, focusY) {
        if (!isDraggingReticle) {
            liveFocusX = focusX
            liveFocusY = focusY
        }
    }

    val latestImgW by rememberUpdatedState(imageWidth)
    val latestImgH by rememberUpdatedState(imageHeight)
    val latestOnFocusChange by rememberUpdatedState(onFocusChange)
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
            .pointerInput(Unit) {
                detectTapGestures { pos ->
                    val b = CropMath.computeImageFitRect(
                        size.width.toFloat().coerceAtLeast(1f),
                        size.height.toFloat().coerceAtLeast(1f),
                        latestImgW,
                        latestImgH,
                        padPx,
                    )
                    if (b.width <= 4f || b.height <= 4f) return@detectTapGestures
                    val nx = ((pos.x - b.left) / b.width).coerceIn(0.03f, 0.97f)
                    val ny = ((pos.y - b.top) / b.height).coerceIn(0.03f, 0.97f)
                    liveFocusX = nx
                    liveFocusY = ny
                    performDialHaptic(view, DialHapticEvent.TICK)
                    latestOnFocusChange(nx, ny)
                    latestOnCommit()
                }
            }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = {
                        isDraggingReticle = true
                        lastDispatchMs = System.currentTimeMillis()
                    },
                    onDrag = { change, _ ->
                        change.consume()
                        val b = CropMath.computeImageFitRect(
                            size.width.toFloat().coerceAtLeast(1f),
                            size.height.toFloat().coerceAtLeast(1f),
                            latestImgW,
                            latestImgH,
                            padPx,
                        )
                        if (b.width <= 4f || b.height <= 4f) return@detectDragGestures
                        val nx = ((change.position.x - b.left) / b.width).coerceIn(0.03f, 0.97f)
                        val ny = ((change.position.y - b.top) / b.height).coerceIn(0.03f, 0.97f)
                        liveFocusX = nx
                        liveFocusY = ny
                        val now = System.currentTimeMillis()
                        if (now - lastDispatchMs >= 45L) {
                            lastDispatchMs = now
                            latestOnFocusChange(nx, ny)
                        }
                    },
                    onDragEnd = {
                        isDraggingReticle = false
                        latestOnFocusChange(liveFocusX, liveFocusY)
                        latestOnCommit()
                    },
                    onDragCancel = {
                        isDraggingReticle = false
                        latestOnFocusChange(liveFocusX, liveFocusY)
                        latestOnCommit()
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            // CRITICAL: guard against initial IntSize.Zero layout frame so coerceIn never receives min > max!
            if (bounds.width <= 4f || bounds.height <= 4f) return@Canvas
            val fx = bounds.left + liveFocusX * bounds.width
            val fy = bounds.top + liveFocusY * bounds.height
            val dim = min(bounds.width, bounds.height)
            val maxRingR = (dim * 0.45f).coerceAtLeast(12f)
            val minRingR = min(22f, maxRingR)
            val depthRingR = ((0.08f + (focalRange / 100f) * 0.28f) * dim).coerceIn(minRingR, maxRingR)
            val dashEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 8f), 0f)

            // Soft focal depth ring
            drawCircle(
                color = tokens.accent.copy(alpha = 0.65f),
                radius = depthRingR,
                center = Offset(fx, fy),
                style = Stroke(width = 1.4.dp.toPx(), pathEffect = dashEffect),
            )
            // Leica-style cornered AF reticle
            val r = 14.dp.toPx()
            val arm = 6.dp.toPx()
            val stroke = 2.dp.toPx()
            val col = Color.White
            drawLine(col, Offset(fx - r, fy - r), Offset(fx - r + arm, fy - r), stroke, StrokeCap.Round)
            drawLine(col, Offset(fx - r, fy - r), Offset(fx - r, fy - r + arm), stroke, StrokeCap.Round)
            drawLine(col, Offset(fx + r, fy - r), Offset(fx + r - arm, fy - r), stroke, StrokeCap.Round)
            drawLine(col, Offset(fx + r, fy - r), Offset(fx + r, fy - r + arm), stroke, StrokeCap.Round)
            drawLine(col, Offset(fx - r, fy + r), Offset(fx - r + arm, fy + r), stroke, StrokeCap.Round)
            drawLine(col, Offset(fx - r, fy + r), Offset(fx - r, fy + r - arm), stroke, StrokeCap.Round)
            drawLine(col, Offset(fx + r, fy + r), Offset(fx + r - arm, fy + r), stroke, StrokeCap.Round)
            drawLine(col, Offset(fx + r, fy + r), Offset(fx + r, fy + r - arm), stroke, StrokeCap.Round)
            drawCircle(tokens.accent, radius = 3.5.dp.toPx(), center = Offset(fx, fy))
        }

        Box(
            modifier = Modifier
                .align(Alignment.TopStart)
                .padding(start = 10.dp, top = 10.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color.Black.copy(alpha = 0.72f))
                .border(1.dp, tokens.accent.copy(alpha = 0.45f), RoundedCornerShape(10.dp))
                .padding(horizontal = 10.dp, vertical = 4.dp),
        ) {
            Text(
                text = if (aiFocus) "AUTO FOCUS · TAP PHOTO TO RE-FOCUS" else "POINT FOCUS · TAP OR DRAG RETICLE",
                style = MaterialTheme.typography.labelSmall.copy(
                    fontFamily = GalleriaMonoFont,
                    fontSize = 10.sp,
                    letterSpacing = 0.6.sp,
                ),
                color = Color.White,
            )
        }
    }
}

/**
 * Interactive Heal / Clone Retouching Overlay:
 * Tap anywhere on the photo to place a Heal/Clone spot, or drag spots to reposition.
 */
@Composable
fun HealSpotsOverlay(
    spots: List<DevSpot>,
    selectedSpotId: String?,
    imageWidth: Int,
    imageHeight: Int,
    stagePaddingDp: Float = 16f,
    tokens: GalleriaTokens,
    onAddSpot: (Float, Float) -> Unit,
    onSelectSpot: (String) -> Unit,
    onUpdateSpot: (DevSpot) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    val view = LocalView.current
    val padPx = with(density) { stagePaddingDp.dp.toPx() }
    val hitPx = with(density) { 26.dp.toPx() }
    var containerSize by remember { mutableStateOf(IntSize.Zero) }
    var draggingTarget by remember { mutableStateOf<String?>(null) }
    var draggingSource by remember { mutableStateOf(false) }

    val latestSpots by rememberUpdatedState(spots)
    val latestImgW by rememberUpdatedState(imageWidth)
    val latestImgH by rememberUpdatedState(imageHeight)
    val latestOnAdd by rememberUpdatedState(onAddSpot)
    val latestOnSelect by rememberUpdatedState(onSelectSpot)
    val latestOnUpdate by rememberUpdatedState(onUpdateSpot)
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
            .pointerInput(Unit) {
                detectTapGestures { pos ->
                    val b = CropMath.computeImageFitRect(
                        size.width.toFloat().coerceAtLeast(1f),
                        size.height.toFloat().coerceAtLeast(1f),
                        latestImgW,
                        latestImgH,
                        padPx,
                    )
                    val hit = latestSpots.firstOrNull { sp ->
                        val tx = b.left + sp.x * b.width
                        val ty = b.top + sp.y * b.height
                        hypot(pos.x - tx, pos.y - ty) <= hitPx
                    }
                    if (hit != null) {
                        latestOnSelect(hit.id)
                    } else {
                        val nx = ((pos.x - b.left) / b.width).coerceIn(0.04f, 0.96f)
                        val ny = ((pos.y - b.top) / b.height).coerceIn(0.04f, 0.96f)
                        performDialHaptic(view, DialHapticEvent.TICK)
                        latestOnAdd(nx, ny)
                    }
                }
            }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = { pos ->
                        val b = CropMath.computeImageFitRect(
                            size.width.toFloat().coerceAtLeast(1f),
                            size.height.toFloat().coerceAtLeast(1f),
                            latestImgW,
                            latestImgH,
                            padPx,
                        )
                        draggingTarget = null
                        draggingSource = false
                        for (sp in latestSpots) {
                            val sx = b.left + sp.srcX * b.width
                            val sy = b.top + sp.srcY * b.height
                            if (hypot(pos.x - sx, pos.y - sy) <= hitPx) {
                                draggingTarget = sp.id
                                draggingSource = true
                                latestOnSelect(sp.id)
                                return@detectDragGestures
                            }
                            val tx = b.left + sp.x * b.width
                            val ty = b.top + sp.y * b.height
                            if (hypot(pos.x - tx, pos.y - ty) <= hitPx) {
                                draggingTarget = sp.id
                                draggingSource = false
                                latestOnSelect(sp.id)
                                return@detectDragGestures
                            }
                        }
                    },
                    onDrag = { change, _ ->
                        val targetId = draggingTarget ?: return@detectDragGestures
                        change.consume()
                        val b = CropMath.computeImageFitRect(
                            size.width.toFloat().coerceAtLeast(1f),
                            size.height.toFloat().coerceAtLeast(1f),
                            latestImgW,
                            latestImgH,
                            padPx,
                        )
                        val sp = latestSpots.firstOrNull { it.id == targetId } ?: return@detectDragGestures
                        val nx = ((change.position.x - b.left) / b.width).coerceIn(0.02f, 0.98f)
                        val ny = ((change.position.y - b.top) / b.height).coerceIn(0.02f, 0.98f)
                        val updated = if (draggingSource) sp.copy(srcX = nx, srcY = ny) else sp.copy(x = nx, y = ny)
                        latestOnUpdate(updated)
                    },
                    onDragEnd = {
                        if (draggingTarget != null) {
                            draggingTarget = null
                            latestOnCommit()
                        }
                    },
                    onDragCancel = {
                        if (draggingTarget != null) {
                            draggingTarget = null
                            latestOnCommit()
                        }
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            if (bounds.width <= 4f || bounds.height <= 4f) return@Canvas
            val dim = min(bounds.width, bounds.height)
            val maxSpotR = (dim * 0.2f).coerceAtLeast(10f)
            val minSpotR = min(10f, maxSpotR)
            val dashEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f), 0f)
            for (sp in spots) {
                val tx = bounds.left + sp.x * bounds.width
                val ty = bounds.top + sp.y * bounds.height
                val sx = bounds.left + sp.srcX * bounds.width
                val sy = bounds.top + sp.srcY * bounds.height
                val rPx = (sp.radius * dim).coerceIn(minSpotR, maxSpotR)
                val selected = sp.id == selectedSpotId
                val col = if (selected) tokens.accent else Color.White.copy(alpha = 0.85f)
                drawLine(col.copy(alpha = 0.6f), Offset(sx, sy), Offset(tx, ty), 1.3.dp.toPx(), pathEffect = dashEffect)
                drawCircle(col, radius = rPx, center = Offset(tx, ty), style = Stroke(width = if (selected) 2.2.dp.toPx() else 1.4.dp.toPx()))
                drawCircle(Color.White.copy(alpha = 0.72f), radius = rPx * 0.7f, center = Offset(sx, sy), style = Stroke(width = 1.2.dp.toPx(), pathEffect = dashEffect))
                drawCircle(col, radius = 3.5.dp.toPx(), center = Offset(sx, sy))
            }
        }

        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 8.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(Color.Black.copy(alpha = 0.72f))
                .border(1.dp, tokens.accent.copy(alpha = 0.45f), RoundedCornerShape(10.dp))
                .padding(horizontal = 10.dp, vertical = 4.dp),
        ) {
            Text(
                text = "TAP PHOTO TO HEAL · DRAG SOURCE PIN",
                style = MaterialTheme.typography.labelSmall.copy(
                    fontFamily = GalleriaMonoFont,
                    fontSize = 10.sp,
                    letterSpacing = 0.6.sp,
                ),
                color = Color.White,
            )
        }
    }
}
