package com.galleria.android

import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.sync.RecipeSyncManager
import com.galleria.android.security.SecuritySanitizer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class SecuritySanitizerTest {

    @Test
    fun mimeAllowlistRejectsSvgAndNonImages() {
        assertTrue(SecuritySanitizer.isAllowedImageMime("image/jpeg"))
        assertTrue(SecuritySanitizer.isAllowedImageMime("image/webp"))
        assertTrue(SecuritySanitizer.isAllowedImageMime("image/avif"))
        assertFalse(SecuritySanitizer.isAllowedImageMime("image/svg+xml"))
        assertFalse(SecuritySanitizer.isAllowedImageMime("text/html"))
        assertFalse(SecuritySanitizer.isAllowedImageMime(null))
    }

    @Test
    fun fileNameSanitizationBlocksTraversalAndControlChars() {
        val safe = SecuritySanitizer.sanitizeFileName("../../etc/passwd\u0000.jpg")
        assertFalse(safe.contains(".."))
        assertFalse(safe.contains("/"))
        assertFalse(safe.contains("\\"))
        assertFalse(safe.contains("\u0000"))

        val baseDir = File(System.getProperty("java.io.tmpdir"), "galleria_test_exports")
        val confined = SecuritySanitizer.confineToDirectory(baseDir, "../../../evil.jpg")
        assertTrue(confined.canonicalPath.startsWith(baseDir.canonicalPath))
    }

    @Test
    fun xmpSafetyBlocksXxeAndOversizedPayloads() {
        val xxe = """<!DOCTYPE xmp [ <!ENTITY boom SYSTEM "file:///etc/passwd"> ]><x:xmpmeta>&boom;</x:xmpmeta>"""
        assertFalse(SecuritySanitizer.isSafeXmpPayload(xxe))
        assertTrue(RecipeSyncManager.parseImportedPayload(xxe).isEmpty())

        val huge = "a".repeat(SecuritySanitizer.MAX_RECIPE_IMPORT_BYTES + 128)
        assertFalse(SecuritySanitizer.isSafeXmpPayload(huge))
        assertTrue(RecipeSyncManager.parseImportedPayload(huge).isEmpty())
    }

    @Test
    fun xmpRoundTripPreservesDevelopSettings() {
        val original = DevelopSettings(light = DevLight(exposure = 0.65f, contrast = 22f))
        val xmp = RecipeSyncManager.serializeToXmp(original)
        assertTrue(SecuritySanitizer.isSafeXmpPayload(xmp))
        val parsed = RecipeSyncManager.parseImportedPayload(xmp, "Studio Film")
        assertEquals(1, parsed.size)
        assertEquals(0.65f, parsed.first().settings.light.exposure, 0.001f)
        assertEquals(22f, parsed.first().settings.light.contrast, 0.01f)
    }

    @Test
    fun displayLabelSanitizationStripsBidiAndControlChars() {
        val evil = "Portra\u202E400\n\u0000"
        val clean = SecuritySanitizer.sanitizeDisplayLabel(evil)
        assertEquals("Portra400", clean)
    }
}
