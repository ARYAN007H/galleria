package com.galleria.android.data.sync

import com.galleria.android.data.model.DevColor
import com.galleria.android.data.model.DevEffects
import com.galleria.android.data.model.DevGrain
import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevVignette
import com.galleria.android.data.model.DevWb
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.security.SecuritySanitizer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.net.URLDecoder
import java.nio.charset.StandardCharsets
import java.security.MessageDigest

data class LanPairingPayload(
    val peerId: String,
    val deviceName: String,
    val host: String?,
    val port: Int,
    val pin: String,
    val token: String,
    val rawUri: String,
)

@Serializable
data class LanSyncAdjustmentsDto(
    val exposure: Float = 0f,
    val contrast: Float = 0f,
    val highlights: Float = 0f,
    val shadows: Float = 0f,
    val temperature: Float = 6500f,
    val tint: Float = 0f,
    val vibrance: Float = 0f,
    val saturation: Float = 0f,
    val clarity: Float = 0f,
    val grainAmount: Float = 0f,
    val vignetteAmount: Float = 0f,
    val monochrome: Boolean = false,
    val treatment: String? = null,
) {
    fun toDevelopSettings(): DevelopSettings = DevelopSettings(
        treatment = if (monochrome || treatment.equals("bw", ignoreCase = true)) "bw" else "color",
        wb = DevWb(temp = temperature, tint = tint),
        light = DevLight(
            exposure = exposure,
            contrast = contrast,
            highlights = highlights,
            shadows = shadows,
        ),
        color = DevColor(vibrance = vibrance, saturation = saturation),
        effects = DevEffects(clarity = clarity),
        grain = DevGrain(amount = grainAmount),
        vignette = DevVignette(amount = vignetteAmount),
    ).sanitized()

    companion object {
        fun fromDevelopSettings(s: DevelopSettings): LanSyncAdjustmentsDto = LanSyncAdjustmentsDto(
            exposure = s.light.exposure,
            contrast = s.light.contrast,
            highlights = s.light.highlights,
            shadows = s.light.shadows,
            temperature = s.wb.temp,
            tint = s.wb.tint,
            vibrance = s.color.vibrance,
            saturation = s.color.saturation,
            clarity = s.effects.clarity,
            grainAmount = s.grain.amount,
            vignetteAmount = s.vignette.amount,
            monochrome = s.treatment == "bw",
            treatment = if (s.treatment == "bw") "bw" else "color",
        )
    }
}

@Serializable
data class LanSyncPhotoRecordDto(
    val filename: String,
    val rating: Int = 0,
    val flag: String = "none",
    val updatedAt: Long = 0L,
    val adjustments: LanSyncAdjustmentsDto? = null,
    val relativeKey: String? = null,
)

@Serializable
data class LanSyncRecipeRecordDto(
    val name: String,
    val updatedAt: Long = 0L,
    val adjustments: LanSyncAdjustmentsDto = LanSyncAdjustmentsDto(),
)

@Serializable
data class LanSyncBundleDto(
    val schema: String = "galleria-lan-sync-v1",
    val peerId: String = "android",
    val deviceName: String = "Galleria Android",
    val exportedAt: Long = 0L,
    val records: Map<String, LanSyncPhotoRecordDto> = emptyMap(),
    val smartAlbums: List<JsonObject> = emptyList(),
    val customRecipes: List<LanSyncRecipeRecordDto> = emptyList(),
)

@Serializable
data class LanPeerPingDto(
    val ok: Boolean = false,
    val protocol: String = "",
    val peerId: String = "",
    val deviceName: String = "",
    val recordCount: Int = 0,
)

@Serializable
data class LanDiscoveredPeerDto(
    val protocol: String = "",
    val peerId: String = "",
    val deviceName: String = "",
    val host: String = "",
    val port: Int = 47831,
)

data class LanSyncConflict(
    val filename: String,
    val localRecord: LanSyncPhotoRecordDto,
    val remoteRecord: LanSyncPhotoRecordDto,
)

enum class LanConflictChoice {
    KEEP_PHONE,
    KEEP_DESKTOP,
}

data class LanSyncOutcome(
    val peerName: String,
    val host: String,
    val port: Int,
    val updatedPhotos: Int,
    val importedRecipes: Int,
    val pushedPhotos: Int,
    val pushedRecipes: Int,
    val pendingConflicts: List<LanSyncConflict> = emptyList(),
)

/**
 * Pure JVM-testable parser & strict RFC1918 LAN IPv4 validator for `galleria-sync://v1?...` QR codes.
 */
object LanSyncMath {
    private const val PREFIX = "galleria-sync://v1?"

    /**
     * Strictly allows private RFC 1918 IPv4 addresses only (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16).
     * Rejects public IPs, loopback, link-local metadata (169.254.169.254), and arbitrary hostnames.
     */
    fun isPrivateLanIpv4(raw: String): Boolean {
        val trimmed = raw.trim()
        val parts = trimmed.split('.')
        if (parts.size != 4) return false
        val octets = parts.map { part ->
            if (part.isEmpty() || part.length > 3 || !part.all { it.isDigit() }) return false
            val v = part.toIntOrNull() ?: return false
            if (v !in 0..255) return false
            v
        }
        val a = octets[0]
        val b = octets[1]
        return a == 10 || (a == 172 && b in 16..31) || (a == 192 && b == 168)
    }

    fun parseLanPairingUri(raw: String): LanPairingPayload? {
        val trimmed = raw.trim()
        if (!trimmed.startsWith(PREFIX, ignoreCase = true) || trimmed.length > 1024) return null
        val query = trimmed.substring(PREFIX.length)
        if (query.isBlank()) return null

        val params = mutableMapOf<String, String>()
        for (pair in query.split('&')) {
            val idx = pair.indexOf('=')
            if (idx <= 0) continue
            val key = decodeParam(pair.substring(0, idx))
            val value = decodeParam(pair.substring(idx + 1))
            if (key.isNotEmpty()) params[key] = value
        }

        val peerId = SecuritySanitizer.sanitizeDisplayLabel(params["peer"].orEmpty(), 32, "")
        val token = params["tok"].orEmpty().trim()
        val pin = params["pin"].orEmpty().trim()
        if (peerId.isBlank() || token.length < 12 || token.length > 96 || !token.all { it.isLetterOrDigit() || it == '-' || it == '_' }) {
            return null
        }
        if (pin.length != 6 || !pin.all { it.isDigit() }) {
            return null
        }
        val port = params["port"]?.toIntOrNull()?.takeIf { it in 1024..65535 } ?: 47831
        val rawHost = params["host"]?.trim().orEmpty()
        val validHost = if (rawHost.isNotEmpty()) {
            if (!isPrivateLanIpv4(rawHost)) return null else rawHost
        } else {
            null
        }
        val deviceName = SecuritySanitizer.sanitizeDisplayLabel(
            params["name"].orEmpty(),
            40,
            "Galleria Desktop",
        )

        return LanPairingPayload(
            peerId = peerId,
            deviceName = deviceName,
            host = validHost,
            port = port,
            pin = pin,
            token = token,
            rawUri = trimmed,
        )
    }

    fun formatPin(pin: String): String {
        val digits = pin.filter { it.isDigit() }
        return if (digits.length == 6) "${digits.substring(0, 3)} ${digits.substring(3)}" else pin
    }

    fun sanitizeHeaderValue(raw: String): String =
        raw.filter { it.code in 32..126 && it != '\r' && it != '\n' }.take(96)

    fun buildPhotoSyncKey(filename: String, folderRel: String? = null): String {
        val cleanFile = filename.trim()
        val cleanFolder = (folderRel ?: "")
            .replace('\\', '/')
            .trim('/')
            .trim()
        return if (cleanFolder.isNotEmpty()) "$cleanFolder/$cleanFile" else cleanFile
    }

    fun detectConflicts(
        localRecords: Map<String, LanSyncPhotoRecordDto>,
        remoteRecords: Map<String, LanSyncPhotoRecordDto>,
    ): List<LanSyncConflict> {
        val out = mutableListOf<LanSyncConflict>()
        // Build unambiguous bare-filename lookup so Desktop ("Travel/IMG_001.jpg") matches Android ("Camera/IMG_001.jpg" or "IMG_001.jpg")
        val byFilenameCount = mutableMapOf<String, Int>()
        val byFilenameRecord = mutableMapOf<String, LanSyncPhotoRecordDto>()
        for (rec in localRecords.values) {
            val fn = rec.filename
            byFilenameCount[fn] = (byFilenameCount[fn] ?: 0) + 1
            byFilenameRecord[fn] = rec
        }

        for ((key, remote) in remoteRecords) {
            val unambiguousFallback =
                if (byFilenameCount[remote.filename] == 1) byFilenameRecord[remote.filename] else null
            val local = localRecords[remote.relativeKey ?: key]
                ?: localRecords[key]
                ?: unambiguousFallback
                ?: continue
            val ratingDiff = local.rating != remote.rating && local.rating > 0 && remote.rating > 0
            val flagDiff = local.flag != remote.flag && local.flag != "none" && remote.flag != "none"
            val adjDiff = local.adjustments != null && remote.adjustments != null && local.adjustments != remote.adjustments
            if (ratingDiff || flagDiff || adjDiff) {
                out += LanSyncConflict(
                    filename = remote.relativeKey ?: key,
                    localRecord = local,
                    remoteRecord = remote,
                )
            }
        }
        return out
    }

    private fun decodeParam(s: String): String =
        runCatching { URLDecoder.decode(s, StandardCharsets.UTF_8.name()) }.getOrDefault(s)
}

/**
 * Direct local-Wi-Fi HTTP/1.1 peer client over TCP sockets restricted strictly to validated
 * RFC 1918 LAN IPv4 addresses. Keeps AndroidManifest `usesCleartextTraffic="false"` intact
 * for all internet requests while allowing instant zero-cloud LAN sync with Desktop.
 */
object LanSyncClient {
    private const val CONNECT_TIMEOUT_MS = 5_000
    private const val READ_TIMEOUT_MS = 12_000
    private const val MAX_RESPONSE_BYTES = 2 * 1024 * 1024

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    suspend fun pingPeer(
        pairing: LanPairingPayload,
        hostOverride: String? = null,
        localDeviceName: String = "Galleria Android",
    ): Result<LanPeerPingDto> = withContext(Dispatchers.IO) {
        runCatching {
            val host = resolveValidHost(pairing, hostOverride)
            val resp = executeLanHttp(
                host = host,
                port = pairing.port,
                method = "GET",
                path = "/api/lan-sync/ping",
                token = pairing.token,
                pin = pairing.pin,
                deviceName = localDeviceName,
                bodyBytes = null,
            )
            ensureSuccessStatus(resp.statusCode, resp.body)
            json.decodeFromString<LanPeerPingDto>(resp.body)
        }
    }

    suspend fun exchangeBundle(
        pairing: LanPairingPayload,
        outgoing: LanSyncBundleDto,
        hostOverride: String? = null,
    ): Result<LanSyncBundleDto> = withContext(Dispatchers.IO) {
        runCatching {
            val host = resolveValidHost(pairing, hostOverride)
            val payloadBytes = json.encodeToString(outgoing).toByteArray(StandardCharsets.UTF_8)
            if (payloadBytes.size > MAX_RESPONSE_BYTES) {
                throw IllegalStateException("Sync bundle is too large to transfer.")
            }
            val resp = executeLanHttp(
                host = host,
                port = pairing.port,
                method = "POST",
                path = "/api/lan-sync/exchange",
                token = pairing.token,
                pin = pairing.pin,
                deviceName = outgoing.deviceName,
                bodyBytes = payloadBytes,
            )
            ensureSuccessStatus(resp.statusCode, resp.body)
            val parsed = json.decodeFromString<LanSyncBundleDto>(resp.body)
            if (parsed.schema != "galleria-lan-sync-v1") {
                throw IllegalStateException("Unexpected sync bundle schema from Desktop.")
            }
            parsed
        }
    }

    /**
     * Zero-Conf UDP broadcast peer discovery (port 47832).
     * Re-locates paired Galleria Desktop even if router DHCP assigns a new LAN IP.
     */
    suspend fun discoverDesktopPeer(
        expectedPeerId: String? = null,
        timeoutMs: Int = 1_500,
    ): LanDiscoveredPeerDto? = withContext(Dispatchers.IO) {
        runCatching {
            DatagramSocket().use { socket ->
                socket.broadcast = true
                socket.soTimeout = timeoutMs
                val probe = "GALLERIA_DISCOVER_V1".toByteArray(StandardCharsets.UTF_8)
                val target = InetAddress.getByName("255.255.255.255")
                socket.send(DatagramPacket(probe, probe.size, target, 47832))

                val deadline = System.currentTimeMillis() + timeoutMs
                val recvBuf = ByteArray(1024)
                while (System.currentTimeMillis() < deadline) {
                    val remaining = (deadline - System.currentTimeMillis()).toInt().coerceAtLeast(100)
                    socket.soTimeout = remaining
                    val packet = DatagramPacket(recvBuf, recvBuf.size)
                    try {
                        socket.receive(packet)
                    } catch (_: Throwable) {
                        break
                    }
                    val senderIp = packet.address?.hostAddress?.trim().orEmpty()
                    if (!LanSyncMath.isPrivateLanIpv4(senderIp)) continue
                    val raw = String(packet.data, 0, packet.length, StandardCharsets.UTF_8).trim()
                    val dto = runCatching { json.decodeFromString<LanDiscoveredPeerDto>(raw) }.getOrNull()
                        ?: continue
                    if (dto.protocol != "galleria-lan-sync-v1") continue
                    val resolvedHost = if (LanSyncMath.isPrivateLanIpv4(dto.host)) dto.host else senderIp
                    val normalized = dto.copy(host = resolvedHost)
                    if (expectedPeerId.isNullOrBlank() || normalized.peerId == expectedPeerId) {
                        return@runCatching normalized
                    }
                }
                null
            }
        }.getOrNull()
    }

    /**
     * Streams a photo or RAW file directly to Desktop over local Wi-Fi with SHA-256 integrity check.
     * Strictly enforces RFC1918 LAN IPv4 and a 50 MiB transfer cap.
     */
    suspend fun uploadPhotoToDesktop(
        pairing: LanPairingPayload,
        filename: String,
        openStream: () -> InputStream?,
        hostOverride: String? = null,
        localDeviceName: String = "Galleria Android",
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val host = resolveValidHost(pairing, hostOverride)
            val maxBytes = 50 * 1024 * 1024

            // Pass 1: compute SHA-256 and exact byte length while enforcing 50 MiB cap
            val digest = MessageDigest.getInstance("SHA-256")
            var totalBytes = 0L
            (openStream() ?: throw IllegalStateException("Could not open local photo for reading.")).use { input ->
                val buf = ByteArray(32 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    totalBytes += n
                    if (totalBytes > maxBytes) {
                        throw IllegalStateException("Photo exceeds the 50 MiB LAN upload limit.")
                    }
                    digest.update(buf, 0, n)
                }
            }
            if (totalBytes <= 0L) throw IllegalStateException("Photo file is empty.")
            val shaHex = digest.digest().joinToString("") { "%02x".format(it) }

            val safeToken = LanSyncMath.sanitizeHeaderValue(pairing.token)
            val safePin = LanSyncMath.sanitizeHeaderValue(pairing.pin)
            val safeDevice = LanSyncMath.sanitizeHeaderValue(localDeviceName)
            val safeFile = LanSyncMath.sanitizeHeaderValue(filename.ifBlank { "photo.jpg" })

            Socket().use { socket ->
                socket.connect(InetSocketAddress(host, pairing.port), CONNECT_TIMEOUT_MS)
                socket.soTimeout = 45_000

                val headers = buildString {
                    append("POST /api/lan-sync/media/upload HTTP/1.1\r\n")
                    append("Host: $host:${pairing.port}\r\n")
                    append("X-Galleria-Token: $safeToken\r\n")
                    append("X-Galleria-Pin: $safePin\r\n")
                    append("X-Galleria-Device: $safeDevice\r\n")
                    append("X-Galleria-Filename: $safeFile\r\n")
                    append("X-Galleria-Sha256: $shaHex\r\n")
                    append("Content-Type: application/octet-stream\r\n")
                    append("Content-Length: $totalBytes\r\n")
                    append("Connection: close\r\n\r\n")
                }

                val out = socket.getOutputStream()
                out.write(headers.toByteArray(StandardCharsets.UTF_8))

                (openStream() ?: throw IllegalStateException("Could not stream photo to Desktop.")).use { input ->
                    val buf = ByteArray(32 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        out.write(buf, 0, n)
                    }
                }
                out.flush()

                val input = BufferedInputStream(socket.getInputStream())
                val rawOut = ByteArrayOutputStream()
                val buf = ByteArray(4096)
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    if (rawOut.size() + n > 64 * 1024) break
                    rawOut.write(buf, 0, n)
                }
                val bytes = rawOut.toByteArray()
                val sepIdx = findHeaderEnd(bytes)
                if (sepIdx < 0) throw IllegalStateException("Malformed upload response from Desktop.")
                val headerStr = String(bytes, 0, sepIdx, StandardCharsets.UTF_8)
                val statusCode = headerStr.lineSequence().firstOrNull()
                    ?.split(' ')?.getOrNull(1)?.toIntOrNull()
                    ?: throw IllegalStateException("Invalid HTTP status from Desktop.")
                val bodyStr = String(bytes, sepIdx + 4, bytes.size - (sepIdx + 4), StandardCharsets.UTF_8)
                ensureSuccessStatus(statusCode, bodyStr)
                safeFile
            }
        }
    }

    private fun resolveValidHost(pairing: LanPairingPayload, hostOverride: String?): String {
        val chosen = hostOverride?.trim()?.takeIf { it.isNotEmpty() } ?: pairing.host
            ?: throw IllegalArgumentException("Enter your Desktop's local Wi-Fi IP (e.g. 192.168.1.42).")
        if (!LanSyncMath.isPrivateLanIpv4(chosen)) {
            throw SecurityException("Only private local Wi-Fi IPv4 addresses (192.168.x.x / 10.x.x.x / 172.16–31.x.x) are allowed.")
        }
        return chosen
    }

    private fun ensureSuccessStatus(statusCode: Int, body: String) {
        when (statusCode) {
            in 200..299 -> return
            401 -> throw IllegalStateException("Pairing PIN or token rejected — refresh the QR code on Desktop.")
            410 -> throw IllegalStateException("Pairing session expired — refresh the QR code on Desktop.")
            429 -> throw IllegalStateException("Too many failed attempts — refresh the QR code on Desktop.")
            else -> throw IllegalStateException("Desktop LAN Sync returned HTTP $statusCode${if (body.isNotBlank()) "." else ""}")
        }
    }

    private data class RawHttpResponse(val statusCode: Int, val body: String)

    private fun executeLanHttp(
        host: String,
        port: Int,
        method: String,
        path: String,
        token: String,
        pin: String,
        deviceName: String,
        bodyBytes: ByteArray?,
    ): RawHttpResponse {
        val safeToken = LanSyncMath.sanitizeHeaderValue(token)
        val safePin = LanSyncMath.sanitizeHeaderValue(pin)
        val safeDevice = LanSyncMath.sanitizeHeaderValue(deviceName)

        Socket().use { socket ->
            socket.connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
            socket.soTimeout = READ_TIMEOUT_MS

            val reqHeaders = buildString {
                append("$method $path HTTP/1.1\r\n")
                append("Host: $host:$port\r\n")
                append("X-Galleria-Token: $safeToken\r\n")
                append("X-Galleria-Pin: $safePin\r\n")
                append("X-Galleria-Device: $safeDevice\r\n")
                if (bodyBytes != null) {
                    append("Content-Type: application/json; charset=utf-8\r\n")
                    append("Content-Length: ${bodyBytes.size}\r\n")
                }
                append("Connection: close\r\n\r\n")
            }

            val out = socket.getOutputStream()
            out.write(reqHeaders.toByteArray(StandardCharsets.UTF_8))
            if (bodyBytes != null) {
                out.write(bodyBytes)
            }
            out.flush()

            val input = BufferedInputStream(socket.getInputStream())
            val rawOut = ByteArrayOutputStream()
            val buf = ByteArray(8192)
            while (true) {
                val n = input.read(buf)
                if (n <= 0) break
                if (rawOut.size() + n > MAX_RESPONSE_BYTES + 16_384) {
                    throw IllegalStateException("Response exceeded 2 MiB safety cap.")
                }
                rawOut.write(buf, 0, n)
            }

            val bytes = rawOut.toByteArray()
            val sepIdx = findHeaderEnd(bytes)
            if (sepIdx < 0) {
                throw IllegalStateException("Malformed response from Desktop LAN Sync.")
            }
            val headerStr = String(bytes, 0, sepIdx, StandardCharsets.UTF_8)
            val statusLine = headerStr.lineSequence().firstOrNull().orEmpty()
            val statusCode = statusLine.split(' ').getOrNull(1)?.toIntOrNull()
                ?: throw IllegalStateException("Invalid HTTP status from Desktop.")
            val bodyStr = String(bytes, sepIdx + 4, bytes.size - (sepIdx + 4), StandardCharsets.UTF_8)
            return RawHttpResponse(statusCode, bodyStr)
        }
    }

    private fun findHeaderEnd(bytes: ByteArray): Int {
        for (i in 0..bytes.size - 4) {
            if (bytes[i] == '\r'.code.toByte() &&
                bytes[i + 1] == '\n'.code.toByte() &&
                bytes[i + 2] == '\r'.code.toByte() &&
                bytes[i + 3] == '\n'.code.toByte()
            ) {
                return i
            }
        }
        return -1
    }
}
