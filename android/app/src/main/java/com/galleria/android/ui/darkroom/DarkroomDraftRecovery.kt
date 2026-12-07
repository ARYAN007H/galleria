package com.galleria.android.ui.darkroom

import com.galleria.android.data.model.DevelopSettings

/** Action returned when a live Darkroom edit occurs. */
sealed interface DraftPersistAction {
    data class SaveDebounced(val settings: DevelopSettings) : DraftPersistAction
    data object Clear : DraftPersistAction
}

/**
 * Crash-recovery draft state machine for a single Android Darkroom photo session (#68).
 *
 * Guarantees:
 * - Captures `savedDraftJson` at most ONCE per photo entry — live DataStore emissions triggered
 *   by the user's own slider drags never re-open the "Unsaved edits found" banner.
 * - Committing edits (`commitToUndo = true`) clears the persisted recovery draft instead of
 *   re-writing it.
 * - Restore / Discard dismiss the banner permanently for the remainder of the photo session.
 */
class DraftRecoveryController(initialSettings: DevelopSettings) {
    private val baseline: DevelopSettings = initialSettings.sanitized()
    private var initialized: Boolean = false
    private var dismissedOrEdited: Boolean = false

    var pendingDraft: DevelopSettings? = null
        private set

    /**
     * Observes `savedDraftJson` from DataStore. Only inspects the first emission on entry;
     * subsequent emissions from live drags are ignored cleanly.
     */
    fun onSavedDraftObserved(savedDraftJson: String?): DevelopSettings? {
        if (initialized || dismissedOrEdited) {
            return pendingDraft
        }
        initialized = true
        pendingDraft = savedDraftJson
            ?.takeIf { it.isNotBlank() }
            ?.let { DevelopSettings.fromJson(it)?.sanitized() }
            ?.takeIf { it != baseline }
        return pendingDraft
    }

    /**
     * Called on every Darkroom slider / control update.
     * - In-progress drags (`!commitToUndo`) request a debounced draft save for crash recovery.
     * - Committed edits (`commitToUndo`) clear the recovery draft since settings are persisted.
     */
    fun onEdit(next: DevelopSettings, commitToUndo: Boolean): DraftPersistAction {
        dismissedOrEdited = true
        initialized = true
        return if (commitToUndo) {
            DraftPersistAction.Clear
        } else {
            DraftPersistAction.SaveDebounced(next)
        }
    }

    /** User tapped "Restore" — returns the recovered settings and dismisses the banner. */
    fun restore(): DevelopSettings? {
        val recovered = pendingDraft
        pendingDraft = null
        initialized = true
        dismissedOrEdited = true
        return recovered
    }

    /** User tapped "Discard" — dismisses the banner for this photo session. */
    fun discard() {
        pendingDraft = null
        initialized = true
        dismissedOrEdited = true
    }
}
