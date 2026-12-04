package com.galleria.android.ui.darkroom

import android.os.SystemClock
import android.view.HapticFeedbackConstants
import android.view.View
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

@Volatile
private var lastHapticTickUptimeMs = 0L

/**
 * Triggers light, universally supported hardware micro-haptics for precision dials and sliders.
 *
 * Kept in a dedicated, tiny compilation unit isolated from large Composables, and uses only
 * baseline Android haptic constants ([HapticFeedbackConstants.CLOCK_TICK] and
 * [HapticFeedbackConstants.CONTEXT_CLICK]) guarded by [runCatching] so vendor haptic HALs
 * (such as ColorOS/MIUI/OneUI on Android 14/15) can never throw or stall the UI thread.
 */
internal fun performDialHaptic(
    view: View,
    event: DialHapticEvent,
    enabled: Boolean = TactileFeedbackRuntime.hapticsEnabled,
) {
    if (!enabled || event == DialHapticEvent.NONE) return
    val now = SystemClock.uptimeMillis()
    if (event == DialHapticEvent.TICK && now - lastHapticTickUptimeMs < 22L) {
        return
    }
    lastHapticTickUptimeMs = now

    val constant = when (event) {
        DialHapticEvent.NONE -> return
        DialHapticEvent.TICK -> HapticFeedbackConstants.CLOCK_TICK
        DialHapticEvent.ZERO_DETENT -> HapticFeedbackConstants.CLOCK_TICK
        DialHapticEvent.BOUNDARY -> HapticFeedbackConstants.CONTEXT_CLICK
    }
    runCatching {
        view.performHapticFeedback(constant)
    }
}

/**
 * Snapseed-inspired live scrubbing readout broadcast from any active [TactileHorizontalDial].
 */
data class DialHudState(
    val active: Boolean = false,
    val label: String = "",
    val formattedValue: String = "",
    val progress: Float = 0.5f,
    val defaultProgress: Float = 0.5f,
)

/**
 * Isolated mutable state holder so updating the live scrubbing HUD never triggers
 * recomposition of the parent screen — only the tiny HUD badge recomposes.
 */
@Stable
class DialHudController {
    var state by mutableStateOf(DialHudState())
        private set

    fun update(next: DialHudState) {
        state = next
    }

    fun hide() {
        if (state.active) {
            state = state.copy(active = false)
        }
    }
}

val LocalDialHudController = compositionLocalOf<DialHudController?> { null }
val LocalDialHudReporter = compositionLocalOf<(DialHudState) -> Unit> { {} }
