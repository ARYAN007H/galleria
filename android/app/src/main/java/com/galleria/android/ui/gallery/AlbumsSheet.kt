package com.galleria.android.ui.gallery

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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.Collections
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.galleria.android.data.db.AlbumEntity
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.viewmodel.LibraryFilter
import com.galleria.android.viewmodel.SmartClusterItem

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AlbumsSheet(
    activeFilter: LibraryFilter,
    totalPhotos: Int,
    favoritesCount: Int,
    editedCount: Int,
    deviceBuckets: List<Pair<String, Int>>,
    albums: List<AlbumEntity>,
    albumCounts: Map<Long, Int>,
    smartClusters: List<SmartClusterItem> = emptyList(),
    onSelectFilter: (LibraryFilter) -> Unit,
    onCreateAlbum: (String) -> Unit,
    onDeleteAlbum: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    val tokens = LocalGalleriaTokens.current
    var showCreateDialog by remember { mutableStateOf(false) }
    var newAlbumName by remember { mutableStateOf("") }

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
                .padding(horizontal = 20.dp, vertical = 8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Collections",
                    style = MaterialTheme.typography.headlineSmall,
                    color = tokens.textPrimary,
                )
                TextButton(onClick = { showCreateDialog = true }) {
                    Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("New Album")
                }
            }

            Spacer(Modifier.height(10.dp))

            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(6.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                item {
                    FilterRow(
                        icon = Icons.Rounded.PhotoLibrary,
                        title = "All Photos",
                        count = totalPhotos,
                        selected = activeFilter == LibraryFilter.All,
                        onClick = { onSelectFilter(LibraryFilter.All); onDismiss() },
                    )
                }
                item {
                    FilterRow(
                        icon = Icons.Rounded.Favorite,
                        title = "Favorites",
                        count = favoritesCount,
                        selected = activeFilter == LibraryFilter.Favorites,
                        onClick = { onSelectFilter(LibraryFilter.Favorites); onDismiss() },
                    )
                }
                item {
                    FilterRow(
                        icon = Icons.Rounded.Tune,
                        title = "Edited in Darkroom",
                        count = editedCount,
                        selected = activeFilter == LibraryFilter.Edited,
                        onClick = { onSelectFilter(LibraryFilter.Edited); onDismiss() },
                    )
                }

                if (albums.isNotEmpty()) {
                    item {
                        SectionDividerLabel("Curated Albums")
                    }
                    items(albums, key = { it.id }) { album ->
                        val filter = LibraryFilter.CustomAlbum(album.id, album.name)
                        FilterRow(
                            icon = Icons.Rounded.Collections,
                            title = album.name,
                            count = albumCounts[album.id] ?: 0,
                            selected = activeFilter == filter,
                            onClick = { onSelectFilter(filter); onDismiss() },
                            trailing = {
                                IconButton(onClick = { onDeleteAlbum(album.id) }) {
                                    Icon(
                                        Icons.Rounded.DeleteOutline,
                                        contentDescription = "Delete album",
                                        tint = tokens.textTertiary,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                            },
                        )
                    }
                }

                if (smartClusters.isNotEmpty()) {
                    item {
                        SectionDividerLabel("Smart Clusters · On-Device")
                    }
                    items(smartClusters, key = { it.id }) { cluster ->
                        val filter = LibraryFilter.SmartCluster(cluster.id, cluster.title, cluster.uris)
                        FilterRow(
                            icon = Icons.Rounded.AutoAwesome,
                            title = cluster.title,
                            count = cluster.uris.size,
                            selected = (activeFilter as? LibraryFilter.SmartCluster)?.id == cluster.id,
                            onClick = { onSelectFilter(filter); onDismiss() },
                        )
                    }
                }

                if (deviceBuckets.isNotEmpty()) {
                    item {
                        SectionDividerLabel("Device Folders")
                    }
                    items(deviceBuckets, key = { it.first }) { (bucket, count) ->
                        val filter = LibraryFilter.Bucket(bucket)
                        FilterRow(
                            icon = Icons.Rounded.Folder,
                            title = bucket,
                            count = count,
                            selected = activeFilter == filter,
                            onClick = { onSelectFilter(filter); onDismiss() },
                        )
                    }
                }
                item { Spacer(Modifier.height(16.dp)) }
            }
        }
    }

    if (showCreateDialog) {
        AlertDialog(
            onDismissRequest = { showCreateDialog = false },
            containerColor = tokens.bgElevated,
            titleContentColor = tokens.textPrimary,
            textContentColor = tokens.textSecondary,
            title = { Text("New Curated Album") },
            text = {
                OutlinedTextField(
                    value = newAlbumName,
                    onValueChange = { newAlbumName = it.take(60) },
                    label = { Text("Album name") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        if (newAlbumName.isNotBlank()) {
                            onCreateAlbum(newAlbumName.trim())
                            newAlbumName = ""
                            showCreateDialog = false
                        }
                    },
                ) { Text("Create") }
            },
            dismissButton = {
                TextButton(onClick = { showCreateDialog = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun SectionDividerLabel(text: String) {
    val tokens = LocalGalleriaTokens.current
    Column(modifier = Modifier.padding(top = 12.dp, bottom = 4.dp)) {
        HorizontalDivider(color = tokens.borderSubtle)
        Spacer(Modifier.height(10.dp))
        Text(
            text = text.uppercase(),
            style = MaterialTheme.typography.labelSmall,
            color = tokens.textTertiary,
        )
    }
}

@Composable
private fun FilterRow(
    icon: ImageVector,
    title: String,
    count: Int,
    selected: Boolean,
    onClick: () -> Unit,
    trailing: (@Composable () -> Unit)? = null,
) {
    val tokens = LocalGalleriaTokens.current
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(if (selected) tokens.accentSubtle else tokens.bgSurface.copy(alpha = 0.45f))
            .border(
                width = 1.dp,
                color = if (selected) tokens.accent.copy(alpha = 0.45f) else tokens.borderSubtle,
                shape = shape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = if (selected) tokens.accent else tokens.textSecondary,
            modifier = Modifier.size(20.dp),
        )
        Spacer(Modifier.width(12.dp))
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            color = if (selected) tokens.accent else tokens.textPrimary,
            modifier = Modifier.weight(1f),
        )
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(10.dp))
                .background(tokens.bgElevated.copy(alpha = 0.7f))
                .padding(horizontal = 8.dp, vertical = 2.dp),
        ) {
            Text(
                text = count.toString(),
                style = MaterialTheme.typography.labelSmall,
                color = tokens.textSecondary,
            )
        }
        if (trailing != null) {
            Spacer(Modifier.width(4.dp))
            trailing()
        }
    }
}
