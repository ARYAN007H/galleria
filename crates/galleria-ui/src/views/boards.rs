//! Boards / Storyboards room — 7 layout templates, slot framing, editorial colophon, paper rhythm.
//! Exact 1:1 fidelity with screenshot 1 (`1_799a9e65.png`) and `StoryboardStudio.svelte`.

use galleria_core::StoryboardTemplateId;
use iced::border::Radius;
use iced::widget::{
    button, column, container, image, row, scrollable, slider, space, text, text_input, Column, Row,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Shadow, Vector};

use crate::icons::{self, icon};
use crate::state::{AppState, Message};
use crate::theme::{
    accent_subtle_pill_btn, card_select_btn, panel_card, parse_hex_color, pill_btn, pill_input,
    primary_pill_btn, rgba, studio_slider, surface_box, PaletteTokens, FONT_DISPLAY,
    FONT_DISPLAY_SEMIBOLD, FONT_MONO, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

pub fn view(app: &AppState) -> Element<'_, Message> {
    let t = app.tokens();

    let tray = view_photo_tray(app, t);
    let center = view_board_stage(app, t);
    let inspector = view_inspector(app, t);

    row![tray, center, inspector]
        .spacing(16)
        .padding(Padding {
            top: 12.0,
            right: 16.0,
            bottom: 14.0,
            left: 12.0,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_photo_tray(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let badge = container(
        text(format!("Slot {}", app.board_active_slot + 1))
            .font(FONT_MONO)
            .size(10)
            .color(t.accent),
    )
    .padding(Padding::from([4, 8]))
    .style(move |_| container::Style {
        background: Some(Background::Color(t.accent_subtle)),
        border: Border {
            color: t.accent_border,
            width: 1.0,
            radius: Radius::from(999.0),
        },
        ..Default::default()
    });

    let mut col = Column::new().spacing(10).align_x(Alignment::Center);
    col = col.push(badge);

    for p in app.photos.iter().take(32) {
        let placed = app.board_slot_ids.contains(&Some(p.id));
        let thumb: Element<'_, Message> = if let Some(h) = app.thumb_handles.get(&p.id) {
            image(h.clone())
                .width(Length::Fixed(60.0))
                .height(Length::Fixed(60.0))
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            container(text(&p.format).font(FONT_MONO).size(9))
                .width(Length::Fixed(60.0))
                .height(Length::Fixed(60.0))
                .center_x(Length::Fixed(60.0))
                .center_y(Length::Fixed(60.0))
                .style(move |_| surface_box(t, 12.0))
                .into()
        };

        let card_content = column![
            container(thumb).clip(true).style(|_| container::Style {
                border: Border {
                    radius: Radius::from(12.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
            if placed {
                text("✓ Placed")
                    .font(FONT_MONO)
                    .size(9)
                    .color(t.accent)
            } else {
                text("Add").font(FONT_MONO).size(9).color(t.text_muted)
            },
        ]
        .spacing(3)
        .align_x(Alignment::Center);

        col = col.push(
            button(card_content)
                .padding(4)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(if placed {
                        t.accent_subtle
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: t.text_primary,
                    border: Border {
                        color: if placed { t.accent } else { Color::TRANSPARENT },
                        width: if placed { 1.5 } else { 0.0 },
                        radius: Radius::from(14.0),
                    },
                    ..Default::default()
                })
                .on_press(Message::AssignPhotoToActiveSlot(p.id)),
        );
    }

    container(scrollable(col).height(Length::Fill))
        .width(Length::Fixed(86.0))
        .height(Length::Fill)
        .padding(Padding::from([8, 4]))
        .style(move |_| panel_card(t, 18.0))
        .into()
}

fn view_board_stage(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let meta = app.board_config.template.meta();
    let subtitle = format!(
        "{} · Slot {}/{}",
        meta.name,
        app.board_active_slot + 1,
        meta.slot_count
    );

    let mut actions = Row::new().spacing(8).align_y(Alignment::Center);
    actions = actions.push(
        button(
            row![
                icon(icons::SHUFFLE, 13.0, t.text_primary),
                text("Shuffle").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::ShuffleBoardPhotos),
    );

    if app.board_config.template == StoryboardTemplateId::Carousel4x5 {
        actions = actions.push(
            button(text("3 Slides").font(FONT_UI_MEDIUM).size(12).color(t.accent))
                .padding(Padding::from([8, 14]))
                .style(move |_, s| accent_subtle_pill_btn(t, s))
                .on_press(Message::ExportCarouselSlides),
        );
    }

    actions = actions.push(
        button(
            row![
                icon(icons::DOWNLOAD, 13.0, t.on_accent),
                text("PNG")
                    .font(FONT_UI_SEMIBOLD)
                    .size(12)
                    .color(t.on_accent),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 16]))
        .style(move |_, s| primary_pill_btn(t, s))
        .on_press(Message::ExportBoardPng),
    );

    let top = row![
        text("Boards")
            .font(FONT_DISPLAY_SEMIBOLD)
            .size(22)
            .color(t.text_primary),
        text(subtitle)
            .font(FONT_UI)
            .size(13)
            .color(t.text_muted),
        space::horizontal(),
        actions,
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let paper_bg = parse_hex_color(&app.board_config.paper_color);
    let ink_fg = parse_hex_color(&app.board_config.ink_color);

    let mut sheet_col = Column::new().spacing(10).width(Length::Fill);
    if app.board_config.show_header {
        sheet_col = sheet_col.push(
            row![
                text(&app.board_config.title)
                    .font(FONT_DISPLAY)
                    .size(20)
                    .color(ink_fg),
                space::horizontal(),
                text(&app.board_config.subtitle)
                    .font(FONT_MONO)
                    .size(10)
                    .color(rgba(
                        (ink_fg.r * 255.0) as u8,
                        (ink_fg.g * 255.0) as u8,
                        (ink_fg.b * 255.0) as u8,
                        0.60
                    )),
            ]
            .padding(Padding::from([4, 8]))
            .align_y(Alignment::Center),
        );
    }

    let board_img: Element<'_, Message> = if let Some(ref h) = app.board_preview {
        image(h.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Contain)
            .into()
    } else {
        text("Loading storyboard canvas...")
            .font(FONT_UI)
            .size(13)
            .color(t.text_muted)
            .into()
    };

    sheet_col = sheet_col.push(
        container(board_img)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    );

    let sheet = container(sheet_col)
        .padding(18)
        .max_width(760)
        .max_height(500)
        .style(move |_| container::Style {
            background: Some(Background::Color(paper_bg)),
            border: Border {
                color: rgba(0, 0, 0, 0.08),
                width: 1.0,
                radius: Radius::from(10.0),
            },
            shadow: Shadow {
                color: rgba(20, 16, 14, 0.14),
                offset: Vector::new(0.0, 14.0),
                blur_radius: 32.0,
            },
            ..Default::default()
        });

    // Slot selector strip + hint pill (matches screenshot 1 bottom hint)
    let mut slot_pills = Row::new().spacing(6).align_y(Alignment::Center);
    for idx in 0..meta.slot_count.min(12) {
        let active = app.board_active_slot == idx;
        slot_pills = slot_pills.push(
            button(
                text(format!("{:02}", idx + 1))
                    .font(FONT_MONO)
                    .size(11),
            )
            .padding(Padding::from([4, 9]))
            .style(move |_, s| card_select_btn(t, active, 999.0, s))
            .on_press(Message::SelectBoardSlot(idx)),
        );
    }

    let hint_pill = container(
        text("Click a slot pill to reframe · Click left tray photos to assign")
            .font(FONT_UI)
            .size(11)
            .color(t.text_secondary),
    )
    .padding(Padding::from([6, 14]))
    .style(move |_| surface_box(t, 999.0));

    let stage = container(
        column![sheet, slot_pills, hint_pill]
            .spacing(12)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding {
        top: 8.0,
        right: 16.0,
        bottom: 84.0,
        left: 16.0,
    })
    .center_x(Length::Fill)
    .center_y(Length::Fill);

    column![top, stage]
        .spacing(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_inspector(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut tpls = Column::new().spacing(8);
    for meta in app.board_templates() {
        let active = app.board_config.template == meta.id;
        let badge = format!("{}F", meta.slot_count);
        tpls = tpls.push(
            button(
                row![
                    column![
                        text(meta.name)
                            .font(FONT_UI_SEMIBOLD)
                            .size(12)
                            .color(t.text_primary),
                        text(meta.description)
                            .font(FONT_UI)
                            .size(10)
                            .color(t.text_muted),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    text(badge)
                        .font(FONT_MONO)
                        .size(11)
                        .color(if active { t.accent } else { t.text_muted }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([10, 12]))
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, active, 14.0, s))
            .on_press(Message::SelectBoardTemplate(meta.id)),
        );
    }

    let tf = app
        .board_transforms
        .get(app.board_active_slot)
        .copied()
        .unwrap_or_default();

    let framing_box = container(
        column![
            row![
                text(format!("Slot {} Framing", app.board_active_slot + 1))
                    .font(FONT_UI_SEMIBOLD)
                    .size(12)
                    .color(t.text_primary),
                space::horizontal(),
                button(
                    row![
                        icon(icons::SWAP, 12.0, t.text_primary),
                        text("Swap").font(FONT_UI_MEDIUM).size(11),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([5, 10]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::SwapBoardSlots),
                button(icon(icons::ROTATE_CCW, 12.0, t.text_secondary))
                    .padding(Padding::from([6, 8]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ResetBoardSlotTransform),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            board_slider(
                "Crop Zoom",
                tf.zoom,
                1.0..=2.5,
                0.05,
                format!("{:.2}×", tf.zoom),
                Message::SetBoardSlotZoom,
                t,
            ),
            board_slider(
                "Pan X",
                tf.pan_x,
                -1.0..=1.0,
                0.05,
                format!("{:+.2}", tf.pan_x),
                Message::SetBoardSlotPanX,
                t,
            ),
            board_slider(
                "Pan Y",
                tf.pan_y,
                -1.0..=1.0,
                0.05,
                format!("{:+.2}", tf.pan_y),
                Message::SetBoardSlotPanY,
                t,
            ),
        ]
        .spacing(10),
    )
    .padding(12)
    .style(move |_| surface_box(t, 16.0));

    let papers: &[(&str, &str, &str)] = &[
        ("Archival Cream", "#F5F1E9", "#18181B"),
        ("Gallery White", "#FFFFFF", "#17171A"),
        ("Warm Linen", "#EDE6DA", "#24211E"),
        ("Darkroom Matte", "#121318", "#E5B454"),
    ];
    let mut paper_row = Column::new().spacing(6);
    for pair in papers.chunks(2) {
        let mut pr = Row::new().spacing(6);
        for &(name, bg, ink) in pair {
            let active = app.board_config.paper_color.eq_ignore_ascii_case(bg);
            pr = pr.push(
                button(text(name).font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([6, 8]))
                    .width(Length::Fill)
                    .style(move |_, s| card_select_btn(t, active, 10.0, s))
                    .on_press(Message::SetBoardPaper(bg.into(), ink.into())),
            );
        }
        paper_row = paper_row.push(pr);
    }

    let col = column![
        text("LAYOUT TEMPLATES").font(FONT_MONO).size(10).color(t.text_muted),
        tpls,
        framing_box,
        text("EDITORIAL COLOPHON").font(FONT_MONO).size(10).color(t.text_muted),
        column![
            text("Series Title").font(FONT_UI).size(11).color(t.text_muted),
            text_input("Series Title", &app.board_config.title)
                .on_input(Message::BoardTitleChanged)
                .padding(9)
                .font(FONT_UI)
                .size(12)
                .style(move |_, s| pill_input(t, s)),
        ]
        .spacing(4),
        column![
            text("Subtitle / Edition").font(FONT_UI).size(11).color(t.text_muted),
            text_input("Subtitle / Edition", &app.board_config.subtitle)
                .on_input(Message::BoardSubtitleChanged)
                .padding(9)
                .font(FONT_UI)
                .size(12)
                .style(move |_, s| pill_input(t, s)),
        ]
        .spacing(4),
        row![
            button(
                text(if app.board_config.show_header {
                    "Header ✓"
                } else {
                    "Header"
                })
                .font(FONT_UI_MEDIUM)
                .size(11)
            )
            .padding(Padding::from([6, 10]))
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, app.board_config.show_header, 10.0, s))
            .on_press(Message::ToggleBoardHeader),
            button(
                text(if app.board_config.show_frame_numbers {
                    "Plate Nos ✓"
                } else {
                    "Plate Nos"
                })
                .font(FONT_UI_MEDIUM)
                .size(11)
            )
            .padding(Padding::from([6, 10]))
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, app.board_config.show_frame_numbers, 10.0, s))
            .on_press(Message::ToggleBoardNumbers),
        ]
        .spacing(6),
        text("PAPER & RHYTHM").font(FONT_MONO).size(10).color(t.text_muted),
        paper_row,
        board_slider(
            "Outer Margin",
            app.board_config.margin_pct,
            0.0..=16.0,
            0.5,
            format!("{:.1}%", app.board_config.margin_pct),
            Message::SetBoardMargin,
            t,
        ),
        board_slider(
            "Gutter Gap",
            app.board_config.gap_pct,
            0.0..=8.0,
            0.2,
            format!("{:.1}%", app.board_config.gap_pct),
            Message::SetBoardGap,
            t,
        ),
        board_slider(
            "Photo Corners",
            app.board_config.corner_radius,
            0.0..=28.0,
            1.0,
            format!("{}px", app.board_config.corner_radius.round() as i32),
            Message::SetBoardCornerRadius,
            t,
        ),
    ]
    .spacing(12)
    .padding(Padding::from([0, 4]));

    container(scrollable(col).height(Length::Fill))
        .padding(16)
        .width(Length::Fixed(332.0))
        .height(Length::Fill)
        .style(move |_| panel_card(t, 22.0))
        .into()
}

fn board_slider<'a>(
    label: &'static str,
    val: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    val_text: String,
    on_change: impl Fn(f32) -> Message + 'a,
    t: PaletteTokens,
) -> Element<'a, Message> {
    column![
        row![
            text(label).font(FONT_UI).size(11).color(t.text_secondary),
            space::horizontal(),
            text(val_text).font(FONT_MONO).size(11).color(t.text_primary),
        ],
        slider(range, val, on_change)
            .step(step)
            .style(move |_, s| studio_slider(t, s)),
    ]
    .spacing(4)
    .into()
}
