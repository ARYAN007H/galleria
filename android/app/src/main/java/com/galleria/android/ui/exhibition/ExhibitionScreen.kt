package com.galleria.android.ui.exhibition

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.palette.graphics.Palette
import coil.compose.AsyncImage
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.ExifInfo
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaSerifFont
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

enum class ExhibitionMood(
    val label: String,
    val wallColor: Color,
    val matColor: Color,
    val placardBg: Color,
    val inkPrimary: Color,
    val inkSecondary: Color,
) {
    DAYLIGHT(
        label = "Daylight",
        wallColor = Color(0xFFF1EEE8),
        matColor = Color(0xFFFCFBF8),
        placardBg = Color(0xFFE7E2D8),
        inkPrimary = Color(0xFF1B1916),
        inkSecondary = Color(0xFF6B655B),
    ),
    WARM_SPOT(
        label = "Warm Spot",
        wallColor = Color(0xFF1A1612),
        matColor = Color(0xFFF6F2E9),
        placardBg = Color(0xFF26201A),
        inkPrimary = Color(0xFFF5EFE6),
        inkSecondary = Color(0xFFB5A796),
    ),
    OBSIDIAN(
        label = "Obsidian",
        wallColor = Color(0xFF0A0B0E),
        matColor = Color(0xFF15171D),
        placardBg = Color(0xFF14161D),
        inkPrimary = Color(0xFFF3F5FA),
        inkSecondary = Color(0xFF8C94A6),
    ),
}

@Composable
fun ExhibitionScreen(
    photos: List<PhotoItem>,
    exifCache: Map<String, ExifInfo>,
    mediaRepo: MediaStoreRepository,
    autoWalkSeconds: Int,
    onRequestExif: (String) -> Unit,
    onChromeVisibilityChange: (Boolean) -> Unit = {},
) {
    var mood by remember { mutableStateOf(ExhibitionMood.WARM_SPOT) }
    var chromeVisible by remember { mutableStateOf(true) }
    var autoWalk by remember { mutableStateOf(false) }
    var ambientTint by remember { mutableStateOf(Color.Transparent) }

    LaunchedEffect(chromeVisible) {
        onChromeVisibilityChange(chromeVisible)
    }

    if (photos.isEmpty()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(mood.wallColor),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = "Your private gallery awaits.\nGrant photo access in Photos to begin an exhibition.",
                style = MaterialTheme.typography.bodyMedium,
                color = mood.inkSecondary,
                textAlign = TextAlign.Center,
                modifier = Modifier.padding(32.dp),
            )
        }
        return
    }

    val pagerState = rememberPagerState(pageCount = { photos.size })
    val activePhoto = photos.getOrElse(pagerState.currentPage) { photos.first() }
    val activeExif = exifCache[activePhoto.uriString]

    LaunchedEffect(activePhoto.uriString) {
        onRequestExif(activePhoto.uriString)
        val tint = withContext(Dispatchers.Default) {
            val sample = mediaRepo.decodeSampledBitmap(activePhoto.uriString, 96) ?: return@withContext Color.Transparent
            val palette = Palette.from(sample).generate()
            sample.recycle()
            val rgb = palette.getMutedColor(palette.getDominantColor(0))
            if (rgb == 0) Color.Transparent else Color(rgb).copy(alpha = 0.22f)
        }
        ambientTint = tint
    }

    LaunchedEffect(autoWalk, pagerState.currentPage, photos.size) {
        if (autoWalk && photos.size > 1) {
            delay(autoWalkSeconds * 1000L)
            val next = (pagerState.currentPage + 1) % photos.size
            pagerState.animateScrollToPage(next)
        }
    }

    val wallBg by animateColorAsState(mood.wallColor, tween(450), label = "wallBg")
    val tintBg by animateColorAsState(ambientTint, tween(700), label = "ambientTint")

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(wallBg)
            .background(
                Brush.radialGradient(
                    colors = listOf(tintBg, Color.Transparent),
                    radius = 1200f,
                ),
            )
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
            ) { chromeVisible = !chromeVisible },
    ) {
        HorizontalPager(
            state = pagerState,
            modifier = Modifier.fillMaxSize(),
        ) { page ->
            val photo = photos[page]
            val exif = exifCache[photo.uriString]

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 26.dp)
                    .padding(top = 92.dp, bottom = 112.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                // Archival matted gallery frame
                Box(
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .shadow(
                            elevation = 24.dp,
                            shape = RoundedCornerShape(4.dp),
                            ambientColor = Color.Black.copy(alpha = 0.45f),
                            spotColor = Color.Black.copy(alpha = 0.55f),
                        )
                        .background(mood.matColor)
                        .padding(18.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    AsyncImage(
                        model = photo.uriString,
                        contentDescription = photo.displayName,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                Spacer(Modifier.height(22.dp))

                // Authentic museum wall placard
                Column(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(mood.placardBg.copy(alpha = 0.85f))
                        .padding(horizontal = 18.dp, vertical = 10.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Text(
                        text = photo.displayName.substringBeforeLast('.'),
                        style = MaterialTheme.typography.titleMedium.copy(fontFamily = GalleriaSerifFont),
                        color = mood.inkPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Spacer(Modifier.height(3.dp))
                    val caption = buildList {
                        exif?.cameraDisplay?.takeIf { it != "Digital Camera" && it.isNotBlank() }?.let { add(it) }
                        exif?.exposureSummary?.takeIf { it.isNotBlank() }?.let { add(it) }
                        add(photo.shortDateLabel)
                    }.joinToString("  ·  ")
                    Text(
                        text = caption,
                        style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                        color = mood.inkSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }

        // Top floating curatorial controls (tap wall to hide for pure fullscreen exhibition)
        AnimatedVisibility(
            visible = chromeVisible,
            enter = fadeIn(),
            exit = fadeOut(),
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(20.dp))
                        .background(mood.placardBg.copy(alpha = 0.88f))
                        .border(1.dp, mood.inkSecondary.copy(alpha = 0.2f), RoundedCornerShape(20.dp))
                        .padding(horizontal = 4.dp, vertical = 3.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    ExhibitionMood.entries.forEach { m ->
                        val selected = m == mood
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(16.dp))
                                .background(if (selected) mood.inkPrimary.copy(alpha = 0.14f) else Color.Transparent)
                                .clickable { mood = m }
                                .padding(horizontal = 11.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = m.label,
                                style = MaterialTheme.typography.labelSmall,
                                color = if (selected) mood.inkPrimary else mood.inkSecondary,
                            )
                        }
                    }
                }

                IconButton(
                    onClick = { autoWalk = !autoWalk },
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(mood.placardBg.copy(alpha = 0.88f)),
                ) {
                    Icon(
                        imageVector = if (autoWalk) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = if (autoWalk) "Pause exhibition walk" else "Auto-walk exhibition",
                        tint = mood.inkPrimary,
                    )
                }
            }
        }
    }
}
