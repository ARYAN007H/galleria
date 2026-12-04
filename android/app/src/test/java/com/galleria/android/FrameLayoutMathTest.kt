package com.galleria.android

import com.galleria.android.engine.FrameAspect
import com.galleria.android.engine.FrameConfig
import com.galleria.android.engine.FrameLayoutMath
import com.galleria.android.engine.FrameTemplate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FrameLayoutMathTest {

    @Test
    fun allEightTemplatesProduceValidBoundedGeometry() {
        for (template in FrameTemplate.entries) {
            val geom = FrameLayoutMath.computeGeometry(
                photoWidth = 4000,
                photoHeight = 3000,
                config = FrameConfig(template = template),
                outputLongEdge = 2000,
            )
            assertTrue("Width positive for $template", geom.canvasWidth > 0)
            assertTrue("Height positive for $template", geom.canvasHeight > 0)
            assertTrue("Photo left >= 0 for $template", geom.photoLeft >= 0f)
            assertTrue("Photo top >= 0 for $template", geom.photoTop >= 0f)
            assertTrue("Photo right <= width for $template", geom.photoRight <= geom.canvasWidth + 0.5f)
            assertTrue("Photo bottom <= height for $template", geom.photoBottom <= geom.canvasHeight + 0.5f)
        }
    }

    @Test
    fun aspectRatioLocksRespected() {
        val square = FrameLayoutMath.computeGeometry(
            photoWidth = 4000,
            photoHeight = 2000,
            config = FrameConfig(aspect = FrameAspect.SQUARE_1_1),
            outputLongEdge = 1500,
        )
        assertEquals(square.canvasWidth, square.canvasHeight)

        val portrait = FrameLayoutMath.computeGeometry(
            photoWidth = 4000,
            photoHeight = 3000,
            config = FrameConfig(aspect = FrameAspect.PORTRAIT_4_5),
            outputLongEdge = 1500,
        )
        assertEquals(0.8f, portrait.canvasWidth.toFloat() / portrait.canvasHeight.toFloat(), 0.01f)
    }

    @Test
    fun watermarkMagneticSnapLocksToCenterWithinThreshold() {
        val snapped = FrameLayoutMath.snapWatermarkPosition(0.515f, 0.49f)
        assertTrue(snapped.snappedCenterX)
        assertTrue(snapped.snappedCenterY)
        assertEquals(0.5f, snapped.x, 0.0001f)
        assertEquals(0.5f, snapped.y, 0.0001f)

        val free = FrameLayoutMath.snapWatermarkPosition(0.22f, 0.84f)
        assertFalse(free.snappedCenterX)
        assertFalse(free.snappedCenterY)
        assertEquals(0.22f, free.x, 0.0001f)
    }

    @Test
    fun borderWidthAndBottomChinScalingAdjustMarginsPredictably() {
        val narrow = FrameLayoutMath.computeGeometry(
            photoWidth = 4000,
            photoHeight = 3000,
            config = FrameConfig(
                template = FrameTemplate.LEICA_MINIMAL,
                paddingScale = 0.25f,
                bottomChinScale = 0.4f,
            ),
            outputLongEdge = 2000,
        )
        val wide = FrameLayoutMath.computeGeometry(
            photoWidth = 4000,
            photoHeight = 3000,
            config = FrameConfig(
                template = FrameTemplate.LEICA_MINIMAL,
                paddingScale = 1.8f,
                bottomChinScale = 1.8f,
            ),
            outputLongEdge = 2000,
        )
        assertTrue("Wider border should increase left margin", wide.photoLeft > narrow.photoLeft)
        assertTrue("Wider border should increase top margin", wide.photoTop > narrow.photoTop)
        assertTrue(
            "Taller chin should increase bottom footer space",
            (wide.canvasHeight - wide.photoBottom) > (narrow.canvasHeight - narrow.photoBottom),
        )
    }
}
