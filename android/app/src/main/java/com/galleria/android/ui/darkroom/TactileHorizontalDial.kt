package com.galleria.android.ui.darkroom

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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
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
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaTokens
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs

/**
 * Isolated mutable runtime holder for [TactileHorizontalDial].
 *
 * Keeps all gesture, flywheel decay, haptic/click dispatch, and HUD reporting logic out of the
 * composable body so the generated Compose method stays tiny (< 90 DEX registers) with zero
 * nested local functions or multi-parameter pointerInput closures.
 */
@Stable
private class DialRuntimeState(
    val label: String,
    val min: Float,
    val max: Float,
    initialValue: Float,
    initialTicks: Int,
) {
    val span: Float = (max - min).coerceAtLeast(0.0001f)

    var defaultValue: Float = 0f
    var safeTicks: Int = initialTicks.coerceAtLeast(20)
    var defaultNorm: Float = 0.5f
    var latestValue: Float = initialValue.coerceIn(min, max)

    var valueFormatter: (Float) -> String = { "" }
    var onValueChange: (Float) -> Unit = {}
    var onValueChangeFinished: () -> Unit = {}
    var onDraggingChange: ((Boolean) -> Unit)? = null
    var feedbackConfig: TactileFeedbackConfig = TactileFeedbackConfig()
    var soundEngine: TactileSoundEngine? = null
    var hudController: DialHudController? = null
    var hudReporter: (DialHudState) -> Unit = {}
    var view: View? = null
    var scope: CoroutineScope? = null

    var isDragging by mutableStateOf(false)
        private set
    var isFlinging by mutableStateOf(false)
        private set

    // Decoupled continuous display value driven directly by finger/flywheel at 120fps.
    // Canvas reads ONLY this local state inside draw scope so downstream rendering never stalls it.
    var displayWheelValue by mutableFloatStateOf(initialValue.coerceIn(min, max))
        private set
    var lastEmittedValue by mutableFloatStateOf(initialValue.coerceIn(min, max))
        private set

    private var flingJob: Job? = null
    private var lastEventUptimeMs: Long = 0L
    private var lastTickIndex: Int = DialMath.tickIndexForValue(initialValue, min, max, safeTicks)

    val engaged: Boolean
        get() = isDragging || isFlinging

    fun syncParams(
        value: Float,
        defaultValue: Float,
        safeTicks: Int,
        valueFormatter: (Float) -> String,
        onValueChange: (Float) -> Unit,
        onValueChangeFinished: () -> Unit,
        onDraggingChange: ((Boolean) -> Unit)?,
        feedbackConfig: TactileFeedbackConfig,
        soundEngine: TactileSoundEngine?,
        hudController: DialHudController?,
        hudReporter: (DialHudState) -> Unit,
        view: View,
        scope: CoroutineScope,
    ) {
        this.latestValue = value.coerceIn(min, max)
        this.defaultValue = defaultValue
        this.safeTicks = safeTicks.coerceAtLeast(20)
        this.defaultNorm = ((defaultValue - min) / span).coerceIn(0f, 1f)
        this.valueFormatter = valueFormatter
        this.onValueChange = onValueChange
        this.onValueChangeFinished = onValueChangeFinished
        this.onDraggingChange = onDraggingChange
        this.feedbackConfig = feedbackConfig
        this.soundEngine = soundEngine
        this.hudController = hudController
        this.hudReporter = hudReporter
        this.view = view
        this.scope = scope
    }

    fun syncExternalValue(value: Float) {
        if (!isDragging && !isFlinging) {
            val clamped = value.coerceIn(min, max)
            displayWheelValue = clamped
            lastEmittedValue = clamped
            lastTickIndex = DialMath.tickIndexForValue(clamped, min, max, safeTicks)
        }
    }

    fun dispose() {
        flingJob?.cancel()
        flingJob = null
        if (isDragging || isFlinging) {
            isDragging = false
            isFlinging = false
            onDraggingChange?.invoke(false)
            reportHud(false, displayWheelValue)
        }
    }

    private fun fireFeedback(event: DialHapticEvent, speedNorm: Float = 0f) {
        if (event == DialHapticEvent.NONE) return
        val cfg = feedbackConfig
        view?.let { performDialHaptic(it, event, enabled = cfg.hapticsEnabled) }
        soundEngine?.play(event, speedNorm = speedNorm, enabled = cfg.soundEnabled)
    }

    private fun reportHud(active: Boolean, v: Float) {
        val next = DialHudState(
            active = active,
            label = label,
            formattedValue = valueFormatter(v),
            progress = ((v - min) / span).coerceIn(0f, 1f),
            defaultProgress = defaultNorm,
        )
        val ctrl = hudController
        if (ctrl != null) {
            if (active) ctrl.update(next) else ctrl.hide()
        } else {
            hudReporter(next)
        }
    }

    fun onDoubleTap() {
        if (abs(latestValue - defaultValue) > span * 0.002f) {
            animateResetToDefault()
        }
    }

    fun animateResetToDefault() {
        val coroutineScope = scope ?: return
        flingJob?.cancel()
        fireFeedback(DialHapticEvent.ZERO_DETENT, speedNorm = 0.2f)
        isFlinging = true
        val target = defaultValue
        flingJob = coroutineScope.launch {
            try {
                val anim = Animatable(displayWheelValue)
                anim.animateTo(
                    targetValue = target,
                    animationSpec = spring(dampingRatio = 0.86f, stiffness = Spring.StiffnessMedium),
                ) {
                    displayWheelValue = this.value
                    lastEmittedValue = this.value
                    onValueChange(this.value)
                }
                displayWheelValue = target
                lastEmittedValue = target
                lastTickIndex = DialMath.tickIndexForValue(target, min, max, safeTicks)
                onValueChange(target)
            } finally {
                isFlinging = false
                onValueChangeFinished()
            }
        }
    }

    fun onDragStart(velocityTracker: VelocityTracker) {
        val wasFlinging = isFlinging
        flingJob?.cancel()
        isFlinging = false
        velocityTracker.resetTracking()
        val startVal = if (wasFlinging) {
            displayWheelValue.coerceIn(min, max)
        } else {
            latestValue.coerceIn(min, max)
        }
        displayWheelValue = startVal
        lastEmittedValue = DialMath.snapToTick(startVal, min, max, defaultValue, safeTicks)
        lastTickIndex = DialMath.tickIndexForValue(startVal, min, max, safeTicks)
        lastEventUptimeMs = 0L
        isDragging = true
        onDraggingChange?.invoke(true)
        reportHud(true, lastEmittedValue)
    }

    fun onHorizontalDrag(
        nowMs: Long,
        position: Offset,
        dragAmount: Float,
        totalRulerPx: Float,
        velocityTracker: VelocityTracker,
    ) {
        val dtSec = if (lastEventUptimeMs > 0L) {
            ((nowMs - lastEventUptimeMs).coerceIn(4L, 64L)) / 1000f
        } else {
            1f / 120f
        }
        lastEventUptimeMs = nowMs
        velocityTracker.addPosition(nowMs, position)

        val instantSpeed = abs(dragAmount) / dtSec
        val speedNorm = (instantSpeed / 2200f).coerceIn(0f, 1f)
        val deltaVal = DialMath.computeCameraRingDragDelta(
            dragAmountPx = dragAmount,
            dragSpeedPxPerSec = instantSpeed,
            totalRulerPx = totalRulerPx,
            span = span,
        )

        val prevWheel = displayWheelValue
        val rawNext = (prevWheel + deltaVal).coerceIn(min, max)
        val step = DialMath.computeDialStep(
            prevValue = prevWheel,
            rawNextValue = rawNext,
            min = min,
            max = max,
            defaultValue = defaultValue,
            totalTicks = safeTicks,
            prevTickIndex = lastTickIndex,
            dragSpeedPx = dragAmount,
            snapToTicks = false,
        )

        displayWheelValue = step.value

        if (step.tickIndex != lastTickIndex || step.hapticEvent != DialHapticEvent.NONE) {
            lastTickIndex = step.tickIndex
            fireFeedback(step.hapticEvent, speedNorm = speedNorm)
            val emitVal = if (step.hapticEvent == DialHapticEvent.ZERO_DETENT) {
                defaultValue
            } else {
                DialMath.snapToTick(step.value, min, max, defaultValue, safeTicks)
            }
            if (abs(emitVal - lastEmittedValue) > span * 0.0001f) {
                lastEmittedValue = emitVal
                onValueChange(emitVal)
            }
            reportHud(true, emitVal)
        }
    }

    fun onDragEnd(totalRulerPx: Float, velocityTracker: VelocityTracker) {
        isDragging = false
        val coroutineScope = scope ?: run {
            onDraggingChange?.invoke(false)
            reportHud(false, displayWheelValue)
            onValueChangeFinished()
            return
        }
        val vx = velocityTracker.calculateVelocity().x
        val friction = DialMath.RING_FLING_FRICTION
        val ringVelocity = DialMath.computeCameraRingFlingVelocity(
            vxPxPerSec = vx,
            totalRulerPx = totalRulerPx,
            span = span,
            totalTicks = safeTicks,
            frictionMultiplier = friction,
        )

        flingJob = coroutineScope.launch {
            isFlinging = true
            val anim = Animatable(displayWheelValue)
            anim.updateBounds(lowerBound = min, upperBound = max)
            try {
                if (abs(ringVelocity) > 0.001f) {
                    val decay = exponentialDecay<Float>(frictionMultiplier = friction)
                    anim.animateDecay(ringVelocity, decay) {
                        val cur = this.value
                        val prevWheel = displayWheelValue
                        displayWheelValue = cur

                        val tick = DialMath.tickIndexForValue(cur, min, max, safeTicks)
                        val hitEdge = (cur <= min + span * 0.0005f && prevWheel > min + span * 0.0005f) ||
                            (cur >= max - span * 0.0005f && prevWheel < max - span * 0.0005f)

                        if (hitEdge) {
                            lastTickIndex = tick
                            fireFeedback(DialHapticEvent.BOUNDARY, speedNorm = 0.5f)
                            val edgeVal = if (cur <= min + span * 0.001f) min else max
                            if (abs(edgeVal - lastEmittedValue) > span * 0.0001f) {
                                lastEmittedValue = edgeVal
                                onValueChange(edgeVal)
                                reportHud(true, edgeVal)
                            }
                        } else if (tick != lastTickIndex) {
                            lastTickIndex = tick
                            val snapped = DialMath.snapToTick(cur, min, max, defaultValue, safeTicks)
                            val ev = if (abs(snapped - defaultValue) <= span * 0.0005f) {
                                DialHapticEvent.ZERO_DETENT
                            } else {
                                DialHapticEvent.TICK
                            }
                            val velNorm = (abs(this.velocity) / (span * 3.5f)).coerceIn(0f, 1f)
                            fireFeedback(ev, speedNorm = velNorm)
                            if (abs(snapped - lastEmittedValue) > span * 0.0001f) {
                                lastEmittedValue = snapped
                                onValueChange(snapped)
                                reportHud(true, snapped)
                            }
                        }
                    }
                }

                val finalSnapped = DialMath.snapToTick(
                    value = anim.value,
                    min = min,
                    max = max,
                    defaultValue = defaultValue,
                    totalTicks = safeTicks,
                )
                if (abs(anim.value - finalSnapped) > span * 0.0004f) {
                    anim.animateTo(
                        targetValue = finalSnapped,
                        animationSpec = spring(
                            dampingRatio = 0.9f,
                            stiffness = Spring.StiffnessMedium,
                        ),
                    ) {
                        displayWheelValue = this.value
                    }
                }
                displayWheelValue = finalSnapped
                lastTickIndex = DialMath.tickIndexForValue(finalSnapped, min, max, safeTicks)
                if (abs(finalSnapped - lastEmittedValue) > span * 0.0001f) {
                    lastEmittedValue = finalSnapped
                    onValueChange(finalSnapped)
                }
            } finally {
                isFlinging = false
                onDraggingChange?.invoke(false)
                reportHud(false, displayWheelValue)
                onValueChangeFinished()
            }
        }
    }

    fun onDragCancel() {
        flingJob?.cancel()
        isDragging = false
        isFlinging = false
        val settled = DialMath.snapToTick(displayWheelValue, min, max, defaultValue, safeTicks)
        displayWheelValue = settled
        lastEmittedValue = settled
        onValueChange(settled)
        onDraggingChange?.invoke(false)
        reportHud(false, settled)
        onValueChangeFinished()
    }
}

/**
 * 120fps Leica × Camera-Lens Mechanical Horizontal Precision Ring Dial.
 *
 * - Smooth 1:1 finger tracking for surgical micro-adjustments with progressive gearing on
 *   brisk swipes (never sluggish, never fighting fast movement).
 * - Decoupled local continuous wheel state draws the ruler Canvas at pure 120fps independent
 *   of downstream image rendering latency.
 * - Authentic ball-bearing rotary flywheel momentum on release, firing crisp synthesized
 *   mechanical "tik" clicks and subtle micro-vibrations on every tick crossed, then easing
 *   smoothly onto the nearest discrete tick mark.
 * - Honors Settings toggles for Vibrations and Click Sound automatically.
 * - Double-tap dial or tap value pill to spring cleanly back to [defaultValue].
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
    val feedbackConfig = LocalTactileFeedbackConfig.current
    val soundEngine = LocalTactileSoundEngine.current
    val hudController = LocalDialHudController.current
    val hudReporter = LocalDialHudReporter.current

    val safeTicks = totalTicks.coerceAtLeast(20)
    val state = remember(label, min, max) {
        DialRuntimeState(
            label = label,
            min = min,
            max = max,
            initialValue = value,
            initialTicks = safeTicks,
        )
    }

    state.syncParams(
        value = value,
        defaultValue = defaultValue,
        safeTicks = safeTicks,
        valueFormatter = valueFormatter,
        onValueChange = onValueChange,
        onValueChangeFinished = onValueChangeFinished,
        onDraggingChange = onDraggingChange,
        feedbackConfig = feedbackConfig,
        soundEngine = soundEngine,
        hudController = hudController,
        hudReporter = hudReporter,
        view = view,
        scope = scope,
    )

    DisposableEffect(state) {
        onDispose { state.dispose() }
    }

    LaunchedEffect(state, value) {
        state.syncExternalValue(value)
    }

    val engaged = state.engaged
    val headerDisplay = if (engaged) state.lastEmittedValue else value.coerceIn(min, max)
    val isModified = abs(headerDisplay - defaultValue) > state.span * 0.004f

    val needleWidth by animateDpAsState(
        targetValue = if (engaged) 3.2.dp else 2.4.dp,
        animationSpec = spring(stiffness = Spring.StiffnessMedium),
        label = "dialNeedleWidth",
    )

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        DialHeaderRow(
            label = label,
            formattedValue = valueFormatter(headerDisplay),
            engaged = engaged,
            isModified = isModified,
            compactHeader = compactHeader,
            tokens = tokens,
            onReset = { state.animateResetToDefault() },
        )

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(58.dp)
                .clip(RoundedCornerShape(16.dp))
                .background(tokens.bgSurface.copy(alpha = if (tokens.isDark) 0.55f else 0.72f))
                .border(
                    width = 1.dp,
                    color = if (engaged) tokens.accent.copy(alpha = 0.45f) else tokens.borderSubtle,
                    shape = RoundedCornerShape(16.dp),
                )
                .pointerInput(state) {
                    detectTapGestures(onDoubleTap = { state.onDoubleTap() })
                }
                .pointerInput(state) {
                    val velocityTracker = VelocityTracker()
                    val tickSpacingPx = 11.5.dp.toPx()
                    val totalRulerPx = state.safeTicks * tickSpacingPx

                    detectHorizontalDragGestures(
                        onDragStart = { state.onDragStart(velocityTracker) },
                        onHorizontalDrag = { change, dragAmount ->
                            change.consume()
                            state.onHorizontalDrag(
                                nowMs = change.uptimeMillis,
                                position = change.position,
                                dragAmount = dragAmount,
                                totalRulerPx = totalRulerPx,
                                velocityTracker = velocityTracker,
                            )
                        },
                        onDragEnd = { state.onDragEnd(totalRulerPx, velocityTracker) },
                        onDragCancel = { state.onDragCancel() },
                    )
                },
        ) {
            DialRulerCanvas(
                state = state,
                externalValue = value,
                defaultValue = defaultValue,
                safeTicks = safeTicks,
                majorTickEvery = majorTickEvery,
                engaged = engaged,
                needleWidth = needleWidth,
                tokens = tokens,
                gradientColors = gradientColors,
            )
        }
    }
}

@Composable
private fun DialHeaderRow(
    label: String,
    formattedValue: String,
    engaged: Boolean,
    isModified: Boolean,
    compactHeader: Boolean,
    tokens: GalleriaTokens,
    onReset: () -> Unit,
) {
    val badgeBg by animateColorAsState(
        targetValue = when {
            engaged -> tokens.accent
            isModified -> tokens.accentSubtle
            else -> tokens.bgSurface
        },
        animationSpec = tween(120),
        label = "dialBadgeBg",
    )
    val badgeFg by animateColorAsState(
        targetValue = when {
            engaged -> tokens.accentOn
            isModified -> tokens.accent
            else -> tokens.textSecondary
        },
        animationSpec = tween(120),
        label = "dialBadgeFg",
    )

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
                    fontWeight = if (engaged || isModified) FontWeight.SemiBold else FontWeight.Medium,
                ),
                color = if (engaged || isModified) tokens.textPrimary else tokens.textSecondary,
            )
        }

        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (isModified && !engaged) {
                Text(
                    text = "Reset",
                    style = MaterialTheme.typography.labelSmall,
                    color = tokens.textTertiary,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(onClick = onReset)
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(10.dp))
                    .background(badgeBg)
                    .border(
                        width = 1.dp,
                        color = if (engaged) tokens.accent else tokens.borderSubtle,
                        shape = RoundedCornerShape(10.dp),
                    )
                    .clickable(enabled = isModified && !engaged, onClick = onReset)
                    .padding(horizontal = 10.dp, vertical = 3.dp),
            ) {
                Text(
                    text = formattedValue,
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
}

@Composable
private fun DialRulerCanvas(
    state: DialRuntimeState,
    externalValue: Float,
    defaultValue: Float,
    safeTicks: Int,
    majorTickEvery: Int,
    engaged: Boolean,
    needleWidth: Dp,
    tokens: GalleriaTokens,
    gradientColors: List<Color>?,
) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        if (size.width <= 18.dp.toPx() || size.height <= 4f) return@Canvas
        val centerX = size.width / 2f
        val halfW = (size.width / 2f).coerceAtLeast(1f)
        val centerY = size.height * 0.54f
        val tickSpacing = 11.5.dp.toPx()
        val totalRulerPx = safeTicks * tickSpacing

        // Read local continuous displayWheelValue directly inside draw phase for 120fps!
        val currentVal = if (state.engaged) state.displayWheelValue else externalValue
        val valNorm = ((currentVal - state.min) / state.span).coerceIn(0f, 1f)
        val defNorm = ((defaultValue - state.min) / state.span).coerceIn(0f, 1f)
        val valOffsetPx = valNorm * totalRulerPx
        val defOffsetPx = defNorm * totalRulerPx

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

        val baseInk = if (tokens.isDark) Color.White else Color(0xFF1A1E28)
        val minActiveX = minOf(defOffsetPx, valOffsetPx)
        val maxActiveX = maxOf(defOffsetPx, valOffsetPx)
        val valModified = abs(currentVal - defaultValue) > state.span * 0.004f

        for (i in 0..safeTicks) {
            val tickPosPx = i * tickSpacing
            val dx = tickPosPx - valOffsetPx
            if (abs(dx) > halfW + tickSpacing) continue

            val screenX = centerX + dx
            val visual = DialMath.computeTickFalloff(dx, halfW)
            if (visual.alpha <= 0.02f) continue

            val isDefaultTick = abs(tickPosPx - defOffsetPx) < tickSpacing * 0.45f
            val isMajor = i % majorTickEvery == 0 || isDefaultTick
            val inActiveSpan = tickPosPx >= minActiveX - 1f && tickPosPx <= maxActiveX + 1f && valModified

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

            if (isDefaultTick) {
                drawCircle(
                    color = (if (valModified) tokens.accent else baseInk).copy(alpha = 0.85f * visual.alpha),
                    radius = 2.4.dp.toPx(),
                    center = Offset(screenX, 8.dp.toPx()),
                )
            }
        }

        if (valModified) {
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

        val needleColor = if (engaged || valModified) tokens.accent else baseInk
        val needleTop = centerY - 17.5.dp.toPx()
        val needleBottom = centerY + 17.5.dp.toPx()
        if (engaged) {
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
        horizontalArrangement = Arrangement.spacedBy(8.dp),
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
                animationSpec = tween(100),
                label = "paramArc",
            )
            val circleBg by animateColorAsState(
                targetValue = when {
                    selected -> tokens.accentSubtle
                    else -> tokens.bgSurface.copy(alpha = if (tokens.isDark) 0.72f else 0.88f)
                },
                animationSpec = tween(130),
                label = "paramBg",
            )
            val iconTint by animateColorAsState(
                targetValue = when {
                    selected -> tokens.accent
                    isModified -> tokens.textPrimary
                    else -> tokens.textSecondary
                },
                animationSpec = tween(130),
                label = "paramIcon",
            )

            Column(
                modifier = Modifier
                    .width(70.dp)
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
