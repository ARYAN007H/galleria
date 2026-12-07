//! Photos room (Wall, Expressive, Mosaic, Contact Sheet, List) + DetailView overlay.
//! Exact 1:1 fidelity with screenshot 2 (`2_28278c5e.png`) and `PhotoGrid.svelte`.

use galleria_core::{LibrarySortField, PhotoSummary, Room};
use iced::border::Radius;
use iced::widget::{
    button, column, container, image, row, scrollable, space, text, text_input, Column, Row,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding};

use crate::icons::{self, icon};
use crate::state::{ActiveModal, AppState, CullFilter, GalleryViewMode, Message};
use crate::theme::{
    accent_subtle_pill_btn, archival_wall_card, ghost_btn, hex, panel_card, pill_btn, pill_input,
    primary_pill_btn, rgba, surface_box, tab_btn, with_alpha, PaletteTokens, ThemeMode,
    FONT_DISPLAY, FONT_MONO, FONT_UI, FONT_UI_BOLD, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

pub fn view(app: &AppState) -> Element<'_, Message> {
    if let Some(detail) = app.detail_photo() {
        return view_detail_overlay(app, detail);
    }

    let t = app.tokens();
    let header = view_header(app, t);

    let mut body = column![header].spacing(14).width(Length::Fill);

    if app.filter_popover_open {
        body = body.push(view_filter_strip(app, t));
    }

    let content: Element<'_, Message> = if app.photos.is_empty() {
        view_empty_state(app, t)
    } else {
        match app.view_mode {
            GalleryViewMode::Wall => view_wall_grid(app, t),
            GalleryViewMode::Expressive => view_expressive_grid(app, t),
            GalleryViewMode::Mosaic => view_mosaic_grid(app, t),
            GalleryViewMode::ContactSheet => view_contact_sheet(app, t),
            GalleryViewMode::List => view_list_table(app, t),
        }
    };

    body = body.push(
        scrollable(
            container(content)
                .width(Length::Fill)
                .padding(Padding {
                    top: 2.0,
                    right: 28.0,
                    bottom: 96.0,
                    left: 28.0,
                }),
        )
        .height(Length::Fill),
    );

    body.into()
}

fn view_header(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let has_filters = !app.search_text.is_empty()
        || app.cull_filter != CullFilter::All
        || app.edited_only
        || app.selected_album_id.is_some();

    let mut left = row![
        text("Photos")
            .font(FONT_UI_BOLD)
            .size(28)
            .color(t.text_primary),
        text(format!("{}", app.photos.len()))
            .font(FONT_UI_MEDIUM)
            .size(14)
            .color(t.text_muted),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    if has_filters {
        left = left.push(
            button(text("Reset").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([5, 12]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::ResetFilters),
        );
    }

    let search_box = container(
        row![
            icon(icons::SEARCH, 14.0, t.text_muted),
            text_input("Search", &app.search_text)
                .on_input(Message::SearchChanged)
                .font(FONT_UI)
                .size(13)
                .width(Length::Fixed(156.0))
                .style(move |_, s| {
                    let mut st = pill_input(t, s);
                    st.background = Background::Color(Color::TRANSPARENT);
                    st.border.width = 0.0;
                    st
                }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([5, 14]))
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_surface)),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(999.0),
        },
        ..Default::default()
    });

    let library_btn = button(
        row![
            icon(icons::FOLDER_PLUS, 14.0, t.accent),
            text("Library").font(FONT_UI_MEDIUM).size(13).color(t.accent),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 15]))
    .style(move |_, s| accent_subtle_pill_btn(t, s))
    .on_press(Message::OpenModal(Some(ActiveModal::LibraryManager)));

    let cmd_btn = button(
        text("⌘ K")
            .font(FONT_MONO)
            .size(12)
            .color(t.text_secondary),
    )
    .padding(Padding::from([8, 13]))
    .style(move |_, s| pill_btn(t, s))
    .on_press(Message::OpenModal(Some(ActiveModal::CommandPalette)));

    let filter_btn = button(icon(
        icons::SLIDERS,
        15.0,
        if app.filter_popover_open {
            t.accent
        } else {
            t.text_secondary
        },
    ))
    .padding(Padding::from([9, 10]))
    .style(move |_, s| {
        if app.filter_popover_open {
            accent_subtle_pill_btn(t, s)
        } else {
            pill_btn(t, s)
        }
    })
    .on_press(Message::ToggleFilterPopover);

    let theme_icon = if app.theme_mode == ThemeMode::Light {
        icons::MOON
    } else {
        icons::SUN
    };
    let theme_btn = button(icon(theme_icon, 15.0, t.text_secondary))
        .padding(Padding::from([9, 10]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::ToggleThemeMode);

    let settings_btn = button(icon(icons::SETTINGS, 15.0, t.text_secondary))
        .padding(Padding::from([9, 10]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::OpenModal(Some(ActiveModal::Settings)));

    let right = row![
        search_box,
        library_btn,
        cmd_btn,
        filter_btn,
        theme_btn,
        settings_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        row![left, space::horizontal(), right].align_y(Alignment::Center),
    )
    .padding(Padding::from([18, 28]))
    .width(Length::Fill)
    .into()
}

fn view_filter_strip(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut layouts = row![text("LAYOUT")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(6)
    .align_y(Alignment::Center);

    for m in GalleryViewMode::ALL {
        let active = app.view_mode == m;
        layouts = layouts.push(
            button(text(m.label()).font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([5, 11]))
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetViewMode(m)),
        );
    }

    let mut culls = row![text("CULLING")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(6)
    .align_y(Alignment::Center);

    for c in CullFilter::ALL {
        let active = app.cull_filter == c;
        culls = culls.push(
            button(text(c.label()).font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([5, 11]))
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetCullFilter(c)),
        );
    }

    let edited_btn = button(
        text(if app.edited_only {
            "Edited Only ✓"
        } else {
            "Edited Only"
        })
        .font(FONT_UI_MEDIUM)
        .size(12),
    )
    .padding(Padding::from([5, 11]))
    .style(move |_, s| tab_btn(t, app.edited_only, s))
    .on_press(Message::ToggleEditedOnly);

    let sort_date = button(text("Date").font(FONT_UI_MEDIUM).size(11))
        .padding(Padding::from([4, 9]))
        .style(move |_, s| {
            tab_btn(
                t,
                matches!(app.sort_field, LibrarySortField::CaptureDate),
                s,
            )
        })
        .on_press(Message::SetSortField(LibrarySortField::CaptureDate));
    let sort_name = button(text("Name").font(FONT_UI_MEDIUM).size(11))
        .padding(Padding::from([4, 9]))
        .style(move |_, s| tab_btn(t, matches!(app.sort_field, LibrarySortField::FileName), s))
        .on_press(Message::SetSortField(LibrarySortField::FileName));
    let sort_rating = button(text("Rating").font(FONT_UI_MEDIUM).size(11))
        .padding(Padding::from([4, 9]))
        .style(move |_, s| tab_btn(t, matches!(app.sort_field, LibrarySortField::Rating), s))
        .on_press(Message::SetSortField(LibrarySortField::Rating));

    let atlas_btn = button(
        row![
            icon(icons::COMPASS, 13.0, t.accent),
            text("Chronicle Atlas")
                .font(FONT_UI_MEDIUM)
                .size(12)
                .color(t.accent),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([6, 12]))
    .style(move |_, s| accent_subtle_pill_btn(t, s))
    .on_press(Message::OpenModal(Some(ActiveModal::ChronicleAtlas)));

    container(
        column![
            row![layouts, space::horizontal(), atlas_btn].align_y(Alignment::Center),
            row![
                culls,
                edited_btn,
                space::horizontal(),
                text("SORT").font(FONT_MONO).size(10).color(t.text_muted),
                sort_date,
                sort_name,
                sort_rating,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(Padding::from([12, 18]))
    .width(Length::Fill)
    .style(move |_| panel_card(t, 16.0))
    .into()
}

/// Default 2-column archival white Wall gallery matching screenshot 2 1:1.
fn view_wall_grid(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut rows = Column::new().spacing(28).width(Length::Fill);

    for (chunk_idx, pair) in app.photos.chunks(2).enumerate() {
        let mut r = Row::new().spacing(28).width(Length::Fill);
        for (offset, photo) in pair.iter().enumerate() {
            let ordinal = chunk_idx * 2 + offset + 1;
            r = r.push(view_wall_card(app, photo, ordinal, t));
        }
        if pair.len() == 1 {
            r = r.push(container(space::horizontal()).width(Length::Fill));
        }
        rows = rows.push(r);
    }

    rows.into()
}

fn view_wall_card<'a>(
    app: &'a AppState,
    photo: &'a PhotoSummary,
    ordinal: usize,
    t: PaletteTokens,
) -> Element<'a, Message> {
    let thumb_view: Element<'a, Message> = if let Some(handle) = app.thumb_handles.get(&photo.id) {
        container(
            image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fixed(320.0))
                .content_fit(ContentFit::Cover),
        )
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: Radius::from(12.0),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        container(
            text(&photo.format)
                .font(FONT_MONO)
                .size(12)
                .color(t.text_muted),
        )
        .width(Length::Fill)
        .height(Length::Fixed(320.0))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(320.0))
        .style(move |_| surface_box(t, 12.0))
        .into()
    };

    let clickable_mat = button(
        container(thumb_view)
            .padding(20)
            .width(Length::Fill)
            .style(move |_| archival_wall_card(t)),
    )
    .padding(0)
    .style(|_, _| button::Style {
        background: None,
        text_color: Color::WHITE,
        ..Default::default()
    })
    .on_press(Message::OpenDetail(photo.id));

    let folder_lbl = if photo.folder_rel.is_empty() {
        "Library"
    } else {
        photo.folder_rel.as_str()
    };
    let dims = if photo.width > 0 && photo.height > 0 {
        format!("{} × {}", photo.width, photo.height)
    } else {
        photo.format.clone()
    };
    let subline = format!("{ordinal:02} · {folder_lbl} · {dims}");

    let meta_left = column![
        text(&photo.filename)
            .font(FONT_DISPLAY)
            .size(17)
            .color(t.text_primary),
        text(subline)
            .font(FONT_MONO)
            .size(11)
            .color(t.text_muted),
    ]
    .spacing(3);

    let edit_pill = button(
        text("Edit")
            .font(FONT_UI_MEDIUM)
            .size(12)
            .color(t.text_primary),
    )
    .padding(Padding::from([6, 14]))
    .style(move |_, s| pill_btn(t, s))
    .on_press(Message::OpenInDarkroom(photo.id));

    let frame_pill = button(
        text("Frame")
            .font(FONT_UI_MEDIUM)
            .size(12)
            .color(t.accent),
    )
    .padding(Padding::from([6, 14]))
    .style(move |_, s| accent_subtle_pill_btn(t, s))
    .on_press(Message::OpenInFrame(photo.id));

    let caption_row = row![
        meta_left,
        space::horizontal(),
        row![edit_pill, frame_pill].spacing(8).align_y(Alignment::Center),
    ]
    .padding(Padding::from([0, 6]))
    .align_y(Alignment::Center);

    column![clickable_mat, caption_row]
        .spacing(12)
        .width(Length::Fill)
        .into()
}

fn view_expressive_grid(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut rows = Column::new().spacing(18).width(Length::Fill);
    for chunk in app.photos.chunks(3) {
        let mut r = Row::new().spacing(18).width(Length::Fill);
        for photo in chunk {
            let img: Element<'_, Message> = if let Some(h) = app.thumb_handles.get(&photo.id) {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(210.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text(&photo.format).font(FONT_MONO).size(11))
                    .width(Length::Fill)
                    .height(Length::Fixed(210.0))
                    .center_x(Length::Fill)
                    .center_y(Length::Fixed(210.0))
                    .style(move |_| surface_box(t, 12.0))
                    .into()
            };

            let stars = if photo.rating > 0 {
                "★".repeat(photo.rating as usize)
            } else {
                String::new()
            };

            let card = container(
                column![
                    button(img)
                        .padding(0)
                        .style(|_, _| button::Style {
                            background: None,
                            text_color: Color::WHITE,
                            ..Default::default()
                        })
                        .on_press(Message::OpenDetail(photo.id)),
                    row![
                        column![
                            text(&photo.filename)
                                .font(FONT_UI_SEMIBOLD)
                                .size(13)
                                .color(t.text_primary),
                            text(if stars.is_empty() {
                                photo.format.clone()
                            } else {
                                format!("{} · {}", stars, photo.format)
                            })
                            .font(FONT_MONO)
                            .size(11)
                            .color(t.text_muted),
                        ]
                        .spacing(2),
                        space::horizontal(),
                        button(text("Edit").font(FONT_UI_MEDIUM).size(11))
                            .padding(Padding::from([4, 10]))
                            .style(move |_, s| pill_btn(t, s))
                            .on_press(Message::OpenInDarkroom(photo.id)),
                    ]
                    .padding(Padding::from([10, 12]))
                    .align_y(Alignment::Center),
                ],
            )
            .clip(true)
            .width(Length::Fill)
            .style(move |_| panel_card(t, 16.0));
            r = r.push(card);
        }
        for _ in chunk.len()..3 {
            r = r.push(container(space::horizontal()).width(Length::Fill));
        }
        rows = rows.push(r);
    }
    rows.into()
}

fn view_mosaic_grid(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut rows = Column::new().spacing(10).width(Length::Fill);
    for chunk in app.photos.chunks(4) {
        let mut r = Row::new().spacing(10).width(Length::Fill);
        for photo in chunk {
            let img: Element<'_, Message> = if let Some(h) = app.thumb_handles.get(&photo.id) {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(185.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text(&photo.filename).size(11))
                    .width(Length::Fill)
                    .height(Length::Fixed(185.0))
                    .center_x(Length::Fill)
                    .center_y(Length::Fixed(185.0))
                    .style(move |_| surface_box(t, 8.0))
                    .into()
            };
            r = r.push(
                button(container(img).clip(true).style(|_| container::Style {
                    border: Border {
                        radius: Radius::from(10.0),
                        ..Default::default()
                    },
                    ..Default::default()
                }))
                .padding(0)
                .width(Length::Fill)
                .style(|_, _| button::Style {
                    background: None,
                    text_color: Color::WHITE,
                    ..Default::default()
                })
                .on_press(Message::OpenDetail(photo.id)),
            );
        }
        for _ in chunk.len()..4 {
            r = r.push(container(space::horizontal()).width(Length::Fill));
        }
        rows = rows.push(r);
    }
    rows.into()
}

fn view_contact_sheet(app: &AppState, _t: PaletteTokens) -> Element<'_, Message> {
    let mut rows = Column::new().spacing(14).width(Length::Fill);
    for (row_idx, chunk) in app.photos.chunks(4).enumerate() {
        let mut r = Row::new().spacing(14).width(Length::Fill);
        for (col_idx, photo) in chunk.iter().enumerate() {
            let frame_no = format!("{:02}A", row_idx * 4 + col_idx + 1);
            let img: Element<'_, Message> = if let Some(h) = app.thumb_handles.get(&photo.id) {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(150.0))
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(text(&photo.format).font(FONT_MONO).size(11).color(hex(0xD99B43)))
                    .width(Length::Fill)
                    .height(Length::Fixed(150.0))
                    .center_x(Length::Fill)
                    .center_y(Length::Fixed(150.0))
                    .into()
            };

            let cell = button(
                column![
                    row![
                        text(frame_no)
                            .font(FONT_MONO)
                            .size(10)
                            .color(hex(0xE0A259)),
                        space::horizontal(),
                        text(&photo.filename)
                            .font(FONT_MONO)
                            .size(10)
                            .color(hex(0x9CA3AF)),
                    ],
                    img,
                ]
                .spacing(6),
            )
            .padding(8)
            .width(Length::Fill)
            .style(|_, _| button::Style {
                background: Some(Background::Color(hex(0x181920))),
                text_color: Color::WHITE,
                border: Border {
                    color: rgba(255, 255, 255, 0.08),
                    width: 1.0,
                    radius: Radius::from(8.0),
                },
                ..Default::default()
            })
            .on_press(Message::OpenInDarkroom(photo.id));
            r = r.push(cell);
        }
        for _ in chunk.len()..4 {
            r = r.push(container(space::horizontal()).width(Length::Fill));
        }
        rows = rows.push(r);
    }

    container(rows)
        .padding(18)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(hex(0x111217))),
            border: Border {
                color: rgba(255, 255, 255, 0.08),
                width: 1.0,
                radius: Radius::from(16.0),
            },
            ..Default::default()
        })
        .into()
}

fn view_list_table(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut rows = Column::new().spacing(6).width(Length::Fill);
    rows = rows.push(
        row![
            text("PHOTOGRAPH").font(FONT_MONO).size(10).color(t.text_muted).width(Length::FillPortion(3)),
            text("DIMENSIONS").font(FONT_MONO).size(10).color(t.text_muted).width(Length::FillPortion(2)),
            text("CAMERA").font(FONT_MONO).size(10).color(t.text_muted).width(Length::FillPortion(2)),
            text("RATING").font(FONT_MONO).size(10).color(t.text_muted).width(Length::FillPortion(1)),
            text("ACTIONS").font(FONT_MONO).size(10).color(t.text_muted).width(Length::FillPortion(2)),
        ]
        .padding(Padding::from([8, 14])),
    );

    for photo in &app.photos {
        let dims = format!("{} × {}", photo.width, photo.height);
        let cam = photo.camera.as_deref().unwrap_or("Digital Camera");
        let stars = if photo.rating > 0 {
            "★".repeat(photo.rating as usize)
        } else {
            "—".to_string()
        };

        let r = container(
            row![
                button(
                    text(&photo.filename)
                        .font(FONT_UI_MEDIUM)
                        .size(13)
                        .color(t.text_primary)
                )
                .padding(0)
                .style(move |_, s| ghost_btn(t, s))
                .width(Length::FillPortion(3))
                .on_press(Message::OpenDetail(photo.id)),
                text(dims).font(FONT_MONO).size(12).color(t.text_secondary).width(Length::FillPortion(2)),
                text(cam).font(FONT_UI).size(12).color(t.text_secondary).width(Length::FillPortion(2)),
                text(stars).font(FONT_UI).size(12).color(t.warning).width(Length::FillPortion(1)),
                row![
                    button(text("Edit").font(FONT_UI_MEDIUM).size(11))
                        .padding(Padding::from([4, 10]))
                        .style(move |_, s| pill_btn(t, s))
                        .on_press(Message::OpenInDarkroom(photo.id)),
                    button(text("Frame").font(FONT_UI_MEDIUM).size(11).color(t.accent))
                        .padding(Padding::from([4, 10]))
                        .style(move |_, s| accent_subtle_pill_btn(t, s))
                        .on_press(Message::OpenInFrame(photo.id)),
                ]
                .spacing(6)
                .width(Length::FillPortion(2)),
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([10, 14]))
        .style(move |_| panel_card(t, 12.0));
        rows = rows.push(r);
    }

    rows.into()
}

fn view_empty_state(_app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    container(
        column![
            text("Your quiet studio awaits")
                .font(FONT_DISPLAY)
                .size(28)
                .color(t.text_primary),
            text("Import a photograph folder, migrate a legacy v0.27 SQLite library read-only, or load archival sample plates.")
                .font(FONT_UI)
                .size(14)
                .color(t.text_secondary),
            row![
                button(text("Import Folder").font(FONT_UI_SEMIBOLD).size(13))
                    .padding(Padding::from([10, 18]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::ImportFolderDialog),
                button(text("Migrate v0.27 SQLite DB").font(FONT_UI_MEDIUM).size(13))
                    .padding(Padding::from([10, 18]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::MigrateSqliteDialog),
                button(text("Load Sample Plates").font(FONT_UI_MEDIUM).size(13).color(t.accent))
                    .padding(Padding::from([10, 18]))
                    .style(move |_, s| accent_subtle_pill_btn(t, s))
                    .on_press(Message::ImportSamplePlates),
            ]
            .spacing(10),
        ]
        .spacing(16)
        .align_x(Alignment::Center),
    )
    .padding(48)
    .width(Length::Fill)
    .center_x(Length::Fill)
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn view_detail_overlay<'a>(app: &'a AppState, photo: &'a PhotoSummary) -> Element<'a, Message> {
    let t = app.tokens();

    let top = container(
        row![
            button(
                row![
                    icon(icons::ARROW_LEFT, 15.0, t.text_primary),
                    text("Back").font(FONT_UI_MEDIUM).size(13),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 14]))
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::CloseDetail),
            text(&photo.filename)
                .font(FONT_DISPLAY)
                .size(18)
                .color(t.text_primary),
            space::horizontal(),
            button(text("Darkroom").font(FONT_UI_MEDIUM).size(13))
                .padding(Padding::from([7, 14]))
                .style(move |_, s| primary_pill_btn(t, s))
                .on_press(Message::OpenInDarkroom(photo.id)),
            button(text("Frame").font(FONT_UI_MEDIUM).size(13).color(t.accent))
                .padding(Padding::from([7, 14]))
                .style(move |_, s| accent_subtle_pill_btn(t, s))
                .on_press(Message::OpenInFrame(photo.id)),
            button(text("Exhibit").font(FONT_UI_MEDIUM).size(13))
                .padding(Padding::from([7, 14]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::SwitchRoom(Room::Exhibit)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([14, 24]))
    .width(Length::Fill);

    let stage_img: Element<'a, Message> = if let Some(h) = app.thumb_handles.get(&photo.id) {
        image(h.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Contain)
            .into()
    } else {
        text(&photo.filename).size(16).into()
    };

    let stage = row![
        button(icon(icons::CHEVRON_LEFT, 18.0, t.text_primary))
            .padding(12)
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::StepDetail(-1)),
        container(stage_img)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(20)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        button(icon(icons::CHEVRON_RIGHT, 18.0, t.text_primary))
            .padding(12)
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::StepDetail(1)),
    ]
    .spacing(12)
    .padding(Padding::from([0, 18]))
    .align_y(Alignment::Center)
    .width(Length::Fill)
    .height(Length::Fill);

    let mut stars_row = row![].spacing(4).align_y(Alignment::Center);
    for r in 1..=5u8 {
        let filled = photo.rating >= r;
        let next_r = if photo.rating == r { 0 } else { r };
        stars_row = stars_row.push(
            button(
                text(if filled { "★" } else { "☆" })
                    .size(18)
                    .color(if filled { t.warning } else { t.text_muted }),
            )
            .padding(Padding::from([4, 6]))
            .style(move |_, s| ghost_btn(t, s))
            .on_press(Message::SetPhotoRating(photo.id, next_r)),
        );
    }

    let exif_line = format!(
        "{} · {} × {} · {} · ISO {}",
        photo.camera.as_deref().unwrap_or("Digital Camera"),
        photo.width,
        photo.height,
        photo.shutter.as_deref().unwrap_or("1/250s"),
        photo.iso.unwrap_or(100)
    );

    let footer = container(
        row![
            stars_row,
            button(text("Pick").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([6, 12]))
                .style(move |_, s| tab_btn(t, photo.flag == "pick", s))
                .on_press(Message::SetPhotoFlag(
                    photo.id,
                    if photo.flag == "pick" { "none" } else { "pick" }.into()
                )),
            button(text("Reject").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([6, 12]))
                .style(move |_, s| tab_btn(t, photo.flag == "reject", s))
                .on_press(Message::SetPhotoFlag(
                    photo.id,
                    if photo.flag == "reject" { "none" } else { "reject" }.into()
                )),
            button(
                row![
                    icon(
                        icons::HEART,
                        14.0,
                        if photo.is_favorite { t.danger } else { t.text_secondary }
                    ),
                    text(if photo.is_favorite { "Favorited" } else { "Favorite" })
                        .font(FONT_UI_MEDIUM)
                        .size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 12]))
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::ToggleFavorite(photo.id)),
            space::horizontal(),
            text(exif_line).font(FONT_MONO).size(11).color(t.text_muted),
            button(icon(icons::TRASH, 14.0, t.danger))
                .padding(Padding::from([7, 10]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::SoftDeletePhoto(photo.id)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([12, 24]))
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(with_alpha(t.bg_elevated, 0.94))),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..Default::default()
    });

    column![top, stage, footer]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
