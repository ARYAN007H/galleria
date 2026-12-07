//! Modal overlays: CommandPalette (⌘K), LibraryManager (Import + SQLite Migration + Albums),
//! SettingsPanel (Theme/6 Palettes/6 Accents/Cache/LAN Sync), ExportDialog, ChronicleAtlas, Shortcuts.

use galleria_core::Room;
use iced::border::Radius;
use iced::widget::{
    button, column, container, row, scrollable, slider, space, text, text_input, Column, Row,
};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use crate::icons::{self, icon};
use crate::state::{ActiveModal, AppState, ExportFormatChoice, Message};
use crate::theme::{
    accent_subtle_pill_btn, card_select_btn, ghost_btn, modal_backdrop, panel_card, pill_btn,
    pill_input, primary_pill_btn, studio_slider, surface_box, AccentChoice, PaletteTokens,
    SurfacePalette, ThemeMode, FONT_DISPLAY, FONT_MONO, FONT_UI, FONT_UI_BOLD, FONT_UI_MEDIUM,
    FONT_UI_SEMIBOLD,
};

pub fn view(app: &AppState) -> Option<Element<'_, Message>> {
    let modal = app.modal?;
    let t = app.tokens();

    let card: Element<'_, Message> = match modal {
        ActiveModal::CommandPalette => view_command_palette(app, t),
        ActiveModal::LibraryManager => view_library_manager(app, t),
        ActiveModal::Settings => view_settings(app, t),
        ActiveModal::Export => view_export_dialog(app, t),
        ActiveModal::ChronicleAtlas => view_chronicle_atlas(app, t),
        ActiveModal::Shortcuts => view_shortcuts(t),
    };

    Some(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .padding(28)
            .style(|_| modal_backdrop())
            .into(),
    )
}

fn modal_header<'a>(title: &'static str, t: PaletteTokens) -> Element<'a, Message> {
    row![
        text(title)
            .font(FONT_DISPLAY)
            .size(22)
            .color(t.text_primary),
        space::horizontal(),
        button(icon(icons::CLOSE, 15.0, t.text_secondary))
            .padding(8)
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::OpenModal(None)),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn view_command_palette(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let q = app.command_query.to_ascii_lowercase();
    let commands: Vec<(&str, &str, Message)> = vec![
        ("Go to Photos Wall", "G", Message::SwitchRoom(Room::Photos)),
        ("Open Darkroom", "D", Message::SwitchRoom(Room::Darkroom)),
        ("Open Frame Atelier", "F", Message::SwitchRoom(Room::Frame)),
        ("Open Storyboards", "B", Message::SwitchRoom(Room::Boards)),
        ("Enter Exhibit Gallery", "E", Message::SwitchRoom(Room::Exhibit)),
        ("Import Photograph Folder", "Folder", Message::ImportFolderDialog),
        ("Migrate Legacy v0.27 SQLite DB", "Read-Only", Message::MigrateSqliteDialog),
        ("Toggle Light / Dark Theme", "Theme", Message::ToggleThemeMode),
        ("Open Chronicle Atlas", "Analytics", Message::OpenModal(Some(ActiveModal::ChronicleAtlas))),
        ("Export Zero-Cloud LAN Sync Bundle", "LAN", Message::ExportLanSyncBundle),
        ("Undo Last Op-Log Action", "⌘Z", Message::UndoCatalog),
        ("Keyboard Shortcuts", "?", Message::OpenModal(Some(ActiveModal::Shortcuts))),
    ];

    let mut list = Column::new().spacing(6);
    for (label, hint, msg) in commands {
        if q.is_empty() || label.to_ascii_lowercase().contains(&q) {
            list = list.push(
                button(
                    row![
                        text(label).font(FONT_UI_MEDIUM).size(13).color(t.text_primary),
                        space::horizontal(),
                        text(hint).font(FONT_MONO).size(11).color(t.text_muted),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([10, 14]))
                .width(Length::Fill)
                .style(move |_, s| card_select_btn(t, false, 12.0, s))
                .on_press(msg),
            );
        }
    }

    container(
        column![
            modal_header("Command Palette", t),
            text_input("Type a room or studio command...", &app.command_query)
                .on_input(Message::CommandQueryChanged)
                .padding(11)
                .font(FONT_UI)
                .size(14)
                .style(move |_, s| pill_input(t, s)),
            scrollable(list).height(Length::Fixed(320.0)),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fixed(520.0))
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn view_library_manager(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let stats = app.core.catalog.stats();
    let albums = app.core.catalog.albums();

    let stat_box = container(
        row![
            stat_pill("PHOTOS", format!("{}", stats.active_photos), t),
            stat_pill("ALBUMS", format!("{}", stats.album_count), t),
            stat_pill("JOURNAL SEQ", format!("#{}", stats.journal_seq), t),
            stat_pill("LOG OPS", format!("{}", stats.log_records), t),
        ]
        .spacing(10),
    )
    .padding(12)
    .width(Length::Fill)
    .style(move |_| surface_box(t, 14.0));

    let mut album_list = Column::new().spacing(6);
    album_list = album_list.push(
        button(
            row![
                text("All Photographs").font(FONT_UI_MEDIUM).size(12),
                space::horizontal(),
                text(format!("{}", stats.active_photos))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_muted),
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 12]))
        .width(Length::Fill)
        .style(move |_, s| card_select_btn(t, app.selected_album_id.is_none(), 10.0, s))
        .on_press(Message::SelectAlbum(None)),
    );
    for alb in albums {
        let active = app.selected_album_id == Some(alb.id);
        album_list = album_list.push(
            button(
                row![
                    text(alb.name).font(FONT_UI_MEDIUM).size(12),
                    space::horizontal(),
                    text(format!("{}", alb.photo_count))
                        .font(FONT_MONO)
                        .size(11)
                        .color(t.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([8, 12]))
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, active, 10.0, s))
            .on_press(Message::SelectAlbum(Some(alb.id))),
        );
    }

    container(
        column![
            modal_header("Library & Op-Log Catalog", t),
            stat_box,
            row![
                button(text("Import Folder").font(FONT_UI_SEMIBOLD).size(12).color(t.on_accent))
                    .padding(Padding::from([9, 16]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::ImportFolderDialog),
                button(text("Migrate v0.27 SQLite DB").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([9, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::MigrateSqliteDialog),
                button(text("Load Sample Plates").font(FONT_UI_MEDIUM).size(12).color(t.accent))
                    .padding(Padding::from([9, 14]))
                    .style(move |_, s| accent_subtle_pill_btn(t, s))
                    .on_press(Message::ImportSamplePlates),
            ]
            .spacing(8),
            text("ALBUMS").font(FONT_MONO).size(10).color(t.text_muted),
            row![
                text_input("New album name...", &app.new_album_name)
                    .on_input(Message::CreateAlbumInputChanged)
                    .on_submit(Message::CreateAlbumSubmit)
                    .padding(9)
                    .font(FONT_UI)
                    .size(13)
                    .style(move |_, s| pill_input(t, s)),
                button(text("Create").font(FONT_UI_SEMIBOLD).size(12).color(t.on_accent))
                    .padding(Padding::from([9, 16]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::CreateAlbumSubmit),
            ]
            .spacing(8),
            scrollable(album_list).height(Length::Fixed(180.0)),
            text(format!("Catalog path: {}", app.library_dir.display()))
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
        ]
        .spacing(12),
    )
    .padding(22)
    .width(Length::Fixed(580.0))
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn view_settings(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut palettes = Row::new().spacing(6);
    for p in SurfacePalette::ALL {
        let active = app.surface_palette == p;
        let sw = p.swatch_color();
        palettes = palettes.push(
            button(
                column![
                    container(space().width(18).height(18)).style(move |_| container::Style {
                        background: Some(Background::Color(sw)),
                        border: Border {
                            color: t.border_strong,
                            width: 1.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }),
                    text(p.label()).font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .padding(8)
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, active, 12.0, s))
            .on_press(Message::SetPalette(p)),
        );
    }

    let mut accents = Row::new().spacing(6);
    for a in AccentChoice::ALL {
        let active = app.accent == a;
        let sw = a.color(app.theme_mode == ThemeMode::Dark);
        accents = accents.push(
            button(
                column![
                    container(space().width(16).height(16)).style(move |_| container::Style {
                        background: Some(Background::Color(sw)),
                        border: Border {
                            radius: Radius::from(999.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                    text(a.label()).font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(5)
                .align_x(Alignment::Center),
            )
            .padding(8)
            .width(Length::Fill)
            .style(move |_, s| card_select_btn(t, active, 12.0, s))
            .on_press(Message::SetAccent(a)),
        );
    }

    let (cache_entries, cache_bytes) = app.core.thumbnails.mem_usage();

    container(
        column![
            modal_header("Studio Settings", t),
            text("APPEARANCE").font(FONT_MONO).size(10).color(t.text_muted),
            row![
                button(text("Light Mode").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 16]))
                    .width(Length::Fill)
                    .style(move |_, s| card_select_btn(t, app.theme_mode == ThemeMode::Light, 12.0, s))
                    .on_press(Message::ToggleThemeMode),
                button(text("Dark Mode").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 16]))
                    .width(Length::Fill)
                    .style(move |_, s| card_select_btn(t, app.theme_mode == ThemeMode::Dark, 12.0, s))
                    .on_press(Message::ToggleThemeMode),
            ]
            .spacing(8),
            text("SURFACE PALETTE").font(FONT_MONO).size(10).color(t.text_muted),
            palettes,
            text("ACCENT COLOR").font(FONT_MONO).size(10).color(t.text_muted),
            accents,
            text("DISPOSABLE PREVIEW CACHE").font(FONT_MONO).size(10).color(t.text_muted),
            row![
                text(format!(
                    "{cache_entries} decoded thumbs · {:.1} MiB in RAM",
                    cache_bytes as f64 / (1024.0 * 1024.0)
                ))
                .font(FONT_MONO)
                .size(11)
                .color(t.text_secondary),
                space::horizontal(),
                button(text("Clear Cache").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([7, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ClearPreviewCache),
            ]
            .align_y(Alignment::Center),
            text("ZERO-CLOUD LAN SYNC (LWW OP-BATCH)")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            row![
                button(text("Export LAN Bundle").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 14]))
                    .width(Length::Fill)
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ExportLanSyncBundle),
                button(text("Merge Peer Bundle").font(FONT_UI_MEDIUM).size(12).color(t.accent))
                    .padding(Padding::from([8, 14]))
                    .width(Length::Fill)
                    .style(move |_, s| accent_subtle_pill_btn(t, s))
                    .on_press(Message::ImportLanSyncBundle),
            ]
            .spacing(8),
            text(format!("Engine: {}", galleria_core::ENGINE_VERSION))
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
        ]
        .spacing(12),
    )
    .padding(22)
    .width(Length::Fixed(560.0))
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn view_export_dialog(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut fmts = Row::new().spacing(6);
    for f in ExportFormatChoice::ALL {
        let active = app.export_format == f;
        fmts = fmts.push(
            button(text(f.label()).font(FONT_UI_MEDIUM).size(11))
                .padding(Padding::from([8, 8]))
                .width(Length::Fill)
                .style(move |_, s| card_select_btn(t, active, 10.0, s))
                .on_press(Message::SetExportFormat(f)),
        );
    }

    let edges: &[(u32, &str)] = &[(0, "Native"), (4096, "4096px"), (2560, "2560px"), (1920, "1920px")];
    let mut edge_row = Row::new().spacing(6);
    for &(px, lbl) in edges {
        let active = app.export_long_edge == px;
        edge_row = edge_row.push(
            button(text(lbl).font(FONT_MONO).size(11))
                .padding(Padding::from([7, 8]))
                .width(Length::Fill)
                .style(move |_, s| card_select_btn(t, active, 10.0, s))
                .on_press(Message::SetExportLongEdge(px)),
        );
    }

    let spaces: &[(&str, &str)] = &[
        ("srgb", "sRGB"),
        ("display-p3", "Display P3"),
        ("adobe-rgb", "Adobe RGB"),
    ];
    let mut cs_row = Row::new().spacing(6);
    for &(id, lbl) in spaces {
        let active = app.export_color_space == id;
        cs_row = cs_row.push(
            button(text(lbl).font(FONT_UI_MEDIUM).size(11))
                .padding(Padding::from([7, 8]))
                .width(Length::Fill)
                .style(move |_, s| card_select_btn(t, active, 10.0, s))
                .on_press(Message::SetExportColorSpace(id.into())),
        );
    }

    container(
        column![
            modal_header("Export Photograph", t),
            text("FORMAT").font(FONT_MONO).size(10).color(t.text_muted),
            fmts,
            row![
                text("QUALITY").font(FONT_MONO).size(10).color(t.text_muted),
                space::horizontal(),
                text(format!("{}%", app.export_quality))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_primary),
            ],
            slider(60.0..=100.0, app.export_quality as f32, |v| {
                Message::SetExportQuality(v.round() as u8)
            })
            .step(1.0_f32)
            .style(move |_, s| studio_slider(t, s)),
            text("MAX LONG EDGE").font(FONT_MONO).size(10).color(t.text_muted),
            edge_row,
            text("COLOR SPACE").font(FONT_MONO).size(10).color(t.text_muted),
            cs_row,
            row![
                button(text("Write .XMP Sidecar").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([10, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::WriteXmpSidecar),
                space::horizontal(),
                button(
                    text("Export via LightCraft v0.22.0")
                        .font(FONT_UI_SEMIBOLD)
                        .size(13)
                        .color(t.on_accent)
                )
                .padding(Padding::from([10, 18]))
                .style(move |_, s| primary_pill_btn(t, s))
                .on_press(Message::RunExportDialog),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(22)
    .width(Length::Fixed(520.0))
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn view_chronicle_atlas(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let buckets = app.chronicle_buckets();
    let gear = app.gear_analytics();
    let clusters = app.geo_clusters();

    let mut timeline = Column::new().spacing(6);
    for b in buckets.into_iter().rev().take(8) {
        timeline = timeline.push(
            row![
                text(b.month_key).font(FONT_MONO).size(12).color(t.text_primary),
                space::horizontal(),
                text(format!("{} photos", b.count))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.accent),
            ]
            .align_y(Alignment::Center),
        );
    }

    let mut cams = Column::new().spacing(6);
    if gear.cameras.is_empty() {
        cams = cams.push(
            text("No camera EXIF recorded yet")
                .font(FONT_UI)
                .size(12)
                .color(t.text_muted),
        );
    } else {
        for (cam, cnt) in gear.cameras.into_iter().take(6) {
            cams = cams.push(row![
                text(cam).font(FONT_UI_MEDIUM).size(12),
                space::horizontal(),
                text(format!("{cnt}")).font(FONT_MONO).size(11).color(t.text_muted),
            ]);
        }
    }

    container(
        column![
            modal_header("Chronicle & Gear Atlas", t),
            row![
                stat_pill("TOTAL", format!("{}", gear.total_photos), t),
                stat_pill("DEVELOPED", format!("{}", gear.edited_photos), t),
                stat_pill("GEO CLUSTERS", format!("{}", clusters.len()), t),
            ]
            .spacing(10),
            container(
                column![
                    text("TIMELINE").font(FONT_MONO).size(10).color(t.text_muted),
                    timeline,
                ]
                .spacing(8)
            )
            .padding(12)
            .width(Length::Fill)
            .style(move |_| surface_box(t, 14.0)),
            container(
                column![
                    text("CAMERA BODIES").font(FONT_MONO).size(10).color(t.text_muted),
                    cams,
                ]
                .spacing(8)
            )
            .padding(12)
            .width(Length::Fill)
            .style(move |_| surface_box(t, 14.0)),
        ]
        .spacing(12),
    )
    .padding(22)
    .width(Length::Fixed(520.0))
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn view_shortcuts(t: PaletteTokens) -> Element<'static, Message> {
    let items: &[(&str, &str)] = &[
        ("⌘ / Ctrl + K", "Command Palette"),
        ("⌘ / Ctrl + Z", "Undo Op-Log Action"),
        ("⌘ / Ctrl + S", "Save Darkroom Edits"),
        ("\\  /  Y", "Original / Split Compare"),
        ("1 – 5  /  0", "Rate Photo 1–5 Stars / Clear"),
        ("P  /  X", "Pick / Reject Flag"),
        ("← / →", "Previous / Next Photo"),
        ("Space", "Toggle Exhibit Auto Walk"),
        ("Esc", "Close Modal / Return to Wall"),
    ];

    let mut col = Column::new().spacing(8);
    for &(k, desc) in items {
        col = col.push(
            row![
                text(k).font(FONT_MONO).size(12).color(t.accent),
                space::horizontal(),
                text(desc).font(FONT_UI).size(12).color(t.text_primary),
            ]
            .align_y(Alignment::Center),
        );
    }

    container(
        column![
            modal_header("Keyboard Shortcuts", t),
            col,
            button(text("Done").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([8, 16]))
                .style(move |_, s| ghost_btn(t, s))
                .on_press(Message::OpenModal(None)),
        ]
        .spacing(14),
    )
    .padding(22)
    .width(Length::Fixed(440.0))
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn stat_pill<'a>(label: &'static str, value: String, t: PaletteTokens) -> Element<'a, Message> {
    container(
        column![
            text(label).font(FONT_MONO).size(9).color(t.text_muted),
            text(value).font(FONT_UI_BOLD).size(18).color(t.text_primary),
        ]
        .spacing(3),
    )
    .padding(Padding::from([8, 12]))
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(t.bg_elevated)),
        border: Border {
            color: t.border_subtle,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        ..Default::default()
    })
    .into()
}
