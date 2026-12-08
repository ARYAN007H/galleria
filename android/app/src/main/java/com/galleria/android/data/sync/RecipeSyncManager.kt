package com.galleria.android.data.sync

import android.content.Context
import android.net.Uri
import com.galleria.android.data.model.DevColor
import com.galleria.android.data.model.DevEffects
import com.galleria.android.data.model.DevGrain
import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevVignette
import com.galleria.android.data.model.DevWb
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.engine.NativeLightCraftBridge
import com.galleria.android.security.SecuritySanitizer
import java.net.URLDecoder
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import java.io.ByteArrayOutputStream

@Serializable
data class RecipeBundleItem(
    val name: String,
    val settings: DevelopSettings,
    val lutId: String? = null,
)

@Serializable
data class RecipeBundle(
    val app: String = "galleria-expressive",
    val formatVersion: Int = 2,
    val recipes: List<RecipeBundleItem> = emptyList(),
)

/**
 * Bidirectional Desktop <-> Android recipe & XMP sidecar sync via Android Storage Access Framework.
 * Every imported file is strictly bounded (<= 512 KiB), checked against XXE/entity expansion,
 * and clamped via [DevelopSettings.sanitized].
 */
object RecipeSyncManager {
    private const val LC_TAG_OPEN = "<lightcraft:settings>"
    private const val LC_TAG_CLOSE = "</lightcraft:settings>"

    fun serializeToXmp(settings: DevelopSettings): String {
        val clean = settings.sanitized()
        val json = clean.toJson()
        if (NativeLightCraftBridge.isNativeAvailable) {
            runCatching { NativeLightCraftBridge.nativeSerializeXmp(json) }
                .getOrNull()
                ?.takeIf { it.isNotBlank() }
                ?.let { return it }
        }
        val escaped = escapeXml(json)
        return buildString {
            appendLine("""<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>""")
            appendLine("""<x:xmpmeta xmlns:x="adobe:ns:meta/">""")
            appendLine("""  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">""")
            appendLine("""    <rdf:Description rdf:about="" xmlns:lightcraft="https://galleria.app/ns/lightcraft/1.0/">""")
            appendLine("""      $LC_TAG_OPEN$escaped$LC_TAG_CLOSE""")
            appendLine("""    </rdf:Description>""")
            appendLine("""  </rdf:RDF>""")
            appendLine("""</x:xmpmeta>""")
            appendLine("""<?xpacket end="w"?>""")
        }
    }

    fun parseImportedPayload(raw: String, fallbackName: String = "Imported Recipe"): List<RecipeBundleItem> {
        if (raw.isBlank() || raw.toByteArray(Charsets.UTF_8).size > SecuritySanitizer.MAX_RECIPE_IMPORT_BYTES) {
            return emptyList()
        }
        val trimmed = raw.trim()

        val safeFallback = SecuritySanitizer.sanitizeDisplayLabel(fallbackName, 48, "Imported Recipe")

        // 1. Galleria JSON Recipe Bundle or raw LightCraft DevelopSettings JSON
        if (trimmed.startsWith("{")) {
            runCatching {
                val bundle = DevelopSettings.JSON.decodeFromString<RecipeBundle>(trimmed)
                if (bundle.recipes.isNotEmpty()) {
                    return bundle.recipes.take(64).map {
                        RecipeBundleItem(
                            name = SecuritySanitizer.sanitizeDisplayLabel(it.name, 48, safeFallback),
                            settings = it.settings.sanitized(),
                        )
                    }
                }
            }
            DevelopSettings.fromJson(trimmed)?.let { single ->
                return listOf(RecipeBundleItem(name = safeFallback, settings = single))
            }
            return emptyList()
        }

        // 2. XMP Sidecar (strict XXE & size validation)
        if (!SecuritySanitizer.isSafeXmpPayload(trimmed)) return emptyList()

        if (NativeLightCraftBridge.isNativeAvailable) {
            val parsedNative = runCatching {
                val json = NativeLightCraftBridge.nativeParseXmp(trimmed)
                DevelopSettings.fromJson(json)
            }.getOrNull()
            if (parsedNative != null) {
                return listOf(RecipeBundleItem(name = safeFallback, settings = parsedNative))
            }
        }

        // Fallback extraction of embedded <lightcraft:settings> JSON block
        val start = trimmed.indexOf(LC_TAG_OPEN)
        val end = trimmed.indexOf(LC_TAG_CLOSE)
        if (start >= 0 && end > start) {
            val inner = unescapeXml(trimmed.substring(start + LC_TAG_OPEN.length, end))
            DevelopSettings.fromJson(inner)?.let { parsed ->
                return listOf(RecipeBundleItem(name = safeFallback, settings = parsed))
            }
        }
        return emptyList()
    }

    suspend fun readBoundedTextFromUri(context: Context, uri: Uri): String? = withContext(Dispatchers.IO) {
        if (!SecuritySanitizer.isAllowedMediaUri(uri)) return@withContext null
        runCatching {
            context.contentResolver.openInputStream(uri)?.use { input ->
                val out = ByteArrayOutputStream()
                val buf = ByteArray(8 * 1024)
                var total = 0
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    total += read
                    if (total > SecuritySanitizer.MAX_RECIPE_IMPORT_BYTES) return@withContext null
                    out.write(buf, 0, read)
                }
                out.toString(Charsets.UTF_8.name())
            }
        }.getOrNull()
    }

    suspend fun writeBundleToUri(context: Context, uri: Uri, items: List<RecipeBundleItem>): Boolean =
        withContext(Dispatchers.IO) {
            if (!SecuritySanitizer.isAllowedMediaUri(uri)) return@withContext false
            runCatching {
                val json = DevelopSettings.JSON.encodeToString(RecipeBundle(recipes = items))
                context.contentResolver.openOutputStream(uri)?.use { out ->
                    out.write(json.toByteArray(Charsets.UTF_8))
                    out.flush()
                } ?: return@withContext false
                true
            }.getOrDefault(false)
        }

    /**
     * Decode a compact `galleria://recipe/v1?...` QR Recipe Card URI produced by Galleria Desktop.
     */
    fun parseRecipeQrUri(rawUri: String): RecipeBundleItem? {
        val trimmed = rawUri.trim()
        val prefix = "galleria://recipe/v1?"
        if (!trimmed.startsWith(prefix)) return null
        val query = trimmed.substring(prefix.length)
        val params = buildMap<String, String> {
            for (pair in query.split("&")) {
                val eq = pair.indexOf('=')
                if (eq > 0) {
                    val key = runCatching { URLDecoder.decode(pair.substring(0, eq), "UTF-8") }.getOrNull() ?: continue
                    val value = runCatching { URLDecoder.decode(pair.substring(eq + 1), "UTF-8") }.getOrNull() ?: ""
                    put(key, value)
                }
            }
        }
        val name = SecuritySanitizer.sanitizeDisplayLabel(
            params["n"] ?: params["name"] ?: "QR Recipe",
            48,
            "QR Recipe",
        )
        fun fParam(primary: String, alias: String, def: Float = 0f): Float =
            (params[primary] ?: params[alias])?.toFloatOrNull() ?: def

        val temp = fParam("t", "tmp", 6500f)
        val tint = fParam("nt", "tnt", 0f)
        val settings = DevelopSettings(
            treatment = if (params["bw"] == "1") "bw" else "color",
            wb = DevWb(
                mode = if (temp != 6500f || tint != 0f) "custom" else "asShot",
                temp = temp,
                tint = tint,
            ),
            light = DevLight(
                exposure = fParam("e", "exp", 0f),
                contrast = fParam("c", "con", 0f),
                highlights = fParam("h", "hi", 0f),
                shadows = fParam("s", "sh", 0f),
                whites = fParam("w", "wh", 0f),
                blacks = fParam("b", "bk", 0f),
            ),
            color = DevColor(
                vibrance = fParam("v", "vib", 0f),
                saturation = fParam("a", "sat", 0f),
            ),
            effects = DevEffects(
                texture = fParam("x", "tex", 0f),
                clarity = fParam("l", "clr", 0f),
                dehaze = fParam("d", "dhz", 0f),
            ),
            vignette = DevVignette(
                amount = fParam("g", "vig", 0f),
            ),
            grain = DevGrain(
                amount = fParam("r", "grn", 0f),
            ),
        ).sanitized()
        val lutId = params["lut"]?.trim()?.takeIf { it.isNotEmpty() }
        return RecipeBundleItem(name = name, settings = settings, lutId = lutId)
    }

    /**
     * Validate whether a JSON payload is a Galleria Desktop <-> Android `galleria-lan-sync-v1` bundle.
     */
    fun isLanSyncBundlePayload(raw: String): Boolean {
        if (raw.isBlank() || raw.toByteArray(Charsets.UTF_8).size > SecuritySanitizer.MAX_RECIPE_IMPORT_BYTES) {
            return false
        }
        return raw.contains("\"galleria-lan-sync-v1\"") && raw.contains("\"records\"")
    }

    private fun escapeXml(input: String): String = input
        .replace("&", "&amp;")
        .replace("<", "&lt;")
        .replace(">", "&gt;")
        .replace("\"", "&quot;")
        .replace("'", "&apos;")

    private fun unescapeXml(input: String): String = input
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
