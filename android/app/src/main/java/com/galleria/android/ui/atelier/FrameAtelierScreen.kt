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
import androidx.compose.foundation.layout.PaddingValues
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
import androidx.compose.runtime.rememberUpdatedState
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
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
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
import com.galleria.android.ui.darkroom.DialHapticEvent
import com.galleria.android.ui.darkroom.DialMath
import com.galleria.android.ui.darkroom.LocalTactileFeedbackConfig
import com.galleria.android.ui.darkroom.LocalTactileSoundEngine
import com.galleria.android.ui.darkroom.TactileHorizontalDial
import com.galleria.android.ui.darkroom.performDialHaptic
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaSerifFont
import com.galleria.android.ui.theme.LocalGalleriaTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.UUID
import kotlin.math.roundToInt

private data class FrameRenderRequest(
    val source: Bitmap,
    val exif: ExifInfo,
    val config: FrameConfig,
    val title: String,
    val draft: Boolean,
)

/** Retains the last framed print across top-tab switches so returning to Frame Atelier is instant. */
private object FrameAtelierSessionCache {
    var uri: String? = null
    var config: FrameConfig = FrameConfig()
    var sourceBitmap: Bitmap? = null
    var previewBitmap: Bitmap? = null
}

private enum class BorderDialParam(val label: String) {
    BORDER("Border"),
    CHIN("Chin"),
    CORNERS("Corners"),
    KEYLINE("Keyline"),
    SHADOW("Shadow"),
    GRAIN("Grain"),
}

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

    val resolvedInitialUri = initialPhotoUri ?: FrameAtelierSessionCache.uri ?: photos.firstOrNull()?.uriString
    var selectedUri by remember(initialPhotoUri, photos.isEmpty()) {
        mutableStateOf(resolvedInitialUri)
    }
    var config by remember { mutableStateOf(FrameAtelierSessionCache.config) }
    var activeDeckTab by remember { mutableIntStateOf(0) } // 0=Templates, 1=Borders, 2=EXIF, 3=Watermark
    var activeBorderParam by remember { mutableStateOf(BorderDialParam.BORDER) }
    var activeWatermarkId by remember { mutableStateOf<String?>(null) }
    var showSnapX by remember { mutableStateOf(false) }
    var showSnapY by remember { mutableStateOf(false) }
    var showSignaturePad by remember { mutableStateOf(false) }
    var showPhotoPicker by remember { mutableStateOf(false) }
    var sourceBitmap by remember {
        mutableStateOf(if (selectedUri == FrameAtelierSessionCache.uri) FrameAtelierSessionCache.sourceBitmap else null)
    }
    var previewBitmap by remember {
        mutableStateOf(if (selectedUri == FrameAtelierSessionCache.uri) FrameAtelierSessionCache.previewBitmap else null)
    }
    var watermarkInput by remember { mutableStateOf("© Galleria") }

    val activePhoto = remember(selectedUri, photos) {
        photos.firstOrNull { it.uriString == selectedUri }
    }
    val activeTitle = activePhoto?.displayName.orEmpty()
    val activeExif = selectedUri?.let { exifCache[it] } ?: ExifInfo()

    // Single-worker CONFLATED render pipeline: fast 580px drafts while scrubbing, crisp 1200px on settle
    val renderChannel = remember { Channel<FrameRenderRequest>(Channel.CONFLATED) }

    fun pushFrameRender(nextConfig: FrameConfig, draft: Boolean) {
        FrameAtelierSessionCache.config = nextConfig
        val bmp = sourceBitmap ?: return
        renderChannel.trySend(
            FrameRenderRequest(
                source = bmp,
                exif = activeExif,
                config = nextConfig,
                title = activeTitle,
                draft = draft,
            ),
        )
    }

    fun updateConfig(nextConfig: FrameConfig, draft: Boolean = false) {
        config = nextConfig
        pushFrameRender(nextConfig, draft = draft)
    }

    LaunchedEffect(Unit) {
        for (firstReq in renderChannel) {
            var req = firstReq
            if (!req.draft) {
                delay(36)
                renderChannel.tryReceive().getOrNull()?.let { newer -> req = newer }
            }
            val rendered = withContext(Dispatchers.Default) {
                FrameRenderer.renderFramedBitmap(
                    photo = req.source,
                    exif = req.exif,
                    config = req.config,
                    outputLongEdge = if (req.draft) 580 else 1200,
                    photoTitle = req.title,
                    draft = req.draft,
                )
            }
            previewBitmap = rendered
            FrameAtelierSessionCache.previewBitmap = rendered
        }
    }

    LaunchedEffect(selectedUri) {
        val uri = selectedUri ?: return@LaunchedEffect
        onRequestExif(uri)
        val cached = if (uri == FrameAtelierSessionCache.uri && FrameAtelierSessionCache.sourceBitmap != null) {
            FrameAtelierSessionCache.sourceBitmap
        } else {
            null
        }
        val decoded = cached ?: mediaRepo.decodeSampledBitmap(uri, 1440)
        sourceBitmap = decoded
        FrameAtelierSessionCache.uri = uri
        FrameAtelierSessionCache.sourceBitmap = decoded
        if (decoded != null) {
            renderChannel.trySend(
                FrameRenderRequest(
                    source = decoded,
                    exif = exifCache[uri] ?: ExifInfo(),
                    config = config,
                    title = activeTitle,
                    draft = false,
                ),
            )
        }
    }

    LaunchedEffect(activeExif, activeTitle) {
        val bmp = sourceBitmap ?: return@LaunchedEffect
        renderChannel.trySend(
            FrameRenderRequest(
                source = bmp,
                exif = activeExif,
                config = config,
                title = activeTitle,
                draft = false,
            ),
        )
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
                    text = "${config.template.label} · ${config.aspect.label}",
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
                                FrameRenderer.renderFramedBitmap(
                                    photo = bmp,
                                    exif = activeExif,
                                    config = config,
                                    outputLongEdge = 2400,
                                    photoTitle = activeTitle,
                                    draft = false,
                                )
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
                                    FrameRenderer.renderFramedBitmap(
                                        photo = bmp,
                                        exif = activeExif,
                                        config = config,
                                        outputLongEdge = 2400,
                                        photoTitle = activeTitle,
                                        draft = false,
                                    )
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
                        updateConfig(curConfig.copy(watermarks = updated), draft = true)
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
                    .then(
                        if (activeDeckTab == 1) Modifier else Modifier.verticalScroll(rememberScrollState()),
                    )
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
                                val defaultPaper = PaperSwatch.byId(tpl.defaultPaperId)
                                Column(
                                    modifier = Modifier
                                        .width(138.dp)
                                        .clip(RoundedCornerShape(14.dp))
                                        .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
                                        .border(
                                            width = if (selected) 1.5.dp else 1.dp,
                                            color = if (selected) tokens.accent else tokens.borderSubtle,
                                            shape = RoundedCornerShape(14.dp),
                                        )
                                        .clickable {
                                            performDialHaptic(view, DialHapticEvent.TICK)
                                            updateConfig(config.withTemplateDefaults(tpl), draft = false)
                                        }
                                        .padding(horizontal = 12.dp, vertical = 10.dp),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(
                                            text = tpl.label,
                                            style = MaterialTheme.typography.labelMedium,
                                            color = if (selected) tokens.accent else tokens.textPrimary,
                                            maxLines = 1,
                                            softWrap = false,
                                            overflow = TextOverflow.Ellipsis,
                                            modifier = Modifier.weight(1f),
                                        )
                                        Spacer(Modifier.width(6.dp))
                                        Box(
                                            modifier = Modifier
                                                .size(12.dp)
                                                .clip(CircleShape)
                                                .background(Color(defaultPaper.bgColor))
                                                .border(1.dp, tokens.borderDefault, CircleShape),
                                        )
                                    }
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
                                    onClick = { updateConfig(config.copy(aspect = aspect), draft = false) },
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
                                        .clickable { updateConfig(config.copy(paper = swatch), draft = false) },
                                )
                            }
                        }
                    }

                    1 -> {
                        // Desktop-parity Borders, Chin, Corners, Keyline, Shadow & Paper Grain
                        // powered by our 120fps Tactile Camera-Lens Ring Dial (zero vertical scroll conflict!)
                        Column(
                            modifier = Modifier.fillMaxWidth(),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Row(
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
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
                                                .clickable { updateConfig(config.copy(paper = swatch), draft = false) },
                                        )
                                    }
                                }
                                TextButton(
                                    onClick = {
                                        performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
                                        updateConfig(config.resetBorderStyling(), draft = false)
                                    },
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                                ) {
                                    Text("Reset", style = MaterialTheme.typography.labelSmall, color = tokens.accent)
                                }
                            }

                            // 6 Desktop-Parity Border Parameters at a glance
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.spacedBy(7.dp),
                            ) {
                                BorderDialParam.entries.forEach { param ->
                                    val selected = activeBorderParam == param
                                    val valueBadge = when (param) {
                                        BorderDialParam.BORDER -> "${config.borderWidth.roundToInt()}"
                                        BorderDialParam.CHIN -> "${config.bottomChinExtra.roundToInt()}"
                                        BorderDialParam.CORNERS -> "${config.photoCornerRadius.roundToInt()}px"
                                        BorderDialParam.KEYLINE -> String.format(java.util.Locale.US, "%.1f", config.innerBorderWidth)
                                        BorderDialParam.SHADOW -> "${config.shadowStrength.roundToInt()}%"
                                        BorderDialParam.GRAIN -> "${config.paperGrain.roundToInt()}%"
                                    }
                                    Row(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(14.dp))
                                            .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
                                            .border(
                                                width = if (selected) 1.2.dp else 1.dp,
                                                color = if (selected) tokens.accent else tokens.borderSubtle,
                                                shape = RoundedCornerShape(14.dp),
                                            )
                                            .clickable { activeBorderParam = param }
                                            .padding(horizontal = 10.dp, vertical = 6.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                                    ) {
                                        Text(
                                            text = param.label,
                                            style = MaterialTheme.typography.labelSmall.copy(
                                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                            ),
                                            color = if (selected) tokens.accent else tokens.textSecondary,
                                            maxLines = 1,
                                            softWrap = false,
                                        )
                                        Text(
                                            text = valueBadge,
                                            style = MaterialTheme.typography.labelSmall.copy(
                                                fontFamily = GalleriaMonoFont,
                                                fontSize = 10.sp,
                                            ),
                                            color = if (selected) tokens.accent else tokens.textTertiary,
                                            maxLines = 1,
                                            softWrap = false,
                                        )
                                    }
                                }
                            }

                            // 120fps Camera-Lens Precision Ring Dial for the active Border Parameter
                            when (activeBorderParam) {
                                BorderDialParam.BORDER -> TactileHorizontalDial(
                                    label = "Border Width",
                                    value = config.borderWidth,
                                    min = 0f,
                                    max = 100f,
                                    defaultValue = config.template.defaultBorderWidth,
                                    totalTicks = 50,
                                    majorTickEvery = 5,
                                    valueFormatter = { "${it.roundToInt()}" },
                                    onValueChange = { v -> updateConfig(config.copy(borderWidth = v), draft = true) },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                    tokens = tokens,
                                    compactHeader = true,
                                )
                                BorderDialParam.CHIN -> TactileHorizontalDial(
                                    label = "Bottom Chin",
                                    value = config.bottomChinExtra,
                                    min = 0f,
                                    max = 100f,
                                    defaultValue = config.template.defaultBottomChin,
                                    totalTicks = 50,
                                    majorTickEvery = 5,
                                    valueFormatter = { "${it.roundToInt()}" },
                                    onValueChange = { v -> updateConfig(config.copy(bottomChinExtra = v), draft = true) },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                    tokens = tokens,
                                    compactHeader = true,
                                )
                                BorderDialParam.CORNERS -> TactileHorizontalDial(
                                    label = "Photo Corners",
                                    value = config.photoCornerRadius,
                                    min = 0f,
                                    max = 40f,
                                    defaultValue = 0f,
                                    totalTicks = 40,
                                    majorTickEvery = 5,
                                    valueFormatter = { "${it.roundToInt()} px" },
                                    onValueChange = { v -> updateConfig(config.copy(photoCornerRadius = v), draft = true) },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                    tokens = tokens,
                                    compactHeader = true,
                                )
                                BorderDialParam.KEYLINE -> TactileHorizontalDial(
                                    label = "Inner Keyline",
                                    value = config.innerBorderWidth,
                                    min = 0f,
                                    max = 10f,
                                    defaultValue = 0f,
                                    totalTicks = 20,
                                    majorTickEvery = 5,
                                    valueFormatter = { String.format(java.util.Locale.US, "%.1f px", it) },
                                    onValueChange = { v -> updateConfig(config.copy(innerBorderWidth = v), draft = true) },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                    tokens = tokens,
                                    compactHeader = true,
                                )
                                BorderDialParam.SHADOW -> TactileHorizontalDial(
                                    label = "Print Drop Shadow",
                                    value = config.shadowStrength,
                                    min = 0f,
                                    max = 100f,
                                    defaultValue = 28f,
                                    totalTicks = 50,
                                    majorTickEvery = 5,
                                    valueFormatter = { "${it.roundToInt()}%" },
                                    onValueChange = { v -> updateConfig(config.copy(shadowStrength = v), draft = true) },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                    tokens = tokens,
                                    compactHeader = true,
                                )
                                BorderDialParam.GRAIN -> TactileHorizontalDial(
                                    label = "Paper Cotton Grain",
                                    value = config.paperGrain,
                                    min = 0f,
                                    max = 100f,
                                    defaultValue = 14f,
                                    totalTicks = 50,
                                    majorTickEvery = 5,
                                    valueFormatter = { "${it.roundToInt()}%" },
                                    onValueChange = { v -> updateConfig(config.copy(paperGrain = v), draft = true) },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                    tokens = tokens,
                                    compactHeader = true,
                                )
                            }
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
                                    updateConfig(config.copy(showCamera = !config.showCamera), draft = false)
                                }
                                AtelierChip("Exposure", config.showExposure) {
                                    updateConfig(config.copy(showExposure = !config.showExposure), draft = false)
                                }
                                AtelierChip("Date", config.showDate) {
                                    updateConfig(config.copy(showDate = !config.showDate), draft = false)
                                }
                                AtelierChip("Brand Dot", config.showBrandBadge) {
                                    updateConfig(config.copy(showBrandBadge = !config.showBrandBadge), draft = false)
                                }
                            }

                            AtelierSliderRow(
                                label = "EXIF Font Size",
                                valueText = "${(config.exifFontScale * 100f).roundToInt()}%",
                                value = config.exifFontScale,
                                valueRange = 0.7f..1.5f,
                                onValueChange = { updateConfig(config.copy(exifFontScale = it), draft = true) },
                                onValueChangeFinished = { pushFrameRender(config, draft = false) },
                            )

                            OutlinedTextField(
                                value = config.customCaption,
                                onValueChange = { updateConfig(config.copy(customCaption = it.take(64)), draft = false) },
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
                                    onValueChange = { updateConfig(config.copy(customCameraLabel = it.take(32)), draft = false) },
                                    label = { Text("Camera override") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                )
                                OutlinedTextField(
                                    value = config.customSpecsLabel,
                                    onValueChange = { updateConfig(config.copy(customSpecsLabel = it.take(40)), draft = false) },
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

                        fun updateActiveWm(draft: Boolean = false, transform: (WatermarkLayer) -> WatermarkLayer) {
                            val targetId = activeWm?.id ?: return
                            updateConfig(
                                config.copy(
                                    watermarks = config.watermarks.map { if (it.id == targetId) transform(it) else it },
                                ),
                                draft = draft,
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
                                            updateConfig(config.copy(watermarks = config.watermarks + layer), draft = false)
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
                                        activeWatermarkId = null
                                        updateConfig(config.copy(watermarks = emptyList()), draft = false)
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
                                            updateActiveWm(draft = false) { it.copy(x = px, y = py) }
                                        }
                                    }
                                }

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
                                                updateActiveWm(draft = false) { it.copy(fontStyle = key, isScript = key == "script") }
                                            }
                                        }
                                    }
                                    listOf("auto" to "Auto Ink", "dark" to "Dark", "light" to "Light", "accent" to "Gold").forEach { (key, lbl) ->
                                        AtelierChip(lbl, activeWm.inkMode == key) {
                                            updateActiveWm(draft = false) { it.copy(inkMode = key) }
                                        }
                                    }
                                }

                                AtelierSliderRow(
                                    label = "Size",
                                    valueText = "${(activeWm.scale * 100f).roundToInt()}%",
                                    value = activeWm.scale,
                                    valueRange = 0.4f..2.4f,
                                    onValueChange = { v -> updateActiveWm(draft = true) { it.copy(scale = v) } },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                )
                                AtelierSliderRow(
                                    label = "Opacity",
                                    valueText = "${(activeWm.opacity * 100f).roundToInt()}%",
                                    value = activeWm.opacity,
                                    valueRange = 0.1f..1.0f,
                                    onValueChange = { v -> updateActiveWm(draft = true) { it.copy(opacity = v) } },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
                                )
                                AtelierSliderRow(
                                    label = "Rotation",
                                    valueText = "${activeWm.rotationDeg.roundToInt()}°",
                                    value = activeWm.rotationDeg,
                                    valueRange = -45f..45f,
                                    onValueChange = { v -> updateActiveWm(draft = true) { it.copy(rotationDeg = v) } },
                                    onValueChangeFinished = { pushFrameRender(config, draft = false) },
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
                updateConfig(config.copy(watermarks = config.watermarks + layer), draft = false)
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
    onValueChangeFinished: () -> Unit = {},
) {
    val tokens = LocalGalleriaTokens.current
    val view = LocalView.current
    val feedback = LocalTactileFeedbackConfig.current
    val soundEngine = LocalTactileSoundEngine.current
    var lastTick by remember(label) {
        mutableIntStateOf(DialMath.tickIndexForValue(value, valueRange.start, valueRange.endInclusive, 32))
    }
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
            onValueChange = { next ->
                val tick = DialMath.tickIndexForValue(next, valueRange.start, valueRange.endInclusive, 32)
                if (tick != lastTick) {
                    lastTick = tick
                    performDialHaptic(view, DialHapticEvent.TICK, enabled = feedback.hapticsEnabled)
                    soundEngine?.play(DialHapticEvent.TICK, speedNorm = 0.2f, enabled = feedback.soundEnabled)
                }
                onValueChange(next)
            },
            onValueChangeFinished = onValueChangeFinished,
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
