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
fn inside_rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> bool {
    let cx = if x < r {
        r
    } else if x > w - r {
        w - r
    } else {
        return true;
    };
    let cy = if y < r {
        r
    } else if y > h - r {
        h - r
    } else {
        return true;
    };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

/// Composes an archival framed print matching Galleria's 8 Frame Atelier templates.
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

    // Subtle paper cotton grain texture (deterministic LCG noise)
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

    // Optional museum mat double-bevel frame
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

    // 35mm film strip sprocket perforations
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

    // Optional soft drop shadow behind inner photograph
    if recipe.shadow_strength > 1.0 && !is_borderless {
        let alpha = ((recipe.shadow_strength / 100.0) * 90.0).clamp(0.0, 120.0) as u8;
        let off = (min_side * 0.012).round() as i32;
        out.fill_rect(img_x + off, img_y + off, img_w, img_h, [0, 0, 0, alpha]);
    }

    // Blit photograph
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

    // Optional inner keyline stroke
    if recipe.inner_border_width > 0.2 {
        let t = (recipe.inner_border_width * (canvas_w as f32 / 900.0)).round() as i32;
        out.stroke_rect(img_x, img_y, img_w, img_h, t.max(1), [ink[0], ink[1], ink[2], 140]);
    }

    // Signature emblem mark in the chin (Leica red dot, Fujifilm pill bar, Hasselblad square)
    if recipe.show_logo_mark && chin >= 16 {
        let cy = img_y + img_h + (chin + pad) / 2;
        let cx = canvas_w as i32 / 2;
        match recipe.template {
            FrameTemplateId::LeicaMinimal => {
                let rad = (chin / 7).clamp(4, 14);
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
    let aspect = match config.template {
        galleria_core::StoryboardTemplateId::DiptychH => 16.0 / 10.0,
        galleria_core::StoryboardTemplateId::DiptychV => 4.0 / 5.0,
        galleria_core::StoryboardTemplateId::TriptychClassic => 16.0 / 9.0,
        galleria_core::StoryboardTemplateId::TriptychHero => 16.0 / 10.5,
        galleria_core::StoryboardTemplateId::ZineSpread => 16.0 / 10.0,
        galleria_core::StoryboardTemplateId::Carousel4x5 => 12.0 / 5.0,
        galleria_core::StoryboardTemplateId::ContactSheet4x3 => 4.0 / 3.0,
    };
    let canvas_h = ((canvas_w as f32 / aspect).round() as u32).max(240);
    let paper = parse_hex_rgb(&config.paper_color);
    let ink = parse_hex_rgb(&config.ink_color);
    let mut out = RgbaBuffer::filled(canvas_w, canvas_h, [paper[0], paper[1], paper[2], 255]);

    let slots = compute_board_slots(config, canvas_w as f32, canvas_h as f32);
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
        let tf = transforms.get(slot.index).copied().unwrap_or_default();

        if let Some(Some(src)) = slots_src.get(slot.index) {
            out.blit_cover(src, sx, sy, sw, sh, tf, config.corner_radius);
        } else {
            out.fill_rect(sx, sy, sw, sh, empty_fill);
            out.stroke_rect(sx, sy, sw, sh, 1, [ink[0], ink[1], ink[2], 40]);
        }

        if selected_slot == Some(slot.index) {
            out.stroke_rect(sx, sy, sw, sh, 3, [79, 70, 229, 255]);
        }
    }

    out
}

/// Generates 6 vivid, high-resolution procedural sample exhibition plates into `dest_dir`
/// so first-time users can explore Photos, Darkroom, Frame, Boards, and Exhibit immediately.
pub fn generate_sample_plates(dest_dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dest_dir).map_err(|e| format!("Failed creating sample folder: {e}"))?;

    let specs: &[(&str, [f32; 3], [f32; 3], [f32; 3], u8)] = &[
        ("liquid-ribbons.png", [8.0, 22.0, 36.0], [18.0, 148.0, 178.0], [238.0, 134.0, 32.0], 0),
        ("lofoten-sundown.png", [14.0, 22.0, 48.0], [242.0, 108.0, 56.0], [255.0, 206.0, 104.0], 1),
        ("marina-bay-twilight.png", [10.0, 24.0, 42.0], [24.0, 128.0, 156.0], [235.0, 168.0, 82.0], 2),
        ("alpine-monastery.png", [22.0, 36.0, 52.0], [116.0, 144.0, 164.0], [236.0, 240.0, 244.0], 3),
        ("kyoto-autumn-ridge.png", [24.0, 14.0, 28.0], [176.0, 58.0, 92.0], [250.0, 174.0, 88.0], 4),
        ("nordic-fjord-mist.png", [16.0, 26.0, 34.0], [72.0, 108.0, 126.0], [218.0, 228.0, 232.0], 5),
    ];

    let w = 960u32;
    let h = 640u32;
    let mut created = 0usize;

    for &(name, c0, c1, c2, pattern) in specs {
        let path = dest_dir.join(name);
        if path.exists() {
            continue;
        }
        let mut buf = RgbaBuffer::filled(w, h, [0, 0, 0, 255]);
        for y in 0..h {
            let fy = y as f32 / h as f32;
            for x in 0..w {
                let fx = x as f32 / w as f32;
                let wave = match pattern {
                    0 => ((fx * 11.0 + (fy * 5.0).sin() * 1.8).sin() * 0.5 + 0.5)
                        * ((fy * 9.0 + (fx * 6.0).cos() * 1.5).cos() * 0.5 + 0.5),
                    1 => {
                        let ridge = 0.55 - 0.22 * ((fx * 5.2).sin().abs()) - 0.08 * (fx * 13.0).cos();
                        if fy > ridge {
                            0.18 + (fy - ridge) * 0.9
                        } else {
                            (1.0 - fy / ridge.max(0.01)).powf(1.2)
                        }
                    }
                    2 => {
                        let glow = (1.0 - ((fx - 0.52).hypot(fy - 0.45) * 1.55)).clamp(0.0, 1.0);
                        (glow * 0.75 + (fx * 18.0).sin().abs() * 0.12 * fy).clamp(0.0, 1.0)
                    }
                    3 => {
                        let peak = 0.48 - 0.26 * (1.0 - ((fx - 0.52) * 2.2).abs()).max(0.0);
                        if fy < peak {
                            0.35 + (1.0 - fy) * 0.55
                        } else {
                            0.25 + ((fx * 9.0 + fy * 7.0).sin() * 0.15 + 0.25)
                        }
                    }
                    4 => ((1.0 - fy) * 0.65 + (fx * 7.0 + fy * 3.0).sin() * 0.2 + 0.15).clamp(0.0, 1.0),
                    _ => (0.2 + (1.0 - (fy - 0.48).abs() * 1.9).clamp(0.0, 1.0) * 0.7).clamp(0.0, 1.0),
                };

                let t1 = wave.clamp(0.0, 1.0);
                let t2 = ((fx * 0.65 + (1.0 - fy) * 0.35) * t1).clamp(0.0, 1.0);
                let r = (c0[0] * (1.0 - t1) + c1[0] * t1 * (1.0 - t2) + c2[0] * t2).clamp(0.0, 255.0) as u8;
                let g = (c0[1] * (1.0 - t1) + c1[1] * t1 * (1.0 - t2) + c2[1] * t2).clamp(0.0, 255.0) as u8;
                let b = (c0[2] * (1.0 - t1) + c1[2] * t1 * (1.0 - t2) + c2[2] * t2).clamp(0.0, 255.0) as u8;
                buf.set_pixel(x as i32, y as i32, [r, g, b, 255]);
            }
        }
        buf.save_png(&path)?;
        created += 1;
    }

    Ok(created)
}
