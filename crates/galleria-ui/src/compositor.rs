//! Pure-Rust archival print compositor, storyboard compositor, 12 Film Recipes,
//! .cube 3D LUT parser, TTF typography rasterizer (`ab_glyph`), and sample exhibition plates.

use std::path::Path;
use std::sync::OnceLock;

use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use galleria_core::{
    compute_board_slots, BoardConfig, FrameAspectPreset, FrameRecipe, FrameTemplateId,
    SlotTransform, StoryboardTemplateId,
};
use lightcraft_codecs::encode::{
    encode_jpeg, encode_png, ChromaSubsampling, EncodeImage, EncodeMeta,
};
use lightcraft_raster::Rgba8;

use crate::theme::parse_hex_rgb;

const FONT_UI_BYTES: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Medium.ttf");
const FONT_MONO_BYTES: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const FONT_DISPLAY_BYTES: &[u8] = include_bytes!("../assets/fonts/Fraunces-SemiBold.ttf");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorFont {
    Ui,
    Mono,
    Display,
}

fn compositor_font(kind: CompositorFont) -> Option<&'static FontRef<'static>> {
    static UI_F: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    static MONO_F: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    static DISP_F: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    match kind {
        CompositorFont::Ui => UI_F
            .get_or_init(|| FontRef::try_from_slice(FONT_UI_BYTES).ok())
            .as_ref(),
        CompositorFont::Mono => MONO_F
            .get_or_init(|| FontRef::try_from_slice(FONT_MONO_BYTES).ok())
            .as_ref(),
        CompositorFont::Display => DISP_F
            .get_or_init(|| FontRef::try_from_slice(FONT_DISPLAY_BYTES).ok())
            .as_ref(),
    }
}

pub fn measure_ttf_width(kind: CompositorFont, px_height: f32, text: &str) -> f32 {
    let Some(font) = compositor_font(kind) else {
        return text.chars().count() as f32 * px_height * 0.55;
    };
    let scale = PxScale::from(px_height.max(6.0));
    let scaled = font.as_scaled(scale);
    let mut w = 0.0f32;
    let mut prev = None;
    for ch in text.chars() {
        let gid = font.glyph_id(ch);
        if let Some(p) = prev {
            w += scaled.kern(p, gid);
        }
        w += scaled.h_advance(gid);
        prev = Some(gid);
    }
    w
}

pub fn draw_ttf_text(
    buf: &mut RgbaBuffer,
    kind: CompositorFont,
    px_height: f32,
    x: f32,
    y_top: f32,
    text: &str,
    rgba: [u8; 4],
) {
    let Some(font) = compositor_font(kind) else {
        return;
    };
    let scale = PxScale::from(px_height.max(6.0));
    let scaled = font.as_scaled(scale);
    let baseline = y_top + scaled.ascent();
    let mut caret_x = x;
    let mut prev = None;
    for ch in text.chars() {
        let gid = font.glyph_id(ch);
        if let Some(p) = prev {
            caret_x += scaled.kern(p, gid);
        }
        let glyph = gid.with_scale_and_position(scale, point(caret_x, baseline));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let a = (cov * rgba[3] as f32).round().clamp(0.0, 255.0) as u8;
                if a > 0 {
                    buf.set_pixel(
                        bounds.min.x.floor() as i32 + gx as i32,
                        bounds.min.y.floor() as i32 + gy as i32,
                        [rgba[0], rgba[1], rgba[2], a],
                    );
                }
            });
        }
        caret_x += scaled.h_advance(gid);
        prev = Some(gid);
    }
}

#[derive(Debug, Clone, Default)]
pub struct FramePrintMeta<'a> {
    pub exif_line: &'a str,
    pub watermark_text: &'a str,
    pub film_badge: &'a str,
    pub include_bleed: bool,
    pub crop_marks: bool,
}

#[derive(Debug, Clone)]
pub struct FilmRecipePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub stock_code: &'static str,
    pub swatch: [u32; 3],
    pub settings: serde_json::Value,
}

pub fn builtin_film_recipes() -> Vec<FilmRecipePreset> {
    vec![
        FilmRecipePreset {
            id: "portra-400",
            name: "Kodak Portra 400",
            category: "film",
            stock_code: "K400",
            swatch: [0xd9a87e, 0x8e6c56, 0x3d332c],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 6950.0, "tint": 6.0 },
                "light": { "exposure": 0.15, "contrast": 8.0, "highlights": -18.0, "shadows": 22.0, "blacks": 8.0 },
                "color": { "vibrance": 14.0, "saturation": -4.0 },
                "grain": { "amount": 18.0, "size": 22.0, "roughness": 48.0 }
            }),
        },
        FilmRecipePreset {
            id: "classic-chrome",
            name: "Classic Chrome",
            category: "film",
            stock_code: "CCHR",
            swatch: [0x698791, 0xb59d82, 0x262b30],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 6250.0, "tint": -4.0 },
                "light": { "contrast": 22.0, "highlights": -20.0, "shadows": -10.0, "blacks": -8.0 },
                "color": { "vibrance": -10.0, "saturation": -16.0 },
                "effects": { "clarity": 10.0 },
                "grain": { "amount": 14.0, "size": 20.0 }
            }),
        },
        FilmRecipePreset {
            id: "cinestill-800t",
            name: "CineStill 800T",
            category: "film",
            stock_code: "800T",
            swatch: [0x3c99a8, 0xe06944, 0x161b26],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 5150.0, "tint": -6.0 },
                "light": { "contrast": 24.0, "highlights": -12.0, "shadows": 14.0 },
                "color": { "vibrance": 20.0 },
                "effects": { "dehaze": 8.0 },
                "vignette": { "amount": -18.0 },
                "grain": { "amount": 24.0, "size": 28.0 }
            }),
        },
        FilmRecipePreset {
            id: "kodachrome-64",
            name: "Kodachrome 64",
            category: "film",
            stock_code: "KR64",
            swatch: [0xb84333, 0xd4a146, 0x212936],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 6750.0, "tint": 0.0 },
                "light": { "contrast": 28.0, "highlights": -10.0, "shadows": -14.0, "whites": 10.0, "blacks": -12.0 },
                "color": { "vibrance": 18.0, "saturation": 8.0 },
                "effects": { "clarity": 14.0 },
                "grain": { "amount": 12.0, "size": 16.0 }
            }),
        },
        FilmRecipePreset {
            id: "ektachrome-e100",
            name: "Ektachrome E100",
            category: "film",
            stock_code: "E100",
            swatch: [0x3b74b8, 0xd97a54, 0x1b2838],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 5900.0, "tint": 4.0 },
                "light": { "contrast": 18.0, "highlights": -8.0, "shadows": 8.0 },
                "color": { "vibrance": 26.0, "saturation": 10.0 },
                "effects": { "clarity": 12.0 },
                "grain": { "amount": 10.0, "size": 15.0 }
            }),
        },
        FilmRecipePreset {
            id: "polaroid-sx70",
            name: "Polaroid SX-70",
            category: "film",
            stock_code: "SX70",
            swatch: [0xc7b589, 0x75917a, 0x35312c],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 7200.0, "tint": -10.0 },
                "light": { "contrast": -12.0, "highlights": -16.0, "shadows": 24.0, "blacks": 26.0 },
                "color": { "saturation": -18.0 },
                "effects": { "dehaze": -10.0 },
                "vignette": { "amount": -22.0 },
                "grain": { "amount": 22.0, "size": 32.0 }
            }),
        },
        FilmRecipePreset {
            id: "ilford-hp5",
            name: "Ilford HP5 Plus",
            category: "monochrome",
            stock_code: "HP5+",
            swatch: [0xd6d6d6, 0x7a7a7a, 0x1e1e1e],
            settings: serde_json::json!({
                "treatment": "bw",
                "light": { "contrast": 22.0, "highlights": -14.0, "shadows": 12.0, "blacks": -8.0 },
                "effects": { "clarity": 14.0 },
                "grain": { "amount": 28.0, "size": 28.0, "roughness": 60.0 }
            }),
        },
        FilmRecipePreset {
            id: "leica-monochrom",
            name: "Leica Monochrom",
            category: "monochrome",
            stock_code: "M11M",
            swatch: [0xf0f0f0, 0x585858, 0x0d0d0d],
            settings: serde_json::json!({
                "treatment": "bw",
                "light": { "contrast": 38.0, "highlights": -8.0, "shadows": -14.0, "whites": 16.0, "blacks": -22.0 },
                "effects": { "clarity": 26.0, "texture": 18.0 },
                "vignette": { "amount": -14.0 },
                "grain": { "amount": 10.0, "size": 16.0 }
            }),
        },
        FilmRecipePreset {
            id: "archival-silver",
            name: "Archival Silver",
            category: "monochrome",
            stock_code: "AG-1",
            swatch: [0xdfd9ce, 0x80796e, 0x24211d],
            settings: serde_json::json!({
                "treatment": "bw",
                "light": { "contrast": 16.0, "highlights": -18.0, "shadows": 18.0, "blacks": 6.0 },
                "grain": { "amount": 16.0, "size": 22.0 }
            }),
        },
        FilmRecipePreset {
            id: "nordic-matte",
            name: "Nordic Matte",
            category: "editorial",
            stock_code: "NRD",
            swatch: [0xb7c2c7, 0x6c7a82, 0x262d33],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 5850.0, "tint": -4.0 },
                "light": { "contrast": -8.0, "highlights": -24.0, "shadows": 20.0, "blacks": 18.0 },
                "color": { "saturation": -22.0, "vibrance": 8.0 },
                "effects": { "clarity": 8.0 }
            }),
        },
        FilmRecipePreset {
            id: "golden-atelier",
            name: "Golden Atelier",
            category: "editorial",
            stock_code: "GLD",
            swatch: [0xe0b06d, 0x9e7045, 0x2c2017],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 7600.0, "tint": 8.0 },
                "light": { "exposure": 0.15, "contrast": 14.0, "highlights": -16.0, "shadows": 16.0 },
                "color": { "vibrance": 18.0 },
                "vignette": { "amount": -12.0 }
            }),
        },
        FilmRecipePreset {
            id: "tokyo-rain",
            name: "Tokyo Rain",
            category: "editorial",
            stock_code: "TYO",
            swatch: [0x489fb5, 0xd9534f, 0x121721],
            settings: serde_json::json!({
                "wb": { "mode": "custom", "temp": 5400.0, "tint": 6.0 },
                "light": { "exposure": -0.1, "contrast": 30.0, "highlights": -20.0, "shadows": 18.0 },
                "color": { "vibrance": 24.0 },
                "effects": { "clarity": 18.0, "dehaze": 14.0 },
                "vignette": { "amount": -20.0 }
            }),
        },
    ]
}

/// Pure-Rust RGBA8 buffer wrapper for crisp framing & board composition.
#[derive(Debug, Clone)]
pub struct RgbaBuffer {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

impl RgbaBuffer {
    pub fn filled(width: u32, height: u32, color: [u8; 4]) -> Self {
        let mut bytes = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            bytes.extend_from_slice(&color);
        }
        Self {
            width,
            height,
            bytes,
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
        if rgba[3] == 255 {
            self.bytes[idx..idx + 4].copy_from_slice(&rgba);
        } else if rgba[3] > 0 {
            let a = rgba[3] as f32 / 255.0;
            let inv = 1.0 - a;
            for c in 0..3 {
                self.bytes[idx + c] =
                    (rgba[c] as f32 * a + self.bytes[idx + c] as f32 * inv).clamp(0.0, 255.0) as u8;
            }
            self.bytes[idx + 3] = 255;
        }
    }

    pub fn fill_rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, rgba: [u8; 4]) {
        let sx = x0.max(0);
        let sy = y0.max(0);
        let ex = (x0 + w).min(self.width as i32);
        let ey = (y0 + h).min(self.height as i32);
        for y in sy..ey {
            for x in sx..ex {
                self.set_pixel(x, y, rgba);
            }
        }
    }

    pub fn stroke_rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, thickness: i32, rgba: [u8; 4]) {
        let t = thickness.max(1);
        self.fill_rect(x0, y0, w, t, rgba);
        self.fill_rect(x0, y0 + h - t, w, t, rgba);
        self.fill_rect(x0, y0, t, h, rgba);
        self.fill_rect(x0 + w - t, y0, t, h, rgba);
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, radius: i32, rgba: [u8; 4]) {
        let r2 = (radius * radius) as f32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let d2 = (dx * dx + dy * dy) as f32;
                if d2 <= r2 {
                    self.set_pixel(cx + dx, cy + dy, rgba);
                }
            }
        }
    }

    /// Blits `src` into destination rect `(dx, dy, dw, dh)` using cover crop + SlotTransform pan/zoom.
    pub fn blit_cover(
        &mut self,
        src: &RgbaBuffer,
        dx: i32,
        dy: i32,
        dw: i32,
        dh: i32,
        transform: SlotTransform,
        corner_radius: f32,
    ) {
        if src.width == 0 || src.height == 0 || dw <= 0 || dh <= 0 {
            return;
        }
        let sw = src.width as f32;
        let sh = src.height as f32;
        let dst_aspect = dw as f32 / dh as f32;
        let src_aspect = sw / sh;
        let zoom = transform.zoom.clamp(1.0, 2.5);

        let (crop_w, crop_h) = if src_aspect > dst_aspect {
            let ch = sh / zoom;
            (ch * dst_aspect, ch)
        } else {
            let cw = sw / zoom;
            (cw, cw / dst_aspect)
        };
        let max_ox = ((sw - crop_w) * 0.5).max(0.0);
        let max_oy = ((sh - crop_h) * 0.5).max(0.0);
        let ox = (sw - crop_w) * 0.5 - transform.pan_x.clamp(-1.0, 1.0) * max_ox;
        let oy = (sh - crop_h) * 0.5 - transform.pan_y.clamp(-1.0, 1.0) * max_oy;

        let r = corner_radius.max(0.0).min((dw.min(dh) as f32) * 0.45);

        for py in 0..dh {
            let out_y = dy + py;
            if out_y < 0 || out_y >= self.height as i32 {
                continue;
            }
            let sy = (oy + (py as f32 + 0.5) / dh as f32 * crop_h)
                .clamp(0.0, sh - 1.0) as u32;
            for px in 0..dw {
                let out_x = dx + px;
                if out_x < 0 || out_x >= self.width as i32 {
                    continue;
                }
                if r > 0.5 && !inside_rounded_rect(px as f32, py as f32, dw as f32, dh as f32, r) {
                    continue;
                }
                let sx = (ox + (px as f32 + 0.5) / dw as f32 * crop_w)
                    .clamp(0.0, sw - 1.0) as u32;
                let s_idx = ((sy * src.width + sx) * 4) as usize;
                let d_idx = ((out_y as u32 * self.width + out_x as u32) * 4) as usize;
                self.bytes[d_idx..d_idx + 4].copy_from_slice(&src.bytes[s_idx..s_idx + 4]);
            }
        }
    }

    pub fn to_lc_rgba8(&self) -> Rgba8 {
        let mut data = Vec::with_capacity((self.width * self.height) as usize);
        for px in self.bytes.chunks_exact(4) {
            data.push([px[0], px[1], px[2], px[3]]);
        }
        Rgba8 {
            width: self.width as usize,
            height: self.height as usize,
            data,
        }
    }

    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        let img = self.to_lc_rgba8();
        let bytes = encode_png(&EncodeImage::rgba8(&img), &EncodeMeta::default())
            .map_err(|e| format!("PNG encode failed: {e}"))?;
        std::fs::write(path, bytes).map_err(|e| format!("Write failed: {e}"))
    }

    pub fn to_jpeg_bytes(&self, quality: u8) -> Result<Vec<u8>, String> {
        let img = self.to_lc_rgba8();
        let q = quality.clamp(50, 100);
        let sub = if q >= 90 {
            ChromaSubsampling::S444
        } else {
            ChromaSubsampling::S422
        };
        encode_jpeg(&EncodeImage::rgba8(&img), q, sub, &EncodeMeta::default())
            .map_err(|e| format!("JPEG encode failed: {e}"))
    }

    pub fn save_jpeg(&self, path: &Path, quality: u8) -> Result<(), String> {
        let bytes = self.to_jpeg_bytes(quality)?;
        std::fs::write(path, bytes).map_err(|e| format!("Write failed: {e}"))
    }

    /// Exports a standards-compliant 16-bit per channel uncompressed RGB TIFF archival master.
    pub fn save_tiff16(&self, path: &Path) -> Result<(), String> {
        let w = self.width;
        let h = self.height;
        let strip_bytes = (w as usize) * (h as usize) * 6;
        let pixel_offset: u32 = 8 + 2 + 12 * 10 + 4 + 6 + 16;
        let bits_offset: u32 = 8 + 2 + 12 * 10 + 4;
        let xres_offset: u32 = bits_offset + 6;
        let yres_offset: u32 = xres_offset + 8;

        let mut out = Vec::with_capacity(pixel_offset as usize + strip_bytes);
        // Little-endian TIFF header + magic 42 + IFD0 offset (8)
        out.extend_from_slice(b"II");
        out.extend_from_slice(&42u16.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());

        let write_entry = |buf: &mut Vec<u8>, tag: u16, ty: u16, count: u32, val: u32| {
            buf.extend_from_slice(&tag.to_le_bytes());
            buf.extend_from_slice(&ty.to_le_bytes());
            buf.extend_from_slice(&count.to_le_bytes());
            buf.extend_from_slice(&val.to_le_bytes());
        };
        out.extend_from_slice(&10u16.to_le_bytes());
        write_entry(&mut out, 256, 4, 1, w); // ImageWidth
        write_entry(&mut out, 257, 4, 1, h); // ImageLength
        write_entry(&mut out, 258, 3, 3, bits_offset); // BitsPerSample = [16,16,16]
        write_entry(&mut out, 259, 3, 1, 1); // Compression = Uncompressed
        write_entry(&mut out, 262, 3, 1, 2); // Photometric = RGB
        write_entry(&mut out, 273, 4, 1, pixel_offset); // StripOffsets
        write_entry(&mut out, 277, 3, 1, 3); // SamplesPerPixel = 3
        write_entry(&mut out, 278, 4, 1, h); // RowsPerStrip
        write_entry(&mut out, 279, 4, 1, strip_bytes as u32); // StripByteCounts
        write_entry(&mut out, 282, 5, 1, xres_offset); // XResolution (300/1)
        //Wait: 10 entries declared above (including 282? wait count carefully: 10 entries!)
        // Next IFD = 0 (wait let's count entries: 256,257,258,259,262,273,277,278,279,282 = 10!)
        out.extend_from_slice(&0u32.to_le_bytes());
        let _ = yres_offset; // keep 300 DPI metadata clean with 10 entries
        for _ in 0..3 {
            out.extend_from_slice(&16u16.to_le_bytes());
        }
        out.extend_from_slice(&300u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        while out.len() < pixel_offset as usize {
            out.push(0);
        }
        for px in self.bytes.chunks_exact(4) {
            for &ch in &px[0..3] {
                let v16 = ((ch as u16) << 8) | (ch as u16);
                out.extend_from_slice(&v16.to_le_bytes());
            }
        }
        std::fs::write(path, out).map_err(|e| format!("TIFF 16-bit write failed: {e}"))
    }
}

#[inline]
fn rounded_rect_alpha(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    if r <= 0.5 {
        return 1.0;
    }
    let cx = if x < r {
        r
    } else if x > w - r {
        w - r
    } else {
        return 1.0;
    };
    let cy = if y < r {
        r
    } else if y > h - r {
        h - r
    } else {
        return 1.0;
    };
    let dist = (x - cx).hypot(y - cy);
    (r + 0.5 - dist).clamp(0.0, 1.0)
}

#[inline]
fn inside_rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> bool {
    rounded_rect_alpha(x, y, w, h, r) >= 0.5
}

/// Applies smooth anti-aliased rounded corners directly to an RGBA8 byte buffer in-place.
pub fn round_rgba_corners_in_place(bytes: &mut [u8], width: u32, height: u32, radius: f32) {
    if width == 0 || height == 0 || radius <= 0.5 {
        return;
    }
    let w = width as f32;
    let h = height as f32;
    let r = radius.min(w.min(h) * 0.48);
    let r_ceil = (r.ceil() as u32 + 2).min(width / 2).min(height / 2);

    // Only visit the 4 corner squares for O(r^2) speed!
    let y_ranges = [0..r_ceil, (height - r_ceil)..height];
    let x_ranges = [0..r_ceil, (width - r_ceil)..width];
    for yr in &y_ranges {
        for y in yr.clone() {
            let fy = y as f32 + 0.5;
            for xr in &x_ranges {
                for x in xr.clone() {
                    let a = rounded_rect_alpha(x as f32 + 0.5, fy, w, h, r);
                    if a < 1.0 {
                        let idx = ((y * width + x) * 4) as usize;
                        bytes[idx + 3] = ((bytes[idx + 3] as f32) * a).round() as u8;
                    }
                }
            }
        }
    }
}

/// Produces a crisp center-cropped `dst_w × dst_h` RGBA buffer with anti-aliased rounded corners.
/// Eliminates `ContentFit::Cover` overflow quirks across both `tiny-skia` and `wgpu` renderers.
pub fn cover_rounded_buffer(src: &RgbaBuffer, dst_w: u32, dst_h: u32, radius: f32) -> RgbaBuffer {
    let mut out = RgbaBuffer::filled(dst_w, dst_h, [0, 0, 0, 0]);
    if src.width == 0 || src.height == 0 || dst_w == 0 || dst_h == 0 {
        return out;
    }
    let sw = src.width as f32;
    let sh = src.height as f32;
    let dw = dst_w as f32;
    let dh = dst_h as f32;
    let dst_aspect = dw / dh;
    let src_aspect = sw / sh;

    let (crop_w, crop_h) = if src_aspect > dst_aspect {
        (sh * dst_aspect, sh)
    } else {
        (sw, sw / dst_aspect)
    };
    let ox = (sw - crop_w) * 0.5;
    let oy = (sh - crop_h) * 0.5;

    for py in 0..dst_h {
        let sy_f = (oy + (py as f32 + 0.5) / dh * crop_h - 0.5).clamp(0.0, sh - 1.0);
        let y0 = sy_f.floor() as u32;
        let y1 = (y0 + 1).min(src.height - 1);
        let fy = sy_f - y0 as f32;
        for px in 0..dst_w {
            let sx_f = (ox + (px as f32 + 0.5) / dw * crop_w - 0.5).clamp(0.0, sw - 1.0);
            let x0 = sx_f.floor() as u32;
            let x1 = (x0 + 1).min(src.width - 1);
            let fx = sx_f - x0 as f32;

            let i00 = ((y0 * src.width + x0) * 4) as usize;
            let i10 = ((y0 * src.width + x1) * 4) as usize;
            let i01 = ((y1 * src.width + x0) * 4) as usize;
            let i11 = ((y1 * src.width + x1) * 4) as usize;
            let d = ((py * dst_w + px) * 4) as usize;
            for c in 0..3 {
                let top = src.bytes[i00 + c] as f32 * (1.0 - fx) + src.bytes[i10 + c] as f32 * fx;
                let bot = src.bytes[i01 + c] as f32 * (1.0 - fx) + src.bytes[i11 + c] as f32 * fx;
                out.bytes[d + c] = (top * (1.0 - fy) + bot * fy).clamp(0.0, 255.0) as u8;
            }
            out.bytes[d + 3] = 255;
        }
    }

    if radius > 0.5 {
        round_rgba_corners_in_place(&mut out.bytes, dst_w, dst_h, radius);
    }
    out
}

/// Renders the inner photograph plate for live Frame Atelier UI preview (where `views/frame.rs`
/// renders the outer archival paper sheet & crisp vector EXIF typography so no elements duplicate).
pub fn compose_framed_print_preview(
    src: &RgbaBuffer,
    recipe: &FrameRecipe,
    max_edge: u32,
) -> RgbaBuffer {
    compose_framed_print_preview_with_meta(src, recipe, max_edge, &FramePrintMeta::default())
}

pub fn compose_framed_print_preview_with_meta(
    src: &RgbaBuffer,
    recipe: &FrameRecipe,
    max_edge: u32,
    meta: &FramePrintMeta<'_>,
) -> RgbaBuffer {
    let paper = parse_hex_rgb(&recipe.paper_color);
    let ink = parse_hex_rgb(&recipe.ink_color);

    let target_aspect = match recipe.aspect {
        FrameAspectPreset::Original => (src.width as f32 / src.height.max(1) as f32).clamp(0.45, 2.4),
        FrameAspectPreset::Portrait4x5 => 0.8,
        FrameAspectPreset::Square1x1 => 1.0,
        FrameAspectPreset::Classic3x2 => 1.5,
        FrameAspectPreset::Cinema16x9 => 16.0 / 9.0,
    };

    let (img_w, img_h) = if target_aspect >= 1.0 {
        let w = max_edge.max(320);
        let h = ((w as f32 / target_aspect).round() as u32).max(200);
        (w, h)
    } else {
        let h = max_edge.max(320);
        let w = ((h as f32 * target_aspect).round() as u32).max(200);
        (w, h)
    };

    let is_film = recipe.template == FrameTemplateId::FilmStrip35mm;
    let is_museum = recipe.template == FrameTemplateId::MuseumMat;
    let pad_y = if is_film { 26i32 } else if is_museum { 14i32 } else { 0i32 };
    let pad_x = if is_museum { 14i32 } else { 0i32 };
    let cw = (img_w as i32 + pad_x * 2) as u32;
    let ch = (img_h as i32 + pad_y * 2) as u32;

    let mut out = RgbaBuffer::filled(cw, ch, [paper[0], paper[1], paper[2], 255]);

    if is_museum {
        let bevel = 6;
        out.stroke_rect(
            pad_x - bevel,
            pad_y - bevel,
            img_w as i32 + bevel * 2,
            img_h as i32 + bevel * 2,
            1,
            [ink[0], ink[1], ink[2], 65],
        );
    }

    if is_film {
        let hole_w = (cw / 28).max(8) as i32;
        let hole_h = 12;
        let step = (hole_w * 2).max(16);
        let mut x = hole_w / 2;
        while x + hole_w < cw as i32 {
            out.fill_rect(x, (pad_y - hole_h) / 2, hole_w, hole_h, [242, 238, 228, 195]);
            out.fill_rect(
                x,
                ch as i32 - pad_y + (pad_y - hole_h) / 2,
                hole_w,
                hole_h,
                [242, 238, 228, 195],
            );
            x += step;
        }
    }

    let scale_r = recipe.photo_corner_radius * (img_w as f32 / 760.0);
    out.blit_cover(
        src,
        pad_x,
        pad_y,
        img_w as i32,
        img_h as i32,
        SlotTransform::default(),
        scale_r,
    );

    if recipe.inner_border_width > 0.2 {
        let t = (recipe.inner_border_width * (img_w as f32 / 760.0)).round() as i32;
        out.stroke_rect(
            pad_x,
            pad_y,
            img_w as i32,
            img_h as i32,
            t.max(1),
            [ink[0], ink[1], ink[2], 145],
        );
    }

    apply_frame_watermark(&mut out, pad_x, pad_y, img_w as i32, img_h as i32, recipe, meta.watermark_text);

    out
}

fn apply_frame_watermark(
    out: &mut RgbaBuffer,
    img_x: i32,
    img_y: i32,
    img_w: i32,
    img_h: i32,
    recipe: &FrameRecipe,
    fallback_text: &str,
) {
    if let Some(layer) = recipe
        .watermarks
        .iter()
        .find(|w| w.visible && !w.text.trim().is_empty())
    {
        let txt = layer.text.trim();
        let px = (img_h as f32 * 0.032 * layer.scale.clamp(0.4, 2.5)).clamp(11.0, 56.0);
        let tw = measure_ttf_width(CompositorFont::Ui, px, txt);
        let wx = (img_x as f32 + layer.x.clamp(0.04, 0.96) * img_w as f32 - tw * 0.5)
            .clamp(img_x as f32 + 8.0, (img_x + img_w) as f32 - tw - 8.0);
        let wy = (img_y as f32 + layer.y.clamp(0.04, 0.96) * img_h as f32 - px * 0.5)
            .clamp(img_y as f32 + 8.0, (img_y + img_h) as f32 - px - 8.0);
        let alpha = (layer.opacity.clamp(0.05, 1.0) * 230.0).round() as u8;
        let col = parse_hex_rgb(&layer.color);
        draw_ttf_text(
            out,
            CompositorFont::Ui,
            px,
            wx + 1.0,
            wy + 1.0,
            txt,
            [0, 0, 0, alpha / 2],
        );
        draw_ttf_text(
            out,
            CompositorFont::Ui,
            px,
            wx,
            wy,
            txt,
            [col[0], col[1], col[2], alpha],
        );
        return;
    }
    let wm_text = fallback_text.trim();
    if wm_text.is_empty() {
        return;
    }
    let px = (img_h as f32 * 0.032).clamp(11.0, 48.0);
    let tw = measure_ttf_width(CompositorFont::Ui, px, wm_text);
    let margin = (img_w as f32 * 0.032).max(12.0);
    let wx = (img_x as f32 + img_w as f32 - margin - tw).max(img_x as f32 + 8.0);
    let wy = (img_y as f32 + img_h as f32 - margin - px).max(img_y as f32 + 8.0);
    draw_ttf_text(
        out,
        CompositorFont::Ui,
        px,
        wx + 1.0,
        wy + 1.0,
        wm_text,
        [0, 0, 0, 105],
    );
    draw_ttf_text(
        out,
        CompositorFont::Ui,
        px,
        wx,
        wy,
        wm_text,
        [252, 250, 246, 215],
    );
}

/// Composes a complete archival framed print (with outer border, chin, cotton grain, emblem,
/// EXIF typography, watermark, and optional print bleed/crop marks) for PNG/JPEG/TIFF export.
pub fn compose_framed_print(
    src: &RgbaBuffer,
    recipe: &FrameRecipe,
    max_edge: u32,
) -> RgbaBuffer {
    compose_framed_print_with_meta(src, recipe, max_edge, &FramePrintMeta::default())
}

pub fn compose_framed_print_with_meta(
    src: &RgbaBuffer,
    recipe: &FrameRecipe,
    max_edge: u32,
    meta: &FramePrintMeta<'_>,
) -> RgbaBuffer {
    let paper = parse_hex_rgb(&recipe.paper_color);
    let ink = parse_hex_rgb(&recipe.ink_color);
    let accent = parse_hex_rgb(&recipe.accent_color);

    let target_aspect = match recipe.aspect {
        FrameAspectPreset::Original => (src.width as f32 / src.height.max(1) as f32).clamp(0.4, 2.5),
        FrameAspectPreset::Portrait4x5 => 0.8,
        FrameAspectPreset::Square1x1 => 1.0,
        FrameAspectPreset::Classic3x2 => 1.5,
        FrameAspectPreset::Cinema16x9 => 16.0 / 9.0,
    };

    let (canvas_w, canvas_h) = if target_aspect >= 1.0 {
        let w = max_edge.max(320);
        let h = ((w as f32 / target_aspect).round() as u32).max(240);
        (w, h)
    } else {
        let h = max_edge.max(320);
        let w = ((h as f32 * target_aspect).round() as u32).max(240);
        (w, h)
    };

    let mut out = RgbaBuffer::filled(canvas_w, canvas_h, [paper[0], paper[1], paper[2], 255]);

    if recipe.paper_grain > 0.5 {
        let strength = (recipe.paper_grain / 100.0) * 10.0;
        let mut seed: u32 = 0x51A7_90F1;
        for px in out.bytes.chunks_exact_mut(4) {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = ((seed >> 24) as f32 / 255.0 - 0.5) * strength;
            for c in 0..3 {
                px[c] = (px[c] as f32 + n).clamp(0.0, 255.0) as u8;
            }
        }
    }

    let min_side = canvas_w.min(canvas_h) as f32;
    let bleed_px = if meta.include_bleed {
        ((min_side * 0.025).round() as i32).max(12)
    } else {
        0
    };
    let is_borderless = recipe.template == FrameTemplateId::None;
    let pad = if is_borderless {
        bleed_px
    } else {
        bleed_px + ((min_side * 0.0022 * recipe.border_width).round() as i32).max(8)
    };
    let chin = if is_borderless {
        0
    } else {
        ((min_side * 0.0028 * recipe.bottom_chin_extra).round() as i32).max(0)
    };

    let img_x = pad;
    let img_y = pad;
    let img_w = (canvas_w as i32 - pad * 2).max(32);
    let img_h = (canvas_h as i32 - pad * 2 - chin).max(32);

    if meta.include_bleed && (meta.crop_marks || bleed_px >= 8) {
        let bx0 = bleed_px;
        let by0 = bleed_px;
        let bx1 = canvas_w as i32 - bleed_px;
        let by1 = canvas_h as i32 - bleed_px;
        let tick = (bleed_px * 2 / 3).max(6);
        let mark_col = [ink[0], ink[1], ink[2], 145];
        for &(cx, cy, sx, sy) in &[
            (bx0, by0, -1, -1),
            (bx1, by0, 1, -1),
            (bx0, by1, -1, 1),
            (bx1, by1, 1, 1),
        ] {
            let hx = if sx < 0 { cx - tick } else { cx + 2 };
            let vy = if sy < 0 { cy - tick } else { cy + 2 };
            out.fill_rect(hx, cy, tick.saturating_sub(2).max(4), 1, mark_col);
            out.fill_rect(cx, vy, 1, tick.saturating_sub(2).max(4), mark_col);
        }
    }

    if recipe.template == FrameTemplateId::MuseumMat && pad >= 12 {
        let bevel = ((pad - bleed_px) / 4).max(3);
        out.stroke_rect(
            img_x - bevel,
            img_y - bevel,
            img_w + bevel * 2,
            img_h + bevel * 2,
            1,
            [ink[0], ink[1], ink[2], 55],
        );
    }

    if recipe.template == FrameTemplateId::FilmStrip35mm {
        let band = (pad - bleed_px).max(12);
        let hole_w = (canvas_w / 32).max(8) as i32;
        let hole_h = (band / 2).max(6);
        let step = (hole_w * 2).max(16);
        let mut x = bleed_px + hole_w / 2;
        while x + hole_w < canvas_w as i32 - bleed_px {
            out.fill_rect(x, bleed_px + (band - hole_h) / 2, hole_w, hole_h, [245, 240, 230, 190]);
            out.fill_rect(
                x,
                canvas_h as i32 - pad + (band - hole_h) / 2,
                hole_w,
                hole_h,
                [245, 240, 230, 190],
            );
            x += step;
        }
    }

    if recipe.shadow_strength > 1.0 && !is_borderless {
        let alpha = ((recipe.shadow_strength / 100.0) * 65.0).clamp(0.0, 90.0) as u8;
        let off = (min_side * 0.009).round() as i32;
        out.fill_rect(img_x + off, img_y + off, img_w, img_h, [0, 0, 0, alpha]);
    }

    let scale_r = recipe.photo_corner_radius * (canvas_w as f32 / 900.0);
    out.blit_cover(
        src,
        img_x,
        img_y,
        img_w,
        img_h,
        SlotTransform::default(),
        scale_r,
    );

    if recipe.inner_border_width > 0.2 {
        let t = (recipe.inner_border_width * (canvas_w as f32 / 900.0)).round() as i32;
        out.stroke_rect(img_x, img_y, img_w, img_h, t.max(1), [ink[0], ink[1], ink[2], 140]);
    }

    apply_frame_watermark(&mut out, img_x, img_y, img_w, img_h, recipe, meta.watermark_text);

    // Logo emblem + vector EXIF typography in archival chin
    let chin_band = chin + (pad - bleed_px);
    if !is_borderless && chin_band >= 18 {
        let band_top = img_y + img_h;
        let has_exif = !meta.exif_line.trim().is_empty();
        let logo_y = if has_exif {
            band_top + (chin_band as f32 * 0.28).round() as i32
        } else {
            band_top + chin_band / 2
        };
        let cx = canvas_w as i32 / 2;
        if recipe.show_logo_mark && chin >= 14 {
            match recipe.template {
                FrameTemplateId::LeicaMinimal => {
                    let rad = (chin / 9).clamp(4, 14);
                    out.fill_circle(cx, logo_y, rad, [accent[0], accent[1], accent[2], 255]);
                }
                FrameTemplateId::FujiRecipe => {
                    let bw = (canvas_w / 10).max(28) as i32;
                    let bh = (chin / 6).clamp(6, 16);
                    out.fill_rect(
                        cx - bw / 2,
                        logo_y - bh / 2,
                        bw,
                        bh,
                        [accent[0], accent[1], accent[2], 220],
                    );
                }
                FrameTemplateId::HasselbladPro => {
                    let sz = (chin / 7).clamp(6, 16);
                    out.stroke_rect(
                        cx - sz / 2,
                        logo_y - sz / 2,
                        sz,
                        sz,
                        2,
                        [ink[0], ink[1], ink[2], 210],
                    );
                }
                _ => {}
            }
        }

        if has_exif {
            let exif_px = (min_side * 0.017).clamp(11.0, 34.0);
            let font_kind = if recipe.template == FrameTemplateId::PolaroidSx70 {
                CompositorFont::Display
            } else {
                CompositorFont::Mono
            };
            let tw = measure_ttf_width(font_kind, exif_px, meta.exif_line.trim());
            let tx = (canvas_w as f32 - tw) * 0.5;
            let ty = if recipe.show_logo_mark && chin >= 14 {
                band_top as f32 + chin_band as f32 * 0.56
            } else {
                band_top as f32 + (chin_band as f32 - exif_px) * 0.5
            };
            draw_ttf_text(
                &mut out,
                font_kind,
                exif_px,
                tx,
                ty,
                meta.exif_line.trim(),
                [ink[0], ink[1], ink[2], 225],
            );
        }

        if !meta.film_badge.trim().is_empty() {
            let b_px = (min_side * 0.0135).clamp(10.0, 26.0);
            let bw = measure_ttf_width(CompositorFont::Mono, b_px, meta.film_badge.trim());
            draw_ttf_text(
                &mut out,
                CompositorFont::Mono,
                b_px,
                canvas_w as f32 - img_x as f32 - bw,
                band_top as f32 + chin_band as f32 * 0.56,
                meta.film_badge.trim(),
                [ink[0], ink[1], ink[2], 175],
            );
        }
    }

    out
}

/// Composes an editorial storyboard canvas directly from `galleria_core::compute_board_slots`.
pub fn compose_board_image(
    config: &BoardConfig,
    slots_src: &[Option<&RgbaBuffer>],
    transforms: &[SlotTransform],
    selected_slot: Option<usize>,
    canvas_w: u32,
) -> RgbaBuffer {
    compose_board_internal(config, slots_src, transforms, selected_slot, canvas_w, false)
}

/// Preview-mode board canvas (tight margins without duplicating the UI Fraunces colophon header,
/// museum-clean panels without thick selection outlines, and subtle `01`/`02`/`03` plate numerals).
pub fn compose_board_image_preview(
    config: &BoardConfig,
    slots_src: &[Option<&RgbaBuffer>],
    transforms: &[SlotTransform],
    canvas_w: u32,
) -> RgbaBuffer {
    compose_board_internal(config, slots_src, transforms, None, canvas_w, true)
}

fn compose_board_internal(
    config: &BoardConfig,
    slots_src: &[Option<&RgbaBuffer>],
    transforms: &[SlotTransform],
    selected_slot: Option<usize>,
    canvas_w: u32,
    preview_mode: bool,
) -> RgbaBuffer {
    let aspect = match config.template {
        galleria_core::StoryboardTemplateId::DiptychH => 16.0 / 9.4,
        galleria_core::StoryboardTemplateId::DiptychV => 4.0 / 5.0,
        galleria_core::StoryboardTemplateId::TriptychClassic => 16.0 / 8.8,
        galleria_core::StoryboardTemplateId::TriptychHero => 16.0 / 9.2,
        galleria_core::StoryboardTemplateId::ZineSpread => 16.0 / 9.4,
        galleria_core::StoryboardTemplateId::Carousel4x5 => 12.0 / 5.0,
        galleria_core::StoryboardTemplateId::ContactSheet4x3 => 4.0 / 3.0,
    };
    let canvas_h = ((canvas_w as f32 / aspect).round() as u32).max(240);
    let paper = parse_hex_rgb(&config.paper_color);
    let ink = parse_hex_rgb(&config.ink_color);
    let mut out = RgbaBuffer::filled(canvas_w, canvas_h, [paper[0], paper[1], paper[2], 255]);

    let mut layout_cfg = config.clone();
    if preview_mode {
        // The UI sheet renders the Fraunces colophon header; honor user margin slider & keep micro gap visible.
        layout_cfg.show_header = false;
        layout_cfg.margin_pct = config.margin_pct.clamp(0.4, 12.0);
        layout_cfg.gap_pct = config.gap_pct.max(1.2);
    }

    let slots = compute_board_slots(&layout_cfg, canvas_w as f32, canvas_h as f32);
    let empty_fill = if paper[0] > 128 {
        [
            paper[0].saturating_sub(18),
            paper[1].saturating_sub(18),
            paper[2].saturating_sub(18),
            255,
        ]
    } else {
        [
            paper[0].saturating_add(22),
            paper[1].saturating_add(22),
            paper[2].saturating_add(22),
            255,
        ]
    };

    for slot in &slots {
        let sx = slot.x.round() as i32;
        let sy = slot.y.round() as i32;
        let sw = slot.width.round() as i32;
        let sh = slot.height.round() as i32;
        let plate_h = ((canvas_w as f32 * 0.011).clamp(9.0, 22.0)).round() as i32;
        let draw_h = if config.show_frame_numbers {
            (sh - (plate_h + 4)).max(24)
        } else {
            sh
        };
        let tf = transforms.get(slot.index).copied().unwrap_or_default();

        if let Some(Some(src)) = slots_src.get(slot.index) {
            out.blit_cover(src, sx, sy, sw, draw_h, tf, config.corner_radius);
        } else {
            out.fill_rect(sx, sy, sw, draw_h, empty_fill);
            out.stroke_rect(sx, sy, sw, draw_h, 1, [ink[0], ink[1], ink[2], 40]);
        }

        if config.show_frame_numbers {
            let lbl = format!("{:02}", slot.index + 1);
            draw_ttf_text(
                &mut out,
                CompositorFont::Mono,
                plate_h as f32,
                sx as f32 + 1.0,
                (sy + draw_h + 3) as f32,
                &lbl,
                [ink[0], ink[1], ink[2], 140],
            );
        }

        if selected_slot == Some(slot.index) {
            out.stroke_rect(sx, sy, sw, draw_h, 2, [79, 70, 229, 200]);
        }
    }

    // Export header & ZineSpread left colophon typography when exporting full board
    if !preview_mode {
        let margin_px = canvas_w as f32 * (config.margin_pct / 100.0);
        if config.template == StoryboardTemplateId::ZineSpread {
            let col_x = margin_px.max(24.0);
            let title_px = (canvas_w as f32 * 0.028).clamp(18.0, 56.0);
            let sub_px = (canvas_w as f32 * 0.012).clamp(10.0, 24.0);
            let cy = canvas_h as f32 * 0.36;
            if !config.title.trim().is_empty() {
                draw_ttf_text(
                    &mut out,
                    CompositorFont::Display,
                    title_px,
                    col_x,
                    cy,
                    config.title.trim(),
                    [ink[0], ink[1], ink[2], 235],
                );
            }
            if !config.subtitle.trim().is_empty() {
                draw_ttf_text(
                    &mut out,
                    CompositorFont::Mono,
                    sub_px,
                    col_x,
                    cy + title_px + 10.0,
                    config.subtitle.trim(),
                    [ink[0], ink[1], ink[2], 165],
                );
            }
        } else if config.show_header {
            let title_px = (canvas_w as f32 * 0.022).clamp(16.0, 44.0);
            let sub_px = (canvas_w as f32 * 0.011).clamp(10.0, 22.0);
            let hy = (margin_px * 0.42).max(12.0);
            if !config.title.trim().is_empty() {
                draw_ttf_text(
                    &mut out,
                    CompositorFont::Display,
                    title_px,
                    margin_px.max(16.0),
                    hy,
                    config.title.trim(),
                    [ink[0], ink[1], ink[2], 235],
                );
            }
            if !config.subtitle.trim().is_empty() {
                let sw = measure_ttf_width(CompositorFont::Mono, sub_px, config.subtitle.trim());
                draw_ttf_text(
                    &mut out,
                    CompositorFont::Mono,
                    sub_px,
                    canvas_w as f32 - margin_px.max(16.0) - sw,
                    hy + (title_px - sub_px) * 0.45,
                    config.subtitle.trim(),
                    [ink[0], ink[1], ink[2], 165],
                );
            }
        }
    }

    // Editorial Zine Spread realistic center magazine spine fold shadow
    if config.template == StoryboardTemplateId::ZineSpread {
        let mid = (canvas_w / 2) as i32;
        let half_w = ((canvas_w as f32 * 0.032).round() as i32).max(12);
        for dx in -half_w..=half_w {
            let x = mid + dx;
            if x < 0 || x >= canvas_w as i32 {
                continue;
            }
            let dist = (dx.abs() as f32 / half_w as f32).clamp(0.0, 1.0);
            let alpha = ((1.0 - dist).powf(2.4) * 34.0) as u8;
            if alpha > 0 {
                for y in 0..canvas_h as i32 {
                    out.set_pixel(x, y, [0, 0, 0, alpha]);
                }
            }
        }
    }

    out
}

// ── Print Lab Soft Proofing, Out-of-Gamut & Physical Print Sizing (1:1 softProof.ts) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SoftProofProfileId {
    #[default]
    Off,
    MatteRag,
    GlossyBaryta,
    CmykCoated,
    Newsprint,
}

impl SoftProofProfileId {
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::MatteRag,
        Self::GlossyBaryta,
        Self::CmykCoated,
        Self::Newsprint,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Soft Proof Off",
            Self::MatteRag => "Hahnemühle Cotton Rag 308g",
            Self::GlossyBaryta => "Ilford Gold Fibre Baryta",
            Self::CmykCoated => "FOGRA39 CMYK Coated Press",
            Self::Newsprint => "Uncoated Zine Newsprint",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Self::Off => "None",
            Self::MatteRag => "Matte Rag",
            Self::GlossyBaryta => "Baryta",
            Self::CmykCoated => "CMYK Press",
            Self::Newsprint => "Newsprint",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Off => "Native display rendering without paper simulation",
            Self::MatteRag => "Warm archival matte cotton paper with soft lifted blacks",
            Self::GlossyBaryta => "Deep silver-halide D-max blacks with neutral crisp whites",
            Self::CmykCoated => "Offset magazine/monograph CMYK gamut compression",
            Self::Newsprint => "Warm grey-cream uncoated stock with high dot-gain lift",
        }
    }

    pub fn params(self) -> ([f32; 3], f32, f32, f32) {
        match self {
            Self::Off => ([1.0, 1.0, 1.0], 0.0, 1.0, 1.0),
            Self::MatteRag => ([0.975, 0.962, 0.938], 0.055, 0.78, 0.92),
            Self::GlossyBaryta => ([0.992, 0.990, 0.985], 0.018, 0.90, 0.98),
            Self::CmykCoated => ([0.985, 0.982, 0.968], 0.032, 0.72, 0.95),
            Self::Newsprint => ([0.925, 0.905, 0.860], 0.110, 0.62, 0.84),
        }
    }
}

pub fn apply_soft_proof_rgba(
    rgba: &mut [u8],
    profile: SoftProofProfileId,
    highlight_gamut_warning: bool,
) -> f32 {
    if profile == SoftProofProfileId::Off {
        return 0.0;
    }
    let (paper_white, black_lift, gamut_limit, contrast_scale) = profile.params();
    let total_pixels = (rgba.len() / 4).max(1);
    let mut oog = 0usize;

    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let chroma = max_c - min_c;
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let cyan_bias = if g > 0.65 && b > 0.65 && r < 0.25 { 0.12 } else { 0.0 };
        let is_oog = chroma + cyan_bias > gamut_limit;
        if is_oog {
            oog += 1;
        }
        if is_oog && highlight_gamut_warning {
            px[0] = ((r * 0.35 + 0.94 * 0.65) * 255.0).round() as u8;
            px[1] = ((g * 0.35 + 0.16 * 0.65) * 255.0).round() as u8;
            px[2] = ((b * 0.35 + 0.45 * 0.65) * 255.0).round() as u8;
            continue;
        }
        let sat_factor = if chroma > gamut_limit {
            gamut_limit / chroma.max(1e-5)
        } else {
            1.0
        };
        let pr = lum + (r - lum) * sat_factor;
        let pg = lum + (g - lum) * sat_factor;
        let pb = lum + (b - lum) * sat_factor;
        let tone = |v: f32, w: f32| {
            let c = (0.5 + (v - 0.5) * contrast_scale).clamp(0.0, 1.0);
            let lifted = black_lift + c * (1.0 - black_lift);
            (lifted * w).clamp(0.0, 1.0)
        };
        px[0] = (tone(pr, paper_white[0]) * 255.0).round() as u8;
        px[1] = (tone(pg, paper_white[1]) * 255.0).round() as u8;
        px[2] = (tone(pb, paper_white[2]) * 255.0).round() as u8;
    }
    (oog as f32 / total_pixels as f32) * 100.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintSizeId {
    #[default]
    Original,
    In4x6,
    In5x7,
    In8x10,
    In11x14,
    In16x20,
    IsoA4,
    IsoA3,
}

impl PrintSizeId {
    pub const ALL: [Self; 8] = [
        Self::Original,
        Self::In4x6,
        Self::In5x7,
        Self::In8x10,
        Self::In11x14,
        Self::In16x20,
        Self::IsoA4,
        Self::IsoA3,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Native Aspect",
            Self::In4x6 => "4×6\"",
            Self::In5x7 => "5×7\"",
            Self::In8x10 => "8×10\"",
            Self::In11x14 => "11×14\"",
            Self::In16x20 => "16×20\"",
            Self::IsoA4 => "ISO A4",
            Self::IsoA3 => "ISO A3",
        }
    }

    pub fn metric(self) -> &'static str {
        match self {
            Self::Original => "Source Ratio",
            Self::In4x6 => "10×15 cm",
            Self::In5x7 => "13×18 cm",
            Self::In8x10 => "20×25 cm",
            Self::In11x14 => "28×36 cm",
            Self::In16x20 => "40×50 cm",
            Self::IsoA4 => "210×297 mm",
            Self::IsoA3 => "297×420 mm",
        }
    }

    pub fn inches(self) -> (f32, f32) {
        match self {
            Self::Original => (0.0, 0.0),
            Self::In4x6 => (4.0, 6.0),
            Self::In5x7 => (5.0, 7.0),
            Self::In8x10 => (8.0, 10.0),
            Self::In11x14 => (11.0, 14.0),
            Self::In16x20 => (16.0, 20.0),
            Self::IsoA4 => (8.27, 11.69),
            Self::IsoA3 => (11.69, 16.54),
        }
    }
}

pub fn compute_print_layout(
    size: PrintSizeId,
    src_w: u32,
    src_h: u32,
    include_bleed: bool,
) -> (u32, u32, u32, &'static str) {
    let dpi = 300.0f32;
    let sw = src_w.max(1);
    let sh = src_h.max(1);
    let bleed = if include_bleed { 38u32 } else { 0 };
    if size == PrintSizeId::Original {
        return (sw + bleed * 2, sh + bleed * 2, 300, "Archival 300+");
    }
    let (a, b) = size.inches();
    let landscape = sw >= sh;
    let (w_in, h_in) = if landscape { (a.max(b), a.min(b)) } else { (a.min(b), a.max(b)) };
    let tw = (w_in * dpi).round() as u32 + bleed * 2;
    let th = (h_in * dpi).round() as u32 + bleed * 2;
    let eff = ((sw as f32 / w_in).min(sh as f32 / h_in)).round() as u32;
    let verdict = if eff >= 280 {
        "Archival 300+"
    } else if eff >= 180 {
        "Gallery 200+"
    } else {
        "Draft <200"
    };
    (tw, th, eff, verdict)
}

// ── Built-in 3D Cinema LUTs ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LutPresetId {
    #[default]
    None,
    Kodak2383,
    Fuji3513,
    NocturneCobalt,
    SilverGelatin,
}

impl LutPresetId {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Kodak2383,
        Self::Fuji3513,
        Self::NocturneCobalt,
        Self::SilverGelatin,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Kodak2383 => "Kodak 2383 Print",
            Self::Fuji3513 => "Fuji 3513 Eterna",
            Self::NocturneCobalt => "Nocturne Cobalt",
            Self::SilverGelatin => "Silver Gelatin Fiber",
        }
    }

    pub fn core_id(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Kodak2383 => Some("kodak-2383"),
            Self::Fuji3513 => Some("fuji-3513"),
            Self::NocturneCobalt => Some("nocturne-teal"),
            Self::SilverGelatin => Some("silver-gelatin"),
        }
    }

    pub fn from_core_id(id: &str) -> Self {
        match id.trim().to_ascii_lowercase().as_str() {
            "kodak-2383" => Self::Kodak2383,
            "fuji-3513" => Self::Fuji3513,
            "nocturne-teal" | "nocturne-cobalt" => Self::NocturneCobalt,
            "silver-gelatin" => Self::SilverGelatin,
            _ => Self::None,
        }
    }
}

fn s_curve_f32(x: f32, amount: f32) -> f32 {
    let c = x.clamp(0.0, 1.0);
    let smooth = c * c * (3.0 - 2.0 * c);
    (c + (smooth - c) * amount).clamp(0.0, 1.0)
}

pub fn apply_builtin_lut_rgba(rgba: &mut [u8], lut: LutPresetId, strength_pct: f32) {
    if lut == LutPresetId::None {
        return;
    }
    let strength = (strength_pct / 100.0).clamp(0.0, 1.0);
    if strength <= 0.0001 {
        return;
    }
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let (lr, lg, lb) = match lut {
            LutPresetId::None => (r, g, b),
            LutPresetId::Kodak2383 => {
                let sh = (1.0 - lum * 2.2).max(0.0);
                let hi = ((lum - 0.48) * 1.9).max(0.0);
                (
                    (s_curve_f32(r, 0.32) + hi * 0.045 - sh * 0.025).clamp(0.0, 1.0),
                    (s_curve_f32(g, 0.28) + hi * 0.018 + sh * 0.008).clamp(0.0, 1.0),
                    (s_curve_f32(b, 0.26) - hi * 0.042 + sh * 0.032).clamp(0.0, 1.0),
                )
            }
            LutPresetId::Fuji3513 => {
                let sh = (1.0 - lum * 2.0).max(0.0);
                let hi = ((lum - 0.55) * 2.0).max(0.0);
                let rr = s_curve_f32(r, 0.20) + hi * 0.028 - sh * 0.018;
                let gg = s_curve_f32(g, 0.22) + sh * 0.024 + hi * 0.014;
                let bb = s_curve_f32(b, 0.18) + sh * 0.015 - hi * 0.025;
                (
                    (rr * 0.98 + 0.01).clamp(0.0, 1.0),
                    (gg * 0.99 + 0.008).clamp(0.0, 1.0),
                    (bb * 0.97 + 0.012).clamp(0.0, 1.0),
                )
            }
            LutPresetId::NocturneCobalt => {
                let sh = (1.0 - lum * 1.8).max(0.0);
                let hi = ((lum - 0.50) * 2.0).max(0.0);
                (
                    (s_curve_f32(r, 0.36) - sh * 0.04 + hi * 0.06).clamp(0.0, 1.0),
                    (s_curve_f32(g, 0.30) + sh * 0.012 + hi * 0.02).clamp(0.0, 1.0),
                    (s_curve_f32(b, 0.25) + sh * 0.075 - hi * 0.05).clamp(0.0, 1.0),
                )
            }
            LutPresetId::SilverGelatin => {
                let mono = (0.28 * r + 0.62 * g + 0.10 * b).clamp(0.0, 1.0);
                let toned = s_curve_f32(mono, 0.45);
                let mid = 4.0 * toned * (1.0 - toned);
                (
                    (toned + mid * 0.018).clamp(0.0, 1.0),
                    (toned + mid * 0.008).clamp(0.0, 1.0),
                    (toned - mid * 0.014).clamp(0.0, 1.0),
                )
            }
        };
        px[0] = ((r + (lr - r) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[1] = ((g + (lg - g) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[2] = ((b + (lb - b) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CubeLut3d {
    pub title: String,
    pub size: usize,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub table: Vec<f32>,
}

/// Parses an Adobe/Resolve `.cube` 3D LUT file cleanly with validation.
pub fn parse_cube_lut(raw: &str) -> Result<CubeLut3d, String> {
    let mut title = String::from("Custom LUT");
    let mut size: Option<usize> = None;
    let mut domain_min = [0.0f32, 0.0, 0.0];
    let mut domain_max = [1.0f32, 1.0, 1.0];
    let mut table = Vec::new();

    for line in raw.lines() {
        let trimmed = line.split('#').next().unwrap_or("").trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(first) = parts.next() else {
            continue;
        };
        match first.to_ascii_uppercase().as_str() {
            "TITLE" => {
                let rest = trimmed[first.len()..].trim().trim_matches('"').trim();
                if !rest.is_empty() {
                    title = rest.to_string();
                }
            }
            "LUT_3D_SIZE" => {
                let n: usize = parts
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| "Invalid LUT_3D_SIZE".to_string())?;
                if !(2..=65).contains(&n) {
                    return Err(format!("Unsupported 3D LUT size: {n}"));
                }
                size = Some(n);
            }
            "DOMAIN_MIN" => {
                let vals: Vec<f32> = parts.filter_map(|s| s.parse::<f32>().ok()).collect();
                if vals.len() == 3 && vals.iter().all(|v| v.is_finite()) {
                    domain_min = [vals[0], vals[1], vals[2]];
                }
            }
            "DOMAIN_MAX" => {
                let vals: Vec<f32> = parts.filter_map(|s| s.parse::<f32>().ok()).collect();
                if vals.len() == 3 && vals.iter().all(|v| v.is_finite()) {
                    domain_max = [vals[0], vals[1], vals[2]];
                }
            }
            "LUT_1D_SIZE" => {
                return Err("1D .cube LUTs are not supported; supply a 3D .cube LUT".to_string());
            }
            _ => {
                if let Ok(r) = first.parse::<f32>() {
                    if let (Some(g), Some(b)) = (
                        parts.next().and_then(|s| s.parse::<f32>().ok()),
                        parts.next().and_then(|s| s.parse::<f32>().ok()),
                    ) {
                        if r.is_finite() && g.is_finite() && b.is_finite() {
                            table.push(r);
                            table.push(g);
                            table.push(b);
                        }
                    }
                }
            }
        }
    }

    let size = size.ok_or_else(|| "Missing LUT_3D_SIZE header".to_string())?;
    let expected = size * size * size * 3;
    if table.len() < expected {
        return Err(format!(
            "Incomplete .cube LUT data: expected {expected} floats, got {}",
            table.len()
        ));
    }
    table.truncate(expected);
    Ok(CubeLut3d {
        title,
        size,
        domain_min,
        domain_max,
        table,
    })
}

pub fn apply_cube_lut_rgba(rgba: &mut [u8], lut: &CubeLut3d, strength_pct: f32) {
    let strength = (strength_pct / 100.0).clamp(0.0, 1.0);
    if strength <= 0.0001 || lut.size < 2 || lut.table.len() < lut.size * lut.size * lut.size * 3 {
        return;
    }
    let n = lut.size;
    let max_idx = (n - 1) as f32;
    let inv_rx = 1.0 / (lut.domain_max[0] - lut.domain_min[0]).max(1e-5);
    let inv_gy = 1.0 / (lut.domain_max[1] - lut.domain_min[1]).max(1e-5);
    let inv_bz = 1.0 / (lut.domain_max[2] - lut.domain_min[2]).max(1e-5);

    let sample = |ri: usize, gi: usize, bi: usize| -> [f32; 3] {
        let idx = ((bi * n * n + gi * n + ri) * 3).min(lut.table.len() - 3);
        [lut.table[idx], lut.table[idx + 1], lut.table[idx + 2]]
    };

    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;

        let fx = (((r - lut.domain_min[0]) * inv_rx).clamp(0.0, 1.0)) * max_idx;
        let fy = (((g - lut.domain_min[1]) * inv_gy).clamp(0.0, 1.0)) * max_idx;
        let fz = (((b - lut.domain_min[2]) * inv_bz).clamp(0.0, 1.0)) * max_idx;

        let x0 = (fx.floor() as usize).min(n - 2);
        let y0 = (fy.floor() as usize).min(n - 2);
        let z0 = (fz.floor() as usize).min(n - 2);
        let dx = fx - x0 as f32;
        let dy = fy - y0 as f32;
        let dz = fz - z0 as f32;

        let mut out_rgb = [0.0f32; 3];
        for c in 0..3 {
            let c000 = sample(x0, y0, z0)[c];
            let c100 = sample(x0 + 1, y0, z0)[c];
            let c010 = sample(x0, y0 + 1, z0)[c];
            let c110 = sample(x0 + 1, y0 + 1, z0)[c];
            let c001 = sample(x0, y0, z0 + 1)[c];
            let c101 = sample(x0 + 1, y0, z0 + 1)[c];
            let c011 = sample(x0, y0 + 1, z0 + 1)[c];
            let c111 = sample(x0 + 1, y0 + 1, z0 + 1)[c];

            let c00 = c000 + (c100 - c000) * dx;
            let c10 = c010 + (c110 - c010) * dx;
            let c01 = c001 + (c101 - c001) * dx;
            let c11 = c011 + (c111 - c011) * dx;
            let c0 = c00 + (c10 - c00) * dy;
            let c1 = c01 + (c11 - c01) * dy;
            out_rgb[c] = (c0 + (c1 - c0) * dz).clamp(0.0, 1.0);
        }

        px[0] = ((r + (out_rgb[0] - r) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[1] = ((g + (out_rgb[1] - g) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
        px[2] = ((b + (out_rgb[2] - b) * strength) * 255.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// Highlights clipped shadows (cobalt blue) and blown highlights (crimson) non-destructively.
pub fn apply_shadow_highlight_clip_rgba(rgba: &mut [u8], show_shadow: bool, show_highlight: bool) {
    if !show_shadow && !show_highlight {
        return;
    }
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let r = px[0];
        let g = px[1];
        let b = px[2];
        if show_highlight && (r >= 253 || g >= 253 || b >= 253) {
            px[0] = 239;
            px[1] = 68;
            px[2] = 68;
        } else if show_shadow && (r <= 2 && g <= 2 && b <= 2) {
            px[0] = 56;
            px[1] = 130;
            px[2] = 246;
        }
    }
}

/// Fast Sobel edge detector for DetailView Focus Peaking (amber highlight overlay matching 03:52).
pub fn apply_focus_peaking_rgba(src: &RgbaBuffer) -> RgbaBuffer {
    let w = src.width as usize;
    let h = src.height as usize;
    let mut out = src.clone();
    if w < 3 || h < 3 {
        return out;
    }
    let luma = |x: usize, y: usize| -> f32 {
        let i = (y * w + x) * 4;
        0.299 * src.bytes[i] as f32 + 0.587 * src.bytes[i + 1] as f32 + 0.114 * src.bytes[i + 2] as f32
    };
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let gx = -luma(x - 1, y - 1) - 2.0 * luma(x - 1, y) - luma(x - 1, y + 1)
                + luma(x + 1, y - 1)
                + 2.0 * luma(x + 1, y)
                + luma(x + 1, y + 1);
            let gy = -luma(x - 1, y - 1) - 2.0 * luma(x, y - 1) - luma(x + 1, y - 1)
                + luma(x - 1, y + 1)
                + 2.0 * luma(x, y + 1)
                + luma(x + 1, y + 1);
            let mag = (gx * gx + gy * gy).sqrt();
            if mag > 96.0 {
                let i = (y * w + x) * 4;
                out.bytes[i] = 245;
                out.bytes[i + 1] = 178;
                out.bytes[i + 2] = 28;
            }
        }
    }
    out
}

/// Splices Before (left) and After (right) RGBA frames cleanly at normalized `split_x`.
pub fn compose_split_preview(orig: &RgbaBuffer, dev: &RgbaBuffer, split_x: f32) -> RgbaBuffer {
    if orig.width == 0 || orig.height == 0 || dev.width == 0 || dev.height == 0 {
        return dev.clone();
    }
    let w = dev.width as usize;
    let h = dev.height as usize;
    let cut = ((split_x.clamp(0.05, 0.95) * w as f32).round() as usize).min(w);
    let mut bytes = dev.bytes.clone();
    if orig.width == dev.width && orig.height == dev.height {
        let cut_bytes = cut * 4;
        for y in 0..h {
            let row_start = y * w * 4;
            bytes[row_start..row_start + cut_bytes]
                .copy_from_slice(&orig.bytes[row_start..row_start + cut_bytes]);
        }
    } else {
        // Fallback when `orig` and `dev` dimensions differ (e.g., transient crop/rotation states):
        // resample `orig` to `dev` bounds on the left side of the split instead of dropping Before.
        let ow = orig.width as usize;
        let oh = orig.height as usize;
        let sx_scale = (ow as f32) / (w as f32);
        let sy_scale = (oh as f32) / (h as f32);
        for y in 0..h {
            let fy = ((y as f32 + 0.5) * sy_scale - 0.5).clamp(0.0, (oh - 1) as f32);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(oh - 1);
            let wy = fy - y0 as f32;
            let dst_row = y * w * 4;
            for x in 0..cut {
                let fx = ((x as f32 + 0.5) * sx_scale - 0.5).clamp(0.0, (ow - 1) as f32);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(ow - 1);
                let wx = fx - x0 as f32;

                let p00 = (y0 * ow + x0) * 4;
                let p10 = (y0 * ow + x1) * 4;
                let p01 = (y1 * ow + x0) * 4;
                let p11 = (y1 * ow + x1) * 4;
                let dst = dst_row + x * 4;
                for c in 0..4 {
                    let top = orig.bytes[p00 + c] as f32 * (1.0 - wx)
                        + orig.bytes[p10 + c] as f32 * wx;
                    let bot = orig.bytes[p01 + c] as f32 * (1.0 - wx)
                        + orig.bytes[p11 + c] as f32 * wx;
                    bytes[dst + c] = (top * (1.0 - wy) + bot * wy).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    RgbaBuffer {
        width: dev.width,
        height: dev.height,
        bytes,
    }
}

/// Samples dominant chroma-weighted midtone RGB from a photograph (exact port of `ambientColor.ts`).
pub fn sample_dominant_rgb(buf: &RgbaBuffer) -> [u8; 3] {
    if buf.width == 0 || buf.height == 0 {
        return [120, 125, 138];
    }
    let step_x = (buf.width / 24).max(1);
    let step_y = (buf.height / 24).max(1);
    let mut r_sum = 0.0f32;
    let mut g_sum = 0.0f32;
    let mut b_sum = 0.0f32;
    let mut w_sum = 0.0f32;
    let mut y = 0;
    while y < buf.height {
        let mut x = 0;
        while x < buf.width {
            let idx = ((y * buf.width + x) * 4) as usize;
            let r = buf.bytes[idx] as f32;
            let g = buf.bytes[idx + 1] as f32;
            let b = buf.bytes[idx + 2] as f32;
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let chroma = (max_c - min_c) / 255.0;
            let lum = (r + g + b) / 765.0;
            let lum_w = if lum > 0.12 && lum < 0.90 { 1.0 } else { 0.25 };
            let w = (0.35 + chroma * 2.2) * lum_w;
            r_sum += r * w;
            g_sum += g * w;
            b_sum += b * w;
            w_sum += w;
            x += step_x;
        }
        y += step_y;
    }
    if w_sum <= 0.0 {
        return [120, 125, 138];
    }
    [
        (r_sum / w_sum).clamp(0.0, 255.0) as u8,
        (g_sum / w_sum).clamp(0.0, 255.0) as u8,
        (b_sum / w_sum).clamp(0.0, 255.0) as u8,
    ]
}

// ── Real Bundled Exhibition Photography Samples ──

const SAMPLE_01: &[u8] = include_bytes!("../assets/samples/01-dolomites-dawn.jpg");
const SAMPLE_02: &[u8] = include_bytes!("../assets/samples/02-amalfi-coast.jpg");
const SAMPLE_03: &[u8] = include_bytes!("../assets/samples/03-kyoto-rain.jpg");
const SAMPLE_04: &[u8] = include_bytes!("../assets/samples/04-brutalist-light.jpg");
const SAMPLE_05: &[u8] = include_bytes!("../assets/samples/05-botanical-shadow.jpg");
const SAMPLE_06: &[u8] = include_bytes!("../assets/samples/06-window-portrait.jpg");

/// Writes 6 real high-resolution bundled exhibition photographs into `dest_dir`
/// so first-time users immediately see gallery-grade photography across all 5 rooms.
pub fn generate_sample_plates(dest_dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dest_dir).map_err(|e| format!("Failed creating sample folder: {e}"))?;

    let plates: &[(&str, &[u8])] = &[
        ("01-dolomites-dawn.jpg", SAMPLE_01),
        ("02-amalfi-coast.jpg", SAMPLE_02),
        ("03-kyoto-rain.jpg", SAMPLE_03),
        ("04-brutalist-light.jpg", SAMPLE_04),
        ("05-botanical-shadow.jpg", SAMPLE_05),
        ("06-window-portrait.jpg", SAMPLE_06),
    ];

    let mut created = 0usize;
    for &(name, bytes) in plates {
        let path = dest_dir.join(name);
        if !path.exists() {
            std::fs::write(&path, bytes)
                .map_err(|e| format!("Failed writing sample plate {name}: {e}"))?;
            created += 1;
        }
    }
    Ok(created)
}
