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
import androidx.compose.ui.unit.dp
import com.galleria.android.data.model.DevPoint
import com.galleria.android.data.model.DevWheel
import com.galleria.android.engine.HistogramData
import com.galleria.android.ui.theme.DarkroomTokens
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

@Composable
fun LiveRgbHistogram(
    histogram: HistogramData,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .width(126.dp)
            .height(52.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(Color.Black.copy(alpha = 0.56f))
            .border(1.dp, Color.White.copy(alpha = 0.14f), RoundedCornerShape(10.dp))
            .padding(horizontal = 6.dp, vertical = 5.dp),
    ) {
        Canvas(modifier = Modifier.matchParentSize()) {
            val bins = histogram.l.size.coerceAtLeast(1)
            val maxVal = max(
                max(histogram.r.maxOrNull() ?: 1, histogram.g.maxOrNull() ?: 1),
                max(histogram.b.maxOrNull() ?: 1, histogram.l.maxOrNull() ?: 1),
            ).coerceAtLeast(1).toFloat()

            fun drawChannel(values: IntArray, color: Color) {
                val path = Path().apply {
                    moveTo(0f, size.height)
                    for (i in 0 until bins) {
                        val x = (i.toFloat() / (bins - 1).coerceAtLeast(1)) * size.width
                        val y = size.height - ((values[i] / maxVal).coerceIn(0f, 1f) * size.height)
                        lineTo(x, y)
                    }
                    lineTo(size.width, size.height)
                    close()
                }
                drawPath(path, color)
            }

            drawChannel(histogram.r, Color(0x70FF5C5C))
            drawChannel(histogram.g, Color(0x7058E07E))
            drawChannel(histogram.b, Color(0x705EA6FF))
            drawChannel(histogram.l, Color(0x55FFFFFF))
        }
    }
}

@Composable
fun TouchToneCurveEditor(
    points: List<DevPoint>,
    accentColor: Color,
    onPointsChange: (List<DevPoint>) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var activeIndex by remember { mutableIntStateOf(-1) }
    val sorted = remember(points) { points.sortedBy { it.x } }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(146.dp)
            .padding(horizontal = 20.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(DarkroomTokens.bgSurface)
            .border(1.dp, DarkroomTokens.borderSubtle, RoundedCornerShape(14.dp))
            .pointerInput(sorted) {
                detectTapGestures(
                    onTap = { pos ->
                        val nx = (pos.x / size.width).coerceIn(0.03f, 0.97f)
                        val ny = (1f - pos.y / size.height).coerceIn(0f, 1f)
                        if (sorted.size < 8 && sorted.none { kotlin.math.abs(it.x - nx) < 0.06f }) {
                            onPointsChange((sorted + DevPoint(nx, ny)).sortedBy { it.x })
                            onCommit()
                        }
                    },
                    onDoubleTap = { pos ->
                        val nx = pos.x / size.width
                        val ny = 1f - pos.y / size.height
                        val hit = sorted.indexOfFirst {
                            hypot(it.x - nx, it.y - ny) < 0.09f
                        }
                        if (hit in 1 until sorted.lastIndex) {
                            onPointsChange(sorted.filterIndexed { i, _ -> i != hit })
                            onCommit()
                        }
                    },
                )
            }
            .pointerInput(sorted) {
                detectDragGestures(
                    onDragStart = { pos ->
                        val nx = pos.x / size.width
                        val ny = 1f - pos.y / size.height
                        activeIndex = sorted.indices.minByOrNull { i ->
                            hypot(sorted[i].x - nx, sorted[i].y - ny)
                        } ?: -1
                    },
                    onDrag = { change, _ ->
                        change.consume()
                        val idx = activeIndex
                        if (idx in sorted.indices) {
                            val nx = (change.position.x / size.width).coerceIn(0f, 1f)
                            val ny = (1f - change.position.y / size.height).coerceIn(0f, 1f)
                            val updated = sorted.toMutableList()
                            val clampedX = when (idx) {
                                0 -> 0f
                                sorted.lastIndex -> 1f
                                else -> nx.coerceIn(sorted[idx - 1].x + 0.03f, sorted[idx + 1].x - 0.03f)
                            }
                            updated[idx] = DevPoint(clampedX, ny)
                            onPointsChange(updated)
                        }
                    },
                    onDragEnd = {
                        activeIndex = -1
                        onCommit()
                    },
                    onDragCancel = {
                        activeIndex = -1
                        onCommit()
                    },
                )
            },
    ) {
        Canvas(modifier = Modifier.matchParentSize()) {
            // Subtle 4x4 grid + diagonal identity line
            for (i in 1..3) {
                val gx = size.width * (i / 4f)
                val gy = size.height * (i / 4f)
                drawLine(Color.White.copy(alpha = 0.07f), Offset(gx, 0f), Offset(gx, size.height), 1.dp.toPx())
                drawLine(Color.White.copy(alpha = 0.07f), Offset(0f, gy), Offset(size.width, gy), 1.dp.toPx())
            }
            drawLine(
                color = Color.White.copy(alpha = 0.14f),
                start = Offset(0f, size.height),
                end = Offset(size.width, 0f),
                strokeWidth = 1.dp.toPx(),
            )

            // Smooth curve path
            val path = Path()
            for (step in 0..64) {
                val x = step / 64f
                val y = sampleCurve(sorted, x)
                val px = x * size.width
                val py = (1f - y) * size.height
                if (step == 0) path.moveTo(px, py) else path.lineTo(px, py)
            }
            drawPath(path, color = accentColor, style = Stroke(width = 2.4.dp.toPx(), cap = StrokeCap.Round))

            // Control handles
            sorted.forEachIndexed { idx, pt ->
                val cx = pt.x * size.width
                val cy = (1f - pt.y) * size.height
                drawCircle(
                    color = if (idx == activeIndex) accentColor else Color.White,
                    radius = if (idx == activeIndex) 6.5.dp.toPx() else 5.dp.toPx(),
                    center = Offset(cx, cy),
                )
                drawCircle(
                    color = DarkroomTokens.bgBase,
                    radius = 2.5.dp.toPx(),
                    center = Offset(cx, cy),
                )
            }
        }
    }
}

@Composable
fun ColorGradingWheelControl(
    label: String,
    wheel: DevWheel,
    onWheelChange: (DevWheel) -> Unit,
    onCommit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        Box(
            modifier = Modifier
                .size(116.dp)
                .clip(CircleShape)
                .border(1.dp, DarkroomTokens.borderDefault, CircleShape)
                .pointerInput(wheel) {
                    detectTapGestures(
                        onDoubleTap = {
                            onWheelChange(DevWheel(0f, 0f, 0f))
                            onCommit()
                        },
                    )
                }
                .pointerInput(wheel) {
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
                            onWheelChange(wheel.copy(hue = deg, sat = dist * 100f))
                        },
                        onDragEnd = onCommit,
                        onDragCancel = onCommit,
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
                        listOf(DarkroomTokens.bgSurface, Color.Transparent),
                    ),
                )
                val r = (size.minDimension / 2f) * (wheel.sat / 100f).coerceIn(0f, 1f)
                val rad = Math.toRadians(wheel.hue.toDouble())
                val hx = size.width / 2f + cos(rad).toFloat() * r
                val hy = size.height / 2f + sin(rad).toFloat() * r
                drawCircle(Color.White, radius = 7.dp.toPx(), center = Offset(hx, hy))
                drawCircle(DarkroomTokens.bgBase, radius = 3.5.dp.toPx(), center = Offset(hx, hy))
            }
        }

        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(text = label, style = MaterialTheme.typography.titleSmall, color = DarkroomTokens.textPrimary)
            Text(
                text = "Hue ${wheel.hue.roundToInt()}° · Sat ${wheel.sat.roundToInt()}%",
                style = MaterialTheme.typography.labelSmall,
                color = DarkroomTokens.textSecondary,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = "Double-tap wheel to reset",
                style = MaterialTheme.typography.labelSmall,
                color = DarkroomTokens.textTertiary,
            )
            if (wheel.sat > 0.5f) {
                Text(
                    text = "Reset Wheel",
                    style = MaterialTheme.typography.labelMedium,
                    color = DarkroomTokens.accent,
                    modifier = Modifier
                        .padding(top = 4.dp)
                        .clickable {
                            onWheelChange(DevWheel())
                            onCommit()
                        },
                )
            }
        }
    }
}

private fun sampleCurve(sorted: List<DevPoint>, x: Float): Float {
    if (sorted.size < 2) return x
    if (x <= sorted.first().x) return sorted.first().y
    if (x >= sorted.last().x) return sorted.last().y
    var seg = 0
    while (seg < sorted.size - 2 && x > sorted[seg + 1].x) seg++
    val p0 = sorted[seg]
    val p1 = sorted[seg + 1]
    val span = (p1.x - p0.x).coerceAtLeast(0.0001f)
    val t = ((x - p0.x) / span).coerceIn(0f, 1f)
    val s = t * t * (3f - 2f * t)
    return (p0.y + (p1.y - p0.y) * s).coerceIn(0f, 1f)
}
