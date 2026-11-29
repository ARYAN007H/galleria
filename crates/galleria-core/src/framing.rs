//! Declarative Frame Atelier & Watermark Recipe data contract.
//!
//! Shared between the Rust backend (for catalog persistence and sidecars)
//! and the TypeScript HiDPI compositor.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FrameTemplateId {
    None,
    LeicaMinimal,
    FujiRecipe,
    HasselbladPro,
    PolaroidSx70,
    MuseumMat,
    FilmStrip35mm,
    GalleryShadow,
}

impl Default for FrameTemplateId {
    fn default() -> Self {
        Self::LeicaMinimal
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatermarkLayer {
    pub id: String,
    pub kind: String, // "text" | "signature" | "logo"
    pub text: String,
    pub font_family: String,
    pub color: String,
    pub x: f32, // normalized 0..1
    pub y: f32, // normalized 0..1
    pub scale: f32,
    pub rotation: f32,
    pub opacity: f32,
    pub blend_mode: String,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameRecipe {
    pub template_id: FrameTemplateId,
    pub aspect_ratio: String, // "original" | "4:5" | "1:1" | "16:9" | "3:2"
    pub border_scale: f32,
    pub paper_tone: String, // "alabaster" | "pure-white" | "obsidian" | "warm-linen"
    pub paper_grain: f32,
    pub show_exif: bool,
    pub show_camera_brand: bool,
    pub custom_title: String,
    pub custom_subtitle: String,
    pub accent_dot: bool,
    #[serde(default)]
    pub watermarks: Vec<WatermarkLayer>,
}
