//! Frame Atelier Room — 1:1 with Screenshot 4 & `svelte_lite.mp4` (`00:50–01:25`).
//! Features all 8 distinct archival frame templates, 5 inspector tabs (`Frames | Print | EXIF |
//! Mark | Presets`), and full Soft Proofing & Physical 300 DPI Print Lab.

use galleria_core::{FrameAspectPreset, FrameTemplateId, FRAME_TEMPLATES};
use iced::border::Radius;
use iced::widget::{
    button, column, container, image, row, scrollable, slider, text, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Shadow, Vector};
use iced::Padding;

use crate::compositor::{compute_print_layout, PrintSizeId, SoftProofProfileId};
use crate::icons::{self, icon};
use crate::state::{AppState, FrameTab, Message};
use crate::theme::{
    accent_subtle_pill_btn, card_select_btn, hex, panel_card, parse_hex_color, pill_btn,
    pill_input, primary_pill_btn, rgba, studio_slider, surface_box, tab_btn, PaletteTokens,
    FONT_DISPLAY_SEMIBOLD, FONT_MONO, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

pub fn view(app: &AppState) -> Element<'_, Message> {
    let t = app.tokens();
    let photo = app.frame_photo();
    let rec = &app.frame_recipe;

    // ── Left Vertical Filmstrip Tray ──────────────────────────────────────────
    let mut tray_col = column![].spacing(10).align_x(Alignment::Center);
    for p in app.photos.iter().take(96) {
        let is_active = photo.map(|c| c.id) == Some(p.id);
        let thumb: Element<'_, Message> = if let Some(h) = app
            .square_thumbs
            .get(&p.id)
            .or_else(|| app.thumb_handles.get(&p.id))
        {
            image(h.clone())
                .width(Length::Fixed(52.0))
                .height(Length::Fixed(52.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(Space::new().width(52).height(52))
                .style(move |_| surface_box(t, 12.0))
                .into()
        };
        tray_col = tray_col.push(
            button(
                container(thumb)
                    .padding(3)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if is_active {
                            t.accent_subtle
                        } else {
                            Color::TRANSPARENT
                        })),
                        border: Border {
                            color: if is_active { t.accent } else { Color::TRANSPARENT },
                            width: if is_active { 2.0 } else { 0.0 },
                            radius: Radius::from(14.0),
                        },
                        ..Default::default()
                    }),
            )
            .padding(0)
            .style(|_, _| button::Style {
                background: None,
                ..Default::default()
            })
            .on_press(Message::SelectFramePhoto(p.id)),
        );
    }

    let left_tray = container(
        scrollable(tray_col.padding(Padding::from([12, 8])))
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fixed(76.0))
    .height(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_elevated)),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..Default::default()
    });

    // ── Top Bar ───────────────────────────────────────────────────────────────
    let subtitle = if let Some(p) = photo {
        if app.frame_soft_proof != SoftProofProfileId::Off {
            format!(
                "{} · {} · Proof: {}",
                p.filename,
                aspect_label(rec.aspect),
                app.frame_soft_proof.short_name()
            )
        } else {
            format!("{} · {}", p.filename, aspect_label(rec.aspect))
        }
    } else {
        "No photograph selected".to_string()
    };

    let top_bar = row![
        row![
            text("Frame")
                .font(FONT_DISPLAY_SEMIBOLD)
                .size(22)
                .color(t.text_primary),
            text(subtitle)
                .font(FONT_MONO)
                .size(11)
                .color(t.text_muted),
        ]
        .spacing(12)
        .align_y(Alignment::End),
        Space::new().width(Length::Fill),
        button(
            row![
                icon(icons::SLIDERS, 13.0, t.text_primary),
                text("Darkroom").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::OpenInDarkroom(
            photo.map(|p| p.id).unwrap_or_default()
        )),
        button(
            row![
                icon(icons::LAYERS, 13.0, t.text_primary),
                text("Batch Frame").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::BatchFrameExport),
        button(
            row![
                icon(icons::DOWNLOAD, 13.0, t.text_primary),
                text("JPG").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 13]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::ExportFramedPrint(false)),
        button(
            row![
                icon(icons::DOWNLOAD, 13.0, t.text_primary),
                text("TIFF 16").font(FONT_UI_MEDIUM).size(11),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 12]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::ExportFramedPrintTiff16),
        button(
            row![
                icon(icons::DOWNLOAD, 13.0, t.on_accent),
                text("PNG").font(FONT_UI_SEMIBOLD).size(12),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 16]))
        .style(move |_, s| primary_pill_btn(t, s))
        .on_press(Message::ExportFramedPrint(true)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // ── Center Archival Print Stage (Distinct rendering per template) ─────────
    let print_card = build_archival_print_stage(app, photo);

    let stage = container(print_card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 8.0,
            right: 22.0,
            bottom: 86.0,
            left: 22.0,
        });

    let center_col = column![top_bar, stage]
        .spacing(12)
        .padding(Padding::from([16, 20]))
        .width(Length::Fill)
        .height(Length::Fill);

    // ── Right Inspector (356px, 5 Tabs: Frames | Print | EXIF | Mark | Presets) ─
    let mut tab_row = row![].spacing(3);
    for tab in FrameTab::ALL {
        let active = app.frame_tab == tab;
        tab_row = tab_row.push(
            button(text(tab.label()).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 4]))
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetFrameTab(tab)),
        );
    }

    let tabs_shell = container(tab_row)
        .padding(4)
        .style(move |_| surface_box(t, 12.0));

    let tab_body: Element<'_, Message> = match app.frame_tab {
        FrameTab::Frames => frame_tab_frames(app, t),
        FrameTab::Print => frame_tab_print_lab(app, photo, t),
        FrameTab::Exif => frame_tab_exif(app, t),
        FrameTab::Watermark => frame_tab_watermark(app, t),
        FrameTab::Presets => frame_tab_presets(app, t),
    };

    let right_panel = container(
        column![
            tabs_shell,
            scrollable(tab_body).height(Length::Fill).width(Length::Fill),
        ]
        .spacing(12)
        .padding(14),
    )
    .width(Length::Fixed(356.0))
    .height(Length::Fill)
    .style(move |_| panel_card(t, 20.0));

    row![
        left_tray,
        center_col,
        container(right_panel).padding(Padding::from([14, 14])),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn build_archival_print_stage<'a>(
    app: &'a AppState,
    photo: Option<&'a galleria_core::PhotoSummary>,
) -> Element<'a, Message> {
    let rec = &app.frame_recipe;
    let paper_col = parse_hex_color(&rec.paper_color);
    let ink_col = parse_hex_color(&rec.ink_color);
    let accent_col = parse_hex_color(&rec.accent_color);
    let muted_ink = Color::from_rgba(ink_col.r, ink_col.g, ink_col.b, 0.56);

    let is_borderless = rec.template == FrameTemplateId::None;
    let is_polaroid = rec.template == FrameTemplateId::PolaroidSx70;
    let is_film_strip = rec.template == FrameTemplateId::FilmStrip35mm;
    let is_museum = rec.template == FrameTemplateId::MuseumMat;
    let is_fuji = rec.template == FrameTemplateId::FujiRecipe;

    let photo_w = if is_polaroid {
        440.0
    } else if is_borderless {
        660.0
    } else {
        590.0
    };
    let photo_h = if is_polaroid {
        420.0
    } else if is_borderless {
        450.0
    } else {
        396.0
    };

    let photo_img: Element<'_, Message> = if let Some(h) = app.frame_preview.as_ref() {
        image(h.clone())
            .width(Length::Fixed(photo_w))
            .height(Length::Fixed(photo_h))
            .content_fit(ContentFit::Contain)
            .into()
    } else {
        container(text("Select a photograph").color(muted_ink))
            .width(Length::Fixed(520.0))
            .height(Length::Fixed(360.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    };

    // Borderless Print = true zero-mat full-bleed artwork with soft gallery shadow
    if is_borderless {
        return container(photo_img)
            .padding(0)
            .style(move |_| container::Style {
                background: None,
                shadow: Shadow {
                    color: rgba(16, 12, 10, (rec.shadow_strength / 100.0 * 0.42).clamp(0.10, 0.45)),
                    offset: Vector::new(0.0, 18.0),
                    blur_radius: 40.0,
                },
                ..Default::default()
            })
            .into();
    }

    let pad_side = (rec.border_width * 0.65).clamp(14.0, 44.0);
    let pad_bottom = if is_polaroid {
        (rec.bottom_chin_extra * 0.85).clamp(48.0, 92.0)
    } else {
        (pad_side * 0.9 + rec.bottom_chin_extra * 0.25).clamp(16.0, 46.0)
    };

    let framed_inner: Element<'_, Message> = if is_museum {
        // Double-bevel museum mat
        container(photo_img)
            .padding(8)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    ink_col.r, ink_col.g, ink_col.b, 0.04,
                ))),
                border: Border {
                    color: Color::from_rgba(ink_col.r, ink_col.g, ink_col.b, 0.22),
                    width: 1.5,
                    radius: Radius::from(2.0),
                },
                ..Default::default()
            })
            .into()
    } else if is_film_strip {
        // Classic 35mm sprocket perforation strips top & bottom
        let sprockets = || {
            let mut r = row![].spacing(18).align_y(Alignment::Center);
            for _ in 0..14 {
                r = r.push(
                    container(Space::new().width(16).height(10)).style(|_| container::Style {
                        background: Some(Background::Color(hex(0x0A0A0C))),
                        border: Border {
                            color: rgba(255, 255, 255, 0.16),
                            width: 1.0,
                            radius: Radius::from(2.0),
                        },
                        ..Default::default()
                    }),
                );
            }
            r
        };
        column![
            container(sprockets()).padding(Padding::from([4, 8])),
            photo_img,
            container(sprockets()).padding(Padding::from([4, 8])),
        ]
        .spacing(8)
        .align_x(Alignment::Center)
        .into()
    } else {
        photo_img
    };

    let mut card_col = column![framed_inner]
        .spacing(if is_polaroid { 18 } else { 14 })
        .align_x(Alignment::Center);

    if rec.show_exif {
        let camera_str = if rec.show_camera {
            photo
                .and_then(|p| p.camera.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Galleria Plate".to_string())
        } else {
            String::new()
        };
        let lens_str = if rec.show_lens {
            photo
                .and_then(|p| p.lens.clone())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| photo.and_then(|p| p.focal_mm).map(|mm| format!("{mm:.0}mm")))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let mut sub_bits = Vec::new();
        if !lens_str.is_empty() {
            sub_bits.push(lens_str);
        }
        if rec.show_film_stock || is_fuji {
            if let Some(ref rid) = app.sliders.active_recipe_id {
                sub_bits.push(rid.to_uppercase());
            } else if let Some(lid) = app.darkroom_lut.core_id() {
                sub_bits.push(lid.to_uppercase());
            } else if is_fuji {
                sub_bits.push("CLASSIC CHROME".to_string());
            }
        }
        let date_str = if rec.show_date {
            photo
                .map(|p| {
                    let d = p.captured.as_deref().unwrap_or(&p.imported);
                    format!("{} · {}", p.folder_rel, d.get(..10).unwrap_or(d))
                })
                .unwrap_or_else(|| "Archival Plate".to_string())
        } else {
            String::new()
        };
        let exposure_str = if rec.show_exposure {
            let mut ex = Vec::new();
            if let Some(p) = photo {
                if let Some(ap) = p.aperture {
                    ex.push(format!("f/{ap:.1}"));
                }
                if let Some(ref sh) = p.shutter {
                    if !sh.trim().is_empty() {
                        ex.push(sh.trim().to_string());
                    }
                }
                if let Some(iso) = p.iso {
                    ex.push(format!("ISO {iso}"));
                }
            }
            ex.join("  ·  ")
        } else {
            String::new()
        };
        let caption_str = if !rec.custom_caption.trim().is_empty() {
            rec.custom_caption.clone()
        } else {
            camera_str
        };

        let left_exif = column![
            text(caption_str)
                .font(if is_polaroid {
                    FONT_DISPLAY_SEMIBOLD
                } else {
                    FONT_UI_SEMIBOLD
                })
                .size(if is_polaroid { 16 } else { 13 })
                .color(ink_col),
            text(sub_bits.join(" · "))
                .font(FONT_MONO)
                .size(10)
                .color(muted_ink),
        ]
        .spacing(2);

        let center_mark: Element<'_, Message> = if rec.show_logo_mark {
            container(Space::new().width(10).height(10))
                .style(move |_| container::Style {
                    background: Some(Background::Color(accent_col)),
                    border: Border {
                        radius: Radius::from(999.0),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        } else {
            Space::new().width(10).into()
        };

        let right_exif = column![
            text(exposure_str)
                .font(FONT_MONO)
                .size(10)
                .color(ink_col),
            text(date_str).font(FONT_MONO).size(9).color(muted_ink),
        ]
        .spacing(2)
        .align_x(Alignment::End);

        let footer_row = row![
            left_exif,
            Space::new().width(Length::Fill),
            center_mark,
            Space::new().width(Length::Fill),
            right_exif,
        ]
        .width(Length::Fixed(photo_w))
        .align_y(Alignment::Center);

        card_col = card_col.push(footer_row);
    }

    container(card_col)
        .padding(Padding {
            top: pad_side,
            right: pad_side,
            bottom: pad_bottom,
            left: pad_side,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(paper_col)),
            border: Border {
                color: Color::from_rgba(ink_col.r, ink_col.g, ink_col.b, 0.08),
                width: 1.0,
                radius: Radius::from(if is_polaroid { 4.0 } else { 6.0 }),
            },
            shadow: Shadow {
                color: rgba(16, 12, 10, (rec.shadow_strength / 100.0 * 0.45).clamp(0.08, 0.45)),
                offset: Vector::new(0.0, 16.0),
                blur_radius: 36.0,
            },
            ..Default::default()
        })
        .into()
}

fn frame_tab_frames(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let rec = &app.frame_recipe;
    let mut tpl_col = column![text("ARCHIVAL FRAMES")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(8);

    for pair in FRAME_TEMPLATES.chunks(2) {
        let mut r = row![].spacing(8);
        for desc in pair {
            let active = rec.template == desc.id;
            let dot_col = parse_hex_color(desc.default_paper);
            r = r.push(
                button(
                    column![
                        row![
                            text(desc.name)
                                .font(FONT_UI_SEMIBOLD)
                                .size(11)
                                .color(t.text_primary),
                            Space::new().width(Length::Fill),
                            container(Space::new().width(11).height(11)).style(move |_| {
                                container::Style {
                                    background: Some(Background::Color(dot_col)),
                                    border: Border {
                                        color: t.border_strong,
                                        width: 1.0,
                                        radius: Radius::from(999.0),
                                    },
                                    ..Default::default()
                                }
                            }),
                        ]
                        .align_y(Alignment::Center),
                        text(desc.subtitle).size(10).color(t.text_muted),
                    ]
                    .spacing(3),
                )
                .width(Length::Fill)
                .padding(Padding::from([9, 10]))
                .style(move |_, s| card_select_btn(t, active, 12.0, s))
                .on_press(Message::SelectFrameTemplate(desc.id)),
            );
        }
        tpl_col = tpl_col.push(r);
    }

    const ASPECT_PRESETS: &[(FrameAspectPreset, &str)] = &[
        (FrameAspectPreset::Original, "AUTO"),
        (FrameAspectPreset::Portrait4x5, "4:5"),
        (FrameAspectPreset::Square1x1, "1:1"),
        (FrameAspectPreset::Classic3x2, "3:2"),
        (FrameAspectPreset::Cinema16x9, "16:9"),
    ];
    let mut aspect_row = row![].spacing(5);
    for &(asp, label) in ASPECT_PRESETS {
        let active = rec.aspect == asp;
        aspect_row = aspect_row.push(
            button(text(label).font(FONT_MONO).size(10))
                .width(Length::Fill)
                .padding(Padding::from([6, 4]))
                .style(move |_, s| card_select_btn(t, active, 8.0, s))
                .on_press(Message::SelectFrameAspect(asp)),
        );
    }

    let stocks = [
        ("Warm Ivory", "#FAF8F4", "#1B1917"),
        ("Museum Cotton", "#F5F1E9", "#1B1917"),
        ("Linen Sand", "#EFE8DC", "#26211B"),
        ("Obsidian Slate", "#17181C", "#F4F1EA"),
        ("Darkroom Black", "#0E0F11", "#F0EAE0"),
    ];
    let mut stock_row1 = row![].spacing(6);
    for &(name, phex, ihex) in &stocks[0..3] {
        let active = rec.paper_color.eq_ignore_ascii_case(phex);
        let swatch = parse_hex_color(phex);
        stock_row1 = stock_row1.push(
            button(
                row![
                    container(Space::new().width(10).height(10)).style(move |_| container::Style {
                        background: Some(Background::Color(swatch)),
                        border: Border {
                            color: t.border_strong,
                            width: 1.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }),
                    text(name).font(FONT_UI_MEDIUM).size(10),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 8]))
            .style(move |_, s| card_select_btn(t, active, 8.0, s))
            .on_press(Message::SetFramePaperStock(phex.into(), ihex.into())),
        );
    }
    let mut stock_row2 = row![].spacing(6);
    for &(name, phex, ihex) in &stocks[3..5] {
        let active = rec.paper_color.eq_ignore_ascii_case(phex);
        let swatch = parse_hex_color(phex);
        stock_row2 = stock_row2.push(
            button(
                row![
                    container(Space::new().width(10).height(10)).style(move |_| container::Style {
                        background: Some(Background::Color(swatch)),
                        border: Border {
                            color: t.border_strong,
                            width: 1.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }),
                    text(name).font(FONT_UI_MEDIUM).size(10),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 8]))
            .style(move |_, s| card_select_btn(t, active, 8.0, s))
            .on_press(Message::SetFramePaperStock(phex.into(), ihex.into())),
        );
    }

    column![
        tpl_col,
        text("PRINT ASPECT RATIO")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        aspect_row,
        text("PAPER STOCK & INK")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        stock_row1,
        stock_row2,
        frame_slider(t, "Border Width", rec.border_width, 0.0..=96.0, format!("{:.0}", rec.border_width), Message::SetFrameBorderWidth),
        frame_slider(t, "Bottom Chin", rec.bottom_chin_extra, 0.0..=140.0, format!("{:.0}", rec.bottom_chin_extra), Message::SetFrameBottomChin),
        frame_slider(t, "Print Drop Shadow", rec.shadow_strength, 0.0..=100.0, format!("{:.0}%", rec.shadow_strength), Message::SetFrameShadow),
        frame_slider(t, "Photo Corner Radius", rec.photo_corner_radius, 0.0..=28.0, format!("{:.0}px", rec.photo_corner_radius), Message::SetFrameCornerRadius),
        frame_slider(t, "Paper Grain", rec.paper_grain, 0.0..=100.0, format!("{:.0}%", rec.paper_grain), Message::SetFrameGrain),
    ]
    .spacing(10)
    .into()
}

/// Complete Print Soft Proofing & Physical 300 DPI Lab matching `svelte_lite.mp4` (`01:02–01:22`).
fn frame_tab_print_lab<'a>(
    app: &'a AppState,
    photo: Option<&'a galleria_core::PhotoSummary>,
    t: PaletteTokens,
) -> Element<'a, Message> {
    let mut sp_col = column![text("SOFT PROOFING SUBSTRATE")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(6);

    for &prof in &SoftProofProfileId::ALL {
        let active = app.frame_soft_proof == prof;
        sp_col = sp_col.push(
            button(
                column![
                    row![
                        text(prof.name())
                            .font(FONT_UI_SEMIBOLD)
                            .size(11)
                            .color(t.text_primary),
                        Space::new().width(Length::Fill),
                        if active {
                            text("ACTIVE").font(FONT_MONO).size(9).color(t.accent)
                        } else {
                            text("").size(9)
                        },
                    ]
                    .align_y(Alignment::Center),
                    text(prof.description()).size(10).color(t.text_muted),
                ]
                .spacing(2),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(move |_, s| card_select_btn(t, active, 10.0, s))
            .on_press(Message::SetFrameSoftProof(prof)),
        );
    }

    let gamut_card = container(
        row![
            column![
                text("Out-of-Gamut Warning")
                    .font(FONT_UI_SEMIBOLD)
                    .size(12)
                    .color(t.text_primary),
                text(if app.frame_soft_proof == SoftProofProfileId::Off {
                    "Select a paper substrate above to inspect gamut".to_string()
                } else {
                    format!("{:.1}% pixels clipped beyond substrate gamut", app.frame_oog_pct)
                })
                .font(FONT_MONO)
                .size(10)
                .color(if app.frame_gamut_warning {
                    hex(0xEC4899)
                } else {
                    t.text_muted
                }),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            button(
                text(if app.frame_gamut_warning { "ON" } else { "OFF" })
                    .font(FONT_MONO)
                    .size(10),
            )
            .padding(Padding::from([5, 10]))
            .style(move |_, s| card_select_btn(t, app.frame_gamut_warning, 999.0, s))
            .on_press(Message::ToggleFrameGamutWarning),
        ]
        .align_y(Alignment::Center),
    )
    .padding(10)
    .style(move |_| surface_box(t, 12.0));

    let mut size_col = column![text("PHYSICAL PRINT SIZE · 300 DPI")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(6);

    for pair in PrintSizeId::ALL.chunks(2) {
        let mut r = row![].spacing(6);
        for &sz in pair {
            let active = app.frame_print_size == sz;
            r = r.push(
                button(
                    column![
                        text(sz.label())
                            .font(FONT_UI_SEMIBOLD)
                            .size(11)
                            .color(t.text_primary),
                        text(sz.metric()).font(FONT_MONO).size(9).color(t.text_muted),
                    ]
                    .spacing(1),
                )
                .width(Length::Fill)
                .padding(Padding::from([7, 9]))
                .style(move |_, s| card_select_btn(t, active, 10.0, s))
                .on_press(Message::SetFramePrintSize(sz)),
            );
        }
        size_col = size_col.push(r);
    }

    let (sw, sh) = photo.map(|p| (p.width, p.height)).unwrap_or((3840, 2560));
    let (out_w, out_h, eff_dpi, verdict) =
        compute_print_layout(app.frame_print_size, sw, sh, app.frame_include_bleed);

    let verdict_col = if eff_dpi >= 280 {
        t.success
    } else if eff_dpi >= 180 {
        t.warning
    } else {
        t.danger
    };

    let readout = container(
        column![
            row![
                text("Output Dimensions")
                    .font(FONT_UI_MEDIUM)
                    .size(11)
                    .color(t.text_secondary),
                Space::new().width(Length::Fill),
                text(format!("{out_w} × {out_h} px"))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_primary),
            ],
            row![
                text("Effective Print Density")
                    .font(FONT_UI_MEDIUM)
                    .size(11)
                    .color(t.text_secondary),
                Space::new().width(Length::Fill),
                text(format!("{eff_dpi} DPI · {verdict}"))
                    .font(FONT_MONO)
                    .size(10)
                    .color(verdict_col),
            ],
            button(
                row![
                    icon(icons::PRINTER, 13.0, if app.frame_include_bleed { t.accent } else { t.text_muted }),
                    text(if app.frame_include_bleed {
                        "✓ 1/8\" Bleed & Crop Marks Included"
                    } else {
                        "Include 1/8\" Bleed & Trim Crop Marks"
                    })
                    .font(FONT_UI_MEDIUM)
                    .size(11),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(move |_, s| card_select_btn(t, app.frame_include_bleed, 10.0, s))
            .on_press(Message::ToggleFrameBleed),
        ]
        .spacing(8),
    )
    .padding(12)
    .style(move |_| surface_box(t, 12.0));

    column![sp_col, gamut_card, size_col, readout]
        .spacing(12)
        .into()
}

fn frame_tab_exif(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let rec = &app.frame_recipe;
    column![
        text("EXIF COLOPHON")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        toggle_row(t, "Show EXIF Footer", rec.show_exif, Message::ToggleFrameExif),
        toggle_row(t, "Show Accent Dot / Emblem", rec.show_logo_mark, Message::ToggleFrameLogo),
        toggle_row(t, "Camera Body", rec.show_camera, Message::ToggleFrameCamera),
        toggle_row(t, "Lens Model", rec.show_lens, Message::ToggleFrameLens),
        toggle_row(t, "Exposure Specs", rec.show_exposure, Message::ToggleFrameExposure),
        toggle_row(t, "Capture Date", rec.show_date, Message::ToggleFrameDate),
        toggle_row(t, "Film Stock Badge", rec.show_film_stock, Message::ToggleFrameFilmStock),
        text("CUSTOM CAPTION")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        text_input("Optional gallery plate title…", &rec.custom_caption)
            .on_input(Message::FrameCaptionChanged)
            .size(12)
            .padding(Padding::from([8, 12]))
            .style(move |_, s| pill_input(t, s)),
    ]
    .spacing(8)
    .into()
}

fn frame_tab_watermark(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    column![
        text("ARCHIVE WATERMARK / SIGNATURE")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        text_input("© Studio Edition · 01/25", &app.frame_watermark_text)
            .on_input(Message::FrameWatermarkChanged)
            .size(12)
            .padding(Padding::from([8, 12]))
            .style(move |_, s| pill_input(t, s)),
        frame_slider(
            t,
            "Inner Mat Line",
            app.frame_recipe.inner_border_width,
            0.0..=12.0,
            format!("{:.0}px", app.frame_recipe.inner_border_width),
            Message::SetFrameInnerBorder,
        ),
    ]
    .spacing(10)
    .into()
}

fn frame_tab_presets(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut col = column![
        text("SAVED FRAME PRESETS")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        button(text("+ Save Current Frame Preset").font(FONT_UI_MEDIUM).size(12))
            .width(Length::Fill)
            .padding(Padding::from([9, 14]))
            .style(move |_, s| accent_subtle_pill_btn(t, s))
            .on_press(Message::SaveFramePreset),
    ]
    .spacing(8);

    let saved = &app.core.domain.state().frame_recipes;
    if saved.is_empty() {
        col = col.push(
            text("No custom frame presets saved yet. Configure a mat and save it above.")
                .size(11)
                .color(t.text_muted),
        );
    } else {
        for rec in saved {
            let rec_id_apply = rec.id.clone();
            let rec_id_del = rec.id.clone();
            col = col.push(
                row![
                    button(
                        row![
                            text(&rec.name)
                                .font(FONT_UI_MEDIUM)
                                .size(12)
                                .color(t.text_primary),
                            Space::new().width(Length::Fill),
                            text(aspect_label(rec.aspect))
                                .font(FONT_MONO)
                                .size(10)
                                .color(t.text_muted),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(Padding::from([9, 12]))
                    .style(move |_, s| card_select_btn(t, false, 11.0, s))
                    .on_press(Message::ApplyFramePreset(rec_id_apply)),
                    button(icon(icons::TRASH, 13.0, t.danger))
                        .padding(Padding::from([9, 10]))
                        .style(move |_, s| pill_btn(t, s))
                        .on_press(Message::DeleteFramePreset(rec_id_del)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }
    }
    col.into()
}

fn toggle_row(
    t: PaletteTokens,
    label: &'static str,
    on: bool,
    msg: Message,
) -> Element<'static, Message> {
    button(
        row![
            text(label)
                .font(FONT_UI_MEDIUM)
                .size(12)
                .color(t.text_primary),
            Space::new().width(Length::Fill),
            text(if on { "ON" } else { "OFF" })
                .font(FONT_MONO)
                .size(10)
                .color(if on { t.accent } else { t.text_muted }),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([8, 12]))
    .style(move |_, s| card_select_btn(t, on, 10.0, s))
    .on_press(msg)
    .into()
}

fn frame_slider<F>(
    t: PaletteTokens,
    label: &'static str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    formatted: String,
    on_change: F,
) -> Element<'static, Message>
where
    F: Fn(f32) -> Message + 'static,
{
    column![
        row![
            text(label)
                .font(FONT_UI_MEDIUM)
                .size(11)
                .color(t.text_secondary),
            Space::new().width(Length::Fill),
            text(formatted).font(FONT_MONO).size(11).color(t.text_primary),
        ],
        slider(range, value, on_change)
            .step(1.0_f32)
            .style(move |_, s| studio_slider(t, s)),
    ]
    .spacing(4)
    .into()
}

fn aspect_label(a: FrameAspectPreset) -> &'static str {
    match a {
        FrameAspectPreset::Original => "ORIGINAL",
        FrameAspectPreset::Portrait4x5 => "4:5",
        FrameAspectPreset::Square1x1 => "1:1",
        FrameAspectPreset::Classic3x2 => "3:2",
        FrameAspectPreset::Cinema16x9 => "16:9",
    }
}
