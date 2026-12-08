//! Boards Room — 1:1 with Screenshot 1 & `svelte_lite.mp4` (`01:28–01:46`).
//! Left tray with active `Slot N` pill badge, Editorial Zine Spread center fold spine,
//! Obsidian Proof Contact Sheet, tall Vertical Diptych, clickable slots, and Colophon controls.

use galleria_core::StoryboardTemplateId;
use iced::border::Radius;
use iced::mouse::{self, Cursor};
use iced::widget::canvas::{self, Action, Canvas, Geometry};
use iced::widget::{
    button, column, container, image, row, scrollable, slider, stack, text, text_input, Space,
};
use iced::{
    Alignment, Background, Border, Color, ContentFit, Element, Event, Length, Padding, Point,
    Rectangle, Shadow, Theme, Vector,
};

use crate::icons::{self, icon};
use crate::state::{AppState, Message};
use crate::theme::{
    accent_subtle_pill_btn, card_select_btn, panel_card, parse_hex_color, pill_btn, pill_input,
    primary_pill_btn, rgba, studio_slider, surface_box, PaletteTokens, FONT_DISPLAY_SEMIBOLD,
    FONT_MONO, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
};

pub fn view(app: &AppState) -> Element<'_, Message> {
    let t = app.tokens();
    let cfg = &app.board_config;
    let meta = cfg.template.meta();
    let active_slot = app.board_active_slot;
    let active_tf = app
        .board_transforms
        .get(active_slot)
        .copied()
        .unwrap_or_default();

    // ── Left Vertical Filmstrip Tray with Top Active `Slot N` Pill ────────────
    let slot_pill = container(
        text(format!("Slot {}", active_slot + 1))
            .font(FONT_MONO)
            .size(10)
            .color(t.on_accent),
    )
    .padding(Padding::from([5, 10]))
    .style(move |_| container::Style {
        background: Some(Background::Color(t.accent)),
        border: Border {
            radius: Radius::from(999.0),
            ..Default::default()
        },
        ..Default::default()
    });

    let mut tray_col = column![slot_pill].spacing(10).align_x(Alignment::Center);
    for p in app.photos.iter().take(96) {
        let assigned_idx = app.board_slot_ids.iter().position(|opt| *opt == Some(p.id));
        let thumb: Element<'_, Message> = if let Some(h) = app
            .square_thumbs
            .get(&p.id)
            .or_else(|| app.thumb_handles.get(&p.id))
        {
            image(h.clone())
                .width(Length::Fixed(50.0))
                .height(Length::Fixed(50.0))
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            container(Space::new().width(50).height(50))
                .style(move |_| surface_box(t, 12.0))
                .into()
        };

        let is_assigned = assigned_idx.is_some();
        let framed_thumb = container(thumb)
            .padding(3)
            .style(move |_| container::Style {
                background: Some(Background::Color(if is_assigned {
                    t.accent_subtle
                } else {
                    Color::TRANSPARENT
                })),
                border: Border {
                    color: if is_assigned {
                        t.accent
                    } else {
                        Color::TRANSPARENT
                    },
                    width: if is_assigned { 2.0 } else { 0.0 },
                    radius: Radius::from(14.0),
                },
                ..Default::default()
            });

        let tile_inner: Element<'_, Message> = if is_assigned {
            let badge = container(
                container(icon(icons::CHECK, 9.0, t.on_accent))
                    .width(Length::Fixed(16.0))
                    .height(Length::Fixed(16.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(t.accent)),
                        border: Border {
                            color: t.bg_elevated,
                            width: 1.5,
                            radius: Radius::from(999.0),
                        },
                        ..Default::default()
                    }),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::End)
            .align_y(Alignment::Start)
            .padding(2);
            iced::widget::stack![framed_thumb, badge]
                .width(Length::Fixed(58.0))
                .height(Length::Fixed(58.0))
                .into()
        } else {
            framed_thumb.into()
        };

        tray_col = tray_col.push(
            button(tile_inner)
                .padding(0)
                .style(|_, _| button::Style {
                    background: None,
                    ..Default::default()
                })
                .on_press(Message::AssignPhotoToActiveSlot(p.id)),
        );
    }

    let left_tray = container(
        scrollable(tray_col.padding(Padding::from([12, 8])))
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fixed(78.0))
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
    let mut actions = row![
        button(
            row![
                icon(icons::SHUFFLE, 13.0, t.text_primary),
                text("Shuffle").font(FONT_UI_MEDIUM).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(move |_, s| pill_btn(t, s))
        .on_press(Message::ShuffleBoardPhotos),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if cfg.template == StoryboardTemplateId::Carousel4x5 {
        actions = actions.push(
            button(text("3 Slides").font(FONT_UI_MEDIUM).size(12))
                .padding(Padding::from([8, 13]))
                .style(move |_, s| accent_subtle_pill_btn(t, s))
                .on_press(Message::ExportCarouselSlides),
        );
    }

    actions = actions.push(
        button(
            row![
                icon(icons::DOWNLOAD, 13.0, t.on_accent),
                text("PNG").font(FONT_UI_SEMIBOLD).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 16]))
        .style(move |_, s| primary_pill_btn(t, s))
        .on_press(Message::ExportBoardPng),
    );

    let top_bar = row![
        row![
            text("Boards")
                .font(FONT_DISPLAY_SEMIBOLD)
                .size(22)
                .color(t.text_primary),
            text(format!(
                "{} · Slot {}/{}",
                meta.name,
                active_slot + 1,
                meta.slot_count
            ))
            .font(FONT_MONO)
            .size(11)
            .color(t.text_muted),
        ]
        .spacing(12)
        .align_y(Alignment::End),
        Space::new().width(Length::Fill),
        actions,
    ]
    .align_y(Alignment::Center);

    // ── Center Editorial Sheet Preview ────────────────────────────────────────
    let paper_col = parse_hex_color(&cfg.paper_color);
    let ink_col = parse_hex_color(&cfg.ink_color);
    let muted_ink = Color::from_rgba(ink_col.r, ink_col.g, ink_col.b, 0.58);

    let (sheet_w, sheet_h) = match cfg.template {
        StoryboardTemplateId::DiptychV => (368.0f32, 460.0f32),
        StoryboardTemplateId::ContactSheet4x3 => (588.0f32, 441.0f32),
        StoryboardTemplateId::Carousel4x5 => (696.0f32, 290.0f32),
        StoryboardTemplateId::TriptychClassic => (660.0f32, 363.0f32),
        StoryboardTemplateId::TriptychHero => (660.0f32, 380.0f32),
        StoryboardTemplateId::DiptychH | StoryboardTemplateId::ZineSpread => (660.0f32, 388.0f32),
    };

    let board_img: Element<'_, Message> = if let Some(h) = app.board_preview.as_ref() {
        let img = image(h.clone())
            .width(Length::Fixed(sheet_w))
            .height(Length::Fixed(sheet_h))
            .content_fit(ContentFit::Contain);
        let overlay = Canvas::new(BoardInteractiveOverlay)
            .width(Length::Fixed(sheet_w))
            .height(Length::Fixed(sheet_h));
        stack![img, overlay]
            .width(Length::Fixed(sheet_w))
            .height(Length::Fixed(sheet_h))
            .into()
    } else {
        container(text("Composing editorial sheet…").color(muted_ink))
            .width(Length::Fixed(sheet_w))
            .height(Length::Fixed(sheet_h))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    };

    let mut sheet_col = column![].spacing(12);
    if cfg.show_header {
        sheet_col = sheet_col.push(
            row![
                text(&cfg.title)
                    .font(FONT_DISPLAY_SEMIBOLD)
                    .size(19)
                    .color(ink_col),
                Space::new().width(Length::Fill),
                text(&cfg.subtitle)
                    .font(FONT_MONO)
                    .size(10)
                    .color(muted_ink),
            ]
            .width(Length::Fixed(sheet_w))
            .align_y(Alignment::End),
        );
    }
    sheet_col = sheet_col.push(board_img);

    let sheet_card = container(sheet_col)
        .padding(Padding::from([22, 26]))
        .style(move |_| container::Style {
            background: Some(Background::Color(paper_col)),
            border: Border {
                color: Color::from_rgba(ink_col.r, ink_col.g, ink_col.b, 0.08),
                width: 1.0,
                radius: Radius::from(8.0),
            },
            shadow: Shadow {
                color: rgba(16, 12, 10, 0.16),
                offset: Vector::new(0.0, 14.0),
                blur_radius: 34.0,
            },
            ..Default::default()
        });

    let hint_pill = container(
        text("Click a slot to select · Drag inside slot to pan · Tap tray photo to assign")
            .font(FONT_UI_MEDIUM)
            .size(11)
            .color(t.text_secondary),
    )
    .padding(Padding::from([6, 14]))
    .style(move |_| surface_box(t, 999.0));

    let stage = container(
        column![sheet_card, hint_pill]
            .spacing(16)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .padding(Padding {
        top: 6.0,
        right: 18.0,
        bottom: 84.0,
        left: 18.0,
    });

    let center_col = column![top_bar, stage]
        .spacing(10)
        .padding(Padding::from([16, 20]))
        .width(Length::Fill)
        .height(Length::Fill);

    // ── Right Inspector (348px) ───────────────────────────────────────────────
    let mut tpl_col = column![text("LAYOUT TEMPLATES")
        .font(FONT_MONO)
        .size(10)
        .color(t.text_muted)]
    .spacing(7);

    for tm in app.board_templates() {
        let active = cfg.template == tm.id;
        tpl_col = tpl_col.push(
            button(
                row![
                    column![
                        text(tm.name)
                            .font(FONT_UI_SEMIBOLD)
                            .size(12)
                            .color(t.text_primary),
                        text(tm.description).size(10).color(t.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    text(format!("{}F", tm.slot_count))
                        .font(FONT_MONO)
                        .size(10)
                        .color(if active { t.accent } else { t.text_muted }),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([9, 12]))
            .style(move |_, s| card_select_btn(t, active, 12.0, s))
            .on_press(Message::SelectBoardTemplate(tm.id)),
        );
    }

    // Slot selector chips
    let mut slot_chips = row![].spacing(5);
    for idx in 0..meta.slot_count.min(6) {
        let active = idx == active_slot;
        slot_chips = slot_chips.push(
            button(text(format!("{}", idx + 1)).font(FONT_MONO).size(10))
                .padding(Padding::from([4, 9]))
                .style(move |_, s| card_select_btn(t, active, 8.0, s))
                .on_press(Message::SelectBoardSlot(idx)),
        );
    }

    let slot_box = container(
        column![
            row![
                text(format!("Slot {} Framing", active_slot + 1))
                    .font(FONT_UI_SEMIBOLD)
                    .size(12)
                    .color(t.text_primary),
                Space::new().width(Length::Fill),
                button(
                    row![
                        icon(icons::SWAP, 11.0, t.text_primary),
                        text("Swap").font(FONT_UI_MEDIUM).size(10),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([4, 9]))
                .style(move |_, s| pill_btn(t, s))
                .on_press(Message::SwapBoardSlots),
                button(icon(icons::ROTATE_CCW, 11.0, t.text_secondary))
                    .padding(Padding::from([4, 7]))
                    .style(move |_, s| pill_btn(t, s))
                    .on_press(Message::ResetBoardSlotTransform),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            slot_chips,
            board_slider(t, "Crop Zoom", active_tf.zoom, 1.0..=2.5, 0.05, format!("{:.2}×", active_tf.zoom), Message::SetBoardSlotZoom),
            board_slider(t, "Pan X", active_tf.pan_x, -1.0..=1.0, 0.05, format!("{:+.2}", active_tf.pan_x), Message::SetBoardSlotPanX),
            board_slider(t, "Pan Y", active_tf.pan_y, -1.0..=1.0, 0.05, format!("{:+.2}", active_tf.pan_y), Message::SetBoardSlotPanY),
        ]
        .spacing(8),
    )
    .padding(12)
    .style(move |_| surface_box(t, 14.0));

    let papers = [
        ("Archival", "#F7F3EA", "#1D1B18"),
        ("Ivory", "#FFFFFF", "#18181B"),
        ("Obsidian", "#141518", "#E5B454"),
        ("Warm Moss", "#EDEFE8", "#1F2620"),
    ];
    let mut paper_row = row![].spacing(6);
    for &(name, phex, ihex) in &papers {
        let active = cfg.paper_color.eq_ignore_ascii_case(phex);
        paper_row = paper_row.push(
            button(text(name).font(FONT_UI_MEDIUM).size(10))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, s| card_select_btn(t, active, 8.0, s))
                .on_press(Message::SetBoardPaper(phex.into(), ihex.into())),
        );
    }

    let colophon_col = column![
        text("EDITORIAL COLOPHON")
            .font(FONT_MONO)
            .size(10)
            .color(t.text_muted),
        text("Series Title").size(11).color(t.text_secondary),
        text_input("Autumn Monograph", &cfg.title)
            .on_input(Message::BoardTitleChanged)
            .size(12)
            .padding(Padding::from([8, 12]))
            .style(move |_, s| pill_input(t, s)),
        text("Subtitle / Edition").size(11).color(t.text_secondary),
        text_input("Series IV · Archival Pigment Prints", &cfg.subtitle)
            .on_input(Message::BoardSubtitleChanged)
            .size(12)
            .padding(Padding::from([8, 12]))
            .style(move |_, s| pill_input(t, s)),
        row![
            button(text("Show Header").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 8]))
                .style(move |_, s| card_select_btn(t, cfg.show_header, 9.0, s))
                .on_press(Message::ToggleBoardHeader),
            button(text("Plate Numbers").font(FONT_UI_MEDIUM).size(11))
                .width(Length::Fill)
                .padding(Padding::from([7, 8]))
                .style(move |_, s| card_select_btn(t, cfg.show_frame_numbers, 9.0, s))
                .on_press(Message::ToggleBoardNumbers),
        ]
        .spacing(6),
        paper_row,
        board_slider(t, "Outer Margin", cfg.margin_pct, 1.0..=10.0, 0.5, format!("{:.1}%", cfg.margin_pct), Message::SetBoardMargin),
        board_slider(t, "Gutter Gap", cfg.gap_pct, 0.5..=6.0, 0.25, format!("{:.1}%", cfg.gap_pct), Message::SetBoardGap),
        board_slider(t, "Photo Corners", cfg.corner_radius, 0.0..=24.0, 1.0, format!("{:.0}px", cfg.corner_radius), Message::SetBoardCornerRadius),
    ]
    .spacing(8);

    let right_panel = container(
        scrollable(column![tpl_col, slot_box, colophon_col].spacing(14).padding(14))
            .height(Length::Fill)
            .width(Length::Fill),
    )
    .width(Length::Fixed(348.0))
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

fn board_slider<F>(
    t: PaletteTokens,
    label: &'static str,
    val: f32,
    range: std::ops::RangeInclusive<f32>,
    step: f32,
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
            text(formatted).font(FONT_MONO).size(10).color(t.text_primary),
        ],
        slider(range, val, on_change)
            .step(step)
            .style(move |_, s| studio_slider(t, s)),
    ]
    .spacing(3)
    .into()
}

#[derive(Debug, Default)]
struct BoardDragState {
    dragging: bool,
    last_pos: Option<Point>,
}

struct BoardInteractiveOverlay;

impl canvas::Program<Message> for BoardInteractiveOverlay {
    type State = BoardDragState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> Option<Action<Message>> {
        let w = bounds.width.max(1.0);
        let h = bounds.height.max(1.0);
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position_in(bounds)?;
                state.dragging = true;
                state.last_pos = Some(pos);
                let nx = (pos.x / w).clamp(0.0, 1.0);
                let ny = (pos.y / h).clamp(0.0, 1.0);
                Some(Action::publish(Message::SelectBoardSlotAtNorm(nx, ny)).and_capture())
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if !state.dragging {
                    return None;
                }
                let pos = cursor.position_in(bounds)?;
                let prev = state.last_pos.unwrap_or(pos);
                state.last_pos = Some(pos);
                let dx = ((pos.x - prev.x) / w) * 2.4;
                let dy = ((pos.y - prev.y) / h) * 2.4;
                if dx.abs() < 0.0005 && dy.abs() < 0.0005 {
                    return Some(Action::capture());
                }
                Some(Action::publish(Message::BoardSlotPanDelta(dx, dy)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.dragging {
                    state.dragging = false;
                    state.last_pos = None;
                    Some(Action::capture())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &iced::Renderer,
        _theme: &Theme,
        _bounds: Rectangle,
        _cursor: Cursor,
    ) -> Vec<Geometry> {
        Vec::new()
    }
}
