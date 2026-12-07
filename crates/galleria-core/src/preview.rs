//! Disposable thumbnail & preview cache built on `lightcraft-preview` (#70).
//!
//! Policy:
//! - Thumbnails and preview frames are **strictly derived caches**.
//! - Deleting the on-disk cache directory is always safe; items rebuild cleanly on demand.
//! - Content-hashed keys (`Hash128` via SipHash-1-3) combine source path, file length/mtime,
//!   requested max edge, and optional develop fingerprint so stale thumbnails never display.

use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use lightcraft_engine::media::RawDecode;
use lightcraft_pipeline::{render, Quality, RenderRequest};
use lightcraft_preview::{Hash128, Hasher128, PreviewCache};
use lightcraft_raster::Rgba8;
use thiserror::Error;

/// Default in-memory LRU budget (128 MiB of RGBA8 thumbnails).
pub const DEFAULT_MEM_BUDGET_BYTES: usize = 128 * 1024 * 1024;

/// Default on-disk `.lcthumb` cache budget (512 MiB).
pub const DEFAULT_DISK_BUDGET_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum PreviewError {
    #[error("failed to read image '{path}': {source}")]
    ReadFailed {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to decode thumbnail for '{path}': {reason}")]
    DecodeFailed { path: String, reason: String },
}

/// Decoded RGBA8 thumbnail frame ready for direct texture upload in `iced` or Android.
#[derive(Debug, Clone)]
pub struct ThumbnailFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
    pub key: Hash128,
}

/// Thread-safe, disposable thumbnail cache backed by `lightcraft_preview::PreviewCache`.
pub struct ThumbnailService {
    cache: Arc<PreviewCache>,
}

impl ThumbnailService {
    /// Memory-only thumbnail cache (ideal for tests or ephemeral sessions).
    pub fn memory_only(mem_budget_bytes: usize) -> Self {
        Self {
            cache: Arc::new(PreviewCache::memory(mem_budget_bytes.max(1024 * 1024))),
        }
    }

    /// Memory LRU + sharded `.lcthumb` disk cache under `cache_dir`.
    pub fn with_disk(cache_dir: &Path, mem_budget_bytes: usize, disk_budget_bytes: u64) -> Self {
        Self {
            cache: Arc::new(PreviewCache::with_disk(
                mem_budget_bytes.max(1024 * 1024),
                cache_dir,
                disk_budget_bytes.max(8 * 1024 * 1024),
            )),
        }
    }

    /// Deterministic 128-bit cache key incorporating path, file mtime/size, max edge, and
    /// optional develop settings tag.
    pub fn cache_key(path: &Path, max_edge: u32, develop_tag: Option<&str>) -> Hash128 {
        let mut h = Hasher128::new();
        h.str(path.to_string_lossy().as_ref());
        h.u64(u64::from(max_edge));
        if let Ok(meta) = std::fs::metadata(path) {
            h.u64(meta.len());
            if let Ok(mtime) = meta.modified() {
                if let Ok(dur) = mtime.duration_since(UNIX_EPOCH) {
                    h.u64(dur.as_secs());
                    h.u64(u64::from(dur.subsec_nanos()));
                }
            }
        }
        if let Some(tag) = develop_tag {
            h.str(tag);
        }
        h.finish()
    }

    /// Returns a cached thumbnail if present in memory or on disk without touching the source file.
    pub fn get_cached(&self, key: Hash128) -> Option<ThumbnailFrame> {
        let img = self.cache.get(key)?;
        Some(rgba8_to_frame(key, &img))
    }

    /// Returns a thumbnail from cache, or decodes & caches it via `lightcraft-codecs` /
    /// `lightcraft-engine` on cache miss.
    pub fn get_or_generate(
        &self,
        path: &Path,
        max_edge: u32,
        develop_tag: Option<&str>,
    ) -> Result<ThumbnailFrame, PreviewError> {
        let edge = max_edge.clamp(64, 2048);
        let key = Self::cache_key(path, edge, develop_tag);
        if let Some(hit) = self.get_cached(key) {
            return Ok(hit);
        }

        let bytes = std::fs::read(path).map_err(|source| PreviewError::ReadFailed {
            path: path.to_string_lossy().to_string(),
            source,
        })?;

        let rgba8 = decode_fast_thumbnail(&bytes, edge).map_err(|reason| {
            PreviewError::DecodeFailed {
                path: path.to_string_lossy().to_string(),
                reason,
            }
        })?;

        let arc = Arc::new(rgba8);
        // Use synchronous `put` so callers & tests can rely on immediate disk persistence,
        // while keeping memory LRU warm.
        self.cache.put(key, Arc::clone(&arc));
        Ok(rgba8_to_frame(key, &arc))
    }

    /// Clears all in-memory and on-disk thumbnails safely.
    pub fn clear(&self) {
        self.cache.clear();
    }

    /// Retires this cache instance when switching libraries so in-flight jobs cannot repopulate it.
    pub fn retire(&self) {
        self.cache.retire();
    }

    /// `(entry_count, bytes_used)` currently held in the in-memory LRU.
    pub fn mem_usage(&self) -> (usize, usize) {
        self.cache.mem_usage()
    }
}

fn rgba8_to_frame(key: Hash128, img: &Rgba8) -> ThumbnailFrame {
    let raw: &[u8] = bytemuck::cast_slice(&img.data);
    ThumbnailFrame {
        width: img.width as u32,
        height: img.height as u32,
        rgba: Arc::new(raw.to_vec()),
        key,
    }
}

fn decode_fast_thumbnail(bytes: &[u8], max_edge: u32) -> Result<Rgba8, String> {
    if let Ok(thumb) = lightcraft_codecs::decode_thumbnail(bytes, max_edge) {
        return Ok(thumb.image);
    }
    // Fallback for RAW / exotic formats: use LightCraft's reduced-resolution loader + draft render.
    let (src, info, _reduced) =
        lightcraft_engine::files::load_vec_reduced(bytes.to_vec(), max_edge as usize, RawDecode::default())?;
    let mut req = RenderRequest::fit(max_edge as usize, max_edge as usize);
    req.quality = Quality::Draft;
    let defaults = lightcraft_develop::DevelopSettings::default();
    let rendered = render(&src, &info, &defaults, &req);
    Ok(rendered.image)
}
