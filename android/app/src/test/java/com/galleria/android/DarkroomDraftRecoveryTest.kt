package com.galleria.android

import com.galleria.android.data.model.DevLight
import com.galleria.android.data.model.DevelopSettings
import com.galleria.android.engine.NativeLightCraftBridge
import com.galleria.android.ui.darkroom.DraftPersistAction
import com.galleria.android.ui.darkroom.DraftRecoveryController
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Regression tests for Issue #68 ("Unsaved edits found" banner reappearing on every slider move)
 * and LightCraft v0.22.0 native engine label formatting.
 */
class DarkroomDraftRecoveryTest {

    @Test
    fun movingSliderAndReceivingLiveDraftEmissionNeverShowsBanner() {
        val initial = DevelopSettings.DEFAULT
        val controller = DraftRecoveryController(initial)

        // Initial entry: no previous-session draft exists
        assertNull(controller.onSavedDraftObserved(null))

        // User drags Exposure slider -> saves debounced draft -> DataStore emits new savedDraftJson
        val dragged = initial.copy(light = DevLight(exposure = 0.65f))
        val action = controller.onEdit(dragged, commitToUndo = false)
        assertTrue(action is DraftPersistAction.SaveDebounced)

        // Live emission of the just-saved draft MUST NOT trigger the recovery banner
        assertNull(controller.onSavedDraftObserved(dragged.toJson()))
        assertNull(controller.pendingDraft)

        // Committing the edit clears the draft instead of writing a recovery draft
        val commitAction = controller.onEdit(dragged, commitToUndo = true)
        assertEquals(DraftPersistAction.Clear, commitAction)
        assertNull(controller.onSavedDraftObserved(dragged.toJson()))
    }

    @Test
    fun preExistingPreviousSessionDraftShowsOnceAndRestoreDismissesPermanently() {
        val initial = DevelopSettings.DEFAULT
        val crashedDraft = initial.copy(light = DevLight(exposure = -0.8f, contrast = 18f))
        val controller = DraftRecoveryController(initial)

        // First observation on photo entry finds a real pre-existing draft
        val found = controller.onSavedDraftObserved(crashedDraft.toJson())
        assertNotNull(found)
        assertEquals(-0.8f, found!!.light.exposure, 0.001f)

        // User taps Restore -> applies draft and dismisses banner
        val restored = controller.restore()
        assertNotNull(restored)
        assertNull(controller.pendingDraft)

        // Subsequent slider moves and DataStore draft emissions never bring banner back
        val nextEdit = restored!!.copy(light = restored.light.copy(highlights = -25f))
        controller.onEdit(nextEdit, commitToUndo = false)
        assertNull(controller.onSavedDraftObserved(nextEdit.toJson()))
    }

    @Test
    fun discardDismissesBannerAndNeverReappearsOnFutureEdits() {
        val initial = DevelopSettings.DEFAULT
        val crashedDraft = initial.copy(light = DevLight(shadows = 35f))
        val controller = DraftRecoveryController(initial)

        assertNotNull(controller.onSavedDraftObserved(crashedDraft.toJson()))
        controller.discard()
        assertNull(controller.pendingDraft)

        val nextEdit = initial.copy(light = DevLight(exposure = 0.4f))
        controller.onEdit(nextEdit, commitToUndo = false)
        assertNull(controller.onSavedDraftObserved(nextEdit.toJson()))
    }

    @Test
    fun identicalSavedDraftDoesNotTriggerBanner() {
        val initial = DevelopSettings.DEFAULT.copy(light = DevLight(contrast = 12f))
        val controller = DraftRecoveryController(initial)
        assertNull(controller.onSavedDraftObserved(initial.toJson()))
    }

    @Test
    fun nativeBridgeFormatsLightCraftV022VersionCleanly() {
        assertEquals("v0.22.0", NativeLightCraftBridge.formatEngineDisplayVersion("lightcraft-0.22.0-android"))
        assertEquals("v0.22.0", NativeLightCraftBridge.formatEngineDisplayVersion("lightcraft-0.22.0"))
        assertEquals("v0.22.0", NativeLightCraftBridge.formatEngineDisplayVersion("v0.22.0"))
    }
}
