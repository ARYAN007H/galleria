package com.galleria.android.ui.darkroom

import android.content.Intent
import android.graphics.Bitmap
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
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
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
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
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Redo
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.rounded.AspectRatio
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
import androidx.compose.material.icons.rounded.Brush
import androidx.compose.material.icons.rounded.Camera
import androidx.compose.material.icons.rounded.CenterFocusStrong
import androidx.compose.material.icons.rounded.CloudQueue
import androidx.compose.material.icons.rounded.ColorLens
import androidx.compose.material.icons.rounded.Colorize
import androidx.compose.material.icons.rounded.Compare
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Contrast
import androidx.compose.material.icons.rounded.Crop
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Details
import androidx.compose.material.icons.rounded.FilterTiltShift
import androidx.compose.material.icons.rounded.FilterVintage
import androidx.compose.material.icons.rounded.Flip
import androidx.compose.material.icons.rounded.Grain
import androidx.compose.material.icons.rounded.Healing
import androidx.compose.material.icons.rounded.InvertColors
import androidx.compose.material.icons.rounded.LensBlur
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.QrCodeScanner
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.RotateRight
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material.icons.rounded.ScatterPlot
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Straighten
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material.icons.rounded.Texture
import androidx.compose.material.icons.rounded.Thermostat
import androidx.compose.material.icons.rounded.Tonality
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.Vignette
import androidx.compose.material.icons.rounded.WaterDrop
import androidx.compose.material.icons.rounded.WbSunny
import androidx.compose.material.icons.rounded.ZoomOutMap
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
import androidx.compose.runtime.CompositionLocalProvider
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
import com.galleria.android.data.model.DevCalibration
import com.galleria.android.data.model.DevCrop
import com.galleria.android.data.model.DevCropGeometry
import com.galleria.android.data.model.DevCurve
import com.galleria.android.data.model.DevGeometry
import com.galleria.android.data.model.DevHsl
import com.galleria.android.data.model.DevLensBlur
import com.galleria.android.data.model.DevMask
import com.galleria.android.data.model.DevMaskComponent
import com.galleria.android.data.model.DevMaskShape
import com.galleria.android.data.model.DevOptics
import com.galleria.android.data.model.DevPoint
import com.galleria.android.data.model.DevPointColor
import com.galleria.android.data.model.DevSpot
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.data.model.FilmRecipe
import com.galleria.android.engine.DevelopSessionController
import com.galleria.android.engine.ExportOptions
import com.galleria.android.engine.HistogramData
import com.galleria.android.ui.theme.GalleriaMonoFont
import com.galleria.android.ui.theme.GalleriaTokens
import com.galleria.android.ui.theme.LocalGalleriaTokens
import com.galleria.android.ui.theme.studioTokensFor
import kotlinx.coroutines.Job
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
    activeDepthEngineLabel: String = "Halo-Free Occlusion Depth",
    savedDraftJson: String? = null,
    onSaveDraft: (DevelopSettings) -> Unit = {},
    onClearDraft: () -> Unit = {},
    onNavigatePhoto: ((Int) -> Unit)? = null,
    onSettingsSaved: (DevelopSettings) -> Unit,
    onCopyRecipe: (DevelopSettings) -> Unit,
    onSaveCustomRecipe: (String, DevelopSettings) -> Unit,
    onExportedMessage: (String) -> Unit,
    onErrorMessage: (String, String?) -> Unit = { action, reason ->
        onExportedMessage(if (reason.isNullOrBlank()) "$action failed" else "$action failed: $reason")
    },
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
    val snapshots = remember(photoUri) { mutableStateListOf<Pair<String, DevelopSettings>>() }
    var showHistorySheet by remember { mutableStateOf(false) }
    var newSnapshotName by remember { mutableStateOf("") }
    val draftRecovery = remember(photoUri) { DraftRecoveryController(initialSettings) }
    var pendingDraft by remember(photoUri) { mutableStateOf<DevelopSettings?>(null) }
    var draftSaveJob by remember(photoUri) { mutableStateOf<Job?>(null) }

    LaunchedEffect(photoUri, savedDraftJson) {
        pendingDraft = draftRecovery.onSavedDraftObserved(savedDraftJson)
    }

    DisposableEffect(photoUri) {
        onDispose {
            draftSaveJob?.cancel()
            draftSaveJob = null
        }
    }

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
    var showQrScanner by remember { mutableStateOf(false) }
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
    var colorSubMode by remember { mutableIntStateOf(0) } // 0 = HSL, 1 = Grading, 2 = Point Color, 3 = Calibration
    var hslBandIndex by remember { mutableIntStateOf(0) }
    var hslChannelMode by remember { mutableIntStateOf(0) } // 0 = Hue, 1 = Sat, 2 = Lum
    var gradeZone by remember { mutableIntStateOf(0) }
    var selectedPointColorId by remember { mutableStateOf<String?>(null) }
    var selectedPointColorParam by remember { mutableStateOf("hue_shift") }
    var selectedCalParam by remember { mutableStateOf("shadows_tint") }
    var detailSubMode by remember { mutableIntStateOf(0) } // 0 = Detail & FX, 1 = AI Blur, 2 = Heal
    var selectedDetailParam by remember { mutableStateOf("texture") }
    var selectedBlurParam by remember { mutableStateOf("amount") }
    var healMode by remember { mutableStateOf("heal") }
    var selectedSpotId by remember { mutableStateOf<String?>(null) }
    var selectedSpotParam by remember { mutableStateOf("radius") }
    var cropSubMode by remember { mutableIntStateOf(0) } // 0 = Crop & Straighten, 1 = Transform, 2 = Local Masks
    var selectedTransformParam by remember { mutableStateOf("vertical") }
    var activeAspect by remember { mutableStateOf("free") }
    var aspectPortrait by remember { mutableStateOf(false) }
    var isStraightening by remember { mutableStateOf(false) }
    var curveChannel by remember { mutableIntStateOf(0) }
    var activeMaskId by remember { mutableStateOf<Long?>(null) }
    var selectedMaskParam by remember { mutableStateOf("exposure") }
    var maskBrushSize by remember { mutableFloatStateOf(0.06f) }
    var maskBrushErase by remember { mutableStateOf(false) }
    var showMaskOverlay by remember { mutableStateOf(true) }
    var activeRecipe by remember { mutableStateOf<FilmRecipe?>(null) }
    var selectedRecipeCategory by remember { mutableStateOf("All") }
    var recipeAmount by remember { mutableFloatStateOf(100f) }
    val dialHudController = remember { DialHudController() }

    val inCropMode = activeTab == DarkroomTab.CROP && cropSubMode == 0
    val inMaskEditMode = activeTab == DarkroomTab.CROP && cropSubMode == 2
    val inLensBlurMode = activeTab == DarkroomTab.DETAIL && detailSubMode == 1 && settings.lensBlur.enabled
    val inHealMode = activeTab == DarkroomTab.DETAIL && detailSubMode == 2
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
        when (val draftAction = draftRecovery.onEdit(next, commitToUndo)) {
            is DraftPersistAction.SaveDebounced -> {
                draftSaveJob?.cancel()
                draftSaveJob = scope.launch {
                    delay(350)
                    onSaveDraft(draftAction.settings)
                }
            }
            DraftPersistAction.Clear -> {
                draftSaveJob?.cancel()
                draftSaveJob = null
                onClearDraft()
            }
        }
        if (!skipRender) {
            pushRender(next, draft = !commitToUndo)
        }
        if (commitToUndo) onSettingsSaved(next)
    }

    fun commitCurrent() {
        draftSaveJob?.cancel()
        draftSaveJob = null
        pushRender(settings, draft = false)
        onSettingsSaved(settings)
        onClearDraft()
    }

    // Single-worker frame loop: zero cancellation thrash & throttled histogram updates on drafts
    LaunchedEffect(photoUri, isEngineReady) {
        if (!isEngineReady) return@LaunchedEffect
        var lastHistogramUpdateMs = 0L
        for (firstReq in renderChannel) {
            var req = firstReq
            if (!req.draft) {
                delay(48)
                // If a newer draft or final request arrived while settling, supersede it immediately
                renderChannel.tryReceive().getOrNull()?.let { newer -> req = newer }
            }
            val frame = controller.renderPreview(
                settings = req.settings,
                draft = req.draft,
                maxEdge = if (req.draft) 400 else 1440,
                applyCrop = req.applyCrop,
            )
            if (frame != null) {
                renderedBitmap = frame.bitmap
                if (frame.histogram.hasData()) {
                    val now = android.os.SystemClock.uptimeMillis()
                    if (!req.draft || now - lastHistogramUpdateMs >= 110L) {
                        lastHistogramUpdateMs = now
                        histogram = frame.histogram
                    }
                }
            }
        }
    }

    // Instant visual open: display sampled bitmap immediately while Rust decodes proxy in background
    LaunchedEffect(photoUri) {
        isEngineReady = false
        runCatching {
            val quickPreview = mediaRepo.decodeSampledBitmap(photoUri, 1440)
            if (quickPreview == null) {
                onErrorMessage("Open photo", "Could not decode image file on device")
                return@LaunchedEffect
            }
            originalBitmap = quickPreview
            if (renderedBitmap == null) {
                renderedBitmap = quickPreview
            }
            val rawBytes = mediaRepo.readBoundedBytes(photoUri)
            controller.loadPhoto(photoUri, rawBytes, quickPreview, maxProxyEdge = 1680)
            isEngineReady = true
            pushRender(settings, draft = false, applyCrop = true)
        }.onFailure { err ->
            onErrorMessage("Open Darkroom", err.message)
        }
    }

    // Re-render cleanly when entering/leaving Crop/Mask/Blur/Heal modes, and reset zoom so handles align 1:1
    LaunchedEffect(activeTab, cropSubMode, detailSubMode) {
        if (inCropMode || inMaskEditMode || inLensBlurMode || inHealMode) {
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
            onClearDraft()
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

    CompositionLocalProvider(
        LocalDialHudController provides dialHudController,
    ) {
    Box(modifier = Modifier.fillMaxSize()) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(tokens.bgBase)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // 1. Compact, Theme-Adaptive Top Studio Bar (sized cleanly so Export never clips on 360dp phones)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(50.dp)
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(5.dp),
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
                        .height(33.dp)
                        .clip(RoundedCornerShape(17.dp))
                        .background(tokens.bgElevated)
                        .border(1.dp, tokens.borderSubtle, RoundedCornerShape(17.dp))
                        .padding(horizontal = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .size(29.dp)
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
                            .size(29.dp)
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
                            modifier = Modifier.size(17.dp),
                        )
                    }
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                StudioIconPill(
                    icon = Icons.Rounded.Compare,
                    contentDescription = "Before and after",
                    tint = if (showOriginal) tokens.accent else tokens.textSecondary,
                    active = showOriginal,
                    tokens = tokens,
                    onClick = { showOriginal = !showOriginal },
                )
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
                            text = { Text("History & Snapshots (${undoStack.size})", color = tokens.textPrimary) },
                            leadingIcon = { Icon(Icons.Rounded.History, null, tint = tokens.accent) },
                            onClick = {
                                showOverflowMenu = false
                                showHistorySheet = true
                            },
                        )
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
                            text = { Text("Scan QR Recipe", color = tokens.textPrimary) },
                            leadingIcon = { Icon(Icons.Rounded.QrCodeScanner, null, tint = tokens.accent) },
                            onClick = {
                                showOverflowMenu = false
                                showQrScanner = true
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

                // Crisp single-line Export pill (never truncates on compact phones)
                Box(
                    modifier = Modifier
                        .height(33.dp)
                        .clip(RoundedCornerShape(17.dp))
                        .background(tokens.accent)
                        .clickable { showExportSheet = true }
                        .padding(horizontal = 12.dp),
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
        val gesturesBlockedByOverlay = inCropMode || inMaskEditMode || inLensBlurMode || inHealMode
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
                }
                .pointerInput(gesturesBlockedByOverlay, targetZoom, onNavigatePhoto) {
                    if (!gesturesBlockedByOverlay && onNavigatePhoto != null && targetZoom <= 1.02f) {
                        var dragAccumX = 0f
                        detectHorizontalDragGestures(
                            onDragStart = { dragAccumX = 0f },
                            onHorizontalDrag = { _, dragAmount -> dragAccumX += dragAmount },
                            onDragEnd = {
                                if (dragAccumX > 110f) {
                                    onSettingsSaved(settings)
                                    onNavigatePhoto(-1)
                                } else if (dragAccumX < -110f) {
                                    onSettingsSaved(settings)
                                    onNavigatePhoto(1)
                                }
                                dragAccumX = 0f
                            },
                            onDragCancel = { dragAccumX = 0f },
                        )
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

            // Precision Mask Overlay (1:1 aligned to fitted image bounds, draggable handles + brush paint)
            if (inMaskEditMode && !showOriginal && activeBitmap != null) {
                val selectedMask = settings.masks.firstOrNull { it.id == activeMaskId }
                    ?: settings.masks.firstOrNull()
                if (selectedMask != null) {
                    MaskStudioOverlay(
                        mask = selectedMask,
                        imageWidth = bmpWidth,
                        imageHeight = bmpHeight,
                        brushSize = maskBrushSize,
                        brushErase = maskBrushErase,
                        showMaskOverlay = showMaskOverlay,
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

            // Interactive AI Lens Blur Tap-to-Focus Reticle Overlay
            if (inLensBlurMode && !showOriginal && activeBitmap != null) {
                LensBlurFocusOverlay(
                    focusX = settings.lensBlur.focusX,
                    focusY = settings.lensBlur.focusY,
                    focalRange = settings.lensBlur.focalRange,
                    aiFocus = settings.lensBlur.aiFocus,
                    imageWidth = bmpWidth,
                    imageHeight = bmpHeight,
                    stagePaddingDp = stagePaddingDp,
                    tokens = tokens,
                    onFocusChange = { fx, fy ->
                        updateSettings(
                            settings.copy(lensBlur = settings.lensBlur.copy(focusX = fx, focusY = fy)),
                            commitToUndo = false,
                        )
                    },
                    onCommit = { commitCurrent() },
                )
            }

            // Interactive Heal / Clone Retouching Overlay
            if (inHealMode && !showOriginal && activeBitmap != null) {
                HealSpotsOverlay(
                    spots = settings.spots,
                    selectedSpotId = selectedSpotId,
                    imageWidth = bmpWidth,
                    imageHeight = bmpHeight,
                    stagePaddingDp = stagePaddingDp,
                    tokens = tokens,
                    onAddSpot = { nx, ny ->
                        val id = "spot-${System.currentTimeMillis()}"
                        val nextSpot = DevSpot(
                            id = id,
                            mode = healMode,
                            x = nx,
                            y = ny,
                            srcX = (nx - 0.08f).coerceIn(0.04f, 0.96f),
                            srcY = (ny - 0.06f).coerceIn(0.04f, 0.96f),
                            radius = 0.045f,
                            feather = 50f,
                            opacity = 100f,
                        )
                        selectedSpotId = id
                        updateSettings(settings.copy(spots = settings.spots + nextSpot), commitToUndo = true)
                    },
                    onSelectSpot = { selectedSpotId = it },
                    onUpdateSpot = { updated ->
                        val nextSpots = settings.spots.map { if (it.id == updated.id) updated else it }
                        updateSettings(settings.copy(spots = nextSpots), commitToUndo = false)
                    },
                    onCommit = { commitCurrent() },
                )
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

            // Crash-Safe Darkroom Draft Recovery Banner
            val recovered = pendingDraft
            if (recovered != null) {
                Row(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(horizontal = 12.dp, vertical = 10.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(tokens.bgGlassStrong)
                        .border(1.dp, tokens.accent.copy(alpha = 0.45f), RoundedCornerShape(14.dp))
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = "Unsaved edits found",
                        style = MaterialTheme.typography.labelMedium,
                        color = tokens.textPrimary,
                    )
                    TextButton(
                        onClick = {
                            val toRestore = draftRecovery.restore()
                            pendingDraft = null
                            if (toRestore != null) {
                                updateSettings(toRestore, commitToUndo = true)
                                onExportedMessage("Recovered unsaved Darkroom edits")
                            } else {
                                onClearDraft()
                            }
                        },
                    ) {
                        Text("Restore", color = tokens.accent)
                    }
                    TextButton(
                        onClick = {
                            draftRecovery.discard()
                            pendingDraft = null
                            draftSaveJob?.cancel()
                            draftSaveJob = null
                            onClearDraft()
                        },
                    ) {
                        Text("Discard", color = tokens.textSecondary)
                    }
                }
            }

            // Isolated Floating Live Scrubbing HUD Pill at BottomCenter (never collides with Histogram
            // and never triggers parent DarkroomScreen recompositions during 120fps dial scrubbing!)
            FloatingDialHudOverlay(
                controller = dialHudController,
                hidden = showOriginal || recovered != null,
                tokens = tokens,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 12.dp),
            )
        }

        // 3. Tactile Studio Control Sheet (Adaptive Tight Dock — ZERO blank dead space above bottom bar!)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(topStart = 22.dp, topEnd = 22.dp))
                .background(tokens.bgElevated)
                .border(
                    width = 1.dp,
                    color = tokens.borderSubtle,
                    shape = RoundedCornerShape(topStart = 22.dp, topEnd = 22.dp),
                ),
        ) {
            Spacer(Modifier.height(6.dp))

            // Active Tab Studio Controls — wraps tightly to active tool panel height so canvas gets max room
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .wrapContentHeight()
                    .heightIn(min = 166.dp, max = 244.dp)
                    .animateContentSize(
                        animationSpec = spring(
                            dampingRatio = 0.88f,
                            stiffness = Spring.StiffnessMediumLow,
                        ),
                    )
                    .padding(bottom = 4.dp),
                contentAlignment = Alignment.BottomCenter,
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
                            selectedCategory = selectedRecipeCategory,
                            recipeAmount = recipeAmount,
                            tokens = tokens,
                            onSelectCategory = { selectedRecipeCategory = it },
                            onClearRecipe = {
                                activeRecipe = null
                                recipeAmount = 100f
                                updateSettings(
                                    DevelopSettings(
                                        lensBlur = settings.lensBlur,
                                        optics = settings.optics,
                                        geometry = settings.geometry,
                                        crop = settings.crop,
                                        orientation = settings.orientation,
                                        masks = settings.masks,
                                        spots = settings.spots,
                                    ),
                                    commitToUndo = true,
                                )
                            },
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
                            onScanQr = { showQrScanner = true },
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
                            selectedPointColorId = selectedPointColorId,
                            selectedPointColorParam = selectedPointColorParam,
                            selectedCalParam = selectedCalParam,
                            tokens = tokens,
                            onSubModeChange = { colorSubMode = it },
                            onHslBandChange = { hslBandIndex = it },
                            onHslChannelModeChange = { hslChannelMode = it },
                            onGradeZoneChange = { gradeZone = it },
                            onSelectPointColor = { selectedPointColorId = it },
                            onSelectPointColorParam = { selectedPointColorParam = it },
                            onSelectCalParam = { selectedCalParam = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.DETAIL -> DetailDialPanel(
                            settings = settings,
                            subMode = detailSubMode,
                            selectedParamId = selectedDetailParam,
                            selectedBlurParam = selectedBlurParam,
                            healMode = healMode,
                            selectedSpotId = selectedSpotId,
                            selectedSpotParam = selectedSpotParam,
                            activeDepthEngineLabel = activeDepthEngineLabel,
                            tokens = tokens,
                            onSubModeChange = { detailSubMode = it },
                            onSelectParam = { selectedDetailParam = it },
                            onSelectBlurParam = { selectedBlurParam = it },
                            onHealModeChange = { healMode = it },
                            onSelectSpot = { selectedSpotId = it },
                            onSelectSpotParam = { selectedSpotParam = it },
                            onChange = { next, commit -> updateSettings(next, commitToUndo = commit) },
                            onCommit = { commitCurrent() },
                        )

                        DarkroomTab.CROP -> CropAndMasksDialPanel(
                            settings = settings,
                            subMode = cropSubMode,
                            activeAspect = activeAspect,
                            aspectPortrait = aspectPortrait,
                            selectedTransformParam = selectedTransformParam,
                            activeMaskId = activeMaskId,
                            selectedMaskParam = selectedMaskParam,
                            brushSize = maskBrushSize,
                            brushErase = maskBrushErase,
                            showMaskOverlay = showMaskOverlay,
                            tokens = tokens,
                            onSubModeChange = { cropSubMode = it },
                            onSelectTransformParam = { selectedTransformParam = it },
                            onBrushSizeChange = { maskBrushSize = it },
                            onBrushEraseChange = { maskBrushErase = it },
                            onToggleMaskOverlay = { showMaskOverlay = !showMaskOverlay },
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
    AnimatedVisibility(
        visible = showQrScanner,
        enter = fadeIn(tween(180)),
        exit = fadeOut(tween(150)),
    ) {
        com.galleria.android.ui.scanner.QrRecipeScannerScreen(
            applyActionLabel = "Apply & Save",
            onImportRecipe = { item ->
                onSaveCustomRecipe(item.name, item.settings)
                val importedRecipe = FilmRecipe(
                    id = "qr_${System.currentTimeMillis()}",
                    name = item.name,
                    category = "Custom",
                    accentHex = 0xFF7EB2FFL,
                    settings = item.settings,
                )
                activeRecipe = importedRecipe
                recipeAmount = 100f
                updateSettings(
                    BuiltInRecipes.applyRecipeCleanly(settings, importedRecipe, 100f),
                    commitToUndo = true,
                )
                onExportedMessage("Applied QR recipe \"${item.name}\"")
            },
            onDismiss = { showQrScanner = false },
        )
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
                    val exportOpts = ExportOptions(format = format, quality = quality, maxLongEdge = maxEdge)
                    // Fast path: run native LightCraft export directly without wasting seconds pre-decoding
                    // a 3200px Android Bitmap; only decode fallback Bitmap if native export fails.
                    val nativeResult = if (com.galleria.android.engine.NativeLightCraftBridge.isNativeAvailable && rawBytes != null) {
                        controller.exportBytes(
                            sourceBytes = rawBytes,
                            fallbackFullBitmap = null,
                            settings = settings,
                            options = exportOpts,
                        )
                    } else {
                        null
                    }
                    val exported = nativeResult ?: run {
                        val fallbackFull = mediaRepo.decodeSampledBitmap(photoUri, if (maxEdge > 0) maxEdge else 3200)
                        controller.exportBytes(
                            sourceBytes = null,
                            fallbackFullBitmap = fallbackFull,
                            settings = settings,
                            options = exportOpts,
                        )
                    }
                    isExporting = false
                    showExportSheet = false
                    if (exported == null || exported.isEmpty()) {
                        onErrorMessage("Export photo", "Could not encode image in ${format.uppercase()} format")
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
                        } else {
                            onErrorMessage("Share photo", "Could not prepare temporary share file")
                        }
                    } else {
                        val savedUri = mediaRepo.saveImageToGallery(exported, fileName, mime)
                        if (savedUri != null) {
                            onExportedMessage("Saved to Pictures/Galleria")
                        } else {
                            onErrorMessage("Save to gallery", "Storage write permission denied or disk full")
                        }
                    }
                }
            },
        )
    }

    // Non-Destructive History Filmstrip & Named Snapshots Bottom Sheet
    if (showHistorySheet) {
        ModalBottomSheet(
            onDismissRequest = { showHistorySheet = false },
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
                Text("History & Named Snapshots", style = MaterialTheme.typography.titleMedium)

                // Save Named Snapshot composer
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = newSnapshotName,
                        onValueChange = { newSnapshotName = it.take(36) },
                        label = { Text("Snapshot name (e.g. Warm Print)") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    Button(
                        enabled = newSnapshotName.isNotBlank(),
                        onClick = {
                            snapshots.add(0, newSnapshotName.trim() to settings.sanitized())
                            newSnapshotName = ""
                            onExportedMessage("Saved snapshot")
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = tokens.accent,
                            contentColor = tokens.accentOn,
                        ),
                    ) {
                        Text("Save")
                    }
                }

                if (snapshots.isNotEmpty()) {
                    Text("Snapshots", style = MaterialTheme.typography.labelMedium, color = tokens.textSecondary)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        snapshots.forEach { (label, snapSettings) ->
                            StudioMiniChip(
                                label = label,
                                selected = settings == snapSettings,
                                tokens = tokens,
                                onClick = {
                                    updateSettings(snapSettings, commitToUndo = true)
                                    showHistorySheet = false
                                    onExportedMessage("Restored snapshot \"$label\"")
                                },
                            )
                        }
                    }
                }

                Text(
                    text = "Edit History (${undoStack.size} step${if (undoStack.size == 1) "" else "s"})",
                    style = MaterialTheme.typography.labelMedium,
                    color = tokens.textSecondary,
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    StudioMiniChip(
                        label = "Original",
                        selected = !settings.isModified,
                        tokens = tokens,
                        onClick = {
                            updateSettings(DevelopSettings.DEFAULT, commitToUndo = true)
                            showHistorySheet = false
                        },
                    )
                    undoStack.forEachIndexed { idx, step ->
                        StudioMiniChip(
                            label = "Step ${idx + 1}",
                            selected = false,
                            tokens = tokens,
                            onClick = {
                                updateSettings(step, commitToUndo = true)
                                showHistorySheet = false
                            },
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
            }
        }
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
    selectedCategory: String,
    recipeAmount: Float,
    tokens: GalleriaTokens,
    onSelectCategory: (String) -> Unit,
    onClearRecipe: () -> Unit,
    onSelectRecipe: (FilmRecipe) -> Unit,
    onSelectCustomPreset: (CustomPresetEntity) -> Unit,
    onAmountChange: (Float) -> Unit,
    onCommit: () -> Unit,
    onSaveCustom: () -> Unit,
    onScanQr: () -> Unit,
) {
    val visibleRecipes = remember(selectedCategory) {
        if (selectedCategory == "All") BuiltInRecipes.ALL
        else BuiltInRecipes.ALL.filter { it.category == selectedCategory }
    }

    Column(
        modifier = Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Column {
            // Category filter strip + Scan QR + Save Current buttons
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 1.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    BuiltInRecipes.CATEGORIES.forEach { cat ->
                        StudioMiniChip(
                            label = cat,
                            selected = selectedCategory == cat,
                            tokens = tokens,
                            onClick = { onSelectCategory(cat) },
                        )
                    }
                }
                Spacer(Modifier.width(6.dp))
                Row(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(tokens.bgElevated)
                        .border(1.dp, tokens.borderSubtle, RoundedCornerShape(8.dp))
                        .clickable(onClick = onScanQr)
                        .padding(horizontal = 7.dp, vertical = 3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(
                        Icons.Rounded.QrCodeScanner,
                        contentDescription = "Scan QR recipe",
                        tint = tokens.accent,
                        modifier = Modifier.size(13.dp),
                    )
                    Text(
                        text = "QR",
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = tokens.textPrimary,
                    )
                }
                Spacer(Modifier.width(4.dp))
                Text(
                    text = "+ Save",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = tokens.accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable(onClick = onSaveCustom)
                        .padding(horizontal = 7.dp, vertical = 3.dp),
                )
            }
            Spacer(Modifier.height(7.dp))
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(9.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                // Snapseed-style one-tap Original reset card
                RecipeCardChip(
                    name = "Original",
                    subtitle = "No Look",
                    swatch = tokens.textTertiary,
                    selected = activeRecipe == null,
                    tokens = tokens,
                    onClick = onClearRecipe,
                )
                visibleRecipes.forEach { recipe ->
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
                if (selectedCategory == "All") {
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
                compactHeader = true,
                modifier = Modifier.padding(bottom = 8.dp),
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(78.dp)
                    .padding(horizontal = 24.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "Choose any clean optical recipe above, then fine-tune its strength with the weighted dial.",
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
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val isHdr = settings.hdr.enabled
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(14.dp))
                        .background(if (isHdr) tokens.accent else tokens.bgSurface)
                        .border(
                            1.dp,
                            if (isHdr) tokens.accent else tokens.borderSubtle,
                            RoundedCornerShape(14.dp),
                        )
                        .clickable {
                            onChange(settings.copy(hdr = settings.hdr.copy(enabled = !isHdr)), true)
                        }
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                ) {
                    Text(
                        text = "HDR",
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold),
                        color = if (isHdr) tokens.accentOn else tokens.textSecondary,
                    )
                }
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
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                ) {
                    Text(
                        text = "B&W",
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.Bold),
                        color = if (isBw) tokens.accentOn else tokens.textSecondary,
                    )
                }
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
// TAB 3: COLOR (HSL & B&W Mix / Grading Wheels / Point Color / Calibration)
// =========================================================================

@Composable
private fun ColorDialPanel(
    settings: DevelopSettings,
    subMode: Int,
    hslBandIndex: Int,
    hslChannelMode: Int,
    gradeZone: Int,
    selectedPointColorId: String?,
    selectedPointColorParam: String,
    selectedCalParam: String,
    tokens: GalleriaTokens,
    onSubModeChange: (Int) -> Unit,
    onHslBandChange: (Int) -> Unit,
    onHslChannelModeChange: (Int) -> Unit,
    onGradeZoneChange: (Int) -> Unit,
    onSelectPointColor: (String?) -> Unit,
    onSelectPointColorParam: (String) -> Unit,
    onSelectCalParam: (String) -> Unit,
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
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            SegmentedPillBar(
                options = listOf("HSL", "Grading", "Point", "Calibrate"),
                selectedIndex = subMode.coerceIn(0, 3),
                tokens = tokens,
                onSelect = onSubModeChange,
            )
            if (subMode == 0) {
                val (bandName, _) = HslBandMeta[hslBandIndex.coerceIn(0, HslBandMeta.lastIndex)]
                val bandKey = bandName.lowercase(Locale.US)
                val hsl = settings.mixer[bandKey] ?: DevHsl()
                val bwVal = settings.bwMix[bandKey] ?: 0f
                val bandModified = if (settings.treatment == "bw") abs(bwVal) > 0.5f else (abs(hsl.hue) > 0.5f || abs(hsl.sat) > 0.5f || abs(hsl.lum) > 0.5f)
                if (bandModified) {
                    Text(
                        text = "Reset $bandName",
                        style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = tokens.accent,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable {
                                if (settings.treatment == "bw") {
                                    val nextBw = settings.bwMix.toMutableMap().apply { put(bandKey, 0f) }
                                    onChange(settings.copy(bwMix = nextBw), true)
                                } else {
                                    val nextMap = settings.mixer.toMutableMap().apply { put(bandKey, DevHsl()) }
                                    onChange(settings.copy(mixer = nextMap), true)
                                }
                            }
                            .padding(horizontal = 6.dp, vertical = 3.dp),
                    )
                }
            }
            if (subMode == 3 && settings.calibration != DevCalibration()) {
                Text(
                    text = "Reset",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = tokens.accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { onChange(settings.copy(calibration = DevCalibration()), true) }
                        .padding(horizontal = 6.dp, vertical = 3.dp),
                )
            }
        }

        when (subMode) {
            0 -> {
                val (bandName, bandColor) = HslBandMeta[hslBandIndex.coerceIn(0, HslBandMeta.lastIndex)]
                val bandKey = bandName.lowercase(Locale.US)
                val hsl = settings.mixer[bandKey] ?: DevHsl()
                val isBw = settings.treatment == "bw"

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
                        val k = name.lowercase(Locale.US)
                        val modified = if (isBw) {
                            abs(settings.bwMix[k] ?: 0f) > 0.5f
                        } else {
                            val b = settings.mixer[k] ?: DevHsl()
                            abs(b.hue) > 0.5f || abs(b.sat) > 0.5f || abs(b.lum) > 0.5f
                        }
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

                if (isBw) {
                    val bwMixVal = settings.bwMix[bandKey] ?: 0f
                    TactileHorizontalDial(
                        label = "B&W $bandName Luminance",
                        value = bwMixVal,
                        min = -100f,
                        max = 100f,
                        defaultValue = 0f,
                        totalTicks = 60,
                        valueFormatter = ::fmtSigned,
                        gradientColors = listOf(Color(0xFF20242C), bandColor, Color(0xFFF2F4F8)),
                        tokens = tokens,
                        onValueChange = { v ->
                            val nextBw = settings.bwMix.toMutableMap().apply { put(bandKey, v) }
                            onChange(settings.copy(bwMix = nextBw), false)
                        },
                        onValueChangeFinished = onCommit,
                        compactHeader = true,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                } else {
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
                }
            }

            1 -> {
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

            2 -> {
                // Point Color Swatches (LightCraft v0.21)
                val activePc = settings.pointColor.firstOrNull { it.id == selectedPointColorId }
                    ?: settings.pointColor.firstOrNull()

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val quickTargets = listOf(
                        Triple("Sky", 210f, Color(0xFF38BDF8)),
                        Triple("Skin", 24f, Color(0xFFE6A57E)),
                        Triple("Foliage", 120f, Color(0xFF52B788)),
                        Triple("Warm", 42f, Color(0xFFFFCA3A)),
                    )
                    quickTargets.forEach { (label, hue, col) ->
                        StudioMiniChip(
                            label = "+ $label",
                            selected = false,
                            activeColor = col,
                            tokens = tokens,
                            onClick = {
                                if (settings.pointColor.size < 8) {
                                    val id = "pc-${System.currentTimeMillis()}"
                                    val pc = DevPointColor(
                                        id = id,
                                        name = label,
                                        srcHue = hue,
                                        srcSat = 55f,
                                        srcLum = 50f,
                                        range = 40f,
                                    )
                                    onSelectPointColor(id)
                                    onChange(settings.copy(pointColor = settings.pointColor + pc), true)
                                }
                            },
                        )
                    }
                    settings.pointColor.forEach { pc ->
                        StudioMiniChip(
                            label = pc.name,
                            selected = pc.id == activePc?.id,
                            tokens = tokens,
                            onClick = { onSelectPointColor(pc.id) },
                        )
                    }
                    if (activePc != null) {
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(CircleShape)
                                .background(tokens.bgSurface)
                                .border(1.dp, tokens.borderSubtle, CircleShape)
                                .clickable {
                                    val rem = settings.pointColor.filterNot { it.id == activePc.id }
                                    onSelectPointColor(rem.firstOrNull()?.id)
                                    onChange(settings.copy(pointColor = rem), true)
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Rounded.DeleteOutline, "Delete swatch", tint = tokens.danger, modifier = Modifier.size(16.dp))
                        }
                    }
                }

                if (activePc == null) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(140.dp)
                            .padding(horizontal = 24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "Add a Point Color swatch (Sky, Skin, Foliage, Warm) to shift specific hues cleanly.",
                            style = MaterialTheme.typography.bodySmall,
                            color = tokens.textTertiary,
                        )
                    }
                } else {
                    val pcItems = listOf(
                        DialParameterItem("src_hue", "Target", Icons.Rounded.ColorLens, activePc.srcHue, 0f, 360f, 200f, "${activePc.srcHue.roundToInt()}°", { "${it.roundToInt()}°" }),
                        DialParameterItem("hue_shift", "Hue Shift", Icons.Rounded.Palette, activePc.hueShift, -100f, 100f, 0f, fmtSigned(activePc.hueShift), ::fmtSigned),
                        DialParameterItem("sat_shift", "Sat Shift", Icons.Rounded.WaterDrop, activePc.satShift, -100f, 100f, 0f, fmtSigned(activePc.satShift), ::fmtSigned, gradientColors = SaturationGradient),
                        DialParameterItem("lum_shift", "Lum Shift", Icons.Rounded.WbSunny, activePc.lumShift, -100f, 100f, 0f, fmtSigned(activePc.lumShift), ::fmtSigned),
                        DialParameterItem("range", "Range", Icons.Rounded.BlurCircular, activePc.range, 10f, 100f, 40f, "${activePc.range.roundToInt()}", { "${it.roundToInt()}" }),
                    )
                    val cur = pcItems.firstOrNull { it.id == selectedPointColorParam } ?: pcItems.first()
                    DialParameterCarousel(pcItems, cur.id, tokens, onSelect = { onSelectPointColorParam(it.id) })
                    TactileHorizontalDial(
                        label = "${activePc.name} ${cur.label}",
                        value = cur.value,
                        min = cur.min,
                        max = cur.max,
                        defaultValue = cur.defaultValue,
                        valueFormatter = cur.fullFormatter,
                        gradientColors = cur.gradientColors,
                        tokens = tokens,
                        compactHeader = true,
                        onValueChange = { v ->
                            val updated = settings.pointColor.map { item ->
                                if (item.id != activePc.id) item else when (cur.id) {
                                    "src_hue" -> item.copy(srcHue = v)
                                    "hue_shift" -> item.copy(hueShift = v)
                                    "sat_shift" -> item.copy(satShift = v)
                                    "lum_shift" -> item.copy(lumShift = v)
                                    else -> item.copy(range = v)
                                }
                            }
                            onChange(settings.copy(pointColor = updated), false)
                        },
                        onValueChangeFinished = onCommit,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                }
            }

            else -> {
                // Camera Calibration Primaries
                val cal = settings.calibration
                val calItems = listOf(
                    DialParameterItem("shadows_tint", "Sh. Tint", Icons.Rounded.Tonality, cal.shadowsTint, -100f, 100f, 0f, fmtSigned(cal.shadowsTint), ::fmtSigned, gradientColors = TintGradient),
                    DialParameterItem("red_hue", "Red Hue", Icons.Rounded.Camera, cal.redHue, -100f, 100f, 0f, fmtSigned(cal.redHue), ::fmtSigned),
                    DialParameterItem("red_sat", "Red Sat", Icons.Rounded.WaterDrop, cal.redSat, -100f, 100f, 0f, fmtSigned(cal.redSat), ::fmtSigned),
                    DialParameterItem("green_hue", "Grn Hue", Icons.Rounded.Camera, cal.greenHue, -100f, 100f, 0f, fmtSigned(cal.greenHue), ::fmtSigned),
                    DialParameterItem("green_sat", "Grn Sat", Icons.Rounded.WaterDrop, cal.greenSat, -100f, 100f, 0f, fmtSigned(cal.greenSat), ::fmtSigned),
                    DialParameterItem("blue_hue", "Blu Hue", Icons.Rounded.Camera, cal.blueHue, -100f, 100f, 0f, fmtSigned(cal.blueHue), ::fmtSigned),
                    DialParameterItem("blue_sat", "Blu Sat", Icons.Rounded.WaterDrop, cal.blueSat, -100f, 100f, 0f, fmtSigned(cal.blueSat), ::fmtSigned),
                )
                val cur = calItems.firstOrNull { it.id == selectedCalParam } ?: calItems.first()
                DialParameterCarousel(calItems, cur.id, tokens, onSelect = { onSelectCalParam(it.id) })
                TactileHorizontalDial(
                    label = "Calibration · ${cur.label}",
                    value = cur.value,
                    min = cur.min,
                    max = cur.max,
                    defaultValue = cur.defaultValue,
                    valueFormatter = cur.fullFormatter,
                    gradientColors = cur.gradientColors,
                    tokens = tokens,
                    compactHeader = true,
                    onValueChange = { v ->
                        val nextCal = when (cur.id) {
                            "shadows_tint" -> cal.copy(shadowsTint = v)
                            "red_hue" -> cal.copy(redHue = v)
                            "red_sat" -> cal.copy(redSat = v)
                            "green_hue" -> cal.copy(greenHue = v)
                            "green_sat" -> cal.copy(greenSat = v)
                            "blue_hue" -> cal.copy(blueHue = v)
                            else -> cal.copy(blueSat = v)
                        }
                        onChange(settings.copy(calibration = nextCal), false)
                    },
                    onValueChangeFinished = onCommit,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
            }
        }
    }
}

// =========================================================================
// TAB 4: DETAIL, OPTICS, AI LENS BLUR & HEAL/CLONE SPOTS
// =========================================================================

@Composable
private fun DetailDialPanel(
    settings: DevelopSettings,
    subMode: Int,
    selectedParamId: String,
    selectedBlurParam: String,
    healMode: String,
    selectedSpotId: String?,
    selectedSpotParam: String,
    activeDepthEngineLabel: String = "Halo-Free Occlusion Depth",
    tokens: GalleriaTokens,
    onSubModeChange: (Int) -> Unit,
    onSelectParam: (String) -> Unit,
    onSelectBlurParam: (String) -> Unit,
    onHealModeChange: (String) -> Unit,
    onSelectSpot: (String?) -> Unit,
    onSelectSpotParam: (String) -> Unit,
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
                options = listOf("Detail & Optics", "Lens Blur", "Heal"),
                selectedIndex = subMode.coerceIn(0, 2),
                tokens = tokens,
                onSelect = onSubModeChange,
            )
            when (subMode) {
                0 -> {
                    val caOn = settings.optics.removeCa
                    StudioMiniChip(
                        label = if (caOn) "CA On" else "CA Off",
                        selected = caOn,
                        tokens = tokens,
                        onClick = { onChange(settings.copy(optics = settings.optics.copy(removeCa = !caOn)), true) },
                    )
                }
                1 -> {
                    val blurOn = settings.lensBlur.enabled
                    StudioMiniChip(
                        label = if (blurOn) "Blur On" else "Enable",
                        selected = blurOn,
                        tokens = tokens,
                        onClick = {
                            onChange(settings.copy(lensBlur = settings.lensBlur.copy(enabled = !blurOn)), true)
                        },
                    )
                }
                2 -> {
                    if (settings.spots.isNotEmpty()) {
                        Text(
                            text = "Clear (${settings.spots.size})",
                            style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                            color = tokens.danger,
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .clickable {
                                    onSelectSpot(null)
                                    onChange(settings.copy(spots = emptyList()), true)
                                }
                                .padding(horizontal = 6.dp, vertical = 3.dp),
                        )
                    }
                }
            }
        }

        when (subMode) {
            0 -> {
                val detailItems = listOf(
                    DialParameterItem("texture", "Texture", Icons.Rounded.Texture, settings.effects.texture, -100f, 100f, 0f, fmtSigned(settings.effects.texture), ::fmtSigned),
                    DialParameterItem("clarity", "Clarity", Icons.Rounded.LensBlur, settings.effects.clarity, -100f, 100f, 0f, fmtSigned(settings.effects.clarity), ::fmtSigned),
                    DialParameterItem("dehaze", "Dehaze", Icons.Rounded.CloudQueue, settings.effects.dehaze, -100f, 100f, 0f, fmtSigned(settings.effects.dehaze), ::fmtSigned),
                    DialParameterItem("sharpen", "Sharpen", Icons.Rounded.Details, settings.detail.sharpenAmount, 0f, 150f, 0f, "${settings.detail.sharpenAmount.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("luma_nr", "Luma NR", Icons.Rounded.BlurOn, settings.detail.nrLuminance, 0f, 100f, 0f, "${settings.detail.nrLuminance.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("color_nr", "Color NR", Icons.Rounded.BlurCircular, settings.detail.nrColor, 0f, 100f, 0f, "${settings.detail.nrColor.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("vignette", "Vignette", Icons.Rounded.Vignette, settings.vignette.amount, -100f, 100f, 0f, fmtSigned(settings.vignette.amount), ::fmtSigned),
                    DialParameterItem("midpoint", "Midpoint", Icons.Rounded.RadioButtonUnchecked, settings.vignette.midpoint, 0f, 100f, 50f, "${settings.vignette.midpoint.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("feather", "Feather", Icons.Rounded.BlurCircular, settings.vignette.feather, 0f, 100f, 50f, "${settings.vignette.feather.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("grain", "Grain", Icons.Rounded.Grain, settings.grain.amount, 0f, 100f, 0f, "${settings.grain.amount.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("grain_size", "Grain Size", Icons.Rounded.ScatterPlot, settings.grain.size, 0f, 100f, 25f, "${settings.grain.size.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("distortion", "Distortion", Icons.Rounded.FilterTiltShift, settings.optics.distortion, -100f, 100f, 0f, fmtSigned(settings.optics.distortion), ::fmtSigned),
                    DialParameterItem("defringe_p", "Defringe P", Icons.Rounded.InvertColors, settings.optics.defringePurpleAmount, 0f, 100f, 0f, "${settings.optics.defringePurpleAmount.roundToInt()}", { "${it.roundToInt()}" }),
                    DialParameterItem("defringe_g", "Defringe G", Icons.Rounded.InvertColors, settings.optics.defringeGreenAmount, 0f, 100f, 0f, "${settings.optics.defringeGreenAmount.roundToInt()}", { "${it.roundToInt()}" }),
                )
                val activeItem = detailItems.firstOrNull { it.id == selectedParamId } ?: detailItems.first()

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
                            "grain_size" -> settings.copy(grain = settings.grain.copy(size = v))
                            "distortion" -> settings.copy(optics = settings.optics.copy(distortion = v))
                            "defringe_p" -> settings.copy(optics = settings.optics.copy(defringePurpleAmount = v))
                            else -> settings.copy(optics = settings.optics.copy(defringeGreenAmount = v))
                        }
                        onChange(next, false)
                    },
                    onValueChangeFinished = onCommit,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
            }

            1 -> {
                // AI Lens Blur (Halo-Free Occlusion Depth Bokeh + Tap-to-Focus + 5 Aperture Shapes)
                val lb = settings.lensBlur
                Text(
                    text = "Engine: $activeDepthEngineLabel",
                    style = MaterialTheme.typography.labelSmall,
                    color = tokens.accent,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StudioMiniChip(
                        label = if (lb.aiFocus) "Auto Focus" else "Point Focus",
                        selected = lb.aiFocus,
                        tokens = tokens,
                        onClick = {
                            onChange(settings.copy(lensBlur = lb.copy(enabled = true, aiFocus = !lb.aiFocus)), true)
                        },
                    )
                    listOf(
                        "circle" to "Circle",
                        "bubble" to "Bubble",
                        "pentagon" to "5-Blade",
                        "ring" to "Reflex",
                        "catseye" to "Cat's Eye",
                    ).forEach { (key, label) ->
                        StudioMiniChip(
                            label = label,
                            selected = lb.bokehShape == key,
                            tokens = tokens,
                            onClick = {
                                onChange(settings.copy(lensBlur = lb.copy(enabled = true, bokehShape = key)), true)
                            },
                        )
                    }
                }

                val blurItems = listOf(
                    DialParameterItem("amount", "Blur Amount", Icons.Rounded.LensBlur, lb.amount, 0f, 100f, 35f, "${lb.amount.roundToInt()}", { "${it.roundToInt()}%" }),
                    DialParameterItem("focal_range", "Focal Range", Icons.Rounded.CenterFocusStrong, lb.focalRange, 5f, 100f, 30f, "${lb.focalRange.roundToInt()}", { "${it.roundToInt()}%" }),
                    DialParameterItem("bokeh_boost", "Bokeh Boost", Icons.Rounded.WbSunny, lb.bokehBoost, 0f, 100f, 25f, "${lb.bokehBoost.roundToInt()}", { "${it.roundToInt()}%" }),
                )
                val activeBlur = blurItems.firstOrNull { it.id == selectedBlurParam } ?: blurItems.first()
                DialParameterCarousel(blurItems, activeBlur.id, tokens, onSelect = { onSelectBlurParam(it.id) })
                TactileHorizontalDial(
                    label = activeBlur.label,
                    value = activeBlur.value,
                    min = activeBlur.min,
                    max = activeBlur.max,
                    defaultValue = activeBlur.defaultValue,
                    valueFormatter = activeBlur.fullFormatter,
                    tokens = tokens,
                    compactHeader = true,
                    onValueChange = { v ->
                        val nextLb = when (activeBlur.id) {
                            "amount" -> lb.copy(enabled = true, amount = v)
                            "focal_range" -> lb.copy(enabled = true, focalRange = v)
                            else -> lb.copy(enabled = true, bokehBoost = v)
                        }
                        onChange(settings.copy(lensBlur = nextLb), false)
                    },
                    onValueChangeFinished = onCommit,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
            }

            else -> {
                // Heal / Clone Spot Retouching
                val activeSpot = settings.spots.firstOrNull { it.id == selectedSpotId } ?: settings.spots.lastOrNull()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StudioMiniChip("Heal", healMode == "heal", tokens) { onHealModeChange("heal") }
                    StudioMiniChip("Clone", healMode == "clone", tokens) { onHealModeChange("clone") }
                    settings.spots.forEachIndexed { idx, sp ->
                        StudioMiniChip(
                            label = "#${idx + 1}",
                            selected = sp.id == activeSpot?.id,
                            tokens = tokens,
                            onClick = { onSelectSpot(sp.id) },
                        )
                    }
                    if (activeSpot != null) {
                        Box(
                            modifier = Modifier
                                .size(30.dp)
                                .clip(CircleShape)
                                .background(tokens.bgSurface)
                                .border(1.dp, tokens.borderSubtle, CircleShape)
                                .clickable {
                                    val rem = settings.spots.filterNot { it.id == activeSpot.id }
                                    onSelectSpot(rem.lastOrNull()?.id)
                                    onChange(settings.copy(spots = rem), true)
                                },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(Icons.Rounded.DeleteOutline, "Delete spot", tint = tokens.danger, modifier = Modifier.size(16.dp))
                        }
                    }
                }

                if (activeSpot == null) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(140.dp)
                            .padding(horizontal = 24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "Tap any blemish or dust spot directly on the photograph to remove it.",
                            style = MaterialTheme.typography.bodySmall,
                            color = tokens.textTertiary,
                        )
                    }
                } else {
                    val spotItems = listOf(
                        DialParameterItem("radius", "Size", Icons.Rounded.Healing, activeSpot.radius * 100f, 1f, 15f, 4.5f, "${(activeSpot.radius * 100f).roundToInt()}", { "${it.roundToInt()}%" }),
                        DialParameterItem("feather", "Feather", Icons.Rounded.BlurCircular, activeSpot.feather, 0f, 100f, 50f, "${activeSpot.feather.roundToInt()}", { "${it.roundToInt()}%" }),
                        DialParameterItem("opacity", "Opacity", Icons.Rounded.Tonality, activeSpot.opacity, 10f, 100f, 100f, "${activeSpot.opacity.roundToInt()}", { "${it.roundToInt()}%" }),
                    )
                    val cur = spotItems.firstOrNull { it.id == selectedSpotParam } ?: spotItems.first()
                    DialParameterCarousel(spotItems, cur.id, tokens, onSelect = { onSelectSpotParam(it.id) })
                    TactileHorizontalDial(
                        label = "Spot ${cur.label}",
                        value = cur.value,
                        min = cur.min,
                        max = cur.max,
                        defaultValue = cur.defaultValue,
                        valueFormatter = cur.fullFormatter,
                        tokens = tokens,
                        compactHeader = true,
                        onValueChange = { v ->
                            val nextSpots = settings.spots.map { sp ->
                                if (sp.id != activeSpot.id) sp else when (cur.id) {
                                    "radius" -> sp.copy(radius = (v / 100f).coerceIn(0.008f, 0.15f))
                                    "feather" -> sp.copy(feather = v)
                                    else -> sp.copy(opacity = v)
                                }
                            }
                            onChange(settings.copy(spots = nextSpots), false)
                        },
                        onValueChangeFinished = onCommit,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                }
            }
        }
    }
}

// =========================================================================
// TAB 5: CROP, TRANSFORM/UPRIGHT & ALL 8 LOCAL MASKS (AI + BRUSH + RANGE)
// =========================================================================

@Composable
private fun CropAndMasksDialPanel(
    settings: DevelopSettings,
    subMode: Int,
    activeAspect: String,
    aspectPortrait: Boolean,
    selectedTransformParam: String,
    activeMaskId: Long?,
    selectedMaskParam: String,
    brushSize: Float,
    brushErase: Boolean,
    showMaskOverlay: Boolean,
    tokens: GalleriaTokens,
    onSubModeChange: (Int) -> Unit,
    onSelectTransformParam: (String) -> Unit,
    onBrushSizeChange: (Float) -> Unit,
    onBrushEraseChange: (Boolean) -> Unit,
    onToggleMaskOverlay: () -> Unit,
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
                options = listOf("Crop", "Transform", "Masks"),
                selectedIndex = subMode.coerceIn(0, 2),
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
            } else if (subMode == 1 && settings.geometry != DevGeometry()) {
                Text(
                    text = "Reset",
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = tokens.accent,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { onChange(settings.copy(geometry = DevGeometry()), true) }
                        .padding(horizontal = 8.dp, vertical = 3.dp),
                )
            } else if (subMode == 2 && settings.masks.isNotEmpty()) {
                StudioMiniChip(
                    label = if (showMaskOverlay) "Mask On" else "Mask Off",
                    selected = showMaskOverlay,
                    tokens = tokens,
                    onClick = onToggleMaskOverlay,
                )
            }
        }

        when (subMode) {
            0 -> {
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
            }

            1 -> {
                // Transform / Upright Geometry
                val geom = settings.geometry
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    listOf(
                        "off" to "Off",
                        "auto" to "Auto Upright",
                        "level" to "Level",
                        "vertical" to "Vertical",
                        "full" to "Full",
                    ).forEach { (key, label) ->
                        StudioMiniChip(
                            label = label,
                            selected = geom.upright == key,
                            tokens = tokens,
                            onClick = { onChange(settings.copy(geometry = geom.copy(upright = key)), true) },
                        )
                    }
                }

                val geomItems = listOf(
                    DialParameterItem("vertical", "Vertical", Icons.Rounded.Straighten, geom.vertical, -100f, 100f, 0f, fmtSigned(geom.vertical), ::fmtSigned),
                    DialParameterItem("horizontal", "Horizontal", Icons.Rounded.SwapHoriz, geom.horizontal, -100f, 100f, 0f, fmtSigned(geom.horizontal), ::fmtSigned),
                    DialParameterItem("rotate", "Fine Angle", Icons.Rounded.RotateRight, geom.rotate, -10f, 10f, 0f, String.format(Locale.US, "%+.1f°", geom.rotate), { String.format(Locale.US, "%+.1f°", it) }),
                    DialParameterItem("aspect", "Aspect", Icons.Rounded.AspectRatio, geom.aspect, -100f, 100f, 0f, fmtSigned(geom.aspect), ::fmtSigned),
                    DialParameterItem("scale", "Scale", Icons.Rounded.ZoomOutMap, geom.scale, 50f, 150f, 100f, "${geom.scale.roundToInt()}%", { "${it.roundToInt()}%" }),
                )
                val cur = geomItems.firstOrNull { it.id == selectedTransformParam } ?: geomItems.first()
                DialParameterCarousel(geomItems, cur.id, tokens, onSelect = { onSelectTransformParam(it.id) })
                TactileHorizontalDial(
                    label = "Transform · ${cur.label}",
                    value = cur.value,
                    min = cur.min,
                    max = cur.max,
                    defaultValue = cur.defaultValue,
                    valueFormatter = cur.fullFormatter,
                    tokens = tokens,
                    compactHeader = true,
                    onValueChange = { v ->
                        val nextG = when (cur.id) {
                            "vertical" -> geom.copy(vertical = v)
                            "horizontal" -> geom.copy(horizontal = v)
                            "rotate" -> geom.copy(rotate = v)
                            "aspect" -> geom.copy(aspect = v)
                            else -> geom.copy(scale = v)
                        }
                        onChange(settings.copy(geometry = nextG), false)
                    },
                    onValueChangeFinished = onCommit,
                    modifier = Modifier.padding(bottom = 8.dp),
                )
            }

            else -> {
                // Local Masks Sub-mode (ALL 8 LightCraft v0.21 Mask Types!)
                val active = settings.masks.firstOrNull { it.id == activeMaskId } ?: settings.masks.firstOrNull()
                val activeShape = active?.components?.firstOrNull()?.shape
                val activeKind = activeShape?.kind ?: "radial"

                fun addNewMask(namePrefix: String, shape: DevMaskShape, defaultAdjust: Map<String, Float>) {
                    if (settings.masks.size < 12) {
                        val nextId = (settings.masks.maxOfOrNull { it.id } ?: 0L) + 1L
                        val next = DevMask(
                            id = nextId,
                            name = "$namePrefix $nextId",
                            components = listOf(DevMaskComponent(shape = shape)),
                            adjust = defaultAdjust,
                        )
                        onSelectMask(next.id)
                        onChange(settings.copy(masks = settings.masks + next), true)
                    }
                }

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StudioMiniChip("+ Subject", false, tokens) {
                        addNewMask("Subject", DevMaskShape(kind = "ai_subject"), mapOf("exposure" to 0.25f, "clarity" to 10f))
                    }
                    StudioMiniChip("+ Sky", false, tokens) {
                        addNewMask("Sky", DevMaskShape(kind = "ai_sky"), mapOf("exposure" to -0.35f, "dehaze" to 12f))
                    }
                    StudioMiniChip("+ Background", false, tokens) {
                        addNewMask("BG", DevMaskShape(kind = "ai_background"), mapOf("exposure" to -0.3f))
                    }
                    StudioMiniChip("+ Brush", false, tokens) {
                        onBrushEraseChange(false)
                        addNewMask("Brush", DevMaskShape(kind = "brush", strokes = emptyList(), feather = 50f), mapOf("exposure" to 0.35f))
                    }
                    StudioMiniChip("+ Radial", false, tokens) {
                        addNewMask(
                            "Radial",
                            DevMaskShape(kind = "radial", center = DevPoint(0.5f, 0.5f), rx = 0.28f, ry = 0.24f, angle = 0f, feather = 50f, invert = false),
                            mapOf("exposure" to 0.35f),
                        )
                    }
                    StudioMiniChip("+ Linear", false, tokens) {
                        addNewMask(
                            "Linear",
                            DevMaskShape(kind = "linear", start = DevPoint(0.5f, 0.15f), end = DevPoint(0.5f, 0.55f)),
                            mapOf("exposure" to -0.5f),
                        )
                    }
                    StudioMiniChip("+ Luma", false, tokens) {
                        addNewMask("Luma", DevMaskShape(kind = "luminance_range", min = 55f, max = 100f, feather = 18f), mapOf("highlights" to -20f))
                    }
                    StudioMiniChip("+ Color", false, tokens) {
                        addNewMask("Color", DevMaskShape(kind = "color_range", hue = 210f, tolerance = 35f, feather = 15f), mapOf("saturation" to 20f))
                    }
                }

                // Active mask layer chips + brush tools / invert / delete
                if (settings.masks.isNotEmpty()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                            .padding(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        settings.masks.forEachIndexed { idx, mask ->
                            val k = mask.components.firstOrNull()?.shape?.kind ?: "radial"
                            val tag = when (k) {
                                "ai_subject" -> "Subject"
                                "ai_sky" -> "Sky"
                                "ai_background" -> "BG"
                                "brush" -> "Brush"
                                "linear" -> "Linear"
                                "luminance_range" -> "Luma"
                                "color_range" -> "Color"
                                else -> "Radial"
                            }
                            StudioMiniChip(
                                label = "$tag ${idx + 1}",
                                selected = mask.id == active?.id,
                                tokens = tokens,
                                onClick = { onSelectMask(mask.id) },
                            )
                        }
                        if (active != null && activeKind == "brush") {
                            StudioMiniChip(
                                label = if (brushErase) "Erase" else "Paint",
                                selected = brushErase,
                                tokens = tokens,
                                onClick = { onBrushEraseChange(!brushErase) },
                            )
                            StudioMiniChip(
                                label = "Size ${(brushSize * 100f).roundToInt()}",
                                selected = false,
                                tokens = tokens,
                                onClick = {
                                    val nextSize = when {
                                        brushSize < 0.045f -> 0.06f
                                        brushSize < 0.09f -> 0.11f
                                        else -> 0.03f
                                    }
                                    onBrushSizeChange(nextSize)
                                },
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
                                    .size(28.dp)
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
                                Icon(Icons.Rounded.DeleteOutline, "Delete mask", tint = tokens.danger, modifier = Modifier.size(15.dp))
                            }
                        }
                    }
                }

                if (active == null) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(126.dp)
                            .padding(horizontal = 24.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = "Add a Subject, Sky, Brush, Radial, Linear, Luma, or Color Range mask above.",
                            style = MaterialTheme.typography.bodySmall,
                            color = tokens.textTertiary,
                        )
                    }
                } else {
                    val currentFeather = activeShape?.feather ?: 50f
                    val maskItems = buildList {
                        add(DialParameterItem("exposure", "Exposure", Icons.Rounded.WbSunny, active.adjust["exposure"] ?: 0f, -3f, 3f, 0f, String.format(Locale.US, "%+.1f", active.adjust["exposure"] ?: 0f), { String.format(Locale.US, "%+.2f EV", it) }))
                        add(DialParameterItem("contrast", "Contrast", Icons.Rounded.Contrast, active.adjust["contrast"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["contrast"] ?: 0f), ::fmtSigned))
                        add(DialParameterItem("highlights", "Highlights", Icons.Rounded.BrightnessHigh, active.adjust["highlights"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["highlights"] ?: 0f), ::fmtSigned))
                        add(DialParameterItem("shadows", "Shadows", Icons.Rounded.BrightnessLow, active.adjust["shadows"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["shadows"] ?: 0f), ::fmtSigned))
                        add(DialParameterItem("temp", "Temp", Icons.Rounded.Thermostat, active.adjust["temp"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["temp"] ?: 0f), ::fmtSigned, gradientColors = TempGradient))
                        add(DialParameterItem("tint", "Tint", Icons.Rounded.Colorize, active.adjust["tint"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["tint"] ?: 0f), ::fmtSigned, gradientColors = TintGradient))
                        add(DialParameterItem("saturation", "Saturation", Icons.Rounded.WaterDrop, active.adjust["saturation"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["saturation"] ?: 0f), ::fmtSigned, gradientColors = SaturationGradient))
                        add(DialParameterItem("clarity", "Clarity", Icons.Rounded.LensBlur, active.adjust["clarity"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["clarity"] ?: 0f), ::fmtSigned))
                        add(DialParameterItem("dehaze", "Dehaze", Icons.Rounded.CloudQueue, active.adjust["dehaze"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["dehaze"] ?: 0f), ::fmtSigned))
                        add(DialParameterItem("sharpness", "Sharpen", Icons.Rounded.Details, active.adjust["sharpness"] ?: 0f, -100f, 100f, 0f, fmtSigned(active.adjust["sharpness"] ?: 0f), ::fmtSigned))
                        if (activeKind == "luminance_range") {
                            val rMin = activeShape?.min ?: 20f
                            val rMax = activeShape?.max ?: 80f
                            add(DialParameterItem("range_min", "Luma Min", Icons.Rounded.Brightness2, rMin, 0f, 100f, 20f, "${rMin.roundToInt()}%", { "${it.roundToInt()}%" }))
                            add(DialParameterItem("range_max", "Luma Max", Icons.Rounded.Brightness7, rMax, 0f, 100f, 80f, "${rMax.roundToInt()}%", { "${it.roundToInt()}%" }))
                        }
                        if (activeKind == "color_range") {
                            val rHue = activeShape?.hue ?: 210f
                            val rTol = activeShape?.tolerance ?: 35f
                            add(DialParameterItem("range_hue", "Hue", Icons.Rounded.ColorLens, rHue, 0f, 360f, 210f, "${rHue.roundToInt()}°", { "${it.roundToInt()}°" }))
                            add(DialParameterItem("range_tol", "Tolerance", Icons.Rounded.Brush, rTol, 5f, 120f, 35f, "${rTol.roundToInt()}", { "${it.roundToInt()}" }))
                        }
                        if (activeKind == "brush") {
                            add(DialParameterItem("brush_size", "Brush Size", Icons.Rounded.Brush, brushSize * 100f, 1.5f, 24f, 6f, "${(brushSize * 100f).roundToInt()}", { "${it.roundToInt()}%" }))
                        }
                        if (activeKind in setOf("radial", "brush", "luminance_range", "color_range")) {
                            add(DialParameterItem("feather", "Feather", Icons.Rounded.BlurCircular, currentFeather, 0f, 100f, 50f, "${currentFeather.roundToInt()}%", { "${it.roundToInt()}%" }))
                        }
                    }
                    val activeParam = maskItems.firstOrNull { it.id == selectedMaskParam } ?: maskItems.first()

                    DialParameterCarousel(
                        items = maskItems,
                        selectedId = activeParam.id,
                        tokens = tokens,
                        onSelect = { onSelectMaskParam(it.id) },
                    )

                    TactileHorizontalDial(
                        label = if (activeParam.id == "brush_size") "Brush Size" else "Mask ${activeParam.label}",
                        value = activeParam.value,
                        min = activeParam.min,
                        max = activeParam.max,
                        defaultValue = activeParam.defaultValue,
                        valueFormatter = activeParam.fullFormatter,
                        gradientColors = activeParam.gradientColors,
                        tokens = tokens,
                        onValueChange = { v ->
                            if (activeParam.id == "brush_size") {
                                onBrushSizeChange((v / 100f).coerceIn(0.015f, 0.24f))
                            } else {
                                val nextMasks = settings.masks.map { m ->
                                    if (m.id != active.id) {
                                        m
                                    } else if (activeParam.id in setOf("feather", "range_min", "range_max", "range_hue", "range_tol") && m.components.isNotEmpty()) {
                                        val first = m.components.first()
                                        val nextShape = when (activeParam.id) {
                                            "feather" -> first.shape.copy(feather = v)
                                            "range_min" -> first.shape.copy(min = v)
                                            "range_max" -> first.shape.copy(max = v)
                                            "range_hue" -> first.shape.copy(hue = v)
                                            else -> first.shape.copy(tolerance = v)
                                        }
                                        m.copy(components = listOf(first.copy(shape = nextShape)) + m.components.drop(1))
                                    } else {
                                        m.copy(adjust = m.adjust.toMutableMap().apply { put(activeParam.id, v) })
                                    }
                                }
                                onChange(settings.copy(masks = nextMasks), false)
                            }
                        },
                        onValueChangeFinished = {
                            if (activeParam.id != "brush_size") onCommit()
                        },
                        compactHeader = true,
                        modifier = Modifier.padding(bottom = 8.dp),
                    )
                }
            }
        }
    }
}

// =========================================================================
// REUSABLE THEME-ADAPTIVE STUDIO CONTROLS
// =========================================================================

@Composable
private fun FloatingDialHudOverlay(
    controller: DialHudController,
    hidden: Boolean,
    tokens: GalleriaTokens,
    modifier: Modifier = Modifier,
) {
    val hud = controller.state
    androidx.compose.animation.AnimatedVisibility(
        visible = hud.active && !hidden,
        enter = fadeIn(tween(80)),
        exit = fadeOut(tween(140)),
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier
                .clip(RoundedCornerShape(14.dp))
                .background(Color.Black.copy(alpha = 0.78f))
                .border(1.dp, tokens.accent.copy(alpha = 0.45f), RoundedCornerShape(14.dp))
                .padding(horizontal = 14.dp, vertical = 7.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = hud.label.uppercase(Locale.US),
                    style = MaterialTheme.typography.labelSmall.copy(
                        fontSize = 10.sp,
                        letterSpacing = 0.8.sp,
                        fontWeight = FontWeight.SemiBold,
                    ),
                    color = Color.White.copy(alpha = 0.78f),
                )
                Text(
                    text = hud.formattedValue,
                    style = MaterialTheme.typography.titleSmall.copy(
                        fontFamily = GalleriaMonoFont,
                        fontWeight = FontWeight.Bold,
                    ),
                    color = Color.White,
                )
            }
            Canvas(
                modifier = Modifier
                    .width(124.dp)
                    .height(3.dp),
            ) {
                val w = size.width
                val cy = size.height / 2f
                drawLine(
                    color = Color.White.copy(alpha = 0.22f),
                    start = Offset(0f, cy),
                    end = Offset(w, cy),
                    strokeWidth = size.height,
                    cap = androidx.compose.ui.graphics.StrokeCap.Round,
                )
                val startX = minOf(hud.defaultProgress, hud.progress) * w
                val endX = maxOf(hud.defaultProgress, hud.progress) * w
                if (endX - startX > 1f) {
                    drawLine(
                        color = tokens.accent,
                        start = Offset(startX, cy),
                        end = Offset(endX, cy),
                        strokeWidth = size.height,
                        cap = androidx.compose.ui.graphics.StrokeCap.Round,
                    )
                }
                drawCircle(
                    color = Color.White,
                    radius = 2.6.dp.toPx(),
                    center = Offset(hud.progress * w, cy),
                )
            }
        }
    }
}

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
            .size(33.dp)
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
        Icon(icon, contentDescription = contentDescription, tint = tint, modifier = Modifier.size(17.dp))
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
        s.hdr.enabled ||
        s.curve != DevelopSettings.DEFAULT.curve
    DarkroomTab.COLOR -> s.mixer != DevelopSettings.DEFAULT.mixer ||
        s.bwMix != DevelopSettings.DEFAULT.bwMix ||
        s.grading != DevelopSettings.DEFAULT.grading ||
        s.pointColor.isNotEmpty() ||
        s.calibration != DevelopSettings.DEFAULT.calibration
    DarkroomTab.DETAIL -> s.effects != DevelopSettings.DEFAULT.effects ||
        s.detail != DevelopSettings.DEFAULT.detail ||
        s.vignette != DevelopSettings.DEFAULT.vignette ||
        s.grain != DevelopSettings.DEFAULT.grain ||
        s.optics != DevelopSettings.DEFAULT.optics ||
        s.lensBlur.enabled ||
        s.spots.isNotEmpty()
    DarkroomTab.CROP -> s.crop != DevelopSettings.DEFAULT.crop ||
        s.orientation != "Normal" ||
        s.geometry != DevelopSettings.DEFAULT.geometry ||
        s.masks.isNotEmpty()
}

private fun fmtSigned(v: Float): String {
    val i = v.roundToInt()
    return if (i > 0) "+$i" else "$i"
}
