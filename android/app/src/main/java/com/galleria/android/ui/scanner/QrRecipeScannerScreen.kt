package com.galleria.android.ui.scanner

import android.Manifest
import android.content.pm.PackageManager
import android.view.ViewGroup
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CameraAlt
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.FlashOff
import androidx.compose.material.icons.rounded.FlashOn
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.sync.LanPairingPayload
import com.galleria.android.data.sync.LanSyncMath
import com.galleria.android.data.sync.LanSyncOutcome
import com.galleria.android.data.sync.RecipeBundleItem
import com.galleria.android.data.sync.RecipeSyncManager
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.LocalGalleriaTokens
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Fullscreen studio QR Recipe Scanner powered by CameraX + ZXing Core.
 * Supports live viewfinder scanning, flashlight toggle, scanning saved Desktop PNG Recipe Cards
 * from the gallery, and manual `galleria://recipe/v1?...` link pasting.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun QrRecipeScannerScreen(
    applyActionLabel: String = "Save Recipe",
    onImportRecipe: (RecipeBundleItem) -> Unit,
    onConnectLanSync: (suspend (LanPairingPayload, String?) -> Result<LanSyncOutcome>)? = null,
    onDismiss: () -> Unit,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val tokens = LocalGalleriaTokens.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()

    var hasCameraPermission by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    var permissionRequestedOnce by remember { mutableStateOf(false) }
    var torchEnabled by remember { mutableStateOf(false) }
    var hasFlashUnit by remember { mutableStateOf(false) }
    var boundCamera by remember { mutableStateOf<Camera?>(null) }
    var scannedRecipe by remember { mutableStateOf<RecipeBundleItem?>(null) }
    var scannedLanPairing by remember { mutableStateOf<LanPairingPayload?>(null) }
    var lanHostInput by remember { mutableStateOf("") }
    var lanSyncBusy by remember { mutableStateOf(false) }
    var lanSyncError by remember { mutableStateOf<String?>(null) }
    var lanSyncOutcome by remember { mutableStateOf<LanSyncOutcome?>(null) }
    var statusNotice by remember { mutableStateOf<String?>(null) }
    var showPasteDialog by remember { mutableStateOf(false) }
    var pasteInput by remember { mutableStateOf("") }

    val hasActiveScan = scannedRecipe != null || scannedLanPairing != null

    val processDecodedText: (String) -> Unit = remember(haptic, onConnectLanSync) {
        { rawText ->
            if (scannedRecipe == null && scannedLanPairing == null) {
                val recipe = RecipeSyncManager.parseRecipeQrUri(rawText)
                val lan = if (recipe == null && onConnectLanSync != null) {
                    LanSyncMath.parseLanPairingUri(rawText)
                } else {
                    null
                }
                when {
                    recipe != null -> {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        scannedRecipe = recipe
                        statusNotice = null
                    }
                    lan != null -> {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        scannedLanPairing = lan
                        lanHostInput = lan.host.orEmpty()
                        lanSyncError = null
                        lanSyncOutcome = null
                        statusNotice = null
                    }
                    else -> {
                        statusNotice = if (onConnectLanSync != null) {
                            "Not a Galleria Recipe or LAN Sync QR"
                        } else {
                            "Not a Galleria recipe QR"
                        }
                    }
                }
            }
        }
    }

    BackHandler(onBack = onDismiss)

    val cameraPermissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasCameraPermission = granted
    }

    val pickQrImageLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri != null) {
            scope.launch {
                val decoded = QrRecipeDecoder.decodeFromUri(context, uri)
                if (decoded == null) {
                    statusNotice = "No QR code found in selected image"
                } else {
                    processDecodedText(decoded)
                }
            }
        }
    }

    LaunchedEffect(Unit) {
        if (!hasCameraPermission && !permissionRequestedOnce) {
            permissionRequestedOnce = true
            cameraPermissionLauncher.launch(Manifest.permission.CAMERA)
        }
    }

    LaunchedEffect(statusNotice) {
        if (statusNotice != null) {
            delay(2_400)
            statusNotice = null
        }
    }

    val analysisExecutor = remember { Executors.newSingleThreadExecutor() }
    val lastAnalyzeMs = remember { AtomicLong(0L) }

    DisposableEffect(Unit) {
        onDispose {
            runCatching { boundCamera?.cameraControl?.enableTorch(false) }
            analysisExecutor.shutdown()
        }
    }

    val handleDecodedPayload: (String) -> Unit = processDecodedText

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xFF0A0A0D)),
    ) {
        if (hasCameraPermission) {
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { ctx ->
                    val previewView = PreviewView(ctx).apply {
                        layoutParams = ViewGroup.LayoutParams(
                            ViewGroup.LayoutParams.MATCH_PARENT,
                            ViewGroup.LayoutParams.MATCH_PARENT,
                        )
                        scaleType = PreviewView.ScaleType.FILL_CENTER
                    }
                    val cameraProviderFuture = ProcessCameraProvider.getInstance(ctx)
                    cameraProviderFuture.addListener(
                        {
                            val provider = runCatching { cameraProviderFuture.get() }.getOrNull()
                                ?: return@addListener
                            val preview = Preview.Builder().build().also {
                                it.surfaceProvider = previewView.surfaceProvider
                            }
                            val analysis = ImageAnalysis.Builder()
                                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                                .build()
                                .also { imageAnalysis ->
                                    imageAnalysis.setAnalyzer(analysisExecutor) { imageProxy ->
                                        try {
                                            val now = System.currentTimeMillis()
                                            val prev = lastAnalyzeMs.get()
                                            if (scannedRecipe == null && scannedLanPairing == null && now - prev >= 140L) {
                                                if (lastAnalyzeMs.compareAndSet(prev, now)) {
                                                    val text = QrRecipeDecoder.decodeFromImageProxy(imageProxy)
                                                    if (!text.isNullOrBlank()) {
                                                        previewView.post { handleDecodedPayload(text) }
                                                    }
                                                }
                                            }
                                        } finally {
                                            imageProxy.close()
                                        }
                                    }
                                }
                            runCatching {
                                provider.unbindAll()
                                val camera = provider.bindToLifecycle(
                                    lifecycleOwner,
                                    CameraSelector.DEFAULT_BACK_CAMERA,
                                    preview,
                                    analysis,
                                )
                                boundCamera = camera
                                hasFlashUnit = camera.cameraInfo.hasFlashUnit()
                            }
                        },
                        ContextCompat.getMainExecutor(ctx),
                    )
                    previewView
                },
            )

            // Studio reticle scrim with animated scan beam
            ScannerReticleOverlay(
                accentColor = tokens.accent,
                paused = hasActiveScan,
            )
        } else {
            // Graceful fallback if camera permission was denied or device has no camera
            Column(
                modifier = Modifier
                    .align(Alignment.Center)
                    .padding(horizontal = 32.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(64.dp)
                        .clip(CircleShape)
                        .background(Color.White.copy(alpha = 0.08f))
                        .border(1.dp, Color.White.copy(alpha = 0.16f), CircleShape),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        Icons.Rounded.CameraAlt,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(28.dp),
                    )
                }
                Text(
                    text = "Camera access needed to scan QR cards",
                    style = MaterialTheme.typography.titleMedium,
                    color = Color.White,
                    textAlign = TextAlign.Center,
                )
                Text(
                    text = "Grant camera permission to scan live from Galleria Desktop, or pick a saved Recipe Card PNG from your gallery below.",
                    style = MaterialTheme.typography.bodySmall,
                    color = Color.White.copy(alpha = 0.68f),
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(4.dp))
                Button(
                    onClick = { cameraPermissionLauncher.launch(Manifest.permission.CAMERA) },
                    shape = RoundedCornerShape(14.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = tokens.accent,
                        contentColor = tokens.accentOn,
                    ),
                ) {
                    Text("Allow Camera")
                }
            }
        }

        // Top Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(40.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.55f))
                    .border(1.dp, Color.White.copy(alpha = 0.16f), CircleShape)
                    .clickable(onClick = onDismiss),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    Icons.Rounded.Close,
                    contentDescription = "Close scanner",
                    tint = Color.White,
                    modifier = Modifier.size(20.dp),
                )
            }

            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(20.dp))
                    .background(Color.Black.copy(alpha = 0.55f))
                    .border(1.dp, Color.White.copy(alpha = 0.14f), RoundedCornerShape(20.dp))
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                Icon(
                    Icons.Rounded.QrCodeScanner,
                    contentDescription = null,
                    tint = tokens.accent,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = if (onConnectLanSync != null) "Scan Galleria QR" else "Scan Recipe QR",
                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = Color.White,
                )
            }

            if (hasCameraPermission && hasFlashUnit) {
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(
                            if (torchEnabled) tokens.accent else Color.Black.copy(alpha = 0.55f),
                        )
                        .border(1.dp, Color.White.copy(alpha = 0.16f), CircleShape)
                        .clickable {
                            val next = !torchEnabled
                            torchEnabled = next
                            runCatching { boundCamera?.cameraControl?.enableTorch(next) }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        if (torchEnabled) Icons.Rounded.FlashOn else Icons.Rounded.FlashOff,
                        contentDescription = if (torchEnabled) "Turn off flashlight" else "Turn on flashlight",
                        tint = if (torchEnabled) tokens.accentOn else Color.White,
                        modifier = Modifier.size(19.dp),
                    )
                }
            } else {
                Spacer(Modifier.size(40.dp))
            }
        }

        // Transient notice pill
        AnimatedVisibility(
            visible = statusNotice != null,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(top = 68.dp),
        ) {
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(18.dp))
                    .background(Color(0xE61A1A1F))
                    .border(1.dp, Color.White.copy(alpha = 0.18f), RoundedCornerShape(18.dp))
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Text(
                    text = statusNotice.orEmpty(),
                    style = MaterialTheme.typography.labelMedium,
                    color = Color.White,
                )
            }
        }

        // Bottom Controls (hidden while confirmation card is visible)
        AnimatedVisibility(
            visible = !hasActiveScan,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(horizontal = 20.dp, vertical = 22.dp),
        ) {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Text(
                    text = if (onConnectLanSync != null) {
                        "Point at a Desktop Recipe Card or Zero-Cloud LAN Sync QR"
                    } else {
                        "Point at a Galleria Desktop QR Recipe Card"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = Color.White.copy(alpha = 0.78f),
                    textAlign = TextAlign.Center,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(14.dp))
                            .background(Color.White.copy(alpha = 0.12f))
                            .border(1.dp, Color.White.copy(alpha = 0.18f), RoundedCornerShape(14.dp))
                            .clickable { pickQrImageLauncher.launch("image/*") }
                            .padding(vertical = 12.dp, horizontal = 14.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            Icons.Rounded.PhotoLibrary,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(17.dp),
                        )
                        Spacer(Modifier.width(7.dp))
                        Text(
                            text = "From Photo",
                            style = MaterialTheme.typography.labelMedium,
                            color = Color.White,
                        )
                    }
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(14.dp))
                            .background(Color.White.copy(alpha = 0.12f))
                            .border(1.dp, Color.White.copy(alpha = 0.18f), RoundedCornerShape(14.dp))
                            .clickable {
                                pasteInput = ""
                                showPasteDialog = true
                            }
                            .padding(vertical = 12.dp, horizontal = 14.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Icon(
                            Icons.Rounded.Link,
                            contentDescription = null,
                            tint = Color.White,
                            modifier = Modifier.size(17.dp),
                        )
                        Spacer(Modifier.width(7.dp))
                        Text(
                            text = "Paste Link",
                            style = MaterialTheme.typography.labelMedium,
                            color = Color.White,
                        )
                    }
                }
            }
        }

        // Decoded Recipe Confirmation Sheet
        AnimatedVisibility(
            visible = scannedRecipe != null,
            enter = fadeIn(tween(180)) + slideInVertically(tween(220)) { it / 2 },
            exit = fadeOut(tween(150)) + slideOutVertically(tween(180)) { it / 2 },
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(16.dp),
        ) {
            val item = scannedRecipe
            if (item != null) {
                val badges = remember(item) { summarizeRecipeSettings(item.settings) }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(tokens.bgElevated)
                        .border(1.dp, tokens.borderDefault, RoundedCornerShape(22.dp))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "GALLERIA RECIPE DETECTED",
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.accent,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = item.name,
                                style = MaterialTheme.typography.titleLarge,
                                color = tokens.textPrimary,
                            )
                        }
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(10.dp))
                                .background(tokens.bgSurface)
                                .border(1.dp, tokens.borderSubtle, RoundedCornerShape(10.dp))
                                .padding(horizontal = 9.dp, vertical = 4.dp),
                        ) {
                            Text(
                                text = if (item.settings.treatment == "bw") "B&W" else "COLOR",
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.textSecondary,
                            )
                        }
                    }

                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        badges.forEach { chip ->
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(tokens.bgSurface)
                                    .padding(horizontal = 9.dp, vertical = 5.dp),
                            ) {
                                Text(
                                    text = chip,
                                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                    color = tokens.textPrimary,
                                )
                            }
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        OutlinedButton(
                            onClick = { scannedRecipe = null },
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text("Scan Again")
                        }
                        Button(
                            onClick = {
                                onImportRecipe(item)
                                onDismiss()
                            },
                            shape = RoundedCornerShape(14.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = tokens.accent,
                                contentColor = tokens.accentOn,
                            ),
                            modifier = Modifier.weight(1.3f),
                        ) {
                            Icon(Icons.Rounded.Check, contentDescription = null, modifier = Modifier.size(17.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(applyActionLabel)
                        }
                    }
                }
            }
        }
        // Decoded Zero-Cloud LAN Sync Confirmation Sheet
        AnimatedVisibility(
            visible = scannedLanPairing != null,
            enter = fadeIn(tween(180)) + slideInVertically(tween(220)) { it / 2 },
            exit = fadeOut(tween(150)) + slideOutVertically(tween(180)) { it / 2 },
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(16.dp),
        ) {
            val lan = scannedLanPairing
            if (lan != null) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(22.dp))
                        .background(tokens.bgElevated)
                        .border(1.dp, tokens.borderDefault, RoundedCornerShape(22.dp))
                        .padding(18.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "ZERO-CLOUD LAN SYNC DETECTED",
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.accent,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                text = lan.deviceName,
                                style = MaterialTheme.typography.titleLarge,
                                color = tokens.textPrimary,
                            )
                        }
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(10.dp))
                                .background(tokens.accentSubtle)
                                .padding(horizontal = 9.dp, vertical = 4.dp),
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Icon(Icons.Rounded.Wifi, contentDescription = null, tint = tokens.accent, modifier = Modifier.size(13.dp))
                                Text(
                                    text = "WI-FI",
                                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                    color = tokens.accent,
                                )
                            }
                        }
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(tokens.bgSurface)
                            .padding(horizontal = 12.dp, vertical = 9.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text(
                                text = "PAIRING PIN",
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.textSecondary,
                            )
                            Text(
                                text = LanSyncMath.formatPin(lan.pin),
                                style = MaterialTheme.typography.titleMedium.copy(fontFamily = GalleriaMonoFont, fontWeight = FontWeight.Bold),
                                color = tokens.textPrimary,
                            )
                        }
                        Column(horizontalAlignment = Alignment.End) {
                            Text(
                                text = lan.host?.let { "$it:${lan.port}" } ?: "Port ${lan.port}",
                                style = MaterialTheme.typography.labelMedium.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.textPrimary,
                            )
                            Text(
                                text = lan.peerId,
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.textSecondary,
                            )
                        }
                    }

                    if (lan.host == null) {
                        OutlinedTextField(
                            value = lanHostInput,
                            onValueChange = {
                                lanHostInput = it
                                lanSyncError = null
                            },
                            label = { Text("Desktop Wi-Fi IP") },
                            placeholder = { Text("192.168.1.42") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }

                    val outcome = lanSyncOutcome
                    if (outcome != null) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(tokens.accentSubtle)
                                .padding(horizontal = 12.dp, vertical = 9.dp),
                        ) {
                            Text(
                                text = "Synced with ${outcome.peerName} (${outcome.host}) — updated ${outcome.updatedPhotos} photo(s), imported ${outcome.importedRecipes} recipe(s), sent ${outcome.pushedPhotos} photo(s).",
                                style = MaterialTheme.typography.bodySmall,
                                color = tokens.textPrimary,
                            )
                        }
                    } else if (!lanSyncError.isNullOrBlank()) {
                        Text(
                            text = lanSyncError.orEmpty(),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.error,
                        )
                    } else {
                        Text(
                            text = "Transfers ratings, picks, and custom Darkroom recipes directly over local Wi-Fi. Keep Settings open on your PC.",
                            style = MaterialTheme.typography.bodySmall,
                            color = tokens.textSecondary,
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        OutlinedButton(
                            onClick = {
                                scannedLanPairing = null
                                lanSyncError = null
                                lanSyncOutcome = null
                            },
                            enabled = !lanSyncBusy,
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier.weight(1f),
                        ) {
                            Text(if (outcome != null) "Scan Another" else "Cancel")
                        }
                        if (outcome != null) {
                            Button(
                                onClick = onDismiss,
                                shape = RoundedCornerShape(14.dp),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = tokens.accent,
                                    contentColor = tokens.accentOn,
                                ),
                                modifier = Modifier.weight(1.3f),
                            ) {
                                Icon(Icons.Rounded.Check, contentDescription = null, modifier = Modifier.size(17.dp))
                                Spacer(Modifier.width(6.dp))
                                Text("Done")
                            }
                        } else {
                            Button(
                                onClick = {
                                    val handler = onConnectLanSync ?: return@Button
                                    lanSyncBusy = true
                                    lanSyncError = null
                                    scope.launch {
                                        val res = handler(lan, lanHostInput.trim().takeIf { it.isNotEmpty() })
                                        lanSyncBusy = false
                                        res.onSuccess { synced ->
                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                            lanSyncOutcome = synced
                                        }.onFailure { err ->
                                            lanSyncError = err.message ?: "Could not reach Desktop on local Wi-Fi."
                                        }
                                    }
                                },
                                enabled = !lanSyncBusy && onConnectLanSync != null,
                                shape = RoundedCornerShape(14.dp),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = tokens.accent,
                                    contentColor = tokens.accentOn,
                                ),
                                modifier = Modifier.weight(1.3f),
                            ) {
                                if (lanSyncBusy) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(16.dp),
                                        strokeWidth = 2.dp,
                                        color = tokens.accentOn,
                                    )
                                    Spacer(Modifier.width(8.dp))
                                    Text("Syncing…")
                                } else {
                                    Icon(Icons.Rounded.Wifi, contentDescription = null, modifier = Modifier.size(17.dp))
                                    Spacer(Modifier.width(6.dp))
                                    Text("Connect & Sync")
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showPasteDialog) {
        AlertDialog(
            onDismissRequest = { showPasteDialog = false },
            containerColor = tokens.bgElevated,
            title = { Text("Paste Galleria Link", color = tokens.textPrimary) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(
                        text = if (onConnectLanSync != null) {
                            "Paste a galleria://recipe/v1?... or galleria-sync://v1?... link copied from Galleria Desktop."
                        } else {
                            "Paste a galleria://recipe/v1?... URI copied from Galleria Desktop."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = tokens.textSecondary,
                    )
                    OutlinedTextField(
                        value = pasteInput,
                        onValueChange = { pasteInput = it },
                        placeholder = { Text("galleria://recipe/v1?... or galleria-sync://v1?...") },
                        singleLine = false,
                        maxLines = 3,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        val raw = pasteInput
                        showPasteDialog = false
                        processDecodedText(raw)
                    },
                ) {
                    Text("Decode", color = tokens.accent)
                }
            },
            dismissButton = {
                TextButton(onClick = { showPasteDialog = false }) {
                    Text("Cancel")
                }
            },
        )
    }
}

@Composable
private fun ScannerReticleOverlay(
    accentColor: Color,
    paused: Boolean,
) {
    val transition = rememberInfiniteTransition(label = "qrScanLine")
    val scanProgress by transition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 2200, easing = LinearEasing),
            repeatMode = RepeatMode.Reverse,
        ),
        label = "qrScanBeam",
    )

    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen },
    ) {
        val boxSide = (minOf(size.width, size.height) * 0.66f).coerceIn(220.dp.toPx(), 310.dp.toPx())
        val left = (size.width - boxSide) / 2f
        val top = (size.height - boxSide) / 2f - 24.dp.toPx()
        val rect = Rect(left, top, left + boxSide, top + boxSide)
        val cornerPx = 22.dp.toPx()

        // Dimmed studio scrim
        drawRect(color = Color.Black.copy(alpha = 0.56f))

        // Clear viewfinder window
        drawRoundRect(
            color = Color.Transparent,
            topLeft = rect.topLeft,
            size = Size(rect.width, rect.height),
            cornerRadius = CornerRadius(cornerPx, cornerPx),
            blendMode = BlendMode.Clear,
        )

        // Subtle frame outline
        drawRoundRect(
            color = Color.White.copy(alpha = 0.22f),
            topLeft = rect.topLeft,
            size = Size(rect.width, rect.height),
            cornerRadius = CornerRadius(cornerPx, cornerPx),
            style = Stroke(width = 1.dp.toPx()),
        )

        // Crisp 4-corner optical brackets
        val bracketLen = 28.dp.toPx()
        val strokeW = 3.dp.toPx()
        val bracketColor = if (paused) Color(0xFF4ADE80) else accentColor
        val inset = 2.dp.toPx()

        // Top-left
        drawLine(bracketColor, Offset(rect.left + inset, rect.top + cornerPx), Offset(rect.left + inset, rect.top + cornerPx + bracketLen), strokeW, StrokeCap.Round)
        drawLine(bracketColor, Offset(rect.left + cornerPx, rect.top + inset), Offset(rect.left + cornerPx + bracketLen, rect.top + inset), strokeW, StrokeCap.Round)
        // Top-right
        drawLine(bracketColor, Offset(rect.right - inset, rect.top + cornerPx), Offset(rect.right - inset, rect.top + cornerPx + bracketLen), strokeW, StrokeCap.Round)
        drawLine(bracketColor, Offset(rect.right - cornerPx, rect.top + inset), Offset(rect.right - cornerPx - bracketLen, rect.top + inset), strokeW, StrokeCap.Round)
        // Bottom-left
        drawLine(bracketColor, Offset(rect.left + inset, rect.bottom - cornerPx), Offset(rect.left + inset, rect.bottom - cornerPx - bracketLen), strokeW, StrokeCap.Round)
        drawLine(bracketColor, Offset(rect.left + cornerPx, rect.bottom - inset), Offset(rect.left + cornerPx + bracketLen, rect.bottom - inset), strokeW, StrokeCap.Round)
        // Bottom-right
        drawLine(bracketColor, Offset(rect.right - inset, rect.bottom - cornerPx), Offset(rect.right - inset, rect.bottom - cornerPx - bracketLen), strokeW, StrokeCap.Round)
        drawLine(bracketColor, Offset(rect.right - cornerPx, rect.bottom - inset), Offset(rect.right - cornerPx - bracketLen, rect.bottom - inset), strokeW, StrokeCap.Round)

        if (!paused) {
            val beamY = rect.top + 18.dp.toPx() + (rect.height - 36.dp.toPx()) * scanProgress
            drawLine(
                color = accentColor.copy(alpha = 0.85f),
                start = Offset(rect.left + 18.dp.toPx(), beamY),
                end = Offset(rect.right - 18.dp.toPx(), beamY),
                strokeWidth = 2.dp.toPx(),
                cap = StrokeCap.Round,
            )
        }
    }
}

private fun summarizeRecipeSettings(s: DevelopSettings): List<String> = buildList {
    if (abs(s.light.exposure) > 0.01f) {
        add(String.format(Locale.US, "EV %+.2f", s.light.exposure))
    }
    if (abs(s.light.contrast) > 0.5f) {
        add("CON ${signedInt(s.light.contrast)}")
    }
    if (abs(s.wb.temp - 6500f) > 5f) {
        add("${s.wb.temp.roundToInt()}K")
    }
    if (abs(s.wb.tint) > 0.5f) {
        add("TINT ${signedInt(s.wb.tint)}")
    }
    if (abs(s.light.highlights) > 0.5f) {
        add("HI ${signedInt(s.light.highlights)}")
    }
    if (abs(s.light.shadows) > 0.5f) {
        add("SH ${signedInt(s.light.shadows)}")
    }
    if (abs(s.color.vibrance) > 0.5f) {
        add("VIB ${signedInt(s.color.vibrance)}")
    }
    if (abs(s.color.saturation) > 0.5f) {
        add("SAT ${signedInt(s.color.saturation)}")
    }
    if (abs(s.effects.clarity) > 0.5f) {
        add("CLR ${signedInt(s.effects.clarity)}")
    }
    if (s.grain.amount > 0.5f) {
        add("GRAIN ${s.grain.amount.roundToInt()}")
    }
    if (abs(s.vignette.amount) > 0.5f) {
        add("VIG ${signedInt(s.vignette.amount)}")
    }
    if (isEmpty()) {
        add("NEUTRAL BASE")
    }
}

private fun signedInt(v: Float): String {
    val r = v.roundToInt()
    return if (r > 0) "+$r" else "$r"
}
