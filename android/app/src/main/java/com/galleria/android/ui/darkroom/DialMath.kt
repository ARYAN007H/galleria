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

    /**
     * Weighted mechanical flywheel drag transfer ("viscous precision dial"):
     * - Slow, deliberate thumb slides (`speed <= 180 px/s`) track 1:1 for effortless fine tuning.
     * - Faster swipes engage progressive inverse velocity damping (`gain -> 0.14`) and cap single-event
     *   travel to at most `1.5` ticks, so fast pushes glide slowly with heavy optical resistance
     *   and never rocket to min/max or ruin the photograph.
     */
    fun computeWeightedDragDelta(
        dragAmountPx: Float,
        dragSpeedPxPerSec: Float,
        totalRulerPx: Float,
        span: Float,
        totalTicks: Int,
    ): Float {
        if (dragAmountPx == 0f || totalRulerPx <= 1f || span <= 0f) return 0f
        val safeTicks = totalTicks.coerceAtLeast(10)
        val speed = abs(dragSpeedPxPerSec)
        val gain = if (speed <= 180f) {
            1f
        } else {
            val excess = (speed - 180f) / 240f
            (1f / (1f + excess.pow(1.35f))).coerceIn(0.14f, 1f)
        }
        val rawDelta = (-dragAmountPx / totalRulerPx) * span * gain
        val tickSpan = span / safeTicks
        val maxFrameDelta = tickSpan * 1.5f
        return rawDelta.coerceIn(-maxFrameDelta, maxFrameDelta)
    }

    /**
     * Heavy flywheel launch velocity on finger release:
     * Smoothly saturates via `tanh` so a quick flick carries pleasant mechanical momentum for
     * ~2 to 4.5 ticks and settles cleanly onto an exact tick, never slamming into min/max.
     */
    fun computeWeightedFlingVelocity(
        vxPxPerSec: Float,
        span: Float,
        totalTicks: Int,
        frictionMultiplier: Float = 7.2f,
    ): Float {
        val absV = abs(vxPxPerSec)
        if (absV < 240f || span <= 0f) return 0f
        val safeTicks = totalTicks.coerceAtLeast(10)
        val tickSpan = span / safeTicks
        // Compose exponentialDecay distance is approx |v0| / (4.2 * frictionMultiplier)
        val normalizedPush = tanh(((absV - 240f) / 1100f).toDouble()).toFloat()
        val targetGlideTicks = 1.1f + normalizedPush * 3.4f // capped softly at ~4.5 ticks max
        val magnitude = targetGlideTicks * tickSpan * (4.2f * frictionMultiplier.coerceAtLeast(1f))
        return -sign(vxPxPerSec) * magnitude
    }

    /**
     * Snaps a continuous wheel value cleanly onto its nearest discrete tick (or `defaultValue`
     * when sitting right on the home tick).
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
        if (abs(clamped - defaultValue) <= tickSpan * 0.55f) {
            return defaultValue
        }
        val tickIndex = floor(((clamped - min) / span).coerceIn(0f, 1f) * ticks + 0.5f)
            .toInt()
            .coerceIn(0, ticks)
        return (min + (tickIndex.toFloat() / ticks) * span).coerceIn(min, max)
    }

    /**
     * Converts a continuous drag value change into a clamped value with:
     * - Gentle magnetic snap onto `defaultValue` when moving slowly across zero/home
     * - Optional discrete tick snapping for crisp mechanical detent feel on every tick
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
            abs(dragSpeedPx) < 12f

        var snapped = false
        if (crossedDefault || slowlyEnteredSnap) {
            if (abs(dragSpeedPx) < 18f) {
                next = defaultValue
                snapped = true
            }
        }

        val norm = ((next - min) / span).coerceIn(0f, 1f)
        val tickIndex = floor(norm * ticks + 0.5f).toInt().coerceIn(0, ticks)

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
