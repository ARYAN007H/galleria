package com.galleria.android.ui.darkroom

import android.content.Intent
import android.graphics.Bitmap
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Redo
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.AutoFixHigh
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.BlurCircular
import androidx.compose.material.icons.rounded.BlurOn
import androidx.compose.material.icons.rounded.BookmarkAdd
import androidx.compose.material.icons.rounded.Brightness2
import androidx.compose.material.icons.rounded.Brightness7
import androidx.compose.material.icons.rounded.BrightnessHigh
import androidx.compose.material.icons.rounded.BrightnessLow
import androidx.compose.material.icons.rounded.CloudQueue
import androidx.compose.material.icons.rounded.Colorize
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Contrast
import androidx.compose.material.icons.rounded.Crop
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Details
import androidx.compose.material.icons.rounded.FilterVintage
import androidx.compose.material.icons.rounded.Flip
import androidx.compose.material.icons.rounded.Grain
import androidx.compose.material.icons.rounded.LensBlur
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.RotateRight
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material.icons.rounded.ScatterPlot
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material.icons.rounded.Texture
import androidx.compose.material.icons.rounded.Thermostat
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.Vignette
import androidx.compose.material.icons.rounded.WaterDrop
import androidx.compose.material.icons.rounded.WbSunny
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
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
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.galleria.android.data.db.CustomPresetEntity
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.BuiltInRecipes
import com.galleria.android.data.model.DevCrop
import com.galleria.android.data.model.DevCropGeometry
import com.galleria.android.data.model.DevCurve
import com.galleria.android.data.model.DevHsl
import com.galleria.android.data.model.DevMask
import com.galleria.android.data.model.DevMaskComponent
import com.galleria.android.data.model.DevMaskShape
import com.galleria.android.data.model.DevPoint
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.model.FilmRecipe
import com.galleria.android.engine.DevelopSessionController
import com.galleria.android.engine.ExportOptions
import com.galleria.android.engine.HistogramData
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaTokens
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.ui.theme.studioTokensFor
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * 5-tab Studio Darkroom navigation:
 * - Every tab pairs an Apple Photos-style circular parameter carousel with a Leica-inspired
 *   mechanical Tactile Horizontal Dial Picker so there is zero vertical-scroll conflict.
 * - Fully adapts to Light and Dark studio modes while preserving optically neutral backdrops.
 */
enum class DarkroomTab(val label: String, val icon: ImageVector) {
    LOOKS("Looks", Icons.Rounded.AutoAwesome),
    TONE("Tone", Icons.Rounded.Tune),
    COLOR("Color", Icons.Rounded.Palette),
    DETAIL("Detail", Icons.Rounded.Details),
    CROP("Crop", Icons.Rounded.Crop),
}

private data class RenderRequest(
    val settings: DevelopSettings,
    val draft: Boolean,
    val applyCrop: Boolean,
)

private val HslBandMeta = listOf(
    "Red" to Color(0xFFFF595E),
    "Orange" to Color(0xFFFF924C),
    "Yellow" to Color(0xFFFFCA3A),
    "Green" to Color(0xFF52B788),
    "Aqua" to Color(0xFF38BDF8),
    "Blue" to Color(0xFF4F86F7),
    "Purple" to Color(0xFF9B6BFF),
    "Magenta" to Color(0xFFF460B2),
)

private val TempGradient = listOf(
    Color(0xFF4D94FF),
    Color(0xFF9EC5FF),
    Color(0xFF7B8090),
    Color(0xFFFFD08A),
    Color(0xFFFF9A3C),
)

private val TintGradient = listOf(
    Color(0xFF48C774),
    Color(0xFF9DE6B3),
    Color(0xFF7B8090),
    Color(0xFFF49BD6),
    Color(0xFFE84DB8),
)

private val SaturationGradient = listOf(
    Color(0xFF727887),
    Color(0xFF8C97AB),
    Color(0xFF5FA8FF),
    Color(0xFFFF8F52),
)

private val OrientationSteps = listOf("Normal", "Rotate90", "Rotate180", "Rotate270")

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DarkroomScreen(
    photoUri: String,
    photoDisplayName: String,
    initialSettings: DevelopSettings,
    showHistogramDefault: Boolean,
    customPresets: List<CustomPresetEntity>,
    mediaRepo: MediaStoreRepository,
    onSettingsSaved: (DevelopSettings) -> Unit,
    onCopyRecipe: (DevelopSettings) -> Unit,
    onSaveCustomRecipe: (String, DevelopSettings) -> Unit,
    onExportedMessage: (String) -> Unit,
    onShareIntent: (Intent) -> Unit,
    onClose: () -> Unit,
) {
    val tokens = studioTokensFor(LocalGalleriaTokens.current)
    val view = LocalView.current
    val scope = rememberCoroutineScope()
    val controller = remember { DevelopSessionController() }

    var settings by remember(photoUri) { mutableStateOf(initialSettings.sanitized()) }
    val undoStack = remember(photoUri) { mutableStateListOf<DevelopSettings>() }
    val redoStack = remember(photoUri) { mutableStateListOf<DevelopSettings>() }

    var originalBitmap by remember(photoUri) { mutableStateOf<Bitmap?>(null) }
    var renderedBitmap by remember(photoUri) { mutableStateOf<Bitmap?>(null) }
    var histogram by remember(photoUri) { mutableStateOf(HistogramData()) }
    var isEngineReady by remember(photoUri) { mutableStateOf(false) }
    var showOriginal by remember { mutableStateOf(false) }
    var showHistogram by remember { mutableStateOf(showHistogramDefault) }
    var isExporting by remember { mutableStateOf(false) }
    var showExportSheet by remember { mutableStateOf(false) }
    var showOverflowMenu by remember { mutableStateOf(false) }
    var showSaveRecipeDialog by remember { mutableStateOf(false) }
    var customRecipeName by remember { mutableStateOf("") }

    // Canvas zoom / pan state (smooth spring on double-tap)
    var targetZoom by remember { mutableFloatStateOf(1f) }
    var isPinching by remember { mutableStateOf(false) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }
    val animatedZoom by animateFloatAsState(
        targetValue = targetZoom,
        animationSpec = spring(dampingRatio = 0.86f, stiffness = Spring.StiffnessMedium),
        label = "darkroomZoom",
    )
    val effectiveZoom = if (isPinching) targetZoom else animatedZoom

    // Navigation & active parameter states
    var activeTab by remember { mutableStateOf(DarkroomTab.TONE) }
    var toneSubMode by remember { mutableIntStateOf(0) } // 0 = Adjust Dial, 1 = Curve
    var selectedToneParam by remember { mutableStateOf("exposure") }
    var colorSubMode by remember { mutableIntStateOf(0) } // 0 = HSL Mixer, 1 = Grading Wheels
    var hslBandIndex by remember { mutableIntStateOf(0) }
    var hslChannelMode by remember { mutableIntStateOf(0) } // 0 = Hue, 1 = Sat, 2 = Lum
    var gradeZone by remember { mutableIntStateOf(0) }
    var selectedDetailParam by remember { mutableStateOf("texture") }
    var cropSubMode by remember { mutableIntStateOf(0) } // 0 = Crop & Straighten, 1 = Local Masks
    var activeAspect by remember { mutableStateOf("free") }
    var aspectPortrait by remember { mutableStateOf(false) }
    var isStraightening by remember { mutableStateOf(false) }
    var curveChannel by remember { mutableIntStateOf(0) }
    var activeMaskId by remember { mutableStateOf<Long?>(null) }
    var selectedMaskParam by remember { mutableStateOf("exposure") }
    var activeRecipe by remember { mutableStateOf<FilmRecipe?>(null) }
    var recipeAmount by remember { mutableFloatStateOf(100f) }

    val inCropMode = activeTab == DarkroomTab.CROP && cropSubMode == 0
    val inMaskEditMode = activeTab == DarkroomTab.CROP && cropSubMode == 1
    val shouldApplyCrop = !inCropMode

    // Single-worker CONFLATED render channel: finishes each fast 480px draft frame cleanly
    // without cancelling mid-JNI-call, eliminating scrubbing hitching & frame jumps!
    val renderChannel = remember(photoUri) { Channel<RenderRequest>(Channel.CONFLATED) }

    fun pushRender(target: DevelopSettings, draft: Boolean, applyCrop: Boolean = shouldApplyCrop) {
        renderChannel.trySend(
            RenderRequest(
                settings = target,
                draft = draft,
                applyCrop = applyCrop,
            ),
        )
    }

    fun updateSettings(
        next: DevelopSettings,
        commitToUndo: Boolean = false,
        skipRender: Boolean = false,
    ) {
        if (commitToUndo && next != settings) {
            undoStack.add(settings)
            if (undoStack.size > 40) undoStack.removeAt(0)
            redoStack.clear()
        }
        settings = next
        if (!skipRender) {
            pushRender(next, draft = !commitToUndo)
        }
        if (commitToUndo) onSettingsSaved(next)
    }

    fun commitCurrent() {
        pushRender(settings, draft = false)
        onSettingsSaved(settings)
    }

    // Single-worker frame loop: zero cancellation thrash
    LaunchedEffect(photoUri, isEngineReady) {
        if (!isEngineReady) return@LaunchedEffect
        for (firstReq in renderChannel) {
            var req = firstReq
            if (!req.draft) {
                delay(55)
                // If a newer draft or final request arrived while settling, supersede it immediately
                renderChannel.tryReceive().getOrNull()?.let { newer -> req = newer }
            }
            val frame = controller.renderPreview(
                settings = req.settings,
                draft = req.draft,
                maxEdge = if (req.draft) 480 else 1440,
                applyCrop = req.applyCrop,
            )
            if (frame != null) {
                renderedBitmap = frame.bitmap
                if (frame.histogram.hasData()) {
                    histogram = frame.histogram
                }
            }
        }
    }

    // Instant visual open: display sampled bitmap immediately while Rust decodes proxy in background
    LaunchedEffect(photoUri) {
        isEngineReady = false
        val quickPreview = mediaRepo.decodeSampledBitmap(photoUri, 1440)
        originalBitmap = quickPreview
        if (renderedBitmap == null && quickPreview != null) {
            renderedBitmap = quickPreview
        }
        val rawBytes = mediaRepo.readBoundedBytes(photoUri)
        controller.loadPhoto(photoUri, rawBytes, quickPreview, maxProxyEdge = 1680)
        isEngineReady = true
        pushRender(settings, draft = false, applyCrop = true)
    }

    // Re-render cleanly when entering/leaving Crop mode, and reset zoom so handles align 1:1
    LaunchedEffect(activeTab, cropSubMode) {
        if (inCropMode || inMaskEditMode) {
            targetZoom = 1f
            panOffset = Offset.Zero
        }
        if (isEngineReady) {
            pushRender(settings, draft = false, applyCrop = shouldApplyCrop)
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            renderChannel.close()
            onSettingsSaved(settings)
            controller.unload()
        }
    }

    // Canvas backdrop: optically neutral charcoal in dark mode, neutral museum slate in light mode
    val stageBackdrop = if (tokens.isDark) Color(0xFF07080B) else Color(0xFFE6E9EF)
    val activeBitmap = if (showOriginal) originalBitmap else (renderedBitmap ?: originalBitmap)
    val bmpWidth = activeBitmap?.width ?: originalBitmap?.width ?: 1
    val bmpHeight = activeBitmap?.height ?: originalBitmap?.height ?: 1
    val imgAspect = (bmpWidth.toFloat() / bmpHeight.toFloat().coerceAtLeast(1f)).coerceAtLeast(0.1f)

    // Smooth GPU rotation & auto-inscribed scale while in Crop mode for 120fps Straighten feel
    val liveStraightenAngle = if (inCropMode && !showOriginal) settings.crop.geometry.angle else 0f
    val liveStraightenScale = if (inCropMode && !showOriginal && abs(liveStraightenAngle) > 0.05f) {
        CropMath.inscribedRotationScale(liveStraightenAngle, imgAspect)
    } else {
        1f
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bgBase)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // 1. Compact, Theme-Adaptive Top Studio Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp)
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                StudioIconPill(
                    icon = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = "Done",
                    tint = tokens.textPrimary,
                    tokens = tokens,
                    onClick = {
                        onSettingsSaved(settings)
                        onClose()
                    },
                )
                Row(
                    modifier = Modifier
                        .height(36.dp)
                        .clip(RoundedCornerShape(18.dp))
                        .background(tokens.bgElevated)
                        .border(1.dp, tokens.borderSubtle, RoundedCornerShape(18.dp))
                        .padding(horizontal = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .clickable(enabled = undoStack.isNotEmpty()) {
                                redoStack.add(settings)
                                val prev = undoStack.removeAt(undoStack.lastIndex)
                                settings = prev
                                pushRender(prev, draft = false)
                                onSettingsSaved(prev)
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.AutoMirrored.Rounded.Undo,
                            contentDescription = "Undo",
                            tint = if (undoStack.isNotEmpty()) tokens.textPrimary else tokens.textTertiary.copy(alpha = 0.45f),
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .clickable(enabled = redoStack.isNotEmpty()) {
                                undoStack.add(settings)
                                val next = redoStack.removeAt(redoStack.lastIndex)
                                settings = next
                                pushRender(next, draft = false)
                                onSettingsSaved(next)
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.AutoMirrored.Rounded.Redo,
                            contentDescription = "Redo",
                            tint = if (redoStack.isNotEmpty()) tokens.textPrimary else tokens.textTertiary.copy(alpha = 0.45f),
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                StudioIconPill(
                    icon = Icons.Rounded.BarChart,
                    contentDescription = "Toggle histogram",
                    tint = if (showHistogram) tokens.accent else tokens.textSecondary,
                    active = showHistogram,
                    tokens = tokens,
                    onClick = { showHistogram = !showHistogram },
                )
                StudioIconPill(
                    icon = Icons.Rounded.AutoFixHigh,
                    contentDescription = "Auto enhance",
                    tint = tokens.textPrimary,
                    tokens = tokens,
                    onClick = {
                        performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
                        scope.launch {
                            val enhanced = controller.autoEnhance(settings)
                            updateSettings(enhanced, commitToUndo = true)
                        }
                    },
                )
                Box {
                    StudioIconPill(
                        icon = Icons.Rounded.MoreVert,
                        contentDescription = "More tools",
                        tint = tokens.textSecondary,
                        tokens = tokens,
                        onClick = { showOverflowMenu = true },
                    )
                    DropdownMenu(
                        expanded = showOverflowMenu,
                        onDismissRequest = { showOverflowMenu = false },
                        modifier = Modifier.background(tokens.bgElevated),
                    ) {
                        DropdownMenuItem(
                            text = { Text("Copy Recipe", color = tokens.textPrimary) },
                            leadingIcon = { Icon(Icons.Rounded.ContentCopy, null, tint = tokens.textSecondary) },
                            onClick = {
                                showOverflowMenu = false
                                onCopyRecipe(settings)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Save as Custom Recipe", color = tokens.textPrimary) },
                            leadingIcon = { Icon(Icons.Rounded.BookmarkAdd, null, tint = tokens.textSecondary) },
                            onClick = {
                                showOverflowMenu = false
                                showSaveRecipeDialog = true
                            },
                        )
                        DropdownMenuItem(
                            text = {
                                Text(
                                    "Reset All Edits",
                                    color = if (settings.isModified) tokens.danger else tokens.textTertiary,
                                )
                            },
                            enabled = settings.isModified,
                            leadingIcon = {
                                Icon(
                                    Icons.Rounded.RestartAlt,
                                    null,
                                    tint = if (settings.isModified) tokens.danger else tokens.textTertiary,
                                )
                            },
                            onClick = {
                                showOverflowMenu = false
                                performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
                                updateSettings(DevelopSettings.DEFAULT, commitToUndo = true)
                                activeRecipe = null
                                activeAspect = "free"
                                aspectPortrait = false
                            },
                        )
                    }
                }

                // Crisp single-line Export pill
                Box(
                    modifier = Modifier
                        .height(36.dp)
                        .clip(RoundedCornerShape(18.dp))
                        .background(tokens.accent)
                        .clickable { showExportSheet = true }
                        .padding(horizontal = 14.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Export",
                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                        color = tokens.accentOn,
                        maxLines = 1,
                        softWrap = false,
                    )
                }
            }
        }

        // 2. Hero Live Photograph Canvas Stage
        val gesturesBlockedByOverlay = inCropMode || inMaskEditMode
        val stagePaddingDp = if (gesturesBlockedByOverlay) 16f else 6f

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .padding(horizontal = 10.dp, vertical = 4.dp)
                .clip(RoundedCornerShape(18.dp))
                .background(stageBackdrop)
                .pointerInput(gesturesBlockedByOverlay) {
                    if (!gesturesBlockedByOverlay) {
                        detectTapGestures(
                            onDoubleTap = {
                                isPinching = false
                                if (targetZoom > 1.15f) {
                                    targetZoom = 1f
                                    panOffset = Offset.Zero
                                } else {
                                    targetZoom = 2.4f
                                }
                            },
                            onPress = {
                                val holdJob = scope.launch {
                                    delay(160)
                                    showOriginal = true
                                }
                                tryAwaitRelease()
                                holdJob.cancel()
                                showOriginal = false
                            },
                        )
                    }
                }
                .pointerInput(gesturesBlockedByOverlay) {
                    if (!gesturesBlockedByOverlay) {
                        detectTransformGestures { _, pan, zoom, _ ->
                            isPinching = true
                            val next = (targetZoom * zoom).coerceIn(1f, 6f)
                            targetZoom = next
                            if (next > 1.02f) {
                                val maxX = (size.width * (next - 1f)) / 2f
                                val maxY = (size.height * (next - 1f)) / 2f
                                panOffset = Offset(
                                    (panOffset.x + pan.x).coerceIn(-maxX, maxX),
                                    (panOffset.y + pan.y).coerceIn(-maxY, maxY),
                                )
                            } else {
                                panOffset = Offset.Zero
                            }
                        }
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            if (activeBitmap != null) {
                Image(
                    bitmap = activeBitmap.asImageBitmap(),
                    contentDescription = photoDisplayName,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(stagePaddingDp.dp)
                        .graphicsLayer {
                            val combinedScale = effectiveZoom * liveStraightenScale
                            scaleX = combinedScale
                            scaleY = combinedScale
                            rotationZ = liveStraightenAngle
                            translationX = panOffset.x
                            translationY = panOffset.y
                        },
                )
            } else {
                CircularProgressIndicator(
                    color = tokens.accent,
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(28.dp),
                )
            }

            // Precision Crop Overlay (1:1 aligned to fitted image bounds, aspect-lock aware)
            if (inCropMode && !showOriginal && activeBitmap != null) {
                val lockedAspect = CropMath.aspectRatioFor(activeAspect, imgAspect, aspectPortrait)
                CropStudioOverlay(
                    rect = settings.crop.geometry.rect,
                    imageWidth = bmpWidth,
                    imageHeight = bmpHeight,
                    lockedAspect = lockedAspect,
                    isStraightening = isStraightening,
                    stagePaddingDp = stagePaddingDp,
                    tokens = tokens,
                    onRectChange = { nextRect ->
                        // Update crop rect smoothly without re-rendering full pixels on every pixel of drag!
                        updateSettings(
                            settings.copy(
                                crop = settings.crop.copy(
                                    geometry = settings.crop.geometry.copy(rect = nextRect),
                                ),
                            ),
                            commitToUndo = false,
                            skipRender = true,
                        )
                    },
                    onCommit = {
                        onSettingsSaved(settings)
                    },
                )
            }

            // Precision Mask Overlay (1:1 aligned to fitted image bounds, draggable handles)
            if (inMaskEditMode && !showOriginal && activeBitmap != null) {
                val selectedMask = settings.masks.firstOrNull { it.id == activeMaskId }
                    ?: settings.masks.firstOrNull()
                if (selectedMask != null) {
                    MaskStudioOverlay(
                        mask = selectedMask,
                        imageWidth = bmpWidth,
                        imageHeight = bmpHeight,
                        stagePaddingDp = stagePaddingDp,
                        tokens = tokens,
                        onMaskMove = { updated ->
                            val nextMasks = settings.masks.map { if (it.id == updated.id) updated else it }
                            updateSettings(settings.copy(masks = nextMasks), commitToUndo = false)
                        },
                        onCommit = { commitCurrent() },
                    )
                }
            }

            // Live RGB Histogram Overlay
            androidx.compose.animation.AnimatedVisibility(
                visible = showHistogram && histogram.hasData() && !showOriginal && !inCropMode,
                enter = fadeIn(tween(160)),
                exit = fadeOut(tween(140)),
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(10.dp),
            ) {
                LiveRgbHistogram(histogram = histogram, tokens = tokens)
            }

            // Before/After Original Pill
            androidx.compose.animation.AnimatedVisibility(
                visible = showOriginal,
                enter = fadeIn(tween(110)),
                exit = fadeOut(tween(110)),
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(12.dp))
                        .background(Color.Black.copy(alpha = 0.72f))
                        .border(1.dp, Color.White.copy(alpha = 0.16f), RoundedCornerShape(12.dp))
                        .padding(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Text(
                        text = "ORIGINAL",
                        style = MaterialTheme.typography.labelSmall.copy(
                            fontFamily = GalleriaMonoFont,
                            letterSpacing = 1.sp,
                        ),
                        color = Color.White,
                    )
                }
            }
        }

        // 3. Tactile Studio Control Sheet (Zero Scroll Fighting — Parameter Carousel + Precision Dial)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .background(tokens.bgElevated)
                .border(
                    width = 1.dp,
                    color = tokens.borderSubtle,
                    shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
                ),
        ) {
            Spacer(Modifier.height(10.dp))

            // Active Tab Studio Controls
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(240.dp),
                contentAlignment = Alignment.Center,
            ) {
                AnimatedContent(
                    targetState = activeTab,
                    transitionSpec = { fadeIn(tween(140)) togetherWith fadeOut(tween(100)) },
                    label = "darkroomTabContent",
                ) { tab ->
                    when (tab) {
                        DarkroomTab.LOOKS -> LooksDialPanel(
                            customPresets = customPresets,
                            activeRecipe = activeRecipe,
                            recipeAmount = recipeAmount,
                            tokens = tokens,
                            onSelectRecipe = { recipe ->
                                activeRecipe = recipe
                                recipeAmount = 100f
                                updateSettings(
                                    BuiltInRecipes.applyRecipeCleanly(settings, recipe, 100f),
                                    commitToUndo = true,
                                )
                            },
                            onSelectCustomPreset = { preset ->
                                DevelopSettings.fromJson(preset.settingsJson)?.let { parsed ->
                                    val custom = FilmRecipe(preset.id, preset.name, "Custom", 0xFF7EB2FFL, parsed)
                                    activeRecipe = custom
                                    recipeAmount = 100f
                                    updateSettings(
                                        BuiltInRecipes.applyRecipeCleanly(settings, custom, 100f),
                                        commitToUndo = true,
                                    )
                                }
                            },
                            onAmountChange = { nextAmt ->
                                recipeAmount = nextAmt
                                activeRecipe?.let { r ->
                                    updateSettings(
                                        BuiltInRecipes.applyRecipeCleanly(settings, r, nextAmt),
                                        commitToUndo = false,
                                    )
                                }
                            },
                            onCommit = { commitCurrent() },
                            onSaveCustom = { showSaveRecipeDialog = true },
                        )

                        DarkroomTab.TONE -> ToneDialPanel(
                            settings = settings,
                            subMode = toneSubMode,
                            selectedParamId = selectedToneParam,
                            curveChannel = curveChannel,
                            tokens = tokens,
                            onSubModeChange = { toneSubMode = it },
                            onSelectParam = { selectedToneParam = it },
                            onCurveChannelChange = { curveChannel = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.COLOR -> ColorDialPanel(
                            settings = settings,
                            subMode = colorSubMode,
                            hslBandIndex = hslBandIndex,
                            hslChannelMode = hslChannelMode,
                            gradeZone = gradeZone,
                            tokens = tokens,
                            onSubModeChange = { colorSubMode = it },
                            onHslBandChange = { hslBandIndex = it },
                            onHslChannelModeChange = { hslChannelMode = it },
                            onGradeZoneChange = { gradeZone = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.DETAIL -> DetailDialPanel(
                            settings = settings,
                            selectedParamId = selectedDetailParam,
                            tokens = tokens,
                            onSelectParam = { selectedDetailParam = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.CROP -> CropAndMasksDialPanel(
                            settings = settings,
                            subMode = cropSubMode,
                            activeAspect = activeAspect,
                            aspectPortrait = aspectPortrait,
                            activeMaskId = activeMaskId,
                            selectedMaskParam = selectedMaskParam,
                            tokens = tokens,
                            onSubModeChange = { cropSubMode = it },
                            onAspectSelected = { aspectKey ->
                                activeAspect = aspectKey
                                val nextRect = CropMath.computeAspectCropRect(
                                    aspectKey = aspectKey,
                                    imageAspect = imgAspect,
                                    portrait = aspectPortrait,
                                )
                                updateSettings(
                                    settings.copy(
                                        crop = settings.crop.copy(
                                            geometry = settings.crop.geometry.copy(rect = nextRect),
                                        ),
                                    ),
                                    commitToUndo = true,
                                    skipRender = true,
                                )
                            },
                            onToggleAspectOrientation = {
                                val nextPortrait = !aspectPortrait
                                aspectPortrait = nextPortrait
                                val nextRect = CropMath.computeAspectCropRect(
                                    aspectKey = activeAspect,
                                    imageAspect = imgAspect,
                                    portrait = nextPortrait,
                                )
                                updateSettings(
                                    settings.copy(
                                        crop = settings.crop.copy(
                                            geometry = settings.crop.geometry.copy(rect = nextRect),
                                        ),
                                    ),
                                    commitToUndo = true,
                                    skipRender = true,
                                )
                            },
                            onRotate90 = {
                                performDialHaptic(view, DialHapticEvent.TICK)
                                val idx = OrientationSteps.indexOf(settings.orientation).coerceAtLeast(0)
                                val nextOrient = OrientationSteps[(idx + 1) % OrientationSteps.size]
                                updateSettings(settings.copy(orientation = nextOrient), commitToUndo = true)
                            },
                            onStraightenChange = { deg ->
                                // Instant 120fps GPU preview while dragging straighten dial!
                                updateSettings(
                                    settings.copy(
                                        crop = settings.crop.copy(
                                            geometry = settings.crop.geometry.copy(angle = deg),
                                        ),
                                    ),
                                    commitToUndo = false,
                                    skipRender = true,
                                )
                            },
                            onStraightenDraggingChange = { dragging ->
                                isStraightening = dragging
                            },
                            onStraightenFinished = {
                                onSettingsSaved(settings)
                            },
                            onResetCrop = {
                                performDialHaptic(view, DialHapticEvent.ZERO_DETENT)
                                activeAspect = "free"
                                aspectPortrait = false
                                updateSettings(
                                    settings.copy(crop = DevCrop(), orientation = "Normal"),
                                    commitToUndo = true,
                                )
                            },
                            onSelectMask = { activeMaskId = it },
                            onSelectMaskParam = { selectedMaskParam = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )
                    }
                }
            }

            // 4. Clean 5-Tab Bottom Dock (All 5 visible simultaneously)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(tokens.bgBase.copy(alpha = if (tokens.isDark) 0.72f else 0.92f))
                    .border(width = 1.dp, color = tokens.borderSubtle, shape = RoundedCornerShape(0.dp))
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DarkroomTab.entries.forEach { tab ->
                    val selected = tab == activeTab
                    val hasEdits = tabHasActiveEdits(tab, settings)
                    val bg by animateColorAsState(
                        targetValue = if (selected) tokens.accentSubtle else Color.Transparent,
                        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
                        label = "tabBg",
                    )
                    val fg by animateColorAsState(
                        targetValue = if (selected) tokens.accent else tokens.textSecondary,
                        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
                        label = "tabFg",
                    )
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(16.dp))
                            .background(bg)
                            .clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = null,
                            ) {
                                if (!selected) activeTab = tab
                            }
                            .padding(vertical = 6.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Box {
                            Icon(
                                imageVector = tab.icon,
                                contentDescription = tab.label,
                                tint = fg,
                                modifier = Modifier.size(19.dp),
                            )
                            if (hasEdits) {
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.TopEnd)
                                        .size(5.dp)
                                        .clip(CircleShape)
                                        .background(tokens.accent),
                                )
                            }
                        }
                        Text(
                            text = tab.label,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontSize = 10.sp,
                                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                            ),
                            color = fg,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }

    // Theme-Adaptive Export Bottom Sheet
    if (showExportSheet) {
        DarkroomExportSheet(
            engineLabel = controller.engineLabel,
            isExporting = isExporting,
            tokens = tokens,
            onDismiss = { if (!isExporting) showExportSheet = false },
            onExport = { format, quality, maxEdge, share ->
                scope.launch {
                    isExporting = true
                    val rawBytes = mediaRepo.readBoundedBytes(photoUri)
                    val fallbackFull = mediaRepo.decodeSampledBitmap(photoUri, if (maxEdge > 0) maxEdge else 3200)
                    val exported = controller.exportBytes(
                        sourceBytes = rawBytes,
                        fallbackFullBitmap = fallbackFull,
                        settings = settings,
                        options = ExportOptions(format = format, quality = quality, maxLongEdge = maxEdge),
                    )
                    isExporting = false
                    showExportSheet = false
                    if (exported == null || exported.isEmpty()) {
                        onExportedMessage("Export failed — please try again")
                        return@launch
                    }
                    val ext = if (format == "png") "png" else "jpg"
                    val mime = if (format == "png") "image/png" else "image/jpeg"
                    val base = photoDisplayName.substringBeforeLast('.').ifBlank { "galleria_edit" }
                    val fileName = "${base}_edited.$ext"
                    if (share) {
                        val shareIntent = mediaRepo.shareImageBytes(exported, fileName, mime)
                        if (shareIntent != null) {
                            onShareIntent(Intent.createChooser(shareIntent, "Share developed photograph"))
                        }
                    } else {
                        val savedUri = mediaRepo.saveImageToGallery(exported, fileName, mime)
                        onExportedMessage(
                            if (savedUri != null) "Saved to Pictures/Galleria"
                            else "Could not save to gallery",
                        )
                    }
                }
            },
        )
    }

    // Theme-Adaptive Save Custom Recipe Dialog
    if (showSaveRecipeDialog) {
        AlertDialog(
            onDismissRequest = { showSaveRecipeDialog = false },
            containerColor = tokens.bgElevated,
            titleContentColor = tokens.textPrimary,
            textContentColor = tokens.textSecondary,
            title = { Text("Save Custom Film Recipe") },
            text = {
                OutlinedTextField(
                    value = customRecipeName,
                    onValueChange = { customRecipeName = it.take(40) },
                    label = { Text("Recipe Name") },
                    singleLine = true,
                )
            },
            confirmButton = {
                TextButton(
                    enabled = customRecipeName.isNotBlank(),
                    onClick = {
                        onSaveCustomRecipe(customRecipeName.trim(), settings)
                        customRecipeName = ""
                        showSaveRecipeDialog = false
                    },
                ) {
                    Text("Save", color = tokens.accent)
                }
            },
            dismissButton = {
                TextButton(onClick = { showSaveRecipeDialog = false }) {
                    Text("Cancel", color = tokens.textSecondary)
                }
            },
        )
    }
}

// =========================================================================
// TAB 1: LOOKS (Film Recipe Cards + Intensity Tactile Dial)
// =========================================================================

@Composable
private fun LooksDialPanel(
    customPresets: List<CustomPresetEntity>,
    activeRecipe: FilmRecipe?,
    recipeAmount: Float,
    tokens: GalleriaTokens,
    onSelectRecipe: (FilmRecipe) -> Unit,
    onSelectCustomPreset: (CustomPresetEntity) -> Unit,
    onAmountChange: (Float) -> Unit,
    onCommit: () -> Unit,
    onSaveCustom: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Column {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 2.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "FILM RECIPES",
                    style = MaterialTheme.typography.labelSmall.copy(
                        letterSpacing = 1.1.sp,
                        fontWeight = FontWeight.Bold,
                    ),
                    color = tokens.textTertiary,
                )
                Text(
                    text = "+ Save Current",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = tokens.accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(onClick = onSaveCustom)
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                )
            }
            Spacer(Modifier.height(6.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BuiltInRecipes.ALL.forEach { recipe ->
                    val selected = activeRecipe?.id == recipe.id
                    RecipeCardChip(
                        name = recipe.name,
                        subtitle = recipe.category,
                        swatch = Color(recipe.accentHex),
                        selected = selected,
                        tokens = tokens,
                        onClick = { onSelectRecipe(recipe) },
                    )
                }
                customPresets.forEach { preset ->
                    val selected = activeRecipe?.id == preset.id
                    RecipeCardChip(
                        name = preset.name,
                        subtitle = "Custom",
                        swatch = tokens.accent,
                        selected = selected,
                        tokens = tokens,
                        onClick = { onSelectCustomPreset(preset) },
                    )
                }
            }
        }

        if (activeRecipe != null) {
            TactileHorizontalDial(
                label = "${activeRecipe.name} Intensity",
                value = recipeAmount,
                min = 0f,
                max = 150f,
                defaultValue = 100f,
                totalTicks = 60,
                majorTickEvery = 5,
                valueFormatter = { "${it.roundToInt()}%" },
                onValueChange = onAmountChange,
                onValueChangeFinished = onCommit,
                tokens = tokens,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(82.dp)
                    .padding(horizontal = 24.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "Select a film recipe above to emulate its stock curve, then dial its intensity.",
                    style = MaterialTheme.typography.bodySmall,
                    color = tokens.textTertiary,
                )
            }
        }
    }
}

@Composable
private fun RecipeCardChip(
    name: String,
    subtitle: String,
    swatch: Color,
    selected: Boolean,
    tokens: GalleriaTokens,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(102.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(if (selected) tokens.accentSubtle else tokens.bgSurface)
            .border(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) tokens.accent else tokens.borderSubtle,
                shape = RoundedCornerShape(16.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp),
    ) {
        Box(
            modifier = Modifier
                .size(16.dp)
                .clip(CircleShape)
                .background(swatch)
                .border(1.dp, Color.White.copy(alpha = 0.28f), CircleShape),
        )
        Column {
            Text(
                text = name,
                style = MaterialTheme.typography.labelMedium.copy(
                    fontWeight = if (selected) FontWeight.Bold else FontWeight.SemiBold,
                ),
                color = if (selected) tokens.accent else tokens.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
                color = tokens.textTertiary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

// =========================================================================
// TAB 2: TONE (Circular Parameter Carousel + Tactile Dial / Tone Curve)
// =========================================================================

@Composable
private fun ToneDialPanel(
    settings: DevelopSettings,
    subMode: Int,
    selectedParamId: String,
    curveChannel: Int,
    tokens: GalleriaTokens,
    onSubModeChange: (Int) -> Unit,
    onSelectParam: (String) -> Unit,
    onCurveChannelChange: (Int) -> Unit,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            SegmentedPillBar(
                options = listOf("Adjust", "Tone Curve"),
                selectedIndex = subMode,
                tokens = tokens,
                onSelect = onSubModeChange,
            )
            val isBw = settings.treatment == "bw"
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (isBw) tokens.accent else tokens.bgSurface)
                    .border(
                        1.dp,
                        if (isBw) tokens.accent else tokens.borderSubtle,
                        RoundedCornerShape(14.dp),
                    )
                    .clickable {
                        onChange(settings.copy(treatment = if (isBw) "color" else "bw"), true)
                    }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            ) {
                Text(
                    text = "B&W",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold),
                    color = if (isBw) tokens.accentOn else tokens.textSecondary,
                )
            }
        }

        if (subMode == 0) {
            val toneItems = listOf(
                DialParameterItem(
                    id = "exposure",
                    label = "Exposure",
                    icon = Icons.Rounded.WbSunny,
                    value = settings.light.exposure,
                    min = -5f,
                    max = 5f,
                    defaultValue = 0f,
                    shortValue = String.format(Locale.US, "%+.1f", settings.light.exposure),
                    fullFormatter = { String.format(Locale.US, "%+.2f EV", it) },
                    totalTicks = 80,
                ),
                DialParameterItem(
                    id = "contrast",
                    label = "Contrast",
                    icon = Icons.Rounded.Contrast,
                    value = settings.light.contrast,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.light.contrast),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                ),
                DialParameterItem(
                    id = "highlights",
                    label = "Highlights",
                    icon = Icons.Rounded.BrightnessHigh,
                    value = settings.light.highlights,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.light.highlights),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                ),
                DialParameterItem(
                    id = "shadows",
                    label = "Shadows",
                    icon = Icons.Rounded.BrightnessLow,
                    value = settings.light.shadows,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.light.shadows),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                ),
                DialParameterItem(
                    id = "whites",
                    label = "Whites",
                    icon = Icons.Rounded.Brightness7,
                    value = settings.light.whites,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.light.whites),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                ),
                DialParameterItem(
                    id = "blacks",
                    label = "Blacks",
                    icon = Icons.Rounded.Brightness2,
                    value = settings.light.blacks,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.light.blacks),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                ),
                DialParameterItem(
                    id = "temp",
                    label = "Temp",
                    icon = Icons.Rounded.Thermostat,
                    value = settings.wb.temp,
                    min = 2000f,
                    max = 12000f,
                    defaultValue = 6500f,
                    shortValue = "${(settings.wb.temp / 100f).roundToInt() / 10f}k",
                    fullFormatter = { "${it.roundToInt()} K" },
                    totalTicks = 80,
                    gradientColors = TempGradient,
                ),
                DialParameterItem(
                    id = "tint",
                    label = "Tint",
                    icon = Icons.Rounded.Colorize,
                    value = settings.wb.tint,
                    min = -150f,
                    max = 150f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.wb.tint),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                    gradientColors = TintGradient,
                ),
                DialParameterItem(
                    id = "vibrance",
                    label = "Vibrance",
                    icon = Icons.Rounded.FilterVintage,
                    value = settings.color.vibrance,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.color.vibrance),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                    gradientColors = SaturationGradient,
                ),
                DialParameterItem(
                    id = "saturation",
                    label = "Saturation",
                    icon = Icons.Rounded.WaterDrop,
                    value = settings.color.saturation,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    shortValue = fmtSigned(settings.color.saturation),
                    fullFormatter = ::fmtSigned,
                    totalTicks = 60,
                    gradientColors = SaturationGradient,
                ),
            )
            val activeItem = toneItems.firstOrNull { it.id == selectedParamId } ?: toneItems.first()

            DialParameterCarousel(
                items = toneItems,
                selectedId = activeItem.id,
                tokens = tokens,
                onSelect = { onSelectParam(it.id) },
            )

            TactileHorizontalDial(
                label = activeItem.label,
                value = activeItem.value,
                min = activeItem.min,
                max = activeItem.max,
                defaultValue = activeItem.defaultValue,
                totalTicks = activeItem.totalTicks,
                majorTickEvery = activeItem.majorTickEvery,
                valueFormatter = activeItem.fullFormatter,
                gradientColors = activeItem.gradientColors,
                tokens = tokens,
                onValueChange = { v ->
                    val next = when (activeItem.id) {
                        "exposure" -> settings.copy(light = settings.light.copy(exposure = v))
                        "contrast" -> settings.copy(light = settings.light.copy(contrast = v))
                        "highlights" -> settings.copy(light = settings.light.copy(highlights = v))
                        "shadows" -> settings.copy(light = settings.light.copy(shadows = v))
                        "whites" -> settings.copy(light = settings.light.copy(whites = v))
                        "blacks" -> settings.copy(light = settings.light.copy(blacks = v))
                        "temp" -> settings.copy(wb = settings.wb.copy(mode = "custom", temp = v))
                        "tint" -> settings.copy(wb = settings.wb.copy(mode = "custom", tint = v))
                        "vibrance" -> settings.copy(color = settings.color.copy(vibrance = v))
                        else -> settings.copy(color = settings.color.copy(saturation = v))
                    }
                    onChange(next, false)
                },
                onValueChangeFinished = onCommit,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        } else {
            val channelColors = listOf(
                if (tokens.isDark) Color.White else Color(0xFF1F2430),
                Color(0xFFFF5E5E),
                Color(0xFF4ADE80),
                Color(0xFF60A5FA),
            )
            val channelLabels = listOf("RGB", "Red", "Green", "Blue")
            val activePoints = when (curveChannel) {
                1 -> settings.curve.red
                2 -> settings.curve.green
                3 -> settings.curve.blue
                else -> settings.curve.master
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(bottom = 6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        channelLabels.forEachIndexed { idx, lbl ->
                            StudioMiniChip(
                                label = lbl,
                                selected = curveChannel == idx,
                                activeColor = channelColors[idx],
                                tokens = tokens,
                                onClick = { onCurveChannelChange(idx) },
                            )
                        }
                    }
                    Text(
                        text = "Reset",
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = tokens.accent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable {
                                val def = DevCurve.DEFAULT_CURVE_POINTS
                                val nextCurve = when (curveChannel) {
                                    1 -> settings.curve.copy(red = def)
                                    2 -> settings.curve.copy(green = def)
                                    3 -> settings.curve.copy(blue = def)
                                    else -> settings.curve.copy(master = def)
                                }
                                onChange(settings.copy(curve = nextCurve), true)
                            }
                            .padding(horizontal = 6.dp, vertical = 3.dp),
                    )
                }

                TouchToneCurveEditor(
                    points = activePoints,
                    accentColor = channelColors[curveChannel],
                    tokens = tokens,
                    onPointsChange = { pts ->
                        val nextCurve = when (curveChannel) {
                            1 -> settings.curve.copy(red = pts)
                            2 -> settings.curve.copy(green = pts)
                            3 -> settings.curve.copy(blue = pts)
                            else -> settings.curve.copy(master = pts)
                        }
                        onChange(settings.copy(curve = nextCurve), false)
                    },
                    onCommit = onCommit,
                    modifier = Modifier.height(132.dp),
                )
            }
        }
    }
}

// =========================================================================
// TAB 3: COLOR (HSL Band Dots + Tactile Dial / Grading Wheels + Luma Dial)
// =========================================================================

@Composable
private fun ColorDialPanel(
    settings: DevelopSettings,
    subMode: Int,
    hslBandIndex: Int,
    hslChannelMode: Int,
    gradeZone: Int,
    tokens: GalleriaTokens,
    onSubModeChange: (Int) -> Unit,
    onHslBandChange: (Int) -> Unit,
    onHslChannelModeChange: (Int) -> Unit,
    onGradeZoneChange: (Int) -> Unit,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            SegmentedPillBar(
                options = listOf("Color Mixer (HSL)", "Grading Wheels"),
                selectedIndex = subMode,
                tokens = tokens,
                onSelect = onSubModeChange,
            )
            if (subMode == 0) {
                val (bandName, _) = HslBandMeta[hslBandIndex.coerceIn(0, HslBandMeta.lastIndex)]
                val bandKey = bandName.lowercase(Locale.US)
                val hsl = settings.mixer[bandKey] ?: DevHsl()
                val bandModified = abs(hsl.hue) > 0.5f || abs(hsl.sat) > 0.5f || abs(hsl.lum) > 0.5f
                if (bandModified) {
                    Text(
                        text = "Reset $bandName",
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = tokens.accent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable {
                                val nextMap = settings.mixer.toMutableMap().apply { put(bandKey, DevHsl()) }
                                onChange(settings.copy(mixer = nextMap), true)
                            }
                            .padding(horizontal = 6.dp, vertical = 3.dp),
                    )
                }
            }
        }

        if (subMode == 0) {
            val (bandName, bandColor) = HslBandMeta[hslBandIndex.coerceIn(0, HslBandMeta.lastIndex)]
            val bandKey = bandName.lowercase(Locale.US)
            val hsl = settings.mixer[bandKey] ?: DevHsl()

            // 8 vivid color channel dots
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                HslBandMeta.forEachIndexed { idx, (name, color) ->
                    val selected = idx == hslBandIndex
                    val bandVal = settings.mixer[name.lowercase(Locale.US)] ?: DevHsl()
                    val modified = abs(bandVal.hue) > 0.5f || abs(bandVal.sat) > 0.5f || abs(bandVal.lum) > 0.5f
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(if (selected) color.copy(alpha = 0.22f) else Color.Transparent)
                            .border(
                                width = if (selected) 2.dp else if (modified) 1.2.dp else 0.dp,
                                color = if (selected) color else if (modified) color.copy(alpha = 0.7f) else Color.Transparent,
                                shape = CircleShape,
                            )
                            .clickable { onHslBandChange(idx) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Box(
                            modifier = Modifier
                                .size(if (selected) 20.dp else 17.dp)
                                .clip(CircleShape)
                                .background(color),
                        )
                    }
                }
            }

            // Hue / Saturation / Luminance mode selector pills
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val modes = listOf(
                    Triple(0, "Hue", fmtSigned(hsl.hue)),
                    Triple(1, "Saturation", fmtSigned(hsl.sat)),
                    Triple(2, "Luminance", fmtSigned(hsl.lum)),
                )
                modes.forEach { (idx, label, readout) ->
                    val sel = hslChannelMode == idx
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .height(32.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(if (sel) bandColor.copy(alpha = 0.18f) else tokens.bgSurface)
                            .border(
                                width = 1.dp,
                                color = if (sel) bandColor else tokens.borderSubtle,
                                shape = RoundedCornerShape(12.dp),
                            )
                            .clickable { onHslChannelModeChange(idx) }
                            .padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = label,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontWeight = if (sel) FontWeight.Bold else FontWeight.Medium,
                            ),
                            color = if (sel) tokens.textPrimary else tokens.textSecondary,
                            maxLines = 1,
                        )
                        Text(
                            text = readout,
                            style = MaterialTheme.typography.labelSmall.copy(
                                fontFamily = GalleriaMonoFont,
                                fontSize = 10.sp,
                            ),
                            color = if (sel) bandColor else tokens.textTertiary,
                            maxLines = 1,
                        )
                    }
                }
            }

            val activeHslVal = when (hslChannelMode) {
                0 -> hsl.hue
                1 -> hsl.sat
                else -> hsl.lum
            }
            val activeHslLabel = when (hslChannelMode) {
                0 -> "$bandName Hue"
                1 -> "$bandName Saturation"
                else -> "$bandName Luminance"
            }
            val activeGradient = when (hslChannelMode) {
                0 -> listOf(
                    HslBandMeta[(hslBandIndex + 7) % 8].second,
                    bandColor,
                    HslBandMeta[(hslBandIndex + 1) % 8].second,
                )
                1 -> listOf(Color(0xFF7B8090), bandColor)
                else -> listOf(Color(0xFF20242C), bandColor, Color(0xFFF2F4F8))
            }

            TactileHorizontalDial(
                label = activeHslLabel,
                value = activeHslVal,
                min = -100f,
                max = 100f,
                defaultValue = 0f,
                totalTicks = 60,
                valueFormatter = ::fmtSigned,
                gradientColors = activeGradient,
                tokens = tokens,
                onValueChange = { v ->
                    val updatedHsl = when (hslChannelMode) {
                        0 -> hsl.copy(hue = v)
                        1 -> hsl.copy(sat = v)
                        else -> hsl.copy(lum = v)
                    }
                    val nextMap = settings.mixer.toMutableMap().apply { put(bandKey, updatedHsl) }
                    onChange(settings.copy(mixer = nextMap), false)
                },
                onValueChangeFinished = onCommit,
                compactHeader = true,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        } else {
            val zones = listOf("Shadows", "Midtones", "Highlights", "Global")
            val wheel = when (gradeZone) {
                0 -> settings.grading.shadows
                1 -> settings.grading.midtones
                2 -> settings.grading.highlights
                else -> settings.grading.global
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                zones.forEachIndexed { idx, lbl ->
                    StudioMiniChip(
                        label = lbl,
                        selected = gradeZone == idx,
                        tokens = tokens,
                        onClick = { onGradeZoneChange(idx) },
                    )
                }
            }

            ColorGradingWheelControl(
                label = "${zones[gradeZone]} Tint",
                wheel = wheel,
                tokens = tokens,
                wheelSize = 84.dp,
                onWheelChange = { w ->
                    val nextG = when (gradeZone) {
                        0 -> settings.grading.copy(shadows = w)
                        1 -> settings.grading.copy(midtones = w)
                        2 -> settings.grading.copy(highlights = w)
                        else -> settings.grading.copy(global = w)
                    }
                    onChange(settings.copy(grading = nextG), false)
                },
                onCommit = onCommit,
            )

            TactileHorizontalDial(
                label = "${zones[gradeZone]} Luminance",
                value = wheel.lum,
                min = -100f,
                max = 100f,
                defaultValue = 0f,
                totalTicks = 60,
                valueFormatter = ::fmtSigned,
                tokens = tokens,
                compactHeader = true,
                onValueChange = { lv ->
                    val nextG = when (gradeZone) {
                        0 -> settings.grading.copy(shadows = wheel.copy(lum = lv))
                        1 -> settings.grading.copy(midtones = wheel.copy(lum = lv))
                        2 -> settings.grading.copy(highlights = wheel.copy(lum = lv))
                        else -> settings.grading.copy(global = wheel.copy(lum = lv))
                    }
                    onChange(settings.copy(grading = nextG), false)
                },
                onValueChangeFinished = onCommit,
                modifier = Modifier.padding(bottom = 6.dp),
            )
        }
    }
}

// =========================================================================
// TAB 4: DETAIL & EFFECTS (Circular Parameter Carousel + Tactile Dial)
// =========================================================================

@Composable
private fun DetailDialPanel(
    settings: DevelopSettings,
    selectedParamId: String,
    tokens: GalleriaTokens,
    onSelectParam: (String) -> Unit,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    val detailItems = listOf(
        DialParameterItem(
            id = "texture",
            label = "Texture",
            icon = Icons.Rounded.Texture,
            value = settings.effects.texture,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            shortValue = fmtSigned(settings.effects.texture),
            fullFormatter = ::fmtSigned,
        ),
        DialParameterItem(
            id = "clarity",
            label = "Clarity",
            icon = Icons.Rounded.LensBlur,
            value = settings.effects.clarity,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            shortValue = fmtSigned(settings.effects.clarity),
            fullFormatter = ::fmtSigned,
        ),
        DialParameterItem(
            id = "dehaze",
            label = "Dehaze",
            icon = Icons.Rounded.CloudQueue,
            value = settings.effects.dehaze,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            shortValue = fmtSigned(settings.effects.dehaze),
            fullFormatter = ::fmtSigned,
        ),
        DialParameterItem(
            id = "sharpen",
            label = "Sharpen",
            icon = Icons.Rounded.Details,
            value = settings.detail.sharpenAmount,
            min = 0f,
            max = 150f,
            defaultValue = 0f,
            shortValue = "${settings.detail.sharpenAmount.roundToInt()}",
            fullFormatter = { "${it.roundToInt()}" },
        ),
        DialParameterItem(
            id = "luma_nr",
            label = "Luma NR",
            icon = Icons.Rounded.BlurOn,
            value = settings.detail.nrLuminance,
            min = 0f,
            max = 100f,
            defaultValue = 0f,
            shortValue = "${settings.detail.nrLuminance.roundToInt()}",
            fullFormatter = { "${it.roundToInt()}" },
        ),
        DialParameterItem(
            id = "color_nr",
            label = "Color NR",
            icon = Icons.Rounded.BlurCircular,
            value = settings.detail.nrColor,
            min = 0f,
            max = 100f,
            defaultValue = 0f,
            shortValue = "${settings.detail.nrColor.roundToInt()}",
            fullFormatter = { "${it.roundToInt()}" },
        ),
        DialParameterItem(
            id = "vignette",
            label = "Vignette",
            icon = Icons.Rounded.Vignette,
            value = settings.vignette.amount,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            shortValue = fmtSigned(settings.vignette.amount),
            fullFormatter = ::fmtSigned,
        ),
        DialParameterItem(
            id = "midpoint",
            label = "Midpoint",
            icon = Icons.Rounded.RadioButtonUnchecked,
            value = settings.vignette.midpoint,
            min = 0f,
            max = 100f,
            defaultValue = 50f,
            shortValue = "${settings.vignette.midpoint.roundToInt()}",
            fullFormatter = { "${it.roundToInt()}" },
        ),
        DialParameterItem(
            id = "feather",
            label = "Feather",
            icon = Icons.Rounded.BlurCircular,
            value = settings.vignette.feather,
            min = 0f,
            max = 100f,
            defaultValue = 50f,
            shortValue = "${settings.vignette.feather.roundToInt()}",
            fullFormatter = { "${it.roundToInt()}" },
        ),
        DialParameterItem(
            id = "grain",
            label = "Grain",
            icon = Icons.Rounded.Grain,
            value = settings.grain.amount,
            min = 0f,
            max = 100f,
            defaultValue = 0f,
            shortValue = "${settings.grain.amount.roundToInt()}",
            fullFormatter = { "${it.roundToInt()}" },
        ),
        DialParameterItem(
            id = "grain_size",
            label = "Grain Size",
            icon = Icons.Rounded.ScatterPlot,
            value = settings.grain.size,
            min = 0f,
            max = 100f,
            defaultValue = 25f,
            shortValue = "${settings.grain.size.roundToInt()}",
            fullFormatter = { "${it.roundToInt()}" },
        ),
    )

    val activeItem = detailItems.firstOrNull { it.id == selectedParamId } ?: detailItems.first()

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 18.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "PRESENCE · OPTICS · FILM GRAIN",
                style = MaterialTheme.typography.labelSmall.copy(
                    letterSpacing = 1.05.sp,
                    fontWeight = FontWeight.Bold,
                ),
                color = tokens.textTertiary,
            )
        }

        DialParameterCarousel(
            items = detailItems,
            selectedId = activeItem.id,
            tokens = tokens,
            onSelect = { onSelectParam(it.id) },
        )

        TactileHorizontalDial(
            label = activeItem.label,
            value = activeItem.value,
            min = activeItem.min,
            max = activeItem.max,
            defaultValue = activeItem.defaultValue,
            totalTicks = activeItem.totalTicks,
            majorTickEvery = activeItem.majorTickEvery,
            valueFormatter = activeItem.fullFormatter,
            tokens = tokens,
            onValueChange = { v ->
                val next = when (activeItem.id) {
                    "texture" -> settings.copy(effects = settings.effects.copy(texture = v))
                    "clarity" -> settings.copy(effects = settings.effects.copy(clarity = v))
                    "dehaze" -> settings.copy(effects = settings.effects.copy(dehaze = v))
                    "sharpen" -> settings.copy(detail = settings.detail.copy(sharpenAmount = v))
                    "luma_nr" -> settings.copy(detail = settings.detail.copy(nrLuminance = v))
                    "color_nr" -> settings.copy(detail = settings.detail.copy(nrColor = v))
                    "vignette" -> settings.copy(vignette = settings.vignette.copy(amount = v))
                    "midpoint" -> settings.copy(vignette = settings.vignette.copy(midpoint = v))
                    "feather" -> settings.copy(vignette = settings.vignette.copy(feather = v))
                    "grain" -> settings.copy(grain = settings.grain.copy(amount = v))
                    else -> settings.copy(grain = settings.grain.copy(size = v))
                }
                onChange(next, false)
            },
            onValueChangeFinished = onCommit,
            modifier = Modifier.padding(bottom = 8.dp),
        )
    }
}

// =========================================================================
// TAB 5: CROP, STRAIGHTEN & LOCAL MASKS
// =========================================================================

@Composable
private fun CropAndMasksDialPanel(
    settings: DevelopSettings,
    subMode: Int,
    activeAspect: String,
    aspectPortrait: Boolean,
    activeMaskId: Long?,
    selectedMaskParam: String,
    tokens: GalleriaTokens,
    onSubModeChange: (Int) -> Unit,
    onAspectSelected: (String) -> Unit,
    onToggleAspectOrientation: () -> Unit,
    onRotate90: () -> Unit,
    onStraightenChange: (Float) -> Unit,
    onStraightenDraggingChange: (Boolean) -> Unit,
    onStraightenFinished: () -> Unit,
    onResetCrop: () -> Unit,
    onSelectMask: (Long?) -> Unit,
    onSelectMaskParam: (String) -> Unit,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            SegmentedPillBar(
                options = listOf("Crop & Rotate", "Local Masks"),
                selectedIndex = subMode,
                tokens = tokens,
                onSelect = onSubModeChange,
            )

            if (subMode == 0) {
                val cropModified = settings.crop != DevCrop() || settings.orientation != "Normal"
                if (cropModified) {
                    Text(
                        text = "Reset",
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = tokens.accent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable(onClick = onResetCrop)
                            .padding(horizontal = 8.dp, vertical = 3.dp),
                    )
                }
            }
        }

        if (subMode == 0) {
            // Aspect ratio chips + Portrait/Landscape swap button for non-square locked presets
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val aspects = listOf(
                    "free" to "Free",
                    "original" to "Original",
                    "1:1" to "1:1",
                    "4:5" to if (aspectPortrait) "4:5" else "5:4",
                    "3:2" to if (aspectPortrait) "2:3" else "3:2",
                    "16:9" to if (aspectPortrait) "9:16" else "16:9",
                )
                aspects.forEach { (key, label) ->
                    StudioMiniChip(
                        label = label,
                        selected = activeAspect == key,
                        tokens = tokens,
                        onClick = { onAspectSelected(key) },
                    )
                }
                if (activeAspect in setOf("4:5", "3:2", "16:9")) {
                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(tokens.accentSubtle)
                            .border(1.dp, tokens.accent.copy(alpha = 0.45f), CircleShape)
                            .clickable(onClick = onToggleAspectOrientation),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.Rounded.SwapHoriz,
                            contentDescription = "Flip aspect orientation",
                            tint = tokens.accent,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }

            // Geometry quick actions: Rotate 90° / Flip H / Flip V
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                GeometryButton(
                    icon = Icons.Rounded.RotateRight,
                    label = "Rotate 90°",
                    tokens = tokens,
                    modifier = Modifier.weight(1f),
                    onClick = onRotate90,
                )
                GeometryButton(
                    icon = Icons.Rounded.Flip,
                    label = "Flip H",
                    active = settings.crop.flipH,
                    tokens = tokens,
                    modifier = Modifier.weight(1f),
                    onClick = {
                        onChange(settings.copy(crop = settings.crop.copy(flipH = !settings.crop.flipH)), true)
                    },
                )
                GeometryButton(
                    icon = Icons.Rounded.Flip,
                    label = "Flip V",
                    active = settings.crop.flipV,
                    tokens = tokens,
                    modifier = Modifier.weight(1f),
                    onClick = {
                        onChange(settings.copy(crop = settings.crop.copy(flipV = !settings.crop.flipV)), true)
                    },
                )
            }

            // Precision Straighten Mechanical Dial (-45° to +45°, 90 ticks = 1° per tick!)
            TactileHorizontalDial(
                label = "Straighten",
                value = settings.crop.geometry.angle,
                min = -45f,
                max = 45f,
                defaultValue = 0f,
                totalTicks = 90,
                majorTickEvery = 5,
                valueFormatter = { String.format(Locale.US, "%+.1f°", it) },
                onValueChange = onStraightenChange,
                onValueChangeFinished = onStraightenFinished,
                onDraggingChange = onStraightenDraggingChange,
                tokens = tokens,
                compactHeader = true,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        } else {
            // Local Masks Sub-mode
            val active = settings.masks.firstOrNull { it.id == activeMaskId } ?: settings.masks.firstOrNull()

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(7.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                StudioMiniChip(
                    label = "+ Radial",
                    selected = false,
                    tokens = tokens,
                    onClick = {
                        if (settings.masks.size < 8) {
                            val nextId = (settings.masks.maxOfOrNull { it.id } ?: 0L) + 1L
                            val next = DevMask(
                                id = nextId,
                                name = "Radial $nextId",
                                components = listOf(
                                    DevMaskComponent(
                                        shape = DevMaskShape(
                                            kind = "radial",
                                            center = DevPoint(0.5f, 0.5f),
                                            rx = 0.28f,
                                            ry = 0.24f,
                                            feather = 50f,
                                        ),
                                    ),
                                ),
                                adjust = mapOf("exposure" to 0.35f),
                            )
                            onSelectMask(next.id)
                            onChange(settings.copy(masks = settings.masks + next), true)
                        }
                    },
                )
                StudioMiniChip(
                    label = "+ Linear",
                    selected = false,
                    tokens = tokens,
                    onClick = {
                        if (settings.masks.size < 8) {
                            val nextId = (settings.masks.maxOfOrNull { it.id } ?: 0L) + 1L
                            val next = DevMask(
                                id = nextId,
                                name = "Linear $nextId",
                                components = listOf(
                                    DevMaskComponent(
                                        shape = DevMaskShape(
                                            kind = "linear",
                                            start = DevPoint(0.5f, 0.15f),
                                            end = DevPoint(0.5f, 0.55f),
                                            feather = 50f,
                                        ),
                                    ),
                                ),
                                adjust = mapOf("exposure" to -0.5f),
                            )
                            onSelectMask(next.id)
                            onChange(settings.copy(masks = settings.masks + next), true)
                        }
                    },
                )
                settings.masks.forEachIndexed { idx, mask ->
                    val kind = mask.components.firstOrNull()?.shape?.kind ?: "radial"
                    StudioMiniChip(
                        label = "${if (kind == "linear") "Lin" else "Rad"} ${idx + 1}",
                        selected = mask.id == active?.id,
                        tokens = tokens,
                        onClick = { onSelectMask(mask.id) },
                    )
                }
                if (active != null) {
                    StudioMiniChip(
                        label = if (active.invert) "Inverted" else "Invert",
                        selected = active.invert,
                        tokens = tokens,
                        onClick = {
                            val nextMasks = settings.masks.map {
                                if (it.id == active.id) it.copy(invert = !it.invert) else it
                            }
                            onChange(settings.copy(masks = nextMasks), true)
                        },
                    )
                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(tokens.bgSurface)
                            .border(1.dp, tokens.borderSubtle, CircleShape)
                            .clickable {
                                val remaining = settings.masks.filterNot { it.id == active.id }
                                onSelectMask(remaining.firstOrNull()?.id)
                                onChange(settings.copy(masks = remaining), true)
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.Rounded.DeleteOutline,
                            contentDescription = "Delete mask",
                            tint = tokens.danger,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }

            if (active == null) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(130.dp)
                        .padding(horizontal = 24.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Add a Radial or Linear mask above, then drag its pins directly on the photograph.",
                        style = MaterialTheme.typography.bodySmall,
                        color = tokens.textTertiary,
                    )
                }
            } else {
                val currentFeather = active.components.firstOrNull()?.shape?.feather ?: 50f
                val maskItems = listOf(
                    DialParameterItem(
                        id = "exposure",
                        label = "Exposure",
                        icon = Icons.Rounded.WbSunny,
                        value = active.adjust["exposure"] ?: 0f,
                        min = -3f,
                        max = 3f,
                        defaultValue = 0f,
                        shortValue = String.format(Locale.US, "%+.1f", active.adjust["exposure"] ?: 0f),
                        fullFormatter = { String.format(Locale.US, "%+.2f EV", it) },
                    ),
                    DialParameterItem(
                        id = "contrast",
                        label = "Contrast",
                        icon = Icons.Rounded.Contrast,
                        value = active.adjust["contrast"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        shortValue = fmtSigned(active.adjust["contrast"] ?: 0f),
                        fullFormatter = ::fmtSigned,
                    ),
                    DialParameterItem(
                        id = "shadows",
                        label = "Shadows",
                        icon = Icons.Rounded.BrightnessLow,
                        value = active.adjust["shadows"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        shortValue = fmtSigned(active.adjust["shadows"] ?: 0f),
                        fullFormatter = ::fmtSigned,
                    ),
                    DialParameterItem(
                        id = "temp",
                        label = "Temp",
                        icon = Icons.Rounded.Thermostat,
                        value = active.adjust["temp"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        shortValue = fmtSigned(active.adjust["temp"] ?: 0f),
                        fullFormatter = ::fmtSigned,
                        gradientColors = TempGradient,
                    ),
                    DialParameterItem(
                        id = "saturation",
                        label = "Saturation",
                        icon = Icons.Rounded.WaterDrop,
                        value = active.adjust["saturation"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        shortValue = fmtSigned(active.adjust["saturation"] ?: 0f),
                        fullFormatter = ::fmtSigned,
                        gradientColors = SaturationGradient,
                    ),
                    DialParameterItem(
                        id = "feather",
                        label = "Feather",
                        icon = Icons.Rounded.BlurCircular,
                        value = currentFeather,
                        min = 0f,
                        max = 100f,
                        defaultValue = 50f,
                        shortValue = "${currentFeather.roundToInt()}%",
                        fullFormatter = { "${it.roundToInt()}%" },
                    ),
                )
                val activeParam = maskItems.firstOrNull { it.id == selectedMaskParam } ?: maskItems.first()

                DialParameterCarousel(
                    items = maskItems,
                    selectedId = activeParam.id,
                    tokens = tokens,
                    onSelect = { onSelectMaskParam(it.id) },
                )

                TactileHorizontalDial(
                    label = "Mask ${activeParam.label}",
                    value = activeParam.value,
                    min = activeParam.min,
                    max = activeParam.max,
                    defaultValue = activeParam.defaultValue,
                    valueFormatter = activeParam.fullFormatter,
                    gradientColors = activeParam.gradientColors,
                    tokens = tokens,
                    onValueChange = { v ->
                        val nextMasks = settings.masks.map { m ->
                            if (m.id != active.id) {
                                m
                            } else if (activeParam.id == "feather" && m.components.isNotEmpty()) {
                                val first = m.components.first()
                                m.copy(
                                    components = listOf(first.copy(shape = first.shape.copy(feather = v))) +
                                        m.components.drop(1),
                                )
                            } else {
                                m.copy(adjust = m.adjust.toMutableMap().apply { put(activeParam.id, v) })
                            }
                        }
                        onChange(settings.copy(masks = nextMasks), false)
                    },
                    onValueChangeFinished = onCommit,
                    compactHeader = true,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
            }
        }
    }
}

// =========================================================================
// REUSABLE THEME-ADAPTIVE STUDIO CONTROLS
// =========================================================================

@Composable
private fun StudioIconPill(
    icon: ImageVector,
    contentDescription: String,
    tint: Color,
    tokens: GalleriaTokens,
    active: Boolean = false,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(CircleShape)
            .background(if (active) tokens.accentSubtle else tokens.bgElevated)
            .border(
                1.dp,
                if (active) tokens.accent.copy(alpha = 0.5f) else tokens.borderSubtle,
                CircleShape,
            )
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = contentDescription, tint = tint, modifier = Modifier.size(18.dp))
    }
}

@Composable
private fun SegmentedPillBar(
    options: List<String>,
    selectedIndex: Int,
    tokens: GalleriaTokens,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(16.dp))
            .background(tokens.bgSurface)
            .border(1.dp, tokens.borderSubtle, RoundedCornerShape(16.dp))
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        options.forEachIndexed { idx, label ->
            val selected = idx == selectedIndex
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(13.dp))
                    .background(if (selected) tokens.accentSubtle else Color.Transparent)
                    .clickable { onSelect(idx) }
                    .padding(horizontal = 12.dp, vertical = 5.dp),
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    ),
                    color = if (selected) tokens.accent else tokens.textSecondary,
                    maxLines = 1,
                    softWrap = false,
                )
            }
        }
    }
}

@Composable
private fun StudioMiniChip(
    label: String,
    selected: Boolean,
    tokens: GalleriaTokens,
    activeColor: Color = tokens.accent,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(14.dp))
            .background(if (selected) activeColor.copy(alpha = 0.16f) else tokens.bgSurface)
            .border(
                width = 1.dp,
                color = if (selected) activeColor else tokens.borderSubtle,
                shape = RoundedCornerShape(14.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 5.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall.copy(
                fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            ),
            color = if (selected) activeColor else tokens.textSecondary,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@Composable
private fun GeometryButton(
    icon: ImageVector,
    label: String,
    tokens: GalleriaTokens,
    active: Boolean = false,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Row(
        modifier = modifier
            .height(34.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (active) tokens.accentSubtle else tokens.bgSurface)
            .border(
                1.dp,
                if (active) tokens.accent else tokens.borderSubtle,
                RoundedCornerShape(12.dp),
            )
            .clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = if (active) tokens.accent else tokens.textPrimary,
            modifier = Modifier.size(15.dp),
        )
        Spacer(Modifier.width(5.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = if (active) tokens.accent else tokens.textPrimary,
            maxLines = 1,
            softWrap = false,
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DarkroomExportSheet(
    engineLabel: String,
    isExporting: Boolean,
    tokens: GalleriaTokens,
    onDismiss: () -> Unit,
    onExport: (format: String, quality: Int, maxEdge: Int, share: Boolean) -> Unit,
) {
    var format by remember { mutableStateOf("jpeg") }
    var quality by remember { mutableIntStateOf(92) }
    var maxEdge by remember { mutableIntStateOf(0) }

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
                .padding(horizontal = 22.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Export Photograph", style = MaterialTheme.typography.titleMedium)
                Text(
                    engineLabel,
                    style = MaterialTheme.typography.labelSmall.copy(fontFamily = GalleriaMonoFont),
                    color = tokens.accent,
                )
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                StudioMiniChip("JPEG", format == "jpeg", tokens) { format = "jpeg" }
                StudioMiniChip("PNG (Lossless)", format == "png", tokens) { format = "png" }
            }

            if (format == "jpeg") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(85 to "Web 85%", 92 to "Studio 92%", 98 to "Archival 98%").forEach { (q, lbl) ->
                        StudioMiniChip(lbl, quality == q, tokens) { quality = q }
                    }
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(0 to "Full Res", 2400 to "2400px", 1600 to "1600px").forEach { (edge, lbl) ->
                    StudioMiniChip(lbl, maxEdge == edge, tokens) { maxEdge = edge }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedButton(
                    enabled = !isExporting,
                    onClick = { onExport(format, quality, maxEdge, true) },
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier
                        .weight(1f)
                        .height(48.dp),
                ) {
                    Icon(Icons.Rounded.Share, null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Share", maxLines = 1, softWrap = false)
                }
                Button(
                    enabled = !isExporting,
                    onClick = { onExport(format, quality, maxEdge, false) },
                    shape = RoundedCornerShape(16.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = tokens.accent,
                        contentColor = tokens.accentOn,
                    ),
                    modifier = Modifier
                        .weight(1.3f)
                        .height(48.dp),
                ) {
                    if (isExporting) {
                        CircularProgressIndicator(
                            color = tokens.accentOn,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(18.dp),
                        )
                    } else {
                        Icon(Icons.Rounded.SaveAlt, null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Save to Gallery", maxLines = 1, softWrap = false)
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
        }
    }
}

private fun tabHasActiveEdits(tab: DarkroomTab, s: DevelopSettings): Boolean = when (tab) {
    DarkroomTab.LOOKS -> s.profile != null
    DarkroomTab.TONE -> s.light != DevelopSettings.DEFAULT.light ||
        s.wb != DevelopSettings.DEFAULT.wb ||
        s.color != DevelopSettings.DEFAULT.color ||
        s.treatment == "bw" ||
        s.curve != DevelopSettings.DEFAULT.curve
    DarkroomTab.COLOR -> s.mixer != DevelopSettings.DEFAULT.mixer || s.grading != DevelopSettings.DEFAULT.grading
    DarkroomTab.DETAIL -> s.effects != DevelopSettings.DEFAULT.effects ||
        s.detail != DevelopSettings.DEFAULT.detail ||
        s.vignette != DevelopSettings.DEFAULT.vignette ||
        s.grain != DevelopSettings.DEFAULT.grain
    DarkroomTab.CROP -> s.crop != DevelopSettings.DEFAULT.crop ||
        s.orientation != "Normal" ||
        s.masks.isNotEmpty()
}

private fun fmtSigned(v: Float): String {
    val i = v.roundToInt()
    return if (i > 0) "+$i" else "$i"
}
