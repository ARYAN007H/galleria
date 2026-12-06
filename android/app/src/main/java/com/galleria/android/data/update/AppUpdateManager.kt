package com.galleria.android.data.update

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import com.galleria.android.BuildConfig
import com.galleria.android.data.prefs.AppearancePreferences
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File
import java.io.FileOutputStream
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicBoolean

enum class AppUpdateStatus {
    IDLE,
    CHECKING,
    UP_TO_DATE,
    AVAILABLE,
    DOWNLOADING,
    READY_TO_INSTALL,
    NEEDS_INSTALL_PERMISSION,
    ERROR,
}

data class AppUpdateUiState(
    val status: AppUpdateStatus = AppUpdateStatus.IDLE,
    val currentVersion: String = BuildConfig.VERSION_NAME,
    val latestVersion: String? = null,
    val releaseName: String? = null,
    val releaseNotes: String = "",
    val releaseUrl: String = UpdateVersionMath.RELEASES_PAGE_URL,
    val assetName: String? = null,
    val assetSizeBytes: Long = 0L,
    val downloadUrl: String? = null,
    val checksumUrl: String? = null,
    val checksumVerified: Boolean = false,
    val downloadedBytes: Long = 0L,
    val totalBytes: Long = 0L,
    val progress: Int = 0,
    val downloadedFilePath: String? = null,
    val dismissedVersion: String = "",
    val errorMessage: String? = null,
    val lastCheckedAtMs: Long = 0L,
) {
    val bannerVisible: Boolean
        get() = latestVersion != null &&
            dismissedVersion != latestVersion &&
            status in setOf(
                AppUpdateStatus.AVAILABLE,
                AppUpdateStatus.DOWNLOADING,
                AppUpdateStatus.READY_TO_INSTALL,
                AppUpdateStatus.NEEDS_INSTALL_PERMISSION,
            )
}

data class ReleaseAssetCandidate(
    val name: String,
    val downloadUrl: String,
    val size: Long,
)

data class Semver(val major: Int, val minor: Int, val patch: Int) : Comparable<Semver> {
    override fun compareTo(other: Semver): Int {
        if (major != other.major) return major.compareTo(other.major)
        if (minor != other.minor) return minor.compareTo(other.minor)
        return patch.compareTo(other.patch)
    }
}

/**
 * Pure JVM-testable GitHub Release version comparison, APK selector, and HTTPS host allowlist.
 */
object UpdateVersionMath {
    const val GITHUB_LATEST_RELEASE_API = "https://api.github.com/repos/ARYAN007H/galleria/releases/latest"
    const val RELEASES_PAGE_URL = "https://github.com/ARYAN007H/galleria/releases/latest"

    fun parseSemver(raw: String): Semver? {
        val cleaned = raw.trim().removePrefix("v").removePrefix("V")
        val core = cleaned.substringBefore('-').substringBefore('+')
        val parts = core.split('.')
        if (parts.isEmpty() || parts.size > 3) return null
        val major = parts[0].toIntOrNull() ?: return null
        val minor = parts.getOrNull(1)?.toIntOrNull() ?: 0
        val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
        if (major < 0 || minor < 0 || patch < 0) return null
        return Semver(major, minor, patch)
    }

    fun isNewerVersion(candidate: String, current: String): Boolean {
        val cand = parseSemver(candidate) ?: return false
        val curr = parseSemver(current) ?: return false
        return cand > curr
    }

    fun isTrustedGithubUrl(rawUrl: String): Boolean {
        val parsed = runCatching { URI(rawUrl.trim()) }.getOrNull() ?: return false
        if (!parsed.scheme.equals("https", ignoreCase = true)) return false
        val host = parsed.host?.lowercase()?.trimEnd('.') ?: return false
        val path = parsed.path?.lowercase().orEmpty()
        if (host == "github.com") {
            return path.startsWith("/aryan007h/galleria/")
        }
        if (host == "api.github.com") {
            return path.startsWith("/repos/aryan007h/galleria/")
        }
        return host == "objects.githubusercontent.com" ||
            host == "release-assets.githubusercontent.com" ||
            host == "github-releases.githubusercontent.com"
    }

    fun sanitizeApkFileName(raw: String): String {
        val leaf = raw.substringAfterLast('/').substringAfterLast('\\')
        val clean = buildString {
            for (ch in leaf) {
                if (ch.isLetterOrDigit() || ch == '.' || ch == '_' || ch == '-') {
                    append(ch)
                } else {
                    append('_')
                }
            }
        }.trimStart('.')
        val base = if (clean.isBlank()) "galleria-update.apk" else clean
        return if (base.lowercase().endsWith(".apk")) base else "$base.apk"
    }

    fun selectApkAsset(
        assets: List<ReleaseAssetCandidate>,
        supportedAbis: List<String>,
    ): ReleaseAssetCandidate? {
        val apks = assets.filter {
            it.name.lowercase().endsWith(".apk") && isTrustedGithubUrl(it.downloadUrl)
        }
        if (apks.isEmpty()) return null

        val releaseApks = apks.filterNot { it.name.lowercase().contains("debug") }
        val pool = releaseApks.ifEmpty { apks }

        // 1. Prefer exact ABI match in device preference order
        for (abi in supportedAbis) {
            val lowerAbi = abi.lowercase()
            val aliases = when (lowerAbi) {
                "arm64-v8a" -> listOf("arm64-v8a", "arm64", "aarch64")
                "armeabi-v7a" -> listOf("armeabi-v7a", "armv7")
                "x86_64" -> listOf("x86_64", "x64", "amd64")
                else -> listOf(lowerAbi)
            }
            val match = pool.firstOrNull { candidate ->
                val name = candidate.name.lowercase()
                aliases.any { alias -> name.contains(alias) }
            }
            if (match != null) return match
        }

        // 2. Universal APK
        pool.firstOrNull { it.name.lowercase().contains("universal") }?.let { return it }

        // 3. Fallback to first release APK
        return pool.first()
    }

    /**
     * Parses a standard `SHA256SUMS.txt` file and returns the expected lowercase 64-hex SHA-256
     * digest matching `assetName`, or null if not listed.
     */
    fun parseSha256Sums(manifestText: String, assetName: String): String? {
        val targetLeaf = assetName.substringAfterLast('/').substringAfterLast('\\').lowercase()
        if (targetLeaf.isBlank()) return null
        for (rawLine in manifestText.lineSequence()) {
            val line = rawLine.trim()
            if (line.isEmpty() || line.startsWith("#")) continue
            val parts = line.split(Regex("\\s+"), limit = 2)
            if (parts.size < 2) continue
            val hash = parts[0].trim().lowercase()
            val fileToken = parts[1].trim().removePrefix("*").substringAfterLast('/').substringAfterLast('\\').lowercase()
            if (hash.length == 64 && hash.all { it in '0'..'9' || it in 'a'..'f' } && fileToken == targetLeaf) {
                return hash
            }
        }
        return null
    }
}

@Serializable
private data class GithubReleaseAssetDto(
    val name: String = "",
    @SerialName("browser_download_url") val browserDownloadUrl: String = "",
    val size: Long = 0L,
)

@Serializable
private data class GithubReleaseDto(
    @SerialName("tag_name") val tagName: String = "",
    val name: String? = null,
    val body: String? = null,
    @SerialName("html_url") val htmlUrl: String? = null,
    val draft: Boolean = false,
    val prerelease: Boolean = false,
    val assets: List<GithubReleaseAssetDto> = emptyList(),
)

/**
 * Foolproof GitHub Releases Auto-Updater for Android.
 * Checks ARYAN007H/galleria/releases/latest, verifies APK host, size & ZIP/APK magic bytes,
 * handles Android 8+ unknown-sources install permission, and invokes the system APK installer
 * via scoped FileProvider.
 */
class AppUpdateManager(
    context: Context,
    private val prefs: AppearancePreferences,
) {
    private val appContext = context.applicationContext
    private val updatesDir = File(appContext.cacheDir, "updates")
    private val json = Json { ignoreUnknownKeys = true }
    private val checkingLock = AtomicBoolean(false)
    private val downloadingLock = AtomicBoolean(false)
    private val cancelDownloadFlag = AtomicBoolean(false)

    private val _state = MutableStateFlow(AppUpdateUiState())
    val state: StateFlow<AppUpdateUiState> = _state.asStateFlow()

    suspend fun initFromPreferencesAndMaybeAutoCheck() {
        val appearance = prefs.state.first()
        _state.update {
            it.copy(
                dismissedVersion = appearance.dismissedUpdateVersion,
                lastCheckedAtMs = appearance.lastUpdateCheckMs,
            )
        }
        val elapsed = System.currentTimeMillis() - appearance.lastUpdateCheckMs
        if (appearance.lastUpdateCheckMs == 0L || elapsed >= AUTO_CHECK_INTERVAL_MS) {
            checkForUpdates(force = false)
        }
    }

    suspend fun checkForUpdates(force: Boolean) = withContext(Dispatchers.IO) {
        if (!checkingLock.compareAndSet(false, true)) return@withContext
        try {
            val appearance = prefs.state.first()
            if (force) {
                _state.update {
                    it.copy(
                        status = AppUpdateStatus.CHECKING,
                        errorMessage = null,
                    )
                }
            }

            val conn = openTrustedHttpsConnection(UpdateVersionMath.GITHUB_LATEST_RELEASE_API, acceptJson = true)
            val responseBody: String
            val statusCode: Int
            try {
                statusCode = conn.responseCode
                if (statusCode == 403 || statusCode == 429) {
                    if (force) {
                        _state.update {
                            it.copy(
                                status = AppUpdateStatus.ERROR,
                                errorMessage = "GitHub rate limit reached. Try again in a few minutes.",
                            )
                        }
                    }
                    return@withContext
                }
                if (statusCode == 404) {
                    if (force) {
                        _state.update {
                            it.copy(
                                status = AppUpdateStatus.UP_TO_DATE,
                                errorMessage = null,
                            )
                        }
                    }
                    return@withContext
                }
                if (statusCode !in 200..299) {
                    if (force) {
                        _state.update {
                            it.copy(
                                status = AppUpdateStatus.ERROR,
                                errorMessage = "Could not reach GitHub Releases (HTTP $statusCode).",
                            )
                        }
                    }
                    return@withContext
                }
                responseBody = conn.inputStream.bufferedReader().use { it.readText() }
            } finally {
                conn.disconnect()
            }

            val now = System.currentTimeMillis()
            prefs.setLastUpdateCheckMs(now)

            val release = json.decodeFromString<GithubReleaseDto>(responseBody)
            if (release.draft || release.prerelease || release.tagName.isBlank()) {
                _state.update {
                    it.copy(
                        status = AppUpdateStatus.UP_TO_DATE,
                        lastCheckedAtMs = now,
                        errorMessage = null,
                    )
                }
                return@withContext
            }

            val latestClean = release.tagName.trim().removePrefix("v").removePrefix("V")
            val current = BuildConfig.VERSION_NAME
            val isNewer = UpdateVersionMath.isNewerVersion(latestClean, current)

            if (!isNewer) {
                _state.update {
                    it.copy(
                        status = AppUpdateStatus.UP_TO_DATE,
                        latestVersion = latestClean,
                        lastCheckedAtMs = now,
                        errorMessage = null,
                    )
                }
                return@withContext
            }

            val candidates = release.assets.map {
                ReleaseAssetCandidate(
                    name = it.name,
                    downloadUrl = it.browserDownloadUrl,
                    size = it.size,
                )
            }
            val selected = UpdateVersionMath.selectApkAsset(candidates, Build.SUPPORTED_ABIS.toList())
            val checksumAsset = candidates.firstOrNull { asset ->
                val lower = asset.name.lowercase()
                (lower == "sha256sums.txt" || lower == "sha256sums" || lower.endsWith("sha256.txt")) &&
                    UpdateVersionMath.isTrustedGithubUrl(asset.downloadUrl)
            }
            val safeReleaseUrl = release.htmlUrl?.takeIf { UpdateVersionMath.isTrustedGithubUrl(it) }
                ?: UpdateVersionMath.RELEASES_PAGE_URL

            // Manual check un-dismisses so user can act on the discovered update immediately
            val effectiveDismissed = if (force) {
                prefs.setDismissedUpdateVersion("")
                ""
            } else {
                appearance.dismissedUpdateVersion
            }

            // Check if the exact APK is already downloaded & intact in cache
            val cachedApk = selected?.let { asset ->
                val f = File(updatesDir, UpdateVersionMath.sanitizeApkFileName(asset.name))
                if (isValidDownloadedApk(f, asset.size)) f else null
            }

            val nextStatus = when {
                selected == null -> AppUpdateStatus.AVAILABLE
                cachedApk != null -> if (canInstallPackages()) {
                    AppUpdateStatus.READY_TO_INSTALL
                } else {
                    AppUpdateStatus.NEEDS_INSTALL_PERMISSION
                }
                else -> AppUpdateStatus.AVAILABLE
            }

            _state.update {
                it.copy(
                    status = nextStatus,
                    latestVersion = latestClean,
                    releaseName = release.name?.takeIf { n -> n.isNotBlank() } ?: "Galleria v$latestClean",
                    releaseNotes = release.body?.trim()?.take(1800) ?: "",
                    releaseUrl = safeReleaseUrl,
                    assetName = selected?.name,
                    assetSizeBytes = selected?.size ?: 0L,
                    downloadUrl = selected?.downloadUrl,
                    checksumUrl = checksumAsset?.downloadUrl,
                    checksumVerified = false,
                    downloadedBytes = cachedApk?.length() ?: 0L,
                    totalBytes = selected?.size ?: 0L,
                    progress = if (cachedApk != null) 100 else 0,
                    downloadedFilePath = cachedApk?.absolutePath,
                    dismissedVersion = effectiveDismissed,
                    lastCheckedAtMs = now,
                    errorMessage = null,
                )
            }
        } catch (t: Throwable) {
            if (force) {
                _state.update {
                    it.copy(
                        status = AppUpdateStatus.ERROR,
                        errorMessage = "Could not check for updates. Verify your internet connection.",
                    )
                }
            }
        } finally {
            checkingLock.set(false)
        }
    }

    suspend fun downloadUpdate(): Boolean = withContext(Dispatchers.IO) {
        val current = _state.value
        val downloadUrl = current.downloadUrl
        val assetName = current.assetName
        if (downloadUrl.isNullOrBlank() || assetName.isNullOrBlank()) {
            _state.update {
                it.copy(
                    status = AppUpdateStatus.ERROR,
                    errorMessage = "No Android APK was found in this release yet.",
                )
            }
            return@withContext false
        }
        if (!UpdateVersionMath.isTrustedGithubUrl(downloadUrl)) {
            _state.update {
                it.copy(
                    status = AppUpdateStatus.ERROR,
                    errorMessage = "Blocked untrusted update download URL.",
                )
            }
            return@withContext false
        }
        if (!downloadingLock.compareAndSet(false, true)) return@withContext false
        cancelDownloadFlag.set(false)

        val safeName = UpdateVersionMath.sanitizeApkFileName(assetName)
        val targetFile = File(updatesDir, safeName)
        val partFile = File(updatesDir, "$safeName.part")

        try {
            if (!updatesDir.exists() && !updatesDir.mkdirs()) {
                throw IllegalStateException("Could not create update cache folder.")
            }

            // Require official SHA256SUMS.txt before accepting cached or freshly downloaded APKs (fail-closed)
            val checksumUrl = current.checksumUrl
            if (checksumUrl.isNullOrBlank() || !UpdateVersionMath.isTrustedGithubUrl(checksumUrl)) {
                throw SecurityException("Release is missing official SHA256SUMS.txt — update aborted for your safety.")
            }
            val expectedSha = fetchExpectedSha256(checksumUrl, assetName)
                ?: throw SecurityException("Could not verify APK checksum in SHA256SUMS.txt — update aborted.")

            // Re-use intact cached APK only when exact SHA-256 matches
            if (isValidDownloadedApk(targetFile, current.assetSizeBytes)) {
                val cachedSha = computeFileSha256(targetFile)
                if (cachedSha.equals(expectedSha, ignoreCase = true)) {
                    val readyStatus = if (canInstallPackages()) {
                        AppUpdateStatus.READY_TO_INSTALL
                    } else {
                        AppUpdateStatus.NEEDS_INSTALL_PERMISSION
                    }
                    _state.update {
                        it.copy(
                            status = readyStatus,
                            checksumVerified = true,
                            downloadedBytes = targetFile.length(),
                            totalBytes = targetFile.length(),
                            progress = 100,
                            downloadedFilePath = targetFile.absolutePath,
                            errorMessage = null,
                        )
                    }
                    return@withContext true
                } else {
                    targetFile.delete()
                }
            }

            // Clean old stale update files before downloading a fresh one
            updatesDir.listFiles()?.forEach { existing ->
                if (existing.name != safeName && existing.name != "$safeName.part") {
                    existing.delete()
                }
            }

            _state.update {
                it.copy(
                    status = AppUpdateStatus.DOWNLOADING,
                    downloadedBytes = 0L,
                    totalBytes = current.assetSizeBytes,
                    progress = 0,
                    errorMessage = null,
                )
            }

            val conn = openTrustedHttpsConnection(downloadUrl, acceptJson = false)
            try {
                val code = conn.responseCode
                if (code !in 200..299) {
                    throw IllegalStateException("Download failed with HTTP $code.")
                }
                val contentLength = conn.contentLengthLong
                val expectedTotal = when {
                    contentLength > 0L -> contentLength
                    current.assetSizeBytes > 0L -> current.assetSizeBytes
                    else -> 0L
                }
                var downloaded = 0L
                var lastEmit = 0L
                val shaDigest = MessageDigest.getInstance("SHA-256")

                if (partFile.exists()) partFile.delete()

                conn.inputStream.use { input ->
                    FileOutputStream(partFile).use { output ->
                        val buffer = ByteArray(32 * 1024)
                        while (true) {
                            if (cancelDownloadFlag.get() || !currentCoroutineContext().isActive) {
                                throw CancellationException("Update download cancelled")
                            }
                            val read = input.read(buffer)
                            if (read <= 0) break
                            output.write(buffer, 0, read)
                            shaDigest.update(buffer, 0, read)
                            downloaded += read

                            val now = System.currentTimeMillis()
                            if (now - lastEmit >= 90L || (expectedTotal > 0L && downloaded >= expectedTotal)) {
                                lastEmit = now
                                val pct = if (expectedTotal > 0L) {
                                    ((downloaded * 100L) / expectedTotal).toInt().coerceIn(0, 99)
                                } else {
                                    0
                                }
                                _state.update {
                                    it.copy(
                                        status = AppUpdateStatus.DOWNLOADING,
                                        downloadedBytes = downloaded,
                                        totalBytes = expectedTotal,
                                        progress = pct,
                                    )
                                }
                            }
                        }
                        output.fd.sync()
                    }
                }

                if (expectedTotal > 0L && downloaded != expectedTotal) {
                    partFile.delete()
                    throw IllegalStateException("Incomplete APK download ($downloaded / $expectedTotal bytes).")
                }
                if (!hasZipPkHeader(partFile)) {
                    partFile.delete()
                    throw IllegalStateException("Downloaded file is not a valid Android APK package.")
                }

                // Fail-closed SHA-256 verification against official release SHA256SUMS.txt
                val actualSha = shaDigest.digest().joinToString("") { "%02x".format(it) }
                if (!actualSha.equals(expectedSha, ignoreCase = true)) {
                    partFile.delete()
                    throw SecurityException("APK SHA-256 verification failed — update aborted for your safety.")
                }
                val checksumVerified = true

                if (targetFile.exists()) targetFile.delete()
                if (!partFile.renameTo(targetFile)) {
                    partFile.copyTo(targetFile, overwrite = true)
                    partFile.delete()
                }

                val readyStatus = if (canInstallPackages()) {
                    AppUpdateStatus.READY_TO_INSTALL
                } else {
                    AppUpdateStatus.NEEDS_INSTALL_PERMISSION
                }

                _state.update {
                    it.copy(
                        status = readyStatus,
                        checksumVerified = checksumVerified,
                        downloadedBytes = targetFile.length(),
                        totalBytes = targetFile.length(),
                        progress = 100,
                        downloadedFilePath = targetFile.absolutePath,
                        errorMessage = null,
                    )
                }
                true
            } finally {
                conn.disconnect()
            }
        } catch (ce: CancellationException) {
            partFile.delete()
            _state.update {
                it.copy(
                    status = AppUpdateStatus.AVAILABLE,
                    downloadedBytes = 0L,
                    progress = 0,
                    errorMessage = null,
                )
            }
            false
        } catch (t: Throwable) {
            partFile.delete()
            _state.update {
                it.copy(
                    status = AppUpdateStatus.ERROR,
                    downloadedBytes = 0L,
                    progress = 0,
                    errorMessage = t.message?.take(140) ?: "APK download failed.",
                )
            }
            false
        } finally {
            downloadingLock.set(false)
        }
    }

    fun cancelDownload() {
        cancelDownloadFlag.set(true)
    }

    suspend fun dismissBanner() {
        val ver = _state.value.latestVersion ?: return
        prefs.setDismissedUpdateVersion(ver)
        _state.update { it.copy(dismissedVersion = ver) }
    }

    fun canInstallPackages(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            appContext.packageManager.canRequestPackageInstalls()
        } else {
            true
        }
    }

    fun refreshInstallPermission(): Boolean {
        val granted = canInstallPackages()
        val current = _state.value
        if (granted && current.status == AppUpdateStatus.NEEDS_INSTALL_PERMISSION && current.downloadedFilePath != null) {
            _state.update { it.copy(status = AppUpdateStatus.READY_TO_INSTALL) }
        }
        return granted
    }

    fun createUnknownSourcesSettingsIntent(): Intent {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Intent(
                Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                Uri.parse("package:${appContext.packageName}"),
            )
        } else {
            Intent(Settings.ACTION_SECURITY_SETTINGS)
        }
    }

    fun createInstallApkIntent(): Intent? {
        val path = _state.value.downloadedFilePath ?: return null
        val file = File(path)
        val canonicalDir = runCatching { updatesDir.canonicalFile }.getOrNull() ?: return null
        val canonicalFile = runCatching { file.canonicalFile }.getOrNull() ?: return null
        if (!canonicalFile.path.startsWith(canonicalDir.path + File.separator)) return null
        if (!canonicalFile.isFile || !hasZipPkHeader(canonicalFile)) return null

        val uri = FileProvider.getUriForFile(
            appContext,
            "${appContext.packageName}.fileprovider",
            canonicalFile,
        )
        return Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    }

    private fun isValidDownloadedApk(file: File, expectedSize: Long): Boolean {
        if (!file.isFile || file.length() < 1_000_000L) return false
        if (expectedSize > 0L && file.length() != expectedSize) return false
        return hasZipPkHeader(file)
    }

    private fun computeFileSha256(file: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        file.inputStream().use { input ->
            val buf = ByteArray(32 * 1024)
            while (true) {
                val read = input.read(buf)
                if (read <= 0) break
                digest.update(buf, 0, read)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }

    private fun fetchExpectedSha256(checksumUrl: String, assetName: String): String? {
        return runCatching {
            val conn = openTrustedHttpsConnection(checksumUrl, acceptJson = false)
            try {
                if (conn.responseCode !in 200..299) return@runCatching null
                val body = conn.inputStream.bufferedReader().use { it.readText().take(64 * 1024) }
                UpdateVersionMath.parseSha256Sums(body, assetName)
            } finally {
                conn.disconnect()
            }
        }.getOrNull()
    }

    private fun hasZipPkHeader(file: File): Boolean {
        if (!file.isFile || file.length() < 4L) return false
        return runCatching {
            RandomAccessFile(file, "r").use { raf ->
                raf.readByte() == 0x50.toByte() && raf.readByte() == 0x4B.toByte()
            }
        }.getOrDefault(false)
    }

    private fun openTrustedHttpsConnection(initialUrl: String, acceptJson: Boolean): HttpURLConnection {
        var currentUrl = initialUrl
        repeat(MAX_REDIRECTS + 1) {
            if (!UpdateVersionMath.isTrustedGithubUrl(currentUrl)) {
                throw SecurityException("Blocked untrusted redirect host.")
            }
            val conn = (URL(currentUrl).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = false
                connectTimeout = 15_000
                readTimeout = 30_000
                requestMethod = "GET"
                setRequestProperty("User-Agent", "Galleria-Android/${BuildConfig.VERSION_NAME}")
                if (acceptJson) {
                    setRequestProperty("Accept", "application/vnd.github+json")
                    setRequestProperty("X-GitHub-Api-Version", "2022-11-28")
                }
            }
            val status = conn.responseCode
            if (status in listOf(301, 302, 303, 307, 308)) {
                val location = conn.getHeaderField("Location")
                conn.disconnect()
                if (location.isNullOrBlank()) {
                    throw IllegalStateException("Redirect missing Location header.")
                }
                currentUrl = URI(currentUrl).resolve(location).toString()
            } else {
                return conn
            }
        }
        throw IllegalStateException("Too many redirects while fetching release.")
    }

    companion object {
        private const val AUTO_CHECK_INTERVAL_MS = 6L * 60L * 60L * 1000L
        private const val MAX_REDIRECTS = 6
    }
}
