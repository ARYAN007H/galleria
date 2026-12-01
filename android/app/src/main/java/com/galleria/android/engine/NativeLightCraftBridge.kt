package com.galleria.android.engine

/**
 * JNI bridge to `libgalleria_android.so` (Rust `crates/galleria-android-jni` wrapping
 * LightCraft v0.21 in `crates/galleria-core`).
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
