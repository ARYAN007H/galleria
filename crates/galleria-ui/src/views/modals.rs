//! Studio Modals — 1:1 with `svelte_lite.mp4`:
//! - `Appearance & Library` Settings (Light/Dark cards, 6 Tonal Surfaces, 6 Accent dots,
//!   Dynamic Photo Accent, Frameless Window Controls, Library & Folders, XMP, Zero-Cloud LAN Sync
//!   with scannable `qr_code_canvas` + Pairing PIN, LightCraft v0.22.0 status, Storage bar, Tour)
//! - 5-Step Interactive Welcome Walkthrough Tour (`WelcomeTour`)
//! - Film Recipe QR Share Card (`RecipeQrCard`)
//! - Command Palette (`⌘K`), Library Manager, Export Dialog, Chronicle/Atlas/Gear, Shortcuts.

use galleria_core::{Room, ENGINE_VERSION};
use iced::border::Radius;
use iced::widget::{
    button, column, container, row, scrollable, slider, text, text_input, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::icons::{self, icon};
use crate::state::{
    ActiveModal, AppState, ExportFormatChoice, Message, WindowControlsMode,
};
use crate::theme::{
    accent_subtle_pill_btn, card_select_btn, ghost_btn, modal_backdrop, panel_card,
    pill_btn, pill_input, primary_pill_btn, studio_slider, surface_box, tab_btn, AccentChoice,
    PaletteTokens, SurfacePalette, ThemeMode, FONT_DISPLAY_SEMIBOLD, FONT_MONO, FONT_UI_BOLD,
    FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};
use crate::widgets::qr_code::qr_code_canvas;

pub fn view(app: &AppState) -> Option<Element<'_, Message>> {
    let modal = app.modal?;
    let t = app.tokens();

    let card: Element<'_, Message> = match modal {
        ActiveModal::CommandPalette => modal_command_palette(app, t),
        ActiveModal::LibraryManager => modal_library_manager(app, t),
        ActiveModal::Settings => modal_settings(app, t),
        ActiveModal::Export => modal_export(app, t),
        ActiveModal::ChronicleAtlas => modal_chronicle_atlas(app, t),
        ActiveModal::Shortcuts => modal_shortcuts(t),
        ActiveModal::WelcomeTour => modal_welcome_tour(app, t),
        ActiveModal::RecipeQrCard => modal_recipe_qr_card(app, t),
        ActiveModal::BatchSync => modal_batch_sync(app, t),
    };

    Some(
        container(card)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .padding(24)
            .style(|_| modal_backdrop())
            .into(),
    )
}

fn modal_header(t: PaletteTokens, title: &'static str, subtitle: &'static str) -> Element<'static, Message> {
    row![
        column![
            text(title)
                .font(FONT_DISPLAY_SEMIBOLD)
                .size(20)
                .color(t.text_primary),
            text(subtitle).size(11).color(t.text_muted),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        button(icon(icons::CLOSE, 15.0, t.text_secondary))
            .padding(7)
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::OpenModal(None)),
    ]
    .align_y(Alignment::Center)
    .into()
}

// ── 1. Appearance & Library Settings (1:1 svelte_lite.mp4 00:29–00:47) ───────

fn modal_settings(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    // Theme Light / Dark cards
    let theme_cards = row![
        button(
            row![
                icon(icons::SUN, 16.0, if app.theme_mode == ThemeMode::Light { t.accent } else { t.text_muted }),
                column![
                    text("Daylight Light").font(FONT_UI_SEMIBOLD).size(12).color(t.text_primary),
                    text("Archival matte paper").size(10).color(t.text_muted),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([10, 12]))
        .style(move |_, s| card_select_btn(t, app.theme_mode == ThemeMode::Light, 12.0, s))
        .on_press(if app.theme_mode == ThemeMode::Dark {
            Message::ToggleThemeMode
        } else {
            Message::DismissToast
        }),
        button(
            row![
                icon(icons::MOON, 16.0, if app.theme_mode == ThemeMode::Dark { t.accent } else { t.text_muted }),
                column![
                    text("Atelier Dark").font(FONT_UI_SEMIBOLD).size(12).color(t.text_primary),
                    text("Low-glare neutral dark").size(10).color(t.text_muted),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([10, 12]))
        .style(move |_, s| card_select_btn(t, app.theme_mode == ThemeMode::Dark, 12.0, s))
        .on_press(if app.theme_mode == ThemeMode::Light {
            Message::ToggleThemeMode
        } else {
            Message::DismissToast
        }),
    ]
    .spacing(10);

    // 6 Tonal Surface Palette Cards
    let mut pal_row1 = row![].spacing(8);
    for &pal in &SurfacePalette::ALL[0..3] {
        let active = app.surface_palette == pal;
        let sw = pal.swatch_color();
        pal_row1 = pal_row1.push(
            button(
                row![
                    container(Space::new().width(16).height(16)).style(move |_| container::Style {
                        background: Some(Background::Color(sw)),
                        border: Border {
                            color: t.border_strong,
                            width: 1.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }),
                    text(pal.label()).font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(move |_, s| card_select_btn(t, active, 10.0, s))
            .on_press(Message::SetPalette(pal)),
        );
    }
    let mut pal_row2 = row![].spacing(8);
    for &pal in &SurfacePalette::ALL[3..6] {
        let active = app.surface_palette == pal;
        let sw = pal.swatch_color();
        pal_row2 = pal_row2.push(
            button(
                row![
                    container(Space::new().width(16).height(16)).style(move |_| container::Style {
                        background: Some(Background::Color(sw)),
                        border: Border {
                            color: t.border_strong,
                            width: 1.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }),
                    text(pal.label()).font(FONT_UI_MEDIUM).size(11),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(move |_, s| card_select_btn(t, active, 10.0, s))
            .on_press(Message::SetPalette(pal)),
        );
    }

    // 10 Accent Swatches (2 symmetrical rows of 5)
    let build_acc_row = |slice: &[AccentChoice]| {
        let mut r = row![].spacing(6);
        for &acc in slice {
            let active = app.accent == acc;
            let sw = acc.color(t.is_dark);
            r = r.push(
                button(
                    column![
                        container(Space::new().width(18).height(18)).style(move |_| container::Style {
                            background: Some(Background::Color(sw)),
                            border: Border {
                                color: if active { Color::WHITE } else { Color::TRANSPARENT },
                                width: if active { 2.0 } else { 0.0 },
                                radius: Radius::from(999.0),
                            },
                            ..Default::default()
                        }),
                        text(acc.label()).font(FONT_UI_MEDIUM).size(10),
                    ]
                    .spacing(4)
                    .align_x(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([7, 4]))
                .style(move |_, s| card_select_btn(t, active, 10.0, s))
                .on_press(Message::SetAccent(acc)),
            );
        }
        r
    };
    let acc_row1 = build_acc_row(&AccentChoice::ALL[0..5]);
    let acc_row2 = build_acc_row(&AccentChoice::ALL[5..10]);

    // Dynamic Photo Accent & Frameless Window Controls
    let dyn_toggle = button(
        row![
            column![
                text("Dynamic Photo Accent")
                    .font(FONT_UI_SEMIBOLD)
                    .size(12)
                    .color(t.text_primary),
                text("Subtly tint active controls from dominant midtones in Detail & Exhibit")
                    .size(10)
                    .color(t.text_muted),
            ]
            .spacing(2),
            Space::new().width(Length::Fill),
            text(if app.dynamic_photo_accent { "ON" } else { "OFF" })
                .font(FONT_MONO)
                .size(10)
                .color(if app.dynamic_photo_accent {
                    t.accent
                } else {
                    t.text_muted
                }),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([9, 12]))
    .style(move |_, s| card_select_btn(t, app.dynamic_photo_accent, 11.0, s))
    .on_press(Message::ToggleDynamicPhotoAccent);

    let mut wc_row = row![].spacing(4);
    for &m in &WindowControlsMode::ALL {
        let active = app.window_controls_mode == m;
        wc_row = wc_row.push(
            button(text(m.label()).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetWindowControlsMode(m)),
        );
    }
    let wc_shell = container(wc_row)
        .padding(3)
        .style(move |_| surface_box(t, 10.0));

    // Zero-Cloud LAN Sync with Live Scannable QR Code + Pairing PIN
    let qr_payload = app.lan_pairing_uri();
    let lan_host = app
        .lan_server
        .as_ref()
        .and_then(|s| s.host.clone())
        .unwrap_or_else(|| "auto-detect".to_string());
    let lan_peer = app
        .lan_server
        .as_ref()
        .and_then(|s| s.connected_peer())
        .unwrap_or_else(|| "Waiting for peer…".to_string());
    let lan_card = container(
        row![
            container(qr_code_canvas(&qr_payload, 114.0))
                .padding(6)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::WHITE)),
                    border: Border {
                        radius: Radius::from(10.0),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            column![
                row![
                    icon(icons::WIFI, 14.0, if app.lan_sync_running { t.success } else { t.text_muted }),
                    text("Zero-Cloud LAN Sync")
                        .font(FONT_UI_SEMIBOLD)
                        .size(13)
                        .color(t.text_primary),
                    Space::new().width(Length::Fill),
                    button(
                        text(if app.lan_sync_running { "Listening" } else { "Start" })
                            .font(FONT_MONO)
                            .size(10)
                    )
                    .padding(Padding::from([4, 9]))
                    .style(move |_, s| card_select_btn(t, app.lan_sync_running, 999.0, s))
                    .on_press(Message::ToggleLanSyncServer),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text("Scan from Galleria Android on the same Wi-Fi to merge op-log ratings, flags & LightCraft grades.")
                    .size(10)
                    .color(t.text_muted),
                row![
                    text("PAIRING PIN").font(FONT_MONO).size(9).color(t.text_muted),
                    text(&app.lan_sync_pin)
                        .font(FONT_MONO)
                        .size(18)
                        .color(t.accent),
                    Space::new().width(Length::Fill),
                    text(format!(":{port} · {lan_host}", port = app.lan_sync_port))
                        .font(FONT_MONO)
                        .size(9)
                        .color(t.text_muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(format!("Peer: {lan_peer}"))
                    .font(FONT_MONO)
                    .size(9)
                    .color(if app.lan_server.as_ref().and_then(|s| s.connected_peer()).is_some() {
                        t.success
                    } else {
                        t.text_muted
                    }),
                row![
                    button(text("Copy Pairing URI").font(FONT_UI_MEDIUM).size(10))
                        .padding(Padding::from([5, 9]))
                        .style(move |_, s| pill_btn(t, s))
                        .on_press(Message::CopyLanPairingUri),
                    button(text("Export Bundle").font(FONT_UI_MEDIUM).size(10))
                        .padding(Padding::from([5, 9]))
                        .style(move |_, s| pill_btn(t, s))
                        .on_press(Message::ExportLanSyncBundle),
                    button(text("Import Bundle").font(FONT_UI_MEDIUM).size(10))
                        .padding(Padding::from([5, 9]))
                        .style(move |_, s| accent_subtle_pill_btn(t, s))
                        .on_press(Message::ImportLanSyncBundle),
                ]
                .spacing(6),
            ]
            .spacing(5)
            .width(Length::Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
    )
    .padding(12)
    .style(move |_| surface_box(t, 14.0));

    // LightCraft Engine Status + Real Measured Disk Storage & Cache Quota Bar
    let stats = app.core.catalog.stats();
    let (lib_b, cache_b) = app.measure_storage_bytes();
    let lib_kb = (lib_b / 1024).max(1);
    let cache_kb = (cache_b / 1024).max(1);
    let total_kb = lib_kb + cache_kb;
    let free_kb = (total_kb / 2).max(2048);
    let sum_kb = total_kb + free_kb;
    let lib_p = (((lib_kb * 100) / sum_kb) as u16).max(2);
    let cache_p = (((cache_kb * 100) / sum_kb) as u16).max(2);
    let free_p = 100u16.saturating_sub(lib_p + cache_p).max(2);
    let lib_mb = lib_b as f64 / (1024.0 * 1024.0);
    let cache_mb = cache_b as f64 / (1024.0 * 1024.0);

    let storage_card = container(
        column![
            row![
                text("ENGINE & STORAGE QUOTA")
                    .font(FONT_MONO)
                    .size(10)
                    .color(t.text_muted),
                Space::new().width(Length::Fill),
                text(format!("LightCraft {ENGINE_VERSION} · Op-Log Active"))
                    .font(FONT_MONO)
                    .size(10)
                    .color(t.success),
            ],
            // 3-segment measured disk usage bar (Library+OpLog / Preview Cache / Headroom)
            container(
                row![
                    container(Space::new().width(Length::FillPortion(lib_p)).height(8)).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(t.accent)),
                            ..Default::default()
                        }
                    }),
                    container(Space::new().width(Length::FillPortion(cache_p)).height(8)).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(t.warning)),
                            ..Default::default()
                        }
                    }),
                    container(Space::new().width(Length::FillPortion(free_p)).height(8)).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(t.bg_surface_hover)),
                            ..Default::default()
                        }
                    }),
                ]
                .spacing(2),
            )
            .padding(2)
            .style(move |_| container::Style {
                background: Some(Background::Color(t.bg_base)),
                border: Border {
                    radius: Radius::from(999.0),
                    ..Default::default()
                },
                ..Default::default()
            }),
            row![
                text(format!(
                    "{} photos · Lib {:.2} MiB · Cache {:.2} MiB ({} thumbs)",
                    stats.active_photos,
                    lib_mb,
                    cache_mb,
                    app.thumb_handles.len()
                ))
                    .font(FONT_MONO)
                    .size(10)
                    .color(t.text_secondary),
                Space::new().width(Length::Fill),
                button(text("Clear Cache").font(FONT_UI_MEDIUM).size(10))
                    .padding(Padding::from([4, 10]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ClearPreviewCache),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .padding(12)
    .style(move |_| surface_box(t, 14.0));

    let footer_actions = row![
        button(text("Manage Library & Folders").font(FONT_UI_MEDIUM).size(11))
            .padding(Padding::from([8, 12]))
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::OpenModal(Some(ActiveModal::LibraryManager))),
        button(text("Migrate Legacy SQLite").font(FONT_UI_MEDIUM).size(11))
            .padding(Padding::from([8, 12]))
            .style(move |_, s| pill_btn(t, s))
            .on_press(Message::MigrateSqliteDialog),
        Space::new().width(Length::Fill),
        button(text("Replay Tour").font(FONT_UI_MEDIUM).size(11))
            .padding(Padding::from([8, 14]))
            .style(move |_, s| accent_subtle_pill_btn(t, s))
            .on_press(Message::OpenWelcomeTour),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut settings_tabs = row![].spacing(4);
    for (idx, lbl) in [
        "Appearance & Sync",
        "Workspace & Library",
        "LAN Diagnostics",
    ]
    .into_iter()
    .enumerate()
    {
        let active = app.settings_tab == idx;
        settings_tabs = settings_tabs.push(
            button(text(lbl).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetSettingsTab(idx)),
        );
    }
    let settings_tab_bar = container(settings_tabs)
        .padding(3)
        .style(move |_| surface_box(t, 10.0));

    let scroll_col = match app.settings_tab {
        1 => column![
            text("FRAMELESS WINDOW CONTROLS").font(FONT_MONO).size(10).color(t.text_muted),
            wc_shell,
            dyn_toggle,
            storage_card,
            footer_actions,
        ],
        2 => column![
            lan_card,
            container(
                column![
                    text("PAIRING URI (RFC-1918 & ANDROID CLIENT)").font(FONT_MONO).size(10).color(t.text_muted),
                    text(qr_payload).font(FONT_MONO).size(10).color(t.text_secondary),
                    text(format!("UDP Discovery Port: 47832 (GALLERIA_DISCOVER_V1) · TCP Port: {}", app.lan_sync_port))
                        .font(FONT_MONO)
                        .size(10)
                        .color(t.text_muted),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(12)
            .style(move |_| surface_box(t, 12.0)),
            footer_actions,
        ],
        _ => column![
            text("THEME MODE").font(FONT_MONO).size(10).color(t.text_muted),
            theme_cards,
            text("TONAL SURFACE PALETTE").font(FONT_MONO).size(10).color(t.text_muted),
            pal_row1,
            pal_row2,
            text("ACCENT COLOR").font(FONT_MONO).size(10).color(t.text_muted),
            acc_row1,
            acc_row2,
            dyn_toggle,
            text("FRAMELESS WINDOW CONTROLS").font(FONT_MONO).size(10).color(t.text_muted),
            wc_shell,
            lan_card,
            storage_card,
            footer_actions,
        ],
    };

    let body = column![
        modal_header(
            t,
            "Appearance & Library",
            "Material 3 Expressive surfaces, Zero-Cloud LAN Sync, and LightCraft engine",
        ),
        settings_tab_bar,
        scrollable(
            scroll_col
                .spacing(10)
                .padding(Padding {
                    top: 2.0,
                    right: 6.0,
                    bottom: 4.0,
                    left: 0.0,
                }),
        )
        .height(Length::Fixed(510.0)),
    ]
    .spacing(10);

    container(body)
        .width(Length::Fixed(620.0))
        .padding(22)
        .style(move |_| panel_card(t, 22.0))
        .into()
}

// ── 2. 5-Step Welcome Walkthrough Modal ──────────────────────────────────────

fn modal_welcome_tour(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let steps: [(&str, &str, &str); 5] = [
        (
            "01 / 05 · EXPRESSIVE ARCHIVE",
            "Welcome to Galleria Expressive",
            "A native Rust archival studio built on LightCraft v0.22.0 and an append-only op-log catalog. Browse edge-to-edge Expressive rows, Museum Wall mats, or inspect focus peaking in the full-bleed Detail Lightbox.",
        ),
        (
            "02 / 05 · DARKROOM ENGINE",
            "Non-Destructive 16-Bit Darkroom",
            "Every slider, Tone Curve spline, 4-wheel Color Grade, Film Recipe, 3D LUT, and Lens Blur bokeh focal plane renders directly in Rust with zero cloud round-trips and full Lightroom .xmp compatibility.",
        ),
        (
            "03 / 05 · FRAME ATELIER & PRINT LAB",
            "Archival Mats & Soft Proofing",
            "Prepare gallery-ready Leica, Fujifilm, Polaroid, Hasselblad, or 35mm film-strip prints, then soft-proof against Hahnemühle Cotton Rag, Baryta, CMYK Press, or Newsprint with 300 DPI bleed telemetry.",
        ),
        (
            "04 / 05 · EDITORIAL BOARDS & EXHIBIT",
            "Curate Monographs & Live Walls",
            "Compose diptychs, triptychs, zine spreads, contact sheets, and 3-slide Instagram carousels in Boards, or step into Exhibit for ambient spotlight walls and self-contained HTML Monographs.",
        ),
        (
            "05 / 05 · ZERO-CLOUD LAN SYNC",
            "Private Desktop ↔ Android Sync",
            "Pair Galleria Desktop and Galleria Android over local Wi-Fi using a scannable QR code and 6-digit PIN. Your photographs and edits never touch a third-party server.",
        ),
    ];

    let step = app.tour_step.min(4);
    let (kicker, title, desc) = steps[step];

    let mut dots = row![].spacing(6).align_y(Alignment::Center);
    for i in 0..5 {
        let active = i == step;
        dots = dots.push(
            button(
                container(Space::new().width(if active { 22 } else { 7 }).height(7)).style(
                    move |_| container::Style {
                        background: Some(Background::Color(if active {
                            t.accent
                        } else {
                            t.border_strong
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
            .on_press(Message::TourSetStep(i)),
        );
    }

    container(
        column![
            row![
                text(kicker).font(FONT_MONO).size(10).color(t.accent),
                Space::new().width(Length::Fill),
                button(icon(icons::CLOSE, 14.0, t.text_muted))
                    .padding(6)
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::OpenModal(None)),
            ]
            .align_y(Alignment::Center),
            text(title)
                .font(FONT_DISPLAY_SEMIBOLD)
                .size(24)
                .color(t.text_primary),
            text(desc).size(13).color(t.text_secondary),
            Space::new().height(10),
            row![
                dots,
                Space::new().width(Length::Fill),
                if step > 0 {
                    button(text("Back").font(FONT_UI_MEDIUM).size(12))
                        .padding(Padding::from([8, 14]))
                        .style(move |_, s| pill_btn(t, s))
                        .on_press(Message::TourSetStep(step - 1))
                } else {
                    button(text("Skip").font(FONT_UI_MEDIUM).size(12))
                        .padding(Padding::from([8, 14]))
                        .style(move |_, s| ghost_btn(t, s))
                        .on_press(Message::OpenModal(None))
                },
                button(
                    text(if step == 4 { "Enter Studio" } else { "Next →" })
                        .font(FONT_UI_SEMIBOLD)
                        .size(12)
                )
                .padding(Padding::from([8, 18]))
                .style(move |_, s| primary_pill_btn(t, s))
                .on_press(Message::TourSetStep(step + 1)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(24)
    .style(move |_| panel_card(t, 22.0))
    .into()
}

// ── 3. Film Recipe QR Share Card Modal ───────────────────────────────────────

fn modal_recipe_qr_card(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let s = &app.sliders;
    let display_title = if !app.recipe_card_title.trim().is_empty() {
        app.recipe_card_title.clone()
    } else {
        s.active_recipe_id
            .as_deref()
            .and_then(|id| app.film_recipes.iter().find(|r| r.id == id))
            .map(|r| format!("{} ({})", r.name, r.stock_code))
            .unwrap_or_else(|| "Custom LightCraft Recipe".to_string())
    };

    let payload = serde_json::to_string(&serde_json::json!({
        "t": display_title,
        "exp": (s.exposure * 100.0).round() / 100.0,
        "con": s.contrast,
        "temp": s.temp,
        "sat": s.saturation,
        "vib": s.vibrance,
        "lut": app.darkroom_lut.core_id(),
    }))
    .unwrap_or_else(|_| "galleria://recipe".to_string());

    container(
        column![
            modal_header(t, "Film Recipe QR Card", "Scan from Galleria Mobile to import this exact develop grade"),
            row![
                container(qr_code_canvas(&payload, 162.0))
                    .padding(10)
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::WHITE)),
                        border: Border {
                            radius: Radius::from(14.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                column![
                    text("RECIPE CARD TITLE").font(FONT_MONO).size(9).color(t.text_muted),
                    text_input("Custom LightCraft Recipe", &app.recipe_card_title)
                        .on_input(Message::SetRecipeTitle)
                        .size(13)
                        .padding(Padding::from([7, 10]))
                        .style(move |_, st| pill_input(t, st)),
                    text(format!("Temp {:.0}K · Tint {:+.0}", s.temp, s.tint))
                        .font(FONT_MONO)
                        .size(11)
                        .color(t.text_secondary),
                    text(format!(
                        "Exp {:+.2} · Con {:+.0} · Hi {:+.0} · Sh {:+.0}",
                        s.exposure, s.contrast, s.highlights, s.shadows
                    ))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_secondary),
                    text(format!(
                        "Clarity {:+.0} · Vib {:+.0} · Grain {:.0}",
                        s.clarity, s.vibrance, s.grain_amount
                    ))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_secondary),
                    Space::new().height(6),
                    row![
                        button(text("Copy Recipe JSON").font(FONT_UI_MEDIUM).size(11))
                            .padding(Padding::from([7, 12]))
                            .style(move |_, st| accent_subtle_pill_btn(t, st))
                            .on_press(Message::CopyRecipeJson),
                        button(text("Save QR PNG").font(FONT_UI_MEDIUM).size(11))
                            .padding(Padding::from([7, 12]))
                            .style(move |_, st| primary_pill_btn(t, st))
                            .on_press(Message::ExportRecipeQrPng),
                    ]
                    .spacing(6),
                ]
                .spacing(6)
                .width(Length::Fill),
            ]
            .spacing(18)
            .align_y(Alignment::Center),
        ]
        .spacing(16),
    )
    .width(Length::Fixed(540.0))
    .padding(22)
    .style(move |_| panel_card(t, 22.0))
    .into()
}

fn modal_batch_sync(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let f = &app.batch_sync_flags;
    let items: [(u8, &str, bool); 12] = [
        (0, "White Balance", f.wb),
        (1, "Basic Tone", f.tone),
        (2, "Tone Curve", f.curve),
        (3, "Clarity / Dehaze", f.effects),
        (4, "HSL & B&W Mix", f.mixer),
        (5, "Color Grading", f.grading),
        (6, "Sharpen / Noise", f.detail),
        (7, "Vignette & Grain", f.vignette_grain),
        (8, "Optics & Geometry", f.optics_geom),
        (9, "Calibration & LUT", f.calibration),
        (10, "Crop & Rotate", f.crop),
        (11, "Local Masks & Heal", f.masks),
    ];

    let mut grid = column![].spacing(6);
    for chunk in items.chunks(3) {
        let mut r = row![].spacing(6);
        for &(bit, lbl, on) in chunk {
            r = r.push(
                button(
                    row![
                        container(
                            text(if on { "✓" } else { "" })
                                .font(FONT_MONO)
                                .size(10)
                                .color(t.on_accent),
                        )
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(move |_| container::Style {
                            background: Some(Background::Color(if on {
                                t.accent
                            } else {
                                Color::TRANSPARENT
                            })),
                            border: Border {
                                color: if on { t.accent } else { t.border_strong },
                                width: 1.5,
                                radius: Radius::from(4.0),
                            },
                            ..Default::default()
                        }),
                        text(lbl).font(FONT_UI_MEDIUM).size(11).color(t.text_primary),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| card_select_btn(t, on, 10.0, s))
                .on_press(Message::ToggleBatchSyncFlag(bit)),
            );
        }
        grid = grid.push(r);
    }

    let target_desc = if app.selected_photo_ids.is_empty() {
        format!("Apply checked groups to all {} photos in view", app.photos.len())
    } else {
        format!("Apply checked groups to {} selected photos", app.selected_photo_ids.len())
    };

    container(
        column![
            modal_header(t, "Sync Develop Adjustments", "Select which LightCraft sections to propagate"),
            text(target_desc).font(FONT_MONO).size(10).color(t.accent),
            grid,
            row![
                Space::new().width(Length::Fill),
                button(text("Cancel").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::OpenModal(None)),
                button(text("Sync Selected").font(FONT_UI_SEMIBOLD).size(12))
                    .padding(Padding::from([8, 18]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::ApplyBatchSync),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(22)
    .style(move |_| panel_card(t, 20.0))
    .into()
}

// ── 4. Command Palette (⌘K) ──────────────────────────────────────────────────

fn modal_command_palette(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let q = app.command_query.to_ascii_lowercase();
    let commands: Vec<(&str, &str, Message)> = vec![
        ("Switch to Photos Room", "Room · Gallery", Message::SwitchRoom(Room::Photos)),
        ("Switch to Darkroom Studio", "Room · LightCraft v0.22.0", Message::SwitchRoom(Room::Darkroom)),
        ("Switch to Frame Atelier", "Room · Archival Mats & Print Lab", Message::SwitchRoom(Room::Frame)),
        ("Switch to Boards", "Room · Editorial Storyboards", Message::SwitchRoom(Room::Boards)),
        ("Switch to Exhibit Wall", "Room · Museum Presentation", Message::SwitchRoom(Room::Exhibit)),
        ("Save Darkroom Adjustments", "Darkroom · Ctrl+S", Message::SaveDarkroomEdits),
        ("Sync Develop Across Photos…", "Darkroom · Batch Sync", Message::OpenBatchSyncModal),
        ("Open Recipe QR Share Card", "Darkroom · Mobile Sync", Message::OpenRecipeQrCard),
        ("Load Custom .cube 3D LUT…", "Darkroom · Color Grade", Message::LoadCustomCubeLutDialog),
        ("Export Framed 16-Bit TIFF Print…", "Frame · Archival 16-bit", Message::ExportFramedPrintTiff16),
        ("Export Master Photograph…", "Export · JPEG/PNG/TIFF/AVIF", Message::OpenModal(Some(ActiveModal::Export))),
        ("Manage Library, Albums & Cache", "Library · Op-Log", Message::OpenModal(Some(ActiveModal::LibraryManager))),
        ("Import Photograph Folder…", "Library · Op-Log", Message::ImportFolderDialog),
        ("Migrate Legacy SQLite Library…", "Library · Read-Only Import", Message::MigrateSqliteDialog),
        ("Toggle Light / Dark Theme", "Appearance", Message::ToggleThemeMode),
        ("Open Appearance & LAN Sync Settings", "Settings", Message::OpenModal(Some(ActiveModal::Settings))),
        ("Open Chronicle, Atlas & Gear Analytics", "Analytics", Message::OpenModal(Some(ActiveModal::ChronicleAtlas))),
        ("Replay Welcome Studio Tour", "Onboarding", Message::OpenWelcomeTour),
        ("Keyboard Shortcuts", "Help · ?", Message::OpenModal(Some(ActiveModal::Shortcuts))),
    ];

    let mut list = column![].spacing(6);
    for (label, hint, msg) in commands {
        if !q.is_empty()
            && !label.to_ascii_lowercase().contains(&q)
            && !hint.to_ascii_lowercase().contains(&q)
        {
            continue;
        }
        list = list.push(
            button(
                row![
                    text(label)
                        .font(FONT_UI_MEDIUM)
                        .size(13)
                        .color(t.text_primary),
                    Space::new().width(Length::Fill),
                    text(hint).font(FONT_MONO).size(10).color(t.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([10, 14]))
            .style(move |_, s| card_select_btn(t, false, 10.0, s))
            .on_press(msg),
        );
    }

    container(
        column![
            modal_header(t, "Command Palette", "Jump between rooms, tools, and op-log actions"),
            text_input("Type a command…", &app.command_query)
                .on_input(Message::CommandQueryChanged)
                .size(13)
                .padding(Padding::from([10, 14]))
                .style(move |_, s| pill_input(t, s)),
            scrollable(list).height(Length::Fixed(340.0)),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(20)
    .style(move |_| panel_card(t, 20.0))
    .into()
}

// ── 5. Library Manager ───────────────────────────────────────────────────────

fn modal_library_manager(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let stats = app.core.catalog.stats();
    let roots = &app.core.domain.state().library_roots;
    let albums = app.core.catalog.albums();
    let (lib_b, cache_b) = app.measure_storage_bytes();

    let mut lib_tabs = row![].spacing(4);
    for (idx, lbl) in ["Folders & Import", "Albums", "Cache & Migration"]
        .into_iter()
        .enumerate()
    {
        let active = app.library_tab == idx;
        lib_tabs = lib_tabs.push(
            button(text(lbl).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetLibraryTab(idx)),
        );
    }
    let lib_tab_bar = container(lib_tabs)
        .padding(3)
        .style(move |_| surface_box(t, 10.0));

    let mut root_col = column![].spacing(6);
    for r in roots {
        root_col = root_col.push(
            container(
                text(r).font(FONT_MONO).size(11).color(t.text_secondary),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 12]))
            .style(move |_| surface_box(t, 10.0)),
        );
    }
    if roots.is_empty() {
        root_col = root_col.push(text("No folders watched yet.").size(12).color(t.text_muted));
    }

    let mut album_col = column![].spacing(6);
    for al in &albums {
        let active = app.selected_album_id == Some(al.id);
        album_col = album_col.push(
            button(
                row![
                    text(al.name.clone()).font(FONT_UI_MEDIUM).size(12).color(t.text_primary),
                    Space::new().width(Length::Fill),
                    text(format!("{} plates", al.photo_count))
                        .font(FONT_MONO)
                        .size(10)
                        .color(t.text_muted),
                ]
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 12]))
            .style(move |_, s| card_select_btn(t, active, 10.0, s))
            .on_press(Message::SelectAlbum(Some(al.id))),
        );
    }
    if albums.is_empty() {
        album_col = album_col.push(text("No albums created yet.").size(12).color(t.text_muted));
    }

    let tab_body: Element<'_, Message> = match app.library_tab {
        1 => column![
            text("ALBUMS (CLICK TO FILTER GALLERY)").font(FONT_MONO).size(10).color(t.text_muted),
            scrollable(album_col).height(Length::Fixed(150.0)),
            row![
                text_input("Album title…", &app.new_album_name)
                    .on_input(Message::CreateAlbumInputChanged)
                    .on_submit(Message::CreateAlbumSubmit)
                    .size(12)
                    .padding(Padding::from([8, 12]))
                    .style(move |_, s| pill_input(t, s)),
                button(text("Create").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 16]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::CreateAlbumSubmit),
            ]
            .spacing(8),
        ]
        .spacing(10)
        .into(),
        2 => column![
            container(
                column![
                    row![
                        text("Library & Op-Log Dir").font(FONT_UI_MEDIUM).size(11).color(t.text_secondary),
                        Space::new().width(Length::Fill),
                        text(format!("{:.2} MiB", lib_b as f64 / 1_048_576.0)).font(FONT_MONO).size(11).color(t.text_primary),
                    ],
                    row![
                        text("Disposable Preview Cache").font(FONT_UI_MEDIUM).size(11).color(t.text_secondary),
                        Space::new().width(Length::Fill),
                        text(format!("{:.2} MiB ({} handles)", cache_b as f64 / 1_048_576.0, app.thumb_handles.len()))
                            .font(FONT_MONO)
                            .size(11)
                            .color(t.text_primary),
                    ],
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding(12)
            .style(move |_| surface_box(t, 12.0)),
            row![
                button(text("Clear Preview Cache").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([9, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ClearPreviewCache),
                button(text("Migrate Legacy SQLite…").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([9, 14]))
                    .style(move |_, s| accent_subtle_pill_btn(t, s))
                    .on_press(Message::MigrateSqliteDialog),
            ]
            .spacing(8),
            row![
                button(text("Export LAN Sync Bundle…").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ExportLanSyncBundle),
                button(text("Import LAN Sync Bundle…").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ImportLanSyncBundle),
            ]
            .spacing(8),
        ]
        .spacing(12)
        .into(),
        _ => column![
            row![
                button(text("Import Folder…").font(FONT_UI_SEMIBOLD).size(12))
                    .padding(Padding::from([9, 16]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::ImportFolderDialog),
                button(text("Load Sample Plates").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([9, 14]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ImportSamplePlates),
                button(text("Migrate Legacy SQLite…").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([9, 14]))
                    .style(move |_, s| accent_subtle_pill_btn(t, s))
                    .on_press(Message::MigrateSqliteDialog),
            ]
            .spacing(8),
            text("WATCHED LIBRARY FOLDERS")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            scrollable(root_col).height(Length::Fixed(110.0)),
            text("CREATE SMART / MANUAL ALBUM")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            row![
                text_input("Album title…", &app.new_album_name)
                    .on_input(Message::CreateAlbumInputChanged)
                    .on_submit(Message::CreateAlbumSubmit)
                    .size(12)
                    .padding(Padding::from([8, 12]))
                    .style(move |_, s| pill_input(t, s)),
                button(text("Create").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([8, 16]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::CreateAlbumSubmit),
            ]
            .spacing(8),
        ]
        .spacing(10)
        .into(),
    };

    container(
        column![
            modal_header(
                t,
                "Library & Op-Log Catalog",
                "Zero-lock append-only catalog with instant undo and disposable preview cache",
            ),
            row![
                stat_pill(t, "PHOTOS", format!("{}", stats.active_photos)),
                stat_pill(t, "ALBUMS", format!("{}", stats.album_count)),
                stat_pill(t, "CACHED", format!("{}", app.thumb_handles.len())),
            ]
            .spacing(10),
            lib_tab_bar,
            tab_body,
        ]
        .spacing(12),
    )
    .width(Length::Fixed(600.0))
    .padding(22)
    .style(move |_| panel_card(t, 20.0))
    .into()
}

// ── 6. Export Dialog ─────────────────────────────────────────────────────────

fn modal_export(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let mut fmt_row = row![].spacing(6);
    for &f in &ExportFormatChoice::ALL {
        let active = app.export_format == f;
        fmt_row = fmt_row.push(
            button(text(f.label()).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([8, 6]))
                .style(move |_, s| card_select_btn(t, active, 10.0, s))
                .on_press(Message::SetExportFormat(f)),
        );
    }

    let mut cs_row = row![].spacing(6);
    for (id, lbl) in [
        ("srgb", "sRGB"),
        ("display_p3", "Display P3"),
        ("adobe_rgb", "Adobe RGB"),
    ] {
        let active = app.export_color_space == id;
        cs_row = cs_row.push(
            button(text(lbl).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 8]))
                .style(move |_, s| card_select_btn(t, active, 10.0, s))
                .on_press(Message::SetExportColorSpace(id.to_string())),
        );
    }

    let mut edge_row = row![].spacing(6);
    for (px, lbl) in [(0u32, "Full Res"), (3840, "4K"), (2048, "2048px"), (1200, "Web")] {
        let active = app.export_long_edge == px;
        edge_row = edge_row.push(
            button(text(lbl).font(FONT_MONO).size(10))
                .width(Length::Fill)
                .padding(Padding::from([7, 6]))
                .style(move |_, s| card_select_btn(t, active, 9.0, s))
                .on_press(Message::SetExportLongEdge(px)),
        );
    }

    container(
        column![
            modal_header(
                t,
                "Export Master Photograph",
                "Full-resolution LightCraft v0.22.0 color-managed pipeline",
            ),
            text("FORMAT").font(FONT_MONO).size(10).color(t.text_muted),
            fmt_row,
            text("COLOR SPACE")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            cs_row,
            text("OUTPUT RESOLUTION")
                .font(FONT_MONO)
                .size(10)
                .color(t.text_muted),
            edge_row,
            row![
                text("Quality").font(FONT_UI_MEDIUM).size(12).color(t.text_secondary),
                slider(60.0..=100.0, app.export_quality as f32, |v| {
                    Message::SetExportQuality(v.round() as u8)
                })
                .step(1.0_f32)
                .style(move |_, s| studio_slider(t, s)),
                text(format!("{}%", app.export_quality))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.text_primary),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                button(
                    row![
                        text("Preserve HDR").font(FONT_UI_MEDIUM).size(11).color(t.text_primary),
                        Space::new().width(Length::Fill),
                        text(if app.export_preserve_hdr { "ON" } else { "OFF" })
                            .font(FONT_MONO)
                            .size(10)
                            .color(if app.export_preserve_hdr { t.accent } else { t.text_muted }),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| card_select_btn(t, app.export_preserve_hdr, 10.0, s))
                .on_press(Message::ToggleExportPreserveHdr),
                button(
                    row![
                        text("Write .XMP Sidecar").font(FONT_UI_MEDIUM).size(11).color(t.text_primary),
                        Space::new().width(Length::Fill),
                        text(if app.export_write_xmp { "ON" } else { "OFF" })
                            .font(FONT_MONO)
                            .size(10)
                            .color(if app.export_write_xmp { t.accent } else { t.text_muted }),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(move |_, s| card_select_btn(t, app.export_write_xmp, 10.0, s))
                .on_press(Message::ToggleExportWriteXmp),
            ]
            .spacing(8),
            row![
                Space::new().width(Length::Fill),
                button(text("Cancel").font(FONT_UI_MEDIUM).size(12))
                    .padding(Padding::from([9, 16]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::OpenModal(None)),
                button(text("Export File…").font(FONT_UI_SEMIBOLD).size(12))
                    .padding(Padding::from([9, 20]))
                    .style(move |_, s| primary_pill_btn(t, s))
                    .on_press(Message::RunExportDialog),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(520.0))
    .padding(22)
    .style(move |_| panel_card(t, 20.0))
    .into()
}

// ── 7. Chronicle, Atlas & Gear Analytics ─────────────────────────────────────

fn modal_chronicle_atlas(app: &AppState, t: PaletteTokens) -> Element<'_, Message> {
    let buckets = app.chronicle_buckets();
    let gear = app.gear_analytics();
    let clusters = app.geo_clusters();

    let mut tabs = row![].spacing(4);
    for (idx, lbl) in ["Timeline", "Cameras & Lenses", "Geo Atlas"]
        .into_iter()
        .enumerate()
    {
        let active = app.chronicle_tab == idx;
        tabs = tabs.push(
            button(text(lbl).font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, s| tab_btn(t, active, s))
                .on_press(Message::SetChronicleTab(idx)),
        );
    }
    let tab_bar = container(tabs)
        .padding(3)
        .style(move |_| surface_box(t, 10.0));

    let mut ch_col = column![text("CHRONICLE TIMELINE")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(6);
    for b in buckets.iter().take(12) {
        ch_col = ch_col.push(
            row![
                text(b.month_key.clone()).font(FONT_UI_MEDIUM).size(12).color(t.text_primary),
                Space::new().width(Length::Fill),
                text(format!("{} plates", b.count))
                    .font(FONT_MONO)
                    .size(11)
                    .color(t.accent),
            ]
            .align_y(Alignment::Center),
        );
    }
    if buckets.is_empty() {
        ch_col = ch_col.push(text("No dated photographs yet.").size(11).color(t.text_muted));
    }

    let mut gear_col = column![text("CAMERAS & LENSES")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(6);
    for (name, count) in gear.cameras.iter().take(6) {
        gear_col = gear_col.push(row![
            text(name.clone()).font(FONT_UI_MEDIUM).size(12).color(t.text_primary),
            Space::new().width(Length::Fill),
            text(format!("{count} · body")).font(FONT_MONO).size(11).color(t.accent),
        ]);
    }
    for (name, count) in gear.lenses.iter().take(6) {
        gear_col = gear_col.push(row![
            text(name.clone()).font(FONT_UI_MEDIUM).size(11).color(t.text_secondary),
            Space::new().width(Length::Fill),
            text(format!("{count} · lens")).font(FONT_MONO).size(10).color(t.text_muted),
        ]);
    }
    if gear.cameras.is_empty() && gear.lenses.is_empty() {
        gear_col = gear_col.push(text("Import EXIF-tagged RAW/JPEG files for camera stats.").size(11).color(t.text_muted));
    }

    let mut geo_col = column![text("GEOGRAPHY CLUSTERS")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(6);
    for c in clusters.iter().take(10) {
        geo_col = geo_col.push(row![
            column![
                text(c.label.clone()).font(FONT_UI_MEDIUM).size(12).color(t.text_primary),
                text(format!("{:.3}°, {:.3}°", c.lat, c.lon))
                    .font(FONT_MONO)
                    .size(9)
                    .color(t.text_muted),
            ]
            .spacing(1),
            Space::new().width(Length::Fill),
            text(format!("{} plates", c.photo_ids.len()))
                .font(FONT_MONO)
                .size(11)
                .color(t.accent),
        ]
        .align_y(Alignment::Center));
    }
    if clusters.is_empty() {
        geo_col = geo_col.push(text("No GPS EXIF coordinates indexed yet.").size(11).color(t.text_muted));
    }

    let tab_panel = match app.chronicle_tab {
        1 => scrollable(gear_col).height(Length::Fixed(240.0)),
        2 => scrollable(geo_col).height(Length::Fixed(240.0)),
        _ => scrollable(ch_col).height(Length::Fixed(240.0)),
    };

    container(
        column![
            modal_header(
                t,
                "Chronicle, Atlas & Gear",
                "Catalog insights computed directly from the op-log index",
            ),
            row![
                stat_pill(t, "MONTHS", format!("{}", buckets.len())),
                stat_pill(t, "CAMERAS", format!("{}", gear.cameras.len())),
                stat_pill(t, "GEO CLUSTERS", format!("{}", clusters.len())),
            ]
            .spacing(10),
            tab_bar,
            container(tab_panel).padding(12).style(move |_| surface_box(t, 12.0)),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(560.0))
    .padding(22)
    .style(move |_| panel_card(t, 20.0))
    .into()
}

// ── 8. Keyboard Shortcuts ────────────────────────────────────────────────────

fn modal_shortcuts(t: PaletteTokens) -> Element<'static, Message> {
    let rows = [
        ("⌘K / Ctrl+K", "Open Command Palette"),
        ("Ctrl+Z / Shift+Z", "Undo / Redo op-log catalog transaction"),
        ("Ctrl+S", "Save Darkroom adjustments to op-log"),
        ("\\", "Compare Original in Darkroom"),
        ("Y", "Toggle draggable Before/After Split"),
        ("I", "Toggle DetailView EXIF & Culling drawer"),
        ("1–5 / 0", "Rate photograph 1–5 stars (or clear)"),
        ("P / X", "Flag Pick or Reject"),
        ("← / →", "Step previous / next plate"),
        ("Space", "Toggle Exhibit Auto Walk"),
        ("Esc", "Close modal, Lightbox, or exit Darkroom"),
    ];

    let mut col = column![modal_header(t, "Keyboard Shortcuts", "Fast studio navigation & culling")].spacing(8);
    for (k, d) in rows {
        col = col.push(
            row![
                container(text(k).font(FONT_MONO).size(11).color(t.accent))
                    .padding(Padding::from([4, 9]))
                    .style(move |_| surface_box(t, 8.0)),
                Space::new().width(Length::Fill),
                text(d).font(FONT_UI_MEDIUM).size(12).color(t.text_primary),
            ]
            .align_y(Alignment::Center),
        );
    }

    container(col)
        .width(Length::Fixed(480.0))
        .padding(22)
        .style(move |_| panel_card(t, 20.0))
        .into()
}

fn stat_pill(t: PaletteTokens, label: &'static str, val: String) -> Element<'static, Message> {
    container(
        column![
            text(label).font(FONT_MONO).size(9).color(t.text_muted),
            text(val).font(FONT_UI_BOLD).size(18).color(t.text_primary),
        ]
        .spacing(2),
    )
    .width(Length::Fill)
    .padding(Padding::from([10, 12]))
    .style(move |_| surface_box(t, 12.0))
    .into()
}
