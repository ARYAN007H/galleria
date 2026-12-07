package com.galleria.android.engine

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.util.Log
import com.galleria.android.data.model.DevColor
import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevMask
import com.galleria.android.data.model.DevPoint
import com.galleria.android.data.model.DevWb
import com.galleria.android.data.model.DevelopSettings
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

data class HistogramData(
    val r: IntArray = IntArray(64),
    val g: IntArray = IntArray(64),
    val b: IntArray = IntArray(64),
    val l: IntArray = IntArray(64),
    val hdrClippedPct: Float = 0f,
) {
    fun hasData(): Boolean = l.any { it > 0 } || r.any { it > 0 } || g.any { it > 0 } || b.any { it > 0 }
}

data class RenderedFrame(
    val bitmap: Bitmap,
    val histogram: HistogramData,
    val engineName: String,
)

@Serializable
data class ExportOptions(
    val format: String = "jpeg",
    val quality: Int = 92,
    val maxLongEdge: Int = 0,
)

@Serializable
private data class NativeHistogramJson(
    val r: List<Int> = emptyList(),
    val g: List<Int> = emptyList(),
    val b: List<Int> = emptyList(),
    val l: List<Int> = emptyList(),
    val hdrClippedPct: Float = 0f,
)

@Serializable
private data class NativeAutoPatch(
    val light: Map<String, Float> = emptyMap(),
    val color: Map<String, Float> = emptyMap(),
    val wb: NativeAutoWb? = null,
)

@Serializable
private data class NativeAutoWb(
    val temp: Float = 6500f,
    val tint: Float = 0f,
)

/**
 * Unified Darkroom develop controller:
 * - Uses the Rust LightCraft v0.22.0 JNI library (`libgalleria_android.so`) when loaded on device.
 * - Transparently falls back to the faithful pure-Kotlin pixel/LUT engine when the native library
 *   is unavailable (e.g. JVM unit tests or non-NDK debug runs).
 */
class DevelopSessionController {
    private var loadedSourceKey: String? = null
    private var nativeLoaded: Boolean = false
    private var fallbackProxy: Bitmap? = null

    // Triple-buffered reusable bitmaps for 60-120fps draft scrubbing without racing Compose upload
    private val bitmapPoolLock = Any()
    private val previewPool = arrayOfNulls<Bitmap>(3)
    private var poolCursor = 0

    val isUsingNativeEngine: Boolean
        get() = NativeLightCraftBridge.isNativeAvailable && nativeLoaded

    val engineLabel: String
        get() = NativeLightCraftBridge.shortEngineLabel

    suspend fun loadPhoto(
        sourceKey: String,
        rawBytes: ByteArray?,
        fallbackBitmap: Bitmap?,
        maxProxyEdge: Int = 1800,
    ): Boolean = withContext(Dispatchers.Default) {
        if (loadedSourceKey == sourceKey && (nativeLoaded || fallbackProxy != null)) {
            return@withContext true
        }
        unload()
        loadedSourceKey = sourceKey
        fallbackProxy = fallbackBitmap

        if (NativeLightCraftBridge.isNativeAvailable && rawBytes != null && rawBytes.isNotEmpty()) {
            val ok = runCatching {
                NativeLightCraftBridge.nativeLoadBytes(sourceKey, rawBytes, maxProxyEdge)
                true
            }.onFailure { err ->
                Log.w(TAG, "Native loadBytes failed, using Studio fallback: ${err.message}")
            }.getOrDefault(false)
            nativeLoaded = ok
            if (ok) return@withContext true
        }
        fallbackProxy != null
    }

    fun unload() {
        if (NativeLightCraftBridge.isNativeAvailable && nativeLoaded) {
            runCatching { NativeLightCraftBridge.nativeUnload() }
        }
        nativeLoaded = false
        loadedSourceKey = null
        fallbackProxy = null
        synchronized(bitmapPoolLock) {
            previewPool[0] = null
            previewPool[1] = null
            previewPool[2] = null
        }
    }

    suspend fun renderPreview(
        settings: DevelopSettings,
        draft: Boolean,
        maxEdge: Int = 1440,
        applyCrop: Boolean = true,
    ): RenderedFrame? = withContext(Dispatchers.Default) {
        val clean = settings.sanitized()
        if (NativeLightCraftBridge.isNativeAvailable && nativeLoaded) {
            val nativeResult = runCatching {
                val ticket = NativeLightCraftBridge.nativeNextTicket()
                NativeLightCraftBridge.nativeRenderPreview(
                    ticket = ticket,
                    settingsJson = clean.toJson(),
                    draft = draft,
                    maxPreviewEdge = if (draft) min(maxEdge, 480) else maxEdge,
                    applyCrop = applyCrop,
                )
            }
            if (nativeResult.isSuccess) {
                val packet = nativeResult.getOrNull()
                // Empty packet means a newer render ticket superseded this frame — drop cleanly
                // instead of mistakenly falling through to the Kotlin fallback engine!
                if (packet == null || packet.isEmpty()) {
                    return@withContext null
                }
                val decoded = decodeGlrfPacket(packet, reusePool = draft)
                if (decoded != null) return@withContext decoded
                Log.w(TAG, "Native GLRF packet header invalid (len=${packet.size}), falling back")
            } else {
                Log.w(TAG, "Native renderPreview failed: ${nativeResult.exceptionOrNull()?.message}")
            }
        }

        val src = fallbackProxy ?: return@withContext null
        runCatching {
            KotlinFallbackDevelopEngine.render(
                source = src,
                settings = clean,
                draft = draft,
                maxEdge = if (draft) min(maxEdge, 420) else maxEdge,
                applyCrop = applyCrop,
            )
        }.onFailure { err ->
            Log.e(TAG, "Fallback renderPreview failed safely: ${err.message}", err)
        }.getOrNull()
    }

    suspend fun autoEnhance(current: DevelopSettings): DevelopSettings = withContext(Dispatchers.Default) {
        if (NativeLightCraftBridge.isNativeAvailable && nativeLoaded) {
            val patched = runCatching {
                val raw = NativeLightCraftBridge.nativeAutoEnhance(current.sanitized().toJson())
                val parsed = DevelopSettings.JSON.decodeFromString<NativeAutoPatch>(raw)
                current.copy(
                    wb = DevWb(
                        mode = "custom",
                        temp = parsed.wb?.temp ?: current.wb.temp,
                        tint = parsed.wb?.tint ?: current.wb.tint,
                    ),
                    light = DevLight(
                        exposure = parsed.light["exposure"] ?: current.light.exposure,
                        contrast = parsed.light["contrast"] ?: current.light.contrast,
                        highlights = parsed.light["highlights"] ?: current.light.highlights,
                        shadows = parsed.light["shadows"] ?: current.light.shadows,
                        whites = parsed.light["whites"] ?: current.light.whites,
                        blacks = parsed.light["blacks"] ?: current.light.blacks,
                    ),
                    color = DevColor(
                        vibrance = parsed.color["vibrance"] ?: current.color.vibrance,
                        saturation = parsed.color["saturation"] ?: current.color.saturation,
                    ),
                ).sanitized()
            }.onFailure { err ->
                Log.w(TAG, "Native autoEnhance failed: ${err.message}")
            }.getOrNull()
            if (patched != null) return@withContext patched
        }
        val src = fallbackProxy ?: return@withContext current
        KotlinFallbackDevelopEngine.autoEnhance(src, current)
    }

    suspend fun exportBytes(
        sourceBytes: ByteArray?,
        fallbackFullBitmap: Bitmap?,
        settings: DevelopSettings,
        options: ExportOptions,
    ): ByteArray? = withContext(Dispatchers.Default) {
        val clean = settings.sanitized()
        if (NativeLightCraftBridge.isNativeAvailable && sourceBytes != null && sourceBytes.isNotEmpty()) {
            val encoded = runCatching {
                val optsJson = Json.encodeToString(options)
                NativeLightCraftBridge.nativeExportBytes(sourceBytes, clean.toJson(), optsJson)
            }.onFailure { err ->
                Log.w(TAG, "Native exportBytes failed: ${err.message}")
            }.getOrNull()
            if (encoded != null && encoded.isNotEmpty()) return@withContext encoded
        }

        val src = fallbackFullBitmap ?: fallbackProxy ?: return@withContext null
        val targetEdge = if (options.maxLongEdge > 0) options.maxLongEdge else max(src.width, src.height)
        val rendered = KotlinFallbackDevelopEngine.render(
            source = src,
            settings = clean,
            draft = false,
            maxEdge = targetEdge,
            applyCrop = true,
        )
        val out = ByteArrayOutputStream()
        val fmt = when (options.format.lowercase()) {
            "png" -> Bitmap.CompressFormat.PNG
            "webp" -> if (android.os.Build.VERSION.SDK_INT >= 30) {
                Bitmap.CompressFormat.WEBP_LOSSY
            } else {
                @Suppress("DEPRECATION")
                Bitmap.CompressFormat.WEBP
            }
            else -> Bitmap.CompressFormat.JPEG
        }
        rendered.bitmap.compress(fmt, options.quality.coerceIn(1, 100), out)
        out.toByteArray()
    }

    private fun acquireBitmap(w: Int, h: Int, reusePool: Boolean): Bitmap {
        if (!reusePool) {
            return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        }
        return synchronized(bitmapPoolLock) {
            val slot = poolCursor % previewPool.size
            poolCursor = (poolCursor + 1) % previewPool.size
            val existing = previewPool[slot]
            if (existing != null && !existing.isRecycled && existing.isMutable && existing.width == w && existing.height == h) {
                existing
            } else {
                val fresh = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                previewPool[slot] = fresh
                fresh
            }
        }
    }

    private fun decodeGlrfPacket(packet: ByteArray, reusePool: Boolean): RenderedFrame? {
        if (packet.size < 16) return null
        if (packet[0] != 'G'.code.toByte() || packet[1] != 'L'.code.toByte() ||
            packet[2] != 'R'.code.toByte() || packet[3] != 'F'.code.toByte()
        ) {
            return null
        }
        val header = ByteBuffer.wrap(packet, 4, 12).order(ByteOrder.LITTLE_ENDIAN)
        val w = header.int
        val h = header.int
        val histLen = header.int
        if (w <= 0 || h <= 0 || w > 8192 || h > 8192 || histLen < 0) return null
        val pixelOffset = 16 + histLen
        val expectedPixels = w.toLong() * h.toLong() * 4L
        if (pixelOffset + expectedPixels > packet.size.toLong()) return null

        val hist = if (histLen > 0) {
            runCatching {
                val jsonStr = String(packet, 16, histLen, Charsets.UTF_8)
                val parsed = DevelopSettings.JSON.decodeFromString<NativeHistogramJson>(jsonStr)
                HistogramData(
                    r = downsampleBins(parsed.r, 64),
                    g = downsampleBins(parsed.g, 64),
                    b = downsampleBins(parsed.b, 64),
                    l = downsampleBins(parsed.l, 64),
                    hdrClippedPct = parsed.hdrClippedPct,
                )
            }.getOrDefault(HistogramData())
        } else {
            HistogramData()
        }

        val bitmap = acquireBitmap(w, h, reusePool)
        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(packet, pixelOffset, expectedPixels.toInt()))
        return RenderedFrame(
            bitmap = bitmap,
            histogram = hist,
            engineName = NativeLightCraftBridge.shortEngineLabel,
        )
    }

    private fun downsampleBins(src: List<Int>, targetBins: Int): IntArray {
        val out = IntArray(targetBins)
        if (src.isEmpty()) return out
        for (i in src.indices) {
            val idx = ((i.toFloat() / src.size) * targetBins).toInt().coerceIn(0, targetBins - 1)
            out[idx] += src[i]
        }
        return out
    }

    companion object {
        private const val TAG = "DevelopEngine"
    }
}

/**
 * Pure-Kotlin high-speed non-destructive pixel pipeline used as a seamless fallback when the
 * native Rust library is not present (e.g. JVM unit tests or non-NDK debug runs).
 *
 * Guarantees exact 1:1 passthrough on unmodified photographs (zero highlight blowout or dark shift)
 * via Fritsch-Carlson monotone cubic Hermite tone curves and identity fast-paths.
 */
object KotlinFallbackDevelopEngine {

    private val BAND_HUES = floatArrayOf(0f, 30f, 60f, 120f, 180f, 235f, 275f, 320f)
    private val BAND_KEYS = arrayOf("red", "orange", "yellow", "green", "aqua", "blue", "purple", "magenta")

    fun render(
        source: Bitmap,
        settings: DevelopSettings,
        draft: Boolean,
        maxEdge: Int,
        applyCrop: Boolean,
    ): RenderedFrame {
        val working = prepareGeometry(source, settings, maxEdge, applyCrop)
        val w = working.width
        val h = working.height
        val pixels = IntArray(w * h)
        working.getPixels(pixels, 0, w, 0, 0, w, h)

        val histR = IntArray(64)
        val histG = IntArray(64)
        val histB = IntArray(64)
        val histL = IntArray(64)
        var clippedCount = 0

        // Fast exact identity passthrough when no tonal/color/effect/mask/blur/spot edit is active
        val hasVisualEdits = hasNonGeometricEdits(settings)
        if (!hasVisualEdits) {
            for (px in pixels) {
                val ri = (px shr 16) and 0xFF
                val gi = (px shr 8) and 0xFF
                val bi = px and 0xFF
                val li = (0.2126f * ri + 0.7152f * gi + 0.0722f * bi).toInt().coerceIn(0, 255)
                if (li >= 252) clippedCount++
                histR[ri shr 2]++
                histG[gi shr 2]++
                histB[bi shr 2]++
                histL[li shr 2]++
            }
            val outBmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            outBmp.setPixels(pixels, 0, w, 0, 0, w, h)
            if (working !== source) working.recycle()
            val total = max(w * h, 1)
            return RenderedFrame(
                bitmap = outBmp,
                histogram = HistogramData(histR, histG, histB, histL, (clippedCount.toFloat() / total) * 100f),
                engineName = "Galleria Studio Engine",
            )
        }

        // 1. Heal / Clone Spots (spatial patch blend before tone/color grading)
        if (settings.spots.isNotEmpty()) {
            applyHealSpots(pixels, w, h, settings.spots)
        }

        val expMult = 2.0f.pow(settings.light.exposure)
        val contrastFactor = 1f + (settings.light.contrast / 100f) * 0.72f
        val highlights = settings.light.highlights / 100f
        val shadows = settings.light.shadows / 100f
        val whites = settings.light.whites / 100f
        val blacks = settings.light.blacks / 100f
        val clarity = (settings.effects.clarity + settings.effects.texture * 0.35f + settings.effects.dehaze * 0.55f) / 100f
        val dehaze = settings.effects.dehaze / 100f

        val tempShift = ((settings.wb.temp - 6500f) / 4500f).coerceIn(-0.45f, 0.45f)
        val tintShift = (settings.wb.tint / 150f).coerceIn(-0.35f, 0.35f)
        val wbR = 1f + tempShift * 0.32f + tintShift * 0.14f
        val wbG = 1f - tintShift * 0.22f
        val wbB = 1f - tempShift * 0.34f + tintShift * 0.12f

        val satMult = 1f + settings.color.saturation / 100f
        val vibAmt = settings.color.vibrance / 100f
        val isBw = settings.treatment == "bw"
        val hdrBoost = if (settings.hdr.enabled) ((settings.hdr.maxBoost - 1f) * 0.16f).coerceIn(0f, 0.45f) else 0f

        val vigAmt = (settings.vignette.amount + settings.optics.vignetting * 0.65f) / 100f
        val vigMid = (settings.vignette.midpoint / 100f).coerceIn(0.05f, 0.95f)
        val vigFeather = (settings.vignette.feather / 100f).coerceIn(0.15f, 1f)
        val grainAmt = if (draft) 0f else (settings.grain.amount / 100f) * 0.14f

        val shTint = wheelRgb(settings.grading.shadows.hue, settings.grading.shadows.sat / 100f)
        val mdTint = wheelRgb(settings.grading.midtones.hue, settings.grading.midtones.sat / 100f)
        val hiTint = wheelRgb(settings.grading.highlights.hue, settings.grading.highlights.sat / 100f)
        val glTint = wheelRgb(settings.grading.global.hue, settings.grading.global.sat / 100f)
        val hasGrading = settings.grading.shadows.sat > 0.5f ||
            settings.grading.midtones.sat > 0.5f ||
            settings.grading.highlights.sat > 0.5f ||
            settings.grading.global.sat > 0.5f ||
            abs(settings.grading.shadows.lum) > 0.5f ||
            abs(settings.grading.midtones.lum) > 0.5f ||
            abs(settings.grading.highlights.lum) > 0.5f ||
            abs(settings.grading.global.lum) > 0.5f

        val cal = settings.calibration
        val hasCalibration = abs(cal.shadowsTint) > 0.5f ||
            abs(cal.redHue) > 0.5f || abs(cal.redSat) > 0.5f ||
            abs(cal.greenHue) > 0.5f || abs(cal.greenSat) > 0.5f ||
            abs(cal.blueHue) > 0.5f || abs(cal.blueSat) > 0.5f

        val mixerHues = FloatArray(8)
        val mixerSats = FloatArray(8)
        val mixerLums = FloatArray(8)
        val bwWeights = FloatArray(8)
        var hasMixer = false
        var hasBwMix = false
        for (i in 0 until 8) {
            val m = settings.mixer[BAND_KEYS[i]]
            if (m != null) {
                mixerHues[i] = m.hue
                mixerSats[i] = m.sat
                mixerLums[i] = m.lum
                if (abs(m.hue) > 0.5f || abs(m.sat) > 0.5f || abs(m.lum) > 0.5f) hasMixer = true
            }
            val bwv = settings.bwMix[BAND_KEYS[i]] ?: 0f
            bwWeights[i] = bwv
            if (abs(bwv) > 0.5f) hasBwMix = true
        }

        val activePointColors = settings.pointColor.filter {
            it.enabled && (abs(it.hueShift) > 0.5f || abs(it.satShift) > 0.5f || abs(it.lumShift) > 0.5f)
        }

        val hasMasterCurve = !isIdentityCurve(settings.curve.master)
        val hasRedCurve = !isIdentityCurve(settings.curve.red)
        val hasGreenCurve = !isIdentityCurve(settings.curve.green)
        val hasBlueCurve = !isIdentityCurve(settings.curve.blue)
        val masterLut = if (hasMasterCurve) evaluateCurveLut(settings.curve.master) else null
        val redLut = if (hasRedCurve) evaluateCurveLut(settings.curve.red) else null
        val greenLut = if (hasGreenCurve) evaluateCurveLut(settings.curve.green) else null
        val blueLut = if (hasBlueCurve) evaluateCurveLut(settings.curve.blue) else null

        val activeMasks = settings.masks.filter { it.visible && it.components.isNotEmpty() }
        val needsSubjectMap = activeMasks.any { m ->
            m.components.any { it.shape.kind == "ai_subject" || it.shape.kind == "ai_background" }
        } || (settings.lensBlur.enabled && settings.lensBlur.amount > 0.5f && settings.lensBlur.aiFocus)
        val needsSkyMap = activeMasks.any { m ->
            m.components.any { it.shape.kind == "ai_sky" }
        }
        val subjectMap = if (needsSubjectMap) computeSubjectSaliencyMap(pixels, w, h) else null
        val skyMap = if (needsSkyMap) computeSkyMap(pixels, w, h) else null

        val invW = 1f / max(w - 1, 1)
        val invH = 1f / max(h - 1, 1)
        var rngState = settings.grain.seed.takeIf { it != 0 } ?: 1337
        val hslTmp = FloatArray(3)

        for (y in 0 until h) {
            val ny = y * invH
            val dy = (ny - 0.5f) * 2f
            val rowOffset = y * w
            for (x in 0 until w) {
                val px = pixels[rowOffset + x]
                var r = ((px shr 16) and 0xFF) / 255f
                var g = ((px shr 8) and 0xFF) / 255f
                var b = (px and 0xFF) / 255f

                // White balance & exposure
                r *= wbR * expMult
                g *= wbG * expMult
                b *= wbB * expMult

                // Local masks (radial, linear, brush, luminance_range, color_range, content-aware subject/sky/bg)
                if (activeMasks.isNotEmpty()) {
                    val nx = x * invW
                    for (mask in activeMasks) {
                        var weight = evalMaskWeight(mask, nx, ny, r, g, b, subjectMap, skyMap)
                        if (mask.invert) weight = 1f - weight
                        if (weight > 0.004f) {
                            val mExp = mask.adjust["exposure"] ?: 0f
                            val mCon = (mask.adjust["contrast"] ?: 0f) / 100f
                            val mHi = (mask.adjust["highlights"] ?: 0f) / 100f
                            val mSh = (mask.adjust["shadows"] ?: 0f) / 100f
                            val mTemp = (mask.adjust["temp"] ?: 0f) / 100f
                            val mTint = (mask.adjust["tint"] ?: 0f) / 100f
                            val mSat = (mask.adjust["saturation"] ?: 0f) / 100f
                            val mClarity = ((mask.adjust["clarity"] ?: 0f) + (mask.adjust["dehaze"] ?: 0f) * 0.5f) / 100f

                            val gain = 2.0f.pow(mExp * weight)
                            r *= gain * (1f + mTemp * 0.22f * weight + mTint * 0.10f * weight)
                            g *= gain * (1f - mTint * 0.14f * weight)
                            b *= gain * (1f - mTemp * 0.22f * weight + mTint * 0.10f * weight)

                            if (abs(mHi) > 0.005f || abs(mSh) > 0.005f) {
                                val ml = (0.2126f * r + 0.7152f * g + 0.0722f * b).coerceIn(0f, 1.5f)
                                val mDelta = (mHi * ((ml - 0.5f) * 2f).coerceIn(0f, 1f) +
                                    mSh * ((0.5f - ml) * 2f).coerceIn(0f, 1f)) * 0.35f * weight
                                r += mDelta
                                g += mDelta
                                b += mDelta
                            }
                            if (abs(mCon) > 0.005f || abs(mClarity) > 0.005f) {
                                val mc = 1f + (mCon * 0.65f + mClarity * 0.24f) * weight
                                r = (r - 0.5f) * mc + 0.5f
                                g = (g - 0.5f) * mc + 0.5f
                                b = (b - 0.5f) * mc + 0.5f
                            }
                            if (abs(mSat) > 0.005f) {
                                val lm = 0.2126f * r + 0.7152f * g + 0.0722f * b
                                val ms = (1f + mSat * weight).coerceIn(0f, 2.2f)
                                r = lm + (r - lm) * ms
                                g = lm + (g - lm) * ms
                                b = lm + (b - lm) * ms
                            }
                        }
                    }
                }

                // Tonal sculpting (highlights / shadows / whites / blacks / dehaze / HDR)
                val luma = (0.2126f * r + 0.7152f * g + 0.0722f * b).coerceIn(0f, 1.5f)
                val hiMask = ((luma - 0.5f) * 2f).coerceIn(0f, 1f)
                val shMask = ((0.5f - luma) * 2f).coerceIn(0f, 1f)
                val toneDelta = highlights * hiMask * 0.35f +
                    shadows * shMask * 0.35f +
                    whites * hiMask * hiMask * 0.22f +
                    blacks * shMask * shMask * 0.22f -
                    dehaze * 0.08f +
                    hdrBoost * hiMask * hiMask
                r += toneDelta
                g += toneDelta
                b += toneDelta

                // Contrast & midtone clarity punch
                val cFac = contrastFactor + clarity * 0.22f
                r = (r - 0.5f) * cFac + 0.5f
                g = (g - 0.5f) * cFac + 0.5f
                b = (b - 0.5f) * cFac + 0.5f

                // Camera Calibration primaries
                if (hasCalibration) {
                    val shW = (1f - luma.coerceIn(0f, 1f)).pow(2f)
                    val sTint = (cal.shadowsTint / 100f) * 0.14f * shW
                    g -= sTint
                    r += sTint * 0.5f
                    b += sTint * 0.5f

                    val r0 = r
                    val g0 = g
                    val b0 = b
                    val rHue = (cal.redHue / 100f) * 0.22f
                    val gHue = (cal.greenHue / 100f) * 0.22f
                    val bHue = (cal.blueHue / 100f) * 0.22f
                    r = r0 + g0 * (-gHue * 0.5f) + b0 * (bHue * 0.45f)
                    g = g0 + r0 * (rHue * 0.6f) + b0 * (-bHue * 0.45f)
                    b = b0 + r0 * (-rHue * 0.3f) + g0 * (gHue * 0.55f)

                    val avgC = (r + g + b) / 3f
                    r = avgC + (r - avgC) * (1f + cal.redSat / 200f)
                    g = avgC + (g - avgC) * (1f + cal.greenSat / 200f)
                    b = avgC + (b - avgC) * (1f + cal.blueSat / 200f)
                }

                // HSL 8-Band Mixer & Point Color (only compute RGB<->HSL when active)
                if (!isBw && (hasMixer || activePointColors.isNotEmpty())) {
                    rgbToHsl(r.coerceIn(0f, 1f), g.coerceIn(0f, 1f), b.coerceIn(0f, 1f), hslTmp)
                    var hDeg = hslTmp[0]
                    var sVal = hslTmp[1]
                    var lVal = hslTmp[2]
                    if (sVal > 0.01f) {
                        if (hasMixer) {
                            var dh = 0f
                            var ds = 0f
                            var dl = 0f
                            for (i in 0 until 8) {
                                val dist = hueDistanceDeg(hDeg, BAND_HUES[i])
                                if (dist < 48f) {
                                    val wBand = (1f - dist / 48f)
                                    val smoothW = wBand * wBand * (3f - 2f * wBand)
                                    dh += mixerHues[i] * 0.32f * smoothW
                                    ds += (mixerSats[i] / 100f) * smoothW
                                    dl += (mixerLums[i] / 100f) * 0.38f * smoothW
                                }
                            }
                            hDeg = (hDeg + dh + 360f) % 360f
                            sVal = (sVal * (1f + ds)).coerceIn(0f, 1f)
                            lVal = (lVal + dl * sVal).coerceIn(0f, 1f)
                        }
                        if (activePointColors.isNotEmpty()) {
                            for (pc in activePointColors) {
                                val hRange = (pc.range * 1.15f).coerceIn(12f, 120f)
                                val dist = hueDistanceDeg(hDeg, pc.srcHue)
                                if (dist < hRange) {
                                    val t = 1f - dist / hRange
                                    val pw = t * t * (3f - 2f * t)
                                    hDeg = (hDeg + pc.hueShift * 0.42f * pw + 360f) % 360f
                                    sVal = (sVal * (1f + (pc.satShift / 100f) * pw)).coerceIn(0f, 1f)
                                    lVal = (lVal + (pc.lumShift / 100f) * 0.35f * pw).coerceIn(0f, 1f)
                                }
                            }
                        }
                        hslToRgb(hDeg, sVal, lVal, hslTmp)
                        r = hslTmp[0]
                        g = hslTmp[1]
                        b = hslTmp[2]
                    }
                }

                // 3-Way Color Grading + Global
                if (hasGrading) {
                    val l0 = luma.coerceIn(0f, 1f)
                    val wSh = (1f - l0).pow(2f) * 0.24f
                    val wHi = l0.pow(2f) * 0.24f
                    val wMd = (1f - abs(l0 - 0.5f) * 2f).coerceIn(0f, 1f) * 0.20f
                    val lDelta = (settings.grading.shadows.lum * wSh +
                        settings.grading.midtones.lum * wMd +
                        settings.grading.highlights.lum * wHi +
                        settings.grading.global.lum * 0.12f) / 100f
                    r += shTint[0] * wSh + mdTint[0] * wMd + hiTint[0] * wHi + glTint[0] * 0.14f + lDelta
                    g += shTint[1] * wSh + mdTint[1] * wMd + hiTint[1] * wHi + glTint[1] * 0.14f + lDelta
                    b += shTint[2] * wSh + mdTint[2] * wMd + hiTint[2] * wHi + glTint[2] * 0.14f + lDelta
                }

                // Vibrance / Saturation / B&W (with B&W 8-band luminance mix)
                val lum2 = 0.2126f * r + 0.7152f * g + 0.0722f * b
                if (isBw) {
                    var bwLum = lum2
                    if (hasBwMix) {
                        rgbToHsl(r.coerceIn(0f, 1f), g.coerceIn(0f, 1f), b.coerceIn(0f, 1f), hslTmp)
                        if (hslTmp[1] > 0.02f) {
                            var bwShift = 0f
                            for (i in 0 until 8) {
                                val dist = hueDistanceDeg(hslTmp[0], BAND_HUES[i])
                                if (dist < 48f) {
                                    val wBand = 1f - dist / 48f
                                    bwShift += (bwWeights[i] / 100f) * 0.35f * wBand * hslTmp[1]
                                }
                            }
                            bwLum = (bwLum + bwShift).coerceIn(0f, 1f)
                        }
                    }
                    r = bwLum
                    g = bwLum
                    b = bwLum
                } else {
                    val maxC = max(r, max(g, b))
                    val minC = min(r, min(g, b))
                    val curSat = (maxC - minC).coerceIn(0f, 1f)
                    val effSat = (satMult + vibAmt * (1f - curSat) * 0.7f).coerceIn(0f, 2.4f)
                    r = lum2 + (r - lum2) * effSat
                    g = lum2 + (g - lum2) * effSat
                    b = lum2 + (b - lum2) * effSat
                }

                // Tone Curve LUTs (ONLY applied when curve is non-identity — exact 1:1 otherwise!)
                if (redLut != null) r = redLut[(r.coerceIn(0f, 1f) * 255f).roundToInt()]
                if (greenLut != null) g = greenLut[(g.coerceIn(0f, 1f) * 255f).roundToInt()]
                if (blueLut != null) b = blueLut[(b.coerceIn(0f, 1f) * 255f).roundToInt()]
                if (masterLut != null) {
                    r = masterLut[(r.coerceIn(0f, 1f) * 255f).roundToInt()]
                    g = masterLut[(g.coerceIn(0f, 1f) * 255f).roundToInt()]
                    b = masterLut[(b.coerceIn(0f, 1f) * 255f).roundToInt()]
                }

                // Vignette
                if (abs(vigAmt) > 0.005f) {
                    val dx = (x * invW - 0.5f) * 2f
                    val dist = sqrt(dx * dx + dy * dy) * 0.7071f
                    val t = ((dist - vigMid) / vigFeather).coerceIn(0f, 1f)
                    val vFactor = 1f + vigAmt * (t * t) * 0.85f
                    r *= vFactor
                    g *= vFactor
                    b *= vFactor
                }

                // Film Grain
                if (grainAmt > 0.001f) {
                    rngState = rngState * 1664525 + 1013904223
                    val noise = (((rngState ushr 16) and 0xFF) / 127.5f - 1f) * grainAmt
                    r += noise
                    g += noise
                    b += noise
                }

                val ri = (r.coerceIn(0f, 1f) * 255f).roundToInt()
                val gi = (g.coerceIn(0f, 1f) * 255f).roundToInt()
                val bi = (b.coerceIn(0f, 1f) * 255f).roundToInt()
                pixels[rowOffset + x] = (0xFF shl 24) or (ri shl 16) or (gi shl 8) or bi
            }
        }

        // 2. Optical Lens Blur (5-shape aperture bokeh + specular highlight boost + saliency focus)
        if (settings.lensBlur.enabled && settings.lensBlur.amount > 0.5f) {
            applyLensBlur(pixels, w, h, settings.lensBlur, draft, subjectMap)
        }

        // Compute final histogram after all passes
        for (px in pixels) {
            val ri = (px shr 16) and 0xFF
            val gi = (px shr 8) and 0xFF
            val bi = px and 0xFF
            val li = (0.2126f * ri + 0.7152f * gi + 0.0722f * bi).toInt().coerceIn(0, 255)
            if (li >= 252) clippedCount++
            histR[ri shr 2]++
            histG[gi shr 2]++
            histB[bi shr 2]++
            histL[li shr 2]++
        }

        val outBmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        outBmp.setPixels(pixels, 0, w, 0, 0, w, h)
        if (working !== source) working.recycle()

        val total = max(w * h, 1)
        return RenderedFrame(
            bitmap = outBmp,
            histogram = HistogramData(
                r = histR,
                g = histG,
                b = histB,
                l = histL,
                hdrClippedPct = (clippedCount.toFloat() / total) * 100f,
            ),
            engineName = "Galleria Studio Engine",
        )
    }

    private fun hasNonGeometricEdits(s: DevelopSettings): Boolean {
        val d = DevelopSettings.DEFAULT
        return s.treatment != d.treatment ||
            s.hdr != d.hdr ||
            s.wb != d.wb ||
            s.light != d.light ||
            s.curve != d.curve ||
            s.color != d.color ||
            s.mixer != d.mixer ||
            s.bwMix != d.bwMix ||
            s.pointColor.isNotEmpty() ||
            s.grading != d.grading ||
            s.effects != d.effects ||
            s.lensBlur.enabled ||
            s.vignette != d.vignette ||
            s.grain != d.grain ||
            s.detail != d.detail ||
            s.optics != d.optics ||
            s.calibration != d.calibration ||
            s.masks.any { it.visible && it.components.isNotEmpty() } ||
            s.spots.isNotEmpty()
    }

    private fun applyHealSpots(
        pixels: IntArray,
        w: Int,
        h: Int,
        spots: List<com.galleria.android.data.model.DevSpot>,
    ) {
        val orig = pixels.copyOf()
        val dim = min(w, h).toFloat().coerceAtLeast(1f)
        for (spot in spots) {
            val tx = (spot.x * w).roundToInt()
            val ty = (spot.y * h).roundToInt()
            val sx = (spot.srcX * w).roundToInt()
            val sy = (spot.srcY * h).roundToInt()
            val rPx = (spot.radius * dim).roundToInt().coerceIn(3, max(w, h) / 4)
            val featherFrac = (spot.feather / 100f).coerceIn(0.1f, 1f)
            val opacity = (spot.opacity / 100f).coerceIn(0.05f, 1f)
            val inner = 1f - featherFrac
            val yMin = (ty - rPx).coerceAtLeast(0)
            val yMax = (ty + rPx).coerceAtMost(h - 1)
            val xMin = (tx - rPx).coerceAtLeast(0)
            val xMax = (tx + rPx).coerceAtMost(w - 1)
            for (py in yMin..yMax) {
                for (px in xMin..xMax) {
                    val dist = hypot((px - tx).toFloat(), (py - ty).toFloat()) / rPx.toFloat()
                    if (dist >= 1f) continue
                    val wAlpha = if (dist <= inner) 1f else 1f - ((dist - inner) / (1f - inner).coerceAtLeast(0.01f))
                    val alpha = (wAlpha * wAlpha * (3f - 2f * wAlpha)) * opacity
                    val srcX = (sx + (px - tx)).coerceIn(0, w - 1)
                    val srcY = (sy + (py - ty)).coerceIn(0, h - 1)
                    val dstC = orig[py * w + px]
                    val srcC = orig[srcY * w + srcX]
                    val dr = (dstC shr 16) and 0xFF
                    val dg = (dstC shr 8) and 0xFF
                    val db = dstC and 0xFF
                    val sr = (srcC shr 16) and 0xFF
                    val sg = (srcC shr 8) and 0xFF
                    val sb = srcC and 0xFF
                    val or = (dr + (sr - dr) * alpha).roundToInt().coerceIn(0, 255)
                    val og = (dg + (sg - dg) * alpha).roundToInt().coerceIn(0, 255)
                    val ob = (db + (sb - db) * alpha).roundToInt().coerceIn(0, 255)
                    pixels[py * w + px] = (0xFF shl 24) or (or shl 16) or (og shl 8) or ob
                }
            }
        }
    }

    private class MaskGrid(val width: Int, val height: Int, val weights: FloatArray)
    private class BokehTap(val dx: Int, val dy: Int, val weight: Float)

    private fun sampleMaskGrid(grid: MaskGrid, nx: Float, ny: Float): Float {
        val fx = nx.coerceIn(0f, 1f) * (grid.width - 1)
        val fy = ny.coerceIn(0f, 1f) * (grid.height - 1)
        val x0 = fx.toInt().coerceIn(0, grid.width - 1)
        val y0 = fy.toInt().coerceIn(0, grid.height - 1)
        val x1 = min(x0 + 1, grid.width - 1)
        val y1 = min(y0 + 1, grid.height - 1)
        val tx = fx - x0
        val ty = fy - y0
        val r0 = y0 * grid.width
        val r1 = y1 * grid.width
        val v00 = grid.weights[r0 + x0]
        val v10 = grid.weights[r0 + x1]
        val v01 = grid.weights[r1 + x0]
        val v11 = grid.weights[r1 + x1]
        return (v00 * (1f - tx) + v10 * tx) * (1f - ty) + (v01 * (1f - tx) + v11 * tx) * ty
    }

    private fun smoothGridInPlace(data: FloatArray, gw: Int, gh: Int, passes: Int) {
        val tmp = FloatArray(data.size)
        repeat(passes) {
            for (y in 0 until gh) {
                val row = y * gw
                for (x in 0 until gw) {
                    val l = max(0, x - 1)
                    val r = min(gw - 1, x + 1)
                    tmp[row + x] = (data[row + l] + data[row + x] * 2f + data[row + r]) * 0.25f
                }
            }
            for (y in 0 until gh) {
                val u = max(0, y - 1) * gw
                val c = y * gw
                val d = min(gh - 1, y + 1) * gw
                for (x in 0 until gw) {
                    data[c + x] = (tmp[u + x] + tmp[c + x] * 2f + tmp[d + x]) * 0.25f
                }
            }
        }
    }

    private fun computeSubjectSaliencyMap(pixels: IntArray, w: Int, h: Int): MaskGrid {
        val maxSide = 96
        val longest = max(w, h).coerceAtLeast(1)
        val scale = min(1f, maxSide.toFloat() / longest.toFloat())
        val gw = (w * scale).roundToInt().coerceIn(8, w)
        val gh = (h * scale).roundToInt().coerceIn(8, h)
        val n = gw * gh
        val rs = FloatArray(n)
        val gs = FloatArray(n)
        val bs = FloatArray(n)
        val lum = FloatArray(n)

        for (gy in 0 until gh) {
            val sy = ((gy.toFloat() / gh) * h).toInt().coerceIn(0, h - 1)
            val sRow = sy * w
            val dRow = gy * gw
            for (gx in 0 until gw) {
                val sx = ((gx.toFloat() / gw) * w).toInt().coerceIn(0, w - 1)
                val c = pixels[sRow + sx]
                val r = ((c shr 16) and 0xFF) / 255f
                val g = ((c shr 8) and 0xFF) / 255f
                val b = (c and 0xFF) / 255f
                val idx = dRow + gx
                rs[idx] = r
                gs[idx] = g
                bs[idx] = b
                lum[idx] = 0.2126f * r + 0.7152f * g + 0.0722f * b
            }
        }

        // Mean border color (sampled along 2px image perimeter)
        var brSum = 0f
        var bgSum = 0f
        var bbSum = 0f
        var bCnt = 0
        for (gy in 0 until gh) {
            for (gx in 0 until gw) {
                if (gx < 2 || gx >= gw - 2 || gy < 2 || gy >= gh - 2) {
                    val idx = gy * gw + gx
                    brSum += rs[idx]
                    bgSum += gs[idx]
                    bbSum += bs[idx]
                    bCnt++
                }
            }
        }
        val invB = 1f / max(bCnt, 1)
        val bR = brSum * invB
        val bG = bgSum * invB
        val bB = bbSum * invB

        val raw = FloatArray(n)
        val invGw = 1f / max(gw - 1, 1)
        val invGh = 1f / max(gh - 1, 1)
        for (gy in 0 until gh) {
            val ym = max(0, gy - 1) * gw
            val yc = gy * gw
            val yp = min(gh - 1, gy + 1) * gw
            val ny = gy * invGh
            for (gx in 0 until gw) {
                val xm = max(0, gx - 1)
                val xp = min(gw - 1, gx + 1)
                val sobelX = -lum[ym + xm] + lum[ym + xp] - 2f * lum[yc + xm] + 2f * lum[yc + xp] - lum[yp + xm] + lum[yp + xp]
                val sobelY = -lum[ym + xm] - 2f * lum[ym + gx] - lum[ym + xp] + lum[yp + xm] + 2f * lum[yp + gx] + lum[yp + xp]
                val edge = min(1f, hypot(sobelX, sobelY) * 0.65f)

                val idx = yc + gx
                val dr = rs[idx] - bR
                val dg = gs[idx] - bG
                val db = bs[idx] - bB
                val colorDist = min(1f, sqrt(dr * dr + dg * dg + db * db) * 1.35f)

                val nx = gx * invGw
                val borderDist = min(min(nx, 1f - nx), min(ny, 1f - ny))
                val edgeFalloff = (borderDist / 0.14f).coerceIn(0.25f, 1f)
                val centerPrior = 1f - 0.18f * hypot((nx - 0.5f) * 1.2f, (ny - 0.5f) * 1.2f).coerceIn(0f, 1f)

                raw[idx] = (colorDist * 0.58f + edge * 0.42f) * edgeFalloff * centerPrior
            }
        }

        smoothGridInPlace(raw, gw, gh, 3)

        var minV = Float.MAX_VALUE
        var maxV = 0f
        for (v in raw) {
            if (v < minV) minV = v
            if (v > maxV) maxV = v
        }
        val span = (maxV - minV).coerceAtLeast(0.05f)
        for (i in 0 until n) {
            val norm = ((raw[i] - minV) / span).coerceIn(0f, 1f)
            // Soft S-curve separation so subject foreground pops cleanly from background
            val t = ((norm - 0.22f) / 0.56f).coerceIn(0f, 1f)
            raw[i] = t * t * (3f - 2f * t)
        }
        return MaskGrid(gw, gh, raw)
    }

    private fun computeSkyMap(pixels: IntArray, w: Int, h: Int): MaskGrid {
        val maxSide = 96
        val longest = max(w, h).coerceAtLeast(1)
        val scale = min(1f, maxSide.toFloat() / longest.toFloat())
        val gw = (w * scale).roundToInt().coerceIn(8, w)
        val gh = (h * scale).roundToInt().coerceIn(8, h)
        val n = gw * gh
        val rs = FloatArray(n)
        val gs = FloatArray(n)
        val bs = FloatArray(n)
        val lum = FloatArray(n)

        for (gy in 0 until gh) {
            val sy = ((gy.toFloat() / gh) * h).toInt().coerceIn(0, h - 1)
            val sRow = sy * w
            val dRow = gy * gw
            for (gx in 0 until gw) {
                val sx = ((gx.toFloat() / gw) * w).toInt().coerceIn(0, w - 1)
                val c = pixels[sRow + sx]
                val r = ((c shr 16) and 0xFF) / 255f
                val g = ((c shr 8) and 0xFF) / 255f
                val b = (c and 0xFF) / 255f
                val idx = dRow + gx
                rs[idx] = r
                gs[idx] = g
                bs[idx] = b
                lum[idx] = 0.2126f * r + 0.7152f * g + 0.0722f * b
            }
        }

        // Seed from top rows that look bright or sky-tinted
        val weights = FloatArray(n)
        val visited = BooleanArray(n)
        val queue = IntArray(n)
        var head = 0
        var tail = 0
        var seedR = 0f
        var seedG = 0f
        var seedB = 0f
        var seedCnt = 0
        val seedRows = min(3, gh)
        for (gy in 0 until seedRows) {
            for (gx in 0 until gw) {
                val idx = gy * gw + gx
                val blueLift = bs[idx] - rs[idx] * 0.85f
                if (lum[idx] > 0.30f || blueLift > 0.05f) {
                    seedR += rs[idx]
                    seedG += gs[idx]
                    seedB += bs[idx]
                    seedCnt++
                    visited[idx] = true
                    weights[idx] = 1f
                    queue[tail++] = idx
                }
            }
        }
        if (seedCnt == 0) {
            for (gx in 0 until gw) {
                seedR += rs[gx]
                seedG += gs[gx]
                seedB += bs[gx]
                visited[gx] = true
                weights[gx] = 0.7f
                queue[tail++] = gx
            }
            seedCnt = gw
        }
        val avgR = seedR / seedCnt
        val avgG = seedG / seedCnt
        val avgB = seedB / seedCnt
        val maxHorizonY = (gh * 0.72f).toInt().coerceAtLeast(1)

        while (head < tail) {
            val cur = queue[head++]
            val cx = cur % gw
            val cy = cur / gw
            if (cy >= maxHorizonY) continue
            val neighbors = intArrayOf(
                if (cx > 0) cur - 1 else -1,
                if (cx < gw - 1) cur + 1 else -1,
                if (cy < gh - 1) cur + gw else -1,
                if (cy > 0) cur - gw else -1,
            )
            for (nb in neighbors) {
                if (nb < 0 || visited[nb]) continue
                val nby = nb / gw
                if (nby > maxHorizonY) continue
                val drStep = rs[nb] - rs[cur]
                val dgStep = gs[nb] - gs[cur]
                val dbStep = bs[nb] - bs[cur]
                val stepDiff = sqrt(drStep * drStep + dgStep * dgStep + dbStep * dbStep)
                val drSeed = rs[nb] - avgR
                val dgSeed = gs[nb] - avgG
                val dbSeed = bs[nb] - avgB
                val seedDiff = sqrt(drSeed * drSeed + dgSeed * dgSeed + dbSeed * dbSeed)
                val skyLike = lum[nb] > 0.22f || (bs[nb] - rs[nb] * 0.85f) > 0.04f
                if (skyLike && stepDiff < 0.16f && seedDiff < 0.42f) {
                    visited[nb] = true
                    val yFade = (1f - (nby.toFloat() / maxHorizonY) * 0.25f).coerceIn(0f, 1f)
                    weights[nb] = ((1f - seedDiff / 0.48f).coerceIn(0.25f, 1f)) * yFade
                    queue[tail++] = nb
                }
            }
        }
        smoothGridInPlace(weights, gw, gh, 2)
        return MaskGrid(gw, gh, weights)
    }

    private fun buildBokehKernel(shape: String, radius: Int, stride: Int): List<BokehTap> {
        val taps = ArrayList<BokehTap>()
        val rF = radius.toFloat().coerceAtLeast(1f)
        val fiveSector = (2.0 * PI / 5.0).toFloat()
        val halfSector = fiveSector * 0.5f
        val cosHalf = cos(halfSector.toDouble()).toFloat()

        var dy = -radius
        while (dy <= radius) {
            var dx = -radius
            while (dx <= radius) {
                val nx = dx / rF
                val ny = dy / rF
                val rn = hypot(nx, ny)
                val w = when (shape) {
                    "bubble" -> when {
                        rn > 1.0f -> 0f
                        rn >= 0.72f -> 1.35f + (rn - 0.72f) * 2.2f
                        else -> 0.28f
                    }
                    "pentagon" -> {
                        if (rn > 1.04f) {
                            0f
                        } else if (rn < 0.001f) {
                            1f
                        } else {
                            val theta = ((atan2(ny.toDouble(), nx.toDouble()).toFloat() + (PI / 2.0).toFloat()) % fiveSector + fiveSector) % fiveSector
                            val maxR = cosHalf / cos((theta - halfSector).toDouble()).toFloat().coerceAtLeast(0.25f)
                            if (rn <= maxR) 1f else 0f
                        }
                    }
                    "ring" -> when {
                        rn > 1.0f || rn < 0.46f -> 0f
                        else -> {
                            val mid = abs(rn - 0.76f) / 0.30f
                            (1.35f - mid * 0.45f).coerceAtLeast(0.45f)
                        }
                    }
                    "catseye" -> {
                        val d1 = hypot(nx - 0.28f, ny)
                        val d2 = hypot(nx + 0.28f, ny)
                        if (d1 <= 0.88f && d2 <= 0.88f) 1f else 0f
                    }
                    else -> {
                        if (rn <= 1.0f) 1f else 0f
                    }
                }
                if (w > 0f) taps.add(BokehTap(dx, dy, w))
                dx += stride
            }
            dy += stride
        }
        if (taps.isEmpty()) taps.add(BokehTap(0, 0, 1f))
        return taps
    }

    private fun applyLensBlur(
        pixels: IntArray,
        w: Int,
        h: Int,
        lb: com.galleria.android.data.model.DevLensBlur,
        draft: Boolean,
        subjectMap: MaskGrid?,
    ) {
        if (w < 4 || h < 4 || lb.amount <= 0.5f) return

        // Downsample into a lightweight bokeh working buffer (<=260px draft / <=420px full):
        // keeps memory under ~1 MB and renders genuine 5-shape aperture bokeh at 60-120fps.
        val maxBlurEdge = if (draft) 260 else 420
        val longest = max(w, h)
        val scale = min(1f, maxBlurEdge.toFloat() / longest.toFloat())
        val bw = (w * scale).roundToInt().coerceIn(4, w)
        val bh = (h * scale).roundToInt().coerceIn(4, h)

        val small = IntArray(bw * bh)
        val smallSpec = FloatArray(bw * bh)
        val smallDefocus = FloatArray(bw * bh)
        val bokehBoost = (lb.bokehBoost / 100f).coerceIn(0f, 1f)
        val fx = lb.focusX.coerceIn(0f, 1f)
        val fy = lb.focusY.coerceIn(0f, 1f)
        val focusRad = (0.10f + (lb.focalRange / 100f) * 0.42f).coerceIn(0.08f, 0.75f)
        val focusSal = if (lb.aiFocus && subjectMap != null) sampleMaskGrid(subjectMap, fx, fy) else 0.5f

        fun computeDefocus(nx: Float, ny: Float): Float {
            val spatialDist = hypot(nx - fx, ny - fy)
            val dist = if (lb.aiFocus && subjectMap != null) {
                val sal = sampleMaskGrid(subjectMap, nx, ny)
                val bgSignal = (1f - sal).coerceIn(0f, 1f)
                val salDiff = abs(sal - focusSal)
                val depthTerm = if (focusSal >= 0.45f) {
                    (bgSignal * 0.76f + salDiff * 0.24f)
                } else {
                    (salDiff * 0.80f + spatialDist * 0.20f)
                }
                depthTerm * 0.82f + spatialDist * 0.26f
            } else {
                spatialDist
            }
            val t = ((dist - focusRad * 0.44f) / (focusRad * 0.88f)).coerceIn(0f, 1f)
            return t * t * (3f - 2f * t)
        }

        for (sy in 0 until bh) {
            val ny = sy.toFloat() / max(bh - 1, 1)
            val srcY = ((sy.toFloat() / bh) * h).toInt().coerceIn(0, h - 1)
            val srcRow = srcY * w
            val dstRow = sy * bw
            for (sx in 0 until bw) {
                val nx = sx.toFloat() / max(bw - 1, 1)
                val srcX = ((sx.toFloat() / bw) * w).toInt().coerceIn(0, w - 1)
                val c = pixels[srcRow + srcX]
                val idx = dstRow + sx
                small[idx] = c
                smallDefocus[idx] = computeDefocus(nx, ny)
                if (bokehBoost > 0.01f) {
                    val r = ((c shr 16) and 0xFF) / 255f
                    val g = ((c shr 8) and 0xFF) / 255f
                    val b = (c and 0xFF) / 255f
                    val l = 0.2126f * r + 0.7152f * g + 0.0722f * b
                    smallSpec[idx] = if (l > 0.68f) {
                        val hi = (l - 0.68f) / 0.32f
                        1f + hi * hi * bokehBoost * 4.6f
                    } else {
                        1f
                    }
                } else {
                    smallSpec[idx] = 1f
                }
            }
        }

        val maxCap = if (draft) 8 else 13
        val maxRadius = (((lb.amount / 100f) * min(bw, bh) * 0.044f).roundToInt())
            .coerceIn(2, min(maxCap, min(bw, bh) / 3).coerceAtLeast(2))
        val nearRadius = (maxRadius * 0.46f).roundToInt().coerceAtLeast(2)
        val stride = if (draft) (if (maxRadius > 5) 2 else 1) else (if (maxRadius > 7) 2 else 1)
        val kernelFar = buildBokehKernel(lb.bokehShape, maxRadius, stride)
        val kernelNear = buildBokehKernel(lb.bokehShape, nearRadius, 1)
        val blurredNear = IntArray(bw * bh)
        val blurredFar = IntArray(bw * bh)

        // Occlusion-weighted aperture kernel convolution: sharp foreground taps are suppressed
        // when blurring background pixels so subjects never bleed halos into the bokeh.
        fun convolveOcclusionAware(kernel: List<BokehTap>, out: IntArray) {
            for (by in 0 until bh) {
                val dstRow = by * bw
                for (bx in 0 until bw) {
                    val cIdx = dstRow + bx
                    val centerDefocus = smallDefocus[cIdx]
                    if (centerDefocus < 0.015f) {
                        out[cIdx] = small[cIdx]
                        continue
                    }
                    var accR = 0f
                    var accG = 0f
                    var accB = 0f
                    var accW = 0f
                    for (tap in kernel) {
                        val sx = (bx + tap.dx).coerceIn(0, bw - 1)
                        val sy = (by + tap.dy).coerceIn(0, bh - 1)
                        val sIdx = sy * bw + sx
                        val tapDefocus = smallDefocus[sIdx]
                        val bgOcclusion = 0.04f + 0.96f * tapDefocus
                        val c = small[sIdx]
                        val wt = tap.weight * bgOcclusion * smallSpec[sIdx]
                        accR += ((c shr 16) and 0xFF) * wt
                        accG += ((c shr 8) and 0xFF) * wt
                        accB += (c and 0xFF) * wt
                        accW += wt
                    }
                    val inv = 1f / accW.coerceAtLeast(1e-4f)
                    out[cIdx] = (0xFF shl 24) or
                        ((accR * inv).roundToInt().coerceIn(0, 255) shl 16) or
                        ((accG * inv).roundToInt().coerceIn(0, 255) shl 8) or
                        (accB * inv).roundToInt().coerceIn(0, 255)
                }
            }
        }

        convolveOcclusionAware(kernelNear, blurredNear)
        convolveOcclusionAware(kernelFar, blurredFar)

        val invW = 1f / max(w - 1, 1)
        val invH = 1f / max(h - 1, 1)
        val maxBx = (bw - 1).toFloat()
        val maxBy = (bh - 1).toFloat()

        for (y in 0 until h) {
            val ny = y * invH
            val row = y * w
            val byF = ny * maxBy
            val by0 = byF.toInt().coerceIn(0, bh - 1)
            val by1 = min(by0 + 1, bh - 1)
            val ty = byF - by0
            val bRow0 = by0 * bw
            val bRow1 = by1 * bw
            for (x in 0 until w) {
                val nx = x * invW
                val mix = computeDefocus(nx, ny)
                if (mix > 0.008f) {
                    val bxF = nx * maxBx
                    val bx0 = bxF.toInt().coerceIn(0, bw - 1)
                    val bx1 = min(bx0 + 1, bw - 1)
                    val tx = bxF - bx0
                    val w00 = (1f - tx) * (1f - ty)
                    val w10 = tx * (1f - ty)
                    val w01 = (1f - tx) * ty
                    val w11 = tx * ty

                    // Smooth two-tier optical CoC transition: sharp -> near bokeh -> full far bokeh
                    val farRatio = ((mix - 0.35f) / 0.65f).coerceIn(0f, 1f)
                    val nearBlend = (mix * 1.45f).coerceIn(0f, 1f)

                    val n00 = blurredNear[bRow0 + bx0]
                    val n10 = blurredNear[bRow0 + bx1]
                    val n01 = blurredNear[bRow1 + bx0]
                    val n11 = blurredNear[bRow1 + bx1]
                    val nr = ((n00 shr 16) and 0xFF) * w00 + ((n10 shr 16) and 0xFF) * w10 +
                        ((n01 shr 16) and 0xFF) * w01 + ((n11 shr 16) and 0xFF) * w11
                    val ng = ((n00 shr 8) and 0xFF) * w00 + ((n10 shr 8) and 0xFF) * w10 +
                        ((n01 shr 8) and 0xFF) * w01 + ((n11 shr 8) and 0xFF) * w11
                    val nb = (n00 and 0xFF) * w00 + (n10 and 0xFF) * w10 +
                        (n01 and 0xFF) * w01 + (n11 and 0xFF) * w11

                    val f00 = blurredFar[bRow0 + bx0]
                    val f10 = blurredFar[bRow0 + bx1]
                    val f01 = blurredFar[bRow1 + bx0]
                    val f11 = blurredFar[bRow1 + bx1]
                    val fr = ((f00 shr 16) and 0xFF) * w00 + ((f10 shr 16) and 0xFF) * w10 +
                        ((f01 shr 16) and 0xFF) * w01 + ((f11 shr 16) and 0xFF) * w11
                    val fg = ((f00 shr 8) and 0xFF) * w00 + ((f10 shr 8) and 0xFF) * w10 +
                        ((f01 shr 8) and 0xFF) * w01 + ((f11 shr 8) and 0xFF) * w11
                    val fb = (f00 and 0xFF) * w00 + (f10 and 0xFF) * w10 +
                        (f01 and 0xFF) * w01 + (f11 and 0xFF) * w11

                    val br = nr + (fr - nr) * farRatio
                    val bg = ng + (fg - ng) * farRatio
                    val bb = nb + (fb - nb) * farRatio

                    val origC = pixels[row + x]
                    val or = (origC shr 16) and 0xFF
                    val og = (origC shr 8) and 0xFF
                    val ob = origC and 0xFF
                    val rr = (or + (br - or) * nearBlend).roundToInt().coerceIn(0, 255)
                    val rg = (og + (bg - og) * nearBlend).roundToInt().coerceIn(0, 255)
                    val rb = (ob + (bb - ob) * nearBlend).roundToInt().coerceIn(0, 255)
                    pixels[row + x] = (0xFF shl 24) or (rr shl 16) or (rg shl 8) or rb
                }
            }
        }
    }

    fun autoEnhance(source: Bitmap, current: DevelopSettings): DevelopSettings {
        val sample = Bitmap.createScaledBitmap(source, 96, 96, true)
        val px = IntArray(96 * 96)
        sample.getPixels(px, 0, 96, 0, 0, 96, 96)
        sample.recycle()

        var sumR = 0.0
        var sumG = 0.0
        var sumB = 0.0
        var sumL = 0.0
        for (c in px) {
            val r = Color.red(c) / 255.0
            val g = Color.green(c) / 255.0
            val b = Color.blue(c) / 255.0
            sumR += r
            sumG += g
            sumB += b
            sumL += 0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        val n = px.size.toDouble()
        val avgL = (sumL / n).toFloat()
        val avgR = (sumR / n).toFloat()
        val avgB = (sumB / n).toFloat()

        val expAdjust = ((0.48f - avgL) * 1.4f).coerceIn(-0.85f, 0.95f)
        val tempAdjust = (6500f + (avgB - avgR) * 2600f).coerceIn(4800f, 8200f)

        return current.copy(
            wb = DevWb(mode = "custom", temp = tempAdjust.roundToInt().toFloat(), tint = 0f),
            light = current.light.copy(
                exposure = (expAdjust * 100f).roundToInt() / 100f,
                contrast = 14f,
                highlights = -18f,
                shadows = 20f,
                whites = 8f,
                blacks = -6f,
            ),
            color = current.color.copy(vibrance = 14f),
        ).sanitized()
    }

    private fun prepareGeometry(
        source: Bitmap,
        settings: DevelopSettings,
        maxEdge: Int,
        applyCrop: Boolean,
    ): Bitmap {
        val oriented = when (settings.orientation) {
            "Rotate90", "Rotate180", "Rotate270" -> {
                val deg = when (settings.orientation) {
                    "Rotate90" -> 90f
                    "Rotate180" -> 180f
                    else -> 270f
                }
                val m = Matrix().apply { postRotate(deg) }
                Bitmap.createBitmap(source, 0, 0, source.width, source.height, m, true)
            }
            else -> source
        }

        val rect = settings.crop.geometry.rect
        val x0 = if (applyCrop) (rect.x0 * oriented.width).roundToInt().coerceIn(0, oriented.width - 1) else 0
        val y0 = if (applyCrop) (rect.y0 * oriented.height).roundToInt().coerceIn(0, oriented.height - 1) else 0
        val cw = if (applyCrop) ((rect.x1 - rect.x0) * oriented.width).roundToInt().coerceIn(1, oriented.width - x0) else oriented.width
        val ch = if (applyCrop) ((rect.y1 - rect.y0) * oriented.height).roundToInt().coerceIn(1, oriented.height - y0) else oriented.height

        val longest = max(cw, ch).coerceAtLeast(1)
        val scale = min(1f, maxEdge.toFloat() / longest.toFloat())
        val outW = (cw * scale).roundToInt().coerceAtLeast(1)
        val outH = (ch * scale).roundToInt().coerceAtLeast(1)

        val out = Bitmap.createBitmap(outW, outH, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(out)
        val matrix = Matrix().apply {
            postTranslate(-x0.toFloat(), -y0.toFloat())
            postScale(scale, scale)
            val uprightVert = when (settings.geometry.upright) {
                "vertical" -> if (abs(settings.geometry.vertical) < 0.5f) -12f else 0f
                "auto" -> if (abs(settings.geometry.vertical) < 0.5f) -8f else 0f
                "full" -> if (abs(settings.geometry.vertical) < 0.5f) -14f else 0f
                else -> 0f
            }
            val uprightHoriz = when (settings.geometry.upright) {
                "full" -> if (abs(settings.geometry.horizontal) < 0.5f) 6f else 0f
                else -> 0f
            }
            val vKey = ((settings.geometry.vertical + uprightVert) / 100f).coerceIn(-1f, 1f) * 0.22f
            val hKey = ((settings.geometry.horizontal + uprightHoriz) / 100f).coerceIn(-1f, 1f) * 0.22f

            val totalAngle = (if (applyCrop) settings.crop.geometry.angle else 0f) + settings.geometry.rotate
            if (abs(totalAngle) > 0.05f) {
                val rad = Math.toRadians(abs(totalAngle).toDouble())
                val a = (outW.toFloat() / outH.toFloat().coerceAtLeast(1f)).coerceIn(0.2f, 5f)
                val c = abs(cos(rad)).toFloat()
                val s = abs(sin(rad)).toFloat()
                val rotScale = max(c + s / a, c + s * a).coerceIn(1f, 2.5f)
                postScale(rotScale, rotScale, outW / 2f, outH / 2f)
                postRotate(totalAngle, outW / 2f, outH / 2f)
            }
            if (abs(vKey) > 0.002f || abs(hKey) > 0.002f) {
                val wf = outW.toFloat()
                val hf = outH.toFloat()
                val inscribe = 1f + abs(vKey) * 1.15f + abs(hKey) * 1.15f
                postScale(inscribe, inscribe, wf / 2f, hf / 2f)
                val persp = Matrix()
                val srcPts = floatArrayOf(0f, 0f, wf, 0f, wf, hf, 0f, hf)
                val topInset = if (vKey > 0f) wf * vKey else 0f
                val botInset = if (vKey < 0f) wf * (-vKey) else 0f
                val leftInset = if (hKey > 0f) hf * hKey else 0f
                val rightInset = if (hKey < 0f) hf * (-hKey) else 0f
                val dstPts = floatArrayOf(
                    topInset, leftInset,
                    wf - topInset, rightInset,
                    wf - botInset, hf - rightInset,
                    botInset, hf - leftInset,
                )
                if (persp.setPolyToPoly(srcPts, 0, dstPts, 0, 4)) {
                    postConcat(persp)
                }
            }
            val geomScale = (settings.geometry.scale / 100f).coerceIn(0.5f, 1.5f)
            val aspectScaleX = (1f + settings.geometry.aspect / 250f).coerceIn(0.6f, 1.4f)
            if (abs(geomScale - 1f) > 0.005f || abs(aspectScaleX - 1f) > 0.005f) {
                postScale(geomScale * aspectScaleX, geomScale, outW / 2f, outH / 2f)
            }
            if (abs(settings.geometry.offsetX) > 0.5f || abs(settings.geometry.offsetY) > 0.5f) {
                postTranslate(
                    (settings.geometry.offsetX / 100f) * outW * 0.25f,
                    (settings.geometry.offsetY / 100f) * outH * 0.25f,
                )
            }
            if (settings.crop.flipH || settings.crop.flipV) {
                postScale(
                    if (settings.crop.flipH) -1f else 1f,
                    if (settings.crop.flipV) -1f else 1f,
                    outW / 2f,
                    outH / 2f,
                )
            }
        }
        canvas.drawBitmap(oriented, matrix, Paint(Paint.FILTER_BITMAP_FLAG))
        if (oriented !== source) oriented.recycle()
        return out
    }

    /**
     * Returns true when `points` represents the exact identity diagonal `y = x`.
     */
    fun isIdentityCurve(points: List<DevPoint>): Boolean {
        if (points.size < 2) return true
        return points.all { abs(it.x - it.y) < 0.0015f }
    }

    /**
     * Exact Fritsch-Carlson monotone cubic Hermite spline LUT evaluation:
     * - Produces exact mathematical identity `lut[i] == i / 255f` for default `[(0,0), (1,1)]`
     *   (fixes the smoothstep S-curve bug that blew out/darkened unmodified photos!).
     * - Prevents overshoot and ringing when users sculpt photographic S-curves.
     */
    fun evaluateCurveLut(points: List<DevPoint>): FloatArray {
        val lut = FloatArray(256)
        if (isIdentityCurve(points)) {
            for (i in 0..255) lut[i] = i / 255f
            return lut
        }
        val sorted = points.sortedBy { it.x }
        val n = sorted.size
        val h = FloatArray(n - 1)
        val delta = FloatArray(n - 1)
        for (i in 0 until n - 1) {
            h[i] = (sorted[i + 1].x - sorted[i].x).coerceAtLeast(1e-5f)
            delta[i] = (sorted[i + 1].y - sorted[i].y) / h[i]
        }
        val m = FloatArray(n)
        m[0] = delta[0]
        m[n - 1] = delta[n - 2]
        for (i in 1 until n - 1) {
            m[i] = if (delta[i - 1] * delta[i] <= 0f) 0f else (delta[i - 1] + delta[i]) * 0.5f
        }
        for (i in 0 until n - 1) {
            if (abs(delta[i]) < 1e-6f) {
                m[i] = 0f
                m[i + 1] = 0f
            } else {
                val a = m[i] / delta[i]
                val b = m[i + 1] / delta[i]
                val sq = a * a + b * b
                if (sq > 9f) {
                    val tau = 3f / sqrt(sq)
                    m[i] = tau * a * delta[i]
                    m[i + 1] = tau * b * delta[i]
                }
            }
        }

        for (i in 0..255) {
            val x = i / 255f
            if (x <= sorted.first().x) {
                lut[i] = sorted.first().y.coerceIn(0f, 1f)
                continue
            }
            if (x >= sorted.last().x) {
                lut[i] = sorted.last().y.coerceIn(0f, 1f)
                continue
            }
            var seg = 0
            while (seg < n - 2 && x > sorted[seg + 1].x) seg++
            val dx = h[seg]
            val t = ((x - sorted[seg].x) / dx).coerceIn(0f, 1f)
            val t2 = t * t
            val t3 = t2 * t
            val h00 = 2f * t3 - 3f * t2 + 1f
            val h10 = t3 - 2f * t2 + t
            val h01 = -2f * t3 + 3f * t2
            val h11 = t3 - t2
            val y = h00 * sorted[seg].y + h10 * dx * m[seg] + h01 * sorted[seg + 1].y + h11 * dx * m[seg + 1]
            lut[i] = y.coerceIn(0f, 1f)
        }
        return lut
    }

    private fun wheelRgb(hueDeg: Float, sat: Float): FloatArray {
        if (sat <= 0.001f) return floatArrayOf(0f, 0f, 0f)
        val rad = Math.toRadians(hueDeg.toDouble())
        val r = cos(rad).toFloat() * sat
        val g = cos(rad - 2.0943951).toFloat() * sat
        val b = sin(rad - 0.5235988).toFloat() * sat
        return floatArrayOf(r, g, b)
    }

    private fun evalMaskWeight(
        mask: DevMask,
        nx: Float,
        ny: Float,
        r: Float,
        g: Float,
        b: Float,
        subjectMap: MaskGrid? = null,
        skyMap: MaskGrid? = null,
    ): Float {
        val shape = mask.components.firstOrNull()?.shape ?: return 0f
        return when (shape.kind) {
            "linear" -> {
                val s = shape.start ?: return 0f
                val e = shape.end ?: return 0f
                val dx = e.x - s.x
                val dy = e.y - s.y
                val lenSq = (dx * dx + dy * dy).coerceAtLeast(0.0001f)
                val proj = ((nx - s.x) * dx + (ny - s.y) * dy) / lenSq
                (1f - proj.coerceIn(0f, 1f))
            }
            "brush" -> {
                val strokes = shape.strokes ?: return 0f
                var alpha = 0f
                for (stroke in strokes) {
                    val pts = stroke.points
                    if (pts.isEmpty()) continue
                    val rad = stroke.size.coerceIn(0.01f, 0.35f)
                    val radSq = rad * rad
                    val feather = (stroke.feather / 100f).coerceIn(0.1f, 1f)
                    val inner = 1f - feather
                    val flow = (stroke.flow / 100f).coerceIn(0.05f, 1f)

                    // Continuous point-to-segment distance produces silky smooth capsules
                    // instead of scalloped discrete beads, with squared-distance early exits.
                    var minDistSq = Float.MAX_VALUE
                    if (pts.size == 1) {
                        val dx = nx - pts[0].x
                        val dy = ny - pts[0].y
                        minDistSq = dx * dx + dy * dy
                    } else {
                        for (i in 0 until pts.size - 1) {
                            val ax = pts[i].x
                            val ay = pts[i].y
                            val bx = pts[i + 1].x
                            val by = pts[i + 1].y
                            // Fast segment AABB reject
                            if (nx < min(ax, bx) - rad || nx > max(ax, bx) + rad ||
                                ny < min(ay, by) - rad || ny > max(ay, by) + rad
                            ) {
                                continue
                            }
                            val abx = bx - ax
                            val aby = by - ay
                            val abLenSq = abx * abx + aby * aby
                            val proj = if (abLenSq < 1e-7f) {
                                0f
                            } else {
                                (((nx - ax) * abx + (ny - ay) * aby) / abLenSq).coerceIn(0f, 1f)
                            }
                            val cx = ax + proj * abx
                            val cy = ay + proj * aby
                            val dx = nx - cx
                            val dy = ny - cy
                            val dSq = dx * dx + dy * dy
                            if (dSq < minDistSq) minDistSq = dSq
                        }
                    }

                    if (minDistSq < radSq) {
                        val norm = sqrt(minDistSq) / rad
                        val falloff = if (norm <= inner) 1f else 1f - ((norm - inner) / (1f - inner).coerceAtLeast(0.01f))
                        val contrib = falloff * falloff * (3f - 2f * falloff) * flow
                        alpha = if (stroke.erase) {
                            (alpha * (1f - contrib)).coerceIn(0f, 1f)
                        } else {
                            (alpha + contrib * (1f - alpha)).coerceIn(0f, 1f)
                        }
                    }
                }
                alpha
            }
            "luminance_range" -> {
                val lumPct = ((0.2126f * r + 0.7152f * g + 0.0722f * b) * 100f).coerceIn(0f, 100f)
                val lo = shape.min ?: 20f
                val hi = shape.max ?: 80f
                val f = (shape.feather ?: 15f).coerceAtLeast(2f)
                val lowFade = ((lumPct - (lo - f)) / f).coerceIn(0f, 1f)
                val highFade = (((hi + f) - lumPct) / f).coerceIn(0f, 1f)
                min(lowFade, highFade)
            }
            "color_range" -> {
                val tmp = FloatArray(3)
                rgbToHsl(r.coerceIn(0f, 1f), g.coerceIn(0f, 1f), b.coerceIn(0f, 1f), tmp)
                val targetHue = shape.hue ?: 210f
                val tol = (shape.tolerance ?: 35f).coerceIn(5f, 180f)
                val feather = (shape.feather ?: 15f).coerceAtLeast(3f)
                val dist = hueDistanceDeg(tmp[0], targetHue)
                val satGate = (tmp[1] / 0.14f).coerceIn(0f, 1f)
                val hueWeight = if (dist <= tol) 1f else (1f - (dist - tol) / feather).coerceIn(0f, 1f)
                hueWeight * satGate
            }
            "ai_sky" -> {
                if (skyMap != null) {
                    sampleMaskGrid(skyMap, nx, ny)
                } else {
                    val lum = (0.2126f * r + 0.7152f * g + 0.0722f * b).coerceIn(0f, 1f)
                    val topBias = (1f - ((ny - 0.12f) / 0.56f).coerceIn(0f, 1f))
                    val brightOrBlue = max(((lum - 0.32f) / 0.45f).coerceIn(0f, 1f), ((b - r * 0.8f) * 2.2f).coerceIn(0f, 1f))
                    (topBias * (0.35f + 0.65f * brightOrBlue)).coerceIn(0f, 1f)
                }
            }
            "ai_subject" -> {
                if (subjectMap != null) {
                    sampleMaskGrid(subjectMap, nx, ny)
                } else {
                    val d = hypot((nx - 0.5f) / 0.34f, (ny - 0.48f) / 0.42f)
                    val t = (1f - ((d - 0.55f) / 0.55f)).coerceIn(0f, 1f)
                    t * t * (3f - 2f * t)
                }
            }
            "ai_background" -> {
                if (subjectMap != null) {
                    1f - sampleMaskGrid(subjectMap, nx, ny)
                } else {
                    val d = hypot((nx - 0.5f) / 0.34f, (ny - 0.48f) / 0.42f)
                    val t = (1f - ((d - 0.55f) / 0.55f)).coerceIn(0f, 1f)
                    1f - (t * t * (3f - 2f * t))
                }
            }
            else -> {
                val c = shape.center ?: return 0f
                val rx = (shape.rx ?: 0.25f).coerceAtLeast(0.02f)
                val ry = (shape.ry ?: rx).coerceAtLeast(0.02f)
                val featherFrac = ((shape.feather ?: 50f) / 100f).coerceIn(0.05f, 1f)
                val d = sqrt(((nx - c.x) / rx).pow(2f) + ((ny - c.y) / ry).pow(2f))
                val inner = (1f - featherFrac).coerceAtLeast(0f)
                if (d <= inner) 1f else if (d >= 1f) 0f else 1f - ((d - inner) / (1f - inner))
            }
        }
    }

    private fun hueDistanceDeg(a: Float, b: Float): Float {
        val d = abs(a - b) % 360f
        return if (d > 180f) 360f - d else d
    }

    private fun rgbToHsl(r: Float, g: Float, b: Float, out: FloatArray) {
        val maxC = max(r, max(g, b))
        val minC = min(r, min(g, b))
        val l = (maxC + minC) * 0.5f
        val d = maxC - minC
        if (d < 1e-5f) {
            out[0] = 0f
            out[1] = 0f
            out[2] = l
            return
        }
        val s = if (l > 0.5f) d / (2f - maxC - minC).coerceAtLeast(1e-5f) else d / (maxC + minC).coerceAtLeast(1e-5f)
        var h = when (maxC) {
            r -> ((g - b) / d) + (if (g < b) 6f else 0f)
            g -> ((b - r) / d) + 2f
            else -> ((r - g) / d) + 4f
        }
        h *= 60f
        out[0] = h
        out[1] = s.coerceIn(0f, 1f)
        out[2] = l.coerceIn(0f, 1f)
    }

    private fun hslToRgb(hDeg: Float, s: Float, l: Float, out: FloatArray) {
        if (s < 1e-5f) {
            out[0] = l
            out[1] = l
            out[2] = l
            return
        }
        val q = if (l < 0.5f) l * (1f + s) else l + s - l * s
        val p = 2f * l - q
        val h = ((hDeg % 360f) + 360f) % 360f / 360f
        out[0] = hue2rgb(p, q, h + 1f / 3f)
        out[1] = hue2rgb(p, q, h)
        out[2] = hue2rgb(p, q, h - 1f / 3f)
    }

    private fun hue2rgb(p: Float, q: Float, tIn: Float): Float {
        var t = tIn
        if (t < 0f) t += 1f
        if (t > 1f) t -= 1f
        return when {
            t < 1f / 6f -> p + (q - p) * 6f * t
            t < 0.5f -> q
            t < 2f / 3f -> p + (q - p) * (2f / 3f - t) * 6f
            else -> p
        }
    }
}
