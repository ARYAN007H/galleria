//! Native Rust + `iced 0.14` desktop studio for Galleria Expressive (#71).
//!
//! Architecture:
//! - Strictly a presentation shell over `galleria-core` (LightCraft v0.22.0 + op-log catalog).
//! - 1:1 M3 Expressive visual fidelity across all 5 canonical rooms:
//!   `Photos`, `Darkroom`, `Frame`, `Boards`, `Exhibit`.
//! - Spring-animated floating `BottomPill` (`iced_anim 0.3.1`) + continuous `animate 0.8.0` zoom spring.

#![forbid(unsafe_code)]

mod compositor;
mod harness;
mod icons;
mod lan_server;
mod state;
mod theme;
mod views;
mod widgets;

use std::time::Duration;

use galleria_core::Room;
use iced::widget::{button, container, row, stack, text};
use iced::{Alignment, Element, Length, Padding, Size, Subscription, Theme};

use crate::harness::LaunchConfig;
use crate::state::{AppState, Message};
use crate::theme::{root_bg, toast_card, ThemeMode, FONT_UI, FONT_UI_MEDIUM};
use crate::widgets::bottom_pill::bottom_pill;

const FONT_PJS_REGULAR: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf");
const FONT_PJS_MEDIUM: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Medium.ttf");
const FONT_PJS_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf");
const FONT_PJS_BOLD: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Bold.ttf");
const FONT_FRAUNCES_REGULAR: &[u8] = include_bytes!("../assets/fonts/Fraunces-Regular.ttf");
const FONT_FRAUNCES_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Fraunces-SemiBold.ttf");
const FONT_JBMONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const FONT_JBMONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf");

fn main() -> iced::Result {
    let _ = env_logger::try_init();
    let cfg = LaunchConfig::from_env();

    if let Some(ref work_dir) = cfg.verify_e2e_dir {
        if let Err(err) = harness::run_e2e_verification(work_dir) {
            eprintln!("E2E VERIFICATION FAILED: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    if let Some(ref out_json) = cfg.benchmark_out {
        if let Err(err) = harness::run_benchmark(out_json) {
            eprintln!("BENCHMARK FAILED: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let boot_cfg = cfg.clone();
    iced::application(
        move || AppState::boot_with(boot_cfg.clone()),
        AppState::update,
        view_app,
    )
    .title(AppState::title)
    .subscription(subscription)
    .theme(iced_theme)
    .font(FONT_PJS_REGULAR)
    .font(FONT_PJS_MEDIUM)
    .font(FONT_PJS_SEMIBOLD)
    .font(FONT_PJS_BOLD)
    .font(FONT_FRAUNCES_REGULAR)
    .font(FONT_FRAUNCES_SEMIBOLD)
    .font(FONT_JBMONO_REGULAR)
    .font(FONT_JBMONO_MEDIUM)
    .default_font(FONT_UI)
    .window_size(Size::new(1360.0, 860.0))
    .run()
}

fn iced_theme(app: &AppState) -> Theme {
    if app.room == Room::Darkroom || app.theme_mode == ThemeMode::Dark {
        Theme::Dark
    } else {
        Theme::Light
    }
}

fn subscription(app: &AppState) -> Subscription<Message> {
    let mut subs = vec![iced::event::listen_with(|ev, status, _id| match ev {
        iced::Event::Keyboard(kev) => {
            let is_ignored = status == iced::event::Status::Ignored;
            let allow_shortcut = is_ignored
                || matches!(
                    &kev,
                    iced::keyboard::Event::KeyPressed { modifiers, .. } if modifiers.command()
                )
                || matches!(
                    &kev,
                    iced::keyboard::Event::KeyPressed {
                        key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                        ..
                    }
                );
            if allow_shortcut {
                Some(Message::KeyPressed(kev, is_ignored))
            } else {
                None
            }
        }
        _ => None,
    })];

    if app.zoom_spring.is_running() {
        subs.push(iced::window::frames().map(|_| Message::TickSpring));
    }

    if app.lan_sync_running && app.lan_server.is_some() {
        subs.push(iced::time::every(Duration::from_millis(800)).map(|_| Message::PollLanSync));
    }

    if app.room == Room::Exhibit && app.auto_walk {
        subs.push(iced::time::every(Duration::from_millis(5500)).map(|_| Message::AutoWalkTick));
    }

    if app.toast.is_some() {
        subs.push(iced::time::every(Duration::from_secs(4)).map(|_| Message::DismissToast));
    }

    Subscription::batch(subs)
}

fn view_app(app: &AppState) -> Element<'_, Message> {
    let t = app.tokens();

    let room_view: Element<'_, Message> = match app.room {
        Room::Photos => views::photos::view(app),
        Room::Darkroom => views::darkroom::view(app),
        Room::Frame => views::frame::view(app),
        Room::Boards => views::boards::view(app),
        Room::Exhibit => views::exhibit::view(app),
    };

    let base = container(room_view)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| root_bg(t));

    let mut layers: Vec<Element<'_, Message>> = vec![base.into()];

    // Floating BottomPill (visible on Photos, Frame, Boards, Exhibit; hidden in Darkroom & DetailView)
    let show_pill = app.room != Room::Darkroom && app.detail_photo_id.is_none();
    if show_pill {
        let pill_overlay = container(bottom_pill(app.room, t))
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
        layers.push(pill_overlay.into());
    }

    // Floating top-right Filter Popover in Photos room
    if app.room == Room::Photos && app.filter_popover_open && app.detail_photo_id.is_none() {
        layers.push(views::photos::filter_popover(app));
    }

    // Persistent high-visibility warning if persistent catalog storage failed on launch
    if let Some(ref warn_msg) = app.catalog_fallback_warning {
        let warn_bar = container(
            container(
                row![
                    text("TEMPORARY MEMORY MODE").font(FONT_UI_MEDIUM).size(11),
                    text(warn_msg.as_str()).font(FONT_UI).size(11),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([8, 16]))
            .style(|_| iced::widget::container::Style {
                background: Some(iced::Background::Color(iced::Color::from_rgb8(0x9A, 0x2B, 0x2B))),
                text_color: Some(iced::Color::WHITE),
                border: iced::Border {
                    radius: 999.0.into(),
                    width: 1.0,
                    color: iced::Color::from_rgb8(0xF8, 0x71, 0x71),
                },
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Start)
        .padding(Padding {
            top: 8.0,
            right: 16.0,
            bottom: 0.0,
            left: 16.0,
        });
        layers.push(warn_bar.into());
    }

    // Modal overlay
    if let Some(modal_el) = views::modals::view(app) {
        layers.push(modal_el);
    }

    // Transient toast feedback pill
    if let Some(ref msg) = app.toast {
        let toast_el = container(
            button(
                container(
                    row![text(msg).font(FONT_UI_MEDIUM).size(12)]
                        .align_y(Alignment::Center),
                )
                .padding(Padding::from([10, 18]))
                .style(move |_| toast_card(t)),
            )
            .padding(0)
            .style(|_, _| iced::widget::button::Style {
                background: None,
                text_color: iced::Color::WHITE,
                ..Default::default()
            })
            .on_press(Message::DismissToast),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Start)
        .padding(Padding {
            top: 22.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });
        layers.push(toast_el.into());
    }

    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use galleria_core::{
        parse_develop_settings, BoardConfig, FrameRecipe, SlotTransform, FRAME_TEMPLATES,
        STORYBOARD_TEMPLATES,
    };

    #[test]
    fn all_twelve_film_recipes_validate_against_lightcraft_v022() {
        let recipes = compositor::builtin_film_recipes();
        assert_eq!(recipes.len(), 12);
        for rec in &recipes {
            let parsed = parse_develop_settings(&rec.settings);
            assert!(
                parsed.is_ok(),
                "Film recipe {} failed LightCraft v0.22.0 validation: {:?}",
                rec.id,
                parsed.err()
            );
            let mut sliders = state::DevelopSliders::default();
            sliders.apply_recipe(rec, 80.0);
            let roundtrip = parse_develop_settings(&sliders.to_lightcraft_json());
            assert!(
                roundtrip.is_ok(),
                "Sliders roundtrip for {} failed: {:?}",
                rec.id,
                roundtrip.err()
            );
        }
    }

    #[test]
    fn all_eight_archival_frame_templates_compose_valid_rgba() {
        let src = compositor::RgbaBuffer::filled(320, 240, [48, 120, 168, 255]);
        assert_eq!(FRAME_TEMPLATES.len(), 8);
        for desc in FRAME_TEMPLATES {
            let mut recipe = FrameRecipe::default();
            recipe.template = desc.id;
            recipe.paper_color = desc.default_paper.to_string();
            recipe.ink_color = desc.default_ink.to_string();
            recipe.accent_color = desc.default_accent.to_string();
            recipe.border_width = desc.default_border;
            recipe.bottom_chin_extra = desc.default_chin;

            let out = compositor::compose_framed_print(&src, &recipe, 480);
            assert!(out.width >= 240 && out.height >= 240);
            assert_eq!(out.bytes.len(), (out.width * out.height * 4) as usize);
        }
    }

    #[test]
    fn all_seven_board_templates_compose_valid_rgba() {
        let plate_a = compositor::RgbaBuffer::filled(240, 180, [220, 120, 60, 255]);
        let plate_b = compositor::RgbaBuffer::filled(240, 180, [40, 140, 190, 255]);
        assert_eq!(STORYBOARD_TEMPLATES.len(), 7);
        for meta in STORYBOARD_TEMPLATES {
            let mut cfg = BoardConfig::default();
            cfg.template = meta.id;
            let slots: Vec<Option<&compositor::RgbaBuffer>> = (0..meta.slot_count)
                .map(|i| Some(if i % 2 == 0 { &plate_a } else { &plate_b }))
                .collect();
            let tfs = vec![SlotTransform::default(); meta.slot_count];
            let out = compositor::compose_board_image(&cfg, &slots, &tfs, Some(0), 640);
            assert!(out.width == 640 && out.height >= 240);
            assert_eq!(out.bytes.len(), (out.width * out.height * 4) as usize);
        }
    }

    #[test]
    fn theme_palettes_and_darkroom_tokens_resolve_cleanly() {
        for mode in [theme::ThemeMode::Light, theme::ThemeMode::Dark] {
            for pal in theme::SurfacePalette::ALL {
                for acc in theme::AccentChoice::ALL {
                    let tokens = theme::PaletteTokens::resolve(mode, pal, acc);
                    assert_eq!(tokens.is_dark, mode == theme::ThemeMode::Dark);
                }
            }
        }
        let dr = theme::PaletteTokens::darkroom();
        assert!(dr.is_dark);
    }
}
