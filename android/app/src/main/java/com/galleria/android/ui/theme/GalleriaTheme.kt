package com.galleria.android.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import com.galleria.android.R

enum class ThemeMode(val label: String) {
    SYSTEM("System"),
    LIGHT("Light"),
    DARK("Dark"),
}

enum class SurfacePalette(val label: String, val swatchLight: Color, val swatchDark: Color) {
    PURE("Pure", Color(0xFFF6F7FB), Color(0xFF151820)),
    LAVENDER("Lavender", Color(0xFFEFEAF9), Color(0xFF1D1830)),
    SAGE("Sage", Color(0xFFE8F2EC), Color(0xFF15231D)),
    CORAL("Coral", Color(0xFFF9ECE7), Color(0xFF261917)),
    OCEAN("Ocean", Color(0xFFE6F0FA), Color(0xFF131F2F)),
    MAUVE("Mauve", Color(0xFFF6EBF1), Color(0xFF261822)),
}

@Immutable
data class GalleriaTokens(
    val isDark: Boolean,
    val bgBase: Color,
    val bgElevated: Color,
    val bgSurface: Color,
    val bgSurfaceHover: Color,
    val bgGlass: Color,
    val bgGlassStrong: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textTertiary: Color,
    val borderSubtle: Color,
    val borderDefault: Color,
    val accent: Color,
    val accentSubtle: Color,
    val accentOn: Color,
    val pillBg: Color,
    val pillActive: Color,
    val danger: Color,
    val success: Color,
)

/** Dedicated color-neutral dark studio palette fallback. */
val DarkroomTokens = GalleriaTokens(
    isDark = true,
    bgBase = Color(0xFF0E0F12),
    bgElevated = Color(0xFF16181E),
    bgSurface = Color(0xFF1F222B),
    bgSurfaceHover = Color(0xFF282C37),
    bgGlass = Color(0xDB16181E),
    bgGlassStrong = Color(0xF5181B22),
    textPrimary = Color(0xFFF3F5F9),
    textSecondary = Color(0xFFA1A8B8),
    textTertiary = Color(0xFF6E7587),
    borderSubtle = Color(0x14FFFFFF),
    borderDefault = Color(0x22FFFFFF),
    accent = Color(0xFF7EB2FF),
    accentSubtle = Color(0x297EB2FF),
    accentOn = Color(0xFF091324),
    pillBg = Color(0xD61A1E28),
    pillActive = Color(0x337EB2FF),
    danger = Color(0xFFF0685F),
    success = Color(0xFF52C48A),
)

/**
 * Adaptive color-neutral Darkroom studio palette:
 * Follows the active Light or Dark theme and Material You / palette accent while keeping
 * editing surfaces optically neutral so color grading stays accurate in both modes.
 */
fun studioTokensFor(appTokens: GalleriaTokens): GalleriaTokens {
    val accent = appTokens.accent
    val accentOn = appTokens.accentOn
    return if (appTokens.isDark) {
        DarkroomTokens.copy(
            accent = accent,
            accentSubtle = accent.copy(alpha = 0.19f),
            accentOn = accentOn,
            pillActive = accent.copy(alpha = 0.24f),
        )
    } else {
        GalleriaTokens(
            isDark = false,
            bgBase = Color(0xFFF3F4F7),
            bgElevated = Color(0xFFFFFFFF),
            bgSurface = Color(0xFFE9ECF2),
            bgSurfaceHover = Color(0xFFDDE2EB),
            bgGlass = Color(0xE0FFFFFF),
            bgGlassStrong = Color(0xF5FFFFFF),
            textPrimary = Color(0xFF14171F),
            textSecondary = Color(0xFF515868),
            textTertiary = Color(0xFF838B9C),
            borderSubtle = Color(0x1214171F),
            borderDefault = Color(0x2214171F),
            accent = accent,
            accentSubtle = accent.copy(alpha = 0.13f),
            accentOn = accentOn,
            pillBg = Color(0xEBFFFFFF),
            pillActive = accent.copy(alpha = 0.16f),
            danger = Color(0xFFD9382E),
            success = Color(0xFF1E8E5A),
        )
    }
}

fun tokensFor(palette: SurfacePalette, dark: Boolean, customAccent: Color? = null): GalleriaTokens {
    val accent = customAccent ?: if (dark) Color(0xFF7EB2FF) else Color(0xFF0A66FF)
    val accentOn = if (dark) Color(0xFF091324) else Color.White
    val accentSubtle = accent.copy(alpha = if (dark) 0.17f else 0.12f)
    val pillActive = accent.copy(alpha = if (dark) 0.22f else 0.14f)

    if (!dark) {
        return when (palette) {
            SurfacePalette.PURE -> GalleriaTokens(
                isDark = false,
                bgBase = Color(0xFFF6F7FB),
                bgElevated = Color(0xFFFFFFFF),
                bgSurface = Color(0xFFECEFF6),
                bgSurfaceHover = Color(0xFFE2E7F2),
                bgGlass = Color(0xCCFFFFFF),
                bgGlassStrong = Color(0xF0FFFFFF),
                textPrimary = Color(0xFF14171F),
                textSecondary = Color(0xFF535A6B),
                textTertiary = Color(0xFF848C9E),
                borderSubtle = Color(0x1114171F),
                borderDefault = Color(0x1C14171F),
                accent = accent,
                accentSubtle = accentSubtle,
                accentOn = accentOn,
                pillBg = Color(0xDBFFFFFF),
                pillActive = pillActive,
                danger = Color(0xFFD9382E),
                success = Color(0xFF1E8E5A),
            )
            SurfacePalette.LAVENDER -> GalleriaTokens(
                isDark = false,
                bgBase = Color(0xFFEFEAF9),
                bgElevated = Color(0xFFF8F5FE),
                bgSurface = Color(0xFFE3DBF5),
                bgSurfaceHover = Color(0xFFD6CAF0),
                bgGlass = Color(0xD6F6F1FE),
                bgGlassStrong = Color(0xF5F9F6FF),
                textPrimary = Color(0xFF161326),
                textSecondary = Color(0xFF4D4568),
                textTertiary = Color(0xFF786E96),
                borderSubtle = Color(0x174A308A),
                borderDefault = Color(0x294A308A),
                accent = customAccent ?: Color(0xFF5E3FD1),
                accentSubtle = (customAccent ?: Color(0xFF5E3FD1)).copy(alpha = 0.12f),
                accentOn = Color.White,
                pillBg = Color(0xE0F4EEFE),
                pillActive = (customAccent ?: Color(0xFF5E3FD1)).copy(alpha = 0.15f),
                danger = Color(0xFFD9382E),
                success = Color(0xFF1E8E5A),
            )
            SurfacePalette.SAGE -> GalleriaTokens(
                isDark = false,
                bgBase = Color(0xFFE8F2EC),
                bgElevated = Color(0xFFF4FAF6),
                bgSurface = Color(0xFFD9E9E0),
                bgSurfaceHover = Color(0xFFC8DFD2),
                bgGlass = Color(0xD6F0F9F4),
                bgGlassStrong = Color(0xF5F5FBF7),
                textPrimary = Color(0xFF111F18),
                textSecondary = Color(0xFF3E5449),
                textTertiary = Color(0xFF678073),
                borderSubtle = Color(0x171A5638),
                borderDefault = Color(0x291A5638),
                accent = customAccent ?: Color(0xFF1E7E53),
                accentSubtle = (customAccent ?: Color(0xFF1E7E53)).copy(alpha = 0.12f),
                accentOn = Color.White,
                pillBg = Color(0xE0EEF8F2),
                pillActive = (customAccent ?: Color(0xFF1E7E53)).copy(alpha = 0.15f),
                danger = Color(0xFFD9382E),
                success = Color(0xFF1E8E5A),
            )
            SurfacePalette.CORAL -> GalleriaTokens(
                isDark = false,
                bgBase = Color(0xFFF9ECE7),
                bgElevated = Color(0xFFFFF6F3),
                bgSurface = Color(0xFFF2DDD5),
                bgSurfaceHover = Color(0xFFE9CBC0),
                bgGlass = Color(0xD6FEF4F0),
                bgGlassStrong = Color(0xF5FFF8F5),
                textPrimary = Color(0xFF241512),
                textSecondary = Color(0xFF63463E),
                textTertiary = Color(0xFF8E6E64),
                borderSubtle = Color(0x17913A24),
                borderDefault = Color(0x29913A24),
                accent = customAccent ?: Color(0xFFC74F32),
                accentSubtle = (customAccent ?: Color(0xFFC74F32)).copy(alpha = 0.12f),
                accentOn = Color.White,
                pillBg = Color(0xE0FEF1EC),
                pillActive = (customAccent ?: Color(0xFFC74F32)).copy(alpha = 0.15f),
                danger = Color(0xFFD9382E),
                success = Color(0xFF1E8E5A),
            )
            SurfacePalette.OCEAN -> GalleriaTokens(
                isDark = false,
                bgBase = Color(0xFFE6F0FA),
                bgElevated = Color(0xFFF3F8FE),
                bgSurface = Color(0xFFD6E6F7),
                bgSurfaceHover = Color(0xFFC4DBF3),
                bgGlass = Color(0xD6EFF7FF),
                bgGlassStrong = Color(0xF5F5FAFF),
                textPrimary = Color(0xFF101D2B),
                textSecondary = Color(0xFF3A506B),
                textTertiary = Color(0xFF637B96),
                borderSubtle = Color(0x1712488A),
                borderDefault = Color(0x2912488A),
                accent = customAccent ?: Color(0xFF0A66D6),
                accentSubtle = (customAccent ?: Color(0xFF0A66D6)).copy(alpha = 0.12f),
                accentOn = Color.White,
                pillBg = Color(0xE0EBF5FF),
                pillActive = (customAccent ?: Color(0xFF0A66D6)).copy(alpha = 0.15f),
                danger = Color(0xFFD9382E),
                success = Color(0xFF1E8E5A),
            )
            SurfacePalette.MAUVE -> GalleriaTokens(
                isDark = false,
                bgBase = Color(0xFFF6EBF1),
                bgElevated = Color(0xFFFDF5F9),
                bgSurface = Color(0xFFEDD9E4),
                bgSurfaceHover = Color(0xFFE3C6D7),
                bgGlass = Color(0xD6FDF2F8),
                bgGlassStrong = Color(0xF5FEF7FB),
                textPrimary = Color(0xFF23131C),
                textSecondary = Color(0xFF5E4353),
                textTertiary = Color(0xFF896A7D),
                borderSubtle = Color(0x17802A5C),
                borderDefault = Color(0x29802A5C),
                accent = customAccent ?: Color(0xFFA83777),
                accentSubtle = (customAccent ?: Color(0xFFA83777)).copy(alpha = 0.12f),
                accentOn = Color.White,
                pillBg = Color(0xE0FCEFF6),
                pillActive = (customAccent ?: Color(0xFFA83777)).copy(alpha = 0.15f),
                danger = Color(0xFFD9382E),
                success = Color(0xFF1E8E5A),
            )
        }
    }

    return when (palette) {
        SurfacePalette.PURE -> GalleriaTokens(
            isDark = true,
            bgBase = Color(0xFF0E1015),
            bgElevated = Color(0xFF151820),
            bgSurface = Color(0xFF1D212C),
            bgSurfaceHover = Color(0xFF262B38),
            bgGlass = Color(0xCC161922),
            bgGlassStrong = Color(0xF0181C26),
            textPrimary = Color(0xFFF3F5FA),
            textSecondary = Color(0xFF9EA6B8),
            textTertiary = Color(0xFF6C7488),
            borderSubtle = Color(0x12FFFFFF),
            borderDefault = Color(0x1FFFFFFF),
            accent = accent,
            accentSubtle = accentSubtle,
            accentOn = accentOn,
            pillBg = Color(0xD91A1E28),
            pillActive = pillActive,
            danger = Color(0xFFF0685F),
            success = Color(0xFF52C48A),
        )
        SurfacePalette.LAVENDER -> GalleriaTokens(
            isDark = true,
            bgBase = Color(0xFF131020),
            bgElevated = Color(0xFF1D1830),
            bgSurface = Color(0xFF282241),
            bgSurfaceHover = Color(0xFF332C52),
            bgGlass = Color(0xD61C172E),
            bgGlassStrong = Color(0xF51F1934),
            textPrimary = Color(0xFFF5F3FC),
            textSecondary = Color(0xFFB4ACD0),
            textTertiary = Color(0xFF8178A3),
            borderSubtle = Color(0x1ABDAEFF),
            borderDefault = Color(0x2EBDAEFF),
            accent = customAccent ?: Color(0xFFB9A3FF),
            accentSubtle = (customAccent ?: Color(0xFFB9A3FF)).copy(alpha = 0.18f),
            accentOn = Color(0xFF170E33),
            pillBg = Color(0xE0221C38),
            pillActive = (customAccent ?: Color(0xFFB9A3FF)).copy(alpha = 0.22f),
            danger = Color(0xFFF0685F),
            success = Color(0xFF52C48A),
        )
        SurfacePalette.SAGE -> GalleriaTokens(
            isDark = true,
            bgBase = Color(0xFF0D1612),
            bgElevated = Color(0xFF15231D),
            bgSurface = Color(0xFF1F3129),
            bgSurfaceHover = Color(0xFF294036),
            bgGlass = Color(0xD614221C),
            bgGlassStrong = Color(0xF516261F),
            textPrimary = Color(0xFFF1F7F4),
            textSecondary = Color(0xFFA6C2B4),
            textTertiary = Color(0xFF739182),
            borderSubtle = Color(0x1A91E0B9),
            borderDefault = Color(0x2E91E0B9),
            accent = customAccent ?: Color(0xFF7AD9AA),
            accentSubtle = (customAccent ?: Color(0xFF7AD9AA)).copy(alpha = 0.18f),
            accentOn = Color(0xFF082115),
            pillBg = Color(0xE0192A23),
            pillActive = (customAccent ?: Color(0xFF7AD9AA)).copy(alpha = 0.22f),
            danger = Color(0xFFF0685F),
            success = Color(0xFF52C48A),
        )
        SurfacePalette.CORAL -> GalleriaTokens(
            isDark = true,
            bgBase = Color(0xFF1A1110),
            bgElevated = Color(0xFF261917),
            bgSurface = Color(0xFF342320),
            bgSurfaceHover = Color(0xFF422D29),
            bgGlass = Color(0xD6261816),
            bgGlassStrong = Color(0xF52C1C19),
            textPrimary = Color(0xFFFAF3F1),
            textSecondary = Color(0xFFCEB0A8),
            textTertiary = Color(0xFF9C7D75),
            borderSubtle = Color(0x1AFFB8A6),
            borderDefault = Color(0x2EFFB8A6),
            accent = customAccent ?: Color(0xFFFFA58E),
            accentSubtle = (customAccent ?: Color(0xFFFFA58E)).copy(alpha = 0.18f),
            accentOn = Color(0xFF2A0F0A),
            pillBg = Color(0xE02E1E1B),
            pillActive = (customAccent ?: Color(0xFFFFA58E)).copy(alpha = 0.22f),
            danger = Color(0xFFF0685F),
            success = Color(0xFF52C48A),
        )
        SurfacePalette.OCEAN -> GalleriaTokens(
            isDark = true,
            bgBase = Color(0xFF0C141F),
            bgElevated = Color(0xFF131F2F),
            bgSurface = Color(0xFF1C2C42),
            bgSurfaceHover = Color(0xFF253A56),
            bgGlass = Color(0xD6121E2E),
            bgGlassStrong = Color(0xF5152336),
            textPrimary = Color(0xFFF1F6FC),
            textSecondary = Color(0xFFA4BDD9),
            textTertiary = Color(0xFF728FAD),
            borderSubtle = Color(0x1A94C8FF),
            borderDefault = Color(0x2E94C8FF),
            accent = customAccent ?: Color(0xFF7FC0FF),
            accentSubtle = (customAccent ?: Color(0xFF7FC0FF)).copy(alpha = 0.18f),
            accentOn = Color(0xFF071B30),
            pillBg = Color(0xE018273C),
            pillActive = (customAccent ?: Color(0xFF7FC0FF)).copy(alpha = 0.22f),
            danger = Color(0xFFF0685F),
            success = Color(0xFF52C48A),
        )
        SurfacePalette.MAUVE -> GalleriaTokens(
            isDark = true,
            bgBase = Color(0xFF191016),
            bgElevated = Color(0xFF261822),
            bgSurface = Color(0xFF34222F),
            bgSurfaceHover = Color(0xFF432C3C),
            bgGlass = Color(0xD6261721),
            bgGlassStrong = Color(0xF52C1B27),
            textPrimary = Color(0xFFFAF2F7),
            textSecondary = Color(0xFFCCAEC1),
            textTertiary = Color(0xFF9B7B8F),
            borderSubtle = Color(0x1AFFB0E0),
            borderDefault = Color(0x2EFFB0E0),
            accent = customAccent ?: Color(0xFFF29BD0),
            accentSubtle = (customAccent ?: Color(0xFFF29BD0)).copy(alpha = 0.18f),
            accentOn = Color(0xFF2B0E20),
            pillBg = Color(0xE02F1D29),
            pillActive = (customAccent ?: Color(0xFFF29BD0)).copy(alpha = 0.22f),
            danger = Color(0xFFF0685F),
            success = Color(0xFF52C48A),
        )
    }
}

val LocalGalleriaTokens = staticCompositionLocalOf { tokensFor(SurfacePalette.PURE, dark = true) }

val GalleriaSansFont = FontFamily(
    Font(R.font.plus_jakarta_sans_regular, FontWeight.Normal),
    Font(R.font.plus_jakarta_sans_medium, FontWeight.Medium),
    Font(R.font.plus_jakarta_sans_semibold, FontWeight.SemiBold),
    Font(R.font.plus_jakarta_sans_bold, FontWeight.Bold),
)

val GalleriaSerifFont = FontFamily(
    Font(R.font.fraunces_regular, FontWeight.Normal),
    Font(R.font.fraunces_semibold, FontWeight.SemiBold),
)

val GalleriaMonoFont = FontFamily(
    Font(R.font.jetbrains_mono_regular, FontWeight.Normal),
    Font(R.font.jetbrains_mono_medium, FontWeight.Medium),
)

private val GalleriaTypography = Typography(
    displaySmall = TextStyle(
        fontFamily = GalleriaSerifFont,
        fontWeight = FontWeight.SemiBold,
        fontSize = 30.sp,
        lineHeight = 36.sp,
        letterSpacing = (-0.6).sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = GalleriaSansFont,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        lineHeight = 28.sp,
        letterSpacing = (-0.45).sp,
    ),
    titleMedium = TextStyle(
        fontFamily = GalleriaSansFont,
        fontWeight = FontWeight.SemiBold,
        fontSize = 16.sp,
        lineHeight = 22.sp,
        letterSpacing = (-0.2).sp,
    ),
    titleSmall = TextStyle(
        fontFamily = GalleriaSansFont,
        fontWeight = FontWeight.SemiBold,
        fontSize = 14.sp,
        lineHeight = 19.sp,
        letterSpacing = (-0.1).sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = GalleriaSansFont,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = GalleriaSansFont,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        lineHeight = 17.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = GalleriaSansFont,
        fontWeight = FontWeight.SemiBold,
        fontSize = 12.sp,
        lineHeight = 16.sp,
        letterSpacing = 0.1.sp,
        fontFeatureSettings = "tnum",
    ),
    labelSmall = TextStyle(
        fontFamily = GalleriaSansFont,
        fontWeight = FontWeight.Medium,
        fontSize = 11.sp,
        lineHeight = 14.sp,
        letterSpacing = 0.25.sp,
        fontFeatureSettings = "tnum",
    ),
)

@Composable
fun GalleriaTheme(
    themeMode: ThemeMode = ThemeMode.SYSTEM,
    palette: SurfacePalette = SurfacePalette.PURE,
    useDynamicMonet: Boolean = false,
    dynamicPhotoAccent: Color? = null,
    content: @Composable () -> Unit,
) {
    val isDark = when (themeMode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }

    val context = LocalContext.current
    val monetScheme: ColorScheme? =
        if (useDynamicMonet && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            if (isDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        } else {
            null
        }

    val effectiveAccent = dynamicPhotoAccent ?: monetScheme?.primary
    val tokens = tokensFor(palette, isDark, effectiveAccent)

    val colorScheme = monetScheme ?: if (isDark) {
        darkColorScheme(
            primary = tokens.accent,
            onPrimary = tokens.accentOn,
            background = tokens.bgBase,
            onBackground = tokens.textPrimary,
            surface = tokens.bgElevated,
            onSurface = tokens.textPrimary,
            surfaceVariant = tokens.bgSurface,
            onSurfaceVariant = tokens.textSecondary,
            outline = tokens.borderDefault,
            error = tokens.danger,
        )
    } else {
        lightColorScheme(
            primary = tokens.accent,
            onPrimary = tokens.accentOn,
            background = tokens.bgBase,
            onBackground = tokens.textPrimary,
            surface = tokens.bgElevated,
            onSurface = tokens.textPrimary,
            surfaceVariant = tokens.bgSurface,
            onSurfaceVariant = tokens.textSecondary,
            outline = tokens.borderDefault,
            error = tokens.danger,
        )
    }

    CompositionLocalProvider(LocalGalleriaTokens provides tokens) {
        MaterialTheme(
            colorScheme = colorScheme,
            typography = GalleriaTypography,
            content = content,
        )
    }
}
