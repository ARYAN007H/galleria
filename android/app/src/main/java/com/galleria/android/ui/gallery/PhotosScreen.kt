package com.galleria.android.ui.gallery

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Collections
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import coil.request.ImageRequest
import coil.size.Size
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.data.model.PhotoMeta
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaSerifFont
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.viewmodel.LibraryFilter
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun PhotosScreen(
    hasPermission: Boolean,
    isLibraryLoaded: Boolean,
    photos: List<PhotoItem>,
    metaMap: Map<String, PhotoMeta>,
    activeFilter: LibraryFilter,
    searchQuery: String,
    gridColumns: Int,
    selectedUris: Set<String>,
    hasCopiedRecipe: Boolean,
    onRequestPermission: () -> Unit,
    onSearchQueryChange: (String) -> Unit,
    onGridColumnsChange: (Int) -> Unit,
    onOpenAlbumsSheet: () -> Unit,
    onOpenSettings: () -> Unit,
    onOpenPhoto: (PhotoItem) -> Unit,
    onToggleSelect: (String) -> Unit,
    onClearSelection: () -> Unit,
    onFavoriteSelection: () -> Unit,
    onPasteRecipeToSelection: () -> Unit,
    onAddSelectionToAlbum: () -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    val haptic = LocalHapticFeedback.current
    val gridState = rememberLazyGridState()
    val scope = rememberCoroutineScope()
    var searchExpanded by remember { mutableStateOf(false) }
    var isScrubbing by remember { mutableStateOf(false) }
    var scrubFraction by remember { mutableFloatStateOf(0f) }
    var scrubberHeightPx by remember { mutableFloatStateOf(1f) }
    val selectionMode = selectedUris.isNotEmpty()

    val currentDateLabel by remember(photos, gridState) {
        derivedStateOf {
            val idx = gridState.firstVisibleItemIndex.coerceIn(0, (photos.size - 1).coerceAtLeast(0))
            photos.getOrNull(idx)?.monthYearLabel.orEmpty()
        }
    }

    val scrollFraction by remember(photos, gridState) {
        derivedStateOf {
            if (photos.size <= gridColumns * 3) 0f
            else (gridState.firstVisibleItemIndex.toFloat() / (photos.size - 1).coerceAtLeast(1)).coerceIn(0f, 1f)
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bgBase),
    ) {
        if (!hasPermission) {
            PermissionWelcomeCard(onRequestPermission = onRequestPermission)
        } else if (photos.isEmpty() && !isLibraryLoaded) {
            // Silent neutral canvas while MediaStore delivers the initial snapshot (zero empty flash)
            Box(modifier = Modifier.fillMaxSize().background(tokens.bgBase))
        } else if (photos.isEmpty()) {
            EmptyLibraryState(
                filterLabel = filterDisplayName(activeFilter),
                hasSearch = searchQuery.isNotBlank(),
                onClearSearch = { onSearchQueryChange("") },
            )
        } else {
            val topInset = WindowInsets.statusBars
                .asPaddingValues()
                .calculateTopPadding()
            val bottomInset = WindowInsets.navigationBars
                .asPaddingValues()
                .calculateBottomPadding()
            val tileGap = when {
                gridColumns <= 2 -> 4.dp
                gridColumns == 3 -> 3.dp
                else -> 2.dp
            }
            var accumulatedZoom by remember { mutableFloatStateOf(1f) }
            LazyVerticalGrid(
                columns = GridCells.Fixed(gridColumns.coerceIn(2, 5)),
                state = gridState,
                contentPadding = PaddingValues(
                    top = topInset + 76.dp,
                    bottom = bottomInset + 96.dp,
                    start = tileGap,
                    end = tileGap,
                ),
                horizontalArrangement = Arrangement.spacedBy(tileGap),
                verticalArrangement = Arrangement.spacedBy(tileGap),
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(gridColumns) {
                        awaitEachGesture {
                            awaitFirstDown(requireUnconsumed = false)
                            accumulatedZoom = 1f
                            do {
                                val event = awaitPointerEvent()
                                if (event.changes.count { it.pressed } >= 2) {
                                    val zoom = event.calculateZoom()
                                    if (zoom != 1f) {
                                        accumulatedZoom *= zoom
                                        if (accumulatedZoom > 1.28f && gridColumns > 2) {
                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                            onGridColumnsChange(gridColumns - 1)
                                            accumulatedZoom = 1f
                                        } else if (accumulatedZoom < 0.78f && gridColumns < 5) {
                                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                            onGridColumnsChange(gridColumns + 1)
                                            accumulatedZoom = 1f
                                        }
                                    }
                                }
                            } while (event.changes.any { it.pressed })
                        }
                    },
            ) {
                items(
                    items = photos,
                    key = { it.id },
                    contentType = { "photo_tile" },
                ) { photo ->
                    val meta = metaMap[photo.uriString]
                    val isSelected = photo.uriString in selectedUris
                    PhotoGridTile(
                        photo = photo,
                        isFavorite = meta?.isFavorite == true,
                        hasEdits = meta?.hasEdits == true,
                        selectionMode = selectionMode,
                        isSelected = isSelected,
                        gridColumns = gridColumns,
                        onClick = {
                            if (selectionMode) onToggleSelect(photo.uriString)
                            else onOpenPhoto(photo)
                        },
                        onLongClick = {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            onToggleSelect(photo.uriString)
                        },
                    )
                }
            }

            // Right-edge fast date scrubber thumb (appears smoothly for libraries > 24 photos)
            if (photos.size > 24 && !selectionMode) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .fillMaxHeight()
                        .padding(top = 112.dp, bottom = 118.dp, end = 4.dp)
                        .width(28.dp)
                        .onSizeChanged { scrubberHeightPx = it.height.toFloat().coerceAtLeast(1f) }
                        .pointerInput(photos.size) {
                            detectVerticalDragGestures(
                                onDragStart = { offset ->
                                    isScrubbing = true
                                    scrubFraction = (offset.y / scrubberHeightPx).coerceIn(0f, 1f)
                                    val target = (scrubFraction * (photos.size - 1)).roundToInt()
                                    scope.launch { gridState.scrollToItem(target) }
                                },
                                onVerticalDrag = { change, _ ->
                                    change.consume()
                                    scrubFraction = (change.position.y / scrubberHeightPx).coerceIn(0f, 1f)
                                    val target = (scrubFraction * (photos.size - 1)).roundToInt()
                                    scope.launch { gridState.scrollToItem(target) }
                                },
                                onDragEnd = { isScrubbing = false },
                                onDragCancel = { isScrubbing = false },
                            )
                        },
                ) {
                    val activeFrac = if (isScrubbing) scrubFraction else scrollFraction
                    val yOffset = (activeFrac * (scrubberHeightPx - 96f).coerceAtLeast(1f)).roundToInt()

                    Box(
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .offset { IntOffset(0, yOffset) }
                            .width(if (isScrubbing) 8.dp else 4.dp)
                            .height(42.dp)
                            .clip(RoundedCornerShape(4.dp))
                            .background(
                                if (isScrubbing) tokens.accent
                                else tokens.textSecondary.copy(alpha = 0.42f),
                            ),
                    )
                }

                AnimatedVisibility(
                    visible = isScrubbing && currentDateLabel.isNotEmpty(),
                    enter = fadeIn(),
                    exit = fadeOut(),
                    modifier = Modifier
                        .align(Alignment.CenterEnd)
                        .padding(end = 36.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .clip(RoundedCornerShape(18.dp))
                            .background(tokens.bgGlassStrong)
                            .border(1.dp, tokens.borderDefault, RoundedCornerShape(18.dp))
                            .padding(horizontal = 14.dp, vertical = 7.dp),
                    ) {
                        Text(
                            text = currentDateLabel,
                            style = MaterialTheme.typography.labelMedium,
                            color = tokens.textPrimary,
                        )
                    }
                }
            }
        }

        // Apple Photos × M3 Expressive floating frosted pill header (always legible over bright or dark photos)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(
                    Brush.verticalGradient(
                        colors = listOf(
                            tokens.bgBase.copy(alpha = 0.88f),
                            tokens.bgBase.copy(alpha = 0.42f),
                            Color.Transparent,
                        ),
                    ),
                )
                .statusBarsPadding()
                .padding(horizontal = 14.dp, vertical = 10.dp),
        ) {
            if (selectionMode) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp)
                        .shadow(10.dp, RoundedCornerShape(24.dp))
                        .clip(RoundedCornerShape(24.dp))
                        .background(tokens.bgGlassStrong)
                        .border(1.dp, tokens.borderDefault, RoundedCornerShape(24.dp))
                        .padding(horizontal = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        IconButton(onClick = onClearSelection) {
                            Icon(Icons.Rounded.Close, contentDescription = "Cancel selection", tint = tokens.textPrimary)
                        }
                        Text(
                            text = "${selectedUris.size} selected",
                            style = MaterialTheme.typography.titleSmall,
                            color = tokens.textPrimary,
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                        IconButton(onClick = onFavoriteSelection) {
                            Icon(Icons.Rounded.Favorite, contentDescription = "Favorite selected", tint = tokens.accent)
                        }
                        IconButton(onClick = onAddSelectionToAlbum) {
                            Icon(Icons.Rounded.Collections, contentDescription = "Add to album", tint = tokens.textPrimary)
                        }
                        if (hasCopiedRecipe) {
                            IconButton(onClick = onPasteRecipeToSelection) {
                                Icon(Icons.Rounded.ContentPaste, contentDescription = "Paste recipe", tint = tokens.accent)
                            }
                        }
                    }
                }
            } else if (searchExpanded) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(46.dp)
                        .shadow(10.dp, RoundedCornerShape(23.dp))
                        .clip(RoundedCornerShape(23.dp))
                        .background(tokens.bgGlassStrong)
                        .border(1.dp, tokens.borderDefault, RoundedCornerShape(23.dp))
                        .padding(horizontal = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Rounded.Search, contentDescription = null, tint = tokens.textSecondary, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(10.dp))
                    Box(modifier = Modifier.weight(1f)) {
                        if (searchQuery.isEmpty()) {
                            Text("Search filename, folder, or month…", style = MaterialTheme.typography.bodyMedium, color = tokens.textTertiary)
                        }
                        BasicTextField(
                            value = searchQuery,
                            onValueChange = onSearchQueryChange,
                            singleLine = true,
                            textStyle = MaterialTheme.typography.bodyMedium.copy(color = tokens.textPrimary),
                            cursorBrush = SolidColor(tokens.accent),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    IconButton(
                        onClick = {
                            onSearchQueryChange("")
                            searchExpanded = false
                        },
                        modifier = Modifier.size(32.dp),
                    ) {
                        Icon(Icons.Rounded.Close, contentDescription = "Close search", tint = tokens.textSecondary, modifier = Modifier.size(18.dp))
                    }
                }
            } else {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    // Floating frosted collection selector pill
                    Row(
                        modifier = Modifier
                            .shadow(
                                elevation = 12.dp,
                                shape = RoundedCornerShape(24.dp),
                                ambientColor = Color.Black.copy(alpha = if (tokens.isDark) 0.45f else 0.10f),
                            )
                            .clip(RoundedCornerShape(24.dp))
                            .background(tokens.bgGlassStrong)
                            .border(1.dp, tokens.borderDefault, RoundedCornerShape(24.dp))
                            .clickable(onClick = onOpenAlbumsSheet)
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    text = filterDisplayName(activeFilter),
                                    style = MaterialTheme.typography.titleMedium.copy(
                                        fontWeight = FontWeight.Bold,
                                        fontSize = 17.sp,
                                    ),
                                    color = tokens.textPrimary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Spacer(Modifier.width(3.dp))
                                Icon(
                                    Icons.Rounded.KeyboardArrowDown,
                                    contentDescription = "Choose collection",
                                    tint = tokens.textSecondary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            if (hasPermission && isLibraryLoaded) {
                                Text(
                                    text = if (currentDateLabel.isNotEmpty()) "${photos.size} · $currentDateLabel"
                                    else "${photos.size} photos",
                                    style = MaterialTheme.typography.labelSmall.copy(
                                        fontFamily = GalleriaMonoFont,
                                        fontSize = 10.sp,
                                    ),
                                    color = tokens.textSecondary,
                                )
                            }
                        }
                    }

                    // Circular frosted glass Search & Settings buttons
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Box(
                            modifier = Modifier
                                .size(42.dp)
                                .shadow(10.dp, CircleShape, ambientColor = Color.Black.copy(alpha = 0.35f))
                                .clip(CircleShape)
                                .background(tokens.bgGlassStrong)
                                .border(1.dp, tokens.borderDefault, CircleShape)
                                .clickable { searchExpanded = true },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Rounded.Search, contentDescription = "Search", tint = tokens.textPrimary, modifier = Modifier.size(20.dp))
                        }
                        Box(
                            modifier = Modifier
                                .size(42.dp)
                                .shadow(10.dp, CircleShape, ambientColor = Color.Black.copy(alpha = 0.35f))
                                .clip(CircleShape)
                                .background(tokens.bgGlassStrong)
                                .border(1.dp, tokens.borderDefault, CircleShape)
                                .clickable(onClick = onOpenSettings),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Rounded.Settings, contentDescription = "Appearance & Settings", tint = tokens.textPrimary, modifier = Modifier.size(20.dp))
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PhotoGridTile(
    photo: PhotoItem,
    isFavorite: Boolean,
    hasEdits: Boolean,
    selectionMode: Boolean,
    isSelected: Boolean,
    gridColumns: Int,
    onClick: () -> Unit,
    onLongClick: () -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    val context = LocalContext.current
    val decodePx = remember(gridColumns) {
        when {
            gridColumns <= 2 -> 540
            gridColumns == 3 -> 380
            gridColumns == 4 -> 290
            else -> 220
        }
    }

    val request = remember(photo.uriString, decodePx) {
        ImageRequest.Builder(context)
            .data(photo.uriString)
            .size(Size(decodePx, decodePx))
            .scale(coil.size.Scale.FILL)
            .crossfade(140)
            .build()
    }

    val tileCorner = when {
        isSelected -> 12.dp
        gridColumns <= 2 -> 10.dp
        gridColumns == 3 -> 6.dp
        else -> 3.dp
    }

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(1f)
            .clip(RoundedCornerShape(tileCorner))
            .background(tokens.bgSurface)
            .combinedClickable(
                onClick = onClick,
                onLongClick = onLongClick,
            ),
    ) {
        AsyncImage(
            model = request,
            contentDescription = photo.displayName,
            contentScale = ContentScale.Crop,
            modifier = Modifier
                .fillMaxSize()
                .padding(if (isSelected) 5.dp else 0.dp)
                .clip(RoundedCornerShape(tileCorner)),
        )

        // Subtle status dots (zero clutter)
        if (isFavorite || hasEdits) {
            Row(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(5.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (hasEdits) {
                    Box(
                        modifier = Modifier
                            .size(18.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.56f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.Rounded.Tune,
                            contentDescription = "Edited",
                            tint = Color.White,
                            modifier = Modifier.size(11.dp),
                        )
                    }
                }
                if (isFavorite) {
                    Box(
                        modifier = Modifier
                            .size(18.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.56f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.Rounded.Favorite,
                            contentDescription = "Favorite",
                            tint = Color(0xFFFF6B7A),
                            modifier = Modifier.size(11.dp),
                        )
                    }
                }
            }
        }

        if (selectionMode) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(6.dp)
                    .size(22.dp)
                    .clip(CircleShape)
                    .background(if (isSelected) tokens.accent else Color.Black.copy(alpha = 0.45f))
                    .border(1.5.dp, Color.White, CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                if (isSelected) {
                    Icon(
                        Icons.Rounded.Check,
                        contentDescription = "Selected",
                        tint = tokens.accentOn,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun PermissionWelcomeCard(onRequestPermission: () -> Unit) {
    val tokens = LocalGalleriaTokens.current
    Box(
        modifier = Modifier
            .fillMaxSize()
            .navigationBarsPadding()
            .padding(28.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier
                .clip(RoundedCornerShape(28.dp))
                .background(tokens.bgElevated)
                .border(1.dp, tokens.borderDefault, RoundedCornerShape(28.dp))
                .padding(28.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(64.dp)
                    .clip(RoundedCornerShape(20.dp))
                    .background(tokens.accentSubtle),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    Icons.Rounded.PhotoLibrary,
                    contentDescription = null,
                    tint = tokens.accent,
                    modifier = Modifier.size(32.dp),
                )
            }
            Spacer(Modifier.height(18.dp))
            Text(
                text = "Your photographs, first.",
                style = MaterialTheme.typography.headlineSmall,
                color = tokens.textPrimary,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                text = "Grant read access to display your library, develop RAW and JPEG photos non-destructively, and craft gallery prints — completely offline on your device.",
                style = MaterialTheme.typography.bodyMedium,
                color = tokens.textSecondary,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(22.dp))
            Button(
                onClick = onRequestPermission,
                shape = RoundedCornerShape(16.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = tokens.accent,
                    contentColor = tokens.accentOn,
                ),
            ) {
                Text("Allow Photo Access", modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp))
            }
        }
    }
}

@Composable
private fun EmptyLibraryState(
    filterLabel: String,
    hasSearch: Boolean,
    onClearSearch: () -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    Box(
        modifier = Modifier
            .fillMaxSize()
            .padding(32.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                text = if (hasSearch) "No matching photographs" else "No photos in $filterLabel",
                style = MaterialTheme.typography.titleMedium,
                color = tokens.textPrimary,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = if (hasSearch) "Try a different filename, folder, or month." else "Capture or add photographs to see them here.",
                style = MaterialTheme.typography.bodySmall,
                color = tokens.textSecondary,
                textAlign = TextAlign.Center,
            )
            if (hasSearch) {
                Spacer(Modifier.height(14.dp))
                Button(onClick = onClearSearch, shape = RoundedCornerShape(14.dp)) {
                    Text("Clear Search")
                }
            }
        }
    }
}

private fun filterDisplayName(filter: LibraryFilter): String = when (filter) {
    LibraryFilter.All -> "Photos"
    LibraryFilter.Favorites -> "Favorites"
    LibraryFilter.Edited -> "Edited"
    is LibraryFilter.Bucket -> filter.name
    is LibraryFilter.CustomAlbum -> filter.name
    is LibraryFilter.SmartCluster -> filter.name
}
