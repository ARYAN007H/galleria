package com.galleria.android

import com.galleria.android.ui.darkroom.DialHapticEvent
import com.galleria.android.ui.darkroom.DialMath
import com.galleria.android.ui.darkroom.TactileWaveforms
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
    fun cameraRingTracksOneToOneWhenSlowAndAcceleratesSmoothlyWhenFast() {
        val slowDelta = DialMath.computeCameraRingDragDelta(
            dragAmountPx = -20f,
            dragSpeedPxPerSec = 150f,
            totalRulerPx = 2000f,
            span = 200f,
        )
        val fastDelta = DialMath.computeCameraRingDragDelta(
            dragAmountPx = -20f,
            dragSpeedPxPerSec = 2400f,
            totalRulerPx = 2000f,
            span = 200f,
        )
        // Slow deliberate move is exact 1:1 (-(-20) / 2000 * 200 = 2.0)
        assertEquals(2.0f, slowDelta, 0.001f)
        // Fast swipe responds smoothly faster (never sluggishly damped below 1:1!)
        assertTrue("Fast swipe must accelerate smoothly above 1:1", fastDelta > slowDelta * 1.3f)
        assertTrue("Fast swipe gain remains well-controlled <= 1.7x", fastDelta <= slowDelta * 1.7f)
    }

    @Test
    fun cameraRingFlingHasSmoothRotaryMomentumScalingWithVelocity() {
        val friction = DialMath.RING_FLING_FRICTION
        val vGentle = DialMath.computeCameraRingFlingVelocity(
            vxPxPerSec = -650f,
            totalRulerPx = 2070f,
            span = 200f,
            totalTicks = 60,
            frictionMultiplier = friction,
        )
        val vFast = DialMath.computeCameraRingFlingVelocity(
            vxPxPerSec = -4500f,
            totalRulerPx = 2070f,
            span = 200f,
            totalTicks = 60,
            frictionMultiplier = friction,
        )
        val tickSpan = 200f / 60f
        val gentleTicks = (abs(vGentle) / (4.2f * friction)) / tickSpan
        val fastTicks = (abs(vFast) / (4.2f * friction)) / tickSpan

        assertTrue("Gentle flick should glide ~2-6 ticks (was $gentleTicks)", gentleTicks in 2f..6f)
        assertTrue("Fast flick should carry lively momentum > 12 ticks (was $fastTicks)", fastTicks >= 12f)
        assertTrue("Fast flick remains softly bounded <= 24 ticks (was $fastTicks)", fastTicks <= 24f)

        // Sub-threshold deliberate release has zero unintended drift
        val vStop = DialMath.computeCameraRingFlingVelocity(
            vxPxPerSec = -90f,
            totalRulerPx = 2070f,
            span = 200f,
            totalTicks = 60,
            frictionMultiplier = friction,
        )
        assertEquals(0f, vStop, 0.0001f)
    }

    @Test
    fun snapToTickLocksOntoExactDiscreteTicksAndAllowsOneTickAwayFromZero() {
        val snappedHome = DialMath.snapToTick(0.6f, -100f, 100f, 0f, 60)
        assertEquals(0f, snappedHome, 0.001f)

        // Moving 1 degree on a -45..+45 Straighten dial (90 ticks -> 1 deg/tick) must NOT snap back to 0!
        val oneDeg = DialMath.snapToTick(1.0f, -45f, 45f, 0f, 90)
        assertEquals(1.0f, oneDeg, 0.001f)

        val snappedTick = DialMath.snapToTick(11.1f, -100f, 100f, 0f, 100)
        assertEquals(12f, snappedTick, 0.001f)
    }

    @Test
    fun tactileClickWaveformsHaveDryCrispTransientAndSafe32MsWavBuffer() {
        val tickPcm = TactileWaveforms.buildPcm16(DialHapticEvent.TICK)
        val detentPcm = TactileWaveforms.buildPcm16(DialHapticEvent.ZERO_DETENT)
        val boundaryPcm = TactileWaveforms.buildPcm16(DialHapticEvent.BOUNDARY)
        val nonePcm = TactileWaveforms.buildPcm16(DialHapticEvent.NONE)

        assertEquals(0, nonePcm.size)
        assertTrue("Tick buffer must be >= 32ms for OEM decoders", tickPcm.size >= TactileWaveforms.MIN_WAV_SAMPLES)
        assertTrue("Detent buffer must be >= 32ms for OEM decoders", detentPcm.size >= TactileWaveforms.MIN_WAV_SAMPLES)
        assertTrue("Boundary buffer must be >= 32ms for OEM decoders", boundaryPcm.size >= TactileWaveforms.MIN_WAV_SAMPLES)

        val tickLastNonZero = tickPcm.indexOfLast { it.toInt() != 0 }
        val detentLastNonZero = detentPcm.indexOfLast { it.toInt() != 0 }
        assertTrue("Tick active click must stay ultra-short (< 6ms)", tickLastNonZero in 120..288)
        assertTrue("Detent click must be slightly richer than tick", detentLastNonZero > tickLastNonZero)
        assertTrue("Tick must have audible crisp impulse peak", tickPcm.take(200).maxOf { abs(it.toInt()) } > 2000)
        assertTrue("Tick tail after 8ms must be pure digital silence", tickPcm.drop(384).all { it == 0.toShort() })
        assertTrue("Detent tail after 8ms must be pure digital silence", detentPcm.drop(384).all { it == 0.toShort() })

        val wav = TactileWaveforms.encodeWav(tickPcm)
        assertEquals(44 + tickPcm.size * 2, wav.size)
        assertEquals('R'.code.toByte(), wav[0])
        assertEquals('I'.code.toByte(), wav[1])
        assertEquals('F'.code.toByte(), wav[2])
        assertEquals('F'.code.toByte(), wav[3])
        assertEquals('W'.code.toByte(), wav[8])
        assertEquals('A'.code.toByte(), wav[9])
        assertEquals('V'.code.toByte(), wav[10])
        assertEquals('E'.code.toByte(), wav[11])
    }
}
