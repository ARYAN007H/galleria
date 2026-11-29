//! Headless, UI-agnostic Rust core for Galleria Expressive 2.0.
//!
//! All image decoding, LightCraft v0.21 GPU develop rendering, framing/watermark
//! recipe serialization, XMP sidecars, and Lightroom catalog imports live here
//! so the Tauri 2 shell (and any future native GPUI shell) stays thin and clean.

pub mod develop;
pub mod framing;

pub use develop::{
    BinaryPreviewFrame, DevelopSession, ExportFormatOptions, HistogramSnapshot, LoadedMeta,
    PreviewResult,
};
pub use framing::{FrameRecipe, FrameTemplateId, WatermarkLayer};
