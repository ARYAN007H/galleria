package com.galleria.android

import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.sync.LanSyncAdjustmentsDto
import com.galleria.android.data.sync.LanSyncMath
import com.galleria.android.data.sync.LanSyncPhotoRecordDto
import com.galleria.android.data.sync.RecipeSyncManager
import com.galleria.android.data.update.ReleaseAssetCandidate
import com.galleria.android.data.update.UpdateVersionMath
import com.galleria.android.engine.ModelCatalogMath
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

    @Test
    fun qrRecipeUriParsesDesktopPayloadAndRejectsUntrustedSchemes() {
        val uri = "galleria://recipe/v1?n=Kodak+Gold+200&t=6850&nt=8&e=0.45&c=18&h=-24&s=32&v=14&l=10&r=22"
        val parsed = RecipeSyncManager.parseRecipeQrUri(uri)
        assertTrue(parsed != null)
        assertEquals("Kodak Gold 200", parsed!!.name)
        assertEquals("color", parsed.settings.treatment)
        assertEquals(6850f, parsed.settings.wb.temp, 0.5f)
        assertEquals(8f, parsed.settings.wb.tint, 0.5f)
        assertEquals(0.45f, parsed.settings.light.exposure, 0.01f)
        assertEquals(18f, parsed.settings.light.contrast, 0.5f)
        assertEquals(-24f, parsed.settings.light.highlights, 0.5f)
        assertEquals(32f, parsed.settings.light.shadows, 0.5f)
        assertEquals(14f, parsed.settings.color.vibrance, 0.5f)
        assertEquals(10f, parsed.settings.effects.clarity, 0.5f)
        assertEquals(22f, parsed.settings.grain.amount, 0.5f)

        val bwParsed = RecipeSyncManager.parseRecipeQrUri("galleria://recipe/v1?n=Tri-X&bw=1&c=35")
        assertTrue(bwParsed != null)
        assertEquals("bw", bwParsed!!.settings.treatment)
        assertEquals(35f, bwParsed.settings.light.contrast, 0.5f)

        assertEquals(null, RecipeSyncManager.parseRecipeQrUri("https://example.com/recipe?n=Evil"))
        assertEquals(null, RecipeSyncManager.parseRecipeQrUri("javascript:alert(1)"))
    }

    @Test
    fun androidAutoUpdaterSemverApkMatchingAndHostAllowlist() {
        assertTrue(UpdateVersionMath.isNewerVersion("v0.28.0", "0.27.8"))
        assertTrue(UpdateVersionMath.isNewerVersion("0.27.9", "0.27.8"))
        assertFalse(UpdateVersionMath.isNewerVersion("0.27.8", "0.27.8"))
        assertFalse(UpdateVersionMath.isNewerVersion("0.27.7", "0.27.8"))

        assertTrue(UpdateVersionMath.isTrustedGithubUrl("https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/app.apk"))
        assertTrue(UpdateVersionMath.isTrustedGithubUrl("https://objects.githubusercontent.com/asset/123"))
        assertFalse(UpdateVersionMath.isTrustedGithubUrl("http://github.com/ARYAN007H/galleria/app.apk"))
        assertFalse(UpdateVersionMath.isTrustedGithubUrl("https://evil.example.com/app.apk"))

        val assets = listOf(
            ReleaseAssetCandidate("Galleria_0.28.0_amd64.AppImage", "https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/app.AppImage", 80_000_000L),
            ReleaseAssetCandidate("Galleria_0.28.0_debug.apk", "https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/debug.apk", 20_000_000L),
            ReleaseAssetCandidate("Galleria_0.28.0_universal.apk", "https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/universal.apk", 22_000_000L),
            ReleaseAssetCandidate("Galleria_0.28.0_arm64-v8a.apk", "https://github.com/ARYAN007H/galleria/releases/download/v0.28.0/arm64.apk", 18_000_000L),
        )
        assertEquals("Galleria_0.28.0_arm64-v8a.apk", UpdateVersionMath.selectApkAsset(assets, listOf("arm64-v8a", "x86_64"))?.name)
        assertEquals("Galleria_0.28.0_universal.apk", UpdateVersionMath.selectApkAsset(assets, listOf("x86_64"))?.name)

        val safeApk = UpdateVersionMath.sanitizeApkFileName("../../evil/galleria.apk")
        assertFalse(safeApk.contains(".."))
        assertFalse(safeApk.contains("/"))
        assertTrue(safeApk.endsWith(".apk"))
    }

    @Test
    fun onDeviceModelCatalogHasAllFourQuantizedModelsWithTrustedUrls() {
        assertEquals(4, ModelCatalogMath.SPECS.size)
        ModelCatalogMath.SPECS.forEach { spec ->
            assertTrue(spec.expectedBytes > 1_000_000L)
            assertTrue(spec.downloadUrl.endsWith(".onnx"))
            assertTrue(ModelCatalogMath.isTrustedModelUrl(spec.downloadUrl))
        }
        assertFalse(ModelCatalogMath.isTrustedModelUrl("http://huggingface.co/model.onnx"))
        assertFalse(ModelCatalogMath.isTrustedModelUrl("https://evil.test/model.onnx"))
    }

    @Test
    fun lanSyncPairingParserAndPrivateIpValidation() {
        assertTrue(LanSyncMath.isPrivateLanIpv4("192.168.1.42"))
        assertTrue(LanSyncMath.isPrivateLanIpv4("10.0.0.15"))
        assertTrue(LanSyncMath.isPrivateLanIpv4("172.16.4.9"))
        assertTrue(LanSyncMath.isPrivateLanIpv4("172.31.255.254"))
        assertFalse(LanSyncMath.isPrivateLanIpv4("127.0.0.1"))
        assertFalse(LanSyncMath.isPrivateLanIpv4("169.254.169.254"))
        assertFalse(LanSyncMath.isPrivateLanIpv4("8.8.8.8"))
        assertFalse(LanSyncMath.isPrivateLanIpv4("172.32.0.1"))
        assertFalse(LanSyncMath.isPrivateLanIpv4("evil.local"))

        val validUri = "galleria-sync://v1?peer=abc123def&name=Hyprland+PC&host=192.168.1.88&port=47831&pin=482910&tok=abcdef1234567890"
        val parsed = LanSyncMath.parseLanPairingUri(validUri)
        assertTrue(parsed != null)
        assertEquals("abc123def", parsed!!.peerId)
        assertEquals("Hyprland PC", parsed.deviceName)
        assertEquals("192.168.1.88", parsed.host)
        assertEquals(47831, parsed.port)
        assertEquals("482910", parsed.pin)
        assertEquals("482 910", LanSyncMath.formatPin(parsed.pin))

        val noHostUri = "galleria-sync://v1?peer=abc123def&name=Studio&port=47831&pin=482910&tok=abcdef1234567890"
        val noHostParsed = LanSyncMath.parseLanPairingUri(noHostUri)
        assertTrue(noHostParsed != null)
        assertEquals(null, noHostParsed!!.host)

        // Reject public/metadata host, short token, bad PIN, wrong scheme
        assertEquals(null, LanSyncMath.parseLanPairingUri("galleria-sync://v1?peer=abc&host=8.8.8.8&port=47831&pin=482910&tok=abcdef1234567890"))
        assertEquals(null, LanSyncMath.parseLanPairingUri("galleria-sync://v1?peer=abc&host=169.254.169.254&port=47831&pin=482910&tok=abcdef1234567890"))
        assertEquals(null, LanSyncMath.parseLanPairingUri("galleria-sync://v1?peer=abc&host=192.168.1.5&pin=123&tok=abcdef1234567890"))
        assertEquals(null, LanSyncMath.parseLanPairingUri("https://192.168.1.5/sync?peer=abc&pin=482910&tok=abcdef1234567890"))

        val original = DevelopSettings(
            treatment = "bw",
            light = DevLight(exposure = 0.75f, contrast = 18f, highlights = -22f, shadows = 30f),
        )
        val roundTripped = LanSyncAdjustmentsDto.fromDevelopSettings(original).toDevelopSettings()
        assertEquals("bw", roundTripped.treatment)
        assertEquals(0.75f, roundTripped.light.exposure, 0.01f)
        assertEquals(18f, roundTripped.light.contrast, 0.01f)
        assertEquals(-22f, roundTripped.light.highlights, 0.01f)
        assertEquals(30f, roundTripped.light.shadows, 0.01f)

        val localRecs = mapOf(
            "DSC01.JPG" to LanSyncPhotoRecordDto("DSC01.JPG", rating = 4, flag = "pick", updatedAt = 1000L),
            "DSC02.JPG" to LanSyncPhotoRecordDto("DSC02.JPG", rating = 3, flag = "none", updatedAt = 1000L),
        )
        val remoteRecs = mapOf(
            "DSC01.JPG" to LanSyncPhotoRecordDto("DSC01.JPG", rating = 5, flag = "pick", updatedAt = 2000L),
            "DSC02.JPG" to LanSyncPhotoRecordDto("DSC02.JPG", rating = 3, flag = "none", updatedAt = 1000L),
        )
        val conflicts = LanSyncMath.detectConflicts(localRecs, remoteRecs)
        assertEquals(1, conflicts.size)
        assertEquals("DSC01.JPG", conflicts.first().filename)

        // A bare filename must only be used as a fallback when it is unique
        // across folders; otherwise two same-named photos could be overwritten.
        val ambiguousLocalRecs = mapOf(
            "Trips/A/IMG_0001.JPG" to LanSyncPhotoRecordDto(
                "IMG_0001.JPG",
                rating = 1,
                relativeKey = "Trips/A/IMG_0001.JPG",
            ),
            "Trips/B/IMG_0001.JPG" to LanSyncPhotoRecordDto(
                "IMG_0001.JPG",
                rating = 2,
                relativeKey = "Trips/B/IMG_0001.JPG",
            ),
        )
        val bareRemoteRec = mapOf(
            "IMG_0001.JPG" to LanSyncPhotoRecordDto("IMG_0001.JPG", rating = 5),
        )
        assertEquals(0, LanSyncMath.detectConflicts(ambiguousLocalRecs, bareRemoteRec).size)

        val uniqueLocalRecs = mapOf(
            "Trips/A/IMG_0002.JPG" to LanSyncPhotoRecordDto(
                "IMG_0002.JPG",
                rating = 1,
                relativeKey = "Trips/A/IMG_0002.JPG",
            ),
        )
        val uniqueRemoteRec = mapOf(
            "IMG_0002.JPG" to LanSyncPhotoRecordDto("IMG_0002.JPG", rating = 5),
        )
        assertEquals(1, LanSyncMath.detectConflicts(uniqueLocalRecs, uniqueRemoteRec).size)

        val expectedSha = "0123456789abcdef".repeat(4)
        val sums = """
            # Release SHA256SUMS
            $expectedSha  Galleria_0.28.0_universal.apk
        """.trimIndent()
        assertEquals(expectedSha, UpdateVersionMath.parseSha256Sums(sums, "Galleria_0.28.0_universal.apk"))
        assertEquals(null, UpdateVersionMath.parseSha256Sums(sums, "other.apk"))
    }
}
