package com.galleria.android

import com.galleria.android.ui.darkroom.DialHapticEvent
import com.galleria.android.ui.darkroom.DialMath
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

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

    @Test
    fun fastSwipeAppliesHeavyInverseVelocityDampingAndNeverRocketsToMax() {
        val slowDelta = DialMath.computeWeightedDragDelta(
            dragAmountPx = -20f,
            dragSpeedPxPerSec = 100f,
            totalRulerPx = 700f,
            span = 200f,
            totalTicks = 60,
        )
        val fastDelta = DialMath.computeWeightedDragDelta(
            dragAmountPx = -20f,
            dragSpeedPxPerSec = 2400f,
            totalRulerPx = 700f,
            span = 200f,
            totalTicks = 60,
        )
        // Moving fast must resist and move MUCH slower per pixel than deliberate slow drags
        assertTrue("Fast drag must be heavily damped relative to slow drag", fastDelta < slowDelta * 0.35f)
        assertTrue("Fast drag must stay positive for leftward swipe", fastDelta > 0f)

        // Even an extreme single-frame 500px swipe is capped <= 1.5 ticks (<= 5.0 out of 200 span)
        val extremeDelta = DialMath.computeWeightedDragDelta(
            dragAmountPx = -500f,
            dragSpeedPxPerSec = 5000f,
            totalRulerPx = 700f,
            span = 200f,
            totalTicks = 60,
        )
        val tickSpan = 200f / 60f
        assertTrue("Extreme swipe frame must never exceed 1.5 ticks", extremeDelta <= tickSpan * 1.51f)
    }

    @Test
    fun weightedFlingVelocityCapsGlideDistanceToGentleFewTicks() {
        val friction = 7.2f
        val vHard = DialMath.computeWeightedFlingVelocity(
            vxPxPerSec = -8000f,
            span = 200f,
            totalTicks = 60,
            frictionMultiplier = friction,
        )
        val approxGlideDistance = abs(vHard) / (4.2f * friction)
        val tickSpan = 200f / 60f
        assertTrue("Hard flick glide must stay gently capped under 5 ticks", approxGlideDistance <= tickSpan * 5f)
        assertTrue("Hard flick must still have tactile momentum > 2 ticks", approxGlideDistance >= tickSpan * 2f)
    }

    @Test
    fun snapToTickLocksOntoExactDiscreteTicksAndDefault() {
        val snappedHome = DialMath.snapToTick(0.8f, -100f, 100f, 0f, 60)
        assertEquals(0f, snappedHome, 0.001f)

        val snappedTick = DialMath.snapToTick(11.1f, -100f, 100f, 0f, 100)
        assertEquals(12f, snappedTick, 0.001f)
    }
}
