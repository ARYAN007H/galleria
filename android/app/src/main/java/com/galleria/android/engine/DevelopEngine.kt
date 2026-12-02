package com.galleria.android.engine

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import com.galleria.android.data.model.DevColor
import com.galleria.android.data.model.DevLight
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
import kotlin.math.abs
import kotlin.math.cos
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
 * - Uses the Rust LightCraft v0.21 JNI library (`libgalleria_android.so`) when loaded on device.
 * - Transparently falls back to the high-speed Kotlin pixel/LUT engine on builds or devices
 *   where the native library is unavailable.
 */
class DevelopSessionController {
    private var loadedSourceKey: String? = null
    private var nativeLoaded: Boolean = false
    private var fallbackProxy: Bitmap? = null

    // Ping-pong reusable bitmaps eliminate multi-MB per-frame GC allocation during 60fps dial scrubbing
    private val bitmapPoolLock = Any()
    private val previewPool = arrayOfNulls<Bitmap>(2)
    private var poolCursor = 0

    val isUsingNativeEngine: Boolean
        get() = NativeLightCraftBridge.isNativeAvailable && nativeLoaded

    val engineLabel: String
        get() = if (NativeLightCraftBridge.isNativeAvailable) "LightCraft v0.21 Rust" else "Galleria Kotlin Engine"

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
            val nativeFrame = runCatching {
                val ticket = NativeLightCraftBridge.nativeNextTicket()
                val packet = NativeLightCraftBridge.nativeRenderPreview(
                    ticket = ticket,
                    settingsJson = clean.toJson(),
                    draft = draft,
                    maxPreviewEdge = if (draft) min(maxEdge, 480) else maxEdge,
                    applyCrop = applyCrop,
                )
                decodeGlrfPacket(packet)
            }.getOrNull()
            if (nativeFrame != null) return@withContext nativeFrame
        }

        val src = fallbackProxy ?: return@withContext null
        KotlinFallbackDevelopEngine.render(
            source = src,
            settings = clean,
            draft = draft,
            maxEdge = if (draft) min(maxEdge, 420) else maxEdge,
            applyCrop = applyCrop,
        )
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

    private fun acquireReusableBitmap(w: Int, h: Int): Bitmap = synchronized(bitmapPoolLock) {
        val slot = poolCursor and 1
        poolCursor = (poolCursor + 1) and 1
        val existing = previewPool[slot]
        if (existing != null && !existing.isRecycled && existing.isMutable && existing.width == w && existing.height == h) {
            existing
        } else {
            val fresh = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            previewPool[slot] = fresh
            fresh
        }
    }

    private fun decodeGlrfPacket(packet: ByteArray): RenderedFrame? {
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

        val bitmap = acquireReusableBitmap(w, h)
        bitmap.copyPixelsFromBuffer(ByteBuffer.wrap(packet, pixelOffset, expectedPixels.toInt()))
        return RenderedFrame(bitmap = bitmap, histogram = hist, engineName = "LightCraft v0.21 Rust")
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
}

/**
 * Pure-Kotlin high-speed non-destructive pixel pipeline used as a seamless fallback when the
 * native Rust library is not present (e.g. JVM unit tests or non-NDK debug runs).
 */
object KotlinFallbackDevelopEngine {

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

        val expMult = 2.0f.pow(settings.light.exposure)
        val contrastFactor = 1f + (settings.light.contrast / 100f) * 0.72f
        val highlights = settings.light.highlights / 100f
        val shadows = settings.light.shadows / 100f
        val whites = settings.light.whites / 100f
        val blacks = settings.light.blacks / 100f
        val clarity = (settings.effects.clarity + settings.effects.dehaze * 0.5f) / 100f

        val tempShift = ((settings.wb.temp - 6500f) / 4500f).coerceIn(-0.45f, 0.45f)
        val tintShift = (settings.wb.tint / 150f).coerceIn(-0.35f, 0.35f)
        val wbR = 1f + tempShift * 0.32f + tintShift * 0.14f
        val wbG = 1f - tintShift * 0.22f
        val wbB = 1f - tempShift * 0.34f + tintShift * 0.12f

        val satMult = 1f + settings.color.saturation / 100f
        val vibAmt = settings.color.vibrance / 100f
        val isBw = settings.treatment == "bw"

        val vigAmt = settings.vignette.amount / 100f
        val vigMid = (settings.vignette.midpoint / 100f).coerceIn(0.05f, 0.95f)
        val vigFeather = (settings.vignette.feather / 100f).coerceIn(0.15f, 1f)
        val grainAmt = if (draft) 0f else (settings.grain.amount / 100f) * 0.14f

        val shTint = wheelRgb(settings.grading.shadows.hue, settings.grading.shadows.sat / 100f)
        val mdTint = wheelRgb(settings.grading.midtones.hue, settings.grading.midtones.sat / 100f)
        val hiTint = wheelRgb(settings.grading.highlights.hue, settings.grading.highlights.sat / 100f)
        val hasGrading = settings.grading.shadows.sat > 0.5f ||
            settings.grading.midtones.sat > 0.5f ||
            settings.grading.highlights.sat > 0.5f

        val masterLut = buildCurveLut(settings.curve.master)
        val redLut = buildCurveLut(settings.curve.red)
        val greenLut = buildCurveLut(settings.curve.green)
        val blueLut = buildCurveLut(settings.curve.blue)

        val activeMasks = settings.masks.filter { it.visible && it.components.isNotEmpty() }

        val histR = IntArray(64)
        val histG = IntArray(64)
        val histB = IntArray(64)
        val histL = IntArray(64)
        var clippedCount = 0

        val invW = 1f / max(w - 1, 1)
        val invH = 1f / max(h - 1, 1)
        var rngState = settings.grain.seed.takeIf { it != 0 } ?: 1337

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

                // Local masks (radial / linear gradient)
                if (activeMasks.isNotEmpty()) {
                    val nx = x * invW
                    for (mask in activeMasks) {
                        var weight = evalMaskWeight(mask, nx, ny)
                        if (mask.invert) weight = 1f - weight
                        if (weight > 0.004f) {
                            val mExp = mask.adjust["exposure"] ?: 0f
                            val mTemp = (mask.adjust["temp"] ?: 0f) / 100f
                            val mSat = (mask.adjust["saturation"] ?: 0f) / 100f
                            val gain = 2.0f.pow(mExp * weight)
                            r *= gain * (1f + mTemp * 0.2f * weight)
                            g *= gain
                            b *= gain * (1f - mTemp * 0.2f * weight)
                            if (abs(mSat) > 0.01f) {
                                val lm = 0.2126f * r + 0.7152f * g + 0.0722f * b
                                val ms = 1f + mSat * weight
                                r = lm + (r - lm) * ms
                                g = lm + (g - lm) * ms
                                b = lm + (b - lm) * ms
                            }
                        }
                    }
                }

                // Tonal sculpting (highlights / shadows / whites / blacks)
                val luma = (0.2126f * r + 0.7152f * g + 0.0722f * b).coerceIn(0f, 1.5f)
                val hiMask = ((luma - 0.5f) * 2f).coerceIn(0f, 1f)
                val shMask = ((0.5f - luma) * 2f).coerceIn(0f, 1f)
                val toneDelta = highlights * hiMask * 0.35f +
                    shadows * shMask * 0.35f +
                    whites * hiMask * hiMask * 0.22f +
                    blacks * shMask * shMask * 0.22f
                r += toneDelta
                g += toneDelta
                b += toneDelta

                // Contrast & midtone clarity punch
                val cFac = contrastFactor + clarity * 0.22f
                r = (r - 0.5f) * cFac + 0.5f
                g = (g - 0.5f) * cFac + 0.5f
                b = (b - 0.5f) * cFac + 0.5f

                // 3-Way Color Grading
                if (hasGrading) {
                    val l0 = luma.coerceIn(0f, 1f)
                    val wSh = (1f - l0).pow(2f) * 0.24f
                    val wHi = l0.pow(2f) * 0.24f
                    val wMd = (1f - abs(l0 - 0.5f) * 2f).coerceIn(0f, 1f) * 0.20f
                    r += shTint[0] * wSh + mdTint[0] * wMd + hiTint[0] * wHi
                    g += shTint[1] * wSh + mdTint[1] * wMd + hiTint[1] * wHi
                    b += shTint[2] * wSh + mdTint[2] * wMd + hiTint[2] * wHi
                }

                // Vibrance / Saturation / B&W
                val lum2 = 0.2126f * r + 0.7152f * g + 0.0722f * b
                if (isBw) {
                    r = lum2
                    g = lum2
                    b = lum2
                } else {
                    val maxC = max(r, max(g, b))
                    val minC = min(r, min(g, b))
                    val curSat = (maxC - minC).coerceIn(0f, 1f)
                    val effSat = (satMult + vibAmt * (1f - curSat) * 0.7f).coerceIn(0f, 2.4f)
                    r = lum2 + (r - lum2) * effSat
                    g = lum2 + (g - lum2) * effSat
                    b = lum2 + (b - lum2) * effSat
                }

                // Tone Curve LUTs
                val rIdx = (r.coerceIn(0f, 1f) * 255f).toInt()
                val gIdx = (g.coerceIn(0f, 1f) * 255f).toInt()
                val bIdx = (b.coerceIn(0f, 1f) * 255f).toInt()
                r = masterLut[(redLut[rIdx] * 255f).toInt().coerceIn(0, 255)]
                g = masterLut[(greenLut[gIdx] * 255f).toInt().coerceIn(0, 255)]
                b = masterLut[(blueLut[bIdx] * 255f).toInt().coerceIn(0, 255)]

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

                val ri = (r.coerceIn(0f, 1f) * 255f).toInt()
                val gi = (g.coerceIn(0f, 1f) * 255f).toInt()
                val bi = (b.coerceIn(0f, 1f) * 255f).toInt()
                val li = (0.2126f * ri + 0.7152f * gi + 0.0722f * bi).toInt().coerceIn(0, 255)
                if (li >= 252) clippedCount++

                histR[ri shr 2]++
                histG[gi shr 2]++
                histB[bi shr 2]++
                histL[li shr 2]++

                pixels[rowOffset + x] = (0xFF shl 24) or (ri shl 16) or (gi shl 8) or bi
            }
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
            engineName = "Galleria Kotlin Engine",
        )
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
            if (applyCrop && abs(settings.crop.geometry.angle) > 0.05f) {
                val rad = Math.toRadians(abs(settings.crop.geometry.angle).toDouble())
                val a = (outW.toFloat() / outH.toFloat().coerceAtLeast(1f)).coerceIn(0.2f, 5f)
                val c = abs(cos(rad)).toFloat()
                val s = abs(kotlin.math.sin(rad)).toFloat()
                val rotScale = max(c + s / a, c + s * a).coerceIn(1f, 2.5f)
                postScale(rotScale, rotScale, outW / 2f, outH / 2f)
                postRotate(settings.crop.geometry.angle, outW / 2f, outH / 2f)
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

    private fun buildCurveLut(points: List<com.galleria.android.data.model.DevPoint>): FloatArray {
        val lut = FloatArray(256)
        val sorted = if (points.size >= 2) points.sortedBy { it.x } else listOf(
            com.galleria.android.data.model.DevPoint(0f, 0f),
            com.galleria.android.data.model.DevPoint(1f, 1f),
        )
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
            while (seg < sorted.size - 2 && x > sorted[seg + 1].x) seg++
            val p0 = sorted[seg]
            val p1 = sorted[seg + 1]
            val span = (p1.x - p0.x).coerceAtLeast(0.0001f)
            val t = ((x - p0.x) / span).coerceIn(0f, 1f)
            // Smoothstep interpolation for photographic curve feel
            val smooth = t * t * (3f - 2f * t)
            lut[i] = (p0.y + (p1.y - p0.y) * smooth).coerceIn(0f, 1f)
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
        mask: com.galleria.android.data.model.DevMask,
        nx: Float,
        ny: Float,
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
}
