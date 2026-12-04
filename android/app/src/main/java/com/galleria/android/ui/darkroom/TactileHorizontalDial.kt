package com.galleria.android.ui.darkroom

import android.os.Build
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.exponentialDecay
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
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
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaTokens
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToInt

/**
 * Triggers selective, mechanical hardware haptics designed exclusively for precision dials
 * and snap detents (crisp CLOCK_TICK notches + distinct zero/boundary detent).
 */
internal fun performDialHaptic(view: View, event: DialHapticEvent) {
    when (event) {
        DialHapticEvent.NONE -> Unit
        DialHapticEvent.TICK -> {
            view.performHapticFeedback(
                HapticFeedbackConstants.CLOCK_TICK,
                HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING,
            )
        }
        DialHapticEvent.ZERO_DETENT -> {
            val constant = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                HapticFeedbackConstants.CONFIRM
            } else {
                HapticFeedbackConstants.CONTEXT_CLICK
            }
            view.performHapticFeedback(constant, HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING)
        }
        DialHapticEvent.BOUNDARY -> {
            val constant = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                HapticFeedbackConstants.REJECT
            } else {
                HapticFeedbackConstants.CONTEXT_CLICK
            }
            view.performHapticFeedback(constant, HapticFeedbackConstants.FLAG_IGNORE_GLOBAL_SETTING)
        }
    }
}

/**
 * Snapseed-inspired live scrubbing readout broadcast from any active `TactileHorizontalDial`
 * to the top-center floating HUD over the photograph canvas.
 */
data class DialHudState(
    val active: Boolean = false,
    val label: String = "",
    val formattedValue: String = "",
    val progress: Float = 0.5f,
    val defaultProgress: Float = 0.5f,
)

val LocalDialHudReporter = compositionLocalOf<(DialHudState) -> Unit> { {} }

/**
 * Apple Photos × Leica mechanical Horizontal Precision Dial Picker.
 *
 * - Weighted flywheel drag with inverse velocity damping: deliberate drags track 1:1,
 *   while fast swipes engage viscous mechanical weight so values never rocket to min/max.
 * - Snaps crisply onto discrete ticks with `CLOCK_TICK` haptics + magnetic home detent.
 * - Gentle, capped momentum glide on quick thumb flicks that settles cleanly onto an exact tick.
 * - Broadcasts live scrubbing HUD state via `LocalDialHudReporter` so your thumb never hides values.
 * - Double-tap dial or tap value pill to spring cleanly back to `defaultValue`.
 */
@Composable
fun TactileHorizontalDial(
    label: String,
    value: Float,
    min: Float,
    max: Float,
    defaultValue: Float = 0f,
    totalTicks: Int = 60,
    majorTickEvery: Int = 5,
    valueFormatter: (Float) -> String,
    onValueChange: (Float) -> Unit,
    onValueChangeFinished: () -> Unit,
    tokens: GalleriaTokens,
    gradientColors: List<Color>? = null,
    onDraggingChange: ((Boolean) -> Unit)? = null,
    compactHeader: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    val hudReporter = LocalDialHudReporter.current
    val span = (max - min).coerceAtLeast(0.0001f)
    val safeTicks = totalTicks.coerceAtLeast(20)
    val defaultNorm = ((defaultValue - min) / span).coerceIn(0f, 1f)

    val latestValue by rememberUpdatedState(value)
    val latestFormatter by rememberUpdatedState(valueFormatter)
    val latestHudReporter by rememberUpdatedState(hudReporter)
    val latestOnChange by rememberUpdatedState(onValueChange)
    val latestOnFinish by rememberUpdatedState(onValueChangeFinished)
    val latestOnDragging by rememberUpdatedState(onDraggingChange)

    var widthPx by remember { mutableFloatStateOf(1f) }
    var isDragging by remember { mutableStateOf(false) }
    var flingJob by remember { mutableStateOf<Job?>(null) }
    // Continuous internal wheel position preserves sub-tick motion while emitted values snap crisply
    var rawWheelValue by remember(label, min, max) { mutableFloatStateOf(value) }
    var lastEventUptimeMs by remember { mutableLongStateOf(0L) }

    val initialTick = remember(label, min, max) {
        floor((((value - min) / span).coerceIn(0f, 1f)) * safeTicks + 0.5f).toInt()
    }
    var lastTickIndex by remember(label, min, max) { mutableIntStateOf(initialTick) }

    fun reportHud(active: Boolean, v: Float) {
        latestHudReporter(
            DialHudState(
                active = active,
                label = label,
                formattedValue = latestFormatter(v),
                progress = ((v - min) / span).coerceIn(0f, 1f),
                defaultProgress = defaultNorm,
            ),
        )
    }

    // Keep wheel & tick index aligned when external changes occur (e.g. Undo / Auto Enhance / Preset)
    LaunchedEffect(value, label) {
        if (!isDragging) {
            rawWheelValue = value
            lastTickIndex = floor((((value - min) / span).coerceIn(0f, 1f)) * safeTicks + 0.5f).toInt()
        }
    }

    val isModified = abs(value - defaultValue) > span * 0.004f

    val badgeBg by animateColorAsState(
        targetValue = when {
            isDragging -> tokens.accent
            isModified -> tokens.accentSubtle
            else -> tokens.bgSurface
        },
        animationSpec = tween(140),
        label = "dialBadgeBg",
    )
    val badgeFg by animateColorAsState(
        targetValue = when {
            isDragging -> tokens.accentOn
            isModified -> tokens.accent
            else -> tokens.textSecondary
        },
        animationSpec = tween(140),
        label = "dialBadgeFg",
    )
    val needleWidth by animateDpAsState(
        targetValue = if (isDragging) 3.2.dp else 2.5.dp,
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "dialNeedleWidth",
    )

    fun animateResetToDefault() {
        flingJob?.cancel()
        performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
        flingJob = scope.launch {
            val anim = Animatable(latestValue)
            anim.animateTo(
                targetValue = defaultValue,
                animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessMedium),
            ) {
                latestOnChange(this.value)
            }
            latestOnChange(defaultValue)
            latestOnFinish()
        }
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        // Header row: Label + live tabular readout / tap-to-reset pill
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 4.dp, vertical = if (compactHeader) 2.dp else 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                if (isModified) {
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(tokens.accent),
                    )
                }
                Text(
                    text = label,
                    style = MaterialTheme.typography.titleSmall.copy(
                        fontWeight = if (isDragging || isModified) FontWeight.SemiBold else FontWeight.Medium,
                    ),
                    color = if (isDragging || isModified) tokens.textPrimary else tokens.textSecondary,
                )
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                if (isModified && !isDragging) {
                    Text(
                        text = "Reset",
                        style = MaterialTheme.typography.labelSmall,
                        color = tokens.textTertiary,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { animateResetToDefault() }
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                    )
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(badgeBg)
                        .border(
                            width = 1.dp,
                            color = if (isDragging) tokens.accent else tokens.borderSubtle,
                            shape = RoundedCornerShape(10.dp),
                        )
                        .clickable(enabled = isModified) { animateResetToDefault() }
                        .padding(horizontal = 10.dp, vertical = 3.dp),
                ) {
                    Text(
                        text = valueFormatter(value),
                        style = MaterialTheme.typography.labelMedium.copy(
                            fontFamily = GalleriaMonoFont,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.SemiBold,
                        ),
                        color = badgeFg,
                    )
                }
            }
        }

        // Tactile Horizontal Dial Surface
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(58.dp)
                .clip(RoundedCornerShape(16.dp))
                .background(tokens.bgSurface.copy(alpha = if (tokens.isDark) 0.55f else 0.72f))
                .border(
                    width = 1.dp,
                    color = if (isDragging) tokens.accent.copy(alpha = 0.45f) else tokens.borderSubtle,
                    shape = RoundedCornerShape(16.dp),
                )
                .onSizeChanged { widthPx = it.width.toFloat().coerceAtLeast(1f) }
                .pointerInput(label, min, max, defaultValue) {
                    detectTapGestures(
                        onDoubleTap = {
                            if (abs(latestValue - defaultValue) > span * 0.002f) {
                                animateResetToDefault()
                            }
                        },
                    )
                }
                .pointerInput(label, min, max, defaultValue) {
                    val velocityTracker = VelocityTracker()
                    detectHorizontalDragGestures(
                        onDragStart = {
                            flingJob?.cancel()
                            velocityTracker.resetTracking()
                            rawWheelValue = latestValue
                            lastEventUptimeMs = 0L
                            isDragging = true
                            latestOnDragging?.invoke(true)
                            reportHud(true, latestValue)
                        },
                        onHorizontalDrag = { change, dragAmount ->
                            change.consume()
                            val nowMs = change.uptimeMillis
                            val dtSec = if (lastEventUptimeMs > 0L) {
                                ((nowMs - lastEventUptimeMs).coerceIn(4L, 80L)) / 1000f
                            } else {
                                1f / 60f
                            }
                            lastEventUptimeMs = nowMs
                            velocityTracker.addPosition(nowMs, change.position)

                            // Instantaneous finger speed drives viscous flywheel damping:
                            // Slow deliberate moves = 1:1 precision; fast swipes = heavy resistance!
                            val instantSpeedPxPerSec = abs(dragAmount) / dtSec
                            val tickSpacingPx = 11.5.dp.toPx()
                            val totalRulerPx = safeTicks * tickSpacingPx
                            val deltaVal = DialMath.computeWeightedDragDelta(
                                dragAmountPx = dragAmount,
                                dragSpeedPxPerSec = instantSpeedPxPerSec,
                                totalRulerPx = totalRulerPx,
                                span = span,
                                totalTicks = safeTicks,
                            )

                            rawWheelValue = (rawWheelValue + deltaVal).coerceIn(min, max)
                            val prev = latestValue
                            val step = DialMath.computeDialStep(
                                prevValue = prev,
                                rawNextValue = rawWheelValue,
                                min = min,
                                max = max,
                                defaultValue = defaultValue,
                                totalTicks = safeTicks,
                                prevTickIndex = lastTickIndex,
                                dragSpeedPx = dragAmount,
                                snapToTicks = true,
                            )
                            if (step.hapticEvent == DialHapticEvent.ZERO_DETENT) {
                                rawWheelValue = defaultValue
                            }
                            if (step.tickIndex != lastTickIndex || step.hapticEvent != DialHapticEvent.NONE) {
                                lastTickIndex = step.tickIndex
                                performDialHaptic(view, step.hapticEvent)
                            }
                            if (abs(step.value - prev) > span * 0.0001f) {
                                latestOnChange(step.value)
                            }
                            reportHud(true, step.value)
                        },
                        onDragEnd = {
                            val vx = velocityTracker.calculateVelocity().x
                            val friction = 7.2f
                            val weightedVelocity = DialMath.computeWeightedFlingVelocity(
                                vxPxPerSec = vx,
                                span = span,
                                totalTicks = safeTicks,
                                frictionMultiplier = friction,
                            )

                            if (abs(weightedVelocity) > 0.001f) {
                                // Weighted flywheel momentum glide (~2..4.5 ticks max) -> settles on exact tick
                                flingJob = scope.launch {
                                    val decay = exponentialDecay<Float>(frictionMultiplier = friction)
                                    val anim = Animatable(latestValue)
                                    anim.updateBounds(lowerBound = min, upperBound = max)
                                    try {
                                        anim.animateDecay(weightedVelocity, decay) {
                                            val prev = latestValue
                                            val snapped = DialMath.snapToTick(
                                                value = this.value,
                                                min = min,
                                                max = max,
                                                defaultValue = defaultValue,
                                                totalTicks = safeTicks,
                                            )
                                            val norm = ((snapped - min) / span).coerceIn(0f, 1f)
                                            val tick = floor(norm * safeTicks + 0.5f).toInt().coerceIn(0, safeTicks)
                                            if (tick != lastTickIndex) {
                                                lastTickIndex = tick
                                                val ev = if (abs(snapped - defaultValue) <= span * 0.0005f) {
                                                    DialHapticEvent.ZERO_DETENT
                                                } else {
                                                    DialHapticEvent.TICK
                                                }
                                                performDialHaptic(view, ev)
                                            }
                                            if (abs(snapped - prev) > span * 0.0002f) {
                                                latestOnChange(snapped)
                                                reportHud(true, snapped)
                                            }
                                        }
                                        val finalSnapped = DialMath.snapToTick(
                                            value = anim.value,
                                            min = min,
                                            max = max,
                                            defaultValue = defaultValue,
                                            totalTicks = safeTicks,
                                        )
                                        rawWheelValue = finalSnapped
                                        latestOnChange(finalSnapped)
                                    } finally {
                                        isDragging = false
                                        latestOnDragging?.invoke(false)
                                        reportHud(false, latestValue)
                                        latestOnFinish()
                                    }
                                }
                            } else {
                                val settled = DialMath.snapToTick(
                                    value = latestValue,
                                    min = min,
                                    max = max,
                                    defaultValue = defaultValue,
                                    totalTicks = safeTicks,
                                )
                                rawWheelValue = settled
                                latestOnChange(settled)
                                isDragging = false
                                latestOnDragging?.invoke(false)
                                reportHud(false, settled)
                                latestOnFinish()
                            }
                        },
                        onDragCancel = {
                            flingJob?.cancel()
                            isDragging = false
                            latestOnDragging?.invoke(false)
                            reportHud(false, latestValue)
                            latestOnFinish()
                        },
                    )
                },
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                if (size.width <= 18.dp.toPx() || size.height <= 4f) return@Canvas
                val centerX = size.width / 2f
                val halfW = (size.width / 2f).coerceAtLeast(1f)
                val centerY = size.height * 0.54f
                val tickSpacing = 11.5.dp.toPx()
                val totalRulerPx = safeTicks * tickSpacing

                val valNorm = ((value - min) / span).coerceIn(0f, 1f)
                val defNorm = ((defaultValue - min) / span).coerceIn(0f, 1f)
                val valOffsetPx = valNorm * totalRulerPx
                val defOffsetPx = defNorm * totalRulerPx

                // Optional subtle color spectrum bar along bottom of dial
                if (gradientColors != null && gradientColors.size >= 2) {
                    val barH = 3.5.dp.toPx()
                    val barY = size.height - barH - 4.dp.toPx()
                    val padX = 16.dp.toPx()
                    drawRoundRect(
                        brush = Brush.horizontalGradient(
                            colors = gradientColors,
                            startX = padX,
                            endX = size.width - padX,
                        ),
                        topLeft = Offset(padX, barY),
                        size = Size((size.width - padX * 2f).coerceAtLeast(1f), barH),
                        cornerRadius = CornerRadius(barH / 2f, barH / 2f),
                        alpha = if (tokens.isDark) 0.72f else 0.82f,
                    )
                }

                // Draw graduated ruler ticks with 3D cylindrical falloff
                val baseInk = if (tokens.isDark) Color.White else Color(0xFF1A1E28)
                val minActiveX = minOf(defOffsetPx, valOffsetPx)
                val maxActiveX = maxOf(defOffsetPx, valOffsetPx)

                for (i in 0..safeTicks) {
                    val tickPosPx = i * tickSpacing
                    val dx = tickPosPx - valOffsetPx
                    if (abs(dx) > halfW + tickSpacing) continue

                    val screenX = centerX + dx
                    val visual = DialMath.computeTickFalloff(dx, halfW)
                    if (visual.alpha <= 0.02f) continue

                    val isDefaultTick = abs(tickPosPx - defOffsetPx) < tickSpacing * 0.45f
                    val isMajor = i % majorTickEvery == 0 || isDefaultTick
                    val inActiveSpan = tickPosPx >= minActiveX - 1f && tickPosPx <= maxActiveX + 1f && isModified

                    val baseHalfH = when {
                        isDefaultTick -> 12.5.dp.toPx()
                        isMajor -> 10.5.dp.toPx()
                        else -> 5.5.dp.toPx()
                    }
                    val halfH = baseHalfH * visual.heightScale

                    val tickColor = when {
                        inActiveSpan -> tokens.accent.copy(alpha = (if (isMajor) 0.95f else 0.68f) * visual.alpha)
                        isDefaultTick -> baseInk.copy(alpha = 0.75f * visual.alpha)
                        isMajor -> baseInk.copy(alpha = (if (tokens.isDark) 0.44f else 0.40f) * visual.alpha)
                        else -> baseInk.copy(alpha = (if (tokens.isDark) 0.22f else 0.20f) * visual.alpha)
                    }

                    drawLine(
                        color = tickColor,
                        start = Offset(screenX, centerY - halfH),
                        end = Offset(screenX, centerY + halfH),
                        strokeWidth = if (isMajor) 1.8.dp.toPx() else 1.15.dp.toPx(),
                        cap = StrokeCap.Round,
                    )

                    // Home / Default marker dot gliding above the default tick
                    if (isDefaultTick) {
                        drawCircle(
                            color = (if (isModified) tokens.accent else baseInk).copy(alpha = 0.85f * visual.alpha),
                            radius = 2.4.dp.toPx(),
                            center = Offset(screenX, 8.dp.toPx()),
                        )
                    }
                }

                // Active span hairline rail connecting default tick to center needle
                if (isModified) {
                    val defScreenX = (centerX + (defOffsetPx - valOffsetPx)).coerceIn(8.dp.toPx(), size.width - 8.dp.toPx())
                    val railStart = minOf(defScreenX, centerX)
                    val railW = abs(centerX - defScreenX)
                    if (railW > 1f) {
                        drawRoundRect(
                            color = tokens.accent.copy(alpha = 0.26f),
                            topLeft = Offset(railStart, centerY - 2.dp.toPx()),
                            size = Size(railW, 4.dp.toPx()),
                            cornerRadius = CornerRadius(2.dp.toPx(), 2.dp.toPx()),
                        )
                    }
                }

                // Fixed Center Precision Indicator Needle
                val needleColor = if (isDragging || isModified) tokens.accent else baseInk
                val needleTop = centerY - 17.5.dp.toPx()
                val needleBottom = centerY + 17.5.dp.toPx()
                if (isDragging) {
                    drawLine(
                        color = tokens.accent.copy(alpha = 0.22f),
                        start = Offset(centerX, needleTop - 2.dp.toPx()),
                        end = Offset(centerX, needleBottom + 2.dp.toPx()),
                        strokeWidth = 9.dp.toPx(),
                        cap = StrokeCap.Round,
                    )
                }
                drawLine(
                    color = needleColor,
                    start = Offset(centerX, needleTop),
                    end = Offset(centerX, needleBottom),
                    strokeWidth = needleWidth.toPx(),
                    cap = StrokeCap.Round,
                )
            }
        }
    }
}

/** Descriptor for one parameter inside the Apple Photos-style circular parameter carousel. */
data class DialParameterItem(
    val id: String,
    val label: String,
    val icon: ImageVector,
    val value: Float,
    val min: Float,
    val max: Float,
    val defaultValue: Float = 0f,
    val shortValue: String,
    val fullFormatter: (Float) -> String,
    val totalTicks: Int = 60,
    val majorTickEvery: Int = 5,
    val gradientColors: List<Color>? = null,
)

/**
 * Horizontal Apple Photos-style circular parameter selector strip with live bipolar/unipolar
 * progress arcs around each tool icon. Eliminates accidental vertical-scroll fighting!
 */
@Composable
fun DialParameterCarousel(
    items: List<DialParameterItem>,
    selectedId: String,
    tokens: GalleriaTokens,
    onSelect: (DialParameterItem) -> Unit,
    modifier: Modifier = Modifier,
) {
    val listState = rememberLazyListState()
    val selectedIdx = items.indexOfFirst { it.id == selectedId }.coerceAtLeast(0)

    LaunchedEffect(selectedIdx) {
        if (items.isNotEmpty()) {
            val visible = listState.layoutInfo.visibleItemsInfo
            val isFullyVisible = visible.any { it.index == selectedIdx && it.offset >= 0 }
            if (!isFullyVisible) {
                listState.animateScrollToItem((selectedIdx - 1).coerceAtLeast(0))
            }
        }
    }

    LazyRow(
        state = listState,
        modifier = modifier.fillMaxWidth(),
        contentPadding = PaddingValues(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        itemsIndexed(items, key = { _, item -> item.id }) { _, item ->
            val selected = item.id == selectedId
            val span = (item.max - item.min).coerceAtLeast(0.0001f)
            val isModified = abs(item.value - item.defaultValue) > span * 0.004f
            val isBipolar = item.defaultValue > item.min + span * 0.05f &&
                item.defaultValue < item.max - span * 0.05f

            val progressSweep by animateFloatAsState(
                targetValue = if (isBipolar) {
                    val halfSpan = maxOf(item.max - item.defaultValue, item.defaultValue - item.min).coerceAtLeast(0.0001f)
                    ((item.value - item.defaultValue) / halfSpan).coerceIn(-1f, 1f) * 320f
                } else {
                    ((item.value - item.min) / span).coerceIn(0f, 1f) * 340f
                },
                animationSpec = tween(110),
                label = "paramArc",
            )
            val circleBg by animateColorAsState(
                targetValue = when {
                    selected -> tokens.accentSubtle
                    else -> tokens.bgSurface.copy(alpha = if (tokens.isDark) 0.72f else 0.88f)
                },
                animationSpec = tween(150),
                label = "paramBg",
            )
            val iconTint by animateColorAsState(
                targetValue = when {
                    selected -> tokens.accent
                    isModified -> tokens.textPrimary
                    else -> tokens.textSecondary
                },
                animationSpec = tween(150),
                label = "paramIcon",
            )

            Column(
                modifier = Modifier
                    .width(62.dp)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) { onSelect(item) },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .background(circleBg),
                    contentAlignment = Alignment.Center,
                ) {
                    // Circular border track + live progress arc
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        val strokeW = if (selected) 2.4.dp.toPx() else 1.7.dp.toPx()
                        val inset = strokeW / 2f + 1.dp.toPx()
                        val arcSize = Size(size.width - inset * 2f, size.height - inset * 2f)
                        val topLeft = Offset(inset, inset)

                        drawArc(
                            color = if (selected) tokens.accent.copy(alpha = 0.25f) else tokens.borderDefault,
                            startAngle = 0f,
                            sweepAngle = 360f,
                            useCenter = false,
                            topLeft = topLeft,
                            size = arcSize,
                            style = Stroke(width = strokeW),
                        )
                        if (isModified && abs(progressSweep) > 2f) {
                            drawArc(
                                color = tokens.accent,
                                startAngle = -90f,
                                sweepAngle = progressSweep,
                                useCenter = false,
                                topLeft = topLeft,
                                size = arcSize,
                                style = Stroke(width = strokeW + 0.5.dp.toPx(), cap = StrokeCap.Round),
                            )
                        }
                    }

                    if (isModified && !selected) {
                        Text(
                            text = item.shortValue,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontFamily = GalleriaMonoFont,
                                fontSize = 10.sp,
                                fontWeight = FontWeight.Bold,
                            ),
                            color = tokens.accent,
                            maxLines = 1,
                        )
                    } else {
                        Icon(
                            imageVector = item.icon,
                            contentDescription = item.label,
                            tint = iconTint,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }

                Text(
                    text = item.label,
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontSize = 10.sp,
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    ),
                    color = when {
                        selected -> tokens.accent
                        isModified -> tokens.textPrimary
                        else -> tokens.textSecondary
                    },
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
