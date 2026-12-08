//! Photos Room — Expressive default borderless gallery, Museum Wall, Mosaic, Contact Sheet,
//! List, Floating Filter Popover, and full-bleed DetailView Lightbox with Focus Peaking & Loupe.

use std::path::Path;

use galleria_core::{LibrarySortField, PhotoSummary};
use iced::border::Radius;
use iced::mouse::ScrollDelta;
use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, stack, text, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding};

use crate::icons::{self, icon};
use crate::state::{ActiveModal, AppState, CullFilter, GalleryViewMode, Message};
use crate::theme::{
    accent_subtle_pill_btn, archival_wall_card, card_select_btn, ghost_btn, hex, panel_card,
    pill_btn, pill_input, popover_card, primary_pill_btn, rgba, scrim_overlay_btn, surface_box,
    with_alpha, PaletteTokens, ThemeMode, FONT_DISPLAY_SEMIBOLD, FONT_MONO, FONT_UI_BOLD,
    FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

pub fn view(app: &AppState) -> Element<'_, Message> {
    if let Some(photo) = app.detail_photo() {
        return view_detail_lightbox(app, photo);
    }

    let t = app.tokens();

    // ── Header Row ────────────────────────────────────────────────────────────
    let title_block = row![
        text("Photos").font(FONT_UI_BOLD).size(26).color(t.text_primary),
        text(format!("{}", app.photos.len()))
            .font(FONT_MONO)
            .size(13)
            .color(t.text_muted),
    ]
    .spacing(12)
    .align_y(Alignment::End);

    let search_box = container(
        row![
            icon(icons::SEARCH, 14.0, t.text_muted),
            text_input("Search", &app.search_text)
                .on_input(Message::SearchChanged)
                .size(13)
                .padding(Padding::from([6, 4]))
                .style(move |_, _| text_input::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                    icon: t.text_muted,
                    placeholder: t.text_muted,
                    value: t.text_primary,
                    selection: t.accent_subtle,
                }),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(224.0))
    .padding(Padding::from([4, 14]))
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
            text("Library").font(FONT_UI_MEDIUM).size(13),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([9, 15]))
    .style(move |_, status| accent_subtle_pill_btn(t, status))
    .on_press(Message::OpenModal(Some(ActiveModal::LibraryManager)));

    let cmd_btn = button(text("⌘K").font(FONT_MONO).size(12))
        .padding(Padding::from([9, 12]))
        .style(move |_, status| pill_btn(t, status))
        .on_press(Message::OpenModal(Some(ActiveModal::CommandPalette)));

    let filter_active = app.filter_popover_open
        || app.cull_filter != CullFilter::All
        || app.edited_only
        || app.selected_album_id.is_some();
    let filter_btn = button(icon(
        icons::SLIDERS,
        15.0,
        if filter_active {
            t.accent
        } else {
            t.text_primary
        },
    ))
    .padding(Padding::from([9, 11]))
    .style(move |_, status| {
        if filter_active {
            accent_subtle_pill_btn(t, status)
        } else {
            pill_btn(t, status)
        }
    })
    .on_press(Message::ToggleFilterPopover);

    let theme_icon = if app.theme_mode == ThemeMode::Dark {
        icons::SUN
    } else {
        icons::MOON
    };
    let theme_btn = button(icon(theme_icon, 15.0, t.text_primary))
        .padding(Padding::from([9, 11]))
        .style(move |_, status| pill_btn(t, status))
        .on_press(Message::ToggleThemeMode);

    let settings_btn = button(icon(icons::SETTINGS, 15.0, t.text_primary))
        .padding(Padding::from([9, 11]))
        .style(move |_, status| pill_btn(t, status))
        .on_press(Message::OpenModal(Some(ActiveModal::Settings)));

    let header = row![
        title_block,
        Space::new().width(Length::Fill),
        search_box,
        library_btn,
        cmd_btn,
        filter_btn,
        theme_btn,
        settings_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // ── Main Gallery Body ─────────────────────────────────────────────────────
    let gallery_body: Element<'_, Message> = if app.photos.is_empty() {
        empty_gallery_state(t)
    } else {
        match app.view_mode {
            GalleryViewMode::Expressive => view_expressive_grid(app, t),
            GalleryViewMode::Wall => view_wall_grid(app, t),
            GalleryViewMode::Mosaic => view_mosaic_grid(app, t, 3),
            GalleryViewMode::ContactSheet => view_contact_sheet(app, t),
            GalleryViewMode::List => view_list(app, t),
        }
    };

    let mut content_col = column![header].spacing(14);

    if !app.selected_photo_ids.is_empty() {
        let count = app.selected_photo_ids.len();
        let batch_bar = container(
            row![
                text(format!("{count} selected"))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.accent),
                button(text("Select All").font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::SelectAllVisible),
                button(text("Pick (P)").font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::BatchFlag("pick".into())),
                button(text("Reject (X)").font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::BatchFlag("reject".into())),
                button(text("5★").font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::BatchRate(5)),
                button(text("Archive").font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::BatchSoftDelete),
                {
                    let mut alb_row = row![].spacing(4);
                    for al in app.core.catalog.albums().into_iter().take(3) {
                        alb_row = alb_row.push(
                            button(text(format!("+ {}", al.name)).font(FONT_UI_MEDIUM).size(10))
                                .padding(Padding::from([5, 8]))
                                .style(move |_, s| accent_subtle_pill_btn(t, s))
                                .on_press(Message::BatchAddToAlbum(al.id)),
                        );
                    }
                    alb_row
                },
                Space::new().width(Length::Fill),
                button(text("Clear").font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, s| ghost_btn(t, s))
                    .on_press(Message::ClearSelection),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(move |_| surface_box(t, 12.0));
        content_col = content_col.push(batch_bar);
    }

    let content = content_col
        .push(
            scrollable(
                container(gallery_body)
                    .width(Length::Fill)
                    .padding(Padding {
                        top: 6.0,
                        right: 4.0,
                        bottom: 96.0,
                        left: 4.0,
                    }),
            )
            .height(Length::Fill),
        )
        .padding(Padding::from([22, 30]));

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Floating top-right Filter Popover matching `svelte_lite.mp4` (`00:08–00:20`).
pub fn filter_popover(app: &AppState) -> Element<'_, Message> {
    let t = app.tokens();

    let mut layout_row1 = row![].spacing(6);
    for &m in &GalleryViewMode::ALL[0..3] {
        let active = app.view_mode == m;
        layout_row1 = layout_row1.push(
            button(
                text(m.label())
                    .font(FONT_UI_MEDIUM)
                    .size(11)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([7, 8]))
            .style(move |_, status| card_select_btn(t, active, 10.0, status))
            .on_press(Message::SetViewMode(m)),
        );
    }

    let mut layout_row2 = row![].spacing(6);
    for &m in &GalleryViewMode::ALL[3..5] {
        let active = app.view_mode == m;
        layout_row2 = layout_row2.push(
            button(
                text(m.label())
                    .font(FONT_UI_MEDIUM)
                    .size(11)
                    .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([7, 8]))
            .style(move |_, status| card_select_btn(t, active, 10.0, status))
            .on_press(Message::SetViewMode(m)),
        );
    }

    let mut cull_row1 = row![].spacing(6);
    for &f in &CullFilter::ALL[0..3] {
        let active = app.cull_filter == f;
        cull_row1 = cull_row1.push(
            button(text(f.label()).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, status| card_select_btn(t, active, 999.0, status))
                .on_press(Message::SetCullFilter(f)),
        );
    }
    let mut cull_row2 = row![].spacing(6);
    for &f in &CullFilter::ALL[3..5] {
        let active = app.cull_filter == f;
        cull_row2 = cull_row2.push(
            button(text(f.label()).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, status| card_select_btn(t, active, 999.0, status))
                .on_press(Message::SetCullFilter(f)),
        );
    }
    let stack_active = app.stack_bursts;
    cull_row2 = cull_row2.push(
        button(text("Stack Bursts").font(FONT_UI_MEDIUM).size(11))
            .width(Length::Fill)
            .padding(Padding::from([6, 8]))
            .style(move |_, status| card_select_btn(t, stack_active, 999.0, status))
            .on_press(Message::ToggleStackBursts),
    );

    let sort_row = row![
        sort_chip(t, "Date", LibrarySortField::CaptureDate, app.sort_field),
        sort_chip(t, "Name", LibrarySortField::FileName, app.sort_field),
        sort_chip(t, "Rating", LibrarySortField::Rating, app.sort_field),
        button(text("Edited").font(FONT_UI_MEDIUM).size(11))
            .padding(Padding::from([6, 10]))
            .style(move |_, status| card_select_btn(t, app.edited_only, 999.0, status))
            .on_press(Message::ToggleEditedOnly),
    ]
    .spacing(6);

    let albums = app.core.catalog.albums();
    let mut album_col = column![].spacing(6);
    if !albums.is_empty() {
        let mut arow = row![
            button(text("All Photos").font(FONT_UI_MEDIUM).size(11))
                .padding(Padding::from([5, 10]))
                .style(move |_, status| {
                    card_select_btn(t, app.selected_album_id.is_none(), 999.0, status)
                })
                .on_press(Message::SelectAlbum(None))
        ]
        .spacing(6);
        for alb in albums.iter().take(3) {
            let active = app.selected_album_id == Some(alb.id);
            arow = arow.push(
                button(text(alb.name.clone()).font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(move |_, status| card_select_btn(t, active, 999.0, status))
                    .on_press(Message::SelectAlbum(Some(alb.id))),
            );
        }
        album_col = album_col.push(arow);
    }

    let atlas_btn = button(
        row![
            icon(icons::COMPASS, 13.0, t.accent),
            text("Atlas & Gear →").font(FONT_UI_MEDIUM).size(12),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([8, 12]))
    .style(move |_, status| accent_subtle_pill_btn(t, status))
    .on_press(Message::OpenModal(Some(ActiveModal::ChronicleAtlas)));

    let card = container(
        column![
            row![
                text("LAYOUT")
                    .font(FONT_MONO)
                    .size(10)
                    .color(t.text_muted),
                Space::new().width(Length::Fill),
                button(text("Reset").font(FONT_UI_MEDIUM).size(11))
                    .padding(Padding::from([3, 8]))
                    .style(move |_, s| ghost_btn(t, s))
                    .on_press(Message::ResetFilters),
            ]
            .align_y(Alignment::Center),
            layout_row1,
            layout_row2,
            text("CULLING & BURSTS")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            cull_row1,
            cull_row2,
            text("SORT & EXIF")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            sort_row,
            album_col,
            atlas_btn,
        ]
        .spacing(9),
    )
    .width(Length::Fixed(332.0))
    .padding(16)
    .style(move |_| popover_card(t));

    // Transparent dismiss backdrop + top-right anchored popover
    stack![
        mouse_area(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::CloseFilterPopover),
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Start)
            .padding(Padding {
                top: 70.0,
                right: 30.0,
                bottom: 0.0,
                left: 0.0,
            }),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn sort_chip(
    t: PaletteTokens,
    label: &'static str,
    field: LibrarySortField,
    current: LibrarySortField,
) -> Element<'static, Message> {
    let active = std::mem::discriminant(&current) == std::mem::discriminant(&field);
    button(text(label).font(FONT_UI_MEDIUM).size(11))
        .padding(Padding::from([6, 10]))
        .style(move |_, status| card_select_btn(t, active, 999.0, status))
        .on_press(Message::SetSortField(field))
        .into()
}

fn empty_gallery_state(t: PaletteTokens) -> Element<'static, Message> {
    container(
        column![
            icon(icons::PHOTOS, 44.0, t.text_muted),
            text("Your archival studio is ready")
                .font(FONT_DISPLAY_SEMIBOLD)
                .size(22)
                .color(t.text_primary),
            text("Import a folder of photographs or generate exhibition sample plates.")
                .size(13)
                .color(t.text_secondary),
            row![
                button(text("Import Folder").font(FONT_UI_MEDIUM).size(13))
                    .padding(Padding::from([10, 18]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::ImportFolderDialog),
                button(text("Load Sample Plates").font(FONT_UI_MEDIUM).size(13))
                    .padding(Padding::from([10, 18]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ImportSamplePlates),
            ]
            .spacing(10),
        ]
        .spacing(14)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fixed(420.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .into()
}

fn parse_month_year(photo: &PhotoSummary) -> (String, String) {
    let raw = photo.captured.as_deref().unwrap_or(&photo.imported);
    let clean = raw.trim();
    if let (Some(year_b), Some(mon_b)) = (clean.as_bytes().get(0..4), clean.as_bytes().get(5..7)) {
        if year_b.iter().all(|b| b.is_ascii_digit()) && mon_b.iter().all(|b| b.is_ascii_digit()) {
            let year = std::str::from_utf8(year_b).unwrap_or("Plates");
            let mon_str = std::str::from_utf8(mon_b).unwrap_or("");
            let month_name = match mon_str {
                "01" => "January",
                "02" => "February",
                "03" => "March",
                "04" => "April",
                "05" => "May",
                "06" => "June",
                "07" => "July",
                "08" => "August",
                "09" => "September",
                "10" => "October",
                "11" => "November",
                "12" => "December",
                _ => "Archive",
            };
            return (month_name.to_string(), year.to_string());
        }
    }
    ("Exhibition".to_string(), "Plates".to_string())
}

/// Default `Expressive` borderless edge-to-edge layout under chronological Month/Year headers
/// with optional 3s burst stack collapsing and multi-select checkboxes.
fn view_expressive_grid(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let groups = app.compute_burst_groups();
    let mut visible_items: Vec<(&PhotoSummary, usize, bool)> = Vec::new();
    for g in &groups {
        let count = g.member_ids.len();
        let expanded = count > 1 && app.expanded_bursts.contains(&g.master_id);
        if expanded {
            for &pid in &g.member_ids {
                if let Some(p) = app.photos.iter().find(|ph| ph.id == pid) {
                    visible_items.push((p, if pid == g.master_id { count } else { 0 }, true));
                }
            }
        } else if let Some(p) = app.photos.iter().find(|ph| ph.id == g.master_id) {
            visible_items.push((p, count, false));
        }
    }

    // Group chronologically by `(Month, Year)` preserving current sort order
    let mut sections: Vec<(String, String, Vec<(&PhotoSummary, usize, bool)>)> = Vec::new();
    for item in visible_items {
        let (m, y) = parse_month_year(item.0);
        if let Some(last) = sections.last_mut() {
            if last.0 == m && last.1 == y {
                last.2.push(item);
                continue;
            }
        }
        sections.push((m, y, vec![item]));
    }

    let mut rows_col = column![].spacing(18);
    for (month, year, items) in sections {
        let hdr = row![
            text(month)
                .font(FONT_DISPLAY_SEMIBOLD)
                .size(26)
                .color(t.text_primary),
            Space::new().width(Length::Fill),
            text(year).font(FONT_MONO).size(12).color(t.text_muted),
        ]
        .align_y(Alignment::End)
        .padding(Padding {
            top: 2.0,
            right: 16.0,
            bottom: 2.0,
            left: 4.0,
        });

        let mut sec_col = column![hdr].spacing(14);
        for pair in items.chunks(2) {
            let mut r = row![].spacing(14);
            for &(photo, burst_count, expanded) in pair {
                r = r.push(expressive_photo_tile(app, photo, burst_count, expanded, t));
            }
            if pair.len() == 1 {
                r = r.push(Space::new().width(Length::Fill));
            }
            sec_col = sec_col.push(r);
        }
        rows_col = rows_col.push(sec_col);
    }
    rows_col.width(Length::Fill).into()
}

fn expressive_photo_tile<'a>(
    app: &'a AppState,
    photo: &'a PhotoSummary,
    burst_count: usize,
    burst_expanded: bool,
    t: PaletteTokens,
) -> Element<'a, Message> {
    let hovered = app.hovered_photo_id == Some(photo.id);
    let selected = app.selected_photo_ids.contains(&photo.id);
    let img_el: Element<'_, Message> = if let Some(handle) = app
        .expressive_thumbs
        .get(&photo.id)
        .or_else(|| app.thumb_handles.get(&photo.id))
    {
        image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fixed(376.0))
            .content_fit(ContentFit::Contain)
            .into()
    } else {
        container(Space::new().width(Length::Fill).height(Length::Fixed(376.0)))
            .style(move |_| surface_box(t, 18.0))
            .into()
    };

    let base_click = button(
        container(img_el).style(move |_| container::Style {
            border: Border {
                color: if selected { t.accent } else { Color::TRANSPARENT },
                width: if selected { 3.0 } else { 0.0 },
                radius: Radius::from(18.0),
            },
            ..Default::default()
        }),
    )
    .padding(0)
    .width(Length::Fill)
    .style(|_, _| button::Style {
        background: None,
        ..Default::default()
    })
    .on_press(Message::OpenDetail(photo.id));

    let mut layers: Vec<Element<'_, Message>> = vec![base_click.into()];

    if hovered || selected {
        let mut left_controls = row![].spacing(6).align_y(Alignment::Center);
        left_controls = left_controls.push(
            button(
                text(if selected { "✓ Selected" } else { "Select" })
                    .font(FONT_MONO)
                    .size(10)
                    .color(if selected { t.on_accent } else { Color::WHITE }),
            )
            .padding(Padding::from([5, 10]))
            .style(move |_, s| {
                if selected {
                    primary_pill_btn(t, s)
                } else {
                    scrim_overlay_btn(s)
                }
            })
            .on_press(Message::TogglePhotoSelect(photo.id)),
        );
        if burst_count > 1 {
            left_controls = left_controls.push(
                button(
                    text(if burst_expanded {
                        format!("{burst_count}× Collapse")
                    } else {
                        format!("{burst_count}× Stack")
                    })
                    .font(FONT_MONO)
                    .size(10)
                    .color(Color::WHITE),
                )
                .padding(Padding::from([5, 9]))
                .style(|_, s| scrim_overlay_btn(s))
                .on_press(Message::ToggleBurstExpand(photo.id)),
            );
        }

        let top_actions = container(
            row![
                left_controls,
                Space::new().width(Length::Fill),
                button(
                    row![
                        icon(icons::SLIDERS, 12.0, Color::WHITE),
                        text("Edit").font(FONT_UI_MEDIUM).size(11).color(Color::WHITE),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([6, 11]))
                .style(|_, s| scrim_overlay_btn(s))
                .on_press(Message::OpenInDarkroom(photo.id)),
                button(
                    row![
                        icon(icons::FRAME, 12.0, Color::WHITE),
                        text("Frame").font(FONT_UI_MEDIUM).size(11).color(Color::WHITE),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([6, 11]))
                .style(|_, s| scrim_overlay_btn(s))
                .on_press(Message::OpenInFrame(photo.id)),
                button(icon(
                    if photo.is_favorite {
                        icons::HEART_FILLED
                    } else {
                        icons::HEART
                    },
                    13.0,
                    if photo.is_favorite {
                        hex(0xFB7185)
                    } else {
                        Color::WHITE
                    },
                ))
                .padding(Padding::from([6, 8]))
                .style(|_, s| scrim_overlay_btn(s))
                .on_press(Message::ToggleFavorite(photo.id)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::Start)
        .padding(14);

        let stem = Path::new(&photo.filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&photo.filename);

        let bottom_scrim = container(
            container(
                row![
                    column![
                        text(stem)
                            .font(FONT_UI_SEMIBOLD)
                            .size(13)
                            .color(Color::WHITE),
                        text(format!(
                            "{} · {} × {}",
                            photo.folder_rel, photo.width, photo.height
                        ))
                        .font(FONT_MONO)
                        .size(10)
                        .color(rgba(255, 255, 255, 0.78)),
                    ]
                    .spacing(1),
                    Space::new().width(Length::Fill),
                    if photo.rating > 0 {
                        text("★".repeat(photo.rating as usize))
                            .size(11)
                            .color(hex(0xFBBF24))
                    } else {
                        text("").size(11)
                    },
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 12]))
            .style(|_| container::Style {
                background: Some(Background::Color(rgba(14, 15, 18, 0.72))),
                border: Border {
                    color: rgba(255, 255, 255, 0.10),
                    width: 1.0,
                    radius: Radius::from(12.0),
                },
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::End)
        .padding(12);

        layers.push(top_actions.into());
        layers.push(bottom_scrim.into());
    } else if photo.is_favorite || photo.has_edits {
        let badge = container(
            row![
                if photo.has_edits {
                    container(text("EDITED").font(FONT_MONO).size(9).color(Color::WHITE))
                        .padding(Padding::from([3, 7]))
                        .style(|_| container::Style {
                            background: Some(Background::Color(rgba(14, 15, 18, 0.68))),
                            border: Border {
                                radius: Radius::from(999.0),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                } else {
                    container(Space::new().width(0))
                },
                Space::new().width(Length::Fill),
                if photo.is_favorite {
                    container(icon(icons::HEART_FILLED, 12.0, hex(0xFB7185)))
                        .padding(6)
                        .style(|_| container::Style {
                            background: Some(Background::Color(rgba(14, 15, 18, 0.65))),
                            border: Border {
                                radius: Radius::from(999.0),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                } else {
                    container(Space::new().width(0))
                },
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_y(Alignment::Start)
        .padding(14);
        layers.push(badge.into());
    }

    mouse_area(stack(layers).width(Length::Fill))
        .on_enter(Message::HoverPhoto(Some(photo.id)))
        .on_exit(Message::HoverPhoto(None))
        .into()
}

/// Museum Wall 2-column archival white-mat cards matching Screenshot 2 1:1.
fn view_wall_grid(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut rows_col = column![].spacing(26);
    for (pair_idx, pair) in app.photos.chunks(2).enumerate() {
        let mut r = row![].spacing(26);
        for (offset, photo) in pair.iter().enumerate() {
            let ordinal = pair_idx * 2 + offset + 1;
            r = r.push(wall_card(app, photo, ordinal, t));
        }
        if pair.len() == 1 {
            r = r.push(Space::new().width(Length::Fill));
        }
        rows_col = rows_col.push(r);
    }
    rows_col.width(Length::Fill).into()
}

fn wall_card<'a>(
    app: &'a AppState,
    photo: &'a PhotoSummary,
    ordinal: usize,
    t: PaletteTokens,
) -> Element<'a, Message> {
    let img_widget: Element<'_, Message> = if let Some(handle) = app
        .wall_thumbs
        .get(&photo.id)
        .or_else(|| app.thumb_handles.get(&photo.id))
    {
        image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fixed(348.0))
            .content_fit(ContentFit::Contain)
            .into()
    } else {
        container(text(&photo.filename).size(12).color(t.text_muted))
            .width(Length::Fill)
            .height(Length::Fixed(348.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| surface_box(t, 14.0))
            .into()
    };

    let mat_frame = button(
        container(img_widget)
            .width(Length::Fill)
            .padding(16)
            .style(move |_| archival_wall_card(t)),
    )
    .padding(0)
    .width(Length::Fill)
    .style(|_, _| button::Style {
        background: None,
        ..Default::default()
    })
    .on_press(Message::OpenDetail(photo.id));

    let meta_left = column![
        text(&photo.filename)
            .font(FONT_DISPLAY_SEMIBOLD)
            .size(16)
            .color(t.text_primary),
        text(format!(
            "{:02} · {} · {} × {}",
            ordinal, photo.folder_rel, photo.width, photo.height
        ))
        .font(FONT_MONO)
        .size(11)
        .color(t.text_muted),
    ]
    .spacing(3);

    let edit_btn = button(text("Edit").font(FONT_UI_MEDIUM).size(12))
        .padding(Padding::from([6, 14]))
        .style(move |_, status| pill_btn(t, status))
        .on_press(Message::OpenInDarkroom(photo.id));

    let frame_btn = button(text("Frame").font(FONT_UI_MEDIUM).size(12))
        .padding(Padding::from([6, 14]))
        .style(move |_, status| accent_subtle_pill_btn(t, status))
        .on_press(Message::OpenInFrame(photo.id));

    let caption_row = row![
        meta_left,
        Space::new().width(Length::Fill),
        edit_btn,
        frame_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .padding(Padding::from([2, 6]));

    column![mat_frame, caption_row]
        .spacing(12)
        .width(Length::Fill)
        .into()
}

/// Sleek borderless Mosaic grid (no white boxes around photos!).
fn view_mosaic_grid(app: &AppState, t: PaletteTokens, cols: usize) -> Element<'_, Message> {
    let mut rows_col = column![].spacing(12);
    for chunk in app.photos.chunks(cols) {
        let mut r = row![].spacing(12);
        for photo in chunk {
            let hovered = app.hovered_photo_id == Some(photo.id);
            let thumb: Element<'_, Message> = if let Some(h) = app
                .mosaic_thumbs
                .get(&photo.id)
                .or_else(|| app.thumb_handles.get(&photo.id))
            {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(248.0))
                    .content_fit(ContentFit::Contain)
                    .into()
            } else {
                container(Space::new().width(Length::Fill).height(Length::Fixed(248.0)))
                    .style(move |_| surface_box(t, 14.0))
                    .into()
            };

            let click = button(thumb)
                .padding(0)
                .width(Length::Fill)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(Message::OpenDetail(photo.id));

            let mut layers: Vec<Element<'_, Message>> = vec![click.into()];
            if hovered {
                let ov = container(
                    row![
                        Space::new().width(Length::Fill),
                        button(text("Edit").font(FONT_UI_MEDIUM).size(11).color(Color::WHITE))
                            .padding(Padding::from([5, 10]))
                            .style(|_, s| scrim_overlay_btn(s))
                            .on_press(Message::OpenInDarkroom(photo.id)),
                        button(text("Frame").font(FONT_UI_MEDIUM).size(11).color(Color::WHITE))
                            .padding(Padding::from([5, 10]))
                            .style(|_, s| scrim_overlay_btn(s))
                            .on_press(Message::OpenInFrame(photo.id)),
                    ]
                    .spacing(6),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(Alignment::End)
                .padding(10);
                layers.push(ov.into());
            }

            r = r.push(
                mouse_area(stack(layers).width(Length::Fill))
                    .on_enter(Message::HoverPhoto(Some(photo.id)))
                    .on_exit(Message::HoverPhoto(None)),
            );
        }
        for _ in chunk.len()..cols {
            r = r.push(Space::new().width(Length::Fill));
        }
        rows_col = rows_col.push(r);
    }
    rows_col.into()
}

fn view_contact_sheet(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut rows_col = column![].spacing(14);
    for (row_i, chunk) in app.photos.chunks(4).enumerate() {
        let mut r = row![].spacing(14);
        for (col_i, photo) in chunk.iter().enumerate() {
            let num = row_i * 4 + col_i + 1;
            let thumb: Element<'_, Message> = if let Some(h) = app
                .mosaic_thumbs
                .get(&photo.id)
                .or_else(|| app.thumb_handles.get(&photo.id))
            {
                image(h.clone())
                    .width(Length::Fill)
                    .height(Length::Fixed(180.0))
                    .content_fit(ContentFit::Contain)
                    .into()
            } else {
                container(Space::new().width(Length::Fill).height(Length::Fixed(180.0)))
                    .style(move |_| surface_box(t, 12.0))
                    .into()
            };
            let tile = column![
                button(thumb)
                    .padding(0)
                    .width(Length::Fill)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::OpenDetail(photo.id)),
                row![
                    text(format!("{num:02}A"))
                        .font(FONT_MONO)
                        .size(10)
                        .color(t.text_muted),
                    text(&photo.filename)
                        .font(FONT_MONO)
                        .size(10)
                        .color(t.text_secondary),
                    Space::new().width(Length::Fill),
                    if photo.rating > 0 {
                        text("★".repeat(photo.rating as usize))
                            .size(10)
                            .color(t.warning)
                    } else {
                        text("").size(10)
                    },
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(5)
            .width(Length::Fill);
            r = r.push(tile);
        }
        for _ in chunk.len()..4 {
            r = r.push(Space::new().width(Length::Fill));
        }
        rows_col = rows_col.push(r);
    }
    rows_col.into()
}

fn view_list(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut col = column![].spacing(8);
    for (idx, photo) in app.photos.iter().enumerate() {
        let thumb: Element<'_, Message> = if let Some(h) = app
            .square_thumbs
            .get(&photo.id)
            .or_else(|| app.thumb_handles.get(&photo.id))
        {
            image(h.clone())
                .width(Length::Fixed(52.0))
                .height(Length::Fixed(52.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(Space::new().width(52).height(52))
                .style(move |_| surface_box(t, 10.0))
                .into()
        };

        let row_card = container(
            row![
                text(format!("{:02}", idx + 1))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_muted),
                button(thumb)
                    .padding(0)
                    .style(|_, _| button::Style {
                        background: None,
                        ..Default::default()
                    })
                    .on_press(Message::OpenDetail(photo.id)),
                column![
                    text(&photo.filename)
                        .font(FONT_UI_SEMIBOLD)
                        .size(14)
                        .color(t.text_primary),
                    text(format!(
                        "{} · {} × {} · {}",
                        photo.folder_rel,
                        photo.width,
                        photo.height,
                        photo.captured.as_deref().unwrap_or(&photo.imported)
                    ))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_muted),
                ]
                .spacing(2),
                Space::new().width(Length::Fill),
                button(text("Edit").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([6, 12]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::OpenInDarkroom(photo.id)),
                button(text("Frame").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([6, 12]))
                    .style(move |_, s| accent_subtle_pill_btn(t, s))
                    .on_press(Message::OpenInFrame(photo.id)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(move |_| panel_card(t, 14.0));

        col = col.push(row_card);
    }
    col.into()
}

/// Full-bleed DetailView Lightbox matching `svelte_lite.mp4` (`03:45–04:05`) 1:1:
/// Focus Peak, Auto-Next, Fit/150%/200%/400% Loupe, Edit/Frame/Exhibit/Heart/Info + collapsible drawer.
fn view_detail_lightbox<'a>(app: &'a AppState, photo: &'a PhotoSummary) -> Element<'a, Message> {
    let dt = PaletteTokens::darkroom();
    let idx = app
        .photos
        .iter()
        .position(|p| p.id == photo.id)
        .unwrap_or(0);

    let zoom_label = if app.detail_zoom <= 1.05 {
        "Fit".to_string()
    } else {
        format!("{}%", (app.detail_zoom * 100.0).round() as u32)
    };

    let focus_active = app.detail_focus_peak;
    let auto_active = app.detail_auto_next;
    let info_active = app.detail_show_info;

    let top_bar = container(
        row![
            button(icon(icons::CLOSE, 15.0, dt.text_primary))
                .padding(Padding::from([7, 9]))
                .style(move |_, s| pill_btn(dt, s))
                .on_press(Message::CloseDetail),
            column![
                text(&photo.filename)
                    .font(FONT_UI_SEMIBOLD)
                    .size(13)
                    .color(dt.text_primary),
                text(format!(
                    "{} / {} · {} × {}",
                    idx + 1,
                    app.photos.len(),
                    photo.width,
                    photo.height
                ))
                .font(FONT_MONO)
                .size(10)
                .color(dt.text_muted),
            ]
            .spacing(1),
            Space::new().width(Length::Fill),
            button(
                row![
                    icon(
                        icons::FOCUS,
                        13.0,
                        if focus_active {
                            hex(0xFBBF24)
                        } else {
                            dt.text_secondary
                        }
                    ),
                    text("Focus Peak").font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 12]))
            .style(move |_, s| {
                if focus_active {
                    button::Style {
                        background: Some(Background::Color(rgba(251, 191, 36, 0.18))),
                        text_color: hex(0xFBBF24),
                        border: Border {
                            color: rgba(251, 191, 36, 0.55),
                            width: 1.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }
                } else {
                    pill_btn(dt, s)
                }
            })
            .on_press(Message::ToggleDetailFocusPeak),
            button(text("Auto-Next").font(FONT_UI_MEDIUM).size(11))
                .padding(Padding::from([7, 11]))
                .style(move |_, s| {
                    if auto_active {
                        accent_subtle_pill_btn(dt, s)
                    } else {
                        pill_btn(dt, s)
                    }
                })
                .on_press(Message::ToggleDetailAutoNext),
            button(
                row![
                    icon(icons::ZOOM_IN, 13.0, dt.text_primary),
                    text(zoom_label).font(FONT_MONO).size(11),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 11]))
            .style(move |_, s| {
                if app.detail_zoom > 1.05 {
                    accent_subtle_pill_btn(dt, s)
                } else {
                    pill_btn(dt, s)
                }
            })
            .on_press(Message::CycleDetailZoom),
            button(
                row![
                    icon(icons::SLIDERS, 13.0, dt.on_accent),
                    text("Edit").font(FONT_UI_SEMIBOLD).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 14]))
            .style(move |_, s| primary_pill_btn(dt, s))
            .on_press(Message::OpenInDarkroom(photo.id)),
            button(text("Frame").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([7, 12]))
                .style(move |_, s| pill_btn(dt, s))
                .on_press(Message::OpenInFrame(photo.id)),
            button(text("Exhibit").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([7, 12]))
                .style(move |_, s| pill_btn(dt, s))
                .on_press(Message::OpenInExhibit(photo.id)),
            button(icon(
                if photo.is_favorite {
                    icons::HEART_FILLED
                } else {
                    icons::HEART
                },
                14.0,
                if photo.is_favorite {
                    hex(0xFB7185)
                } else {
                    dt.text_primary
                },
            ))
            .padding(Padding::from([7, 9]))
            .style(move |_, s| pill_btn(dt, s))
            .on_press(Message::ToggleFavorite(photo.id)),
            button(icon(
                icons::INFO,
                14.0,
                if info_active {
                    dt.accent
                } else {
                    dt.text_primary
                },
            ))
            .padding(Padding::from([7, 9]))
            .style(move |_, s| {
                if info_active {
                    accent_subtle_pill_btn(dt, s)
                } else {
                    pill_btn(dt, s)
                }
            })
            .on_press(Message::ToggleDetailInfo),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([12, 20]))
    .style(move |_| container::Style {
        background: Some(Background::Color(hex(0x111318))),
        border: Border {
            color: dt.border_subtle,
            width: 1.0,
            radius: Radius::from(0.0),
        },
        ..Default::default()
    });

    let active_handle = if app.detail_focus_peak {
        app.detail_focus_handle
            .as_ref()
            .or_else(|| app.thumb_handles.get(&photo.id))
    } else {
        app.thumb_handles.get(&photo.id)
    };

    let stage_img: Element<'_, Message> = if let Some(h) = active_handle {
        let img_w = (920.0 * app.detail_zoom).round();
        let img_h = (640.0 * app.detail_zoom).round();
        let raw_img = mouse_area(
            image(h.clone())
                .width(if app.detail_zoom > 1.05 {
                    Length::Fixed(img_w)
                } else {
                    Length::Fill
                })
                .height(Length::Fixed(img_h))
                .content_fit(ContentFit::Contain),
        )
        .on_scroll(|delta| {
            let dy = match delta {
                ScrollDelta::Lines { y, .. } => y,
                ScrollDelta::Pixels { y, .. } => y / 90.0,
            };
            Message::DetailZoomWheel(dy)
        })
        .on_press(Message::CycleDetailZoom);

        if app.detail_zoom > 1.05 {
            scrollable(raw_img)
                .direction(scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::new().width(5).scroller_width(5),
                    horizontal: scrollable::Scrollbar::new().width(5).scroller_width(5),
                })
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        } else {
            raw_img.into()
        }
    } else {
        text(&photo.filename).color(dt.text_muted).into()
    };

    let nav_left = button(icon(icons::CHEVRON_LEFT, 18.0, Color::WHITE))
        .padding(11)
        .style(|_, s| scrim_overlay_btn(s))
        .on_press(Message::StepDetail(-1));

    let nav_right = button(icon(icons::CHEVRON_RIGHT, 18.0, Color::WHITE))
        .padding(11)
        .style(|_, s| scrim_overlay_btn(s))
        .on_press(Message::StepDetail(1));

    let stage_body = row![
        nav_left,
        container(stage_img)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .padding(12),
        nav_right,
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .padding(Padding::from([12, 18]))
    .height(Length::Fill);

    let mut stage_layers: Vec<Element<'_, Message>> = vec![stage_body.into()];
    if app.detail_zoom > 1.05 || app.detail_focus_peak {
        let hud = container(
            container(
                row![
                    if app.detail_focus_peak {
                        text("FOCUS PEAKING ON")
                            .font(FONT_MONO)
                            .size(10)
                            .color(hex(0xFBBF24))
                    } else {
                        text("").size(10)
                    },
                    if app.detail_zoom > 1.05 {
                        row![
                            text(format!("{}% Loupe · Drag to pan", (app.detail_zoom * 100.0).round() as u32))
                                .font(FONT_MONO)
                                .size(10)
                                .color(Color::WHITE),
                            button(text("Reset to Fit").font(FONT_UI_SEMIBOLD).size(10))
                                .padding(Padding::from([3, 8]))
                                .style(|_, _| button::Style {
                                    background: Some(Background::Color(hex(0xEF4444))),
                                    text_color: Color::WHITE,
                                    border: Border {
                                        radius: Radius::from(999.0),
                                        ..Default::default()
                                    },
                                    ..Default::default()
                                })
                                .on_press(Message::DetailResetPan),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center)
                    } else {
                        row![].spacing(0)
                    },
                ]
                .spacing(12),
            )
            .padding(Padding::from([6, 14]))
            .style(|_| container::Style {
                background: Some(Background::Color(rgba(14, 16, 22, 0.86))),
                border: Border {
                    color: rgba(255, 255, 255, 0.14),
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 20.0,
            left: 0.0,
        });
        stage_layers.push(hud.into());
    }

    let mut main_row = row![
        container(stack(stage_layers).width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill),
    ];

    if app.detail_show_info {
        main_row = main_row.push(detail_info_drawer(app, photo, dt));
    }

    container(
        column![top_bar, main_row.height(Length::Fill)]
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(hex(0x0B0C0F))),
        ..Default::default()
    })
    .into()
}

fn detail_info_drawer<'a>(
    app: &'a AppState,
    photo: &'a PhotoSummary,
    dt: PaletteTokens,
) -> Element<'a, Message> {
    let mut stars = row![].spacing(4);
    for s in 1..=5u8 {
        let filled = photo.rating >= s;
        stars = stars.push(
            button(icon(
                if filled {
                    icons::STAR_FILLED
                } else {
                    icons::STAR
                },
                16.0,
                if filled {
                    hex(0xFBBF24)
                } else {
                    dt.text_muted
                },
            ))
            .padding(4)
            .style(move |_, st| ghost_btn(dt, st))
            .on_press(Message::SetPhotoRating(photo.id, s)),
        );
    }

    let pick_active = photo.flag == "pick";
    let reject_active = photo.flag == "reject";

    let exif_row = |k: &'static str, v: String| {
        row![
            text(k).font(FONT_MONO).size(10).color(dt.text_muted),
            Space::new().width(Length::Fill),
            text(v).font(FONT_MONO).size(11).color(dt.text_primary),
        ]
    };

    let camera_label = photo
        .camera
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "—".to_string());
    let lens_label = photo
        .lens
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| photo.focal_mm.map(|mm| format!("{mm:.0}mm")))
        .unwrap_or_else(|| "—".to_string());
    let exposure_str = {
        let mut p = Vec::new();
        if let Some(ap) = photo.aperture {
            p.push(format!("f/{ap:.1}"));
        }
        if let Some(ref sh) = photo.shutter {
            if !sh.trim().is_empty() {
                p.push(sh.trim().to_string());
            }
        }
        if let Some(iso) = photo.iso {
            p.push(format!("ISO {iso}"));
        }
        if p.is_empty() {
            "—".to_string()
        } else {
            p.join(" · ")
        }
    };

    let detail_record = app.core.catalog.get_photo(photo.id);
    let assigned_albums: Vec<u64> = detail_record
        .as_ref()
        .map(|d| d.album_ids.clone())
        .unwrap_or_default();

    let detail_tags: &[String] = &photo.tags;
    let mut tags_row = row![].spacing(6);
    for tag in detail_tags {
        let tag_cl = tag.clone();
        tags_row = tags_row.push(
            button(
                row![
                    text(tag.clone()).font(FONT_MONO).size(10).color(dt.accent),
                    icon(icons::CLOSE, 9.0, dt.accent),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([3, 8]))
            .style(move |_, _| button::Style {
                background: Some(Background::Color(dt.accent_subtle)),
                text_color: dt.accent,
                border: Border {
                    color: dt.accent_border,
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                ..Default::default()
            })
            .on_press(Message::RemovePhotoKeyword(photo.id, tag_cl)),
        );
    }

    let albums_list = app.core.catalog.albums();
    let mut album_picker = row![].spacing(6);
    for alb in albums_list.iter().take(6) {
        let in_alb = assigned_albums.contains(&alb.id);
        album_picker = album_picker.push(
            button(
                text(if in_alb {
                    format!("✓ {}", alb.name)
                } else {
                    alb.name.clone()
                })
                .font(FONT_UI_MEDIUM)
                .size(10),
            )
            .padding(Padding::from([4, 9]))
            .style(move |_, s| card_select_btn(dt, in_alb, 999.0, s))
            .on_press(Message::AddPhotoToAlbum(photo.id, alb.id)),
        );
    }

    let drawer = column![
        text("RATING & CULLING")
            .font(FONT_MONO)
            .size(10)
            .color(dt.text_muted),
        stars,
        row![
            button(text("Pick (P)").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 8]))
                .style(move |_, s| card_select_btn(dt, pick_active, 9.0, s))
                .on_press(Message::SetPhotoFlag(photo.id, "pick".into())),
            button(text("Reject (X)").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 8]))
                .style(move |_, s| card_select_btn(dt, reject_active, 9.0, s))
                .on_press(Message::SetPhotoFlag(photo.id, "reject".into())),
            button(text("Clear").font(FONT_UI_MEDIUM).size(11))
                .padding(Padding::from([7, 10]))
                .style(move |_, s| pill_btn(dt, s))
                .on_press(Message::SetPhotoFlag(photo.id, "none".into())),
        ]
        .spacing(6),
        container(
            column![
                text("CAMERA & EXPOSURE")
                    .font(FONT_MONO)
                    .size(10)
                    .color(dt.text_muted),
                exif_row("Dimensions", format!("{} × {}", photo.width, photo.height)),
                exif_row("Folder", photo.folder_rel.clone()),
                exif_row(
                    "Captured",
                    photo
                        .captured
                        .clone()
                        .unwrap_or_else(|| photo.imported.clone()),
                ),
                exif_row("Camera", camera_label),
                exif_row("Lens", lens_label),
                exif_row("Exposure", exposure_str),
                exif_row(
                    "Status",
                    if photo.has_edits {
                        "Developed (v0.22)".to_string()
                    } else {
                        "Original Negative".to_string()
                    }
                ),
            ]
            .spacing(8),
        )
        .padding(12)
        .style(move |_| surface_box(dt, 12.0)),
        text("KEYWORDS")
            .font(FONT_MONO)
            .size(10)
            .color(dt.text_muted),
        tags_row,
        row![
            text_input("Add keyword…", &app.detail_keyword_input)
                .on_input(Message::DetailKeywordChanged)
                .on_submit(Message::DetailAddKeyword)
                .size(12)
                .padding(Padding::from([7, 10]))
                .style(move |_, s| pill_input(dt, s)),
            button(text("+ Add").font(FONT_UI_MEDIUM).size(11))
                .padding(Padding::from([7, 12]))
                .style(move |_, s| accent_subtle_pill_btn(dt, s))
                .on_press(Message::DetailAddKeyword),
        ]
        .spacing(6),
        column![
            text("ASSIGN TO ALBUM")
                .font(FONT_MONO)
                .size(10)
                .color(dt.text_muted),
            if !albums_list.is_empty() {
                Element::from(
                    scrollable(album_picker).direction(scrollable::Direction::Horizontal(
                        scrollable::Scrollbar::new().width(3).scroller_width(3),
                    )),
                )
            } else {
                text("No albums yet — create one from Library Manager (Cmd/Ctrl+L).")
                    .size(11)
                    .color(dt.text_muted)
                    .into()
            },
        ]
        .spacing(6),
        Space::new().height(Length::Fill),
        button(
            row![
                icon(icons::TRASH, 13.0, dt.danger),
                text("Move to Archive")
                    .font(FONT_UI_MEDIUM)
                    .size(12)
                    .color(dt.danger),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([9, 12]))
        .style(move |_, _| button::Style {
            background: Some(Background::Color(with_alpha(dt.danger, 0.12))),
            text_color: dt.danger,
            border: Border {
                color: with_alpha(dt.danger, 0.35),
                width: 1.0,
                radius: Radius::from(10.0),
            },
            ..Default::default()
        })
        .on_press(Message::SoftDeletePhoto(photo.id)),
    ]
    .spacing(12)
    .padding(16);

    container(scrollable(drawer).height(Length::Fill))
        .width(Length::Fixed(326.0))
        .height(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(dt.bg_elevated)),
            border: Border {
                color: dt.border_subtle,
                width: 1.0,
                radius: Radius::from(0.0),
            },
            ..Default::default()
        })
        .into()
}
