//! Headless, UI-agnostic Rust core for Galleria Expressive (#69, #70).
//!
//! Architectural boundary:
//! - `lightcraft-*` (v0.22.0) provides pixels, colour science, codecs, GPU pipeline, and op-log
//!   catalogue primitives.
//! - `galleria-core` owns Galleria's domain nouns & verbs (five rooms, Frame Atelier recipes,
//!   Boards/Storyboards, Exhibitions, Chronicle analytics, zero-cloud LAN sync protocol,
//!   persistence policy, and legacy SQLite migration).
//! - Native desktop (`iced`) and Android (`galleria-android-jni`) are presentation shells over
//!   this crate. No UI, widget, or windowing crates are allowed here.

#![forbid(unsafe_code)]

pub mod catalog;
pub mod develop;
pub mod domain;
pub mod framing;
#[cfg(feature = "sqlite-migrate")]
pub mod migration;
pub mod preview;
pub mod service;
pub mod sync;

pub use catalog::{
    AlbumSummary, CatalogError, ImportProgress, ImportReport, LibraryCatalog, LibraryQuery,
    LibrarySort, LibrarySortField, LibraryStats, PhotoDetail, PhotoSummary, PhotoVariantSummary,
    TagSummary, FAVORITE_KEYWORD, SNAPSHOT_LOG_BYTES_THRESHOLD, SNAPSHOT_LOG_RECORD_THRESHOLD,
};
pub use develop::{
    normalize_legacy_edit_params, parse_develop_settings, BinaryPreviewFrame, DevelopSession,
    ExportFormatOptions, HistogramSnapshot, InProcessFrame, LoadedMeta, PreviewResult,
    ENGINE_VERSION,
};
pub use domain::{
    compute_board_slots, AutoWalkConfig, BoardConfig, BoardProject, BoardSlot, ChronicleBucket,
    DomainError, DomainState, DomainStore, ExhibitionMood, ExhibitionScene, FrameAspectPreset,
    FrameRecipe, FrameTemplateDescriptor, FrameTemplateId, GearAnalytics, GeoCluster,
    PortableRecipeFile, Room, SavedCustomLut, SlotTransform, SmartAlbum, SmartAlbumOrientation,
    SmartAlbumRule, StoryboardTemplateId, StoryboardTemplateMeta, UiPreferences, WatermarkLayer,
    DOMAIN_SCHEMA_VERSION, FRAME_TEMPLATES, PORTABLE_RECIPE_SCHEMA_VERSION, STORYBOARD_TEMPLATES,
};
#[cfg(feature = "sqlite-migrate")]
pub use migration::{migrate_sqlite_to_catalog, MigrationError, MigrationReport};
pub use preview::{PreviewError, ThumbnailFrame, ThumbnailService};
pub use service::{CoreError, GalleriaCore};
pub use sync::{
    apply_peer_bundle, build_photo_sync_key, constant_time_eq, export_bundle, is_private_lan_ipv4,
    LanSyncBundle, SyncMergeReport, SyncedPhotoRecord, SyncedRecipeRecord, LAN_SYNC_SCHEMA_V1,
};
