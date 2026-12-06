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
    /// Target export color space: "srgb" | "display-p3" | "adobe-rgb"
    #[serde(default)]
    pub color_space: Option<String>,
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
    let mut cleaned = value.clone();
    if let Some(obj) = cleaned.as_object_mut() {
        obj.remove("lut");
        obj.remove("color_space");
    }
    serde_json::from_value(cleaned).map_err(|e| format!("Invalid LightCraft v0.21 settings: {e}"))
}

fn s_curve_f32(v: f32, amount: f32) -> f32 {
    let centered = v - 0.5;
    (v + centered * (1.0 - 4.0 * centered * centered) * amount).clamp(0.0, 1.0)
}

fn apply_builtin_lut_rgb(id: &str, r: f32, g: f32, b: f32) -> Option<(f32, f32, f32)> {
    match id {
        "kodak-2383" => {
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let sh = (1.0 - lum * 2.2).max(0.0);
            let hi = ((lum - 0.48) * 1.9).max(0.0);
            Some((
                (s_curve_f32(r, 0.32) + hi * 0.045 - sh * 0.025).clamp(0.0, 1.0),
                (s_curve_f32(g, 0.28) + hi * 0.018 + sh * 0.008).clamp(0.0, 1.0),
                (s_curve_f32(b, 0.26) - hi * 0.042 + sh * 0.032).clamp(0.0, 1.0),
            ))
        }
        "fuji-3513" => {
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let sh = (1.0 - lum * 2.0).max(0.0);
            let hi = ((lum - 0.55) * 2.0).max(0.0);
            let rr = s_curve_f32(r, 0.20) + hi * 0.028 - sh * 0.018;
            let gg = s_curve_f32(g, 0.22) + sh * 0.024 + hi * 0.014;
            let bb = s_curve_f32(b, 0.18) + sh * 0.015 - hi * 0.025;
            Some((
                (rr * 0.98 + 0.01).clamp(0.0, 1.0),
                (gg * 0.99 + 0.008).clamp(0.0, 1.0),
                (bb * 0.97 + 0.012).clamp(0.0, 1.0),
            ))
        }
        "nocturne-teal" => {
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let sh = (1.0 - lum * 1.8).max(0.0);
            let hi = ((lum - 0.50) * 2.0).max(0.0);
            Some((
                (s_curve_f32(r, 0.36) - sh * 0.04 + hi * 0.06).clamp(0.0, 1.0),
                (s_curve_f32(g, 0.30) + sh * 0.012 + hi * 0.02).clamp(0.0, 1.0),
                (s_curve_f32(b, 0.25) + sh * 0.075 - hi * 0.05).clamp(0.0, 1.0),
            ))
        }
        "silver-gelatin" => {
            let mono = (0.28 * r + 0.62 * g + 0.10 * b).clamp(0.0, 1.0);
            let toned = s_curve_f32(mono, 0.45);
            let mid = 4.0 * toned * (1.0 - toned);
            Some((
                (toned + mid * 0.018).clamp(0.0, 1.0),
                (toned + mid * 0.008).clamp(0.0, 1.0),
                (toned - mid * 0.014).clamp(0.0, 1.0),
            ))
        }
        _ => None,
    }
}

fn sample_custom_lut_rgb(
    size: usize,
    domain_min: [f32; 3],
    domain_max: [f32; 3],
    table: &[f32],
    r_in: f32,
    g_in: f32,
    b_in: f32,
) -> (f32, f32, f32) {
    let max_idx = (size - 1) as f32;
    let rn = ((r_in - domain_min[0]) / (domain_max[0] - domain_min[0]).max(1e-6)).clamp(0.0, 1.0) * max_idx;
    let gn = ((g_in - domain_min[1]) / (domain_max[1] - domain_min[1]).max(1e-6)).clamp(0.0, 1.0) * max_idx;
    let bn = ((b_in - domain_min[2]) / (domain_max[2] - domain_min[2]).max(1e-6)).clamp(0.0, 1.0) * max_idx;

    let r0 = (rn.floor() as usize).min(size - 1);
    let g0 = (gn.floor() as usize).min(size - 1);
    let b0 = (bn.floor() as usize).min(size - 1);
    let r1 = (r0 + 1).min(size - 1);
    let g1 = (g0 + 1).min(size - 1);
    let b1 = (b0 + 1).min(size - 1);

    let fr = rn - r0 as f32;
    let fg = gn - g0 as f32;
    let fb = bn - b0 as f32;

    let idx = |ri: usize, gi: usize, bi: usize| ((bi * size + gi) * size + ri) * 3;
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;

    let i000 = idx(r0, g0, b0);
    let i100 = idx(r1, g0, b0);
    let i010 = idx(r0, g1, b0);
    let i110 = idx(r1, g1, b0);
    let i001 = idx(r0, g0, b1);
    let i101 = idx(r1, g0, b1);
    let i011 = idx(r0, g1, b1);
    let i111 = idx(r1, g1, b1);

    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let c00 = lerp(table[i000 + c], table[i100 + c], fr);
        let c10 = lerp(table[i010 + c], table[i110 + c], fr);
        let c01 = lerp(table[i001 + c], table[i101 + c], fr);
        let c11 = lerp(table[i011 + c], table[i111 + c], fr);
        let c0 = lerp(c00, c10, fg);
        let c1 = lerp(c01, c11, fg);
        out[c] = lerp(c0, c1, fb).clamp(0.0, 1.0);
    }
    (out[0], out[1], out[2])
}

fn apply_export_lut_rgba(pixels: &mut [u8], settings: &serde_json::Value) {
    let Some(lut_obj) = settings.get("lut").and_then(|v| v.as_object()) else {
        return;
    };
    let Some(lut_id) = lut_obj.get("id").and_then(|v| v.as_str()) else {
        return;
    };
    let strength = (lut_obj
        .get("strength")
        .and_then(|v| v.as_f64())
        .unwrap_or(100.0) as f32
        / 100.0)
        .clamp(0.0, 1.0);
    if strength <= 0.0001 {
        return;
    }

    // Check for custom 3D .cube table payload first
    if let (Some(size_u64), Some(data_arr)) = (
        lut_obj.get("size").and_then(|v| v.as_u64()),
        lut_obj.get("data").and_then(|v| v.as_array()),
    ) {
        let size = size_u64 as usize;
        let expected = size.saturating_mul(size).saturating_mul(size).saturating_mul(3);
        if (2..=65).contains(&size) && data_arr.len() >= expected {
            let table: Vec<f32> = data_arr
                .iter()
                .take(expected)
                .map(|v| v.as_f64().unwrap_or(0.0) as f32)
                .collect();
            let parse_vec3 = |key: &str, def: [f32; 3]| -> [f32; 3] {
                lut_obj
                    .get(key)
                    .and_then(|v| v.as_array())
                    .filter(|a| a.len() == 3)
                    .map(|a| {
                        [
                            a[0].as_f64().unwrap_or(def[0] as f64) as f32,
                            a[1].as_f64().unwrap_or(def[1] as f64) as f32,
                            a[2].as_f64().unwrap_or(def[2] as f64) as f32,
                        ]
                    })
                    .unwrap_or(def)
            };
            let dmin = parse_vec3("domain_min", [0.0, 0.0, 0.0]);
            let dmax = parse_vec3("domain_max", [1.0, 1.0, 1.0]);
            for px in pixels.chunks_exact_mut(4) {
                let r = px[0] as f32 / 255.0;
                let g = px[1] as f32 / 255.0;
                let b = px[2] as f32 / 255.0;
                let (lr, lg, lb) = sample_custom_lut_rgb(size, dmin, dmax, &table, r, g, b);
                px[0] = ((r + (lr - r) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
                px[1] = ((g + (lg - g) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
                px[2] = ((b + (lb - b) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            return;
        }
    }

    // Built-in cinema LUTs
    for px in pixels.chunks_exact_mut(4) {
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        if let Some((lr, lg, lb)) = apply_builtin_lut_rgb(lut_id, r, g, b) {
            px[0] = ((r + (lr - r) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
            px[1] = ((g + (lg - g) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
            px[2] = ((b + (lb - b) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
        } else {
            break;
        }
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    let v = c.clamp(0.0, 1.0);
    if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn convert_srgb_triplet(r: f32, g: f32, b: f32, color_space: &str) -> (f32, f32, f32) {
    match color_space {
        "display-p3" => {
            let (lr, lg, lb) = (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b));
            let tr = 0.8224621 * lr + 0.177538 * lg;
            let tg = 0.0331942 * lr + 0.9668058 * lg;
            let tb = 0.0170826 * lr + 0.0723974 * lg + 0.91052 * lb;
            (linear_to_srgb(tr), linear_to_srgb(tg), linear_to_srgb(tb))
        }
        "adobe-rgb" => {
            let (lr, lg, lb) = (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b));
            let tr = (0.715146 * lr + 0.284856 * lg).clamp(0.0, 1.0);
            let tg = lg.clamp(0.0, 1.0);
            let tb = (0.041166 * lg + 0.958839 * lb).clamp(0.0, 1.0);
            let inv_g = 1.0 / 2.19921875;
            (tr.powf(inv_g), tg.powf(inv_g), tb.powf(inv_g))
        }
        _ => (r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)),
    }
}

fn apply_color_space_rgba8(pixels: &mut [u8], color_space: &str) {
    if color_space != "display-p3" && color_space != "adobe-rgb" {
        return;
    }
    for px in pixels.chunks_exact_mut(4) {
        let (r, g, b) = convert_srgb_triplet(
            px[0] as f32 / 255.0,
            px[1] as f32 / 255.0,
            px[2] as f32 / 255.0,
            color_space,
        );
        px[0] = (r * 255.0).round().clamp(0.0, 255.0) as u8;
        px[1] = (g * 255.0).round().clamp(0.0, 255.0) as u8;
        px[2] = (b * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

fn encode_s15_fixed16(v: f32) -> i32 {
    (v * 65536.0).round() as i32
}

fn pad4_usize(n: usize) -> usize {
    (n + 3) & !3
}

/// Generates a compact, spec-compliant ICC v2.1 matrix RGB profile for sRGB, Display P3,
/// or Adobe RGB (1998) with Bradford-adapted D50 primaries and exact transfer curves.
fn build_rgb_icc_profile(color_space: &str) -> Vec<u8> {
    let desc_str = match color_space {
        "display-p3" => "Display P3",
        "adobe-rgb" => "Adobe RGB (1998)",
        _ => "sRGB IEC61966-2.1",
    };
    let cprt_str = "Copyright Galleria Expressive";

    let (r_xyz, g_xyz, b_xyz) = match color_space {
        "display-p3" => (
            (0.515121f32, 0.241196f32, -0.001053f32),
            (0.291977f32, 0.692245f32, 0.041885f32),
            (0.157104f32, 0.066574f32, 0.784073f32),
        ),
        "adobe-rgb" => (
            (0.609741f32, 0.311111f32, 0.019470f32),
            (0.205276f32, 0.625671f32, 0.060867f32),
            (0.149185f32, 0.063217f32, 0.744568f32),
        ),
        _ => (
            (0.436066f32, 0.222488f32, 0.013916f32),
            (0.385147f32, 0.716873f32, 0.097076f32),
            (0.143066f32, 0.060608f32, 0.714096f32),
        ),
    };

    let make_xyz_tag = |x: f32, y: f32, z: f32| -> Vec<u8> {
        let mut buf = vec![0u8; 20];
        buf[0..4].copy_from_slice(b"XYZ ");
        buf[8..12].copy_from_slice(&encode_s15_fixed16(x).to_be_bytes());
        buf[12..16].copy_from_slice(&encode_s15_fixed16(y).to_be_bytes());
        buf[16..20].copy_from_slice(&encode_s15_fixed16(z).to_be_bytes());
        buf
    };

    let ascii_len = desc_str.len() + 1;
    let desc_size = 12 + ascii_len + 8 + 3 + 67;
    let mut desc_tag = vec![0u8; desc_size];
    desc_tag[0..4].copy_from_slice(b"desc");
    desc_tag[8..12].copy_from_slice(&(ascii_len as u32).to_be_bytes());
    desc_tag[12..12 + desc_str.len()].copy_from_slice(desc_str.as_bytes());

    let mut cprt_tag = vec![0u8; 8 + cprt_str.len() + 1];
    cprt_tag[0..4].copy_from_slice(b"text");
    cprt_tag[8..8 + cprt_str.len()].copy_from_slice(cprt_str.as_bytes());

    let wtpt_tag = make_xyz_tag(0.95045, 1.0, 1.08905);
    let r_tag = make_xyz_tag(r_xyz.0, r_xyz.1, r_xyz.2);
    let g_tag = make_xyz_tag(g_xyz.0, g_xyz.1, g_xyz.2);
    let b_tag = make_xyz_tag(b_xyz.0, b_xyz.1, b_xyz.2);

    let trc_tag = if color_space == "adobe-rgb" {
        let mut buf = vec![0u8; 14];
        buf[0..4].copy_from_slice(b"curv");
        buf[8..12].copy_from_slice(&1u32.to_be_bytes());
        buf[12..14].copy_from_slice(&0x0233u16.to_be_bytes());
        buf
    } else {
        let count: usize = 65;
        let mut buf = vec![0u8; 12 + count * 2];
        buf[0..4].copy_from_slice(b"curv");
        buf[8..12].copy_from_slice(&(count as u32).to_be_bytes());
        for i in 0..count {
            let lin = srgb_to_linear(i as f32 / (count - 1) as f32).clamp(0.0, 1.0);
            let val = (lin * 65535.0).round() as u16;
            buf[12 + i * 2..14 + i * 2].copy_from_slice(&val.to_be_bytes());
        }
        buf
    };

    let payloads: Vec<(&[&[u8; 4]], Vec<u8>)> = vec![
        (&[b"desc"], desc_tag),
        (&[b"cprt"], cprt_tag),
        (&[b"wtpt"], wtpt_tag),
        (&[b"rXYZ"], r_tag),
        (&[b"gXYZ"], g_tag),
        (&[b"bXYZ"], b_tag),
        (&[b"rTRC", b"gTRC", b"bTRC"], trc_tag),
    ];

    let tag_count: u32 = 9;
    let header_size: usize = 128;
    let table_size: usize = 4 + (tag_count as usize) * 12;
    let mut cursor = header_size + table_size;

    let mut entries: Vec<([u8; 4], u32, u32)> = Vec::with_capacity(9);
    let mut placements: Vec<(usize, Vec<u8>)> = Vec::with_capacity(payloads.len());
    for (sigs, data) in payloads {
        let off = cursor;
        let len = data.len();
        for sig in sigs {
            entries.push((**sig, off as u32, len as u32));
        }
        placements.push((off, data));
        cursor = pad4_usize(cursor + len);
    }

    let total_size = cursor;
    let mut out = vec![0u8; total_size];
    out[0..4].copy_from_slice(&(total_size as u32).to_be_bytes());
    out[8..12].copy_from_slice(&0x0210_0000u32.to_be_bytes());
    out[12..16].copy_from_slice(b"mntr");
    out[16..20].copy_from_slice(b"RGB ");
    out[20..24].copy_from_slice(b"XYZ ");
    out[24..26].copy_from_slice(&2026u16.to_be_bytes());
    out[26..28].copy_from_slice(&1u16.to_be_bytes());
    out[28..30].copy_from_slice(&1u16.to_be_bytes());
    out[36..40].copy_from_slice(b"acsp");
    out[40..44].copy_from_slice(b"APPL");
    out[68..72].copy_from_slice(&0x0000_f6d6i32.to_be_bytes());
    out[72..76].copy_from_slice(&0x0001_0000i32.to_be_bytes());
    out[76..80].copy_from_slice(&0x0000_d32di32.to_be_bytes());
    out[80..84].copy_from_slice(b"GLRA");

    out[header_size..header_size + 4].copy_from_slice(&tag_count.to_be_bytes());
    let mut tpos = header_size + 4;
    for (sig, off, sz) in entries {
        out[tpos..tpos + 4].copy_from_slice(&sig);
        out[tpos + 4..tpos + 8].copy_from_slice(&off.to_be_bytes());
        out[tpos + 8..tpos + 12].copy_from_slice(&sz.to_be_bytes());
        tpos += 12;
    }

    for (off, data) in placements {
        out[off..off + data.len()].copy_from_slice(&data);
    }
    out
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut c: u32 = 0xffff_ffff;
    for &b in bytes {
        c ^= b as u32;
        for _ in 0..8 {
            if (c & 1) != 0 {
                c = 0xedb8_8320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
        }
    }
    !c
}

fn adler32_checksum(bytes: &[u8]) -> u32 {
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in bytes {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}

fn zlib_store(data: &[u8]) -> Vec<u8> {
    let len = data.len() as u16;
    let nlen = !len;
    let mut out = Vec::with_capacity(2 + 5 + data.len() + 4);
    out.push(0x78);
    out.push(0x01);
    out.push(0x01); // BFINAL=1, BTYPE=00 (uncompressed stored block)
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&nlen.to_le_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(&adler32_checksum(data).to_be_bytes());
    out
}

fn inject_jpeg_icc_profile(jpeg: &[u8], color_space: &str) -> Vec<u8> {
    if jpeg.len() < 4 || jpeg[0] != 0xff || jpeg[1] != 0xd8 {
        return jpeg.to_vec();
    }
    let icc = build_rgb_icc_profile(color_space);
    let header = b"ICC_PROFILE\0";
    let seg_len = (2 + header.len() + 2 + icc.len()) as u16;
    let mut out = Vec::with_capacity(jpeg.len() + 2 + seg_len as usize);
    out.extend_from_slice(&[0xff, 0xd8, 0xff, 0xe2]);
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(header);
    out.push(1);
    out.push(1);
    out.extend_from_slice(&icc);
    out.extend_from_slice(&jpeg[2..]);
    out
}

fn inject_png_icc_profile(png: &[u8], color_space: &str) -> Vec<u8> {
    if png.len() < 33 || &png[0..4] != b"\x89PNG" {
        return png.to_vec();
    }
    let ihdr_len = u32::from_be_bytes([png[8], png[9], png[10], png[11]]) as usize;
    let insert_at = 8 + 4 + 4 + ihdr_len + 4;
    if insert_at > png.len() {
        return png.to_vec();
    }
    let profile_name = match color_space {
        "display-p3" => "Display P3",
        "adobe-rgb" => "Adobe RGB (1998)",
        _ => "sRGB IEC61966-2.1",
    };
    let icc = build_rgb_icc_profile(color_space);
    let compressed = zlib_store(&icc);
    let mut chunk_data = Vec::with_capacity(profile_name.len() + 2 + compressed.len());
    chunk_data.extend_from_slice(profile_name.as_bytes());
    chunk_data.push(0); // NUL separator
    chunk_data.push(0); // Compression method 0 (zlib/deflate)
    chunk_data.extend_from_slice(&compressed);

    let mut type_and_data = Vec::with_capacity(4 + chunk_data.len());
    type_and_data.extend_from_slice(b"iCCP");
    type_and_data.extend_from_slice(&chunk_data);
    let checksum = crc32_ieee(&type_and_data);

    let mut out = Vec::with_capacity(png.len() + 4 + type_and_data.len() + 4);
    out.extend_from_slice(&png[..insert_at]);
    out.extend_from_slice(&(chunk_data.len() as u32).to_be_bytes());
    out.extend_from_slice(&type_and_data);
    out.extend_from_slice(&checksum.to_be_bytes());
    out.extend_from_slice(&png[insert_at..]);
    out
}

fn extract_xmp_attr<'a>(xmp: &'a str, attr: &str) -> Option<&'a str> {
    let pattern = format!("{attr}=\"");
    let start = xmp.find(&pattern)? + pattern.len();
    let rest = &xmp[start..];
    let end = rest.find('"')?;
    let val = rest[..end].trim();
    if val.is_empty() { None } else { Some(val) }
}

/// Encode uncompressed baseline 16-bit RGB TIFF (Little Endian `II*`) with Software and ICCProfile tags.
fn encode_tiff_16_rgb(width: usize, height: usize, rgba8: &[u8], color_space: &str) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("Invalid TIFF dimensions".to_string());
    }
    let pixel_count = width.checked_mul(height).ok_or("Image dimensions overflow")?;
    let pixel_byte_len = pixel_count.checked_mul(6).ok_or("TIFF buffer size overflow")?;
    let cs_label = match color_space {
        "display-p3" => "Display P3",
        "adobe-rgb" => "Adobe RGB (1998)",
        _ => "sRGB IEC61966-2.1",
    };
    let software_str = format!("Galleria Expressive ({cs_label})\0");
    let software_bytes = software_str.as_bytes();
    let icc_bytes = build_rgb_icc_profile(color_space);

    let entry_count: u16 = 13;
    let ifd_offset: u32 = 8;
    let ifd_size: u32 = 2 + (entry_count as u32) * 12 + 4;
    let bps_offset = ifd_offset + ifd_size;
    let xres_offset = bps_offset + 6;
    let yres_offset = xres_offset + 8;
    let software_offset = yres_offset + 8;
    let raw_icc_offset = software_offset + software_bytes.len() as u32;
    let icc_offset = raw_icc_offset + (raw_icc_offset % 2);
    let raw_strip_offset = icc_offset + icc_bytes.len() as u32;
    let strip_offset = raw_strip_offset + (raw_strip_offset % 2);
    let total_bytes = strip_offset as usize + pixel_byte_len;

    let mut out = vec![0u8; total_bytes];
    out[0] = 0x49;
    out[1] = 0x49;
    out[2..4].copy_from_slice(&42u16.to_le_bytes());
    out[4..8].copy_from_slice(&ifd_offset.to_le_bytes());

    let mut pos = ifd_offset as usize;
    out[pos..pos + 2].copy_from_slice(&entry_count.to_le_bytes());
    pos += 2;

    let mut write_entry = |tag: u16, ty: u16, count: u32, val: u32| {
        out[pos..pos + 2].copy_from_slice(&tag.to_le_bytes());
        out[pos + 2..pos + 4].copy_from_slice(&ty.to_le_bytes());
        out[pos + 4..pos + 8].copy_from_slice(&count.to_le_bytes());
        if ty == 3 && count == 1 {
            out[pos + 8..pos + 10].copy_from_slice(&(val as u16).to_le_bytes());
            out[pos + 10..pos + 12].copy_from_slice(&0u16.to_le_bytes());
        } else {
            out[pos + 8..pos + 12].copy_from_slice(&val.to_le_bytes());
        }
        pos += 12;
    };

    write_entry(256, 4, 1, width as u32);
    write_entry(257, 4, 1, height as u32);
    write_entry(258, 3, 3, bps_offset);
    write_entry(259, 3, 1, 1);
    write_entry(262, 3, 1, 2);
    write_entry(273, 4, 1, strip_offset);
    write_entry(277, 3, 1, 3);
    write_entry(278, 4, 1, height as u32);
    write_entry(279, 4, 1, pixel_byte_len as u32);
    write_entry(282, 5, 1, xres_offset);
    write_entry(283, 5, 1, yres_offset);
    write_entry(305, 2, software_bytes.len() as u32, software_offset);
    write_entry(34675, 7, icc_bytes.len() as u32, icc_offset);
    out[pos..pos + 4].copy_from_slice(&0u32.to_le_bytes());

    let bo = bps_offset as usize;
    out[bo..bo + 2].copy_from_slice(&16u16.to_le_bytes());
    out[bo + 2..bo + 4].copy_from_slice(&16u16.to_le_bytes());
    out[bo + 4..bo + 6].copy_from_slice(&16u16.to_le_bytes());

    let xo = xres_offset as usize;
    out[xo..xo + 4].copy_from_slice(&300u32.to_le_bytes());
    out[xo + 4..xo + 8].copy_from_slice(&1u32.to_le_bytes());
    let yo = yres_offset as usize;
    out[yo..yo + 4].copy_from_slice(&300u32.to_le_bytes());
    out[yo + 4..yo + 8].copy_from_slice(&1u32.to_le_bytes());
    let so = software_offset as usize;
    out[so..so + software_bytes.len()].copy_from_slice(software_bytes);
    let io = icc_offset as usize;
    out[io..io + icc_bytes.len()].copy_from_slice(&icc_bytes);

    let mut dst = strip_offset as usize;
    for px in rgba8.chunks_exact(4).take(pixel_count) {
        let (r, g, b) = convert_srgb_triplet(
            px[0] as f32 / 255.0,
            px[1] as f32 / 255.0,
            px[2] as f32 / 255.0,
            color_space,
        );
        let r16 = (r * 65535.0).round().clamp(0.0, 65535.0) as u16;
        let g16 = (g * 65535.0).round().clamp(0.0, 65535.0) as u16;
        let b16 = (b * 65535.0).round().clamp(0.0, 65535.0) as u16;
        out[dst..dst + 2].copy_from_slice(&r16.to_le_bytes());
        out[dst + 2..dst + 4].copy_from_slice(&g16.to_le_bytes());
        out[dst + 4..dst + 6].copy_from_slice(&b16.to_le_bytes());
        dst += 6;
    }

    Ok(out)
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
        {
            let (w, h) = (img.width, img.height);
            let pixels_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut img.data);
            if let Some(ref bp) = bokeh_params {
                apply_shape_bokeh_rgba(pixels_mut, w, h, bp);
            }
            apply_export_lut_rgba(pixels_mut, settings);
        }

        let color_space = options
            .color_space
            .as_deref()
            .unwrap_or("srgb")
            .to_ascii_lowercase();

        // 16-bit TIFF handles color space conversion at full 16-bit precision directly
        if (fmt == "tiff" || fmt == "tif") && options.bit_depth == Some(16) {
            let pixels: &[u8] = bytemuck::cast_slice(&img.data);
            let bytes = encode_tiff_16_rgb(img.width, img.height, pixels, &color_space)?;
            std::fs::write(output_path, bytes).map_err(|e| format!("Export write error: {e}"))?;
            return Ok(());
        }

        {
            let pixels_mut: &mut [u8] = bytemuck::cast_slice_mut(&mut img.data);
            apply_color_space_rgba8(pixels_mut, &color_space);
        }

        let enc = EncodeImage::rgba8(&img);
        let meta = EncodeMeta::default();
        let subsampling = if options.quality >= 90 {
            ChromaSubsampling::S444
        } else {
            ChromaSubsampling::S422
        };

        let mut bytes = match fmt.as_str() {
            "jpeg" | "jpg" => encode::encode_jpeg(&enc, options.quality, subsampling, &meta),
            "png" => encode::encode_png(&enc, &meta),
            "webp" => encode::encode_webp_lossless(&enc, &meta),
            "tiff" | "tif" => encode::encode_tiff(&enc, TiffCompression::Deflate, &meta),
            "avif" => encode::encode_avif(&enc, options.quality.clamp(1, 100), 6, &meta),
            other => return Err(format!("Unsupported export format: {other}")),
        }
        .map_err(|e| format!("Encode error: {e}"))?;

        if fmt == "jpeg" || fmt == "jpg" {
            bytes = inject_jpeg_icc_profile(&bytes, &color_space);
        } else if fmt == "png" {
            bytes = inject_png_icc_profile(&bytes, &color_space);
        }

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
        let mut packet = lightcraft_meta::write_xmp_lc(&meta, &lc);

        if let Some(lut_obj) = settings.get("lut").and_then(|v| v.as_object()) {
            if let Some(lut_id) = lut_obj.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                let strength = lut_obj
                    .get("strength")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(100.0)
                    .clamp(0.0, 100.0);
                let safe_id: String = lut_id
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                    .take(64)
                    .collect();
                if !safe_id.is_empty() {
                    let lut_block = format!(
                        "  <rdf:Description rdf:about=\"\" xmlns:galleria=\"http://galleria.expressive/ns/1.0/\" galleria:LutId=\"{safe_id}\" galleria:LutStrength=\"{strength:.1}\"/>\n"
                    );
                    if let Some(idx) = packet.rfind("</rdf:RDF>") {
                        packet.insert_str(idx, &lut_block);
                    }
                }
            }
        }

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
        let mut settings = serde_json::to_value(&*photo.develop).map_err(|e| e.to_string())?;

        if let Some(lut_id) = extract_xmp_attr(&xmp, "galleria:LutId") {
            let strength = extract_xmp_attr(&xmp, "galleria:LutStrength")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(100.0)
                .clamp(0.0, 100.0);
            if let Some(obj) = settings.as_object_mut() {
                obj.insert(
                    "lut".to_string(),
                    serde_json::json!({ "id": lut_id, "strength": strength }),
                );
            }
        }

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
