package com.galleria.android.ui.settings

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.FileDownload
import androidx.compose.material.icons.rounded.FileUpload
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material.icons.rounded.VerifiedUser
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material.icons.rounded.WifiFind
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.galleria.android.BuildConfig
import com.galleria.android.data.prefs.AppearanceState
import com.galleria.android.data.update.AppUpdateStatus
import com.galleria.android.data.update.AppUpdateUiState
import com.galleria.android.engine.ModelCatalogMath
import com.galleria.android.engine.NativeLightCraftBridge
import com.galleria.android.engine.OnDeviceModelState
import com.galleria.android.engine.OnDeviceModelStatus
import com.galleria.android.data.sync.LanConflictChoice
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.ui.theme.SurfacePalette
import com.galleria.android.ui.theme.ThemeMode
import com.galleria.android.viewmodel.LanSyncUiState
import com.galleria.android.viewmodel.StorageUsageSummary

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsSheet(
    appearance: AppearanceState,
    customRecipesCount: Int,
    onDeviceModels: List<OnDeviceModelState>,
    appUpdateState: AppUpdateUiState,
    lanSyncState: LanSyncUiState,
    storageUsage: StorageUsageSummary = StorageUsageSummary(),
    onThemeModeChange: (ThemeMode) -> Unit,
    onPaletteChange: (SurfacePalette) -> Unit,
    onDynamicMonetChange: (Boolean) -> Unit,
    onShowHistogramChange: (Boolean) -> Unit,
    onDialHapticsChange: (Boolean) -> Unit,
    onDialSoundChange: (Boolean) -> Unit,
    onScanQrRecipe: () -> Unit,
    onSyncPairedPeer: () -> Unit,
    onRediscoverLanPeer: () -> Unit = {},
    onConfirmDiscoveredPeer: () -> Unit = {},
    onDismissDiscoveredPeer: () -> Unit = {},
    onUploadPhotosOverLan: () -> Unit = {},
    onResolveLanConflict: (String, LanConflictChoice) -> Unit = { _, _ -> },
    onDisconnectLanPeer: () -> Unit,
    onImportRecipeFile: () -> Unit,
    onExportRecipesBundle: () -> Unit,
    onDownloadModel: (String) -> Unit,
    onCancelModelDownload: (String) -> Unit,
    onDeleteModel: (String) -> Unit,
    onClearAppCaches: () -> Unit = {},
    onCheckForUpdates: () -> Unit,
    onDownloadUpdate: () -> Unit,
    onCancelUpdateDownload: () -> Unit,
    onInstallUpdate: () -> Unit,
    onDismiss: () -> Unit,
) {
    val tokens = LocalGalleriaTokens.current

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = tokens.bgElevated,
        contentColor = tokens.textPrimary,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .navigationBarsPadding()
                .padding(horizontal = 22.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text("Appearance & Studio", style = MaterialTheme.typography.headlineSmall)

            // Theme Mode Segmented Selector
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Theme", style = MaterialTheme.typography.labelMedium, color = tokens.textSecondary)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    ThemeMode.entries.forEach { mode ->
                        val selected = appearance.themeMode == mode
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .height(40.dp)
                                .clip(RoundedCornerShape(14.dp))
                                .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
                                .border(
                                    width = if (selected) 1.5.dp else 1.dp,
                                    color = if (selected) tokens.accent else tokens.borderSubtle,
                                    shape = RoundedCornerShape(14.dp),
                                )
                                .clickable { onThemeModeChange(mode) },
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = mode.label,
                                style = MaterialTheme.typography.labelMedium,
                                color = if (selected) tokens.accent else tokens.textPrimary,
                            )
                        }
                    }
                }
            }

            // All 6 Material 3 Expressive Surface Palettes
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Surface Palette", style = MaterialTheme.typography.labelMedium, color = tokens.textSecondary)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    SurfacePalette.entries.forEach { pal ->
                        val selected = appearance.palette == pal
                        Column(
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                            modifier = Modifier.clickable { onPaletteChange(pal) },
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(38.dp)
                                    .clip(CircleShape)
                                    .background(if (tokens.isDark) pal.swatchDark else pal.swatchLight)
                                    .border(
                                        width = if (selected) 2.5.dp else 1.dp,
                                        color = if (selected) tokens.accent else tokens.borderDefault,
                                        shape = CircleShape,
                                    ),
                                contentAlignment = Alignment.Center,
                            ) {
                                if (selected) {
                                    Icon(
                                        Icons.Rounded.Check,
                                        contentDescription = pal.label,
                                        tint = tokens.accent,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            }
                            Text(
                                text = pal.label,
                                style = MaterialTheme.typography.labelSmall,
                                color = if (selected) tokens.accent else tokens.textSecondary,
                            )
                        }
                    }
                }
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Material You Accent", style = MaterialTheme.typography.titleSmall)
                        Text("Adapt accent color from wallpaper", style = MaterialTheme.typography.bodySmall, color = tokens.textSecondary)
                    }
                    Switch(checked = appearance.useDynamicMonet, onCheckedChange = onDynamicMonetChange)
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Darkroom RGB Histogram", style = MaterialTheme.typography.titleSmall)
                    Text("Show live tonal waveform by default", style = MaterialTheme.typography.bodySmall, color = tokens.textSecondary)
                }
                Switch(checked = appearance.showHistogramInDarkroom, onCheckedChange = onShowHistogramChange)
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Dial Vibrations", style = MaterialTheme.typography.titleSmall)
                    Text("Subtle micro-haptics on ring ticks & detents", style = MaterialTheme.typography.bodySmall, color = tokens.textSecondary)
                }
                Switch(checked = appearance.dialHapticsEnabled, onCheckedChange = onDialHapticsChange)
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Dial Click Sound", style = MaterialTheme.typography.titleSmall)
                    Text("Crisp mechanical camera-ring tick sound", style = MaterialTheme.typography.bodySmall, color = tokens.textSecondary)
                }
                Switch(checked = appearance.dialSoundEnabled, onCheckedChange = onDialSoundChange)
            }

            HorizontalDivider(color = tokens.borderSubtle)

            // Desktop <-> Android QR / Zero-Cloud LAN Sync / XMP
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Desktop ↔ Phone Sync", style = MaterialTheme.typography.titleSmall)
                Text(
                    text = "Scan a Galleria Desktop Recipe Card QR or Zero-Cloud LAN Sync QR over Wi-Fi, or import/export your $customRecipesCount custom recipe(s).",
                    style = MaterialTheme.typography.bodySmall,
                    color = tokens.textSecondary,
                )
                Button(
                    onClick = onScanQrRecipe,
                    shape = RoundedCornerShape(14.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = tokens.accent,
                        contentColor = tokens.accentOn,
                    ),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(Icons.Rounded.QrCodeScanner, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(8.dp))
                    Text("Scan Recipe or LAN Sync QR")
                }

                val paired = lanSyncState.pairedPeer
                if (paired != null) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(tokens.bgSurface)
                            .border(1.dp, tokens.accent.copy(alpha = 0.35f), RoundedCornerShape(14.dp))
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(Icons.Rounded.Wifi, contentDescription = null, tint = tokens.accent, modifier = Modifier.size(16.dp))
                                Column {
                                    Text(
                                        text = "Paired: ${paired.deviceName}",
                                        style = MaterialTheme.typography.labelLarge,
                                    )
                                    Text(
                                        text = "${lanSyncState.pairedHost ?: paired.host ?: "LAN"}:${paired.port}",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = tokens.textSecondary,
                                    )
                                }
                            }
                            TextButton(onClick = onDisconnectLanPeer, enabled = !lanSyncState.isSyncing) {
                                Text("Unpair")
                            }
                        }
                        if (!lanSyncState.lastSummary.isNullOrBlank()) {
                            Text(
                                text = lanSyncState.lastSummary,
                                style = MaterialTheme.typography.labelSmall,
                                color = tokens.accent,
                            )
                        } else if (!lanSyncState.errorMessage.isNullOrBlank()) {
                            Text(
                                text = lanSyncState.errorMessage,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.error,
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OutlinedButton(
                                onClick = onSyncPairedPeer,
                                enabled = !lanSyncState.isSyncing && !lanSyncState.isUploadingPhotos,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(if (lanSyncState.isSyncing) "Syncing…" else "Sync Now", maxLines = 1)
                            }
                            OutlinedButton(
                                onClick = onRediscoverLanPeer,
                                enabled = !lanSyncState.isSyncing && !lanSyncState.isUploadingPhotos,
                                shape = RoundedCornerShape(12.dp),
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(Icons.Rounded.WifiFind, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(4.dp))
                                Text("Find PC", maxLines = 1)
                            }
                        }
                        OutlinedButton(
                            onClick = onUploadPhotosOverLan,
                            enabled = !lanSyncState.isSyncing && !lanSyncState.isUploadingPhotos,
                            shape = RoundedCornerShape(12.dp),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(Icons.Rounded.FileUpload, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(
                                if (lanSyncState.isUploadingPhotos) "Sending originals over Wi-Fi…"
                                else "Send Recent Photos / RAW to Desktop",
                                maxLines = 1,
                            )
                        }

                        val candidate = lanSyncState.discoveredCandidate
                        if (candidate != null) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(tokens.bgElevated)
                                    .border(1.dp, tokens.accent.copy(alpha = 0.5f), RoundedCornerShape(10.dp))
                                    .padding(10.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = "Confirm discovered PC IP",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = tokens.accent,
                                )
                                Text(
                                    text = "${candidate.deviceName.ifBlank { "Galleria Desktop" }} responded at ${candidate.host}:${candidate.port}. Verify this matches your PC before sending your pairing token.",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = tokens.textSecondary,
                                )
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    OutlinedButton(
                                        onClick = onDismissDiscoveredPeer,
                                        shape = RoundedCornerShape(10.dp),
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Text("Cancel", maxLines = 1)
                                    }
                                    Button(
                                        onClick = onConfirmDiscoveredPeer,
                                        shape = RoundedCornerShape(10.dp),
                                        colors = ButtonDefaults.buttonColors(
                                            containerColor = tokens.accent,
                                            contentColor = tokens.accentOn,
                                        ),
                                        modifier = Modifier.weight(1f),
                                    ) {
                                        Text("Connect", maxLines = 1)
                                    }
                                }
                            }
                        }

                        if (lanSyncState.pendingConflicts.isNotEmpty()) {
                            HorizontalDivider(color = tokens.borderSubtle)
                            Text(
                                text = "Sync Conflicts (${lanSyncState.pendingConflicts.size}) — Choose Version",
                                style = MaterialTheme.typography.labelMedium,
                                color = tokens.accent,
                            )
                            lanSyncState.pendingConflicts.take(5).forEach { conflict ->
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(tokens.bgElevated)
                                        .border(1.dp, tokens.borderSubtle, RoundedCornerShape(10.dp))
                                        .padding(10.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(conflict.filename, style = MaterialTheme.typography.labelMedium)
                                    Text(
                                        text = "Phone: ${conflict.localRecord.rating}★ (${conflict.localRecord.flag})  ·  Desktop: ${conflict.remoteRecord.rating}★ (${conflict.remoteRecord.flag})",
                                        style = MaterialTheme.typography.labelSmall,
                                        color = tokens.textSecondary,
                                    )
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        OutlinedButton(
                                            onClick = { onResolveLanConflict(conflict.filename, LanConflictChoice.KEEP_PHONE) },
                                            shape = RoundedCornerShape(10.dp),
                                            modifier = Modifier.weight(1f),
                                        ) {
                                            Text("Keep Phone", maxLines = 1)
                                        }
                                        Button(
                                            onClick = { onResolveLanConflict(conflict.filename, LanConflictChoice.KEEP_DESKTOP) },
                                            shape = RoundedCornerShape(10.dp),
                                            colors = ButtonDefaults.buttonColors(
                                                containerColor = tokens.accent,
                                                contentColor = tokens.accentOn,
                                            ),
                                            modifier = Modifier.weight(1f),
                                        ) {
                                            Text("Keep Desktop", maxLines = 1)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    OutlinedButton(
                        onClick = onImportRecipeFile,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.FileDownload, contentDescription = null, modifier = Modifier.size(17.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Import XMP/JSON")
                    }
                    OutlinedButton(
                        onClick = onExportRecipesBundle,
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.FileUpload, contentDescription = null, modifier = Modifier.size(17.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Export Recipes")
                    }
                }
            }

            HorizontalDivider(color = tokens.borderSubtle)

            // On-Device Quantized ONNX Models (4 Models · 100% Local)
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text("On-Device AI Models (ONNX)", style = MaterialTheme.typography.titleSmall)
                Text(
                    text = "Optional compact INT8 neural models stored locally on your device. Zero cloud uploads.",
                    style = MaterialTheme.typography.bodySmall,
                    color = tokens.textSecondary,
                )
                onDeviceModels.forEach { model ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(tokens.bgSurface)
                            .border(1.dp, tokens.borderSubtle, RoundedCornerShape(14.dp))
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(model.spec.name, style = MaterialTheme.typography.labelLarge)
                                Text(
                                    text = "${model.spec.runtimeBadge} · ${ModelCatalogMath.formatBytes(model.totalBytes)}",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = tokens.textSecondary,
                                )
                            }
                            when (model.status) {
                                OnDeviceModelStatus.INSTALLED -> {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Text(
                                            text = "Installed",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = tokens.accent,
                                        )
                                        IconButton(onClick = { onDeleteModel(model.spec.id) }) {
                                            Icon(
                                                Icons.Rounded.DeleteOutline,
                                                contentDescription = "Delete ${model.spec.name}",
                                                tint = tokens.textSecondary,
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                    }
                                }
                                OnDeviceModelStatus.DOWNLOADING -> {
                                    TextButton(onClick = { onCancelModelDownload(model.spec.id) }) {
                                        Icon(Icons.Rounded.Close, contentDescription = null, modifier = Modifier.size(15.dp))
                                        Spacer(Modifier.width(4.dp))
                                        Text("Cancel")
                                    }
                                }
                                OnDeviceModelStatus.NOT_INSTALLED, OnDeviceModelStatus.ERROR -> {
                                    OutlinedButton(
                                        onClick = { onDownloadModel(model.spec.id) },
                                        shape = RoundedCornerShape(12.dp),
                                    ) {
                                        Icon(Icons.Rounded.Download, contentDescription = null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(6.dp))
                                        Text(if (model.status == OnDeviceModelStatus.ERROR) "Retry" else "Download")
                                    }
                                }
                            }
                        }

                        Text(
                            text = model.spec.description,
                            style = MaterialTheme.typography.bodySmall,
                            color = tokens.textSecondary,
                        )

                        if (model.status == OnDeviceModelStatus.DOWNLOADING) {
                            LinearProgressIndicator(
                                progress = { (model.progress / 100f).coerceIn(0f, 1f) },
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .height(5.dp)
                                    .clip(RoundedCornerShape(4.dp)),
                                color = tokens.accent,
                                trackColor = tokens.borderSubtle,
                            )
                            Text(
                                text = "${ModelCatalogMath.formatBytes(model.downloadedBytes)} / ${ModelCatalogMath.formatBytes(model.totalBytes)} (${model.progress}%)",
                                style = MaterialTheme.typography.labelSmall,
                                color = tokens.textSecondary,
                            )
                        } else if (model.status == OnDeviceModelStatus.ERROR && !model.errorMessage.isNullOrBlank()) {
                            Text(
                                text = model.errorMessage,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.error,
                            )
                        } else if (model.status == OnDeviceModelStatus.NOT_INSTALLED) {
                            Text(
                                text = model.spec.fallbackLabel,
                                style = MaterialTheme.typography.labelSmall,
                                color = tokens.textSecondary,
                            )
                        }
                    }
                }
            }

            HorizontalDivider(color = tokens.borderSubtle)

            // Storage & Cache Quota Manager
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(tokens.bgSurface)
                    .border(1.dp, tokens.borderSubtle, RoundedCornerShape(16.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(Icons.Rounded.Storage, contentDescription = null, tint = tokens.accent, modifier = Modifier.size(18.dp))
                        Column {
                            Text("Storage & Cache Quota", style = MaterialTheme.typography.titleSmall)
                            Text(
                                text = "Total local footprint: ${ModelCatalogMath.formatBytes(storageUsage.totalBytes)}",
                                style = MaterialTheme.typography.labelSmall,
                                color = tokens.textSecondary,
                            )
                        }
                    }
                    OutlinedButton(
                        onClick = onClearAppCaches,
                        shape = RoundedCornerShape(12.dp),
                    ) {
                        Text("Clear Cache")
                    }
                }
                Text(
                    text = "Thumbnails & Cache: ${ModelCatalogMath.formatBytes(storageUsage.cacheBytes)}  ·  ONNX Models: ${ModelCatalogMath.formatBytes(storageUsage.modelsBytes)}  ·  Updates: ${ModelCatalogMath.formatBytes(storageUsage.updatesBytes)}",
                    style = MaterialTheme.typography.labelSmall,
                    color = tokens.textSecondary,
                )
            }

            HorizontalDivider(color = tokens.borderSubtle)

            // Software Updates (GitHub Releases Auto-Updater)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(tokens.bgSurface)
                    .border(1.dp, tokens.borderSubtle, RoundedCornerShape(16.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Software Updates", style = MaterialTheme.typography.titleSmall)
                        Text(
                            text = "Installed: v${BuildConfig.VERSION_NAME}",
                            style = MaterialTheme.typography.labelSmall,
                            color = tokens.textSecondary,
                        )
                    }
                    OutlinedButton(
                        onClick = onCheckForUpdates,
                        enabled = appUpdateState.status != AppUpdateStatus.CHECKING &&
                            appUpdateState.status != AppUpdateStatus.DOWNLOADING,
                        shape = RoundedCornerShape(12.dp),
                    ) {
                        Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(if (appUpdateState.status == AppUpdateStatus.CHECKING) "Checking…" else "Check")
                    }
                }

                val statusText = when (appUpdateState.status) {
                    AppUpdateStatus.IDLE -> "Checks GitHub Releases automatically for newer APKs with SHA-256 checksum verification."
                    AppUpdateStatus.CHECKING -> "Checking GitHub Releases…"
                    AppUpdateStatus.UP_TO_DATE -> "You're up to date on v${BuildConfig.VERSION_NAME}."
                    AppUpdateStatus.AVAILABLE -> "Galleria v${appUpdateState.latestVersion} is ready to download (${ModelCatalogMath.formatBytes(appUpdateState.assetSizeBytes)})."
                    AppUpdateStatus.DOWNLOADING -> "Downloading v${appUpdateState.latestVersion}… ${ModelCatalogMath.formatBytes(appUpdateState.downloadedBytes)} / ${ModelCatalogMath.formatBytes(appUpdateState.totalBytes)} (${appUpdateState.progress}%)"
                    AppUpdateStatus.READY_TO_INSTALL -> if (appUpdateState.checksumVerified) {
                        "Galleria v${appUpdateState.latestVersion} downloaded & SHA-256 checksum verified."
                    } else {
                        "Galleria v${appUpdateState.latestVersion} downloaded and verified."
                    }
                    AppUpdateStatus.NEEDS_INSTALL_PERMISSION -> "Allow \"Install unknown apps\" for Galleria to complete installing v${appUpdateState.latestVersion}."
                    AppUpdateStatus.ERROR -> appUpdateState.errorMessage ?: "Could not check for updates."
                }
                Text(
                    text = statusText,
                    style = MaterialTheme.typography.bodySmall,
                    color = if (appUpdateState.status == AppUpdateStatus.ERROR) MaterialTheme.colorScheme.error else tokens.textSecondary,
                )
                if (appUpdateState.checksumVerified) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(Icons.Rounded.VerifiedUser, contentDescription = null, tint = tokens.accent, modifier = Modifier.size(15.dp))
                        Text(
                            text = "SHA-256 release checksum matched",
                            style = MaterialTheme.typography.labelSmall,
                            color = tokens.accent,
                        )
                    }
                }

                if (appUpdateState.status == AppUpdateStatus.DOWNLOADING) {
                    LinearProgressIndicator(
                        progress = { (appUpdateState.progress / 100f).coerceIn(0f, 1f) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                            .clip(RoundedCornerShape(4.dp)),
                        color = tokens.accent,
                        trackColor = tokens.borderSubtle,
                    )
                    OutlinedButton(
                        onClick = onCancelUpdateDownload,
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text("Cancel Download")
                    }
                } else if (appUpdateState.status == AppUpdateStatus.AVAILABLE && appUpdateState.downloadUrl != null) {
                    Button(
                        onClick = onDownloadUpdate,
                        shape = RoundedCornerShape(14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = tokens.accent,
                            contentColor = tokens.accentOn,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Rounded.SystemUpdate, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text("Download & Install v${appUpdateState.latestVersion}")
                    }
                } else if (appUpdateState.status == AppUpdateStatus.READY_TO_INSTALL || appUpdateState.status == AppUpdateStatus.NEEDS_INSTALL_PERMISSION) {
                    Button(
                        onClick = onInstallUpdate,
                        shape = RoundedCornerShape(14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = tokens.accent,
                            contentColor = tokens.accentOn,
                        ),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Rounded.SystemUpdate, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text(
                            if (appUpdateState.status == AppUpdateStatus.NEEDS_INSTALL_PERMISSION) {
                                "Allow & Install v${appUpdateState.latestVersion}"
                            } else {
                                "Install Update v${appUpdateState.latestVersion}"
                            },
                        )
                    }
                }
            }

            // Engine Info footer
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(tokens.bgSurface.copy(alpha = 0.6f))
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text("Galleria Expressive v${BuildConfig.VERSION_NAME}", style = MaterialTheme.typography.labelMedium)
                    Text(
                        text = if (NativeLightCraftBridge.isNativeAvailable) "LightCraft v0.21 Native Rust Engine" else "Galleria Portable Kotlin Engine",
                        style = MaterialTheme.typography.labelSmall,
                        color = tokens.textSecondary,
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
        }
    }
}
