//! Application state, messages, and real `galleria-core` orchestration for `galleria-ui`.
//!
//! Connects directly to:
//! - `GalleriaCore` (op-log `LibraryCatalog` + `DomainStore` + LightCraft v0.22.0 `DevelopSession` + `ThumbnailService`)
//! - `migrate_sqlite_to_catalog` (one-way read-only v0.27.x SQLite migration)
//! - `export_bundle` / `apply_peer_bundle` (zero-cloud LAN sync LWW translation)
//! - Pure-Rust `compositor` for Frame Atelier & Boards live rendering + PNG/JPEG export
//! - `animate::Spring` continuous spring motion for zoom/room transitions

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use animate::{Clock, Spring, SpringSpec};
use chrono::Utc;
use galleria_core::{
    apply_peer_bundle, export_bundle, migrate_sqlite_to_catalog, BoardConfig, BoardProject,
    ChronicleBucket, ExhibitionMood, ExportFormatOptions, FrameAspectPreset, FrameRecipe,
    FrameTemplateId, GalleriaCore, GearAnalytics, GeoCluster, HistogramSnapshot, LanSyncBundle,
    LibraryQuery, LibrarySort, LibrarySortField, PhotoSummary, Room, SlotTransform,
    StoryboardTemplateId, FRAME_TEMPLATES, STORYBOARD_TEMPLATES,
};
use iced::widget::image;
use iced::Task;
use lightcraft_catalog::Flag;

use crate::compositor::{
    builtin_film_recipes, compose_board_image, compose_board_image_preview, compose_framed_print,
    compose_framed_print_preview, cover_rounded_buffer, generate_sample_plates,
    round_rgba_corners_in_place, FilmRecipePreset, RgbaBuffer,
};
use crate::theme::{AccentChoice, PaletteTokens, SurfacePalette, ThemeMode};

// ── UI Enums ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GalleryViewMode {
    #[default]
    Wall,
    Expressive,
    Mosaic,
    ContactSheet,
    List,
}

impl GalleryViewMode {
    pub const ALL: [Self; 5] = [
        Self::Wall,
        Self::Expressive,
        Self::Mosaic,
        Self::ContactSheet,
        Self::List,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wall => "Wall",
            Self::Expressive => "Expressive",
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
    Exif,
    Watermark,
    Presets,
}

impl FrameTab {
    pub const ALL: [Self; 4] = [Self::Frames, Self::Exif, Self::Watermark, Self::Presets];

    pub fn label(self) -> &'static str {
        match self {
            Self::Frames => "Frames",
            Self::Exif => "EXIF",
            Self::Watermark => "Watermark",
            Self::Presets => "Presets",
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

// ── Darkroom Sliders (maps 1:1 to LightCraft v0.22.0 DevelopSettings JSON) ───

#[derive(Debug, Clone, PartialEq)]
pub struct DevelopSliders {
    pub bw: bool,
    pub hdr: bool,
    pub wb_preset: String,
    pub temp: f32,
    pub tint: f32,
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
    pub sharpening: f32,
    pub noise_reduction: f32,
    pub vignette: f32,
    pub grain_amount: f32,
    pub grain_size: f32,
    pub straighten: f32,
    pub rotation_90: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub crop_aspect: String,
    pub lens_blur_enabled: bool,
    pub lens_blur_amount: f32,
    pub active_recipe_id: Option<String>,
    pub recipe_strength: f32,
}

impl Default for DevelopSliders {
    fn default() -> Self {
        Self {
            bw: false,
            hdr: false,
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
            sharpening: 0.0,
            noise_reduction: 0.0,
            vignette: 0.0,
            grain_amount: 0.0,
            grain_size: 25.0,
            straighten: 0.0,
            rotation_90: 0,
            flip_h: false,
            flip_v: false,
            crop_aspect: "Original".to_string(),
            lens_blur_enabled: false,
            lens_blur_amount: 0.0,
            active_recipe_id: None,
            recipe_strength: 100.0,
        }
    }
}

impl DevelopSliders {
    pub fn to_lightcraft_json(&self) -> serde_json::Value {
        let sat = if self.bw { -100.0 } else { self.saturation };
        serde_json::json!({
            "wb": {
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
            "color": {
                "vibrance": self.vibrance,
                "saturation": sat,
                "clarity": self.clarity,
                "texture": self.texture,
                "dehaze": self.dehaze
            },
            "detail": {
                "sharpening": self.sharpening,
                "noise_reduction": self.noise_reduction
            },
            "effects": {
                "vignette_amount": self.vignette,
                "grain_amount": self.grain_amount,
                "grain_size": self.grain_size
            },
            "hdr": {
                "enabled": self.hdr
            },
            "crop": {
                "angle": self.straighten,
                "rotation": self.rotation_90,
                "flip_h": self.flip_h,
                "flip_v": self.flip_v
            },
            "lens_blur": {
                "enabled": self.lens_blur_enabled,
                "amount": self.lens_blur_amount,
                "bokeh_shape": "circle",
                "bokeh_boost": 30.0,
                "focal_range": 35.0,
                "ai_focus": true
            }
        })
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
        s.temp = num("wb", "temp", 6500.0).clamp(2000.0, 15000.0);
        s.tint = num("wb", "tint", 0.0).clamp(-150.0, 150.0);
        s.exposure = num("light", "exposure", 0.0).clamp(-5.0, 5.0);
        s.contrast = num("light", "contrast", 0.0).clamp(-100.0, 100.0);
        s.highlights = num("light", "highlights", 0.0).clamp(-100.0, 100.0);
        s.shadows = num("light", "shadows", 0.0).clamp(-100.0, 100.0);
        s.whites = num("light", "whites", 0.0).clamp(-100.0, 100.0);
        s.blacks = num("light", "blacks", 0.0).clamp(-100.0, 100.0);
        s.vibrance = num("color", "vibrance", 0.0).clamp(-100.0, 100.0);
        s.saturation = num("color", "saturation", 0.0).clamp(-100.0, 100.0);
        s.bw = s.saturation <= -99.5;
        s.clarity = num("color", "clarity", 0.0).clamp(-100.0, 100.0);
        s.texture = num("color", "texture", 0.0).clamp(-100.0, 100.0);
        s.dehaze = num("color", "dehaze", 0.0).clamp(-100.0, 100.0);
        s.sharpening = num("detail", "sharpening", 0.0).clamp(0.0, 150.0);
        s.noise_reduction = num("detail", "noise_reduction", 0.0).clamp(0.0, 100.0);
        s.vignette = num("effects", "vignette_amount", 0.0).clamp(-100.0, 100.0);
        s.grain_amount = num("effects", "grain_amount", 0.0).clamp(0.0, 100.0);
        s.grain_size = num("effects", "grain_size", 25.0).clamp(0.0, 100.0);
        s.hdr = val
            .get("hdr")
            .and_then(|o| o.get("enabled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        s.straighten = num("crop", "angle", 0.0).clamp(-45.0, 45.0);
        s.lens_blur_enabled = val
            .get("lens_blur")
            .and_then(|o| o.get("enabled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        s.lens_blur_amount = num("lens_blur", "amount", 0.0).clamp(0.0, 100.0);
        s
    }

    pub fn apply_recipe(&mut self, recipe: &FilmRecipePreset, strength_pct: f32) {
        let base = Self::from_lightcraft_json(&recipe.settings);
        let t = (strength_pct / 100.0).clamp(0.0, 1.0);
        self.temp = 6500.0 + (base.temp - 6500.0) * t;
        self.tint = base.tint * t;
        self.exposure = base.exposure * t;
        self.contrast = base.contrast * t;
        self.highlights = base.highlights * t;
        self.shadows = base.shadows * t;
        self.whites = base.whites * t;
        self.blacks = base.blacks * t;
        self.vibrance = base.vibrance * t;
        self.saturation = base.saturation * t;
        self.bw = base.bw && t > 0.5;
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
    Sharpening,
    NoiseReduction,
    Vignette,
    GrainAmount,
    GrainSize,
    Straighten,
    LensBlurAmount,
}

// ── Messages ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum Message {
    // Navigation & Theme
    SwitchRoom(Room),
    ToggleThemeMode,
    SetPalette(SurfacePalette),
    SetAccent(AccentChoice),
    OpenModal(Option<ActiveModal>),
    KeyPressed(iced::keyboard::Event),
    TickSpring,

    // Photos Room
    SearchChanged(String),
    ToggleFilterPopover,
    SetViewMode(GalleryViewMode),
    SetCullFilter(CullFilter),
    SetSortField(LibrarySortField),
    ToggleEditedOnly,
    SelectAlbum(Option<u64>),
    ResetFilters,
    OpenDetail(u64),
    CloseDetail,
    StepDetail(i32),
    OpenInDarkroom(u64),
    OpenInFrame(u64),
    SetPhotoRating(u64, u8),
    SetPhotoFlag(u64, String),
    ToggleFavorite(u64),
    SoftDeletePhoto(u64),

    // Library Management, Migration & LAN Sync
    ImportFolderDialog,
    ImportSamplePlates,
    MigrateSqliteDialog,
    CreateAlbumInputChanged(String),
    CreateAlbumSubmit,
    ClearPreviewCache,
    ExportLanSyncBundle,
    ImportLanSyncBundle,

    // Darkroom
    SetDarkroomTab(DarkroomTab),
    SetCompareMode(CompareMode),
    SplitRatioChanged(f32),
    ZoomDelta(f32),
    ZoomReset,
    ToggleBw(bool),
    ToggleHdr,
    AutoEnhance,
    CycleWbPreset,
    SetSlider(SliderField, f32),
    ResetToneSection,
    ResetAllEdits,
    ToggleSectionLight,
    ToggleSectionDetail,
    ToggleSectionEffects,
    ToggleSectionOptics,
    ApplyFilmRecipe(String),
    RecipeStrengthChanged(f32),
    SetCropAspect(String),
    Rotate90(i32),
    FlipH,
    FlipV,
    ToggleLensBlur,
    AddVirtualCopy,
    CopyEdits,
    PasteEdits,
    SyncEditsToLibrary,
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
    RunExportDialog,

    // Frame Atelier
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
    ExportFramedPrint(bool), // true = PNG, false = JPEG
    BatchFrameExport,

    // Boards
    SelectBoardTemplate(StoryboardTemplateId),
    SelectBoardSlot(usize),
    AssignPhotoToActiveSlot(u64),
    SwapBoardSlots,
    ResetBoardSlotTransform,
    SetBoardSlotZoom(f32),
    SetBoardSlotPanX(f32),
    SetBoardSlotPanY(f32),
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
    ExhibitStep(i32),
    ExhibitJump(usize),
    ToggleAutoWalk,
    AutoWalkTick,

    // Command Palette
    CommandQueryChanged(String),
    DismissToast,
}

// ── Main Application State ────────────────────────────────────────────────────

pub struct AppState {
    pub core: GalleriaCore,
    pub library_dir: PathBuf,
    pub cache_dir: PathBuf,

    // Theme & Shell
    pub room: Room,
    pub theme_mode: ThemeMode,
    pub surface_palette: SurfacePalette,
    pub accent: AccentChoice,
    pub modal: Option<ActiveModal>,
    pub toast: Option<String>,
    pub spring_clock: Clock,
    pub zoom_spring: Spring<f32>,

    // Photos Room
    pub photos: Vec<PhotoSummary>,
    pub view_mode: GalleryViewMode,
    pub search_text: String,
    pub filter_popover_open: bool,
    pub cull_filter: CullFilter,
    pub sort_field: LibrarySortField,
    pub edited_only: bool,
    pub selected_album_id: Option<u64>,
    pub detail_photo_id: Option<u64>,
    pub new_album_name: String,

    // Cached decoded handles & RGBA buffers for fast UI rendering
    pub thumb_handles: HashMap<u64, image::Handle>,
    pub wall_thumbs: HashMap<u64, image::Handle>,
    pub square_thumbs: HashMap<u64, image::Handle>,
    pub strip_thumbs: HashMap<u64, image::Handle>,
    pub rgba_cache: HashMap<u64, RgbaBuffer>,

    // Darkroom
    pub active_photo_id: Option<u64>,
    pub darkroom_tab: DarkroomTab,
    pub compare_mode: CompareMode,
    pub split_ratio: f32,
    pub darkroom_zoom: f32,
    pub sliders: DevelopSliders,
    pub copied_sliders: Option<DevelopSliders>,
    pub darkroom_preview: Option<image::Handle>,
    pub darkroom_original: Option<image::Handle>,
    pub darkroom_histogram: Option<HistogramSnapshot>,
    pub show_shadow_clip: bool,
    pub show_highlight_clip: bool,
    pub section_light_open: bool,
    pub section_detail_open: bool,
    pub section_effects_open: bool,
    pub section_optics_open: bool,
    pub film_recipes: Vec<FilmRecipePreset>,

    // Export Dialog
    pub export_format: ExportFormatChoice,
    pub export_quality: u8,
    pub export_long_edge: u32,
    pub export_color_space: String,

    // Frame Atelier
    pub frame_tab: FrameTab,
    pub frame_photo_id: Option<u64>,
    pub frame_recipe: FrameRecipe,
    pub frame_watermark_text: String,
    pub frame_preview: Option<image::Handle>,

    // Boards
    pub board_config: BoardConfig,
    pub board_slot_ids: Vec<Option<u64>>,
    pub board_transforms: Vec<SlotTransform>,
    pub board_active_slot: usize,
    pub board_preview: Option<image::Handle>,

    // Exhibit
    pub exhibit_mood: ExhibitionMood,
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

        let core = GalleriaCore::open(&library_dir, &cache_dir)
            .or_else(|_| GalleriaCore::in_memory())
            .expect("GalleriaCore initialization must succeed");

        let mut app = Self {
            core,
            library_dir,
            cache_dir,
            room: Room::Photos,
            theme_mode: cfg.theme_mode.unwrap_or(ThemeMode::Light),
            surface_palette: SurfacePalette::Coral,
            accent: AccentChoice::Indigo,
            modal: None,
            toast: None,
            spring_clock: Clock::new(),
            zoom_spring: Spring::new(1.0).spec(SpringSpec::default()),
            photos: Vec::new(),
            view_mode: GalleryViewMode::Wall,
            search_text: String::new(),
            filter_popover_open: false,
            cull_filter: CullFilter::All,
            sort_field: LibrarySortField::CaptureDate,
            edited_only: false,
            selected_album_id: None,
            detail_photo_id: None,
            new_album_name: String::new(),
            thumb_handles: HashMap::new(),
            wall_thumbs: HashMap::new(),
            square_thumbs: HashMap::new(),
            strip_thumbs: HashMap::new(),
            rgba_cache: HashMap::new(),
            active_photo_id: None,
            darkroom_tab: DarkroomTab::Adjust,
            compare_mode: CompareMode::Single,
            split_ratio: 0.5,
            darkroom_zoom: 1.0,
            sliders: DevelopSliders::default(),
            copied_sliders: None,
            darkroom_preview: None,
            darkroom_original: None,
            darkroom_histogram: None,
            show_shadow_clip: false,
            show_highlight_clip: false,
            section_light_open: true,
            section_detail_open: false,
            section_effects_open: false,
            section_optics_open: false,
            film_recipes: builtin_film_recipes(),
            export_format: ExportFormatChoice::Jpeg,
            export_quality: 92,
            export_long_edge: 0,
            export_color_space: "srgb".to_string(),
            frame_tab: FrameTab::Frames,
            frame_photo_id: None,
            frame_recipe: FrameRecipe::default(),
            frame_watermark_text: String::new(),
            frame_preview: None,
            board_config: BoardConfig::default(),
            board_slot_ids: vec![None; 3],
            board_transforms: vec![SlotTransform::default(); 3],
            board_active_slot: 0,
            board_preview: None,
            exhibit_mood: ExhibitionMood::Daylight,
            exhibit_index: 0,
            auto_walk: false,
            command_query: String::new(),
        };

        // Load saved domain preferences if present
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

        // First launch experience: if library is completely empty, generate 6 exhibition plates
        // so the user immediately sees the exact Wall / Frame / Boards / Darkroom / Exhibit studio.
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
        }

        if cfg.initial_room != Room::Photos {
            let _ = app.update(Message::SwitchRoom(cfg.initial_room));
        }
        (app, Task::none())
    }

    pub fn tokens(&self) -> PaletteTokens {
        if self.room == Room::Darkroom {
            PaletteTokens::darkroom()
        } else {
            PaletteTokens::resolve(self.theme_mode, self.surface_palette, self.accent)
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
        self.warm_visible_thumbnails(24);
    }

    pub fn refresh_photos(&mut self) {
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
        self.warm_visible_thumbnails(24);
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
            self.ensure_thumbnail(id, &path, 720);
        }
    }

    pub fn ensure_thumbnail(&mut self, id: u64, path: &str, max_edge: u32) {
        if self.thumb_handles.contains_key(&id)
            && self.wall_thumbs.contains_key(&id)
            && self.square_thumbs.contains_key(&id)
            && self.strip_thumbs.contains_key(&id)
            && self.rgba_cache.contains_key(&id)
        {
            return;
        }
        if let Ok(frame) = self
            .core
            .thumbnails
            .get_or_generate(Path::new(path), max_edge, None)
        {
            let raw_buf = RgbaBuffer {
                width: frame.width,
                height: frame.height,
                bytes: (*frame.rgba).clone(),
            };
            let handle = image::Handle::from_rgba(
                frame.width,
                frame.height,
                (*frame.rgba).clone(),
            );
            // Pre-cropped anti-aliased rounded handles eliminate ContentFit::Cover bleed on all renderers
            let wall = cover_rounded_buffer(&raw_buf, 600, 360, 14.0);
            let sq = cover_rounded_buffer(&raw_buf, 112, 112, 22.0);
            let strip = cover_rounded_buffer(&raw_buf, 128, 92, 14.0);

            self.thumb_handles.insert(id, handle);
            self.wall_thumbs.insert(
                id,
                image::Handle::from_rgba(wall.width, wall.height, wall.bytes),
            );
            self.square_thumbs.insert(
                id,
                image::Handle::from_rgba(sq.width, sq.height, sq.bytes),
            );
            self.strip_thumbs.insert(
                id,
                image::Handle::from_rgba(strip.width, strip.height, strip.bytes),
            );
            self.rgba_cache.insert(id, raw_buf);
        }
    }

    fn load_photo_into_darkroom(&mut self, photo_id: u64) {
        self.active_photo_id = Some(photo_id);
        self.detail_photo_id = None;
        self.room = Room::Darkroom;
        self.darkroom_zoom = 1.0;
        self.zoom_spring.to(1.0);
        self.compare_mode = CompareMode::Single;

        if let Some(detail) = self.core.catalog.get_photo(photo_id) {
            self.sliders = DevelopSliders::from_lightcraft_json(&detail.develop);
            let path = detail.summary.path.clone();
            let _ = self.core.develop.load_source(&path);
            // Render original unmodified reference once
            let t0 = self.core.develop.next_ticket();
            if let Ok(Some(orig)) = self.core.develop.render_frame(
                t0,
                &path,
                &serde_json::json!({}),
                true,
                1400,
                false,
            ) {
                let mut orig_bytes = (*orig.rgba).clone();
                let rad = (orig.width.min(orig.height) as f32 * 0.020).clamp(10.0, 24.0);
                round_rgba_corners_in_place(&mut orig_bytes, orig.width, orig.height, rad);
                self.darkroom_original = Some(image::Handle::from_rgba(
                    orig.width,
                    orig.height,
                    orig_bytes,
                ));
            }
            self.render_darkroom_frame(false);
        }
    }

    fn render_darkroom_frame(&mut self, draft: bool) {
        let Some(photo) = self.active_photo().cloned() else {
            return;
        };
        let settings = self.sliders.to_lightcraft_json();
        let ticket = self.core.develop.next_ticket();
        let max_edge = if draft { 640 } else { 1500 };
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
                let rad = (frame.width.min(frame.height) as f32 * 0.020).clamp(10.0, 24.0);
                round_rgba_corners_in_place(&mut px, frame.width, frame.height, rad);
                self.darkroom_preview = Some(image::Handle::from_rgba(
                    frame.width,
                    frame.height,
                    px,
                ));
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
        if let Some(src) = self.rgba_cache.get(&photo.id) {
            let composed = compose_framed_print_preview(src, &self.frame_recipe, 860);
            self.frame_preview = Some(image::Handle::from_rgba(
                composed.width,
                composed.height,
                composed.bytes,
            ));
        }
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
                        if let Some(id) = self.active_photo_id.or_else(|| self.photos.first().map(|p| p.id)) {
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
                        if let Some(p) = self.photos.get(self.exhibit_index).cloned() {
                            self.ensure_thumbnail(p.id, &p.path, 1400);
                        }
                    }
                    Room::Photos => {
                        self.refresh_photos();
                    }
                }
            }
            Message::ToggleThemeMode => {
                self.theme_mode = match self.theme_mode {
                    ThemeMode::Light => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::Light,
                };
            }
            Message::SetPalette(p) => self.surface_palette = p,
            Message::SetAccent(a) => self.accent = a,
            Message::OpenModal(m) => {
                self.modal = m;
                if m == Some(ActiveModal::CommandPalette) {
                    self.command_query.clear();
                }
            }
            Message::TickSpring => {
                let t = self.spring_clock.advance(Duration::from_millis(16));
                let _ = self.zoom_spring.advance(t);
                self.darkroom_zoom = (*self.zoom_spring).clamp(0.5, 4.0);
            }
            Message::KeyPressed(ev) => {
                self.handle_keyboard(ev);
            }

            // ── Photos Room ──────────────────────────────────────────────────
            Message::SearchChanged(txt) => {
                self.search_text = txt;
                self.refresh_photos();
            }
            Message::ToggleFilterPopover => {
                self.filter_popover_open = !self.filter_popover_open;
            }
            Message::SetViewMode(m) => self.view_mode = m,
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
            Message::OpenDetail(id) => {
                self.detail_photo_id = Some(id);
                if let Some(p) = self.photos.iter().find(|p| p.id == id).cloned() {
                    self.ensure_thumbnail(p.id, &p.path, 1400);
                }
            }
            Message::CloseDetail => self.detail_photo_id = None,
            Message::StepDetail(delta) => {
                if let Some(curr) = self.detail_photo_id {
                    if let Some(idx) = self.photos.iter().position(|p| p.id == curr) {
                        let len = self.photos.len() as i32;
                        if len > 0 {
                            let next = (idx as i32 + delta).rem_euclid(len) as usize;
                            let next_p = self.photos[next].clone();
                            self.detail_photo_id = Some(next_p.id);
                            self.ensure_thumbnail(next_p.id, &next_p.path, 1400);
                        }
                    }
                }
            }
            Message::OpenInDarkroom(id) => self.load_photo_into_darkroom(id),
            Message::OpenInFrame(id) => {
                self.frame_photo_id = Some(id);
                self.detail_photo_id = None;
                self.room = Room::Frame;
                self.rebuild_frame_preview();
            }
            Message::SetPhotoRating(id, r) => {
                let _ = self.core.catalog.set_rating(id, r);
                self.refresh_photos();
            }
            Message::SetPhotoFlag(id, flag_str) => {
                let flag = match flag_str.as_str() {
                    "pick" => Flag::Pick,
                    "reject" => Flag::Reject,
                    _ => Flag::None,
                };
                let _ = self.core.catalog.set_flag(id, flag);
                self.refresh_photos();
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

            // ── Library Manager, SQLite Migration & LAN Sync ─────────────────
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
                if !clean.is_empty() {
                    if self.core.catalog.create_album(&clean).is_ok() {
                        self.new_album_name.clear();
                        self.set_toast(format!("Created album \"{clean}\""));
                    }
                }
            }
            Message::ClearPreviewCache => {
                self.core.thumbnails.clear();
                self.thumb_handles.clear();
                self.rgba_cache.clear();
                self.warm_visible_thumbnails(24);
                self.set_toast("Disposable preview cache cleared and rebuilding cleanly");
            }
            Message::ExportLanSyncBundle => {
                let bundle = export_bundle(
                    &self.core.catalog,
                    &self.core.domain,
                    "desktop-studio",
                    "Galleria Desktop",
                );
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Export Zero-Cloud LAN Sync Bundle")
                    .set_file_name("galleria-lan-sync.json")
                    .add_filter("Galleria LAN Sync", &["json"])
                    .save_file()
                {
                    match serde_json::to_vec_pretty(&bundle)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()))
                    {
                        Ok(()) => self.set_toast(format!(
                            "Exported {} LAN sync records",
                            bundle.records.len()
                        )),
                        Err(e) => self.set_toast(format!("LAN export failed: {e}")),
                    }
                }
            }
            Message::ImportLanSyncBundle => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Merge Peer LAN Sync Bundle (LWW Op-Batch)")
                    .add_filter("Galleria LAN Sync", &["json"])
                    .pick_file()
                {
                    let res = std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|raw| {
                            serde_json::from_str::<LanSyncBundle>(&raw).map_err(|e| e.to_string())
                        });
                    match res {
                        Ok(bundle) => match apply_peer_bundle(
                            &mut self.core.catalog,
                            &mut self.core.domain,
                            &bundle,
                        ) {
                            Ok(rep) => {
                                let _ = self.core.domain.save();
                                self.refresh_photos();
                                self.set_toast(format!(
                                    "LAN sync merged {} photos ({} ops, {} skipped older)",
                                    rep.updated_photos, rep.ops_applied, rep.skipped_older
                                ));
                            }
                            Err(e) => self.set_toast(format!("LAN merge error: {e}")),
                        },
                        Err(e) => self.set_toast(format!("Invalid LAN bundle: {e}")),
                    }
                }
            }

            // ── Darkroom ─────────────────────────────────────────────────────
            Message::SetDarkroomTab(t) => self.darkroom_tab = t,
            Message::SetCompareMode(m) => {
                self.compare_mode = if self.compare_mode == m && m != CompareMode::Single {
                    CompareMode::Single
                } else {
                    m
                };
            }
            Message::SplitRatioChanged(r) => self.split_ratio = r.clamp(0.05, 0.95),
            Message::ZoomDelta(d) => {
                let target = (self.darkroom_zoom + d).clamp(0.5, 4.0);
                self.zoom_spring.to(target);
                self.darkroom_zoom = target;
            }
            Message::ZoomReset => {
                self.zoom_spring.to(1.0);
                self.darkroom_zoom = 1.0;
            }
            Message::ToggleBw(bw) => {
                self.sliders.bw = bw;
                if bw {
                    self.sliders.saturation = -100.0;
                } else if self.sliders.saturation <= -99.0 {
                    self.sliders.saturation = 0.0;
                }
                self.render_darkroom_frame(false);
            }
            Message::ToggleHdr => {
                self.sliders.hdr = !self.sliders.hdr;
                self.render_darkroom_frame(false);
            }
            Message::AutoEnhance => {
                if let Some(photo) = self.active_photo().cloned() {
                    let cur = self.sliders.to_lightcraft_json();
                    match self.core.develop.auto_enhance(&photo.path, &cur) {
                        Ok(val) => {
                            self.sliders = DevelopSliders::from_lightcraft_json(&val);
                            self.sliders.wb_preset = "Auto".to_string();
                            self.render_darkroom_frame(false);
                            self.set_toast("Applied LightCraft Auto Tone & White Balance");
                        }
                        Err(e) => self.set_toast(format!("Auto enhance error: {e}")),
                    }
                }
            }
            Message::CycleWbPreset => {
                let presets: &[(&str, f32, f32)] = &[
                    ("As Shot", 6500.0, 0.0),
                    ("Daylight", 5500.0, 2.0),
                    ("Cloudy", 6500.0, 6.0),
                    ("Shade", 7500.0, 8.0),
                    ("Tungsten", 3200.0, -4.0),
                    ("Fluorescent", 4000.0, 18.0),
                    ("Flash", 5800.0, 0.0),
                ];
                let cur_idx = presets
                    .iter()
                    .position(|(n, _, _)| *n == self.sliders.wb_preset)
                    .unwrap_or(0);
                let (name, temp, tint) = presets[(cur_idx + 1) % presets.len()];
                self.sliders.wb_preset = name.to_string();
                self.sliders.temp = temp;
                self.sliders.tint = tint;
                self.render_darkroom_frame(false);
            }
            Message::SetSlider(field, val) => {
                match field {
                    SliderField::Temp => self.sliders.temp = val,
                    SliderField::Tint => self.sliders.tint = val,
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
                    SliderField::Saturation => {
                        self.sliders.saturation = val;
                        self.sliders.bw = val <= -99.5;
                    }
                    SliderField::Sharpening => self.sliders.sharpening = val,
                    SliderField::NoiseReduction => self.sliders.noise_reduction = val,
                    SliderField::Vignette => self.sliders.vignette = val,
                    SliderField::GrainAmount => self.sliders.grain_amount = val,
                    SliderField::GrainSize => self.sliders.grain_size = val,
                    SliderField::Straighten => self.sliders.straighten = val,
                    SliderField::LensBlurAmount => self.sliders.lens_blur_amount = val,
                }
                self.render_darkroom_frame(true);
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
                self.render_darkroom_frame(false);
                self.set_toast("Reset develop settings to neutral");
            }
            Message::ToggleSectionLight => self.section_light_open = !self.section_light_open,
            Message::ToggleSectionDetail => self.section_detail_open = !self.section_detail_open,
            Message::ToggleSectionEffects => {
                self.section_effects_open = !self.section_effects_open
            }
            Message::ToggleSectionOptics => self.section_optics_open = !self.section_optics_open,
            Message::ApplyFilmRecipe(id) => {
                if let Some(r) = self.film_recipes.iter().find(|r| r.id == id).cloned() {
                    self.sliders.apply_recipe(&r, self.sliders.recipe_strength);
                    self.render_darkroom_frame(false);
                    self.set_toast(format!("Applied {} recipe", r.name));
                }
            }
            Message::RecipeStrengthChanged(strength) => {
                self.sliders.recipe_strength = strength;
                if let Some(ref rid) = self.sliders.active_recipe_id.clone() {
                    if let Some(r) = self.film_recipes.iter().find(|r| r.id == rid).cloned() {
                        self.sliders.apply_recipe(&r, strength);
                        self.render_darkroom_frame(true);
                    }
                }
            }
            Message::SetCropAspect(aspect) => {
                self.sliders.crop_aspect = aspect;
                self.render_darkroom_frame(false);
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
            Message::ToggleLensBlur => {
                self.sliders.lens_blur_enabled = !self.sliders.lens_blur_enabled;
                if self.sliders.lens_blur_enabled && self.sliders.lens_blur_amount < 5.0 {
                    self.sliders.lens_blur_amount = 35.0;
                }
                self.render_darkroom_frame(false);
            }
            Message::AddVirtualCopy => {
                if let Some(id) = self.active_photo_id {
                    let name = format!("Look {}", Utc::now().format("%H:%M:%S"));
                    let json = self.sliders.to_lightcraft_json();
                    match self.core.catalog.add_variant(id, &name, &json) {
                        Ok(()) => self.set_toast(format!("Saved virtual copy \"{name}\"")),
                        Err(e) => self.set_toast(format!("Virtual copy failed: {e}")),
                    }
                }
            }
            Message::CopyEdits => {
                self.copied_sliders = Some(self.sliders.clone());
                self.set_toast("Copied develop adjustments");
            }
            Message::PasteEdits => {
                if let Some(copied) = self.copied_sliders.clone() {
                    self.sliders = copied;
                    self.render_darkroom_frame(false);
                    self.set_toast("Pasted develop adjustments");
                }
            }
            Message::SyncEditsToLibrary => {
                let json = self.sliders.to_lightcraft_json();
                let mut count = 0usize;
                for p in &self.photos {
                    if self
                        .core
                        .catalog
                        .set_develop_settings(p.id, &json, "Batch Sync")
                        .is_ok()
                    {
                        count += 1;
                    }
                }
                self.refresh_photos();
                self.set_toast(format!("Synced develop look to {count} photographs"));
            }
            Message::SaveDarkroomEdits => {
                if let Some(id) = self.active_photo_id {
                    let json = self.sliders.to_lightcraft_json();
                    match self
                        .core
                        .catalog
                        .set_develop_settings(id, &json, "Darkroom Save")
                    {
                        Ok(()) => {
                            self.refresh_photos();
                            self.set_toast("Saved develop edits to op-log journal");
                        }
                        Err(e) => self.set_toast(format!("Save failed: {e}")),
                    }
                }
            }
            Message::UndoCatalog => {
                if let Ok(true) = self.core.catalog.undo() {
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
            Message::ToggleShadowClip => self.show_shadow_clip = !self.show_shadow_clip,
            Message::ToggleHighlightClip => self.show_highlight_clip = !self.show_highlight_clip,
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
                            hdr_output: Some(self.sliders.hdr),
                            color_space: Some(self.export_color_space.clone()),
                        };
                        let json = self.sliders.to_lightcraft_json();
                        match self.core.develop.export_full(
                            &photo.path,
                            &json,
                            &opts,
                            &out_path.to_string_lossy(),
                        ) {
                            Ok(()) => {
                                self.modal = None;
                                self.set_toast(format!(
                                    "Exported {} via LightCraft v0.22.0",
                                    out_path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("photograph")
                                ));
                            }
                            Err(e) => self.set_toast(format!("Export failed: {e}")),
                        }
                    }
                }
            }

            // ── Frame Atelier ────────────────────────────────────────────────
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
            Message::ToggleFrameExif => {
                self.frame_recipe.show_exif = !self.frame_recipe.show_exif;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameLogo => {
                self.frame_recipe.show_logo_mark = !self.frame_recipe.show_logo_mark;
                self.rebuild_frame_preview();
            }
            Message::ToggleFrameDate => self.frame_recipe.show_date = !self.frame_recipe.show_date,
            Message::ToggleFrameCamera => {
                self.frame_recipe.show_camera = !self.frame_recipe.show_camera
            }
            Message::ToggleFrameLens => self.frame_recipe.show_lens = !self.frame_recipe.show_lens,
            Message::ToggleFrameExposure => {
                self.frame_recipe.show_exposure = !self.frame_recipe.show_exposure
            }
            Message::ToggleFrameFilmStock => {
                self.frame_recipe.show_film_stock = !self.frame_recipe.show_film_stock
            }
            Message::FrameCaptionChanged(s) => self.frame_recipe.custom_caption = s,
            Message::FrameWatermarkChanged(s) => self.frame_watermark_text = s,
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
            Message::ExportFramedPrint(as_png) => {
                if let Some(photo) = self.frame_photo().cloned() {
                    self.ensure_thumbnail(photo.id, &photo.path, 2048);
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
                            let buf = compose_framed_print(src, &self.frame_recipe, 2048);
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
            Message::BatchFrameExport => {
                if let Some(dir) = rfd::FileDialog::new()
                    .set_title("Select Output Folder for Batch Framed Prints")
                    .pick_folder()
                {
                    let mut exported = 0usize;
                    let list: Vec<(u64, String, String)> = self
                        .photos
                        .iter()
                        .take(12)
                        .map(|p| (p.id, p.path.clone(), p.filename.clone()))
                        .collect();
                    for (id, path, name) in list {
                        self.ensure_thumbnail(id, &path, 1600);
                        if let Some(src) = self.rgba_cache.get(&id) {
                            let buf = compose_framed_print(src, &self.frame_recipe, 1600);
                            let stem = Path::new(&name)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("plate");
                            if buf.save_jpeg(&dir.join(format!("{stem}-framed.jpg")), 92).is_ok() {
                                exported += 1;
                            }
                        }
                    }
                    self.set_toast(format!("Batch framed {exported} archival prints"));
                }
            }

            // ── Boards ───────────────────────────────────────────────────────
            Message::SelectBoardTemplate(tpl) => {
                self.board_config.template = tpl;
                let needed = tpl.meta().slot_count;
                let old = self.board_slot_ids.clone();
                self.board_slot_ids = (0..needed)
                    .map(|i| {
                        old.get(i)
                            .copied()
                            .flatten()
                            .or_else(|| self.photos.get(i).map(|p| p.id))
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
            Message::AssignPhotoToActiveSlot(photo_id) => {
                let needed = self.board_config.template.meta().slot_count;
                self.board_slot_ids.resize(needed, None);
                self.board_slot_ids[self.board_active_slot] = Some(photo_id);
                self.board_active_slot = (self.board_active_slot + 1) % needed.max(1);
                self.rebuild_board_preview();
                self.persist_board();
            }
            Message::SwapBoardSlots => {
                let len = self.board_slot_ids.len();
                if len >= 2 {
                    let a = self.board_active_slot;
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
                }
            }
            Message::SetBoardSlotPanX(x) => {
                if let Some(tf) = self.board_transforms.get_mut(self.board_active_slot) {
                    tf.pan_x = x.clamp(-1.0, 1.0);
                    self.rebuild_board_preview();
                }
            }
            Message::SetBoardSlotPanY(y) => {
                if let Some(tf) = self.board_transforms.get_mut(self.board_active_slot) {
                    tf.pan_y = y.clamp(-1.0, 1.0);
                    self.rebuild_board_preview();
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
            }
            Message::SetBoardGap(g) => {
                self.board_config.gap_pct = g;
                self.rebuild_board_preview();
            }
            Message::SetBoardCornerRadius(r) => {
                self.board_config.corner_radius = r;
                self.rebuild_board_preview();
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
                    let refs: Vec<Option<&RgbaBuffer>> = self
                        .board_slot_ids
                        .iter()
                        .map(|opt| opt.and_then(|id| self.rgba_cache.get(&id)))
                        .collect();
                    let full = compose_board_image(
                        &self.board_config,
                        &refs,
                        &self.board_transforms,
                        None,
                        3240,
                    );
                    let slide_w = full.width / 3;
                    let mut ok = 0;
                    for s in 0..3u32 {
                        let mut slide = RgbaBuffer::filled(slide_w, full.height, [255, 255, 255, 255]);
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
                    self.set_toast(format!("Exported {ok}/3 seamless 4:5 carousel slides"));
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
            Message::ExhibitStep(delta) => {
                if !self.photos.is_empty() {
                    let len = self.photos.len() as i32;
                    self.exhibit_index =
                        (self.exhibit_index as i32 + delta).rem_euclid(len) as usize;
                    if let Some(p) = self.photos.get(self.exhibit_index).cloned() {
                        self.ensure_thumbnail(p.id, &p.path, 1400);
                    }
                }
            }
            Message::ExhibitJump(idx) => {
                if idx < self.photos.len() {
                    self.exhibit_index = idx;
                    if let Some(p) = self.photos.get(idx).cloned() {
                        self.ensure_thumbnail(p.id, &p.path, 1400);
                    }
                }
            }
            Message::ToggleAutoWalk => self.auto_walk = !self.auto_walk,
            Message::AutoWalkTick => {
                if self.room == Room::Exhibit && self.auto_walk && !self.photos.is_empty() {
                    self.exhibit_index = (self.exhibit_index + 1) % self.photos.len();
                    if let Some(p) = self.photos.get(self.exhibit_index).cloned() {
                        self.ensure_thumbnail(p.id, &p.path, 1400);
                    }
                }
            }

            // ── Command Palette & Toast ──────────────────────────────────────
            Message::CommandQueryChanged(q) => self.command_query = q,
            Message::DismissToast => self.toast = None,
        }

        Task::none()
    }

    fn handle_keyboard(&mut self, ev: iced::keyboard::Event) {
        use iced::keyboard::{key::Named, Event, Key};
        let Event::KeyPressed { key, modifiers, .. } = ev else {
            return;
        };

        // Ctrl/Cmd shortcuts work everywhere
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
                    "z" => {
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

        match key {
            Key::Named(Named::Escape) => {
                if self.modal.is_some() {
                    self.modal = None;
                } else if self.detail_photo_id.is_some() {
                    self.detail_photo_id = None;
                } else if self.filter_popover_open {
                    self.filter_popover_open = false;
                } else if self.room == Room::Darkroom {
                    self.room = Room::Photos;
                }
            }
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
            Key::Character(ref c) if self.modal.is_none() && self.search_text.is_empty() => {
                match c.as_str() {
                    "\\" if self.room == Room::Darkroom => {
                        let _ = self.update(Message::SetCompareMode(CompareMode::Original));
                    }
                    "y" | "Y" if self.room == Room::Darkroom => {
                        let _ = self.update(Message::SetCompareMode(CompareMode::Split));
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
                        if let Some(id) = self.detail_photo_id {
                            let _ = self.update(Message::SetPhotoFlag(id, "pick".into()));
                        }
                    }
                    "x" | "X" => {
                        if let Some(id) = self.detail_photo_id {
                            let _ = self.update(Message::SetPhotoFlag(id, "reject".into()));
                        }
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
