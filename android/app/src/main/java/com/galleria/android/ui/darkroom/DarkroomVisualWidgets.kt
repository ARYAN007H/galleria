package com.galleria.android.ui.darkroom

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import com.galleria.android.data.model.DevPoint
import com.galleria.android.data.model.DevWheel
import com.galleria.android.engine.HistogramData
import com.galleria.android.engine.KotlinFallbackDevelopEngine
import com.galleria.android.ui.theme.DarkroomTokens
import com.galleria.android.ui.theme.GalleriaTokens
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

@Composable
fun LiveRgbHistogram(
    histogram: HistogramData,
    tokens: GalleriaTokens = DarkroomTokens,
    modifier: Modifier = Modifier,
) {
    // Sleek dark translucent studio glass pill in BOTH Dark and Light modes so it never
    // sits as an opaque white sticker over photographs.
    val bgColor = if (tokens.isDark) Color(0x9E0A0C10) else Color(0xA811141C)
    val borderColor = Color.White.copy(alpha = 0.16f)
    val lumaColor = Color(0x52FFFFFF)

    Box(
        modifier = modifier
            .width(108.dp)
            .height(42.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(bgColor)
            .border(1.dp, borderColor, RoundedCornerShape(10.dp))
            .padding(horizontal = 6.dp, vertical = 5.dp),
    ) {
        Canvas(modifier = Modifier.matchParentSize()) {
            val bins = histogram.l.size.coerceAtLeast(1)
            // Compute ceiling from inner bins (1..bins-2) so pure-black / pure-white edge spikes
            // never squash all midtone histogram detail to an unreadable flat line.
            fun innerMax(arr: IntArray): Int {
                if (arr.size <= 2) return arr.maxOrNull() ?: 1
                var m = 0
                for (i in 1 until arr.size - 1) {
                    if (arr[i] > m) m = arr[i]
                }
                return if (m > 0) m else (arr.maxOrNull() ?: 1)
            }
            val maxVal = max(
                max(innerMax(histogram.r), innerMax(histogram.g)),
                max(innerMax(histogram.b), innerMax(histogram.l)),
            ).coerceAtLeast(1).toFloat() * 1.08f

            val strokeW = 1.1.dp.toPx()
            fun drawChannel(values: IntArray, fillColor: Color, strokeColor: Color) {
                val fillPath = Path()
                val linePath = Path()
                fillPath.moveTo(0f, size.height)
                for (i in 0 until bins) {
                    val x = (i.toFloat() / (bins - 1).coerceAtLeast(1)) * size.width
                    val norm = (values[i] / maxVal).coerceIn(0f, 1f).pow(0.76f)
                    val y = size.height - (norm * size.height)
                    fillPath.lineTo(x, y)
                    if (i == 0) linePath.moveTo(x, y) else linePath.lineTo(x, y)
                }
                fillPath.lineTo(size.width, size.height)
                fillPath.close()
                drawPath(fillPath, fillColor)
                drawPath(linePath, strokeColor, style = Stroke(width = strokeW))
            }

            drawChannel(histogram.r, Color(0x5AEF5350), Color(0xCCFF6B6B))
            drawChannel(histogram.g, Color(0x5A4ADE80), Color(0xCC5CE68A))
            drawChannel(histogram.b, Color(0x5A60A5FA), Color(0xCC74B4FF))
            drawChannel(histogram.l, lumaColor, Color(0xB8FFFFFF))
        }
    }
}

/**
 * Silky-smooth touch Tone Curve editor:
 * - Uses `pointerInput(Unit)` + `rememberUpdatedState` so dragging control points never restarts
 *   mid-gesture!
 * - Renders exact Fritsch-Carlson monotone cubic Hermite spline (straight diagonal for default).
 */
@Composable
fun TouchToneCurveEditor(
    points: List<DevPoint>,
    accentColor: Color,
    tokens: GalleriaTokens = DarkroomTokens,
    onPointsChange: (List<DevPoint>) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val view = LocalView.current
    var activeIndex by remember { mutableIntStateOf(-1) }
    val sorted = remember(points) { points.sortedBy { it.x } }
    val curveLut = remember(sorted) { KotlinFallbackDevelopEngine.evaluateCurveLut(sorted) }

    val latestSorted by rememberUpdatedState(sorted)
    val latestOnChange by rememberUpdatedState(onPointsChange)
    val latestOnCommit by rememberUpdatedState(onCommit)

    val gridLineColor = if (tokens.isDark) Color.White.copy(alpha = 0.08f) else Color(0xFF14171F).copy(alpha = 0.08f)
    val diagLineColor = if (tokens.isDark) Color.White.copy(alpha = 0.16f) else Color(0xFF14171F).copy(alpha = 0.16f)
    val handleOutline = if (tokens.isDark) Color.White else Color(0xFF14171F)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(142.dp)
            .padding(horizontal = 18.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(tokens.bgSurface)
            .border(1.dp, tokens.borderSubtle, RoundedCornerShape(16.dp))
            .pointerInput(Unit) {
                detectTapGestures(
                    onTap = { pos ->
                        val cur = latestSorted
                        val nx = (pos.x / size.width.coerceAtLeast(1)).coerceIn(0.04f, 0.96f)
                        val ny = (1f - pos.y / size.height.coerceAtLeast(1)).coerceIn(0f, 1f)
                        if (cur.size < 8 && cur.none { abs(it.x - nx) < 0.06f }) {
                            performDialHaptic(view, DialHapticEvent.TICK)
                            latestOnChange((cur + DevPoint(nx, ny)).sortedBy { it.x })
                            latestOnCommit()
                        }
                    },
                    onDoubleTap = { pos ->
                        val cur = latestSorted
                        val nx = pos.x / size.width.coerceAtLeast(1)
                        val ny = 1f - pos.y / size.height.coerceAtLeast(1)
                        val hit = cur.indexOfFirst {
                            hypot(it.x - nx, it.y - ny) < 0.11f
                        }
                        if (hit in 1 until cur.lastIndex) {
                            performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
                            latestOnChange(cur.filterIndexed { i, _ -> i != hit })
                            latestOnCommit()
                        }
                    },
                )
            }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragStart = { pos ->
                        val cur = latestSorted
                        val nx = pos.x / size.width.coerceAtLeast(1)
                        val ny = 1f - pos.y / size.height.coerceAtLeast(1)
                        activeIndex = cur.indices.minByOrNull { i ->
                            hypot(cur[i].x - nx, cur[i].y - ny)
                        } ?: -1
                    },
                    onDrag = { change, _ ->
                        change.consume()
                        val cur = latestSorted
                        val idx = activeIndex
                        if (idx in cur.indices) {
                            val nx = (change.position.x / size.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                            val ny = (1f - change.position.y / size.height.coerceAtLeast(1)).coerceIn(0f, 1f)
                            val updated = cur.toMutableList()
                            val clampedX = when (idx) {
                                0 -> 0f
                                cur.lastIndex -> 1f
                                else -> nx.coerceIn(cur[idx - 1].x + 0.03f, cur[idx + 1].x - 0.03f)
                            }
                            updated[idx] = DevPoint(clampedX, ny)
                            latestOnChange(updated)
                        }
                    },
                    onDragEnd = {
                        activeIndex = -1
                        latestOnCommit()
                    },
                    onDragCancel = {
                        activeIndex = -1
                        latestOnCommit()
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.matchParentSize()) {
            for (i in 1..3) {
                val gx = size.width * (i / 4f)
                val gy = size.height * (i / 4f)
                drawLine(gridLineColor, Offset(gx, 0f), Offset(gx, size.height), 1.dp.toPx())
                drawLine(gridLineColor, Offset(0f, gy), Offset(size.width, gy), 1.dp.toPx())
            }
            drawLine(
                color = diagLineColor,
                start = Offset(0f, size.height),
                end = Offset(size.width, 0f),
                strokeWidth = 1.dp.toPx(),
            )

            val path = Path()
            for (step in 0..64) {
                val lutIdx = ((step / 64f) * 255f).roundToInt().coerceIn(0, 255)
                val x = step / 64f
                val y = curveLut[lutIdx]
                val px = x * size.width
                val py = (1f - y) * size.height
                if (step == 0) path.moveTo(px, py) else path.lineTo(px, py)
            }
            drawPath(path, color = accentColor, style = Stroke(width = 2.5.dp.toPx(), cap = StrokeCap.Round))

            sorted.forEachIndexed { idx, pt ->
                val cx = pt.x * size.width
                val cy = (1f - pt.y) * size.height
                val isHot = idx == activeIndex
                if (isHot) {
                    drawCircle(
                        color = accentColor.copy(alpha = 0.25f),
                        radius = 12.dp.toPx(),
                        center = Offset(cx, cy),
                    )
                }
                drawCircle(
                    color = if (isHot) accentColor else handleOutline,
                    radius = if (isHot) 7.dp.toPx() else 5.5.dp.toPx(),
                    center = Offset(cx, cy),
                )
                drawCircle(
                    color = tokens.bgElevated,
                    radius = 2.8.dp.toPx(),
                    center = Offset(cx, cy),
                )
            }
        }
    }
}

/**
 * Silky-smooth Color Grading Wheel:
 * - Uses `pointerInput(Unit)` + `rememberUpdatedState` so swirling around the hue wheel never stalls!
 * - Adapts cleanly to Light and Dark studio tokens.
 */
@Composable
fun ColorGradingWheelControl(
    label: String,
    wheel: DevWheel,
    tokens: GalleriaTokens = DarkroomTokens,
    wheelSize: androidx.compose.ui.unit.Dp = 88.dp,
    onWheelChange: (DevWheel) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val view = LocalView.current
    val latestWheel by rememberUpdatedState(wheel)
    val latestOnChange by rememberUpdatedState(onWheelChange)
    val latestOnCommit by rememberUpdatedState(onCommit)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier
                .size(wheelSize)
                .clip(CircleShape)
                .border(1.2.dp, tokens.borderDefault, CircleShape)
                .pointerInput(Unit) {
                    detectTapGestures(
                        onDoubleTap = {
                            performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
                            latestOnChange(latestWheel.copy(hue = 0f, sat = 0f))
                            latestOnCommit()
                        },
                    )
                }
                .pointerInput(Unit) {
                    detectDragGestures(
                        onDrag = { change, _ ->
                            change.consume()
                            val cx = size.width / 2f
                            val cy = size.height / 2f
                            val radius = min(cx, cy).coerceAtLeast(1f)
                            val dx = change.position.x - cx
                            val dy = change.position.y - cy
                            val dist = (hypot(dx, dy) / radius).coerceIn(0f, 1f)
                            var deg = Math.toDegrees(atan2(dy.toDouble(), dx.toDouble())).toFloat()
                            if (deg < 0f) deg += 360f
                            val snappedSat = if (dist < 0.05f) 0f else dist * 100f
                            latestOnChange(latestWheel.copy(hue = deg, sat = snappedSat))
                        },
                        onDragEnd = { latestOnCommit() },
                        onDragCancel = { latestOnCommit() },
                    )
                },
        ) {
            Canvas(modifier = Modifier.matchParentSize()) {
                drawCircle(
                    brush = Brush.sweepGradient(
                        listOf(
                            Color(0xFFFF4D4D),
                            Color(0xFFFFD84D),
                            Color(0xFF4DFF88),
                            Color(0xFF4DE1FF),
                            Color(0xFF5A6BFF),
                            Color(0xFFE04DFF),
                            Color(0xFFFF4D4D),
                        ),
                    ),
                )
                drawCircle(
                    brush = Brush.radialGradient(
                        listOf(tokens.bgSurface, Color.Transparent),
                    ),
                )
                val center = Offset(size.width / 2f, size.height / 2f)
                drawCircle(
                    color = (if (tokens.isDark) Color.White else Color(0xFF14171F)).copy(alpha = 0.25f),
                    radius = 2.dp.toPx(),
                    center = center,
                )
                val r = (size.minDimension / 2f - 6.dp.toPx()) * (wheel.sat / 100f).coerceIn(0f, 1f)
                val rad = Math.toRadians(wheel.hue.toDouble())
                val hx = center.x + cos(rad).toFloat() * r
                val hy = center.y + sin(rad).toFloat() * r
                drawCircle(Color.White, radius = 7.5.dp.toPx(), center = Offset(hx, hy))
                drawCircle(tokens.bgBase, radius = 3.8.dp.toPx(), center = Offset(hx, hy))
            }
        }

        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(text = label, style = MaterialTheme.typography.titleSmall, color = tokens.textPrimary)
            Text(
                text = "Hue ${wheel.hue.roundToInt()}° · Sat ${wheel.sat.roundToInt()}%",
                style = MaterialTheme.typography.labelSmall,
                color = tokens.textSecondary,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = "Double-tap wheel to center",
                style = MaterialTheme.typography.labelSmall,
                color = tokens.textTertiary,
            )
            if (wheel.sat > 0.5f) {
                Text(
                    text = "Reset Tint",
                    style = MaterialTheme.typography.labelMedium,
                    color = tokens.accent,
                    modifier = Modifier
                        .padding(top = 4.dp)
                        .clickable {
                            performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
                            onWheelChange(wheel.copy(hue = 0f, sat = 0f))
                            onCommit()
                        },
                )
            }
        }
    }
}
