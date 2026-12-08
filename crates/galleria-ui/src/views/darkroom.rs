//! Darkroom Room — 1:1 `.darkroom-surface` LightCraft v0.22.0 develop studio.
//! Includes ALL 11 collapsible accordions, interactive Tone Curve canvas, 4 HSL Color Grading
//! Wheels, live-graded Film Recipe thumbnails + 3D LUTs + Soft Proof, interactive Split curtain,
//! 3x3 Crop overlay, Lens Blur Focus Reticle, Masks, Heal, and History/Snapshots/Virtual Copies.

use galleria_core::Room;
use iced::border::Radius;
use iced::mouse::ScrollDelta;
use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, slider, stack, text, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding};

use crate::compositor::{LutPresetId, SoftProofProfileId};
use crate::icons::{self, icon};
use crate::state::{
    ActiveModal, AppState, ColorWheelId, CompareMode, CurveChannel, DarkroomAccordion, DarkroomTab,
    HslChannelMode, Message, SliderField, HSL_BAND_COLORS, HSL_BAND_LABELS,
};
use crate::theme::{
    accent_subtle_pill_btn, card_select_btn, ghost_btn, hex, panel_card, pill_btn,
    primary_pill_btn, rgba, studio_slider, surface_box, tab_btn, PaletteTokens,
    FONT_MONO, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::widgets::color_wheel::color_wheel_canvas;
use crate::widgets::darkroom_stage::{darkroom_stage_overlay, MaskToolKind, StageOverlayMode};
use crate::widgets::histogram::live_histogram;
use crate::widgets::tone_curve::tone_curve_canvas;

pub fn view(app: &AppState) -> Element<'_, Message> {
    let t = app.tokens();
    let photo = app.active_photo();

    // ── Top Bar ───────────────────────────────────────────────────────────────
    let back_btn = button(icon(icons::ARROW_LEFT, 15.0, t.text_primary))
        .padding(Padding::from([8, 10]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::SwitchRoom(Room::Photos));

    let title_meta = if let Some(p) = photo {
        column![
            text(&p.filename)
                .font(FONT_UI_SEMIBOLD)
                .size(14)
                .color(t.text_primary),
            text(format!("{} · {} × {}", p.folder_rel, p.width, p.height))
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
        ]
        .spacing(1)
    } else {
        column![text("Darkroom").font(FONT_UI_SEMIBOLD).size(14)]
    };

    let orig_active = app.compare_mode == CompareMode::Original;
    let split_active = app.compare_mode == CompareMode::Split;
    let zoom_pct = (app.darkroom_zoom * 100.0).round() as u32;
    let zoom_label = if zoom_pct == 100 {
        "Fit".to_string()
    } else {
        format!("{zoom_pct}%")
    };

    let sep = move || {
        container(Space::new().width(1).height(16)).style(move |_| container::Style {
            background: Some(Background::Color(t.border_default)),
            ..Default::default()
        })
    };

    let center_bar = container(
        row![
            button(
                row![
                    icon(
                        icons::EYE,
                        13.0,
                        if orig_active { t.accent } else { t.text_secondary }
                    ),
                    text("Original").font(FONT_UI_MEDIUM).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 11]))
            .style(move |_, s| tab_btn(t, orig_active, s))
            .on_press(Message::SetCompareMode(CompareMode::Original)),
            button(
                row![
                    icon(
                        icons::SPLIT,
                        13.0,
                        if split_active { t.accent } else { t.text_secondary }
                    ),
                    text("Split").font(FONT_UI_MEDIUM).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 11]))
            .style(move |_, s| tab_btn(t, split_active, s))
            .on_press(Message::SetCompareMode(CompareMode::Split)),
            sep(),
            button(
                row![
                    icon(icons::ZOOM_IN, 13.0, t.text_secondary),
                    text(zoom_label).font(FONT_MONO).size(11),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 10]))
            .style(move |_, s| ghost_btn(t, s))
            .on_press(if zoom_pct == 100 {
                Message::ZoomDelta(0.5)
            } else {
                Message::ZoomReset
            }),
            sep(),
            button(icon(icons::UNDO, 13.0, t.text_secondary))
                .padding(Padding::from([6, 8]))
                .style(move |_, s| ghost_btn(t, s))
                .on_press(Message::UndoCatalog),
            button(icon(icons::REDO, 13.0, t.text_secondary))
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
            icon(icons::FRAME, 13.0, t.text_primary),
            text("Frame").font(FONT_UI_MEDIUM).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 13]))
    .style(move |_, s| pill_btn(t, s))
    .on_press(Message::OpenInFrame(
        photo.map(|p| p.id).unwrap_or_default(),
    ));

    let save_btn = button(
        row![
            icon(icons::SAVE, 13.0, t.text_primary),
            text("Save").font(FONT_UI_MEDIUM).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 13]))
    .style(move |_, s| pill_btn(t, s))
    .on_press(Message::SaveDarkroomEdits);

    let export_btn = button(
        row![
            icon(icons::DOWNLOAD, 13.0, t.on_accent),
            text("Export").font(FONT_UI_SEMIBOLD).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 15]))
    .style(move |_, s| primary_pill_btn(t, s))
    .on_press(Message::OpenModal(Some(ActiveModal::Export)));

    let top_bar = row![
        back_btn,
        title_meta,
        Space::new().width(Length::Fill),
        center_bar,
        Space::new().width(Length::Fill),
        frame_btn,
        save_btn,
        export_btn,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // ── Center Stage + Interactive Overlay + Filmstrip ────────────────────────
    let preview_handle = match app.compare_mode {
        CompareMode::Original => app
            .darkroom_original
            .as_ref()
            .or(app.darkroom_preview.as_ref()),
        CompareMode::Split => app
            .darkroom_split_preview
            .as_ref()
            .or(app.darkroom_preview.as_ref()),
        CompareMode::Single => app.darkroom_preview.as_ref(),
    };

    let max_stage_w = 880.0f32;
    let max_stage_h = 560.0f32;
    let (img_nat_w, img_nat_h) = app
        .darkroom_dev_rgba
        .as_ref()
        .or(app.darkroom_orig_rgba.as_ref())
        .map(|b| (b.width.max(1) as f32, b.height.max(1) as f32))
        .unwrap_or((880.0, 560.0));
    let fit_scale = (max_stage_w / img_nat_w).min(max_stage_h / img_nat_h);
    let stage_w = (img_nat_w * fit_scale * app.darkroom_zoom).clamp(160.0, 3200.0);
    let stage_h = (img_nat_h * fit_scale * app.darkroom_zoom).clamp(120.0, 2400.0);

    let crop_aspect_num: Option<f32> = match app.sliders.crop_aspect.as_str() {
        "1:1" => Some(1.0),
        "4:5" => Some(0.8),
        "4:3" => Some(4.0 / 3.0),
        "3:2" => Some(1.5),
        "16:9" => Some(16.0 / 9.0),
        _ => None,
    };

    let stage_img: Element<'_, Message> = if let Some(h) = preview_handle {
        let img = image(h.clone())
            .width(Length::Fixed(stage_w))
            .height(Length::Fixed(stage_h))
            .content_fit(ContentFit::Fill);

        let overlay: Option<Element<'_, Message>> = if app.compare_mode == CompareMode::Split {
            Some(darkroom_stage_overlay(
                StageOverlayMode::Split {
                    pos: app.split_ratio,
                },
                stage_w,
                stage_h,
            ))
        } else if app.focus_picking {
            Some(darkroom_stage_overlay(
                StageOverlayMode::FocusPoint {
                    fx: app.sliders.lens_blur_focus_x,
                    fy: app.sliders.lens_blur_focus_y,
                },
                stage_w,
                stage_h,
            ))
        } else if app.darkroom_tab == DarkroomTab::Crop {
            Some(darkroom_stage_overlay(
                StageOverlayMode::Crop {
                    rect: app.sliders.crop_rect,
                    aspect: crop_aspect_num,
                },
                stage_w,
                stage_h,
            ))
        } else if app.darkroom_tab == DarkroomTab::Masks
            && (app.mask_overlay || !app.sliders.masks.is_empty())
        {
            let active_m = app.sliders.masks.get(app.active_mask_idx);
            let tool = active_m.map(|m| m.shape_kind).unwrap_or(app.active_mask_tool);
            let linear = if tool == MaskToolKind::Linear {
                active_m.map(|m| m.linear)
            } else {
                None
            };
            let radial = if tool == MaskToolKind::Radial {
                active_m.map(|m| m.radial)
            } else {
                None
            };
            let strokes = if tool == MaskToolKind::Brush {
                active_m.map(|m| m.strokes.clone()).unwrap_or_default()
            } else {
                Vec::new()
            };
            Some(darkroom_stage_overlay(
                StageOverlayMode::Mask {
                    tool,
                    linear,
                    radial,
                    strokes,
                    show_overlay: app.mask_overlay,
                },
                stage_w,
                stage_h,
            ))
        } else if app.darkroom_tab == DarkroomTab::Heal
            && (app.heal_active || !app.sliders.spots.is_empty())
        {
            let spots = app
                .sliders
                .spots
                .iter()
                .map(|sp| [sp.x, sp.y, sp.size])
                .collect();
            Some(darkroom_stage_overlay(
                StageOverlayMode::Heal {
                    spots,
                    active_idx: app.active_spot_idx,
                },
                stage_w,
                stage_h,
            ))
        } else {
            None
        };

        let layered: Element<'_, Message> = if let Some(ov) = overlay {
            stack![img, ov]
                .width(Length::Fixed(stage_w))
                .height(Length::Fixed(stage_h))
                .into()
        } else {
            img.into()
        };

        let interactive = mouse_area(layered).on_scroll(|delta| {
            let dy = match delta {
                ScrollDelta::Lines { y, .. } => y * 0.2,
                ScrollDelta::Pixels { y, .. } => (y / 180.0).clamp(-0.5, 0.5),
            };
            Message::ZoomDelta(dy)
        });

        if app.darkroom_zoom > 1.02 {
            scrollable(interactive)
                .direction(scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::new().width(4).scroller_width(4),
                    horizontal: scrollable::Scrollbar::new().width(4).scroller_width(4),
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            interactive.into()
        }
    } else {
        container(text("Loading LightCraft v0.22.0 develop buffer…").color(t.text_muted))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    };

    let mut stage_col = column![container(stage_img)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding(10)]
    .spacing(8)
    .width(Length::Fill)
    .height(Length::Fill);

    // Floating quick crop bar when Crop tab is open (matches svelte_lite.mp4 03:09)
    if app.darkroom_tab == DarkroomTab::Crop {
        let mut crop_bar = row![].spacing(6).align_y(Alignment::Center);
        for asp in ["Original", "1:1", "4:5", "3:2", "16:9"] {
            let active = app.sliders.crop_aspect == asp;
            crop_bar = crop_bar.push(
                button(text(asp).font(FONT_MONO).size(10))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, s| card_select_btn(t, active, 999.0, s))
                    .on_press(Message::SetCropAspect(asp.to_string())),
            );
        }
        crop_bar = crop_bar
            .push(
                button(text("-90°").font(FONT_MONO).size(10))
                    .padding(Padding::from([5, 9]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::Rotate90(-90)),
            )
            .push(
                button(text("+90°").font(FONT_MONO).size(10))
                    .padding(Padding::from([5, 9]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::Rotate90(90)),
            )
            .push(
                button(text("Flip H").font(FONT_UI_MEDIUM).size(10))
                    .padding(Padding::from([5, 9]))
                    .style(move |_, s| card_select_btn(t, app.sliders.flip_h, 999.0, s))
                    .on_press(Message::FlipH),
            )
            .push(
                button(text("Flip V").font(FONT_UI_MEDIUM).size(10))
                    .padding(Padding::from([5, 9]))
                    .style(move |_, s| card_select_btn(t, app.sliders.flip_v, 999.0, s))
                    .on_press(Message::FlipV),
            );
        stage_col = stage_col.push(
            container(
                container(crop_bar)
                    .padding(Padding::from([6, 12]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(t.bg_elevated)),
                        border: Border {
                            color: t.border_default,
                            width: 1.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }),
            )
            .width(Length::Fill)
            .align_x(Alignment::Center),
        );
    }

    // Bottom Filmstrip
    let mut strip_row = row![].spacing(8).align_y(Alignment::Center);
    for p in &app.photos {
        let is_cur = app.active_photo_id == Some(p.id);
        let th: Element<'_, Message> = if let Some(h) = app
            .strip_thumbs
            .get(&p.id)
            .or_else(|| app.thumb_handles.get(&p.id))
        {
            image(h.clone())
                .width(Length::Fixed(72.0))
                .height(Length::Fixed(52.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(Space::new().width(72).height(52))
                .style(move |_| surface_box(t, 8.0))
                .into()
        };
        strip_row = strip_row.push(
            button(
                container(th)
                    .padding(2)
                    .style(move |_| container::Style {
                        border: Border {
                            color: if is_cur { t.accent } else { Color::TRANSPARENT },
                            width: if is_cur { 2.0 } else { 0.0 },
                            radius: Radius::from(10.0),
                        },
                        ..Default::default()
                    }),
            )
            .padding(0)
            .style(|_, _| button::Style {
                background: None,
                ..Default::default()
            })
            .on_press(Message::OpenInDarkroom(p.id)),
        );
    }

    let filmstrip = scrollable(strip_row.padding(Padding::from([4, 4])))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .height(Length::Fixed(68.0));

    stage_col = stage_col.push(filmstrip);

    // ── Right Inspector Panel (348px) ─────────────────────────────────────────
    let sidebar = darkroom_sidebar(app, t);

    let body = row![stage_col, sidebar]
        .spacing(16)
        .height(Length::Fill);

    container(
        column![top_bar, body]
            .spacing(12)
            .padding(Padding::from([14, 18])),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn darkroom_sidebar(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    // 1. Live Histogram Card
    let hist_card = live_histogram(
        app.darkroom_histogram.as_ref(),
        app.sliders.hdr,
        app.show_shadow_clip,
        app.show_highlight_clip,
        t,
    );

    // 2. 6-Tab Icon Navigation Strip
    let mut tab_row = row![].spacing(4);
    for tab in DarkroomTab::ALL {
        let active = app.darkroom_tab == tab;
        let ic = match tab {
            DarkroomTab::Adjust => icons::SLIDERS,
            DarkroomTab::Recipes => icons::FILM,
            DarkroomTab::Crop => icons::CROP,
            DarkroomTab::Masks => icons::LAYERS,
            DarkroomTab::Heal => icons::HEAL,
            DarkroomTab::History => icons::HISTORY,
        };
        tab_row = tab_row.push(
            button(
                column![
                    icon(ic, 14.0, if active { t.accent } else { t.text_muted }),
                    text(tab.label()).font(FONT_UI_MEDIUM).size(9),
                ]
                .spacing(3)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([7, 3]))
            .style(move |_, s| tab_btn(t, active, s))
            .on_press(Message::SetDarkroomTab(tab)),
        );
    }

    let tabs_shell = container(tab_row)
        .padding(4)
        .style(move |_| surface_box(t, 12.0));

    // 3. Tab Body
    let tab_body: Element<'_, Message> = match app.darkroom_tab {
        DarkroomTab::Adjust => tab_adjust_11_accordions(app, t),
        DarkroomTab::Recipes => tab_recipes(app, t),
        DarkroomTab::Crop => tab_crop(app, t),
        DarkroomTab::Masks => tab_masks(app, t),
        DarkroomTab::Heal => tab_heal(app, t),
        DarkroomTab::History => tab_history(app, t),
    };

    // 4. Sticky Footer
    let footer = row![
        button(
            row![
                icon(icons::COPY, 12.0, t.text_primary),
                text("Copy").font(FONT_UI_MEDIUM).size(11),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([7, 10]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::CopyEdits),
        button(
            row![
                icon(icons::PASTE, 12.0, t.text_primary),
                text("Paste").font(FONT_UI_MEDIUM).size(11),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([7, 10]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::PasteEdits),
        button(
            row![
                icon(icons::SYNC, 12.0, t.accent),
                text("Sync").font(FONT_UI_MEDIUM).size(11),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([7, 10]))
        .style(move |_, s| accent_subtle_pill_btn(t, s))
        .on_press(Message::OpenBatchSyncModal),
        Space::new().width(Length::Fill),
        button(
            row![
                icon(icons::ROTATE_CCW, 12.0, t.text_muted),
                text("Reset").font(FONT_UI_MEDIUM).size(11),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([7, 8]))
        .style(move |_, s| ghost_btn(t, s))
        .on_press(Message::ResetAllEdits),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(
        column![
            hist_card,
            tabs_shell,
            scrollable(
                container(tab_body)
                    .width(Length::Fill)
                    .padding(Padding {
                        top: 0.0,
                        right: 10.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
            )
            .height(Length::Fill)
            .width(Length::Fill),
            footer,
        ]
        .spacing(10)
        .padding(12),
    )
    .width(Length::Fixed(352.0))
    .height(Length::Fill)
    .style(move |_| panel_card(t, 18.0))
    .into()
}

// ── ALL 11 COLLAPSIBLE DARKROOM ACCORDIONS ───────────────────────────────────

fn accordion_section<'a>(
    t: PaletteTokens,
    title: &'static str,
    acc: DarkroomAccordion,
    is_open: bool,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    let hdr = button(
        row![
            text(title)
                .font(FONT_UI_SEMIBOLD)
                .size(13)
                .color(t.text_primary),
            Space::new().width(Length::Fill),
            icon(
                if is_open {
                    icons::CHEVRON_DOWN
                } else {
                    icons::CHEVRON_RIGHT
                },
                14.0,
                t.text_muted,
            ),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([9, 12]))
    .style(move |_, s| ghost_btn(t, s))
    .on_press(Message::ToggleAccordion(acc));

    let mut card_col = column![hdr].spacing(0);
    if is_open {
        card_col = card_col.push(container(body).padding(Padding {
            top: 2.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        }));
    }

    container(card_col)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(t.bg_card)),
            border: Border {
                color: t.border_subtle,
                width: 1.0,
                radius: Radius::from(14.0),
            },
            ..Default::default()
        })
        .into()
}

fn tab_adjust_11_accordions(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let s = &app.sliders;

    // 1. Light & Color
    let light_body = column![
        row![
            container(
                row![
                    button(text("Color").font(FONT_UI_MEDIUM).size(11))
                        .padding(Padding::from([5, 11]))
                        .style(move |_, st| tab_btn(t, !s.bw, st))
                        .on_press(Message::ToggleBw(false)),
                    button(text("B&W").font(FONT_UI_MEDIUM).size(11))
                        .padding(Padding::from([5, 11]))
                        .style(move |_, st| tab_btn(t, s.bw, st))
                        .on_press(Message::ToggleBw(true)),
                ]
                .spacing(2),
            )
            .padding(2)
            .style(move |_| surface_box(t, 10.0)),
            button(text("HDR").font(FONT_MONO).size(10))
                .padding(Padding::from([6, 10]))
                .style(move |_, st| card_select_btn(t, s.hdr, 9.0, st))
                .on_press(Message::ToggleHdr),
            Space::new().width(Length::Fill),
            button(
                row![
                    icon(icons::SPARKLES, 12.0, t.accent),
                    text("Auto").font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 11]))
            .style(move |_, st| accent_subtle_pill_btn(t, st))
            .on_press(Message::AutoEnhance),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            text("WHITE BALANCE")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            Space::new().width(Length::Fill),
            button(text(format!("{} ▾", s.wb_preset)).font(FONT_UI_MEDIUM).size(11))
                .padding(Padding::from([4, 10]))
                .style(move |_, st| card_select_btn(t, false, 8.0, st))
                .on_press(Message::CycleWbPreset),
        ]
        .align_y(Alignment::Center),
        dr_slider(t, "Temp", s.temp, 2000.0..=12000.0, 50.0, format!("{:.0}", s.temp), SliderField::Temp),
        dr_slider(t, "Tint", s.tint, -150.0..=150.0, 1.0, format!("{:.0}", s.tint), SliderField::Tint),
        row![
            text("TONE").font(FONT_MONO).size(10).color(t.text_muted),
            Space::new().width(Length::Fill),
            button(text("↺ Reset").font(FONT_UI_MEDIUM).size(10))
                .padding(Padding::from([2, 6]))
                .style(move |_, st| ghost_btn(t, st))
                .on_press(Message::ResetToneSection),
        ]
        .align_y(Alignment::Center),
        dr_slider(t, "Exposure", s.exposure, -4.0..=4.0, 0.05, format!("{:+.2}", s.exposure), SliderField::Exposure),
        dr_slider(t, "Contrast", s.contrast, -100.0..=100.0, 1.0, format!("{:.0}", s.contrast), SliderField::Contrast),
        dr_slider(t, "Highlights", s.highlights, -100.0..=100.0, 1.0, format!("{:.0}", s.highlights), SliderField::Highlights),
        dr_slider(t, "Shadows", s.shadows, -100.0..=100.0, 1.0, format!("{:.0}", s.shadows), SliderField::Shadows),
        dr_slider(t, "Whites", s.whites, -100.0..=100.0, 1.0, format!("{:.0}", s.whites), SliderField::Whites),
        dr_slider(t, "Blacks", s.blacks, -100.0..=100.0, 1.0, format!("{:.0}", s.blacks), SliderField::Blacks),
        text("PRESENCE & COLOR")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        dr_slider(t, "Texture", s.texture, -100.0..=100.0, 1.0, format!("{:.0}", s.texture), SliderField::Texture),
        dr_slider(t, "Clarity", s.clarity, -100.0..=100.0, 1.0, format!("{:.0}", s.clarity), SliderField::Clarity),
        dr_slider(t, "Dehaze", s.dehaze, -100.0..=100.0, 1.0, format!("{:.0}", s.dehaze), SliderField::Dehaze),
        dr_slider(t, "Vibrance", s.vibrance, -100.0..=100.0, 1.0, format!("{:.0}", s.vibrance), SliderField::Vibrance),
        dr_slider(t, "Saturation", s.saturation, -100.0..=100.0, 1.0, format!("{:.0}", s.saturation), SliderField::Saturation),
    ]
    .spacing(8);

    // 2. Tone Curve
    let curve_ch_row = row![
        curve_ch_btn(t, "RGB", CurveChannel::Rgb, app.curve_channel, hex(0xF3F5FA)),
        curve_ch_btn(t, "R", CurveChannel::Red, app.curve_channel, hex(0xF87171)),
        curve_ch_btn(t, "G", CurveChannel::Green, app.curve_channel, hex(0x4ADE80)),
        curve_ch_btn(t, "B", CurveChannel::Blue, app.curve_channel, hex(0x60A5FA)),
        Space::new().width(Length::Fill),
        button(text("Reset").font(FONT_UI_MEDIUM).size(10))
            .padding(Padding::from([3, 7]))
            .style(move |_, st| ghost_btn(t, st))
            .on_press(Message::ResetCurve),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let curve_presets = row![
        button(text("Linear").font(FONT_UI_MEDIUM).size(10))
            .width(Length::Fill)
            .padding(Padding::from([5, 6]))
            .style(move |_, st| card_select_btn(t, false, 8.0, st))
            .on_press(Message::ApplyCurvePreset("linear")),
        button(text("S-Curve").font(FONT_UI_MEDIUM).size(10))
            .width(Length::Fill)
            .padding(Padding::from([5, 6]))
            .style(move |_, st| card_select_btn(t, false, 8.0, st))
            .on_press(Message::ApplyCurvePreset("s_curve")),
        button(text("Matte").font(FONT_UI_MEDIUM).size(10))
            .width(Length::Fill)
            .padding(Padding::from([5, 6]))
            .style(move |_, st| card_select_btn(t, false, 8.0, st))
            .on_press(Message::ApplyCurvePreset("matte")),
        button(text("Punchy").font(FONT_UI_MEDIUM).size(10))
            .width(Length::Fill)
            .padding(Padding::from([5, 6]))
            .style(move |_, st| card_select_btn(t, false, 8.0, st))
            .on_press(Message::ApplyCurvePreset("punchy")),
    ]
    .spacing(5);

    let curve_body = column![
        curve_ch_row,
        container(tone_curve_canvas(
            app.curve_channel,
            s.curve_for(app.curve_channel),
            app.darkroom_histogram.as_ref(),
        ))
        .padding(4)
        .style(move |_| container::Style {
            background: Some(Background::Color(hex(0x0B0C10))),
            border: Border {
                color: t.border_subtle,
                width: 1.0,
                radius: Radius::from(10.0),
            },
            ..Default::default()
        }),
        curve_presets,
        dr_slider(t, "Highlights", s.curve_highlights, -100.0..=100.0, 1.0, format!("{:.0}", s.curve_highlights), SliderField::CurveHighlights),
        dr_slider(t, "Lights", s.curve_lights, -100.0..=100.0, 1.0, format!("{:.0}", s.curve_lights), SliderField::CurveLights),
        dr_slider(t, "Darks", s.curve_darks, -100.0..=100.0, 1.0, format!("{:.0}", s.curve_darks), SliderField::CurveDarks),
        dr_slider(t, "Shadows", s.curve_shadows, -100.0..=100.0, 1.0, format!("{:.0}", s.curve_shadows), SliderField::CurveShadows),
    ]
    .spacing(8);

    // 3. Color Mixer · HSL (or B&W Luminance Mix when Treatment == B&W)
    let hsl_slot = match app.hsl_mode {
        HslChannelMode::Hue => 0,
        HslChannelMode::Sat => 1,
        HslChannelMode::Lum => 2,
    };
    let mut hsl_col = if s.bw {
        column![row![
            text("B&W LUMINANCE MIX")
                .font(FONT_MONO)
                .size(10)
                .color(t.accent),
            Space::new().width(Length::Fill),
            button(text("Reset").font(FONT_UI_MEDIUM).size(10))
                .padding(Padding::from([4, 8]))
                .style(move |_, st| ghost_btn(t, st))
                .on_press(Message::ResetBwMix),
        ]
        .align_y(Alignment::Center)]
        .spacing(7)
    } else {
        column![row![
            button(text("Hue").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([5, 8]))
                .style(move |_, st| tab_btn(t, app.hsl_mode == HslChannelMode::Hue, st))
                .on_press(Message::SetHslMode(HslChannelMode::Hue)),
            button(text("Sat").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([5, 8]))
                .style(move |_, st| tab_btn(t, app.hsl_mode == HslChannelMode::Sat, st))
                .on_press(Message::SetHslMode(HslChannelMode::Sat)),
            button(text("Lum").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([5, 8]))
                .style(move |_, st| tab_btn(t, app.hsl_mode == HslChannelMode::Lum, st))
                .on_press(Message::SetHslMode(HslChannelMode::Lum)),
            button(text("Reset").font(FONT_UI_MEDIUM).size(10))
                .padding(Padding::from([5, 8]))
                .style(move |_, st| ghost_btn(t, st))
                .on_press(Message::ResetHsl),
        ]
        .spacing(4)]
        .spacing(7)
    };

    for i in 0..8usize {
        let dot_col = hex(HSL_BAND_COLORS[i]);
        let val = if s.bw { s.bw_mix[i] } else { s.hsl[i][hsl_slot] };
        hsl_col = hsl_col.push(
            row![
                container(Space::new().width(8).height(8)).style(move |_| container::Style {
                    background: Some(Background::Color(dot_col)),
                    border: Border {
                        radius: Radius::from(999.0),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                text(HSL_BAND_LABELS[i])
                    .font(FONT_UI_MEDIUM)
                    .size(11)
                    .color(t.text_secondary)
                    .width(Length::Fixed(54.0)),
                slider(-100.0..=100.0, val, move |v| {
                    if s.bw {
                        Message::SetBwMixBand(i, v)
                    } else {
                        Message::SetHslBand(i, v)
                    }
                })
                .step(1.0_f32)
                .on_release(Message::CommitDarkroomRender)
                .style(move |_, st| studio_slider(t, st)),
                value_badge(t, format!("{val:.0}")),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    // 4. Point Color
    let mut point_col = column![
        text("TARGET SWATCHES")
            .font(FONT_MONO)
            .size(9)
            .color(t.text_muted),
        row![
            point_swatch_btn(t, "Skin", 24.0, 0xE29E79),
            point_swatch_btn(t, "Sky", 210.0, 0x3B82F6),
            point_swatch_btn(t, "Foliage", 125.0, 0x22C55E),
            point_swatch_btn(t, "Brick", 12.0, 0xC85A3F),
            point_swatch_btn(t, "Gold", 46.0, 0xEAB308),
        ]
        .spacing(5),
    ]
    .spacing(8);

    if s.point_colors.is_empty() {
        point_col = point_col.push(
            text("Click any target swatch above to isolate and shift a narrow color hue.")
                .size(11)
                .color(t.text_muted),
        );
    } else {
        for (idx, pc) in s.point_colors.iter().enumerate() {
            point_col = point_col.push(
                container(
                    column![
                        row![
                            text(&pc.name)
                                .font(FONT_UI_SEMIBOLD)
                                .size(11)
                                .color(t.text_primary),
                            Space::new().width(Length::Fill),
                            button(icon(icons::CLOSE, 11.0, t.text_muted))
                                .padding(3)
                                .style(move |_, st| ghost_btn(t, st))
                                .on_press(Message::RemovePointColor(idx)),
                        ]
                        .align_y(Alignment::Center),
                        raw_slider_row(t, "Hue", pc.hue_shift, -100.0..=100.0, move |v| {
                            Message::SetPointColorShift(idx, 0, v)
                        }),
                        raw_slider_row(t, "Sat", pc.sat_shift, -100.0..=100.0, move |v| {
                            Message::SetPointColorShift(idx, 1, v)
                        }),
                        raw_slider_row(t, "Lum", pc.lum_shift, -100.0..=100.0, move |v| {
                            Message::SetPointColorShift(idx, 2, v)
                        }),
                    ]
                    .spacing(5),
                )
                .padding(8)
                .style(move |_| surface_box(t, 10.0)),
            );
        }
    }

    // 5. Color Grading (4 Interactive Wheels)
    let cg_body = column![
        row![
            wheel_tile(t, "Shadows", ColorWheelId::Shadows, s.cg_shadows),
            wheel_tile(t, "Midtones", ColorWheelId::Midtones, s.cg_midtones),
        ]
        .spacing(8),
        row![
            wheel_tile(t, "Highlights", ColorWheelId::Highlights, s.cg_highlights),
            wheel_tile(t, "Global", ColorWheelId::Global, s.cg_global),
        ]
        .spacing(8),
        dr_slider(t, "Blending", s.cg_blending, 0.0..=100.0, 1.0, format!("{:.0}", s.cg_blending), SliderField::CgBlending),
        dr_slider(t, "Balance", s.cg_balance, -100.0..=100.0, 1.0, format!("{:.0}", s.cg_balance), SliderField::CgBalance),
        button(text("Reset Color Grading").font(FONT_UI_MEDIUM).size(11))
            .width(Length::Fill)
            .padding(Padding::from([6, 10]))
            .style(move |_, st| pill_btn(t, st))
            .on_press(Message::ResetColorGrading),
    ]
    .spacing(8);

    // 6. Lens Blur · Bokeh
    let bokeh_shapes = [
        ("circle", "Circle"),
        ("bubble", "Bubble"),
        ("pentagon", "5-Blade"),
        ("ring", "Ring"),
        ("catseye", "Cat Eye"),
    ];
    let mut bokeh_row = row![].spacing(4);
    for (id, lbl) in bokeh_shapes {
        let active = s.lens_blur_bokeh_shape == id;
        bokeh_row = bokeh_row.push(
            button(text(lbl).font(FONT_UI_MEDIUM).size(10))
                .padding(Padding::from([5, 7]))
                .style(move |_, st| card_select_btn(t, active, 8.0, st))
                .on_press(Message::SetBokehShape(id)),
        );
    }

    let blur_body = column![
        row![
            button(text(if s.lens_blur_enabled { "Lens Blur Active" } else { "Enable Lens Blur" }).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 10]))
                .style(move |_, st| card_select_btn(t, s.lens_blur_enabled, 9.0, st))
                .on_press(Message::ToggleLensBlur),
            button(
                row![
                    icon(icons::CROSSHAIR, 12.0, if app.focus_picking { t.accent } else { t.text_secondary }),
                    text("Focus").font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 10]))
            .style(move |_, st| card_select_btn(t, app.focus_picking, 9.0, st))
            .on_press(Message::ToggleFocusPicking),
            button(text("Depth Map").font(FONT_MONO).size(10))
                .padding(Padding::from([7, 9]))
                .style(move |_, st| card_select_btn(t, app.lens_blur_depth_map, 9.0, st))
                .on_press(Message::ToggleLensBlurDepthMap),
        ]
        .spacing(6),
        dr_slider(t, "Blur", s.lens_blur_amount, 0.0..=100.0, 1.0, format!("{:.0}", s.lens_blur_amount), SliderField::LensBlurAmount),
        dr_slider(t, "Bokeh Boost", s.lens_blur_bokeh_boost, 0.0..=100.0, 1.0, format!("{:.0}", s.lens_blur_bokeh_boost), SliderField::LensBlurBokehBoost),
        dr_slider(t, "Focal Range", s.lens_blur_focal_range, 0.0..=100.0, 1.0, format!("{:.0}", s.lens_blur_focal_range), SliderField::LensBlurFocalRange),
        bokeh_row,
        button(text(if s.lens_blur_ai_focus { "✓ Auto Subject Focus" } else { "Auto Subject Focus" }).font(FONT_UI_MEDIUM).size(11))
            .width(Length::Fill)
            .padding(Padding::from([6, 10]))
            .style(move |_, st| card_select_btn(t, s.lens_blur_ai_focus, 9.0, st))
            .on_press(Message::ToggleLensBlurAiFocus),
    ]
    .spacing(8);

    // 7. Vignette & Film Grain
    let vig_body = column![
        row![
            style_chip(t, "Highlight", "highlightPriority", &s.vignette_style, Message::SetVignetteStyle("highlightPriority")),
            style_chip(t, "Color", "colorPriority", &s.vignette_style, Message::SetVignetteStyle("colorPriority")),
            style_chip(t, "Paint", "paintOverlay", &s.vignette_style, Message::SetVignetteStyle("paintOverlay")),
        ]
        .spacing(5),
        dr_slider(t, "Vignette", s.vignette, -100.0..=100.0, 1.0, format!("{:.0}", s.vignette), SliderField::Vignette),
        dr_slider(t, "Midpoint", s.vignette_midpoint, 0.0..=100.0, 1.0, format!("{:.0}", s.vignette_midpoint), SliderField::VignetteMidpoint),
        dr_slider(t, "Roundness", s.vignette_roundness, -100.0..=100.0, 1.0, format!("{:.0}", s.vignette_roundness), SliderField::VignetteRoundness),
        dr_slider(t, "Feather", s.vignette_feather, 0.0..=100.0, 1.0, format!("{:.0}", s.vignette_feather), SliderField::VignetteFeather),
        dr_slider(t, "Highlights", s.vignette_highlights, 0.0..=100.0, 1.0, format!("{:.0}", s.vignette_highlights), SliderField::VignetteHighlights),
        row![
            text("FILM GRAIN · V4").font(FONT_MONO).size(10).color(t.text_muted),
            Space::new().width(Length::Fill),
            button(text(format!("Seed #{}", s.grain_seed)).font(FONT_MONO).size(10))
                .padding(Padding::from([3, 8]))
                .style(move |_, st| pill_btn(t, st))
                .on_press(Message::RandomizeGrainSeed),
        ]
        .align_y(Alignment::Center),
        dr_slider(t, "Grain", s.grain_amount, 0.0..=100.0, 1.0, format!("{:.0}", s.grain_amount), SliderField::GrainAmount),
        dr_slider(t, "Size", s.grain_size, 0.0..=100.0, 1.0, format!("{:.0}", s.grain_size), SliderField::GrainSize),
        dr_slider(t, "Roughness", s.grain_roughness, 0.0..=100.0, 1.0, format!("{:.0}", s.grain_roughness), SliderField::GrainRoughness),
    ]
    .spacing(8);

    // 8. Upright & Geometry
    let geom_body = column![
        row![
            style_chip(t, "Off", "off", &s.upright_mode, Message::SetUprightMode("off")),
            style_chip(t, "Auto", "auto", &s.upright_mode, Message::SetUprightMode("auto")),
            style_chip(t, "Level", "level", &s.upright_mode, Message::SetUprightMode("level")),
            style_chip(t, "Vert", "vertical", &s.upright_mode, Message::SetUprightMode("vertical")),
            style_chip(t, "Full", "full", &s.upright_mode, Message::SetUprightMode("full")),
        ]
        .spacing(4),
        dr_slider(t, "Vertical", s.geom_vertical, -100.0..=100.0, 1.0, format!("{:.0}", s.geom_vertical), SliderField::GeomVertical),
        dr_slider(t, "Horizontal", s.geom_horizontal, -100.0..=100.0, 1.0, format!("{:.0}", s.geom_horizontal), SliderField::GeomHorizontal),
        dr_slider(t, "Rotate", s.geom_rotate, -10.0..=10.0, 0.1, format!("{:.1}°", s.geom_rotate), SliderField::GeomRotate),
        dr_slider(t, "Aspect", s.geom_aspect, -100.0..=100.0, 1.0, format!("{:.0}", s.geom_aspect), SliderField::GeomAspect),
        dr_slider(t, "Scale", s.geom_scale, 50.0..=150.0, 1.0, format!("{:.0}%", s.geom_scale), SliderField::GeomScale),
        dr_slider(t, "Offset X", s.geom_offset_x, -100.0..=100.0, 1.0, format!("{:.0}", s.geom_offset_x), SliderField::GeomOffsetX),
        dr_slider(t, "Offset Y", s.geom_offset_y, -100.0..=100.0, 1.0, format!("{:.0}", s.geom_offset_y), SliderField::GeomOffsetY),
    ]
    .spacing(8);

    // 9. Detail & Noise
    let detail_body = column![
        text("SHARPENING").font(FONT_MONO).size(10).color(t.text_muted),
        dr_slider(t, "Amount", s.sharpening, 0.0..=150.0, 1.0, format!("{:.0}", s.sharpening), SliderField::Sharpening),
        dr_slider(t, "Radius", s.sharpen_radius, 0.5..=3.0, 0.1, format!("{:.1}", s.sharpen_radius), SliderField::SharpenRadius),
        dr_slider(t, "Detail", s.sharpen_detail, 0.0..=100.0, 1.0, format!("{:.0}", s.sharpen_detail), SliderField::SharpenDetail),
        dr_slider(t, "Masking", s.sharpen_masking, 0.0..=100.0, 1.0, format!("{:.0}", s.sharpen_masking), SliderField::SharpenMasking),
        text("NOISE REDUCTION").font(FONT_MONO).size(10).color(t.text_muted),
        dr_slider(t, "Luminance", s.noise_reduction, 0.0..=100.0, 1.0, format!("{:.0}", s.noise_reduction), SliderField::NoiseReduction),
        dr_slider(t, "Detail", s.nr_detail, 0.0..=100.0, 1.0, format!("{:.0}", s.nr_detail), SliderField::NrDetail),
        dr_slider(t, "Contrast", s.nr_contrast, 0.0..=100.0, 1.0, format!("{:.0}", s.nr_contrast), SliderField::NrContrast),
        dr_slider(t, "Color NR", s.nr_color, 0.0..=100.0, 1.0, format!("{:.0}", s.nr_color), SliderField::NrColor),
        dr_slider(t, "Color Detail", s.nr_color_detail, 0.0..=100.0, 1.0, format!("{:.0}", s.nr_color_detail), SliderField::NrColorDetail),
        dr_slider(t, "Smoothness", s.nr_color_smooth, 0.0..=100.0, 1.0, format!("{:.0}", s.nr_color_smooth), SliderField::NrColorSmooth),
        button(text(if s.remove_hot_pixels { "✓ Remove Hot Pixels" } else { "Remove Hot Pixels" }).font(FONT_UI_MEDIUM).size(11))
            .width(Length::Fill)
            .padding(Padding::from([6, 10]))
            .style(move |_, st| card_select_btn(t, s.remove_hot_pixels, 9.0, st))
            .on_press(Message::ToggleRemoveHotPixels),
    ]
    .spacing(8);

    // 10. Optics & Defringe
    let optics_body = column![
        row![
            button(text(if s.lens_profile { "✓ Lens Profile" } else { "Lens Profile" }).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, st| card_select_btn(t, s.lens_profile, 9.0, st))
                .on_press(Message::ToggleLensProfile),
            button(text(if s.remove_ca { "✓ Remove CA" } else { "Remove CA" }).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, st| card_select_btn(t, s.remove_ca, 9.0, st))
                .on_press(Message::ToggleRemoveCa),
        ]
        .spacing(6),
        dr_slider(t, "Profile Dist.", s.profile_distortion, 0.0..=200.0, 1.0, format!("{:.0}", s.profile_distortion), SliderField::ProfileDistortion),
        dr_slider(t, "Profile Vig.", s.profile_vignetting, 0.0..=200.0, 1.0, format!("{:.0}", s.profile_vignetting), SliderField::ProfileVignetting),
        dr_slider(t, "Defringe Pur.", s.defringe_purple, 0.0..=20.0, 1.0, format!("{:.0}", s.defringe_purple), SliderField::DefringePurple),
        dr_slider(t, "Defringe Grn.", s.defringe_green, 0.0..=20.0, 1.0, format!("{:.0}", s.defringe_green), SliderField::DefringeGreen),
        dr_slider(t, "Distortion", s.lens_distortion, -100.0..=100.0, 1.0, format!("{:.0}", s.lens_distortion), SliderField::LensDistortion),
        dr_slider(t, "Vignetting", s.lens_vignetting, -100.0..=100.0, 1.0, format!("{:.0}", s.lens_vignetting), SliderField::LensVignetting),
    ]
    .spacing(8);

    // 11. Camera Calibration
    let cal_body = column![
        dr_slider(t, "Shadow Tint", s.cal_shadow_tint, -100.0..=100.0, 1.0, format!("{:.0}", s.cal_shadow_tint), SliderField::CalShadowTint),
        dr_slider(t, "Red Hue", s.cal_red_hue, -100.0..=100.0, 1.0, format!("{:.0}", s.cal_red_hue), SliderField::CalRedHue),
        dr_slider(t, "Red Sat", s.cal_red_sat, -100.0..=100.0, 1.0, format!("{:.0}", s.cal_red_sat), SliderField::CalRedSat),
        dr_slider(t, "Green Hue", s.cal_green_hue, -100.0..=100.0, 1.0, format!("{:.0}", s.cal_green_hue), SliderField::CalGreenHue),
        dr_slider(t, "Green Sat", s.cal_green_sat, -100.0..=100.0, 1.0, format!("{:.0}", s.cal_green_sat), SliderField::CalGreenSat),
        dr_slider(t, "Blue Hue", s.cal_blue_hue, -100.0..=100.0, 1.0, format!("{:.0}", s.cal_blue_hue), SliderField::CalBlueHue),
        dr_slider(t, "Blue Sat", s.cal_blue_sat, -100.0..=100.0, 1.0, format!("{:.0}", s.cal_blue_sat), SliderField::CalBlueSat),
    ]
    .spacing(8);

    let o = &app.open_accordions;
    column![
        accordion_section(t, "Light & Color", DarkroomAccordion::LightColor, o[0], light_body.into()),
        accordion_section(t, "Tone Curve", DarkroomAccordion::ToneCurve, o[1], curve_body.into()),
        accordion_section(t, "Color Mixer · HSL", DarkroomAccordion::ColorMixer, o[2], hsl_col.into()),
        accordion_section(t, "Point Color", DarkroomAccordion::PointColor, o[3], point_col.into()),
        accordion_section(t, "Color Grading", DarkroomAccordion::ColorGrading, o[4], cg_body.into()),
        accordion_section(t, "Lens Blur · Bokeh", DarkroomAccordion::LensBlur, o[5], blur_body.into()),
        accordion_section(t, "Vignette & Film Grain", DarkroomAccordion::VignetteGrain, o[6], vig_body.into()),
        accordion_section(t, "Upright & Geometry", DarkroomAccordion::Geometry, o[7], geom_body.into()),
        accordion_section(t, "Detail & Noise", DarkroomAccordion::DetailNoise, o[8], detail_body.into()),
        accordion_section(t, "Optics & Defringe", DarkroomAccordion::OpticsDefringe, o[9], optics_body.into()),
        accordion_section(t, "Camera Calibration", DarkroomAccordion::Calibration, o[10], cal_body.into()),
    ]
    .spacing(8)
    .into()
}

// ── RECIPES TAB (Live LightCraft Thumbnails + 3D LUTs + Soft Proof + QR Card) ─

fn tab_recipes(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let hdr = row![
        text("FILM RECIPES")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        Space::new().width(Length::Fill),
        button(
            row![
                icon(icons::QR_CODE, 12.0, t.accent),
                text("QR Card").font(FONT_UI_MEDIUM).size(11),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([5, 10]))
        .style(move |_, s| accent_subtle_pill_btn(t, s))
        .on_press(Message::OpenRecipeQrCard),
    ]
    .align_y(Alignment::Center);

    let mut lut_row1 = row![].spacing(5);
    for &lut in &LutPresetId::ALL[0..3] {
        let active = app.darkroom_lut == lut;
        lut_row1 = lut_row1.push(
            button(text(lut.label()).font(FONT_UI_MEDIUM).size(10))
                .padding(Padding::from([5, 8]))
                .style(move |_, s| card_select_btn(t, active, 8.0, s))
                .on_press(Message::SetDarkroomLut(lut)),
        );
    }
    let mut lut_row2 = row![].spacing(5);
    for &lut in &LutPresetId::ALL[3..5] {
        let active = app.darkroom_lut == lut;
        lut_row2 = lut_row2.push(
            button(text(lut.label()).font(FONT_UI_MEDIUM).size(10))
                .padding(Padding::from([5, 8]))
                .style(move |_, s| card_select_btn(t, active, 8.0, s))
                .on_press(Message::SetDarkroomLut(lut)),
        );
    }

    let mut sp_row = row![].spacing(4);
    for &sp in &SoftProofProfileId::ALL {
        let active = app.darkroom_soft_proof == sp;
        sp_row = sp_row.push(
            button(text(sp.short_name()).font(FONT_UI_MEDIUM).size(9))
                .padding(Padding::from([4, 7]))
                .style(move |_, s| card_select_btn(t, active, 8.0, s))
                .on_press(Message::SetDarkroomSoftProof(sp)),
        );
    }

    let strength_row = row![
        text("Strength")
            .font(FONT_UI_MEDIUM)
            .size(11)
            .color(t.text_secondary),
        slider(
            0.0..=100.0,
            app.sliders.recipe_strength,
            Message::RecipeStrengthChanged,
        )
        .step(1.0_f32)
        .on_release(Message::CommitDarkroomRender)
        .style(move |_, st| studio_slider(t, st)),
        value_badge(t, format!("{:.0}%", app.sliders.recipe_strength)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let cube_row = row![
        button(
            text(
                app.sliders
                    .custom_cube
                    .as_ref()
                    .map(|c| {
                        let short: String = c.title.chars().take(18).collect();
                        if c.title.chars().count() > 18 {
                            format!("✓ {short}…")
                        } else {
                            format!("✓ {short}")
                        }
                    })
                    .unwrap_or_else(|| "+ Load .cube LUT…".to_string()),
            )
            .font(FONT_UI_MEDIUM)
            .size(10),
        )
        .width(Length::Fill)
        .padding(Padding::from([6, 8]))
        .style(move |_, s| card_select_btn(t, app.sliders.custom_cube.is_some(), 8.0, s))
        .on_press(Message::LoadCustomCubeLut),
        button(text("Clear").font(FONT_UI_MEDIUM).size(10))
            .padding(Padding::from([6, 8]))
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::ClearCustomCubeLut),
    ]
    .spacing(6);

    let mut col = column![
        hdr,
        text("3D CUBE LUTS").font(FONT_MONO).size(9).color(t.text_muted),
        lut_row1,
        lut_row2,
        cube_row,
        text("PRINT SOFT PROOF")
            .font(FONT_MONO)
            .size(9)
            .color(t.text_muted),
        sp_row,
        strength_row,
    ]
    .spacing(8);

    // 2-column grid of LIVE LightCraft-graded thumbnails of the current photo
    for pair in app.film_recipes.chunks(2) {
        let mut r = row![].spacing(8);
        for rec in pair {
            let active = app.sliders.active_recipe_id.as_deref() == Some(rec.id);
            let preview_el: Element<'_, Message> = if let Some(h) = app.recipe_thumbs.get(rec.id) {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(84.0))
                    .content_fit(ContentFit::Contain)
                    .into()
            } else {
                let s0 = hex(rec.swatch[0]);
                let s1 = hex(rec.swatch[1]);
                let s2 = hex(rec.swatch[2]);
                row![
                    container(Space::new().width(Length::Fill).height(84))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(s0)),
                            ..Default::default()
                        }),
                    container(Space::new().width(Length::Fill).height(84))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(s1)),
                            ..Default::default()
                        }),
                    container(Space::new().width(Length::Fill).height(84))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(s2)),
                            ..Default::default()
                        }),
                ]
                .into()
            };

            let card = button(
                column![
                    preview_el,
                    row![
                        text(rec.name)
                            .font(FONT_UI_MEDIUM)
                            .size(10)
                            .color(t.text_primary),
                        Space::new().width(Length::Fill),
                        text(rec.stock_code)
                            .font(FONT_MONO)
                            .size(9)
                            .color(t.accent),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(5),
            )
            .width(Length::Fill)
            .padding(6)
            .style(move |_, st| card_select_btn(t, active, 12.0, st))
            .on_press(Message::ApplyFilmRecipe(rec.id.to_string()));

            r = r.push(card);
        }
        if pair.len() == 1 {
            r = r.push(Space::new().width(Length::Fill));
        }
        col = col.push(r);
    }

    col.into()
}

// ── CROP, MASKS, HEAL & HISTORY TABS ─────────────────────────────────────────

fn tab_crop(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut row1 = row![].spacing(6);
    for a in ["Original", "1:1", "4:5"] {
        let active = app.sliders.crop_aspect == a;
        row1 = row1.push(
            button(text(a).font(FONT_MONO).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 8]))
                .style(move |_, s| card_select_btn(t, active, 9.0, s))
                .on_press(Message::SetCropAspect(a.to_string())),
        );
    }
    let mut row2 = row![].spacing(6);
    for a in ["4:3", "3:2", "16:9"] {
        let active = app.sliders.crop_aspect == a;
        row2 = row2.push(
            button(text(a).font(FONT_MONO).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 8]))
                .style(move |_, s| card_select_btn(t, active, 9.0, s))
                .on_press(Message::SetCropAspect(a.to_string())),
        );
    }

    column![
        text("ASPECT RATIO")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        row1,
        row2,
        dr_slider(
            t,
            "Straighten",
            app.sliders.straighten,
            -45.0..=45.0,
            0.5,
            format!("{:+.1}°", app.sliders.straighten),
            SliderField::Straighten,
        ),
        row![
            button(text("Rotate -90°").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::Rotate90(-90)),
            button(text("Rotate +90°").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::Rotate90(90)),
        ]
        .spacing(8),
        row![
            button(text("Flip Horizontal").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| card_select_btn(t, app.sliders.flip_h, 10.0, s))
                .on_press(Message::FlipH),
            button(text("Flip Vertical").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| card_select_btn(t, app.sliders.flip_v, 10.0, s))
                .on_press(Message::FlipV),
        ]
        .spacing(8),
    ]
    .spacing(10)
    .into()
}

fn tab_masks(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let tools_top = ["Subject", "Sky", "Background", "Linear"];
    let tools_bot = ["Radial", "Brush", "Luminance", "Color"];
    let mut r1 = row![].spacing(6);
    for kind in tools_top {
        r1 = r1.push(
            button(text(kind).font(FONT_UI_MEDIUM).size(10))
                .width(Length::Fill)
                .padding(Padding::from([10, 4]))
                .style(move |_, s| card_select_btn(t, false, 10.0, s))
                .on_press(Message::AddMask(kind)),
        );
    }
    let mut r2 = row![].spacing(6);
    for kind in tools_bot {
        r2 = r2.push(
            button(text(kind).font(FONT_UI_MEDIUM).size(10))
                .width(Length::Fill)
                .padding(Padding::from([10, 4]))
                .style(move |_, s| card_select_btn(t, false, 10.0, s))
                .on_press(Message::AddMask(kind)),
        );
    }

    let mut col = column![
        row![
            text("LOCAL MASKS")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            Space::new().width(Length::Fill),
            button(text("Overlay (O)").font(FONT_MONO).size(10))
                .padding(Padding::from([4, 9]))
                .style(move |_, s| card_select_btn(t, app.mask_overlay, 999.0, s))
                .on_press(Message::ToggleMaskOverlay),
        ]
        .align_y(Alignment::Center),
        r1,
        r2,
    ]
    .spacing(8);

    if app.sliders.masks.is_empty() {
        col = col.push(
            text("Select a mask tool above, then drag directly on the photograph canvas.")
                .size(11)
                .color(t.text_muted),
        );
    } else {
        for (i, m) in app.sliders.masks.iter().enumerate() {
            let is_sel = app.active_mask_idx == i;
            col = col.push(
                container(
                    row![
                        button(icon(
                            icons::EYE,
                            13.0,
                            if m.visible { t.accent } else { t.text_muted }
                        ))
                        .padding(4)
                        .style(move |_, s| ghost_btn(t, s))
                        .on_press(Message::ToggleMaskVisible(i)),
                        button(
                            column![
                                text(&m.name)
                                    .font(FONT_UI_MEDIUM)
                                    .size(12)
                                    .color(if is_sel { t.accent } else { t.text_primary }),
                                text(m.kind).font(FONT_MONO).size(9).color(t.text_muted),
                            ]
                            .width(Length::Fill),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([2, 4]))
                        .style(move |_, s| ghost_btn(t, s))
                        .on_press(Message::SelectMask(i)),
                        button(text(if m.inverted { "Inv ✓" } else { "Inv" }).font(FONT_MONO).size(9))
                            .padding(Padding::from([4, 6]))
                            .style(move |_, s| card_select_btn(t, m.inverted, 6.0, s))
                            .on_press(Message::ToggleMaskInvert(i)),
                        button(icon(icons::TRASH, 12.0, t.danger))
                            .padding(4)
                            .style(move |_, s| ghost_btn(t, s))
                            .on_press(Message::RemoveMask(i)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([7, 10]))
                .style(move |_| surface_box(t, 10.0)),
            );
        }

        if let Some(active_m) = app.sliders.masks.get(app.active_mask_idx) {
            let mut adj_col = column![
                text("LOCAL ADJUSTMENTS")
                    .font(FONT_MONO)
                    .size(9)
                    .color(t.accent),
                raw_slider_row(t, "Exposure", active_m.exposure * 25.0, -100.0..=100.0, |v| {
                    Message::SetMaskSlider(0, v / 25.0)
                }),
                raw_slider_row(t, "Contrast", active_m.contrast, -100.0..=100.0, |v| {
                    Message::SetMaskSlider(1, v)
                }),
                raw_slider_row(t, "Highlights", active_m.highlights, -100.0..=100.0, |v| {
                    Message::SetMaskSlider(2, v)
                }),
                raw_slider_row(t, "Shadows", active_m.shadows, -100.0..=100.0, |v| {
                    Message::SetMaskSlider(3, v)
                }),
                raw_slider_row(t, "Clarity", active_m.clarity, -100.0..=100.0, |v| {
                    Message::SetMaskSlider(4, v)
                }),
                raw_slider_row(t, "Saturation", active_m.saturation, -100.0..=100.0, |v| {
                    Message::SetMaskSlider(5, v)
                }),
                raw_slider_row(t, "Temp", active_m.temp, -100.0..=100.0, |v| {
                    Message::SetMaskSlider(6, v)
                }),
                raw_slider_row(t, "Feather", active_m.feather, 0.0..=100.0, |v| {
                    Message::SetMaskSlider(9, v)
                }),
            ]
            .spacing(6);
            if active_m.shape_kind == MaskToolKind::Luminance {
                adj_col = adj_col
                    .push(raw_slider_row(t, "Luma Min", active_m.range_min, 0.0..=100.0, |v| {
                        Message::SetMaskSlider(10, v)
                    }))
                    .push(raw_slider_row(t, "Luma Max", active_m.range_max, 0.0..=100.0, |v| {
                        Message::SetMaskSlider(11, v)
                    }));
            } else if active_m.shape_kind == MaskToolKind::Color {
                adj_col = adj_col
                    .push(raw_slider_row(t, "Target Hue", active_m.range_hue, 0.0..=360.0, |v| {
                        Message::SetMaskSlider(12, v)
                    }))
                    .push(raw_slider_row(t, "Tolerance", active_m.range_tolerance, 5.0..=100.0, |v| {
                        Message::SetMaskSlider(13, v)
                    }));
            }
            col = col.push(
                container(adj_col)
                .padding(10)
                .style(move |_| surface_box(t, 10.0)),
            );
        }
    }
    col.into()
}

fn tab_heal(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut col = column![
        text("HEAL & SPOT REMOVAL")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        button(
            text(if app.heal_active {
                "✓ Heal Tool Active (Click stage)"
            } else {
                "Activate Spot Heal Tool"
            })
            .font(FONT_UI_MEDIUM)
            .size(12),
        )
        .width(Length::Fill)
        .padding(Padding::from([9, 12]))
        .style(move |_, s| card_select_btn(t, app.heal_active, 10.0, s))
        .on_press(Message::ToggleHealActive),
        row![
            button(text("Heal").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 10]))
                .style(move |_, s| tab_btn(t, !app.heal_clone_mode, s))
                .on_press(Message::SetHealCloneMode(false)),
            button(text("Clone").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 10]))
                .style(move |_, s| tab_btn(t, app.heal_clone_mode, s))
                .on_press(Message::SetHealCloneMode(true)),
        ]
        .spacing(6),
        raw_slider_row(t, "Brush Size", app.heal_brush_size, 5.0..=120.0, Message::SetHealBrush),
        raw_slider_row(t, "Feather", app.heal_feather, 0.0..=100.0, Message::SetHealFeather),
        raw_slider_row(t, "Opacity", app.heal_opacity, 10.0..=100.0, Message::SetHealOpacity),
        button(
            text(if app.sliders.remove_hot_pixels {
                "✓ Auto-Remove Hot Pixels"
            } else {
                "Auto-Remove Hot Pixels"
            })
            .font(FONT_UI_MEDIUM)
            .size(11),
        )
        .width(Length::Fill)
        .padding(Padding::from([8, 10]))
        .style(move |_, s| card_select_btn(t, app.sliders.remove_hot_pixels, 10.0, s))
        .on_press(Message::ToggleRemoveHotPixels),
    ]
    .spacing(10);

    if !app.sliders.spots.is_empty() {
        col = col.push(
            text(format!("PLACED SPOTS ({})", app.sliders.spots.len()))
                .font(FONT_MONO)
                .size(9)
                .color(t.text_muted),
        );
        for (i, sp) in app.sliders.spots.iter().enumerate() {
            let active = app.active_spot_idx == Some(i);
            col = col.push(
                container(
                    row![
                        button(
                            text(format!(
                                "#{} {} · {:.0}%, {:.0}%",
                                i + 1,
                                sp.mode.to_uppercase(),
                                sp.x * 100.0,
                                sp.y * 100.0
                            ))
                            .font(FONT_MONO)
                            .size(10)
                            .color(if active { t.accent } else { t.text_primary }),
                        )
                        .width(Length::Fill)
                        .style(move |_, s| ghost_btn(t, s))
                        .on_press(Message::SelectHealSpot(Some(i))),
                        button(icon(icons::TRASH, 12.0, t.danger))
                            .padding(4)
                            .style(move |_, s| ghost_btn(t, s))
                            .on_press(Message::RemoveHealSpot(i)),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([5, 8]))
                .style(move |_| surface_box(t, 8.0)),
            );
        }
    }
    col.into()
}

fn tab_history(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut col = column![
        text("VIRTUAL COPIES & SNAPSHOTS")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        row![
            button(text("+ Virtual Copy").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| accent_subtle_pill_btn(t, s))
                .on_press(Message::AddVirtualCopy),
            button(text("+ Snapshot").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::CreateSnapshot),
        ]
        .spacing(6),
        button(text("Write Lightroom / LightCraft .xmp Sidecar").font(FONT_UI_MEDIUM).size(11))
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::WriteXmpSidecar),
    ]
    .spacing(8);

    if let Some(pid) = app.active_photo_id {
        if let Some(detail) = app.core.catalog.get_photo(pid) {
            if !detail.versions.is_empty() {
                col = col.push(
                    text("VIRTUAL COPIES")
                        .font(FONT_MONO)
                        .size(10)
                        .color(t.text_muted),
                );
                for (vidx, ver) in detail.versions.iter().enumerate() {
                    col = col.push(
                        button(
                            row![
                                text(format!("{} #{}", ver.name, vidx + 1))
                                    .font(FONT_UI_MEDIUM)
                                    .size(11)
                                    .color(t.text_primary),
                                Space::new().width(Length::Fill),
                                text(ver.created_at.clone())
                                    .font(FONT_MONO)
                                    .size(9)
                                    .color(t.text_muted),
                            ]
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(Padding::from([7, 10]))
                        .style(move |_, s| card_select_btn(t, false, 9.0, s))
                        .on_press(Message::ActivateVirtualCopy(vidx)),
                    );
                }
            }
        }
    }

    if !app.snapshots.is_empty() {
        col = col.push(
            text("SAVED SNAPSHOTS")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
        );
        for (sidx, snap) in app.snapshots.iter().enumerate() {
            col = col.push(
                button(
                    row![
                        text(&snap.label)
                            .font(FONT_UI_MEDIUM)
                            .size(11)
                            .color(t.text_primary),
                        Space::new().width(Length::Fill),
                        text(&snap.timestamp)
                            .font(FONT_MONO)
                            .size(10)
                            .color(t.text_muted),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([7, 10]))
                .style(move |_, s| card_select_btn(t, false, 9.0, s))
                .on_press(Message::ApplySnapshot(sidx)),
            );
        }
    }

    col = col.push(
        text("SESSION HISTORY")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
    );
    for (idx, entry) in app.history_log.iter().enumerate().rev() {
        let is_latest = idx + 1 == app.history_log.len();
        col = col.push(
            button(
                row![
                    text(&entry.label)
                        .font(FONT_UI_MEDIUM)
                        .size(11)
                        .color(if is_latest { t.accent } else { t.text_primary }),
                    Space::new().width(Length::Fill),
                    text(&entry.timestamp)
                        .font(FONT_MONO)
                        .size(10)
                        .color(t.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([7, 10]))
            .style(move |_, s| card_select_btn(t, is_latest, 9.0, s))
            .on_press(Message::RestoreHistory(idx)),
        );
    }

    col.into()
}

// ── Reusable Darkroom Control Helpers ────────────────────────────────────────

fn value_badge(t: PaletteTokens, txt: String) -> Element<'static, Message> {
    container(
        text(txt)
            .font(FONT_MONO)
            .size(10)
            .color(t.text_primary)
            .align_x(Alignment::Center),
    )
    .width(Length::Fixed(46.0))
    .padding(Padding::from([3, 5]))
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_surface)),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(6.0),
        },
        ..Default::default()
    })
    .into()
}

fn dr_slider(
    t: PaletteTokens,
    label: &'static str,
    val: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
    formatted: String,
    field: SliderField,
) -> Element<'static, Message> {
    row![
        text(label)
            .font(FONT_UI_MEDIUM)
            .size(11)
            .color(t.text_secondary)
            .width(Length::Fixed(74.0)),
        slider(range, val, move |v| Message::SetSlider(field, v))
            .step(step)
            .on_release(Message::CommitDarkroomRender)
            .style(move |_, st| studio_slider(t, st)),
        value_badge(t, formatted),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn raw_slider_row<F>(
    t: PaletteTokens,
    label: &'static str,
    val: f32,
    range: std::ops::RangeInclusive<f32>,
    on_change: F,
) -> Element<'static, Message>
where
    F: Fn(f32) -> Message + 'static,
{
    row![
        text(label)
            .font(FONT_UI_MEDIUM)
            .size(11)
            .color(t.text_secondary)
            .width(Length::Fixed(68.0)),
        slider(range, val, on_change)
            .step(1.0_f32)
            .on_release(Message::CommitDarkroomRender)
            .style(move |_, st| studio_slider(t, st)),
        value_badge(t, format!("{val:.0}")),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn curve_ch_btn(
    t: PaletteTokens,
    lbl: &'static str,
    ch: CurveChannel,
    active_ch: CurveChannel,
    dot_col: Color,
) -> Element<'static, Message> {
    let active = ch == active_ch;
    button(
        row![
            container(Space::new().width(7).height(7)).style(move |_| container::Style {
                background: Some(Background::Color(dot_col)),
                border: Border {
                    radius: Radius::from(999.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
            text(lbl).font(FONT_MONO).size(10),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 8]))
    .style(move |_, s| card_select_btn(t, active, 999.0, s))
    .on_press(Message::SetCurveChannel(ch))
    .into()
}

fn point_swatch_btn(
    t: PaletteTokens,
    name: &'static str,
    hue: f32,
    rgb: u32,
) -> Element<'static, Message> {
    let c = hex(rgb);
    button(
        column![
            container(Space::new().width(16).height(16)).style(move |_| container::Style {
                background: Some(Background::Color(c)),
                border: Border {
                    color: rgba(255, 255, 255, 0.25),
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                ..Default::default()
            }),
            text(name).font(FONT_UI_MEDIUM).size(9),
        ]
        .spacing(3)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([6, 3]))
    .style(move |_, s| card_select_btn(t, false, 10.0, s))
    .on_press(Message::AddPointColorSwatch(name, hue))
    .into()
}

fn wheel_tile(
    t: PaletteTokens,
    label: &'static str,
    id: ColorWheelId,
    val: crate::state::ColorWheelValue,
) -> Element<'static, Message> {
    container(
        column![
            text(label)
                .font(FONT_UI_MEDIUM)
                .size(10)
                .color(t.text_secondary),
            color_wheel_canvas(id, val.hue, val.sat),
            row![
                text("L").font(FONT_MONO).size(9).color(t.text_muted),
                slider(-100.0..=100.0, val.lum, move |v| {
                    Message::SetColorWheelLum(id, v)
                })
                .step(1.0_f32)
                .on_release(Message::CommitDarkroomRender)
                .style(move |_, st| studio_slider(t, st)),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        ]
        .spacing(5)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(8)
    .style(move |_| surface_box(t, 12.0))
    .into()
}

fn style_chip(
    t: PaletteTokens,
    label: &'static str,
    id: &'static str,
    current: &str,
    msg: Message,
) -> Element<'static, Message> {
    let active = current == id;
    button(text(label).font(FONT_UI_MEDIUM).size(10))
        .width(Length::Fill)
        .padding(Padding::from([5, 6]))
        .style(move |_, s| card_select_btn(t, active, 8.0, s))
        .on_press(msg)
        .into()
}
