//! Galleria Expressive domain model — the product's nouns & verbs (#69).
//!
//! Owns the five rooms, Frame Atelier recipes (`.galleria-recipe.json`),
//! Boards / Storyboards layout geometry, Exhibition scenes, Chronicle analytics,
//! custom Smart Albums, and atomic versioned persistence (`galleria-domain.json`).
//!
//! Strictly UI-agnostic: zero widget, windowing, or Tauri types belong here.

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current schema version for `galleria-domain.json`.
pub const DOMAIN_SCHEMA_VERSION: u32 = 1;

/// Current schema version for portable `.galleria-recipe.json` files.
pub const PORTABLE_RECIPE_SCHEMA_VERSION: u32 = 1;

/// Filename for Galleria's versioned companion domain store inside `<library_dir>`.
pub const DOMAIN_STORE_FILENAME: &str = "galleria-domain.json";

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("domain store schema version {found} is newer than supported version {supported}")]
    NewerSchema { found: u32, supported: u32 },
    #[error("domain I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("domain JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// The five canonical rooms of Galleria Expressive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Room {
    #[default]
    Photos,
    Darkroom,
    Frame,
    Boards,
    Exhibit,
}

impl Room {
    pub const ALL: [Room; 5] = [
        Room::Photos,
        Room::Darkroom,
        Room::Frame,
        Room::Boards,
        Room::Exhibit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Room::Photos => "Photos",
            Room::Darkroom => "Darkroom",
            Room::Frame => "Frame",
            Room::Boards => "Boards",
            Room::Exhibit => "Exhibit",
        }
    }
}

// ── Frame Atelier ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FrameTemplateId {
    None,
    #[default]
    LeicaMinimal,
    FujiRecipe,
    HasselbladPro,
    PolaroidSx70,
    MuseumMat,
    FilmStrip35mm,
    GalleryShadow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FrameAspectPreset {
    #[default]
    Original,
    #[serde(rename = "4:5")]
    Portrait4x5,
    #[serde(rename = "1:1")]
    Square1x1,
    #[serde(rename = "3:2")]
    Classic3x2,
    #[serde(rename = "16:9")]
    Cinema16x9,
}

impl FrameAspectPreset {
    pub fn ratio(self) -> Option<f32> {
        match self {
            Self::Original => None,
            Self::Portrait4x5 => Some(4.0 / 5.0),
            Self::Square1x1 => Some(1.0),
            Self::Classic3x2 => Some(3.0 / 2.0),
            Self::Cinema16x9 => Some(16.0 / 9.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WatermarkLayer {
    pub id: String,
    /// "text" | "signature" | "logo"
    pub kind: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_data_url: Option<String>,
    pub font_family: String,
    pub color: String,
    /// Normalized 0..1
    pub x: f32,
    /// Normalized 0..1
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
    pub opacity: f32,
    pub blend_mode: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FrameRecipe {
    #[serde(default = "default_recipe_id")]
    pub id: String,
    #[serde(default = "default_recipe_name")]
    pub name: String,
    #[serde(alias = "templateId", default)]
    pub template: FrameTemplateId,
    #[serde(alias = "aspectRatio", default)]
    pub aspect: FrameAspectPreset,
    #[serde(default = "default_paper_color")]
    pub paper_color: String,
    #[serde(default = "default_ink_color")]
    pub ink_color: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(alias = "borderScale", default = "default_border_width")]
    pub border_width: f32,
    #[serde(default = "default_bottom_chin")]
    pub bottom_chin_extra: f32,
    #[serde(default)]
    pub photo_corner_radius: f32,
    #[serde(default)]
    pub inner_border_width: f32,
    #[serde(default = "default_shadow_strength")]
    pub shadow_strength: f32,
    #[serde(default = "default_paper_grain")]
    pub paper_grain: f32,
    #[serde(default = "default_true")]
    pub show_exif: bool,
    #[serde(alias = "accentDot", default = "default_true")]
    pub show_logo_mark: bool,
    #[serde(default = "default_true")]
    pub show_date: bool,
    #[serde(alias = "showCameraBrand", default = "default_true")]
    pub show_camera: bool,
    #[serde(default = "default_true")]
    pub show_lens: bool,
    #[serde(default = "default_true")]
    pub show_exposure: bool,
    #[serde(default)]
    pub show_film_stock: bool,
    #[serde(default)]
    pub show_location: bool,
    #[serde(alias = "customTitle", default)]
    pub custom_caption: String,
    #[serde(default)]
    pub watermarks: Vec<WatermarkLayer>,
}

fn default_recipe_id() -> String {
    "leica-minimal-default".to_string()
}
fn default_recipe_name() -> String {
    "Leica M Minimal".to_string()
}
fn default_paper_color() -> String {
    "#FBF9F5".to_string()
}
fn default_ink_color() -> String {
    "#17171A".to_string()
}
fn default_accent_color() -> String {
    "#C4382A".to_string()
}
fn default_border_width() -> f32 {
    36.0
}
fn default_bottom_chin() -> f32 {
    52.0
}
fn default_shadow_strength() -> f32 {
    28.0
}
fn default_paper_grain() -> f32 {
    8.0
}
fn default_true() -> bool {
    true
}

impl Default for FrameRecipe {
    fn default() -> Self {
        Self {
            id: default_recipe_id(),
            name: default_recipe_name(),
            template: FrameTemplateId::LeicaMinimal,
            aspect: FrameAspectPreset::Original,
            paper_color: default_paper_color(),
            ink_color: default_ink_color(),
            accent_color: default_accent_color(),
            border_width: default_border_width(),
            bottom_chin_extra: default_bottom_chin(),
            photo_corner_radius: 0.0,
            inner_border_width: 0.0,
            shadow_strength: default_shadow_strength(),
            paper_grain: default_paper_grain(),
            show_exif: true,
            show_logo_mark: true,
            show_date: true,
            show_camera: true,
            show_lens: true,
            show_exposure: true,
            show_film_stock: false,
            show_location: false,
            custom_caption: String::new(),
            watermarks: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FrameTemplateDescriptor {
    pub id: FrameTemplateId,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub default_paper: &'static str,
    pub default_ink: &'static str,
    pub default_accent: &'static str,
    pub default_border: f32,
    pub default_chin: f32,
}

pub const FRAME_TEMPLATES: &[FrameTemplateDescriptor] = &[
    FrameTemplateDescriptor {
        id: FrameTemplateId::LeicaMinimal,
        name: "Leica M Minimal",
        subtitle: "Clean archival border · red dot emblem · EXIF bar",
        default_paper: "#FBF9F5",
        default_ink: "#17171A",
        default_accent: "#C4382A",
        default_border: 36.0,
        default_chin: 52.0,
    },
    FrameTemplateDescriptor {
        id: FrameTemplateId::FujiRecipe,
        name: "Fujifilm Recipe",
        subtitle: "Film simulation tag · exposure telemetry strip",
        default_paper: "#141519",
        default_ink: "#F3EFE6",
        default_accent: "#C9A25B",
        default_border: 30.0,
        default_chin: 58.0,
    },
    FrameTemplateDescriptor {
        id: FrameTemplateId::HasselbladPro,
        name: "Hasselblad 6×6",
        subtitle: "Medium-format fine rule · studio typography",
        default_paper: "#F6F3EC",
        default_ink: "#121214",
        default_accent: "#C87E36",
        default_border: 44.0,
        default_chin: 60.0,
    },
    FrameTemplateDescriptor {
        id: FrameTemplateId::PolaroidSx70,
        name: "Polaroid SX-70",
        subtitle: "Classic instant chin · handwritten editorial caption",
        default_paper: "#F4F1EA",
        default_ink: "#1E1D1B",
        default_accent: "#8C7A5B",
        default_border: 26.0,
        default_chin: 90.0,
    },
    FrameTemplateDescriptor {
        id: FrameTemplateId::MuseumMat,
        name: "Archival Museum",
        subtitle: "Double-bevel gallery mat · exhibition placard",
        default_paper: "#F8F6F1",
        default_ink: "#18181A",
        default_accent: "#8E7A56",
        default_border: 62.0,
        default_chin: 56.0,
    },
    FrameTemplateDescriptor {
        id: FrameTemplateId::FilmStrip35mm,
        name: "35mm Film Strip",
        subtitle: "Sprocket borders · edge rebate frame numbers",
        default_paper: "#111113",
        default_ink: "#E5B454",
        default_accent: "#D98A3C",
        default_border: 38.0,
        default_chin: 42.0,
    },
    FrameTemplateDescriptor {
        id: FrameTemplateId::GalleryShadow,
        name: "Gallery Floating",
        subtitle: "Soft drop shadow over warm museum wall",
        default_paper: "#EDE8E0",
        default_ink: "#22211F",
        default_accent: "#6B5CE7",
        default_border: 52.0,
        default_chin: 38.0,
    },
    FrameTemplateDescriptor {
        id: FrameTemplateId::None,
        name: "Borderless Print",
        subtitle: "Full-bleed image with optional watermark overlay",
        default_paper: "#141417",
        default_ink: "#F4F4F6",
        default_accent: "#6B5CE7",
        default_border: 0.0,
        default_chin: 0.0,
    },
];

/// Portable, versioned `.galleria-recipe.json` file envelope.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PortableRecipeFile {
    pub schema: String,
    pub version: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub develop: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameRecipe>,
    pub updated_at: i64,
}

impl PortableRecipeFile {
    pub const SCHEMA_ID: &'static str = "galleria-recipe";

    pub fn new(
        name: impl Into<String>,
        develop: Option<serde_json::Value>,
        frame: Option<FrameRecipe>,
        updated_at: i64,
    ) -> Self {
        Self {
            schema: Self::SCHEMA_ID.to_string(),
            version: PORTABLE_RECIPE_SCHEMA_VERSION,
            name: name.into(),
            develop,
            frame,
            updated_at,
        }
    }

    pub fn from_json_str(raw: &str) -> Result<Self, DomainError> {
        let parsed: Self = serde_json::from_str(raw)?;
        if parsed.version > PORTABLE_RECIPE_SCHEMA_VERSION {
            return Err(DomainError::NewerSchema {
                found: parsed.version,
                supported: PORTABLE_RECIPE_SCHEMA_VERSION,
            });
        }
        Ok(parsed)
    }
}

// ── Boards / Storyboards ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum StoryboardTemplateId {
    DiptychH,
    DiptychV,
    TriptychClassic,
    #[default]
    TriptychHero,
    ZineSpread,
    Carousel4x5,
    ContactSheet4x3,
}

#[derive(Debug, Clone, Copy)]
pub struct StoryboardTemplateMeta {
    pub id: StoryboardTemplateId,
    pub name: &'static str,
    pub slot_count: usize,
    pub aspect_ratio: f32,
    pub description: &'static str,
}

pub const STORYBOARD_TEMPLATES: &[StoryboardTemplateMeta] = &[
    StoryboardTemplateMeta {
        id: StoryboardTemplateId::DiptychH,
        name: "Horizontal Diptych",
        slot_count: 2,
        aspect_ratio: 16.0 / 10.0,
        description: "Paired side-by-side conversation across two frames",
    },
    StoryboardTemplateMeta {
        id: StoryboardTemplateId::DiptychV,
        name: "Vertical Diptych",
        slot_count: 2,
        aspect_ratio: 4.0 / 5.0,
        description: "Stacked cinematic frames ideal for editorial stories",
    },
    StoryboardTemplateMeta {
        id: StoryboardTemplateId::TriptychClassic,
        name: "Gallery Triptych",
        slot_count: 3,
        aspect_ratio: 18.0 / 9.0,
        description: "Three balanced archival panels on museum paper",
    },
    StoryboardTemplateMeta {
        id: StoryboardTemplateId::TriptychHero,
        name: "Asymmetric Hero Triptych",
        slot_count: 3,
        aspect_ratio: 16.0 / 10.0,
        description: "Commanding lead photograph paired with two detail studies",
    },
    StoryboardTemplateMeta {
        id: StoryboardTemplateId::ZineSpread,
        name: "Editorial Zine Spread",
        slot_count: 3,
        aspect_ratio: 16.0 / 10.0,
        description: "Left-page typography colophon with right-page photo essay",
    },
    StoryboardTemplateMeta {
        id: StoryboardTemplateId::Carousel4x5,
        name: "3-Slide 4:5 Carousel",
        slot_count: 3,
        aspect_ratio: 12.0 / 5.0,
        description: "Seamless 3-slide Instagram 4:5 panoramic spread with slide export",
    },
    StoryboardTemplateMeta {
        id: StoryboardTemplateId::ContactSheet4x3,
        name: "Analog Contact Sheet",
        slot_count: 12,
        aspect_ratio: 4.0 / 3.3,
        description: "Darkroom 12-frame proof sheet with numbered sprockets",
    },
];

impl StoryboardTemplateId {
    pub fn meta(self) -> &'static StoryboardTemplateMeta {
        STORYBOARD_TEMPLATES
            .iter()
            .find(|m| m.id == self)
            .unwrap_or(&STORYBOARD_TEMPLATES[3])
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SlotTransform {
    /// Normalized horizontal crop pan (-1..1, 0 = centered)
    pub pan_x: f32,
    /// Normalized vertical crop pan (-1..1, 0 = centered)
    pub pan_y: f32,
    /// Zoom factor (1.0..=2.5)
    pub zoom: f32,
}

impl Default for SlotTransform {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoardSlot {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoardConfig {
    pub template: StoryboardTemplateId,
    pub title: String,
    pub subtitle: String,
    pub paper_color: String,
    pub ink_color: String,
    pub gap_pct: f32,
    pub margin_pct: f32,
    #[serde(default)]
    pub corner_radius: f32,
    pub show_header: bool,
    pub show_frame_numbers: bool,
}

impl Default for BoardConfig {
    fn default() -> Self {
        Self {
            template: StoryboardTemplateId::TriptychHero,
            title: "Autumn Monograph".to_string(),
            subtitle: "Series IV · Archival Pigment Prints".to_string(),
            paper_color: "#F5F1E9".to_string(),
            ink_color: "#18181B".to_string(),
            gap_pct: 2.2,
            margin_pct: 6.5,
            corner_radius: 0.0,
            show_header: true,
            show_frame_numbers: true,
        }
    }
}

/// First-class persisted Board / Storyboard project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BoardProject {
    pub id: String,
    pub config: BoardConfig,
    /// Ordered catalog photo IDs assigned to slots (`None` = empty slot).
    pub slot_photo_ids: Vec<Option<u64>>,
    pub slot_transforms: Vec<SlotTransform>,
    pub updated_at: i64,
}

/// Pure, deterministic slot geometry matching Galleria's Boards canvas 1:1.
pub fn compute_board_slots(
    config: &BoardConfig,
    canvas_width: f32,
    canvas_height: f32,
) -> Vec<BoardSlot> {
    let margin = canvas_width.min(canvas_height) * (config.margin_pct.clamp(0.0, 20.0) / 100.0);
    let gap = canvas_width.min(canvas_height) * (config.gap_pct.clamp(0.0, 12.0) / 100.0);
    let header_h = if config.show_header && config.template != StoryboardTemplateId::ZineSpread {
        canvas_height * 0.11
    } else {
        0.0
    };
    let footer_h = if config.show_frame_numbers {
        canvas_height * 0.035
    } else {
        0.0
    };

    let ix = margin;
    let iy = margin + header_h;
    let iw = (canvas_width - margin * 2.0).max(1.0);
    let ih = (canvas_height - margin * 2.0 - header_h - footer_h).max(1.0);

    match config.template {
        StoryboardTemplateId::DiptychH => {
            let w = (iw - gap) * 0.5;
            vec![
                BoardSlot { index: 0, x: ix, y: iy, width: w, height: ih, frame_label: Some("01".into()) },
                BoardSlot { index: 1, x: ix + w + gap, y: iy, width: w, height: ih, frame_label: Some("02".into()) },
            ]
        }
        StoryboardTemplateId::DiptychV => {
            let h = (ih - gap) * 0.5;
            vec![
                BoardSlot { index: 0, x: ix, y: iy, width: iw, height: h, frame_label: Some("01".into()) },
                BoardSlot { index: 1, x: ix, y: iy + h + gap, width: iw, height: h, frame_label: Some("02".into()) },
            ]
        }
        StoryboardTemplateId::TriptychClassic | StoryboardTemplateId::Carousel4x5 => {
            let w = (iw - gap * 2.0) / 3.0;
            (0..3)
                .map(|i| BoardSlot {
                    index: i,
                    x: ix + i as f32 * (w + gap),
                    y: iy,
                    width: w,
                    height: ih,
                    frame_label: Some(format!("{:02}", i + 1)),
                })
                .collect()
        }
        StoryboardTemplateId::TriptychHero => {
            let left_w = (iw - gap) * 0.60;
            let right_w = iw - gap - left_w;
            let right_h = (ih - gap) * 0.5;
            vec![
                BoardSlot { index: 0, x: ix, y: iy, width: left_w, height: ih, frame_label: Some("01".into()) },
                BoardSlot { index: 1, x: ix + left_w + gap, y: iy, width: right_w, height: right_h, frame_label: Some("02".into()) },
                BoardSlot { index: 2, x: ix + left_w + gap, y: iy + right_h + gap, width: right_w, height: right_h, frame_label: Some("03".into()) },
            ]
        }
        StoryboardTemplateId::ZineSpread => {
            let colophon_w = iw * 0.34;
            let photo_x = ix + colophon_w + gap * 1.5;
            let photo_w = (iw - colophon_w - gap * 1.5).max(1.0);
            let top_h = (ih - gap) * 0.58;
            let bot_h = ih - gap - top_h;
            let bot_w = (photo_w - gap) * 0.5;
            vec![
                BoardSlot { index: 0, x: photo_x, y: iy, width: photo_w, height: top_h, frame_label: Some("01".into()) },
                BoardSlot { index: 1, x: photo_x, y: iy + top_h + gap, width: bot_w, height: bot_h, frame_label: Some("02".into()) },
                BoardSlot { index: 2, x: photo_x + bot_w + gap, y: iy + top_h + gap, width: bot_w, height: bot_h, frame_label: Some("03".into()) },
            ]
        }
        StoryboardTemplateId::ContactSheet4x3 => {
            let cols = 4usize;
            let rows = 3usize;
            let cell_w = (iw - gap * (cols - 1) as f32) / cols as f32;
            let cell_h = (ih - gap * (rows - 1) as f32) / rows as f32;
            let mut slots = Vec::with_capacity(cols * rows);
            for r in 0..rows {
                for c in 0..cols {
                    let idx = r * cols + c;
                    slots.push(BoardSlot {
                        index: idx,
                        x: ix + c as f32 * (cell_w + gap),
                        y: iy + r as f32 * (cell_h + gap),
                        width: cell_w,
                        height: cell_h,
                        frame_label: Some(format!("{:02}A", idx + 1)),
                    });
                }
            }
            slots
        }
    }
}

// ── Exhibition Room ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ExhibitionMood {
    #[default]
    Daylight,
    WarmSpot,
    Obsidian,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AutoWalkConfig {
    pub enabled: bool,
    pub interval_secs: u32,
    pub loop_around: bool,
}

impl Default for AutoWalkConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_secs: 6,
            loop_around: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExhibitionScene {
    pub id: String,
    pub title: String,
    pub mood: ExhibitionMood,
    pub photo_ids: Vec<u64>,
    pub auto_walk: AutoWalkConfig,
    pub show_placard: bool,
    pub updated_at: i64,
}

impl Default for ExhibitionScene {
    fn default() -> Self {
        Self {
            id: "default-exhibition".to_string(),
            title: "Main Gallery".to_string(),
            mood: ExhibitionMood::Daylight,
            photo_ids: Vec::new(),
            auto_walk: AutoWalkConfig::default(),
            show_placard: true,
            updated_at: 0,
        }
    }
}

// ── Chronicle Atlas & Smart Albums ────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SmartAlbumOrientation {
    #[default]
    All,
    Landscape,
    Portrait,
    Square,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SmartAlbumRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_rating: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag: Option<String>,
    #[serde(default)]
    pub favorites_only: bool,
    #[serde(default)]
    pub edited_only: bool,
    #[serde(default)]
    pub orientation: SmartAlbumOrientation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_contains: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SmartAlbum {
    pub id: String,
    pub name: String,
    pub rule: SmartAlbumRule,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChronicleBucket {
    /// "YYYY-MM"
    pub month_key: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeoCluster {
    pub lat: f64,
    pub lon: f64,
    pub photo_ids: Vec<u64>,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GearAnalytics {
    pub total_photos: usize,
    pub edited_photos: usize,
    pub cameras: Vec<(String, usize)>,
    pub lenses: Vec<(String, usize)>,
}

/// Persisted custom 3D LUT `.cube` data stored per-photo inside `galleria-domain.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedCustomLut {
    pub title: String,
    pub size: usize,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub table: Vec<[f32; 3]>,
}

/// Versioned Atomic Domain Store ─────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DomainState {
    pub schema_version: u32,
    /// Registered source folder roots for folder import & path-safety checks.
    #[serde(default)]
    pub library_roots: Vec<String>,
    #[serde(default)]
    pub frame_recipes: Vec<FrameRecipe>,
    #[serde(default)]
    pub boards: Vec<BoardProject>,
    #[serde(default)]
    pub exhibitions: Vec<ExhibitionScene>,
    #[serde(default)]
    pub smart_albums: Vec<SmartAlbum>,
    /// Per-photo LWW mutation timestamps (epoch ms) keyed by collision-safe relative sync key.
    #[serde(default)]
    pub sync_timestamps: HashMap<String, i64>,
    /// Saved custom develop recipes (name -> portable JSON + timestamp).
    #[serde(default)]
    pub develop_recipes: Vec<PortableRecipeFile>,
    /// Persisted native UI preferences (theme, palette, accent, view mode, tour, LAN port).
    #[serde(default)]
    pub ui_preferences: UiPreferences,
    /// Per-photo active built-in LUT selection.
    #[serde(default)]
    pub photo_luts: HashMap<String, String>,
    /// Per-photo LUT mix strength (0..100).
    #[serde(default)]
    pub photo_lut_strengths: HashMap<String, f32>,
    /// Per-photo custom 3D `.cube` LUT tables.
    #[serde(default)]
    pub photo_custom_luts: HashMap<String, SavedCustomLut>,
}

/// Persisted UI aesthetic & workspace settings stored inside `galleria-domain.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPreferences {
    pub theme: String,
    pub palette: String,
    pub accent: String,
    pub dynamic_photo_accent: bool,
    pub window_controls: String,
    pub view_mode: String,
    pub tour_completed: bool,
    pub lan_sync_port: u16,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: "light".into(),
            palette: "coral".into(),
            accent: "indigo".into(),
            dynamic_photo_accent: true,
            window_controls: "custom".into(),
            view_mode: "expressive".into(),
            tour_completed: true,
            lan_sync_port: 47831,
        }
    }
}

impl Default for DomainState {
    fn default() -> Self {
        Self {
            schema_version: DOMAIN_SCHEMA_VERSION,
            library_roots: Vec::new(),
            frame_recipes: vec![FrameRecipe::default()],
            boards: Vec::new(),
            exhibitions: vec![ExhibitionScene::default()],
            smart_albums: Vec::new(),
            sync_timestamps: HashMap::new(),
            develop_recipes: Vec::new(),
            ui_preferences: UiPreferences::default(),
            photo_luts: HashMap::new(),
            photo_lut_strengths: HashMap::new(),
            photo_custom_luts: HashMap::new(),
        }
    }
}

/// Manages versioned, crash-safe persistence of Galleria's domain objects (`galleria-domain.json`).
pub struct DomainStore {
    path: Option<PathBuf>,
    state: DomainState,
}

impl DomainStore {
    pub fn in_memory() -> Self {
        Self {
            path: None,
            state: DomainState::default(),
        }
    }

    pub fn open(library_dir: &Path) -> Result<Self, DomainError> {
        std::fs::create_dir_all(library_dir)?;
        let path = library_dir.join(DOMAIN_STORE_FILENAME);
        if !path.exists() {
            return Ok(Self {
                path: Some(path),
                state: DomainState::default(),
            });
        }
        let raw = std::fs::read_to_string(&path)?;
        let state: DomainState = serde_json::from_str(&raw)?;
        if state.schema_version > DOMAIN_SCHEMA_VERSION {
            return Err(DomainError::NewerSchema {
                found: state.schema_version,
                supported: DOMAIN_SCHEMA_VERSION,
            });
        }
        Ok(Self {
            path: Some(path),
            state,
        })
    }

    pub fn state(&self) -> &DomainState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut DomainState {
        &mut self.state
    }

    pub fn register_library_root(&mut self, root: &str) {
        let trimmed = root.trim();
        if !trimmed.is_empty() && !self.state.library_roots.iter().any(|r| r == trimmed) {
            self.state.library_roots.push(trimmed.to_string());
        }
    }

    pub fn upsert_frame_recipe(&mut self, recipe: FrameRecipe) {
        if let Some(existing) = self
            .state
            .frame_recipes
            .iter_mut()
            .find(|r| r.id == recipe.id)
        {
            *existing = recipe;
        } else {
            self.state.frame_recipes.push(recipe);
        }
    }

    pub fn upsert_board(&mut self, board: BoardProject) {
        if let Some(existing) = self.state.boards.iter_mut().find(|b| b.id == board.id) {
            *existing = board;
        } else {
            self.state.boards.push(board);
        }
    }

    pub fn upsert_exhibition(&mut self, scene: ExhibitionScene) {
        if let Some(existing) = self
            .state
            .exhibitions
            .iter_mut()
            .find(|e| e.id == scene.id)
        {
            *existing = scene;
        } else {
            self.state.exhibitions.push(scene);
        }
    }

    /// Atomically persists `galleria-domain.json` (write `.tmp` + `sync_all` + rename).
    pub fn save(&self) -> Result<(), DomainError> {
        let Some(ref path) = self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let payload = serde_json::to_vec_pretty(&self.state)?;
        {
            let mut f = File::create(&tmp)?;
            f.write_all(&payload)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}
