//! Interactive Darkroom Stage Overlay Canvas widgets:
//! 1. Draggable Before/After Split Curtain (`Split` view)
//! 2. Interactive 3x3 Rule-of-Thirds Crop Grid + 4 Corners, 4 Edges, & Interior Pan (`Crop` tab)
//! 3. Interactive Lens Blur Focus Point Reticle (`Optics` Focus Point)
//! 4. Interactive Rubylith Masking Overlay (Linear Gradient / Radial Ellipse / Brush)
//! 5. Interactive Heal / Remove Spot Picker Overlay

use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Frame, Geometry, Path, Stroke, Text};
use iced::widget::Canvas;
use iced::{Color, Element, Event, Length, Point, Rectangle, Size, Theme};

use crate::state::Message;
use crate::theme::{hex, rgba, FONT_MONO};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaskToolKind {
    #[default]
    Linear,
    Radial,
    Brush,
    Luminance,
    Color,
    Subject,
    Sky,
    Background,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StageOverlayMode {
    Split { pos: f32 },
    Crop {
        rect: [f32; 4],
        aspect: Option<f32>,
    },
    FocusPoint { fx: f32, fy: f32 },
    Mask {
        tool: MaskToolKind,
        linear: Option<[f32; 4]>,
        radial: Option<[f32; 5]>,
        strokes: Vec<Vec<[f32; 2]>>,
        show_overlay: bool,
    },
    Heal {
        spots: Vec<[f32; 3]>,
        active_idx: Option<usize>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CropDragHandle {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Top,
    Bottom,
    Left,
    Right,
    Inside,
}

#[derive(Debug, Default)]
pub struct StageOverlayState {
    dragging: bool,
    crop_handle: Option<CropDragHandle>,
    drag_start: Option<Point>,
    start_rect: [f32; 4],
}

struct StageOverlayCanvas {
    mode: StageOverlayMode,
}

impl StageOverlayCanvas {
    fn hit_crop_handle(pos: Point, rect: [f32; 4], w: f32, h: f32) -> CropDragHandle {
        let x0 = rect[0] * w;
        let y0 = rect[1] * h;
        let x1 = rect[2] * w;
        let y1 = rect[3] * h;
        let tol = 14.0;
        let near_l = (pos.x - x0).abs() <= tol;
        let near_r = (pos.x - x1).abs() <= tol;
        let near_t = (pos.y - y0).abs() <= tol;
        let near_b = (pos.y - y1).abs() <= tol;
        if near_l && near_t {
            return CropDragHandle::TopLeft;
        }
        if near_r && near_t {
            return CropDragHandle::TopRight;
        }
        if near_l && near_b {
            return CropDragHandle::BottomLeft;
        }
        if near_r && near_b {
            return CropDragHandle::BottomRight;
        }
        if near_t && pos.x >= x0 && pos.x <= x1 {
            return CropDragHandle::Top;
        }
        if near_b && pos.x >= x0 && pos.x <= x1 {
            return CropDragHandle::Bottom;
        }
        if near_l && pos.y >= y0 && pos.y <= y1 {
            return CropDragHandle::Left;
        }
        if near_r && pos.y >= y0 && pos.y <= y1 {
            return CropDragHandle::Right;
        }
        CropDragHandle::Inside
    }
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

        match &self.mode {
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
                        Some(Action::publish(Message::CommitDarkroomRender).and_capture())
                    } else {
                        None
                    }
                }
                _ => None,
            },
            StageOverlayMode::Crop { rect, aspect } => match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    let pos = cursor.position_in(bounds)?;
                    state.crop_handle = Some(Self::hit_crop_handle(pos, *rect, w, h));
                    state.drag_start = Some(pos);
                    state.start_rect = *rect;
                    Some(Action::capture())
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    let handle = state.crop_handle?;
                    let origin = state.drag_start?;
                    let pos = cursor.position_in(bounds)?;
                    let dx = (pos.x - origin.x) / w;
                    let dy = (pos.y - origin.y) / h;
                    let [mut l, mut t, mut r, mut b] = state.start_rect;
                    let min_span = 0.08f32;
                    match handle {
                        CropDragHandle::Inside => {
                            let cw = r - l;
                            let ch = b - t;
                            l = (l + dx).clamp(0.0, 1.0 - cw);
                            t = (t + dy).clamp(0.0, 1.0 - ch);
                            r = l + cw;
                            b = t + ch;
                        }
                        CropDragHandle::TopLeft => {
                            l = (l + dx).clamp(0.0, r - min_span);
                            t = (t + dy).clamp(0.0, b - min_span);
                        }
                        CropDragHandle::TopRight => {
                            r = (r + dx).clamp(l + min_span, 1.0);
                            t = (t + dy).clamp(0.0, b - min_span);
                        }
                        CropDragHandle::BottomLeft => {
                            l = (l + dx).clamp(0.0, r - min_span);
                            b = (b + dy).clamp(t + min_span, 1.0);
                        }
                        CropDragHandle::BottomRight => {
                            r = (r + dx).clamp(l + min_span, 1.0);
                            b = (b + dy).clamp(t + min_span, 1.0);
                        }
                        CropDragHandle::Left => l = (l + dx).clamp(0.0, r - min_span),
                        CropDragHandle::Right => r = (r + dx).clamp(l + min_span, 1.0),
                        CropDragHandle::Top => t = (t + dy).clamp(0.0, b - min_span),
                        CropDragHandle::Bottom => b = (b + dy).clamp(t + min_span, 1.0),
                    }
                    if let Some(target_ar) = aspect {
                        if handle != CropDragHandle::Inside && *target_ar > 0.05 {
                            if matches!(handle, CropDragHandle::Top | CropDragHandle::Bottom) {
                                let desired_h = (b - t).max(min_span);
                                let raw_w = desired_h * h * *target_ar / w;
                                let max_w = 1.0f32;
                                let clamped_w = raw_w.clamp(min_span, max_w);
                                let actual_h = (clamped_w * w / *target_ar / h).clamp(min_span, 1.0);
                                let final_w = (actual_h * h * *target_ar / w).clamp(min_span, 1.0);
                                let cx = ((l + r) * 0.5).clamp(final_w * 0.5, 1.0 - final_w * 0.5);
                                l = cx - final_w * 0.5;
                                r = cx + final_w * 0.5;
                                if handle == CropDragHandle::Top {
                                    t = (b - actual_h).max(0.0);
                                    b = t + actual_h;
                                } else {
                                    b = (t + actual_h).min(1.0);
                                    t = b - actual_h;
                                }
                            } else {
                                let anchor_right = matches!(
                                    handle,
                                    CropDragHandle::TopLeft | CropDragHandle::BottomLeft | CropDragHandle::Left
                                );
                                let anchor_bottom = matches!(
                                    handle,
                                    CropDragHandle::TopLeft | CropDragHandle::TopRight
                                );
                                let max_w = if anchor_right { r } else { 1.0 - l };
                                let max_h = if anchor_bottom { b } else { 1.0 - t };
                                let max_w_from_h = (max_h * h * *target_ar / w).max(min_span);
                                let eff_max_w = max_w.min(max_w_from_h).max(min_span);
                                let clamped_w = (r - l).clamp(min_span, eff_max_w);
                                let clamped_h = (clamped_w * w / *target_ar / h).clamp(min_span, max_h);
                                let final_w = (clamped_h * h * *target_ar / w).clamp(min_span, eff_max_w);
                                if anchor_right {
                                    l = r - final_w;
                                } else {
                                    r = l + final_w;
                                }
                                if anchor_bottom {
                                    t = b - clamped_h;
                                } else {
                                    b = (t + clamped_h).min(1.0);
                                    t = b - clamped_h;
                                }
                            }
                        }
                    }
                    Some(Action::publish(Message::SetCropRect([l, t, r, b])).and_capture())
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    if state.crop_handle.take().is_some() {
                        state.drag_start = None;
                        Some(Action::publish(Message::CommitDarkroomRender).and_capture())
                    } else {
                        None
                    }
                }
                _ => None,
            },
            StageOverlayMode::Mask { tool, .. } => match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    let pos = cursor.position_in(bounds)?;
                    state.dragging = true;
                    state.drag_start = Some(pos);
                    let nx = (pos.x / w).clamp(0.0, 1.0);
                    let ny = (pos.y / h).clamp(0.0, 1.0);
                    match tool {
                        MaskToolKind::Linear => {
                            Some(Action::publish(Message::UpdateMaskLinear([nx, ny, nx, (ny + 0.25).min(1.0)])).and_capture())
                        }
                        MaskToolKind::Radial => {
                            Some(Action::publish(Message::UpdateMaskRadial([nx, ny, 0.14, 0.14, 50.0])).and_capture())
                        }
                        MaskToolKind::Brush => {
                            Some(Action::publish(Message::AppendMaskBrushPoint(nx, ny, true)).and_capture())
                        }
                        MaskToolKind::Luminance | MaskToolKind::Color | MaskToolKind::Subject | MaskToolKind::Sky | MaskToolKind::Background => {
                            None
                        }
                    }
                }
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    if !state.dragging {
                        return None;
                    }
                    let origin = state.drag_start?;
                    let pos = cursor.position_in(bounds)?;
                    let sx = (origin.x / w).clamp(0.0, 1.0);
                    let sy = (origin.y / h).clamp(0.0, 1.0);
                    let nx = (pos.x / w).clamp(0.0, 1.0);
                    let ny = (pos.y / h).clamp(0.0, 1.0);
                    match tool {
                        MaskToolKind::Linear => {
                            Some(Action::publish(Message::UpdateMaskLinear([sx, sy, nx, ny])).and_capture())
                        }
                        MaskToolKind::Radial => {
                            let rx = (nx - sx).abs().clamp(0.04, 0.65);
                            let ry = (ny - sy).abs().clamp(0.04, 0.65);
                            Some(Action::publish(Message::UpdateMaskRadial([sx, sy, rx, ry, 50.0])).and_capture())
                        }
                        MaskToolKind::Brush => {
                            Some(Action::publish(Message::AppendMaskBrushPoint(nx, ny, false)).and_capture())
                        }
                        MaskToolKind::Luminance | MaskToolKind::Color | MaskToolKind::Subject | MaskToolKind::Sky | MaskToolKind::Background => {
                            None
                        }
                    }
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    if state.dragging {
                        state.dragging = false;
                        state.drag_start = None;
                        Some(Action::publish(Message::CommitDarkroomRender).and_capture())
                    } else {
                        None
                    }
                }
                _ => None,
            },
            StageOverlayMode::Heal { .. } => match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                    let pos = cursor.position_in(bounds)?;
                    let nx = (pos.x / w).clamp(0.02, 0.98);
                    let ny = (pos.y / h).clamp(0.02, 0.98);
                    Some(Action::publish(Message::PlaceHealSpot(nx, ny)).and_capture())
                }
                _ => None,
            },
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

        match &self.mode {
            StageOverlayMode::Split { pos } => {
                let x = (pos.clamp(0.05, 0.95) * w).round();
                frame.stroke(
                    &Path::line(Point::new(x, 0.0), Point::new(x, h)),
                    Stroke::default()
                        .with_color(rgba(255, 255, 255, 0.92))
                        .with_width(2.0),
                );
                let cy = h * 0.5;
                let pill_w = 24.0;
                let pill_h = 36.0;
                frame.fill_rectangle(
                    Point::new(x - pill_w * 0.5, cy - pill_h * 0.5),
                    Size::new(pill_w, pill_h),
                    rgba(18, 20, 26, 0.92),
                );
                frame.stroke(
                    &Path::rectangle(
                        Point::new(x - pill_w * 0.5, cy - pill_h * 0.5),
                        Size::new(pill_w, pill_h),
                    ),
                    Stroke::default().with_color(rgba(255, 255, 255, 0.7)).with_width(1.2),
                );
                frame.stroke(
                    &Path::line(Point::new(x - 4.0, cy), Point::new(x - 8.0, cy)),
                    Stroke::default().with_color(Color::WHITE).with_width(1.5),
                );
                frame.stroke(
                    &Path::line(Point::new(x + 4.0, cy), Point::new(x + 8.0, cy)),
                    Stroke::default().with_color(Color::WHITE).with_width(1.5),
                );
                frame.fill_rectangle(Point::new(12.0, 12.0), Size::new(56.0, 22.0), rgba(14, 15, 18, 0.78));
                frame.fill_text(Text {
                    content: "BEFORE".into(),
                    position: Point::new(18.0, 17.0),
                    color: Color::WHITE,
                    size: 10.5.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
                frame.fill_rectangle(
                    Point::new((w - 64.0).max(12.0), 12.0),
                    Size::new(52.0, 22.0),
                    rgba(14, 15, 18, 0.78),
                );
                frame.fill_text(Text {
                    content: "AFTER".into(),
                    position: Point::new((w - 57.0).max(16.0), 17.0),
                    color: Color::WHITE,
                    size: 10.5.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }
            StageOverlayMode::Crop { rect, .. } => {
                let x0 = rect[0].clamp(0.0, 0.92) * w;
                let y0 = rect[1].clamp(0.0, 0.92) * h;
                let x1 = rect[2].clamp(rect[0] + 0.08, 1.0) * w;
                let y1 = rect[3].clamp(rect[1] + 0.08, 1.0) * h;
                let cw = (x1 - x0).max(1.0);
                let ch = (y1 - y0).max(1.0);

                let dim = rgba(0, 0, 0, 0.56);
                frame.fill_rectangle(Point::new(0.0, 0.0), Size::new(w, y0), dim);
                frame.fill_rectangle(Point::new(0.0, y1), Size::new(w, (h - y1).max(0.0)), dim);
                frame.fill_rectangle(Point::new(0.0, y0), Size::new(x0, ch), dim);
                frame.fill_rectangle(Point::new(x1, y0), Size::new((w - x1).max(0.0), ch), dim);

                let third_stroke = Stroke::default()
                    .with_color(rgba(255, 255, 255, 0.42))
                    .with_width(1.0);
                for i in 1..3 {
                    let gx = x0 + cw * (i as f32 / 3.0);
                    let gy = y0 + ch * (i as f32 / 3.0);
                    frame.stroke(&Path::line(Point::new(gx, y0), Point::new(gx, y1)), third_stroke);
                    frame.stroke(&Path::line(Point::new(x0, gy), Point::new(x1, gy)), third_stroke);
                }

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
                // Edge midpoint bars
                frame.fill_rectangle(Point::new(x0 + cw * 0.5 - 12.0, y0 - 2.0), Size::new(24.0, 4.0), Color::WHITE);
                frame.fill_rectangle(Point::new(x0 + cw * 0.5 - 12.0, y1 - 2.0), Size::new(24.0, 4.0), Color::WHITE);
                frame.fill_rectangle(Point::new(x0 - 2.0, y0 + ch * 0.5 - 12.0), Size::new(4.0, 24.0), Color::WHITE);
                frame.fill_rectangle(Point::new(x1 - 2.0, y0 + ch * 0.5 - 12.0), Size::new(4.0, 24.0), Color::WHITE);

                let lbl = format!("{:.0}% × {:.0}%", (rect[2] - rect[0]) * 100.0, (rect[3] - rect[1]) * 100.0);
                frame.fill_rectangle(
                    Point::new(x0 + 8.0, (y0 + 8.0).min(h - 26.0)),
                    Size::new(92.0, 20.0),
                    rgba(14, 15, 18, 0.84),
                );
                frame.fill_text(Text {
                    content: lbl,
                    position: Point::new(x0 + 14.0, (y0 + 12.0).min(h - 22.0)),
                    color: Color::WHITE,
                    size: 10.5.into(),
                    font: FONT_MONO,
                    ..Default::default()
                });
            }
            StageOverlayMode::FocusPoint { fx, fy } => {
                let cx = fx.clamp(0.02, 0.98) * w;
                let cy = fy.clamp(0.02, 0.98) * h;
                let center = Point::new(cx, cy);
                let accent = hex(0x7EB2FF);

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
            StageOverlayMode::Mask {
                tool,
                linear,
                radial,
                strokes,
                show_overlay,
            } => {
                let rubylith = rgba(224, 48, 48, 0.32);
                match tool {
                    MaskToolKind::Linear => {
                        if let Some([sx, sy, ex, ey]) = *linear {
                            let p0 = Point::new(sx * w, sy * h);
                            let p1 = Point::new(ex * w, ey * h);
                            if *show_overlay {
                                // Fill angled half-plane on the `p0` start side of the gradient line
                                let vx = p1.x - p0.x;
                                let vy = p1.y - p0.y;
                                let len = vx.hypot(vy).max(1.0);
                                let nx = -vy / len;
                                let ny = vx / len;
                                let back_x = -vx / len;
                                let back_y = -vy / len;
                                let diag = w.hypot(h) * 2.0;
                                let a = Point::new(p0.x + nx * diag, p0.y + ny * diag);
                                let b = Point::new(p0.x - nx * diag, p0.y - ny * diag);
                                let c = Point::new(b.x + back_x * diag, b.y + back_y * diag);
                                let d = Point::new(a.x + back_x * diag, a.y + back_y * diag);
                                let poly = Path::new(|pb| {
                                    pb.move_to(a);
                                    pb.line_to(b);
                                    pb.line_to(c);
                                    pb.line_to(d);
                                    pb.close();
                                });
                                frame.fill(&poly, rubylith);
                            }
                            frame.stroke(
                                &Path::line(p0, p1),
                                Stroke::default().with_color(Color::WHITE).with_width(2.0),
                            );
                            frame.fill(&Path::circle(p0, 5.5), hex(0xF87171));
                            frame.stroke(&Path::circle(p0, 5.5), Stroke::default().with_color(Color::WHITE).with_width(1.5));
                            frame.fill(&Path::circle(p1, 5.5), hex(0x7EB2FF));
                            frame.stroke(&Path::circle(p1, 5.5), Stroke::default().with_color(Color::WHITE).with_width(1.5));
                        }
                    }
                    MaskToolKind::Radial => {
                        if let Some([cx, cy, rx, ry, _feather]) = *radial {
                            let c = Point::new(cx * w, cy * h);
                            let rx_px = (rx * w).max(12.0);
                            let ry_px = (ry * h).max(12.0);
                            let ellipse = Path::new(|pb| {
                                let steps = 40usize;
                                for step in 0..steps {
                                    let theta = (step as f32 / steps as f32) * std::f32::consts::TAU;
                                    let pt = Point::new(c.x + rx_px * theta.cos(), c.y + ry_px * theta.sin());
                                    if step == 0 {
                                        pb.move_to(pt);
                                    } else {
                                        pb.line_to(pt);
                                    }
                                }
                                pb.close();
                            });
                            if *show_overlay {
                                frame.fill(&ellipse, rubylith);
                            }
                            frame.stroke(
                                &ellipse,
                                Stroke::default().with_color(Color::WHITE).with_width(1.8),
                            );
                            frame.fill(&Path::circle(c, 4.5), Color::WHITE);
                        }
                    }
                    MaskToolKind::Brush => {
                        for path_pts in strokes {
                            if path_pts.is_empty() {
                                continue;
                            }
                            for pt in path_pts {
                                let c = Point::new(pt[0] * w, pt[1] * h);
                                if *show_overlay {
                                    frame.fill(&Path::circle(c, 16.0), rubylith);
                                }
                                frame.stroke(
                                    &Path::circle(c, 16.0),
                                    Stroke::default().with_color(rgba(255, 255, 255, 0.65)).with_width(1.0),
                                );
                            }
                        }
                    }
                    MaskToolKind::Luminance
                    | MaskToolKind::Color
                    | MaskToolKind::Subject
                    | MaskToolKind::Sky
                    | MaskToolKind::Background => {
                        if *show_overlay {
                            frame.stroke(
                                &Path::rectangle(
                                    Point::new(8.0, 8.0),
                                    Size::new((w - 16.0).max(4.0), (h - 16.0).max(4.0)),
                                ),
                                Stroke::default()
                                    .with_color(rgba(248, 113, 113, 0.72))
                                    .with_width(2.0),
                            );
                        }
                    }
                }
            }
            StageOverlayMode::Heal { spots, active_idx } => {
                for (i, &[nx, ny, radius]) in spots.iter().enumerate() {
                    let c = Point::new(nx * w, ny * h);
                    let r_px = (radius * w.max(h)).clamp(8.0, 64.0);
                    let active = *active_idx == Some(i);
                    let stroke_col = if active { hex(0x7EB2FF) } else { rgba(255, 255, 255, 0.9) };
                    frame.fill(&Path::circle(c, r_px), rgba(126, 178, 255, 0.14));
                    frame.stroke(
                        &Path::circle(c, r_px),
                        Stroke::default().with_color(stroke_col).with_width(if active { 2.2 } else { 1.5 }),
                    );
                }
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
