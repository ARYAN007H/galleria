//! Interactive Darkroom Stage Overlay Canvas widgets:
//! 1. Draggable Before/After Split Curtain (`Split` view in `PhotoEditor.svelte` 03:18)
//! 2. Interactive 3x3 Rule-of-Thirds Crop Grid + Corner Handles (`Crop` tab 03:09)
//! 3. Interactive Lens Blur Focus Point Reticle (`Pick Focus Point` 02:41)

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke, Text};
use iced::widget::Canvas;
use iced::{Color, Element, Event, Length, Point, Rectangle, Size, Theme};

use crate::state::Message;
use crate::theme::{hex, rgba, FONT_MONO};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StageOverlayMode {
    Split { pos: f32 },
    Crop { rect: [f32; 4] },
    FocusPoint { fx: f32, fy: f32 },
}

#[derive(Debug, Default)]
pub struct StageOverlayState {
    dragging: bool,
}

struct StageOverlayCanvas {
    mode: StageOverlayMode,
}

impl canvas::Program<Message> for StageOverlayCanvas {
    type State = StageOverlayState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);

        match self.mode {
            StageOverlayMode::Split { .. } => match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    let pos = cursor.position_in(bounds)?;
                    state.dragging = true;
                    let nx = (pos.x / w).clamp(0.05, 0.95);
                    Some(Action::publish(Message::SetSplitPosition(nx)).and_capture())
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    if !state.dragging {
                        return None;
                    }
                    let pos = cursor.position_in(bounds)?;
                    let nx = (pos.x / w).clamp(0.05, 0.95);
                    Some(Action::publish(Message::SetSplitPosition(nx)).and_capture())
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    if state.dragging {
                        state.dragging = false;
                        Some(Action::capture())
                    } else {
                        None
                    }
                }
                _ => None,
            },
            StageOverlayMode::FocusPoint { .. } => match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    let pos = cursor.position_in(bounds)?;
                    state.dragging = true;
                    let nx = (pos.x / w).clamp(0.02, 0.98);
                    let ny = (pos.y / h).clamp(0.02, 0.98);
                    Some(Action::publish(Message::SetLensBlurFocus(nx, ny)).and_capture())
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    if !state.dragging {
                        return None;
                    }
                    let pos = cursor.position_in(bounds)?;
                    let nx = (pos.x / w).clamp(0.02, 0.98);
                    let ny = (pos.y / h).clamp(0.02, 0.98);
                    Some(Action::publish(Message::SetLensBlurFocus(nx, ny)).and_capture())
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    if state.dragging {
                        state.dragging = false;
                        Some(Action::capture())
                    } else {
                        None
                    }
                }
                _ => None,
            },
            StageOverlayMode::Crop { .. } => None,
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

        match self.mode {
            StageOverlayMode::Split { pos } => {
                let x = (pos.clamp(0.05, 0.95) * w).round();
                // Crisp vertical white divider line
                frame.stroke(
                    &Path::line(Point::new(x, 0.0), Point::new(x, h)),
                    Stroke::default()
                        .with_color(rgba(255, 255, 255, 0.92))
                        .with_width(2.0),
                );
                // Circular drag handle at center
                let handle = Point::new(x, h * 0.5);
                frame.fill(&Path::circle(handle, 16.0), rgba(16, 18, 24, 0.88));
                frame.stroke(
                    &Path::circle(handle, 16.0),
                    Stroke::default()
                        .with_color(rgba(255, 255, 255, 0.92))
                        .with_width(1.6),
                );
                // Left/Right chevron arrows inside handle
                let chev = Stroke::default().with_color(Color::WHITE).with_width(1.6);
                let l_arrow = Path::new(|b| {
                    b.move_to(Point::new(x - 4.0, h * 0.5 - 4.0));
                    b.line_to(Point::new(x - 8.0, h * 0.5));
                    b.line_to(Point::new(x - 4.0, h * 0.5 + 4.0));
                });
                let r_arrow = Path::new(|b| {
                    b.move_to(Point::new(x + 4.0, h * 0.5 - 4.0));
                    b.line_to(Point::new(x + 8.0, h * 0.5));
                    b.line_to(Point::new(x + 4.0, h * 0.5 + 4.0));
                });
                frame.stroke(&l_arrow, chev);
                frame.stroke(&r_arrow, chev);

                // Top-left "Before" and top-right "After" pills
                frame.fill_rectangle(Point::new(14.0, 14.0), Size::new(56.0, 22.0), rgba(12, 13, 16, 0.72));
                frame.fill_text(Text {
                    content: "Before".to_string(),
                    position: Point::new(22.0, 18.0),
                    color: Color::WHITE,
                    size: 11.0.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
                frame.fill_rectangle(Point::new(w - 64.0, 14.0), Size::new(50.0, 22.0), rgba(12, 13, 16, 0.72));
                frame.fill_text(Text {
                    content: "After".to_string(),
                    position: Point::new(w - 55.0, 18.0),
                    color: Color::WHITE,
                    size: 11.0.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }
            StageOverlayMode::Crop { rect } => {
                let x0 = rect[0].clamp(0.0, 0.9) * w;
                let y0 = rect[1].clamp(0.0, 0.9) * h;
                let x1 = rect[2].clamp(rect[0] + 0.08, 1.0) * w;
                let y1 = rect[3].clamp(rect[1] + 0.08, 1.0) * h;
                let cw = (x1 - x0).max(1.0);
                let ch = (y1 - y0).max(1.0);

                // Dim outside crop rectangle
                let dim = rgba(0, 0, 0, 0.56);
                frame.fill_rectangle(Point::new(0.0, 0.0), Size::new(w, y0), dim);
                frame.fill_rectangle(Point::new(0.0, y1), Size::new(w, (h - y1).max(0.0)), dim);
                frame.fill_rectangle(Point::new(0.0, y0), Size::new(x0, ch), dim);
                frame.fill_rectangle(Point::new(x1, y0), Size::new((w - x1).max(0.0), ch), dim);

                // Rule of thirds lines
                let third_stroke = Stroke::default()
                    .with_color(rgba(255, 255, 255, 0.45))
                    .with_width(1.0);
                for i in 1..3 {
                    let gx = x0 + cw * (i as f32 / 3.0);
                    let gy = y0 + ch * (i as f32 / 3.0);
                    frame.stroke(&Path::line(Point::new(gx, y0), Point::new(gx, y1)), third_stroke);
                    frame.stroke(&Path::line(Point::new(x0, gy), Point::new(x1, gy)), third_stroke);
                }

                // Crisp white border + thick corner brackets
                frame.stroke(
                    &Path::rectangle(Point::new(x0, y0), Size::new(cw, ch)),
                    Stroke::default()
                        .with_color(rgba(255, 255, 255, 0.85))
                        .with_width(1.5),
                );
                let bracket = Stroke::default().with_color(Color::WHITE).with_width(3.2);
                let bl = 20.0f32.min(cw * 0.25).min(ch * 0.25);
                for &(cx, cy, sx, sy) in &[
                    (x0, y0, 1.0, 1.0),
                    (x1, y0, -1.0, 1.0),
                    (x0, y1, 1.0, -1.0),
                    (x1, y1, -1.0, -1.0),
                ] {
                    frame.stroke(&Path::line(Point::new(cx, cy), Point::new(cx + sx * bl, cy)), bracket);
                    frame.stroke(&Path::line(Point::new(cx, cy), Point::new(cx, cy + sy * bl)), bracket);
                }
            }
            StageOverlayMode::FocusPoint { fx, fy } => {
                let cx = fx.clamp(0.02, 0.98) * w;
                let cy = fy.clamp(0.02, 0.98) * h;
                let center = Point::new(cx, cy);
                let accent = hex(0x7EB2FF);

                // Outer translucent ring + crisp focus circle + crosshair ticks
                frame.stroke(
                    &Path::circle(center, 34.0),
                    Stroke::default().with_color(rgba(126, 178, 255, 0.35)).with_width(2.0),
                );
                frame.stroke(
                    &Path::circle(center, 22.0),
                    Stroke::default().with_color(Color::WHITE).with_width(2.0),
                );
                frame.fill(&Path::circle(center, 3.5), accent);

                let tick = Stroke::default().with_color(Color::WHITE).with_width(1.5);
                frame.stroke(&Path::line(Point::new(cx - 28.0, cy), Point::new(cx - 16.0, cy)), tick);
                frame.stroke(&Path::line(Point::new(cx + 16.0, cy), Point::new(cx + 28.0, cy)), tick);
                frame.stroke(&Path::line(Point::new(cx, cy - 28.0), Point::new(cx, cy - 16.0)), tick);
                frame.stroke(&Path::line(Point::new(cx, cy + 16.0), Point::new(cx, cy + 28.0)), tick);

                // Coordinates pill beneath reticle (`55% · 43%`)
                let lbl = format!("{:.0}% · {:.0}%", fx * 100.0, fy * 100.0);
                let lx = (cx - 38.0).clamp(8.0, (w - 84.0).max(8.0));
                let ly = (cy + 38.0).clamp(8.0, (h - 28.0).max(8.0));
                frame.fill_rectangle(Point::new(lx, ly), Size::new(76.0, 20.0), rgba(14, 15, 18, 0.85));
                frame.fill_text(Text {
                    content: lbl,
                    position: Point::new(lx + 10.0, ly + 4.0),
                    color: Color::WHITE,
                    size: 10.5.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }
}

pub fn darkroom_stage_overlay(
    mode: StageOverlayMode,
    width: f32,
    height: f32,
) -> Element<'static, Message> {
    Canvas::new(StageOverlayCanvas { mode })
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .into()
}
