package com.galleria.android

import com.galleria.android.data.model.BuiltInRecipes
import com.galleria.android.data.model.DevBrushStroke
import com.galleria.android.data.model.DevCalibration
import com.galleria.android.data.model.DevCrop
import com.galleria.android.data.model.DevCropGeometry
import com.galleria.android.data.model.DevCropRect
import com.galleria.android.data.model.DevCurve
import com.galleria.android.data.model.DevGeometry
import com.galleria.android.data.model.DevLensBlur
import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevMask
import com.galleria.android.data.model.DevMaskComponent
import com.galleria.android.data.model.DevMaskShape
import com.galleria.android.data.model.DevOptics
import com.galleria.android.data.model.DevPoint
import com.galleria.android.data.model.DevPointColor
import com.galleria.android.data.model.DevSpot
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.model.SyncCategory
import com.galleria.android.engine.KotlinFallbackDevelopEngine
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DevelopSettingsTest {

    @Test
    fun defaultSerializationOmitsNullFieldsForRustSerdeParity() {
        val raw = DevelopSettings.DEFAULT.toJson()
        assertFalse("Default JSON must omit null profile to avoid Rust serde rejection", raw.contains("\"profile\":null"))
        assertFalse("Default JSON must not emit explicit nulls", raw.contains(":null"))
    }

    @Test
    fun defaultToneCurveLutIsExactIdentity() {
        val lut = KotlinFallbackDevelopEngine.evaluateCurveLut(DevCurve.DEFAULT_CURVE_POINTS)
        assertTrue(KotlinFallbackDevelopEngine.isIdentityCurve(DevCurve.DEFAULT_CURVE_POINTS))
        for (i in 0..255) {
            assertEquals(i / 255f, lut[i], 0.0001f)
        }
    }

    @Test
    fun roundTripDesktopLightCraftV021JsonSchema() {
        val desktopJson = """
            {
              "version": 2,
              "treatment": "color",
              "hdr": { "enabled": true, "max_boost": 2.4 },
              "wb": { "mode": "custom", "temp": 7100, "tint": 8 },
              "light": { "exposure": 0.45, "contrast": 18, "highlights": -25, "shadows": 30, "whites": 10, "blacks": -8 },
              "color": { "vibrance": 15, "saturation": -5 },
              "point_color": [{ "id": "pc1", "name": "Sky", "enabled": true, "src_hue": 210, "src_sat": 60, "src_lum": 55, "hue_shift": -12, "sat_shift": 18, "lum_shift": -8, "range": 42 }],
              "effects": { "texture": 12, "clarity": 9, "dehaze": 4 },
              "lens_blur": { "enabled": true, "amount": 55, "bokeh_shape": "pentagon", "bokeh_boost": 40, "focal_range": 28, "focus_x": 0.48, "focus_y": 0.42, "ai_focus": true },
              "vignette": { "amount": -15, "midpoint": 50, "roundness": 0, "feather": 55, "highlights": 0, "style": "highlightPriority" },
              "grain": { "amount": 22, "size": 30, "roughness": 50, "seed": 1337, "version": 4 },
              "optics": { "remove_ca": true, "defringe_purple_amount": 30, "distortion": -10, "vignetting": 15 },
              "geometry": { "upright": "auto", "vertical": 12, "horizontal": -4, "aspect": 5, "scale": 104 },
              "calibration": { "shadows_tint": 6, "red_hue": -8, "red_sat": 12, "blue_hue": -14, "blue_sat": 18 },
              "crop": { "geometry": { "rect": { "x0": 0.1, "y0": 0.05, "x1": 0.9, "y1": 0.95 }, "angle": 2.5 }, "flip_h": true, "flip_v": false },
              "spots": [{ "id": "s1", "mode": "heal", "x": 0.5, "y": 0.5, "src_x": 0.42, "src_y": 0.45, "radius": 0.04, "feather": 50, "opacity": 100 }]
            }
        """.trimIndent()

        val parsed = DevelopSettings.fromJson(desktopJson)
        assertNotNull(parsed)
        assertEquals(7100f, parsed!!.wb.temp, 0.01f)
        assertEquals(0.45f, parsed.light.exposure, 0.001f)
        assertEquals(-25f, parsed.light.highlights, 0.01f)
        assertEquals(22f, parsed.grain.amount, 0.01f)
        assertTrue(parsed.hdr.enabled)
        assertTrue(parsed.lensBlur.enabled)
        assertEquals("pentagon", parsed.lensBlur.bokehShape)
        assertEquals(55f, parsed.lensBlur.amount, 0.01f)
        assertEquals(1, parsed.pointColor.size)
        assertEquals(-14f, parsed.calibration.blueHue, 0.01f)
        assertEquals("auto", parsed.geometry.upright)
        assertTrue(parsed.optics.removeCa)
        assertEquals(1, parsed.spots.size)
        assertTrue(parsed.crop.flipH)
        assertEquals(2.5f, parsed.crop.geometry.angle, 0.01f)

        val reencoded = DevelopSettings.fromJson(parsed.toJson())
        assertEquals(parsed, reencoded)
    }

    @Test
    fun allEightMaskKindsSerializeCleanlyWithoutNulls() {
        val masks = listOf(
            DevMask(1L, "AI Subject", components = listOf(DevMaskComponent(shape = DevMaskShape(kind = "ai_subject")))),
            DevMask(2L, "AI Sky", components = listOf(DevMaskComponent(shape = DevMaskShape(kind = "ai_sky")))),
            DevMask(3L, "AI BG", components = listOf(DevMaskComponent(shape = DevMaskShape(kind = "ai_background")))),
            DevMask(4L, "Luma", components = listOf(DevMaskComponent(shape = DevMaskShape(kind = "luminance_range", min = 20f, max = 80f, feather = 15f)))),
            DevMask(5L, "Color", components = listOf(DevMaskComponent(shape = DevMaskShape(kind = "color_range", hue = 210f, tolerance = 35f, feather = 15f)))),
            DevMask(6L, "Brush", components = listOf(DevMaskComponent(shape = DevMaskShape(kind = "brush", strokes = listOf(DevBrushStroke(points = listOf(DevPoint(0.5f, 0.5f)))))))),
        )
        val settings = DevelopSettings(masks = masks)
        val json = settings.toJson()
        assertFalse(json.contains(":null"))
        val roundTripped = DevelopSettings.fromJson(json)
        assertNotNull(roundTripped)
        assertEquals(6, roundTripped!!.masks.size)
        assertEquals("ai_subject", roundTripped.masks[0].components.first().shape.kind)
        assertEquals("brush", roundTripped.masks[5].components.first().shape.kind)
    }

    @Test
    fun sanitizerClampsInvalidAndNonFiniteNumbers() {
        val dirty = DevelopSettings(
            light = DevLight(exposure = Float.NaN, contrast = 9999f, shadows = Float.NEGATIVE_INFINITY),
            lensBlur = DevLensBlur(enabled = true, amount = 500f, bokehShape = "invalid_shape"),
            geometry = DevGeometry(upright = "bogus", scale = 500f),
            optics = DevOptics(distortion = -999f),
            calibration = DevCalibration(redHue = 999f),
            pointColor = listOf(DevPointColor(range = 2f)),
            spots = listOf(DevSpot(mode = "weird", radius = 9f)),
            crop = DevCrop(geometry = DevCropGeometry(rect = DevCropRect(0.9f, 0.9f, 0.1f, 0.1f), angle = 400f)),
        )
        val clean = dirty.sanitized()
        assertEquals(0f, clean.light.exposure, 0.001f)
        assertEquals(100f, clean.light.contrast, 0.001f)
        assertEquals(0f, clean.light.shadows, 0.001f)
        assertEquals("circle", clean.lensBlur.bokehShape)
        assertEquals(100f, clean.lensBlur.amount, 0.001f)
        assertEquals("off", clean.geometry.upright)
        assertEquals(150f, clean.geometry.scale, 0.001f)
        assertEquals(-100f, clean.optics.distortion, 0.001f)
        assertEquals(100f, clean.calibration.redHue, 0.001f)
        assertEquals(10f, clean.pointColor.first().range, 0.001f)
        assertEquals("heal", clean.spots.first().mode)
        assertTrue(clean.crop.geometry.rect.x1 > clean.crop.geometry.rect.x0)
        assertEquals(45f, clean.crop.geometry.angle, 0.001f)
    }

    @Test
    fun applyRecipeCleanlyPreservesSpatialCropMasksLensBlurAndSpots() {
        val crop = DevCrop(
            geometry = DevCropGeometry(rect = DevCropRect(0.15f, 0.1f, 0.85f, 0.9f), angle = -3.2f),
            flipH = true,
        )
        val blur = DevLensBlur(enabled = true, amount = 60f, bokehShape = "bubble")
        val current = DevelopSettings(
            crop = crop,
            lensBlur = blur,
            masks = listOf(DevMask(id = 42L, name = "Sky")),
            spots = listOf(DevSpot(id = "sp1")),
        )
        val recipe = BuiltInRecipes.ALL.first { it.id == "portra_400" }

        val half = BuiltInRecipes.applyRecipeCleanly(current, recipe, 50f)
        assertEquals(crop, half.crop)
        assertEquals(blur, half.lensBlur)
        assertEquals(1, half.masks.size)
        assertEquals(1, half.spots.size)
        assertEquals(recipe.settings.light.shadows * 0.5f, half.light.shadows, 0.02f)
    }

    @Test
    fun batchCategoryMergeOnlyOverwritesSelectedCategories() {
        val target = DevelopSettings(
            light = DevLight(exposure = -0.5f),
            lensBlur = DevLensBlur(enabled = false),
            crop = DevCrop(flipH = true),
        )
        val source = DevelopSettings(
            light = DevLight(exposure = 0.8f, contrast = 25f),
            lensBlur = DevLensBlur(enabled = true, amount = 70f),
            crop = DevCrop(flipH = false),
        )
        val merged = BuiltInRecipes.mergeCategories(target, source, setOf(SyncCategory.BASIC, SyncCategory.LENS_BLUR))
        assertEquals(0.8f, merged.light.exposure, 0.001f)
        assertEquals(25f, merged.light.contrast, 0.001f)
        assertTrue(merged.lensBlur.enabled)
        assertEquals(70f, merged.lensBlur.amount, 0.001f)
        assertTrue("Crop must stay preserved when SyncCategory.CROP is not selected", merged.crop.flipH)
    }

    @Test
    fun builtInRecipesAreRichCleanAndQualityPreserving() {
        assertTrue("Expected rich curated recipe library (>= 24)", BuiltInRecipes.ALL.size >= 24)
        val ids = BuiltInRecipes.ALL.map { it.id }
        assertEquals("Recipe IDs must be unique", ids.size, ids.toSet().size)
        for (r in BuiltInRecipes.ALL) {
            assertTrue("Category ${r.category} must exist in BuiltInRecipes.CATEGORIES", r.category in BuiltInRecipes.CATEGORIES)
            assertTrue("Recipe ${r.id} grain must stay clean (<= 6f)", r.settings.grain.amount <= 6f)
            assertTrue("Recipe ${r.id} contrast must avoid shadow/highlight crushing (<= 20f)", r.settings.light.contrast <= 20f)
            assertTrue("Recipe ${r.id} saturation must avoid channel clipping (<= 10f)", r.settings.color.saturation <= 10f)
        }
    }
}
