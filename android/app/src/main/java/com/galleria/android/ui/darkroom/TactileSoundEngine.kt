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
 * so every screen (Darkroom, Frame Atelier, Detail, Crop/Masks) immediately obeys the user's
 * Settings toggles without needing extra parameter threading.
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
 * Unlike synthetic beeps or sine tones, each detent is an ultra-short (4.5-6.5 ms) damped metallic
 * micro-impulse: a sharp filtered impulse attack followed by two tightly damped anodized-metal
 * body resonances. Result: a crisp, subtle physical "tik" that feels mechanical rather than digital.
 */
object TactileWaveforms {
    const val SAMPLE_RATE = 48_000

    /**
     * Builds a short mono PCM-16 mechanical click waveform for [event].
     */
    fun buildPcm16(event: DialHapticEvent): ShortArray {
        val durationMs = when (event) {
            DialHapticEvent.TICK -> 4.2
            DialHapticEvent.ZERO_DETENT -> 6.0
            DialHapticEvent.BOUNDARY -> 6.8
            DialHapticEvent.NONE -> 0.0
        }
        val sampleCount = ((SAMPLE_RATE * durationMs) / 1000.0).roundToInt().coerceAtLeast(0)
        if (sampleCount == 0) return ShortArray(0)

        val pcm = ShortArray(sampleCount)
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

        for (i in 0 until sampleCount) {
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
            // Fade tail cleanly to zero over final 12% to avoid any DC step
            val tailRatio = i.toDouble() / sampleCount.toDouble()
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
 * - Never requests audio focus (music/podcasts keep playing uninterrupted).
 * - Automatically silent when the device ringer mode is Vibrate or Silent.
 * - Minimum 22 ms rate limiting keeps rapid 120fps flywheel spins crisp and distortion-free.
 */
class TactileSoundEngine(context: Context) {
    private val appContext = context.applicationContext
    private val audioManager = appContext.getSystemService(Context.AUDIO_SERVICE) as? AudioManager

    @Volatile
    private var released = false

    @Volatile
    private var tickSoundId = 0

    @Volatile
    private var detentSoundId = 0

    @Volatile
    private var boundarySoundId = 0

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
            Thread(
                {
                    runCatching {
                        val dir = File(appContext.cacheDir, "galleria_tactile_sfx").apply { mkdirs() }
                        val tickFile = writeIfNeeded(dir, "ring_tick_v3.wav", DialHapticEvent.TICK)
                        val detentFile = writeIfNeeded(dir, "ring_detent_v3.wav", DialHapticEvent.ZERO_DETENT)
                        val boundFile = writeIfNeeded(dir, "ring_bound_v3.wav", DialHapticEvent.BOUNDARY)
                        if (!released) {
                            tickSoundId = pool.load(tickFile.absolutePath, 1)
                            detentSoundId = pool.load(detentFile.absolutePath, 1)
                            boundarySoundId = pool.load(boundFile.absolutePath, 1)
                        }
                    }
                },
                "galleria-tactile-sfx-init",
            ).start()
        }
    }

    private fun writeIfNeeded(dir: File, name: String, event: DialHapticEvent): File {
        val file = File(dir, name)
        if (!file.exists() || file.length() < 64L) {
            val wav = TactileWaveforms.encodeWav(TactileWaveforms.buildPcm16(event))
            FileOutputStream(file).use { it.write(wav) }
        }
        return file
    }

    /**
     * Plays a subtle mechanical ring click for [event].
     * [speedNorm] in `0f..1f` subtly tightens click pitch (+6%) during brisk spins,
     * mimicking the acoustic brightness of a machined camera focus/aperture ring.
     */
    fun play(event: DialHapticEvent, speedNorm: Float = 0f, enabled: Boolean = TactileFeedbackRuntime.soundEnabled) {
        if (released || !enabled || event == DialHapticEvent.NONE) return
        val pool = soundPool ?: return
        if (audioManager != null && audioManager.ringerMode != AudioManager.RINGER_MODE_NORMAL) {
            return
        }

        val now = SystemClock.uptimeMillis()
        if (event == DialHapticEvent.TICK && now - lastTickPlayMs < 22L) {
            return
        }
        lastTickPlayMs = now

        val soundId = when (event) {
            DialHapticEvent.TICK -> tickSoundId
            DialHapticEvent.ZERO_DETENT -> detentSoundId
            DialHapticEvent.BOUNDARY -> boundarySoundId
            DialHapticEvent.NONE -> 0
        }
        if (soundId == 0) return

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
            pool.play(soundId, volume, volume, 1, 0, rate)
        }
    }

    fun release() {
        released = true
        runCatching { soundPool?.release() }
    }
}
