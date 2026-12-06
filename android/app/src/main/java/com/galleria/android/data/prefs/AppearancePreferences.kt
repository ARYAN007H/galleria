package com.galleria.android.data.prefs

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.galleria.android.ui.theme.SurfacePalette
import com.galleria.android.ui.theme.ThemeMode
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

private val Context.galleriaPrefs: DataStore<Preferences> by preferencesDataStore(name = "galleria_prefs")

data class AppearanceState(
    val themeMode: ThemeMode = ThemeMode.DARK,
    val palette: SurfacePalette = SurfacePalette.PURE,
    val useDynamicMonet: Boolean = false,
    val dynamicPhotoAccent: Boolean = true,
    val gridColumns: Int = 3,
    val showHistogramInDarkroom: Boolean = true,
    val exhibitionAutoWalkSec: Int = 6,
    val dialHapticsEnabled: Boolean = true,
    val dialSoundEnabled: Boolean = true,
    val dismissedUpdateVersion: String = "",
    val lastUpdateCheckMs: Long = 0L,
)

class AppearancePreferences(private val context: Context) {
    private object Keys {
        val THEME_MODE = stringPreferencesKey("theme_mode")
        val PALETTE = stringPreferencesKey("surface_palette")
        val DYNAMIC_MONET = booleanPreferencesKey("dynamic_monet")
        val DYNAMIC_PHOTO_ACCENT = booleanPreferencesKey("dynamic_photo_accent")
        val GRID_COLUMNS = intPreferencesKey("grid_columns")
        val SHOW_HISTOGRAM = booleanPreferencesKey("show_histogram")
        val EXHIBITION_INTERVAL = intPreferencesKey("exhibition_interval")
        val DIAL_HAPTICS = booleanPreferencesKey("dial_haptics_enabled")
        val DIAL_SOUND = booleanPreferencesKey("dial_sound_enabled")
        val DISMISSED_UPDATE_VERSION = stringPreferencesKey("dismissed_update_version")
        val LAST_UPDATE_CHECK_MS = longPreferencesKey("last_update_check_ms")
    }

    val state: Flow<AppearanceState> = context.galleriaPrefs.data.map { prefs ->
        AppearanceState(
            themeMode = runCatching { ThemeMode.valueOf(prefs[Keys.THEME_MODE] ?: "") }
                .getOrDefault(ThemeMode.DARK),
            palette = runCatching { SurfacePalette.valueOf(prefs[Keys.PALETTE] ?: "") }
                .getOrDefault(SurfacePalette.PURE),
            useDynamicMonet = prefs[Keys.DYNAMIC_MONET] ?: false,
            dynamicPhotoAccent = prefs[Keys.DYNAMIC_PHOTO_ACCENT] ?: true,
            gridColumns = (prefs[Keys.GRID_COLUMNS] ?: 3).coerceIn(2, 5),
            showHistogramInDarkroom = prefs[Keys.SHOW_HISTOGRAM] ?: true,
            exhibitionAutoWalkSec = (prefs[Keys.EXHIBITION_INTERVAL] ?: 6).coerceIn(3, 30),
            dialHapticsEnabled = prefs[Keys.DIAL_HAPTICS] ?: true,
            dialSoundEnabled = prefs[Keys.DIAL_SOUND] ?: true,
            dismissedUpdateVersion = prefs[Keys.DISMISSED_UPDATE_VERSION] ?: "",
            lastUpdateCheckMs = prefs[Keys.LAST_UPDATE_CHECK_MS] ?: 0L,
        )
    }

    suspend fun setThemeMode(mode: ThemeMode) {
        context.galleriaPrefs.edit { it[Keys.THEME_MODE] = mode.name }
    }

    suspend fun setPalette(palette: SurfacePalette) {
        context.galleriaPrefs.edit { it[Keys.PALETTE] = palette.name }
    }

    suspend fun setUseDynamicMonet(enabled: Boolean) {
        context.galleriaPrefs.edit { it[Keys.DYNAMIC_MONET] = enabled }
    }

    suspend fun setDynamicPhotoAccent(enabled: Boolean) {
        context.galleriaPrefs.edit { it[Keys.DYNAMIC_PHOTO_ACCENT] = enabled }
    }

    suspend fun setGridColumns(columns: Int) {
        context.galleriaPrefs.edit { it[Keys.GRID_COLUMNS] = columns.coerceIn(2, 5) }
    }

    suspend fun setShowHistogram(show: Boolean) {
        context.galleriaPrefs.edit { it[Keys.SHOW_HISTOGRAM] = show }
    }

    suspend fun setDialHapticsEnabled(enabled: Boolean) {
        context.galleriaPrefs.edit { it[Keys.DIAL_HAPTICS] = enabled }
    }

    suspend fun setDialSoundEnabled(enabled: Boolean) {
        context.galleriaPrefs.edit { it[Keys.DIAL_SOUND] = enabled }
    }

    suspend fun setDismissedUpdateVersion(version: String) {
        context.galleriaPrefs.edit { it[Keys.DISMISSED_UPDATE_VERSION] = version.trim() }
    }

    suspend fun setLastUpdateCheckMs(timestampMs: Long) {
        context.galleriaPrefs.edit { it[Keys.LAST_UPDATE_CHECK_MS] = timestampMs.coerceAtLeast(0L) }
    }
}
