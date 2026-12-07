package com.galleria.android.engine

/**
 * JNI bridge to `libgalleria_android.so` (Rust `crates/galleria-android-jni` wrapping
 * LightCraft v0.22.0 in `crates/galleria-core`).
 *
 * Gracefully degrades to `isNativeAvailable = false` on JVM unit tests or environments where
 * the native `.so` is not packaged, allowing pure-Kotlin fallback rendering.
 */
object NativeLightCraftBridge {
    val isNativeAvailable: Boolean = try {
        System.loadLibrary("galleria_android")
        true
    } catch (_: UnsatisfiedLinkError) {
        false
    } catch (_: SecurityException) {
        false
    }

    /** Raw version tag reported directly by `galleria-android-jni` (e.g. `lightcraft-0.22.0-android`). */
    val engineVersionRaw: String by lazy {
        if (!isNativeAvailable) {
            "kotlin-fallback"
        } else {
            runCatching { nativeEngineVersion().trim() }
                .getOrNull()
                ?.takeIf { it.isNotBlank() }
                ?: "lightcraft-0.22.0-android"
        }
    }

    /** Formats a raw native engine string (e.g. `lightcraft-0.22.0-android`) as `v0.22.0`. */
    fun formatEngineDisplayVersion(raw: String): String {
        val cleaned = raw.trim()
            .removePrefix("lightcraft-")
            .removeSuffix("-android")
            .removePrefix("v")
        return if (cleaned.isNotBlank() && cleaned.first().isDigit()) "v$cleaned" else "v0.22.0"
    }

    val shortEngineLabel: String
        get() = if (isNativeAvailable) {
            "LightCraft ${formatEngineDisplayVersion(engineVersionRaw)} Rust"
        } else {
            "Galleria Studio Engine"
        }

    val fullEngineLabel: String
        get() = if (isNativeAvailable) {
            "LightCraft ${formatEngineDisplayVersion(engineVersionRaw)} Native Rust Engine"
        } else {
            "Galleria Portable Kotlin Engine"
        }

    @JvmStatic
    external fun nativeEngineVersion(): String

    @JvmStatic
    external fun nativeNextTicket(): Long

    @JvmStatic
    external fun nativeLoadBytes(sourceKey: String, imageBytes: ByteArray, maxEdge: Int): String

    @JvmStatic
    external fun nativeUnload()

    @JvmStatic
    external fun nativeRenderPreview(
        ticket: Long,
        settingsJson: String,
        draft: Boolean,
        maxPreviewEdge: Int,
        applyCrop: Boolean,
    ): ByteArray

    @JvmStatic
    external fun nativeAutoEnhance(settingsJson: String): String

    @JvmStatic
    external fun nativeExportBytes(
        sourceBytes: ByteArray,
        settingsJson: String,
        optionsJson: String,
    ): ByteArray

    @JvmStatic
    external fun nativeSerializeXmp(settingsJson: String): String

    @JvmStatic
    external fun nativeParseXmp(xmpContent: String): String
}
