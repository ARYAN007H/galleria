//! Real-time RGB + Luminance Canvas histogram widget matching Darkroom screenshot 5 1:1.

use galleria_core::HistogramSnapshot;
use iced::border::Radius;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{button, column, container, row, space, text, Canvas};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Theme};

use crate::state::Message;
use crate::theme::{hex, rgba, PaletteTokens, FONT_MONO};

struct HistogramCanvas<'a> {
    snapshot: Option<&'a HistogramSnapshot>,
}

impl<'a> canvas::Program<Message> for HistogramCanvas<'a> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);

        // Quartile darkroom guide lines
        let grid_stroke = Stroke::default()
            .with_color(rgba(255, 255, 255, 0.06))
            .with_width(1.0);
        for i in 1..4 {
            let x = w * (i as f32 / 4.0);
            frame.stroke(
                &Path::line(Point::new(x, 2.0), Point::new(x, h - 2.0)),
                grid_stroke,
            );
        }

        let Some(hist) = self.snapshot else {
            return vec![frame.into_geometry()];
        };
        let bins = hist.l.len().min(hist.r.len()).min(hist.g.len()).min(hist.b.len());
        if bins < 2 {
            return vec![frame.into_geometry()];
        }

        // Normalize robustly (ignore extreme 0/255 clip spikes so midtones stay readable)
        let mut peak = 1u32;
        let lo = 2.min(bins);
        let hi = bins.saturating_sub(2).max(lo);
        for i in lo..hi {
            peak = peak
                .max(hist.r[i])
                .max(hist.g[i])
                .max(hist.b[i])
                .max(hist.l[i]);
        }
        let max_val = (peak as f32).max(1.0);

        let draw_channel = |frame: &mut Frame, data: &[u32], fill: Color, stroke_col: Color| {
            let step = w / (bins - 1) as f32;
            let area = Path::new(|b| {
                b.move_to(Point::new(0.0, h));
                for (i, &v) in data.iter().take(bins).enumerate() {
                    let norm = (v as f32 / max_val).min(1.0);
                    let y = h - norm * (h - 6.0) - 2.0;
                    b.line_to(Point::new(i as f32 * step, y));
                }
                b.line_to(Point::new(w, h));
                b.close();
            });
            frame.fill(&area, fill);

            let line = Path::new(|b| {
                for (i, &v) in data.iter().take(bins).enumerate() {
                    let norm = (v as f32 / max_val).min(1.0);
                    let y = h - norm * (h - 6.0) - 2.0;
                    let pt = Point::new(i as f32 * step, y);
                    if i == 0 {
                        b.move_to(pt);
                    } else {
                        b.line_to(pt);
                    }
                }
            });
            frame.stroke(&line, Stroke::default().with_color(stroke_col).with_width(1.0));
        };

        draw_channel(&mut frame, &hist.r, rgba(239, 68, 68, 0.34), rgba(248, 113, 113, 0.85));
        draw_channel(&mut frame, &hist.g, rgba(34, 197, 94, 0.30), rgba(74, 222, 128, 0.80));
        draw_channel(&mut frame, &hist.b, rgba(96, 165, 250, 0.38), rgba(147, 197, 253, 0.90));
        draw_channel(
            &mut frame,
            &hist.l,
            rgba(241, 245, 249, 0.16),
            rgba(241, 245, 249, 0.65),
        );

        vec![frame.into_geometry()]
    }
}

pub fn live_histogram<'a>(
    snapshot: Option<&'a HistogramSnapshot>,
    hdr: bool,
    shadow_clip: bool,
    highlight_clip: bool,
    tokens: PaletteTokens,
) -> Element<'a, Message> {
    let shadow_btn = button(text("▲").size(9).color(if shadow_clip {
        tokens.accent
    } else {
        tokens.text_muted
    }))
    .padding(Padding::from([2, 4]))
    .style(|_, _| button::Style {
        background: None,
        text_color: Color::WHITE,
        ..Default::default()
    })
    .on_press(Message::ToggleShadowClip);

    let hi_btn = button(text("▲").size(9).color(if highlight_clip {
        tokens.danger
    } else {
        tokens.text_muted
    }))
    .padding(Padding::from([2, 4]))
    .style(|_, _| button::Style {
        background: None,
        text_color: Color::WHITE,
        ..Default::default()
    })
    .on_press(Message::ToggleHighlightClip);

    let hdr_label = if hdr {
        if let Some(h) = snapshot {
            format!("HDR {:.1}%", h.hdr_clipped_pct)
        } else {
            "HDR Rec.2020".to_string()
        }
    } else {
        "SDR sRGB".to_string()
    };

    let header = row![
        shadow_btn,
        text("RGB · LUMINANCE")
            .font(FONT_MONO)
            .size(10)
            .color(tokens.text_muted),
        space::horizontal(),
        text(hdr_label)
            .font(FONT_MONO)
            .size(10)
            .color(if hdr { tokens.accent } else { tokens.text_muted }),
        hi_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let plot = Canvas::new(HistogramCanvas { snapshot })
        .width(Length::Fill)
        .height(Length::Fixed(78.0));

    container(column![header, plot].spacing(6))
        .padding(Padding::from([10, 12]))
        .style(move |_| container::Style {
            background: Some(Background::Color(hex(0x0B0C10))),
            border: Border {
                color: tokens.border_subtle,
                width: 1.0,
                radius: Radius::from(12.0),
            },
            ..Default::default()
        })
        .into()
}
