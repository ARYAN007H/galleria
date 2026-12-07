//! Backwards-compatible re-exports of Frame Atelier & Watermark recipe types.
//!
//! Canonical definitions live in [`crate::domain`].

pub use crate::domain::{
    FrameAspectPreset, FrameRecipe, FrameTemplateDescriptor, FrameTemplateId, PortableRecipeFile,
    WatermarkLayer, FRAME_TEMPLATES,
};
