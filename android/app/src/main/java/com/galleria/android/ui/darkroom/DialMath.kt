package com.galleria.android.ui.darkroom

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.pow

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
     * Converts a continuous drag value change into a clamped value with:
     * - Gentle magnetic snap onto `defaultValue` when moving slowly across zero/home
     * - Discrete tick index tracking for crisp mechanical `CLOCK_TICK` haptics
     * - Distinct `ZERO_DETENT` and `BOUNDARY` events without duplicate firing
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
