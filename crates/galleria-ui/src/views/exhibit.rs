//! Exhibit Room — 1:1 with Screenshot 3 & `svelte_lite.mp4` (`01:46–01:55`).
//! Features photo-adaptive radial museum spotlight backdrop (`gallery_wall_canvas`),
//! 3 lighting moods (`Daylight`, `Warm Spot`, `Obsidian`), all 5 top-right pills
//! (`Wall Sync`, `Monograph`, `Auto Walk`, `Edit`, `Frame`), and clean museum placard.

use std::path::Path;

use galleria_core::ExhibitionMood;
use iced::border::Radius;
use iced::widget::{button, column, container, image, row, stack, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Shadow, Vector};

use crate::icons::{self, icon};
use crate::state::{AppState, Message};
use crate::theme::{hex, rgba, FONT_DISPLAY_SEMIBOLD, FONT_MONO, FONT_UI_MEDIUM};
use crate::widgets::gallery_wall::gallery_wall_canvas;

pub fn view(app: &AppState) -> Element<'_, Message> {
    let mood = app.exhibit_mood;
    let is_dark_wall = mood != ExhibitionMood::Daylight;

    let (mat_bg, ink_primary, ink_muted, pill_bg, pill_border, pill_active_bg) = match mood {
        ExhibitionMood::Daylight => (
            hex(0xFAF8F4),
            hex(0x1C1917),
            hex(0x78716C),
            rgba(255, 255, 255, 0.88),
            rgba(28, 25, 23, 0.12),
            rgba(218, 227, 238, 0.96),
        ),
        ExhibitionMood::WarmSpot => (
            hex(0xF6F2EA),
            hex(0xF5EFE6),
            hex(0xB8A996),
            rgba(38, 33, 28, 0.86),
            rgba(255, 235, 200, 0.16),
            rgba(180, 130, 70, 0.34),
        ),
        ExhibitionMood::Obsidian => (
            hex(0xF4F4F6),
            hex(0xF3F4F6),
            hex(0x9CA3AF),
            rgba(24, 26, 32, 0.88),
            rgba(255, 255, 255, 0.14),
            rgba(126, 178, 255, 0.28),
        ),
    };

    let exhibit_pill = move |active: bool| {
        move |_theme: &iced::Theme, status: button::Status| {
            let bg = if active {
                pill_active_bg
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                if is_dark_wall {
                    rgba(255, 255, 255, 0.16)
                } else {
                    Color::WHITE
                }
            } else {
                pill_bg
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: ink_primary,
                border: Border {
                    color: if active {
                        Color::from_rgba(ink_primary.r, ink_primary.g, ink_primary.b, 0.36)
                    } else {
                        pill_border
                    },
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                ..Default::default()
            }
        }
    };

    let photo = app.photos.get(app.exhibit_index);
    let photo_id = photo.map(|p| p.id).unwrap_or_default();

    // ── Top Bar (3 Moods Left + 5 Studio Pills Right) ─────────────────────────
    let moods_left = row![
        button(
            row![
                icon(icons::SUN, 13.0, ink_primary),
                text("Daylight").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(exhibit_pill(mood == ExhibitionMood::Daylight))
        .on_press(Message::SetExhibitMood(ExhibitionMood::Daylight)),
        button(
            row![
                icon(icons::LAMP, 13.0, ink_primary),
                text("Warm Spot").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(exhibit_pill(mood == ExhibitionMood::WarmSpot))
        .on_press(Message::SetExhibitMood(ExhibitionMood::WarmSpot)),
        button(
            row![
                icon(icons::MOON, 13.0, ink_primary),
                text("Obsidian").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(exhibit_pill(mood == ExhibitionMood::Obsidian))
        .on_press(Message::SetExhibitMood(ExhibitionMood::Obsidian)),
    ]
    .spacing(8);

    let actions_right = row![
        button(
            row![
                icon(icons::SPARKLES, 12.0, ink_primary),
                text("Wall Sync").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 13]))
        .style(exhibit_pill(app.exhibit_wall_sync))
        .on_press(Message::ToggleExhibitWallSync),
        button(
            row![
                icon(icons::BOOK_OPEN, 12.0, ink_primary),
                text("Monograph").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 13]))
        .style(exhibit_pill(false))
        .on_press(Message::ExportExhibitMonograph),
        button(
            row![
                icon(
                    if app.auto_walk {
                        icons::PAUSE
                    } else {
                        icons::PLAY
                    },
                    12.0,
                    ink_primary,
                ),
                text(if app.auto_walk { "Walking" } else { "Auto Walk" })
                    .font(FONT_UI_MEDIUM)
                    .size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 13]))
        .style(exhibit_pill(app.auto_walk))
        .on_press(Message::ToggleAutoWalk),
        button(
            row![
                icon(icons::SLIDERS, 12.0, ink_primary),
                text("Edit").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 13]))
        .style(exhibit_pill(false))
        .on_press(Message::OpenInDarkroom(photo_id)),
        button(
            row![
                icon(icons::FRAME, 12.0, ink_primary),
                text("Frame").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 13]))
        .style(exhibit_pill(false))
        .on_press(Message::OpenInFrame(photo_id)),
    ]
    .spacing(8);

    let top_bar = row![moods_left, Space::new().width(Length::Fill), actions_right]
        .align_y(Alignment::Center);

    // ── Center Museum Frame + Gallery Placard ─────────────────────────────────
    let art_frame: Element<'_, Message> = if let Some(p) = photo {
        let img_el: Element<'_, Message> = if let Some(h) = app.thumb_handles.get(&p.id) {
            image(h.clone())
                .width(Length::Fixed(640.0))
                .height(Length::Fixed(430.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(text(&p.filename).color(ink_muted))
                .width(Length::Fixed(640.0))
                .height(Length::Fixed(430.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into()
        };
        container(img_el)
            .padding(28)
            .style(move |_| container::Style {
                background: Some(Background::Color(mat_bg)),
                border: Border {
                    color: rgba(0, 0, 0, if is_dark_wall { 0.40 } else { 0.06 }),
                    width: 1.0,
                    radius: Radius::from(4.0),
                },
                shadow: Shadow {
                    color: rgba(0, 0, 0, if is_dark_wall { 0.62 } else { 0.16 }),
                    offset: Vector::new(0.0, 22.0),
                    blur_radius: 48.0,
                },
                ..Default::default()
            })
            .into()
    } else {
        container(text("No plates in exhibition").color(ink_muted)).into()
    };

    let placard = if let Some(p) = photo {
        let stem = Path::new(&p.filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&p.filename)
            .replace('-', " ");
        let mut exif_parts = Vec::new();
        if let Some(ref cam) = p.camera {
            if !cam.trim().is_empty() {
                exif_parts.push(cam.trim().to_string());
            }
        }
        if let Some(ref lens) = p.lens {
            if !lens.trim().is_empty() {
                exif_parts.push(lens.trim().to_string());
            }
        } else if let Some(mm) = p.focal_mm {
            exif_parts.push(format!("{mm:.0}mm"));
        }
        if let Some(ap) = p.aperture {
            exif_parts.push(format!("f/{ap:.1}"));
        }
        if let Some(ref sh) = p.shutter {
            if !sh.trim().is_empty() {
                exif_parts.push(sh.trim().to_string());
            }
        }
        if let Some(iso) = p.iso {
            exif_parts.push(format!("ISO {iso}"));
        }
        let exif_line = exif_parts.join(" · ");
        let mut placard_col = column![
            text(format!(
                "PLATE {:02}  /  {}",
                app.exhibit_index + 1,
                app.photos.len()
            ))
            .font(FONT_MONO)
            .size(10)
            .color(ink_muted),
            text(stem)
                .font(FONT_DISPLAY_SEMIBOLD)
                .size(28)
                .color(ink_primary),
            container(Space::new().width(Length::Fixed(240.0)).height(1)).style(move |_| {
                container::Style {
                    background: Some(Background::Color(pill_border)),
                    ..Default::default()
                }
            }),
            text(format!(
                "{} · {}",
                p.folder_rel,
                p.captured.as_deref().unwrap_or(&p.imported)
            ))
            .font(FONT_MONO)
            .size(11)
            .color(ink_muted),
        ]
        .spacing(12)
        .width(Length::Fixed(280.0));
        if !exif_line.is_empty() {
            placard_col = placard_col.push(
                text(exif_line)
                    .font(FONT_MONO)
                    .size(10)
                    .color(ink_muted),
            );
        }
        placard_col = placard_col.push(
            text(format!("{} × {} px", p.width, p.height))
                .font(FONT_MONO)
                .size(10)
                .color(ink_muted),
        );
        placard_col
    } else {
        column![].width(Length::Fixed(280.0))
    };

    let nav_left = button(icon(icons::CHEVRON_LEFT, 16.0, ink_primary))
        .padding(11)
        .style(exhibit_pill(false))
        .on_press(Message::ExhibitStep(-1));

    let nav_right = button(icon(icons::CHEVRON_RIGHT, 16.0, ink_primary))
        .padding(11)
        .style(exhibit_pill(false))
        .on_press(Message::ExhibitStep(1));

    let center_stage = row![
        nav_left,
        Space::new().width(Length::Fill),
        art_frame,
        Space::new().width(Length::Fixed(42.0)),
        placard,
        Space::new().width(Length::Fill),
        nav_right,
    ]
    .align_y(Alignment::Center)
    .height(Length::Fill);

    // ── Bottom Dot Pagination Strip (sliding window centered on active plate) ─
    let mut dots = row![].spacing(6).align_y(Alignment::Center);
    let total = app.photos.len();
    let max_dots = 14usize;
    let start = if total <= max_dots {
        0
    } else {
        app.exhibit_index
            .saturating_sub(max_dots / 2)
            .min(total - max_dots)
    };
    let end = (start + max_dots).min(total);
    if start > 0 {
        dots = dots.push(
            text(format!("+{start}"))
                .font(FONT_MONO)
                .size(10)
                .color(ink_muted),
        );
    }
    for i in start..end {
        let active = i == app.exhibit_index;
        dots = dots.push(
            button(
                container(Space::new().width(if active { 24 } else { 7 }).height(7)).style(
                    move |_| container::Style {
                        background: Some(Background::Color(if active {
                            hex(0xB46B2A)
                        } else {
                            Color::from_rgba(ink_muted.r, ink_muted.g, ink_muted.b, 0.45)
                        })),
                        border: Border {
                            radius: Radius::from(999.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                ),
            )
            .padding(0)
            .style(|_, _| button::Style {
                background: None,
                ..Default::default()
            })
            .on_press(Message::ExhibitJump(i)),
        );
    }
    if end < total {
        dots = dots.push(
            text(format!("+{}", total - end))
                .font(FONT_MONO)
                .size(10)
                .color(ink_muted),
        );
    }

    let foreground = container(
        column![
            top_bar,
            center_stage,
            container(dots)
                .width(Length::Fill)
                .align_x(Alignment::Center)
                .padding(Padding {
                    top: 0.0,
                    right: 0.0,
                    bottom: 72.0,
                    left: 0.0,
                }),
        ]
        .spacing(10)
        .padding(Padding::from([20, 26])),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    let wall_rgb = if app.exhibit_wall_sync {
        app.exhibit_ambient_rgb
    } else {
        [152, 146, 138]
    };

    stack![gallery_wall_canvas(mood, wall_rgb), foreground]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
