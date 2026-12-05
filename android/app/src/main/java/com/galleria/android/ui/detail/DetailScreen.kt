package com.galleria.android.ui.detail

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.CropOriginal
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.StarBorder
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import coil.request.ImageRequest
import coil.size.Precision
import coil.size.Size
import com.galleria.android.data.model.ExifInfo
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.data.model.PhotoMeta
import com.galleria.android.ui.darkroom.DialHapticEvent
import com.galleria.android.ui.darkroom.performDialHaptic
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaTokens
import com.galleria.android.ui.theme.LocalGalleriaTokens
import kotlin.math.abs
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DetailScreen(
    photos: List<PhotoItem>,
    initialUri: String,
    metaMap: Map<String, PhotoMeta>,
    exifCache: Map<String, ExifInfo>,
    onActivePhotoChanged: (String) -> Unit,
    onClose: () -> Unit,
    onEdit: (PhotoItem) -> Unit,
    onFrame: (PhotoItem) -> Unit,
    onShare: (PhotoItem) -> Unit,
    onToggleFavorite: (String) -> Unit,
    onSetRating: (String, Int) -> Unit,
    onImmersiveChange: (Boolean) -> Unit = {},
) {
    if (photos.isEmpty()) {
        onClose()
        return
    }

    val tokens = LocalGalleriaTokens.current
    val view = LocalView.current
    val initialIndex = remember(initialUri, photos) {
        photos.indexOfFirst { it.uriString == initialUri }.coerceAtLeast(0)
    }
    val pagerState = rememberPagerState(initialPage = initialIndex, pageCount = { photos.size })
    var chromeVisible by remember { mutableStateOf(true) }
    var showInfoSheet by remember { mutableStateOf(false) }
    var dismissOffsetY by remember { mutableFloatStateOf(0f) }
    var isDraggingDismiss by remember { mutableStateOf(false) }
    var isCurrentZoomed by remember { mutableStateOf(false) }

    val animatedDismissY by animateFloatAsState(
        targetValue = dismissOffsetY,
        animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessMedium),
        label = "detailDismissY",
    )
    val effectiveDismissY = if (isDraggingDismiss) dismissOffsetY else animatedDismissY

    val activePhoto = photos.getOrElse(pagerState.currentPage) { photos.first() }
    val activeMeta = metaMap[activePhoto.uriString]
    val activeExif = exifCache[activePhoto.uriString]

    LaunchedEffect(activePhoto.uriString) {
        onActivePhotoChanged(activePhoto.uriString)
        isCurrentZoomed = false
    }

    LaunchedEffect(chromeVisible) {
        onImmersiveChange(!chromeVisible)
    }

    val scrimAlpha = (1f - (abs(effectiveDismissY) / 560f)).coerceIn(0.35f, 1f)
    val backdropColor by animateColorAsState(
        targetValue = if (chromeVisible) tokens.bgBase else Color.Black,
        animationSpec = tween(220),
        label = "detailBackdrop",
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(backdropColor.copy(alpha = scrimAlpha)),
    ) {
        HorizontalPager(
            state = pagerState,
            userScrollEnabled = !isCurrentZoomed && abs(effectiveDismissY) < 12f,
            pageSpacing = 12.dp,
            modifier = Modifier
                .fillMaxSize()
                .offset { IntOffset(0, effectiveDismissY.roundToInt()) }
                .pointerInput(isCurrentZoomed) {
                    if (!isCurrentZoomed) {
                        detectVerticalDragGestures(
                            onDragStart = { isDraggingDismiss = true },
                            onVerticalDrag = { _, dragAmount ->
                                val next = dismissOffsetY + dragAmount
                                if (next < -120f) {
                                    isDraggingDismiss = false
                                    dismissOffsetY = 0f
                                    showInfoSheet = true
                                } else {
                                    dismissOffsetY = next.coerceAtLeast(-40f)
                                }
                            },
                            onDragEnd = {
                                isDraggingDismiss = false
                                if (dismissOffsetY > 180f) onClose()
                                else dismissOffsetY = 0f
                            },
                            onDragCancel = {
                                isDraggingDismiss = false
                                dismissOffsetY = 0f
                            },
                        )
                    }
                },
        ) { page ->
            val photo = photos[page]
            ZoomablePhotoStage(
                photo = photo,
                onTap = { chromeVisible = !chromeVisible },
                onZoomStateChanged = { zoomed ->
                    if (page == pagerState.currentPage) isCurrentZoomed = zoomed
                },
            )
        }

        // Top floating minimal chrome (crisp frosted glass pills readable over dark & bright photos in both themes)
        AnimatedVisibility(
            visible = chromeVisible && abs(effectiveDismissY) < 30f,
            enter = fadeIn(tween(170)),
            exit = fadeOut(tween(150)),
            modifier = Modifier.align(Alignment.TopCenter),
        ) {
            val topScrim = if (tokens.isDark) Color.Black.copy(alpha = 0.64f) else tokens.bgBase.copy(alpha = 0.76f)
            val pillShape = RoundedCornerShape(22.dp)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Brush.verticalGradient(listOf(topScrim, Color.Transparent)))
                    .statusBarsPadding()
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(pillShape)
                        .background(tokens.bgGlassStrong)
                        .border(1.dp, tokens.borderDefault, pillShape)
                        .clickable(onClick = onClose),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = "Back to gallery",
                        tint = tokens.textPrimary,
                        modifier = Modifier.size(20.dp),
                    )
                }
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(18.dp))
                        .background(tokens.bgGlassStrong)
                        .border(1.dp, tokens.borderSubtle, RoundedCornerShape(18.dp))
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    Text(
                        text = activePhoto.shortDateLabel,
                        style = MaterialTheme.typography.titleSmall,
                        color = tokens.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    val subtitle = activeExif?.exposureSummary?.takeIf { it.isNotBlank() }
                        ?: activePhoto.displayName
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                        color = tokens.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(pillShape)
                        .background(tokens.bgGlassStrong)
                        .border(1.dp, tokens.borderDefault, pillShape)
                        .clickable { showInfoSheet = true },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        Icons.Rounded.Info,
                        contentDescription = "Photo details",
                        tint = tokens.textPrimary,
                        modifier = Modifier.size(20.dp),
                    )
                }
            }
        }

        // Bottom thumb-zone floating action dock
        AnimatedVisibility(
            visible = chromeVisible && abs(effectiveDismissY) < 30f,
            enter = fadeIn(tween(170)),
            exit = fadeOut(tween(150)),
            modifier = Modifier.align(Alignment.BottomCenter),
        ) {
            val bottomScrim = if (tokens.isDark) Color.Black.copy(alpha = 0.78f) else tokens.bgBase.copy(alpha = 0.86f)
            val pillShape = RoundedCornerShape(28.dp)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(Brush.verticalGradient(listOf(Color.Transparent, bottomScrim)))
                    .navigationBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 14.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Row(
                    modifier = Modifier
                        .shadow(
                            elevation = 16.dp,
                            shape = pillShape,
                            ambientColor = Color.Black.copy(alpha = if (tokens.isDark) 0.52f else 0.14f),
                            spotColor = Color.Black.copy(alpha = if (tokens.isDark) 0.52f else 0.14f),
                        )
                        .clip(pillShape)
                        .background(tokens.bgGlassStrong)
                        .border(1.dp, tokens.borderDefault, pillShape)
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    DetailActionChip(
                        icon = if (activeMeta?.isFavorite == true) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                        label = "Like",
                        tint = if (activeMeta?.isFavorite == true) Color(0xFFFF5A6E) else tokens.textPrimary,
                        tokens = tokens,
                        onClick = {
                            performDialHaptic(view, DialHapticEvent.TICK)
                            onToggleFavorite(activePhoto.uriString)
                        },
                    )
                    DetailActionChip(
                        icon = Icons.Rounded.Tune,
                        label = "Edit",
                        tint = tokens.accent,
                        highlighted = true,
                        tokens = tokens,
                        onClick = { onEdit(activePhoto) },
                    )
                    DetailActionChip(
                        icon = Icons.Rounded.CropOriginal,
                        label = "Frame",
                        tint = tokens.textPrimary,
                        tokens = tokens,
                        onClick = { onFrame(activePhoto) },
                    )
                    DetailActionChip(
                        icon = Icons.Rounded.Share,
                        label = "Share",
                        tint = tokens.textPrimary,
                        tokens = tokens,
                        onClick = { onShare(activePhoto) },
                    )
                }
            }
        }
    }

    if (showInfoSheet) {
        ModalBottomSheet(
            onDismissRequest = { showInfoSheet = false },
            sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = tokens.bgElevated,
            contentColor = tokens.textPrimary,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .padding(horizontal = 22.dp, vertical = 10.dp),
            ) {
                Text(
                    text = activePhoto.displayName,
                    style = MaterialTheme.typography.titleMedium,
                    color = tokens.textPrimary,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "${activePhoto.shortDateLabel} · ${activePhoto.bucketName}",
                    style = MaterialTheme.typography.bodySmall,
                    color = tokens.textSecondary,
                )

                Spacer(Modifier.height(16.dp))
                // 5-Star rating selector in thumb reach
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = "Rating",
                        style = MaterialTheme.typography.labelMedium,
                        color = tokens.textSecondary,
                        modifier = Modifier.width(68.dp),
                    )
                    val rating = activeMeta?.rating ?: 0
                    (1..5).forEach { star ->
                        IconButton(
                            onClick = {
                                performDialHaptic(view, DialHapticEvent.TICK)
                                onSetRating(activePhoto.uriString, if (rating == star) 0 else star)
                            },
                            modifier = Modifier.size(36.dp),
                        ) {
                            Icon(
                                imageVector = if (star <= rating) Icons.Rounded.Star else Icons.Rounded.StarBorder,
                                contentDescription = "$star stars",
                                tint = if (star <= rating) Color(0xFFFFB830) else tokens.textTertiary,
                            )
                        }
                    }
                }

                Spacer(Modifier.height(12.dp))
                HorizontalDivider(color = tokens.borderSubtle)
                Spacer(Modifier.height(14.dp))

                ExifRow("Camera", activeExif?.cameraDisplayOrBlank.orEmpty().ifBlank { "—" }, tokens)
                if (!activeExif?.lensModel.isNullOrBlank()) {
                    ExifRow("Lens", activeExif!!.lensModel, tokens)
                }
                ExifRow(
                    "Exposure",
                    activeExif?.exposureSummary.orEmpty().ifBlank { "—" },
                    tokens,
                )
                val dims = if (activePhoto.width > 0 && activePhoto.height > 0) {
                    "${activePhoto.width} × ${activePhoto.height} px"
                } else {
                    activeExif?.megapixelsLabel.orEmpty().ifBlank { "—" }
                }
                ExifRow("Dimensions", dims, tokens)
                ExifRow(
                    "File Size",
                    String.format(
                        java.util.Locale.US,
                        "%.2f MB · %s",
                        activePhoto.sizeBytes / (1024.0 * 1024.0),
                        activePhoto.mimeType,
                    ),
                    tokens,
                )
                Spacer(Modifier.height(20.dp))
            }
        }
    }
}

@Composable
private fun ZoomablePhotoStage(
    photo: PhotoItem,
    onTap: () -> Unit,
    onZoomStateChanged: (Boolean) -> Unit,
) {
    val context = LocalContext.current
    var targetScale by remember(photo.uriString) { mutableFloatStateOf(1f) }
    var isPinching by remember(photo.uriString) { mutableStateOf(false) }
    var offset by remember(photo.uriString) { mutableStateOf(Offset.Zero) }

    val animatedScale by animateFloatAsState(
        targetValue = targetScale,
        animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessMedium),
        label = "detailZoom",
    )
    val effectiveScale = if (isPinching) targetScale else animatedScale

    LaunchedEffect(targetScale) {
        onZoomStateChanged(targetScale > 1.03f)
    }

    val request = remember(photo.uriString) {
        ImageRequest.Builder(context)
            .data(photo.uriString)
            .size(Size(1920, 1920))
            .precision(Precision.INEXACT)
            .crossfade(120)
            .build()
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(photo.uriString) {
                detectTapGestures(
                    onTap = { onTap() },
                    onDoubleTap = {
                        isPinching = false
                        if (targetScale > 1.15f) {
                            targetScale = 1f
                            offset = Offset.Zero
                        } else {
                            targetScale = 2.5f
                        }
                    },
                )
            }
            .pointerInput(photo.uriString) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    do {
                        val event = awaitPointerEvent()
                        val pressedCount = event.changes.count { it.pressed }
                        if (pressedCount >= 2 || targetScale > 1.02f) {
                            isPinching = true
                            val zoomChange = event.calculateZoom()
                            val panChange = event.calculatePan()
                            val nextScale = (targetScale * zoomChange).coerceIn(1f, 8f)
                            if (nextScale > 1.02f) {
                                val maxX = (size.width * (nextScale - 1f)) / 2f
                                val maxY = (size.height * (nextScale - 1f)) / 2f
                                targetScale = nextScale
                                offset = Offset(
                                    x = (offset.x + panChange.x).coerceIn(-maxX, maxX),
                                    y = (offset.y + panChange.y).coerceIn(-maxY, maxY),
                                )
                                event.changes.forEach { it.consume() }
                            } else if (pressedCount >= 2) {
                                targetScale = 1f
                                offset = Offset.Zero
                                event.changes.forEach { it.consume() }
                            }
                        }
                    } while (event.changes.any { it.pressed })
                    isPinching = false
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        AsyncImage(
            model = request,
            contentDescription = photo.displayName,
            contentScale = ContentScale.Fit,
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer {
                    scaleX = effectiveScale
                    scaleY = effectiveScale
                    translationX = offset.x
                    translationY = offset.y
                },
        )
    }
}

@Composable
private fun DetailActionChip(
    icon: ImageVector,
    label: String,
    tint: Color,
    tokens: GalleriaTokens,
    highlighted: Boolean = false,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(20.dp)
    Row(
        modifier = Modifier
            .height(44.dp)
            .clip(shape)
            .background(if (highlighted) tokens.accentSubtle else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(19.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium.copy(
                fontWeight = if (highlighted) FontWeight.Bold else FontWeight.Medium,
            ),
            color = tint,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
private fun ExifRow(label: String, value: String, tokens: GalleriaTokens) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 5.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(text = label, style = MaterialTheme.typography.bodySmall, color = tokens.textTertiary)
        Spacer(Modifier.width(16.dp))
        Text(
            text = value,
            style = MaterialTheme.typography.bodySmall.copy(fontFamily = GalleriaMonoFont),
            color = tokens.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
