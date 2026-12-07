//! Interactive Darkroom Tone Curve Canvas widget matching `ToneCurve.svelte` 1:1.
//! Features a 4x4 darkroom grid, subtle histogram backdrop, diagonal reference line,
//! dynamic multi-point spline rendering (RGB / Red / Green / Blue), click-to-add,
//! right-click-to-remove, and mouse-release pipeline commit.

use galleria_core::HistogramSnapshot;
use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke};
use iced::widget::Canvas;
use iced::{Color, Element, Event, Length, Point, Rectangle, Theme};

use crate::state::{CurveChannel, Message};
use crate::theme::{hex, rgba};

#[derive(Debug, Default)]
pub struct ToneCurveState {
    dragging_idx: Option<usize>,
}

struct ToneCurveCanvas<'a> {
    channel: CurveChannel,
    points: Vec<(f32, f32)>,
    histogram: Option<&'a HistogramSnapshot>,
}

impl<'a> ToneCurveCanvas<'a> {
    fn channel_color(&self) -> Color {
        match self.channel {
            CurveChannel::Rgb => hex(0xF3F5FA),
            CurveChannel::Red => hex(0xF87171),
            CurveChannel::Green => hex(0x4ADE80),
            CurveChannel::Blue => hex(0x60A5FA),
        }
    }

    fn eval_curve(&self, x: f32) -> f32 {
        let pts = &self.points;
        let n = pts.len();
        if n == 0 {
            return x;
        }
        if x <= pts[0].0 {
            return pts[0].1;
        }
        if x >= pts[n - 1].0 {
            return pts[n - 1].1;
        }
        for i in 0..(n - 1) {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[i + 1];
            if x >= x0 && x <= x1 {
                let span = (x1 - x0).max(1e-4);
                let t = (x - x0) / span;
                let m0 = if i == 0 {
                    (y1 - y0) / span
                } else {
                    let (xp, yp) = pts[i - 1];
                    0.5 * ((y0 - yp) / (x0 - xp).max(1e-4) + (y1 - y0) / span)
                };
                let m1 = if i + 1 == n - 1 {
                    (y1 - y0) / span
                } else {
                    let (xn, yn) = pts[i + 2];
                    0.5 * ((y1 - y0) / span + (yn - y1) / (xn - x1).max(1e-4))
                };
                let t2 = t * t;
                let t3 = t2 * t;
                let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                let h10 = t3 - 2.0 * t2 + t;
                let h01 = -2.0 * t3 + 3.0 * t2;
                let h11 = t3 - t2;
                let val = h00 * y0 + h10 * span * m0 + h01 * y1 + h11 * span * m1;
                return val.clamp(0.0, 1.0);
            }
        }
        x
    }
}

impl<'a> canvas::Program<Message> for ToneCurveCanvas<'a> {
    type State = ToneCurveState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let pad = 8.0;
        let iw = (bounds.width - pad * 2.0).max(1.0);
        let ih = (bounds.height - pad * 2.0).max(1.0);
        if self.points.len() < 2 {
            return None;
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position_in(bounds)?;
                let mut best_idx = 0usize;
                let mut best_d2 = f32::MAX;
                for (i, &(px, py)) in self.points.iter().enumerate() {
                    let cx = pad + px * iw;
                    let cy = pad + (1.0 - py) * ih;
                    let dx = pos.x - cx;
                    let dy = pos.y - cy;
                    let d2 = dx * dx + dy * dy;
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_idx = i;
                    }
                }
                let nx = ((pos.x - pad) / iw).clamp(0.0, 1.0);
                let ny = (1.0 - (pos.y - pad) / ih).clamp(0.0, 1.0);
                if best_d2 <= 14.0 * 14.0 || self.points.len() >= 9 {
                    state.dragging_idx = Some(best_idx);
                    Some(
                        Action::publish(Message::SetToneCurvePointXY(
                            self.channel,
                            best_idx,
                            nx,
                            ny,
                        ))
                        .and_capture(),
                    )
                } else {
                    Some(
                        Action::publish(Message::AddToneCurvePoint(self.channel, nx, ny))
                            .and_capture(),
                    )
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let pos = cursor.position_in(bounds)?;
                if self.points.len() <= 2 {
                    return None;
                }
                let mut best_idx = None;
                let mut best_d2 = 14.0 * 14.0;
                for i in 1..(self.points.len() - 1) {
                    let (px, py) = self.points[i];
                    let cx = pad + px * iw;
                    let cy = pad + (1.0 - py) * ih;
                    let d2 = (pos.x - cx).powi(2) + (pos.y - cy).powi(2);
                    if d2 <= best_d2 {
                        best_d2 = d2;
                        best_idx = Some(i);
                    }
                }
                best_idx.map(|idx| {
                    Action::publish(Message::RemoveToneCurvePoint(self.channel, idx)).and_capture()
                })
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let idx = state.dragging_idx?;
                let pos = cursor.position_in(bounds)?;
                let nx = ((pos.x - pad) / iw).clamp(0.0, 1.0);
                let ny = (1.0 - (pos.y - pad) / ih).clamp(0.0, 1.0);
                Some(
                    Action::publish(Message::SetToneCurvePointXY(self.channel, idx, nx, ny))
                        .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging_idx.take().is_some() {
                    Some(Action::publish(Message::CommitDarkroomRender).and_capture())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let pad = 8.0;
        let iw = (w - pad * 2.0).max(1.0);
        let ih = (h - pad * 2.0).max(1.0);

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), hex(0x0B0C10));

        if let Some(hist) = self.histogram {
            let bins = hist.l.len();
            if bins >= 4 {
                let mut peak = 1u32;
                for &v in hist.l.iter().skip(2).take(bins.saturating_sub(4)) {
                    peak = peak.max(v);
                }
                let max_v = peak as f32;
                let step = iw / (bins - 1) as f32;
                let area = Path::new(|b| {
                    b.move_to(Point::new(pad, pad + ih));
                    for (i, &v) in hist.l.iter().enumerate() {
                        let norm = (v as f32 / max_v).min(1.0);
                        b.line_to(Point::new(pad + i as f32 * step, pad + ih - norm * ih * 0.72));
                    }
                    b.line_to(Point::new(pad + iw, pad + ih));
                    b.close();
                });
                frame.fill(&area, rgba(255, 255, 255, 0.06));
            }
        }

        let grid_stroke = Stroke::default()
            .with_color(rgba(255, 255, 255, 0.07))
            .with_width(1.0);
        for i in 1..4 {
            let gx = pad + iw * (i as f32 / 4.0);
            let gy = pad + ih * (i as f32 / 4.0);
            frame.stroke(&Path::line(Point::new(gx, pad), Point::new(gx, pad + ih)), grid_stroke);
            frame.stroke(&Path::line(Point::new(pad, gy), Point::new(pad + iw, gy)), grid_stroke);
        }

        frame.stroke(
            &Path::line(Point::new(pad, pad + ih), Point::new(pad + iw, pad)),
            Stroke::default()
                .with_color(rgba(255, 255, 255, 0.14))
                .with_width(1.0),
        );

        let curve_col = self.channel_color();
        let curve_path = Path::new(|b| {
            let steps = 48usize;
            for i in 0..=steps {
                let x = i as f32 / steps as f32;
                let y = self.eval_curve(x);
                let pt = Point::new(pad + x * iw, pad + (1.0 - y) * ih);
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
        });
        frame.stroke(
            &curve_path,
            Stroke::default().with_color(curve_col).with_width(2.0),
        );

        for &(px, py) in &self.points {
            let center = Point::new(pad + px * iw, pad + (1.0 - py) * ih);
            frame.fill(&Path::circle(center, 4.5), hex(0x0E0F12));
            frame.stroke(
                &Path::circle(center, 4.5),
                Stroke::default().with_color(curve_col).with_width(1.75),
            );
        }

        vec![frame.into_geometry()]
    }
}

pub fn tone_curve_canvas<'a>(
    channel: CurveChannel,
    points: &[(f32, f32)],
    histogram: Option<&'a HistogramSnapshot>,
) -> Element<'a, Message> {
    Canvas::new(ToneCurveCanvas {
        channel,
        points: points.to_vec(),
        histogram,
    })
    .width(Length::Fill)
    .height(Length::Fixed(164.0))
    .into()
}
