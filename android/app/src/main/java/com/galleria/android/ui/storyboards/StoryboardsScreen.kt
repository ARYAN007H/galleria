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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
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
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.engine.FrameRenderer
import com.galleria.android.engine.PaperSwatch
import com.galleria.android.engine.SlotCropOffset
import com.galleria.android.engine.StoryboardRenderer
import com.galleria.android.engine.StoryboardTemplate
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaSerifFont
import com.galleria.android.ui.theme.LocalGalleriaTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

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
    var slotUris by remember(photos, template) {
        mutableStateOf(
            List(template.slotCount) { idx -> photos.getOrNull(idx)?.uriString },
        )
    }
    var pickingSlot by remember { mutableIntStateOf(-1) }
    var previewBitmap by remember { mutableStateOf<Bitmap?>(null) }

    LaunchedEffect(template, slotUris, paper, colophonTitle, colophonSubtitle) {
        val bitmaps = slotUris.map { uri ->
            if (uri != null) mediaRepo.decodeSampledBitmap(uri, 720) else null
        }
        previewBitmap = withContext(Dispatchers.Default) {
            StoryboardRenderer.renderSpread(
                template = template,
                slotBitmaps = bitmaps,
                slotOffsets = emptyMap<Int, SlotCropOffset>(),
                paper = paper,
                colophonTitle = colophonTitle,
                colophonSubtitle = colophonSubtitle,
                scaleFactor = 0.45f,
            )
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

        // Thumb-first Storyboard Deck
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .background(tokens.bgElevated)
                .border(1.dp, tokens.borderSubtle, RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .padding(vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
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
                        Text(item.label, style = MaterialTheme.typography.labelMedium, color = if (selected) tokens.accent else tokens.textPrimary)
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
                                .size(48.dp)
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
                    PaperSwatch.ALL.take(4).forEach { sw ->
                        Box(
                            modifier = Modifier
                                .size(26.dp)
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

            // Editorial Colophon caption
            OutlinedTextField(
                value = colophonTitle,
                onValueChange = { colophonTitle = it.take(54) },
                label = { Text("Editorial title") },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
            )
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
