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
import com.galleria.android.data.sync.LanPairingPayload
import com.galleria.android.data.sync.LanSyncAdjustmentsDto
import com.galleria.android.data.sync.LanSyncBundleDto
import com.galleria.android.data.sync.LanSyncClient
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
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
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
}

data class LanSyncUiState(
    val pairedPeer: LanPairingPayload? = null,
    val pairedHost: String? = null,
    val isSyncing: Boolean = false,
    val lastSummary: String? = null,
    val errorMessage: String? = null,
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

    init {
        viewModelScope.launch {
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

    private val _statusBanner = MutableStateFlow<String?>(null)
    val statusBanner: StateFlow<String?> = _statusBanner.asStateFlow()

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

    fun showBanner(message: String) {
        _statusBanner.value = message
    }

    fun clearBanner() {
        _statusBanner.value = null
    }

    // ── On-Device ONNX Models (4 Quantized Packs) ──
    fun downloadOnDeviceModel(modelId: String) {
        viewModelScope.launch {
            modelManager.downloadModel(modelId)
        }
    }

    fun cancelOnDeviceModelDownload(modelId: String) {
        modelManager.cancelDownload(modelId)
    }

    fun deleteOnDeviceModel(modelId: String) {
        viewModelScope.launch {
            modelManager.deleteModel(modelId)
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
        val uriByFilename = photos.associateBy { it.displayName }

        val outgoingRecords = mutableMapOf<String, LanSyncPhotoRecordDto>()
        for (photo in photos) {
            val meta = metaMap[photo.uriString] ?: continue
            if (meta.rating > 0 || meta.flag != PhotoFlag.NONE || meta.isFavorite || meta.hasEdits) {
                val adj = meta.developSettingsJson?.let { DevelopSettings.fromJson(it) }
                    ?.let { LanSyncAdjustmentsDto.fromDevelopSettings(it) }
                outgoingRecords[photo.displayName] = LanSyncPhotoRecordDto(
                    filename = photo.displayName,
                    rating = meta.rating,
                    flag = if (meta.flag != PhotoFlag.NONE) meta.flag.raw else if (meta.isFavorite) "pick" else "none",
                    updatedAt = meta.updatedAt.takeIf { it > 0L } ?: System.currentTimeMillis(),
                    adjustments = adj,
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

                for ((filename, remoteRec) in incoming.records) {
                    val localPhoto = uriByFilename[filename] ?: continue
                    val existing = db.photoMetaDao().getByUri(localPhoto.uriString)
                        ?: PhotoMetaEntity(uri = localPhoto.uriString)
                    if (remoteRec.updatedAt >= existing.updatedAt || existing.updatedAt == 0L) {
                        val mergedRating = remoteRec.rating.coerceIn(0, 5)
                        val mergedFlag = PhotoFlag.fromRaw(remoteRec.flag)
                        val mergedFav = existing.isFavorite || mergedFlag == PhotoFlag.PICK
                        val mergedDevJson = remoteRec.adjustments?.toDevelopSettings()?.toJson()
                            ?: existing.developSettingsJson
                        updatesToPersist += existing.copy(
                            rating = if (mergedRating > 0) mergedRating else existing.rating,
                            flag = if (mergedFlag != PhotoFlag.NONE) mergedFlag.raw else existing.flag,
                            isFavorite = mergedFav,
                            developSettingsJson = mergedDevJson,
                            updatedAt = maxOf(remoteRec.updatedAt, System.currentTimeMillis()),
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
                val outcome = LanSyncOutcome(
                    peerName = incoming.deviceName.ifBlank { pairing.deviceName },
                    host = resolvedHost,
                    port = pairing.port,
                    updatedPhotos = updatedPhotos,
                    importedRecipes = importedRecipes,
                    pushedPhotos = outgoingRecords.size,
                    pushedRecipes = outgoingRecipes.size,
                )

                val summary = "Synced with ${outcome.peerName} (+${outcome.updatedPhotos} photos, +${outcome.importedRecipes} recipes)"
                _lanSyncState.value = LanSyncUiState(
                    pairedPeer = pairing,
                    pairedHost = resolvedHost,
                    isSyncing = false,
                    lastSummary = summary,
                    errorMessage = null,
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
                Result.failure(err)
            },
        )
    }

    fun syncWithPairedPeer() {
        val state = _lanSyncState.value
        val peer = state.pairedPeer ?: return
        if (state.isSyncing) return
        viewModelScope.launch {
            connectAndSyncLanPeer(peer, state.pairedHost)
        }
    }

    fun disconnectLanPeer() {
        _lanSyncState.value = LanSyncUiState()
        showBanner("Disconnected LAN sync peer")
    }

    override fun onCleared() {
        super.onCleared()
        modelManager.releaseSessions()
    }
}
