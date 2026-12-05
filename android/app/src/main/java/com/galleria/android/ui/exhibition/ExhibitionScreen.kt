package com.galleria.android.ui.exhibition

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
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
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.palette.graphics.Palette
import coil.compose.AsyncImage
import coil.request.ImageRequest
import coil.size.Precision
import coil.size.Size
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.ExifInfo
import com.galleria.android.data.model.PhotoItem
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaSerifFont
import com.galleria.android.ui.theme.LocalGalleriaTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import kotlin.math.abs

enum class ExhibitionMood(
    val label: String,
    val isDarkWall: Boolean,
    val wallColor: Color,
    val matColor: Color,
    val placardBg: Color,
    val inkPrimary: Color,
    val inkSecondary: Color,
) {
    DAYLIGHT(
        label = "Daylight",
        isDarkWall = false,
        wallColor = Color(0xFFF3F0EA),
        matColor = Color(0xFFFCFBF8),
        placardBg = Color(0xFFE7E2D8),
        inkPrimary = Color(0xFF1B1916),
        inkSecondary = Color(0xFF6B655B),
    ),
    WARM_SPOT(
        label = "Warm Spot",
        isDarkWall = true,
        wallColor = Color(0xFF1A1612),
        matColor = Color(0xFFF6F2E9),
        placardBg = Color(0xFF26201A),
        inkPrimary = Color(0xFFF5EFE6),
        inkSecondary = Color(0xFFB5A796),
    ),
    OBSIDIAN(
        label = "Obsidian",
        isDarkWall = true,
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
    onWallDarknessChange: (Boolean) -> Unit = {},
) {
    val tokens = LocalGalleriaTokens.current
    var userOverrodeMood by remember { mutableStateOf(false) }
    var mood by remember {
        mutableStateOf(if (tokens.isDark) ExhibitionMood.WARM_SPOT else ExhibitionMood.DAYLIGHT)
    }
    var chromeVisible by remember { mutableStateOf(true) }
    var autoWalk by remember { mutableStateOf(false) }
    var ambientTint by remember { mutableStateOf(Color.Transparent) }

    // Follow app Light/Dark mode automatically unless the user explicitly picked a wall mood
    LaunchedEffect(tokens.isDark) {
        if (!userOverrodeMood) {
            mood = if (tokens.isDark) ExhibitionMood.WARM_SPOT else ExhibitionMood.DAYLIGHT
        }
    }

    LaunchedEffect(mood) {
        onWallDarknessChange(mood.isDarkWall)
    }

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

    LaunchedEffect(activePhoto.uriString) {
        onRequestExif(activePhoto.uriString)
        val tint = withContext(Dispatchers.Default) {
            val sample = mediaRepo.decodeSampledBitmap(activePhoto.uriString, 96) ?: return@withContext Color.Transparent
            val palette = Palette.from(sample).generate()
            sample.recycle()
            val rgb = palette.getMutedColor(palette.getDominantColor(0))
            if (rgb == 0) {
                Color.Transparent
            } else {
                Color(rgb).copy(alpha = if (mood.isDarkWall) 0.22f else 0.10f)
            }
        }
        ambientTint = tint
    }

    // CRITICAL: Never key this LaunchedEffect on pagerState.currentPage!
    // HorizontalPager updates currentPage mid-animation at 50% offset, which previously cancelled
    // animateScrollToPage halfway between two images.
    LaunchedEffect(autoWalk, autoWalkSeconds, photos.size) {
        if (!autoWalk || photos.size <= 1) return@LaunchedEffect
        while (isActive && autoWalk && photos.size > 1) {
            // Wait if user is manually swiping
            while (isActive && pagerState.isScrollInProgress) {
                delay(120L)
            }
            // If left slightly off-center, settle cleanly onto the current full frame first
            if (abs(pagerState.currentPageOffsetFraction) > 0.01f) {
                pagerState.animateScrollToPage(
                    page = pagerState.currentPage,
                    animationSpec = tween(durationMillis = 320, easing = FastOutSlowInEasing),
                )
            }
            delay(autoWalkSeconds * 1000L)
            if (!isActive || !autoWalk) break
            // Respect user gesture if they started dragging during the pause interval
            if (pagerState.isScrollInProgress) continue
            val next = (pagerState.settledPage + 1) % photos.size
            pagerState.animateScrollToPage(
                page = next,
                animationSpec = tween(durationMillis = 640, easing = FastOutSlowInEasing),
            )
        }
    }

    val wallBg by animateColorAsState(mood.wallColor, tween(420), label = "wallBg")
    val tintBg by animateColorAsState(ambientTint, tween(650), label = "ambientTint")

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
            val pageOffset = ((pagerState.currentPage - page) + pagerState.currentPageOffsetFraction)
            val absOffset = abs(pageOffset).coerceIn(0f, 1f)

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer {
                        val s = 1f - absOffset * 0.055f
                        scaleX = s
                        scaleY = s
                        alpha = 1f - absOffset * 0.28f
                    }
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
                            elevation = if (mood.isDarkWall) 24.dp else 18.dp,
                            shape = RoundedCornerShape(4.dp),
                            ambientColor = Color.Black.copy(alpha = if (mood.isDarkWall) 0.48f else 0.16f),
                            spotColor = Color.Black.copy(alpha = if (mood.isDarkWall) 0.56f else 0.22f),
                        )
                        .background(mood.matColor)
                        .border(
                            width = 0.75.dp,
                            color = mood.inkPrimary.copy(alpha = if (mood.isDarkWall) 0.08f else 0.10f),
                            shape = RoundedCornerShape(4.dp),
                        )
                        .padding(18.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    val ctx = LocalContext.current
                    val plateRequest = remember(photo.uriString) {
                        ImageRequest.Builder(ctx)
                            .data(photo.uriString)
                            .size(Size(1920, 1920))
                            .precision(Precision.INEXACT)
                            .crossfade(160)
                            .build()
                    }
                    AsyncImage(
                        model = plateRequest,
                        contentDescription = photo.displayName,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                Spacer(Modifier.height(22.dp))

                // Authentic museum wall placard
                Column(
                    modifier = Modifier
                        .clip(RoundedCornerShape(10.dp))
                        .background(mood.placardBg.copy(alpha = 0.88f))
                        .border(
                            width = 0.75.dp,
                            color = mood.inkSecondary.copy(alpha = 0.18f),
                            shape = RoundedCornerShape(10.dp),
                        )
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
            enter = fadeIn(tween(180)),
            exit = fadeOut(tween(160)),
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
                        .background(mood.placardBg.copy(alpha = 0.90f))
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
                                .clickable {
                                    userOverrodeMood = true
                                    mood = m
                                }
                                .padding(horizontal = 11.dp, vertical = 6.dp),
                        ) {
                            Text(
                                text = m.label,
                                style = MaterialTheme.typography.labelSmall.copy(
                                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                                ),
                                color = if (selected) mood.inkPrimary else mood.inkSecondary,
                                maxLines = 1,
                                softWrap = false,
                            )
                        }
                    }
                }

                IconButton(
                    onClick = { autoWalk = !autoWalk },
                    modifier = Modifier
                        .size(40.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(mood.placardBg.copy(alpha = 0.90f))
                        .border(1.dp, mood.inkSecondary.copy(alpha = 0.2f), RoundedCornerShape(20.dp)),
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
