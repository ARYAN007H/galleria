package com.galleria.android.engine

import ai.onnxruntime.OrtEnvironment
import ai.onnxruntime.OrtSession
import android.content.Context
import android.os.Build
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean

enum class OnDeviceModelStatus {
    NOT_INSTALLED,
    DOWNLOADING,
    INSTALLED,
    ERROR,
}

data class OnDeviceModelSpec(
    val id: String,
    val name: String,
    val fileName: String,
    val expectedBytes: Long,
    val runtimeBadge: String,
    val description: String,
    val downloadUrl: String,
    val fallbackLabel: String,
)

data class OnDeviceModelState(
    val spec: OnDeviceModelSpec,
    val status: OnDeviceModelStatus = OnDeviceModelStatus.NOT_INSTALLED,
    val downloadedBytes: Long = 0L,
    val totalBytes: Long = spec.expectedBytes,
    val progress: Int = 0,
    val localPath: String? = null,
    val errorMessage: String? = null,
)

/**
 * Pure JVM-testable catalog & URL safety validator for the 4 quantized on-device ONNX models.
 */
object ModelCatalogMath {
    const val ID_SEMANTIC_CLIP = "semantic-clip"
    const val ID_SUBJECT_SEG = "subject-seg"
    const val ID_DEPTH_BOKEH = "depth-bokeh"
    const val ID_NEURAL_DENOISE = "neural-denoise"

    val SPECS: List<OnDeviceModelSpec> = listOf(
        OnDeviceModelSpec(
            id = ID_SEMANTIC_CLIP,
            name = "MobileCLIP-S0 Vision (INT8)",
            fileName = "mobileclip_s0_vision_q8.onnx",
            expectedBytes = 11_846_843L,
            runtimeBadge = "ONNX · NNAPI",
            description = "Natural-language offline photo search embeddings directly on your phone.",
            downloadUrl = "https://huggingface.co/Xenova/mobileclip_s0/resolve/main/onnx/vision_model_quantized.onnx",
            fallbackLabel = "Offline lexical & EXIF concept search active",
        ),
        OnDeviceModelSpec(
            id = ID_SUBJECT_SEG,
            name = "MODNet Subject Matting (INT8)",
            fileName = "modnet_subject_q8.onnx",
            expectedBytes = 6_632_188L,
            runtimeBadge = "ONNX · NNAPI",
            description = "Instant foreground subject & sky masking for local Darkroom adjustments.",
            downloadUrl = "https://huggingface.co/Xenova/modnet/resolve/main/onnx/model_quantized.onnx",
            fallbackLabel = "Fast luminance & edge mask active",
        ),
        OnDeviceModelSpec(
            id = ID_DEPTH_BOKEH,
            name = "Depth Anything V2 Small (INT8)",
            fileName = "depth_anything_v2_small_q8.onnx",
            expectedBytes = 27_258_801L,
            runtimeBadge = "ONNX · NNAPI",
            description = "Monocular depth maps for realistic lens bokeh & atmospheric haze.",
            downloadUrl = "https://huggingface.co/onnx-community/depth-anything-v2-small/resolve/main/onnx/model_quantized.onnx",
            fallbackLabel = "Radial depth-of-field active",
        ),
        OnDeviceModelSpec(
            id = ID_NEURAL_DENOISE,
            name = "Swin2SR Neural Restore & Denoise (INT8)",
            fileName = "swin2sr_denoise_q8.onnx",
            expectedBytes = 21_471_413L,
            runtimeBadge = "ONNX · CPU/NNAPI",
            description = "High-ISO luminance/chroma denoising and 2x detail restoration.",
            downloadUrl = "https://huggingface.co/Xenova/swin2SR-classical-sr-x2-64/resolve/main/onnx/model_quantized.onnx",
            fallbackLabel = "Edge-preserving bilateral denoise active",
        ),
    )

    fun isTrustedModelUrl(rawUrl: String): Boolean {
        val parsed = runCatching { URI(rawUrl.trim()) }.getOrNull() ?: return false
        if (!parsed.scheme.equals("https", ignoreCase = true)) return false
        val host = parsed.host?.lowercase()?.trimEnd('.') ?: return false
        return host == "huggingface.co" ||
            host.endsWith(".huggingface.co") ||
            host == "hf.co" ||
            host.endsWith(".hf.co")
    }

    fun formatBytes(bytes: Long): String {
        val safe = bytes.coerceAtLeast(0L)
        return when {
            safe >= 1_000_000_000L -> String.format(java.util.Locale.US, "%.2f GB", safe / 1_000_000_000.0)
            safe >= 1_000_000L -> String.format(java.util.Locale.US, "%.1f MB", safe / 1_000_000.0)
            safe >= 1_000L -> String.format(java.util.Locale.US, "%.0f KB", safe / 1_000.0)
            else -> "$safe B"
        }
    }
}

/**
 * Manages real on-device downloads, local storage, cancellation, deletion, and ONNX Runtime
 * sessions for all 4 small quantized neural models.
 */
class OnDeviceModelManager(context: Context) {
    private val appContext = context.applicationContext
    private val modelsDir = File(appContext.filesDir, "models")
    private val activeCancels = ConcurrentHashMap<String, AtomicBoolean>()
    private val cachedSessions = ConcurrentHashMap<String, OrtSession>()

    private val _models = MutableStateFlow(buildInitialStates())
    val models: StateFlow<List<OnDeviceModelState>> = _models.asStateFlow()

    private fun buildInitialStates(): List<OnDeviceModelState> {
        return ModelCatalogMath.SPECS.map { spec ->
            val file = File(modelsDir, spec.fileName)
            val installed = file.isFile && file.length() >= MIN_VALID_MODEL_BYTES
            OnDeviceModelState(
                spec = spec,
                status = if (installed) OnDeviceModelStatus.INSTALLED else OnDeviceModelStatus.NOT_INSTALLED,
                downloadedBytes = if (installed) file.length() else 0L,
                totalBytes = if (installed) file.length() else spec.expectedBytes,
                progress = if (installed) 100 else 0,
                localPath = if (installed) file.absolutePath else null,
            )
        }
    }

    fun refreshInstalledStatus() {
        _models.update { current ->
            current.map { item ->
                if (item.status == OnDeviceModelStatus.DOWNLOADING) {
                    item
                } else {
                    val file = File(modelsDir, item.spec.fileName)
                    val installed = file.isFile && file.length() >= MIN_VALID_MODEL_BYTES
                    if (installed) {
                        item.copy(
                            status = OnDeviceModelStatus.INSTALLED,
                            downloadedBytes = file.length(),
                            totalBytes = file.length(),
                            progress = 100,
                            localPath = file.absolutePath,
                            errorMessage = null,
                        )
                    } else if (item.status == OnDeviceModelStatus.INSTALLED) {
                        item.copy(
                            status = OnDeviceModelStatus.NOT_INSTALLED,
                            downloadedBytes = 0L,
                            totalBytes = item.spec.expectedBytes,
                            progress = 0,
                            localPath = null,
                        )
                    } else {
                        item
                    }
                }
            }
        }
    }

    suspend fun downloadModel(modelId: String) = withContext(Dispatchers.IO) {
        val spec = ModelCatalogMath.SPECS.firstOrNull { it.id == modelId } ?: return@withContext
        val cancelFlag = AtomicBoolean(false)
        if (activeCancels.putIfAbsent(modelId, cancelFlag) != null) {
            return@withContext // Already downloading
        }

        val targetFile = File(modelsDir, spec.fileName)
        val partFile = File(modelsDir, "${spec.fileName}.part")

        try {
            if (!modelsDir.exists() && !modelsDir.mkdirs()) {
                throw IllegalStateException("Could not create local models directory.")
            }

            // Already valid on disk
            if (targetFile.isFile && targetFile.length() >= MIN_VALID_MODEL_BYTES) {
                updateModel(modelId) {
                    it.copy(
                        status = OnDeviceModelStatus.INSTALLED,
                        downloadedBytes = targetFile.length(),
                        totalBytes = targetFile.length(),
                        progress = 100,
                        localPath = targetFile.absolutePath,
                        errorMessage = null,
                    )
                }
                return@withContext
            }

            updateModel(modelId) {
                it.copy(
                    status = OnDeviceModelStatus.DOWNLOADING,
                    downloadedBytes = 0L,
                    totalBytes = spec.expectedBytes,
                    progress = 0,
                    errorMessage = null,
                )
            }

            val connection = openTrustedHttpsConnection(spec.downloadUrl)
            try {
                val code = connection.responseCode
                if (code !in 200..299) {
                    throw IllegalStateException("Model server returned HTTP $code.")
                }
                val contentType = connection.contentType.orEmpty().lowercase()
                if (contentType.startsWith("text/html")) {
                    throw IllegalStateException("Received an unexpected HTML response instead of ONNX weights.")
                }

                val contentLength = connection.contentLengthLong
                val total = if (contentLength > 0L) contentLength else spec.expectedBytes
                var downloaded = 0L
                var lastEmitTime = 0L

                if (partFile.exists()) partFile.delete()

                connection.inputStream.use { input ->
                    FileOutputStream(partFile).use { output ->
                        val buffer = ByteArray(32 * 1024)
                        while (true) {
                            if (cancelFlag.get() || !currentCoroutineContext().isActive) {
                                throw CancellationException("Download cancelled")
                            }
                            val read = input.read(buffer)
                            if (read <= 0) break
                            output.write(buffer, 0, read)
                            downloaded += read

                            val now = System.currentTimeMillis()
                            if (now - lastEmitTime >= 90L || downloaded >= total) {
                                lastEmitTime = now
                                val pct = if (total > 0L) {
                                    ((downloaded * 100L) / total).toInt().coerceIn(0, 99)
                                } else {
                                    0
                                }
                                updateModel(modelId) {
                                    it.copy(
                                        status = OnDeviceModelStatus.DOWNLOADING,
                                        downloadedBytes = downloaded,
                                        totalBytes = total,
                                        progress = pct,
                                    )
                                }
                            }
                        }
                        output.fd.sync()
                    }
                }

                if (downloaded < MIN_VALID_MODEL_BYTES) {
                    partFile.delete()
                    throw IllegalStateException("Downloaded model file is unexpectedly small ($downloaded bytes).")
                }
                if (contentLength > 0L && downloaded != contentLength) {
                    partFile.delete()
                    throw IllegalStateException("Incomplete download ($downloaded / $contentLength bytes).")
                }

                if (targetFile.exists()) targetFile.delete()
                if (!partFile.renameTo(targetFile)) {
                    partFile.copyTo(targetFile, overwrite = true)
                    partFile.delete()
                }

                updateModel(modelId) {
                    it.copy(
                        status = OnDeviceModelStatus.INSTALLED,
                        downloadedBytes = targetFile.length(),
                        totalBytes = targetFile.length(),
                        progress = 100,
                        localPath = targetFile.absolutePath,
                        errorMessage = null,
                    )
                }
            } finally {
                connection.disconnect()
            }
        } catch (ce: CancellationException) {
            partFile.delete()
            updateModel(modelId) {
                it.copy(
                    status = OnDeviceModelStatus.NOT_INSTALLED,
                    downloadedBytes = 0L,
                    totalBytes = spec.expectedBytes,
                    progress = 0,
                    errorMessage = null,
                )
            }
        } catch (t: Throwable) {
            partFile.delete()
            updateModel(modelId) {
                it.copy(
                    status = OnDeviceModelStatus.ERROR,
                    downloadedBytes = 0L,
                    totalBytes = spec.expectedBytes,
                    progress = 0,
                    errorMessage = t.message?.take(140) ?: "Model download failed. Check your connection.",
                )
            }
        } finally {
            activeCancels.remove(modelId)
        }
    }

    fun cancelDownload(modelId: String) {
        activeCancels[modelId]?.set(true)
    }

    suspend fun deleteModel(modelId: String) = withContext(Dispatchers.IO) {
        cancelDownload(modelId)
        cachedSessions.remove(modelId)?.let { session ->
            runCatching { session.close() }
        }
        val spec = ModelCatalogMath.SPECS.firstOrNull { it.id == modelId } ?: return@withContext
        File(modelsDir, spec.fileName).delete()
        File(modelsDir, "${spec.fileName}.part").delete()
        updateModel(modelId) {
            it.copy(
                status = OnDeviceModelStatus.NOT_INSTALLED,
                downloadedBytes = 0L,
                totalBytes = spec.expectedBytes,
                progress = 0,
                localPath = null,
                errorMessage = null,
            )
        }
    }

    /**
     * Lazily loads an installed ONNX model into an ONNX Runtime session using NNAPI when supported,
     * with automatic CPU fallback so inference never crashes on older chipsets.
     */
    suspend fun getOrCreateSession(modelId: String): OrtSession? = withContext(Dispatchers.IO) {
        cachedSessions[modelId]?.let { return@withContext it }
        val spec = ModelCatalogMath.SPECS.firstOrNull { it.id == modelId } ?: return@withContext null
        val file = File(modelsDir, spec.fileName)
        if (!file.isFile || file.length() < MIN_VALID_MODEL_BYTES) return@withContext null

        val env = OrtEnvironment.getEnvironment()
        val session = runCatching {
            val opts = OrtSession.SessionOptions().apply {
                setIntraOpNumThreads(2)
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
                    runCatching { addNnapi() }
                }
            }
            env.createSession(file.absolutePath, opts)
        }.recoverCatching {
            val cpuOpts = OrtSession.SessionOptions().apply {
                setIntraOpNumThreads(2)
            }
            env.createSession(file.absolutePath, cpuOpts)
        }.getOrNull()

        if (session != null) {
            cachedSessions[modelId] = session
        }
        session
    }

    fun isModelInstalled(modelId: String): Boolean {
        val spec = ModelCatalogMath.SPECS.firstOrNull { it.id == modelId } ?: return false
        val file = File(modelsDir, spec.fileName)
        return file.isFile && file.length() >= MIN_VALID_MODEL_BYTES
    }

    fun releaseSessions() {
        cachedSessions.values.forEach { runCatching { it.close() } }
        cachedSessions.clear()
    }

    private fun openTrustedHttpsConnection(initialUrl: String): HttpURLConnection {
        var currentUrl = initialUrl
        repeat(MAX_REDIRECTS + 1) {
            if (!ModelCatalogMath.isTrustedModelUrl(currentUrl)) {
                throw SecurityException("Blocked untrusted model download URL.")
            }
            val conn = (URL(currentUrl).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = false
                connectTimeout = 20_000
                readTimeout = 30_000
                requestMethod = "GET"
                setRequestProperty("User-Agent", "Galleria-Android-ModelManager")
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
        throw IllegalStateException("Too many redirects while downloading model.")
    }

    private fun updateModel(modelId: String, transform: (OnDeviceModelState) -> OnDeviceModelState) {
        _models.update { list ->
            list.map { if (it.spec.id == modelId) transform(it) else it }
        }
    }

    companion object {
        private const val MIN_VALID_MODEL_BYTES = 100_000L
        private const val MAX_REDIRECTS = 6
    }
}
