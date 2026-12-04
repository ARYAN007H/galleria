package com.galleria.android

import com.galleria.android.engine.StoryboardLayoutMath
import com.galleria.android.engine.StoryboardTemplate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class StoryboardLayoutTest {

    @Test
    fun allSevenTemplatesHaveValidNonOverlappingSlots() {
        for (template in StoryboardTemplate.entries) {
            val slots = StoryboardLayoutMath.computeSlots(template)
            assertEquals("Slot count mismatch for $template", template.slotCount, slots.size)
            for (slot in slots) {
                assertTrue(slot.x >= 0f && slot.x < 1f)
                assertTrue(slot.y >= 0f && slot.y < 1f)
                assertTrue(slot.width > 0.05f && slot.x + slot.width <= 1.001f)
                assertTrue(slot.height > 0.05f && slot.y + slot.height <= 1.001f)
            }
            // Verify no two slots overlap
            for (i in slots.indices) {
                for (j in i + 1 until slots.size) {
                    val a = slots[i]
                    val b = slots[j]
                    val overlapsX = a.x < b.x + b.width - 0.001f && a.x + a.width > b.x + 0.001f
                    val overlapsY = a.y < b.y + b.height - 0.001f && a.y + a.height > b.y + 0.001f
                    assertTrue("Slots $i and $j overlap in $template", !(overlapsX && overlapsY))
                }
            }
        }
    }

    @Test
    fun carouselThreeSlideSlicerProducesThreeExact1080pxSlices() {
        val bounds = StoryboardLayoutMath.computeCarouselSliceBounds(3240, 3)
        assertEquals(3, bounds.size)
        assertEquals(0 until 1080, bounds[0])
        assertEquals(1080 until 2160, bounds[1])
        assertEquals(2160 until 3240, bounds[2])
    }

    @Test
    fun customMarginAndGutterProduceValidNonOverlappingSlots() {
        val slots = StoryboardLayoutMath.computeSlots(
            template = StoryboardTemplate.TRIPTYCH,
            marginFrac = 0.08f,
            gutterFrac = 0.03f,
        )
        assertEquals(3, slots.size)
        assertEquals(0.08f, slots[0].x, 0.0001f)
        assertTrue(slots[1].x > slots[0].x + slots[0].width + 0.025f)
        assertTrue(slots[2].x + slots[2].width <= 0.921f)
    }
}
