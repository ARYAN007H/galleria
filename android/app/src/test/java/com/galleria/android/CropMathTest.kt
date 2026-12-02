package com.galleria.android

import com.galleria.android.data.model.DevCropRect
import com.galleria.android.ui.darkroom.CropHandle
import com.galleria.android.ui.darkroom.CropMath
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CropMathTest {

    @Test
    fun computeImageFitRectMatchesLandscapeAndPortraitImages() {
        val landscape = CropMath.computeImageFitRect(
            containerW = 1000f,
            containerH = 1000f,
            imageW = 2000,
            imageH = 1000,
            paddingPx = 20f,
        )
        assertEquals(960f, landscape.width, 0.5f)
        assertEquals(480f, landscape.height, 0.5f)
        assertEquals(20f, landscape.left, 0.5f)
        assertEquals(260f, landscape.top, 0.5f)

        val portrait = CropMath.computeImageFitRect(
            containerW = 1000f,
            containerH = 1000f,
            imageW = 1000,
            imageH = 2000,
            paddingPx = 20f,
        )
        assertEquals(480f, portrait.width, 0.5f)
        assertEquals(960f, portrait.height, 0.5f)
        assertEquals(260f, portrait.left, 0.5f)
        assertEquals(20f, portrait.top, 0.5f)
    }

    @Test
    fun hitTestPrioritizesCornersOverEdgesAndInterior() {
        val bounds = CropMath.computeImageFitRect(1000f, 1000f, 1000, 1000, 50f)
        val rect = DevCropRect(0.1f, 0.1f, 0.9f, 0.9f)
        val topLeftX = bounds.left + 0.1f * bounds.width
        val topLeftY = bounds.top + 0.1f * bounds.height

        assertEquals(
            CropHandle.TopLeft,
            CropMath.hitTestCropHandle(topLeftX + 6f, topLeftY + 6f, rect, bounds, 42f, 28f),
        )
        assertEquals(
            CropHandle.Left,
            CropMath.hitTestCropHandle(topLeftX + 4f, bounds.top + 0.5f * bounds.height, rect, bounds, 42f, 28f),
        )
        assertEquals(
            CropHandle.Move,
            CropMath.hitTestCropHandle(bounds.left + 0.5f * bounds.width, bounds.top + 0.5f * bounds.height, rect, bounds, 42f, 28f),
        )
    }

    @Test
    fun aspectLockedDragPreservesExactRatioAndBounds() {
        val imageAspect = 1.5f // 3:2 landscape photo
        val initial = CropMath.computeAspectCropRect("1:1", imageAspect, portrait = false)
        val visualRatioBefore = ((initial.x1 - initial.x0) * imageAspect) / (initial.y1 - initial.y0)
        assertEquals(1.0f, visualRatioBefore, 0.01f)

        val dragged = CropMath.applyCropDrag(
            rect = initial,
            handle = CropHandle.BottomRight,
            dx = -0.15f,
            dy = -0.12f,
            lockedAspect = 1.0f,
            imageAspect = imageAspect,
        )
        val visualRatioAfter = ((dragged.x1 - dragged.x0) * imageAspect) / (dragged.y1 - dragged.y0)
        assertEquals(1.0f, visualRatioAfter, 0.01f)
        assertTrue(dragged.x0 >= 0f && dragged.x1 <= 1f)
        assertTrue(dragged.y0 >= 0f && dragged.y1 <= 1f)
    }

    @Test
    fun moveClampsCleanlyInsidePhotoBounds() {
        val rect = DevCropRect(0.2f, 0.2f, 0.7f, 0.7f)
        val moved = CropMath.applyCropDrag(rect, CropHandle.Move, dx = 0.8f, dy = -0.8f, lockedAspect = null, imageAspect = 1f)
        assertEquals(0.5f, moved.x0, 0.001f)
        assertEquals(1.0f, moved.x1, 0.001f)
        assertEquals(0.0f, moved.y0, 0.001f)
        assertEquals(0.5f, moved.y1, 0.001f)
    }

    @Test
    fun inscribedRotationScaleIncreasesMonotonicallyWithAngle() {
        val s0 = CropMath.inscribedRotationScale(0f, 1.5f)
        val s5 = CropMath.inscribedRotationScale(5f, 1.5f)
        val s15 = CropMath.inscribedRotationScale(15f, 1.5f)
        assertEquals(1f, s0, 0.0001f)
        assertTrue(s5 > s0)
        assertTrue(s15 > s5)
    }
}
