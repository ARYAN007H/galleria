package com.galleria.android.ui.atelier

import android.content.Intent
import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Draw
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.galleria.android.ui.darkroom.DialHapticEvent
import com.galleria.android.ui.darkroom.performDialHaptic
import coil.compose.AsyncImage
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.ExifInfo
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.engine.FrameAspect
import com.galleria.android.engine.FrameConfig
import com.galleria.android.engine.FrameLayoutMath
import com.galleria.android.engine.FrameRenderer
import com.galleria.android.engine.FrameTemplate
import com.galleria.android.engine.PaperSwatch
import com.galleria.android.engine.SignatureStroke
import com.galleria.android.engine.WatermarkLayer
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaSerifFont
import com.galleria.android.ui.theme.LocalGalleriaTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.UUID
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FrameAtelierScreen(
    photos: List<PhotoItem>,
    initialPhotoUri: String?,
    exifCache: Map<String, ExifInfo>,
    mediaRepo: MediaStoreRepository,
    onRequestExif: (String) -> Unit,
    onStatusMessage: (String) -> Unit,
    onShareIntent: (Intent) -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    val view = LocalView.current
    val scope = rememberCoroutineScope()

    var selectedUri by remember(initialPhotoUri, photos) {
        mutableStateOf(initialPhotoUri ?: photos.firstOrNull()?.uriString)
    }
    var config by remember { mutableStateOf(FrameConfig()) }
    var activeDeckTab by remember { mutableIntStateOf(0) } // 0=Templates, 1=Paper, 2=EXIF, 3=Watermark
    var activeWatermarkId by remember { mutableStateOf<String?>(null) }
    var showSnapX by remember { mutableStateOf(false) }
    var showSnapY by remember { mutableStateOf(false) }
    var showSignaturePad by remember { mutableStateOf(false) }
    var showPhotoPicker by remember { mutableStateOf(false) }
    var sourceBitmap by remember { mutableStateOf<Bitmap?>(null) }
    var previewBitmap by remember { mutableStateOf<Bitmap?>(null) }
    var watermarkInput by remember { mutableStateOf("© Galleria") }

    val activeExif = selectedUri?.let { exifCache[it] } ?: ExifInfo()

    LaunchedEffect(selectedUri) {
        val uri = selectedUri ?: return@LaunchedEffect
        onRequestExif(uri)
        sourceBitmap = mediaRepo.decodeSampledBitmap(uri, 1440)
    }

    LaunchedEffect(sourceBitmap, activeExif, config) {
        val bmp = sourceBitmap ?: return@LaunchedEffect
        previewBitmap = withContext(Dispatchers.Default) {
            FrameRenderer.renderFramedBitmap(bmp, activeExif, config, outputLongEdge = 1080)
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bgBase)
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(bottom = 82.dp),
    ) {
        // Minimal editorial top header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Frame Atelier",
                    style = MaterialTheme.typography.headlineSmall.copy(fontFamily = GalleriaSerifFont),
                    color = tokens.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = config.template.label,
                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                    color = tokens.textSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                TextButton(
                    onClick = { showPhotoPicker = true },
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
                ) {
                    Text(
                        text = "Photo",
                        color = tokens.accent,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
                IconButton(
                    enabled = sourceBitmap != null,
                    modifier = Modifier.size(38.dp),
                    onClick = {
                        scope.launch {
                            val bmp = selectedUri?.let { mediaRepo.decodeSampledBitmap(it, 2600) } ?: sourceBitmap ?: return@launch
                            val hiRes = withContext(Dispatchers.Default) {
                                FrameRenderer.renderFramedBitmap(bmp, activeExif, config, outputLongEdge = 2400)
                            }
                            val bytes = withContext(Dispatchers.Default) { FrameRenderer.encodeJpeg(hiRes, 95) }
                            val intent = mediaRepo.shareImageBytes(bytes, "galleria_frame.jpg", "image/jpeg")
                            if (intent != null) onShareIntent(Intent.createChooser(intent, "Share framed print"))
                        }
                    },
                ) {
                    Icon(Icons.Rounded.Share, contentDescription = "Share print", tint = tokens.textPrimary)
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(18.dp))
                        .background(tokens.accent)
                        .clickable(enabled = sourceBitmap != null) {
                            scope.launch {
                                val bmp = selectedUri?.let { mediaRepo.decodeSampledBitmap(it, 2600) } ?: sourceBitmap ?: return@launch
                                val hiRes = withContext(Dispatchers.Default) {
                                    FrameRenderer.renderFramedBitmap(bmp, activeExif, config, outputLongEdge = 2400)
                                }
                                val bytes = withContext(Dispatchers.Default) { FrameRenderer.encodeJpeg(hiRes, 95) }
                                val saved = mediaRepo.saveImageToGallery(
                                    bytes = bytes,
                                    displayName = "galleria_frame_${System.currentTimeMillis()}.jpg",
                                )
                                onStatusMessage(if (saved != null) "Framed print saved to Pictures/Galleria" else "Save failed")
                            }
                        }
                        .padding(horizontal = 13.dp, vertical = 8.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Icon(Icons.Rounded.SaveAlt, contentDescription = null, tint = tokens.accentOn, modifier = Modifier.size(16.dp))
                        Text(
                            text = "Save",
                            style = MaterialTheme.typography.labelMedium,
                            color = tokens.accentOn,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
            }
        }

        // Photo-first live framed print stage with direct touch watermark dragging/pinch/rotate
        val latestConfig by rememberUpdatedState(config)
        val latestActiveWatermarkId by rememberUpdatedState(activeWatermarkId)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .padding(horizontal = 16.dp, vertical = 8.dp)
                .pointerInput(Unit) {
                    detectTransformGestures { _, pan, zoom, rotation ->
                        val curConfig = latestConfig
                        val activeId = latestActiveWatermarkId ?: curConfig.watermarks.lastOrNull()?.id
                            ?: return@detectTransformGestures
                        val w = size.width.coerceAtLeast(1).toFloat()
                        val h = size.height.coerceAtLeast(1).toFloat()
                        val prevSnapX = showSnapX
                        val prevSnapY = showSnapY
                        val updated = curConfig.watermarks.map { layer ->
                            if (layer.id != activeId) layer
                            else {
                                val snapped = FrameLayoutMath.snapWatermarkPosition(
                                    layer.x + pan.x / w,
                                    layer.y + pan.y / h,
                                )
                                showSnapX = snapped.snappedCenterX
                                showSnapY = snapped.snappedCenterY
                                if ((snapped.snappedCenterX && !prevSnapX) || (snapped.snappedCenterY && !prevSnapY)) {
                                    performDialHaptic(view, DialHapticEvent.TICK)
                                }
                                layer.copy(
                                    x = snapped.x,
                                    y = snapped.y,
                                    scale = (layer.scale * zoom).coerceIn(0.4f, 2.8f),
                                    rotationDeg = (layer.rotationDeg + rotation).coerceIn(-60f, 60f),
                                )
                            }
                        }
                        config = curConfig.copy(watermarks = updated)
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            if (previewBitmap != null) {
                Image(
                    bitmap = previewBitmap!!.asImageBitmap(),
                    contentDescription = "Framed photograph preview",
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                Text(
                    text = if (photos.isEmpty()) "Allow photo access in Photos to frame prints." else "Preparing archival print…",
                    style = MaterialTheme.typography.bodyMedium,
                    color = tokens.textSecondary,
                )
            }

            if (showSnapX || showSnapY) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    if (showSnapX) {
                        drawLine(tokens.accent.copy(alpha = 0.7f), Offset(size.width / 2f, 0f), Offset(size.width / 2f, size.height), 1.5.dp.toPx())
                    }
                    if (showSnapY) {
                        drawLine(tokens.accent.copy(alpha = 0.7f), Offset(0f, size.height / 2f), Offset(size.width, size.height / 2f), 1.5.dp.toPx())
                    }
                }
            }
        }

        // Thumb-friendly bottom control deck (Templates / Borders / EXIF / Watermark)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .background(tokens.bgElevated)
                .border(1.dp, tokens.borderSubtle, RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .padding(top = 12.dp, bottom = 8.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            // Section tabs
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf("Templates", "Borders", "EXIF", "Watermark").forEachIndexed { idx, label ->
                    val selected = activeDeckTab == idx
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(34.dp)
                            .clip(RoundedCornerShape(17.dp))
                            .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
                            .border(
                                width = if (selected) 1.dp else 0.dp,
                                color = if (selected) tokens.accent else Color.Transparent,
                                shape = RoundedCornerShape(17.dp),
                            )
                            .clickable { activeDeckTab = idx },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelSmall,
                            color = if (selected) tokens.accent else tokens.textSecondary,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(216.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 4.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                when (activeDeckTab) {
                    0 -> {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState())
                                .padding(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            FrameTemplate.entries.forEach { tpl ->
                                val selected = config.template == tpl
                                Column(
                                    modifier = Modifier
                                        .width(136.dp)
                                        .clip(RoundedCornerShape(14.dp))
                                        .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
                                        .border(
                                            width = if (selected) 1.5.dp else 1.dp,
                                            color = if (selected) tokens.accent else tokens.borderSubtle,
                                            shape = RoundedCornerShape(14.dp),
                                        )
                                        .clickable { config = config.copy(template = tpl) }
                                        .padding(horizontal = 12.dp, vertical = 10.dp),
                                ) {
                                    Text(
                                        text = tpl.label,
                                        style = MaterialTheme.typography.labelMedium,
                                        color = if (selected) tokens.accent else tokens.textPrimary,
                                        maxLines = 1,
                                        softWrap = false,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Spacer(Modifier.height(3.dp))
                                    Text(
                                        text = tpl.subtitle,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = tokens.textSecondary,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                        }

                        // Quick Output Aspect Ratio Lock right beneath Templates
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState())
                                .padding(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "ASPECT",
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.textTertiary,
                            )
                            FrameAspect.entries.forEach { aspect ->
                                AtelierChip(
                                    label = aspect.label,
                                    selected = config.aspect == aspect,
                                    onClick = { config = config.copy(aspect = aspect) },
                                )
                            }
                        }

                        // Quick Paper Swatches
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = "PAPER",
                                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                color = tokens.textTertiary,
                            )
                            PaperSwatch.ALL.forEach { swatch ->
                                val selected = config.paper.id == swatch.id
                                Box(
                                    modifier = Modifier
                                        .size(28.dp)
                                        .clip(CircleShape)
                                        .background(Color(swatch.bgColor))
                                        .border(
                                            width = if (selected) 2.5.dp else 1.dp,
                                            color = if (selected) tokens.accent else tokens.borderDefault,
                                            shape = CircleShape,
                                        )
                                        .clickable { config = config.copy(paper = swatch) },
                                )
                            }
                        }
                    }

                    1 -> {
                        // Full Borders, Mat, Corners, Keyline & Drop Shadow Controls
                        Column(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                                    PaperSwatch.ALL.forEach { swatch ->
                                        val selected = config.paper.id == swatch.id
                                        Box(
                                            modifier = Modifier
                                                .size(26.dp)
                                                .clip(CircleShape)
                                                .background(Color(swatch.bgColor))
                                                .border(
                                                    width = if (selected) 2.2.dp else 1.dp,
                                                    color = if (selected) tokens.accent else tokens.borderDefault,
                                                    shape = CircleShape,
                                                )
                                                .clickable { config = config.copy(paper = swatch) },
                                        )
                                    }
                                }
                                TextButton(
                                    onClick = {
                                        config = config.copy(
                                            paddingScale = 1.0f,
                                            bottomChinScale = 1.0f,
                                            photoCornerRadius = 0f,
                                            innerBorderWidth = 0f,
                                            shadowStrength = 24f,
                                        )
                                    },
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                                ) {
                                    Text("Reset", style = MaterialTheme.typography.labelSmall, color = tokens.accent)
                                }
                            }

                            AtelierSliderRow(
                                label = "Border Width",
                                valueText = "${(config.paddingScale * 100f).roundToInt()}%",
                                value = config.paddingScale,
                                valueRange = 0f..2.0f,
                                onValueChange = { config = config.copy(paddingScale = it) },
                            )
                            AtelierSliderRow(
                                label = "Bottom Chin",
                                valueText = "${(config.bottomChinScale * 100f).roundToInt()}%",
                                value = config.bottomChinScale,
                                valueRange = 0.2f..2.0f,
                                onValueChange = { config = config.copy(bottomChinScale = it) },
                            )
                            AtelierSliderRow(
                                label = "Photo Corners",
                                valueText = "${config.photoCornerRadius.roundToInt()} px",
                                value = config.photoCornerRadius,
                                valueRange = 0f..48f,
                                onValueChange = { config = config.copy(photoCornerRadius = it) },
                            )
                            AtelierSliderRow(
                                label = "Inner Keyline",
                                valueText = "${config.innerBorderWidth.roundToInt()} px",
                                value = config.innerBorderWidth,
                                valueRange = 0f..12f,
                                onValueChange = { config = config.copy(innerBorderWidth = it) },
                            )
                            AtelierSliderRow(
                                label = "Drop Shadow",
                                valueText = "${config.shadowStrength.roundToInt()}%",
                                value = config.shadowStrength,
                                valueRange = 0f..100f,
                                onValueChange = { config = config.copy(shadowStrength = it) },
                            )
                        }
                    }

                    2 -> {
                        // EXIF & Editorial Typography Controls
                        Column(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(7.dp),
                            ) {
                                AtelierChip("Camera", config.showCamera) {
                                    config = config.copy(showCamera = !config.showCamera)
                                }
                                AtelierChip("Exposure", config.showExposure) {
                                    config = config.copy(showExposure = !config.showExposure)
                                }
                                AtelierChip("Date", config.showDate) {
                                    config = config.copy(showDate = !config.showDate)
                                }
                                AtelierChip("Brand Dot", config.showBrandBadge) {
                                    config = config.copy(showBrandBadge = !config.showBrandBadge)
                                }
                            }

                            AtelierSliderRow(
                                label = "EXIF Font Size",
                                valueText = "${(config.exifFontScale * 100f).roundToInt()}%",
                                value = config.exifFontScale,
                                valueRange = 0.7f..1.5f,
                                onValueChange = { config = config.copy(exifFontScale = it) },
                            )

                            OutlinedTextField(
                                value = config.customCaption,
                                onValueChange = { config = config.copy(customCaption = it.take(64)) },
                                label = { Text("Custom title / gallery caption") },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                OutlinedTextField(
                                    value = config.customCameraLabel,
                                    onValueChange = { config = config.copy(customCameraLabel = it.take(32)) },
                                    label = { Text("Camera override") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                                OutlinedTextField(
                                    value = config.customSpecsLabel,
                                    onValueChange = { config = config.copy(customSpecsLabel = it.take(40)) },
                                    label = { Text("Specs override") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                            }
                        }
                    }

                    else -> {
                        // Full Watermark & Signature Styling Studio
                        val activeWm = config.watermarks.firstOrNull { it.id == activeWatermarkId }
                            ?: config.watermarks.lastOrNull()

                        fun updateActiveWm(transform: (WatermarkLayer) -> WatermarkLayer) {
                            val targetId = activeWm?.id ?: return
                            config = config.copy(
                                watermarks = config.watermarks.map { if (it.id == targetId) transform(it) else it },
                            )
                        }

                        Column(
                            modifier = Modifier.padding(horizontal = 16.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                OutlinedTextField(
                                    value = watermarkInput,
                                    onValueChange = { watermarkInput = it.take(36) },
                                    label = { Text("Watermark text") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                                IconButton(
                                    onClick = {
                                        if (watermarkInput.isNotBlank()) {
                                            val layer = WatermarkLayer(
                                                id = UUID.randomUUID().toString(),
                                                text = watermarkInput.trim(),
                                                fontStyle = "sans",
                                                inkMode = "auto",
                                                useDarkInk = config.paper.id in listOf("white", "cotton", "cream"),
                                            )
                                            activeWatermarkId = layer.id
                                            config = config.copy(watermarks = config.watermarks + layer)
                                        }
                                    },
                                ) {
                                    Icon(Icons.Rounded.Add, contentDescription = "Add watermark", tint = tokens.accent)
                                }
                                IconButton(onClick = { showSignaturePad = true }) {
                                    Icon(Icons.Rounded.Draw, contentDescription = "Handwritten signature", tint = tokens.accent)
                                }
                                if (config.watermarks.isNotEmpty()) {
                                    IconButton(onClick = {
                                        config = config.copy(watermarks = emptyList())
                                        activeWatermarkId = null
                                    }) {
                                        Icon(Icons.Rounded.DeleteOutline, contentDescription = "Clear watermarks", tint = tokens.danger)
                                    }
                                }
                            }

                            if (activeWm == null) {
                                Text(
                                    text = "Add text or draw a handwritten signature, then adjust size, opacity, font, ink, or drag directly on the print.",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = tokens.textSecondary,
                                )
                            } else {
                                // Active layers strip
                                if (config.watermarks.size > 1) {
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .horizontalScroll(rememberScrollState()),
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        config.watermarks.forEachIndexed { idx, layer ->
                                            val name = if (layer.isSignature) "Signature ${idx + 1}" else layer.text.take(14)
                                            AtelierChip(name, layer.id == activeWm.id) {
                                                activeWatermarkId = layer.id
                                            }
                                        }
                                    }
                                }

                                // Quick Position Anchor Presets
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = "POS",
                                        style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                                        color = tokens.textTertiary,
                                    )
                                    listOf(
                                        Triple("TL", 0.16f, 0.12f),
                                        Triple("Top", 0.50f, 0.10f),
                                        Triple("TR", 0.84f, 0.12f),
                                        Triple("Center", 0.50f, 0.50f),
                                        Triple("BL", 0.16f, 0.88f),
                                        Triple("Chin", 0.50f, 0.90f),
                                        Triple("BR", 0.84f, 0.88f),
                                    ).forEach { (lbl, px, py) ->
                                        AtelierChip(lbl, false) {
                                            updateActiveWm { it.copy(x = px, y = py) }
                                        }
                                    }
                                }

                                // Font Style & Ink Mode
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    if (!activeWm.isSignature) {
                                        listOf("sans" to "Sans", "serif" to "Serif", "script" to "Script", "mono" to "Mono").forEach { (key, lbl) ->
                                            AtelierChip(lbl, activeWm.resolvedFontStyle == key) {
                                                updateActiveWm { it.copy(fontStyle = key, isScript = key == "script") }
                                            }
                                        }
                                    }
                                    listOf("auto" to "Auto Ink", "dark" to "Dark", "light" to "Light", "accent" to "Gold").forEach { (key, lbl) ->
                                        AtelierChip(lbl, activeWm.inkMode == key) {
                                            updateActiveWm { it.copy(inkMode = key) }
                                        }
                                    }
                                }

                                AtelierSliderRow(
                                    label = "Size",
                                    valueText = "${(activeWm.scale * 100f).roundToInt()}%",
                                    value = activeWm.scale,
                                    valueRange = 0.4f..2.4f,
                                    onValueChange = { v -> updateActiveWm { it.copy(scale = v) } },
                                )
                                AtelierSliderRow(
                                    label = "Opacity",
                                    valueText = "${(activeWm.opacity * 100f).roundToInt()}%",
                                    value = activeWm.opacity,
                                    valueRange = 0.1f..1.0f,
                                    onValueChange = { v -> updateActiveWm { it.copy(opacity = v) } },
                                )
                                AtelierSliderRow(
                                    label = "Rotation",
                                    valueText = "${activeWm.rotationDeg.roundToInt()}°",
                                    value = activeWm.rotationDeg,
                                    valueRange = -45f..45f,
                                    onValueChange = { v -> updateActiveWm { it.copy(rotationDeg = v) } },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (showSignaturePad) {
        SignaturePadSheet(
            onSaveSignature = { strokes ->
                val layer = WatermarkLayer(
                    id = UUID.randomUUID().toString(),
                    signatureStrokes = strokes,
                    y = 0.87f,
                    useDarkInk = config.paper.id in listOf("white", "cotton", "cream"),
                )
                activeWatermarkId = layer.id
                config = config.copy(watermarks = config.watermarks + layer)
                showSignaturePad = false
            },
            onDismiss = { showSignaturePad = false },
        )
    }

    if (showPhotoPicker) {
        ModalBottomSheet(
            onDismissRequest = { showPhotoPicker = false },
            containerColor = tokens.bgElevated,
            contentColor = tokens.textPrimary,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("Select Photograph", style = MaterialTheme.typography.titleMedium)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    photos.take(36).forEach { p ->
                        AsyncImage(
                            model = p.uriString,
                            contentDescription = p.displayName,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier
                                .size(84.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .border(
                                    width = if (p.uriString == selectedUri) 2.dp else 0.dp,
                                    color = tokens.accent,
                                    shape = RoundedCornerShape(12.dp),
                                )
                                .clickable {
                                    selectedUri = p.uriString
                                    showPhotoPicker = false
                                },
                        )
                    }
                }
                Spacer(Modifier.height(8.dp))
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SignaturePadSheet(
    onSaveSignature: (List<SignatureStroke>) -> Unit,
    onDismiss: () -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    val strokes = remember { mutableStateListOf<List<Pair<Float, Float>>>() }
    var currentStroke by remember { mutableStateOf<List<Pair<Float, Float>>>(emptyList()) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = tokens.bgElevated,
        contentColor = tokens.textPrimary,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(horizontal = 20.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Handwritten Signature", style = MaterialTheme.typography.titleMedium)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(190.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(Color(0xFFF9F7F2))
                    .border(1.dp, tokens.borderDefault, RoundedCornerShape(18.dp))
                    .pointerInput(Unit) {
                        detectDragGestures(
                            onDragStart = { pos ->
                                currentStroke = listOf(
                                    (pos.x / size.width).coerceIn(0f, 1f) to (pos.y / size.height).coerceIn(0f, 1f),
                                )
                            },
                            onDrag = { change, _ ->
                                change.consume()
                                currentStroke = currentStroke + (
                                    (change.position.x / size.width).coerceIn(0f, 1f) to
                                        (change.position.y / size.height).coerceIn(0f, 1f)
                                    )
                            },
                            onDragEnd = {
                                if (currentStroke.size >= 2) strokes.add(currentStroke)
                                currentStroke = emptyList()
                            },
                            onDragCancel = { currentStroke = emptyList() },
                        )
                    },
            ) {
                Canvas(modifier = Modifier.matchParentSize()) {
                    val all = strokes + listOf(currentStroke)
                    all.forEach { pts ->
                        if (pts.size >= 2) {
                            val path = Path().apply {
                                pts.forEachIndexed { i, (nx, ny) ->
                                    val x = nx * size.width
                                    val y = ny * size.height
                                    if (i == 0) moveTo(x, y) else lineTo(x, y)
                                }
                            }
                            drawPath(
                                path = path,
                                color = Color(0xFF14171F),
                                style = Stroke(width = 4.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round),
                            )
                        }
                    }
                }
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedButton(
                    onClick = { strokes.clear(); currentStroke = emptyList() },
                    modifier = Modifier.weight(1f),
                    shape = RoundedCornerShape(14.dp),
                ) { Text("Clear") }
                Button(
                    enabled = strokes.isNotEmpty(),
                    onClick = { onSaveSignature(strokes.map { SignatureStroke(it) }) },
                    modifier = Modifier.weight(1.3f),
                    shape = RoundedCornerShape(14.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = tokens.accent, contentColor = tokens.accentOn),
                ) { Text("Apply Signature") }
            }
            Spacer(Modifier.height(10.dp))
        }
    }
}

@Composable
private fun AtelierChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(14.dp))
            .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
            .border(
                width = 1.dp,
                color = if (selected) tokens.accent else tokens.borderSubtle,
                shape = RoundedCornerShape(14.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 6.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = if (selected) tokens.accent else tokens.textSecondary,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
private fun AtelierSliderRow(
    label: String,
    valueText: String,
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    onValueChange: (Float) -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = tokens.textSecondary,
            )
            Text(
                text = valueText,
                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                color = tokens.textPrimary,
            )
        }
        Slider(
            value = value.coerceIn(valueRange.start, valueRange.endInclusive),
            onValueChange = onValueChange,
            valueRange = valueRange,
            colors = SliderDefaults.colors(
                thumbColor = tokens.accent,
                activeTrackColor = tokens.accent,
                inactiveTrackColor = tokens.borderDefault,
            ),
            modifier = Modifier
                .fillMaxWidth()
                .height(28.dp),
        )
    }
}
