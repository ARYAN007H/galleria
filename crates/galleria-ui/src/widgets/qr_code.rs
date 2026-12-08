//! Pure-Rust scannable QR Code Matrix Encoder (Byte Mode, ECC Level L, Versions 1..12)
//! and `iced::widget::Canvas` renderer for Zero-Cloud LAN Sync and Film Recipe QR Cards.

use iced::mouse::Cursor;
use iced::widget::canvas::{self, Frame, Geometry};
use iced::widget::{container, text, Canvas};
use iced::{Alignment, Border, Color, Element, Length, Point, Rectangle, Size, Theme};

use crate::state::Message;

/// (version, total_codewords, ec_per_block, g1_blocks, g1_data, g2_blocks, g2_data)
const VERSION_TABLE: [(usize, usize, usize, usize, usize, usize, usize); 12] = [
    (1, 26, 7, 1, 19, 0, 0),
    (2, 44, 10, 1, 34, 0, 0),
    (3, 70, 15, 1, 55, 0, 0),
    (4, 100, 20, 1, 80, 0, 0),
    (5, 134, 26, 1, 108, 0, 0),
    (6, 172, 18, 2, 68, 0, 0),
    (7, 196, 20, 2, 78, 0, 0),
    (8, 242, 24, 2, 97, 0, 0),
    (9, 292, 30, 2, 116, 0, 0),
    (10, 346, 18, 2, 68, 2, 69),
    (11, 404, 20, 4, 81, 0, 0),
    (12, 466, 24, 2, 92, 2, 93),
];

#[derive(Debug, Clone)]
pub struct QrMatrix {
    pub version: usize,
    pub size: usize,
    pub modules: Vec<Vec<bool>>,
}

fn gf_tables() -> ([u8; 512], [u8; 256]) {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x = 1u16;
    for i in 0..255 {
        exp[i] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if (x & 0x100) != 0 {
            x ^= 0x11d;
        }
    }
    for i in 255..512 {
        exp[i] = exp[i - 255];
    }
    (exp, log)
}

fn gf_mul(a: u8, b: u8, exp: &[u8; 512], log: &[u8; 256]) -> u8 {
    if a == 0 || b == 0 {
        return 0;
    }
    exp[log[a as usize] as usize + log[b as usize] as usize]
}

fn rs_remainder(data: &[u8], ec_count: usize, exp: &[u8; 512], log: &[u8; 256]) -> Vec<u8> {
    let mut poly = vec![1u8];
    for i in 0..ec_count {
        let mut next = vec![0u8; poly.len() + 1];
        let factor = exp[i];
        for j in 0..poly.len() {
            next[j] ^= poly[j];
            next[j + 1] ^= gf_mul(poly[j], factor, exp, log);
        }
        poly = next;
    }
    let mut res = vec![0u8; ec_count];
    for &b in data {
        let factor = b ^ res[0];
        res.copy_within(1.., 0);
        res[ec_count - 1] = 0;
        if factor != 0 {
            for j in 0..ec_count {
                res[j] ^= gf_mul(poly[j + 1], factor, exp, log);
            }
        }
    }
    res
}

fn format_bits(mask: usize) -> u32 {
    let data = ((0b01u32) << 3) | ((mask as u32) & 0b111);
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ (((rem >> 9) & 1) * 0x537);
    }
    ((data << 10) | rem) ^ 0x5412
}

fn version_bits(version: usize) -> u32 {
    let mut rem = version as u32;
    for _ in 0..12 {
        rem = (rem << 1) ^ (((rem >> 11) & 1) * 0x1f25);
    }
    ((version as u32) << 12) | rem
}

fn qr_spec_max_payload(spec: (usize, usize, usize, usize, usize, usize, usize)) -> usize {
    let (ver, _, _, g1_blocks, g1_data, g2_blocks, g2_data) = spec;
    let total_data = g1_blocks * g1_data + g2_blocks * g2_data;
    let char_count_bits = if ver <= 9 { 8 } else { 16 };
    (total_data * 8 - 4 - char_count_bits) / 8
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let end = s
        .char_indices()
        .map(|(idx, ch)| idx + ch.len_utf8())
        .take_while(|&end| end <= max_bytes)
        .last()
        .unwrap_or(0);
    &s[..end]
}

/// Encodes `text` into a scannable Byte-mode Level-L QR matrix, returning an explicit error when
/// the payload exceeds QR Version 10 capacity instead of silently truncating data.
pub fn try_generate_qr(text: &str) -> Result<QrMatrix, String> {
    let bytes = text.as_bytes();
    let max_spec = VERSION_TABLE[VERSION_TABLE.len() - 1];
    let max_capacity = qr_spec_max_payload(max_spec);
    let spec = VERSION_TABLE
        .iter()
        .copied()
        .find(|&candidate| bytes.len() <= qr_spec_max_payload(candidate))
        .ok_or_else(|| {
            format!(
                "Payload ({} bytes) exceeds max QR v12 capacity ({} bytes)",
                bytes.len(),
                max_capacity
            )
        })?;
    Ok(generate_qr_with_spec(bytes, spec))
}

/// Encodes `text` into a QR matrix, clamping safely on a UTF-8 boundary only as a legacy fallback.
pub fn generate_qr(text: &str) -> QrMatrix {
    if let Ok(matrix) = try_generate_qr(text) {
        return matrix;
    }
    let max_spec = VERSION_TABLE[VERSION_TABLE.len() - 1];
    let clamped = truncate_utf8_bytes(text, qr_spec_max_payload(max_spec));
    generate_qr_with_spec(clamped.as_bytes(), max_spec)
}

fn generate_qr_with_spec(
    payload: &[u8],
    spec: (usize, usize, usize, usize, usize, usize, usize),
) -> QrMatrix {
    let (version, _, ec_per_block, g1_blocks, g1_data, g2_blocks, g2_data) = spec;
    let total_data = g1_blocks * g1_data + g2_blocks * g2_data;
    let char_count_bits = if version <= 9 { 8 } else { 16 };

    let mut bits: Vec<u8> = Vec::with_capacity(total_data * 8);
    let push_bits = |bits: &mut Vec<u8>, val: usize, len: usize| {
        for i in (0..len).rev() {
            bits.push(((val >> i) & 1) as u8);
        }
    };
    push_bits(&mut bits, 0b0100, 4);
    push_bits(&mut bits, payload.len(), char_count_bits);
    for &b in payload {
        push_bits(&mut bits, b as usize, 8);
    }
    let term = 4.min(total_data * 8 - bits.len());
    for _ in 0..term {
        bits.push(0);
    }
    while bits.len() % 8 != 0 {
        bits.push(0);
    }

    let mut data_cw = vec![0u8; total_data];
    let used_cw = bits.len() / 8;
    for i in 0..used_cw {
        let mut byte = 0u8;
        for j in 0..8 {
            byte = (byte << 1) | bits[i * 8 + j];
        }
        data_cw[i] = byte;
    }
    let pad_bytes = [0xec, 0x11];
    for (pad_step, slot) in data_cw.iter_mut().skip(used_cw).enumerate() {
        *slot = pad_bytes[pad_step % 2];
    }

    let (exp, log) = gf_tables();
    let mut data_blocks: Vec<Vec<u8>> = Vec::new();
    let mut ec_blocks: Vec<Vec<u8>> = Vec::new();
    let mut offset = 0usize;
    for _ in 0..g1_blocks {
        let block = data_cw[offset..offset + g1_data].to_vec();
        offset += g1_data;
        ec_blocks.push(rs_remainder(&block, ec_per_block, &exp, &log));
        data_blocks.push(block);
    }
    for _ in 0..g2_blocks {
        let block = data_cw[offset..offset + g2_data].to_vec();
        offset += g2_data;
        ec_blocks.push(rs_remainder(&block, ec_per_block, &exp, &log));
        data_blocks.push(block);
    }

    let mut interleaved = Vec::new();
    let max_d = g1_data.max(g2_data);
    for i in 0..max_d {
        for blk in &data_blocks {
            if i < blk.len() {
                interleaved.push(blk[i]);
            }
        }
    }
    for i in 0..ec_per_block {
        for blk in &ec_blocks {
            if i < blk.len() {
                interleaved.push(blk[i]);
            }
        }
    }

    let size = version * 4 + 17;
    let mut modules = vec![vec![false; size]; size];
    let mut reserved = vec![vec![false; size]; size];

    let set_fn = |modules: &mut [Vec<bool>], reserved: &mut [Vec<bool>], r: isize, c: isize, v: bool| {
        if r >= 0 && c >= 0 && (r as usize) < size && (c as usize) < size {
            modules[r as usize][c as usize] = v;
            reserved[r as usize][c as usize] = true;
        }
    };

    // Finder patterns
    for &(fr, fc) in &[(0isize, 0isize), (0, (size - 7) as isize), ((size - 7) as isize, 0)] {
        for dr in -1..=7 {
            for dc in -1..=7 {
                let dark = dr >= 0
                    && dr <= 6
                    && dc >= 0
                    && dc <= 6
                    && (dr == 0 || dr == 6 || dc == 0 || dc == 6 || (dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4));
                set_fn(&mut modules, &mut reserved, fr + dr, fc + dc, dark);
            }
        }
    }

    // Timing patterns
    for i in 8..(size - 8) {
        let dark = i % 2 == 0;
        set_fn(&mut modules, &mut reserved, 6, i as isize, dark);
        set_fn(&mut modules, &mut reserved, i as isize, 6, dark);
    }

    // Alignment pattern (version >= 2)
    let align_pos: &[usize] = match version {
        2 => &[6, 18],
        3 => &[6, 22],
        4 => &[6, 26],
        5 => &[6, 30],
        6 => &[6, 34],
        7 => &[6, 22, 38],
        8 => &[6, 24, 42],
        9 => &[6, 26, 46],
        10 => &[6, 28, 50],
        11 => &[6, 30, 54],
        12 => &[6, 32, 58],
        _ => &[],
    };
    for &ar in align_pos {
        for &ac in align_pos {
            if (ar <= 8 && ac <= 8)
                || (ar <= 8 && ac >= size - 9)
                || (ar >= size - 9 && ac <= 8)
            {
                continue;
            }
            for dr in -2..=2isize {
                for dc in -2..=2isize {
                    let dark = dr.abs() == 2 || dc.abs() == 2 || (dr == 0 && dc == 0);
                    set_fn(&mut modules, &mut reserved, ar as isize + dr, ac as isize + dc, dark);
                }
            }
        }
    }

    // Dark module + format reservation
    set_fn(&mut modules, &mut reserved, (4 * version + 9) as isize, 8, true);
    for i in 0..=8 {
        if i != 6 {
            reserved[8][i] = true;
            reserved[i][8] = true;
        }
    }
    for i in 0..8 {
        reserved[8][size - 1 - i] = true;
        reserved[size - 1 - i][8] = true;
    }

    // Version info for Version 7..10
    if version >= 7 {
        let vbits = version_bits(version);
        for i in 0..18 {
            let bit = ((vbits >> i) & 1) == 1;
            let r = (i / 3) as isize;
            let c = (size - 11 + (i % 3)) as isize;
            set_fn(&mut modules, &mut reserved, r, c, bit);
            set_fn(&mut modules, &mut reserved, c, r, bit);
        }
    }

    // Data placement (mask 0: (r + c) % 2 == 0)
    let mut bit_idx = 0usize;
    let total_bits = interleaved.len() * 8;
    let mut upward = true;
    let mut col = (size as isize) - 1;
    while col > 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..size {
            let row = if upward { size - 1 - step } else { step };
            for dc in 0..2 {
                let c = (col - dc) as usize;
                if reserved[row][c] {
                    continue;
                }
                let raw = if bit_idx < total_bits {
                    ((interleaved[bit_idx / 8] >> (7 - (bit_idx % 8))) & 1) == 1
                } else {
                    false
                };
                bit_idx += 1;
                let masked = raw ^ ((row + c) % 2 == 0);
                modules[row][c] = masked;
            }
        }
        upward = !upward;
        col -= 2;
    }

    // Write format info for mask 0 (MSB first per ISO/IEC 18004)
    let fmt = format_bits(0);
    const FMT_COORDS_A: [(usize, usize); 15] = [
        (8, 0), (8, 1), (8, 2), (8, 3), (8, 4), (8, 5), (8, 7), (8, 8),
        (7, 8), (5, 8), (4, 8), (3, 8), (2, 8), (1, 8), (0, 8),
    ];
    for i in 0..15 {
        let dark = ((fmt >> (14 - i)) & 1) == 1;
        let (ra, ca) = FMT_COORDS_A[i];
        modules[ra][ca] = dark;
        if i < 7 {
            modules[size - 1 - i][8] = dark;
        } else {
            modules[8][size - 15 + i] = dark;
        }
    }

    QrMatrix {
        version,
        size,
        modules,
    }
}

/// Rasterizes a validated QR code into an RGBA buffer for PNG export, failing cleanly on overflow.
pub fn try_render_qr_rgba(
    payload: &str,
    module_px: u32,
    quiet_modules: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    let qr = try_generate_qr(payload)?;
    Ok(rasterize_qr_matrix(&qr, module_px, quiet_modules))
}

/// Rasterizes the generated QR code into an RGBA buffer for PNG/clipboard export.
#[cfg_attr(not(test), allow(dead_code))]
pub fn render_qr_rgba(payload: &str, module_px: u32, quiet_modules: u32) -> (u32, u32, Vec<u8>) {
    let qr = generate_qr(payload);
    rasterize_qr_matrix(&qr, module_px, quiet_modules)
}

fn rasterize_qr_matrix(qr: &QrMatrix, module_px: u32, quiet_modules: u32) -> (u32, u32, Vec<u8>) {
    let m = module_px.max(2);
    let q = quiet_modules;
    let total_mods = qr.size as u32 + q * 2;
    let px = total_mods * m;
    let mut rgba = vec![255u8; (px * px * 4) as usize];
    for (r, row) in qr.modules.iter().enumerate() {
        for (c, &dark) in row.iter().enumerate() {
            if !dark {
                continue;
            }
            let x0 = (c as u32 + q) * m;
            let y0 = (r as u32 + q) * m;
            for dy in 0..m {
                for dx in 0..m {
                    let idx = (((y0 + dy) * px + (x0 + dx)) * 4) as usize;
                    rgba[idx] = 0x14;
                    rgba[idx + 1] = 0x17;
                    rgba[idx + 2] = 0x1F;
                    rgba[idx + 3] = 0xFF;
                }
            }
        }
    }
    (px, px, rgba)
}

struct QrCanvas {
    matrix: QrMatrix,
}

impl canvas::Program<Message> for QrCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), Color::WHITE);
        let quiet = 4usize;
        let total = (self.matrix.size + quiet * 2) as f32;
        let cell = (bounds.width.min(bounds.height) / total).max(1.0);
        let ox = (bounds.width - cell * total) * 0.5;
        let oy = (bounds.height - cell * total) * 0.5;
        let dark = Color::from_rgb8(0x14, 0x17, 0x1F);

        for (r, row) in self.matrix.modules.iter().enumerate() {
            for (c, &on) in row.iter().enumerate() {
                if on {
                    frame.fill_rectangle(
                        Point::new(ox + (c + quiet) as f32 * cell, oy + (r + quiet) as f32 * cell),
                        Size::new(cell + 0.35, cell + 0.35),
                        dark,
                    );
                }
            }
        }
        vec![frame.into_geometry()]
    }
}

pub fn qr_code_canvas(payload: &str, px: f32) -> Element<'static, Message> {
    match try_generate_qr(payload) {
        Ok(matrix) => Canvas::new(QrCanvas { matrix })
            .width(Length::Fixed(px))
            .height(Length::Fixed(px))
            .into(),
        Err(err) => container(
            text(format!("QR unavailable\n{err}"))
                .size(11)
                .color(Color::from_rgb8(0xF5, 0xA8, 0xAD)),
        )
        .width(Length::Fixed(px))
        .height(Length::Fixed(px))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding(10)
        .style(|_t| container::Style {
            background: Some(iced::Background::Color(Color::from_rgb8(0x28, 0x16, 0x19))),
            border: Border {
                color: Color::from_rgb8(0xD9, 0x5B, 0x66),
                width: 1.5,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into(),
    }
}
