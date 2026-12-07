//! Interactive HSL Color Grading Wheel Canvas widget matching `ColorWheel.svelte` 1:1.
//! Renders a chromatic hue/saturation disc with concentric guides and a draggable puck.

use std::time::Instant;

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke};
use iced::widget::Canvas;
use iced::{Color, Element, Event, Length, Point, Rectangle, Theme};

use crate::state::{ColorWheelId, Message};
use crate::theme::{hex, rgba};

#[derive(Debug, Default)]
pub struct ColorWheelState {
    dragging: bool,
    last_click: Option<(Instant, Point)>,
}

struct ColorWheelCanvas {
    wheel: ColorWheelId,
    /// Hue in `[0.0, 360.0]`
    hue: f32,
    /// Saturation in `[0.0, 100.0]`
    sat: f32,
}

fn hsv_to_color(h_deg: f32, s: f32, v: f32) -> Color {
    let h = ((h_deg % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    Color::from_rgb(r + m, g + m, b + m)
}

impl ColorWheelCanvas {
    fn pos_to_hs(&self, pos: Point, bounds: Rectangle) -> (f32, f32) {
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let radius = (bounds.width.min(bounds.height) * 0.5 - 5.0).max(8.0);
        let dx = pos.x - cx;
        let dy = pos.y - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        let sat = ((dist / radius) * 100.0).clamp(0.0, 100.0);
        let mut hue = dy.atan2(dx).to_degrees();
        if hue < 0.0 {
            hue += 360.0;
        }
        (hue, sat)
    }
}

impl canvas::Program<Message> for ColorWheelCanvas {
    type State = ColorWheelState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position_in(bounds)?;
                let cx = bounds.width * 0.5;
                let cy = bounds.height * 0.5;
                let r = bounds.width.min(bounds.height) * 0.5;
                if (pos.x - cx).hypot(pos.y - cy) <= r + 4.0 {
                    let now = Instant::now();
                    if let Some((prev_t, prev_p)) = state.last_click {
                        if now.duration_since(prev_t).as_millis() <= 350
                            && (pos.x - prev_p.x).hypot(pos.y - prev_p.y) <= 8.0
                        {
                            state.last_click = None;
                            state.dragging = false;
                            return Some(
                                Action::publish(Message::ResetColorWheel(self.wheel)).and_capture(),
                            );
                        }
                    }
                    state.last_click = Some((now, pos));
                    state.dragging = true;
                    let (hue, sat) = self.pos_to_hs(pos, bounds);
                    return Some(
                        Action::publish(Message::SetColorWheelHS(self.wheel, hue, sat))
                            .and_capture(),
                    );
                }
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if !state.dragging {
                    return None;
                }
                let pos = cursor.position_in(bounds)?;
                let (hue, sat) = self.pos_to_hs(pos, bounds);
                Some(
                    Action::publish(Message::SetColorWheelHS(self.wheel, hue, sat)).and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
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
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let center = Point::new(cx, cy);
        let radius = (bounds.width.min(bounds.height) * 0.5 - 5.0).max(8.0);

        // Smooth chromatic wheel rendered in 36 hue wedges × 4 saturation rings
        let wedges = 36usize;
        let rings = 4usize;
        for r_idx in (0..rings).rev() {
            let r_outer = radius * ((r_idx + 1) as f32 / rings as f32);
            let r_inner = radius * (r_idx as f32 / rings as f32);
            let sat_val = (r_idx as f32 + 0.65) / rings as f32;
            let val_bright = 0.72 + 0.22 * (1.0 - sat_val * 0.4);
            for w_idx in 0..wedges {
                let a0 = (w_idx as f32 / wedges as f32) * std::f32::consts::TAU;
                let a1 = ((w_idx + 1) as f32 / wedges as f32) * std::f32::consts::TAU + 0.02;
                let hue_deg = ((w_idx as f32 + 0.5) / wedges as f32) * 360.0;
                let col = hsv_to_color(hue_deg, sat_val * 0.88, val_bright);
                let wedge = Path::new(|b| {
                    b.move_to(Point::new(cx + a0.cos() * r_inner, cy + a0.sin() * r_inner));
                    b.line_to(Point::new(cx + a0.cos() * r_outer, cy + a0.sin() * r_outer));
                    b.line_to(Point::new(cx + a1.cos() * r_outer, cy + a1.sin() * r_outer));
                    b.line_to(Point::new(cx + a1.cos() * r_inner, cy + a1.sin() * r_inner));
                    b.close();
                });
                frame.fill(&wedge, col);
            }
        }

        // Subtle dark neutral center blend
        frame.fill(&Path::circle(center, radius * 0.22), rgba(220, 224, 232, 0.55));

        // Concentric guide ring & outer rim
        frame.stroke(
            &Path::circle(center, radius * 0.55),
            Stroke::default()
                .with_color(rgba(255, 255, 255, 0.22))
                .with_width(0.75),
        );
        frame.stroke(
            &Path::circle(center, radius),
            Stroke::default()
                .with_color(rgba(255, 255, 255, 0.28))
                .with_width(1.25),
        );

        // Center crosshair
        let cross = Stroke::default()
            .with_color(rgba(255, 255, 255, 0.55))
            .with_width(1.0);
        frame.stroke(
            &Path::line(Point::new(cx - 4.0, cy), Point::new(cx + 4.0, cy)),
            cross,
        );
        frame.stroke(
            &Path::line(Point::new(cx, cy - 4.0), Point::new(cx, cy + 4.0)),
            cross,
        );

        // Active puck position
        let rad = self.hue.to_radians();
        let dist = (self.sat / 100.0).clamp(0.0, 1.0) * radius;
        let puck = Point::new(cx + rad.cos() * dist, cy + rad.sin() * dist);

        if dist > 2.0 {
            frame.stroke(
                &Path::line(center, puck),
                Stroke::default()
                    .with_color(rgba(255, 255, 255, 0.72))
                    .with_width(1.25),
            );
        }

        let puck_fill = if self.sat > 1.0 {
            hsv_to_color(self.hue, (self.sat / 100.0).clamp(0.2, 1.0), 0.96)
        } else {
            hex(0xFFFFFF)
        };
        frame.fill(&Path::circle(puck, 5.5), puck_fill);
        frame.stroke(
            &Path::circle(puck, 5.5),
            Stroke::default().with_color(Color::WHITE).with_width(1.8),
        );
        frame.stroke(
            &Path::circle(puck, 6.5),
            Stroke::default()
                .with_color(rgba(0, 0, 0, 0.45))
                .with_width(1.0),
        );

        vec![frame.into_geometry()]
    }
}

pub fn color_wheel_canvas(wheel: ColorWheelId, hue: f32, sat: f32) -> Element<'static, Message> {
    Canvas::new(ColorWheelCanvas { wheel, hue, sat })
        .width(Length::Fixed(104.0))
        .height(Length::Fixed(104.0))
        .into()
}
