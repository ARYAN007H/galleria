//! Darkroom room — dedicated color-managed `.darkroom-surface` powered by LightCraft v0.22.0.
//! Exact 1:1 fidelity with screenshot 5 (`5_a33f30a9.png`) and `PhotoEditor.svelte` / `BasicPanel.svelte`.

use galleria_core::Room;
use iced::border::Radius;
use iced::widget::{
    button, column, container, image, row, scrollable, slider, space, text, Column, Row,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding};

use crate::icons::{self, icon};
use crate::state::{
    ActiveModal, AppState, CompareMode, DarkroomTab, Message, SliderField,
};
use crate::theme::{
    accent_subtle_pill_btn, card_select_btn, ghost_btn, hex, panel_card, pill_btn,
    primary_pill_btn, rgba, studio_slider, surface_box, tab_btn, PaletteTokens, FONT_MONO,
    FONT_UI, FONT_UI_BOLD, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::widgets::histogram::live_histogram;

pub fn view(app: &AppState) -> Element<'_, Message> {
    let t = PaletteTokens::darkroom();
    let top_bar = view_top_bar(app, t);
    let stage = view_stage_and_filmstrip(app, t);
    let inspector = view_inspector(app, t);

    let main_row = row![stage, inspector]
        .spacing(16)
        .padding(Padding {
            top: 4.0,
            right: 16.0,
            bottom: 14.0,
            left: 16.0,
        })
        .height(Length::Fill)
        .width(Length::Fill);

    column![top_bar, main_row]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_top_bar(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let (title, sub) = if let Some(p) = app.active_photo() {
        let folder = if p.folder_rel.is_empty() {
            "Library"
        } else {
            p.folder_rel.as_str()
        };
        (
            p.filename.clone(),
            format!("{folder} · {} × {}", p.width, p.height),
        )
    } else {
        ("Darkroom".to_string(), "No photograph selected".to_string())
    };

    let left = row![
        button(icon(icons::ARROW_LEFT, 16.0, t.text_primary))
            .padding(10)
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::SwitchRoom(Room::Photos)),
        column![
            text(title)
                .font(FONT_UI_BOLD)
                .size(15)
                .color(t.text_primary),
            text(sub).font(FONT_MONO).size(11).color(t.text_muted),
        ]
        .spacing(2),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let stats = app.core.catalog.stats();
    let zoom_label = if (app.darkroom_zoom - 1.0).abs() < 0.05 {
        "Fit".to_string()
    } else {
        format!("{}%", (app.darkroom_zoom * 100.0).round() as i32)
    };

    let cap_div = || {
        container(space().width(1).height(16)).style(move |_| container::Style {
            background: Some(Background::Color(t.border_default)),
            ..Default::default()
        })
    };

    let center_capsule = container(
        row![
            button(
                row![
                    icon(icons::EYE, 14.0, if app.compare_mode == CompareMode::Original { t.accent } else { t.text_secondary }),
                    text("Original").font(FONT_UI_MEDIUM).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 11]))
            .style(move |_, s| tab_btn(t, app.compare_mode == CompareMode::Original, s))
            .on_press(Message::SetCompareMode(CompareMode::Original)),
            button(
                row![
                    icon(icons::SPLIT, 14.0, if app.compare_mode == CompareMode::Split { t.accent } else { t.text_secondary }),
                    text("Split").font(FONT_UI_MEDIUM).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 11]))
            .style(move |_, s| tab_btn(t, app.compare_mode == CompareMode::Split, s))
            .on_press(Message::SetCompareMode(CompareMode::Split)),
            cap_div(),
            button(text("−").font(FONT_MONO).size(13))
                .padding(Padding::from([5, 7]))
                .style(move |_, s| ghost_btn(t, s))
                .on_press(Message::ZoomDelta(-0.25)),
            button(text(zoom_label).font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([5, 8]))
                .style(move |_, s| ghost_btn(t, s))
                .on_press(Message::ZoomReset),
            button(text("+").font(FONT_MONO).size(13))
                .padding(Padding::from([5, 7]))
                .style(move |_, s| ghost_btn(t, s))
                .on_press(Message::ZoomDelta(0.25)),
            cap_div(),
            button(icon(
                icons::UNDO,
                14.0,
                if stats.can_undo { t.text_primary } else { t.text_muted }
            ))
            .padding(Padding::from([6, 8]))
            .style(move |_, s| ghost_btn(t, s))
            .on_press(Message::UndoCatalog),
            button(icon(
                icons::REDO,
                14.0,
                if stats.can_redo { t.text_primary } else { t.text_muted }
            ))
            .padding(Padding::from([6, 8]))
            .style(move |_, s| ghost_btn(t, s))
            .on_press(Message::RedoCatalog),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 8]))
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_elevated)),
        border: Border {
            color: t.border_default,
            width: 1.0,
            radius: Radius::from(999.0),
        },
        ..Default::default()
    });

    let frame_btn = button(
        row![
            icon(icons::FRAME, 14.0, t.text_primary),
            text("Frame").font(FONT_UI_MEDIUM).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 14]))
    .style(move |_, s| pill_btn(t, s))
    .on_press_maybe(app.active_photo_id.map(Message::OpenInFrame));

    let save_btn = button(
        row![
            icon(icons::SAVE, 14.0, t.text_primary),
            text("Save").font(FONT_UI_MEDIUM).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 14]))
    .style(move |_, s| pill_btn(t, s))
    .on_press(Message::SaveDarkroomEdits);

    let export_btn = button(
        row![
            icon(icons::DOWNLOAD, 14.0, t.on_accent),
            text("Export")
                .font(FONT_UI_SEMIBOLD)
                .size(12)
                .color(t.on_accent),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 16]))
    .style(move |_, s| primary_pill_btn(t, s))
    .on_press(Message::OpenModal(Some(ActiveModal::Export)));

    container(
        row![
            left,
            space::horizontal(),
            center_capsule,
            space::horizontal(),
            row![frame_btn, save_btn, export_btn]
                .spacing(8)
                .align_y(Alignment::Center),
        ]
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([12, 18]))
    .width(Length::Fill)
    .into()
}

fn view_stage_and_filmstrip(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let preview_area: Element<'_, Message> = match app.compare_mode {
        CompareMode::Original => {
            if let Some(ref h) = app.darkroom_original {
                column![
                    text("ORIGINAL")
                        .font(FONT_MONO)
                        .size(10)
                        .color(t.text_muted),
                    image(h.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Contain),
                ]
                .spacing(6)
                .align_x(Alignment::Center)
                .into()
            } else {
                text("Rendering original...").color(t.text_muted).into()
            }
        }
        CompareMode::Split => {
            let left_img: Element<'_, Message> = if let Some(ref h) = app.darkroom_original {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Contain)
                    .into()
            } else {
                space::horizontal().into()
            };
            let right_img: Element<'_, Message> = if let Some(ref h) = app.darkroom_preview {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Contain)
                    .into()
            } else {
                space::horizontal().into()
            };
            column![
                row![
                    container(
                        column![
                            text("BEFORE").font(FONT_MONO).size(10).color(t.text_muted),
                            left_img,
                        ]
                        .spacing(6)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill),
                    container(
                        column![
                            text("AFTER · LIGHTCRAFT V0.22").font(FONT_MONO).size(10).color(t.accent),
                            right_img,
                        ]
                        .spacing(6)
                        .align_x(Alignment::Center),
                    )
                    .width(Length::Fill),
                ]
                .spacing(12)
                .height(Length::Fill),
                row![
                    text("Split Balance").font(FONT_MONO).size(10).color(t.text_muted),
                    slider(0.1..=0.9, app.split_ratio, Message::SplitRatioChanged)
                        .step(0.01_f32)
                        .width(Length::Fixed(180.0))
                        .style(move |_, s| studio_slider(t, s)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(8)
            .align_x(Alignment::Center)
            .into()
        }
        CompareMode::Single => {
            if let Some(ref h) = app.darkroom_preview {
                container(
                    image(h.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(ContentFit::Contain),
                )
                .clip(true)
                .style(|_| container::Style {
                    border: Border {
                        radius: Radius::from(14.0),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
            } else {
                text("Select a photograph to develop")
                    .font(FONT_UI)
                    .size(14)
                    .color(t.text_muted)
                    .into()
            }
        }
    };

    let canvas_box = container(preview_area)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(14)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

    // Bottom horizontal filmstrip (exact screenshot 5 bottom rail)
    let mut strip = Row::new().spacing(8).align_y(Alignment::Center);
    for p in app.photos.iter().take(24) {
        let is_cur = app.active_photo_id == Some(p.id);
        let thumb: Element<'_, Message> = if let Some(h) = app.strip_thumbs.get(&p.id) {
            image(h.clone())
                .width(Length::Fixed(64.0))
                .height(Length::Fixed(46.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(text(&p.format).font(FONT_MONO).size(9))
                .width(Length::Fixed(64.0))
                .height(Length::Fixed(46.0))
                .center_x(Length::Fixed(64.0))
                .center_y(Length::Fixed(46.0))
                .style(move |_| surface_box(t, 8.0))
                .into()
        };

        strip = strip.push(
            button(thumb)
                .padding(2)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(if is_cur {
                        t.accent_subtle
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        color: if is_cur { t.accent } else { t.border_subtle },
                        width: if is_cur { 2.0 } else { 1.0 },
                        radius: Radius::from(10.0),
                    },
                    ..Default::default()
                })
                .on_press(Message::OpenInDarkroom(p.id)),
        );
    }

    let filmstrip = scrollable(container(strip).padding(Padding::from([4, 8])))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .height(Length::Fixed(64.0))
        .width(Length::Fill);

    column![canvas_box, filmstrip]
        .spacing(8)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_inspector(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let hist = live_histogram(
        app.darkroom_histogram.as_ref(),
        app.sliders.hdr,
        app.show_shadow_clip,
        app.show_highlight_clip,
        t,
    );

    let tab_specs: &[(DarkroomTab, &'static str)] = &[
        (DarkroomTab::Adjust, icons::SLIDERS),
        (DarkroomTab::Recipes, icons::FILM),
        (DarkroomTab::Crop, icons::CROP),
        (DarkroomTab::Masks, icons::LAYERS),
        (DarkroomTab::Heal, icons::HEAL),
        (DarkroomTab::History, icons::HISTORY),
    ];

    let mut tabs = Row::new().spacing(2).width(Length::Fill);
    for &(tab, svg_ic) in tab_specs {
        let active = app.darkroom_tab == tab;
        let fg = if active { t.accent } else { t.text_muted };
        tabs = tabs.push(
            button(
                column![
                    icon(svg_ic, 14.0, fg),
                    text(tab.label()).font(FONT_UI_MEDIUM).size(10).color(fg),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .padding(Padding::from([7, 4]))
            .width(Length::Fill)
            .style(move |_, s| tab_btn(t, active, s))
            .on_press(Message::SetDarkroomTab(tab)),
        );
    }
    let tabs_bar = container(tabs)
        .padding(4)
        .style(move |_| surface_box(t, 12.0));

    let panel_body: Element<'_, Message> = match app.darkroom_tab {
        DarkroomTab::Adjust => view_adjust_tab(app, t),
        DarkroomTab::Recipes => view_recipes_tab(app, t),
        DarkroomTab::Crop => view_crop_tab(app, t),
        DarkroomTab::Masks => view_masks_tab(app, t),
        DarkroomTab::Heal => view_heal_tab(app, t),
        DarkroomTab::History => view_history_tab(app, t),
    };

    // Sticky footer (`Copy | Paste | Sync | Reset`) matching screenshot 5 1:1
    let footer = container(
        row![
            button(
                row![
                    icon(icons::COPY, 12.0, t.text_primary),
                    text("Copy").font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 10]))
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::CopyEdits),
            button(
                row![
                    icon(
                        icons::PASTE,
                        12.0,
                        if app.copied_sliders.is_some() {
                            t.text_primary
                        } else {
                            t.text_muted
                        }
                    ),
                    text("Paste").font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 10]))
            .style(move |_, s| pill_btn(t, s))
            .on_press_maybe(app.copied_sliders.as_ref().map(|_| Message::PasteEdits)),
            button(
                row![
                    icon(icons::SYNC, 12.0, t.accent),
                    text("Sync").font(FONT_UI_MEDIUM).size(11).color(t.accent),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 10]))
            .style(move |_, s| accent_subtle_pill_btn(t, s))
            .on_press(Message::SyncEditsToLibrary),
            space::horizontal(),
            button(
                row![
                    icon(icons::ROTATE_CCW, 12.0, t.text_muted),
                    text("Reset")
                        .font(FONT_UI_MEDIUM)
                        .size(11)
                        .color(t.text_muted),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 8]))
            .style(move |_, s| ghost_btn(t, s))
            .on_press(Message::ResetAllEdits),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 10.0,
        right: 4.0,
        bottom: 2.0,
        left: 4.0,
    });

    container(
        column![
            hist,
            tabs_bar,
            scrollable(panel_body).height(Length::Fill),
            footer,
        ]
        .spacing(12)
        .height(Length::Fill),
    )
    .padding(14)
    .width(Length::Fixed(332.0))
    .height(Length::Fill)
    .style(move |_| panel_card(t, 20.0))
    .into()
}

fn view_adjust_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let s = &app.sliders;

    // 1. Light & Color collapsible section
    let mut light_col = Column::new().spacing(12);
    let light_hdr = button(
        row![
            text("Light & Color")
                .font(FONT_UI_SEMIBOLD)
                .size(14)
                .color(t.text_primary),
            space::horizontal(),
            text(if app.section_light_open { "▾" } else { "▸" })
                .size(13)
                .color(t.text_muted),
        ]
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 2]))
    .width(Length::Fill)
    .style(move |_, st| ghost_btn(t, st))
    .on_press(Message::ToggleSectionLight);
    light_col = light_col.push(light_hdr);

    if app.section_light_open {
        let mode_row = row![
            container(
                row![
                    button(text("Color").font(FONT_UI_MEDIUM).size(12))
                        .padding(Padding::from([6, 12]))
                        .style(move |_, st| tab_btn(t, !s.bw, st))
                        .on_press(Message::ToggleBw(false)),
                    button(text("B&W").font(FONT_UI_MEDIUM).size(12))
                        .padding(Padding::from([6, 12]))
                        .style(move |_, st| tab_btn(t, s.bw, st))
                        .on_press(Message::ToggleBw(true)),
                ]
                .spacing(2),
            )
            .padding(3)
            .style(move |_| surface_box(t, 10.0)),
            button(text("HDR").font(FONT_UI_SEMIBOLD).size(12))
                .padding(Padding::from([7, 11]))
                .style(move |_, st| {
                    if s.hdr {
                        accent_subtle_pill_btn(t, st)
                    } else {
                        pill_btn(t, st)
                    }
                })
                .on_press(Message::ToggleHdr),
            button(
                row![
                    icon(icons::SPARKLES, 13.0, t.accent),
                    text("Auto").font(FONT_UI_MEDIUM).size(12).color(t.accent),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 11]))
            .style(move |_, st| accent_subtle_pill_btn(t, st))
            .on_press(Message::AutoEnhance),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let wb_row = row![
            text("WHITE BALANCE")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            space::horizontal(),
            button(
                text(format!("{} ▾", s.wb_preset))
                    .font(FONT_UI_MEDIUM)
                    .size(12)
            )
            .padding(Padding::from([5, 11]))
            .style(move |_, st| pill_btn(t, st))
            .on_press(Message::CycleWbPreset),
        ]
        .align_y(Alignment::Center);

        let tone_hdr = row![
            text("TONE").font(FONT_MONO).size(10).color(t.text_muted),
            space::horizontal(),
            button(
                row![
                    icon(icons::ROTATE_CCW, 11.0, t.text_muted),
                    text("Reset")
                        .font(FONT_UI_MEDIUM)
                        .size(11)
                        .color(t.text_muted),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([2, 6]))
            .style(move |_, st| ghost_btn(t, st))
            .on_press(Message::ResetToneSection),
        ]
        .align_y(Alignment::Center);

        light_col = light_col
            .push(mode_row)
            .push(wb_row)
            .push(slider_row(
                "Temp",
                s.temp,
                2000.0..=12000.0,
                50.0,
                format!("{}", s.temp.round() as i32),
                SliderField::Temp,
                t,
            ))
            .push(slider_row(
                "Tint",
                s.tint,
                -100.0..=100.0,
                1.0,
                format!("{}", s.tint.round() as i32),
                SliderField::Tint,
                t,
            ))
            .push(tone_hdr)
            .push(slider_row(
                "Exposure",
                s.exposure,
                -3.0..=3.0,
                0.05,
                format!("{:+.2}", s.exposure),
                SliderField::Exposure,
                t,
            ))
            .push(slider_row(
                "Contrast",
                s.contrast,
                -100.0..=100.0,
                1.0,
                format!("{}", s.contrast.round() as i32),
                SliderField::Contrast,
                t,
            ))
            .push(slider_row(
                "Highlights",
                s.highlights,
                -100.0..=100.0,
                1.0,
                format!("{}", s.highlights.round() as i32),
                SliderField::Highlights,
                t,
            ))
            .push(slider_row(
                "Shadows",
                s.shadows,
                -100.0..=100.0,
                1.0,
                format!("{}", s.shadows.round() as i32),
                SliderField::Shadows,
                t,
            ))
            .push(slider_row(
                "Whites",
                s.whites,
                -100.0..=100.0,
                1.0,
                format!("{}", s.whites.round() as i32),
                SliderField::Whites,
                t,
            ))
            .push(slider_row(
                "Blacks",
                s.blacks,
                -100.0..=100.0,
                1.0,
                format!("{}", s.blacks.round() as i32),
                SliderField::Blacks,
                t,
            ))
            .push(text("PRESENCE").font(FONT_MONO).size(10).color(t.text_muted))
            .push(slider_row(
                "Texture",
                s.texture,
                -100.0..=100.0,
                1.0,
                format!("{}", s.texture.round() as i32),
                SliderField::Texture,
                t,
            ))
            .push(slider_row(
                "Clarity",
                s.clarity,
                -100.0..=100.0,
                1.0,
                format!("{}", s.clarity.round() as i32),
                SliderField::Clarity,
                t,
            ))
            .push(slider_row(
                "Dehaze",
                s.dehaze,
                -100.0..=100.0,
                1.0,
                format!("{}", s.dehaze.round() as i32),
                SliderField::Dehaze,
                t,
            ))
            .push(slider_row(
                "Vibrance",
                s.vibrance,
                -100.0..=100.0,
                1.0,
                format!("{}", s.vibrance.round() as i32),
                SliderField::Vibrance,
                t,
            ))
            .push(slider_row(
                "Saturation",
                s.saturation,
                -100.0..=100.0,
                1.0,
                format!("{}", s.saturation.round() as i32),
                SliderField::Saturation,
                t,
            ));
    }

    let light_card = container(light_col)
        .padding(12)
        .style(move |_| surface_box(t, 14.0));

    // 2. Detail collapsible section
    let mut detail_col = Column::new().spacing(10);
    detail_col = detail_col.push(
        button(
            row![
                text("Detail").font(FONT_UI_SEMIBOLD).size(13).color(t.text_primary),
                space::horizontal(),
                text(if app.section_detail_open { "▾" } else { "▸" })
                    .size(12)
                    .color(t.text_muted),
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([2, 2]))
        .width(Length::Fill)
        .style(move |_, st| ghost_btn(t, st))
        .on_press(Message::ToggleSectionDetail),
    );
    if app.section_detail_open {
        detail_col = detail_col
            .push(slider_row(
                "Sharpening",
                s.sharpening,
                0.0..=150.0,
                1.0,
                format!("{}", s.sharpening.round() as i32),
                SliderField::Sharpening,
                t,
            ))
            .push(slider_row(
                "Noise Red.",
                s.noise_reduction,
                0.0..=100.0,
                1.0,
                format!("{}", s.noise_reduction.round() as i32),
                SliderField::NoiseReduction,
                t,
            ));
    }
    let detail_card = container(detail_col)
        .padding(12)
        .style(move |_| surface_box(t, 14.0));

    // 3. Effects & Film Grain
    let mut fx_col = Column::new().spacing(10);
    fx_col = fx_col.push(
        button(
            row![
                text("Effects & Film Grain")
                    .font(FONT_UI_SEMIBOLD)
                    .size(13)
                    .color(t.text_primary),
                space::horizontal(),
                text(if app.section_effects_open { "▾" } else { "▸" })
                    .size(12)
                    .color(t.text_muted),
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([2, 2]))
        .width(Length::Fill)
        .style(move |_, st| ghost_btn(t, st))
        .on_press(Message::ToggleSectionEffects),
    );
    if app.section_effects_open {
        fx_col = fx_col
            .push(slider_row(
                "Vignette",
                s.vignette,
                -100.0..=100.0,
                1.0,
                format!("{}", s.vignette.round() as i32),
                SliderField::Vignette,
                t,
            ))
            .push(slider_row(
                "Grain",
                s.grain_amount,
                0.0..=100.0,
                1.0,
                format!("{}", s.grain_amount.round() as i32),
                SliderField::GrainAmount,
                t,
            ))
            .push(slider_row(
                "Grain Size",
                s.grain_size,
                0.0..=100.0,
                1.0,
                format!("{}", s.grain_size.round() as i32),
                SliderField::GrainSize,
                t,
            ));
    }
    let fx_card = container(fx_col)
        .padding(12)
        .style(move |_| surface_box(t, 14.0));

    // 4. Optics & Lens Blur
    let mut opt_col = Column::new().spacing(10);
    opt_col = opt_col.push(
        button(
            row![
                text("Optics & Lens Blur")
                    .font(FONT_UI_SEMIBOLD)
                    .size(13)
                    .color(t.text_primary),
                space::horizontal(),
                text(if app.section_optics_open { "▾" } else { "▸" })
                    .size(12)
                    .color(t.text_muted),
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([2, 2]))
        .width(Length::Fill)
        .style(move |_, st| ghost_btn(t, st))
        .on_press(Message::ToggleSectionOptics),
    );
    if app.section_optics_open {
        opt_col = opt_col
            .push(
                button(
                    text(if s.lens_blur_enabled {
                        "AI Subject Bokeh: ON"
                    } else {
                        "AI Subject Bokeh: OFF"
                    })
                    .font(FONT_UI_MEDIUM)
                    .size(12),
                )
                .padding(Padding::from([7, 12]))
                .width(Length::Fill)
                .style(move |_, st| {
                    if s.lens_blur_enabled {
                        accent_subtle_pill_btn(t, st)
                    } else {
                        pill_btn(t, st)
                    }
                })
                .on_press(Message::ToggleLensBlur),
            )
            .push(slider_row(
                "Blur Amount",
                s.lens_blur_amount,
                0.0..=100.0,
                1.0,
                format!("{}", s.lens_blur_amount.round() as i32),
                SliderField::LensBlurAmount,
                t,
            ));
    }
    let opt_card = container(opt_col)
        .padding(12)
        .style(move |_| surface_box(t, 14.0));

    column![light_card, detail_card, fx_card, opt_card]
        .spacing(10)
        .padding(Padding {
            top: 0.0,
            right: 14.0,
            bottom: 6.0,
            left: 2.0,
        })
        .into()
}

fn view_recipes_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let strength_bar = container(
        column![
            row![
                text("RECIPE STRENGTH")
                    .font(FONT_MONO)
                    .size(10)
                    .color(t.text_muted),
                space::horizontal(),
                text(format!("{}%", app.sliders.recipe_strength.round() as i32))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.accent),
            ],
            slider(
                0.0..=100.0,
                app.sliders.recipe_strength,
                Message::RecipeStrengthChanged
            )
            .step(1.0_f32)
            .style(move |_, s| studio_slider(t, s)),
        ]
        .spacing(6),
    )
    .padding(10)
    .style(move |_| surface_box(t, 12.0));

    let mut grid = Column::new().spacing(8);
    for pair in app.film_recipes.chunks(2) {
        let mut r = Row::new().spacing(8);
        for rec in pair {
            let active = app.sliders.active_recipe_id.as_deref() == Some(rec.id);
            let sw0 = hex(rec.swatch[0]);
            let sw1 = hex(rec.swatch[1]);
            let sw2 = hex(rec.swatch[2]);
            let dots = row![
                swatch_dot(sw0),
                swatch_dot(sw1),
                swatch_dot(sw2),
                space::horizontal(),
                text(rec.stock_code)
                    .font(FONT_MONO)
                    .size(10)
                    .color(t.text_muted),
            ]
            .spacing(4)
            .align_y(Alignment::Center);

            let card = button(
                column![
                    dots,
                    text(rec.name)
                        .font(FONT_UI_SEMIBOLD)
                        .size(12)
                        .color(t.text_primary),
                ]
                .spacing(6),
            )
            .padding(10)
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, active, 12.0, s))
            .on_press(Message::ApplyFilmRecipe(rec.id.to_string()));
            r = r.push(card);
        }
        grid = grid.push(r);
    }

    column![strength_bar, grid]
        .spacing(10)
        .padding(Padding {
            top: 0.0,
            right: 14.0,
            bottom: 6.0,
            left: 2.0,
        })
        .into()
}

fn view_crop_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let aspects = ["Original", "4:5", "1:1", "3:2", "16:9"];
    let mut chips = Row::new().spacing(6);
    for a in aspects {
        let active = app.sliders.crop_aspect == a;
        chips = chips.push(
            button(text(a).font(FONT_MONO).size(11))
                .padding(Padding::from([6, 8]))
                .width(Length::Fill)
                .style(move |_, s| card_select_btn(t, active, 8.0, s))
                .on_press(Message::SetCropAspect(a.to_string())),
        );
    }

    let geom = container(
        column![
            text("ASPECT RATIO")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            chips,
            slider_row(
                "Straighten",
                app.sliders.straighten,
                -45.0..=45.0,
                0.5,
                format!("{:.1}°", app.sliders.straighten),
                SliderField::Straighten,
                t,
            ),
            row![
                button(text("↺ −90°").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([7, 10]))
                    .width(Length::Fill)
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::Rotate90(-90)),
                button(text("↻ +90°").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([7, 10]))
                    .width(Length::Fill)
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::Rotate90(90)),
            ]
            .spacing(8),
            row![
                button(
                    text(if app.sliders.flip_h { "Flip H ✓" } else { "Flip H" })
                        .font(FONT_UI_MEDIUM)
                        .size(12)
                )
                .padding(Padding::from([7, 10]))
                .width(Length::Fill)
                .style(move |_, s| tab_btn(t, app.sliders.flip_h, s))
                .on_press(Message::FlipH),
                button(
                    text(if app.sliders.flip_v { "Flip V ✓" } else { "Flip V" })
                        .font(FONT_UI_MEDIUM)
                        .size(12)
                )
                .padding(Padding::from([7, 10]))
                .width(Length::Fill)
                .style(move |_, s| tab_btn(t, app.sliders.flip_v, s))
                .on_press(Message::FlipV),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .padding(12)
    .style(move |_| surface_box(t, 14.0));

    geom.into()
}

fn view_masks_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    container(
        column![
            text("LOCAL MASKS & DEPTH")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            text("LightCraft v0.22.0 scene-referred radial, linear, luminance range, and AI subject depth masks.")
                .font(FONT_UI)
                .size(12)
                .color(t.text_secondary),
            button(
                text(if app.sliders.lens_blur_enabled {
                    "Subject Depth Mask Active"
                } else {
                    "Enable Subject Depth Bokeh"
                })
                .font(FONT_UI_MEDIUM)
                .size(12),
            )
            .padding(Padding::from([8, 12]))
            .width(Length::Fill)
            .style(move |_, s| {
                if app.sliders.lens_blur_enabled {
                    accent_subtle_pill_btn(t, s)
                } else {
                    pill_btn(t, s)
                }
            })
            .on_press(Message::ToggleLensBlur),
            slider_row(
                "Depth Blur",
                app.sliders.lens_blur_amount,
                0.0..=100.0,
                1.0,
                format!("{}", app.sliders.lens_blur_amount.round() as i32),
                SliderField::LensBlurAmount,
                t,
            ),
        ]
        .spacing(12),
    )
    .padding(12)
    .style(move |_| surface_box(t, 14.0))
    .into()
}

fn view_heal_tab(_app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    container(
        column![
            text("HEAL & RETOUCH")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            text("Non-destructive LightCraft v0.22.0 dust removal, clone & heal spot layers stay stored inside the op-log develop record and travel with XMP sidecars.")
                .font(FONT_UI)
                .size(12)
                .color(t.text_secondary),
        ]
        .spacing(10),
    )
    .padding(12)
    .style(move |_| surface_box(t, 14.0))
    .into()
}

fn view_history_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let stats = app.core.catalog.stats();
    let variants = app
        .active_photo_id
        .and_then(|id| app.core.catalog.get_photo(id))
        .map(|d| d.versions)
        .unwrap_or_default();

    let mut col = column![
        text("OP-LOG JOURNAL & VARIANTS")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        row![
            button(text("Undo Op").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([7, 12]))
                .width(Length::Fill)
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::UndoCatalog),
            button(text("Redo Op").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([7, 12]))
                .width(Length::Fill)
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::RedoCatalog),
        ]
        .spacing(8),
        button(text("+ Save Virtual Copy").font(FONT_UI_SEMIBOLD).size(12).color(t.accent))
            .padding(Padding::from([8, 12]))
            .width(Length::Fill)
            .style(move |_, s| accent_subtle_pill_btn(t, s))
            .on_press(Message::AddVirtualCopy),
        button(text("Write .XMP Sidecar").font(FONT_UI_MEDIUM).size(12))
            .padding(Padding::from([8, 12]))
            .width(Length::Fill)
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::WriteXmpSidecar),
        text(format!(
            "Journal seq #{} · {} log records",
            stats.journal_seq, stats.log_records
        ))
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted),
    ]
    .spacing(10);

    for v in variants {
        col = col.push(
            container(
                row![
                    text(v.name).font(FONT_UI_MEDIUM).size(12).color(t.text_primary),
                    space::horizontal(),
                    text(v.created_at).font(FONT_MONO).size(10).color(t.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([8, 10]))
            .style(move |_| container::Style {
                background: Some(Background::Color(t.bg_card)),
                border: Border {
                    color: t.border_subtle,
                    width: 1.0,
                    radius: Radius::from(8.0),
                },
                ..Default::default()
            }),
        );
    }

    container(col)
        .padding(12)
        .style(move |_| surface_box(t, 14.0))
        .into()
}

fn slider_row<'a>(
    label: &'static str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    formatted: String,
    field: SliderField,
    t: PaletteTokens,
) -> Element<'a, Message> {
    row![
        text(label)
            .font(FONT_UI)
            .size(12)
            .color(t.text_secondary)
            .width(Length::Fixed(72.0)),
        slider(range, value, move |v| Message::SetSlider(field, v))
            .step(step)
            .width(Length::Fill)
            .style(move |_, s| studio_slider(t, s)),
        container(
            text(formatted)
                .font(FONT_MONO)
                .size(11)
                .color(t.text_primary)
        )
        .width(Length::Fixed(46.0))
        .center_x(Length::Fixed(46.0))
        .padding(Padding::from([3, 4]))
        .style(move |_| container::Style {
            background: Some(Background::Color(hex(0x0F1116))),
            border: Border {
                color: rgba(255, 255, 255, 0.08),
                width: 1.0,
                radius: Radius::from(6.0),
            },
            ..Default::default()
        }),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn swatch_dot<'a>(c: Color) -> Element<'a, Message> {
    container(space().width(10).height(10))
        .style(move |_| container::Style {
            background: Some(Background::Color(c)),
            border: Border {
                color: rgba(255, 255, 255, 0.25),
                width: 1.0,
                radius: Radius::from(999.0),
            },
            ..Default::default()
        })
        .into()
}
