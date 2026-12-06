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

#[derive(Debug, Clone)]
struct LensBlurPostParams {
    amount: f32,
    bokeh_boost: f32,
    bokeh_shape: String,
    focus_x: f32,
    focus_y: f32,
    focal_range: f32,
    auto_subject_focus: bool,
    visualize_depth: bool,
}

/// Extract shape-aware Lens Blur params and return a settings copy with LightCraft's
/// shape-agnostic blur disabled so we never double-blur.
fn extract_shape_bokeh_settings(
    settings: &serde_json::Value,
) -> Result<(DevelopSettings, Option<LensBlurPostParams>), String> {
    let lb = settings.get("lens_blur");
    let enabled = lb
        .and_then(|v| v.get("enabled"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let amount = lb
        .and_then(|v| v.get("amount"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as f32;
    let visualize_depth = lb
        .and_then(|v| v.get("visualize_depth"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    if enabled && (amount >= 0.5 || visualize_depth) {
        let params = LensBlurPostParams {
            amount: amount.clamp(0.0, 100.0),
            bokeh_boost: lb
                .and_then(|v| v.get("bokeh_boost"))
                .and_then(|v| v.as_f64())
                .unwrap_or(25.0)
                .clamp(0.0, 100.0) as f32,
            bokeh_shape: lb
                .and_then(|v| v.get("bokeh_shape"))
                .and_then(|v| v.as_str())
                .unwrap_or("circle")
                .to_ascii_lowercase(),
            focus_x: lb
                .and_then(|v| v.get("focus_x"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.5)
                .clamp(0.0, 1.0) as f32,
            focus_y: lb
                .and_then(|v| v.get("focus_y"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.45)
                .clamp(0.0, 1.0) as f32,
            focal_range: lb
                .and_then(|v| v.get("focal_range"))
                .and_then(|v| v.as_f64())
                .unwrap_or(30.0)
                .clamp(0.0, 100.0) as f32,
            auto_subject_focus: lb
                .and_then(|v| v.get("ai_focus"))
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            visualize_depth,
        };
        let mut stripped = settings.clone();
        if let Some(obj) = stripped.get_mut("lens_blur").and_then(|v| v.as_object_mut()) {
            obj.insert("enabled".to_string(), serde_json::Value::Bool(false));
        }
        return Ok((parse_settings(&stripped)?, Some(params)));
    }
    Ok((parse_settings(settings)?, None))
}

fn smoothstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
    if edge1 <= edge0 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn box_blur_grid_f32(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let r = radius as isize;
    let win = (radius * 2 + 1) as f32;
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        let mut acc = 0.0f32;
        for k in -r..=r {
            let cx = k.clamp(0, (w - 1) as isize) as usize;
            acc += src[row + cx];
        }
        tmp[row] = acc / win;
        for x in 1..w {
            let rx = (x as isize - r - 1).clamp(0, (w - 1) as isize) as usize;
            let ax = (x as isize + r).clamp(0, (w - 1) as isize) as usize;
            acc += src[row + ax] - src[row + rx];
            tmp[row + x] = acc / win;
        }
    }
    for x in 0..w {
        let mut acc = 0.0f32;
        for k in -r..=r {
            let cy = k.clamp(0, (h - 1) as isize) as usize;
            acc += tmp[cy * w + x];
        }
        out[x] = acc / win;
        for y in 1..h {
            let ry = (y as isize - r - 1).clamp(0, (h - 1) as isize) as usize;
            let ay = (y as isize + r).clamp(0, (h - 1) as isize) as usize;
            acc += tmp[ay * w + x] - tmp[ry * w + x];
            out[y * w + x] = acc / win;
        }
    }
    out
}

fn compute_subject_saliency_rgba(rgba: &[u8], width: usize, height: usize) -> (usize, usize, Vec<f32>) {
    let max_dim = 96.0f32;
    let scale = (max_dim / width.max(height).max(1) as f32).min(1.0);
    let gw = ((width as f32 * scale).round() as usize).max(8);
    let gh = ((height as f32 * scale).round() as usize).max(8);
    let n = gw * gh;
    let mut r = vec![0.0f32; n];
    let mut g = vec![0.0f32; n];
    let mut b = vec![0.0f32; n];
    let mut luma = vec![0.0f32; n];
    let sx_step = width as f32 / gw as f32;
    let sy_step = height as f32 / gh as f32;

    for y in 0..gh {
        let sy = (((y as f32 + 0.5) * sy_step) as usize).min(height - 1);
        for x in 0..gw {
            let sx = (((x as f32 + 0.5) * sx_step) as usize).min(width - 1);
            let si = (sy * width + sx) * 4;
            let rv = rgba[si] as f32 / 255.0;
            let gv = rgba[si + 1] as f32 / 255.0;
            let bv = rgba[si + 2] as f32 / 255.0;
            let di = y * gw + x;
            r[di] = rv;
            g[di] = gv;
            b[di] = bv;
            luma[di] = 0.2126 * rv + 0.7152 * gv + 0.0722 * bv;
        }
    }

    let border = ((gw.min(gh) as f32 * 0.06) as usize).max(1);
    let (mut bgr, mut bgg, mut bgb, mut bgl, mut cnt) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for y in 0..gh {
        for x in 0..gw {
            if y < border || x < border || x >= gw - border {
                let i = y * gw + x;
                bgr += r[i];
                bgg += g[i];
                bgb += b[i];
                bgl += luma[i];
                cnt += 1.0;
            }
        }
    }
    if cnt > 0.0 {
        bgr /= cnt;
        bgg /= cnt;
        bgb /= cnt;
        bgl /= cnt;
    }

    let rs = box_blur_grid_f32(&r, gw, gh, 2);
    let gs = box_blur_grid_f32(&g, gw, gh, 2);
    let bs = box_blur_grid_f32(&b, gw, gh, 2);

    let mut edges = vec![0.0f32; n];
    for y in 1..gh.saturating_sub(1) {
        for x in 1..gw.saturating_sub(1) {
            let rm1 = (y - 1) * gw;
            let r0 = y * gw;
            let rp1 = (y + 1) * gw;
            let gx = -luma[rm1 + x - 1] + luma[rm1 + x + 1]
                - 2.0 * luma[r0 + x - 1] + 2.0 * luma[r0 + x + 1]
                - luma[rp1 + x - 1] + luma[rp1 + x + 1];
            let gy = -luma[rm1 + x - 1] - 2.0 * luma[rm1 + x] - luma[rm1 + x + 1]
                + luma[rp1 + x - 1] + 2.0 * luma[rp1 + x] + luma[rp1 + x + 1];
            edges[r0 + x] = (gx.hypot(gy) * 0.55).min(1.0);
        }
    }
    let er = ((gw.min(gh) as f32 * 0.06).round() as usize).max(2);
    let edge_d = box_blur_grid_f32(&box_blur_grid_f32(&edges, gw, gh, er), gw, gh, er);

    let mut contrast = vec![0.0f32; n];
    let mut max_c = 0.001f32;
    let mut max_e = 0.001f32;
    for i in 0..n {
        let dr = rs[i] - bgr;
        let dg = gs[i] - bgg;
        let db = bs[i] - bgb;
        let dl = luma[i] - bgl;
        let d = (dr * dr * 0.35 + dg * dg * 0.45 + db * db * 0.25 + dl * dl * 0.35).sqrt();
        contrast[i] = d;
        if d > max_c { max_c = d; }
        if edge_d[i] > max_e { max_e = edge_d[i]; }
    }

    let mut raw = vec![0.0f32; n];
    for y in 0..gh {
        let ny = (y as f32 + 0.5) / gh as f32;
        let wy = 1.0 - 0.18 * ((ny - 0.54) * 2.0).powi(2);
        for x in 0..gw {
            let nx = (x as f32 + 0.5) / gw as f32;
            let wx = 1.0 - 0.14 * ((nx - 0.5) * 2.0).powi(2);
            let prior = (wx * wy).clamp(0.0, 1.0);
            let i = y * gw + x;
            raw[i] = ((contrast[i] / max_c) * 0.54 + (edge_d[i] / max_e) * 0.36 + prior * 0.10)
                * (0.72 + 0.28 * prior);
        }
    }

    let sr = ((gw.min(gh) as f32 * 0.035).round() as usize).max(2);
    let smoothed = box_blur_grid_f32(&box_blur_grid_f32(&raw, gw, gh, sr), gw, gh, sr);
    let mut sorted = smoothed.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let low_p = sorted.get((n as f32 * 0.32) as usize).copied().unwrap_or(0.2);
    let high_p = sorted.get((n as f32 * 0.88) as usize).copied().unwrap_or(0.8);
    let span = (high_p - low_p).max(0.06);
    let data = smoothed
        .into_iter()
        .map(|v| smoothstep_f32(0.0, 1.0, (v - low_p) / span))
        .collect();
    (gw, gh, data)
}

fn sample_grid_bilinear(grid: &[f32], gw: usize, gh: usize, nx: f32, ny: f32) -> f32 {
    let gx = nx.clamp(0.0, 1.0) * (gw - 1) as f32;
    let gy = ny.clamp(0.0, 1.0) * (gh - 1) as f32;
    let x0 = gx.floor() as usize;
    let y0 = gy.floor() as usize;
    let x1 = (x0 + 1).min(gw - 1);
    let y1 = (y0 + 1).min(gh - 1);
    let fx = gx - x0 as f32;
    let fy = gy - y0 as f32;
    let r0 = y0 * gw;
    let r1 = y1 * gw;
    let top = grid[r0 + x0] + (grid[r0 + x1] - grid[r0 + x0]) * fx;
    let bot = grid[r1 + x0] + (grid[r1 + x1] - grid[r1 + x0]) * fx;
    top + (bot - top) * fy
}

fn build_bokeh_taps(shape: &str) -> Vec<(f32, f32, f32)> {
    use std::f32::consts::PI;
    let mut taps = Vec::with_capacity(64);
    match shape {
        "ring" => {
            for &(r, n, w) in &[(0.72f32, 14usize, 0.85f32), (0.90, 20, 1.35), (1.0, 16, 0.95)] {
                for i in 0..n {
                    let a = (i as f32 / n as f32) * 2.0 * PI;
                    taps.push((a.cos() * r, a.sin() * r, w));
                }
            }
        }
        "bubble" => {
            taps.push((0.0, 0.0, 0.35));
            for i in 0..8 {
                let a = (i as f32 / 8.0) * 2.0 * PI;
                taps.push((a.cos() * 0.45, a.sin() * 0.45, 0.28));
            }
            for i in 0..24 {
                let a = (i as f32 / 24.0) * 2.0 * PI;
                taps.push((a.cos() * 0.96, a.sin() * 0.96, 1.8));
            }
        }
        "pentagon" => {
            let cos_pi5 = (PI / 5.0).cos();
            let sector = 2.0 * PI / 5.0;
            let mut dy = -1.0f32;
            while dy <= 1.001 {
                let mut dx = -1.0f32;
                while dx <= 1.001 {
                    let r = dx.hypot(dy);
                    if r <= 1.02 {
                        let theta = dy.atan2(dx) + PI * 0.5;
                        let rel = ((theta % sector) + sector) % sector - sector * 0.5;
                        let max_r = cos_pi5 / rel.cos();
                        if r <= max_r {
                            taps.push((dx, dy, if r > max_r * 0.8 { 1.15 } else { 1.0 }));
                        }
                    }
                    dx += 0.28;
                }
                dy += 0.28;
            }
        }
        "catseye" => {
            let shift = 0.56f32;
            let mut dy = -1.0f32;
            while dy <= 1.001 {
                let mut dx = -1.0f32;
                while dx <= 1.001 {
                    let sx = dx * 1.15;
                    let sy = dy * 0.95;
                    if (sx - shift).hypot(sy) <= 1.0 && (sx + shift).hypot(sy) <= 1.0 {
                        taps.push((dx * 0.72, dy * 1.18, 1.0));
                    }
                    dx += 0.25;
                }
                dy += 0.25;
            }
        }
        _ => {
            taps.push((0.0, 0.0, 1.0));
            for &(r, n, w) in &[(0.34f32, 8usize, 1.0f32), (0.67, 14, 1.0), (0.98, 20, 0.92)] {
                for i in 0..n {
                    let a = (i as f32 / n as f32) * 2.0 * PI + r * 0.5;
                    taps.push((a.cos() * r, a.sin() * r, w));
                }
            }
        }
    }
    taps
}

/// Apply genuine 5-shape aperture bokeh + occlusion-weighted background-only convolution +
/// two-tier CoC falloff onto an RGBA8 pixel buffer (eliminating foreground bleed halos).
fn apply_shape_bokeh_rgba(rgba: &mut [u8], width: usize, height: usize, params: &LensBlurPostParams) {
    if width < 4 || height < 4 || rgba.len() < width * height * 4 {
        return;
    }
    let subject_map = if params.auto_subject_focus {
        Some(compute_subject_saliency_rgba(rgba, width, height))
    } else {
        None
    };

    let work_max = 360.0f32;
    let scale = (work_max / width.max(height) as f32).min(1.0);
    let ww = ((width as f32 * scale).round() as usize).max(8);
    let wh = ((height as f32 * scale).round() as usize).max(8);
    let wn = ww * wh;

    let inner_r = 0.08 + (params.focal_range / 100.0) * 0.24;
    let outer_r = inner_r + 0.16 + (params.focal_range / 100.0) * 0.24;
    let inv_span = 1.0 / (outer_r - inner_r).max(0.05);
    let focus_subj_val = subject_map
        .as_ref()
        .map(|(gw, gh, data)| sample_grid_bilinear(data, *gw, *gh, params.focus_x, params.focus_y))
        .unwrap_or(0.0);
    let aspect = (width as f32 / height.max(1) as f32).clamp(0.67, 1.5);

    let eval_defocus = |nx: f32, ny: f32| -> f32 {
        let dist = ((nx - params.focus_x) * aspect).hypot(ny - params.focus_y);
        if let Some((gw, gh, ref sdata)) = subject_map {
            let subj = sample_grid_bilinear(sdata, gw, gh, nx, ny);
            let spatial_dof = smoothstep_f32(inner_r * 0.85, outer_r * 1.18, dist);
            let keep = if focus_subj_val > 0.24 {
                subj
            } else {
                (subj * 0.72).max(1.0 - spatial_dof)
            };
            let sharp_thresh = 0.56 - (params.focal_range / 100.0) * 0.24;
            let subj_defocus = 1.0 - smoothstep_f32(sharp_thresh, sharp_thresh + 0.34, keep);
            (subj_defocus * 0.82 + spatial_dof * 0.18).clamp(0.0, 1.0)
        } else {
            let t = ((dist - inner_r) * inv_span).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        }
    };

    let mut src_r = vec![0.0f32; wn];
    let mut src_g = vec![0.0f32; wn];
    let mut src_b = vec![0.0f32; wn];
    let mut src_spec = vec![1.0f32; wn];
    let mut bg_weight = vec![1.0f32; wn];

    let sx_step = width as f32 / ww as f32;
    let sy_step = height as f32 / wh as f32;
    let boost_gain = 0.65 + (params.bokeh_boost / 100.0) * 7.5;
    let inv_ww = 1.0 / (ww - 1).max(1) as f32;
    let inv_wh = 1.0 / (wh - 1).max(1) as f32;

    for y in 0..wh {
        let sy = (((y as f32 + 0.5) * sy_step) as usize).min(height - 1);
        let ny = y as f32 * inv_wh;
        for x in 0..ww {
            let sx = (((x as f32 + 0.5) * sx_step) as usize).min(width - 1);
            let si = (sy * width + sx) * 4;
            let r = rgba[si] as f32 / 255.0;
            let g = rgba[si + 1] as f32 / 255.0;
            let b = rgba[si + 2] as f32 / 255.0;
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let hi = smoothstep_f32(0.52, 0.96, luma);
            let di = y * ww + x;
            src_r[di] = r;
            src_g[di] = g;
            src_b[di] = b;
            src_spec[di] = 1.0 + boost_gain * hi * hi * hi;
            // Occlusion weight: suppress sharp foreground taps in background bokeh buffer
            bg_weight[di] = 0.04 + 0.96 * eval_defocus(x as f32 * inv_ww, ny);
        }
    }

    let mut out_r = vec![0.0f32; wn];
    let mut out_g = vec![0.0f32; wn];
    let mut out_b = vec![0.0f32; wn];
    let mut near_r = vec![0.0f32; wn];
    let mut near_g = vec![0.0f32; wn];
    let mut near_b = vec![0.0f32; wn];

    if params.amount >= 0.5 {
        let blur_radius = ((params.amount / 100.0) * ww.min(wh) as f32 * 0.072).max(1.5);
        let taps: Vec<(f32, f32, f32)> = build_bokeh_taps(params.bokeh_shape.as_str())
            .into_iter()
            .map(|(dx, dy, w)| (dx * blur_radius, dy * blur_radius, w))
            .collect();
        let is_catseye = params.bokeh_shape == "catseye";
        let half_w = ww as f32 * 0.5;
        let half_h = wh as f32 * 0.5;
        let max_x = (ww - 1) as isize;
        let max_y = (wh - 1) as isize;
        let near_scale = 0.42f32;

        for y in 0..wh {
            let cy = y as f32 - half_h;
            for x in 0..ww {
                let (mut sr, mut sg, mut sb, mut sw) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                let (mut nsr, mut nsg, mut nsb, mut nsw) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                if is_catseye {
                    let cx = x as f32 - half_w;
                    let dist = cx.hypot(cy);
                    let (cos_a, sin_a) = if dist > 1e-3 { (-cy / dist, cx / dist) } else { (1.0, 0.0) };
                    for &(dx, dy, tw) in &taps {
                        let ox = dx * cos_a - dy * sin_a;
                        let oy = dx * sin_a + dy * cos_a;
                        let tx = ((x as f32 + ox).round() as isize).clamp(0, max_x) as usize;
                        let ty = ((y as f32 + oy).round() as isize).clamp(0, max_y) as usize;
                        let ti = ty * ww + tx;
                        let w = tw * src_spec[ti] * bg_weight[ti];
                        sr += src_r[ti] * w;
                        sg += src_g[ti] * w;
                        sb += src_b[ti] * w;
                        sw += w;

                        let ntx = ((x as f32 + ox * near_scale).round() as isize).clamp(0, max_x) as usize;
                        let nty = ((y as f32 + oy * near_scale).round() as isize).clamp(0, max_y) as usize;
                        let nti = nty * ww + ntx;
                        let nw = tw * bg_weight[nti];
                        nsr += src_r[nti] * nw;
                        nsg += src_g[nti] * nw;
                        nsb += src_b[nti] * nw;
                        nsw += nw;
                    }
                } else {
                    for &(dx, dy, tw) in &taps {
                        let tx = ((x as f32 + dx).round() as isize).clamp(0, max_x) as usize;
                        let ty = ((y as f32 + dy).round() as isize).clamp(0, max_y) as usize;
                        let ti = ty * ww + tx;
                        let w = tw * src_spec[ti] * bg_weight[ti];
                        sr += src_r[ti] * w;
                        sg += src_g[ti] * w;
                        sb += src_b[ti] * w;
                        sw += w;

                        let ntx = ((x as f32 + dx * near_scale).round() as isize).clamp(0, max_x) as usize;
                        let nty = ((y as f32 + dy * near_scale).round() as isize).clamp(0, max_y) as usize;
                        let nti = nty * ww + ntx;
                        let nw = tw * bg_weight[nti];
                        nsr += src_r[nti] * nw;
                        nsg += src_g[nti] * nw;
                        nsb += src_b[nti] * nw;
                        nsw += nw;
                    }
                }
                let oi = y * ww + x;
                let inv_w = if sw > 1e-6 { 1.0 / sw } else { 1.0 };
                out_r[oi] = (sr * inv_w).min(1.0);
                out_g[oi] = (sg * inv_w).min(1.0);
                out_b[oi] = (sb * inv_w).min(1.0);

                let inv_nw = if nsw > 1e-6 { 1.0 / nsw } else { 1.0 };
                near_r[oi] = (nsr * inv_nw).min(1.0);
                near_g[oi] = (nsg * inv_nw).min(1.0);
                near_b[oi] = (nsb * inv_nw).min(1.0);
            }
        }
    }

    let blur_max_blend = if params.amount >= 0.5 {
        (0.28 + (params.amount / 100.0) * 0.72).min(1.0)
    } else {
        0.0
    };
    let inv_w_full = 1.0 / (width - 1).max(1) as f32;
    let inv_h_full = 1.0 / (height - 1).max(1) as f32;

    for y in 0..height {
        let ny = y as f32 * inv_h_full;
        let wy = ny * (wh - 1) as f32;
        let wy0 = wy.floor() as usize;
        let wy1 = (wy0 + 1).min(wh - 1);
        let fy = wy - wy0 as f32;
        let w_row0 = wy0 * ww;
        let w_row1 = wy1 * ww;
        let row_off = y * width;

        for x in 0..width {
            let nx = x as f32 * inv_w_full;
            let defocus = eval_defocus(nx, ny);

            let idx = (row_off + x) * 4;
            if blur_max_blend > 0.0 && defocus > 0.004 {
                let wx = nx * (ww - 1) as f32;
                let wx0 = wx.floor() as usize;
                let wx1 = (wx0 + 1).min(ww - 1);
                let fx = wx - wx0 as f32;
                let i00 = w_row0 + wx0;
                let i10 = w_row0 + wx1;
                let i01 = w_row1 + wx0;
                let i11 = w_row1 + wx1;

                let far_r = (out_r[i00] + (out_r[i10] - out_r[i00]) * fx) * (1.0 - fy)
                    + (out_r[i01] + (out_r[i11] - out_r[i01]) * fx) * fy;
                let far_g = (out_g[i00] + (out_g[i10] - out_g[i00]) * fx) * (1.0 - fy)
                    + (out_g[i01] + (out_g[i11] - out_g[i01]) * fx) * fy;
                let far_b = (out_b[i00] + (out_b[i10] - out_b[i00]) * fx) * (1.0 - fy)
                    + (out_b[i01] + (out_b[i11] - out_b[i01]) * fx) * fy;

                let mid_r = (near_r[i00] + (near_r[i10] - near_r[i00]) * fx) * (1.0 - fy)
                    + (near_r[i01] + (near_r[i11] - near_r[i01]) * fx) * fy;
                let mid_g = (near_g[i00] + (near_g[i10] - near_g[i00]) * fx) * (1.0 - fy)
                    + (near_g[i01] + (near_g[i11] - near_g[i01]) * fx) * fy;
                let mid_b = (near_b[i00] + (near_b[i10] - near_b[i00]) * fx) * (1.0 - fy)
                    + (near_b[i01] + (near_b[i11] - near_b[i01]) * fx) * fy;

                let scaled = defocus * blur_max_blend;
                let (out_val_r, out_val_g, out_val_b) = if scaled <= 0.45 {
                    let t = scaled / 0.45;
                    let inv_t = 1.0 - t;
                    (
                        rgba[idx] as f32 * inv_t + mid_r * 255.0 * t,
                        rgba[idx + 1] as f32 * inv_t + mid_g * 255.0 * t,
                        rgba[idx + 2] as f32 * inv_t + mid_b * 255.0 * t,
                    )
                } else {
                    let t = (scaled - 0.45) / 0.55;
                    let inv_t = 1.0 - t;
                    (
                        mid_r * 255.0 * inv_t + far_r * 255.0 * t,
                        mid_g * 255.0 * inv_t + far_g * 255.0 * t,
                        mid_b * 255.0 * inv_t + far_b * 255.0 * t,
                    )
                };

                rgba[idx] = out_val_r.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = out_val_g.round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = out_val_b.round().clamp(0.0, 255.0) as u8;
            }
            if params.visualize_depth {
                let warm = 1.0 - defocus;
                let or = warm * 250.0 + defocus * 72.0;
                let og = warm * 190.0 + defocus * 68.0;
                let ob = warm * 68.0 + defocus * 215.0;
                rgba[idx] = (rgba[idx] as f32 * 0.58 + or * 0.42).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 1] = (rgba[idx + 1] as f32 * 0.58 + og * 0.42).round().clamp(0.0, 255.0) as u8;
                rgba[idx + 2] = (rgba[idx + 2] as f32 * 0.58 + ob * 0.42).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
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
        let (s, bokeh_params) = extract_shape_bokeh_settings(settings)?;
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
        let mut img = rendered.image;
        let (w, h) = (img.width, img.height);
        if let Some(ref bp) = bokeh_params {
            let pixels_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut img.data);
            apply_shape_bokeh_rgba(pixels_mut, w, h, bp);
        }
        let histogram = Some(histogram_of(&rendered.histogram));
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
        let (s, bokeh_params) = extract_shape_bokeh_settings(settings)?;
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
        let mut img = rendered.image;
        if let Some(ref bp) = bokeh_params {
            let (w, h) = (img.width, img.height);
            let pixels_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut img.data);
            apply_shape_bokeh_rgba(pixels_mut, w, h, bp);
        }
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
        let (s, bokeh_params) = extract_shape_bokeh_settings(settings)?;
        let req = if options.max_long_edge > 0 {
            let edge = options.max_long_edge as usize;
            RenderRequest::fit(edge, edge)
        } else {
            let (nw, nh) = lightcraft_pipeline::native_output_size(src.width, src.height, &s);
            RenderRequest::fit(nw.round().max(1.0) as usize, nh.round().max(1.0) as usize)
        };
        let mut img = render(&src, &info, &s, &req).image;
        if let Some(ref bp) = bokeh_params {
            let (w, h) = (img.width, img.height);
            let pixels_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut img.data);
            apply_shape_bokeh_rgba(pixels_mut, w, h, bp);
        }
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
        let (s, bokeh_params) = extract_shape_bokeh_settings(settings)?;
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
        let mut img = rendered.image;
        if let Some(ref bp) = bokeh_params {
            let (w, h) = (img.width, img.height);
            let pixels_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut img.data);
            apply_shape_bokeh_rgba(pixels_mut, w, h, bp);
        }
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

        let (s, bokeh_params) = extract_shape_bokeh_settings(settings)?;
        let req = if options.max_long_edge > 0 {
            let edge = (options.max_long_edge as usize).clamp(64, 16384);
            RenderRequest::fit(edge, edge)
        } else {
            let (nw, nh) = lightcraft_pipeline::native_output_size(src.width, src.height, &s);
            RenderRequest::fit(nw.round().max(1.0) as usize, nh.round().max(1.0) as usize)
        };

        let mut img = render(&src, &info, &s, &req).image;
        if let Some(ref bp) = bokeh_params {
            let (w, h) = (img.width, img.height);
            let pixels_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut img.data);
            apply_shape_bokeh_rgba(pixels_mut, w, h, bp);
        }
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
