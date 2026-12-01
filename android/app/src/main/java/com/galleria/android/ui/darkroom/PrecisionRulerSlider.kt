package com.galleria.android.ui.darkroom

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import com.galleria.android.ui.theme.DarkroomTokens
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Thumb-first tactile precision scrubber ruler:
 * - Single-finger horizontal drag with fine photographic control
 * - Haptic detent when crossing the default value (e.g., 0 or 6500K)
 * - Double-tap anywhere on the ruler to reset cleanly to default
 */
@Composable
fun PrecisionRulerSlider(
    label: String,
    value: Float,
    minValue: Float,
    maxValue: Float,
    defaultValue: Float = 0f,
    valueFormatter: (Float) -> String,
    onValueChange: (Float) -> Unit,
    onDragFinished: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val haptic = LocalHapticFeedback.current
    val currentVal by rememberUpdatedState(value)
    val onChangeRef by rememberUpdatedState(onValueChange)
    val onFinishRef by rememberUpdatedState(onDragFinished)
    var lastHapticStep by remember(label) { mutableFloatStateOf(value) }

    val range = (maxValue - minValue).coerceAtLeast(0.0001f)
    val isModified = abs(value - defaultValue) > range * 0.003f

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.titleSmall,
                    color = if (isModified) DarkroomTokens.textPrimary else DarkroomTokens.textSecondary,
                )
                if (isModified) {
                    Text(
                        text = "• double-tap to reset",
                        style = MaterialTheme.typography.labelSmall,
                        color = DarkroomTokens.textTertiary,
                    )
                }
            }
            Text(
                text = valueFormatter(value),
                style = MaterialTheme.typography.labelMedium,
                color = if (isModified) DarkroomTokens.accent else DarkroomTokens.textSecondary,
            )
        }

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(54.dp)
                .pointerInput(label, minValue, maxValue, defaultValue) {
                    detectTapGestures(
                        onDoubleTap = {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            onChangeRef(defaultValue)
                            onFinishRef()
                        },
                    )
                }
                .pointerInput(label, minValue, maxValue, defaultValue) {
                    detectHorizontalDragGestures(
                        onHorizontalDrag = { change, dragAmount ->
                            change.consume()
                            val delta = (dragAmount / size.width.coerceAtLeast(1)) * range * 0.85f
                            var next = (currentVal + delta).coerceIn(minValue, maxValue)
                            // Gentle magnetic snap near default value
                            if (abs(next - defaultValue) < range * 0.012f && abs(currentVal - defaultValue) >= range * 0.012f) {
                                next = defaultValue
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                lastHapticStep = next
                            } else if (abs(next - lastHapticStep) >= range / 40f) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                lastHapticStep = next
                            }
                            onChangeRef(next)
                        },
                        onDragEnd = { onFinishRef() },
                        onDragCancel = { onFinishRef() },
                    )
                },
        ) {
            Canvas(modifier = Modifier.matchParentSize()) {
                val centerY = size.height / 2f
                val norm = ((value - minValue) / range).coerceIn(0f, 1f)
                val defaultNorm = ((defaultValue - minValue) / range).coerceIn(0f, 1f)
                val thumbX = norm * size.width
                val defaultX = defaultNorm * size.width

                val tickCount = 41
                for (i in 0 until tickCount) {
                    val f = i.toFloat() / (tickCount - 1)
                    val x = f * size.width
                    val isMajor = i % 5 == 0
                    val halfH = if (isMajor) 12.dp.toPx() else 6.5.dp.toPx()
                    val distToActive = abs(x - thumbX)
                    val betweenDefaultAndValue =
                        (x in minOf(defaultX, thumbX)..maxOf(defaultX, thumbX))
                    val tickColor = when {
                        betweenDefaultAndValue -> DarkroomTokens.accent.copy(alpha = if (isMajor) 0.92f else 0.55f)
                        distToActive < 22.dp.toPx() -> Color.White.copy(alpha = 0.65f)
                        else -> Color.White.copy(alpha = if (isMajor) 0.28f else 0.14f)
                    }
                    drawLine(
                        color = tickColor,
                        start = Offset(x, centerY - halfH),
                        end = Offset(x, centerY + halfH),
                        strokeWidth = if (isMajor) 2.dp.toPx() else 1.2.dp.toPx(),
                        cap = StrokeCap.Round,
                    )
                }

                // Default notch dot above ruler
                drawCircle(
                    color = Color.White.copy(alpha = 0.5f),
                    radius = 2.5.dp.toPx(),
                    center = Offset(defaultX, 6.dp.toPx()),
                )

                // Active precision needle
                drawLine(
                    color = if (isModified) DarkroomTokens.accent else Color.White,
                    start = Offset(thumbX, centerY - 17.dp.toPx()),
                    end = Offset(thumbX, centerY + 17.dp.toPx()),
                    strokeWidth = 3.dp.toPx(),
                    cap = StrokeCap.Round,
                )
            }
        }
    }
}

fun formatSignedInt(v: Float): String {
    val i = v.roundToInt()
    return if (i > 0) "+$i" else i.toString()
}

fun formatEv(v: Float): String {
    val sign = if (v > 0.005f) "+" else ""
    return String.format(java.util.Locale.US, "%s%.2f EV", sign, v)
}

fun formatKelvin(v: Float): String = "${v.roundToInt()} K"
