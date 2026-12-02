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
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Redo
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.AutoFixHigh
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.BookmarkAdd
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Crop
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Details
import androidx.compose.material.icons.rounded.Flip
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.RotateRight
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Tune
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
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.galleria.android.data.db.CustomPresetEntity
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.BuiltInRecipes
import com.galleria.android.data.model.DevCrop
import com.galleria.android.data.model.DevCropGeometry
import com.galleria.android.data.model.DevCropRect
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
import com.galleria.android.ui.theme.DarkroomTokens
import com.galleria.android.ui.theme.GalleriaMonoFont
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Consolidated 5-tab mobile darkroom navigation — all 5 tabs sit cleanly on screen without
 * horizontal scrolling, and each tab exposes vertically scrollable multi-slider panels so
 * multiple parameters stay visible and accessible simultaneously.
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
    val seq: Long = 0L,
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
    Color(0xFF3A3E4A),
    Color(0xFFFFD08A),
    Color(0xFFFF9A3C),
)

private val TintGradient = listOf(
    Color(0xFF48C774),
    Color(0xFF9DE6B3),
    Color(0xFF3A3E4A),
    Color(0xFFF49BD6),
    Color(0xFFE84DB8),
)

private val SaturationGradient = listOf(
    Color(0xFF5B606E),
    Color(0xFF7B859A),
    Color(0xFF66B2FF),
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
    val haptic = LocalHapticFeedback.current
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
    var drawerExpanded by remember { mutableStateOf(false) }

    // Canvas zoom/pan state
    var zoomScale by remember { mutableFloatStateOf(1f) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }

    // Consolidated 5-tab navigation + sub-modes
    var activeTab by remember { mutableStateOf(DarkroomTab.TONE) }
    var toneSubMode by remember { mutableIntStateOf(0) } // 0 = Adjust sliders, 1 = Curve
    var colorSubMode by remember { mutableIntStateOf(0) } // 0 = HSL, 1 = Grading
    var cropSubMode by remember { mutableIntStateOf(0) } // 0 = Crop, 1 = Masks
    var activeAspect by remember { mutableStateOf("free") }
    var curveChannel by remember { mutableIntStateOf(0) }
    var hslBandIndex by remember { mutableIntStateOf(0) }
    var gradeZone by remember { mutableIntStateOf(0) }
    var activeMaskId by remember { mutableStateOf<Long?>(null) }
    var activeRecipe by remember { mutableStateOf<FilmRecipe?>(null) }
    var recipeAmount by remember { mutableFloatStateOf(100f) }

    // Conflated render pipeline: always processes the newest slider position without stacking jobs
    var renderSeq by remember { mutableStateOf(0L) }
    val renderRequests = remember(photoUri) { MutableStateFlow<RenderRequest?>(null) }
    val shouldApplyCrop = !(activeTab == DarkroomTab.CROP && cropSubMode == 0)

    fun pushRender(target: DevelopSettings, draft: Boolean, applyCrop: Boolean = shouldApplyCrop) {
        renderSeq += 1L
        renderRequests.value = RenderRequest(
            settings = target,
            draft = draft,
            applyCrop = applyCrop,
            seq = renderSeq,
        )
    }

    fun updateSettings(next: DevelopSettings, commitToUndo: Boolean = false) {
        if (commitToUndo && next != settings) {
            undoStack.add(settings)
            if (undoStack.size > 40) undoStack.removeAt(0)
            redoStack.clear()
        }
        settings = next
        pushRender(next, draft = !commitToUndo)
        if (commitToUndo) onSettingsSaved(next)
    }

    fun commitCurrent() {
        pushRender(settings, draft = false)
        onSettingsSaved(settings)
    }

    // Dedicated conflated collector -> silky 60fps scrubbing & zero histogram flicker
    LaunchedEffect(photoUri, isEngineReady) {
        if (!isEngineReady) return@LaunchedEffect
        renderRequests.collectLatest { req ->
            if (req == null) return@collectLatest
            if (!req.draft) delay(48)
            val frame = controller.renderPreview(
                settings = req.settings,
                draft = req.draft,
                maxEdge = if (req.draft) 680 else 1560,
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

    LaunchedEffect(activeTab, cropSubMode) {
        if (isEngineReady) {
            pushRender(settings, draft = false, applyCrop = shouldApplyCrop)
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            onSettingsSaved(settings)
            controller.unload()
        }
    }

    val canvasWeight by animateFloatAsState(
        targetValue = if (drawerExpanded) 0.42f else 0.54f,
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "darkroomCanvasWeight",
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(DarkroomTokens.bgBase)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // 1. Compact, Unclipped Top Studio Bar (fits comfortably on 360dp+ phones)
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
                    tint = DarkroomTokens.textPrimary,
                    onClick = {
                        onSettingsSaved(settings)
                        onClose()
                    },
                )
                Row(
                    modifier = Modifier
                        .height(36.dp)
                        .clip(RoundedCornerShape(18.dp))
                        .background(DarkroomTokens.bgElevated)
                        .border(1.dp, DarkroomTokens.borderSubtle, RoundedCornerShape(18.dp))
                        .padding(horizontal = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .clickable(enabled = undoStack.isNotEmpty()) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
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
                            tint = if (undoStack.isNotEmpty()) DarkroomTokens.textPrimary else DarkroomTokens.textTertiary.copy(alpha = 0.5f),
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .clickable(enabled = redoStack.isNotEmpty()) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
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
                            tint = if (redoStack.isNotEmpty()) DarkroomTokens.textPrimary else DarkroomTokens.textTertiary.copy(alpha = 0.5f),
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
                    tint = if (showHistogram) DarkroomTokens.accent else DarkroomTokens.textSecondary,
                    active = showHistogram,
                    onClick = { showHistogram = !showHistogram },
                )
                StudioIconPill(
                    icon = Icons.Rounded.AutoFixHigh,
                    contentDescription = "Auto enhance",
                    tint = DarkroomTokens.textPrimary,
                    onClick = {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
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
                        tint = DarkroomTokens.textSecondary,
                        onClick = { showOverflowMenu = true },
                    )
                    DropdownMenu(
                        expanded = showOverflowMenu,
                        onDismissRequest = { showOverflowMenu = false },
                        modifier = Modifier.background(DarkroomTokens.bgElevated),
                    ) {
                        DropdownMenuItem(
                            text = { Text("Copy Recipe", color = DarkroomTokens.textPrimary) },
                            leadingIcon = { Icon(Icons.Rounded.ContentCopy, null, tint = DarkroomTokens.textSecondary) },
                            onClick = {
                                showOverflowMenu = false
                                onCopyRecipe(settings)
                            },
                        )
                        DropdownMenuItem(
                            text = { Text("Save as Custom Recipe", color = DarkroomTokens.textPrimary) },
                            leadingIcon = { Icon(Icons.Rounded.BookmarkAdd, null, tint = DarkroomTokens.textSecondary) },
                            onClick = {
                                showOverflowMenu = false
                                showSaveRecipeDialog = true
                            },
                        )
                        DropdownMenuItem(
                            text = {
                                Text(
                                    "Reset All Edits",
                                    color = if (settings.isModified) DarkroomTokens.danger else DarkroomTokens.textTertiary,
                                )
                            },
                            enabled = settings.isModified,
                            leadingIcon = {
                                Icon(
                                    Icons.Rounded.RestartAlt,
                                    null,
                                    tint = if (settings.isModified) DarkroomTokens.danger else DarkroomTokens.textTertiary,
                                )
                            },
                            onClick = {
                                showOverflowMenu = false
                                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                                updateSettings(DevelopSettings.DEFAULT, commitToUndo = true)
                                activeRecipe = null
                                activeAspect = "free"
                            },
                        )
                    }
                }

                // Always-visible Export pill
                Box(
                    modifier = Modifier
                        .height(36.dp)
                        .clip(RoundedCornerShape(18.dp))
                        .background(DarkroomTokens.accent)
                        .clickable { showExportSheet = true }
                        .padding(horizontal = 14.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "Export",
                        style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.Bold),
                        color = DarkroomTokens.accentOn,
                    )
                }
            }
        }

        // 2. Photo-First Live Canvas Stage
        val inMaskEditMode = activeTab == DarkroomTab.CROP && cropSubMode == 1
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(canvasWeight)
                .padding(horizontal = 10.dp, vertical = 4.dp)
                .clip(RoundedCornerShape(18.dp))
                .background(Color(0xFF07080A))
                .pointerInput(inMaskEditMode) {
                    if (!inMaskEditMode) {
                        detectTapGestures(
                            onDoubleTap = {
                                if (zoomScale > 1.15f) {
                                    zoomScale = 1f
                                    panOffset = Offset.Zero
                                } else {
                                    zoomScale = 2.4f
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
                .pointerInput(inMaskEditMode) {
                    if (!inMaskEditMode) {
                        detectTransformGestures { _, pan, zoom, _ ->
                            val next = (zoomScale * zoom).coerceIn(1f, 6f)
                            zoomScale = next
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
            val activeBitmap = if (showOriginal) originalBitmap else (renderedBitmap ?: originalBitmap)
            if (activeBitmap != null) {
                Image(
                    bitmap = activeBitmap.asImageBitmap(),
                    contentDescription = photoDisplayName,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier
                        .fillMaxSize()
                        .graphicsLayer {
                            scaleX = zoomScale
                            scaleY = zoomScale
                            translationX = panOffset.x
                            translationY = panOffset.y
                        },
                )
            } else {
                CircularProgressIndicator(
                    color = DarkroomTokens.accent,
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(28.dp),
                )
            }

            // Interactive Crop Rule-of-Thirds Overlay
            if (activeTab == DarkroomTab.CROP && cropSubMode == 0 && !showOriginal) {
                CropInteractiveOverlay(
                    rect = settings.crop.geometry.rect,
                    onRectChange = { nextRect ->
                        activeAspect = "free"
                        updateSettings(
                            settings.copy(
                                crop = settings.crop.copy(
                                    geometry = settings.crop.geometry.copy(rect = nextRect),
                                ),
                            ),
                            commitToUndo = false,
                        )
                    },
                    onCommit = { commitCurrent() },
                )
            }

            // Interactive Mask Overlay
            if (inMaskEditMode && !showOriginal) {
                val selectedMask = settings.masks.firstOrNull { it.id == activeMaskId } ?: settings.masks.firstOrNull()
                if (selectedMask != null) {
                    MaskInteractiveOverlay(
                        mask = selectedMask,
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
                visible = showHistogram && histogram.hasData() && !showOriginal,
                enter = fadeIn(tween(180)),
                exit = fadeOut(tween(180)),
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(10.dp),
            ) {
                LiveRgbHistogram(histogram = histogram)
            }

            // Before/After Original Pill
            androidx.compose.animation.AnimatedVisibility(
                visible = showOriginal,
                enter = fadeIn(tween(120)),
                exit = fadeOut(tween(120)),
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

        // 3. Expressive Glass Studio Control Sheet (Expandable + Scrollable Multi-Slider Panels)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f - canvasWeight)
                .clip(RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp))
                .background(DarkroomTokens.bgElevated)
                .border(
                    width = 1.dp,
                    color = DarkroomTokens.borderSubtle,
                    shape = RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp),
                ),
        ) {
            // Tap-to-expand handle pill
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        drawerExpanded = !drawerExpanded
                    }
                    .padding(top = 8.dp, bottom = 6.dp),
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    modifier = Modifier
                        .width(38.dp)
                        .height(4.dp)
                        .clip(CircleShape)
                        .background(Color.White.copy(alpha = 0.22f)),
                )
            }

            // Scrollable Studio Tool Content
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f),
            ) {
                AnimatedContent(
                    targetState = activeTab,
                    transitionSpec = { fadeIn(tween(170)) togetherWith fadeOut(tween(130)) },
                    label = "darkroomTabContent",
                ) { tab ->
                    when (tab) {
                        DarkroomTab.LOOKS -> LooksPanel(
                            customPresets = customPresets,
                            activeRecipe = activeRecipe,
                            recipeAmount = recipeAmount,
                            onSelectRecipe = { recipe ->
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                activeRecipe = recipe
                                recipeAmount = 100f
                                updateSettings(
                                    BuiltInRecipes.applyRecipeCleanly(settings, recipe, 100f),
                                    commitToUndo = true,
                                )
                            },
                            onSelectCustomPreset = { preset ->
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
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

                        DarkroomTab.TONE -> TonePanel(
                            settings = settings,
                            subMode = toneSubMode,
                            curveChannel = curveChannel,
                            onSubModeChange = { toneSubMode = it },
                            onCurveChannelChange = { curveChannel = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.COLOR -> ColorPanel(
                            settings = settings,
                            subMode = colorSubMode,
                            hslBandIndex = hslBandIndex,
                            gradeZone = gradeZone,
                            onSubModeChange = { colorSubMode = it },
                            onHslBandChange = { hslBandIndex = it },
                            onGradeZoneChange = { gradeZone = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.DETAIL -> DetailEffectsPanel(
                            settings = settings,
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.CROP -> CropAndMasksPanel(
                            settings = settings,
                            subMode = cropSubMode,
                            activeAspect = activeAspect,
                            activeMaskId = activeMaskId,
                            onSubModeChange = { cropSubMode = it },
                            onAspectSelected = { aspectKey ->
                                activeAspect = aspectKey
                                val rect = aspectRectFor(aspectKey, originalBitmap)
                                updateSettings(
                                    settings.copy(
                                        crop = settings.crop.copy(
                                            geometry = settings.crop.geometry.copy(rect = rect),
                                        ),
                                    ),
                                    commitToUndo = true,
                                )
                            },
                            onSelectMask = { activeMaskId = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )
                    }
                }
            }

            // 4. Clean 5-Tab Expressive Bottom Dock (ALL 5 visible simultaneously — zero hunting!)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(DarkroomTokens.bgBase.copy(alpha = 0.72f))
                    .border(width = 1.dp, color = DarkroomTokens.borderSubtle, shape = RoundedCornerShape(0.dp))
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DarkroomTab.entries.forEach { tab ->
                    val selected = tab == activeTab
                    val hasEdits = tabHasActiveEdits(tab, settings)
                    val bg by animateColorAsState(
                        targetValue = if (selected) DarkroomTokens.accentSubtle else Color.Transparent,
                        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
                        label = "tabBg",
                    )
                    val fg by animateColorAsState(
                        targetValue = if (selected) DarkroomTokens.accent else DarkroomTokens.textSecondary,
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
                                if (!selected) {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    activeTab = tab
                                }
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
                                        .background(DarkroomTokens.accent),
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

    // Export Bottom Sheet
    if (showExportSheet) {
        DarkroomExportSheet(
            engineLabel = controller.engineLabel,
            isExporting = isExporting,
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

    // Save Custom Recipe Dialog
    if (showSaveRecipeDialog) {
        AlertDialog(
            onDismissRequest = { showSaveRecipeDialog = false },
            containerColor = DarkroomTokens.bgElevated,
            titleContentColor = DarkroomTokens.textPrimary,
            textContentColor = DarkroomTokens.textSecondary,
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
                    Text("Save", color = DarkroomTokens.accent)
                }
            },
            dismissButton = {
                TextButton(onClick = { showSaveRecipeDialog = false }) {
                    Text("Cancel", color = DarkroomTokens.textSecondary)
                }
            },
        )
    }
}

// =========================================================================
// TAB 1: LOOKS (Film Recipes + Intensity + Custom Presets)
// =========================================================================

@Composable
private fun LooksPanel(
    customPresets: List<CustomPresetEntity>,
    activeRecipe: FilmRecipe?,
    recipeAmount: Float,
    onSelectRecipe: (FilmRecipe) -> Unit,
    onSelectCustomPreset: (CustomPresetEntity) -> Unit,
    onAmountChange: (Float) -> Unit,
    onCommit: () -> Unit,
    onSaveCustom: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(bottom = 12.dp),
    ) {
        StudioSectionHeader(
            title = "Film Recipes",
            actionLabel = "+ Save Current",
            onAction = onSaveCustom,
        )
        Spacer(Modifier.height(4.dp))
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
                    onClick = { onSelectRecipe(recipe) },
                )
            }
            customPresets.forEach { preset ->
                val selected = activeRecipe?.id == preset.id
                RecipeCardChip(
                    name = preset.name,
                    subtitle = "Custom",
                    swatch = DarkroomTokens.accent,
                    selected = selected,
                    onClick = { onSelectCustomPreset(preset) },
                )
            }
        }

        Spacer(Modifier.height(10.dp))

        if (activeRecipe != null) {
            ExpressiveStudioSlider(
                label = "${activeRecipe.name} Intensity",
                value = recipeAmount,
                min = 0f,
                max = 150f,
                defaultValue = 100f,
                valueFormatter = { "${it.roundToInt()}%" },
                onValueChange = onAmountChange,
                onValueChangeFinished = onCommit,
            )
        } else {
            Text(
                text = "Tap any film emulation above to apply, then dial its intensity or fine-tune in Tone & Color.",
                style = MaterialTheme.typography.bodySmall,
                color = DarkroomTokens.textTertiary,
                modifier = Modifier.padding(horizontal = 18.dp, vertical = 6.dp),
            )
        }
    }
}

@Composable
private fun RecipeCardChip(
    name: String,
    subtitle: String,
    swatch: Color,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Column(
        modifier = Modifier
            .width(96.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(if (selected) DarkroomTokens.accentSubtle else DarkroomTokens.bgSurface)
            .border(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) DarkroomTokens.accent else DarkroomTokens.borderSubtle,
                shape = RoundedCornerShape(16.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 11.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(
            modifier = Modifier
                .size(16.dp)
                .clip(CircleShape)
                .background(swatch)
                .border(1.dp, Color.White.copy(alpha = 0.25f), CircleShape),
        )
        Column {
            Text(
                text = name,
                style = MaterialTheme.typography.labelMedium,
                color = if (selected) DarkroomTokens.accent else DarkroomTokens.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.labelSmall.copy(fontSize = 10.sp),
                color = DarkroomTokens.textTertiary,
                maxLines = 1,
            )
        }
    }
}

// =========================================================================
// TAB 2: TONE (All 10 Light & Color Sliders Scrollable + Tone Curve)
// =========================================================================

@Composable
private fun TonePanel(
    settings: DevelopSettings,
    subMode: Int,
    curveChannel: Int,
    onSubModeChange: (Int) -> Unit,
    onCurveChannelChange: (Int) -> Unit,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            SegmentedPillBar(
                options = listOf("Adjust", "Tone Curve"),
                selectedIndex = subMode,
                onSelect = onSubModeChange,
            )
            val isBw = settings.treatment == "bw"
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(14.dp))
                    .background(if (isBw) DarkroomTokens.accent else DarkroomTokens.bgSurface)
                    .border(
                        1.dp,
                        if (isBw) DarkroomTokens.accent else DarkroomTokens.borderSubtle,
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
                    color = if (isBw) DarkroomTokens.accentOn else DarkroomTokens.textSecondary,
                )
            }
        }

        if (subMode == 0) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 14.dp),
            ) {
                StudioSectionHeader("Light")
                ExpressiveStudioSlider(
                    label = "Exposure",
                    value = settings.light.exposure,
                    min = -5f,
                    max = 5f,
                    defaultValue = 0f,
                    valueFormatter = { String.format(Locale.US, "%+.2f EV", it) },
                    onValueChange = { onChange(settings.copy(light = settings.light.copy(exposure = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Contrast",
                    value = settings.light.contrast,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { onChange(settings.copy(light = settings.light.copy(contrast = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Highlights",
                    value = settings.light.highlights,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { onChange(settings.copy(light = settings.light.copy(highlights = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Shadows",
                    value = settings.light.shadows,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { onChange(settings.copy(light = settings.light.copy(shadows = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Whites",
                    value = settings.light.whites,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { onChange(settings.copy(light = settings.light.copy(whites = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Blacks",
                    value = settings.light.blacks,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { onChange(settings.copy(light = settings.light.copy(blacks = it)), false) },
                    onValueChangeFinished = onCommit,
                )

                StudioSectionHeader("White Balance & Presence")
                ExpressiveStudioSlider(
                    label = "Temperature",
                    value = settings.wb.temp,
                    min = 2000f,
                    max = 15000f,
                    defaultValue = 6500f,
                    valueFormatter = { "${it.roundToInt()} K" },
                    gradientColors = TempGradient,
                    onValueChange = { onChange(settings.copy(wb = settings.wb.copy(mode = "custom", temp = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Tint",
                    value = settings.wb.tint,
                    min = -150f,
                    max = 150f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    gradientColors = TintGradient,
                    onValueChange = { onChange(settings.copy(wb = settings.wb.copy(mode = "custom", tint = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Vibrance",
                    value = settings.color.vibrance,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { onChange(settings.copy(color = settings.color.copy(vibrance = it)), false) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Saturation",
                    value = settings.color.saturation,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    gradientColors = SaturationGradient,
                    onValueChange = { onChange(settings.copy(color = settings.color.copy(saturation = it)), false) },
                    onValueChangeFinished = onCommit,
                )
            }
        } else {
            val channelColors = listOf(Color.White, Color(0xFFFF6B6B), Color(0xFF5AD882), Color(0xFF66A6FF))
            val activePoints = when (curveChannel) {
                0 -> settings.curve.master
                1 -> settings.curve.red
                2 -> settings.curve.green
                else -> settings.curve.blue
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        listOf("RGB", "Red", "Green", "Blue").forEachIndexed { idx, label ->
                            StudioMiniChip(
                                label = label,
                                selected = curveChannel == idx,
                                activeColor = channelColors[idx],
                                onClick = { onCurveChannelChange(idx) },
                            )
                        }
                    }
                    TextButton(
                        onClick = {
                            val reset = DevCurve.DEFAULT_CURVE_POINTS
                            val nextCurve = when (curveChannel) {
                                0 -> settings.curve.copy(master = reset)
                                1 -> settings.curve.copy(red = reset)
                                2 -> settings.curve.copy(green = reset)
                                else -> settings.curve.copy(blue = reset)
                            }
                            onChange(settings.copy(curve = nextCurve), true)
                        },
                    ) {
                        Text("Reset", style = MaterialTheme.typography.labelMedium, color = DarkroomTokens.accent)
                    }
                }
                TouchToneCurveEditor(
                    points = activePoints,
                    accentColor = channelColors[curveChannel],
                    onPointsChange = { pts ->
                        val nextCurve = when (curveChannel) {
                            0 -> settings.curve.copy(master = pts)
                            1 -> settings.curve.copy(red = pts)
                            2 -> settings.curve.copy(green = pts)
                            else -> settings.curve.copy(blue = pts)
                        }
                        onChange(settings.copy(curve = nextCurve), false)
                    },
                    onCommit = onCommit,
                )
                Text(
                    text = "Tap curve to add points · Double-tap any interior point to remove",
                    style = MaterialTheme.typography.labelSmall,
                    color = DarkroomTokens.textTertiary,
                    modifier = Modifier.padding(horizontal = 20.dp),
                )
            }
        }
    }
}

// =========================================================================
// TAB 3: COLOR (8-Band HSL with ALL 3 Sliders Visible + 4-Way Color Grading)
// =========================================================================

@Composable
private fun ColorPanel(
    settings: DevelopSettings,
    subMode: Int,
    hslBandIndex: Int,
    gradeZone: Int,
    onSubModeChange: (Int) -> Unit,
    onHslBandChange: (Int) -> Unit,
    onGradeZoneChange: (Int) -> Unit,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            SegmentedPillBar(
                options = listOf("Color Mixer (HSL)", "Grading Wheels"),
                selectedIndex = subMode,
                onSelect = onSubModeChange,
            )
        }

        if (subMode == 0) {
            val bandKey = DevelopSettings.MIXER_BANDS[hslBandIndex]
            val band = settings.mixer[bandKey] ?: DevHsl()
            val (bandName, bandColor) = HslBandMeta[hslBandIndex]

            fun updateBand(nextBand: DevHsl, commit: Boolean = false) {
                val nextMixer = settings.mixer.toMutableMap().apply { put(bandKey, nextBand) }
                onChange(settings.copy(mixer = nextMixer), commit)
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 14.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    HslBandMeta.forEachIndexed { idx, (_, color) ->
                        val selected = idx == hslBandIndex
                        val b = settings.mixer[DevelopSettings.MIXER_BANDS[idx]] ?: DevHsl()
                        val modified = abs(b.hue) > 0.5f || abs(b.sat) > 0.5f || abs(b.lum) > 0.5f
                        Box(
                            modifier = Modifier
                                .size(if (selected) 34.dp else 28.dp)
                                .clip(CircleShape)
                                .background(color)
                                .border(
                                    width = if (selected) 2.5.dp else if (modified) 1.5.dp else 0.dp,
                                    color = if (selected) Color.White else Color.White.copy(alpha = 0.55f),
                                    shape = CircleShape,
                                )
                                .clickable { onHslBandChange(idx) },
                        )
                    }
                }

                StudioSectionHeader(
                    title = "$bandName Channel",
                    actionLabel = if (abs(band.hue) > 0.5f || abs(band.sat) > 0.5f || abs(band.lum) > 0.5f) "Reset" else null,
                    onAction = { updateBand(DevHsl(), commit = true) },
                )

                // All 3 HSL sliders visible together — zero tab switching!
                ExpressiveStudioSlider(
                    label = "Hue",
                    value = band.hue,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { updateBand(band.copy(hue = it)) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Saturation",
                    value = band.sat,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    gradientColors = listOf(Color(0xFF555A66), bandColor.copy(alpha = 0.65f), bandColor),
                    onValueChange = { updateBand(band.copy(sat = it)) },
                    onValueChangeFinished = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "Luminance",
                    value = band.lum,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { updateBand(band.copy(lum = it)) },
                    onValueChangeFinished = onCommit,
                )
            }
        } else {
            val zones = listOf("Shadows", "Midtones", "Highlights", "Global")
            val activeWheel = when (gradeZone) {
                0 -> settings.grading.shadows
                1 -> settings.grading.midtones
                2 -> settings.grading.highlights
                else -> settings.grading.global
            }
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    zones.forEachIndexed { idx, label ->
                        StudioMiniChip(label = label, selected = gradeZone == idx, onClick = { onGradeZoneChange(idx) })
                    }
                }
                ColorGradingWheelControl(
                    label = "${zones[gradeZone]} Tint",
                    wheel = activeWheel,
                    onWheelChange = { w ->
                        val nextGrading = when (gradeZone) {
                            0 -> settings.grading.copy(shadows = w)
                            1 -> settings.grading.copy(midtones = w)
                            2 -> settings.grading.copy(highlights = w)
                            else -> settings.grading.copy(global = w)
                        }
                        onChange(settings.copy(grading = nextGrading), false)
                    },
                    onCommit = onCommit,
                )
                ExpressiveStudioSlider(
                    label = "${zones[gradeZone]} Luminance",
                    value = activeWheel.lum,
                    min = -100f,
                    max = 100f,
                    defaultValue = 0f,
                    valueFormatter = ::fmtSigned,
                    onValueChange = { lum ->
                        val w = activeWheel.copy(lum = lum)
                        val nextGrading = when (gradeZone) {
                            0 -> settings.grading.copy(shadows = w)
                            1 -> settings.grading.copy(midtones = w)
                            2 -> settings.grading.copy(highlights = w)
                            else -> settings.grading.copy(global = w)
                        }
                        onChange(settings.copy(grading = nextGrading), false)
                    },
                    onValueChangeFinished = onCommit,
                )
            }
        }
    }
}

// =========================================================================
// TAB 4: DETAIL & EFFECTS (All 11 Sliders in One Smooth Scrollable Column)
// =========================================================================

@Composable
private fun DetailEffectsPanel(
    settings: DevelopSettings,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(bottom = 14.dp),
    ) {
        StudioSectionHeader("Presence & Sharpness")
        ExpressiveStudioSlider(
            label = "Texture",
            value = settings.effects.texture,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            valueFormatter = ::fmtSigned,
            onValueChange = { onChange(settings.copy(effects = settings.effects.copy(texture = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Clarity",
            value = settings.effects.clarity,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            valueFormatter = ::fmtSigned,
            onValueChange = { onChange(settings.copy(effects = settings.effects.copy(clarity = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Dehaze",
            value = settings.effects.dehaze,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            valueFormatter = ::fmtSigned,
            onValueChange = { onChange(settings.copy(effects = settings.effects.copy(dehaze = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Sharpen",
            value = settings.detail.sharpenAmount,
            min = 0f,
            max = 150f,
            defaultValue = 0f,
            valueFormatter = { "${it.roundToInt()}" },
            onValueChange = { onChange(settings.copy(detail = settings.detail.copy(sharpenAmount = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Luminance Denoise",
            value = settings.detail.nrLuminance,
            min = 0f,
            max = 100f,
            defaultValue = 0f,
            valueFormatter = { "${it.roundToInt()}" },
            onValueChange = { onChange(settings.copy(detail = settings.detail.copy(nrLuminance = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Color Denoise",
            value = settings.detail.nrColor,
            min = 0f,
            max = 100f,
            defaultValue = 0f,
            valueFormatter = { "${it.roundToInt()}" },
            onValueChange = { onChange(settings.copy(detail = settings.detail.copy(nrColor = it)), false) },
            onValueChangeFinished = onCommit,
        )

        StudioSectionHeader("Optics & Analog Film")
        ExpressiveStudioSlider(
            label = "Vignette",
            value = settings.vignette.amount,
            min = -100f,
            max = 100f,
            defaultValue = 0f,
            valueFormatter = ::fmtSigned,
            onValueChange = { onChange(settings.copy(vignette = settings.vignette.copy(amount = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Vignette Midpoint",
            value = settings.vignette.midpoint,
            min = 0f,
            max = 100f,
            defaultValue = 50f,
            valueFormatter = { "${it.roundToInt()}" },
            onValueChange = { onChange(settings.copy(vignette = settings.vignette.copy(midpoint = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Vignette Feather",
            value = settings.vignette.feather,
            min = 0f,
            max = 100f,
            defaultValue = 50f,
            valueFormatter = { "${it.roundToInt()}" },
            onValueChange = { onChange(settings.copy(vignette = settings.vignette.copy(feather = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Film Grain",
            value = settings.grain.amount,
            min = 0f,
            max = 100f,
            defaultValue = 0f,
            valueFormatter = { "${it.roundToInt()}" },
            onValueChange = { onChange(settings.copy(grain = settings.grain.copy(amount = it)), false) },
            onValueChangeFinished = onCommit,
        )
        ExpressiveStudioSlider(
            label = "Grain Size",
            value = settings.grain.size,
            min = 0f,
            max = 100f,
            defaultValue = 25f,
            valueFormatter = { "${it.roundToInt()}" },
            onValueChange = { onChange(settings.copy(grain = settings.grain.copy(size = it)), false) },
            onValueChangeFinished = onCommit,
        )
    }
}

// =========================================================================
// TAB 5: CROP & LOCAL MASKS
// =========================================================================

@Composable
private fun CropAndMasksPanel(
    settings: DevelopSettings,
    subMode: Int,
    activeAspect: String,
    activeMaskId: Long?,
    onSubModeChange: (Int) -> Unit,
    onAspectSelected: (String) -> Unit,
    onSelectMask: (Long?) -> Unit,
    onChange: (DevelopSettings, Boolean) -> Unit,
    onCommit: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            SegmentedPillBar(
                options = listOf("Crop & Rotate", "Local Masks"),
                selectedIndex = subMode,
                onSelect = onSubModeChange,
            )
            if (subMode == 0) {
                TextButton(
                    onClick = {
                        onAspectSelected("free")
                        onChange(settings.copy(crop = DevCrop(), orientation = "Normal"), true)
                    },
                ) {
                    Text("Reset", style = MaterialTheme.typography.labelSmall, color = DarkroomTokens.accent)
                }
            }
        }

        if (subMode == 0) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp, vertical = 2.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    listOf("free" to "Free", "1:1" to "1:1", "4:5" to "4:5", "3:2" to "3:2", "16:9" to "16:9")
                        .forEach { (key, label) ->
                            StudioMiniChip(
                                label = label,
                                selected = activeAspect == key,
                                onClick = { onAspectSelected(key) },
                            )
                        }
                }

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    GeometryButton(
                        icon = Icons.Rounded.RotateRight,
                        label = "Rotate 90°",
                        active = settings.orientation != "Normal",
                        modifier = Modifier.weight(1f),
                        onClick = {
                            val idx = OrientationSteps.indexOf(settings.orientation).coerceAtLeast(0)
                            val nextOri = OrientationSteps[(idx + 1) % OrientationSteps.size]
                            onChange(settings.copy(orientation = nextOri), true)
                        },
                    )
                    GeometryButton(
                        icon = Icons.Rounded.Flip,
                        label = "Flip H",
                        active = settings.crop.flipH,
                        modifier = Modifier.weight(1f),
                        onClick = {
                            onChange(settings.copy(crop = settings.crop.copy(flipH = !settings.crop.flipH)), true)
                        },
                    )
                    GeometryButton(
                        icon = Icons.Rounded.Flip,
                        label = "Flip V",
                        active = settings.crop.flipV,
                        modifier = Modifier.weight(1f),
                        onClick = {
                            onChange(settings.copy(crop = settings.crop.copy(flipV = !settings.crop.flipV)), true)
                        },
                    )
                }

                ExpressiveStudioSlider(
                    label = "Straighten",
                    value = settings.crop.geometry.angle,
                    min = -45f,
                    max = 45f,
                    defaultValue = 0f,
                    valueFormatter = { String.format(Locale.US, "%+.1f°", it) },
                    onValueChange = { angle ->
                        onChange(
                            settings.copy(
                                crop = settings.crop.copy(
                                    geometry = settings.crop.geometry.copy(angle = angle),
                                ),
                            ),
                            false,
                        )
                    },
                    onValueChangeFinished = onCommit,
                )
            }
        } else {
            val active = settings.masks.firstOrNull { it.id == activeMaskId } ?: settings.masks.firstOrNull()
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = 14.dp),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StudioMiniChip(
                        label = "+ Radial",
                        selected = false,
                        onClick = {
                            if (settings.masks.size < 8) {
                                val next = DevMask(
                                    id = System.currentTimeMillis(),
                                    name = "Radial ${settings.masks.size + 1}",
                                    components = listOf(
                                        DevMaskComponent(
                                            shape = DevMaskShape(
                                                kind = "radial",
                                                center = DevPoint(0.5f, 0.5f),
                                                rx = 0.30f,
                                                ry = 0.25f,
                                                feather = 50f,
                                            ),
                                        ),
                                    ),
                                    adjust = mapOf("exposure" to 0.4f),
                                )
                                onSelectMask(next.id)
                                onChange(settings.copy(masks = settings.masks + next), true)
                            }
                        },
                    )
                    StudioMiniChip(
                        label = "+ Linear",
                        selected = false,
                        onClick = {
                            if (settings.masks.size < 8) {
                                val next = DevMask(
                                    id = System.currentTimeMillis(),
                                    name = "Linear ${settings.masks.size + 1}",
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
                            onClick = { onSelectMask(mask.id) },
                        )
                    }
                    if (active != null) {
                        StudioMiniChip(
                            label = if (active.invert) "Inverted" else "Invert",
                            selected = active.invert,
                            onClick = {
                                val nextMasks = settings.masks.map { if (it.id == active.id) it.copy(invert = !it.invert) else it }
                                onChange(settings.copy(masks = nextMasks), true)
                            },
                        )
                        Box(
                            modifier = Modifier
                                .size(32.dp)
                                .clip(CircleShape)
                                .background(DarkroomTokens.bgSurface)
                                .clickable {
                                    val remaining = settings.masks.filterNot { it.id == active.id }
                                    onSelectMask(remaining.firstOrNull()?.id)
                                    onChange(settings.copy(masks = remaining), true)
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Rounded.DeleteOutline, "Delete mask", tint = DarkroomTokens.danger, modifier = Modifier.size(16.dp))
                        }
                    }
                }

                if (active == null) {
                    Text(
                        text = "Add a Radial or Linear mask above, then drag its handle directly on the photograph.",
                        style = MaterialTheme.typography.bodySmall,
                        color = DarkroomTokens.textTertiary,
                        modifier = Modifier.padding(horizontal = 18.dp, vertical = 12.dp),
                    )
                } else {
                    fun updateAdjust(key: String, value: Float) {
                        val nextMasks = settings.masks.map { m ->
                            if (m.id == active.id) {
                                m.copy(adjust = m.adjust.toMutableMap().apply { put(key, value) })
                            } else m
                        }
                        onChange(settings.copy(masks = nextMasks), false)
                    }
                    fun updateFeather(feather: Float) {
                        val nextMasks = settings.masks.map { m ->
                            if (m.id == active.id && m.components.isNotEmpty()) {
                                val first = m.components.first()
                                m.copy(
                                    components = listOf(first.copy(shape = first.shape.copy(feather = feather))) +
                                        m.components.drop(1),
                                )
                            } else m
                        }
                        onChange(settings.copy(masks = nextMasks), false)
                    }
                    val currentFeather = active.components.firstOrNull()?.shape?.feather ?: 50f

                    ExpressiveStudioSlider(
                        label = "Mask Exposure",
                        value = active.adjust["exposure"] ?: 0f,
                        min = -3f,
                        max = 3f,
                        defaultValue = 0f,
                        valueFormatter = { String.format(Locale.US, "%+.2f EV", it) },
                        onValueChange = { updateAdjust("exposure", it) },
                        onValueChangeFinished = onCommit,
                    )
                    ExpressiveStudioSlider(
                        label = "Mask Contrast",
                        value = active.adjust["contrast"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        valueFormatter = ::fmtSigned,
                        onValueChange = { updateAdjust("contrast", it) },
                        onValueChangeFinished = onCommit,
                    )
                    ExpressiveStudioSlider(
                        label = "Mask Shadows",
                        value = active.adjust["shadows"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        valueFormatter = ::fmtSigned,
                        onValueChange = { updateAdjust("shadows", it) },
                        onValueChangeFinished = onCommit,
                    )
                    ExpressiveStudioSlider(
                        label = "Mask Temperature",
                        value = active.adjust["temp"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        valueFormatter = ::fmtSigned,
                        gradientColors = TempGradient,
                        onValueChange = { updateAdjust("temp", it) },
                        onValueChangeFinished = onCommit,
                    )
                    ExpressiveStudioSlider(
                        label = "Mask Saturation",
                        value = active.adjust["saturation"] ?: 0f,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        valueFormatter = ::fmtSigned,
                        gradientColors = SaturationGradient,
                        onValueChange = { updateAdjust("saturation", it) },
                        onValueChangeFinished = onCommit,
                    )
                    ExpressiveStudioSlider(
                        label = "Mask Feather",
                        value = currentFeather,
                        min = 0f,
                        max = 100f,
                        defaultValue = 50f,
                        valueFormatter = { "${it.roundToInt()}%" },
                        onValueChange = { updateFeather(it) },
                        onValueChangeFinished = onCommit,
                    )
                }
            }
        }
    }
}

// =========================================================================
// REUSABLE DARKROOM CONTROLS & OVERLAYS
// =========================================================================

@Composable
private fun StudioIconPill(
    icon: ImageVector,
    contentDescription: String,
    tint: Color,
    active: Boolean = false,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(CircleShape)
            .background(if (active) DarkroomTokens.accentSubtle else DarkroomTokens.bgElevated)
            .border(
                1.dp,
                if (active) DarkroomTokens.accent.copy(alpha = 0.5f) else DarkroomTokens.borderSubtle,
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
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = Modifier
            .clip(RoundedCornerShape(16.dp))
            .background(DarkroomTokens.bgSurface)
            .border(1.dp, DarkroomTokens.borderSubtle, RoundedCornerShape(16.dp))
            .padding(3.dp),
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        options.forEachIndexed { idx, label ->
            val selected = idx == selectedIndex
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(13.dp))
                    .background(if (selected) DarkroomTokens.accentSubtle else Color.Transparent)
                    .clickable { onSelect(idx) }
                    .padding(horizontal = 12.dp, vertical = 5.dp),
            ) {
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    ),
                    color = if (selected) DarkroomTokens.accent else DarkroomTokens.textSecondary,
                )
            }
        }
    }
}

@Composable
private fun StudioMiniChip(
    label: String,
    selected: Boolean,
    activeColor: Color = DarkroomTokens.accent,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(14.dp))
            .background(if (selected) activeColor.copy(alpha = 0.18f) else DarkroomTokens.bgSurface)
            .border(
                width = 1.dp,
                color = if (selected) activeColor else DarkroomTokens.borderSubtle,
                shape = RoundedCornerShape(14.dp),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 6.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = if (selected) activeColor else DarkroomTokens.textSecondary,
        )
    }
}

@Composable
private fun GeometryButton(
    icon: ImageVector,
    label: String,
    active: Boolean = false,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Row(
        modifier = modifier
            .height(38.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (active) DarkroomTokens.accentSubtle else DarkroomTokens.bgSurface)
            .border(
                1.dp,
                if (active) DarkroomTokens.accent else DarkroomTokens.borderSubtle,
                RoundedCornerShape(12.dp),
            )
            .clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = if (active) DarkroomTokens.accent else DarkroomTokens.textPrimary,
            modifier = Modifier.size(16.dp),
        )
        Spacer(Modifier.width(5.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = if (active) DarkroomTokens.accent else DarkroomTokens.textPrimary,
        )
    }
}

@Composable
private fun CropInteractiveOverlay(
    rect: DevCropRect,
    onRectChange: (DevCropRect) -> Unit,
    onCommit: () -> Unit,
) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(rect) {
                detectDragGestures(
                    onDrag = { change, dragAmount ->
                        change.consume()
                        val w = size.width.coerceAtLeast(1).toFloat()
                        val h = size.height.coerceAtLeast(1).toFloat()
                        val dx = dragAmount.x / w
                        val dy = dragAmount.y / h
                        val px = change.position.x / w
                        val py = change.position.y / h
                        val next = when {
                            abs(px - rect.x0) < 0.14f -> rect.copy(x0 = (rect.x0 + dx).coerceIn(0f, rect.x1 - 0.15f))
                            abs(px - rect.x1) < 0.14f -> rect.copy(x1 = (rect.x1 + dx).coerceIn(rect.x0 + 0.15f, 1f))
                            abs(py - rect.y0) < 0.14f -> rect.copy(y0 = (rect.y0 + dy).coerceIn(0f, rect.y1 - 0.15f))
                            abs(py - rect.y1) < 0.14f -> rect.copy(y1 = (rect.y1 + dy).coerceIn(rect.y0 + 0.15f, 1f))
                            else -> {
                                val rw = rect.x1 - rect.x0
                                val rh = rect.y1 - rect.y0
                                val nx0 = (rect.x0 + dx).coerceIn(0f, 1f - rw)
                                val ny0 = (rect.y0 + dy).coerceIn(0f, 1f - rh)
                                DevCropRect(nx0, ny0, nx0 + rw, ny0 + rh)
                            }
                        }
                        onRectChange(next)
                    },
                    onDragEnd = onCommit,
                    onDragCancel = onCommit,
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val left = rect.x0 * size.width
            val top = rect.y0 * size.height
            val cw = (rect.x1 - rect.x0) * size.width
            val ch = (rect.y1 - rect.y0) * size.height
            val scrim = Color.Black.copy(alpha = 0.56f)
            drawRect(scrim, Offset.Zero, Size(size.width, top))
            drawRect(scrim, Offset(0f, top + ch), Size(size.width, (size.height - top - ch).coerceAtLeast(0f)))
            drawRect(scrim, Offset(0f, top), Size(left, ch))
            drawRect(scrim, Offset(left + cw, top), Size((size.width - left - cw).coerceAtLeast(0f), ch))

            drawRect(
                color = Color.White,
                topLeft = Offset(left, top),
                size = Size(cw, ch),
                style = Stroke(width = 1.6.dp.toPx()),
            )
            for (i in 1..2) {
                val gx = left + cw * (i / 3f)
                val gy = top + ch * (i / 3f)
                drawLine(Color.White.copy(alpha = 0.4f), Offset(gx, top), Offset(gx, top + ch), 0.9.dp.toPx())
                drawLine(Color.White.copy(alpha = 0.4f), Offset(left, gy), Offset(left + cw, gy), 0.9.dp.toPx())
            }
        }
    }
}

@Composable
private fun MaskInteractiveOverlay(
    mask: DevMask,
    onMaskMove: (DevMask) -> Unit,
    onCommit: () -> Unit,
) {
    val firstComp = mask.components.firstOrNull() ?: return
    val shape = firstComp.shape
    val isLinear = shape.kind == "linear"
    val anchorX = if (isLinear) {
        ((shape.start?.x ?: 0.5f) + (shape.end?.x ?: 0.5f)) / 2f
    } else {
        shape.center?.x ?: 0.5f
    }
    val anchorY = if (isLinear) {
        ((shape.start?.y ?: 0.2f) + (shape.end?.y ?: 0.6f)) / 2f
    } else {
        shape.center?.y ?: 0.5f
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(mask) {
                detectDragGestures(
                    onDrag = { change, dragAmount ->
                        change.consume()
                        val dx = dragAmount.x / size.width.coerceAtLeast(1)
                        val dy = dragAmount.y / size.height.coerceAtLeast(1)
                        val nextShape = if (isLinear) {
                            val s = shape.start ?: DevPoint(0.5f, 0.2f)
                            val e = shape.end ?: DevPoint(0.5f, 0.6f)
                            shape.copy(
                                start = DevPoint((s.x + dx).coerceIn(0f, 1f), (s.y + dy).coerceIn(0f, 1f)),
                                end = DevPoint((e.x + dx).coerceIn(0f, 1f), (e.y + dy).coerceIn(0f, 1f)),
                            )
                        } else {
                            val c = shape.center ?: DevPoint(0.5f, 0.5f)
                            shape.copy(
                                center = DevPoint((c.x + dx).coerceIn(0.05f, 0.95f), (c.y + dy).coerceIn(0.05f, 0.95f)),
                            )
                        }
                        val nextComps = listOf(firstComp.copy(shape = nextShape)) + mask.components.drop(1)
                        onMaskMove(mask.copy(components = nextComps))
                    },
                    onDragEnd = onCommit,
                    onDragCancel = onCommit,
                )
            },
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val cx = anchorX * size.width
            val cy = anchorY * size.height
            if (isLinear) {
                drawLine(
                    color = DarkroomTokens.accent,
                    start = Offset(0f, cy),
                    end = Offset(size.width, cy),
                    strokeWidth = 2.dp.toPx(),
                )
            } else {
                val rx = (shape.rx ?: 0.30f) * size.width
                val ry = (shape.ry ?: 0.25f) * size.height
                drawOval(
                    color = DarkroomTokens.accent.copy(alpha = 0.85f),
                    topLeft = Offset(cx - rx, cy - ry),
                    size = Size(rx * 2f, ry * 2f),
                    style = Stroke(width = 1.8.dp.toPx()),
                )
            }
            drawCircle(Color.White, radius = 9.dp.toPx(), center = Offset(cx, cy))
            drawCircle(DarkroomTokens.accent, radius = 4.5.dp.toPx(), center = Offset(cx, cy))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DarkroomExportSheet(
    engineLabel: String,
    isExporting: Boolean,
    onDismiss: () -> Unit,
    onExport: (format: String, quality: Int, maxEdge: Int, share: Boolean) -> Unit,
) {
    var format by remember { mutableStateOf("jpeg") }
    var quality by remember { mutableIntStateOf(92) }
    var maxEdge by remember { mutableIntStateOf(0) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = DarkroomTokens.bgElevated,
        contentColor = DarkroomTokens.textPrimary,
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
                    color = DarkroomTokens.accent,
                )
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                StudioMiniChip("JPEG", format == "jpeg") { format = "jpeg" }
                StudioMiniChip("PNG (Lossless)", format == "png") { format = "png" }
            }

            if (format == "jpeg") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(85 to "Web 85%", 92 to "Studio 92%", 98 to "Archival 98%").forEach { (q, lbl) ->
                        StudioMiniChip(lbl, quality == q) { quality = q }
                    }
                }
            }

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(0 to "Full Res", 2400 to "2400px", 1600 to "1600px").forEach { (edge, lbl) ->
                    StudioMiniChip(lbl, maxEdge == edge) { maxEdge = edge }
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
                    modifier = Modifier.weight(1f).height(48.dp),
                ) {
                    Icon(Icons.Rounded.Share, null, modifier = Modifier.size(18.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Share")
                }
                Button(
                    enabled = !isExporting,
                    onClick = { onExport(format, quality, maxEdge, false) },
                    shape = RoundedCornerShape(16.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = DarkroomTokens.accent,
                        contentColor = DarkroomTokens.accentOn,
                    ),
                    modifier = Modifier.weight(1.3f).height(48.dp),
                ) {
                    if (isExporting) {
                        CircularProgressIndicator(
                            color = DarkroomTokens.accentOn,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(18.dp),
                        )
                    } else {
                        Icon(Icons.Rounded.SaveAlt, null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Save to Gallery")
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
        }
    }
}

private fun aspectRectFor(aspect: String, bmp: Bitmap?): DevCropRect {
    if (aspect == "free") return DevCropRect(0f, 0f, 1f, 1f)
    val imgRatio = if (bmp != null && bmp.height > 0) bmp.width.toFloat() / bmp.height.toFloat() else 1f
    val targetRatio = when (aspect) {
        "1:1" -> 1f
        "4:5" -> 0.8f
        "3:2" -> 1.5f
        "16:9" -> 16f / 9f
        else -> return DevCropRect(0f, 0f, 1f, 1f)
    }
    return if (targetRatio > imgRatio) {
        val normH = (imgRatio / targetRatio).coerceIn(0.15f, 1f)
        val margin = (1f - normH) / 2f
        DevCropRect(0f, margin, 1f, 1f - margin)
    } else {
        val normW = (targetRatio / imgRatio).coerceIn(0.15f, 1f)
        val margin = (1f - normW) / 2f
        DevCropRect(margin, 0f, 1f - margin, 1f)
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
