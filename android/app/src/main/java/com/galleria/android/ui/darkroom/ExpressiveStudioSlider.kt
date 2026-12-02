package com.galleria.android.ui.darkroom

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.galleria.android.ui.theme.DarkroomTokens
import com.galleria.android.ui.theme.GalleriaMonoFont
import kotlin.math.abs

/**
 * Scroll-friendly, Apple Photos × Material 3 Expressive studio slider.
 *
 * - Designed to stack cleanly inside a vertically scrollable editing panel so 4–5 parameters are
 *   visible and tweakable simultaneously without tab-hunting.
 * - Uses horizontal drag locking so vertical scrolling never fights slider adjustments.
 * - Supports bipolar center-origin fill, live color-spectrum gradient tracks (Temp/Tint/HSL),
 *   zero-detent haptic feedback, and tap-badge or double-tap-track reset.
 */
@Composable
fun ExpressiveStudioSlider(
    label: String,
    value: Float,
    min: Float,
    max: Float,
    defaultValue: Float = 0f,
    valueFormatter: (Float) -> String,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit,
    gradientColors: List<Color>? = null,
    modifier: Modifier = Modifier,
) {
    val haptic = LocalHapticFeedback.current
    val span = (max - min).coerceAtLeast(0.0001f)
    val latestValue by rememberUpdatedState(value)
    val latestOnChange by rememberUpdatedState(onValueChange)
    val latestOnFinish by rememberUpdatedState(onValueChangeFinished)

    var trackWidthPx by remember { mutableFloatStateOf(1f) }
    var isDragging by remember { mutableStateOf(false) }

    val isModified = abs(value - defaultValue) > span * 0.004f
    val isBipolar = defaultValue > min + span * 0.05f && defaultValue < max - span * 0.05f

    val thumbRadius by animateDpAsState(
        targetValue = if (isDragging) 9.5.dp else 7.5.dp,
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "sliderThumbRadius",
    )
    val badgeBg by animateColorAsState(
        targetValue = when {
            isDragging -> DarkroomTokens.accent
            isModified -> DarkroomTokens.accentSubtle
            else -> DarkroomTokens.bgSurface
        },
        label = "sliderBadgeBg",
    )
    val badgeFg by animateColorAsState(
        targetValue = when {
            isDragging -> DarkroomTokens.accentOn
            isModified -> DarkroomTokens.accent
            else -> DarkroomTokens.textSecondary
        },
        label = "sliderBadgeFg",
    )

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 18.dp, vertical = 4.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (isModified) {
                    Box(
                        modifier = Modifier
                            .size(5.dp)
                            .clip(CircleShape)
                            .background(DarkroomTokens.accent),
                    )
                    Spacer(Modifier.width(7.dp))
                }
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelMedium.copy(
                        fontWeight = if (isDragging || isModified) FontWeight.SemiBold else FontWeight.Medium,
                    ),
                    color = if (isDragging || isModified) DarkroomTokens.textPrimary else DarkroomTokens.textSecondary,
                )
            }

            // Tap value pill to reset instantly to default
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(10.dp))
                    .background(badgeBg)
                    .clickable(enabled = isModified) {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        latestOnChange(defaultValue)
                        latestOnFinish()
                    }
                    .padding(horizontal = 8.dp, vertical = 2.dp),
            ) {
                Text(
                    text = valueFormatter(value),
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontFamily = GalleriaMonoFont,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium,
                    ),
                    color = badgeFg,
                )
            }
        }

        Spacer(Modifier.height(2.dp))

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(34.dp)
                .onSizeChanged { trackWidthPx = it.width.toFloat().coerceAtLeast(1f) }
                .pointerInput(min, max, defaultValue) {
                    detectTapGestures(
                        onTap = { pos ->
                            val pad = 10.dp.toPx()
                            val usable = (trackWidthPx - pad * 2f).coerceAtLeast(1f)
                            val frac = ((pos.x - pad) / usable).coerceIn(0f, 1f)
                            var next = min + frac * span
                            if (abs(next - defaultValue) < span * 0.025f) {
                                next = defaultValue
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            latestOnChange(next)
                            latestOnFinish()
                        },
                        onDoubleTap = {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            latestOnChange(defaultValue)
                            latestOnFinish()
                        },
                    )
                }
                .pointerInput(min, max, defaultValue) {
                    detectHorizontalDragGestures(
                        onDragStart = {
                            isDragging = true
                        },
                        onHorizontalDrag = { change, dragAmount ->
                            change.consume()
                            val pad = 10.dp.toPx()
                            val usable = (trackWidthPx - pad * 2f).coerceAtLeast(1f)
                            val deltaVal = (dragAmount / usable) * span
                            val prev = latestValue
                            var next = (prev + deltaVal).coerceIn(min, max)
                            val crossedDefault = (prev - defaultValue) * (next - defaultValue) <= 0f &&
                                abs(prev - defaultValue) > span * 0.002f
                            if (crossedDefault) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            if (abs(next - defaultValue) < span * 0.012f && abs(dragAmount) < 4f) {
                                next = defaultValue
                            }
                            latestOnChange(next)
                        },
                        onDragEnd = {
                            isDragging = false
                            latestOnFinish()
                        },
                        onDragCancel = {
                            isDragging = false
                            latestOnFinish()
                        },
                    )
                },
            contentAlignment = Alignment.Center,
        ) {
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(26.dp),
            ) {
                val pad = 10.dp.toPx()
                val usableW = (size.width - pad * 2f).coerceAtLeast(1f)
                val centerY = size.height / 2f
                val trackH = if (gradientColors != null) 6.dp.toPx() else 5.dp.toPx()
                val corner = CornerRadius(trackH / 2f, trackH / 2f)

                // Base track
                if (gradientColors != null && gradientColors.size >= 2) {
                    drawRoundRect(
                        brush = Brush.horizontalGradient(
                            colors = gradientColors,
                            startX = pad,
                            endX = pad + usableW,
                        ),
                        topLeft = Offset(pad, centerY - trackH / 2f),
                        size = Size(usableW, trackH),
                        cornerRadius = corner,
                        alpha = 0.85f,
                    )
                } else {
                    drawRoundRect(
                        color = Color.White.copy(alpha = 0.13f),
                        topLeft = Offset(pad, centerY - trackH / 2f),
                        size = Size(usableW, trackH),
                        cornerRadius = corner,
                    )
                }

                val valueFrac = ((value - min) / span).coerceIn(0f, 1f)
                val defaultFrac = ((defaultValue - min) / span).coerceIn(0f, 1f)
                val thumbX = pad + valueFrac * usableW
                val defaultX = pad + defaultFrac * usableW

                // Active fill (from center for bipolar sliders, from left for unipolar)
                if (gradientColors == null) {
                    val startX = if (isBipolar) minOf(defaultX, thumbX) else pad
                    val fillW = if (isBipolar) abs(thumbX - defaultX) else (thumbX - pad)
                    if (fillW > 1f) {
                        drawRoundRect(
                            color = if (isDragging) DarkroomTokens.accent else DarkroomTokens.accent.copy(alpha = 0.88f),
                            topLeft = Offset(startX, centerY - trackH / 2f),
                            size = Size(fillW, trackH),
                            cornerRadius = corner,
                        )
                    }
                }

                // Subtle zero/default detent notch on bipolar tracks
                if (isBipolar) {
                    drawCircle(
                        color = Color.White.copy(alpha = 0.55f),
                        radius = 2.dp.toPx(),
                        center = Offset(defaultX, centerY),
                    )
                }

                // Luminous outer glow while dragging
                if (isDragging) {
                    drawCircle(
                        color = DarkroomTokens.accent.copy(alpha = 0.25f),
                        radius = thumbRadius.toPx() + 5.dp.toPx(),
                        center = Offset(thumbX, centerY),
                    )
                }

                // Crisp Apple/M3 thumb disc with inner ring
                drawCircle(
                    color = Color.White,
                    radius = thumbRadius.toPx(),
                    center = Offset(thumbX, centerY),
                )
                drawCircle(
                    color = if (isDragging || isModified) DarkroomTokens.accent else Color(0xFF2B303D),
                    radius = (thumbRadius.toPx() - 2.6.dp.toPx()).coerceAtLeast(2f),
                    center = Offset(thumbX, centerY),
                )
            }
        }
    }
}

@Composable
fun StudioSectionHeader(
    title: String,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = 18.dp, end = 18.dp, top = 10.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            text = title.uppercase(),
            style = MaterialTheme.typography.labelSmall.copy(
                letterSpacing = 1.1.sp,
                fontWeight = FontWeight.Bold,
            ),
            color = DarkroomTokens.textTertiary,
        )
        if (actionLabel != null && onAction != null) {
            Text(
                text = actionLabel,
                style = MaterialTheme.typography.labelSmall,
                color = DarkroomTokens.accent,
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(onClick = onAction)
                    .padding(horizontal = 6.dp, vertical = 2.dp),
            )
        }
    }
}
