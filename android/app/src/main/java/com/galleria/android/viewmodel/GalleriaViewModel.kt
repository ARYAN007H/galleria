package com.galleria.android.viewmodel

import android.app.Application
import android.content.Intent
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.galleria.android.data.db.AlbumEntity
import com.galleria.android.data.db.AlbumPhotoCrossRef
import com.galleria.android.data.db.CustomPresetEntity
import com.galleria.android.data.db.GalleriaDatabase
import com.galleria.android.data.db.PhotoMetaEntity
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.BuiltInRecipes
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.model.ExifInfo
import com.galleria.android.data.model.PhotoFlag
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.data.model.PhotoMeta
import com.galleria.android.data.model.SyncCategory
import com.galleria.android.data.prefs.AppearancePreferences
import com.galleria.android.data.prefs.AppearanceState
import com.galleria.android.data.sync.LanConflictChoice
import com.galleria.android.data.sync.LanDiscoveredPeerDto
import com.galleria.android.data.sync.LanPairingPayload
import com.galleria.android.data.sync.LanSyncAdjustmentsDto
import com.galleria.android.data.sync.LanSyncBundleDto
import com.galleria.android.data.sync.LanSyncClient
import com.galleria.android.data.sync.LanSyncConflict
import com.galleria.android.data.sync.LanSyncMath
import com.galleria.android.data.sync.LanSyncOutcome
import com.galleria.android.data.sync.LanSyncPhotoRecordDto
import com.galleria.android.data.sync.LanSyncRecipeRecordDto
import com.galleria.android.data.update.AppUpdateManager
import com.galleria.android.data.update.AppUpdateUiState
import com.galleria.android.engine.OnDeviceModelManager
import com.galleria.android.engine.OnDeviceModelState
import com.galleria.android.ui.theme.SurfacePalette
import com.galleria.android.ui.theme.ThemeMode
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import java.io.File
import java.util.UUID

enum class TopTab(val label: String) {
    PHOTOS("Photos"),
    FRAME("Frame"),
    BOARDS("Boards"),
    EXHIBIT("Exhibit"),
}

sealed interface LibraryFilter {
    data object All : LibraryFilter
    data object Favorites : LibraryFilter
    data object Edited : LibraryFilter
    data class Bucket(val name: String) : LibraryFilter
    data class CustomAlbum(val albumId: Long, val name: String) : LibraryFilter
    data class SmartCluster(val id: String, val name: String, val uris: Set<String>) : LibraryFilter
}

data class StatusBanner(
    val message: String,
    val isError: Boolean = false,
)

data class SmartClusterItem(
    val id: String,
    val title: String,
    val subtitle: String,
    val uris: Set<String>,
)

data class StorageUsageSummary(
    val cacheBytes: Long = 0L,
    val modelsBytes: Long = 0L,
    val updatesBytes: Long = 0L,
) {
    val totalBytes: Long get() = cacheBytes + modelsBytes + updatesBytes
}

data class LanSyncUiState(
    val pairedPeer: LanPairingPayload? = null,
    val pairedHost: String? = null,
    val discoveredCandidate: LanDiscoveredPeerDto? = null,
    val isSyncing: Boolean = false,
    val isUploadingPhotos: Boolean = false,
    val lastSummary: String? = null,
    val errorMessage: String? = null,
    val pendingConflicts: List<LanSyncConflict> = emptyList(),
)

class GalleriaViewModel(application: Application) : AndroidViewModel(application) {
    val mediaRepo = MediaStoreRepository(application)
    val db = GalleriaDatabase.getInstance(application)
    val prefs = AppearancePreferences(application)
    val modelManager = OnDeviceModelManager(application)
    val updateManager = AppUpdateManager(application, prefs)

    val onDeviceModels: StateFlow<List<OnDeviceModelState>> = modelManager.models
    val appUpdateState: StateFlow<AppUpdateUiState> = updateManager.state

    private val _lanSyncState = MutableStateFlow(LanSyncUiState())
    val lanSyncState: StateFlow<LanSyncUiState> = _lanSyncState.asStateFlow()

    private val _storageUsage = MutableStateFlow(StorageUsageSummary())
    val storageUsage: StateFlow<StorageUsageSummary> = _storageUsage.asStateFlow()

    init {
        viewModelScope.launch {
            // Restore last opened folder/collection and last paired LAN peer
            runCatching {
                val saved = prefs.state.first()
                _filter.value = when (saved.lastFilterKind) {
                    "favorites" -> LibraryFilter.Favorites
                    "edited" -> LibraryFilter.Edited
                    "bucket" -> if (saved.lastFilterValue.isNotBlank()) LibraryFilter.Bucket(saved.lastFilterValue) else LibraryFilter.All
                    "album" -> if (saved.lastFilterAlbumId > 0L && saved.lastFilterValue.isNotBlank()) {
                        LibraryFilter.CustomAlbum(saved.lastFilterAlbumId, saved.lastFilterValue)
                    } else LibraryFilter.All
                    else -> LibraryFilter.All
                }
                if (saved.lastPairedLanUri.isNotBlank()) {
                    LanSyncMath.parseLanPairingUri(saved.lastPairedLanUri)?.let { paired ->
                        _lanSyncState.update {
                            it.copy(
                                pairedPeer = paired,
                                pairedHost = saved.lastPairedLanHost.takeIf { h -> h.isNotBlank() } ?: paired.host,
                            )
                        }
                    }
                }
            }
            refreshStorageUsage()
            updateManager.initFromPreferencesAndMaybeAutoCheck()
        }
    }

    private val _hasPermission = MutableStateFlow(false)
    val hasPermission: StateFlow<Boolean> = _hasPermission.asStateFlow()

    private val _activeTab = MutableStateFlow(TopTab.PHOTOS)
    val activeTab: StateFlow<TopTab> = _activeTab.asStateFlow()

    private val _filter = MutableStateFlow<LibraryFilter>(LibraryFilter.All)
    val filter: StateFlow<LibraryFilter> = _filter.asStateFlow()

    private val _searchQuery = MutableStateFlow("")
    val searchQuery: StateFlow<String> = _searchQuery.asStateFlow()

    private val _selectedUris = MutableStateFlow<Set<String>>(emptySet())
    val selectedUris: StateFlow<Set<String>> = _selectedUris.asStateFlow()

    private val _detailPhotoUri = MutableStateFlow<String?>(null)
    val detailPhotoUri: StateFlow<String?> = _detailPhotoUri.asStateFlow()

    private val _darkroomPhotoUri = MutableStateFlow<String?>(null)
    val darkroomPhotoUri: StateFlow<String?> = _darkroomPhotoUri.asStateFlow()

    private val _atelierPhotoUri = MutableStateFlow<String?>(null)
    val atelierPhotoUri: StateFlow<String?> = _atelierPhotoUri.asStateFlow()

    private val _copiedSettings = MutableStateFlow<DevelopSettings?>(null)
    val copiedSettings: StateFlow<DevelopSettings?> = _copiedSettings.asStateFlow()

    private val _statusBanner = MutableStateFlow<StatusBanner?>(null)
    val statusBanner: StateFlow<StatusBanner?> = _statusBanner.asStateFlow()

    private val _exifCache = MutableStateFlow<Map<String, ExifInfo>>(emptyMap())
    val exifCache: StateFlow<Map<String, ExifInfo>> = _exifCache.asStateFlow()

    private val _libraryLoaded = MutableStateFlow(false)
    val libraryLoaded: StateFlow<Boolean> = _libraryLoaded.asStateFlow()

    val appearance: StateFlow<AppearanceState> = prefs.state.stateIn(
        viewModelScope,
        SharingStarted.WhileSubscribed(5_000),
        AppearanceState(),
    )

    @OptIn(ExperimentalCoroutinesApi::class)
    val allPhotos: StateFlow<List<PhotoItem>> = _hasPermission.flatMapLatest { granted ->
        if (granted) {
            mediaRepo.observeDevicePhotos().map { list ->
                _libraryLoaded.value = true
                list
            }
        } else {
            _libraryLoaded.value = false
            flowOf(emptyList())
        }
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val photoMetaMap: StateFlow<Map<String, PhotoMeta>> = db.photoMetaDao().observeAll()
        .map { list ->
            list.associate { entity ->
                entity.uri to PhotoMeta(
                    uri = entity.uri,
                    rating = entity.rating,
                    flag = PhotoFlag.fromRaw(entity.flag),
                    isFavorite = entity.isFavorite,
                    developSettingsJson = entity.developSettingsJson,
                    updatedAt = entity.updatedAt,
                )
            }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyMap())

    val albums: StateFlow<List<AlbumEntity>> = db.albumDao().observeAlbums()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val albumLinks: StateFlow<Map<Long, Set<String>>> = db.albumDao().observeAllLinks()
        .map { links -> links.groupBy({ it.albumId }, { it.photoUri }).mapValues { it.value.toSet() } }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyMap())

    val customPresets: StateFlow<List<CustomPresetEntity>> = db.customPresetDao().observeAll()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val deviceBuckets: StateFlow<List<Pair<String, Int>>> = allPhotos
        .map { photos ->
            photos.groupingBy { it.bucketName }
                .eachCount()
                .entries
                .sortedByDescending { it.value }
                .map { it.key to it.value }
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val smartClusters: StateFlow<List<SmartClusterItem>> = allPhotos
        .map { photos ->
            if (photos.isEmpty()) return@map emptyList()
            val out = mutableListOf<SmartClusterItem>()
            val rules = listOf(
                Triple("people", "People & Portraits", setOf("portrait", "selfie", "people", "family", "face", "wedding", "friend", "portraits", "selfies")),
                Triple("pets", "Pets & Wildlife", setOf("cat", "cats", "dog", "dogs", "pet", "pets", "puppy", "kitten", "bird", "birds", "fox", "deer", "wildlife")),
                Triple("landscapes", "Landscapes & Travel", setOf("coast", "beach", "mountain", "mountains", "sunset", "sunrise", "forest", "nature", "trip", "vacation", "panorama", "pano")),
                Triple("night", "Night & Astro", setOf("night", "astro", "moon", "star", "stars", "milky", "neon", "lantern", "dusk")),
            )
            val tokenRegex = Regex("[^a-z0-9]+")
            for ((id, title, keys) in rules) {
                val matched = photos.filter { p ->
                    val tokens = "${p.displayName} ${p.bucketName}".lowercase().split(tokenRegex)
                    tokens.any { tok -> tok in keys }
                }
                if (matched.size >= 2) {
                    out += SmartClusterItem(
                        id = "subject_$id",
                        title = title,
                        subtitle = "On-device scene grouping",
                        uris = matched.map { it.uriString }.toSet(),
                    )
                }
            }
            // Group temporal trips (months with >= 4 shots)
            val byMonth = photos.groupBy { it.monthYearLabel }.entries
                .filter { it.key.isNotBlank() && it.value.size >= 4 }
                .take(4)
            for ((month, items) in byMonth) {
                out += SmartClusterItem(
                    id = "trip_${month.lowercase().replace(' ', '_')}",
                    title = "Moments · $month",
                    subtitle = "${items.size} photographs",
                    uris = items.map { it.uriString }.toSet(),
                )
            }
            out
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    val filteredPhotos: StateFlow<List<PhotoItem>> = combine(
        allPhotos,
        photoMetaMap,
        albumLinks,
        _filter,
        _searchQuery,
    ) { photos, metaMap, links, activeFilter, query ->
        val byFilter = when (activeFilter) {
            LibraryFilter.All -> photos
            LibraryFilter.Favorites -> photos.filter { metaMap[it.uriString]?.isFavorite == true }
            LibraryFilter.Edited -> photos.filter { metaMap[it.uriString]?.hasEdits == true }
            is LibraryFilter.Bucket -> photos.filter { it.bucketName == activeFilter.name }
            is LibraryFilter.CustomAlbum -> {
                val uris = links[activeFilter.albumId].orEmpty()
                photos.filter { it.uriString in uris }
            }
            is LibraryFilter.SmartCluster -> photos.filter { it.uriString in activeFilter.uris }
        }
        val trimmed = query.trim()
        if (trimmed.isEmpty()) {
            byFilter
        } else {
            byFilter.filter {
                it.displayName.contains(trimmed, ignoreCase = true) ||
                    it.bucketName.contains(trimmed, ignoreCase = true) ||
                    it.monthYearLabel.contains(trimmed, ignoreCase = true)
            }
        }
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    fun setPermissionGranted(granted: Boolean) {
        _hasPermission.value = granted
    }

    fun selectTab(tab: TopTab) {
        _activeTab.value = tab
    }

    fun setFilter(filter: LibraryFilter) {
        _filter.value = filter
        viewModelScope.launch {
            when (filter) {
                LibraryFilter.All -> prefs.setLastFilter("all")
                LibraryFilter.Favorites -> prefs.setLastFilter("favorites")
                LibraryFilter.Edited -> prefs.setLastFilter("edited")
                is LibraryFilter.Bucket -> prefs.setLastFilter("bucket", filter.name)
                is LibraryFilter.CustomAlbum -> prefs.setLastFilter("album", filter.name, filter.albumId)
                is LibraryFilter.SmartCluster -> Unit
            }
        }
    }

    fun setSearchQuery(query: String) {
        _searchQuery.value = query
    }

    fun openDetail(uriString: String) {
        _detailPhotoUri.value = uriString
        loadExifIfNeeded(uriString)
    }

    fun closeDetail() {
        _detailPhotoUri.value = null
    }

    fun openDarkroom(uriString: String) {
        _darkroomPhotoUri.value = uriString
        loadExifIfNeeded(uriString)
    }

    fun closeDarkroom() {
        _darkroomPhotoUri.value = null
    }

    fun openInFrameAtelier(uriString: String) {
        _atelierPhotoUri.value = uriString
        _detailPhotoUri.value = null
        _activeTab.value = TopTab.FRAME
        loadExifIfNeeded(uriString)
    }

    fun toggleSelectPhoto(uriString: String) {
        _selectedUris.update { set ->
            if (uriString in set) set - uriString else set + uriString
        }
    }

    fun clearSelection() {
        _selectedUris.value = emptySet()
    }

    fun selectAllFiltered() {
        _selectedUris.value = filteredPhotos.value.map { it.uriString }.toSet()
    }

    fun loadExifIfNeeded(uriString: String) {
        if (_exifCache.value.containsKey(uriString)) return
        viewModelScope.launch(Dispatchers.IO) {
            val info = mediaRepo.readExif(uriString)
            _exifCache.update { it + (uriString to info) }
        }
    }

    fun toggleFavorite(uriString: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val current = db.photoMetaDao().getByUri(uriString) ?: PhotoMetaEntity(uri = uriString)
            db.photoMetaDao().upsert(
                current.copy(isFavorite = !current.isFavorite, updatedAt = System.currentTimeMillis()),
            )
        }
    }

    fun setFavoriteBatch(uris: Set<String>, favorite: Boolean) {
        viewModelScope.launch(Dispatchers.IO) {
            val now = System.currentTimeMillis()
            val updated = uris.map { uri ->
                val cur = db.photoMetaDao().getByUri(uri) ?: PhotoMetaEntity(uri = uri)
                cur.copy(isFavorite = favorite, updatedAt = now)
            }
            db.photoMetaDao().upsertAll(updated)
            showBanner(if (favorite) "Added ${uris.size} to Favorites" else "Removed from Favorites")
        }
    }

    fun setRating(uriString: String, rating: Int) {
        viewModelScope.launch(Dispatchers.IO) {
            val current = db.photoMetaDao().getByUri(uriString) ?: PhotoMetaEntity(uri = uriString)
            db.photoMetaDao().upsert(
                current.copy(rating = rating.coerceIn(0, 5), updatedAt = System.currentTimeMillis()),
            )
        }
    }

    fun setFlag(uriString: String, flag: PhotoFlag) {
        viewModelScope.launch(Dispatchers.IO) {
            val current = db.photoMetaDao().getByUri(uriString) ?: PhotoMetaEntity(uri = uriString)
            db.photoMetaDao().upsert(
                current.copy(flag = flag.raw, updatedAt = System.currentTimeMillis()),
            )
        }
    }

    fun saveDevelopSettings(uriString: String, settings: DevelopSettings) {
        viewModelScope.launch(Dispatchers.IO) {
            val current = db.photoMetaDao().getByUri(uriString) ?: PhotoMetaEntity(uri = uriString)
            val json = if (settings.isModified) settings.sanitized().toJson() else null
            db.photoMetaDao().upsert(
                current.copy(developSettingsJson = json, updatedAt = System.currentTimeMillis()),
            )
        }
    }

    fun getDevelopSettingsFor(uriString: String): DevelopSettings {
        val raw = photoMetaMap.value[uriString]?.developSettingsJson
        return if (!raw.isNullOrBlank()) DevelopSettings.fromJson(raw) ?: DevelopSettings.DEFAULT
        else DevelopSettings.DEFAULT
    }

    fun copySettings(settings: DevelopSettings) {
        _copiedSettings.value = settings.sanitized()
        showBanner("Develop recipe copied")
    }

    fun pasteSettingsToSelection(categories: Set<SyncCategory> = SyncCategory.entries.toSet()) {
        val src = _copiedSettings.value ?: return
        val targets = _selectedUris.value
        if (targets.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            val now = System.currentTimeMillis()
            val entities = targets.map { uri ->
                val cur = db.photoMetaDao().getByUri(uri) ?: PhotoMetaEntity(uri = uri)
                val existing = cur.developSettingsJson?.let { DevelopSettings.fromJson(it) } ?: DevelopSettings.DEFAULT
                val merged = BuiltInRecipes.mergeCategories(existing, src, categories)
                cur.copy(developSettingsJson = merged.toJson(), updatedAt = now)
            }
            db.photoMetaDao().upsertAll(entities)
            showBanner("Synced recipe to ${targets.size} photos")
        }
    }

    fun createAlbum(name: String, initialUris: Set<String> = emptySet()) {
        val trimmed = com.galleria.android.security.SecuritySanitizer.sanitizeDisplayLabel(name, 60, "")
        if (trimmed.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            val albumId = db.albumDao().insertAlbum(
                AlbumEntity(name = trimmed, coverUri = initialUris.firstOrNull()),
            )
            if (initialUris.isNotEmpty()) {
                db.albumDao().addPhotosToAlbum(
                    initialUris.map { AlbumPhotoCrossRef(albumId = albumId, photoUri = it) },
                )
            }
            showBanner("Created album \"$trimmed\"")
        }
    }

    fun addPhotosToAlbum(albumId: Long, uris: Set<String>) {
        if (uris.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            db.albumDao().addPhotosToAlbum(
                uris.map { AlbumPhotoCrossRef(albumId = albumId, photoUri = it) },
            )
            showBanner("Added ${uris.size} photo(s) to album")
        }
    }

    fun deleteAlbum(albumId: Long) {
        viewModelScope.launch(Dispatchers.IO) {
            db.albumDao().clearAlbumLinks(albumId)
            db.albumDao().deleteAlbum(albumId)
            if ((_filter.value as? LibraryFilter.CustomAlbum)?.albumId == albumId) {
                _filter.value = LibraryFilter.All
            }
        }
    }

    fun saveCustomPreset(name: String, settings: DevelopSettings) {
        val trimmed = com.galleria.android.security.SecuritySanitizer.sanitizeDisplayLabel(name, 48, "")
        if (trimmed.isEmpty()) return
        viewModelScope.launch(Dispatchers.IO) {
            db.customPresetDao().upsert(
                CustomPresetEntity(
                    id = "custom_${UUID.randomUUID()}",
                    name = trimmed,
                    settingsJson = settings.sanitized().toJson(),
                ),
            )
            showBanner("Saved recipe \"$trimmed\"")
        }
    }

    fun deleteCustomPreset(id: String) {
        viewModelScope.launch(Dispatchers.IO) {
            db.customPresetDao().delete(id)
        }
    }

    fun setThemeMode(mode: ThemeMode) = viewModelScope.launch { prefs.setThemeMode(mode) }
    fun setPalette(palette: SurfacePalette) = viewModelScope.launch { prefs.setPalette(palette) }
    fun setDynamicMonet(enabled: Boolean) = viewModelScope.launch { prefs.setUseDynamicMonet(enabled) }
    fun setDynamicPhotoAccent(enabled: Boolean) = viewModelScope.launch { prefs.setDynamicPhotoAccent(enabled) }
    fun setGridColumns(cols: Int) = viewModelScope.launch { prefs.setGridColumns(cols) }
    fun setShowHistogram(show: Boolean) = viewModelScope.launch { prefs.setShowHistogram(show) }
    fun setDialHapticsEnabled(enabled: Boolean) = viewModelScope.launch { prefs.setDialHapticsEnabled(enabled) }
    fun setDialSoundEnabled(enabled: Boolean) = viewModelScope.launch { prefs.setDialSoundEnabled(enabled) }

    fun sharePhotoUri(uriString: String, onIntentReady: (Intent) -> Unit) {
        val uri = runCatching { android.net.Uri.parse(uriString) }.getOrNull()
        if (!com.galleria.android.security.SecuritySanitizer.isAllowedMediaUri(uri)) return
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "image/*"
            putExtra(Intent.EXTRA_STREAM, uri)
            clipData = android.content.ClipData.newRawUri("photograph", uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        onIntentReady(Intent.createChooser(intent, "Share photograph"))
    }

    fun showBanner(message: String, isError: Boolean = false) {
        _statusBanner.value = StatusBanner(message = message, isError = isError)
    }

    fun showErrorBanner(action: String, reason: String?) {
        val clean = reason?.trim()?.take(120).orEmpty()
        val msg = if (clean.isNotEmpty()) "$action failed: $clean" else "$action failed"
        _statusBanner.value = StatusBanner(message = msg, isError = true)
    }

    fun clearBanner() {
        _statusBanner.value = null
    }

    fun saveDarkroomDraft(photoUri: String, settings: DevelopSettings) {
        viewModelScope.launch {
            runCatching {
                prefs.saveDarkroomDraft(photoUri, settings.sanitized().toJson())
            }
        }
    }

    fun clearDarkroomDraft() {
        viewModelScope.launch {
            runCatching { prefs.clearDarkroomDraft() }
        }
    }

    // ── Storage & Cache Quota Manager ──
    fun refreshStorageUsage() {
        viewModelScope.launch(Dispatchers.IO) {
            val app = getApplication<Application>()
            val updatesDir = File(app.cacheDir, "updates")
            val modelsDir = File(app.filesDir, "onnx_models")
            val updatesBytes = dirSizeBytes(updatesDir)
            val totalCache = dirSizeBytes(app.cacheDir)
            val cacheBytes = (totalCache - updatesBytes).coerceAtLeast(0L)
            val modelsBytes = dirSizeBytes(modelsDir)
            _storageUsage.value = StorageUsageSummary(
                cacheBytes = cacheBytes,
                modelsBytes = modelsBytes,
                updatesBytes = updatesBytes,
            )
        }
    }

    fun clearAppCaches() {
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                val app = getApplication<Application>()
                var freed = 0L
                app.cacheDir.listFiles()?.forEach { child ->
                    freed += dirSizeBytes(child)
                    child.deleteRecursively()
                }
                refreshStorageUsage()
                val mb = "%.1f MB".format(freed / (1024.0 * 1024.0))
                showBanner("Cleared $mb of temporary caches")
            }.onFailure { err ->
                showErrorBanner("Clear cache", err.message)
            }
        }
    }

    private fun dirSizeBytes(file: File): Long {
        if (!file.exists()) return 0L
        if (file.isFile) return file.length()
        return file.listFiles()?.sumOf { dirSizeBytes(it) } ?: 0L
    }

    // ── On-Device ONNX Models (4 Quantized Packs) ──
    fun downloadOnDeviceModel(modelId: String) {
        viewModelScope.launch {
            modelManager.downloadModel(modelId)
            refreshStorageUsage()
            val st = modelManager.models.value.firstOrNull { it.spec.id == modelId }
            if (st?.status == com.galleria.android.engine.OnDeviceModelStatus.ERROR) {
                showErrorBanner("Model download", st.errorMessage)
            }
        }
    }

    fun cancelOnDeviceModelDownload(modelId: String) {
        modelManager.cancelDownload(modelId)
    }

    fun deleteOnDeviceModel(modelId: String) {
        viewModelScope.launch {
            modelManager.deleteModel(modelId)
            refreshStorageUsage()
            showBanner("Removed on-device model")
        }
    }

    // ── GitHub Releases Auto-Updater ──
    fun checkForAppUpdates(force: Boolean = true) {
        viewModelScope.launch {
            updateManager.checkForUpdates(force = force)
        }
    }

    fun downloadAppUpdate(onDownloadReady: () -> Unit = {}) {
        viewModelScope.launch {
            val ready = updateManager.downloadUpdate()
            if (ready) {
                onDownloadReady()
            }
        }
    }

    fun cancelAppUpdateDownload() {
        updateManager.cancelDownload()
    }

    fun dismissUpdateBanner() {
        viewModelScope.launch {
            updateManager.dismissBanner()
        }
    }

    fun refreshUpdateInstallPermission(): Boolean = updateManager.refreshInstallPermission()

    fun createInstallApkIntent(): Intent? = updateManager.createInstallApkIntent()

    fun createUnknownSourcesSettingsIntent(): Intent = updateManager.createUnknownSourcesSettingsIntent()

    // ── Zero-Cloud Wi-Fi LAN Sync (Desktop <-> Android) ──
    suspend fun connectAndSyncLanPeer(
        pairing: LanPairingPayload,
        hostOverride: String? = null,
    ): Result<LanSyncOutcome> = withContext(Dispatchers.IO) {
        val effectiveHost = hostOverride?.trim()?.takeIf { it.isNotEmpty() } ?: pairing.host
        _lanSyncState.update {
            it.copy(
                isSyncing = true,
                errorMessage = null,
            )
        }

        val photos = allPhotos.value
        val metaMap = photoMetaMap.value
        val photoByRelKey = photos.associateBy { LanSyncMath.buildPhotoSyncKey(it.displayName, it.bucketName) }
        val filenameCounts = photos.groupingBy { it.displayName }.eachCount()
        val uniquePhotoByFilename = photos
            .filter { filenameCounts[it.displayName] == 1 }
            .associateBy { it.displayName }

        val outgoingRecords = mutableMapOf<String, LanSyncPhotoRecordDto>()
        for (photo in photos) {
            val meta = metaMap[photo.uriString] ?: continue
            // Emit record for active metadata OR tracked tombstones (rating=0, flag=none with updatedAt > 0)
            if (meta.rating > 0 || meta.flag != PhotoFlag.NONE || meta.isFavorite || meta.hasEdits || meta.updatedAt > 0L) {
                val adj = meta.developSettingsJson?.let { DevelopSettings.fromJson(it) }
                    ?.let { LanSyncAdjustmentsDto.fromDevelopSettings(it) }
                val syncKey = LanSyncMath.buildPhotoSyncKey(photo.displayName, photo.bucketName)
                outgoingRecords[syncKey] = LanSyncPhotoRecordDto(
                    filename = photo.displayName,
                    rating = meta.rating,
                    flag = if (meta.flag != PhotoFlag.NONE) meta.flag.raw else if (meta.isFavorite) "pick" else "none",
                    updatedAt = meta.updatedAt.takeIf { it > 0L } ?: 1L,
                    adjustments = adj,
                    relativeKey = syncKey,
                )
            }
        }

        val outgoingRecipes = customPresets.value.mapNotNull { entity ->
            DevelopSettings.fromJson(entity.settingsJson)?.let { settings ->
                LanSyncRecipeRecordDto(
                    name = entity.name,
                    updatedAt = entity.createdAt,
                    adjustments = LanSyncAdjustmentsDto.fromDevelopSettings(settings),
                )
            }
        }

        val deviceLabel = "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}".trim()
            .ifBlank { "Galleria Android" }
            .take(36)

        val outgoingBundle = LanSyncBundleDto(
            schema = "galleria-lan-sync-v1",
            peerId = "android-${android.os.Build.MODEL.hashCode().toUInt().toString(16)}",
            deviceName = deviceLabel,
            exportedAt = System.currentTimeMillis(),
            records = outgoingRecords,
            customRecipes = outgoingRecipes,
        )

        val exchangeResult = LanSyncClient.exchangeBundle(
            pairing = pairing,
            outgoing = outgoingBundle,
            hostOverride = effectiveHost,
        )

        exchangeResult.fold(
            onSuccess = { incoming ->
                var updatedPhotos = 0
                val updatesToPersist = mutableListOf<PhotoMetaEntity>()
                val conflicts = LanSyncMath.detectConflicts(outgoingRecords, incoming.records)
                val conflictKeys = conflicts.map { it.filename }.toSet()

                for ((key, remoteRec) in incoming.records) {
                    val lookupKey = remoteRec.relativeKey ?: key
                    if (lookupKey in conflictKeys || key in conflictKeys) continue
                    val localPhoto = photoByRelKey[lookupKey]
                        ?: photoByRelKey[key]
                        ?: uniquePhotoByFilename[remoteRec.filename]
                        ?: continue
                    val existing = db.photoMetaDao().getByUri(localPhoto.uriString)
                        ?: PhotoMetaEntity(uri = localPhoto.uriString)
                    if (remoteRec.updatedAt > existing.updatedAt || existing.updatedAt == 0L) {
                        val mergedRating = remoteRec.rating.coerceIn(0, 5)
                        val mergedFlag = PhotoFlag.fromRaw(remoteRec.flag)
                        val mergedFav = when (mergedFlag) {
                            PhotoFlag.PICK -> true
                            PhotoFlag.REJECT -> false
                            PhotoFlag.NONE -> if (mergedRating == 0) false else existing.isFavorite
                        }
                        val mergedDevJson = remoteRec.adjustments?.toDevelopSettings()?.toJson()
                            ?: existing.developSettingsJson
                        updatesToPersist += existing.copy(
                            rating = mergedRating,
                            flag = mergedFlag.raw,
                            isFavorite = mergedFav,
                            developSettingsJson = mergedDevJson,
                            updatedAt = remoteRec.updatedAt.coerceAtLeast(1L),
                        )
                        updatedPhotos++
                    }
                }
                if (updatesToPersist.isNotEmpty()) {
                    db.photoMetaDao().upsertAll(updatesToPersist)
                }

                val existingRecipeNames = customPresets.value.map { it.name.lowercase() }.toMutableSet()
                var importedRecipes = 0
                for (recipe in incoming.customRecipes) {
                    val cleanName = com.galleria.android.security.SecuritySanitizer.sanitizeDisplayLabel(recipe.name, 48, "")
                    if (cleanName.isBlank() || !existingRecipeNames.add(cleanName.lowercase())) continue
                    db.customPresetDao().upsert(
                        CustomPresetEntity(
                            id = "custom_${UUID.randomUUID()}",
                            name = cleanName,
                            settingsJson = recipe.adjustments.toDevelopSettings().toJson(),
                        ),
                    )
                    importedRecipes++
                }

                val resolvedHost = effectiveHost ?: pairing.host.orEmpty()
                prefs.setLastPairedLan(pairing.rawUri, resolvedHost)

                val outcome = LanSyncOutcome(
                    peerName = incoming.deviceName.ifBlank { pairing.deviceName },
                    host = resolvedHost,
                    port = pairing.port,
                    updatedPhotos = updatedPhotos,
                    importedRecipes = importedRecipes,
                    pushedPhotos = outgoingRecords.size,
                    pushedRecipes = outgoingRecipes.size,
                    pendingConflicts = conflicts,
                )

                val conflictNote = if (conflicts.isNotEmpty()) " · ${conflicts.size} conflict(s) need review" else ""
                val summary = "Synced with ${outcome.peerName} (+${outcome.updatedPhotos} photos, +${outcome.importedRecipes} recipes)$conflictNote"
                _lanSyncState.value = LanSyncUiState(
                    pairedPeer = pairing,
                    pairedHost = resolvedHost,
                    isSyncing = false,
                    lastSummary = summary,
                    errorMessage = null,
                    pendingConflicts = conflicts,
                )
                showBanner(summary)
                Result.success(outcome)
            },
            onFailure = { err ->
                val msg = err.message ?: "Could not connect to Desktop over local Wi-Fi."
                _lanSyncState.update {
                    it.copy(
                        isSyncing = false,
                        errorMessage = msg,
                    )
                }
                showErrorBanner("LAN Sync", msg)
                Result.failure(err)
            },
        )
    }

    fun resolveLanConflict(filename: String, choice: LanConflictChoice) {
        val conflict = _lanSyncState.value.pendingConflicts.firstOrNull { it.filename == filename } ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                if (choice == LanConflictChoice.KEEP_DESKTOP) {
                    val r = conflict.remoteRecord
                    val targetRelKey = r.relativeKey ?: filename
                    val photosSnapshot = allPhotos.value
                    val fnCounts = photosSnapshot.groupingBy { it.displayName }.eachCount()
                    val photo = photosSnapshot.firstOrNull {
                        LanSyncMath.buildPhotoSyncKey(it.displayName, it.bucketName) == targetRelKey
                    } ?: photosSnapshot.firstOrNull {
                        fnCounts[it.displayName] == 1 && (it.displayName == r.filename || it.displayName == filename)
                    }
                    if (photo != null) {
                        val existing = db.photoMetaDao().getByUri(photo.uriString)
                            ?: PhotoMetaEntity(uri = photo.uriString)
                        val mergedFlag = PhotoFlag.fromRaw(r.flag)
                        db.photoMetaDao().upsert(
                            existing.copy(
                                rating = r.rating.coerceIn(0, 5),
                                flag = mergedFlag.raw,
                                isFavorite = when (mergedFlag) {
                                    PhotoFlag.PICK -> true
                                    PhotoFlag.REJECT -> false
                                    PhotoFlag.NONE -> if (r.rating == 0) false else existing.isFavorite
                                },
                                developSettingsJson = r.adjustments?.toDevelopSettings()?.toJson() ?: existing.developSettingsJson,
                                updatedAt = System.currentTimeMillis(),
                            ),
                        )
                    }
                }
                _lanSyncState.update { st ->
                    st.copy(pendingConflicts = st.pendingConflicts.filterNot { it.filename == filename })
                }
                showBanner(
                    if (choice == LanConflictChoice.KEEP_DESKTOP) "Applied Desktop edits for ${conflict.remoteRecord.filename}"
                    else "Kept Phone edits for ${conflict.localRecord.filename}",
                )
            }.onFailure { err ->
                showErrorBanner("Resolve conflict", err.message)
            }
        }
    }

    fun rediscoverPairedPeer() {
        val state = _lanSyncState.value
        val peer = state.pairedPeer ?: return
        if (state.isSyncing) return
        viewModelScope.launch {
            _lanSyncState.update { it.copy(isSyncing = true, errorMessage = null, discoveredCandidate = null) }
            val discovered = LanSyncClient.discoverDesktopPeer(expectedPeerId = peer.peerId)
            if (discovered != null) {
                // Never automatically send credentials or photos to an unauthenticated UDP reply IP;
                // surface the discovered host for explicit user confirmation first.
                _lanSyncState.update {
                    it.copy(
                        isSyncing = false,
                        discoveredCandidate = discovered,
                        lastSummary = "Found ${discovered.deviceName} at ${discovered.host}:${discovered.port} — confirm to connect",
                    )
                }
                showBanner("Found Desktop at ${discovered.host} — tap Connect to confirm")
            } else {
                _lanSyncState.update {
                    it.copy(
                        isSyncing = false,
                        discoveredCandidate = null,
                        errorMessage = "Desktop not found on Wi-Fi (UDP 47832). Make sure LAN Sync is active on Desktop.",
                    )
                }
                showErrorBanner("Auto-discover Desktop", "No Galleria Desktop responded on local Wi-Fi")
            }
        }
    }

    fun confirmDiscoveredLanPeer() {
        val state = _lanSyncState.value
        val peer = state.pairedPeer ?: return
        val candidate = state.discoveredCandidate ?: return
        if (state.isSyncing) return
        viewModelScope.launch {
            val updatedPeer = peer.copy(host = candidate.host, port = candidate.port)
            prefs.setLastPairedLan(updatedPeer.rawUri, candidate.host)
            _lanSyncState.update {
                it.copy(
                    pairedPeer = updatedPeer,
                    pairedHost = candidate.host,
                    discoveredCandidate = null,
                )
            }
            connectAndSyncLanPeer(updatedPeer, candidate.host)
        }
    }

    fun dismissDiscoveredLanPeer() {
        _lanSyncState.update { it.copy(discoveredCandidate = null) }
    }

    fun uploadRecentPhotosOverLan(maxCount: Int = 10) {
        val state = _lanSyncState.value
        val peer = state.pairedPeer ?: return
        if (state.isUploadingPhotos) return
        val targets = filteredPhotos.value.take(maxCount)
        if (targets.isEmpty()) {
            showBanner("No photos in the current folder to send")
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            _lanSyncState.update { it.copy(isUploadingPhotos = true, errorMessage = null) }
            val resolver = getApplication<Application>().contentResolver
            var sent = 0
            var lastErr: String? = null
            for (photo in targets) {
                val res = LanSyncClient.uploadPhotoToDesktop(
                    pairing = peer,
                    filename = photo.displayName,
                    openStream = { resolver.openInputStream(android.net.Uri.parse(photo.uriString)) },
                    hostOverride = state.pairedHost,
                )
                res.onSuccess { sent++ }.onFailure { err -> lastErr = err.message }
            }
            _lanSyncState.update {
                it.copy(
                    isUploadingPhotos = false,
                    lastSummary = if (sent > 0) "Sent $sent/${targets.size} original photo(s) to Desktop" else it.lastSummary,
                    errorMessage = if (sent == 0) lastErr else null,
                )
            }
            if (sent > 0) {
                showBanner("Transferred $sent photo(s) to Desktop over Wi-Fi")
            } else {
                showErrorBanner("Wi-Fi photo transfer", lastErr ?: "Could not upload to Desktop")
            }
        }
    }

    fun syncWithPairedPeer() {
        val state = _lanSyncState.value
        val peer = state.pairedPeer ?: return
        if (state.isSyncing) return
        viewModelScope.launch {
            val res = connectAndSyncLanPeer(peer, state.pairedHost)
            if (res.isFailure) {
                _lanSyncState.update {
                    it.copy(
                        errorMessage = (it.errorMessage ?: "Could not reach paired Desktop.") +
                            " If your PC's Wi-Fi IP changed, tap Find PC or re-scan the QR code.",
                    )
                }
            }
        }
    }

    fun disconnectLanPeer() {
        _lanSyncState.value = LanSyncUiState()
        viewModelScope.launch { prefs.setLastPairedLan("", "") }
        showBanner("Disconnected LAN sync peer")
    }

    override fun onCleared() {
        super.onCleared()
        modelManager.releaseSessions()
    }
}
