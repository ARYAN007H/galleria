//! Pure-Rust archival print compositor, storyboard compositor, 12 Film Recipes,
//! and sample exhibition plate generator for `galleria-ui`.

use std::path::Path;

use galleria_core::{
    compute_board_slots, BoardConfig, FrameAspectPreset, FrameRecipe, FrameTemplateId,
    SlotTransform,
};
use lightcraft_codecs::encode::{
    encode_jpeg, encode_png, ChromaSubsampling, EncodeImage, EncodeMeta,
};
use lightcraft_raster::Rgba8;

use crate::theme::parse_hex_rgb;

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
                "wb": { "temp": 6950.0, "tint": 6.0 },
                "light": { "exposure": 0.15, "contrast": 8.0, "highlights": -18.0, "shadows": 22.0, "blacks": 8.0 },
                "color": { "vibrance": 14.0, "saturation": -4.0 },
                "effects": { "grain_amount": 18.0, "grain_size": 22.0, "grain_roughness": 48.0 }
            }),
        },
        FilmRecipePreset {
            id: "classic-chrome",
            name: "Classic Chrome",
            category: "film",
            stock_code: "CCHR",
            swatch: [0x698791, 0xb59d82, 0x262b30],
            settings: serde_json::json!({
                "wb": { "temp": 6250.0, "tint": -4.0 },
                "light": { "contrast": 22.0, "highlights": -20.0, "shadows": -10.0, "blacks": -8.0 },
                "color": { "clarity": 10.0, "vibrance": -10.0, "saturation": -16.0 },
                "effects": { "grain_amount": 14.0, "grain_size": 20.0 }
            }),
        },
        FilmRecipePreset {
            id: "cinestill-800t",
            name: "CineStill 800T",
            category: "film",
            stock_code: "800T",
            swatch: [0x3c99a8, 0xe06944, 0x161b26],
            settings: serde_json::json!({
                "wb": { "temp": 5150.0, "tint": -6.0 },
                "light": { "contrast": 24.0, "highlights": -12.0, "shadows": 14.0 },
                "color": { "dehaze": 8.0, "vibrance": 20.0 },
                "effects": { "vignette_amount": -18.0, "grain_amount": 24.0, "grain_size": 28.0 }
            }),
        },
        FilmRecipePreset {
            id: "kodachrome-64",
            name: "Kodachrome 64",
            category: "film",
            stock_code: "KR64",
            swatch: [0xb84333, 0xd4a146, 0x212936],
            settings: serde_json::json!({
                "wb": { "temp": 6750.0, "tint": 0.0 },
                "light": { "contrast": 28.0, "highlights": -10.0, "shadows": -14.0, "whites": 10.0, "blacks": -12.0 },
                "color": { "clarity": 14.0, "vibrance": 18.0, "saturation": 8.0 },
                "effects": { "grain_amount": 12.0, "grain_size": 16.0 }
            }),
        },
        FilmRecipePreset {
            id: "ektachrome-e100",
            name: "Ektachrome E100",
            category: "film",
            stock_code: "E100",
            swatch: [0x3b74b8, 0xd97a54, 0x1b2838],
            settings: serde_json::json!({
                "wb": { "temp": 5900.0, "tint": 4.0 },
                "light": { "contrast": 18.0, "highlights": -8.0, "shadows": 8.0 },
                "color": { "vibrance": 26.0, "saturation": 10.0, "clarity": 12.0 },
                "effects": { "grain_amount": 10.0, "grain_size": 15.0 }
            }),
        },
        FilmRecipePreset {
            id: "polaroid-sx70",
            name: "Polaroid SX-70",
            category: "film",
            stock_code: "SX70",
            swatch: [0xc7b589, 0x75917a, 0x35312c],
            settings: serde_json::json!({
                "wb": { "temp": 7200.0, "tint": -10.0 },
                "light": { "contrast": -12.0, "highlights": -16.0, "shadows": 24.0, "blacks": 26.0 },
                "color": { "saturation": -18.0, "dehaze": -10.0 },
                "effects": { "vignette_amount": -22.0, "grain_amount": 22.0, "grain_size": 32.0 }
            }),
        },
        FilmRecipePreset {
            id: "ilford-hp5",
            name: "Ilford HP5 Plus",
            category: "monochrome",
            stock_code: "HP5+",
            swatch: [0xd6d6d6, 0x7a7a7a, 0x1e1e1e],
            settings: serde_json::json!({
                "light": { "contrast": 22.0, "highlights": -14.0, "shadows": 12.0, "blacks": -8.0 },
                "color": { "saturation": -100.0, "clarity": 14.0 },
                "effects": { "grain_amount": 28.0, "grain_size": 28.0, "grain_roughness": 60.0 }
            }),
        },
        FilmRecipePreset {
            id: "leica-monochrom",
            name: "Leica Monochrom",
            category: "monochrome",
            stock_code: "M11M",
            swatch: [0xf0f0f0, 0x585858, 0x0d0d0d],
            settings: serde_json::json!({
                "light": { "contrast": 38.0, "highlights": -8.0, "shadows": -14.0, "whites": 16.0, "blacks": -22.0 },
                "color": { "saturation": -100.0, "clarity": 26.0, "texture": 18.0 },
                "effects": { "vignette_amount": -14.0, "grain_amount": 10.0, "grain_size": 16.0 }
            }),
        },
        FilmRecipePreset {
            id: "archival-silver",
            name: "Archival Silver",
            category: "monochrome",
            stock_code: "AG-1",
            swatch: [0xdfd9ce, 0x80796e, 0x24211d],
            settings: serde_json::json!({
                "light": { "contrast": 16.0, "highlights": -18.0, "shadows": 18.0, "blacks": 6.0 },
                "color": { "saturation": -100.0 },
                "effects": { "grain_amount": 16.0, "grain_size": 22.0 }
            }),
        },
        FilmRecipePreset {
            id: "nordic-matte",
            name: "Nordic Matte",
            category: "editorial",
            stock_code: "NRD",
            swatch: [0xb7c2c7, 0x6c7a82, 0x262d33],
            settings: serde_json::json!({
                "wb": { "temp": 5850.0, "tint": -4.0 },
                "light": { "contrast": -8.0, "highlights": -24.0, "shadows": 20.0, "blacks": 18.0 },
                "color": { "saturation": -22.0, "vibrance": 8.0, "clarity": 8.0 }
            }),
        },
        FilmRecipePreset {
            id: "golden-atelier",
            name: "Golden Atelier",
            category: "editorial",
            stock_code: "GLD",
            swatch: [0xe0b06d, 0x9e7045, 0x2c2017],
            settings: serde_json::json!({
                "wb": { "temp": 7600.0, "tint": 8.0 },
                "light": { "exposure": 0.15, "contrast": 14.0, "highlights": -16.0, "shadows": 16.0 },
                "color": { "vibrance": 18.0 },
                "effects": { "vignette_amount": -12.0 }
            }),
        },
        FilmRecipePreset {
            id: "tokyo-rain",
            name: "Tokyo Rain",
            category: "editorial",
            stock_code: "TYO",
            swatch: [0x489fb5, 0xd9534f, 0x121721],
            settings: serde_json::json!({
                "wb": { "temp": 5400.0, "tint": 6.0 },
                "light": { "exposure": -0.1, "contrast": 30.0, "highlights": -20.0, "shadows": 18.0 },
                "color": { "clarity": 18.0, "dehaze": 14.0, "vibrance": 24.0 },
                "effects": { "vignette_amount": -20.0 }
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

    pub fn save_jpeg(&self, path: &Path, quality: u8) -> Result<(), String> {
        let img = self.to_lc_rgba8();
        let q = quality.clamp(50, 100);
        let sub = if q >= 90 {
            ChromaSubsampling::S444
        } else {
            ChromaSubsampling::S422
        };
        let bytes = encode_jpeg(&EncodeImage::rgba8(&img), q, sub, &EncodeMeta::default())
            .map_err(|e| format!("JPEG encode failed: {e}"))?;
        std::fs::write(path, bytes).map_err(|e| format!("Write failed: {e}"))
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

/// Tiny 3×5 crisp bitmap numerals (`0`..`9`) for subtle archival plate markings (`01`, `02`, `03`).
fn draw_micro_plate_number(buf: &mut RgbaBuffer, x0: i32, y0: i32, num: usize, rgba: [u8; 4]) {
    const DIGITS: [[u8; 5]; 10] = [
        [0b111, 0b101, 0b101, 0b101, 0b111], // 0
        [0b010, 0b110, 0b010, 0b010, 0b111], // 1
        [0b111, 0b001, 0b111, 0b100, 0b111], // 2
        [0b111, 0b001, 0b111, 0b001, 0b111], // 3
        [0b101, 0b101, 0b111, 0b001, 0b001], // 4
        [0b111, 0b100, 0b111, 0b001, 0b111], // 5
        [0b111, 0b100, 0b111, 0b101, 0b111], // 6
        [0b111, 0b001, 0b010, 0b010, 0b010], // 7
        [0b111, 0b101, 0b111, 0b101, 0b111], // 8
        [0b111, 0b101, 0b111, 0b001, 0b111], // 9
    ];
    let text = format!("{num:02}");
    let mut cx = x0;
    for b in text.bytes() {
        let d = (b.saturating_sub(b'0') as usize).min(9);
        for (ry, row_bits) in DIGITS[d].iter().enumerate() {
            for rx in 0..3 {
                if (row_bits >> (2 - rx)) & 1 == 1 {
                    buf.set_pixel(cx + rx, y0 + ry as i32, rgba);
                }
            }
        }
        cx += 5;
    }
}

/// Renders the inner photograph plate for live Frame Atelier UI preview (where `views/frame.rs`
/// renders the outer archival paper sheet & crisp vector EXIF typography so no elements duplicate).
pub fn compose_framed_print_preview(
    src: &RgbaBuffer,
    recipe: &FrameRecipe,
    max_edge: u32,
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

    out
}

/// Composes a complete archival framed print (with outer border, chin, cotton grain & emblem)
/// for PNG/JPEG file export and E2E verification.
pub fn compose_framed_print(
    src: &RgbaBuffer,
    recipe: &FrameRecipe,
    max_edge: u32,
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
    let is_borderless = recipe.template == FrameTemplateId::None;
    let pad = if is_borderless {
        0
    } else {
        ((min_side * 0.0022 * recipe.border_width).round() as i32).max(8)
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

    if recipe.template == FrameTemplateId::MuseumMat && pad >= 12 {
        let bevel = (pad / 4).max(3);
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
        let hole_w = (canvas_w / 32).max(8) as i32;
        let hole_h = (pad / 2).max(6);
        let step = (hole_w * 2).max(16);
        let mut x = hole_w / 2;
        while x + hole_w < canvas_w as i32 {
            out.fill_rect(x, (pad - hole_h) / 2, hole_w, hole_h, [245, 240, 230, 190]);
            out.fill_rect(
                x,
                canvas_h as i32 - pad + (pad - hole_h) / 2,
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

    if recipe.show_logo_mark && chin >= 16 {
        let cy = img_y + img_h + (chin + pad) / 2;
        let cx = canvas_w as i32 / 2;
        match recipe.template {
            FrameTemplateId::LeicaMinimal => {
                let rad = (chin / 8).clamp(4, 12);
                out.fill_circle(cx, cy, rad, [accent[0], accent[1], accent[2], 255]);
            }
            FrameTemplateId::FujiRecipe => {
                let bw = (canvas_w / 10).max(28) as i32;
                let bh = (chin / 5).clamp(6, 16);
                out.fill_rect(
                    cx - bw / 2,
                    cy - bh / 2,
                    bw,
                    bh,
                    [accent[0], accent[1], accent[2], 220],
                );
            }
            FrameTemplateId::HasselbladPro => {
                let sz = (chin / 6).clamp(6, 16);
                out.stroke_rect(cx - sz / 2, cy - sz / 2, sz, sz, 2, [ink[0], ink[1], ink[2], 210]);
            }
            _ => {}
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
        // The UI sheet renders the Fraunces colophon header & outer paper padding natively.
        layout_cfg.show_header = false;
        layout_cfg.margin_pct = 1.6;
        layout_cfg.gap_pct = config.gap_pct.max(1.8);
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
        // Leave 10px breathing room at the bottom of each frame for subtle micro plate numbers
        let draw_h = if config.show_frame_numbers {
            (sh - 10).max(24)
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
            draw_micro_plate_number(
                &mut out,
                sx + 1,
                sy + draw_h + 4,
                slot.index + 1,
                [ink[0], ink[1], ink[2], 125],
            );
        }

        if selected_slot == Some(slot.index) {
            out.stroke_rect(sx, sy, sw, draw_h, 2, [79, 70, 229, 200]);
        }
    }

    out
}

/// Generates 6 crisp, high-detail exhibition plates (`1440 × 960`) into `dest_dir`
/// so first-time users immediately see rich photographic tone, horizons, reflections, and light.
pub fn generate_sample_plates(dest_dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dest_dir).map_err(|e| format!("Failed creating sample folder: {e}"))?;

    let w = 1440u32;
    let h = 960u32;
    let wf = w as f32;
    let hf = h as f32;

    let names: &[(&str, u8)] = &[
        ("liquid-ribbons.png", 0),
        ("lofoten-sundown.png", 1),
        ("marina-bay-twilight.png", 2),
        ("alpine-monastery.png", 3),
        ("kyoto-autumn-ridge.png", 4),
        ("nordic-fjord-mist.png", 5),
    ];

    let mut created = 0usize;
    for &(name, pattern) in names {
        let path = dest_dir.join(name);
        if path.exists() {
            continue;
        }
        let mut buf = RgbaBuffer::filled(w, h, [0, 0, 0, 255]);

        for y in 0..h {
            let fy = y as f32 / hf;
            for x in 0..w {
                let fx = x as f32 / wf;
                let (r, g, b) = match pattern {
                    // 0: Liquid metallic copper & teal ribbons on deep obsidian with golden sparks
                    0 => {
                        let dx = (fx - 0.5) * 1.5;
                        let dy = fy - 0.5;
                        let rad = dx.hypot(dy);
                        let ang = dy.atan2(dx);
                        let twist1 = (rad * 22.0 - ang * 3.0 + (fx * 8.0).sin() * 1.4).sin();
                        let twist2 = (rad * 18.0 + ang * 2.0 + (fy * 9.0).cos() * 1.6).cos();
                        let band1 = (1.0 - twist1.abs()).powf(3.2);
                        let band2 = (1.0 - twist2.abs()).powf(3.0);
                        let spec = (band1 * band2).powf(1.5);
                        let env = (1.0 - (rad * 1.05).powf(1.8)).clamp(0.05, 1.0);
                        // Crisp metallic teal + warm copper highlights
                        let rr = (6.0 + env * (band2 * 245.0 + band1 * 28.0 + spec * 255.0));
                        let gg = (14.0 + env * (band1 * 186.0 + band2 * 132.0 + spec * 215.0));
                        let bb = (24.0 + env * (band1 * 228.0 + band2 * 36.0 + spec * 180.0));
                        // Specular bokeh dust
                        let h_cell = (((x / 3) * 374761393).wrapping_add((y / 3) * 668265263)) ^ 0x5bf03635;
                        let spark = if (h_cell & 0x3FF) == 0 { 165.0 * env } else { 0.0 };
                        (rr + spark, gg + spark * 0.72, bb + spark * 0.25)
                    }
                    // 1: Lofoten Arctic Sundown — jagged alpine peak, fiery magenta-amber sky, reflective fjord
                    1 => {
                        let horizon = 0.57;
                        let peak_h = 0.22 * (1.0 - ((fx - 0.62) * 3.1).abs()).max(0.0).powf(1.3)
                            + 0.14 * (1.0 - ((fx - 0.28) * 3.8).abs()).max(0.0).powf(1.4)
                            + 0.06 * ((fx * 27.0).sin().abs()) * (1.0 - (fx - 0.55).abs() * 1.6).max(0.0)
                            + 0.025 * (fx * 61.0).cos().abs();
                        let ridge_y = horizon - peak_h;
                        if fy < horizon {
                            if fy < ridge_y {
                                // Twilight arctic sky gradient: deep indigo top -> magenta -> fiery orange-gold horizon
                                let t = (fy / horizon).clamp(0.0, 1.0);
                                let glow = (1.0 - ((fx - 0.34).abs() * 1.5)).clamp(0.0, 1.0) * t.powf(2.0);
                                let rr = 18.0 + 175.0 * t.powf(1.5) + 85.0 * glow;
                                let gg = 16.0 + 92.0 * t.powf(2.3) + 120.0 * glow;
                                let bb = 68.0 + 54.0 * (1.0 - (t - 0.4).abs() * 2.0).max(0.0) - 38.0 * t.powf(2.0);
                                (rr, gg, bb)
                            } else {
                                // Crisp snow-lined dark mountain face
                                let depth = ((fy - ridge_y) / (horizon - ridge_y).max(0.01)).clamp(0.0, 1.0);
                                let snow = ((fx * 48.0 + fy * 32.0).sin() * 0.5 + 0.5).powf(4.0) * (1.0 - depth * 0.5);
                                let rim = (1.0 - depth * 6.0).max(0.0) * 90.0;
                                (
                                    16.0 + snow * 115.0 + rim * 1.0,
                                    22.0 + snow * 125.0 + rim * 0.5,
                                    40.0 + snow * 145.0 + rim * 0.3,
                                )
                            }
                        } else {
                            // Shimmering fjord water reflection with horizontal ripple bands
                            let ry = (horizon - (fy - horizon) * 0.85).clamp(0.0, horizon);
                            let ripple = ((fy * 190.0 + (fx * 22.0).sin() * 2.0).sin() * 0.5 + 0.5) * 0.14;
                            let t = (ry / horizon).clamp(0.0, 1.0);
                            let in_mtn_ref = ry >= ridge_y;
                            let glow = (1.0 - ((fx - 0.34).abs() * 1.5)).clamp(0.0, 1.0) * t.powf(1.8);
                            if in_mtn_ref {
                                (
                                    12.0 + ripple * 45.0 + glow * 40.0,
                                    26.0 + ripple * 65.0 + glow * 30.0,
                                    58.0 + ripple * 85.0,
                                )
                            } else {
                                (
                                    24.0 + 160.0 * t.powf(1.4) + 90.0 * glow + ripple * 45.0,
                                    24.0 + 96.0 * t.powf(2.0) + 115.0 * glow + ripple * 35.0,
                                    62.0 + (1.0 - t) * 70.0 + ripple * 30.0,
                                )
                            }
                        }
                    }
                    // 2: Marina Bay Architectural Twilight — glowing supertrees & skyline lights
                    2 => {
                        let horizon = 0.66;
                        let tower1 = (fx - 0.38).abs() < 0.055 && fy > 0.24 && fy < horizon;
                        let tower2 = (fx - 0.50).abs() < 0.055 && fy > 0.22 && fy < horizon;
                        let tower3 = (fx - 0.62).abs() < 0.055 && fy > 0.25 && fy < horizon;
                        let skybridge = fx > 0.30 && fx < 0.72 && fy > 0.19 && fy < 0.245;
                        let tree_r = (fx - 0.78).hypot((fy - 0.44) * 1.2);
                        let tree_glow = (1.0 - tree_r * 4.5).clamp(0.0, 1.0).powf(2.0);
                        if skybridge || tower1 || tower2 || tower3 {
                            let win = (((x / 6) % 2 == 0) && ((y / 8) % 2 == 0)) as u8 as f32;
                            let warm = win * (0.45 + 0.55 * ((x as f32 * 0.17 + y as f32 * 0.11).sin().abs()));
                            (
                                18.0 + warm * 225.0,
                                36.0 + warm * 175.0,
                                56.0 + warm * 85.0,
                            )
                        } else if fy < horizon {
                            let t = (fy / horizon).clamp(0.0, 1.0);
                            (
                                10.0 + t * 24.0 + tree_glow * 180.0,
                                32.0 + t * 62.0 + tree_glow * 135.0,
                                54.0 + t * 68.0 + tree_glow * 165.0,
                            )
                        } else {
                            // Harbor reflections
                            let shimmer = ((fx * 90.0).sin() * (fy * 140.0).cos()).abs();
                            let col_lit = if fx > 0.32 && fx < 0.68 { 1.0 } else { 0.25 };
                            (
                                10.0 + col_lit * shimmer * 140.0 + tree_glow * 90.0,
                                34.0 + col_lit * shimmer * 125.0 + tree_glow * 85.0,
                                52.0 + col_lit * shimmer * 78.0 + tree_glow * 110.0,
                            )
                        }
                    }
                    // 3: Himalayan Alpine Monastery — crisp snow-capped peaks & blue mist valleys
                    3 => {
                        let p1 = 0.42 - 0.28 * (1.0 - ((fx - 0.52) * 2.2).abs()).max(0.0)
                            - 0.05 * (fx * 29.0).sin().abs();
                        let p2 = 0.58 - 0.16 * (1.0 - ((fx - 0.22) * 2.6).abs()).max(0.0)
                            - 0.04 * (fx * 19.0).cos().abs();
                        let p3 = 0.72 - 0.10 * ((fx * 7.0).sin() * 0.5 + 0.5);
                        if fy < p1 {
                            let t = (fy / p1.max(0.01)).clamp(0.0, 1.0);
                            (188.0 + t * 44.0, 204.0 + t * 34.0, 218.0 + t * 22.0)
                        } else if fy < p2 {
                            let ridge = ((fx * 54.0 - fy * 40.0).sin() * 0.5 + 0.5).powf(2.0);
                            let mist = ((fy - p1) / (p2 - p1).max(0.01)).clamp(0.0, 1.0);
                            (
                                122.0 + ridge * 105.0 - mist * 35.0,
                                138.0 + ridge * 98.0 - mist * 28.0,
                                156.0 + ridge * 92.0 - mist * 20.0,
                            )
                        } else if fy < p3 {
                            let tex = ((fx * 80.0 + fy * 45.0).sin() * 0.5 + 0.5) * 28.0;
                            (58.0 + tex, 84.0 + tex, 96.0 + tex)
                        } else {
                            let pine = ((fx * 120.0).sin().abs() * (fy * 65.0).cos().abs()) * 26.0;
                            (28.0 + pine * 0.6, 56.0 + pine, 58.0 + pine * 0.9)
                        }
                    }
                    // 4: Kyoto Autumn Dusk — crimson maple glow & layered misty mountain ridges
                    4 => {
                        let r1 = 0.52 - 0.14 * ((fx * 4.2 + 0.4).sin() * 0.5 + 0.5) - 0.03 * (fx * 23.0).sin();
                        let r2 = 0.68 - 0.11 * ((fx * 5.6 + 1.8).cos() * 0.5 + 0.5);
                        let sun = (1.0 - (fx - 0.68).hypot((fy - 0.34) * 1.1) * 3.4).clamp(0.0, 1.0);
                        if fy < r1 {
                            let t = (fy / r1.max(0.01)).clamp(0.0, 1.0);
                            (
                                56.0 + t * 165.0 + sun * 75.0,
                                28.0 + t * 92.0 + sun * 110.0,
                                68.0 + (1.0 - t) * 48.0 + sun * 30.0,
                            )
                        } else if fy < r2 {
                            let mist = ((fy - r1) / (r2 - r1).max(0.01)).clamp(0.0, 1.0);
                            (96.0 - mist * 36.0 + sun * 42.0, 38.0 - mist * 10.0 + sun * 22.0, 56.0 - mist * 12.0)
                        } else {
                            let foliage = ((fx * 72.0).sin() * (fy * 52.0).cos()).abs() * 48.0;
                            (54.0 + foliage * 1.4, 22.0 + foliage * 0.45, 30.0 + foliage * 0.2)
                        }
                    }
                    // 5: Nordic Fjord Mist — crisp icy silver horizon & glacier silhouette
                    _ => {
                        let horizon = 0.54;
                        let cliff = horizon - 0.19 * (1.0 - ((fx - 0.36) * 2.4).abs()).max(0.0)
                            - 0.14 * (1.0 - ((fx - 0.76) * 2.8).abs()).max(0.0)
                            - 0.02 * (fx * 37.0).sin().abs();
                        if fy < cliff {
                            let t = (fy / horizon).clamp(0.0, 1.0);
                            (130.0 + t * 88.0, 152.0 + t * 78.0, 168.0 + t * 66.0)
                        } else if fy < horizon {
                            let depth = ((fy - cliff) / (horizon - cliff).max(0.01)).clamp(0.0, 1.0);
                            let rock = ((fx * 64.0 + fy * 28.0).sin() * 0.5 + 0.5) * 34.0;
                            (44.0 + rock + depth * 45.0, 62.0 + rock + depth * 48.0, 74.0 + rock + depth * 52.0)
                        } else {
                            let t = ((fy - horizon) / (1.0 - horizon)).clamp(0.0, 1.0);
                            let ripple = ((fy * 160.0 + (fx * 18.0).sin()).sin() * 0.5 + 0.5) * 14.0;
                            (
                                156.0 - t * 98.0 + ripple,
                                176.0 - t * 96.0 + ripple,
                                188.0 - t * 86.0 + ripple,
                            )
                        }
                    }
                };

                buf.set_pixel(
                    x as i32,
                    y as i32,
                    [
                        r.clamp(0.0, 255.0) as u8,
                        g.clamp(0.0, 255.0) as u8,
                        b.clamp(0.0, 255.0) as u8,
                        255,
                    ],
                );
            }
        }
        buf.save_png(&path)?;
        created += 1;
    }

    Ok(created)
}
