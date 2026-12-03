package com.galleria.android.data.model

import androidx.compose.runtime.Immutable
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlin.math.roundToInt

@Immutable
@Serializable
data class DevPoint(
    val x: Float = 0f,
    val y: Float = 0f,
)

@Immutable
@Serializable
data class DevHsl(
    val hue: Float = 0f,
    val sat: Float = 0f,
    val lum: Float = 0f,
)

@Immutable
@Serializable
data class DevWheel(
    val hue: Float = 0f,
    val sat: Float = 0f,
    val lum: Float = 0f,
)

@Immutable
@Serializable
data class DevProfile(
    val id: String = "",
    val amount: Float = 100f,
)

@Immutable
@Serializable
data class DevHdr(
    val enabled: Boolean = false,
    @SerialName("max_boost") val maxBoost: Float = 2.0f,
)

@Immutable
@Serializable
data class DevWb(
    val mode: String = "asShot",
    val temp: Float = 6500f,
    val tint: Float = 0f,
)

@Immutable
@Serializable
data class DevLight(
    val exposure: Float = 0f,
    val contrast: Float = 0f,
    val highlights: Float = 0f,
    val shadows: Float = 0f,
    val whites: Float = 0f,
    val blacks: Float = 0f,
)

@Immutable
@Serializable
data class DevCurve(
    val highlights: Float = 0f,
    val lights: Float = 0f,
    val darks: Float = 0f,
    val shadows: Float = 0f,
    @SerialName("split_shadows") val splitShadows: Float = 25f,
    @SerialName("split_mid") val splitMid: Float = 50f,
    @SerialName("split_highlights") val splitHighlights: Float = 75f,
    val master: List<DevPoint> = DEFAULT_CURVE_POINTS,
    val red: List<DevPoint> = DEFAULT_CURVE_POINTS,
    val green: List<DevPoint> = DEFAULT_CURVE_POINTS,
    val blue: List<DevPoint> = DEFAULT_CURVE_POINTS,
    @SerialName("refine_saturation") val refineSaturation: Float = 100f,
) {
    companion object {
        val DEFAULT_CURVE_POINTS = listOf(DevPoint(0f, 0f), DevPoint(1f, 1f))
    }
}

@Immutable
@Serializable
data class DevColor(
    val vibrance: Float = 0f,
    val saturation: Float = 0f,
)

@Immutable
@Serializable
data class DevPointColor(
    val id: String = "pc-1",
    val name: String = "Color 1",
    val enabled: Boolean = true,
    @SerialName("src_hue") val srcHue: Float = 200f,
    @SerialName("src_sat") val srcSat: Float = 50f,
    @SerialName("src_lum") val srcLum: Float = 50f,
    @SerialName("hue_shift") val hueShift: Float = 0f,
    @SerialName("sat_shift") val satShift: Float = 0f,
    @SerialName("lum_shift") val lumShift: Float = 0f,
    val range: Float = 40f,
)

@Immutable
@Serializable
data class DevGrading(
    val shadows: DevWheel = DevWheel(),
    val midtones: DevWheel = DevWheel(),
    val highlights: DevWheel = DevWheel(),
    val global: DevWheel = DevWheel(),
    val blending: Float = 50f,
    val balance: Float = 0f,
)

@Immutable
@Serializable
data class DevEffects(
    val texture: Float = 0f,
    val clarity: Float = 0f,
    val dehaze: Float = 0f,
)

@Immutable
@Serializable
data class DevLensBlur(
    val enabled: Boolean = false,
    val amount: Float = 35f,
    @SerialName("bokeh_shape") val bokehShape: String = "circle",
    @SerialName("bokeh_boost") val bokehBoost: Float = 25f,
    @SerialName("focal_range") val focalRange: Float = 30f,
    @SerialName("focus_x") val focusX: Float = 0.5f,
    @SerialName("focus_y") val focusY: Float = 0.45f,
    @SerialName("ai_focus") val aiFocus: Boolean = true,
)

@Immutable
@Serializable
data class DevVignette(
    val amount: Float = 0f,
    val midpoint: Float = 50f,
    val roundness: Float = 0f,
    val feather: Float = 50f,
    val highlights: Float = 0f,
    val style: String = "highlightPriority",
)

@Immutable
@Serializable
data class DevGrain(
    val amount: Float = 0f,
    val size: Float = 25f,
    val roughness: Float = 50f,
    val seed: Int = 1337,
    val version: Int = 4,
)

@Immutable
@Serializable
data class DevDetail(
    @SerialName("sharpen_amount") val sharpenAmount: Float = 0f,
    @SerialName("sharpen_radius") val sharpenRadius: Float = 1.0f,
    @SerialName("sharpen_detail") val sharpenDetail: Float = 25f,
    @SerialName("sharpen_masking") val sharpenMasking: Float = 0f,
    @SerialName("nr_luminance") val nrLuminance: Float = 0f,
    @SerialName("nr_detail") val nrDetail: Float = 50f,
    @SerialName("nr_contrast") val nrContrast: Float = 50f,
    @SerialName("nr_color") val nrColor: Float = 0f,
    @SerialName("nr_color_detail") val nrColorDetail: Float = 50f,
    @SerialName("nr_color_smoothness") val nrColorSmoothness: Float = 50f,
    @SerialName("remove_hot_pixels") val removeHotPixels: Boolean = false,
)

@Immutable
@Serializable
data class DevOptics(
    @SerialName("remove_ca") val removeCa: Boolean = false,
    @SerialName("lens_profile") val lensProfile: Boolean = false,
    @SerialName("profile_distortion") val profileDistortion: Float = 100f,
    @SerialName("profile_vignetting") val profileVignetting: Float = 100f,
    @SerialName("defringe_purple_amount") val defringePurpleAmount: Float = 0f,
    @SerialName("defringe_green_amount") val defringeGreenAmount: Float = 0f,
    val distortion: Float = 0f,
    val vignetting: Float = 0f,
    @SerialName("vignetting_midpoint") val vignettingMidpoint: Float = 50f,
    @SerialName("ca_red") val caRed: Float = 0f,
    @SerialName("ca_blue") val caBlue: Float = 0f,
)

@Immutable
@Serializable
data class DevGeometry(
    val upright: String = "off",
    val vertical: Float = 0f,
    val horizontal: Float = 0f,
    val rotate: Float = 0f,
    val aspect: Float = 0f,
    val scale: Float = 100f,
    @SerialName("offset_x") val offsetX: Float = 0f,
    @SerialName("offset_y") val offsetY: Float = 0f,
)

@Immutable
@Serializable
data class DevCalibration(
    @SerialName("shadows_tint") val shadowsTint: Float = 0f,
    @SerialName("red_hue") val redHue: Float = 0f,
    @SerialName("red_sat") val redSat: Float = 0f,
    @SerialName("green_hue") val greenHue: Float = 0f,
    @SerialName("green_sat") val greenSat: Float = 0f,
    @SerialName("blue_hue") val blueHue: Float = 0f,
    @SerialName("blue_sat") val blueSat: Float = 0f,
)

@Immutable
@Serializable
data class DevCropRect(
    val x0: Float = 0f,
    val y0: Float = 0f,
    val x1: Float = 1f,
    val y1: Float = 1f,
)

@Immutable
@Serializable
data class DevCropGeometry(
    val rect: DevCropRect = DevCropRect(),
    val angle: Float = 0f,
)

@Immutable
@Serializable
data class DevCrop(
    val geometry: DevCropGeometry = DevCropGeometry(),
    @SerialName("flip_h") val flipH: Boolean = false,
    @SerialName("flip_v") val flipV: Boolean = false,
)

@Immutable
@Serializable
data class DevBrushStroke(
    val points: List<DevPoint> = emptyList(),
    val size: Float = 0.06f,
    val feather: Float = 50f,
    val flow: Float = 80f,
    val density: Float = 100f,
    val erase: Boolean = false,
)

@Immutable
@Serializable
data class DevMaskShape(
    val kind: String = "radial",
    val start: DevPoint? = null,
    val end: DevPoint? = null,
    val center: DevPoint? = null,
    val rx: Float? = null,
    val ry: Float? = null,
    val angle: Float? = null,
    val feather: Float? = null,
    val invert: Boolean? = null,
    val strokes: List<DevBrushStroke>? = null,
    val min: Float? = null,
    val max: Float? = null,
    val hue: Float? = null,
    val tolerance: Float? = null,
)

@Immutable
@Serializable
data class DevMaskComponent(
    val op: String = "add",
    val invert: Boolean = false,
    val shape: DevMaskShape = DevMaskShape(),
)

@Immutable
@Serializable
data class DevMask(
    val id: Long = 1L,
    val name: String = "Mask 1",
    val visible: Boolean = true,
    val invert: Boolean = false,
    val components: List<DevMaskComponent> = emptyList(),
    val adjust: Map<String, Float> = emptyMap(),
)

@Immutable
@Serializable
data class DevSpot(
    val id: String = "spot-1",
    val mode: String = "heal",
    val x: Float = 0.5f,
    val y: Float = 0.5f,
    @SerialName("src_x") val srcX: Float = 0.42f,
    @SerialName("src_y") val srcY: Float = 0.42f,
    val radius: Float = 0.04f,
    val feather: Float = 50f,
    val opacity: Float = 100f,
)

/**
 * Wire-compatible LightCraft v0.21 DevelopSettings (v2) schema matching desktop Galleria
 * `src/lib/editing/developSettings.ts` and `crates/galleria-core`.
 */
@Immutable
@Serializable
data class DevelopSettings(
    val version: Int = 2,
    val profile: DevProfile? = null,
    val treatment: String = "color",
    val hdr: DevHdr = DevHdr(),
    val wb: DevWb = DevWb(),
    val light: DevLight = DevLight(),
    val curve: DevCurve = DevCurve(),
    val color: DevColor = DevColor(),
    val mixer: Map<String, DevHsl> = DEFAULT_MIXER,
    @SerialName("bw_mix") val bwMix: Map<String, Float> = DEFAULT_BW_MIX,
    @SerialName("point_color") val pointColor: List<DevPointColor> = emptyList(),
    val grading: DevGrading = DevGrading(),
    val effects: DevEffects = DevEffects(),
    @SerialName("lens_blur") val lensBlur: DevLensBlur = DevLensBlur(),
    val vignette: DevVignette = DevVignette(),
    val grain: DevGrain = DevGrain(),
    val detail: DevDetail = DevDetail(),
    val optics: DevOptics = DevOptics(),
    val geometry: DevGeometry = DevGeometry(),
    val calibration: DevCalibration = DevCalibration(),
    val crop: DevCrop = DevCrop(),
    val orientation: String = "Normal",
    val masks: List<DevMask> = emptyList(),
    val spots: List<DevSpot> = emptyList(),
) {
    val isModified: Boolean
        get() = this != DEFAULT

    fun sanitized(): DevelopSettings {
        fun clean(v: Float, min: Float, max: Float, fallback: Float = 0f): Float =
            if (v.isFinite()) v.coerceIn(min, max) else fallback

        val safeRect = DevCropRect(
            x0 = clean(crop.geometry.rect.x0, 0f, 0.95f, 0f),
            y0 = clean(crop.geometry.rect.y0, 0f, 0.95f, 0f),
            x1 = clean(crop.geometry.rect.x1, 0.05f, 1f, 1f),
            y1 = clean(crop.geometry.rect.y1, 0.05f, 1f, 1f),
        ).let { r ->
            val x1 = r.x1.coerceAtLeast((r.x0 + 0.05f).coerceAtMost(1f))
            val y1 = r.y1.coerceAtLeast((r.y0 + 0.05f).coerceAtMost(1f))
            r.copy(x1 = x1, y1 = y1)
        }

        val safeMixer = MIXER_BANDS.associateWith { band ->
            val h = mixer[band] ?: DevHsl()
            DevHsl(
                hue = clean(h.hue, -100f, 100f),
                sat = clean(h.sat, -100f, 100f),
                lum = clean(h.lum, -100f, 100f),
            )
        }

        val safeBwMix = MIXER_BANDS.associateWith { band ->
            clean(bwMix[band] ?: 0f, -100f, 100f)
        }

        val validBokeh = if (lensBlur.bokehShape in VALID_BOKEH_SHAPES) lensBlur.bokehShape else "circle"
        val validUpright = if (geometry.upright in VALID_UPRIGHT_MODES) geometry.upright else "off"

        return copy(
            version = 2,
            treatment = if (treatment == "bw") "bw" else "color",
            hdr = hdr.copy(maxBoost = clean(hdr.maxBoost, 1f, 4f, 2f)),
            wb = wb.copy(
                temp = clean(wb.temp, 2000f, 50000f, 6500f),
                tint = clean(wb.tint, -150f, 150f),
            ),
            light = DevLight(
                exposure = clean(light.exposure, -5f, 5f),
                contrast = clean(light.contrast, -100f, 100f),
                highlights = clean(light.highlights, -100f, 100f),
                shadows = clean(light.shadows, -100f, 100f),
                whites = clean(light.whites, -100f, 100f),
                blacks = clean(light.blacks, -100f, 100f),
            ),
            color = DevColor(
                vibrance = clean(color.vibrance, -100f, 100f),
                saturation = clean(color.saturation, -100f, 100f),
            ),
            pointColor = pointColor.take(8).map { pc ->
                pc.copy(
                    srcHue = clean(pc.srcHue, 0f, 360f, 200f),
                    srcSat = clean(pc.srcSat, 0f, 100f, 50f),
                    srcLum = clean(pc.srcLum, 0f, 100f, 50f),
                    hueShift = clean(pc.hueShift, -100f, 100f),
                    satShift = clean(pc.satShift, -100f, 100f),
                    lumShift = clean(pc.lumShift, -100f, 100f),
                    range = clean(pc.range, 10f, 100f, 40f),
                )
            },
            effects = DevEffects(
                texture = clean(effects.texture, -100f, 100f),
                clarity = clean(effects.clarity, -100f, 100f),
                dehaze = clean(effects.dehaze, -100f, 100f),
            ),
            lensBlur = lensBlur.copy(
                amount = clean(lensBlur.amount, 0f, 100f, 35f),
                bokehShape = validBokeh,
                bokehBoost = clean(lensBlur.bokehBoost, 0f, 100f, 25f),
                focalRange = clean(lensBlur.focalRange, 5f, 100f, 30f),
                focusX = clean(lensBlur.focusX, 0f, 1f, 0.5f),
                focusY = clean(lensBlur.focusY, 0f, 1f, 0.45f),
            ),
            vignette = vignette.copy(
                amount = clean(vignette.amount, -100f, 100f),
                midpoint = clean(vignette.midpoint, 0f, 100f, 50f),
                roundness = clean(vignette.roundness, -100f, 100f),
                feather = clean(vignette.feather, 0f, 100f, 50f),
                highlights = clean(vignette.highlights, 0f, 100f),
            ),
            grain = grain.copy(
                amount = clean(grain.amount, 0f, 100f),
                size = clean(grain.size, 0f, 100f, 25f),
                roughness = clean(grain.roughness, 0f, 100f, 50f),
            ),
            detail = detail.copy(
                sharpenAmount = clean(detail.sharpenAmount, 0f, 150f),
                sharpenRadius = clean(detail.sharpenRadius, 0.5f, 3.0f, 1.0f),
                sharpenDetail = clean(detail.sharpenDetail, 0f, 100f, 25f),
                sharpenMasking = clean(detail.sharpenMasking, 0f, 100f),
                nrLuminance = clean(detail.nrLuminance, 0f, 100f),
                nrColor = clean(detail.nrColor, 0f, 100f),
            ),
            optics = optics.copy(
                profileDistortion = clean(optics.profileDistortion, 0f, 200f, 100f),
                profileVignetting = clean(optics.profileVignetting, 0f, 200f, 100f),
                defringePurpleAmount = clean(optics.defringePurpleAmount, 0f, 100f),
                defringeGreenAmount = clean(optics.defringeGreenAmount, 0f, 100f),
                distortion = clean(optics.distortion, -100f, 100f),
                vignetting = clean(optics.vignetting, -100f, 100f),
                vignettingMidpoint = clean(optics.vignettingMidpoint, 0f, 100f, 50f),
                caRed = clean(optics.caRed, -100f, 100f),
                caBlue = clean(optics.caBlue, -100f, 100f),
            ),
            geometry = geometry.copy(
                upright = validUpright,
                vertical = clean(geometry.vertical, -100f, 100f),
                horizontal = clean(geometry.horizontal, -100f, 100f),
                rotate = clean(geometry.rotate, -10f, 10f),
                aspect = clean(geometry.aspect, -100f, 100f),
                scale = clean(geometry.scale, 50f, 150f, 100f),
                offsetX = clean(geometry.offsetX, -100f, 100f),
                offsetY = clean(geometry.offsetY, -100f, 100f),
            ),
            calibration = calibration.copy(
                shadowsTint = clean(calibration.shadowsTint, -100f, 100f),
                redHue = clean(calibration.redHue, -100f, 100f),
                redSat = clean(calibration.redSat, -100f, 100f),
                greenHue = clean(calibration.greenHue, -100f, 100f),
                greenSat = clean(calibration.greenSat, -100f, 100f),
                blueHue = clean(calibration.blueHue, -100f, 100f),
                blueSat = clean(calibration.blueSat, -100f, 100f),
            ),
            mixer = safeMixer,
            bwMix = safeBwMix,
            crop = crop.copy(
                geometry = DevCropGeometry(
                    rect = safeRect,
                    angle = clean(crop.geometry.angle, -45f, 45f),
                ),
            ),
            masks = masks.take(16),
            spots = spots.take(32).map { sp ->
                sp.copy(
                    mode = if (sp.mode == "clone") "clone" else "heal",
                    x = clean(sp.x, 0f, 1f, 0.5f),
                    y = clean(sp.y, 0f, 1f, 0.5f),
                    srcX = clean(sp.srcX, 0f, 1f, 0.42f),
                    srcY = clean(sp.srcY, 0f, 1f, 0.42f),
                    radius = clean(sp.radius, 0.008f, 0.15f, 0.04f),
                    feather = clean(sp.feather, 0f, 100f, 50f),
                    opacity = clean(sp.opacity, 5f, 100f, 100f),
                )
            },
        )
    }

    fun toJson(): String = JSON.encodeToString(this)

    companion object {
        val MIXER_BANDS = listOf("red", "orange", "yellow", "green", "aqua", "blue", "purple", "magenta")
        val VALID_BOKEH_SHAPES = setOf("circle", "bubble", "pentagon", "ring", "catseye")
        val VALID_UPRIGHT_MODES = setOf("off", "auto", "level", "vertical", "full")
        val DEFAULT_MIXER: Map<String, DevHsl> = MIXER_BANDS.associateWith { DevHsl() }
        val DEFAULT_BW_MIX: Map<String, Float> = MIXER_BANDS.associateWith { 0f }
        val DEFAULT = DevelopSettings()

        /**
         * `explicitNulls = false` is CRITICAL for Rust LightCraft v0.21 serde parity:
         * omitting null optional fields (such as `profile = null` on unmodified photos and unused
         * nullable properties inside `DevMaskShape`) prevents serde deserialization rejections and
         * keeps wire output identical to Desktop `src/lib/editing/developSettings.ts`.
         */
        @OptIn(ExperimentalSerializationApi::class)
        val JSON = Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
            coerceInputValues = true
            explicitNulls = false
        }

        fun fromJson(raw: String): DevelopSettings? {
            if (raw.isBlank() || raw.length > 1024 * 1024) return null
            return runCatching {
                JSON.decodeFromString<DevelopSettings>(raw).sanitized()
            }.getOrNull()
        }
    }
}

enum class SyncCategory(val label: String) {
    BASIC("Light & Color"),
    CURVE("Tone Curve"),
    MIXER("HSL, Point & Cal"),
    GRADING("Color Grading"),
    DETAIL("Detail & NR"),
    EFFECTS("Grain & Vignette"),
    LENS_BLUR("AI Lens Blur"),
    OPTICS("Optics & Defringe"),
    TRANSFORM("Transform & Upright"),
    CROP("Crop & Flip"),
    MASKS("Masks & Heal"),
}

@Immutable
data class FilmRecipe(
    val id: String,
    val name: String,
    val category: String,
    val accentHex: Long,
    val settings: DevelopSettings,
)

object BuiltInRecipes {
    val ALL: List<FilmRecipe> = listOf(
        FilmRecipe(
            id = "editorial_clean",
            name = "Editorial",
            category = "Signature",
            accentHex = 0xFF7EB2FF,
            settings = DevelopSettings(
                light = DevLight(exposure = 0.12f, contrast = 14f, highlights = -22f, shadows = 18f, whites = 10f, blacks = -8f),
                color = DevColor(vibrance = 10f, saturation = -4f),
                effects = DevEffects(clarity = 8f, texture = 6f),
            ),
        ),
        FilmRecipe(
            id = "portra_400",
            name = "Portra 400",
            category = "Film",
            accentHex = 0xFFE6B08A,
            settings = DevelopSettings(
                wb = DevWb(mode = "custom", temp = 6950f, tint = 4f),
                light = DevLight(exposure = 0.15f, contrast = -8f, highlights = -28f, shadows = 26f, whites = 8f, blacks = 10f),
                color = DevColor(vibrance = 14f, saturation = -8f),
                grading = DevGrading(
                    shadows = DevWheel(hue = 215f, sat = 8f, lum = 4f),
                    highlights = DevWheel(hue = 40f, sat = 12f, lum = 2f),
                ),
                grain = DevGrain(amount = 18f, size = 28f, roughness = 52f),
            ),
        ),
        FilmRecipe(
            id = "classic_chrome",
            name = "Classic Chrome",
            category = "Film",
            accentHex = 0xFF8AA8B8,
            settings = DevelopSettings(
                wb = DevWb(mode = "custom", temp = 6200f, tint = -3f),
                light = DevLight(contrast = 20f, highlights = -18f, shadows = -10f, blacks = -12f),
                color = DevColor(vibrance = -8f, saturation = -16f),
                effects = DevEffects(clarity = 12f),
                grading = DevGrading(
                    shadows = DevWheel(hue = 205f, sat = 14f, lum = -4f),
                    highlights = DevWheel(hue = 46f, sat = 8f, lum = 0f),
                ),
                grain = DevGrain(amount = 14f, size = 24f),
            ),
        ),
        FilmRecipe(
            id = "velvia_vivid",
            name = "Velvia 50",
            category = "Film",
            accentHex = 0xFF56C292,
            settings = DevelopSettings(
                light = DevLight(contrast = 24f, highlights = -14f, shadows = 8f, blacks = -14f),
                color = DevColor(vibrance = 34f, saturation = 16f),
                effects = DevEffects(clarity = 14f, dehaze = 10f),
            ),
        ),
        FilmRecipe(
            id = "cinestill_800t",
            name = "CineStill 800T",
            category = "Cinema",
            accentHex = 0xFF5FA7FF,
            settings = DevelopSettings(
                wb = DevWb(mode = "custom", temp = 5350f, tint = -8f),
                light = DevLight(contrast = 16f, highlights = -20f, shadows = 18f, blacks = -6f),
                color = DevColor(vibrance = 18f, saturation = 4f),
                grading = DevGrading(
                    shadows = DevWheel(hue = 195f, sat = 24f, lum = -4f),
                    highlights = DevWheel(hue = 22f, sat = 16f, lum = 2f),
                ),
                grain = DevGrain(amount = 24f, size = 34f, roughness = 58f),
                vignette = DevVignette(amount = -14f),
            ),
        ),
        FilmRecipe(
            id = "kodak_gold",
            name = "Kodak Gold",
            category = "Film",
            accentHex = 0xFFF2C15B,
            settings = DevelopSettings(
                wb = DevWb(mode = "custom", temp = 7300f, tint = 5f),
                light = DevLight(exposure = 0.08f, contrast = 10f, highlights = -24f, shadows = 20f),
                color = DevColor(vibrance = 20f, saturation = 6f),
                grading = DevGrading(
                    midtones = DevWheel(hue = 38f, sat = 14f, lum = 0f),
                ),
                grain = DevGrain(amount = 20f, size = 30f),
            ),
        ),
        FilmRecipe(
            id = "ilford_hp5",
            name = "Ilford HP5",
            category = "Monochrome",
            accentHex = 0xFFC5CAD6,
            settings = DevelopSettings(
                treatment = "bw",
                light = DevLight(contrast = 26f, highlights = -18f, shadows = 14f, whites = 14f, blacks = -12f),
                effects = DevEffects(clarity = 16f, texture = 10f),
                grain = DevGrain(amount = 30f, size = 32f, roughness = 60f),
            ),
        ),
        FilmRecipe(
            id = "acros_matte",
            name = "Acros Matte",
            category = "Monochrome",
            accentHex = 0xFF9EA6B8,
            settings = DevelopSettings(
                treatment = "bw",
                light = DevLight(contrast = 18f, highlights = -24f, shadows = 16f, blacks = 14f),
                effects = DevEffects(clarity = 10f),
                grain = DevGrain(amount = 12f, size = 20f),
                vignette = DevVignette(amount = -18f),
            ),
        ),
        FilmRecipe(
            id = "golden_hour",
            name = "Golden Hour",
            category = "Mood",
            accentHex = 0xFFFF9B6A,
            settings = DevelopSettings(
                wb = DevWb(mode = "custom", temp = 7600f, tint = 8f),
                light = DevLight(exposure = 0.1f, contrast = 8f, highlights = -30f, shadows = 24f),
                color = DevColor(vibrance = 24f, saturation = 6f),
                effects = DevEffects(dehaze = -8f),
                vignette = DevVignette(amount = -10f),
            ),
        ),
        FilmRecipe(
            id = "nordic_mist",
            name = "Nordic Mist",
            category = "Mood",
            accentHex = 0xFF8DB7D8,
            settings = DevelopSettings(
                wb = DevWb(mode = "custom", temp = 5700f, tint = -4f),
                light = DevLight(contrast = -6f, highlights = -16f, shadows = 22f, blacks = 8f),
                color = DevColor(vibrance = -10f, saturation = -22f),
                effects = DevEffects(dehaze = -10f, clarity = 6f),
            ),
        ),
        FilmRecipe(
            id = "cyber_noir",
            name = "Noir Teal",
            category = "Cinema",
            accentHex = 0xFF5ED4D4,
            settings = DevelopSettings(
                wb = DevWb(mode = "custom", temp = 5600f, tint = -6f),
                light = DevLight(contrast = 30f, highlights = -22f, shadows = -14f, blacks = -18f),
                color = DevColor(vibrance = 12f, saturation = -10f),
                grading = DevGrading(
                    shadows = DevWheel(hue = 190f, sat = 28f, lum = -6f),
                    highlights = DevWheel(hue = 36f, sat = 18f, lum = 4f),
                ),
                vignette = DevVignette(amount = -22f),
            ),
        ),
        FilmRecipe(
            id = "archival_sepia",
            name = "Warm Silver",
            category = "Monochrome",
            accentHex = 0xFFC7B299,
            settings = DevelopSettings(
                treatment = "bw",
                light = DevLight(contrast = 14f, highlights = -16f, shadows = 18f, blacks = 6f),
                grading = DevGrading(
                    midtones = DevWheel(hue = 38f, sat = 16f, lum = 0f),
                ),
                grain = DevGrain(amount = 22f, size = 28f),
            ),
        ),
    )

    /**
     * Applies a recipe cleanly without leaking previous recipe edits, preserving the photo's
     * spatial crop, geometry, optics, lens blur, local masks, and heal spots, scaled cleanly
     * by `amountPct` (0..200).
     */
    fun applyRecipeCleanly(
        current: DevelopSettings,
        recipe: FilmRecipe,
        amountPct: Float = 100f,
    ): DevelopSettings {
        val factor = (amountPct / 100f).coerceIn(0f, 2f)
        val p = recipe.settings
        fun s(v: Float) = ((v * factor) * 1000f).roundToInt() / 1000f

        return DevelopSettings(
            version = 2,
            profile = DevProfile(id = recipe.id, amount = amountPct.coerceIn(0f, 200f)),
            treatment = p.treatment,
            wb = DevWb(
                mode = p.wb.mode,
                temp = (6500f + (p.wb.temp - 6500f) * factor).roundToInt().toFloat(),
                tint = s(p.wb.tint),
            ),
            light = DevLight(
                exposure = s(p.light.exposure),
                contrast = s(p.light.contrast),
                highlights = s(p.light.highlights),
                shadows = s(p.light.shadows),
                whites = s(p.light.whites),
                blacks = s(p.light.blacks),
            ),
            color = DevColor(
                vibrance = s(p.color.vibrance),
                saturation = s(p.color.saturation),
            ),
            effects = DevEffects(
                texture = s(p.effects.texture),
                clarity = s(p.effects.clarity),
                dehaze = s(p.effects.dehaze),
            ),
            grading = DevGrading(
                shadows = DevWheel(p.grading.shadows.hue, (p.grading.shadows.sat * factor).coerceIn(0f, 100f), (p.grading.shadows.lum * factor).coerceIn(-100f, 100f)),
                midtones = DevWheel(p.grading.midtones.hue, (p.grading.midtones.sat * factor).coerceIn(0f, 100f), (p.grading.midtones.lum * factor).coerceIn(-100f, 100f)),
                highlights = DevWheel(p.grading.highlights.hue, (p.grading.highlights.sat * factor).coerceIn(0f, 100f), (p.grading.highlights.lum * factor).coerceIn(-100f, 100f)),
                global = DevWheel(p.grading.global.hue, (p.grading.global.sat * factor).coerceIn(0f, 100f), (p.grading.global.lum * factor).coerceIn(-100f, 100f)),
                blending = p.grading.blending,
                balance = p.grading.balance,
            ),
            vignette = p.vignette.copy(amount = s(p.vignette.amount)),
            grain = p.grain.copy(amount = s(p.grain.amount).coerceIn(0f, 100f)),
            detail = p.detail.copy(sharpenAmount = s(p.detail.sharpenAmount).coerceIn(0f, 150f)),
            lensBlur = current.lensBlur,
            optics = current.optics,
            geometry = current.geometry,
            crop = current.crop,
            orientation = current.orientation,
            masks = current.masks,
            spots = current.spots,
        ).sanitized()
    }

    fun mergeCategories(
        target: DevelopSettings,
        source: DevelopSettings,
        categories: Set<SyncCategory>,
    ): DevelopSettings {
        var out = target
        if (SyncCategory.BASIC in categories) {
            out = out.copy(
                treatment = source.treatment,
                hdr = source.hdr,
                wb = source.wb,
                light = source.light,
                color = source.color,
                effects = source.effects,
                profile = source.profile,
            )
        }
        if (SyncCategory.CURVE in categories) out = out.copy(curve = source.curve)
        if (SyncCategory.MIXER in categories) {
            out = out.copy(
                mixer = source.mixer,
                bwMix = source.bwMix,
                pointColor = source.pointColor,
                calibration = source.calibration,
            )
        }
        if (SyncCategory.GRADING in categories) out = out.copy(grading = source.grading)
        if (SyncCategory.DETAIL in categories) out = out.copy(detail = source.detail)
        if (SyncCategory.EFFECTS in categories) out = out.copy(vignette = source.vignette, grain = source.grain)
        if (SyncCategory.LENS_BLUR in categories) out = out.copy(lensBlur = source.lensBlur)
        if (SyncCategory.OPTICS in categories) out = out.copy(optics = source.optics)
        if (SyncCategory.TRANSFORM in categories) out = out.copy(geometry = source.geometry)
        if (SyncCategory.CROP in categories) out = out.copy(crop = source.crop, orientation = source.orientation)
        if (SyncCategory.MASKS in categories) out = out.copy(masks = source.masks, spots = source.spots)
        return out.sanitized()
    }
}
