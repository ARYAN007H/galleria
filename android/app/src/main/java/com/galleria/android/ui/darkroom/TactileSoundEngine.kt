package com.galleria.android.ui.darkroom

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.SoundPool
import android.os.SystemClock
import androidx.compose.runtime.compositionLocalOf
import java.io.File
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Collections
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * User-configurable tactile feedback preferences exposed in Settings.
 */
data class TactileFeedbackConfig(
    val hapticsEnabled: Boolean = true,
    val soundEnabled: Boolean = true,
)

/**
 * Shared runtime flags synced from DataStore preferences in [com.galleria.android.MainActivity]
 * so every screen (Darkroom, Frame Atelier, Detail, Crop/Masks, Storyboards) immediately obeys
 * the user's Settings toggles without needing extra parameter threading.
 */
object TactileFeedbackRuntime {
    @Volatile
    var hapticsEnabled: Boolean = true

    @Volatile
    var soundEnabled: Boolean = true
}

val LocalTactileFeedbackConfig = compositionLocalOf { TactileFeedbackConfig() }
val LocalTactileSoundEngine = compositionLocalOf<TactileSoundEngine?> { null }

/**
 * Pure deterministic acoustic synthesizer for precision camera-lens / watch-crown mechanical detents.
 *
 * Each detent is an ultra-short (4.2–6.8 ms) damped anodized-metal micro-impulse followed by
 * digital silence padded out to [MIN_WAV_SAMPLES] (32 ms at 48 kHz) so Android 14/15
 * `MediaExtractor` / vendor AudioFlinger pipelines always decode a clean, standard-sized WAV
 * while the audible click stays bone-dry, crisp, and mechanical.
 */
object TactileWaveforms {
    const val SAMPLE_RATE = 48_000

    /** Minimum WAV length (32 ms @ 48 kHz = 1,536 samples = 3,072 PCM bytes) for OEM decoder safety. */
    const val MIN_WAV_SAMPLES = 1_536

    /**
     * Builds a short mono PCM-16 mechanical click waveform for [event], padded with trailing
     * digital silence to [MIN_WAV_SAMPLES].
     */
    fun buildPcm16(event: DialHapticEvent): ShortArray {
        val activeMs = when (event) {
            DialHapticEvent.TICK -> 4.2
            DialHapticEvent.ZERO_DETENT -> 6.0
            DialHapticEvent.BOUNDARY -> 6.8
            DialHapticEvent.NONE -> 0.0
        }
        val activeSamples = ((SAMPLE_RATE * activeMs) / 1000.0).roundToInt().coerceAtLeast(0)
        if (activeSamples == 0) return ShortArray(0)

        val totalSamples = maxOf(activeSamples, MIN_WAV_SAMPLES)
        val pcm = ShortArray(totalSamples)
        var rng = when (event) {
            DialHapticEvent.TICK -> 0x5EED1234L
            DialHapticEvent.ZERO_DETENT -> 0x7A91B42FL
            DialHapticEvent.BOUNDARY -> 0x3C4D5E6FL
            DialHapticEvent.NONE -> 1L
        }

        // Ultra-tight damped anodized-metal aperture detent + crisp micro-impulse transient
        val (f1, f2, decayMs, noiseDecayMs, peakGain) = when (event) {
            DialHapticEvent.TICK -> WaveformParams(2480.0, 5120.0, 0.78, 0.36, 0.64)
            DialHapticEvent.ZERO_DETENT -> WaveformParams(1540.0, 3280.0, 1.32, 0.48, 0.80)
            DialHapticEvent.BOUNDARY -> WaveformParams(920.0, 1980.0, 1.65, 0.56, 0.74)
            DialHapticEvent.NONE -> WaveformParams(1000.0, 2000.0, 1.0, 0.5, 0.0)
        }

        var prevNoise = 0.0
        val attackSamples = (SAMPLE_RATE * 0.00014).coerceAtLeast(2.0) // 0.14ms crisp de-pop ramp

        for (i in 0 until activeSamples) {
            val tSec = i.toDouble() / SAMPLE_RATE
            val tMs = tSec * 1000.0

            // Fast deterministic LCG noise high-passed for crisp dry metal detent transient
            rng = rng * 6364136223846793005L + 1442695040888963407L
            val white = ((rng ushr 33).toDouble() / 2147483647.0) * 2.0 - 1.0
            val hpNoise = white - prevNoise * 0.84
            prevNoise = white

            val attackEnv = (i / attackSamples).coerceIn(0.0, 1.0)
            val bodyEnv = exp(-tMs / decayMs)
            val clickEnv = exp(-tMs / noiseDecayMs)
            // Fade active transient cleanly to zero over its final 12% before the silent tail
            val tailRatio = i.toDouble() / activeSamples.toDouble()
            val tailEnv = if (tailRatio > 0.88) ((1.0 - tailRatio) / 0.12).coerceIn(0.0, 1.0) else 1.0

            val tone = 0.62 * sin(2.0 * PI * f1 * tSec) + 0.38 * sin(2.0 * PI * f2 * tSec)
            val sample = (tone * bodyEnv * 0.56 + hpNoise * clickEnv * 0.48) * attackEnv * tailEnv * peakGain
            val clamped = sample.coerceIn(-0.98, 0.98)
            pcm[i] = (clamped * Short.MAX_VALUE).roundToInt().toShort()
        }
        return pcm
    }

    /** Wraps raw mono PCM-16 samples in a standard 44-byte RIFF/WAV header for SoundPool loading. */
    fun encodeWav(pcm: ShortArray, sampleRate: Int = SAMPLE_RATE): ByteArray {
        val dataBytes = pcm.size * 2
        val buf = ByteBuffer.allocate(44 + dataBytes).order(ByteOrder.LITTLE_ENDIAN)
        buf.put("RIFF".toByteArray(Charsets.US_ASCII))
        buf.putInt(36 + dataBytes)
        buf.put("WAVE".toByteArray(Charsets.US_ASCII))
        buf.put("fmt ".toByteArray(Charsets.US_ASCII))
        buf.putInt(16) // PCM chunk size
        buf.putShort(1) // PCM format
        buf.putShort(1) // mono
        buf.putInt(sampleRate)
        buf.putInt(sampleRate * 2) // byte rate
        buf.putShort(2) // block align
        buf.putShort(16) // bits per sample
        buf.put("data".toByteArray(Charsets.US_ASCII))
        buf.putInt(dataBytes)
        for (s in pcm) {
            buf.putShort(s)
        }
        return buf.array()
    }

    private data class WaveformParams(
        val f1: Double,
        val f2: Double,
        val decayMs: Double,
        val noiseDecayMs: Double,
        val peakGain: Double,
    )
}

/**
 * Low-latency mechanical click engine backed by Android [SoundPool].
 *
 * - Never blocks the UI thread: WAV preparation and `SoundPool.play` execute on a dedicated
 *   single-thread background daemon executor.
 * - Waits for `SoundPool.OnLoadCompleteListener` (`status == 0`) before playing any sample ID.
 * - Never requests audio focus (music/podcasts keep playing uninterrupted).
 * - Automatically silent when the device ringer mode is Vibrate or Silent.
 * - Minimum 24 ms rate limiting keeps rapid 120fps flywheel spins crisp and distortion-free.
 */
class TactileSoundEngine(context: Context) {
    private val appContext = context.applicationContext
    private val audioManager = runCatching {
        appContext.getSystemService(Context.AUDIO_SERVICE) as? AudioManager
    }.getOrNull()

    private val worker: ExecutorService = Executors.newSingleThreadExecutor { runnable ->
        Thread(runnable, "galleria-tactile-sfx").apply { isDaemon = true }
    }

    @Volatile
    private var released = false

    @Volatile
    private var tickSoundId = 0

    @Volatile
    private var detentSoundId = 0

    @Volatile
    private var boundarySoundId = 0

    private val loadedSoundIds: MutableSet<Int> =
        Collections.newSetFromMap(ConcurrentHashMap<Int, Boolean>())

    @Volatile
    private var lastTickPlayMs = 0L

    private val soundPool: SoundPool? = runCatching {
        val attrs = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build()
        SoundPool.Builder()
            .setMaxStreams(4)
            .setAudioAttributes(attrs)
            .build()
    }.getOrNull()

    init {
        val pool = soundPool
        if (pool != null) {
            runCatching {
                pool.setOnLoadCompleteListener { _, sampleId, status ->
                    if (status == 0 && !released && sampleId != 0) {
                        loadedSoundIds.add(sampleId)
                    }
                }
            }
            runCatching {
                worker.execute {
                    runCatching {
                        val dir = File(appContext.cacheDir, "galleria_tactile_sfx").apply { mkdirs() }
                        // Clean up legacy sub-5ms v3 cache files if present
                        listOf("ring_tick_v3.wav", "ring_detent_v3.wav", "ring_bound_v3.wav").forEach { old ->
                            runCatching { File(dir, old).delete() }
                        }
                        val tickFile = writeIfNeeded(dir, "ring_tick_v4.wav", DialHapticEvent.TICK)
                        val detentFile = writeIfNeeded(dir, "ring_detent_v4.wav", DialHapticEvent.ZERO_DETENT)
                        val boundFile = writeIfNeeded(dir, "ring_bound_v4.wav", DialHapticEvent.BOUNDARY)
                        if (!released) {
                            tickSoundId = pool.load(tickFile.absolutePath, 1)
                            detentSoundId = pool.load(detentFile.absolutePath, 1)
                            boundarySoundId = pool.load(boundFile.absolutePath, 1)
                        }
                    }
                }
            }
        }
    }

    private fun writeIfNeeded(dir: File, name: String, event: DialHapticEvent): File {
        val file = File(dir, name)
        val minExpectedBytes = 44L + TactileWaveforms.MIN_WAV_SAMPLES * 2L
        if (!file.exists() || file.length() < minExpectedBytes) {
            val wav = TactileWaveforms.encodeWav(TactileWaveforms.buildPcm16(event))
            FileOutputStream(file).use { it.write(wav) }
        }
        return file
    }

    /**
     * Plays a subtle mechanical ring click for [event].
     * Returns immediately on the UI thread; actual AudioFlinger submission happens on [worker].
     */
    fun play(event: DialHapticEvent, speedNorm: Float = 0f, enabled: Boolean = TactileFeedbackRuntime.soundEnabled) {
        if (released || !enabled || event == DialHapticEvent.NONE) return
        val pool = soundPool ?: return

        val soundId = when (event) {
            DialHapticEvent.TICK -> tickSoundId
            DialHapticEvent.ZERO_DETENT -> detentSoundId
            DialHapticEvent.BOUNDARY -> boundarySoundId
            DialHapticEvent.NONE -> 0
        }
        if (soundId == 0 || !loadedSoundIds.contains(soundId)) return

        val now = SystemClock.uptimeMillis()
        if (event == DialHapticEvent.TICK && now - lastTickPlayMs < 24L) {
            return
        }
        lastTickPlayMs = now

        val clampedSpeed = speedNorm.coerceIn(0f, 1f)
        val volume = when (event) {
            DialHapticEvent.TICK -> 0.22f + clampedSpeed * 0.06f
            DialHapticEvent.ZERO_DETENT -> 0.30f
            DialHapticEvent.BOUNDARY -> 0.26f
            DialHapticEvent.NONE -> 0f
        }
        val rate = when (event) {
            DialHapticEvent.TICK -> 0.98f + clampedSpeed * 0.07f
            DialHapticEvent.ZERO_DETENT -> 1.0f
            DialHapticEvent.BOUNDARY -> 0.96f
            DialHapticEvent.NONE -> 1.0f
        }

        runCatching {
            worker.execute {
                if (released) return@execute
                val ringerMode = runCatching {
                    audioManager?.ringerMode ?: AudioManager.RINGER_MODE_NORMAL
                }.getOrDefault(AudioManager.RINGER_MODE_NORMAL)
                if (ringerMode != AudioManager.RINGER_MODE_NORMAL) return@execute
                runCatching {
                    pool.play(soundId, volume, volume, 1, 0, rate)
                }
            }
        }
    }

    fun release() {
        released = true
        loadedSoundIds.clear()
        runCatching { worker.shutdownNow() }
        runCatching { soundPool?.release() }
    }
}
