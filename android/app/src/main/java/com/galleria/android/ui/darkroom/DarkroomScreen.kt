package com.galleria.android.ui.darkroom

import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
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
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Redo
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AutoFixHigh
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Flip
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.SaveAlt
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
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
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import com.galleria.android.data.db.CustomPresetEntity
import com.galleria.android.data.mediastore.MediaStoreRepository
import com.galleria.android.data.model.BuiltInRecipes
import com.galleria.android.data.model.DevCropGeometry
import com.galleria.android.data.model.DevCropRect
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
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

private enum class DarkroomCategory(val label: String) {
    LIGHT("Light"),
    COLOR("Color"),
    CURVE("Curve"),
    HSL("HSL"),
    GRADE("Grade"),
    DETAIL("Detail"),
    EFFECTS("Effects"),
    CROP("Crop"),
    MASKS("Masks"),
    RECIPES("Recipes"),
}

private val HSL_SWATCHES = listOf(
    "red" to Color(0xFFE95656),
    "orange" to Color(0xFFF09446),
    "yellow" to Color(0xFFF0D446),
    "green" to Color(0xFF56C271),
    "aqua" to Color(0xFF4EC2D4),
    "blue" to Color(0xFF568BF0),
    "purple" to Color(0xFF9C69F0),
    "magenta" to Color(0xFFE65BB5),
)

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
    onShareIntent: (android.content.Intent) -> Unit,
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
    var isLoading by remember(photoUri) { mutableStateOf(true) }
    var showOriginal by remember { mutableStateOf(false) }
    var showHistogram by remember { mutableStateOf(showHistogramDefault) }
    var isExporting by remember { mutableStateOf(false) }
    var showExportSheet by remember { mutableStateOf(false) }
    var showSaveRecipeDialog by remember { mutableStateOf(false) }
    var customRecipeName by remember { mutableStateOf("") }

    // Canvas zoom/pan state
    var zoomScale by remember { mutableFloatStateOf(1f) }
    var panOffset by remember { mutableStateOf(Offset.Zero) }

    // Active tool selection (single-slider thumb-first deck)
    var category by remember { mutableStateOf(DarkroomCategory.LIGHT) }
    var lightParam by remember { mutableIntStateOf(0) }
    var colorParam by remember { mutableIntStateOf(0) }
    var curveChannel by remember { mutableIntStateOf(0) }
    var hslBandIndex by remember { mutableIntStateOf(0) }
    var hslAxis by remember { mutableIntStateOf(0) }
    var gradeZone by remember { mutableIntStateOf(0) }
    var detailParam by remember { mutableIntStateOf(0) }
    var effectsParam by remember { mutableIntStateOf(0) }
    var activeMaskId by remember { mutableStateOf<Long?>(null) }
    var maskParam by remember { mutableIntStateOf(0) }
    var activeRecipe by remember { mutableStateOf<FilmRecipe?>(null) }
    var recipeAmount by remember { mutableFloatStateOf(100f) }

    var renderJob by remember { mutableStateOf<Job?>(null) }

    fun scheduleRender(target: DevelopSettings, draft: Boolean) {
        renderJob?.cancel()
        renderJob = scope.launch {
            if (!draft) delay(45)
            val applyCrop = category != DarkroomCategory.CROP
            val frame = controller.renderPreview(
                settings = target,
                draft = draft,
                maxEdge = if (draft) 960 else 1560,
                applyCrop = applyCrop,
            )
            if (frame != null) {
                renderedBitmap = frame.bitmap
                histogram = frame.histogram
            }
        }
    }

    fun updateSettings(next: DevelopSettings, commitToUndo: Boolean = false) {
        if (commitToUndo && next != settings) {
            undoStack.add(settings)
            if (undoStack.size > 40) undoStack.removeAt(0)
            redoStack.clear()
        }
        settings = next
        scheduleRender(next, draft = !commitToUndo)
        if (commitToUndo) onSettingsSaved(next)
    }

    fun commitCurrent() {
        scheduleRender(settings, draft = false)
        onSettingsSaved(settings)
    }

    LaunchedEffect(photoUri) {
        isLoading = true
        val rawBytes = mediaRepo.readBoundedBytes(photoUri)
        val fallback = mediaRepo.decodeSampledBitmap(photoUri, 1680)
        originalBitmap = fallback
        controller.loadPhoto(photoUri, rawBytes, fallback, maxProxyEdge = 1800)
        val first = controller.renderPreview(settings, draft = false, maxEdge = 1560, applyCrop = true)
        if (first != null) {
            renderedBitmap = first.bitmap
            histogram = first.histogram
        }
        isLoading = false
    }

    LaunchedEffect(category) {
        if (!isLoading) {
            scheduleRender(settings, draft = false)
        }
    }

    DisposableEffect(Unit) {
        onDispose {
            onSettingsSaved(settings)
            controller.unload()
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(DarkroomTokens.bgBase)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // 1. Minimalist Top Studio Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(50.dp)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = {
                    onSettingsSaved(settings)
                    onClose()
                }) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Done", tint = DarkroomTokens.textPrimary)
                }
                IconButton(
                    enabled = undoStack.isNotEmpty(),
                    onClick = {
                        if (undoStack.isNotEmpty()) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            redoStack.add(settings)
                            val prev = undoStack.removeAt(undoStack.lastIndex)
                            settings = prev
                            scheduleRender(prev, draft = false)
                            onSettingsSaved(prev)
                        }
                    },
                ) {
                    Icon(
                        Icons.AutoMirrored.Rounded.Undo,
                        contentDescription = "Undo",
                        tint = if (undoStack.isNotEmpty()) DarkroomTokens.textPrimary else DarkroomTokens.textTertiary,
                    )
                }
                IconButton(
                    enabled = redoStack.isNotEmpty(),
                    onClick = {
                        if (redoStack.isNotEmpty()) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            undoStack.add(settings)
                            val next = redoStack.removeAt(redoStack.lastIndex)
                            settings = next
                            scheduleRender(next, draft = false)
                            onSettingsSaved(next)
                        }
                    },
                ) {
                    Icon(
                        Icons.AutoMirrored.Rounded.Redo,
                        contentDescription = "Redo",
                        tint = if (redoStack.isNotEmpty()) DarkroomTokens.textPrimary else DarkroomTokens.textTertiary,
                    )
                }
            }

            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = { showHistogram = !showHistogram }) {
                    Icon(
                        Icons.Rounded.BarChart,
                        contentDescription = "Toggle histogram",
                        tint = if (showHistogram) DarkroomTokens.accent else DarkroomTokens.textSecondary,
                    )
                }
                IconButton(onClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    scope.launch {
                        val enhanced = controller.autoEnhance(settings)
                        updateSettings(enhanced, commitToUndo = true)
                    }
                }) {
                    Icon(Icons.Rounded.AutoFixHigh, contentDescription = "Auto enhance", tint = DarkroomTokens.textPrimary)
                }
                IconButton(onClick = { onCopyRecipe(settings) }) {
                    Icon(Icons.Rounded.ContentCopy, contentDescription = "Copy recipe", tint = DarkroomTokens.textSecondary)
                }
                IconButton(
                    enabled = settings.isModified,
                    onClick = {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        updateSettings(DevelopSettings.DEFAULT, commitToUndo = true)
                        activeRecipe = null
                    },
                ) {
                    Icon(
                        Icons.Rounded.RestartAlt,
                        contentDescription = "Reset all edits",
                        tint = if (settings.isModified) DarkroomTokens.textPrimary else DarkroomTokens.textTertiary,
                    )
                }
                Box(
                    modifier = Modifier
                        .padding(start = 4.dp, end = 6.dp)
                        .clip(RoundedCornerShape(18.dp))
                        .background(DarkroomTokens.accent)
                        .clickable { showExportSheet = true }
                        .padding(horizontal = 14.dp, vertical = 7.dp),
                ) {
                    Text("Export", style = MaterialTheme.typography.labelMedium, color = DarkroomTokens.accentOn)
                }
            }
        }

        // 2. Top ~60% Live Photo Canvas (Pinch/Pan + Press-and-Hold Before/After + Crop/Mask overlays)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .padding(horizontal = 8.dp, vertical = 4.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(Color(0xFF07080A))
                .pointerInput(category) {
                    if (category != DarkroomCategory.MASKS) {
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
                .pointerInput(category) {
                    if (category != DarkroomCategory.MASKS) {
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
            }

            if (isLoading) {
                CircularProgressIndicator(color = DarkroomTokens.accent, strokeWidth = 2.dp)
            }

            // Interactive Rule-of-Thirds Crop Overlay when in Crop mode
            if (category == DarkroomCategory.CROP && !isLoading) {
                CropInteractiveOverlay(
                    rect = settings.crop.geometry.rect,
                    onRectChange = { r ->
                        updateSettings(
                            settings.copy(crop = settings.crop.copy(geometry = settings.crop.geometry.copy(rect = r))),
                            commitToUndo = false,
                        )
                    },
                    onCommit = ::commitCurrent,
                )
            }

            // Interactive Mask Overlay when in Masks mode
            if (category == DarkroomCategory.MASKS && !isLoading) {
                val activeMask = settings.masks.firstOrNull { it.id == activeMaskId }
                if (activeMask != null) {
                    MaskInteractiveOverlay(
                        mask = activeMask,
                        onMaskMoved = { updatedMask ->
                            val list = settings.masks.map { if (it.id == updatedMask.id) updatedMask else it }
                            updateSettings(settings.copy(masks = list), commitToUndo = false)
                        },
                        onCommit = ::commitCurrent,
                    )
                }
            }

            if (showHistogram && !isLoading) {
                LiveRgbHistogram(
                    histogram = histogram,
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(10.dp),
                )
            }

            if (showOriginal) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .padding(12.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(Color.Black.copy(alpha = 0.72f))
                        .border(1.dp, Color.White.copy(alpha = 0.25f), RoundedCornerShape(14.dp))
                        .padding(horizontal = 10.dp, vertical = 4.dp),
                ) {
                    Text("ORIGINAL", style = MaterialTheme.typography.labelSmall, color = Color.White)
                }
            }
        }

        // 3. Bottom ~40% Thumb-First Control Deck
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(DarkroomTokens.bgElevated)
                .padding(top = 10.dp, bottom = 6.dp),
        ) {
            // Active tool control area
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(176.dp),
                contentAlignment = Alignment.Center,
            ) {
                when (category) {
                    DarkroomCategory.LIGHT -> {
                        val params = listOf("Exposure", "Contrast", "Highlights", "Shadows", "Whites", "Blacks")
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            SubParamChipRow(params, lightParam) { lightParam = it }
                            when (lightParam) {
                                0 -> PrecisionRulerSlider(
                                    label = "Exposure",
                                    value = settings.light.exposure,
                                    minValue = -4f,
                                    maxValue = 4f,
                                    defaultValue = 0f,
                                    valueFormatter = ::formatEv,
                                    onValueChange = { v -> updateSettings(settings.copy(light = settings.light.copy(exposure = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                1 -> PrecisionRulerSlider(
                                    label = "Contrast",
                                    value = settings.light.contrast,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(light = settings.light.copy(contrast = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                2 -> PrecisionRulerSlider(
                                    label = "Highlights",
                                    value = settings.light.highlights,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(light = settings.light.copy(highlights = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                3 -> PrecisionRulerSlider(
                                    label = "Shadows",
                                    value = settings.light.shadows,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(light = settings.light.copy(shadows = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                4 -> PrecisionRulerSlider(
                                    label = "Whites",
                                    value = settings.light.whites,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(light = settings.light.copy(whites = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                else -> PrecisionRulerSlider(
                                    label = "Blacks",
                                    value = settings.light.blacks,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(light = settings.light.copy(blacks = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                            }
                        }
                    }

                    DarkroomCategory.COLOR -> {
                        val isBw = settings.treatment == "bw"
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                listOf("Temp", "Tint", "Vibrance", "Saturation").forEachIndexed { idx, label ->
                                    SmallToggleChip(label, colorParam == idx) { colorParam = idx }
                                }
                                SmallToggleChip(if (isBw) "B&W On" else "B&W", isBw) {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    val nextTreatment = if (isBw) "color" else "bw"
                                    updateSettings(settings.copy(treatment = nextTreatment), commitToUndo = true)
                                }
                            }
                            when (colorParam) {
                                0 -> PrecisionRulerSlider(
                                    label = "Temperature",
                                    value = settings.wb.temp,
                                    minValue = 2500f,
                                    maxValue = 12000f,
                                    defaultValue = 6500f,
                                    valueFormatter = ::formatKelvin,
                                    onValueChange = { v -> updateSettings(settings.copy(wb = settings.wb.copy(mode = "custom", temp = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                1 -> PrecisionRulerSlider(
                                    label = "Tint",
                                    value = settings.wb.tint,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(wb = settings.wb.copy(mode = "custom", tint = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                2 -> PrecisionRulerSlider(
                                    label = "Vibrance",
                                    value = settings.color.vibrance,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(color = settings.color.copy(vibrance = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                else -> PrecisionRulerSlider(
                                    label = "Saturation",
                                    value = settings.color.saturation,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(color = settings.color.copy(saturation = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                            }
                        }
                    }

                    DarkroomCategory.CURVE -> {
                        val channels = listOf("RGB", "Red", "Green", "Blue")
                        val curveColor = when (curveChannel) {
                            1 -> Color(0xFFFF6666)
                            2 -> Color(0xFF66E088)
                            3 -> Color(0xFF6BA6FF)
                            else -> Color.White
                        }
                        val pts = when (curveChannel) {
                            1 -> settings.curve.red
                            2 -> settings.curve.green
                            3 -> settings.curve.blue
                            else -> settings.curve.master
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                    channels.forEachIndexed { idx, label ->
                                        SmallToggleChip(label, curveChannel == idx) { curveChannel = idx }
                                    }
                                }
                                Text(
                                    text = "Reset",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = DarkroomTokens.accent,
                                    modifier = Modifier.clickable {
                                        val def = com.galleria.android.data.model.DevCurve.DEFAULT_CURVE_POINTS
                                        val nextCurve = when (curveChannel) {
                                            1 -> settings.curve.copy(red = def)
                                            2 -> settings.curve.copy(green = def)
                                            3 -> settings.curve.copy(blue = def)
                                            else -> settings.curve.copy(master = def)
                                        }
                                        updateSettings(settings.copy(curve = nextCurve), commitToUndo = true)
                                    },
                                )
                            }
                            TouchToneCurveEditor(
                                points = pts,
                                accentColor = curveColor,
                                onPointsChange = { updated ->
                                    val nextCurve = when (curveChannel) {
                                        1 -> settings.curve.copy(red = updated)
                                        2 -> settings.curve.copy(green = updated)
                                        3 -> settings.curve.copy(blue = updated)
                                        else -> settings.curve.copy(master = updated)
                                    }
                                    updateSettings(settings.copy(curve = nextCurve))
                                },
                                onCommit = { updateSettings(settings, commitToUndo = true) },
                            )
                        }
                    }

                    DarkroomCategory.HSL -> {
                        val bandKey = HSL_SWATCHES[hslBandIndex].first
                        val band = settings.mixer[bandKey] ?: DevHsl()
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    HSL_SWATCHES.forEachIndexed { idx, (_, color) ->
                                        Box(
                                            modifier = Modifier
                                                .size(if (hslBandIndex == idx) 26.dp else 21.dp)
                                                .clip(CircleShape)
                                                .background(color)
                                                .border(
                                                    width = if (hslBandIndex == idx) 2.5.dp else 0.dp,
                                                    color = Color.White,
                                                    shape = CircleShape,
                                                )
                                                .clickable { hslBandIndex = idx },
                                        )
                                    }
                                }
                            }
                            SubParamChipRow(listOf("Hue", "Saturation", "Luminance"), hslAxis) { hslAxis = it }
                            val currentVal = when (hslAxis) {
                                0 -> band.hue
                                1 -> band.sat
                                else -> band.lum
                            }
                            PrecisionRulerSlider(
                                label = "${bandKey.replaceFirstChar { it.uppercase() }} ${listOf("Hue", "Sat", "Lum")[hslAxis]}",
                                value = currentVal,
                                minValue = -100f,
                                maxValue = 100f,
                                valueFormatter = ::formatSignedInt,
                                onValueChange = { v ->
                                    val updatedBand = when (hslAxis) {
                                        0 -> band.copy(hue = v)
                                        1 -> band.copy(sat = v)
                                        else -> band.copy(lum = v)
                                    }
                                    updateSettings(settings.copy(mixer = settings.mixer + (bandKey to updatedBand)))
                                },
                                onDragFinished = { updateSettings(settings, commitToUndo = true) },
                            )
                        }
                    }

                    DarkroomCategory.GRADE -> {
                        val zones = listOf("Shadows", "Midtones", "Highlights", "Global")
                        val wheel = when (gradeZone) {
                            0 -> settings.grading.shadows
                            1 -> settings.grading.midtones
                            2 -> settings.grading.highlights
                            else -> settings.grading.global
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            SubParamChipRow(zones, gradeZone) { gradeZone = it }
                            ColorGradingWheelControl(
                                label = "${zones[gradeZone]} Tint",
                                wheel = wheel,
                                onWheelChange = { w ->
                                    val nextG = when (gradeZone) {
                                        0 -> settings.grading.copy(shadows = w)
                                        1 -> settings.grading.copy(midtones = w)
                                        2 -> settings.grading.copy(highlights = w)
                                        else -> settings.grading.copy(global = w)
                                    }
                                    updateSettings(settings.copy(grading = nextG))
                                },
                                onCommit = { updateSettings(settings, commitToUndo = true) },
                            )
                        }
                    }

                    DarkroomCategory.DETAIL -> {
                        val params = listOf("Texture", "Clarity", "Dehaze", "Sharpen", "Denoise", "Color NR")
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            SubParamChipRow(params, detailParam) { detailParam = it }
                            when (detailParam) {
                                0 -> PrecisionRulerSlider(
                                    label = "Texture",
                                    value = settings.effects.texture,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(effects = settings.effects.copy(texture = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                1 -> PrecisionRulerSlider(
                                    label = "Clarity",
                                    value = settings.effects.clarity,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(effects = settings.effects.copy(clarity = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                2 -> PrecisionRulerSlider(
                                    label = "Dehaze",
                                    value = settings.effects.dehaze,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(effects = settings.effects.copy(dehaze = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                3 -> PrecisionRulerSlider(
                                    label = "Sharpening",
                                    value = settings.detail.sharpenAmount,
                                    minValue = 0f,
                                    maxValue = 150f,
                                    defaultValue = 0f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(detail = settings.detail.copy(sharpenAmount = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                4 -> PrecisionRulerSlider(
                                    label = "Luminance NR",
                                    value = settings.detail.nrLuminance,
                                    minValue = 0f,
                                    maxValue = 100f,
                                    defaultValue = 0f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(detail = settings.detail.copy(nrLuminance = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                else -> PrecisionRulerSlider(
                                    label = "Color NR",
                                    value = settings.detail.nrColor,
                                    minValue = 0f,
                                    maxValue = 100f,
                                    defaultValue = 0f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(detail = settings.detail.copy(nrColor = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                            }
                        }
                    }

                    DarkroomCategory.EFFECTS -> {
                        val params = listOf("Vignette", "Midpoint", "Feather", "Film Grain", "Grain Size")
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            SubParamChipRow(params, effectsParam) { effectsParam = it }
                            when (effectsParam) {
                                0 -> PrecisionRulerSlider(
                                    label = "Vignette",
                                    value = settings.vignette.amount,
                                    minValue = -100f,
                                    maxValue = 100f,
                                    valueFormatter = ::formatSignedInt,
                                    onValueChange = { v -> updateSettings(settings.copy(vignette = settings.vignette.copy(amount = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                1 -> PrecisionRulerSlider(
                                    label = "Vignette Midpoint",
                                    value = settings.vignette.midpoint,
                                    minValue = 0f,
                                    maxValue = 100f,
                                    defaultValue = 50f,
                                    valueFormatter = { "${it.roundToInt()}%" },
                                    onValueChange = { v -> updateSettings(settings.copy(vignette = settings.vignette.copy(midpoint = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                2 -> PrecisionRulerSlider(
                                    label = "Vignette Feather",
                                    value = settings.vignette.feather,
                                    minValue = 0f,
                                    maxValue = 100f,
                                    defaultValue = 50f,
                                    valueFormatter = { "${it.roundToInt()}%" },
                                    onValueChange = { v -> updateSettings(settings.copy(vignette = settings.vignette.copy(feather = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                3 -> PrecisionRulerSlider(
                                    label = "Process V4 Grain",
                                    value = settings.grain.amount,
                                    minValue = 0f,
                                    maxValue = 100f,
                                    defaultValue = 0f,
                                    valueFormatter = { "${it.roundToInt()}" },
                                    onValueChange = { v -> updateSettings(settings.copy(grain = settings.grain.copy(amount = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                                else -> PrecisionRulerSlider(
                                    label = "Grain Size",
                                    value = settings.grain.size,
                                    minValue = 5f,
                                    maxValue = 100f,
                                    defaultValue = 25f,
                                    valueFormatter = { "${it.roundToInt()}" },
                                    onValueChange = { v -> updateSettings(settings.copy(grain = settings.grain.copy(size = v))) },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                            }
                        }
                    }

                    DarkroomCategory.CROP -> {
                        val ratios = listOf("Free" to null, "1:1" to 1f, "4:5" to 0.8f, "3:2" to 1.5f, "16:9" to 1.777f)
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                ratios.forEach { (label, ratio) ->
                                    SmallToggleChip(label, false) {
                                        val rect = if (ratio == null) DevCropRect()
                                        else {
                                            val imgAspect = originalBitmap?.let { it.width.toFloat() / it.height.coerceAtLeast(1) } ?: 1f
                                            val rel = ratio / imgAspect
                                            if (rel < 1f) {
                                                val pad = (1f - rel) / 2f
                                                DevCropRect(pad, 0f, 1f - pad, 1f)
                                            } else {
                                                val hFrac = (1f / rel).coerceIn(0.1f, 1f)
                                                val pad = (1f - hFrac) / 2f
                                                DevCropRect(0f, pad, 1f, 1f - pad)
                                            }
                                        }
                                        updateSettings(
                                            settings.copy(crop = settings.crop.copy(geometry = settings.crop.geometry.copy(rect = rect))),
                                            commitToUndo = true,
                                        )
                                    }
                                }
                                SmallToggleChip("Flip H", settings.crop.flipH) {
                                    updateSettings(settings.copy(crop = settings.crop.copy(flipH = !settings.crop.flipH)), commitToUndo = true)
                                }
                                SmallToggleChip("Flip V", settings.crop.flipV) {
                                    updateSettings(settings.copy(crop = settings.crop.copy(flipV = !settings.crop.flipV)), commitToUndo = true)
                                }
                                SmallToggleChip("Reset", false) {
                                    updateSettings(settings.copy(crop = com.galleria.android.data.model.DevCrop()), commitToUndo = true)
                                }
                            }
                            PrecisionRulerSlider(
                                label = "Straighten",
                                value = settings.crop.geometry.angle,
                                minValue = -45f,
                                maxValue = 45f,
                                defaultValue = 0f,
                                valueFormatter = { String.format(java.util.Locale.US, "%+.1f°", it) },
                                onValueChange = { deg ->
                                    updateSettings(
                                        settings.copy(crop = settings.crop.copy(geometry = settings.crop.geometry.copy(angle = deg))),
                                    )
                                },
                                onDragFinished = { updateSettings(settings, commitToUndo = true) },
                            )
                        }
                    }

                    DarkroomCategory.MASKS -> {
                        val activeMask = settings.masks.firstOrNull { it.id == activeMaskId }
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                SmallToggleChip("+ Radial", false) {
                                    val newId = System.currentTimeMillis()
                                    val mask = DevMask(
                                        id = newId,
                                        name = "Radial ${settings.masks.size + 1}",
                                        components = listOf(
                                            DevMaskComponent(
                                                shape = DevMaskShape(
                                                    kind = "radial",
                                                    center = DevPoint(0.5f, 0.5f),
                                                    rx = 0.28f,
                                                    ry = 0.28f,
                                                    feather = 55f,
                                                ),
                                            ),
                                        ),
                                        adjust = mapOf("exposure" to 0.35f),
                                    )
                                    activeMaskId = newId
                                    updateSettings(settings.copy(masks = settings.masks + mask), commitToUndo = true)
                                }
                                SmallToggleChip("+ Linear", false) {
                                    val newId = System.currentTimeMillis()
                                    val mask = DevMask(
                                        id = newId,
                                        name = "Linear ${settings.masks.size + 1}",
                                        components = listOf(
                                            DevMaskComponent(
                                                shape = DevMaskShape(
                                                    kind = "linear",
                                                    start = DevPoint(0.5f, 0.12f),
                                                    end = DevPoint(0.5f, 0.58f),
                                                ),
                                            ),
                                        ),
                                        adjust = mapOf("exposure" to -0.45f),
                                    )
                                    activeMaskId = newId
                                    updateSettings(settings.copy(masks = settings.masks + mask), commitToUndo = true)
                                }
                                settings.masks.forEach { m ->
                                    SmallToggleChip(m.name, m.id == activeMaskId) { activeMaskId = m.id }
                                }
                            }

                            if (activeMask == null) {
                                Text(
                                    text = "Add a Radial or Linear gradient mask, then drag it directly on the photo.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = DarkroomTokens.textSecondary,
                                    modifier = Modifier.padding(horizontal = 24.dp, vertical = 12.dp),
                                )
                            } else {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 20.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                        listOf("Exposure", "Temp", "Sat").forEachIndexed { idx, l ->
                                            SmallToggleChip(l, maskParam == idx) { maskParam = idx }
                                        }
                                        SmallToggleChip(if (activeMask.invert) "Inverted" else "Invert", activeMask.invert) {
                                            val list = settings.masks.map {
                                                if (it.id == activeMask.id) it.copy(invert = !it.invert) else it
                                            }
                                            updateSettings(settings.copy(masks = list), commitToUndo = true)
                                        }
                                    }
                                    IconButton(
                                        onClick = {
                                            val list = settings.masks.filterNot { it.id == activeMask.id }
                                            activeMaskId = list.firstOrNull()?.id
                                            updateSettings(settings.copy(masks = list), commitToUndo = true)
                                        },
                                        modifier = Modifier.size(32.dp),
                                    ) {
                                        Icon(Icons.Rounded.DeleteOutline, contentDescription = "Delete mask", tint = DarkroomTokens.danger, modifier = Modifier.size(18.dp))
                                    }
                                }
                                val key = listOf("exposure", "temp", "saturation")[maskParam]
                                val minV = if (maskParam == 0) -3f else -100f
                                val maxV = if (maskParam == 0) 3f else 100f
                                PrecisionRulerSlider(
                                    label = "Mask ${listOf("Exposure", "Temp", "Saturation")[maskParam]}",
                                    value = activeMask.adjust[key] ?: 0f,
                                    minValue = minV,
                                    maxValue = maxV,
                                    valueFormatter = if (maskParam == 0) ::formatEv else ::formatSignedInt,
                                    onValueChange = { v ->
                                        val list = settings.masks.map {
                                            if (it.id == activeMask.id) it.copy(adjust = it.adjust + (key to v)) else it
                                        }
                                        updateSettings(settings.copy(masks = list))
                                    },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                            }
                        }
                    }

                    DarkroomCategory.RECIPES -> {
                        val allRecipes = remember(customPresets) {
                            customPresets.mapNotNull { entity ->
                                DevelopSettings.fromJson(entity.settingsJson)?.let { parsed ->
                                    FilmRecipe(
                                        id = entity.id,
                                        name = entity.name,
                                        category = "Saved",
                                        accentHex = 0xFF7EB2FF,
                                        settings = parsed,
                                    )
                                }
                            } + BuiltInRecipes.ALL
                        }

                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .horizontalScroll(rememberScrollState())
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .height(64.dp)
                                        .clip(RoundedCornerShape(14.dp))
                                        .background(DarkroomTokens.bgSurface)
                                        .border(1.dp, DarkroomTokens.borderDefault, RoundedCornerShape(14.dp))
                                        .clickable { showSaveRecipeDialog = true }
                                        .padding(horizontal = 14.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                        Icon(Icons.Rounded.Add, contentDescription = "Save current as recipe", tint = DarkroomTokens.accent, modifier = Modifier.size(18.dp))
                                        Text("Save", style = MaterialTheme.typography.labelSmall, color = DarkroomTokens.textPrimary)
                                    }
                                }

                                allRecipes.forEach { recipe ->
                                    val selected = activeRecipe?.id == recipe.id
                                    Column(
                                        modifier = Modifier
                                            .width(86.dp)
                                            .height(64.dp)
                                            .clip(RoundedCornerShape(14.dp))
                                            .background(if (selected) DarkroomTokens.accentSubtle else DarkroomTokens.bgSurface)
                                            .border(
                                                width = if (selected) 1.5.dp else 1.dp,
                                                color = if (selected) DarkroomTokens.accent else DarkroomTokens.borderSubtle,
                                                shape = RoundedCornerShape(14.dp),
                                            )
                                            .clickable {
                                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                                activeRecipe = recipe
                                                recipeAmount = 100f
                                                val applied = BuiltInRecipes.applyRecipeCleanly(settings, recipe, 100f)
                                                updateSettings(applied, commitToUndo = true)
                                            }
                                            .padding(horizontal = 10.dp, vertical = 8.dp),
                                        verticalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Box(
                                            modifier = Modifier
                                                .size(10.dp)
                                                .clip(CircleShape)
                                                .background(Color(recipe.accentHex)),
                                        )
                                        Text(
                                            text = recipe.name,
                                            style = MaterialTheme.typography.labelMedium,
                                            color = DarkroomTokens.textPrimary,
                                            maxLines = 1,
                                        )
                                    }
                                }
                            }

                            if (activeRecipe != null) {
                                PrecisionRulerSlider(
                                    label = "${activeRecipe!!.name} Intensity",
                                    value = recipeAmount,
                                    minValue = 0f,
                                    maxValue = 180f,
                                    defaultValue = 100f,
                                    valueFormatter = { "${it.roundToInt()}%" },
                                    onValueChange = { amt ->
                                        recipeAmount = amt
                                        val applied = BuiltInRecipes.applyRecipeCleanly(settings, activeRecipe!!, amt)
                                        updateSettings(applied)
                                    },
                                    onDragFinished = { updateSettings(settings, commitToUndo = true) },
                                )
                            } else {
                                Text(
                                    text = "Tap any film recipe to grade instantly, then dial intensity.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = DarkroomTokens.textSecondary,
                                    modifier = Modifier.padding(horizontal = 24.dp, vertical = 14.dp),
                                )
                            }
                        }
                    }
                }
            }

            Spacer(Modifier.height(6.dp))

            // Primary categorized horizontal tool rail in thumb zone
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 14.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                DarkroomCategory.entries.forEach { item ->
                    val selected = item == category
                    Box(
                        modifier = Modifier
                            .height(38.dp)
                            .clip(RoundedCornerShape(19.dp))
                            .background(if (selected) DarkroomTokens.accentSubtle else Color.Transparent)
                            .border(
                                width = 1.dp,
                                color = if (selected) DarkroomTokens.accent.copy(alpha = 0.55f) else Color.Transparent,
                                shape = RoundedCornerShape(19.dp),
                            )
                            .clickable {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                category = item
                            }
                            .padding(horizontal = 14.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = item.label,
                            style = MaterialTheme.typography.labelMedium,
                            color = if (selected) DarkroomTokens.accent else DarkroomTokens.textSecondary,
                        )
                    }
                }
            }
        }
    }

    // Export Modal Bottom Sheet
    if (showExportSheet) {
        var exportFormat by remember { mutableStateOf("jpeg") }
        var exportQuality by remember { mutableIntStateOf(92) }
        var exportEdge by remember { mutableIntStateOf(0) }

        ModalBottomSheet(
            onDismissRequest = { if (!isExporting) showExportSheet = false },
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
                    Text("Export Photograph", style = MaterialTheme.typography.headlineSmall)
                    Text(controller.engineLabel, style = MaterialTheme.typography.labelSmall, color = DarkroomTokens.accent)
                }

                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("Format", style = MaterialTheme.typography.labelMedium, color = DarkroomTokens.textSecondary)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("jpeg" to "JPEG", "png" to "PNG", "webp" to "WebP", "avif" to "AVIF").forEach { (id, label) ->
                            SmallToggleChip(label, exportFormat == id) { exportFormat = id }
                        }
                    }
                }

                if (exportFormat != "png") {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text("Quality", style = MaterialTheme.typography.labelMedium, color = DarkroomTokens.textSecondary)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            listOf(82 to "Web (82%)", 92 to "Print (92%)", 100 to "Master (100%)").forEach { (q, label) ->
                                SmallToggleChip(label, exportQuality == q) { exportQuality = q }
                            }
                        }
                    }
                }

                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("Resolution", style = MaterialTheme.typography.labelMedium, color = DarkroomTokens.textSecondary)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(0 to "Full Native", 2400 to "2400 px", 1440 to "1440 px").forEach { (e, label) ->
                            SmallToggleChip(label, exportEdge == e) { exportEdge = e }
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    OutlinedButton(
                        enabled = !isExporting,
                        onClick = {
                            isExporting = true
                            scope.launch {
                                val rawBytes = mediaRepo.readBoundedBytes(photoUri)
                                val fullBmp = mediaRepo.decodeSampledBitmap(photoUri, if (exportEdge > 0) exportEdge else 3200)
                                val outBytes = controller.exportBytes(
                                    sourceBytes = rawBytes,
                                    fallbackFullBitmap = fullBmp,
                                    settings = settings,
                                    options = ExportOptions(exportFormat, exportQuality, exportEdge),
                                )
                                isExporting = false
                                if (outBytes != null) {
                                    val ext = if (exportFormat == "jpeg") "jpg" else exportFormat
                                    val base = photoDisplayName.substringBeforeLast('.')
                                    val intent = mediaRepo.shareImageBytes(outBytes, "${base}_galleria.$ext", "image/$exportFormat")
                                    if (intent != null) {
                                        showExportSheet = false
                                        onShareIntent(android.content.Intent.createChooser(intent, "Share edited photo"))
                                    }
                                }
                            }
                        },
                        shape = RoundedCornerShape(14.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        Text("Share")
                    }

                    Button(
                        enabled = !isExporting,
                        onClick = {
                            isExporting = true
                            scope.launch {
                                val rawBytes = mediaRepo.readBoundedBytes(photoUri)
                                val fullBmp = mediaRepo.decodeSampledBitmap(photoUri, if (exportEdge > 0) exportEdge else 3200)
                                val outBytes = controller.exportBytes(
                                    sourceBytes = rawBytes,
                                    fallbackFullBitmap = fullBmp,
                                    settings = settings,
                                    options = ExportOptions(exportFormat, exportQuality, exportEdge),
                                )
                                if (outBytes != null) {
                                    val ext = if (exportFormat == "jpeg") "jpg" else exportFormat
                                    val base = photoDisplayName.substringBeforeLast('.')
                                    val saved = mediaRepo.saveImageToGallery(
                                        bytes = outBytes,
                                        displayName = "${base}_galleria.$ext",
                                        mimeType = "image/$exportFormat",
                                    )
                                    isExporting = false
                                    showExportSheet = false
                                    onExportedMessage(
                                        if (saved != null) "Saved to Pictures/Galleria" else "Export failed",
                                    )
                                } else {
                                    isExporting = false
                                    onExportedMessage("Export failed")
                                }
                            }
                        },
                        shape = RoundedCornerShape(14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = DarkroomTokens.accent,
                            contentColor = DarkroomTokens.accentOn,
                        ),
                        modifier = Modifier.weight(1.4f),
                    ) {
                        if (isExporting) {
                            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp, color = DarkroomTokens.accentOn)
                        } else {
                            Icon(Icons.Rounded.SaveAlt, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("Save to Gallery")
                        }
                    }
                }
                Spacer(Modifier.height(10.dp))
            }
        }
    }

    if (showSaveRecipeDialog) {
        AlertDialog(
            onDismissRequest = { showSaveRecipeDialog = false },
            containerColor = DarkroomTokens.bgElevated,
            titleContentColor = DarkroomTokens.textPrimary,
            title = { Text("Save Custom Recipe") },
            text = {
                OutlinedTextField(
                    value = customRecipeName,
                    onValueChange = { customRecipeName = it.take(48) },
                    label = { Text("Recipe name") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        if (customRecipeName.isNotBlank()) {
                            onSaveCustomRecipe(customRecipeName.trim(), settings)
                            customRecipeName = ""
                            showSaveRecipeDialog = false
                        }
                    },
                ) { Text("Save") }
            },
            dismissButton = {
                TextButton(onClick = { showSaveRecipeDialog = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun SubParamChipRow(
    labels: List<String>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 20.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        labels.forEachIndexed { idx, label ->
            SmallToggleChip(label, selectedIndex == idx) { onSelect(idx) }
        }
    }
}

@Composable
private fun SmallToggleChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(14.dp)
    Box(
        modifier = Modifier
            .height(34.dp)
            .clip(shape)
            .background(if (selected) DarkroomTokens.accentSubtle else DarkroomTokens.bgSurface)
            .border(
                width = 1.dp,
                color = if (selected) DarkroomTokens.accent.copy(alpha = 0.6f) else DarkroomTokens.borderSubtle,
                shape = shape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = if (selected) DarkroomTokens.accent else DarkroomTokens.textSecondary,
        )
    }
}

@Composable
private fun CropInteractiveOverlay(
    rect: DevCropRect,
    onRectChange: (DevCropRect) -> Unit,
    onCommit: () -> Unit,
) {
    var dragEdge by remember { mutableIntStateOf(0) } // 1=TL, 2=TR, 3=BL, 4=BR, 5=MOVE
    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(rect) {
                detectDragGestures(
                    onDragStart = { pos ->
                        val nx = pos.x / size.width
                        val ny = pos.y / size.height
                        dragEdge = when {
                            kotlin.math.hypot(nx - rect.x0, ny - rect.y0) < 0.14f -> 1
                            kotlin.math.hypot(nx - rect.x1, ny - rect.y0) < 0.14f -> 2
                            kotlin.math.hypot(nx - rect.x0, ny - rect.y1) < 0.14f -> 3
                            kotlin.math.hypot(nx - rect.x1, ny - rect.y1) < 0.14f -> 4
                            else -> 5
                        }
                    },
                    onDrag = { change, drag ->
                        change.consume()
                        val dx = drag.x / size.width
                        val dy = drag.y / size.height
                        val next = when (dragEdge) {
                            1 -> rect.copy(
                                x0 = (rect.x0 + dx).coerceIn(0f, rect.x1 - 0.12f),
                                y0 = (rect.y0 + dy).coerceIn(0f, rect.y1 - 0.12f),
                            )
                            2 -> rect.copy(
                                x1 = (rect.x1 + dx).coerceIn(rect.x0 + 0.12f, 1f),
                                y0 = (rect.y0 + dy).coerceIn(0f, rect.y1 - 0.12f),
                            )
                            3 -> rect.copy(
                                x0 = (rect.x0 + dx).coerceIn(0f, rect.x1 - 0.12f),
                                y1 = (rect.y1 + dy).coerceIn(rect.y0 + 0.12f, 1f),
                            )
                            4 -> rect.copy(
                                x1 = (rect.x1 + dx).coerceIn(rect.x0 + 0.12f, 1f),
                                y1 = (rect.y1 + dy).coerceIn(rect.y0 + 0.12f, 1f),
                            )
                            else -> {
                                val w = rect.x1 - rect.x0
                                val h = rect.y1 - rect.y0
                                val nx0 = (rect.x0 + dx).coerceIn(0f, 1f - w)
                                val ny0 = (rect.y0 + dy).coerceIn(0f, 1f - h)
                                DevCropRect(nx0, ny0, nx0 + w, ny0 + h)
                            }
                        }
                        onRectChange(next)
                    },
                    onDragEnd = onCommit,
                    onDragCancel = onCommit,
                )
            },
    ) {
        val left = rect.x0 * size.width
        val top = rect.y0 * size.height
        val right = rect.x1 * size.width
        val bottom = rect.y1 * size.height
        val cw = right - left
        val ch = bottom - top

        // Dim outside crop
        val dim = Color.Black.copy(alpha = 0.52f)
        drawRect(dim, Offset.Zero, Size(size.width, top))
        drawRect(dim, Offset(0f, bottom), Size(size.width, size.height - bottom))
        drawRect(dim, Offset(0f, top), Size(left, ch))
        drawRect(dim, Offset(right, top), Size(size.width - right, ch))

        // Rule of thirds lines
        for (i in 1..2) {
            val gx = left + cw * (i / 3f)
            val gy = top + ch * (i / 3f)
            drawLine(Color.White.copy(alpha = 0.35f), Offset(gx, top), Offset(gx, bottom), 1.dp.toPx())
            drawLine(Color.White.copy(alpha = 0.35f), Offset(left, gy), Offset(right, gy), 1.dp.toPx())
        }
        drawRect(Color.White, Offset(left, top), Size(cw, ch), style = Stroke(2.dp.toPx()))
        listOf(Offset(left, top), Offset(right, top), Offset(left, bottom), Offset(right, bottom)).forEach { pt ->
            drawCircle(DarkroomTokens.accent, radius = 6.dp.toPx(), center = pt)
        }
    }
}

@Composable
private fun MaskInteractiveOverlay(
    mask: DevMask,
    onMaskMoved: (DevMask) -> Unit,
    onCommit: () -> Unit,
) {
    val shape = mask.components.firstOrNull()?.shape ?: return
    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(mask) {
                detectDragGestures(
                    onDrag = { change, drag ->
                        change.consume()
                        val dx = drag.x / size.width
                        val dy = drag.y / size.height
                        val updatedShape = if (shape.kind == "linear") {
                            val s = shape.start ?: DevPoint(0.5f, 0.2f)
                            val e = shape.end ?: DevPoint(0.5f, 0.6f)
                            shape.copy(
                                start = DevPoint((s.x + dx).coerceIn(0f, 1f), (s.y + dy).coerceIn(0f, 1f)),
                                end = DevPoint((e.x + dx).coerceIn(0f, 1f), (e.y + dy).coerceIn(0f, 1f)),
                            )
                        } else {
                            val c = shape.center ?: DevPoint(0.5f, 0.5f)
                            shape.copy(center = DevPoint((c.x + dx).coerceIn(0f, 1f), (c.y + dy).coerceIn(0f, 1f)))
                        }
                        onMaskMoved(mask.copy(components = listOf(mask.components.first().copy(shape = updatedShape))))
                    },
                    onDragEnd = onCommit,
                    onDragCancel = onCommit,
                )
            },
    ) {
        if (shape.kind == "linear") {
            val s = shape.start ?: DevPoint(0.5f, 0.2f)
            val e = shape.end ?: DevPoint(0.5f, 0.6f)
            val p1 = Offset(s.x * size.width, s.y * size.height)
            val p2 = Offset(e.x * size.width, e.y * size.height)
            drawLine(DarkroomTokens.accent, p1, p2, 2.dp.toPx())
            drawCircle(Color.White, 7.dp.toPx(), p1)
            drawCircle(DarkroomTokens.accent, 6.dp.toPx(), p2)
        } else {
            val c = shape.center ?: DevPoint(0.5f, 0.5f)
            val cx = c.x * size.width
            val cy = c.y * size.height
            val rx = (shape.rx ?: 0.25f) * size.width
            val ry = (shape.ry ?: 0.25f) * size.height
            drawOval(
                color = DarkroomTokens.accent.copy(alpha = 0.85f),
                topLeft = Offset(cx - rx, cy - ry),
                size = Size(rx * 2f, ry * 2f),
                style = Stroke(2.dp.toPx()),
            )
            drawCircle(Color.White, 6.dp.toPx(), Offset(cx, cy))
        }
    }
}
