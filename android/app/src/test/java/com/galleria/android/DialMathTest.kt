package com.galleria.android

import com.galleria.android.ui.darkroom.DialHapticEvent
import com.galleria.android.ui.darkroom.DialMath
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DialMathTest {

    @Test
    fun crossingDefaultSlowlyTriggersZeroDetentSnap() {
        val res = DialMath.computeDialStep(
            prevValue = -1.5f,
            rawNextValue = 0.6f,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            totalTicks = 80,
            prevTickIndex = 39,
            dragSpeedPx = 4f,
        )
        assertEquals(0f, res.value, 0.001f)
        assertEquals(DialHapticEvent.ZERO_DETENT, res.hapticEvent)
    }

    @Test
    fun advancingAcrossTickTriggersTickHapticOnce() {
        val step1 = DialMath.computeDialStep(
            prevValue = 10f,
            rawNextValue = 13f,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            totalTicks = 80,
            prevTickIndex = 44,
            dragSpeedPx = 6f,
        )
        assertEquals(DialHapticEvent.TICK, step1.hapticEvent)

        val step2 = DialMath.computeDialStep(
            prevValue = step1.value,
            rawNextValue = step1.value + 0.1f,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            totalTicks = 80,
            prevTickIndex = step1.tickIndex,
            dragSpeedPx = 2f,
        )
        assertEquals(DialHapticEvent.NONE, step2.hapticEvent)
    }

    @Test
    fun hittingMinOrMaxFiresBoundaryOnce() {
        val hitMax = DialMath.computeDialStep(
            prevValue = 98f,
            rawNextValue = 105f,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            totalTicks = 80,
            prevTickIndex = 79,
            dragSpeedPx = 10f,
        )
        assertEquals(100f, hitMax.value, 0.001f)
        assertEquals(DialHapticEvent.BOUNDARY, hitMax.hapticEvent)

        val stayingAtMax = DialMath.computeDialStep(
            prevValue = 100f,
            rawNextValue = 104f,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            totalTicks = 80,
            prevTickIndex = hitMax.tickIndex,
            dragSpeedPx = 5f,
        )
        assertEquals(DialHapticEvent.NONE, stayingAtMax.hapticEvent)
    }

    @Test
    fun tickFalloffPeaksAtCenterAndFadesAtEdges() {
        val center = DialMath.computeTickFalloff(0f, 200f)
        val mid = DialMath.computeTickFalloff(100f, 200f)
        val edge = DialMath.computeTickFalloff(199f, 200f)
        assertEquals(1f, center.alpha, 0.001f)
        assertEquals(1f, center.heightScale, 0.001f)
        assertTrue(mid.alpha in 0.4f..0.85f)
        assertTrue(edge.alpha < 0.05f)
    }
}
