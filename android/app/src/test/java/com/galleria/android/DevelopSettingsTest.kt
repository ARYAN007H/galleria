package com.galleria.android

import com.galleria.android.data.model.BuiltInRecipes
import com.galleria.android.data.model.DevCrop
import com.galleria.android.data.model.DevCropGeometry
import com.galleria.android.data.model.DevCropRect
import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevMask
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.model.SyncCategory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DevelopSettingsTest {

    @Test
    fun roundTripDesktopLightCraftJsonSchema() {
        val desktopJson = """
            {
              "version": 2,
              "treatment": "color",
              "wb": { "mode": "custom", "temp": 7100, "tint": 8 },
              "light": { "exposure": 0.45, "contrast": 18, "highlights": -25, "shadows": 30, "whites": 10, "blacks": -8 },
              "color": { "vibrance": 15, "saturation": -5 },
              "effects": { "texture": 12, "clarity": 9, "dehaze": 4 },
              "vignette": { "amount": -15, "midpoint": 50, "roundness": 0, "feather": 55, "highlights": 0, "style": "highlightPriority" },
              "grain": { "amount": 22, "size": 30, "roughness": 50, "seed": 1337, "version": 4 },
              "crop": { "geometry": { "rect": { "x0": 0.1, "y0": 0.05, "x1": 0.9, "y1": 0.95 }, "angle": 2.5 }, "flip_h": true, "flip_v": false }
            }
        """.trimIndent()

        val parsed = DevelopSettings.fromJson(desktopJson)
        assertNotNull(parsed)
        assertEquals(7100f, parsed!!.wb.temp, 0.01f)
        assertEquals(0.45f, parsed.light.exposure, 0.001f)
        assertEquals(-25f, parsed.light.highlights, 0.01f)
        assertEquals(22f, parsed.grain.amount, 0.01f)
        assertTrue(parsed.crop.flipH)
        assertEquals(2.5f, parsed.crop.geometry.angle, 0.01f)

        val reencoded = DevelopSettings.fromJson(parsed.toJson())
        assertEquals(parsed, reencoded)
    }

    @Test
    fun sanitizerClampsInvalidAndNonFiniteNumbers() {
        val dirty = DevelopSettings(
            light = DevLight(exposure = Float.NaN, contrast = 9999f, shadows = Float.NEGATIVE_INFINITY),
            crop = DevCrop(geometry = DevCropGeometry(rect = DevCropRect(0.9f, 0.9f, 0.1f, 0.1f), angle = 400f)),
        )
        val clean = dirty.sanitized()
        assertEquals(0f, clean.light.exposure, 0.001f)
        assertEquals(100f, clean.light.contrast, 0.001f)
        assertEquals(0f, clean.light.shadows, 0.001f)
        assertTrue(clean.crop.geometry.rect.x1 > clean.crop.geometry.rect.x0)
        assertEquals(45f, clean.crop.geometry.angle, 0.001f)
    }

    @Test
    fun applyRecipeCleanlyPreservesSpatialCropAndMasks() {
        val crop = DevCrop(
            geometry = DevCropGeometry(rect = DevCropRect(0.15f, 0.1f, 0.85f, 0.9f), angle = -3.2f),
            flipH = true,
        )
        val current = DevelopSettings(crop = crop, masks = listOf(DevMask(id = 42L, name = "Sky")))
        val recipe = BuiltInRecipes.ALL.first { it.id == "portra_400" }

        val half = BuiltInRecipes.applyRecipeCleanly(current, recipe, 50f)
        assertEquals(crop, half.crop)
        assertEquals(1, half.masks.size)
        assertEquals(recipe.settings.light.shadows * 0.5f, half.light.shadows, 0.02f)
    }

    @Test
    fun batchCategoryMergeOnlyOverwritesSelectedCategories() {
        val target = DevelopSettings(
            light = DevLight(exposure = -0.5f),
            crop = DevCrop(flipH = true),
        )
        val source = DevelopSettings(
            light = DevLight(exposure = 0.8f, contrast = 25f),
            crop = DevCrop(flipH = false),
        )
        val merged = BuiltInRecipes.mergeCategories(target, source, setOf(SyncCategory.BASIC))
        assertEquals(0.8f, merged.light.exposure, 0.001f)
        assertEquals(25f, merged.light.contrast, 0.001f)
        assertTrue("Crop must stay preserved when SyncCategory.CROP is not selected", merged.crop.flipH)
    }
}
