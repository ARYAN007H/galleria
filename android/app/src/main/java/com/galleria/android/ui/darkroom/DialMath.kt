package com.galleria.android.ui.darkroom

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.pow
import kotlin.math.sign
import kotlin.math.tanh

enum class DialHapticEvent {
    NONE,
    TICK,
    ZERO_DETENT,
    BOUNDARY,
}

data class DialStepResult(
    val value: Float,
    val tickIndex: Int,
    val hapticEvent: DialHapticEvent,
)

data class TickVisual(
    val alpha: Float,
    val heightScale: Float,
)

object DialMath {

    /** Natural rotary friction for smooth ball-bearing camera-lens focus/aperture ring coasting. */
    const val RING_FLING_FRICTION = 3.2f

    /**
     * Precision camera-lens metal ring drag transfer:
     * - Deliberate thumb slides (`speed <= 380 px/s`) track pure 1:1 with the knurled ruler so
     *   every tick moves pixel-for-pixel beneath your thumb with zero lag or stickiness.
     * - Brisk swipes (`speed > 380 px/s`) smoothly ramp responsiveness up to `1.65x` via `tanh`
     *   so you can sweep rapidly across wide ranges without fighting sluggish damping.
     */
    fun computeCameraRingDragDelta(
        dragAmountPx: Float,
        dragSpeedPxPerSec: Float,
        totalRulerPx: Float,
        span: Float,
    ): Float {
        if (dragAmountPx == 0f || totalRulerPx <= 1f || span <= 0f) return 0f
        val speed = abs(dragSpeedPxPerSec)
        val gain = if (speed <= 380f) {
            1.0f
        } else {
            val fastFactor = tanh(((speed - 380f) / 1450f).toDouble()).toFloat()
            1.0f + fastFactor * 0.65f
        }
        return (-dragAmountPx / totalRulerPx) * span * gain
    }

    /**
     * Smooth rotary flywheel momentum on finger release:
     * - Gentle lifts (`|vx| < 160 px/s`) stop cleanly right where you released.
     * - Flicks carry fluid ball-bearing inertia proportional to release velocity, smoothly
     *   coasting ~3 ticks on a soft flick up to ~18-24 ticks on a fast spin, clicking cleanly
     *   past each tick before easing onto an exact detent.
     */
    fun computeCameraRingFlingVelocity(
        vxPxPerSec: Float,
        totalRulerPx: Float,
        span: Float,
        totalTicks: Int,
        frictionMultiplier: Float = RING_FLING_FRICTION,
    ): Float {
        val absV = abs(vxPxPerSec)
        if (absV < 160f || totalRulerPx <= 1f || span <= 0f) return 0f
        val safeTicks = totalTicks.coerceAtLeast(10)
        val safeFriction = frictionMultiplier.coerceAtLeast(1f)
        val tickSpan = span / safeTicks

        // Compose exponentialDecay distance is approx |v0| / (4.2 * frictionMultiplier).
        // Scale release velocity for responsive metal-ring glide and apply a soft physical ceiling
        // (~36% of dial span, 14..26 ticks) so spins feel lively yet always controllable.
        val rawValueVel = (-vxPxPerSec / totalRulerPx) * span * 2.35f
        val maxGlideTicks = (safeTicks * 0.36f).coerceIn(14f, 26f)
        val maxVel = maxGlideTicks * tickSpan * (4.2f * safeFriction)
        return maxVel * tanh((rawValueVel / maxVel).toDouble()).toFloat()
    }

    /**
     * Maps any value onto its discrete tick index `[0..totalTicks]`.
     */
    fun tickIndexForValue(
        value: Float,
        min: Float,
        max: Float,
        totalTicks: Int,
    ): Int {
        val span = (max - min).coerceAtLeast(0.0001f)
        val ticks = totalTicks.coerceAtLeast(10)
        val norm = ((value - min) / span).coerceIn(0f, 1f)
        return floor(norm * ticks + 0.5f).toInt().coerceIn(0, ticks)
    }

    /**
     * Snaps a continuous wheel value cleanly onto its nearest discrete tick (or `defaultValue`
     * when resting close to the home tick).
     */
    fun snapToTick(
        value: Float,
        min: Float,
        max: Float,
        defaultValue: Float,
        totalTicks: Int,
    ): Float {
        val span = (max - min).coerceAtLeast(0.0001f)
        val ticks = totalTicks.coerceAtLeast(10)
        val clamped = value.coerceIn(min, max)
        val tickSpan = span / ticks
        if (abs(clamped - defaultValue) <= tickSpan * 0.42f) {
            return defaultValue
        }
        val tickIndex = tickIndexForValue(clamped, min, max, ticks)
        return (min + (tickIndex.toFloat() / ticks) * span).coerceIn(min, max)
    }

    /**
     * Evaluates one continuous ring step and produces:
     * - Clamped value (with gentle magnetic snap onto `defaultValue` when passing slowly over home)
     * - Exact discrete `tickIndex`
     * - Distinct `TICK`, `ZERO_DETENT`, and `BOUNDARY` events without duplicate firing
     */
    fun computeDialStep(
        prevValue: Float,
        rawNextValue: Float,
        min: Float,
        max: Float,
        defaultValue: Float,
        totalTicks: Int,
        prevTickIndex: Int,
        dragSpeedPx: Float,
        snapToTicks: Boolean = false,
    ): DialStepResult {
        val span = (max - min).coerceAtLeast(0.0001f)
        val ticks = totalTicks.coerceAtLeast(10)
        var next = rawNextValue.coerceIn(min, max)

        val snapZone = span * 0.011f
        val crossedDefault = (prevValue - defaultValue) * (next - defaultValue) <= 0f &&
            abs(prevValue - defaultValue) > span * 0.001f
        val slowlyEnteredSnap = abs(next - defaultValue) <= snapZone &&
            abs(prevValue - defaultValue) > snapZone &&
            abs(dragSpeedPx) < 10f

        var snapped = false
        if (crossedDefault || slowlyEnteredSnap) {
            if (abs(dragSpeedPx) < 16f) {
                next = defaultValue
                snapped = true
            }
        }

        val tickIndex = tickIndexForValue(next, min, max, ticks)

        if (snapToTicks && !snapped) {
            next = snapToTick(next, min, max, defaultValue, ticks)
            if (abs(next - defaultValue) <= span * 0.0005f && abs(prevValue - defaultValue) > span * 0.001f) {
                snapped = true
            }
        }

        val hitBoundary = (next <= min + span * 0.0005f && prevValue > min + span * 0.0005f) ||
            (next >= max - span * 0.0005f && prevValue < max - span * 0.0005f)

        val event = when {
            snapped -> DialHapticEvent.ZERO_DETENT
            hitBoundary -> DialHapticEvent.BOUNDARY
            tickIndex != prevTickIndex -> DialHapticEvent.TICK
            else -> DialHapticEvent.NONE
        }
        return DialStepResult(value = next, tickIndex = tickIndex, hapticEvent = event)
    }

    /**
     * Computes cylindrical perspective falloff for a ruler tick at `offsetFromCenterPx`
     * within a dial viewport of half-width `halfWidthPx`.
     */
    fun computeTickFalloff(offsetFromCenterPx: Float, halfWidthPx: Float): TickVisual {
        if (halfWidthPx <= 1f) return TickVisual(1f, 1f)
        val t = (abs(offsetFromCenterPx) / halfWidthPx).coerceIn(0f, 1f)
        if (t >= 0.99f) return TickVisual(0f, 0.55f)
        val angle = t * (PI.toFloat() * 0.5f)
        val c = cos(angle).coerceIn(0f, 1f)
        val alpha = c.pow(1.25f)
        val heightScale = 0.62f + 0.38f * c
        return TickVisual(alpha = alpha, heightScale = heightScale)
    }
}
