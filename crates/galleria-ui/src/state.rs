//! Application state, messages, and real `galleria-core` orchestration for `galleria-ui`.
//!
//! 1:1 parity with the Svelte desktop studio across all 5 canonical rooms (`Photos`,
//! `Darkroom`, `Frame`, `Boards`, `Exhibit`), Detail Lightbox, 11 Darkroom Accordions,
//! Print Soft Proofing Lab, Live Recipe Thumbnails, Ambient Exhibit Wall, and Settings.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use animate::{Clock, Spring, SpringSpec};
use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine as _};
use chrono::Utc;
use galleria_core::{
    apply_peer_bundle, build_photo_sync_key, export_bundle, migrate_sqlite_to_catalog, BoardConfig,
    BoardProject, ChronicleBucket, ExhibitionMood, ExportFormatOptions, FrameAspectPreset,
    FrameRecipe, FrameTemplateId, GalleriaCore, GearAnalytics, GeoCluster, HistogramSnapshot,
    LanSyncBundle, LibraryQuery, LibrarySort, LibrarySortField, PhotoSummary, Room, SavedCustomLut,
    SlotTransform, StoryboardTemplateId, UiPreferences, FRAME_TEMPLATES, STORYBOARD_TEMPLATES,
};
use iced::widget::image;
use iced::Task;
use lightcraft_catalog::Flag;

use crate::compositor::{
    apply_builtin_lut_rgba, apply_cube_lut_rgba, apply_focus_peaking_rgba,
    apply_shadow_highlight_clip_rgba, apply_soft_proof_rgba, builtin_film_recipes,
    compose_board_image, compose_board_image_preview, compose_framed_print_preview_with_meta,
    compose_framed_print_with_meta, compose_split_preview, cover_rounded_buffer,
    generate_sample_plates, parse_cube_lut, round_rgba_corners_in_place, sample_dominant_rgb,
    CubeLut3d, FilmRecipePreset, FramePrintMeta, LutPresetId, PrintSizeId, RgbaBuffer,
    SoftProofProfileId,
};
use crate::lan_server::ActiveLanServer;
use crate::theme::{AccentChoice, PaletteTokens, SurfacePalette, ThemeMode};
use crate::widgets::darkroom_stage::MaskToolKind;
use crate::widgets::qr_code::try_render_qr_rgba;

const MAX_CACHED_THUMB_PHOTOS: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoSignature {
    apply_crop: bool,
    rect_q: [i32; 4],
    straighten_q: i32,
    rotation_90: i32,
    flip_h: bool,
    flip_v: bool,
    upright_mode: String,
    geom_q: [i32; 7],
}

fn spawn_blocking_task<T, F, M>(work: F, map: M) -> Task<Message>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    M: FnOnce(T) -> Message + Send + 'static,
{
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};
    use std::task::{Context, Poll, Waker};

    struct ThreadResult<U> {
        value: Option<U>,
        waker: Option<Waker>,
    }

    struct BlockingFuture<U> {
        shared: Arc<Mutex<ThreadResult<U>>>,
    }

    impl<U> Future for BlockingFuture<U> {
        type Output = U;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let mut lock = self.shared.lock().unwrap();
            if let Some(v) = lock.value.take() {
                Poll::Ready(v)
            } else {
                lock.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }

    let shared = Arc::new(Mutex::new(ThreadResult {
        value: None,
        waker: None,
    }));
    let bg = Arc::clone(&shared);
    if std::thread::Builder::new()
        .name("galleria-worker".into())
        .spawn(move || {
            let result = work();
            let waker = {
                let mut lock = bg.lock().unwrap();
                lock.value = Some(result);
                lock.waker.take()
            };
            if let Some(w) = waker {
                w.wake();
            }
        })
        .is_err()
    {
        return Task::none();
    }
    Task::perform(BlockingFuture { shared }, map)
}

fn url_encode_qr_param(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                use std::fmt::Write as _;
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

fn mask_kind_from_label(kind: &str) -> (&'static str, MaskToolKind) {
    match kind {
        "Radial" | "radial" => ("Radial", MaskToolKind::Radial),
        "Brush" | "brush" => ("Brush", MaskToolKind::Brush),
        "Luminance" | "Luminance Range" | "luminance_range" => ("Luminance", MaskToolKind::Luminance),
        "Color" | "Color Range" | "color_range" => ("Color", MaskToolKind::Color),
        "Subject" | "AI Subject" | "ai_subject" => ("Subject", MaskToolKind::Subject),
        "Sky" | "AI Sky" | "ai_sky" => ("Sky", MaskToolKind::Sky),
        "Background" | "AI Background" | "ai_background" => ("Background", MaskToolKind::Background),
        _ => ("Linear", MaskToolKind::Linear),
    }
}

fn label_from_mask_tool(tool: MaskToolKind) -> &'static str {
    match tool {
        MaskToolKind::Linear => "Linear",
        MaskToolKind::Radial => "Radial",
        MaskToolKind::Brush => "Brush",
        MaskToolKind::Luminance => "Luminance",
        MaskToolKind::Color => "Color",
        MaskToolKind::Subject => "Subject",
        MaskToolKind::Sky => "Sky",
        MaskToolKind::Background => "Background",
    }
}

// ── UI Enums ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GalleryViewMode {
    #[default]
    Expressive,
    Wall,
    Mosaic,
    ContactSheet,
    List,
}

impl GalleryViewMode {
    pub const ALL: [Self; 5] = [
        Self::Expressive,
        Self::Wall,
        Self::Mosaic,
        Self::ContactSheet,
        Self::List,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Expressive => "Expressive",
            Self::Wall => "Museum Wall",
            Self::Mosaic => "Mosaic",
            Self::ContactSheet => "Contact Sheet",
            Self::List => "List",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CullFilter {
    #[default]
    All,
    Picked,
    FourPlus,
    Favorites,
    Rejected,
}

impl CullFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Picked,
        Self::FourPlus,
        Self::Favorites,
        Self::Rejected,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Picked => "Picked",
            Self::FourPlus => "4★+",
            Self::Favorites => "Favorites",
            Self::Rejected => "Rejected",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DarkroomTab {
    #[default]
    Adjust,
    Recipes,
    Crop,
    Masks,
    Heal,
    History,
}

impl DarkroomTab {
    pub const ALL: [Self; 6] = [
        Self::Adjust,
        Self::Recipes,
        Self::Crop,
        Self::Masks,
        Self::Heal,
        Self::History,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Adjust => "Adjust",
            Self::Recipes => "Recipes",
            Self::Crop => "Crop",
            Self::Masks => "Masks",
            Self::Heal => "Heal",
            Self::History => "History",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DarkroomAccordion {
    LightColor = 0,
    ToneCurve = 1,
    ColorMixer = 2,
    PointColor = 3,
    ColorGrading = 4,
    LensBlur = 5,
    VignetteGrain = 6,
    Geometry = 7,
    DetailNoise = 8,
    OpticsDefringe = 9,
    Calibration = 10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CurveChannel {
    #[default]
    Rgb,
    Red,
    Green,
    Blue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HslChannelMode {
    #[default]
    Hue,
    Sat,
    Lum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorWheelId {
    Shadows,
    Midtones,
    Highlights,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ColorWheelValue {
    pub hue: f32,
    pub sat: f32,
    pub lum: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PointColorTarget {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub src_hue: f32,
    pub src_sat: f32,
    pub src_lum: f32,
    pub hue_shift: f32,
    pub sat_shift: f32,
    pub lum_shift: f32,
    pub range: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaskLayerUi {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub shape_kind: MaskToolKind,
    pub visible: bool,
    pub inverted: bool,
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub clarity: f32,
    pub dehaze: f32,
    pub saturation: f32,
    pub temp: f32,
    pub tint: f32,
    pub feather: f32,
    pub linear: [f32; 4],
    pub radial: [f32; 5],
    pub strokes: Vec<Vec<[f32; 2]>>,
    pub range_min: f32,
    pub range_max: f32,
    pub range_hue: f32,
    pub range_tolerance: f32,
}

impl MaskLayerUi {
    pub fn new(kind: &'static str, index: usize) -> Self {
        let (canonical_kind, shape_kind) = mask_kind_from_label(kind);
        Self {
            id: format!("mask-{index}"),
            name: format!("{canonical_kind} {index}"),
            kind: canonical_kind,
            shape_kind,
            visible: true,
            inverted: false,
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            clarity: 0.0,
            dehaze: 0.0,
            saturation: 0.0,
            temp: 0.0,
            tint: 0.0,
            feather: 50.0,
            linear: [0.5, 0.15, 0.5, 0.65],
            radial: [0.5, 0.5, 0.22, 0.18, 50.0],
            strokes: Vec::new(),
            range_min: 20.0,
            range_max: 80.0,
            range_hue: 210.0,
            range_tolerance: 35.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HealSpotUi {
    pub id: String,
    pub mode: &'static str,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub feather: f32,
    pub opacity: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchSyncFlags {
    pub wb: bool,
    pub tone: bool,
    pub curve: bool,
    pub effects: bool,
    pub mixer: bool,
    pub grading: bool,
    pub detail: bool,
    pub vignette_grain: bool,
    pub optics_geom: bool,
    pub calibration: bool,
    pub crop: bool,
    pub masks: bool,
}

impl Default for BatchSyncFlags {
    fn default() -> Self {
        Self {
            wb: true,
            tone: true,
            curve: true,
            effects: true,
            mixer: true,
            grading: true,
            detail: false,
            vignette_grain: true,
            optics_geom: false,
            calibration: true,
            crop: false,
            masks: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BurstGroup {
    pub master_id: u64,
    pub member_ids: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct SnapshotItem {
    pub id: String,
    pub label: String,
    pub timestamp: String,
    pub sliders: DevelopSliders,
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub label: String,
    pub timestamp: String,
    pub sliders: DevelopSliders,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompareMode {
    #[default]
    Single,
    Original,
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameTab {
    #[default]
    Frames,
    Print,
    Exif,
    Watermark,
    Presets,
}

impl FrameTab {
    pub const ALL: [Self; 5] = [
        Self::Frames,
        Self::Print,
        Self::Exif,
        Self::Watermark,
        Self::Presets,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Frames => "Frames",
            Self::Print => "Print",
            Self::Exif => "EXIF",
            Self::Watermark => "Mark",
            Self::Presets => "Presets",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowControlsMode {
    #[default]
    Auto,
    AlwaysShow,
    AlwaysHide,
}

impl WindowControlsMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::AlwaysShow, Self::AlwaysHide];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::AlwaysShow => "Always show",
            Self::AlwaysHide => "Always hide",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveModal {
    CommandPalette,
    LibraryManager,
    Settings,
    Export,
    ChronicleAtlas,
    Shortcuts,
    WelcomeTour,
    RecipeQrCard,
    BatchSync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportFormatChoice {
    #[default]
    Jpeg,
    Png,
    Webp,
    Tiff16,
    Avif,
}

impl ExportFormatChoice {
    pub const ALL: [Self; 5] = [
        Self::Jpeg,
        Self::Png,
        Self::Webp,
        Self::Tiff16,
        Self::Avif,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Png => "PNG",
            Self::Webp => "WebP",
            Self::Tiff16 => "TIFF 16-bit",
            Self::Avif => "AVIF",
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Tiff16 => "tiff",
            Self::Avif => "avif",
        }
    }

    pub fn lc_format(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Tiff16 => "tiff",
            Self::Avif => "avif",
        }
    }
}

// ── Darkroom Sliders (1:1 LightCraft v0.22.0 DevelopSettings JSON wire) ──────

pub const HSL_BAND_NAMES: [&str; 8] = [
    "red", "orange", "yellow", "green", "aqua", "blue", "purple", "magenta",
];

pub const HSL_BAND_LABELS: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Aqua", "Blue", "Purple", "Magenta",
];

pub const HSL_BAND_COLORS: [u32; 8] = [
    0xEF4444, 0xF97316, 0xEAB308, 0x22C55E, 0x06B6D4, 0x3B82F6, 0xA855F7, 0xEC4899,
];

fn default_curve_points() -> Vec<(f32, f32)> {
    vec![
        (0.0, 0.0),
        (0.25, 0.25),
        (0.5, 0.5),
        (0.75, 0.75),
        (1.0, 1.0),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct DevelopSliders {
    // Treatment & HDR
    pub bw: bool,
    pub hdr: bool,
    pub hdr_max_boost: f32,

    // White Balance
    pub wb_mode: String, // "asShot" | "custom"
    pub wb_preset: String,
    pub temp: f32,
    pub tint: f32,

    // Light & Presence
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub texture: f32,
    pub clarity: f32,
    pub dehaze: f32,
    pub vibrance: f32,
    pub saturation: f32,

    // Tone Curve (4 dynamic multi-point curves + 4 parametric sliders)
    pub curve_rgb: Vec<(f32, f32)>,
    pub curve_r: Vec<(f32, f32)>,
    pub curve_g: Vec<(f32, f32)>,
    pub curve_b: Vec<(f32, f32)>,
    pub curve_highlights: f32,
    pub curve_lights: f32,
    pub curve_darks: f32,
    pub curve_shadows: f32,

    // Color Mixer (8 HSL bands: [hue, sat, lum]) & B&W Mix (8 luminance bands)
    pub hsl: [[f32; 3]; 8],
    pub bw_mix: [f32; 8],

    // Point Color
    pub point_colors: Vec<PointColorTarget>,

    // Color Grading (4 wheels + blending & balance)
    pub cg_shadows: ColorWheelValue,
    pub cg_midtones: ColorWheelValue,
    pub cg_highlights: ColorWheelValue,
    pub cg_global: ColorWheelValue,
    pub cg_blending: f32,
    pub cg_balance: f32,

    // Lens Blur Bokeh
    pub lens_blur_enabled: bool,
    pub lens_blur_amount: f32,
    pub lens_blur_bokeh_shape: String,
    pub lens_blur_bokeh_boost: f32,
    pub lens_blur_focal_range: f32,
    pub lens_blur_focus_x: f32,
    pub lens_blur_focus_y: f32,
    pub lens_blur_ai_focus: bool,

    // Vignette & Film Grain (Process V4)
    pub vignette_style: String,
    pub vignette: f32,
    pub vignette_midpoint: f32,
    pub vignette_roundness: f32,
    pub vignette_feather: f32,
    pub vignette_highlights: f32,
    pub grain_amount: f32,
    pub grain_size: f32,
    pub grain_roughness: f32,
    pub grain_seed: u32,

    // Upright & Geometry
    pub upright_mode: String,
    pub geom_vertical: f32,
    pub geom_horizontal: f32,
    pub geom_rotate: f32,
    pub geom_aspect: f32,
    pub geom_scale: f32,
    pub geom_offset_x: f32,
    pub geom_offset_y: f32,

    // Detail & Noise
    pub sharpening: f32,
    pub sharpen_radius: f32,
    pub sharpen_detail: f32,
    pub sharpen_masking: f32,
    pub noise_reduction: f32,
    pub nr_detail: f32,
    pub nr_contrast: f32,
    pub nr_color: f32,
    pub nr_color_detail: f32,
    pub nr_color_smooth: f32,
    pub remove_hot_pixels: bool,

    // Optics & Defringe
    pub lens_profile: bool,
    pub profile_distortion: f32,
    pub profile_vignetting: f32,
    pub remove_ca: bool,
    pub defringe_purple: f32,
    pub defringe_green: f32,
    pub lens_distortion: f32,
    pub lens_vignetting: f32,

    // Camera Calibration
    pub cal_shadow_tint: f32,
    pub cal_red_hue: f32,
    pub cal_red_sat: f32,
    pub cal_green_hue: f32,
    pub cal_green_sat: f32,
    pub cal_blue_hue: f32,
    pub cal_blue_sat: f32,

    // Crop & Transform
    pub crop_rect: [f32; 4], // [x0, y0, x1, y1]
    pub straighten: f32,
    pub rotation_90: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub crop_aspect: String,

    // Non-destructive Local Masks & Spot Heal + Cinema LUT
    pub masks: Vec<MaskLayerUi>,
    pub spots: Vec<HealSpotUi>,
    pub lut_id: Option<String>,
    pub lut_strength: f32,
    pub custom_cube: Option<CubeLut3d>,

    // Active Film Recipe
    pub active_recipe_id: Option<String>,
    pub recipe_strength: f32,
}

impl Default for DevelopSliders {
    fn default() -> Self {
        Self {
            bw: false,
            hdr: false,
            hdr_max_boost: 2.0,
            wb_mode: "asShot".to_string(),
            wb_preset: "As Shot".to_string(),
            temp: 6500.0,
            tint: 0.0,
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            texture: 0.0,
            clarity: 0.0,
            dehaze: 0.0,
            vibrance: 0.0,
            saturation: 0.0,
            curve_rgb: default_curve_points(),
            curve_r: default_curve_points(),
            curve_g: default_curve_points(),
            curve_b: default_curve_points(),
            curve_highlights: 0.0,
            curve_lights: 0.0,
            curve_darks: 0.0,
            curve_shadows: 0.0,
            hsl: [[0.0; 3]; 8],
            bw_mix: [0.0; 8],
            point_colors: Vec::new(),
            cg_shadows: ColorWheelValue::default(),
            cg_midtones: ColorWheelValue::default(),
            cg_highlights: ColorWheelValue::default(),
            cg_global: ColorWheelValue::default(),
            cg_blending: 50.0,
            cg_balance: 0.0,
            lens_blur_enabled: false,
            lens_blur_amount: 35.0,
            lens_blur_bokeh_shape: "circle".to_string(),
            lens_blur_bokeh_boost: 25.0,
            lens_blur_focal_range: 30.0,
            lens_blur_focus_x: 0.5,
            lens_blur_focus_y: 0.45,
            lens_blur_ai_focus: true,
            vignette_style: "highlightPriority".to_string(),
            vignette: 0.0,
            vignette_midpoint: 50.0,
            vignette_roundness: 0.0,
            vignette_feather: 50.0,
            vignette_highlights: 0.0,
            grain_amount: 0.0,
            grain_size: 25.0,
            grain_roughness: 50.0,
            grain_seed: 1337,
            upright_mode: "off".to_string(),
            geom_vertical: 0.0,
            geom_horizontal: 0.0,
            geom_rotate: 0.0,
            geom_aspect: 0.0,
            geom_scale: 100.0,
            geom_offset_x: 0.0,
            geom_offset_y: 0.0,
            sharpening: 0.0,
            sharpen_radius: 1.0,
            sharpen_detail: 25.0,
            sharpen_masking: 0.0,
            noise_reduction: 0.0,
            nr_detail: 50.0,
            nr_contrast: 0.0,
            nr_color: 0.0,
            nr_color_detail: 50.0,
            nr_color_smooth: 50.0,
            remove_hot_pixels: false,
            lens_profile: false,
            profile_distortion: 100.0,
            profile_vignetting: 100.0,
            remove_ca: false,
            defringe_purple: 0.0,
            defringe_green: 0.0,
            lens_distortion: 0.0,
            lens_vignetting: 0.0,
            cal_shadow_tint: 0.0,
            cal_red_hue: 0.0,
            cal_red_sat: 0.0,
            cal_green_hue: 0.0,
            cal_green_sat: 0.0,
            cal_blue_hue: 0.0,
            cal_blue_sat: 0.0,
            crop_rect: [0.0, 0.0, 1.0, 1.0],
            straighten: 0.0,
            rotation_90: 0,
            flip_h: false,
            flip_v: false,
            crop_aspect: "Original".to_string(),
            masks: Vec::new(),
            spots: Vec::new(),
            lut_id: None,
            lut_strength: 100.0,
            custom_cube: None,
            active_recipe_id: None,
            recipe_strength: 100.0,
        }
    }
}

impl DevelopSliders {
    pub fn curve_for(&self, ch: CurveChannel) -> &[(f32, f32)] {
        match ch {
            CurveChannel::Rgb => &self.curve_rgb,
            CurveChannel::Red => &self.curve_r,
            CurveChannel::Green => &self.curve_g,
            CurveChannel::Blue => &self.curve_b,
        }
    }

    pub fn curve_for_mut(&mut self, ch: CurveChannel) -> &mut Vec<(f32, f32)> {
        match ch {
            CurveChannel::Rgb => &mut self.curve_rgb,
            CurveChannel::Red => &mut self.curve_r,
            CurveChannel::Green => &mut self.curve_g,
            CurveChannel::Blue => &mut self.curve_b,
        }
    }

    pub fn wheel_for(&self, id: ColorWheelId) -> ColorWheelValue {
        match id {
            ColorWheelId::Shadows => self.cg_shadows,
            ColorWheelId::Midtones => self.cg_midtones,
            ColorWheelId::Highlights => self.cg_highlights,
            ColorWheelId::Global => self.cg_global,
        }
    }

    pub fn wheel_for_mut(&mut self, id: ColorWheelId) -> &mut ColorWheelValue {
        match id {
            ColorWheelId::Shadows => &mut self.cg_shadows,
            ColorWheelId::Midtones => &mut self.cg_midtones,
            ColorWheelId::Highlights => &mut self.cg_highlights,
            ColorWheelId::Global => &mut self.cg_global,
        }
    }

    fn geometry_and_crop_json(&self, apply_crop: bool) -> (serde_json::Value, serde_json::Value, &'static str) {
        let orientation = match self.rotation_90.rem_euclid(360) {
            90 => "Rotate90",
            180 => "Rotate180",
            270 => "Rotate270",
            _ => "Normal",
        };
        let rect = if apply_crop {
            self.crop_rect
        } else {
            [0.0, 0.0, 1.0, 1.0]
        };
        let angle = if apply_crop { self.straighten } else { 0.0 };
        let aspect_val = if self.crop_aspect.is_empty() || self.crop_aspect == "Original" {
            serde_json::Value::Null
        } else {
            serde_json::json!(self.crop_aspect)
        };
        let geometry = serde_json::json!({
            "upright": self.upright_mode,
            "vertical": self.geom_vertical,
            "horizontal": self.geom_horizontal,
            "rotate": self.geom_rotate,
            "aspect": self.geom_aspect,
            "scale": self.geom_scale,
            "offset_x": self.geom_offset_x,
            "offset_y": self.geom_offset_y
        });
        let crop = serde_json::json!({
            "geometry": {
                "rect": {
                    "x0": rect[0],
                    "y0": rect[1],
                    "x1": rect[2],
                    "y1": rect[3]
                },
                "angle": angle
            },
            "aspect": aspect_val,
            "flip_h": self.flip_h,
            "flip_v": self.flip_v
        });
        (geometry, crop, orientation)
    }

    /// Serializes geometry, crop, and orientation only so Split preview Before matches crop/rotation.
    pub fn geometry_only_json(&self, apply_crop: bool) -> serde_json::Value {
        let (geometry, crop, orientation) = self.geometry_and_crop_json(apply_crop);
        serde_json::json!({
            "geometry": geometry,
            "crop": crop,
            "orientation": orientation
        })
    }

    pub fn geo_signature(&self, apply_crop: bool) -> GeoSignature {
        let q = |v: f32| (v * 100.0).round() as i32;
        GeoSignature {
            apply_crop,
            rect_q: self.crop_rect.map(|v| (v * 10000.0).round() as i32),
            straighten_q: q(self.straighten),
            rotation_90: self.rotation_90.rem_euclid(360),
            flip_h: self.flip_h,
            flip_v: self.flip_v,
            upright_mode: self.upright_mode.clone(),
            geom_q: [
                q(self.geom_vertical),
                q(self.geom_horizontal),
                q(self.geom_rotate),
                q(self.geom_aspect),
                q(self.geom_scale),
                q(self.geom_offset_x),
                q(self.geom_offset_y),
            ],
        }
    }

    /// Serializes to exact LightCraft v0.22.0 DevelopSettings JSON wire format (including custom LUT data).
    pub fn to_lightcraft_json(&self) -> serde_json::Value {
        self.to_lightcraft_json_options(true, true)
    }

    /// Serializes DevelopSettings for interactive Darkroom rendering (omitting huge `.cube` arrays).
    pub fn to_lightcraft_json_for_render(&self, apply_crop: bool) -> serde_json::Value {
        self.to_lightcraft_json_options(apply_crop, false)
    }

    pub fn to_lightcraft_json_options(&self, apply_crop: bool, include_lut_data: bool) -> serde_json::Value {
        let pts_json = |pts: &[(f32, f32)]| -> Vec<serde_json::Value> {
            pts.iter()
                .map(|&(x, y)| serde_json::json!({ "x": x, "y": y }))
                .collect()
        };

        let mut mixer_map = serde_json::Map::new();
        for (i, &band) in HSL_BAND_NAMES.iter().enumerate() {
            mixer_map.insert(
                band.to_string(),
                serde_json::json!({
                    "hue": self.hsl[i][0],
                    "sat": self.hsl[i][1],
                    "lum": self.hsl[i][2],
                }),
            );
        }

        let mut bw_mix_map = serde_json::Map::new();
        for (i, &band) in HSL_BAND_NAMES.iter().enumerate() {
            bw_mix_map.insert(band.to_string(), serde_json::json!(self.bw_mix[i]));
        }

        let point_colors: Vec<serde_json::Value> = self
            .point_colors
            .iter()
            .filter(|p| p.enabled)
            .map(|p| {
                serde_json::json!({
                    "lum": (p.src_lum / 100.0).clamp(0.0, 1.0),
                    "chroma": (p.src_sat / 100.0 * 0.25).clamp(0.01, 0.37),
                    "hue": p.src_hue,
                    "hue_shift": p.hue_shift,
                    "sat_shift": p.sat_shift,
                    "lum_shift": p.lum_shift,
                    "variance": 0.0,
                    "range": p.range,
                    "hue_range": 50.0,
                    "sat_range": 50.0,
                    "lum_range": 50.0,
                })
            })
            .collect();

        let masks_json: Vec<serde_json::Value> = self
            .masks
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                let shape = match m.shape_kind {
                    MaskToolKind::Linear => serde_json::json!({
                        "kind": "linear",
                        "start": { "x": m.linear[0], "y": m.linear[1] },
                        "end": { "x": m.linear[2], "y": m.linear[3] },
                    }),
                    MaskToolKind::Radial => serde_json::json!({
                        "kind": "radial",
                        "center": { "x": m.radial[0], "y": m.radial[1] },
                        "rx": m.radial[2],
                        "ry": m.radial[3],
                        "angle": 0.0,
                        "feather": m.feather,
                        "invert": false,
                    }),
                    MaskToolKind::Brush => {
                        let strokes: Vec<serde_json::Value> = m
                            .strokes
                            .iter()
                            .filter(|s| !s.is_empty())
                            .map(|pts| {
                                let pts_v: Vec<serde_json::Value> = pts
                                    .iter()
                                    .map(|p| serde_json::json!({ "x": p[0], "y": p[1] }))
                                    .collect();
                                serde_json::json!({
                                    "points": pts_v,
                                    "size": 0.04,
                                    "feather": m.feather,
                                    "flow": 100.0,
                                    "density": 100.0,
                                    "erase": false,
                                    "auto_mask": false,
                                })
                            })
                            .collect();
                        serde_json::json!({
                            "kind": "brush",
                            "strokes": strokes,
                        })
                    }
                    MaskToolKind::Luminance => serde_json::json!({
                        "kind": "luminance_range",
                        "min": m.range_min,
                        "max": m.range_max,
                        "feather": m.feather.clamp(0.0, 100.0),
                    }),
                    MaskToolKind::Color => serde_json::json!({
                        "kind": "color_range",
                        "hue": m.range_hue,
                        "tolerance": m.range_tolerance,
                        "feather": m.feather.clamp(0.0, 100.0),
                    }),
                    MaskToolKind::Subject => serde_json::json!({ "kind": "ai_subject" }),
                    MaskToolKind::Sky => serde_json::json!({ "kind": "ai_sky" }),
                    MaskToolKind::Background => serde_json::json!({ "kind": "ai_background" }),
                };
                serde_json::json!({
                    "id": idx as u32 + 1,
                    "name": m.name,
                    "visible": m.visible,
                    "invert": m.inverted,
                    "components": [{
                        "op": "add",
                        "invert": false,
                        "shape": shape,
                    }],
                    "adjust": {
                        "temp": m.temp,
                        "tint": m.tint,
                        "exposure": m.exposure,
                        "contrast": m.contrast,
                        "highlights": m.highlights,
                        "shadows": m.shadows,
                        "clarity": m.clarity,
                        "dehaze": m.dehaze,
                        "saturation": m.saturation,
                        "amount": 100.0,
                    },
                    "refine": 0.0,
                })
            })
            .collect();

        let spots_json: Vec<serde_json::Value> = self
            .spots
            .iter()
            .map(|sp| {
                serde_json::json!({
                    "mode": sp.mode,
                    "points": [{ "x": sp.x, "y": sp.y }],
                    "size": sp.size,
                    "feather": sp.feather,
                    "opacity": sp.opacity,
                    "source_offset": serde_json::Value::Null,
                })
            })
            .collect();

        let (geometry_json, crop_json, orientation) = self.geometry_and_crop_json(apply_crop);

        let wb_mode = if self.wb_mode == "custom"
            || (self.temp - 6500.0).abs() > 1.0
            || self.tint.abs() > 0.1
        {
            "custom"
        } else {
            "asShot"
        };
        let canonical_bokeh = match self.lens_blur_bokeh_shape.as_str() {
            "blade5" | "pentagon" => "pentagon",
            "cateye" | "catseye" => "catseye",
            "bubble" => "bubble",
            "ring" => "ring",
            _ => "circle",
        };
        let mut root = serde_json::json!({
            "version": 1,
            "process": 2,
            "treatment": if self.bw { "bw" } else { "color" },
            "hdr": {
                "enabled": self.hdr,
                "max_ev": self.hdr_max_boost
            },
            "wb": {
                "mode": wb_mode,
                "temp": self.temp,
                "tint": self.tint
            },
            "light": {
                "exposure": self.exposure,
                "contrast": self.contrast,
                "highlights": self.highlights,
                "shadows": self.shadows,
                "whites": self.whites,
                "blacks": self.blacks
            },
            "curve": {
                "highlights": self.curve_highlights,
                "lights": self.curve_lights,
                "darks": self.curve_darks,
                "shadows": self.curve_shadows,
                "split_shadows": 25.0,
                "split_mid": 50.0,
                "split_highlights": 75.0,
                "master": pts_json(&self.curve_rgb),
                "red": pts_json(&self.curve_r),
                "green": pts_json(&self.curve_g),
                "blue": pts_json(&self.curve_b),
                "refine_saturation": 100.0
            },
            "color": {
                "vibrance": self.vibrance,
                "saturation": self.saturation
            },
            "mixer": mixer_map,
            "bw_mix": bw_mix_map,
            "point_colors": point_colors,
            "grading": {
                "shadows": { "hue": self.cg_shadows.hue, "sat": self.cg_shadows.sat, "lum": self.cg_shadows.lum },
                "midtones": { "hue": self.cg_midtones.hue, "sat": self.cg_midtones.sat, "lum": self.cg_midtones.lum },
                "highlights": { "hue": self.cg_highlights.hue, "sat": self.cg_highlights.sat, "lum": self.cg_highlights.lum },
                "global": { "hue": self.cg_global.hue, "sat": self.cg_global.sat, "lum": self.cg_global.lum },
                "blending": self.cg_blending,
                "balance": self.cg_balance
            },
            "effects": {
                "texture": self.texture,
                "clarity": self.clarity,
                "dehaze": self.dehaze
            },
            "lens_blur": {
                "enabled": self.lens_blur_enabled,
                "amount": self.lens_blur_amount,
                "bokeh_shape": canonical_bokeh,
                "bokeh_boost": self.lens_blur_bokeh_boost,
                "focal_distance": (self.lens_blur_focus_x * 0.5 + self.lens_blur_focus_y * 0.5).clamp(0.05, 0.95),
                "focal_range": self.lens_blur_focal_range,
                "focus_x": self.lens_blur_focus_x,
                "focus_y": self.lens_blur_focus_y,
                "ai_focus": self.lens_blur_ai_focus
            },
            "vignette": {
                "amount": self.vignette,
                "midpoint": self.vignette_midpoint,
                "roundness": self.vignette_roundness,
                "feather": self.vignette_feather,
                "highlights": self.vignette_highlights,
                "style": self.vignette_style
            },
            "grain": {
                "amount": self.grain_amount,
                "size": self.grain_size,
                "roughness": self.grain_roughness,
                "seed": self.grain_seed
            },
            "detail": {
                "sharpen_amount": self.sharpening,
                "sharpen_radius": self.sharpen_radius,
                "sharpen_detail": self.sharpen_detail,
                "sharpen_masking": self.sharpen_masking,
                "nr_luminance": self.noise_reduction,
                "nr_detail": self.nr_detail,
                "nr_contrast": self.nr_contrast,
                "nr_color": self.nr_color,
                "nr_color_detail": self.nr_color_detail,
                "nr_color_smoothness": self.nr_color_smooth,
                "remove_hot_pixels": self.remove_hot_pixels
            },
            "optics": {
                "remove_ca": self.remove_ca,
                "lens_profile": self.lens_profile,
                "profile_distortion": self.profile_distortion,
                "profile_vignetting": self.profile_vignetting,
                "defringe_purple_amount": self.defringe_purple,
                "defringe_green_amount": self.defringe_green,
                "distortion": self.lens_distortion,
                "vignetting": self.lens_vignetting,
                "vignetting_midpoint": 50.0,
                "ca_red": 0.0,
                "ca_blue": 0.0
            },
            "geometry": geometry_json,
            "calibration": {
                "shadows_tint": self.cal_shadow_tint,
                "red_hue": self.cal_red_hue,
                "red_sat": self.cal_red_sat,
                "green_hue": self.cal_green_hue,
                "green_sat": self.cal_green_sat,
                "blue_hue": self.cal_blue_hue,
                "blue_sat": self.cal_blue_sat
            },
            "masks": masks_json,
            "spots": spots_json,
            "crop": crop_json,
            "orientation": orientation
        });

        if include_lut_data {
            if let Some(ref cube) = self.custom_cube {
                root.as_object_mut().map(|m| {
                    m.insert(
                        "lut".to_string(),
                        serde_json::json!({
                            "id": "custom",
                            "strength": self.lut_strength,
                            "size": cube.size,
                            "domain_min": cube.domain_min,
                            "domain_max": cube.domain_max,
                            "data": cube.table,
                        }),
                    )
                });
            } else if let Some(ref lid) = self.lut_id {
                root.as_object_mut().map(|m| {
                    m.insert(
                        "lut".to_string(),
                        serde_json::json!({
                            "id": lid,
                            "strength": self.lut_strength,
                        }),
                    )
                });
            }
        } else if let Some(ref lid) = self.lut_id {
            root.as_object_mut().map(|m| {
                m.insert(
                    "lut".to_string(),
                    serde_json::json!({
                        "id": lid,
                        "strength": self.lut_strength,
                    }),
                )
            });
        }
        root
    }

    pub fn from_lightcraft_json(val: &serde_json::Value) -> Self {
        let mut s = Self::default();
        let num = |section: &str, key: &str, fallback: f32| -> f32 {
            val.get(section)
                .and_then(|o| o.get(key))
                .and_then(|v| v.as_f64())
                .map(|v| v as f32)
                .unwrap_or(fallback)
        };
        let flag = |section: &str, key: &str, fallback: bool| -> bool {
            val.get(section)
                .and_then(|o| o.get(key))
                .and_then(|v| v.as_bool())
                .unwrap_or(fallback)
        };
        let str_val = |section: &str, key: &str| -> Option<String> {
            val.get(section)
                .and_then(|o| o.get(key))
                .and_then(|v| v.as_str())
                .map(|v| v.to_string())
        };
        let parse_pts = |key: &str| -> Option<Vec<(f32, f32)>> {
            let arr = val.get("curve")?.get(key)?.as_array()?;
            if arr.len() < 2 {
                return None;
            }
            let mut pts: Vec<(f32, f32)> = arr
                .iter()
                .filter_map(|p| {
                    let x = p.get("x").and_then(|v| v.as_f64())? as f32;
                    let y = p.get("y").and_then(|v| v.as_f64())? as f32;
                    Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
                })
                .collect();
            if pts.len() < 2 {
                return None;
            }
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            Some(pts)
        };

        if let Some(t) = val.get("treatment").and_then(|v| v.as_str()) {
            s.bw = t.eq_ignore_ascii_case("bw");
        }
        if let Some(m) = str_val("wb", "mode") {
            s.wb_mode = m.clone();
            s.wb_preset = if m == "custom" {
                "Custom".to_string()
            } else {
                "As Shot".to_string()
            };
        }
        s.temp = num("wb", "temp", 6500.0).clamp(2000.0, 15000.0);
        s.tint = num("wb", "tint", 0.0).clamp(-150.0, 150.0);
        s.hdr = flag("hdr", "enabled", false);
        s.hdr_max_boost = num("hdr", "max_ev", num("hdr", "max_boost", 2.0)).clamp(1.0, 5.0);
        s.exposure = num("light", "exposure", 0.0).clamp(-5.0, 5.0);
        s.contrast = num("light", "contrast", 0.0).clamp(-100.0, 100.0);
        s.highlights = num("light", "highlights", 0.0).clamp(-100.0, 100.0);
        s.shadows = num("light", "shadows", 0.0).clamp(-100.0, 100.0);
        s.whites = num("light", "whites", 0.0).clamp(-100.0, 100.0);
        s.blacks = num("light", "blacks", 0.0).clamp(-100.0, 100.0);

        s.curve_highlights = num("curve", "highlights", 0.0).clamp(-100.0, 100.0);
        s.curve_lights = num("curve", "lights", 0.0).clamp(-100.0, 100.0);
        s.curve_darks = num("curve", "darks", 0.0).clamp(-100.0, 100.0);
        s.curve_shadows = num("curve", "shadows", 0.0).clamp(-100.0, 100.0);
        if let Some(p) = parse_pts("master") {
            s.curve_rgb = p;
        }
        if let Some(p) = parse_pts("red") {
            s.curve_r = p;
        }
        if let Some(p) = parse_pts("green") {
            s.curve_g = p;
        }
        if let Some(p) = parse_pts("blue") {
            s.curve_b = p;
        }

        s.vibrance = num("color", "vibrance", 0.0).clamp(-100.0, 100.0);
        s.saturation = num("color", "saturation", 0.0).clamp(-100.0, 100.0);
        if s.saturation <= -99.5 {
            s.bw = true;
        }
        if let Some(mixer) = val.get("mixer").and_then(|v| v.as_object()) {
            for (i, &band) in HSL_BAND_NAMES.iter().enumerate() {
                if let Some(b) = mixer.get(band).and_then(|v| v.as_object()) {
                    s.hsl[i][0] = b.get("hue").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    s.hsl[i][1] = b.get("sat").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    s.hsl[i][2] = b.get("lum").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                }
            }
        }
        if let Some(bw_mix) = val.get("bw_mix").and_then(|v| v.as_object()) {
            for (i, &band) in HSL_BAND_NAMES.iter().enumerate() {
                s.bw_mix[i] = bw_mix.get(band).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            }
        }
        if let Some(pcs) = val
            .get("point_colors")
            .or_else(|| val.get("point_color"))
            .and_then(|v| v.as_array())
        {
            for (idx, p) in pcs.iter().enumerate() {
                s.point_colors.push(PointColorTarget {
                    id: p
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| format!("pc-{}", idx + 1)),
                    name: p
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| format!("Sample {}", idx + 1)),
                    enabled: p.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
                    src_hue: p
                        .get("hue")
                        .or_else(|| p.get("src_hue"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0) as f32,
                    src_sat: p
                        .get("chroma")
                        .map(|v| v.as_f64().unwrap_or(0.1) as f32 / 0.25 * 100.0)
                        .unwrap_or_else(|| {
                            p.get("src_sat").and_then(|v| v.as_f64()).unwrap_or(65.0) as f32
                        }),
                    src_lum: p
                        .get("lum")
                        .map(|v| v.as_f64().unwrap_or(0.5) as f32 * 100.0)
                        .unwrap_or_else(|| {
                            p.get("src_lum").and_then(|v| v.as_f64()).unwrap_or(50.0) as f32
                        }),
                    hue_shift: p.get("hue_shift").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    sat_shift: p.get("sat_shift").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    lum_shift: p.get("lum_shift").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    range: p.get("range").and_then(|v| v.as_f64()).unwrap_or(50.0) as f32,
                });
            }
        }
        if let Some(gr) = val.get("grading").and_then(|v| v.as_object()) {
            let parse_wheel = |k: &str| -> ColorWheelValue {
                gr.get(k)
                    .and_then(|w| w.as_object())
                    .map(|w| ColorWheelValue {
                        hue: w.get("hue").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                        sat: w.get("sat").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                        lum: w.get("lum").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    })
                    .unwrap_or_default()
            };
            s.cg_shadows = parse_wheel("shadows");
            s.cg_midtones = parse_wheel("midtones");
            s.cg_highlights = parse_wheel("highlights");
            s.cg_global = parse_wheel("global");
            s.cg_blending = num("grading", "blending", 50.0).clamp(0.0, 100.0);
            s.cg_balance = num("grading", "balance", 0.0).clamp(-100.0, 100.0);
        }

        s.clarity = num("effects", "clarity", num("color", "clarity", 0.0)).clamp(-100.0, 100.0);
        s.texture = num("effects", "texture", num("color", "texture", 0.0)).clamp(-100.0, 100.0);
        s.dehaze = num("effects", "dehaze", num("color", "dehaze", 0.0)).clamp(-100.0, 100.0);
        s.vignette = num("vignette", "amount", num("effects", "vignette_amount", 0.0)).clamp(-100.0, 100.0);
        s.vignette_midpoint = num("vignette", "midpoint", 50.0).clamp(0.0, 100.0);
        s.vignette_roundness = num("vignette", "roundness", 0.0).clamp(-100.0, 100.0);
        s.vignette_feather = num("vignette", "feather", 50.0).clamp(0.0, 100.0);
        s.vignette_highlights = num("vignette", "highlights", 0.0).clamp(0.0, 100.0);
        if let Some(vs) = str_val("vignette", "style") {
            s.vignette_style = vs;
        }
        s.grain_amount = num("grain", "amount", num("effects", "grain_amount", 0.0)).clamp(0.0, 100.0);
        s.grain_size = num("grain", "size", num("effects", "grain_size", 25.0)).clamp(0.0, 100.0);
        s.grain_roughness = num("grain", "roughness", 50.0).clamp(0.0, 100.0);
        if let Some(seed) = val.get("grain").and_then(|g| g.get("seed")).and_then(|v| v.as_u64()) {
            s.grain_seed = seed as u32;
        }

        s.sharpening = num("detail", "sharpen_amount", num("detail", "sharpening", 0.0)).clamp(0.0, 150.0);
        s.sharpen_radius = num("detail", "sharpen_radius", 1.0).clamp(0.5, 3.0);
        s.sharpen_detail = num("detail", "sharpen_detail", 25.0).clamp(0.0, 100.0);
        s.sharpen_masking = num("detail", "sharpen_masking", 0.0).clamp(0.0, 100.0);
        s.noise_reduction = num("detail", "nr_luminance", num("detail", "noise_reduction", 0.0)).clamp(0.0, 100.0);
        s.nr_detail = num("detail", "nr_detail", 50.0).clamp(0.0, 100.0);
        s.nr_contrast = num("detail", "nr_contrast", 0.0).clamp(0.0, 100.0);
        s.nr_color = num("detail", "nr_color", 0.0).clamp(0.0, 100.0);
        s.nr_color_detail = num("detail", "nr_color_detail", 50.0).clamp(0.0, 100.0);
        s.nr_color_smooth = num("detail", "nr_color_smoothness", 50.0).clamp(0.0, 100.0);
        s.remove_hot_pixels = flag("detail", "remove_hot_pixels", false);

        s.lens_profile = flag("optics", "lens_profile", false);
        s.profile_distortion = num("optics", "profile_distortion", 100.0).clamp(0.0, 200.0);
        s.profile_vignetting = num("optics", "profile_vignetting", 100.0).clamp(0.0, 200.0);
        s.remove_ca = flag("optics", "remove_ca", false);
        s.defringe_purple = num("optics", "defringe_purple_amount", 0.0).clamp(0.0, 20.0);
        s.defringe_green = num("optics", "defringe_green_amount", 0.0).clamp(0.0, 20.0);
        s.lens_distortion = num("optics", "distortion", 0.0).clamp(-100.0, 100.0);
        s.lens_vignetting = num("optics", "vignetting", 0.0).clamp(-100.0, 100.0);

        if let Some(up) = str_val("geometry", "upright") {
            s.upright_mode = up;
        }
        s.geom_vertical = num("geometry", "vertical", 0.0).clamp(-100.0, 100.0);
        s.geom_horizontal = num("geometry", "horizontal", 0.0).clamp(-100.0, 100.0);
        s.geom_rotate = num("geometry", "rotate", 0.0).clamp(-45.0, 45.0);
        s.geom_aspect = num("geometry", "aspect", 0.0).clamp(-100.0, 100.0);
        s.geom_scale = num("geometry", "scale", 100.0).clamp(50.0, 150.0);
        s.geom_offset_x = num("geometry", "offset_x", 0.0).clamp(-100.0, 100.0);
        s.geom_offset_y = num("geometry", "offset_y", 0.0).clamp(-100.0, 100.0);

        s.cal_shadow_tint = num("calibration", "shadows_tint", 0.0).clamp(-100.0, 100.0);
        s.cal_red_hue = num("calibration", "red_hue", 0.0).clamp(-100.0, 100.0);
        s.cal_red_sat = num("calibration", "red_sat", 0.0).clamp(-100.0, 100.0);
        s.cal_green_hue = num("calibration", "green_hue", 0.0).clamp(-100.0, 100.0);
        s.cal_green_sat = num("calibration", "green_sat", 0.0).clamp(-100.0, 100.0);
        s.cal_blue_hue = num("calibration", "blue_hue", 0.0).clamp(-100.0, 100.0);
        s.cal_blue_sat = num("calibration", "blue_sat", 0.0).clamp(-100.0, 100.0);

        s.lens_blur_enabled = flag("lens_blur", "enabled", false);
        s.lens_blur_amount = num("lens_blur", "amount", 35.0).clamp(0.0, 100.0);
        s.lens_blur_bokeh_boost = num("lens_blur", "bokeh_boost", 25.0).clamp(0.0, 100.0);
        s.lens_blur_focal_range = num("lens_blur", "focal_range", 30.0).clamp(0.0, 100.0);
        s.lens_blur_focus_x = num("lens_blur", "focus_x", 0.5).clamp(0.02, 0.98);
        s.lens_blur_focus_y = num("lens_blur", "focus_y", 0.45).clamp(0.02, 0.98);
        s.lens_blur_ai_focus = flag("lens_blur", "ai_focus", true);
        if let Some(bs) = str_val("lens_blur", "bokeh_shape") {
            s.lens_blur_bokeh_shape = match bs.as_str() {
                "blade5" | "pentagon" => "pentagon".to_string(),
                "cateye" | "catseye" => "catseye".to_string(),
                _ => bs,
            };
        }

        if let Some(crop) = val.get("crop") {
            s.flip_h = crop.get("flip_h").and_then(|v| v.as_bool()).unwrap_or(false);
            s.flip_v = crop.get("flip_v").and_then(|v| v.as_bool()).unwrap_or(false);
            if let Some(asp) = crop.get("aspect").and_then(|v| v.as_str()) {
                if !asp.is_empty() {
                    s.crop_aspect = asp.to_string();
                }
            }
            if let Some(g) = crop.get("geometry") {
                s.straighten = g.get("angle").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                if let Some(r) = g.get("rect") {
                    let x0 = r.get("x0").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let y0 = r.get("y0").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    let x1 = r.get("x1").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                    let y1 = r.get("y1").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                    s.crop_rect = [x0.clamp(0.0, 0.92), y0.clamp(0.0, 0.92), x1.clamp(x0 + 0.08, 1.0), y1.clamp(y0 + 0.08, 1.0)];
                }
            }
        }
        if let Some(ori) = val.get("orientation").and_then(|v| v.as_str()) {
            s.rotation_90 = match ori {
                "Rotate90" => 90,
                "Rotate180" => 180,
                "Rotate270" => 270,
                _ => 0,
            };
        }

        if let Some(ms) = val.get("masks").and_then(|v| v.as_array()) {
            for (idx, m) in ms.iter().enumerate() {
                let mut ui = MaskLayerUi::new("Linear", idx + 1);
                if let Some(n) = m.get("name").and_then(|v| v.as_str()) {
                    ui.name = n.to_string();
                }
                ui.visible = m.get("visible").and_then(|v| v.as_bool()).unwrap_or(true);
                ui.inverted = m.get("invert").and_then(|v| v.as_bool()).unwrap_or(false);
                if let Some(adj) = m.get("adjust") {
                    ui.exposure = adj.get("exposure").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.contrast = adj.get("contrast").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.highlights = adj.get("highlights").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.shadows = adj.get("shadows").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.clarity = adj.get("clarity").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.dehaze = adj.get("dehaze").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.saturation = adj.get("saturation").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.temp = adj.get("temp").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                    ui.tint = adj.get("tint").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                }
                if let Some(comp) = m.get("components").and_then(|c| c.as_array()).and_then(|a| a.first()) {
                    if let Some(shape) = comp.get("shape") {
                        match shape.get("kind").and_then(|k| k.as_str()) {
                            Some("radial") => {
                                ui.kind = "Radial";
                                ui.shape_kind = MaskToolKind::Radial;
                                let cx = shape.get("center").and_then(|p| p.get("x")).and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
                                let cy = shape.get("center").and_then(|p| p.get("y")).and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
                                let rx = shape.get("rx").and_then(|v| v.as_f64()).unwrap_or(0.2) as f32;
                                let ry = shape.get("ry").and_then(|v| v.as_f64()).unwrap_or(0.2) as f32;
                                let fth = shape.get("feather").and_then(|v| v.as_f64()).unwrap_or(50.0) as f32;
                                ui.feather = fth;
                                ui.radial = [cx, cy, rx, ry, fth];
                            }
                            Some("brush") => {
                                ui.kind = "Brush";
                                ui.shape_kind = MaskToolKind::Brush;
                                if let Some(strokes) = shape.get("strokes").and_then(|v| v.as_array()) {
                                    for st in strokes {
                                        if let Some(pts) = st.get("points").and_then(|v| v.as_array()) {
                                            let vec_pts: Vec<[f32; 2]> = pts
                                                .iter()
                                                .filter_map(|p| {
                                                    let x = p.get("x").and_then(|v| v.as_f64())? as f32;
                                                    let y = p.get("y").and_then(|v| v.as_f64())? as f32;
                                                    Some([x, y])
                                                })
                                                .collect();
                                            if !vec_pts.is_empty() {
                                                ui.strokes.push(vec_pts);
                                            }
                                        }
                                    }
                                }
                            }
                            Some("luminance_range") => {
                                ui.kind = "Luminance";
                                ui.shape_kind = MaskToolKind::Luminance;
                                ui.range_min = shape.get("min").and_then(|v| v.as_f64()).unwrap_or(20.0) as f32;
                                ui.range_max = shape.get("max").and_then(|v| v.as_f64()).unwrap_or(80.0) as f32;
                                ui.feather = shape.get("feather").and_then(|v| v.as_f64()).unwrap_or(15.0) as f32;
                            }
                            Some("color_range") => {
                                ui.kind = "Color";
                                ui.shape_kind = MaskToolKind::Color;
                                ui.range_hue = shape.get("hue").and_then(|v| v.as_f64()).unwrap_or(210.0) as f32;
                                ui.range_tolerance = shape.get("tolerance").and_then(|v| v.as_f64()).unwrap_or(35.0) as f32;
                                ui.feather = shape.get("feather").and_then(|v| v.as_f64()).unwrap_or(15.0) as f32;
                            }
                            Some("ai_subject") => {
                                ui.kind = "Subject";
                                ui.shape_kind = MaskToolKind::Subject;
                            }
                            Some("ai_sky") => {
                                ui.kind = "Sky";
                                ui.shape_kind = MaskToolKind::Sky;
                            }
                            Some("ai_background") => {
                                ui.kind = "Background";
                                ui.shape_kind = MaskToolKind::Background;
                            }
                            _ => {
                                ui.kind = "Linear";
                                ui.shape_kind = MaskToolKind::Linear;
                                let sx = shape.get("start").and_then(|p| p.get("x")).and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
                                let sy = shape.get("start").and_then(|p| p.get("y")).and_then(|v| v.as_f64()).unwrap_or(0.15) as f32;
                                let ex = shape.get("end").and_then(|p| p.get("x")).and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
                                let ey = shape.get("end").and_then(|p| p.get("y")).and_then(|v| v.as_f64()).unwrap_or(0.65) as f32;
                                ui.linear = [sx, sy, ex, ey];
                            }
                        }
                    }
                }
                s.masks.push(ui);
            }
        }

        if let Some(sps) = val.get("spots").and_then(|v| v.as_array()) {
            for (idx, sp) in sps.iter().enumerate() {
                let first_pt = sp.get("points").and_then(|v| v.as_array()).and_then(|a| a.first());
                let coords = first_pt
                    .and_then(|pt| {
                        Some((
                            pt.get("x").and_then(|v| v.as_f64())? as f32,
                            pt.get("y").and_then(|v| v.as_f64())? as f32,
                        ))
                    })
                    .or_else(|| {
                        Some((
                            sp.get("x").and_then(|v| v.as_f64())? as f32,
                            sp.get("y").and_then(|v| v.as_f64())? as f32,
                        ))
                    });
                if let Some((x, y)) = coords {
                    let mode_s = match sp.get("mode").and_then(|v| v.as_str()) {
                        Some("clone") => "clone",
                        Some("heal") => "heal",
                        _ => "remove",
                    };
                    let sz = sp
                        .get("size")
                        .or_else(|| sp.get("radius"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.025) as f32;
                    s.spots.push(HealSpotUi {
                        id: format!("spot-{}", idx + 1),
                        mode: mode_s,
                        x: x.clamp(0.01, 0.99),
                        y: y.clamp(0.01, 0.99),
                        size: sz,
                        feather: sp.get("feather").and_then(|v| v.as_f64()).unwrap_or(45.0) as f32,
                        opacity: sp.get("opacity").and_then(|v| v.as_f64()).unwrap_or(100.0) as f32,
                    });
                }
            }
        }

        if let Some(lid) = str_val("lut", "id") {
            s.lut_id = Some(lid);
            s.lut_strength = num("lut", "strength", 100.0).clamp(0.0, 100.0);
        }

        s
    }

    pub fn apply_recipe(&mut self, recipe: &FilmRecipePreset, strength_pct: f32) {
        let base = Self::from_lightcraft_json(&recipe.settings);
        let t = (strength_pct / 100.0).clamp(0.0, 1.0);
        self.temp = 6500.0 + (base.temp - 6500.0) * t;
        self.tint = base.tint * t;
        self.wb_mode = if (self.temp - 6500.0).abs() > 1.0 || self.tint.abs() > 0.1 {
            "custom".to_string()
        } else {
            "asShot".to_string()
        };
        self.wb_preset = if self.wb_mode == "custom" {
            "Custom".to_string()
        } else {
            "As Shot".to_string()
        };
        self.exposure = base.exposure * t;
        self.contrast = base.contrast * t;
        self.highlights = base.highlights * t;
        self.shadows = base.shadows * t;
        self.whites = base.whites * t;
        self.blacks = base.blacks * t;
        self.curve_highlights = base.curve_highlights * t;
        self.curve_lights = base.curve_lights * t;
        self.curve_darks = base.curve_darks * t;
        self.curve_shadows = base.curve_shadows * t;
        if base.curve_rgb.len() == 5 {
            self.curve_rgb = base
                .curve_rgb
                .iter()
                .map(|&(x, y)| (x, x + (y - x) * t))
                .collect();
        }
        self.vibrance = base.vibrance * t;
        self.saturation = base.saturation * t;
        self.bw = base.bw && t > 0.5;
        for i in 0..8 {
            for j in 0..3 {
                self.hsl[i][j] = base.hsl[i][j] * t;
            }
            self.bw_mix[i] = base.bw_mix[i] * t;
        }
        self.cg_shadows = ColorWheelValue {
            hue: base.cg_shadows.hue,
            sat: base.cg_shadows.sat * t,
            lum: base.cg_shadows.lum * t,
        };
        self.cg_midtones = ColorWheelValue {
            hue: base.cg_midtones.hue,
            sat: base.cg_midtones.sat * t,
            lum: base.cg_midtones.lum * t,
        };
        self.cg_highlights = ColorWheelValue {
            hue: base.cg_highlights.hue,
            sat: base.cg_highlights.sat * t,
            lum: base.cg_highlights.lum * t,
        };
        self.cg_global = ColorWheelValue {
            hue: base.cg_global.hue,
            sat: base.cg_global.sat * t,
            lum: base.cg_global.lum * t,
        };
        self.cal_shadow_tint = base.cal_shadow_tint * t;
        self.cal_red_hue = base.cal_red_hue * t;
        self.cal_red_sat = base.cal_red_sat * t;
        self.cal_green_hue = base.cal_green_hue * t;
        self.cal_green_sat = base.cal_green_sat * t;
        self.cal_blue_hue = base.cal_blue_hue * t;
        self.cal_blue_sat = base.cal_blue_sat * t;
        self.clarity = base.clarity * t;
        self.texture = base.texture * t;
        self.dehaze = base.dehaze * t;
        self.vignette = base.vignette * t;
        self.grain_amount = base.grain_amount * t;
        self.grain_size = if base.grain_size > 0.0 {
            base.grain_size
        } else {
            25.0
        };
        self.grain_roughness = base.grain_roughness;
        self.custom_cube = None;
        self.lut_id = base.lut_id.clone();
        if let Some(ref lid) = base.lut_id {
            self.lut_id = Some(lid.clone());
            self.lut_strength = (base.lut_strength * t).clamp(0.0, 100.0);
        } else {
            self.lut_strength = 100.0;
        }
        self.active_recipe_id = Some(recipe.id.to_string());
        self.recipe_strength = strength_pct;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderField {
    Temp,
    Tint,
    Exposure,
    Contrast,
    Highlights,
    Shadows,
    Whites,
    Blacks,
    Texture,
    Clarity,
    Dehaze,
    Vibrance,
    Saturation,
    CurveHighlights,
    CurveLights,
    CurveDarks,
    CurveShadows,
    CgBlending,
    CgBalance,
    LensBlurAmount,
    LensBlurBokehBoost,
    LensBlurFocalRange,
    Vignette,
    VignetteMidpoint,
    VignetteRoundness,
    VignetteFeather,
    VignetteHighlights,
    GrainAmount,
    GrainSize,
    GrainRoughness,
    GeomVertical,
    GeomHorizontal,
    GeomRotate,
    GeomAspect,
    GeomScale,
    GeomOffsetX,
    GeomOffsetY,
    Sharpening,
    SharpenRadius,
    SharpenDetail,
    SharpenMasking,
    NoiseReduction,
    NrDetail,
    NrContrast,
    NrColor,
    NrColorDetail,
    NrColorSmooth,
    ProfileDistortion,
    ProfileVignetting,
    DefringePurple,
    DefringeGreen,
    LensDistortion,
    LensVignetting,
    CalShadowTint,
    CalRedHue,
    CalRedSat,
    CalGreenHue,
    CalGreenSat,
    CalBlueHue,
    CalBlueSat,
    Straighten,
}

// ── Messages ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum Message {
    // Navigation & Theme
    SwitchRoom(Room),
    ToggleThemeMode,
    SetPalette(SurfacePalette),
    SetAccent(AccentChoice),
    ToggleDynamicPhotoAccent,
    SetWindowControlsMode(WindowControlsMode),
    OpenModal(Option<ActiveModal>),
    KeyPressed(iced::keyboard::Event, bool),
    TickSpring,

    // Photos Room & Detail Lightbox (+ Multi-Select & Burst Stacks)
    SearchChanged(String),
    ToggleFilterPopover,
    CloseFilterPopover,
    SetViewMode(GalleryViewMode),
    SetCullFilter(CullFilter),
    SetSortField(LibrarySortField),
    ToggleEditedOnly,
    ToggleStackBursts,
    ToggleBurstExpand(u64),
    TogglePhotoSelect(u64),
    SelectAllVisible,
    ClearSelection,
    BatchRate(u8),
    BatchFlag(String),
    BatchAddToAlbum(u64),
    BatchSoftDelete,
    SelectAlbum(Option<u64>),
    ResetFilters,
    HoverPhoto(Option<u64>),
    OpenDetail(u64),
    CloseDetail,
    StepDetail(i32),
    ToggleDetailFocusPeak,
    ToggleDetailAutoNext,
    CycleDetailZoom,
    DetailZoomWheel(f32),
    DetailResetPan,
    ToggleDetailInfo,
    DetailKeywordChanged(String),
    DetailAddKeyword,
    RemovePhotoKeyword(u64, String),
    AddPhotoToAlbum(u64, u64),
    OpenInDarkroom(u64),
    OpenInFrame(u64),
    OpenInExhibit(u64),
    SetPhotoRating(u64, u8),
    SetPhotoFlag(u64, String),
    ToggleFavorite(u64),
    SoftDeletePhoto(u64),

    // Library Management, Migration, LAN Sync & Walkthrough
    SetSettingsTab(usize),
    SetLibraryTab(usize),
    SetChronicleTab(usize),
    ImportFolderDialog,
    ImportSamplePlates,
    MigrateSqliteDialog,
    CreateAlbumInputChanged(String),
    CreateAlbumSubmit,
    ClearPreviewCache,
    ToggleLanSyncServer,
    PollLanSync,
    CopyLanPairingUri,
    ExportLanSyncBundle,
    ImportLanSyncBundle,
    OpenWelcomeTour,
    TourSetStep(usize),

    // Darkroom
    SetDarkroomTab(DarkroomTab),
    ToggleAccordion(DarkroomAccordion),
    SetCompareMode(CompareMode),
    SetSplitPosition(f32),
    ZoomDelta(f32),
    ZoomReset,
    CommitDarkroomRender,
    ToggleBw(bool),
    ToggleHdr,
    AutoEnhance,
    CycleWbPreset,
    SetSlider(SliderField, f32),
    SetCurveChannel(CurveChannel),
    SetToneCurvePointXY(CurveChannel, usize, f32, f32),
    AddToneCurvePoint(CurveChannel, f32, f32),
    RemoveToneCurvePoint(CurveChannel, usize),
    ApplyCurvePreset(&'static str),
    ResetCurve,
    SetHslMode(HslChannelMode),
    SetHslBand(usize, f32),
    ResetHsl,
    SetBwMixBand(usize, f32),
    ResetBwMix,
    AddPointColorSwatch(&'static str, f32),
    SetPointColorShift(usize, u8, f32),
    RemovePointColor(usize),
    SetColorWheelHS(ColorWheelId, f32, f32),
    SetColorWheelLum(ColorWheelId, f32),
    ResetColorWheel(ColorWheelId),
    ResetColorGrading,
    SetBokehShape(&'static str),
    ToggleLensBlur,
    ToggleLensBlurAiFocus,
    ToggleLensBlurDepthMap,
    ToggleFocusPicking,
    SetLensBlurFocus(f32, f32),
    SetVignetteStyle(&'static str),
    RandomizeGrainSeed,
    SetUprightMode(&'static str),
    ToggleRemoveHotPixels,
    ToggleLensProfile,
    ToggleRemoveCa,
    ResetToneSection,
    ResetAllEdits,
    ApplyFilmRecipe(String),
    RecipeStrengthChanged(f32),
    SetDarkroomLut(LutPresetId),
    LoadCustomCubeLut,
    ClearCustomCubeLut,
    SetDarkroomSoftProof(SoftProofProfileId),
    OpenRecipeQrCard,
    SetRecipeTitle(String),
    CopyRecipeJson,
    ExportRecipeQrPng,
    SetCropAspect(String),
    SetCropRect([f32; 4]),
    Rotate90(i32),
    FlipH,
    FlipV,
    AddMask(&'static str),
    SelectMask(usize),
    SetMaskTool(MaskToolKind),
    SetMaskSlider(u8, f32),
    ToggleMaskOverlay,
    ToggleMaskVisible(usize),
    ToggleMaskInvert(usize),
    RemoveMask(usize),
    UpdateMaskLinear([f32; 4]),
    UpdateMaskRadial([f32; 5]),
    AppendMaskBrushPoint(f32, f32, bool),
    ToggleHealActive,
    SetHealCloneMode(bool),
    SetHealBrush(f32),
    SetHealFeather(f32),
    SetHealOpacity(f32),
    PlaceHealSpot(f32, f32),
    SelectHealSpot(Option<usize>),
    RemoveHealSpot(usize),
    AddVirtualCopy,
    ActivateVirtualCopy(usize),
    CreateSnapshot,
    ApplySnapshot(usize),
    RestoreHistory(usize),
    CopyEdits,
    PasteEdits,
    SyncEditsToLibrary,
    OpenBatchSyncModal,
    ToggleBatchSyncFlag(u8),
    ApplyBatchSync,
    SaveDarkroomEdits,
    UndoCatalog,
    RedoCatalog,
    ToggleShadowClip,
    ToggleHighlightClip,
    WriteXmpSidecar,

    // Export Dialog
    SetExportFormat(ExportFormatChoice),
    SetExportQuality(u8),
    SetExportLongEdge(u32),
    SetExportColorSpace(String),
    ToggleExportPreserveHdr,
    ToggleExportWriteXmp,
    RunExportDialog,

    // Frame Atelier (+ Print Lab Soft Proofing)
    SetFrameTab(FrameTab),
    SelectFramePhoto(u64),
    SelectFrameTemplate(FrameTemplateId),
    SelectFrameAspect(FrameAspectPreset),
    SetFramePaperStock(String, String),
    SetFrameBorderWidth(f32),
    SetFrameBottomChin(f32),
    SetFrameCornerRadius(f32),
    SetFrameInnerBorder(f32),
    SetFrameShadow(f32),
    SetFrameGrain(f32),
    SetFrameSoftProof(SoftProofProfileId),
    ToggleFrameGamutWarning,
    SetFramePrintSize(PrintSizeId),
    ToggleFrameBleed,
    ToggleFrameExif,
    ToggleFrameLogo,
    ToggleFrameDate,
    ToggleFrameCamera,
    ToggleFrameLens,
    ToggleFrameExposure,
    ToggleFrameFilmStock,
    FrameCaptionChanged(String),
    FrameWatermarkChanged(String),
    SaveFramePreset,
    ApplyFramePreset(String),
    DeleteFramePreset(String),
    ExportFramedPrint(bool),
    ExportFramedPrintTiff16,
    BatchFrameExport,

    // Boards
    SelectBoardTemplate(StoryboardTemplateId),
    SelectBoardSlot(usize),
    SelectBoardSlotAtNorm(f32, f32),
    AssignPhotoToActiveSlot(u64),
    SwapBoardSlots,
    ResetBoardSlotTransform,
    SetBoardSlotZoom(f32),
    SetBoardSlotPanX(f32),
    SetBoardSlotPanY(f32),
    BoardSlotPanDelta(f32, f32),
    BoardTitleChanged(String),
    BoardSubtitleChanged(String),
    ToggleBoardHeader,
    ToggleBoardNumbers,
    SetBoardPaper(String, String),
    SetBoardMargin(f32),
    SetBoardGap(f32),
    SetBoardCornerRadius(f32),
    ShuffleBoardPhotos,
    ExportBoardPng,
    ExportCarouselSlides,

    // Exhibit
    SetExhibitMood(ExhibitionMood),
    ToggleExhibitWallSync,
    ExportExhibitMonograph,
    ExhibitStep(i32),
    ExhibitJump(usize),
    ToggleAutoWalk,
    AutoWalkTick,

    // Command Palette & Toast
    CommandQueryChanged(String),
    DismissToast,
    BgTaskFinished(Result<String, String>),
}

// ── Main Application State ────────────────────────────────────────────────────

pub struct AppState {
    pub core: GalleriaCore,
    pub library_dir: PathBuf,
    pub cache_dir: PathBuf,

    // Theme & Shell
    pub catalog_fallback_warning: Option<String>,
    pub room: Room,
    pub theme_mode: ThemeMode,
    pub surface_palette: SurfacePalette,
    pub accent: AccentChoice,
    pub dynamic_photo_accent: bool,
    pub window_controls_mode: WindowControlsMode,
    pub modal: Option<ActiveModal>,
    pub settings_tab: usize,
    pub library_tab: usize,
    pub chronicle_tab: usize,
    pub tour_step: usize,
    pub tour_completed: bool,
    pub toast: Option<String>,
    pub spring_clock: Clock,
    pub zoom_spring: Spring<f32>,

    // LAN Sync Live UI State
    pub lan_sync_running: bool,
    pub lan_sync_pin: String,
    pub lan_sync_port: u16,
    pub lan_server: Option<ActiveLanServer>,

    // Photos Room & Detail Lightbox
    pub photos: Vec<PhotoSummary>,
    pub view_mode: GalleryViewMode,
    pub search_text: String,
    pub filter_popover_open: bool,
    pub cull_filter: CullFilter,
    pub sort_field: LibrarySortField,
    pub edited_only: bool,
    pub stack_bursts: bool,
    pub expanded_bursts: HashSet<u64>,
    pub selected_photo_ids: HashSet<u64>,
    pub selected_album_id: Option<u64>,
    pub hovered_photo_id: Option<u64>,
    pub detail_photo_id: Option<u64>,
    pub detail_focus_peak: bool,
    pub detail_focus_handle: Option<image::Handle>,
    pub detail_zoom: f32,
    pub detail_pan: [f32; 2],
    pub detail_show_info: bool,
    pub detail_auto_next: bool,
    pub detail_keyword_input: String,
    pub new_album_name: String,

    // Cached decoded handles & RGBA buffers
    pub thumb_handles: HashMap<u64, image::Handle>,
    pub expressive_thumbs: HashMap<u64, image::Handle>,
    pub wall_thumbs: HashMap<u64, image::Handle>,
    pub mosaic_thumbs: HashMap<u64, image::Handle>,
    pub square_thumbs: HashMap<u64, image::Handle>,
    pub strip_thumbs: HashMap<u64, image::Handle>,
    pub rgba_cache: HashMap<u64, RgbaBuffer>,
    pub thumb_lru_order: VecDeque<u64>,
    pub cached_dynamic_accent: Option<(u64, [u8; 3])>,

    // Darkroom
    pub active_photo_id: Option<u64>,
    pub darkroom_tab: DarkroomTab,
    pub compare_mode: CompareMode,
    pub split_ratio: f32,
    pub darkroom_zoom: f32,
    pub sliders: DevelopSliders,
    pub copied_sliders: Option<DevelopSliders>,
    pub batch_sync_flags: BatchSyncFlags,
    pub darkroom_orig_rgba: Option<RgbaBuffer>,
    pub darkroom_orig_geo_sig: Option<GeoSignature>,
    pub darkroom_dev_rgba: Option<RgbaBuffer>,
    pub darkroom_preview: Option<image::Handle>,
    pub darkroom_original: Option<image::Handle>,
    pub darkroom_split_preview: Option<image::Handle>,
    pub darkroom_histogram: Option<HistogramSnapshot>,
    pub show_shadow_clip: bool,
    pub show_highlight_clip: bool,
    pub open_accordions: [bool; 11],
    pub curve_channel: CurveChannel,
    pub hsl_mode: HslChannelMode,
    pub focus_picking: bool,
    pub lens_blur_depth_map: bool,
    pub darkroom_lut: LutPresetId,
    pub darkroom_soft_proof: SoftProofProfileId,
    pub film_recipes: Vec<FilmRecipePreset>,
    pub recipe_thumbs: HashMap<&'static str, image::Handle>,
    pub recipe_thumbs_photo_id: Option<u64>,
    pub recipe_card_title: String,
    pub active_mask_idx: usize,
    pub active_mask_tool: MaskToolKind,
    pub mask_overlay: bool,
    pub heal_active: bool,
    pub heal_clone_mode: bool,
    pub heal_brush_size: f32,
    pub heal_feather: f32,
    pub heal_opacity: f32,
    pub active_spot_idx: Option<usize>,
    pub snapshots: Vec<SnapshotItem>,
    pub history_log: Vec<HistoryEntry>,

    // Export Dialog
    pub export_format: ExportFormatChoice,
    pub export_quality: u8,
    pub export_long_edge: u32,
    pub export_color_space: String,
    pub export_preserve_hdr: bool,
    pub export_write_xmp: bool,

    // Frame Atelier (+ Print Soft Proofing Lab)
    pub frame_tab: FrameTab,
    pub frame_photo_id: Option<u64>,
    pub frame_recipe: FrameRecipe,
    pub frame_watermark_text: String,
    pub frame_soft_proof: SoftProofProfileId,
    pub frame_gamut_warning: bool,
    pub frame_oog_pct: f32,
    pub frame_print_size: PrintSizeId,
    pub frame_include_bleed: bool,
    pub frame_preview: Option<image::Handle>,

    // Boards
    pub board_config: BoardConfig,
    pub board_slot_ids: Vec<Option<u64>>,
    pub board_transforms: Vec<SlotTransform>,
    pub board_active_slot: usize,
    pub board_preview: Option<image::Handle>,

    // Exhibit
    pub exhibit_mood: ExhibitionMood,
    pub exhibit_wall_sync: bool,
    pub exhibit_ambient_rgb: [u8; 3],
    pub exhibit_index: usize,
    pub auto_walk: bool,

    // Command Palette
    pub command_query: String,
}

impl AppState {
    #[allow(dead_code)]
    pub fn boot() -> (Self, Task<Message>) {
        Self::boot_with(crate::harness::LaunchConfig::default())
    }

    pub fn boot_with(cfg: crate::harness::LaunchConfig) -> (Self, Task<Message>) {
        let base_data = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("galleria-expressive");
        let library_dir = cfg
            .library_dir
            .clone()
            .unwrap_or_else(|| base_data.join("library-v28"));
        let cache_dir = cfg
            .library_dir
            .as_ref()
            .map(|d| d.join(".cache"))
            .unwrap_or_else(|| {
                dirs::cache_dir()
                    .unwrap_or_else(|| base_data.clone())
                    .join("galleria-expressive")
            });

        let mut catalog_fallback_warning = None;
        let core = match GalleriaCore::open(&library_dir, &cache_dir) {
            Ok(c) => c,
            Err(open_err) => {
                catalog_fallback_warning = Some(format!(
                    "Catalog DB error ({open_err}); running in temporary memory mode"
                ));
                GalleriaCore::in_memory().expect("GalleriaCore in-memory fallback must succeed")
            }
        };
        let saved_prefs = core.domain.state().ui_preferences.clone();
        let persisted_view = match saved_prefs.view_mode.as_str() {
            "wall" => GalleryViewMode::Wall,
            "mosaic" => GalleryViewMode::Mosaic,
            "contact" => GalleryViewMode::ContactSheet,
            "list" => GalleryViewMode::List,
            _ => GalleryViewMode::Expressive,
        };
        let persisted_win_ctrl = match saved_prefs.window_controls.as_str() {
            "show" => WindowControlsMode::AlwaysShow,
            "hide" => WindowControlsMode::AlwaysHide,
            _ => WindowControlsMode::Auto,
        };

        let mut open_accordions = [false; 11];
        open_accordions[DarkroomAccordion::LightColor as usize] = true;

        let mut app = Self {
            core,
            library_dir,
            cache_dir,
            catalog_fallback_warning: catalog_fallback_warning.clone(),
            room: Room::Photos,
            theme_mode: cfg
                .theme_mode
                .unwrap_or_else(|| ThemeMode::from_pref(&saved_prefs.theme)),
            surface_palette: cfg
                .palette
                .unwrap_or_else(|| SurfacePalette::from_pref(&saved_prefs.palette)),
            accent: cfg
                .accent
                .unwrap_or_else(|| AccentChoice::from_pref(&saved_prefs.accent)),
            dynamic_photo_accent: saved_prefs.dynamic_photo_accent,
            window_controls_mode: persisted_win_ctrl,
            modal: None,
            settings_tab: 0,
            library_tab: 0,
            chronicle_tab: 0,
            tour_step: 0,
            tour_completed: saved_prefs.tour_completed,
            toast: None,
            spring_clock: Clock::new(),
            zoom_spring: Spring::new(1.0).spec(SpringSpec::default()),
            lan_sync_running: false,
            lan_sync_pin: "482917".to_string(),
            lan_sync_port: saved_prefs.lan_sync_port,
            lan_server: None,
            photos: Vec::new(),
            view_mode: cfg.view_mode.unwrap_or(persisted_view),
            search_text: String::new(),
            filter_popover_open: false,
            cull_filter: CullFilter::All,
            sort_field: LibrarySortField::CaptureDate,
            edited_only: false,
            stack_bursts: false,
            expanded_bursts: HashSet::new(),
            selected_photo_ids: HashSet::new(),
            selected_album_id: None,
            hovered_photo_id: None,
            detail_photo_id: None,
            detail_focus_peak: false,
            detail_focus_handle: None,
            detail_zoom: 1.0,
            detail_pan: [0.0, 0.0],
            detail_show_info: false,
            detail_auto_next: false,
            detail_keyword_input: String::new(),
            new_album_name: String::new(),
            thumb_handles: HashMap::new(),
            expressive_thumbs: HashMap::new(),
            wall_thumbs: HashMap::new(),
            mosaic_thumbs: HashMap::new(),
            square_thumbs: HashMap::new(),
            strip_thumbs: HashMap::new(),
            rgba_cache: HashMap::new(),
            thumb_lru_order: VecDeque::new(),
            cached_dynamic_accent: None,
            active_photo_id: None,
            darkroom_tab: DarkroomTab::Adjust,
            compare_mode: CompareMode::Single,
            split_ratio: 0.5,
            darkroom_zoom: 1.0,
            sliders: DevelopSliders::default(),
            copied_sliders: None,
            batch_sync_flags: BatchSyncFlags::default(),
            darkroom_orig_rgba: None,
            darkroom_orig_geo_sig: None,
            darkroom_dev_rgba: None,
            darkroom_preview: None,
            darkroom_original: None,
            darkroom_split_preview: None,
            darkroom_histogram: None,
            show_shadow_clip: false,
            show_highlight_clip: false,
            open_accordions,
            curve_channel: CurveChannel::Rgb,
            hsl_mode: HslChannelMode::Hue,
            focus_picking: false,
            lens_blur_depth_map: false,
            darkroom_lut: LutPresetId::None,
            darkroom_soft_proof: SoftProofProfileId::Off,
            film_recipes: builtin_film_recipes(),
            recipe_thumbs: HashMap::new(),
            recipe_thumbs_photo_id: None,
            recipe_card_title: String::from("Signature Grade"),
            active_mask_idx: 0,
            active_mask_tool: MaskToolKind::Linear,
            mask_overlay: true,
            heal_active: false,
            heal_clone_mode: false,
            heal_brush_size: 28.0,
            heal_feather: 40.0,
            heal_opacity: 100.0,
            active_spot_idx: None,
            snapshots: Vec::new(),
            history_log: vec![HistoryEntry {
                label: "Original Import".to_string(),
                timestamp: "00:00".to_string(),
                sliders: DevelopSliders::default(),
            }],
            export_format: ExportFormatChoice::Jpeg,
            export_quality: 92,
            export_long_edge: 0,
            export_color_space: "srgb".to_string(),
            export_preserve_hdr: true,
            export_write_xmp: false,
            frame_tab: FrameTab::Frames,
            frame_photo_id: None,
            frame_recipe: FrameRecipe::default(),
            frame_watermark_text: String::new(),
            frame_soft_proof: SoftProofProfileId::Off,
            frame_gamut_warning: false,
            frame_oog_pct: 0.0,
            frame_print_size: PrintSizeId::Original,
            frame_include_bleed: false,
            frame_preview: None,
            board_config: BoardConfig::default(),
            board_slot_ids: vec![None; 3],
            board_transforms: vec![SlotTransform::default(); 3],
            board_active_slot: 0,
            board_preview: None,
            exhibit_mood: ExhibitionMood::Daylight,
            exhibit_wall_sync: true,
            exhibit_ambient_rgb: [152, 136, 120],
            exhibit_index: 0,
            auto_walk: false,
            command_query: String::new(),
        };

        if let Some(first_recipe) = app.core.domain.state().frame_recipes.first() {
            app.frame_recipe = first_recipe.clone();
        }
        if let Some(first_board) = app.core.domain.state().boards.first() {
            app.board_config = first_board.config.clone();
            app.board_slot_ids = first_board.slot_photo_ids.clone();
            app.board_transforms = first_board.slot_transforms.clone();
        }
        if let Some(first_ex) = app.core.domain.state().exhibitions.first() {
            app.exhibit_mood = first_ex.mood;
        }

        if let Some(ref folder) = cfg.import_folder {
            let cancel = AtomicBool::new(false);
            let _ = app.core.catalog.import_folder(folder, &cancel, |_| {});
            app.core
                .domain
                .register_library_root(&folder.to_string_lossy());
            let _ = app.core.domain.save();
        }

        if app.core.catalog.stats().active_photos == 0 {
            let sample_dir = app.library_dir.join("sample-plates");
            if generate_sample_plates(&sample_dir).is_ok() {
                let cancel = AtomicBool::new(false);
                let _ = app.core.catalog.import_folder(&sample_dir, &cancel, |_| {});
                app.core
                    .domain
                    .register_library_root(&sample_dir.to_string_lossy());
                let _ = app.core.domain.save();
            }
        }

        app.refresh_photos();
        app.seed_initial_selections();

        if let Some(p) = app.photos.get(cfg.photo_index).cloned() {
            app.active_photo_id = Some(p.id);
            app.frame_photo_id = Some(p.id);
            app.exhibit_index = cfg.photo_index;
            app.refresh_exhibit_ambient();
        }

        if cfg.initial_room != Room::Photos {
            let _ = app.update(Message::SwitchRoom(cfg.initial_room));
        }
        if let Some(dt) = cfg.darkroom_tab {
            let _ = app.update(Message::SetDarkroomTab(dt));
        }
        if let Some(ft) = cfg.frame_tab {
            let _ = app.update(Message::SetFrameTab(ft));
        }
        if let Some(m) = cfg.initial_modal {
            app.modal = Some(m);
            if m == ActiveModal::Settings && cfg.verify_e2e_dir.is_none() && cfg.benchmark_out.is_none() {
                app.start_lan_server();
            }
        }
        if cfg.open_detail {
            if let Some(p) = app.photos.get(cfg.photo_index).cloned() {
                let _ = app.update(Message::OpenDetail(p.id));
                app.detail_show_info = true;
            }
        }
        app.refresh_dynamic_accent();
        if let Some(ref warn) = app.catalog_fallback_warning {
            app.toast = Some(warn.clone());
        }
        (app, Task::none())
    }

    fn dynamic_accent_target_id(&self) -> Option<u64> {
        if let Some(id) = self.detail_photo_id {
            return Some(id);
        }
        if self.room == Room::Exhibit {
            return self.photos.get(self.exhibit_index).map(|p| p.id);
        }
        None
    }

    fn sync_photo_lut_to_domain(&mut self) {
        let Some(photo) = self.active_photo().cloned() else {
            return;
        };
        let key = build_photo_sync_key(&photo.filename, Some(&photo.folder_rel));
        if let Some(ref cube) = self.sliders.custom_cube {
            self.core.domain.state_mut().photo_luts.remove(&key);
            self.core.domain.state_mut().photo_custom_luts.insert(
                key.clone(),
                SavedCustomLut {
                    title: cube.title.clone(),
                    size: cube.size,
                    domain_min: cube.domain_min,
                    domain_max: cube.domain_max,
                    table: cube.table.clone(),
                },
            );
            self.core
                .domain
                .state_mut()
                .photo_lut_strengths
                .insert(key, self.sliders.lut_strength);
        } else if let Some(lid) = self.darkroom_lut.core_id() {
            self.core.domain.state_mut().photo_custom_luts.remove(&key);
            self.core
                .domain
                .state_mut()
                .photo_luts
                .insert(key.clone(), lid.to_string());
            self.core
                .domain
                .state_mut()
                .photo_lut_strengths
                .insert(key, self.sliders.lut_strength);
        } else {
            self.core.domain.state_mut().photo_luts.remove(&key);
            self.core.domain.state_mut().photo_custom_luts.remove(&key);
            self.core.domain.state_mut().photo_lut_strengths.remove(&key);
        }
        let _ = self.core.domain.save();
    }

    fn apply_domain_lut_for_sync_key(&self, sync_key: &str, px: &mut [u8], develop: &serde_json::Value) {
        let dom = self.core.domain.state();
        let strength = dom
            .photo_lut_strengths
            .get(sync_key)
            .copied()
            .or_else(|| {
                develop
                    .get("lut")
                    .and_then(|l| l.get("strength"))
                    .and_then(|v| v.as_f64())
                    .map(|v| v as f32)
            })
            .unwrap_or(100.0)
            .clamp(0.0, 100.0);
        if let Some(saved) = dom.photo_custom_luts.get(sync_key) {
            let cube = CubeLut3d {
                title: saved.title.clone(),
                size: saved.size,
                domain_min: saved.domain_min,
                domain_max: saved.domain_max,
                table: saved.table.clone(),
            };
            apply_cube_lut_rgba(px, &cube, strength);
        } else if let Some(lid) = dom.photo_luts.get(sync_key) {
            apply_builtin_lut_rgba(px, LutPresetId::from_core_id(lid), strength);
        }
    }

    pub fn refresh_dynamic_accent(&mut self) {
        if !self.dynamic_photo_accent {
            self.cached_dynamic_accent = None;
            return;
        }
        let Some(id) = self.dynamic_accent_target_id() else {
            self.cached_dynamic_accent = None;
            return;
        };
        if self.cached_dynamic_accent.map(|(cid, _)| cid) == Some(id) {
            return;
        }
        if let Some(buf) = self.rgba_cache.get(&id) {
            self.cached_dynamic_accent = Some((id, sample_dominant_rgb(buf)));
        }
    }

    /// Encodes active Darkroom look into the compact `galleria://recipe/v1?...` URI parsed by Android.
    pub fn recipe_qr_uri(&self) -> String {
        use std::fmt::Write as _;
        let name_src = self.recipe_card_title.trim();
        let truncated_name: String = if name_src.is_empty() {
            "Custom Grade".to_string()
        } else {
            name_src.chars().take(36).collect()
        };
        let mut uri = format!("galleria://recipe/v1?n={}", url_encode_qr_param(&truncated_name));
        let s = &self.sliders;
        if s.bw {
            uri.push_str("&bw=1");
        }
        if (s.temp - 6500.0).abs() > 1.0 {
            let _ = write!(uri, "&t={:.0}", s.temp.round());
        }
        if s.tint.abs() > 0.5 {
            let _ = write!(uri, "&nt={:.0}", s.tint.round());
        }
        if s.exposure.abs() > 0.005 {
            let _ = write!(uri, "&e={:.2}", s.exposure);
        }
        if s.contrast.abs() > 0.5 {
            let _ = write!(uri, "&c={:.0}", s.contrast.round());
        }
        if s.highlights.abs() > 0.5 {
            let _ = write!(uri, "&h={:.0}", s.highlights.round());
        }
        if s.shadows.abs() > 0.5 {
            let _ = write!(uri, "&s={:.0}", s.shadows.round());
        }
        if s.whites.abs() > 0.5 {
            let _ = write!(uri, "&w={:.0}", s.whites.round());
        }
        if s.blacks.abs() > 0.5 {
            let _ = write!(uri, "&b={:.0}", s.blacks.round());
        }
        if s.vibrance.abs() > 0.5 {
            let _ = write!(uri, "&v={:.0}", s.vibrance.round());
        }
        if s.saturation.abs() > 0.5 {
            let _ = write!(uri, "&a={:.0}", s.saturation.round());
        }
        if s.texture.abs() > 0.5 {
            let _ = write!(uri, "&x={:.0}", s.texture.round());
        }
        if s.clarity.abs() > 0.5 {
            let _ = write!(uri, "&l={:.0}", s.clarity.round());
        }
        if s.dehaze.abs() > 0.5 {
            let _ = write!(uri, "&d={:.0}", s.dehaze.round());
        }
        if s.vignette.abs() > 0.5 {
            let _ = write!(uri, "&g={:.0}", s.vignette.round());
        }
        if s.grain_amount.abs() > 0.5 {
            let _ = write!(uri, "&r={:.0}", s.grain_amount.round());
        }
        if let Some(lid) = self.darkroom_lut.core_id() {
            let _ = write!(uri, "&lut={}", url_encode_qr_param(lid));
        }
        uri
    }

    pub fn tokens(&self) -> PaletteTokens {
        if self.room == Room::Darkroom {
            PaletteTokens::darkroom()
        } else {
            let base = PaletteTokens::resolve(self.theme_mode, self.surface_palette, self.accent);
            if self.dynamic_photo_accent {
                if let (Some(target_id), Some((cached_id, rgb))) =
                    (self.dynamic_accent_target_id(), self.cached_dynamic_accent)
                {
                    if target_id == cached_id {
                        return base.with_dynamic_accent(rgb);
                    }
                }
            }
            base
        }
    }

    pub fn persist_ui_prefs(&mut self) {
        let view_str = match self.view_mode {
            GalleryViewMode::Wall => "wall",
            GalleryViewMode::Mosaic => "mosaic",
            GalleryViewMode::ContactSheet => "contact",
            GalleryViewMode::List => "list",
            GalleryViewMode::Expressive => "expressive",
        };
        let win_str = match self.window_controls_mode {
            WindowControlsMode::AlwaysShow => "show",
            WindowControlsMode::AlwaysHide => "hide",
            WindowControlsMode::Auto => "auto",
        };
        self.core.domain.state_mut().ui_preferences = UiPreferences {
            theme: self.theme_mode.as_pref().to_string(),
            palette: self.surface_palette.as_pref().to_string(),
            accent: self.accent.as_pref().to_string(),
            dynamic_photo_accent: self.dynamic_photo_accent,
            window_controls: win_str.to_string(),
            view_mode: view_str.to_string(),
            tour_completed: self.tour_completed,
            lan_sync_port: self.lan_sync_port,
        };
        let _ = self.core.domain.save();
    }

    pub fn start_lan_server(&mut self) {
        let bundle =
            export_bundle(&self.core.catalog, &self.core.domain, "desktop", "Galleria Studio");
        let json = serde_json::to_string(&bundle).unwrap_or_else(|_| "{}".to_string());
        match ActiveLanServer::start(self.lan_sync_port, "Galleria Studio".into(), json) {
            Ok(srv) => {
                srv.set_media_inbox_dir(self.library_dir.join("mobile-uploads"));
                self.lan_sync_port = srv.port;
                self.lan_sync_pin = srv.pin.clone();
                self.lan_sync_running = true;
                self.lan_server = Some(srv);
            }
            Err(e) => {
                self.lan_sync_running = false;
                self.set_toast(format!("LAN server start error: {e}"));
            }
        }
    }

    pub fn lan_pairing_uri(&self) -> String {
        if let Some(ref srv) = self.lan_server {
            srv.pairing_uri()
        } else {
            format!(
                "galleria-sync://v1?peer=desktop&tok=galleria_offline_pair_tok&pin={}&port={}&name=Galleria%20Studio",
                self.lan_sync_pin.replace('-', ""),
                self.lan_sync_port
            )
        }
    }

    pub fn measure_storage_bytes(&self) -> (u64, u64) {
        fn dir_size(p: &Path) -> u64 {
            let mut total = 0u64;
            if let Ok(rd) = std::fs::read_dir(p) {
                for ent in rd.flatten() {
                    if let Ok(m) = ent.metadata() {
                        if m.is_file() {
                            total = total.saturating_add(m.len());
                        } else if m.is_dir() {
                            total = total.saturating_add(dir_size(&ent.path()));
                        }
                    }
                }
            }
            total
        }
        let lib_b = dir_size(&self.library_dir);
        let cache_b = dir_size(&self.cache_dir);
        (lib_b, cache_b)
    }

    pub fn build_frame_exif_line(&self, photo: &PhotoSummary) -> String {
        if !self.frame_recipe.show_exif {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        if self.frame_recipe.show_camera {
            if let Some(ref cam) = photo.camera {
                if !cam.trim().is_empty() {
                    parts.push(cam.trim().to_string());
                }
            }
        }
        if self.frame_recipe.show_lens {
            if let Some(ref lens) = photo.lens {
                if !lens.trim().is_empty() {
                    parts.push(lens.trim().to_string());
                }
            } else if let Some(fl) = photo.focal_mm {
                parts.push(format!("{fl:.0}mm"));
            }
        }
        if self.frame_recipe.show_exposure {
            let mut exp = Vec::new();
            if let Some(ap) = photo.aperture {
                exp.push(format!("f/{ap:.1}"));
            }
            if let Some(ref sh) = photo.shutter {
                if !sh.trim().is_empty() {
                    exp.push(sh.trim().to_string());
                }
            }
            if let Some(iso) = photo.iso {
                exp.push(format!("ISO {iso}"));
            }
            if !exp.is_empty() {
                parts.push(exp.join(" · "));
            }
        }
        if self.frame_recipe.show_date {
            if let Some(ref d) = photo.captured {
                let short = d.get(..10).unwrap_or(d.as_str());
                parts.push(short.to_string());
            }
        }
        if self.frame_recipe.show_film_stock {
            if let Some(ref lid) = self.sliders.active_recipe_id {
                parts.push(lid.to_uppercase());
            } else if let Some(lid) = self.darkroom_lut.core_id() {
                parts.push(lid.to_uppercase());
            }
        }
        if parts.is_empty() && !self.frame_recipe.custom_caption.trim().is_empty() {
            return self.frame_recipe.custom_caption.trim().to_string();
        }
        if !self.frame_recipe.custom_caption.trim().is_empty() {
            parts.insert(0, self.frame_recipe.custom_caption.trim().to_string());
        }
        parts.join("  ·  ")
    }

    pub fn compute_burst_groups(&self) -> Vec<BurstGroup> {
        let mut out: Vec<BurstGroup> = Vec::new();
        if !self.stack_bursts {
            for p in &self.photos {
                out.push(BurstGroup {
                    master_id: p.id,
                    member_ids: vec![p.id],
                });
            }
            return out;
        }
        let parse_ts = |s: &Option<String>| -> Option<i64> {
            let raw = s.as_deref()?;
            if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(raw) {
                return Some(dt.timestamp());
            }
            let normalized = raw.replacen(':', "-", 2).replacen(' ', "T", 1);
            if let Ok(ndt) = chrono::NaiveDateTime::parse_from_str(normalized.get(..19)?, "%Y-%m-%dT%H:%M:%S") {
                return Some(ndt.and_utc().timestamp());
            }
            None
        };
        let mut last_ts: Option<i64> = None;
        for p in &self.photos {
            let ts = parse_ts(&p.captured);
            let same_burst = match (ts, last_ts, out.last()) {
                (Some(t), Some(pt), Some(_)) => (t - pt).abs() <= 3,
                _ => false,
            };
            if same_burst {
                if let Some(grp) = out.last_mut() {
                    grp.member_ids.push(p.id);
                }
            } else {
                out.push(BurstGroup {
                    master_id: p.id,
                    member_ids: vec![p.id],
                });
            }
            last_ts = ts;
        }
        out
    }

    pub fn invalidate_thumbnail(&mut self, id: u64) {
        self.thumb_handles.remove(&id);
        self.expressive_thumbs.remove(&id);
        self.wall_thumbs.remove(&id);
        self.mosaic_thumbs.remove(&id);
        self.square_thumbs.remove(&id);
        self.strip_thumbs.remove(&id);
        self.rgba_cache.remove(&id);
        self.thumb_lru_order.retain(|&x| x != id);
        if self.cached_dynamic_accent.map(|(cid, _)| cid) == Some(id) {
            self.cached_dynamic_accent = None;
        }
    }

    fn evict_thumbnail_cache_if_needed(&mut self) {
        let protected: [Option<u64>; 4] = [
            self.active_photo_id,
            self.detail_photo_id,
            self.frame_photo_id,
            self.photos.get(self.exhibit_index).map(|p| p.id),
        ];
        let mut attempts = 0usize;
        let max_attempts = self.thumb_lru_order.len();
        while self.rgba_cache.len() >= MAX_CACHED_THUMB_PHOTOS && attempts < max_attempts {
            attempts += 1;
            let Some(oldest) = self.thumb_lru_order.pop_front() else {
                break;
            };
            if protected.iter().any(|p| *p == Some(oldest)) {
                self.thumb_lru_order.push_back(oldest);
                continue;
            }
            self.thumb_handles.remove(&oldest);
            self.expressive_thumbs.remove(&oldest);
            self.wall_thumbs.remove(&oldest);
            self.mosaic_thumbs.remove(&oldest);
            self.square_thumbs.remove(&oldest);
            self.strip_thumbs.remove(&oldest);
            self.rgba_cache.remove(&oldest);
        }
    }

    pub fn title(&self) -> String {
        match self.room {
            Room::Photos => format!("Galleria Expressive — Photos ({})", self.photos.len()),
            Room::Darkroom => {
                if let Some(p) = self.active_photo() {
                    format!("Galleria Darkroom — {}", p.filename)
                } else {
                    "Galleria Expressive — Darkroom".to_string()
                }
            }
            Room::Frame => "Galleria Expressive — Frame Atelier".to_string(),
            Room::Boards => "Galleria Expressive — Boards".to_string(),
            Room::Exhibit => "Galleria Expressive — Exhibit".to_string(),
        }
    }

    pub fn active_photo(&self) -> Option<&PhotoSummary> {
        self.active_photo_id
            .and_then(|id| self.photos.iter().find(|p| p.id == id))
            .or_else(|| self.photos.first())
    }

    pub fn frame_photo(&self) -> Option<&PhotoSummary> {
        self.frame_photo_id
            .and_then(|id| self.photos.iter().find(|p| p.id == id))
            .or_else(|| self.photos.first())
    }

    pub fn detail_photo(&self) -> Option<&PhotoSummary> {
        self.detail_photo_id
            .and_then(|id| self.photos.iter().find(|p| p.id == id))
    }

    pub fn chronicle_buckets(&self) -> Vec<ChronicleBucket> {
        self.core.catalog.chronicle_buckets()
    }

    pub fn gear_analytics(&self) -> GearAnalytics {
        self.core.catalog.gear_analytics()
    }

    pub fn geo_clusters(&self) -> Vec<GeoCluster> {
        self.core.catalog.geo_clusters()
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some(msg.into());
    }

    fn push_history(&mut self, label: impl Into<String>) {
        let ts = Utc::now().format("%H:%M:%S").to_string();
        let entry = HistoryEntry {
            label: label.into(),
            timestamp: ts,
            sliders: self.sliders.clone(),
        };
        if self.history_log.len() >= 24 {
            self.history_log.remove(1);
        }
        self.history_log.push(entry);
    }

    fn seed_initial_selections(&mut self) {
        if self.active_photo_id.is_none() {
            self.active_photo_id = self.photos.first().map(|p| p.id);
        }
        if self.frame_photo_id.is_none() {
            self.frame_photo_id = self.photos.first().map(|p| p.id);
        }
        let needed = self.board_config.template.meta().slot_count;
        if self.board_slot_ids.len() != needed {
            self.board_slot_ids = vec![None; needed];
            self.board_transforms = vec![SlotTransform::default(); needed];
        }
        if self.board_slot_ids.iter().all(|s| s.is_none()) {
            for (i, slot) in self.board_slot_ids.iter_mut().enumerate() {
                *slot = self.photos.get(i).map(|p| p.id);
            }
        }
        self.warm_visible_thumbnails(120);
        self.refresh_exhibit_ambient();
    }

    pub fn refresh_photos(&mut self) {
        self.refresh_photos_with_warm(32);
    }

    pub fn refresh_photos_with_warm(&mut self, warm_limit: usize) {
        let mut q = LibraryQuery::default();
        if !self.search_text.trim().is_empty() {
            q.text = Some(self.search_text.trim().to_string());
        }
        match self.cull_filter {
            CullFilter::All => {}
            CullFilter::Picked => q.flag = Some("pick".to_string()),
            CullFilter::FourPlus => q.min_rating = Some(4),
            CullFilter::Favorites => q.favorites_only = true,
            CullFilter::Rejected => q.flag = Some("reject".to_string()),
        }
        q.edited_only = self.edited_only;
        q.album_id = self.selected_album_id;

        let sort = LibrarySort {
            field: self.sort_field,
            ascending: matches!(self.sort_field, LibrarySortField::FileName),
        };
        self.photos = self.core.catalog.query_photos(&q, sort);
        if self.exhibit_index >= self.photos.len() {
            self.exhibit_index = 0;
        }
        self.warm_visible_thumbnails(warm_limit);
    }

    fn warm_visible_thumbnails(&mut self, limit: usize) {
        let ids: Vec<(u64, String)> = self
            .photos
            .iter()
            .take(limit)
            .filter(|p| !self.thumb_handles.contains_key(&p.id))
            .map(|p| (p.id, p.path.clone()))
            .collect();

        for (id, path) in ids {
            self.ensure_thumbnail(id, &path, 760);
        }
    }

    pub fn ensure_thumbnail(&mut self, id: u64, path: &str, max_edge: u32) {
        if self.thumb_handles.contains_key(&id)
            && self.expressive_thumbs.contains_key(&id)
            && self.wall_thumbs.contains_key(&id)
            && self.mosaic_thumbs.contains_key(&id)
            && self.square_thumbs.contains_key(&id)
            && self.strip_thumbs.contains_key(&id)
            && self.rgba_cache.contains_key(&id)
        {
            return;
        }
        // Render edited or LUT-graded photos via LightCraft pipeline so thumbnails show live looks
        let edited_raw_buf = if let Some(detail) = self.core.catalog.get_photo(id) {
            let sync_key = build_photo_sync_key(
                &detail.summary.filename,
                Some(&detail.summary.folder_rel),
            );
            let dom = self.core.domain.state();
            let has_dom_lut = dom.photo_luts.contains_key(&sync_key)
                || dom.photo_custom_luts.contains_key(&sync_key);
            if detail.summary.has_edits || has_dom_lut {
                let ticket = self.core.develop.next_ticket();
                if let Ok(Some(frame)) = self.core.develop.render_frame(
                    ticket,
                    path,
                    &detail.develop,
                    false,
                    max_edge.min(1024) as usize,
                    false,
                ) {
                    let mut px = (*frame.rgba).clone();
                    self.apply_domain_lut_for_sync_key(&sync_key, &mut px, &detail.develop);
                    Some(RgbaBuffer {
                        width: frame.width,
                        height: frame.height,
                        bytes: px,
                    })
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let raw_buf = if let Some(buf) = edited_raw_buf {
            buf
        } else if let Ok(frame) = self
            .core
            .thumbnails
            .get_or_generate(Path::new(path), max_edge, None)
        {
            RgbaBuffer {
                width: frame.width,
                height: frame.height,
                bytes: (*frame.rgba).clone(),
            }
        } else {
            return;
        };

        let handle = image::Handle::from_rgba(raw_buf.width, raw_buf.height, raw_buf.bytes.clone());
        let expr = cover_rounded_buffer(&raw_buf, 680, 420, 18.0);
        let wall = cover_rounded_buffer(&raw_buf, 600, 360, 14.0);
        let mosaic = cover_rounded_buffer(&raw_buf, 460, 360, 14.0);
        let sq = cover_rounded_buffer(&raw_buf, 112, 112, 22.0);
        let strip = cover_rounded_buffer(&raw_buf, 128, 92, 14.0);

        self.thumb_handles.insert(id, handle);
        self.expressive_thumbs.insert(
            id,
            image::Handle::from_rgba(expr.width, expr.height, expr.bytes),
        );
        self.wall_thumbs.insert(
            id,
            image::Handle::from_rgba(wall.width, wall.height, wall.bytes),
        );
        self.mosaic_thumbs.insert(
            id,
            image::Handle::from_rgba(mosaic.width, mosaic.height, mosaic.bytes),
        );
        self.square_thumbs.insert(
            id,
            image::Handle::from_rgba(sq.width, sq.height, sq.bytes),
        );
        self.strip_thumbs.insert(
            id,
            image::Handle::from_rgba(strip.width, strip.height, strip.bytes),
        );
        self.evict_thumbnail_cache_if_needed();
        self.thumb_lru_order.retain(|&x| x != id);
        self.thumb_lru_order.push_back(id);
        self.rgba_cache.insert(id, raw_buf);
        if self.dynamic_photo_accent && self.dynamic_accent_target_id() == Some(id) {
            self.refresh_dynamic_accent();
        }
    }

    fn refresh_exhibit_ambient(&mut self) {
        if let Some(p) = self.photos.get(self.exhibit_index).cloned() {
            self.ensure_thumbnail(p.id, &p.path, 960);
            if let Some(buf) = self.rgba_cache.get(&p.id) {
                self.exhibit_ambient_rgb = sample_dominant_rgb(buf);
            }
        }
        self.refresh_dynamic_accent();
    }

    fn rebuild_detail_focus_peak(&mut self) {
        if !self.detail_focus_peak {
            self.detail_focus_handle = None;
            return;
        }
        if let Some(id) = self.detail_photo_id {
            if let Some(buf) = self.rgba_cache.get(&id) {
                let peaked = apply_focus_peaking_rgba(buf);
                self.detail_focus_handle = Some(image::Handle::from_rgba(
                    peaked.width,
                    peaked.height,
                    peaked.bytes,
                ));
            }
        }
    }

    fn load_photo_into_darkroom(&mut self, photo_id: u64) {
        self.active_photo_id = Some(photo_id);
        self.detail_photo_id = None;
        self.room = Room::Darkroom;
        self.darkroom_zoom = 1.0;
        self.zoom_spring.to(1.0);
        self.compare_mode = CompareMode::Single;
        self.focus_picking = false;

        if let Some(detail) = self.core.catalog.get_photo(photo_id) {
            self.sliders = DevelopSliders::from_lightcraft_json(&detail.develop);
            let sync_key = build_photo_sync_key(
                &detail.summary.filename,
                Some(&detail.summary.folder_rel),
            );
            let dom_strength = self
                .core
                .domain
                .state()
                .photo_lut_strengths
                .get(&sync_key)
                .copied();
            if let Some(saved_cube) = self
                .core
                .domain
                .state()
                .photo_custom_luts
                .get(&sync_key)
                .cloned()
            {
                self.sliders.custom_cube = Some(CubeLut3d {
                    title: saved_cube.title,
                    size: saved_cube.size,
                    domain_min: saved_cube.domain_min,
                    domain_max: saved_cube.domain_max,
                    table: saved_cube.table,
                });
                self.sliders.lut_id = Some("custom".to_string());
                self.darkroom_lut = LutPresetId::None;
                if let Some(st) = dom_strength {
                    self.sliders.lut_strength = st.clamp(0.0, 100.0);
                }
            } else if let Some(lid) = self.core.domain.state().photo_luts.get(&sync_key) {
                self.darkroom_lut = LutPresetId::from_core_id(lid);
                self.sliders.lut_id = Some(lid.clone());
                self.sliders.custom_cube = None;
                if let Some(st) = dom_strength {
                    self.sliders.lut_strength = st.clamp(0.0, 100.0);
                }
            } else {
                self.darkroom_lut = self
                    .sliders
                    .lut_id
                    .as_deref()
                    .map(LutPresetId::from_core_id)
                    .unwrap_or(LutPresetId::None);
            }
            self.active_mask_idx = 0;
            self.active_spot_idx = None;
            self.history_log = vec![HistoryEntry {
                label: "Original Import".to_string(),
                timestamp: "Loaded".to_string(),
                sliders: self.sliders.clone(),
            }];
            let path = detail.summary.path.clone();
            let _ = self.core.develop.load_source(&path);
            let apply_crop = self.darkroom_tab != DarkroomTab::Crop;
            let geo_json = self.sliders.geometry_only_json(apply_crop);
            let geo_sig = self.sliders.geo_signature(apply_crop);
            let t0 = self.core.develop.next_ticket();
            if let Ok(Some(orig)) = self.core.develop.render_frame(
                t0,
                &path,
                &geo_json,
                false,
                1400,
                apply_crop,
            ) {
                let orig_buf = RgbaBuffer {
                    width: orig.width,
                    height: orig.height,
                    bytes: (*orig.rgba).clone(),
                };
                self.darkroom_orig_rgba = Some(orig_buf.clone());
                self.darkroom_orig_geo_sig = Some(geo_sig);
                let mut orig_bytes = orig_buf.bytes;
                let rad = (orig.width.min(orig.height) as f32 * 0.020).clamp(10.0, 24.0);
                round_rgba_corners_in_place(&mut orig_bytes, orig.width, orig.height, rad);
                self.darkroom_original = Some(image::Handle::from_rgba(
                    orig.width,
                    orig.height,
                    orig_bytes,
                ));
            }
            self.render_darkroom_frame(false);
            self.refresh_dynamic_accent();
            if self.darkroom_tab == DarkroomTab::Recipes {
                self.ensure_recipe_thumbnails();
            }
        }
    }

    fn ensure_recipe_thumbnails(&mut self) {
        let Some(photo) = self.active_photo().cloned() else {
            return;
        };
        if self.recipe_thumbs_photo_id == Some(photo.id) && self.recipe_thumbs.len() == self.film_recipes.len() {
            return;
        }
        self.recipe_thumbs.clear();
        let recipes = self.film_recipes.clone();
        for rec in &recipes {
            let ticket = self.core.develop.next_ticket();
            if let Ok(Some(frame)) = self.core.develop.render_frame(
                ticket,
                &photo.path,
                &rec.settings,
                true,
                180,
                false,
            ) {
                let buf = RgbaBuffer {
                    width: frame.width,
                    height: frame.height,
                    bytes: (*frame.rgba).clone(),
                };
                let cropped = cover_rounded_buffer(&buf, 168, 108, 10.0);
                self.recipe_thumbs.insert(
                    rec.id,
                    image::Handle::from_rgba(cropped.width, cropped.height, cropped.bytes),
                );
            }
        }
        self.recipe_thumbs_photo_id = Some(photo.id);
    }

    fn rebuild_split_preview(&mut self) {
        if let (Some(orig), Some(dev)) = (&self.darkroom_orig_rgba, &self.darkroom_dev_rgba) {
            let mut spliced = compose_split_preview(orig, dev, self.split_ratio);
            let rad = (spliced.width.min(spliced.height) as f32 * 0.020).clamp(10.0, 24.0);
            round_rgba_corners_in_place(&mut spliced.bytes, spliced.width, spliced.height, rad);
            self.darkroom_split_preview = Some(image::Handle::from_rgba(
                spliced.width,
                spliced.height,
                spliced.bytes,
            ));
        }
    }

    fn refresh_darkroom_display(&mut self) {
        let Some(ref dev) = self.darkroom_dev_rgba else {
            return;
        };
        let mut px = dev.bytes.clone();
        if self.lens_blur_depth_map && self.sliders.lens_blur_enabled {
            let fx = self.sliders.lens_blur_focus_x;
            let fy = self.sliders.lens_blur_focus_y;
            let w = dev.width as f32;
            let h = dev.height as f32;
            let range = (self.sliders.lens_blur_focal_range / 100.0).clamp(0.1, 0.9);
            for (idx, chunk) in px.chunks_exact_mut(4).enumerate() {
                let x = (idx % dev.width as usize) as f32 / w.max(1.0);
                let y = (idx / dev.width as usize) as f32 / h.max(1.0);
                let d = ((x - fx).hypot(y - fy) / range).clamp(0.0, 1.0);
                // Smooth warm-amber (in-focus) -> cool-cobalt (out-of-focus) tint overlay
                let hr = (1.0 - d) * 245.0 + d * 48.0;
                let hg = (1.0 - d) * 145.0 + d * 110.0;
                let hb = (1.0 - d) * 42.0 + d * 246.0;
                chunk[0] = (chunk[0] as f32 * 0.42 + hr * 0.58) as u8;
                chunk[1] = (chunk[1] as f32 * 0.42 + hg * 0.58) as u8;
                chunk[2] = (chunk[2] as f32 * 0.42 + hb * 0.58) as u8;
            }
        }
        apply_shadow_highlight_clip_rgba(&mut px, self.show_shadow_clip, self.show_highlight_clip);
        let rad = (dev.width.min(dev.height) as f32 * 0.020).clamp(10.0, 24.0);
        round_rgba_corners_in_place(&mut px, dev.width, dev.height, rad);
        self.darkroom_preview = Some(image::Handle::from_rgba(dev.width, dev.height, px));
        if self.compare_mode == CompareMode::Split {
            self.rebuild_split_preview();
        }
    }

    fn render_darkroom_frame(&mut self, draft: bool) {
        let Some(photo) = self.active_photo().cloned() else {
            return;
        };
        let apply_crop = self.darkroom_tab != DarkroomTab::Crop;
        let geo_sig = self.sliders.geo_signature(apply_crop);
        if self.darkroom_orig_geo_sig.as_ref() != Some(&geo_sig) || self.darkroom_orig_rgba.is_none() {
            let geo_json = self.sliders.geometry_only_json(apply_crop);
            let t0 = self.core.develop.next_ticket();
            if let Ok(Some(orig)) = self.core.develop.render_frame(
                t0,
                &photo.path,
                &geo_json,
                draft,
                if draft { 680 } else { 1400 },
                apply_crop,
            ) {
                let orig_buf = RgbaBuffer {
                    width: orig.width,
                    height: orig.height,
                    bytes: (*orig.rgba).clone(),
                };
                self.darkroom_orig_rgba = Some(orig_buf.clone());
                self.darkroom_orig_geo_sig = Some(geo_sig);
                let mut orig_bytes = orig_buf.bytes;
                let rad = (orig.width.min(orig.height) as f32 * 0.020).clamp(10.0, 24.0);
                round_rgba_corners_in_place(&mut orig_bytes, orig.width, orig.height, rad);
                self.darkroom_original = Some(image::Handle::from_rgba(
                    orig.width,
                    orig.height,
                    orig_bytes,
                ));
            }
        }
        let settings = self.sliders.to_lightcraft_json_for_render(apply_crop);
        let ticket = self.core.develop.next_ticket();
        let max_edge = if draft { 680 } else { 1400 };
        match self.core.develop.render_frame(
            ticket,
            &photo.path,
            &settings,
            draft,
            max_edge,
            true,
        ) {
            Ok(Some(frame)) => {
                self.darkroom_histogram = Some(frame.histogram);
                let mut px = (*frame.rgba).clone();
                if let Some(ref cube) = self.sliders.custom_cube {
                    apply_cube_lut_rgba(&mut px, cube, self.sliders.lut_strength);
                } else {
                    apply_builtin_lut_rgba(&mut px, self.darkroom_lut, self.sliders.lut_strength);
                }
                if self.darkroom_soft_proof != SoftProofProfileId::Off {
                    let _ = apply_soft_proof_rgba(&mut px, self.darkroom_soft_proof, false);
                }
                self.darkroom_dev_rgba = Some(RgbaBuffer {
                    width: frame.width,
                    height: frame.height,
                    bytes: px,
                });
                self.refresh_darkroom_display();
            }
            Ok(None) => {}
            Err(err) => {
                self.set_toast(format!("Render error: {err}"));
            }
        }
    }

    fn rebuild_frame_preview(&mut self) {
        let Some(photo) = self.frame_photo().cloned() else {
            self.frame_preview = None;
            return;
        };
        self.ensure_thumbnail(photo.id, &photo.path, 960);
        let exif_line = self.build_frame_exif_line(&photo);
        let wm_text = self.frame_watermark_text.clone();
        if let Some(src) = self.rgba_cache.get(&photo.id) {
            let mut work = src.clone();
            if self.frame_soft_proof != SoftProofProfileId::Off {
                self.frame_oog_pct = apply_soft_proof_rgba(
                    &mut work.bytes,
                    self.frame_soft_proof,
                    self.frame_gamut_warning,
                );
            } else {
                self.frame_oog_pct = 0.0;
            }
            let meta = FramePrintMeta {
                exif_line: &exif_line,
                watermark_text: &wm_text,
                film_badge: "",
                include_bleed: self.frame_include_bleed,
                crop_marks: self.frame_include_bleed,
            };
            let composed =
                compose_framed_print_preview_with_meta(&work, &self.frame_recipe, 860, &meta);
            self.frame_preview = Some(image::Handle::from_rgba(
                composed.width,
                composed.height,
                composed.bytes,
            ));
        }
        self.refresh_dynamic_accent();
    }

    fn rebuild_board_preview(&mut self) {
        let needed = self.board_config.template.meta().slot_count;
        self.board_slot_ids.resize(needed, None);
        self.board_transforms
            .resize(needed, SlotTransform::default());
        if self.board_active_slot >= needed {
            self.board_active_slot = 0;
        }

        let pairs: Vec<(u64, String)> = self
            .board_slot_ids
            .iter()
            .flatten()
            .filter_map(|id| {
                self.photos
                    .iter()
                    .find(|p| p.id == *id)
                    .map(|p| (p.id, p.path.clone()))
            })
            .collect();
        for (id, path) in pairs {
            self.ensure_thumbnail(id, &path, 800);
        }

        let refs: Vec<Option<&RgbaBuffer>> = self
            .board_slot_ids
            .iter()
            .map(|opt| opt.and_then(|id| self.rgba_cache.get(&id)))
            .collect();

        let composed = compose_board_image_preview(
            &self.board_config,
            &refs,
            &self.board_transforms,
            1040,
        );
        self.board_preview = Some(image::Handle::from_rgba(
            composed.width,
            composed.height,
            composed.bytes,
        ));
    }

    fn persist_board(&mut self) {
        let proj = BoardProject {
            id: "active-board".to_string(),
            config: self.board_config.clone(),
            slot_photo_ids: self.board_slot_ids.clone(),
            slot_transforms: self.board_transforms.clone(),
            updated_at: Utc::now().timestamp_millis(),
        };
        self.core.domain.upsert_board(proj);
        let _ = self.core.domain.save();
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SwitchRoom(room) => {
                self.room = room;
                self.filter_popover_open = false;
                self.detail_photo_id = None;
                match room {
                    Room::Darkroom => {
                        if let Some(id) = self
                            .active_photo_id
                            .or_else(|| self.photos.first().map(|p| p.id))
                        {
                            self.load_photo_into_darkroom(id);
                        }
                    }
                    Room::Frame => {
                        if self.frame_photo_id.is_none() {
                            self.frame_photo_id = self.photos.first().map(|p| p.id);
                        }
                        self.rebuild_frame_preview();
                    }
                    Room::Boards => {
                        self.rebuild_board_preview();
                    }
                    Room::Exhibit => {
                        self.refresh_exhibit_ambient();
                    }
                    Room::Photos => {
                        self.refresh_photos();
                    }
                }
                self.refresh_dynamic_accent();
            }
            Message::ToggleThemeMode => {
                self.theme_mode = match self.theme_mode {
                    ThemeMode::Light => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::Light,
                };
                self.persist_ui_prefs();
            }
            Message::SetPalette(p) => {
                self.surface_palette = p;
                self.persist_ui_prefs();
            }
            Message::SetAccent(a) => {
                self.accent = a;
                self.persist_ui_prefs();
            }
            Message::ToggleDynamicPhotoAccent => {
                self.dynamic_photo_accent = !self.dynamic_photo_accent;
                self.refresh_dynamic_accent();
                self.persist_ui_prefs();
                self.set_toast(if self.dynamic_photo_accent {
                    "Dynamic Photo Accent enabled"
                } else {
                    "Dynamic Photo Accent disabled"
                });
            }
            Message::SetWindowControlsMode(m) => {
                self.window_controls_mode = m;
                self.persist_ui_prefs();
            }
            Message::OpenModal(m) => {
                self.modal = m;
                self.filter_popover_open = false;
                if m == Some(ActiveModal::CommandPalette) {
                    self.command_query.clear();
                } else if m == Some(ActiveModal::Settings) && !self.lan_sync_running {
                    self.start_lan_server();
                }
            }
            Message::TickSpring => {
                let t = self.spring_clock.advance(Duration::from_millis(16));
                let _ = self.zoom_spring.advance(t);
                self.darkroom_zoom = (*self.zoom_spring).clamp(0.5, 4.0);
            }
            Message::KeyPressed(ev, is_ignored) => {
                self.handle_keyboard(ev, is_ignored);
            }

            // ── Photos Room & Detail Lightbox ────────────────────────────────
            Message::SearchChanged(txt) => {
                self.search_text = txt;
                self.refresh_photos_with_warm(8);
            }
            Message::ToggleFilterPopover => {
                self.filter_popover_open = !self.filter_popover_open;
            }
            Message::CloseFilterPopover => {
                self.filter_popover_open = false;
            }
            Message::SetViewMode(m) => {
                self.view_mode = m;
                self.persist_ui_prefs();
            }
            Message::SetCullFilter(f) => {
                self.cull_filter = f;
                self.refresh_photos();
            }
            Message::SetSortField(s) => {
                self.sort_field = s;
                self.refresh_photos();
            }
            Message::ToggleEditedOnly => {
                self.edited_only = !self.edited_only;
                self.refresh_photos();
            }
            Message::ToggleStackBursts => {
                self.stack_bursts = !self.stack_bursts;
                self.set_toast(if self.stack_bursts {
                    "Burst stacks grouped by 3s capture cadence"
                } else {
                    "Burst stacks expanded"
                });
            }
            Message::ToggleBurstExpand(master_id) => {
                if !self.expanded_bursts.remove(&master_id) {
                    self.expanded_bursts.insert(master_id);
                }
            }
            Message::TogglePhotoSelect(id) => {
                if !self.selected_photo_ids.remove(&id) {
                    self.selected_photo_ids.insert(id);
                }
            }
            Message::SelectAllVisible => {
                self.selected_photo_ids = self.photos.iter().map(|p| p.id).collect();
            }
            Message::ClearSelection => self.selected_photo_ids.clear(),
            Message::BatchRate(r) => {
                let ids: Vec<u64> = self.selected_photo_ids.iter().copied().collect();
                for id in &ids {
                    let _ = self.core.catalog.set_rating(*id, r);
                }
                self.refresh_photos();
                self.set_toast(format!("Rated {} photos ({r}★)", ids.len()));
            }
            Message::BatchFlag(flag_str) => {
                let flag = match flag_str.as_str() {
                    "pick" => Flag::Pick,
                    "reject" => Flag::Reject,
                    _ => Flag::None,
                };
                let ids: Vec<u64> = self.selected_photo_ids.iter().copied().collect();
                for id in &ids {
                    let _ = self.core.catalog.set_flag(*id, flag);
                }
                self.refresh_photos();
                self.set_toast(format!("Updated flag on {} photos", ids.len()));
            }
            Message::BatchAddToAlbum(aid) => {
                let ids: Vec<u64> = self.selected_photo_ids.iter().copied().collect();
                let _ = self.core.catalog.add_photos_to_album(aid, &ids);
                self.refresh_photos();
                self.set_toast(format!("Added {} photos to album", ids.len()));
            }
            Message::BatchSoftDelete => {
                let ids: Vec<u64> = self.selected_photo_ids.iter().copied().collect();
                let _ = self.core.catalog.soft_delete(&ids);
                self.selected_photo_ids.clear();
                self.refresh_photos();
                self.set_toast(format!("Archived {} photos (Ctrl+Z to undo)", ids.len()));
            }
            Message::SelectAlbum(aid) => {
                self.selected_album_id = aid;
                self.refresh_photos();
            }
            Message::ResetFilters => {
                self.search_text.clear();
                self.cull_filter = CullFilter::All;
                self.edited_only = false;
                self.selected_album_id = None;
                self.refresh_photos();
            }
            Message::HoverPhoto(opt) => self.hovered_photo_id = opt,
            Message::OpenDetail(id) => {
                self.detail_photo_id = Some(id);
                self.detail_zoom = 1.0;
                self.detail_pan = [0.0, 0.0];
                self.detail_focus_peak = false;
                self.detail_focus_handle = None;
                self.filter_popover_open = false;
                if let Some(p) = self.photos.iter().find(|p| p.id == id).cloned() {
                    self.ensure_thumbnail(p.id, &p.path, 1400);
                }
                self.refresh_dynamic_accent();
            }
            Message::CloseDetail => {
                self.detail_photo_id = None;
                self.detail_zoom = 1.0;
                self.detail_pan = [0.0, 0.0];
                self.detail_focus_peak = false;
                self.detail_focus_handle = None;
                self.refresh_dynamic_accent();
            }
            Message::StepDetail(delta) => {
                if let Some(curr) = self.detail_photo_id {
                    if let Some(idx) = self.photos.iter().position(|p| p.id == curr) {
                        let len = self.photos.len() as i32;
                        if len > 0 {
                            let next = (idx as i32 + delta).rem_euclid(len) as usize;
                            let next_p = self.photos[next].clone();
                            self.detail_photo_id = Some(next_p.id);
                            self.detail_zoom = 1.0;
                            self.detail_pan = [0.0, 0.0];
                            self.ensure_thumbnail(next_p.id, &next_p.path, 1400);
                            if self.detail_focus_peak {
                                self.rebuild_detail_focus_peak();
                            }
                            self.refresh_dynamic_accent();
                        }
                    }
                }
            }
            Message::ToggleDetailFocusPeak => {
                self.detail_focus_peak = !self.detail_focus_peak;
                self.rebuild_detail_focus_peak();
            }
            Message::ToggleDetailAutoNext => {
                self.detail_auto_next = !self.detail_auto_next;
            }
            Message::CycleDetailZoom => {
                self.detail_zoom = if self.detail_zoom < 1.4 {
                    1.5
                } else if self.detail_zoom < 1.9 {
                    2.0
                } else if self.detail_zoom < 3.5 {
                    4.0
                } else {
                    self.detail_pan = [0.0, 0.0];
                    1.0
                };
            }
            Message::DetailZoomWheel(delta) => {
                let next = (self.detail_zoom + delta * 0.25).clamp(1.0, 4.0);
                self.detail_zoom = next;
                if next <= 1.02 {
                    self.detail_pan = [0.0, 0.0];
                }
            }
            Message::DetailResetPan => {
                self.detail_zoom = 1.0;
                self.detail_pan = [0.0, 0.0];
            }
            Message::ToggleDetailInfo => {
                self.detail_show_info = !self.detail_show_info;
            }
            Message::DetailKeywordChanged(s) => self.detail_keyword_input = s,
            Message::DetailAddKeyword => {
                let tag = self.detail_keyword_input.trim().to_string();
                if !tag.is_empty() {
                    if let Some(id) = self.detail_photo_id {
                        let _ = self.core.catalog.add_tag(&[id], &tag);
                        self.detail_keyword_input.clear();
                        self.refresh_photos();
                        self.set_toast(format!("Tagged \"{tag}\""));
                    }
                }
            }
            Message::RemovePhotoKeyword(id, tag) => {
                let _ = self.core.catalog.remove_tag(&[id], &tag);
                self.refresh_photos();
                self.set_toast(format!("Removed keyword \"{tag}\""));
            }
            Message::AddPhotoToAlbum(id, aid) => {
                let _ = self.core.catalog.add_photos_to_album(aid, &[id]);
                self.refresh_photos();
                self.set_toast("Assigned photograph to album");
            }
            Message::OpenInDarkroom(id) => self.load_photo_into_darkroom(id),
            Message::OpenInFrame(id) => {
                self.frame_photo_id = Some(id);
                self.detail_photo_id = None;
                self.room = Room::Frame;
                self.rebuild_frame_preview();
            }
            Message::OpenInExhibit(id) => {
                if let Some(idx) = self.photos.iter().position(|p| p.id == id) {
                    self.exhibit_index = idx;
                }
                self.detail_photo_id = None;
                self.room = Room::Exhibit;
                self.refresh_exhibit_ambient();
            }
            Message::SetPhotoRating(id, r) => {
                let _ = self.core.catalog.set_rating(id, r);
                self.refresh_photos();
                if self.detail_auto_next && self.detail_photo_id == Some(id) {
                    let _ = self.update(Message::StepDetail(1));
                }
            }
            Message::SetPhotoFlag(id, flag_str) => {
                let flag = match flag_str.as_str() {
                    "pick" => Flag::Pick,
                    "reject" => Flag::Reject,
                    _ => Flag::None,
                };
                let _ = self.core.catalog.set_flag(id, flag);
                self.refresh_photos();
                if self.detail_auto_next && self.detail_photo_id == Some(id) {
                    let _ = self.update(Message::StepDetail(1));
                }
            }
            Message::ToggleFavorite(id) => {
                let _ = self.core.catalog.toggle_favorite(id);
                self.refresh_photos();
            }
            Message::SoftDeletePhoto(id) => {
                let _ = self.core.catalog.soft_delete(&[id]);
                if self.detail_photo_id == Some(id) {
                    self.detail_photo_id = None;
                }
                self.refresh_photos();
                self.set_toast("Moved photograph to archive (Ctrl+Z to undo)");
            }

            // ── Library Manager, SQLite Migration, LAN Sync & Tour ───────────
            Message::ImportFolderDialog => {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Import Photograph Folder into Galleria Op-Log")
                    .pick_folder()
                {
                    let cancel = AtomicBool::new(false);
                    match self.core.catalog.import_folder(&folder, &cancel, |_| {}) {
                        Ok(rep) => {
                            self.core
                                .domain
                                .register_library_root(&folder.to_string_lossy());
                            let _ = self.core.domain.save();
                            self.refresh_photos();
                            self.seed_initial_selections();
                            self.set_toast(format!(
                                "Imported {} photos ({} already present)",
                                rep.imported, rep.skipped_existing
                            ));
                        }
                        Err(err) => self.set_toast(format!("Import failed: {err}")),
                    }
                }
            }
            Message::ImportSamplePlates => {
                let sample_dir = self.library_dir.join("sample-plates");
                match generate_sample_plates(&sample_dir) {
                    Ok(_) => {
                        let cancel = AtomicBool::new(false);
                        match self.core.catalog.import_folder(&sample_dir, &cancel, |_| {}) {
                            Ok(rep) => {
                                self.core
                                    .domain
                                    .register_library_root(&sample_dir.to_string_lossy());
                                let _ = self.core.domain.save();
                                self.refresh_photos();
                                self.seed_initial_selections();
                                self.set_toast(format!(
                                    "Sample exhibition plates ready ({} added)",
                                    rep.imported
                                ));
                            }
                            Err(e) => self.set_toast(format!("Sample import failed: {e}")),
                        }
                    }
                    Err(e) => self.set_toast(e),
                }
            }
            Message::MigrateSqliteDialog => {
                if let Some(db_path) = rfd::FileDialog::new()
                    .set_title("Select legacy v0.27.x galleria.db (Read-Only Migration)")
                    .add_filter("SQLite Library", &["db", "sqlite", "sqlite3"])
                    .pick_file()
                {
                    match migrate_sqlite_to_catalog(
                        &db_path,
                        &mut self.core.catalog,
                        Some(&mut self.core.domain),
                    ) {
                        Ok(rep) => {
                            let _ = self.core.domain.save();
                            self.refresh_photos();
                            self.seed_initial_selections();
                            self.set_toast(format!(
                                "Migrated {} photos, {} albums, {} variants (original DB untouched)",
                                rep.photos_migrated, rep.albums_migrated, rep.variants_migrated
                            ));
                        }
                        Err(e) => self.set_toast(format!("Migration failed: {e}")),
                    }
                }
            }
            Message::CreateAlbumInputChanged(v) => self.new_album_name = v,
            Message::CreateAlbumSubmit => {
                let clean = self.new_album_name.trim().to_string();
                if !clean.is_empty() && self.core.catalog.create_album(&clean).is_ok() {
                    self.new_album_name.clear();
                    self.set_toast(format!("Created album \"{clean}\""));
                }
            }
            Message::ClearPreviewCache => {
                self.core.thumbnails.clear();
                self.thumb_handles.clear();
                self.expressive_thumbs.clear();
                self.wall_thumbs.clear();
                self.mosaic_thumbs.clear();
                self.square_thumbs.clear();
                self.strip_thumbs.clear();
                self.rgba_cache.clear();
                self.recipe_thumbs.clear();
                self.recipe_thumbs_photo_id = None;
                self.warm_visible_thumbnails(24);
                self.set_toast("Disposable preview cache cleared and rebuilding cleanly");
            }
            Message::SetSettingsTab(t) => self.settings_tab = t.min(2),
            Message::SetLibraryTab(t) => self.library_tab = t.min(2),
            Message::SetChronicleTab(t) => self.chronicle_tab = t.min(2),
            Message::ToggleLanSyncServer => {
                if self.lan_sync_running {
                    if let Some(srv) = self.lan_server.take() {
                        srv.stop();
                    }
                    self.lan_sync_running = false;
                    self.set_toast("LAN Sync server paused");
                } else {
                    self.start_lan_server();
                    if self.lan_sync_running {
                        self.set_toast(format!(
                            "Zero-Cloud LAN Sync server listening on :{}",
                            self.lan_sync_port
                        ));
                    }
                }
            }
            Message::PollLanSync => {
                let (incoming, uploads) = if let Some(ref srv) = self.lan_server {
                    (srv.drain_incoming(), srv.drain_uploads())
                } else {
                    (Vec::new(), Vec::new())
                };
                let mut uploaded_count = 0usize;
                if !uploads.is_empty() {
                    let inbox_dir = self.library_dir.join("mobile-uploads");
                    if inbox_dir.exists() {
                        let cancel = AtomicBool::new(false);
                        if let Ok(rep) = self.core.catalog.import_folder(&inbox_dir, &cancel, |_| {}) {
                            uploaded_count = rep.imported;
                            if uploaded_count > 0 {
                                self.core
                                    .domain
                                    .register_library_root(&inbox_dir.to_string_lossy());
                            }
                        }
                    }
                    if uploaded_count == 0 {
                        uploaded_count = uploads.len();
                    }
                    let _ = self.core.domain.save();
                    self.refresh_photos();
                }
                if !incoming.is_empty() || uploaded_count > 0 {
                    let mut total_photos = 0usize;
                    let mut total_recipes = 0usize;
                    let mut last_peer = String::from("Peer");
                    let mut last_ip = String::new();
                    for ev in incoming {
                        if let Ok(bundle) = serde_json::from_str::<LanSyncBundle>(&ev.bundle_json) {
                            if let Ok(rep) = apply_peer_bundle(
                                &mut self.core.catalog,
                                &mut self.core.domain,
                                &bundle,
                            ) {
                                total_photos += rep.updated_photos;
                                total_recipes += rep.merged_recipes;
                                last_peer = ev.peer_name;
                                last_ip = ev.peer_ip;
                            }
                        }
                    }
                    let _ = self.core.domain.save();
                    let ids: Vec<u64> = self.photos.iter().map(|p| p.id).collect();
                    for id in ids {
                        self.invalidate_thumbnail(id);
                    }
                    self.refresh_photos();
                    if let Some(ref srv) = self.lan_server {
                        let bundle = export_bundle(
                            &self.core.catalog,
                            &self.core.domain,
                            "desktop",
                            "Galleria Studio",
                        );
                        if let Ok(j) = serde_json::to_string(&bundle) {
                            srv.update_local_bundle(j);
                        }
                    }
                    if total_photos > 0 || total_recipes > 0 {
                        self.set_toast(format!(
                            "LAN Sync from {last_peer} ({last_ip}): merged {total_photos} photos, {total_recipes} recipes (+{uploaded_count} uploads)"
                        ));
                    } else {
                        self.set_toast(format!(
                            "Imported {uploaded_count} photo(s) from mobile LAN upload"
                        ));
                    }
                }
            }
            Message::CopyLanPairingUri => {
                let uri = self.lan_pairing_uri();
                self.set_toast("Copied LAN Sync pairing URI to clipboard");
                return iced::clipboard::write(uri);
            }
            Message::ExportLanSyncBundle => {
                let bundle =
                    export_bundle(&self.core.catalog, &self.core.domain, "desktop", "Galleria Studio");
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Export Zero-Cloud LAN Sync Bundle")
                    .set_file_name("galleria-lan-sync.json")
                    .save_file()
                {
                    if let Ok(json) = serde_json::to_string_pretty(&bundle) {
                        if std::fs::write(&path, json).is_ok() {
                            self.set_toast(format!(
                                "Exported {} catalog records for LAN Sync",
                                bundle.records.len()
                            ));
                        }
                    }
                }
            }
            Message::ImportLanSyncBundle => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Import Peer LAN Sync Bundle")
                    .add_filter("Galleria Sync JSON", &["json"])
                    .pick_file()
                {
                    if let Ok(raw) = std::fs::read_to_string(&path) {
                        match serde_json::from_str::<LanSyncBundle>(&raw) {
                            Ok(bundle) => {
                                match apply_peer_bundle(
                                    &mut self.core.catalog,
                                    &mut self.core.domain,
                                    &bundle,
                                ) {
                                    Ok(rep) => {
                                        let _ = self.core.domain.save();
                                        self.refresh_photos();
                                        self.set_toast(format!(
                                            "Merged {} photos & {} recipes from {}",
                                            rep.updated_photos,
                                            rep.merged_recipes,
                                            bundle.device_name
                                        ));
                                    }
                                    Err(e) => self.set_toast(format!("LAN merge error: {e}")),
                                }
                            }
                            Err(e) => self.set_toast(format!("Invalid sync bundle: {e}")),
                        }
                    }
                }
            }
            Message::OpenWelcomeTour => {
                self.tour_step = 0;
                self.modal = Some(ActiveModal::WelcomeTour);
            }
            Message::TourSetStep(step) => {
                if step >= 5 {
                    self.modal = None;
                    self.tour_completed = true;
                    self.persist_ui_prefs();
                } else {
                    self.tour_step = step;
                }
            }

            // ── Darkroom ─────────────────────────────────────────────────────
            Message::SetDarkroomTab(tab) => {
                let was_crop = self.darkroom_tab == DarkroomTab::Crop;
                self.darkroom_tab = tab;
                if tab == DarkroomTab::Recipes {
                    self.ensure_recipe_thumbnails();
                }
                if was_crop || tab == DarkroomTab::Crop {
                    self.render_darkroom_frame(false);
                }
            }
            Message::ToggleAccordion(acc) => {
                let idx = acc as usize;
                self.open_accordions[idx] = !self.open_accordions[idx];
            }
            Message::SetCompareMode(m) => {
                self.compare_mode = if self.compare_mode == m && m != CompareMode::Single {
                    CompareMode::Single
                } else {
                    m
                };
                if self.compare_mode == CompareMode::Split {
                    self.rebuild_split_preview();
                }
            }
            Message::SetSplitPosition(r) => {
                self.split_ratio = r.clamp(0.05, 0.95);
                self.rebuild_split_preview();
            }
            Message::ZoomDelta(d) => {
                let target = (self.darkroom_zoom + d).clamp(0.5, 4.0);
                self.darkroom_zoom = target;
                self.zoom_spring.to(target);
            }
            Message::ZoomReset => {
                self.darkroom_zoom = 1.0;
                self.zoom_spring.to(1.0);
            }
            Message::CommitDarkroomRender => {
                self.render_darkroom_frame(false);
            }
            Message::ToggleBw(bw) => {
                self.sliders.bw = bw;
                self.render_darkroom_frame(false);
                self.push_history(if bw { "Treatment: B&W" } else { "Treatment: Color" });
            }
            Message::ToggleHdr => {
                self.sliders.hdr = !self.sliders.hdr;
                self.render_darkroom_frame(false);
                self.push_history("Toggle HDR");
            }
            Message::AutoEnhance => {
                if let Some(photo) = self.active_photo().cloned() {
                    let cur = self.sliders.to_lightcraft_json();
                    match self.core.develop.auto_enhance(&photo.path, &cur) {
                        Ok(auto_json) => {
                            let patch = DevelopSliders::from_lightcraft_json(&auto_json);
                            self.sliders.wb_mode = patch.wb_mode;
                            self.sliders.wb_preset = patch.wb_preset;
                            self.sliders.temp = patch.temp;
                            self.sliders.tint = patch.tint;
                            self.sliders.exposure = patch.exposure;
                            self.sliders.contrast = patch.contrast;
                            self.sliders.highlights = patch.highlights;
                            self.sliders.shadows = patch.shadows;
                            self.sliders.whites = patch.whites;
                            self.sliders.blacks = patch.blacks;
                            self.sliders.vibrance = patch.vibrance;
                            self.sliders.saturation = patch.saturation;
                            self.render_darkroom_frame(false);
                            self.push_history("Auto Tone");
                            self.set_toast("Applied LightCraft Auto Tone");
                        }
                        Err(e) => self.set_toast(format!("Auto Tone failed: {e}")),
                    }
                }
            }
            Message::CycleWbPreset => {
                let next = match self.sliders.wb_preset.as_str() {
                    "As Shot" => ("Daylight", "custom", 5500.0, 2.0),
                    "Daylight" => ("Cloudy", "custom", 6500.0, 6.0),
                    "Cloudy" => ("Shade", "custom", 7500.0, 8.0),
                    "Shade" => ("Tungsten", "custom", 3400.0, -4.0),
                    "Tungsten" => ("Fluorescent", "custom", 4200.0, 14.0),
                    _ => ("As Shot", "asShot", 6500.0, 0.0),
                };
                self.sliders.wb_preset = next.0.to_string();
                self.sliders.wb_mode = next.1.to_string();
                self.sliders.temp = next.2;
                self.sliders.tint = next.3;
                self.render_darkroom_frame(false);
                self.push_history(format!("WB: {}", next.0));
            }
            Message::SetSlider(field, val) => {
                match field {
                    SliderField::Temp => {
                        self.sliders.temp = val;
                        self.sliders.wb_mode = "custom".to_string();
                        self.sliders.wb_preset = "Custom".to_string();
                    }
                    SliderField::Tint => {
                        self.sliders.tint = val;
                        self.sliders.wb_mode = "custom".to_string();
                        self.sliders.wb_preset = "Custom".to_string();
                    }
                    SliderField::Exposure => self.sliders.exposure = val,
                    SliderField::Contrast => self.sliders.contrast = val,
                    SliderField::Highlights => self.sliders.highlights = val,
                    SliderField::Shadows => self.sliders.shadows = val,
                    SliderField::Whites => self.sliders.whites = val,
                    SliderField::Blacks => self.sliders.blacks = val,
                    SliderField::Texture => self.sliders.texture = val,
                    SliderField::Clarity => self.sliders.clarity = val,
                    SliderField::Dehaze => self.sliders.dehaze = val,
                    SliderField::Vibrance => self.sliders.vibrance = val,
                    SliderField::Saturation => self.sliders.saturation = val,
                    SliderField::CurveHighlights => self.sliders.curve_highlights = val,
                    SliderField::CurveLights => self.sliders.curve_lights = val,
                    SliderField::CurveDarks => self.sliders.curve_darks = val,
                    SliderField::CurveShadows => self.sliders.curve_shadows = val,
                    SliderField::CgBlending => self.sliders.cg_blending = val,
                    SliderField::CgBalance => self.sliders.cg_balance = val,
                    SliderField::LensBlurAmount => self.sliders.lens_blur_amount = val,
                    SliderField::LensBlurBokehBoost => self.sliders.lens_blur_bokeh_boost = val,
                    SliderField::LensBlurFocalRange => self.sliders.lens_blur_focal_range = val,
                    SliderField::Vignette => self.sliders.vignette = val,
                    SliderField::VignetteMidpoint => self.sliders.vignette_midpoint = val,
                    SliderField::VignetteRoundness => self.sliders.vignette_roundness = val,
                    SliderField::VignetteFeather => self.sliders.vignette_feather = val,
                    SliderField::VignetteHighlights => self.sliders.vignette_highlights = val,
                    SliderField::GrainAmount => self.sliders.grain_amount = val,
                    SliderField::GrainSize => self.sliders.grain_size = val,
                    SliderField::GrainRoughness => self.sliders.grain_roughness = val,
                    SliderField::GeomVertical => self.sliders.geom_vertical = val,
                    SliderField::GeomHorizontal => self.sliders.geom_horizontal = val,
                    SliderField::GeomRotate => self.sliders.geom_rotate = val,
                    SliderField::GeomAspect => self.sliders.geom_aspect = val,
                    SliderField::GeomScale => self.sliders.geom_scale = val,
                    SliderField::GeomOffsetX => self.sliders.geom_offset_x = val,
                    SliderField::GeomOffsetY => self.sliders.geom_offset_y = val,
                    SliderField::Sharpening => self.sliders.sharpening = val,
                    SliderField::SharpenRadius => self.sliders.sharpen_radius = val,
                    SliderField::SharpenDetail => self.sliders.sharpen_detail = val,
                    SliderField::SharpenMasking => self.sliders.sharpen_masking = val,
                    SliderField::NoiseReduction => self.sliders.noise_reduction = val,
                    SliderField::NrDetail => self.sliders.nr_detail = val,
                    SliderField::NrContrast => self.sliders.nr_contrast = val,
                    SliderField::NrColor => self.sliders.nr_color = val,
                    SliderField::NrColorDetail => self.sliders.nr_color_detail = val,
                    SliderField::NrColorSmooth => self.sliders.nr_color_smooth = val,
                    SliderField::ProfileDistortion => self.sliders.profile_distortion = val,
                    SliderField::ProfileVignetting => self.sliders.profile_vignetting = val,
                    SliderField::DefringePurple => self.sliders.defringe_purple = val,
                    SliderField::DefringeGreen => self.sliders.defringe_green = val,
                    SliderField::LensDistortion => self.sliders.lens_distortion = val,
                    SliderField::LensVignetting => self.sliders.lens_vignetting = val,
                    SliderField::CalShadowTint => self.sliders.cal_shadow_tint = val,
                    SliderField::CalRedHue => self.sliders.cal_red_hue = val,
                    SliderField::CalRedSat => self.sliders.cal_red_sat = val,
                    SliderField::CalGreenHue => self.sliders.cal_green_hue = val,
                    SliderField::CalGreenSat => self.sliders.cal_green_sat = val,
                    SliderField::CalBlueHue => self.sliders.cal_blue_hue = val,
                    SliderField::CalBlueSat => self.sliders.cal_blue_sat = val,
                    SliderField::Straighten => self.sliders.straighten = val,
                }
                self.render_darkroom_frame(true);
            }
            Message::SetCurveChannel(ch) => self.curve_channel = ch,
            Message::SetToneCurvePointXY(ch, idx, nx, ny) => {
                let pts = self.sliders.curve_for_mut(ch);
                let n = pts.len();
                if idx < n {
                    let safe_x = if idx == 0 {
                        0.0
                    } else if idx + 1 == n {
                        1.0
                    } else {
                        let lo = pts[idx - 1].0 + 0.02;
                        let hi = (pts[idx + 1].0 - 0.02).max(lo);
                        nx.clamp(lo, hi)
                    };
                    pts[idx] = (safe_x, ny.clamp(0.0, 1.0));
                    self.render_darkroom_frame(true);
                }
            }
            Message::AddToneCurvePoint(ch, nx, ny) => {
                let pts = self.sliders.curve_for_mut(ch);
                if pts.len() < 9 {
                    let x = nx.clamp(0.03, 0.97);
                    let y = ny.clamp(0.0, 1.0);
                    pts.push((x, y));
                    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
                    self.render_darkroom_frame(false);
                    self.push_history("Add Curve Point");
                }
            }
            Message::RemoveToneCurvePoint(ch, idx) => {
                let pts = self.sliders.curve_for_mut(ch);
                if pts.len() > 2 && idx > 0 && idx + 1 < pts.len() {
                    pts.remove(idx);
                    self.render_darkroom_frame(false);
                    self.push_history("Remove Curve Point");
                }
            }
            Message::ApplyCurvePreset(preset) => {
                let pts = match preset {
                    "s_curve" => vec![(0.0, 0.0), (0.25, 0.20), (0.5, 0.50), (0.75, 0.80), (1.0, 1.0)],
                    "matte" => vec![(0.0, 0.09), (0.25, 0.27), (0.5, 0.50), (0.75, 0.74), (1.0, 0.94)],
                    "punchy" => vec![(0.0, 0.0), (0.25, 0.16), (0.5, 0.52), (0.75, 0.85), (1.0, 1.0)],
                    _ => default_curve_points(),
                };
                *self.sliders.curve_for_mut(self.curve_channel) = pts;
                self.render_darkroom_frame(false);
                self.push_history(format!("Curve: {preset}"));
            }
            Message::ResetCurve => {
                self.sliders.curve_rgb = default_curve_points();
                self.sliders.curve_r = default_curve_points();
                self.sliders.curve_g = default_curve_points();
                self.sliders.curve_b = default_curve_points();
                self.sliders.curve_highlights = 0.0;
                self.sliders.curve_lights = 0.0;
                self.sliders.curve_darks = 0.0;
                self.sliders.curve_shadows = 0.0;
                self.render_darkroom_frame(false);
            }
            Message::SetHslMode(m) => self.hsl_mode = m,
            Message::SetHslBand(band, val) => {
                if band < 8 {
                    let slot = match self.hsl_mode {
                        HslChannelMode::Hue => 0,
                        HslChannelMode::Sat => 1,
                        HslChannelMode::Lum => 2,
                    };
                    self.sliders.hsl[band][slot] = val;
                    self.render_darkroom_frame(true);
                }
            }
            Message::ResetHsl => {
                self.sliders.hsl = [[0.0; 3]; 8];
                self.render_darkroom_frame(false);
            }
            Message::SetBwMixBand(band, val) => {
                if band < 8 {
                    self.sliders.bw_mix[band] = val;
                    self.render_darkroom_frame(true);
                }
            }
            Message::ResetBwMix => {
                self.sliders.bw_mix = [0.0; 8];
                self.render_darkroom_frame(false);
            }
            Message::AddPointColorSwatch(name, hue) => {
                let id = format!("pc-{}", self.sliders.point_colors.len() + 1);
                self.sliders.point_colors.push(PointColorTarget {
                    id,
                    name: name.to_string(),
                    enabled: true,
                    src_hue: hue,
                    src_sat: 65.0,
                    src_lum: 50.0,
                    hue_shift: 0.0,
                    sat_shift: 12.0,
                    lum_shift: 0.0,
                    range: 50.0,
                });
                self.render_darkroom_frame(false);
            }
            Message::SetPointColorShift(idx, axis, val) => {
                if let Some(p) = self.sliders.point_colors.get_mut(idx) {
                    match axis {
                        0 => p.hue_shift = val,
                        1 => p.sat_shift = val,
                        2 => p.lum_shift = val,
                        _ => p.range = val,
                    }
                    self.render_darkroom_frame(true);
                }
            }
            Message::RemovePointColor(idx) => {
                if idx < self.sliders.point_colors.len() {
                    self.sliders.point_colors.remove(idx);
                    self.render_darkroom_frame(false);
                }
            }
            Message::SetColorWheelHS(wheel, hue, sat) => {
                let w = self.sliders.wheel_for_mut(wheel);
                w.hue = hue;
                w.sat = sat;
                self.render_darkroom_frame(true);
            }
            Message::SetColorWheelLum(wheel, lum) => {
                self.sliders.wheel_for_mut(wheel).lum = lum;
                self.render_darkroom_frame(true);
            }
            Message::ResetColorWheel(wheel) => {
                *self.sliders.wheel_for_mut(wheel) = ColorWheelValue::default();
                self.render_darkroom_frame(false);
            }
            Message::ResetColorGrading => {
                self.sliders.cg_shadows = ColorWheelValue::default();
                self.sliders.cg_midtones = ColorWheelValue::default();
                self.sliders.cg_highlights = ColorWheelValue::default();
                self.sliders.cg_global = ColorWheelValue::default();
                self.sliders.cg_blending = 50.0;
                self.sliders.cg_balance = 0.0;
                self.render_darkroom_frame(false);
            }
            Message::SetBokehShape(shape) => {
                self.sliders.lens_blur_bokeh_shape = shape.to_string();
                self.render_darkroom_frame(false);
            }
            Message::ToggleLensBlur => {
                self.sliders.lens_blur_enabled = !self.sliders.lens_blur_enabled;
                self.render_darkroom_frame(false);
            }
            Message::ToggleLensBlurAiFocus => {
                self.sliders.lens_blur_ai_focus = !self.sliders.lens_blur_ai_focus;
                self.render_darkroom_frame(false);
            }
            Message::ToggleLensBlurDepthMap => {
                self.lens_blur_depth_map = !self.lens_blur_depth_map;
                if self.lens_blur_depth_map {
                    self.sliders.lens_blur_enabled = true;
                }
                self.refresh_darkroom_display();
            }
            Message::ToggleFocusPicking => {
                self.focus_picking = !self.focus_picking;
                if self.focus_picking {
                    self.sliders.lens_blur_enabled = true;
                }
            }
            Message::SetLensBlurFocus(fx, fy) => {
                self.sliders.lens_blur_focus_x = fx.clamp(0.02, 0.98);
                self.sliders.lens_blur_focus_y = fy.clamp(0.02, 0.98);
                self.sliders.lens_blur_ai_focus = false;
                self.render_darkroom_frame(true);
            }
            Message::SetVignetteStyle(style) => {
                self.sliders.vignette_style = style.to_string();
                self.render_darkroom_frame(false);
            }
            Message::RandomizeGrainSeed => {
                self.sliders.grain_seed = (Utc::now().timestamp_subsec_micros() % 9999) + 1;
                self.render_darkroom_frame(false);
            }
            Message::SetUprightMode(m) => {
                self.sliders.upright_mode = m.to_string();
                self.render_darkroom_frame(false);
            }
            Message::ToggleRemoveHotPixels => {
                self.sliders.remove_hot_pixels = !self.sliders.remove_hot_pixels;
                self.render_darkroom_frame(false);
            }
            Message::ToggleLensProfile => {
                self.sliders.lens_profile = !self.sliders.lens_profile;
                self.render_darkroom_frame(false);
            }
            Message::ToggleRemoveCa => {
                self.sliders.remove_ca = !self.sliders.remove_ca;
                self.render_darkroom_frame(false);
            }
            Message::ResetToneSection => {
                self.sliders.exposure = 0.0;
                self.sliders.contrast = 0.0;
                self.sliders.highlights = 0.0;
                self.sliders.shadows = 0.0;
                self.sliders.whites = 0.0;
                self.sliders.blacks = 0.0;
                self.render_darkroom_frame(false);
            }
            Message::ResetAllEdits => {
                self.sliders = DevelopSliders::default();
                self.darkroom_lut = LutPresetId::None;
                self.darkroom_soft_proof = SoftProofProfileId::Off;
                self.sync_photo_lut_to_domain();
                self.render_darkroom_frame(false);
                self.push_history("Reset All");
                self.set_toast("Reset all darkroom adjustments");
            }
            Message::ApplyFilmRecipe(recipe_id) => {
                if let Some(rec) = self.film_recipes.iter().find(|r| r.id == recipe_id).cloned() {
                    let strength = self.sliders.recipe_strength;
                    self.sliders.apply_recipe(&rec, strength);
                    self.darkroom_lut = self
                        .sliders
                        .lut_id
                        .as_deref()
                        .map(LutPresetId::from_core_id)
                        .unwrap_or(LutPresetId::None);
                    self.sync_photo_lut_to_domain();
                    self.render_darkroom_frame(false);
                    self.push_history(format!("Recipe: {}", rec.name));
                    self.set_toast(format!("Applied {} ({})", rec.name, rec.stock_code));
                }
            }
            Message::RecipeStrengthChanged(pct) => {
                self.sliders.recipe_strength = pct;
                if let Some(ref rid) = self.sliders.active_recipe_id.clone() {
                    if let Some(rec) = self.film_recipes.iter().find(|r| r.id == rid).cloned() {
                        self.sliders.apply_recipe(&rec, pct);
                        self.sync_photo_lut_to_domain();
                        self.render_darkroom_frame(true);
                    }
                }
            }
            Message::SetDarkroomLut(lut) => {
                self.darkroom_lut = lut;
                self.sliders.custom_cube = None;
                self.sliders.lut_id = lut.core_id().map(|s| s.to_string());
                self.sync_photo_lut_to_domain();
                self.render_darkroom_frame(false);
                self.push_history(format!("LUT: {}", lut.label()));
            }
            Message::LoadCustomCubeLut => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Load 3D Cinema .cube LUT")
                    .add_filter("3D LUT (.cube)", &["cube", "CUBE"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path).and_then(|raw| {
                        parse_cube_lut(&raw)
                            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                    }) {
                        Ok(cube) => {
                            let title = cube.title.clone();
                            self.sliders.custom_cube = Some(cube);
                            self.sliders.lut_id = Some("custom".to_string());
                            self.darkroom_lut = LutPresetId::None;
                            self.sync_photo_lut_to_domain();
                            self.render_darkroom_frame(false);
                            self.push_history(format!("LUT: {title}"));
                            self.set_toast(format!("Loaded .cube LUT \"{title}\""));
                        }
                        Err(e) => self.set_toast(format!("Invalid .cube LUT: {e}")),
                    }
                }
            }
            Message::ClearCustomCubeLut => {
                self.sliders.custom_cube = None;
                self.sliders.lut_id = None;
                self.darkroom_lut = LutPresetId::None;
                self.sync_photo_lut_to_domain();
                self.render_darkroom_frame(false);
            }
            Message::SetDarkroomSoftProof(sp) => {
                self.darkroom_soft_proof = sp;
                self.render_darkroom_frame(false);
            }
            Message::OpenRecipeQrCard => {
                if let Some(ref rid) = self.sliders.active_recipe_id {
                    if let Some(rec) = self.film_recipes.iter().find(|r| r.id == rid) {
                        self.recipe_card_title = rec.name.to_string();
                    }
                }
                self.modal = Some(ActiveModal::RecipeQrCard);
            }
            Message::SetRecipeTitle(t) => self.recipe_card_title = t,
            Message::CopyRecipeJson => {
                let json_str = serde_json::to_string_pretty(&serde_json::json!({
                    "name": self.recipe_card_title,
                    "engine": galleria_core::ENGINE_VERSION,
                    "develop": self.sliders.to_lightcraft_json(),
                }))
                .unwrap_or_default();
                self.set_toast("Copied LightCraft recipe JSON to clipboard");
                return iced::clipboard::write(json_str);
            }
            Message::ExportRecipeQrPng => {
                let payload = self.recipe_qr_uri();
                let (w, h, bytes) = match try_render_qr_rgba(&payload, 8, 4) {
                    Ok(img) => img,
                    Err(e) => {
                        self.set_toast(format!("Recipe QR error: {e}"));
                        return Task::none();
                    }
                };
                let buf = RgbaBuffer { width: w, height: h, bytes };
                if let Some(out) = rfd::FileDialog::new()
                    .set_title("Export Recipe QR Card PNG")
                    .set_file_name("galleria-recipe-qr.png")
                    .save_file()
                {
                    match buf.save_png(&out) {
                        Ok(()) => self.set_toast("Saved Recipe QR Code PNG"),
                        Err(e) => self.set_toast(format!("QR PNG save error: {e}")),
                    }
                }
            }
            Message::SetCropAspect(aspect) => {
                self.sliders.crop_aspect = aspect.clone();
                self.sliders.crop_rect = match aspect.as_str() {
                    "1:1" => [0.16, 0.0, 0.84, 1.0],
                    "4:5" => [0.22, 0.0, 0.78, 1.0],
                    "4:3" => [0.06, 0.0, 0.94, 1.0],
                    "16:9" => [0.0, 0.09, 1.0, 0.91],
                    "3:2" => [0.04, 0.04, 0.96, 0.96],
                    _ => [0.0, 0.0, 1.0, 1.0],
                };
                self.render_darkroom_frame(false);
            }
            Message::SetCropRect(rect) => {
                self.sliders.crop_rect = rect;
            }
            Message::Rotate90(delta) => {
                self.sliders.rotation_90 = (self.sliders.rotation_90 + delta).rem_euclid(360);
                self.render_darkroom_frame(false);
            }
            Message::FlipH => {
                self.sliders.flip_h = !self.sliders.flip_h;
                self.render_darkroom_frame(false);
            }
            Message::FlipV => {
                self.sliders.flip_v = !self.sliders.flip_v;
                self.render_darkroom_frame(false);
            }
            Message::AddMask(kind) => {
                let n = self.sliders.masks.len() + 1;
                let (canonical_kind, tool_kind) = mask_kind_from_label(kind);
                self.active_mask_tool = tool_kind;
                self.sliders.masks.push(MaskLayerUi::new(canonical_kind, n));
                self.active_mask_idx = self.sliders.masks.len() - 1;
                self.render_darkroom_frame(false);
                self.set_toast(format!("Added {canonical_kind} mask layer"));
            }
            Message::SelectMask(idx) => {
                if idx < self.sliders.masks.len() {
                    self.active_mask_idx = idx;
                    self.active_mask_tool = self.sliders.masks[idx].shape_kind;
                }
            }
            Message::SetMaskTool(tool) => {
                self.active_mask_tool = tool;
                if let Some(m) = self.sliders.masks.get_mut(self.active_mask_idx) {
                    m.shape_kind = tool;
                    m.kind = label_from_mask_tool(tool);
                }
            }
            Message::SetMaskSlider(axis, val) => {
                if let Some(m) = self.sliders.masks.get_mut(self.active_mask_idx) {
                    match axis {
                        0 => m.exposure = val,
                        1 => m.contrast = val,
                        2 => m.highlights = val,
                        3 => m.shadows = val,
                        4 => m.clarity = val,
                        5 => m.saturation = val,
                        6 => m.temp = val,
                        7 => m.tint = val,
                        8 => m.dehaze = val,
                        10 => m.range_min = val.clamp(0.0, 100.0),
                        11 => m.range_max = val.clamp(0.0, 100.0),
                        12 => m.range_hue = val.clamp(0.0, 360.0),
                        13 => m.range_tolerance = val.clamp(5.0, 100.0),
                        _ => {
                            m.feather = val.clamp(0.0, 100.0);
                            m.radial[4] = m.feather;
                        }
                    }
                    self.render_darkroom_frame(true);
                }
            }
            Message::ToggleMaskOverlay => self.mask_overlay = !self.mask_overlay,
            Message::ToggleMaskVisible(i) => {
                if let Some(m) = self.sliders.masks.get_mut(i) {
                    m.visible = !m.visible;
                    self.render_darkroom_frame(false);
                }
            }
            Message::ToggleMaskInvert(i) => {
                if let Some(m) = self.sliders.masks.get_mut(i) {
                    m.inverted = !m.inverted;
                    self.render_darkroom_frame(false);
                }
            }
            Message::RemoveMask(i) => {
                if i < self.sliders.masks.len() {
                    self.sliders.masks.remove(i);
                    if self.active_mask_idx >= self.sliders.masks.len() && !self.sliders.masks.is_empty() {
                        self.active_mask_idx = self.sliders.masks.len() - 1;
                    }
                    self.render_darkroom_frame(false);
                }
            }
            Message::UpdateMaskLinear(coords) => {
                if self.sliders.masks.is_empty() {
                    self.sliders.masks.push(MaskLayerUi::new("Linear", 1));
                    self.active_mask_idx = 0;
                }
                if let Some(m) = self.sliders.masks.get_mut(self.active_mask_idx) {
                    m.shape_kind = MaskToolKind::Linear;
                    m.kind = "Linear";
                    m.linear = coords;
                    self.render_darkroom_frame(true);
                }
            }
            Message::UpdateMaskRadial(coords) => {
                if self.sliders.masks.is_empty() {
                    self.sliders.masks.push(MaskLayerUi::new("Radial", 1));
                    self.active_mask_idx = 0;
                }
                if let Some(m) = self.sliders.masks.get_mut(self.active_mask_idx) {
                    m.shape_kind = MaskToolKind::Radial;
                    m.kind = "Radial";
                    m.radial = coords;
                    m.feather = coords[4];
                    self.render_darkroom_frame(true);
                }
            }
            Message::AppendMaskBrushPoint(nx, ny, start_new) => {
                if self.sliders.masks.is_empty() {
                    self.sliders.masks.push(MaskLayerUi::new("Brush", 1));
                    self.active_mask_idx = 0;
                }
                if let Some(m) = self.sliders.masks.get_mut(self.active_mask_idx) {
                    m.shape_kind = MaskToolKind::Brush;
                    m.kind = "Brush";
                    if start_new || m.strokes.is_empty() {
                        m.strokes.push(vec![[nx, ny]]);
                    } else if let Some(last) = m.strokes.last_mut() {
                        last.push([nx, ny]);
                    }
                    self.render_darkroom_frame(true);
                }
            }
            Message::ToggleHealActive => self.heal_active = !self.heal_active,
            Message::SetHealCloneMode(c) => self.heal_clone_mode = c,
            Message::SetHealBrush(v) => self.heal_brush_size = v,
            Message::SetHealFeather(v) => self.heal_feather = v,
            Message::SetHealOpacity(v) => self.heal_opacity = v,
            Message::PlaceHealSpot(nx, ny) => {
                let n = self.sliders.spots.len() + 1;
                let mode = if self.heal_clone_mode { "clone" } else { "heal" };
                self.sliders.spots.push(HealSpotUi {
                    id: format!("spot-{n}"),
                    mode,
                    x: nx,
                    y: ny,
                    size: (self.heal_brush_size / 800.0).clamp(0.008, 0.08),
                    feather: self.heal_feather,
                    opacity: self.heal_opacity,
                });
                self.active_spot_idx = Some(self.sliders.spots.len() - 1);
                self.render_darkroom_frame(false);
                self.push_history("Add Heal Spot");
            }
            Message::SelectHealSpot(opt) => self.active_spot_idx = opt,
            Message::RemoveHealSpot(idx) => {
                if idx < self.sliders.spots.len() {
                    self.sliders.spots.remove(idx);
                    self.active_spot_idx = None;
                    self.render_darkroom_frame(false);
                }
            }
            Message::AddVirtualCopy => {
                if let Some(id) = self.active_photo_id {
                    let dev = self.sliders.to_lightcraft_json();
                    match self.core.catalog.add_variant(id, "Virtual Copy", &dev) {
                        Ok(_) => self.set_toast("Created non-destructive Virtual Copy in op-log"),
                        Err(e) => self.set_toast(format!("Virtual copy error: {e}")),
                    }
                }
            }
            Message::ActivateVirtualCopy(idx) => {
                if let Some(id) = self.active_photo_id {
                    match self.core.catalog.apply_variant(id, idx) {
                        Ok(()) => {
                            if let Some(d) = self.core.catalog.get_photo(id) {
                                self.sliders = DevelopSliders::from_lightcraft_json(&d.develop);
                                self.render_darkroom_frame(false);
                                self.invalidate_thumbnail(id);
                                self.set_toast("Activated Virtual Copy develop state");
                            }
                        }
                        Err(e) => self.set_toast(format!("Variant load error: {e}")),
                    }
                }
            }
            Message::CreateSnapshot => {
                let idx = self.snapshots.len() + 1;
                self.snapshots.push(SnapshotItem {
                    id: format!("snap-{idx}"),
                    label: format!("Grade Snapshot #{idx}"),
                    timestamp: Utc::now().format("%H:%M").to_string(),
                    sliders: self.sliders.clone(),
                });
                self.set_toast(format!("Saved Grade Snapshot #{idx}"));
            }
            Message::ApplySnapshot(idx) => {
                if let Some(snap) = self.snapshots.get(idx).cloned() {
                    self.sliders = snap.sliders;
                    self.render_darkroom_frame(false);
                    self.push_history(format!("Snapshot: {}", snap.label));
                    self.set_toast(format!("Restored snapshot \"{}\"", snap.label));
                }
            }
            Message::RestoreHistory(idx) => {
                if let Some(entry) = self.history_log.get(idx).cloned() {
                    self.sliders = entry.sliders;
                    self.render_darkroom_frame(false);
                    self.set_toast(format!("Restored \"{}\"", entry.label));
                }
            }
            Message::CopyEdits => {
                self.copied_sliders = Some(self.sliders.clone());
                let json_str = serde_json::to_string_pretty(&self.sliders.to_lightcraft_json())
                    .unwrap_or_default();
                self.set_toast("Copied LightCraft develop recipe to clipboard");
                return iced::clipboard::write(json_str);
            }
            Message::PasteEdits => {
                if let Some(ref clip) = self.copied_sliders {
                    self.sliders = clip.clone();
                    self.render_darkroom_frame(false);
                    self.set_toast("Pasted LightCraft develop recipe");
                }
            }
            Message::OpenBatchSyncModal => {
                self.modal = Some(ActiveModal::BatchSync);
            }
            Message::ToggleBatchSyncFlag(bit) => {
                match bit {
                    0 => self.batch_sync_flags.wb = !self.batch_sync_flags.wb,
                    1 => self.batch_sync_flags.tone = !self.batch_sync_flags.tone,
                    2 => self.batch_sync_flags.curve = !self.batch_sync_flags.curve,
                    3 => self.batch_sync_flags.effects = !self.batch_sync_flags.effects,
                    4 => self.batch_sync_flags.mixer = !self.batch_sync_flags.mixer,
                    5 => self.batch_sync_flags.grading = !self.batch_sync_flags.grading,
                    6 => self.batch_sync_flags.detail = !self.batch_sync_flags.detail,
                    7 => self.batch_sync_flags.vignette_grain = !self.batch_sync_flags.vignette_grain,
                    8 => self.batch_sync_flags.optics_geom = !self.batch_sync_flags.optics_geom,
                    9 => self.batch_sync_flags.calibration = !self.batch_sync_flags.calibration,
                    10 => self.batch_sync_flags.crop = !self.batch_sync_flags.crop,
                    _ => self.batch_sync_flags.masks = !self.batch_sync_flags.masks,
                }
            }
            Message::ApplyBatchSync => {
                self.modal = None;
                let _ = self.update(Message::SyncEditsToLibrary);
            }
            Message::SyncEditsToLibrary => {
                let src_json = self.sliders.to_lightcraft_json();
                let target_ids: Vec<u64> = if self.selected_photo_ids.is_empty() {
                    self.photos.iter().map(|p| p.id).collect()
                } else {
                    self.selected_photo_ids.iter().copied().collect()
                };
                let mut count = 0usize;
                for pid in target_ids {
                    let mut merged = self
                        .core
                        .catalog
                        .get_photo(pid)
                        .map(|d| d.develop)
                        .unwrap_or_else(|| serde_json::json!({}));
                    if let Some(m) = merged.as_object_mut() {
                        let copy_key = |dst: &mut serde_json::Map<String, serde_json::Value>, k: &str| {
                            if let Some(v) = src_json.get(k) {
                                dst.insert(k.to_string(), v.clone());
                            }
                        };
                        if self.batch_sync_flags.wb {
                            copy_key(m, "wb");
                        }
                        if self.batch_sync_flags.tone {
                            copy_key(m, "treatment");
                            copy_key(m, "hdr");
                            copy_key(m, "light");
                            copy_key(m, "color");
                        }
                        if self.batch_sync_flags.curve {
                            copy_key(m, "curve");
                        }
                        if self.batch_sync_flags.effects {
                            copy_key(m, "effects");
                            copy_key(m, "lens_blur");
                        }
                        if self.batch_sync_flags.mixer {
                            copy_key(m, "mixer");
                            copy_key(m, "bw_mix");
                            copy_key(m, "point_colors");
                        }
                        if self.batch_sync_flags.grading {
                            copy_key(m, "grading");
                        }
                        if self.batch_sync_flags.detail {
                            copy_key(m, "detail");
                        }
                        if self.batch_sync_flags.vignette_grain {
                            copy_key(m, "vignette");
                            copy_key(m, "grain");
                        }
                        if self.batch_sync_flags.optics_geom {
                            copy_key(m, "optics");
                            copy_key(m, "geometry");
                        }
                        if self.batch_sync_flags.calibration {
                            copy_key(m, "calibration");
                        }
                        if self.batch_sync_flags.crop {
                            copy_key(m, "crop");
                            copy_key(m, "orientation");
                        }
                        if self.batch_sync_flags.masks {
                            copy_key(m, "masks");
                            copy_key(m, "spots");
                        }
                    }
                    if self
                        .core
                        .catalog
                        .set_develop_settings(pid, &merged, "Selective Sync")
                        .is_ok()
                    {
                        self.invalidate_thumbnail(pid);
                        count += 1;
                    }
                }
                self.refresh_photos();
                self.set_toast(format!("Synced selected sections across {count} photos"));
            }
            Message::SaveDarkroomEdits => {
                if let Some(id) = self.active_photo_id {
                    self.sync_photo_lut_to_domain();
                    let json = self.sliders.to_lightcraft_json();
                    match self
                        .core
                        .catalog
                        .set_develop_settings(id, &json, "Darkroom Save")
                    {
                        Ok(()) => {
                            let _ = self.core.catalog.snapshot_now();
                            self.invalidate_thumbnail(id);
                            self.refresh_photos();
                            self.set_toast("Saved non-destructive edits to op-log");
                        }
                        Err(e) => self.set_toast(format!("Save error: {e}")),
                    }
                }
            }
            Message::UndoCatalog => {
                if let Ok(true) = self.core.catalog.undo() {
                    if let Some(id) = self.active_photo_id {
                        self.invalidate_thumbnail(id);
                    }
                    self.refresh_photos();
                    if self.room == Room::Darkroom {
                        if let Some(id) = self.active_photo_id {
                            if let Some(d) = self.core.catalog.get_photo(id) {
                                self.sliders = DevelopSliders::from_lightcraft_json(&d.develop);
                                self.render_darkroom_frame(false);
                            }
                        }
                    }
                    self.set_toast("Undid last op-log transaction");
                }
            }
            Message::RedoCatalog => {
                if let Ok(true) = self.core.catalog.redo() {
                    if let Some(id) = self.active_photo_id {
                        self.invalidate_thumbnail(id);
                    }
                    self.refresh_photos();
                    if self.room == Room::Darkroom {
                        if let Some(id) = self.active_photo_id {
                            if let Some(d) = self.core.catalog.get_photo(id) {
                                self.sliders = DevelopSliders::from_lightcraft_json(&d.develop);
                                self.render_darkroom_frame(false);
                            }
                        }
                    }
                    self.set_toast("Redid op-log transaction");
                }
            }
            Message::ToggleShadowClip => {
                self.show_shadow_clip = !self.show_shadow_clip;
                self.refresh_darkroom_display();
            }
            Message::ToggleHighlightClip => {
                self.show_highlight_clip = !self.show_highlight_clip;
                self.refresh_darkroom_display();
            }
            Message::WriteXmpSidecar => {
                if let Some(photo) = self.active_photo().cloned() {
                    let json = self.sliders.to_lightcraft_json();
                    match self.core.develop.write_xmp_sidecar(&photo.path, &json) {
                        Ok(()) => self.set_toast("Wrote Lightroom/LightCraft .xmp sidecar"),
                        Err(e) => self.set_toast(format!("XMP write error: {e}")),
                    }
                }
            }

            // ── Export Dialog ────────────────────────────────────────────────
            Message::SetExportFormat(f) => self.export_format = f,
            Message::SetExportQuality(q) => self.export_quality = q.clamp(60, 100),
            Message::SetExportLongEdge(e) => self.export_long_edge = e,
            Message::SetExportColorSpace(cs) => self.export_color_space = cs,
            Message::ToggleExportPreserveHdr => self.export_preserve_hdr = !self.export_preserve_hdr,
            Message::ToggleExportWriteXmp => self.export_write_xmp = !self.export_write_xmp,
            Message::RunExportDialog => {
                if let Some(photo) = self.active_photo().cloned() {
                    let stem = Path::new(&photo.filename)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("galleria-export");
                    let default_name = format!("{stem}-developed.{}", self.export_format.ext());
                    if let Some(out_path) = rfd::FileDialog::new()
                        .set_title("Export Developed Photograph")
                        .set_file_name(&default_name)
                        .save_file()
                    {
                        let opts = ExportFormatOptions {
                            format: self.export_format.lc_format().to_string(),
                            quality: self.export_quality,
                            max_long_edge: self.export_long_edge,
                            bit_depth: if self.export_format == ExportFormatChoice::Tiff16 {
                                Some(16)
                            } else {
                                None
                            },
                            hdr_output: Some(self.sliders.hdr && self.export_preserve_hdr),
                            color_space: Some(self.export_color_space.clone()),
                        };
                        let json = self.sliders.to_lightcraft_json();
                        let src_path = photo.path.clone();
                        let write_xmp = self.export_write_xmp;
                        let out_name = out_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("photograph")
                            .to_string();
                        self.modal = None;
                        self.set_toast(format!("Exporting {out_name} in background…"));
                        return spawn_blocking_task(
                            move || {
                                let dev = galleria_core::DevelopSession::default();
                                match dev.export_full(
                                    &src_path,
                                    &json,
                                    &opts,
                                    &out_path.to_string_lossy(),
                                ) {
                                    Ok(()) => {
                                        if write_xmp {
                                            let _ = dev.write_xmp_sidecar(&src_path, &json);
                                        }
                                        Ok(format!("Exported {out_name} via LightCraft v0.22.0"))
                                    }
                                    Err(e) => Err(format!("Export failed: {e}")),
                                }
                            },
                            Message::BgTaskFinished,
                        );
                    }
                }
            }

            // ── Frame Atelier (+ Print Soft Proofing Lab) ────────────────────
            Message::SetFrameTab(t) => self.frame_tab = t,
            Message::SelectFramePhoto(id) => {
                self.frame_photo_id = Some(id);
                self.rebuild_frame_preview();
            }
            Message::SelectFrameTemplate(tpl) => {
                if let Some(desc) = FRAME_TEMPLATES.iter().find(|d| d.id == tpl) {
                    self.frame_recipe.template = desc.id;
                    self.frame_recipe.name = desc.name.to_string();
                    self.frame_recipe.paper_color = desc.default_paper.to_string();
                    self.frame_recipe.ink_color = desc.default_ink.to_string();
                    self.frame_recipe.accent_color = desc.default_accent.to_string();
                    self.frame_recipe.border_width = desc.default_border;
                    self.frame_recipe.bottom_chin_extra = desc.default_chin;
                }
                self.rebuild_frame_preview();
            }
            Message::SelectFrameAspect(a) => {
                self.frame_recipe.aspect = a;
                self.rebuild_frame_preview();
            }
            Message::SetFramePaperStock(paper, ink) => {
                self.frame_recipe.paper_color = paper;
                self.frame_recipe.ink_color = ink;
                self.rebuild_frame_preview();
            }
            Message::SetFrameBorderWidth(v) => {
                self.frame_recipe.border_width = v;
                self.rebuild_frame_preview();
            }
            Message::SetFrameBottomChin(v) => {
                self.frame_recipe.bottom_chin_extra = v;
                self.rebuild_frame_preview();
            }
            Message::SetFrameCornerRadius(v) => {
                self.frame_recipe.photo_corner_radius = v;
                self.rebuild_frame_preview();
            }
            Message::SetFrameInnerBorder(v) => {
                self.frame_recipe.inner_border_width = v;
                self.rebuild_frame_preview();
            }
            Message::SetFrameShadow(v) => {
                self.frame_recipe.shadow_strength = v;
                self.rebuild_frame_preview();
            }
            Message::SetFrameGrain(v) => {
                self.frame_recipe.paper_grain = v;
                self.rebuild_frame_preview();
            }
            Message::SetFrameSoftProof(sp) => {
                self.frame_soft_proof = sp;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameGamutWarning => {
                self.frame_gamut_warning = !self.frame_gamut_warning;
                self.rebuild_frame_preview();
            }
            Message::SetFramePrintSize(sz) => {
                self.frame_print_size = sz;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameBleed => {
                self.frame_include_bleed = !self.frame_include_bleed;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameExif => {
                self.frame_recipe.show_exif = !self.frame_recipe.show_exif;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameLogo => {
                self.frame_recipe.show_logo_mark = !self.frame_recipe.show_logo_mark;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameDate => {
                self.frame_recipe.show_date = !self.frame_recipe.show_date;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameCamera => {
                self.frame_recipe.show_camera = !self.frame_recipe.show_camera;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameLens => {
                self.frame_recipe.show_lens = !self.frame_recipe.show_lens;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameExposure => {
                self.frame_recipe.show_exposure = !self.frame_recipe.show_exposure;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameFilmStock => {
                self.frame_recipe.show_film_stock = !self.frame_recipe.show_film_stock;
                self.rebuild_frame_preview();
            }
            Message::FrameCaptionChanged(s) => {
                self.frame_recipe.custom_caption = s;
                self.rebuild_frame_preview();
            }
            Message::FrameWatermarkChanged(s) => {
                self.frame_watermark_text = s;
                self.rebuild_frame_preview();
            }
            Message::SaveFramePreset => {
                let mut rec = self.frame_recipe.clone();
                rec.id = format!("preset-{}", Utc::now().timestamp_millis());
                if rec.name.trim().is_empty() {
                    rec.name = "Archival Preset".to_string();
                }
                self.core.domain.upsert_frame_recipe(rec);
                let _ = self.core.domain.save();
                self.set_toast("Saved archival frame preset");
            }
            Message::ApplyFramePreset(id) => {
                if let Some(rec) = self
                    .core
                    .domain
                    .state()
                    .frame_recipes
                    .iter()
                    .find(|r| r.id == id)
                    .cloned()
                {
                    self.frame_recipe = rec;
                    self.rebuild_frame_preview();
                    self.set_toast("Loaded saved frame preset");
                }
            }
            Message::DeleteFramePreset(id) => {
                let before = self.core.domain.state().frame_recipes.len();
                self.core
                    .domain
                    .state_mut()
                    .frame_recipes
                    .retain(|r| r.id != id);
                if self.core.domain.state().frame_recipes.len() < before {
                    let _ = self.core.domain.save();
                    self.set_toast("Removed frame preset");
                }
            }
            Message::ExportFramedPrint(as_png) => {
                if let Some(photo) = self.frame_photo().cloned() {
                    let (in_w, in_h) = self.frame_print_size.inches();
                    let target_edge = if self.frame_print_size == PrintSizeId::Original {
                        2048
                    } else {
                        ((in_w.max(in_h) * 240.0).round() as u32).clamp(1600, 4200)
                    };
                    self.ensure_thumbnail(photo.id, &photo.path, target_edge.min(2400));
                    let exif_line = self.build_frame_exif_line(&photo);
                    let wm = self.frame_watermark_text.clone();
                    let ext = if as_png { "png" } else { "jpg" };
                    let stem = Path::new(&photo.filename)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("framed");
                    if let Some(out) = rfd::FileDialog::new()
                        .set_title("Export Archival Framed Print")
                        .set_file_name(&format!("{stem}-framed.{ext}"))
                        .save_file()
                    {
                        if let Some(src) = self.rgba_cache.get(&photo.id) {
                            let mut work = src.clone();
                            if self.frame_soft_proof != SoftProofProfileId::Off {
                                let _ = apply_soft_proof_rgba(
                                    &mut work.bytes,
                                    self.frame_soft_proof,
                                    false,
                                );
                            }
                            let meta = FramePrintMeta {
                                exif_line: &exif_line,
                                watermark_text: &wm,
                                film_badge: "",
                                include_bleed: self.frame_include_bleed,
                                crop_marks: self.frame_include_bleed,
                            };
                            let buf = compose_framed_print_with_meta(
                                &work,
                                &self.frame_recipe,
                                target_edge,
                                &meta,
                            );
                            let res = if as_png {
                                buf.save_png(&out)
                            } else {
                                buf.save_jpeg(&out, 94)
                            };
                            match res {
                                Ok(()) => self.set_toast("Exported archival framed print"),
                                Err(e) => self.set_toast(format!("Frame export error: {e}")),
                            }
                        }
                    }
                }
            }
            Message::ExportFramedPrintTiff16 => {
                if let Some(photo) = self.frame_photo().cloned() {
                    let (in_w, in_h) = self.frame_print_size.inches();
                    let target_edge = if self.frame_print_size == PrintSizeId::Original {
                        2400
                    } else {
                        ((in_w.max(in_h) * 240.0).round() as u32).clamp(1600, 4200)
                    };
                    self.ensure_thumbnail(photo.id, &photo.path, target_edge.min(2400));
                    let exif_line = self.build_frame_exif_line(&photo);
                    let wm = self.frame_watermark_text.clone();
                    let stem = Path::new(&photo.filename)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("framed");
                    if let Some(out) = rfd::FileDialog::new()
                        .set_title("Export 16-bit Archival Print TIFF")
                        .set_file_name(&format!("{stem}-print-16bit.tiff"))
                        .save_file()
                    {
                        if let Some(src) = self.rgba_cache.get(&photo.id) {
                            let mut work = src.clone();
                            if self.frame_soft_proof != SoftProofProfileId::Off {
                                let _ = apply_soft_proof_rgba(
                                    &mut work.bytes,
                                    self.frame_soft_proof,
                                    false,
                                );
                            }
                            let meta = FramePrintMeta {
                                exif_line: &exif_line,
                                watermark_text: &wm,
                                film_badge: "",
                                include_bleed: self.frame_include_bleed,
                                crop_marks: self.frame_include_bleed,
                            };
                            let buf = compose_framed_print_with_meta(
                                &work,
                                &self.frame_recipe,
                                target_edge,
                                &meta,
                            );
                            match buf.save_tiff16(&out) {
                                Ok(()) => self.set_toast("Exported 16-bit Print TIFF master"),
                                Err(e) => self.set_toast(format!("TIFF16 export error: {e}")),
                            }
                        }
                    }
                }
            }
            Message::BatchFrameExport => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Select Output Folder for Batch Framed Prints")
                    .pick_folder()
                {
                    let total_photos = self.photos.len();
                    let list: Vec<(String, String, String, Option<RgbaBuffer>)> = self
                        .photos
                        .iter()
                        .take(24)
                        .map(|p| {
                            let exif_line = self.build_frame_exif_line(p);
                            let stem = Path::new(&p.filename)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("plate")
                                .to_string();
                            (
                                p.path.clone(),
                                exif_line,
                                stem,
                                self.rgba_cache.get(&p.id).cloned(),
                            )
                        })
                        .collect();
                    let wm = self.frame_watermark_text.clone();
                    let recipe = self.frame_recipe.clone();
                    let bleed = self.frame_include_bleed;
                    let soft_proof = self.frame_soft_proof;
                    self.set_toast(format!("Batch framing {} plates in background…", list.len()));
                    return spawn_blocking_task(
                        move || {
                            let dev = galleria_core::DevelopSession::default();
                            let empty_json = serde_json::json!({});
                            let mut exported = 0usize;
                            for (path, exif_line, stem, cached) in list {
                                let src_opt = if let Some(buf) = cached {
                                    Some(buf)
                                } else {
                                    let t = dev.next_ticket();
                                    dev.render_frame(t, &path, &empty_json, false, 1600, false)
                                        .ok()
                                        .flatten()
                                        .map(|f| RgbaBuffer {
                                            width: f.width,
                                            height: f.height,
                                            bytes: (*f.rgba).clone(),
                                        })
                                };
                                if let Some(mut work) = src_opt {
                                    if soft_proof != SoftProofProfileId::Off {
                                        let _ = apply_soft_proof_rgba(
                                            &mut work.bytes,
                                            soft_proof,
                                            false,
                                        );
                                    }
                                    let meta = FramePrintMeta {
                                        exif_line: &exif_line,
                                        watermark_text: &wm,
                                        film_badge: "",
                                        include_bleed: bleed,
                                        crop_marks: bleed,
                                    };
                                    let buf = compose_framed_print_with_meta(
                                        &work,
                                        &recipe,
                                        1600,
                                        &meta,
                                    );
                                    if buf
                                        .save_jpeg(&dir.join(format!("{stem}-framed.jpg")), 92)
                                        .is_ok()
                                    {
                                        exported += 1;
                                    }
                                }
                            }
                            if total_photos > 24 {
                                Ok(format!(
                                    "Batch framed {exported} prints (capped at first 24 of {total_photos})"
                                ))
                            } else {
                                Ok(format!("Batch framed {exported} archival prints"))
                            }
                        },
                        Message::BgTaskFinished,
                    );
                }
            }

            // ── Boards ───────────────────────────────────────────────────────
            Message::SelectBoardTemplate(tpl) => {
                self.board_config.template = tpl;
                if tpl == StoryboardTemplateId::ContactSheet4x3 {
                    self.board_config.paper_color = "#141518".to_string();
                    self.board_config.ink_color = "#E5B454".to_string();
                } else if self.board_config.paper_color == "#141518" {
                    self.board_config.paper_color = "#F7F3EA".to_string();
                    self.board_config.ink_color = "#1D1B18".to_string();
                }
                let needed = tpl.meta().slot_count;
                let old = self.board_slot_ids.clone();
                self.board_slot_ids = (0..needed)
                    .map(|i| {
                        old.get(i)
                            .copied()
                            .flatten()
                            .or_else(|| self.photos.get(i % self.photos.len().max(1)).map(|p| p.id))
                    })
                    .collect();
                self.board_transforms = vec![SlotTransform::default(); needed];
                self.board_active_slot = 0;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::SelectBoardSlot(idx) => {
                let max = self.board_config.template.meta().slot_count;
                if idx < max {
                    self.board_active_slot = idx;
                    self.rebuild_board_preview();
                }
            }
            Message::SelectBoardSlotAtNorm(nx, ny) => {
                let aspect = match self.board_config.template {
                    StoryboardTemplateId::DiptychH => 16.0 / 9.4,
                    StoryboardTemplateId::DiptychV => 4.0 / 5.0,
                    StoryboardTemplateId::TriptychClassic => 16.0 / 8.8,
                    StoryboardTemplateId::TriptychHero => 16.0 / 9.2,
                    StoryboardTemplateId::ZineSpread => 16.0 / 9.4,
                    StoryboardTemplateId::Carousel4x5 => 12.0 / 5.0,
                    StoryboardTemplateId::ContactSheet4x3 => 4.0 / 3.0,
                };
                let mut cfg = self.board_config.clone();
                cfg.show_header = false;
                cfg.margin_pct = cfg.margin_pct.clamp(0.4, 12.0);
                cfg.gap_pct = cfg.gap_pct.max(1.2);
                let w = 1000.0;
                let h = w / aspect;
                let px = nx.clamp(0.0, 1.0) * w;
                let py = ny.clamp(0.0, 1.0) * h;
                for slot in galleria_core::compute_board_slots(&cfg, w, h) {
                    if px >= slot.x && px <= slot.x + slot.width && py >= slot.y && py <= slot.y + slot.height {
                        self.board_active_slot = slot.index;
                        self.rebuild_board_preview();
                        break;
                    }
                }
            }
            Message::AssignPhotoToActiveSlot(photo_id) => {
                let needed = self.board_config.template.meta().slot_count.max(1);
                self.board_slot_ids.resize(needed, None);
                self.board_transforms.resize_with(needed, SlotTransform::default);
                self.board_active_slot = self.board_active_slot.min(needed - 1);
                self.board_slot_ids[self.board_active_slot] = Some(photo_id);
                self.board_active_slot = (self.board_active_slot + 1) % needed;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::SwapBoardSlots => {
                let len = self.board_slot_ids.len();
                if len >= 2 {
                    self.board_transforms.resize_with(len, SlotTransform::default);
                    let a = self.board_active_slot.min(len - 1);
                    let b = (a + 1) % len;
                    self.board_slot_ids.swap(a, b);
                    self.board_transforms.swap(a, b);
                    self.rebuild_board_preview();
                    self.persist_board();
                }
            }
            Message::ResetBoardSlotTransform => {
                if let Some(tf) = self.board_transforms.get_mut(self.board_active_slot) {
                    *tf = SlotTransform::default();
                    self.rebuild_board_preview();
                    self.persist_board();
                }
            }
            Message::SetBoardSlotZoom(z) => {
                if let Some(tf) = self.board_transforms.get_mut(self.board_active_slot) {
                    tf.zoom = z.clamp(1.0, 2.5);
                    self.rebuild_board_preview();
                    self.persist_board();
                }
            }
            Message::SetBoardSlotPanX(x) => {
                if let Some(tf) = self.board_transforms.get_mut(self.board_active_slot) {
                    tf.pan_x = x.clamp(-1.0, 1.0);
                    self.rebuild_board_preview();
                    self.persist_board();
                }
            }
            Message::SetBoardSlotPanY(y) => {
                if let Some(tf) = self.board_transforms.get_mut(self.board_active_slot) {
                    tf.pan_y = y.clamp(-1.0, 1.0);
                    self.rebuild_board_preview();
                    self.persist_board();
                }
            }
            Message::BoardSlotPanDelta(dx, dy) => {
                if let Some(tf) = self.board_transforms.get_mut(self.board_active_slot) {
                    tf.pan_x = (tf.pan_x + dx).clamp(-1.0, 1.0);
                    tf.pan_y = (tf.pan_y + dy).clamp(-1.0, 1.0);
                    self.rebuild_board_preview();
                    self.persist_board();
                }
            }
            Message::BoardTitleChanged(t) => {
                self.board_config.title = t;
                self.persist_board();
            }
            Message::BoardSubtitleChanged(s) => {
                self.board_config.subtitle = s;
                self.persist_board();
            }
            Message::ToggleBoardHeader => {
                self.board_config.show_header = !self.board_config.show_header;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::ToggleBoardNumbers => {
                self.board_config.show_frame_numbers = !self.board_config.show_frame_numbers;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::SetBoardPaper(paper, ink) => {
                self.board_config.paper_color = paper;
                self.board_config.ink_color = ink;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::SetBoardMargin(m) => {
                self.board_config.margin_pct = m;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::SetBoardGap(g) => {
                self.board_config.gap_pct = g;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::SetBoardCornerRadius(r) => {
                self.board_config.corner_radius = r;
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::ShuffleBoardPhotos => {
                if !self.photos.is_empty() {
                    let needed = self.board_config.template.meta().slot_count;
                    let offset = (Utc::now().timestamp_subsec_nanos() as usize) % self.photos.len();
                    self.board_slot_ids = (0..needed)
                        .map(|i| Some(self.photos[(offset + i) % self.photos.len()].id))
                        .collect();
                    self.rebuild_board_preview();
                    self.persist_board();
                }
            }
            Message::ExportBoardPng => {
                if let Some(out) = rfd::FileDialog::new()
                    .set_title("Export Editorial Storyboard PNG")
                    .set_file_name("galleria-board.png")
                    .save_file()
                {
                    let refs: Vec<Option<&RgbaBuffer>> = self
                        .board_slot_ids
                        .iter()
                        .map(|opt| opt.and_then(|id| self.rgba_cache.get(&id)))
                        .collect();
                    let buf = compose_board_image(
                        &self.board_config,
                        &refs,
                        &self.board_transforms,
                        None,
                        2400,
                    );
                    match buf.save_png(&out) {
                        Ok(()) => self.set_toast("Exported high-res storyboard PNG"),
                        Err(e) => self.set_toast(format!("Board export failed: {e}")),
                    }
                }
            }
            Message::ExportCarouselSlides => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Export 3-Slide 4:5 Instagram Carousel")
                    .pick_folder()
                {
                    let owned_srcs: Vec<Option<RgbaBuffer>> = self
                        .board_slot_ids
                        .iter()
                        .map(|opt| opt.and_then(|id| self.rgba_cache.get(&id).cloned()))
                        .collect();
                    let cfg = self.board_config.clone();
                    let tfs = self.board_transforms.clone();
                    self.set_toast("Rendering 4:5 Instagram carousel slides in background…");
                    return spawn_blocking_task(
                        move || {
                            let refs: Vec<Option<&RgbaBuffer>> =
                                owned_srcs.iter().map(|o| o.as_ref()).collect();
                            let full = compose_board_image(&cfg, &refs, &tfs, None, 3240);
                            let slide_w = full.width / 3;
                            let mut ok = 0;
                            for s in 0..3u32 {
                                let mut slide = RgbaBuffer::filled(
                                    slide_w,
                                    full.height,
                                    [255, 255, 255, 255],
                                );
                                for y in 0..full.height {
                                    let src_row = ((y * full.width + s * slide_w) * 4) as usize;
                                    let dst_row = (y * slide_w * 4) as usize;
                                    let len = (slide_w * 4) as usize;
                                    slide.bytes[dst_row..dst_row + len]
                                        .copy_from_slice(&full.bytes[src_row..src_row + len]);
                                }
                                if slide
                                    .save_png(&dir.join(format!("carousel-slide-0{}.png", s + 1)))
                                    .is_ok()
                                {
                                    ok += 1;
                                }
                            }
                            Ok(format!("Exported {ok}/3 seamless 4:5 carousel slides"))
                        },
                        Message::BgTaskFinished,
                    );
                }
            }

            // ── Exhibit ──────────────────────────────────────────────────────
            Message::SetExhibitMood(mood) => {
                self.exhibit_mood = mood;
                if let Some(scene) = self.core.domain.state_mut().exhibitions.first_mut() {
                    scene.mood = mood;
                }
                let _ = self.core.domain.save();
            }
            Message::ToggleExhibitWallSync => {
                self.exhibit_wall_sync = !self.exhibit_wall_sync;
                self.refresh_exhibit_ambient();
            }
            Message::ExportExhibitMonograph => {
                if let Some(out) = rfd::FileDialog::new()
                    .set_title("Export Self-Contained Exhibition Monograph")
                    .set_file_name("galleria-monograph.html")
                    .save_file()
                {
                    let total_photos = self.photos.len();
                    let list: Vec<(PhotoSummary, Option<RgbaBuffer>)> = self
                        .photos
                        .iter()
                        .take(24)
                        .map(|p| (p.clone(), self.rgba_cache.get(&p.id).cloned()))
                        .collect();
                    self.set_toast(format!(
                        "Generating Exhibition Monograph ({} plates) in background…",
                        list.len()
                    ));
                    return spawn_blocking_task(
                        move || {
                            let esc = |s: &str| -> String {
                                s.replace('&', "&amp;")
                                    .replace('<', "&lt;")
                                    .replace('>', "&gt;")
                                    .replace('"', "&quot;")
                                    .replace('\'', "&#39;")
                            };
                            let dev = galleria_core::DevelopSession::default();
                            let empty_json = serde_json::json!({});
                            let rendered_count = list.len();
                            let mut items = String::new();
                            for (i, (p, cached)) in list.into_iter().enumerate() {
                                let buf_opt = if let Some(b) = cached {
                                    Some(b)
                                } else {
                                    let t = dev.next_ticket();
                                    dev.render_frame(t, &p.path, &empty_json, false, 960, false)
                                        .ok()
                                        .flatten()
                                        .map(|f| RgbaBuffer {
                                            width: f.width,
                                            height: f.height,
                                            bytes: (*f.rgba).clone(),
                                        })
                                };
                                let b64_img = buf_opt
                                    .and_then(|buf| buf.to_jpeg_bytes(88).ok())
                                    .map(|bytes| {
                                        format!(
                                            "<img src=\"data:image/jpeg;base64,{}\" alt=\"{}\" style=\"width:100%;height:auto;border-radius:6px;display:block;margin-bottom:20px\"/>",
                                            BASE64_STD.encode(bytes),
                                            esc(&p.filename)
                                        )
                                    })
                                    .unwrap_or_default();
                                let stem = Path::new(&p.filename)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(&p.filename);
                                let meta_line = format!(
                                    "{} · {} × {}{}",
                                    esc(&p.folder_rel),
                                    p.width,
                                    p.height,
                                    p.camera
                                        .as_deref()
                                        .map(|c| format!(" · {}", esc(c)))
                                        .unwrap_or_default()
                                );
                                items.push_str(&format!(
                                    "<article class='plate' id='plate-{}' style='margin:48px 0;padding:32px;background:#fff;border-radius:12px;box-shadow:0 16px 40px rgba(0,0,0,.08)'>\
                                    <div style='font-family:monospace;font-size:11px;letter-spacing:.18em;color:#888;margin-bottom:14px'>PLATE {:02}</div>\
                                    {b64_img}\
                                    <h2 style='font-family:Georgia,serif;margin:8px 0 6px'>{}</h2>\
                                    <p style='font-family:monospace;font-size:12px;color:#666'>{meta_line}</p></article>\n",
                                    i + 1,
                                    i + 1,
                                    esc(stem),
                                ));
                            }
                            let subtitle = if total_photos > rendered_count {
                                format!(
                                    "{rendered_count} Plates (first 24 of {total_photos}) · Curated in Galleria Expressive · Use ← / → keys"
                                )
                            } else {
                                format!(
                                    "{rendered_count} Plates · Curated in Galleria Expressive · Use ← / → keys"
                                )
                            };
                            let html = format!(
                                "<!doctype html><html><head><meta charset='utf-8'><title>Galleria Exhibition Monograph</title></head>\
                                <body style='max-width:860px;margin:64px auto;padding:0 24px;background:#f4f0e8;color:#1c1917'>\
                                <h1 style='font-family:Georgia,serif;font-size:40px;font-weight:400'>Galleria Exhibition Monograph</h1>\
                                <p style='font-family:monospace;font-size:12px;color:#666'>{subtitle}</p>{items}\
                                <script>let idx=0;const p=[...document.querySelectorAll('.plate')];addEventListener('keydown',e=>{{if(e.key==='ArrowRight')idx=Math.min(p.length-1,idx+1);else if(e.key==='ArrowLeft')idx=Math.max(0,idx-1);else return;p[idx]?.scrollIntoView({{behavior:'smooth',block:'center'}});}});</script>\
                                </body></html>"
                            );
                            match std::fs::write(&out, html) {
                                Ok(()) => {
                                    if total_photos > rendered_count {
                                        Ok(format!(
                                            "Exported Exhibition Monograph HTML (first {rendered_count} of {total_photos} plates)"
                                        ))
                                    } else {
                                        Ok("Exported self-contained Exhibition Monograph HTML".into())
                                    }
                                }
                                Err(e) => Err(format!("Monograph export error: {e}")),
                            }
                        },
                        Message::BgTaskFinished,
                    );
                }
            }
            Message::ExhibitStep(delta) => {
                if !self.photos.is_empty() {
                    let len = self.photos.len() as i32;
                    self.exhibit_index =
                        (self.exhibit_index as i32 + delta).rem_euclid(len) as usize;
                    self.refresh_exhibit_ambient();
                }
            }
            Message::ExhibitJump(idx) => {
                if idx < self.photos.len() {
                    self.exhibit_index = idx;
                    self.refresh_exhibit_ambient();
                }
            }
            Message::ToggleAutoWalk => self.auto_walk = !self.auto_walk,
            Message::AutoWalkTick => {
                if self.room == Room::Exhibit && self.auto_walk && !self.photos.is_empty() {
                    self.exhibit_index = (self.exhibit_index + 1) % self.photos.len();
                    self.refresh_exhibit_ambient();
                }
            }

            // ── Command Palette & Toast ──────────────────────────────────────
            Message::CommandQueryChanged(q) => self.command_query = q,
            Message::DismissToast => self.toast = None,
            Message::BgTaskFinished(res) => match res {
                Ok(msg) | Err(msg) => self.set_toast(msg),
            },
        }

        Task::none()
    }

    fn handle_keyboard(&mut self, ev: iced::keyboard::Event, is_ignored: bool) {
        let iced::keyboard::Event::KeyPressed { key, modifiers, .. } = ev else {
            return;
        };
        self.handle_key_press(key, modifiers, is_ignored);
    }

    pub(crate) fn handle_key_press(
        &mut self,
        key: iced::keyboard::Key,
        modifiers: iced::keyboard::Modifiers,
        is_ignored: bool,
    ) {
        use iced::keyboard::{key::Named, Key};

        if modifiers.command() {
            if let Key::Character(ref c) = key {
                match c.to_ascii_lowercase().as_str() {
                    "k" => {
                        self.modal = if self.modal == Some(ActiveModal::CommandPalette) {
                            None
                        } else {
                            self.command_query.clear();
                            Some(ActiveModal::CommandPalette)
                        };
                        return;
                    }
                    "z" if is_ignored => {
                        if modifiers.shift() {
                            let _ = self.update(Message::RedoCatalog);
                        } else {
                            let _ = self.update(Message::UndoCatalog);
                        }
                        return;
                    }
                    "s" if self.room == Room::Darkroom => {
                        let _ = self.update(Message::SaveDarkroomEdits);
                        return;
                    }
                    _ => {}
                }
            }
        }

        if let Key::Named(Named::Escape) = key {
            if self.modal.is_some() {
                self.modal = None;
            } else if self.detail_photo_id.is_some() {
                self.detail_photo_id = None;
            } else if self.filter_popover_open {
                self.filter_popover_open = false;
            } else if self.room == Room::Darkroom {
                self.room = Room::Photos;
            }
            return;
        }

        if !is_ignored {
            return;
        }

        match key {
            Key::Named(Named::ArrowLeft) => {
                if self.detail_photo_id.is_some() {
                    let _ = self.update(Message::StepDetail(-1));
                } else if self.room == Room::Exhibit {
                    let _ = self.update(Message::ExhibitStep(-1));
                }
            }
            Key::Named(Named::ArrowRight) => {
                if self.detail_photo_id.is_some() {
                    let _ = self.update(Message::StepDetail(1));
                } else if self.room == Room::Exhibit {
                    let _ = self.update(Message::ExhibitStep(1));
                }
            }
            Key::Named(Named::Space) if self.room == Room::Exhibit && self.modal.is_none() => {
                self.auto_walk = !self.auto_walk;
            }
            Key::Character(ref c) if self.modal.is_none() => {
                match c.as_str() {
                    "\\" if self.room == Room::Darkroom => {
                        let _ = self.update(Message::SetCompareMode(CompareMode::Original));
                    }
                    "y" | "Y" if self.room == Room::Darkroom => {
                        let _ = self.update(Message::SetCompareMode(CompareMode::Split));
                    }
                    "o" | "O" if self.room == Room::Darkroom && self.darkroom_tab == DarkroomTab::Masks => {
                        let _ = self.update(Message::ToggleMaskOverlay);
                    }
                    "?" => {
                        self.modal = Some(ActiveModal::Shortcuts);
                    }
                    "1" | "2" | "3" | "4" | "5" | "0" => {
                        if let Some(id) = self.detail_photo_id.or(self.active_photo_id) {
                            let r = c.parse::<u8>().unwrap_or(0);
                            let _ = self.update(Message::SetPhotoRating(id, r));
                        }
                    }
                    "p" | "P" => {
                        if let Some(id) = self.detail_photo_id.or(self.hovered_photo_id).or(self.active_photo_id) {
                            let _ = self.update(Message::SetPhotoFlag(id, "pick".into()));
                        }
                    }
                    "x" | "X" => {
                        if let Some(id) = self.detail_photo_id.or(self.hovered_photo_id).or(self.active_photo_id) {
                            let _ = self.update(Message::SetPhotoFlag(id, "reject".into()));
                        }
                    }
                    "i" | "I" if self.detail_photo_id.is_some() => {
                        let _ = self.update(Message::ToggleDetailInfo);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    pub fn board_templates(&self) -> &'static [galleria_core::StoryboardTemplateMeta] {
        STORYBOARD_TEMPLATES
    }
}
