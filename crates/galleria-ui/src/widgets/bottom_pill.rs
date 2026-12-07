//! Floating Material 3 Expressive BottomPill navigation bar (`Photos | Frame | Boards | Exhibit`).
//! Uses `iced_anim::AnimationBuilder` with spring physics for smooth active-room color/pill motion.

use std::time::Duration;

use galleria_core::Room;
use iced::border::Radius;
use iced::widget::{button, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Padding};
use iced_anim::{spring::Motion, AnimationBuilder};

use crate::icons::{self, icon};
use crate::state::Message;
use crate::theme::{floating_pill_shell, with_alpha, PaletteTokens, FONT_UI_MEDIUM};

pub fn bottom_pill<'a>(active_room: Room, tokens: PaletteTokens) -> Element<'a, Message> {
    let items: &[(Room, &'static str, &'static str)] = &[
        (Room::Photos, "Photos", icons::PHOTOS),
        (Room::Frame, "Frame", icons::FRAME),
        (Room::Boards, "Boards", icons::BOARDS),
        (Room::Exhibit, "Exhibit", icons::EXHIBIT),
    ];

    let mut bar = row![].spacing(4).align_y(Alignment::Center);
    for &(room, label, svg_icon) in items {
        let is_active = active_room == room;
        let is_exhibit_light = active_room == Room::Exhibit && !tokens.is_dark;
        let target_bg = if is_active {
            if is_exhibit_light {
                crate::theme::hex(0xEFE5D8)
            } else {
                tokens.accent_subtle
            }
        } else {
            Color::TRANSPARENT
        };
        let target_fg = if is_active {
            if is_exhibit_light {
                crate::theme::hex(0x6E5132)
            } else {
                tokens.accent
            }
        } else {
            tokens.text_secondary
        };

        let animated_item = AnimationBuilder::new(target_bg, move |bg_color| {
            let content = row![
                icon(svg_icon, 15.0, target_fg),
                text(label).font(FONT_UI_MEDIUM).size(13).color(target_fg),
            ]
            .spacing(7)
            .align_y(Alignment::Center);

            button(content)
                .padding(Padding::from([8, 16]))
                .style(move |_theme, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    let final_bg = if is_active {
                        bg_color
                    } else if hovered {
                        with_alpha(tokens.text_primary, 0.06)
                    } else {
                        bg_color
                    };
                    button::Style {
                        background: Some(Background::Color(final_bg)),
                        text_color: target_fg,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }
                })
                .on_press(Message::SwitchRoom(room))
                .into()
        })
        .animation(Motion {
            damping: 0.78,
            response: Duration::from_millis(260),
        });

        bar = bar.push(animated_item);
    }

    container(bar)
        .padding(Padding::from([6, 8]))
        .style(move |_| floating_pill_shell(tokens))
        .into()
}
