//! Exhibit room — full-bleed ambient museum gallery wall with 3 lighting moods,
//! hanging matted archival frame, museum wall placard, Auto Walk, and windowed pagination dots.
//! Exact 1:1 fidelity with screenshot 3 (`3_351f4785.png`) and `ExhibitionMode.svelte`.

use galleria_core::ExhibitionMood;
use iced::border::Radius;
use iced::widget::{button, column, container, image, row, space, text, Row};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Shadow, Vector};

use crate::icons::{self, icon};
use crate::state::{AppState, Message};
use crate::theme::{hex, rgba, FONT_DISPLAY, FONT_MONO, FONT_UI_MEDIUM};

pub fn view(app: &AppState) -> Element<'_, Message> {
    let (wall_bg, ink_primary, ink_muted, mat_bg, pill_bg, pill_active_bg, pill_border, dot_accent) =
        match app.exhibit_mood {
            ExhibitionMood::Daylight => (
                hex(0xEFEAE0),
                hex(0x1C1917),
                hex(0x78716C),
                hex(0xFAF8F3),
                rgba(255, 255, 255, 0.84),
                rgba(205, 217, 232, 0.72),
                rgba(28, 25, 23, 0.12),
                hex(0xA67C46),
            ),
            ExhibitionMood::WarmSpot => (
                hex(0x141311),
                hex(0xF5EFE6),
                hex(0xA69B8C),
                hex(0xF8F5EE),
                rgba(30, 28, 25, 0.86),
                rgba(212, 163, 89, 0.25),
                rgba(255, 245, 225, 0.14),
                hex(0xD4A359),
            ),
            ExhibitionMood::Obsidian => (
                hex(0x090A0C),
                hex(0xF3F4F6),
                hex(0x8C92A4),
                hex(0x16181F),
                rgba(22, 24, 30, 0.88),
                rgba(126, 178, 255, 0.22),
                rgba(255, 255, 255, 0.12),
                hex(0x7EB2FF),
            ),
        };

    let mood_pill = |mood: ExhibitionMood, label: &'static str, svg_ic: &'static str| {
        let active = app.exhibit_mood == mood;
        button(
            row![
                icon(svg_ic, 14.0, ink_primary),
                text(label)
                    .font(FONT_UI_MEDIUM)
                    .size(12)
                    .color(ink_primary),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([7, 14]))
        .style(move |_, _| button::Style {
            background: Some(Background::Color(if active {
                pill_active_bg
            } else {
                pill_bg
            })),
            text_color: ink_primary,
            border: Border {
                color: if active { dot_accent } else { pill_border },
                width: 1.0,
                radius: Radius::from(999.0),
            },
            ..Default::default()
        })
        .on_press(Message::SetExhibitMood(mood))
    };

    let current = app.photos.get(app.exhibit_index);

    let top_bar = row![
        row![
            mood_pill(ExhibitionMood::Daylight, "Daylight", icons::SUN),
            mood_pill(ExhibitionMood::WarmSpot, "Warm Spot", icons::LAMP),
            mood_pill(ExhibitionMood::Obsidian, "Obsidian", icons::MOON),
        ]
        .spacing(8),
        space::horizontal(),
        row![
            button(
                row![
                    icon(
                        if app.auto_walk { icons::PAUSE } else { icons::PLAY },
                        13.0,
                        ink_primary
                    ),
                    text(if app.auto_walk { "Pause" } else { "Auto Walk" })
                        .font(FONT_UI_MEDIUM)
                        .size(12)
                        .color(ink_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 14]))
            .style(move |_, _| button::Style {
                background: Some(Background::Color(if app.auto_walk {
                    pill_active_bg
                } else {
                    pill_bg
                })),
                text_color: ink_primary,
                border: Border {
                    color: pill_border,
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                ..Default::default()
            })
            .on_press(Message::ToggleAutoWalk),
            button(
                row![
                    icon(icons::SLIDERS, 13.0, ink_primary),
                    text("Edit").font(FONT_UI_MEDIUM).size(12).color(ink_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 14]))
            .style(move |_, _| button::Style {
                background: Some(Background::Color(pill_bg)),
                text_color: ink_primary,
                border: Border {
                    color: pill_border,
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                ..Default::default()
            })
            .on_press_maybe(current.map(|p| Message::OpenInDarkroom(p.id))),
            button(
                row![
                    icon(icons::FRAME, 13.0, ink_primary),
                    text("Frame").font(FONT_UI_MEDIUM).size(12).color(ink_primary),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 14]))
            .style(move |_, _| button::Style {
                background: Some(Background::Color(pill_bg)),
                text_color: ink_primary,
                border: Border {
                    color: pill_border,
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                ..Default::default()
            })
            .on_press_maybe(current.map(|p| Message::OpenInFrame(p.id))),
        ]
        .spacing(8),
    ]
    .padding(Padding::from([16, 24]))
    .align_y(Alignment::Center);

    let center_stage: Element<'_, Message> = if let Some(photo) = current {
        let aspect = if photo.width > 0 && photo.height > 0 {
            (photo.width as f32 / photo.height as f32).clamp(0.55, 2.2)
        } else {
            1.5
        };
        let max_w = 680.0f32;
        let max_h = 460.0f32;
        let (art_w, art_h) = if max_w / aspect <= max_h {
            (max_w, (max_w / aspect).round())
        } else {
            ((max_h * aspect).round(), max_h)
        };

        let art: Element<'_, Message> = if let Some(h) = app.thumb_handles.get(&photo.id) {
            image(h.clone())
                .width(Length::Fixed(art_w))
                .height(Length::Fixed(art_h))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(
                text(&photo.filename)
                    .font(FONT_DISPLAY)
                    .size(22)
                    .color(ink_primary),
            )
            .width(Length::Fixed(art_w))
            .height(Length::Fixed(art_h))
            .center_x(Length::Fixed(art_w))
            .center_y(Length::Fixed(art_h))
            .into()
        };

        let hanging_frame = container(art)
            .padding(36)
            .style(move |_| container::Style {
                background: Some(Background::Color(mat_bg)),
                border: Border {
                    color: rgba(0, 0, 0, 0.06),
                    width: 1.0,
                    radius: Radius::from(3.0),
                },
                shadow: Shadow {
                    color: rgba(0, 0, 0, 0.24),
                    offset: Vector::new(0.0, 22.0),
                    blur_radius: 48.0,
                },
                ..Default::default()
            });

        let plate_label = format!(
            "PLATE {:02}  /  {}",
            app.exhibit_index + 1,
            app.photos.len()
        );
        let date_str = photo
            .captured
            .as_deref()
            .unwrap_or(&photo.imported)
            .get(..10)
            .unwrap_or("2026");
        let folder = if photo.folder_rel.is_empty() {
            "Collection"
        } else {
            photo.folder_rel.as_str()
        };
        let meta_sub = format!("{folder}  ·  {date_str}");
        let gear = photo.camera.as_deref().unwrap_or("");

        let rule = container(space().width(Length::Fill).height(1)).style(move |_| {
            container::Style {
                background: Some(Background::Color(pill_border)),
                ..Default::default()
            }
        });

        let mut placard_col = column![
            text(plate_label)
                .font(FONT_MONO)
                .size(11)
                .color(ink_muted),
            text(&photo.filename)
                .font(FONT_DISPLAY)
                .size(28)
                .color(ink_primary),
            rule,
            text(meta_sub).font(FONT_MONO).size(11).color(ink_muted),
        ]
        .spacing(12)
        .width(Length::Fixed(310.0));

        if !gear.is_empty() {
            placard_col = placard_col.push(
                text(gear).font(FONT_MONO).size(11).color(ink_muted),
            );
        }

        let nav_arrow = |svg_ic: &'static str, delta: i32| {
            button(icon(svg_ic, 16.0, ink_primary))
                .padding(12)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(pill_bg)),
                    text_color: ink_primary,
                    border: Border {
                        color: pill_border,
                        width: 1.0,
                        radius: Radius::from(999.0),
                    },
                    ..Default::default()
                })
                .on_press(Message::ExhibitStep(delta))
        };

        row![
            nav_arrow(icons::CHEVRON_LEFT, -1),
            space::horizontal(),
            hanging_frame,
            space().width(52),
            placard_col,
            space::horizontal(),
            nav_arrow(icons::CHEVRON_RIGHT, 1),
        ]
        .padding(Padding::from([0, 22]))
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        container(
            text("Import photographs to curate an exhibition")
                .font(FONT_DISPLAY)
                .size(22)
                .color(ink_muted),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    };

    // Windowed pagination dots (<= 15 dots + active elongated dash + `+N` overflow)
    let total = app.photos.len();
    let max_dots = 15usize;
    let start = if total <= max_dots {
        0
    } else {
        app.exhibit_index
            .saturating_sub(max_dots / 2)
            .min(total - max_dots)
    };
    let end = (start + max_dots).min(total);
    let mut dots = Row::new().spacing(6).align_y(Alignment::Center);
    for idx in start..end {
        let active = idx == app.exhibit_index;
        let w = if active { 24.0 } else { 6.0 };
        let col = if active { dot_accent } else { rgba(130, 126, 120, 0.45) };
        dots = dots.push(
            button(space().width(w).height(6))
                .padding(0)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(col)),
                    text_color: Color::TRANSPARENT,
                    border: Border {
                        radius: Radius::from(999.0),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .on_press(Message::ExhibitJump(idx)),
        );
    }
    if total > end {
        dots = dots.push(
            text(format!("+{}", total - end))
                .font(FONT_MONO)
                .size(10)
                .color(ink_muted),
        );
    }

    let dots_wrap = container(dots)
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 84.0,
            left: 0.0,
        });

    container(
        column![top_bar, center_stage, dots_wrap]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(wall_bg)),
        ..Default::default()
    })
    .into()
}
