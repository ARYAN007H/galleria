//! Frame Atelier room — 8 archival frame templates, paper stocks, EXIF footer, watermarks, presets.
//! Exact 1:1 fidelity with screenshot 4 (`4_447e5fbf.png`) and `FrameAtelier.svelte`.

use galleria_core::{FrameAspectPreset, FrameTemplateId, FRAME_TEMPLATES};
use iced::border::Radius;
use iced::widget::{
    button, column, container, image, row, scrollable, slider, space, text, text_input, Column, Row,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding, Shadow, Vector};

use crate::icons::{self, icon};
use crate::state::{AppState, FrameTab, Message};
use crate::theme::{
    card_select_btn, panel_card, parse_hex_color, pill_btn, pill_input, primary_pill_btn, rgba,
    studio_slider, surface_box, tab_btn, PaletteTokens, FONT_DISPLAY_SEMIBOLD, FONT_MONO, FONT_UI,
    FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

pub fn view(app: &AppState) -> Element<'_, Message> {
    let t = app.tokens();

    let rail = view_photo_rail(app, t);
    let center = view_center_stage(app, t);
    let inspector = view_inspector(app, t);

    row![rail, center, inspector]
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

fn view_photo_rail(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut col = Column::new().spacing(8).align_x(Alignment::Center);
    for p in app.photos.iter().take(32) {
        let selected = app.frame_photo().map(|fp| fp.id) == Some(p.id);
        let thumb: Element<'_, Message> = if let Some(h) = app.square_thumbs.get(&p.id) {
            image(h.clone())
                .width(Length::Fixed(52.0))
                .height(Length::Fixed(52.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(text(&p.format).font(FONT_MONO).size(9))
                .width(Length::Fixed(52.0))
                .height(Length::Fixed(52.0))
                .center_x(Length::Fixed(52.0))
                .center_y(Length::Fixed(52.0))
                .style(move |_| surface_box(t, 12.0))
                .into()
        };

        col = col.push(
            button(thumb)
                .padding(3)
                .style(move |_, _| button::Style {
                    background: Some(Background::Color(if selected {
                        t.accent_subtle
                    } else {
                        Color::TRANSPARENT
                    })),
                    text_color: t.text_primary,
                    border: Border {
                        color: if selected { t.accent } else { Color::TRANSPARENT },
                        width: if selected { 2.0 } else { 0.0 },
                        radius: Radius::from(14.0),
                    },
                    ..Default::default()
                })
                .on_press(Message::SelectFramePhoto(p.id)),
        );
    }

    container(
        scrollable(col.padding(Padding {
            top: 4.0,
            right: 6.0,
            bottom: 4.0,
            left: 2.0,
        }))
        .height(Length::Fill),
    )
    .width(Length::Fixed(76.0))
    .height(Length::Fill)
    .padding(Padding::from([8, 4]))
    .style(move |_| panel_card(t, 18.0))
    .into()
}

fn view_center_stage(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let photo = app.frame_photo();
    let aspect_tag = match app.frame_recipe.aspect {
        FrameAspectPreset::Original => "ORIGINAL",
        FrameAspectPreset::Portrait4x5 => "4:5",
        FrameAspectPreset::Square1x1 => "1:1",
        FrameAspectPreset::Classic3x2 => "3:2",
        FrameAspectPreset::Cinema16x9 => "16:9",
    };

    let subtitle = if let Some(p) = photo {
        format!("{} · {aspect_tag}", p.filename)
    } else {
        aspect_tag.to_string()
    };

    let top = row![
        text("Frame")
            .font(FONT_DISPLAY_SEMIBOLD)
            .size(22)
            .color(t.text_primary),
        text(subtitle)
            .font(FONT_MONO)
            .size(12)
            .color(t.text_muted),
        space::horizontal(),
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
        .on_press_maybe(photo.map(|p| Message::OpenInDarkroom(p.id))),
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
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::ExportFramedPrint(false)),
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
        .on_press(Message::ExportFramedPrint(true)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let paper_bg = parse_hex_color(&app.frame_recipe.paper_color);
    let ink_fg = parse_hex_color(&app.frame_recipe.ink_color);
    let accent_fg = parse_hex_color(&app.frame_recipe.accent_color);
    let is_borderless = app.frame_recipe.template == FrameTemplateId::None;

    let aspect = match app.frame_recipe.aspect {
        FrameAspectPreset::Original => photo
            .filter(|p| p.width > 0 && p.height > 0)
            .map(|p| (p.width as f32 / p.height as f32).clamp(0.55, 2.2))
            .unwrap_or(1.5),
        FrameAspectPreset::Portrait4x5 => 0.8,
        FrameAspectPreset::Square1x1 => 1.0,
        FrameAspectPreset::Classic3x2 => 1.5,
        FrameAspectPreset::Cinema16x9 => 16.0 / 9.0,
    };
    let max_pw = 650.0f32;
    let max_ph = 415.0f32;
    let (pw, ph) = if max_pw / aspect <= max_ph {
        (max_pw, (max_pw / aspect).round())
    } else {
        ((max_ph * aspect).round(), max_ph)
    };

    let print_img: Element<'_, Message> = if let Some(ref h) = app.frame_preview {
        image(h.clone())
            .width(Length::Fixed(pw))
            .height(Length::Fixed(ph))
            .content_fit(ContentFit::Contain)
            .into()
    } else {
        container(
            text("Select a photograph from the left rail")
                .font(FONT_UI)
                .size(14)
                .color(t.text_muted),
        )
        .width(Length::Fixed(pw))
        .height(Length::Fixed(ph))
        .center_x(Length::Fixed(pw))
        .center_y(Length::Fixed(ph))
        .into()
    };

    let border_pad = if is_borderless {
        0.0
    } else {
        (app.frame_recipe.border_width * 0.72).clamp(10.0, 42.0)
    };
    let chin_gap = if is_borderless {
        0.0
    } else {
        (10.0 + app.frame_recipe.bottom_chin_extra * 0.28).clamp(10.0, 38.0)
    };

    // Archival EXIF chin strip (1:1 screenshot 4: camera/lens left, single red dot center, exposure right)
    let mut print_card_col = column![print_img]
        .spacing(chin_gap)
        .width(Length::Fixed(pw));

    if app.frame_recipe.show_exif && !is_borderless {
        let cam = photo
            .and_then(|p| p.camera.as_deref())
            .unwrap_or("Digital Camera");
        let lens = photo
            .and_then(|p| p.lens.as_deref())
            .unwrap_or("Prime Lens");
        let focal = photo
            .and_then(|p| p.focal_mm)
            .map(|f| format!("{:.0}mm", f))
            .unwrap_or_else(|| "35mm".to_string());
        let ap = photo
            .and_then(|p| p.aperture)
            .map(|a| format!("f/{a:.1}"))
            .unwrap_or_else(|| "f/2.0".to_string());
        let sh = photo
            .and_then(|p| p.shutter.as_deref())
            .unwrap_or("1/250s");
        let iso = photo.and_then(|p| p.iso).unwrap_or(400);
        let date_str = photo
            .and_then(|p| p.captured.as_deref().or(Some(p.imported.as_str())))
            .and_then(|s| s.get(..10))
            .unwrap_or("2026");

        let left_exif = column![
            text(if app.frame_recipe.custom_caption.is_empty() {
                cam
            } else {
                app.frame_recipe.custom_caption.as_str()
            })
            .font(FONT_UI_SEMIBOLD)
            .size(14)
            .color(ink_fg),
            text(lens)
                .font(FONT_MONO)
                .size(10)
                .color(rgba(
                    (ink_fg.r * 255.0) as u8,
                    (ink_fg.g * 255.0) as u8,
                    (ink_fg.b * 255.0) as u8,
                    0.58
                )),
        ]
        .spacing(2);

        let emblem: Element<'_, Message> = if app.frame_recipe.show_logo_mark {
            container(space().width(11).height(11))
                .style(move |_| container::Style {
                    background: Some(Background::Color(accent_fg)),
                    border: Border {
                        radius: Radius::from(999.0),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        } else {
            space().width(11).into()
        };

        let right_sub = if !app.frame_watermark_text.is_empty() {
            app.frame_watermark_text.clone()
        } else {
            let folder = photo
                .map(|p| p.folder_rel.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Archival Print");
            format!("{folder} · {date_str}")
        };

        let right_exif = column![
            text(format!("{focal}  ·  {ap}  ·  {sh}  ·  ISO {iso}"))
                .font(FONT_MONO)
                .size(11)
                .color(ink_fg),
            text(right_sub)
                .font(FONT_MONO)
                .size(10)
                .color(rgba(
                    (ink_fg.r * 255.0) as u8,
                    (ink_fg.g * 255.0) as u8,
                    (ink_fg.b * 255.0) as u8,
                    0.55
                )),
        ]
        .spacing(2)
        .align_x(Alignment::End);

        print_card_col = print_card_col.push(
            row![left_exif, space::horizontal(), emblem, space::horizontal(), right_exif]
                .padding(Padding::from([2, 2]))
                .align_y(Alignment::Center),
        );
    }

    let shadow_alpha = (app.frame_recipe.shadow_strength / 100.0 * 0.42).clamp(0.0, 0.42);
    let framed_sheet = container(print_card_col)
        .padding(Padding {
            top: border_pad,
            right: border_pad,
            bottom: if is_borderless { 0.0 } else { (border_pad * 0.85).max(16.0) },
            left: border_pad,
        })
        .style(move |_| container::Style {
            background: Some(Background::Color(paper_bg)),
            border: Border {
                color: rgba(0, 0, 0, 0.07),
                width: 1.0,
                radius: Radius::from(6.0),
            },
            shadow: Shadow {
                color: rgba(20, 16, 14, shadow_alpha),
                offset: Vector::new(0.0, 16.0),
                blur_radius: 38.0,
            },
            ..Default::default()
        });

    let stage = container(framed_sheet)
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
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_inspector(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut tabs = Row::new().spacing(4).width(Length::Fill);
    for tab in FrameTab::ALL {
        let active = app.frame_tab == tab;
        tabs = tabs.push(
            button(text(tab.label()).font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([7, 8]))
                .width(Length::Fill)
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetFrameTab(tab)),
        );
    }
    let tabs_shell = container(tabs)
        .padding(4)
        .style(move |_| surface_box(t, 999.0));

    let body: Element<'_, Message> = match app.frame_tab {
        FrameTab::Frames => view_frames_tab(app, t),
        FrameTab::Exif => view_exif_tab(app, t),
        FrameTab::Watermark => view_watermark_tab(app, t),
        FrameTab::Presets => view_presets_tab(app, t),
    };

    container(
        column![tabs_shell, scrollable(body).height(Length::Fill)]
            .spacing(14)
            .height(Length::Fill),
    )
    .padding(16)
    .width(Length::Fixed(340.0))
    .height(Length::Fill)
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn short_clip(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn view_frames_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let r = &app.frame_recipe;

    // 2×4 Archival Frame Templates (sleek uniform 2-line cards matching screenshot 4)
    let mut tpl_grid = Column::new().spacing(7);
    for pair in FRAME_TEMPLATES.chunks(2) {
        let mut row_w = Row::new().spacing(7);
        for desc in pair {
            let active = r.template == desc.id;
            let dot_col = parse_hex_color(desc.default_paper);
            let card = button(
                column![
                    row![
                        text(short_clip(desc.name, 16))
                            .font(FONT_UI_SEMIBOLD)
                            .size(12)
                            .color(t.text_primary),
                        space::horizontal(),
                        container(space().width(11).height(11)).style(move |_| container::Style {
                            background: Some(Background::Color(dot_col)),
                            border: Border {
                                color: t.border_strong,
                                width: 1.0,
                                radius: Radius::from(999.0),
                            },
                            ..Default::default()
                        }),
                    ]
                    .align_y(Alignment::Center),
                    text(short_clip(desc.subtitle, 21))
                        .font(FONT_UI)
                        .size(10)
                        .color(t.text_muted),
                ]
                .spacing(3),
            )
            .padding(Padding::from([9, 10]))
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, active, 13.0, s))
            .on_press(Message::SelectFrameTemplate(desc.id));
            row_w = row_w.push(card);
        }
        tpl_grid = tpl_grid.push(row_w);
    }

    // 5 Print Aspect Ratio chips
    let aspects: &[(FrameAspectPreset, &'static str)] = &[
        (FrameAspectPreset::Original, "AUTO"),
        (FrameAspectPreset::Portrait4x5, "4:5"),
        (FrameAspectPreset::Square1x1, "1:1"),
        (FrameAspectPreset::Classic3x2, "3:2"),
        (FrameAspectPreset::Cinema16x9, "16:9"),
    ];
    let mut aspect_row = Row::new().spacing(6);
    for &(preset, lbl) in aspects {
        let active = r.aspect == preset;
        aspect_row = aspect_row.push(
            button(
                container(text(lbl).font(FONT_MONO).size(11))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
            )
            .padding(Padding::from([6, 4]))
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, active, 9.0, s))
            .on_press(Message::SelectFrameAspect(preset)),
        );
    }

    // 5 Paper Stocks (compact pill chips matching screenshot 4)
    let stock_chip = |name: &'static str, paper: &'static str, ink: &'static str| {
        let active = r.paper_color.eq_ignore_ascii_case(paper);
        let sw = parse_hex_color(paper);
        button(
            row![
                container(space().width(10).height(10)).style(move |_| container::Style {
                    background: Some(Background::Color(sw)),
                    border: Border {
                        color: t.border_strong,
                        width: 1.0,
                        radius: Radius::from(999.0),
                    },
                    ..Default::default()
                }),
                text(name).font(FONT_UI_MEDIUM).size(11),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([6, 10]))
        .style(move |_, s| card_select_btn(t, active, 9.0, s))
        .on_press(Message::SetFramePaperStock(paper.into(), ink.into()))
    };

    let stocks_col = column![
        row![
            stock_chip("Warm Ivory", "#FBF9F5", "#17171A"),
            stock_chip("Museum Cotton", "#F8F6F1", "#18181A"),
        ]
        .spacing(6),
        row![
            stock_chip("Linen Sand", "#EDE8E0", "#22211F"),
            stock_chip("Obsidian Slate", "#141519", "#F3EFE6"),
        ]
        .spacing(6),
        row![stock_chip("Darkroom Black", "#111113", "#E5B454")].spacing(6),
    ]
    .spacing(6);

    column![
        text("ARCHIVAL FRAMES").font(FONT_MONO).size(10).color(t.text_muted),
        tpl_grid,
        text("PRINT ASPECT RATIO").font(FONT_MONO).size(10).color(t.text_muted),
        aspect_row,
        text("PAPER STOCK & INK").font(FONT_MONO).size(10).color(t.text_muted),
        stocks_col,
        frame_slider("Border Width", r.border_width, 0.0..=100.0, format!("{}", r.border_width.round() as i32), Message::SetFrameBorderWidth, t),
        frame_slider("Bottom Chin", r.bottom_chin_extra, 0.0..=120.0, format!("{}", r.bottom_chin_extra.round() as i32), Message::SetFrameBottomChin, t),
        frame_slider("Print Drop Shadow", r.shadow_strength, 0.0..=100.0, format!("{}%", r.shadow_strength.round() as i32), Message::SetFrameShadow, t),
        frame_slider("Photo Corners", r.photo_corner_radius, 0.0..=40.0, format!("{}px", r.photo_corner_radius.round() as i32), Message::SetFrameCornerRadius, t),
        frame_slider("Inner Keyline", r.inner_border_width, 0.0..=8.0, format!("{:.1}px", r.inner_border_width), Message::SetFrameInnerBorder, t),
        frame_slider("Paper Cotton Grain", r.paper_grain, 0.0..=100.0, format!("{}%", r.paper_grain.round() as i32), Message::SetFrameGrain, t),
    ]
    .spacing(11)
    .padding(Padding {
        top: 0.0,
        right: 16.0,
        bottom: 12.0,
        left: 2.0,
    })
    .into()
}

fn view_exif_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let r = &app.frame_recipe;
    column![
        text("EXIF TELEMETRY BAR").font(FONT_MONO).size(10).color(t.text_muted),
        toggle_chip("Show EXIF Bar", r.show_exif, Message::ToggleFrameExif, t),
        toggle_chip("Brand Emblem Mark", r.show_logo_mark, Message::ToggleFrameLogo, t),
        toggle_chip("Camera Model", r.show_camera, Message::ToggleFrameCamera, t),
        toggle_chip("Lens Model", r.show_lens, Message::ToggleFrameLens, t),
        toggle_chip("Exposure Telemetry", r.show_exposure, Message::ToggleFrameExposure, t),
        toggle_chip("Capture Date", r.show_date, Message::ToggleFrameDate, t),
        toggle_chip("Film Stock Badge", r.show_film_stock, Message::ToggleFrameFilmStock, t),
        text("CUSTOM CAPTION").font(FONT_MONO).size(10).color(t.text_muted),
        text_input("Optional archival title or studio note", &r.custom_caption)
            .on_input(Message::FrameCaptionChanged)
            .padding(10)
            .font(FONT_UI)
            .size(13)
            .style(move |_, s| pill_input(t, s)),
    ]
    .spacing(10)
    .padding(Padding::from([0, 4]))
    .into()
}

fn view_watermark_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    column![
        text("ARTIST SIGNATURE / MARK").font(FONT_MONO).size(10).color(t.text_muted),
        text_input("© Your Studio Name", &app.frame_watermark_text)
            .on_input(Message::FrameWatermarkChanged)
            .padding(10)
            .font(FONT_UI)
            .size(13)
            .style(move |_, s| pill_input(t, s)),
        text("Printed discreetly in the archival footer colophon of both live previews and exported prints.")
            .font(FONT_UI)
            .size(12)
            .color(t.text_muted),
    ]
    .spacing(10)
    .padding(Padding::from([0, 4]))
    .into()
}

fn view_presets_tab(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut col = column![
        button(
            text("+ Save Current Frame Preset")
                .font(FONT_UI_SEMIBOLD)
                .size(12)
                .color(t.on_accent)
        )
        .padding(Padding::from([9, 14]))
        .width(Length::Fill)
        .style(move |_, s| primary_pill_btn(t, s))
        .on_press(Message::SaveFramePreset),
        text("SAVED PRESETS").font(FONT_MONO).size(10).color(t.text_muted),
    ]
    .spacing(10);

    for rec in &app.core.domain.state().frame_recipes {
        col = col.push(
            button(
                row![
                    text(&rec.name).font(FONT_UI_MEDIUM).size(12),
                    space::horizontal(),
                    text(&rec.paper_color).font(FONT_MONO).size(10).color(t.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([9, 12]))
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, false, 12.0, s))
            .on_press(Message::ApplyFramePreset(rec.id.clone())),
        );
    }

    col.padding(Padding::from([0, 4])).into()
}

fn frame_slider<'a>(
    label: &'static str,
    val: f32,
    range: std::ops::RangeInclusive<f32>,
    val_text: String,
    on_change: impl Fn(f32) -> Message + 'a,
    t: PaletteTokens,
) -> Element<'a, Message> {
    column![
        row![
            text(label).font(FONT_UI).size(12).color(t.text_secondary),
            space::horizontal(),
            text(val_text).font(FONT_MONO).size(11).color(t.text_primary),
        ],
        slider(range, val, on_change)
            .step(1.0_f32)
            .style(move |_, s| studio_slider(t, s)),
    ]
    .spacing(4)
    .into()
}

fn toggle_chip<'a>(
    label: &'static str,
    on: bool,
    msg: Message,
    t: PaletteTokens,
) -> Element<'a, Message> {
    button(
        row![
            text(label).font(FONT_UI_MEDIUM).size(12),
            space::horizontal(),
            text(if on { "ON" } else { "OFF" })
                .font(FONT_MONO)
                .size(10)
                .color(if on { t.accent } else { t.text_muted }),
        ]
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 12]))
    .width(Length::Fill)
    .style(move |_, s| card_select_btn(t, on, 10.0, s))
    .on_press(msg)
    .into()
}
