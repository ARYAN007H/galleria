//! Ambient Photo-Adaptive Exhibition Gallery Wall Canvas.
//! Renders museum wall backdrops with realistic multi-ring radial spotlight halos
//! and subtle photo-adaptive chromatic warmth matching `ExhibitionMode.svelte` 1:1.

use galleria_core::ExhibitionMood;
use iced::mouse::Cursor;
use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::widget::Canvas;
use iced::{Color, Element, Length, Point, Rectangle, Theme};

use crate::state::Message;
use crate::theme::hex;

struct GalleryWallCanvas {
    mood: ExhibitionMood,
    ambient_rgb: [u8; 3],
}

impl canvas::Program<Message> for GalleryWallCanvas {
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
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        let [ar, ag, ab] = self.ambient_rgb;

        match self.mood {
            ExhibitionMood::Daylight => {
                // Warm alabaster museum wall tinted gently by active photograph hue
                let base = Color::from_rgb(
                    (0.92 + (ar as f32 / 255.0 - 0.5) * 0.04).clamp(0.86, 0.96),
                    (0.90 + (ag as f32 / 255.0 - 0.5) * 0.04).clamp(0.84, 0.95),
                    (0.86 + (ab as f32 / 255.0 - 0.5) * 0.05).clamp(0.80, 0.93),
                );
                frame.fill_rectangle(Point::ORIGIN, bounds.size(), base);

                // Soft overhead daylight gallery wash behind framed artwork
                let spot_center = Point::new(w * 0.42, h * 0.46);
                let max_r = w.max(h) * 0.62;
                for step in (1..=14).rev() {
                    let t = step as f32 / 14.0;
                    let alpha = (1.0 - t) * 0.055;
                    frame.fill(
                        &Path::circle(spot_center, max_r * t),
                        Color::from_rgba(1.0, 0.99, 0.96, alpha),
                    );
                }
            }
            ExhibitionMood::WarmSpot => {
                // Deep charcoal gallery wall with dramatic tungsten museum spotlight
                frame.fill_rectangle(Point::ORIGIN, bounds.size(), hex(0x100F0D));
                let spot_center = Point::new(w * 0.40, h * 0.46);
                let max_r = w.max(h) * 0.65;
                for step in (1..=16).rev() {
                    let t = step as f32 / 16.0;
                    let alpha = (1.0 - t).powf(1.5) * 0.095;
                    let cr = (0.36 + ar as f32 / 255.0 * 0.28).min(0.68);
                    let cg = (0.28 + ag as f32 / 255.0 * 0.22).min(0.54);
                    let cb = (0.18 + ab as f32 / 255.0 * 0.16).min(0.38);
                    frame.fill(
                        &Path::circle(spot_center, max_r * t),
                        Color::from_rgba(cr, cg, cb, alpha),
                    );
                }
            }
            ExhibitionMood::Obsidian => {
                // Midnight museum vault with subtle cool sapphire ambient halo
                frame.fill_rectangle(Point::ORIGIN, bounds.size(), hex(0x080A0E));
                let spot_center = Point::new(w * 0.40, h * 0.47);
                let max_r = w.max(h) * 0.58;
                for step in (1..=14).rev() {
                    let t = step as f32 / 14.0;
                    let alpha = (1.0 - t).powf(1.6) * 0.075;
                    let cr = 0.09 + ar as f32 / 255.0 * 0.18;
                    let cg = 0.12 + ag as f32 / 255.0 * 0.20;
                    let cb = 0.22 + ab as f32 / 255.0 * 0.26;
                    frame.fill(
                        &Path::circle(spot_center, max_r * t),
                        Color::from_rgba(cr, cg, cb, alpha),
                    );
                }
            }
        }

        vec![frame.into_geometry()]
    }
}

pub fn gallery_wall_canvas(
    mood: ExhibitionMood,
    ambient_rgb: [u8; 3],
) -> Element<'static, Message> {
    Canvas::new(GalleryWallCanvas { mood, ambient_rgb })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
