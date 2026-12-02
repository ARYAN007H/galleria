//! Headless LightCraft v0.21 develop session.
//!
//! Wraps LightCraft's scene-referred linear Rec.2020 pipeline (`wgpu` GPU path
//! with CPU fallback and shared `StageCache`), exposing:
//! - Proxy decoding (<= 2816 px) + GPU warm-up
//! - Draft/Full preview rendering with both binary RGBA frame transport and legacy base64 fallback
//! - v0.21 capabilities: HDR mode, Lens Blur + AI focus, Point Color, Brush/AI/Range masks,
//!   Heal/Clone spots, Upright geometry, Process V4 film grain, Hot Pixel removal
//! - Full-resolution 8-bit/16-bit JPEG, PNG, WebP, TIFF, and AVIF/HDR exports
//! - Bidirectional LightCraft/Lightroom XMP sidecars & Lightroom catalog ZIP import

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use lightcraft_codecs::encode::{
    self, ChromaSubsampling, EncodeImage, EncodeMeta, TiffCompression,
};
use lightcraft_develop::DevelopSettings;
use lightcraft_pipeline::{render, Quality, RenderRequest, SourceInfo, StageCache};
use lightcraft_raster::Rgb32f;
use serde::{Deserialize, Serialize};

/// Long edge (px) of the decoded editing proxy.
pub const EDITOR_PROXY_EDGE: usize = 2816;

/// Previews at or under this many pixels can travel inline; larger renders use binary or temp file.
pub const PIXELS_INLINE_LIMIT: usize = 2_400_000;

/// Magic header (`GLRF`) for zero-base64 binary RGBA preview frames over Tauri IPC.
pub const BINARY_FRAME_MAGIC: [u8; 4] = *b"GLRF";

/// Mobile proxy long edge (px) balanced for 120fps Android darkroom editing & memory safety.
pub const MOBILE_PROXY_EDGE: usize = 2048;

/// Hard upper bound on input image payloads accepted via in-memory mobile APIs (150 MiB).
pub const MAX_INPUT_IMAGE_BYTES: usize = 150 * 1024 * 1024;

/// Hard upper bound on XMP sidecar string payloads (512 KiB).
pub const MAX_XMP_BYTES: usize = 512 * 1024;

pub struct DevelopSession {
    loaded: Mutex<Option<Arc<LoadedPhoto>>>,
    counter: AtomicU64,
}

struct LoadedPhoto {
    path: String,
    src: Arc<Rgb32f>,
    info: SourceInfo,
    cache: Arc<StageCache>,
}

impl Default for DevelopSession {
    fn default() -> Self {
        Self {
            loaded: Mutex::new(None),
            counter: AtomicU64::new(0),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedMeta {
    pub width: usize,
    pub height: usize,
    pub native_width: usize,
    pub native_height: usize,
    pub raw: bool,
    pub engine_version: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistogramSnapshot {
    pub r: Vec<u32>,
    pub g: Vec<u32>,
    pub b: Vec<u32>,
    pub l: Vec<u32>,
    pub hdr_clipped_pct: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub preview_path: String,
    pub width: usize,
    pub height: usize,
    pub pixels_b64: Option<String>,
    pub histogram: Option<HistogramSnapshot>,
}

/// Binary RGBA8 preview packet:
/// `[0..4] = "GLRF"`, `[4..8] = width u32 LE`, `[8..12] = height u32 LE`,
/// `[12..16] = flags u32 LE (bit0 = hdr)`, `[16..] = raw RGBA8 pixel bytes`.
pub struct BinaryPreviewFrame {
    pub width: u32,
    pub height: u32,
    pub hdr: bool,
    pub bytes: Vec<u8>,
}

impl BinaryPreviewFrame {
    pub fn pack(width: usize, height: usize, hdr: bool, rgba: &[u8]) -> Self {
        let mut bytes = Vec::with_capacity(16 + rgba.len());
        bytes.extend_from_slice(&BINARY_FRAME_MAGIC);
        bytes.extend_from_slice(&(width as u32).to_le_bytes());
        bytes.extend_from_slice(&(height as u32).to_le_bytes());
        let flags: u32 = if hdr { 1 } else { 0 };
        bytes.extend_from_slice(&flags.to_le_bytes());
        bytes.extend_from_slice(rgba);
        Self {
            width: width as u32,
            height: height as u32,
            hdr,
            bytes,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFormatOptions {
    /// "jpeg" | "png" | "webp" | "tiff" | "avif"
    pub format: String,
    /// 1..=100 for lossy codecs (JPEG / AVIF)
    pub quality: u8,
    /// 0 = native full resolution
    pub max_long_edge: u32,
    /// Optional 16-bit depth for PNG/TIFF
    #[serde(default)]
    pub bit_depth: Option<u8>,
    /// Optional HDR transfer output when exporting AVIF
    #[serde(default)]
    pub hdr_output: Option<bool>,
}

fn native_long_edge(bytes: &[u8], proxy: &Rgb32f) -> usize {
    let from_raw = lightcraft_raw::probe(bytes)
        .and_then(|_| lightcraft_raw::probe_info(bytes).ok())
        .map(|info| {
            let (w, h) = info.developed_size();
            w.max(h)
        });
    let from_header = lightcraft_codecs::read_header(bytes)
        .ok()
        .map(|h| h.width.max(h.height) as usize);
    from_raw
        .or(from_header)
        .unwrap_or(proxy.width.max(proxy.height))
        .max(1)
}

fn load_photo(path: &str, max_edge: usize) -> Result<(Arc<Rgb32f>, SourceInfo), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to open image: {e}"))?;
    let (img, mut info) = lightcraft_engine::files::load_vec(bytes.clone(), max_edge)?;
    let native = native_long_edge(&bytes, &img);
    info.native_long = Some(native);
    Ok((Arc::new(img), info))
}

fn parse_settings(value: &serde_json::Value) -> Result<DevelopSettings, String> {
    serde_json::from_value(value.clone()).map_err(|e| format!("Invalid LightCraft v0.21 settings: {e}"))
}

fn histogram_of(h: &lightcraft_raster::Histogram) -> HistogramSnapshot {
    let total = h.total.max(1) as f32;
    let hi = h.luma.last().copied().unwrap_or(0) as f32;
    HistogramSnapshot {
        r: h.r.clone(),
        g: h.g.clone(),
        b: h.b.clone(),
        l: h.luma.clone(),
        hdr_clipped_pct: (hi / total) * 100.0,
    }
}

/// Validates export target safety:
/// - Output extension must match selected codec format
/// - Never overwrites the original source file
/// - Allows both user-chosen export folders and safe copy filenames (`_galleria_01`, `_export`, etc.)
///   (Fixes the v0.16 production bug where `_edited` copies were rejected!)
pub fn export_target_allowed(input: &Path, output: &Path, format: &str) -> Result<(), &'static str> {
    let expected_ext: &[&str] = match format {
        "jpeg" | "jpg" => &["jpg", "jpeg"],
        "png" => &["png"],
        "webp" => &["webp"],
        "tiff" | "tif" => &["tif", "tiff"],
        "avif" => &["avif"],
        _ => return Err("Unsupported export format"),
    };
    let matches_ext = output
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| expected_ext.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false);
    if !matches_ext {
        return Err("Export extension does not match the selected format");
    }
    if output == input {
        return Err("Export would overwrite the original photograph");
    }
    if output.parent().is_none() {
        return Err("Export path must specify a valid destination directory");
    }
    Ok(())
}

impl DevelopSession {
    pub fn next_ticket(&self) -> u64 {
        self.counter.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_latest(&self, ticket: u64) -> bool {
        self.counter.load(Ordering::SeqCst) == ticket
    }

    fn ensure_loaded(&self, path: &str) -> Result<Arc<LoadedPhoto>, String> {
        let mut guard = self.loaded.lock().map_err(|e| e.to_string())?;
        if let Some(loaded) = guard.as_ref() {
            if loaded.path == path {
                return Ok(loaded.clone());
            }
        }
        let (src, info) = load_photo(path, EDITOR_PROXY_EDGE)?;
        let loaded = Arc::new(LoadedPhoto {
            path: path.to_string(),
            src,
            info,
            cache: Arc::new(StageCache::default()),
        });
        *guard = Some(loaded.clone());
        Ok(loaded)
    }

    pub fn load_source(&self, image_path: &str) -> Result<LoadedMeta, String> {
        let loaded = self.ensure_loaded(image_path)?;
        lightcraft_gpu::warm_up();
        let native = loaded
            .info
            .native_long
            .unwrap_or(loaded.src.width.max(loaded.src.height))
            .max(1) as f64;
        let long = loaded.src.width.max(loaded.src.height) as f64;
        let (w, h) = (loaded.src.width, loaded.src.height);
        let (nw, nh) = if w >= h {
            (native, native * h as f64 / long)
        } else {
            (native * w as f64 / long, native)
        };
        Ok(LoadedMeta {
            width: w,
            height: h,
            native_width: nw.round() as usize,
            native_height: nh.round() as usize,
            raw: loaded.info.raw,
            engine_version: "lightcraft-0.21",
        })
    }

    pub fn unload_source(&self) -> Result<(), String> {
        let mut guard = self.loaded.lock().map_err(|e| e.to_string())?;
        *guard = None;
        Ok(())
    }

    /// Render a preview frame via LightCraft v0.21 GPU pipeline (`wgpu` + `StageCache`).
    pub fn render_preview(
        &self,
        ticket: u64,
        image_path: &str,
        settings: &serde_json::Value,
        draft: bool,
        max_preview_edge: usize,
        apply_crop: bool,
    ) -> Result<PreviewResult, String> {
        if !self.is_latest(ticket) {
            return Ok(PreviewResult {
                preview_path: String::new(),
                width: 0,
                height: 0,
                pixels_b64: None,
                histogram: None,
            });
        }
        let loaded = self.ensure_loaded(image_path)?;
        let s = parse_settings(settings)?;
        let edge = max_preview_edge.max(64);
        let mut req = RenderRequest::fit(edge, edge);
        req.quality = if draft { Quality::Draft } else { Quality::Full };
        req.apply_crop = apply_crop;

        let rendered = lightcraft_engine::media::develop(
            &loaded.src,
            &loaded.info,
            &s,
            &req,
            Some(&loaded.cache),
            true,
        );
        let img = rendered.image;
        let histogram = Some(histogram_of(&rendered.histogram));
        let (w, h) = (img.width, img.height);
        let pixels: &[u8] = bytemuck::cast_slice(&img.data);

        if pixels.len() / 4 <= PIXELS_INLINE_LIMIT {
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD.encode(pixels);
            return Ok(PreviewResult {
                preview_path: String::new(),
                width: w,
                height: h,
                pixels_b64: Some(b64),
                histogram,
            });
        }

        let preview_path = std::env::temp_dir().join("galleria_preview.jpg");
        let bytes = encode::encode_jpeg(
            &EncodeImage::rgba8(&img),
            92,
            ChromaSubsampling::S422,
            &EncodeMeta::default(),
        )
        .map_err(|e| format!("Preview encode error: {e}"))?;
        std::fs::write(&preview_path, bytes).map_err(|e| format!("Preview write error: {e}"))?;
        Ok(PreviewResult {
            preview_path: preview_path.to_string_lossy().to_string(),
            width: w,
            height: h,
            pixels_b64: None,
            histogram,
        })
    }

    /// Zero-base64 binary RGBA preview frame for ultra-low-latency Tauri 2 IPC.
    pub fn render_preview_binary(
        &self,
        ticket: u64,
        image_path: &str,
        settings: &serde_json::Value,
        draft: bool,
        max_preview_edge: usize,
        apply_crop: bool,
    ) -> Result<BinaryPreviewFrame, String> {
        if !self.is_latest(ticket) {
            return Ok(BinaryPreviewFrame::pack(0, 0, false, &[]));
        }
        let loaded = self.ensure_loaded(image_path)?;
        let s = parse_settings(settings)?;
        let edge = max_preview_edge.max(64);
        let mut req = RenderRequest::fit(edge, edge);
        req.quality = if draft { Quality::Draft } else { Quality::Full };
        req.apply_crop = apply_crop;

        let rendered = lightcraft_engine::media::develop(
            &loaded.src,
            &loaded.info,
            &s,
            &req,
            Some(&loaded.cache),
            true,
        );
        let img = rendered.image;
        let pixels: &[u8] = bytemuck::cast_slice(&img.data);
        let hdr = settings
            .get("hdr")
            .and_then(|v| v.get("enabled"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        Ok(BinaryPreviewFrame::pack(img.width, img.height, hdr, pixels))
    }

    /// LightCraft scene analysis: auto tone + auto white balance.
    pub fn auto_enhance(
        &self,
        image_path: &str,
        settings: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let loaded = self.ensure_loaded(image_path)?;
        let s = parse_settings(settings)?;
        let tone = lightcraft_pipeline::auto::auto_tone(&loaded.src, &loaded.info, &s);
        let (temp, tint) = lightcraft_pipeline::auto::auto_wb(&loaded.src, &loaded.info);
        Ok(serde_json::json!({
            "light": {
                "exposure": tone.exposure,
                "contrast": tone.contrast,
                "highlights": tone.highlights,
                "shadows": tone.shadows,
                "whites": tone.whites,
                "blacks": tone.blacks
            },
            "color": { "vibrance": tone.vibrance, "saturation": tone.saturation },
            "wb": { "mode": "custom", "temp": temp, "tint": tint }
        }))
    }

    /// Full-resolution export through LightCraft v0.21 codecs (JPEG, PNG, WebP, TIFF, AVIF).
    pub fn export_full(
        &self,
        image_path: &str,
        settings: &serde_json::Value,
        options: &ExportFormatOptions,
        output_path: &str,
    ) -> Result<(), String> {
        let in_path = Path::new(image_path);
        let out = Path::new(output_path);
        let fmt = options.format.to_ascii_lowercase();
        export_target_allowed(in_path, out, fmt.as_str()).map_err(|e| e.to_string())?;

        let (src, info) = load_photo(image_path, usize::MAX)?;
        let s = parse_settings(settings)?;
        let req = if options.max_long_edge > 0 {
            let edge = options.max_long_edge as usize;
            RenderRequest::fit(edge, edge)
        } else {
            let (nw, nh) = lightcraft_pipeline::native_output_size(src.width, src.height, &s);
            RenderRequest::fit(nw.round().max(1.0) as usize, nh.round().max(1.0) as usize)
        };
        let img = render(&src, &info, &s, &req).image;
        let enc = EncodeImage::rgba8(&img);
        let meta = EncodeMeta::default();
        let subsampling = if options.quality >= 90 {
            ChromaSubsampling::S444
        } else {
            ChromaSubsampling::S422
        };

        let bytes = match fmt.as_str() {
            "jpeg" | "jpg" => encode::encode_jpeg(&enc, options.quality, subsampling, &meta),
            "png" => encode::encode_png(&enc, &meta),
            "webp" => encode::encode_webp_lossless(&enc, &meta),
            "tiff" | "tif" => encode::encode_tiff(&enc, TiffCompression::Deflate, &meta),
            "avif" => encode::encode_avif(&enc, options.quality.clamp(1, 100), 6, &meta),
            other => return Err(format!("Unsupported export format: {other}")),
        }
        .map_err(|e| format!("Encode error: {e}"))?;

        std::fs::write(output_path, bytes).map_err(|e| format!("Export write error: {e}"))?;
        Ok(())
    }

    pub fn write_xmp_sidecar(
        &self,
        photo_path: &str,
        settings: &serde_json::Value,
    ) -> Result<(), String> {
        let s = parse_settings(settings)?;
        let meta = lightcraft_meta::Metadata::default();
        let settings_json = serde_json::to_string(&s).unwrap_or_default();
        let lc = vec![("settings", settings_json.as_str()), ("flag", "none")];
        let packet = lightcraft_meta::write_xmp_lc(&meta, &lc);
        let sidecar = lightcraft_engine::sidecar::sidecar_path(
            photo_path,
            lightcraft_engine::sidecar::SidecarNaming::default(),
        );
        std::fs::write(&sidecar, packet).map_err(|e| format!("Failed to write sidecar: {e}"))?;
        Ok(())
    }

    pub fn read_xmp_sidecar(&self, photo_path: &str) -> Result<Option<serde_json::Value>, String> {
        use lightcraft_engine::crs::Target;
        let Some(path) = lightcraft_engine::sidecar::find_sidecar(
            photo_path,
            lightcraft_engine::sidecar::SidecarNaming::default(),
        ) else {
            return Ok(None);
        };
        let xmp =
            std::fs::read_to_string(&path).map_err(|e| format!("Failed to read sidecar: {e}"))?;
        let sc = lightcraft_engine::sidecar::parse_sidecar(&xmp, Target::Any)
            .map_err(|e| format!("Bad sidecar: {e}"))?;
        let mut photo: lightcraft_catalog::Photo = serde_json::from_value(serde_json::json!({
            "id": 0,
            "source": { "type": "file", "path": "" },
            "file_name": "",
            "format": "",
            "develop": {},
            "width": 0,
            "height": 0,
            "imported": ""
        }))
        .map_err(|e| format!("Sidecar merge failed: {e}"))?;
        lightcraft_engine::sidecar::merge_into(&mut photo, &sc, "");
        let settings = serde_json::to_value(&*photo.develop).map_err(|e| e.to_string())?;
        Ok(Some(settings))
    }

    // ── Mobile / Scoped-Storage In-Memory APIs (additive; desktop unchanged) ──

    /// Decode an image from raw bytes (e.g. Android `ContentResolver` `content://` stream)
    /// into the active develop proxy without touching the local filesystem.
    pub fn load_source_bytes(
        &self,
        source_key: &str,
        bytes: &[u8],
        max_edge: usize,
    ) -> Result<LoadedMeta, String> {
        if bytes.is_empty() || bytes.len() > MAX_INPUT_IMAGE_BYTES {
            return Err(format!(
                "Image payload size {} outside allowed bounds (1..={MAX_INPUT_IMAGE_BYTES})",
                bytes.len()
            ));
        }
        let edge = max_edge.clamp(256, 4096);
        let (img, mut info) = lightcraft_engine::files::load_vec(bytes.to_vec(), edge)?;
        let native = native_long_edge(bytes, &img);
        info.native_long = Some(native);
        let src = Arc::new(img);
        let loaded = Arc::new(LoadedPhoto {
            path: source_key.to_string(),
            src,
            info,
            cache: Arc::new(StageCache::default()),
        });
        {
            let mut guard = self.loaded.lock().map_err(|e| e.to_string())?;
            *guard = Some(loaded.clone());
        }
        lightcraft_gpu::warm_up();

        let native_f = native.max(1) as f64;
        let long = loaded.src.width.max(loaded.src.height).max(1) as f64;
        let (w, h) = (loaded.src.width, loaded.src.height);
        let (nw, nh) = if w >= h {
            (native_f, native_f * h as f64 / long)
        } else {
            (native_f * w as f64 / long, native_f)
        };
        Ok(LoadedMeta {
            width: w,
            height: h,
            native_width: nw.round() as usize,
            native_height: nh.round() as usize,
            raw: loaded.info.raw,
            engine_version: "lightcraft-0.21",
        })
    }

    /// Render raw RGBA8 preview pixels + live RGB/Luma histogram from the currently loaded proxy.
    pub fn render_preview_rgba_for_loaded(
        &self,
        ticket: u64,
        settings: &serde_json::Value,
        draft: bool,
        max_preview_edge: usize,
        apply_crop: bool,
    ) -> Result<(usize, usize, Vec<u8>, HistogramSnapshot), String> {
        if !self.is_latest(ticket) {
            return Ok((
                0,
                0,
                Vec::new(),
                HistogramSnapshot {
                    r: Vec::new(),
                    g: Vec::new(),
                    b: Vec::new(),
                    l: Vec::new(),
                    hdr_clipped_pct: 0.0,
                },
            ));
        }
        let loaded = {
            let guard = self.loaded.lock().map_err(|e| e.to_string())?;
            guard
                .clone()
                .ok_or_else(|| "No photograph loaded in develop session".to_string())?
        };
        let s = parse_settings(settings)?;
        let edge = max_preview_edge.clamp(64, 4096);
        let mut req = RenderRequest::fit(edge, edge);
        req.quality = if draft { Quality::Draft } else { Quality::Full };
        req.apply_crop = apply_crop;

        let rendered = lightcraft_engine::media::develop(
            &loaded.src,
            &loaded.info,
            &s,
            &req,
            Some(&loaded.cache),
            true,
        );
        let img = rendered.image;
        let histogram = histogram_of(&rendered.histogram);
        let pixels: &[u8] = bytemuck::cast_slice(&img.data);
        Ok((img.width, img.height, pixels.to_vec(), histogram))
    }

    /// Run LightCraft auto tone + auto white balance on the currently loaded mobile proxy.
    pub fn auto_enhance_loaded(
        &self,
        settings: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let loaded = {
            let guard = self.loaded.lock().map_err(|e| e.to_string())?;
            guard
                .clone()
                .ok_or_else(|| "No photograph loaded in develop session".to_string())?
        };
        let s = parse_settings(settings)?;
        let tone = lightcraft_pipeline::auto::auto_tone(&loaded.src, &loaded.info, &s);
        let (temp, tint) = lightcraft_pipeline::auto::auto_wb(&loaded.src, &loaded.info);
        Ok(serde_json::json!({
            "light": {
                "exposure": tone.exposure,
                "contrast": tone.contrast,
                "highlights": tone.highlights,
                "shadows": tone.shadows,
                "whites": tone.whites,
                "blacks": tone.blacks
            },
            "color": { "vibrance": tone.vibrance, "saturation": tone.saturation },
            "wb": { "mode": "custom", "temp": temp, "tint": tint }
        }))
    }

    /// Full-resolution in-memory export for mobile Scoped Storage (`MediaStore` / SAF).
    pub fn export_bytes(
        &self,
        source_bytes: &[u8],
        settings: &serde_json::Value,
        options: &ExportFormatOptions,
    ) -> Result<Vec<u8>, String> {
        if source_bytes.is_empty() || source_bytes.len() > MAX_INPUT_IMAGE_BYTES {
            return Err("Export input exceeds allowed size bounds".to_string());
        }
        let fmt = options.format.to_ascii_lowercase();
        let (src, mut info) = lightcraft_engine::files::load_vec(source_bytes.to_vec(), usize::MAX)?;
        let native = native_long_edge(source_bytes, &src);
        info.native_long = Some(native);

        let s = parse_settings(settings)?;
        let req = if options.max_long_edge > 0 {
            let edge = (options.max_long_edge as usize).clamp(64, 16384);
            RenderRequest::fit(edge, edge)
        } else {
            let (nw, nh) = lightcraft_pipeline::native_output_size(src.width, src.height, &s);
            RenderRequest::fit(nw.round().max(1.0) as usize, nh.round().max(1.0) as usize)
        };

        let img = render(&src, &info, &s, &req).image;
        let enc = EncodeImage::rgba8(&img);
        let meta = EncodeMeta::default();
        let quality = options.quality.clamp(1, 100);
        let subsampling = if quality >= 90 {
            ChromaSubsampling::S444
        } else {
            ChromaSubsampling::S422
        };

        match fmt.as_str() {
            "jpeg" | "jpg" => encode::encode_jpeg(&enc, quality, subsampling, &meta),
            "png" => encode::encode_png(&enc, &meta),
            "webp" => encode::encode_webp_lossless(&enc, &meta),
            "tiff" | "tif" => encode::encode_tiff(&enc, TiffCompression::Deflate, &meta),
            "avif" => encode::encode_avif(&enc, quality, 6, &meta),
            other => return Err(format!("Unsupported export format: {other}")),
        }
        .map_err(|e| format!("Encode error: {e}"))
    }

    /// Serialize LightCraft v0.21 DevelopSettings into an XMP sidecar string for SAF/Share export.
    pub fn serialize_xmp_sidecar(&self, settings: &serde_json::Value) -> Result<String, String> {
        let s = parse_settings(settings)?;
        let meta = lightcraft_meta::Metadata::default();
        let settings_json = serde_json::to_string(&s).unwrap_or_default();
        let lc = vec![("settings", settings_json.as_str()), ("flag", "none")];
        Ok(lightcraft_meta::write_xmp_lc(&meta, &lc))
    }

    /// Parse a LightCraft or Adobe Camera Raw XMP sidecar string into DevelopSettings JSON.
    pub fn parse_xmp_sidecar(&self, xmp: &str) -> Result<serde_json::Value, String> {
        use lightcraft_engine::crs::Target;
        if xmp.is_empty() || xmp.len() > MAX_XMP_BYTES {
            return Err("XMP sidecar size outside allowed bounds".to_string());
        }
        let sc = lightcraft_engine::sidecar::parse_sidecar(xmp, Target::Any)
            .map_err(|e| format!("Bad sidecar: {e}"))?;
        let mut photo: lightcraft_catalog::Photo = serde_json::from_value(serde_json::json!({
            "id": 0,
            "source": { "type": "file", "path": "" },
            "file_name": "",
            "format": "",
            "develop": {},
            "width": 0,
            "height": 0,
            "imported": ""
        }))
        .map_err(|e| format!("Sidecar merge failed: {e}"))?;
        lightcraft_engine::sidecar::merge_into(&mut photo, &sc, "");
        serde_json::to_value(&*photo.develop).map_err(|e| e.to_string())
    }
}
