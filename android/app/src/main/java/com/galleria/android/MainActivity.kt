package com.galleria.android

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import android.app.Activity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.security.SecuritySanitizer
import com.galleria.android.ui.components.FloatingBottomPill
import com.galleria.android.ui.darkroom.LocalTactileFeedbackConfig
import com.galleria.android.ui.darkroom.LocalTactileSoundEngine
import com.galleria.android.ui.darkroom.TactileFeedbackConfig
import com.galleria.android.ui.darkroom.TactileFeedbackRuntime
import com.galleria.android.ui.darkroom.TactileSoundEngine
import com.galleria.android.ui.detail.DetailScreen
import com.galleria.android.ui.gallery.AlbumsSheet
import com.galleria.android.ui.gallery.PhotosScreen
import com.galleria.android.ui.theme.GalleriaTheme
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.viewmodel.GalleriaViewModel
import com.galleria.android.viewmodel.TopTab
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val viewModel: GalleriaViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        handleIncomingIntent(intent)

        setContent {
            val appearance by viewModel.appearance.collectAsStateWithLifecycle()
            val soundEngine = remember(applicationContext) { TactileSoundEngine(applicationContext) }
            DisposableEffect(soundEngine) {
                onDispose { soundEngine.release() }
            }
            SideEffect {
                TactileFeedbackRuntime.hapticsEnabled = appearance.dialHapticsEnabled
                TactileFeedbackRuntime.soundEnabled = appearance.dialSoundEnabled
            }

            val tactileConfig = remember(appearance.dialHapticsEnabled, appearance.dialSoundEnabled) {
                TactileFeedbackConfig(
                    hapticsEnabled = appearance.dialHapticsEnabled,
                    soundEnabled = appearance.dialSoundEnabled,
                )
            }

            GalleriaTheme(
                themeMode = appearance.themeMode,
                palette = appearance.palette,
                useDynamicMonet = appearance.useDynamicMonet,
            ) {
                CompositionLocalProvider(
                    LocalTactileFeedbackConfig provides tactileConfig,
                    LocalTactileSoundEngine provides soundEngine,
                ) {
                    Surface(modifier = Modifier.fillMaxSize()) {
                        GalleriaRoot(
                            viewModel = viewModel,
                            onCheckPermission = { hasMediaPermission() },
                            requiredPermissions = requiredMediaPermissions(),
                        )
                    }
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleIncomingIntent(intent)
    }

    private fun handleIncomingIntent(intent: Intent?) {
        if (intent == null) return
        val dataUri = intent.data
        if (intent.action == Intent.ACTION_VIEW &&
            dataUri != null &&
            dataUri.scheme.equals("galleria", ignoreCase = true) &&
            dataUri.host.equals("recipe", ignoreCase = true)
        ) {
            val parsed = com.galleria.android.data.sync.RecipeSyncManager.parseRecipeQrUri(dataUri.toString())
            if (parsed != null) {
                viewModel.saveCustomPreset(parsed.name, parsed.settings)
                viewModel.copySettings(parsed.settings)
                viewModel.showBanner("Imported QR recipe \"${parsed.name}\"")
            } else {
                viewModel.showErrorBanner("QR recipe import", "Unrecognized or corrupted QR code")
            }
            return
        }
        if (intent.action == Intent.ACTION_VIEW &&
            dataUri != null &&
            dataUri.scheme.equals("galleria-sync", ignoreCase = true)
        ) {
            val lan = com.galleria.android.data.sync.LanSyncMath.parseLanPairingUri(dataUri.toString())
            if (lan != null) {
                viewModel.showBanner("Connecting to ${lan.deviceName}…")
                lifecycleScope.launch {
                    viewModel.connectAndSyncLanPeer(lan, lan.host)
                }
            } else {
                viewModel.showErrorBanner("LAN pairing", "Invalid or non-private Wi-Fi pairing link")
            }
            return
        }
        val incomingUri: Uri? = when (intent.action) {
            Intent.ACTION_VIEW, Intent.ACTION_EDIT -> dataUri
            Intent.ACTION_SEND -> {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                } else {
                    @Suppress("DEPRECATION")
                    intent.getParcelableExtra(Intent.EXTRA_STREAM)
                }
            }
            else -> null
        }
        val ownAuthority = "${packageName}.fileprovider"
        if (SecuritySanitizer.isAllowedMediaUri(incomingUri, blockedAuthority = ownAuthority)) {
            val resolvedMime = contentResolver.getType(incomingUri!!)
            val effectiveMime = resolvedMime ?: intent.type
            if (SecuritySanitizer.isAllowedImageMime(effectiveMime)) {
                if (intent.action == Intent.ACTION_EDIT) {
                    viewModel.openDarkroom(incomingUri.toString())
                } else {
                    viewModel.openDetail(incomingUri.toString())
                }
            }
        }
    }

    private fun requiredMediaPermissions(): Array<String> = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE -> arrayOf(
            Manifest.permission.READ_MEDIA_IMAGES,
            Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED,
        )
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> arrayOf(
            Manifest.permission.READ_MEDIA_IMAGES,
        )
        else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
    }

    private fun hasMediaPermission(): Boolean {
        val fullGranted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            ContextCompat.checkSelfPermission(this, Manifest.permission.READ_MEDIA_IMAGES) ==
                PackageManager.PERMISSION_GRANTED
        } else {
            ContextCompat.checkSelfPermission(this, Manifest.permission.READ_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        }
        val partialGranted = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) ==
            PackageManager.PERMISSION_GRANTED
        return fullGranted || partialGranted
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun GalleriaRoot(
    viewModel: GalleriaViewModel,
    onCheckPermission: () -> Boolean,
    requiredPermissions: Array<String>,
) {
    val context = LocalContext.current
    val tokens = LocalGalleriaTokens.current
    val hasPermission by viewModel.hasPermission.collectAsStateWithLifecycle()
    val isLibraryLoaded by viewModel.libraryLoaded.collectAsStateWithLifecycle()
    val activeTab by viewModel.activeTab.collectAsStateWithLifecycle()
    val appearance by viewModel.appearance.collectAsStateWithLifecycle()
    val allPhotos by viewModel.allPhotos.collectAsStateWithLifecycle()
    val filteredPhotos by viewModel.filteredPhotos.collectAsStateWithLifecycle()
    val metaMap by viewModel.photoMetaMap.collectAsStateWithLifecycle()
    val activeFilter by viewModel.filter.collectAsStateWithLifecycle()
    val searchQuery by viewModel.searchQuery.collectAsStateWithLifecycle()
    val selectedUris by viewModel.selectedUris.collectAsStateWithLifecycle()
    val copiedSettings by viewModel.copiedSettings.collectAsStateWithLifecycle()
    val detailUri by viewModel.detailPhotoUri.collectAsStateWithLifecycle()
    val darkroomUri by viewModel.darkroomPhotoUri.collectAsStateWithLifecycle()
    val deviceBuckets by viewModel.deviceBuckets.collectAsStateWithLifecycle()
    val albums by viewModel.albums.collectAsStateWithLifecycle()
    val albumLinks by viewModel.albumLinks.collectAsStateWithLifecycle()
    val exifCache by viewModel.exifCache.collectAsStateWithLifecycle()
    val statusBanner by viewModel.statusBanner.collectAsStateWithLifecycle()
    val onDeviceModels by viewModel.onDeviceModels.collectAsStateWithLifecycle()
    val appUpdateState by viewModel.appUpdateState.collectAsStateWithLifecycle()
    val lanSyncState by viewModel.lanSyncState.collectAsStateWithLifecycle()
    val smartClusters by viewModel.smartClusters.collectAsStateWithLifecycle()
    val storageUsage by viewModel.storageUsage.collectAsStateWithLifecycle()

    val view = LocalView.current
    var showAlbumsSheet by remember { mutableStateOf(false) }
    var showAddToAlbumSheet by remember { mutableStateOf(false) }
    var showSettingsSheet by remember { mutableStateOf(false) }
    var showQrScanner by remember { mutableStateOf(false) }
    var exhibitionChromeVisible by remember { mutableStateOf(true) }
    var exhibitionWallIsDark by remember { mutableStateOf(tokens.isDark) }
    var detailImmersive by remember { mutableStateOf(false) }
    var lastDetailUri by remember { mutableStateOf<String?>(null) }
    var lastDarkroomUri by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(detailUri) {
        if (detailUri != null) {
            lastDetailUri = detailUri
        } else {
            detailImmersive = false
        }
    }
    LaunchedEffect(darkroomUri) { if (darkroomUri != null) lastDarkroomUri = darkroomUri }

    val useDarkSystemIcons = when {
        showQrScanner -> false
        darkroomUri != null -> !tokens.isDark
        detailUri != null -> !tokens.isDark && !detailImmersive
        activeTab == TopTab.EXHIBIT -> !exhibitionWallIsDark
        else -> !tokens.isDark
    }
    SideEffect {
        val window = (view.context as? Activity)?.window ?: return@SideEffect
        val controller = WindowCompat.getInsetsController(window, view)
        controller.isAppearanceLightStatusBars = useDarkSystemIcons
        controller.isAppearanceLightNavigationBars = useDarkSystemIcons
    }

    androidx.activity.compose.BackHandler(
        enabled = darkroomUri != null || detailUri != null || selectedUris.isNotEmpty() || activeTab != TopTab.PHOTOS,
    ) {
        when {
            darkroomUri != null -> viewModel.closeDarkroom()
            detailUri != null -> viewModel.closeDetail()
            selectedUris.isNotEmpty() -> viewModel.clearSelection()
            activeTab != TopTab.PHOTOS -> viewModel.selectTab(TopTab.PHOTOS)
        }
    }

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        viewModel.setPermissionGranted(onCheckPermission())
    }

    val launchApkInstaller: () -> Unit = {
        val intent = viewModel.createInstallApkIntent()
        if (intent != null) {
            runCatching { context.startActivity(intent) }.onFailure { err ->
                viewModel.showErrorBanner("Open installer", err.message)
            }
        } else {
            viewModel.showErrorBanner("Install update", "Update package not ready or failed integrity check")
        }
    }

    val unknownSourcesLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) {
        if (viewModel.refreshUpdateInstallPermission()) {
            launchApkInstaller()
        } else {
            viewModel.showErrorBanner("Install update", "Install unknown apps permission was not granted")
        }
    }

    val handleInstallUpdate: () -> Unit = {
        if (viewModel.refreshUpdateInstallPermission()) {
            launchApkInstaller()
        } else {
            runCatching {
                unknownSourcesLauncher.launch(viewModel.createUnknownSourcesSettingsIntent())
            }.onFailure { err ->
                viewModel.showErrorBanner("Open Android Settings", err.message)
            }
        }
    }

    LaunchedEffect(Unit) {
        viewModel.setPermissionGranted(onCheckPermission())
    }

    LaunchedEffect(statusBanner) {
        val banner = statusBanner
        if (banner != null) {
            delay(if (banner.isError) 4_600 else 2_500)
            viewModel.clearBanner()
        }
    }

    Box(modifier = Modifier.fillMaxSize().background(tokens.bgBase)) {
        Crossfade(
            targetState = activeTab,
            animationSpec = tween(210),
            label = "mainTabCrossfade",
        ) { tab ->
            when (tab) {
                TopTab.PHOTOS -> {
                    PhotosScreen(
                        hasPermission = hasPermission,
                        isLibraryLoaded = isLibraryLoaded,
                        photos = filteredPhotos,
                        metaMap = metaMap,
                        activeFilter = activeFilter,
                        searchQuery = searchQuery,
                        gridColumns = appearance.gridColumns,
                        selectedUris = selectedUris,
                        hasCopiedRecipe = copiedSettings != null,
                        onRequestPermission = { permissionLauncher.launch(requiredPermissions) },
                        onSearchQueryChange = viewModel::setSearchQuery,
                        onGridColumnsChange = viewModel::setGridColumns,
                        onOpenAlbumsSheet = { showAlbumsSheet = true },
                        onOpenSettings = { showSettingsSheet = true },
                        onOpenPhoto = { photo -> viewModel.openDetail(photo.uriString) },
                        onToggleSelect = viewModel::toggleSelectPhoto,
                        onClearSelection = viewModel::clearSelection,
                        onFavoriteSelection = {
                            viewModel.setFavoriteBatch(selectedUris, true)
                            viewModel.clearSelection()
                        },
                        onPasteRecipeToSelection = {
                            viewModel.pasteSettingsToSelection()
                            viewModel.clearSelection()
                        },
                        onAddSelectionToAlbum = { showAddToAlbumSheet = true },
                    )
                }
                TopTab.FRAME -> {
                    val atelierUri by viewModel.atelierPhotoUri.collectAsStateWithLifecycle()
                    com.galleria.android.ui.atelier.FrameAtelierScreen(
                        photos = filteredPhotos,
                        initialPhotoUri = atelierUri,
                        exifCache = exifCache,
                        mediaRepo = viewModel.mediaRepo,
                        onRequestExif = viewModel::loadExifIfNeeded,
                        onStatusMessage = { msg -> viewModel.showBanner(msg) },
                        onShareIntent = { chooser -> context.startActivity(chooser) },
                    )
                }
                TopTab.BOARDS -> {
                    com.galleria.android.ui.storyboards.StoryboardsScreen(
                        photos = filteredPhotos,
                        mediaRepo = viewModel.mediaRepo,
                        onStatusMessage = { msg -> viewModel.showBanner(msg) },
                    )
                }
                TopTab.EXHIBIT -> {
                    com.galleria.android.ui.exhibition.ExhibitionScreen(
                        photos = filteredPhotos,
                        exifCache = exifCache,
                        mediaRepo = viewModel.mediaRepo,
                        autoWalkSeconds = appearance.exhibitionAutoWalkSec,
                        onRequestExif = viewModel::loadExifIfNeeded,
                        onChromeVisibilityChange = { exhibitionChromeVisible = it },
                        onWallDarknessChange = { exhibitionWallIsDark = it },
                    )
                }
            }
        }

        // Floating Material 3 Expressive bottom pill (hidden in Detail / Darkroom / Multi-select / Exhibition fullscreen)
        val showBottomPill = detailUri == null &&
            darkroomUri == null &&
            selectedUris.isEmpty() &&
            (activeTab != TopTab.EXHIBIT || exhibitionChromeVisible)
        AnimatedVisibility(
            visible = showBottomPill,
            enter = fadeIn(tween(200)),
            exit = fadeOut(tween(150)),
            modifier = Modifier.align(Alignment.BottomCenter),
        ) {
            FloatingBottomPill(
                activeTab = activeTab,
                onSelect = viewModel::selectTab,
            )
        }

        // Fullscreen Gesture Detail Viewer overlay (stays mounted underneath Darkroom so there is zero grid flash!)
        AnimatedVisibility(
            visible = detailUri != null,
            enter = fadeIn(tween(200)) + scaleIn(initialScale = 0.96f, animationSpec = tween(220)),
            exit = fadeOut(tween(150)) + scaleOut(targetScale = 0.97f, animationSpec = tween(150)),
        ) {
            val activeDetailUri = detailUri ?: lastDetailUri
            if (activeDetailUri != null) {
                val detailList = remember(filteredPhotos, activeDetailUri) {
                    if (filteredPhotos.any { it.uriString == activeDetailUri }) filteredPhotos
                    else listOf(
                        PhotoItem(
                            id = activeDetailUri.hashCode().toLong(),
                            uriString = activeDetailUri,
                            displayName = "Photograph",
                            bucketName = "External",
                            dateTakenMillis = System.currentTimeMillis(),
                            width = 0,
                            height = 0,
                            sizeBytes = 0L,
                            mimeType = "image/*",
                        ),
                    )
                }
                DetailScreen(
                    photos = detailList,
                    initialUri = activeDetailUri,
                    metaMap = metaMap,
                    exifCache = exifCache,
                    onActivePhotoChanged = viewModel::loadExifIfNeeded,
                    onClose = viewModel::closeDetail,
                    onEdit = { photo -> viewModel.openDarkroom(photo.uriString) },
                    onFrame = { photo -> viewModel.openInFrameAtelier(photo.uriString) },
                    onShare = { photo ->
                        viewModel.sharePhotoUri(photo.uriString) { chooser ->
                            context.startActivity(chooser)
                        }
                    },
                    onToggleFavorite = viewModel::toggleFavorite,
                    onSetRating = viewModel::setRating,
                    onImmersiveChange = { detailImmersive = it },
                )
            }
        }

        // Smooth Slide-Up Mobile LightCraft v0.21 Darkroom overlay
        AnimatedVisibility(
            visible = darkroomUri != null,
            enter = fadeIn(tween(200)) + slideInVertically(tween(220)) { it / 16 },
            exit = fadeOut(tween(150)),
        ) {
            val activeDarkroomUri = darkroomUri ?: lastDarkroomUri
            if (activeDarkroomUri != null) {
                val activePhoto = allPhotos.firstOrNull { it.uriString == activeDarkroomUri }
                val customPresets by viewModel.customPresets.collectAsStateWithLifecycle()
                val installedModels = onDeviceModels.filter {
                    it.status == com.galleria.android.engine.OnDeviceModelStatus.INSTALLED
                }.map { it.spec.id }.toSet()
                val depthEngineLabel = when {
                    "depth-anything-v2-small" in installedModels -> "Depth Anything V2 ONNX"
                    "modnet-subject-matte" in installedModels -> "MODNet ONNX Matte"
                    else -> "Halo-Free Occlusion Depth"
                }
                val savedDraftForUri = if (appearance.darkroomDraftUri == activeDarkroomUri) {
                    appearance.darkroomDraftJson.takeIf { it.isNotBlank() }
                } else null
                com.galleria.android.ui.darkroom.DarkroomScreen(
                    photoUri = activeDarkroomUri,
                    photoDisplayName = activePhoto?.displayName ?: "photograph.jpg",
                    initialSettings = viewModel.getDevelopSettingsFor(activeDarkroomUri),
                    showHistogramDefault = appearance.showHistogramInDarkroom,
                    customPresets = customPresets,
                    mediaRepo = viewModel.mediaRepo,
                    activeDepthEngineLabel = depthEngineLabel,
                    savedDraftJson = savedDraftForUri,
                    onSaveDraft = { draft -> viewModel.saveDarkroomDraft(activeDarkroomUri, draft) },
                    onClearDraft = { viewModel.clearDarkroomDraft() },
                    onNavigatePhoto = { delta ->
                        val list = filteredPhotos
                        val idx = list.indexOfFirst { it.uriString == activeDarkroomUri }
                        if (idx >= 0) {
                            val nextIdx = idx + delta
                            if (nextIdx in list.indices) {
                                viewModel.openDarkroom(list[nextIdx].uriString)
                            }
                        }
                    },
                    onSettingsSaved = { updated -> viewModel.saveDevelopSettings(activeDarkroomUri, updated) },
                    onCopyRecipe = viewModel::copySettings,
                    onSaveCustomRecipe = viewModel::saveCustomPreset,
                    onExportedMessage = { msg -> viewModel.showBanner(msg) },
                    onErrorMessage = viewModel::showErrorBanner,
                    onShareIntent = { chooser -> context.startActivity(chooser) },
                    onClose = viewModel::closeDarkroom,
                )
            }
        }

        // Fullscreen QR Recipe Scanner overlay (opened from Settings)
        AnimatedVisibility(
            visible = showQrScanner,
            enter = fadeIn(tween(180)),
            exit = fadeOut(tween(150)),
        ) {
            com.galleria.android.ui.scanner.QrRecipeScannerScreen(
                applyActionLabel = "Save Recipe",
                onImportRecipe = { item ->
                    viewModel.saveCustomPreset(item.name, item.settings)
                    viewModel.copySettings(item.settings)
                    viewModel.showBanner("Saved QR recipe \"${item.name}\"")
                },
                onConnectLanSync = viewModel::connectAndSyncLanPeer,
                onDismiss = { showQrScanner = false },
            )
        }

        // Dismissible GitHub Releases Auto-Update Banner (hidden in fullscreen Darkroom/Detail/QR)
        val showUpdateBanner = appUpdateState.bannerVisible &&
            detailUri == null &&
            darkroomUri == null &&
            !showQrScanner
        AnimatedVisibility(
            visible = showUpdateBanner,
            enter = fadeIn(tween(200)) + slideInVertically(tween(220)) { -it / 2 },
            exit = fadeOut(tween(150)) + slideOutVertically(tween(150)) { -it / 2 },
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(horizontal = 14.dp, vertical = 8.dp),
        ) {
            val isDownloading = appUpdateState.status == com.galleria.android.data.update.AppUpdateStatus.DOWNLOADING
            val isReady = appUpdateState.status == com.galleria.android.data.update.AppUpdateStatus.READY_TO_INSTALL
            val needsPerm = appUpdateState.status == com.galleria.android.data.update.AppUpdateStatus.NEEDS_INSTALL_PERMISSION

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(tokens.bgGlassStrong)
                    .border(1.dp, tokens.accent.copy(alpha = 0.45f), RoundedCornerShape(18.dp))
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(
                        Icons.Rounded.SystemUpdate,
                        contentDescription = null,
                        tint = tokens.accent,
                        modifier = Modifier.size(20.dp),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = when {
                                isDownloading -> "Downloading v${appUpdateState.latestVersion} (${appUpdateState.progress}%)"
                                isReady -> "Galleria v${appUpdateState.latestVersion} ready to install"
                                needsPerm -> "Allow install for v${appUpdateState.latestVersion}"
                                else -> "Update v${appUpdateState.latestVersion} available"
                            },
                            style = MaterialTheme.typography.labelLarge,
                            color = tokens.textPrimary,
                        )
                        Text(
                            text = if (isDownloading) {
                                "${com.galleria.android.engine.ModelCatalogMath.formatBytes(appUpdateState.downloadedBytes)} / ${com.galleria.android.engine.ModelCatalogMath.formatBytes(appUpdateState.totalBytes)}"
                            } else {
                                "Tap Update to download the verified APK"
                            },
                            style = MaterialTheme.typography.labelSmall,
                            color = tokens.textSecondary,
                        )
                    }
                    if (isDownloading) {
                        TextButton(onClick = { viewModel.cancelAppUpdateDownload() }) {
                            Text("Cancel")
                        }
                    } else if (isReady || needsPerm) {
                        Button(
                            onClick = handleInstallUpdate,
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = tokens.accent,
                                contentColor = tokens.accentOn,
                            ),
                        ) {
                            Text(if (needsPerm) "Allow" else "Install")
                        }
                    } else {
                        Button(
                            onClick = {
                                viewModel.downloadAppUpdate(onDownloadReady = handleInstallUpdate)
                            },
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = tokens.accent,
                                contentColor = tokens.accentOn,
                            ),
                        ) {
                            Text("Update")
                        }
                    }
                    IconButton(
                        onClick = { viewModel.dismissUpdateBanner() },
                        modifier = Modifier.size(28.dp),
                    ) {
                        Icon(
                            Icons.Rounded.Close,
                            contentDescription = "Dismiss update banner",
                            tint = tokens.textSecondary,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
                if (isDownloading) {
                    LinearProgressIndicator(
                        progress = { (appUpdateState.progress / 100f).coerceIn(0f, 1f) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(4.dp)
                            .clip(RoundedCornerShape(4.dp)),
                        color = tokens.accent,
                        trackColor = tokens.borderSubtle,
                    )
                }
            }
        }

        // Floating minimal status / clear-reason failure toast
        AnimatedVisibility(
            visible = statusBanner != null,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(top = if (showUpdateBanner) 92.dp else 62.dp, start = 16.dp, end = 16.dp),
        ) {
            val isErr = statusBanner?.isError == true
            val borderColor = if (isErr) MaterialTheme.colorScheme.error.copy(alpha = 0.7f) else tokens.borderDefault
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(20.dp))
                    .background(tokens.bgGlassStrong)
                    .border(1.dp, borderColor, RoundedCornerShape(20.dp))
                    .padding(horizontal = 16.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                if (isErr) {
                    Icon(
                        Icons.Rounded.ErrorOutline,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.error,
                        modifier = Modifier.size(16.dp),
                    )
                }
                Text(
                    text = statusBanner?.message.orEmpty(),
                    style = MaterialTheme.typography.labelMedium,
                    color = if (isErr) MaterialTheme.colorScheme.error else tokens.textPrimary,
                )
            }
        }
    }

    if (showAlbumsSheet) {
        AlbumsSheet(
            activeFilter = activeFilter,
            totalPhotos = allPhotos.size,
            favoritesCount = metaMap.values.count { it.isFavorite },
            editedCount = metaMap.values.count { it.hasEdits },
            deviceBuckets = deviceBuckets,
            albums = albums,
            albumCounts = albumLinks.mapValues { it.value.size },
            smartClusters = smartClusters,
            onSelectFilter = viewModel::setFilter,
            onCreateAlbum = { name -> viewModel.createAlbum(name) },
            onDeleteAlbum = viewModel::deleteAlbum,
            onDismiss = { showAlbumsSheet = false },
        )
    }

    if (showAddToAlbumSheet) {
        ModalBottomSheet(
            onDismissRequest = { showAddToAlbumSheet = false },
            containerColor = tokens.bgElevated,
            contentColor = tokens.textPrimary,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(horizontal = 20.dp, vertical = 10.dp),
            ) {
                Text("Add ${selectedUris.size} photo(s) to Album", style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(12.dp))
                if (albums.isEmpty()) {
                    Text(
                        "Create your first curated album to organize selections.",
                        style = MaterialTheme.typography.bodySmall,
                        color = tokens.textSecondary,
                    )
                    Spacer(Modifier.height(10.dp))
                    TextButton(onClick = {
                        viewModel.createAlbum("Favorites Selection", selectedUris)
                        viewModel.clearSelection()
                        showAddToAlbumSheet = false
                    }) {
                        Text("Create \"Favorites Selection\"")
                    }
                } else {
                    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(albums, key = { it.id }) { album ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(tokens.bgSurface)
                                    .clickable {
                                        viewModel.addPhotosToAlbum(album.id, selectedUris)
                                        viewModel.clearSelection()
                                        showAddToAlbumSheet = false
                                    }
                                    .padding(horizontal = 16.dp, vertical = 14.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(album.name, style = MaterialTheme.typography.titleSmall)
                                Text(
                                    "${albumLinks[album.id]?.size ?: 0}",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = tokens.textSecondary,
                                )
                            }
                        }
                    }
                }
                Spacer(Modifier.height(16.dp))
            }
        }
    }

    if (showSettingsSheet) {
        val customPresets by viewModel.customPresets.collectAsStateWithLifecycle()
        val coroutineScope = androidx.compose.runtime.rememberCoroutineScope()

        val importRecipeLauncher = rememberLauncherForActivityResult(
            ActivityResultContracts.OpenDocument(),
        ) { uri ->
            if (uri != null) {
                coroutineScope.launch {
                    val raw = com.galleria.android.data.sync.RecipeSyncManager.readBoundedTextFromUri(context, uri)
                    val imported = if (raw != null) {
                        com.galleria.android.data.sync.RecipeSyncManager.parseImportedPayload(raw, "Desktop Recipe")
                    } else {
                        emptyList()
                    }
                    if (imported.isEmpty()) {
                        viewModel.showErrorBanner("Import recipe", "File is not a supported XMP or Galleria JSON recipe")
                    } else {
                        imported.forEach { item -> viewModel.saveCustomPreset(item.name, item.settings) }
                        viewModel.showBanner("Imported ${imported.size} recipe(s)")
                    }
                }
            }
        }

        val exportRecipesLauncher = rememberLauncherForActivityResult(
            ActivityResultContracts.CreateDocument("application/json"),
        ) { uri ->
            if (uri != null) {
                coroutineScope.launch {
                    val items = customPresets.mapNotNull { entity ->
                        com.galleria.android.data.model.DevelopSettings.fromJson(entity.settingsJson)?.let { s ->
                            com.galleria.android.data.sync.RecipeBundleItem(entity.name, s)
                        }
                    }
                    val ok = com.galleria.android.data.sync.RecipeSyncManager.writeBundleToUri(context, uri, items)
                    if (ok) {
                        viewModel.showBanner("Exported ${items.size} recipe(s)")
                    } else {
                        viewModel.showErrorBanner("Export recipes", "Could not write to selected document")
                    }
                }
            }
        }

        LaunchedEffect(showSettingsSheet) {
            if (showSettingsSheet) viewModel.refreshStorageUsage()
        }

        com.galleria.android.ui.settings.SettingsSheet(
            appearance = appearance,
            customRecipesCount = customPresets.size,
            onDeviceModels = onDeviceModels,
            appUpdateState = appUpdateState,
            lanSyncState = lanSyncState,
            storageUsage = storageUsage,
            onThemeModeChange = viewModel::setThemeMode,
            onPaletteChange = viewModel::setPalette,
            onDynamicMonetChange = viewModel::setDynamicMonet,
            onShowHistogramChange = viewModel::setShowHistogram,
            onDialHapticsChange = viewModel::setDialHapticsEnabled,
            onDialSoundChange = viewModel::setDialSoundEnabled,
            onScanQrRecipe = {
                showSettingsSheet = false
                showQrScanner = true
            },
            onSyncPairedPeer = viewModel::syncWithPairedPeer,
            onRediscoverLanPeer = viewModel::rediscoverPairedPeer,
            onConfirmDiscoveredPeer = viewModel::confirmDiscoveredLanPeer,
            onDismissDiscoveredPeer = viewModel::dismissDiscoveredLanPeer,
            onUploadPhotosOverLan = { viewModel.uploadRecentPhotosOverLan(10) },
            onResolveLanConflict = viewModel::resolveLanConflict,
            onDisconnectLanPeer = viewModel::disconnectLanPeer,
            onImportRecipeFile = {
                importRecipeLauncher.launch(arrayOf("application/json", "application/rdf+xml", "text/xml", "application/octet-stream", "*/*"))
            },
            onExportRecipesBundle = {
                exportRecipesLauncher.launch("galleria_recipes.json")
            },
            onDownloadModel = viewModel::downloadOnDeviceModel,
            onCancelModelDownload = viewModel::cancelOnDeviceModelDownload,
            onDeleteModel = viewModel::deleteOnDeviceModel,
            onClearAppCaches = viewModel::clearAppCaches,
            onCheckForUpdates = { viewModel.checkForAppUpdates(force = true) },
            onDownloadUpdate = {
                viewModel.downloadAppUpdate(onDownloadReady = handleInstallUpdate)
            },
            onCancelUpdateDownload = viewModel::cancelAppUpdateDownload,
            onInstallUpdate = handleInstallUpdate,
            onDismiss = { showSettingsSheet = false },
        )
    }
}
