//! Material 3 Expressive design system for Galleria's native `iced 0.14` desktop studio.
//!
//! 1:1 token fidelity with `src/app.css`:
//! - 6 surface palettes (`Pure`, `Lavender`, `Sage`, `Coral` default, `Ocean`, `Mauve`) × Light/Dark
//! - 6 accent swatches (`Cobalt`, `Indigo` default, `Violet`, `Teal`, `Sage`, `Brass`)
//! - Dedicated `.darkroom-surface` color-managed workspace (`#0E0F12` / `#16181E` / `#1F222B` / `#7EB2FF`)
//! - Editorial typography (`Plus Jakarta Sans`, `Fraunces`, `JetBrains Mono`)

use iced::border::Radius;
use iced::font::{Family, Weight};
use iced::widget::{button, container, slider, text_input};
use iced::{Background, Border, Color, Font, Shadow, Vector};

pub const FONT_UI: Font = Font {
    family: Family::Name("Plus Jakarta Sans"),
    weight: Weight::Normal,
    ..Font::DEFAULT
};

pub const FONT_UI_MEDIUM: Font = Font {
    family: Family::Name("Plus Jakarta Sans"),
    weight: Weight::Medium,
    ..Font::DEFAULT
};

pub const FONT_UI_SEMIBOLD: Font = Font {
    family: Family::Name("Plus Jakarta Sans"),
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

pub const FONT_UI_BOLD: Font = Font {
    family: Family::Name("Plus Jakarta Sans"),
    weight: Weight::Bold,
    ..Font::DEFAULT
};

pub const FONT_DISPLAY: Font = Font {
    family: Family::Name("Fraunces"),
    weight: Weight::Normal,
    ..Font::DEFAULT
};

pub const FONT_DISPLAY_SEMIBOLD: Font = Font {
    family: Family::Name("Fraunces"),
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

pub const FONT_MONO: Font = Font {
    family: Family::Name("JetBrains Mono"),
    weight: Weight::Normal,
    ..Font::DEFAULT
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_pref(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" => Self::Dark,
            _ => Self::Light,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfacePalette {
    Pure,
    Lavender,
    Sage,
    #[default]
    Coral,
    Ocean,
    Mauve,
}

impl SurfacePalette {
    pub const ALL: [Self; 6] = [
        Self::Pure,
        Self::Lavender,
        Self::Sage,
        Self::Coral,
        Self::Ocean,
        Self::Mauve,
    ];

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Pure => "pure",
            Self::Lavender => "lavender",
            Self::Sage => "sage",
            Self::Coral => "coral",
            Self::Ocean => "ocean",
            Self::Mauve => "mauve",
        }
    }

    pub fn from_pref(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "pure" | "default" => Self::Pure,
            "lavender" => Self::Lavender,
            "sage" => Self::Sage,
            "ocean" => Self::Ocean,
            "mauve" => Self::Mauve,
            _ => Self::Coral,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pure => "Pure",
            Self::Lavender => "Lavender",
            Self::Sage => "Sage",
            Self::Coral => "Coral",
            Self::Ocean => "Ocean",
            Self::Mauve => "Mauve",
        }
    }

    pub fn swatch_color(self) -> Color {
        match self {
            Self::Pure => hex(0xF6F6F9),
            Self::Lavender => hex(0xF2EEFC),
            Self::Sage => hex(0xEAF3EC),
            Self::Coral => hex(0xF9ECE7),
            Self::Ocean => hex(0xE9F1FA),
            Self::Mauve => hex(0xF6ECF3),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccentChoice {
    Cobalt,
    #[default]
    Indigo,
    Violet,
    Teal,
    Green,
    Sage,
    Brass,
    Orange,
    Red,
    Pink,
}

impl AccentChoice {
    pub const ALL: [Self; 10] = [
        Self::Cobalt,
        Self::Indigo,
        Self::Violet,
        Self::Teal,
        Self::Green,
        Self::Sage,
        Self::Brass,
        Self::Orange,
        Self::Red,
        Self::Pink,
    ];

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Cobalt => "cobalt",
            Self::Indigo => "indigo",
            Self::Violet => "violet",
            Self::Teal => "teal",
            Self::Green => "green",
            Self::Sage => "sage",
            Self::Brass => "amber",
            Self::Orange => "orange",
            Self::Red => "red",
            Self::Pink => "pink",
        }
    }

    pub fn from_pref(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cobalt" | "blue" => Self::Cobalt,
            "indigo" => Self::Indigo,
            "violet" | "purple" => Self::Violet,
            "teal" => Self::Teal,
            "green" => Self::Green,
            "sage" => Self::Sage,
            "brass" | "amber" => Self::Brass,
            "orange" => Self::Orange,
            "red" => Self::Red,
            "pink" => Self::Pink,
            _ => Self::Indigo,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cobalt => "Cobalt",
            Self::Indigo => "Indigo",
            Self::Violet => "Violet",
            Self::Teal => "Teal",
            Self::Green => "Green",
            Self::Sage => "Sage",
            Self::Brass => "Amber",
            Self::Orange => "Orange",
            Self::Red => "Red",
            Self::Pink => "Pink",
        }
    }

    pub fn color(self, dark: bool) -> Color {
        match (self, dark) {
            (Self::Cobalt, false) => hex(0x0A66FF),
            (Self::Cobalt, true) => hex(0x7EB2FF),
            (Self::Indigo, false) => hex(0x4F46E5),
            (Self::Indigo, true) => hex(0xA5B4FC),
            (Self::Violet, false) => hex(0x7C3AED),
            (Self::Violet, true) => hex(0xC4B5FD),
            (Self::Teal, false) => hex(0x0D8A7D),
            (Self::Teal, true) => hex(0x67D5C8),
            (Self::Green, false) => hex(0x1E8E5A),
            (Self::Green, true) => hex(0x72D19C),
            (Self::Sage, false) => hex(0x2E7D5B),
            (Self::Sage, true) => hex(0x52B788),
            (Self::Brass, false) => hex(0xA8741D),
            (Self::Brass, true) => hex(0xE0B96F),
            (Self::Orange, false) => hex(0xD46117),
            (Self::Orange, true) => hex(0xF2A366),
            (Self::Red, false) => hex(0xD9382E),
            (Self::Red, true) => hex(0xF28B82),
            (Self::Pink, false) => hex(0xD81B60),
            (Self::Pink, true) => hex(0xF48FB1),
        }
    }

    pub fn on_accent(self, dark: bool) -> Color {
        if dark {
            hex(0x0B0C10)
        } else {
            Color::WHITE
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PaletteTokens {
    pub is_dark: bool,
    pub bg_base: Color,
    pub bg_elevated: Color,
    pub bg_surface: Color,
    pub bg_surface_hover: Color,
    pub bg_card: Color,
    pub border_subtle: Color,
    pub border_default: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_subtle: Color,
    pub accent_border: Color,
    pub on_accent: Color,
    pub danger: Color,
    pub warning: Color,
    pub success: Color,
    pub pill_bg: Color,
}

impl PaletteTokens {
    pub fn resolve(mode: ThemeMode, palette: SurfacePalette, accent: AccentChoice) -> Self {
        let is_dark = mode == ThemeMode::Dark;
        let acc = accent.color(is_dark);
        let on_acc = accent.on_accent(is_dark);

        let (bg_base, bg_elevated, bg_surface, bg_surface_hover, bg_card) = match (mode, palette) {
            (ThemeMode::Light, SurfacePalette::Pure) => (
                hex(0xF6F6F9),
                hex(0xFFFFFF),
                hex(0xECEDF2),
                hex(0xE2E4EC),
                hex(0xFFFFFF),
            ),
            (ThemeMode::Light, SurfacePalette::Lavender) => (
                hex(0xF2EEFC),
                hex(0xFBF9FF),
                hex(0xE6DFF7),
                hex(0xDBD1F2),
                hex(0xFFFFFF),
            ),
            (ThemeMode::Light, SurfacePalette::Sage) => (
                hex(0xEAF3EC),
                hex(0xF7FBF8),
                hex(0xDCEAE0),
                hex(0xCFE0D4),
                hex(0xFFFFFF),
            ),
            (ThemeMode::Light, SurfacePalette::Coral) => (
                hex(0xF9ECE7),
                hex(0xFFF9F6),
                hex(0xF2DDD5),
                hex(0xE8CFC5),
                hex(0xFFFFFF),
            ),
            (ThemeMode::Light, SurfacePalette::Ocean) => (
                hex(0xE9F1FA),
                hex(0xF6FAFF),
                hex(0xDAE7F5),
                hex(0xCCDCED),
                hex(0xFFFFFF),
            ),
            (ThemeMode::Light, SurfacePalette::Mauve) => (
                hex(0xF6ECF3),
                hex(0xFEF9FC),
                hex(0xECDBE7),
                hex(0xE2CCDC),
                hex(0xFFFFFF),
            ),
            (ThemeMode::Dark, SurfacePalette::Pure) => (
                hex(0x0E0F12),
                hex(0x16181E),
                hex(0x1F222B),
                hex(0x282C37),
                hex(0x181A20),
            ),
            (ThemeMode::Dark, SurfacePalette::Lavender) => (
                hex(0x110F18),
                hex(0x191624),
                hex(0x241F33),
                hex(0x2E2842),
                hex(0x1B1827),
            ),
            (ThemeMode::Dark, SurfacePalette::Sage) => (
                hex(0x0D1310),
                hex(0x141D18),
                hex(0x1D2922),
                hex(0x26352C),
                hex(0x16201B),
            ),
            (ThemeMode::Dark, SurfacePalette::Coral) => (
                hex(0x15100F),
                hex(0x1F1816),
                hex(0x2B221F),
                hex(0x382C29),
                hex(0x221A18),
            ),
            (ThemeMode::Dark, SurfacePalette::Ocean) => (
                hex(0x0C1118),
                hex(0x131B26),
                hex(0x1C2736),
                hex(0x253347),
                hex(0x151E2A),
            ),
            (ThemeMode::Dark, SurfacePalette::Mauve) => (
                hex(0x150F14),
                hex(0x1F171E),
                hex(0x2B202A),
                hex(0x382A36),
                hex(0x221921),
            ),
        };

        let (text_primary, text_secondary, text_muted, border_subtle, border_default, border_strong) =
            if is_dark {
                (
                    hex(0xF4F4F6),
                    hex(0xA6AAB8),
                    hex(0x6D7280),
                    rgba(255, 255, 255, 0.06),
                    rgba(255, 255, 255, 0.11),
                    rgba(255, 255, 255, 0.20),
                )
            } else {
                (
                    hex(0x1C1917),
                    hex(0x57534E),
                    hex(0x8C827B),
                    rgba(28, 25, 23, 0.06),
                    rgba(28, 25, 23, 0.11),
                    rgba(28, 25, 23, 0.20),
                )
            };

        Self {
            is_dark,
            bg_base,
            bg_elevated,
            bg_surface,
            bg_surface_hover,
            bg_card,
            border_subtle,
            border_default,
            border_strong,
            text_primary,
            text_secondary,
            text_muted,
            accent: acc,
            accent_subtle: with_alpha(acc, if is_dark { 0.19 } else { 0.13 }),
            accent_border: with_alpha(acc, if is_dark { 0.45 } else { 0.42 }),
            on_accent: on_acc,
            danger: if is_dark { hex(0xF87171) } else { hex(0xDC2626) },
            warning: if is_dark { hex(0xFBBF24) } else { hex(0xD97706) },
            success: if is_dark { hex(0x34D399) } else { hex(0x059669) },
            pill_bg: if is_dark {
                rgba(24, 26, 34, 0.94)
            } else {
                rgba(255, 252, 250, 0.96)
            },
        }
    }

    /// Dedicated `.darkroom-surface` color-managed workspace (always neutral dark, matching screenshot 5).
    pub fn darkroom() -> Self {
        let acc = hex(0x7EB2FF);
        Self {
            is_dark: true,
            bg_base: hex(0x0E0F12),
            bg_elevated: hex(0x16181E),
            bg_surface: hex(0x1F222B),
            bg_surface_hover: hex(0x282C38),
            bg_card: hex(0x13151B),
            border_subtle: rgba(255, 255, 255, 0.06),
            border_default: rgba(255, 255, 255, 0.10),
            border_strong: rgba(255, 255, 255, 0.18),
            text_primary: hex(0xF2F4F8),
            text_secondary: hex(0x9FA5B4),
            text_muted: hex(0x6E7484),
            accent: acc,
            accent_subtle: with_alpha(acc, 0.18),
            accent_border: with_alpha(acc, 0.48),
            on_accent: hex(0x0B1220),
            danger: hex(0xF87171),
            warning: hex(0xFBBF24),
            success: hex(0x34D399),
            pill_bg: rgba(22, 24, 30, 0.95),
        }
    }

    /// Blends an extracted dominant photo RGB color into a legible accent while guaranteeing contrast.
    pub fn with_dynamic_accent(mut self, rgb: [u8; 3]) -> Self {
        let mut r = rgb[0] as f32 / 255.0;
        let mut g = rgb[1] as f32 / 255.0;
        let mut b = rgb[2] as f32 / 255.0;
        // Mix gently toward moderate saturation/luminance so text and fills remain readable
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if self.is_dark && lum < 0.45 {
            let boost = (0.58 - lum).clamp(0.0, 0.5);
            r = (r + boost).min(1.0);
            g = (g + boost).min(1.0);
            b = (b + boost).min(1.0);
        } else if !self.is_dark && lum > 0.42 {
            let scale = (0.36 / lum.max(0.01)).clamp(0.35, 1.0);
            r *= scale;
            g *= scale;
            b *= scale;
        }
        let dyn_acc = Color::from_rgb(r, g, b);
        self.accent = dyn_acc;
        self.accent_subtle = with_alpha(dyn_acc, if self.is_dark { 0.20 } else { 0.13 });
        self.accent_border = with_alpha(dyn_acc, if self.is_dark { 0.48 } else { 0.42 });
        let out_lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        self.on_accent = if out_lum > 0.52 {
            hex(0x0B0C10)
        } else {
            Color::WHITE
        };
        self
    }
}

pub const fn hex(rgb: u32) -> Color {
    Color::from_rgb(
        ((rgb >> 16) & 0xFF) as f32 / 255.0,
        ((rgb >> 8) & 0xFF) as f32 / 255.0,
        (rgb & 0xFF) as f32 / 255.0,
    )
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color::from_rgba(c.r, c.g, c.b, a)
}

/// Parses `#RRGGBB` into `[r, g, b]` bytes (used by archival print & board compositors).
pub fn parse_hex_rgb(raw: &str) -> [u8; 3] {
    let s = raw.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    [245, 241, 233]
}

pub fn parse_hex_color(raw: &str) -> Color {
    let [r, g, b] = parse_hex_rgb(raw);
    Color::from_rgb8(r, g, b)
}

// ── Iced 0.14 Container Styles ────────────────────────────────────────────────

pub fn root_bg(t: PaletteTokens) -> container::Style {
    container::Style {
        background: Some(Background::Color(t.bg_base)),
        text_color: Some(t.text_primary),
        ..Default::default()
    }
}

pub fn panel_card(t: PaletteTokens, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(t.bg_elevated)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(radius),
        },
        shadow: Shadow {
            color: rgba(0, 0, 0, if t.is_dark { 0.32 } else { 0.06 }),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        ..Default::default()
    }
}

pub fn popover_card(t: PaletteTokens) -> container::Style {
    container::Style {
        background: Some(Background::Color(if t.is_dark {
            rgba(22, 24, 30, 0.97)
        } else {
            rgba(255, 253, 251, 0.98)
        })),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_default,
            width: 1.0,
            radius: Radius::from(20.0),
        },
        shadow: Shadow {
            color: rgba(12, 10, 8, if t.is_dark { 0.52 } else { 0.16 }),
            offset: Vector::new(0.0, 14.0),
            blur_radius: 34.0,
        },
        ..Default::default()
    }
}

pub fn archival_wall_card(t: PaletteTokens) -> container::Style {
    container::Style {
        background: Some(Background::Color(if t.is_dark {
            t.bg_elevated
        } else {
            Color::WHITE
        })),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(18.0),
        },
        shadow: Shadow {
            color: rgba(24, 18, 14, if t.is_dark { 0.38 } else { 0.07 }),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        ..Default::default()
    }
}

pub fn surface_box(t: PaletteTokens, radius: f32) -> container::Style {
    container::Style {
        background: Some(Background::Color(t.bg_surface)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(radius),
        },
        ..Default::default()
    }
}

pub fn floating_pill_shell(t: PaletteTokens) -> container::Style {
    container::Style {
        background: Some(Background::Color(t.pill_bg)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_default,
            width: 1.0,
            radius: Radius::from(999.0),
        },
        shadow: Shadow {
            color: rgba(16, 14, 12, if t.is_dark { 0.50 } else { 0.14 }),
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

pub fn modal_backdrop() -> container::Style {
    container::Style {
        background: Some(Background::Color(rgba(10, 11, 15, 0.62))),
        ..Default::default()
    }
}

pub fn toast_card(t: PaletteTokens) -> container::Style {
    container::Style {
        background: Some(Background::Color(if t.is_dark {
            hex(0x232632)
        } else {
            hex(0x1C1917)
        })),
        text_color: Some(Color::WHITE),
        border: Border {
            color: rgba(255, 255, 255, 0.12),
            width: 1.0,
            radius: Radius::from(999.0),
        },
        shadow: Shadow {
            color: rgba(0, 0, 0, 0.30),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 20.0,
        },
        ..Default::default()
    }
}

pub fn scrim_overlay_btn(status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => rgba(255, 255, 255, 0.28),
        _ => rgba(16, 18, 24, 0.72),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: Color::WHITE,
        border: Border {
            color: rgba(255, 255, 255, 0.20),
            width: 1.0,
            radius: Radius::from(999.0),
        },
        ..Default::default()
    }
}

// ── Iced 0.14 Button Styles ───────────────────────────────────────────────────

pub fn pill_btn(t: PaletteTokens, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => t.bg_surface_hover,
        _ => t.bg_surface,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: t.text_primary,
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(999.0),
        },
        ..Default::default()
    }
}

pub fn accent_subtle_pill_btn(t: PaletteTokens, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => with_alpha(t.accent, 0.22),
        _ => t.accent_subtle,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: t.accent,
        border: Border {
            color: t.accent_border,
            width: 1.0,
            radius: Radius::from(999.0),
        },
        ..Default::default()
    }
}

pub fn primary_pill_btn(t: PaletteTokens, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => with_alpha(t.accent, 0.90),
        button::Status::Pressed => with_alpha(t.accent, 0.80),
        button::Status::Disabled => with_alpha(t.accent, 0.40),
        button::Status::Active => t.accent,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: t.on_accent,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(999.0),
        },
        ..Default::default()
    }
}

pub fn ghost_btn(t: PaletteTokens, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => Some(Background::Color(t.bg_surface)),
        _ => None,
    };
    button::Style {
        background: bg,
        text_color: t.text_secondary,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    }
}

pub fn card_select_btn(
    t: PaletteTokens,
    selected: bool,
    radius: f32,
    status: button::Status,
) -> button::Style {
    let bg = if selected {
        t.accent_subtle
    } else {
        match status {
            button::Status::Hovered | button::Status::Pressed => t.bg_surface_hover,
            _ => t.bg_surface,
        }
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: t.text_primary,
        border: Border {
            color: if selected { t.accent } else { t.border_subtle },
            width: if selected { 1.5 } else { 1.0 },
            radius: Radius::from(radius),
        },
        ..Default::default()
    }
}

pub fn tab_btn(t: PaletteTokens, active: bool, status: button::Status) -> button::Style {
    let bg = if active {
        if t.is_dark {
            Some(Background::Color(with_alpha(t.accent, 0.22)))
        } else {
            Some(Background::Color(Color::WHITE))
        }
    } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        Some(Background::Color(t.bg_surface_hover))
    } else {
        None
    };
    button::Style {
        background: bg,
        text_color: if active { t.accent } else { t.text_secondary },
        border: Border {
            color: if active {
                t.accent_border
            } else {
                Color::TRANSPARENT
            },
            width: if active { 1.0 } else { 0.0 },
            radius: Radius::from(10.0),
        },
        ..Default::default()
    }
}

// ── Iced 0.14 Slider & Input Styles ───────────────────────────────────────────

pub fn studio_slider(t: PaletteTokens, status: slider::Status) -> slider::Style {
    let handle_radius = match status {
        slider::Status::Hovered | slider::Status::Dragged => 7.0,
        slider::Status::Active => 6.0,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(t.accent),
                Background::Color(with_alpha(t.text_muted, 0.30)),
            ),
            width: 3.5,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(999.0),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: handle_radius,
            },
            background: Background::Color(if t.is_dark { Color::WHITE } else { Color::WHITE }),
            border_width: 2.0,
            border_color: t.accent,
        },
    }
}

pub fn pill_input(t: PaletteTokens, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => t.accent,
        text_input::Status::Hovered => t.border_strong,
        _ => t.border_subtle,
    };
    text_input::Style {
        background: Background::Color(t.bg_surface),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        icon: t.text_muted,
        placeholder: t.text_muted,
        value: t.text_primary,
        selection: t.accent_subtle,
    }
}
