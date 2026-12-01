package com.galleria.android.security

import android.net.Uri
import java.io.File

/**
 * Security utilities enforcing Scoped Storage boundaries, filename confinement,
 * and untrusted payload limits across external intents, exports, and XMP/JSON imports.
 */
object SecuritySanitizer {
    const val MAX_IMAGE_IMPORT_BYTES: Long = 150L * 1024L * 1024L
    const val MAX_RECIPE_IMPORT_BYTES: Int = 512 * 1024
    private const val MAX_FILENAME_LENGTH = 96

    /** Allowlist strictly permitting Android Scoped Storage `content://` URIs. */
    fun isAllowedMediaUri(uri: Uri?): Boolean {
        if (uri == null) return false
        val scheme = uri.scheme?.lowercase() ?: return false
        return scheme == "content"
    }

    fun isAllowedImageMime(mimeType: String?): Boolean {
        if (mimeType.isNullOrBlank()) return false
        val normalized = mimeType.trim().lowercase()
        return normalized.startsWith("image/") && !normalized.contains("svg")
    }

    /**
     * Strips directory traversal segments, path separators, and control chars from any
     * user- or metadata-derived filename before creating files in cache or MediaStore.
     */
    fun sanitizeFileName(raw: String, fallback: String = "galleria_export"): String {
        val base = raw
            .replace('\\', '_')
            .replace('/', '_')
            .replace("..", "_")
            .filter { ch -> ch.code in 32..126 && ch !in "<>:\"|?*" }
            .trim()
            .trim('.')
            .take(MAX_FILENAME_LENGTH)
        return base.ifBlank { fallback }
    }

    /**
     * Resolves a target file strictly inside `baseDir` using canonical path verification
     * with a trailing separator boundary check.
     */
    fun confineToDirectory(baseDir: File, fileName: String): File {
        val safeName = sanitizeFileName(fileName)
        if (!baseDir.exists()) baseDir.mkdirs()
        val canonicalBase = baseDir.canonicalFile
        val target = File(canonicalBase, safeName).canonicalFile
        val basePrefix = canonicalBase.path.trimEnd(File.separatorChar) + File.separatorChar
        require(target.path.startsWith(basePrefix)) {
            "Refused path outside confined directory"
        }
        return target
    }

    /** Rejects XML entity expansion (XXE / Billion Laughs) in imported XMP sidecars. */
    fun isSafeXmpPayload(content: String): Boolean {
        if (content.isEmpty() || content.toByteArray(Charsets.UTF_8).size > MAX_RECIPE_IMPORT_BYTES) {
            return false
        }
        val upper = content.uppercase()
        if (upper.contains("<!DOCTYPE") || upper.contains("<!ENTITY") || upper.contains("SYSTEM ")) {
            return false
        }
        return true
    }
}
