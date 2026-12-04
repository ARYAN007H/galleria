package com.galleria.android.ui.storyboards

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import androidx.compose.ui.platform.LocalView
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.engine.FrameRenderer
import com.galleria.android.engine.PaperSwatch
import com.galleria.android.engine.SlotCropOffset
import com.galleria.android.engine.StoryboardRenderer
import com.galleria.android.engine.StoryboardTemplate
import com.galleria.android.ui.darkroom.DialHapticEvent
import com.galleria.android.ui.darkroom.DialMath
import com.galleria.android.ui.darkroom.LocalTactileFeedbackConfig
import com.galleria.android.ui.darkroom.LocalTactileSoundEngine
import com.galleria.android.ui.darkroom.performDialHaptic
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaSerifFont
import com.galleria.android.ui.theme.LocalGalleriaTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private data class StoryboardRenderRequest(
    val template: StoryboardTemplate,
    val bitmaps: List<Bitmap?>,
    val paper: PaperSwatch,
    val title: String,
    val subtitle: String,
    val marginFrac: Float,
    val gutterFrac: Float,
    val cornerRadius: Float,
    val draft: Boolean,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StoryboardsScreen(
    photos: List<PhotoItem>,
    mediaRepo: MediaStoreRepository,
    onStatusMessage: (String) -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    val scope = rememberCoroutineScope()

    var template by remember { mutableStateOf(StoryboardTemplate.EDITORIAL_ZINE) }
    var paper by remember { mutableStateOf(PaperSwatch.ALL[1]) } // Warm Cotton default
    var colophonTitle by remember { mutableStateOf("Issue 01 — Field Notes") }
    var colophonSubtitle by remember { mutableStateOf("GALLERIA ARCHIVE") }
    var marginFrac by remember { mutableFloatStateOf(0.045f) }
    var gutterFrac by remember { mutableFloatStateOf(0.018f) }
    var cornerRadius by remember { mutableFloatStateOf(0f) }
    var activeDeckTab by remember { mutableIntStateOf(0) } // 0 = Layout & Slots, 1 = Borders & Text
    var slotUris by remember(photos, template) {
        mutableStateOf(
            List(template.slotCount) { idx -> photos.getOrNull(idx)?.uriString },
        )
    }
    var pickingSlot by remember { mutableIntStateOf(-1) }
    var decodedBitmaps by remember { mutableStateOf<List<Bitmap?>>(emptyList()) }
    var previewBitmap by remember { mutableStateOf<Bitmap?>(null) }

    val renderChannel = remember { Channel<StoryboardRenderRequest>(Channel.CONFLATED) }

    DisposableEffect(Unit) {
        onDispose { renderChannel.close() }
    }

    // Decode slot photos ONLY when slotUris actually change — never on border/text/paper tweaks!
    LaunchedEffect(slotUris) {
        decodedBitmaps = slotUris.map { uri ->
            if (uri != null) mediaRepo.decodeSampledBitmap(uri, 720) else null
        }
    }

    LaunchedEffect(Unit) {
        for (firstReq in renderChannel) {
            var req = firstReq
            if (!req.draft) {
                delay(32)
                renderChannel.tryReceive().getOrNull()?.let { newer -> req = newer }
            }
            previewBitmap = withContext(Dispatchers.Default) {
                StoryboardRenderer.renderSpread(
                    template = req.template,
                    slotBitmaps = req.bitmaps,
                    slotOffsets = emptyMap<Int, SlotCropOffset>(),
                    paper = req.paper,
                    colophonTitle = req.title,
                    colophonSubtitle = req.subtitle,
                    scaleFactor = if (req.draft) 0.34f else 0.50f,
                    marginFrac = req.marginFrac,
                    gutterFrac = req.gutterFrac,
                    cornerRadius = req.cornerRadius,
                )
            }
        }
    }

    LaunchedEffect(template, decodedBitmaps, paper, colophonTitle, colophonSubtitle, marginFrac, gutterFrac, cornerRadius) {
        if (decodedBitmaps.isEmpty() && slotUris.any { it != null }) return@LaunchedEffect
        renderChannel.trySend(
            StoryboardRenderRequest(
                template = template,
                bitmaps = decodedBitmaps,
                paper = paper,
                title = colophonTitle,
                subtitle = colophonSubtitle,
                marginFrac = marginFrac,
                gutterFrac = gutterFrac,
                cornerRadius = cornerRadius,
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
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Storyboards",
                    style = MaterialTheme.typography.headlineSmall.copy(fontFamily = GalleriaSerifFont),
                    color = tokens.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = template.label,
                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                    color = tokens.textSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                IconButton(
                    enabled = slotUris.size >= 2,
                    onClick = { slotUris = slotUris.shuffled() },
                ) {
                    Icon(Icons.Rounded.Shuffle, contentDescription = "Swap photo order", tint = tokens.textPrimary)
                }
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(18.dp))
                        .background(tokens.accent)
                        .clickable(enabled = slotUris.any { it != null }) {
                            scope.launch {
                                val hiBitmaps = slotUris.map { uri ->
                                    if (uri != null) mediaRepo.decodeSampledBitmap(uri, 1800) else null
                                }
                                val spread = withContext(Dispatchers.Default) {
                                    StoryboardRenderer.renderSpread(
                                        template = template,
                                        slotBitmaps = hiBitmaps,
                                        slotOffsets = emptyMap(),
                                        paper = paper,
                                        colophonTitle = colophonTitle,
                                        colophonSubtitle = colophonSubtitle,
                                        scaleFactor = 1f,
                                        marginFrac = marginFrac,
                                        gutterFrac = gutterFrac,
                                        cornerRadius = cornerRadius,
                                    )
                                }
                                if (template.carouselSlices > 1) {
                                    val slides = withContext(Dispatchers.Default) {
                                        StoryboardRenderer.sliceCarouselSlides(spread, template.carouselSlices)
                                    }
                                    val stamp = System.currentTimeMillis()
                                    var savedCount = 0
                                    slides.forEachIndexed { idx, bytes ->
                                        val uri = mediaRepo.saveImageToGallery(
                                            bytes = bytes,
                                            displayName = "galleria_carousel_${stamp}_slide${idx + 1}.jpg",
                                        )
                                        if (uri != null) savedCount++
                                    }
                                    onStatusMessage("Exported $savedCount seamless 4:5 carousel slides")
                                } else {
                                    val bytes = withContext(Dispatchers.Default) { FrameRenderer.encodeJpeg(spread, 95) }
                                    val saved = mediaRepo.saveImageToGallery(
                                        bytes = bytes,
                                        displayName = "galleria_storyboard_${System.currentTimeMillis()}.jpg",
                                    )
                                    onStatusMessage(if (saved != null) "Storyboard saved to Pictures/Galleria" else "Export failed")
                                }
                            }
                        }
                        .padding(horizontal = 14.dp, vertical = 8.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Icon(Icons.Rounded.SaveAlt, contentDescription = null, tint = tokens.accentOn, modifier = Modifier.size(16.dp))
                        Text(
                            text = if (template.carouselSlices > 1) "Slice 3×" else "Export",
                            style = MaterialTheme.typography.labelMedium,
                            color = tokens.accentOn,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
            }
        }

        // Live Spread Canvas
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            contentAlignment = Alignment.Center,
        ) {
            if (previewBitmap != null) {
                Image(
                    bitmap = previewBitmap!!.asImageBitmap(),
                    contentDescription = template.label,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier
                        .fillMaxSize()
                        .clip(RoundedCornerShape(10.dp)),
                )
            }
        }

        // Thumb-first Storyboard Deck (Layout & Slots | Borders & Text)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .background(tokens.bgElevated)
                .border(1.dp, tokens.borderSubtle, RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .padding(top = 12.dp, bottom = 8.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf("Layout & Slots", "Borders & Text").forEachIndexed { idx, label ->
                    val sel = activeDeckTab == idx
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(34.dp)
                            .clip(RoundedCornerShape(17.dp))
                            .background(if (sel) tokens.accentSubtle else tokens.bgSurface)
                            .border(
                                width = if (sel) 1.dp else 0.dp,
                                color = if (sel) tokens.accent else Color.Transparent,
                                shape = RoundedCornerShape(17.dp),
                            )
                            .clickable { activeDeckTab = idx },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelSmall,
                            color = if (sel) tokens.accent else tokens.textSecondary,
                            maxLines = 1,
                            softWrap = false,
                        )
                    }
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(198.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (activeDeckTab == 0) {
                    // Template selector
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                            .padding(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        StoryboardTemplate.entries.forEach { item ->
                            val selected = item == template
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(16.dp))
                                    .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
                                    .border(
                                        width = if (selected) 1.5.dp else 1.dp,
                                        color = if (selected) tokens.accent else tokens.borderSubtle,
                                        shape = RoundedCornerShape(16.dp),
                                    )
                                    .clickable { template = item }
                                    .padding(horizontal = 12.dp, vertical = 8.dp),
                            ) {
                                Text(
                                    text = item.label,
                                    style = MaterialTheme.typography.labelMedium,
                                    color = if (selected) tokens.accent else tokens.textPrimary,
                                    maxLines = 1,
                                    softWrap = false,
                                )
                            }
                        }
                    }

                    // Slot assignment strip + Paper swatches
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            slotUris.forEachIndexed { idx, uri ->
                                Box(
                                    modifier = Modifier
                                        .size(50.dp)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(tokens.bgSurface)
                                        .border(1.dp, tokens.borderDefault, RoundedCornerShape(10.dp))
                                        .clickable { pickingSlot = idx },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (uri != null) {
                                        AsyncImage(
                                            model = uri,
                                            contentDescription = "Slot ${idx + 1}",
                                            contentScale = ContentScale.Crop,
                                            modifier = Modifier.fillMaxSize(),
                                        )
                                    } else {
                                        Text("+${idx + 1}", style = MaterialTheme.typography.labelSmall, color = tokens.textSecondary)
                                    }
                                }
                            }
                        }

                        Spacer(Modifier.width(10.dp))

                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            PaperSwatch.ALL.forEach { sw ->
                                Box(
                                    modifier = Modifier
                                        .size(24.dp)
                                        .clip(CircleShape)
                                        .background(Color(sw.bgColor))
                                        .border(
                                            width = if (paper.id == sw.id) 2.dp else 1.dp,
                                            color = if (paper.id == sw.id) tokens.accent else tokens.borderDefault,
                                            shape = CircleShape,
                                        )
                                        .clickable { paper = sw },
                                )
                            }
                        }
                    }

                    OutlinedTextField(
                        value = colophonTitle,
                        onValueChange = { colophonTitle = it.take(54) },
                        label = { Text("Editorial title") },
                        singleLine = true,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp),
                    )
                } else {
                    Column(
                        modifier = Modifier.padding(horizontal = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        StoryboardSliderRow(
                            label = "Outer Border",
                            valueText = String.format(java.util.Locale.US, "%.1f%%", marginFrac * 100f),
                            value = marginFrac,
                            valueRange = 0f..0.12f,
                            onValueChange = { marginFrac = it },
                        )
                        StoryboardSliderRow(
                            label = "Gutter Gap",
                            valueText = String.format(java.util.Locale.US, "%.1f%%", gutterFrac * 100f),
                            value = gutterFrac,
                            valueRange = 0f..0.05f,
                            onValueChange = { gutterFrac = it },
                        )
                        StoryboardSliderRow(
                            label = "Photo Corners",
                            valueText = "${cornerRadius.toInt()} px",
                            value = cornerRadius,
                            valueRange = 0f..40f,
                            onValueChange = { cornerRadius = it },
                        )
                        OutlinedTextField(
                            value = colophonSubtitle,
                            onValueChange = { colophonSubtitle = it.take(40) },
                            label = { Text("Edition / Subtitle") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }
    }

    if (pickingSlot >= 0) {
        ModalBottomSheet(
            onDismissRequest = { pickingSlot = -1 },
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
                Text("Choose photo for Slot ${pickingSlot + 1}", style = MaterialTheme.typography.titleMedium)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    photos.take(40).forEach { p ->
                        AsyncImage(
                            model = p.uriString,
                            contentDescription = p.displayName,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier
                                .size(82.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .clickable {
                                    val updated = slotUris.toMutableList()
                                    if (pickingSlot in updated.indices) updated[pickingSlot] = p.uriString
                                    slotUris = updated
                                    pickingSlot = -1
                                },
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
            }
        }
    }
}

@Composable
private fun StoryboardSliderRow(
    label: String,
    valueText: String,
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    onValueChange: (Float) -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    val view = LocalView.current
    val feedback = LocalTactileFeedbackConfig.current
    val soundEngine = LocalTactileSoundEngine.current
    var lastTick by remember(label) {
        mutableIntStateOf(DialMath.tickIndexForValue(value, valueRange.start, valueRange.endInclusive, 28))
    }
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(text = label, style = MaterialTheme.typography.labelSmall, color = tokens.textSecondary)
            Text(
                text = valueText,
                style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                color = tokens.textPrimary,
            )
        }
        Slider(
            value = value.coerceIn(valueRange.start, valueRange.endInclusive),
            onValueChange = { next ->
                val tick = DialMath.tickIndexForValue(next, valueRange.start, valueRange.endInclusive, 28)
                if (tick != lastTick) {
                    lastTick = tick
                    performDialHaptic(view, DialHapticEvent.TICK, enabled = feedback.hapticsEnabled)
                    soundEngine?.play(DialHapticEvent.TICK, speedNorm = 0.2f, enabled = feedback.soundEnabled)
                }
                onValueChange(next)
            },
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
