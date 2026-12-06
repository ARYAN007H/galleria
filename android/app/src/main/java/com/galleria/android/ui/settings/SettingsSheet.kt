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
import androidx.compose.material.icons.rounded.FileDownload
import androidx.compose.material.icons.rounded.FileUpload
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.galleria.android.BuildConfig
import com.galleria.android.data.prefs.AppearanceState
import com.galleria.android.engine.NativeLightCraftBridge
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.ui.theme.SurfacePalette
import com.galleria.android.ui.theme.ThemeMode

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsSheet(
    appearance: AppearanceState,
    customRecipesCount: Int,
    onThemeModeChange: (ThemeMode) -> Unit,
    onPaletteChange: (SurfacePalette) -> Unit,
    onDynamicMonetChange: (Boolean) -> Unit,
    onShowHistogramChange: (Boolean) -> Unit,
    onDialHapticsChange: (Boolean) -> Unit,
    onDialSoundChange: (Boolean) -> Unit,
    onScanQrRecipe: () -> Unit,
    onImportRecipeFile: () -> Unit,
    onExportRecipesBundle: () -> Unit,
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

            // Desktop <-> Android QR / XMP / Recipe Sync
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Desktop ↔ Phone Sync", style = MaterialTheme.typography.titleSmall)
                Text(
                    text = "Scan a Galleria Desktop QR Recipe Card, import .xmp/.json files, or export your $customRecipesCount custom recipe(s).",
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
                    Text("Scan QR Recipe Card")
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
