//! Minimalist 24x24 geometric vector icons rendered via `iced::widget::svg`.

use iced::widget::svg;
use iced::{Color, Length};

pub fn icon<'a>(svg_data: &'static str, size: f32, color: Color) -> svg::Svg<'a> {
    svg::Svg::new(svg::Handle::from_memory(svg_data.as_bytes()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

macro_rules! icon_svg {
    ($name:ident, $body:expr) => {
        pub const $name: &str = concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        );
    };
}

macro_rules! icon_svg_filled {
    ($name:ident, $body:expr) => {
        pub const $name: &str = concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        );
    };
}

icon_svg!(PHOTOS, r#"<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="M4 17l5-5 4 4 3-3 4 4"/>"#);
icon_svg!(FRAME, r#"<path d="M6 3v18M18 3v18M3 6h18M3 18h18"/>"#);
icon_svg!(BOARDS, r#"<rect x="3" y="3" width="8" height="8" rx="1.5"/><rect x="13" y="3" width="8" height="8" rx="1.5"/><rect x="3" y="13" width="8" height="8" rx="1.5"/><rect x="13" y="13" width="8" height="8" rx="1.5"/>"#);
icon_svg!(EXHIBIT, r#"<rect x="5" y="4" width="14" height="16" rx="2"/><path d="M2 7v10M22 7v10"/>"#);
icon_svg!(SEARCH, r#"<circle cx="11" cy="11" r="7"/><path d="M16.5 16.5L21 21"/>"#);
icon_svg!(FOLDER_PLUS, r#"<path d="M3 6a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z"/><path d="M12 10v6M9 13h6"/>"#);
icon_svg!(SLIDERS, r#"<path d="M4 6h16M4 12h16M4 18h16"/><circle cx="9" cy="6" r="2"/><circle cx="15" cy="12" r="2"/><circle cx="10" cy="18" r="2"/>"#);
icon_svg!(SUN, r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#);
icon_svg!(MOON, r#"<path d="M20 14.5A8 8 0 1 1 9.5 4 6.5 6.5 0 0 0 20 14.5z"/>"#);
icon_svg!(LAMP, r#"<path d="M8 4h8l2 8H6l2-8zM12 12v8M8 20h8"/>"#);
icon_svg!(SETTINGS, r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.01a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"#);
icon_svg!(ARROW_LEFT, r#"<path d="M19 12H5M11 6l-6 6 6 6"/>"#);
icon_svg!(CHEVRON_LEFT, r#"<path d="M15 5l-7 7 7 7"/>"#);
icon_svg!(CHEVRON_RIGHT, r#"<path d="M9 5l7 7-7 7"/>"#);
icon_svg!(CHEVRON_DOWN, r#"<path d="M6 9l6 6 6-6"/>"#);
icon_svg!(EYE, r#"<path d="M2 12s4-6 10-6 10 6 10 6-4 6-10 6-10-6-10-6z"/><circle cx="12" cy="12" r="2.5"/>"#);
icon_svg!(SPLIT, r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 2v20"/>"#);
icon_svg!(UNDO, r#"<path d="M9 7L4 12l5 5"/><path d="M4 12h11a5 5 0 0 1 0 10h-2"/>"#);
icon_svg!(REDO, r#"<path d="M15 7l5 5-5 5"/><path d="M20 12H9a5 5 0 0 0 0 10h2"/>"#);
icon_svg!(SAVE, r#"<path d="M5 3h11l3 3v15H5V3z"/><path d="M8 3v6h8V3M8 21v-7h8v7"/>"#);
icon_svg!(DOWNLOAD, r#"<path d="M12 3v12M7 11l5 5 5-5M4 20h16"/>"#);
icon_svg!(SPARKLES, r#"<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3z"/>"#);
icon_svg!(ROTATE_CCW, r#"<path d="M4 12a8 8 0 1 0 2.3-5.6L4 9"/><path d="M4 4v5h5"/>"#);
icon_svg!(COPY, r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#);
icon_svg!(PASTE, r#"<rect x="5" y="4" width="14" height="17" rx="2"/><path d="M9 2h6v4H9V2z"/>"#);
icon_svg!(SYNC, r#"<path d="M4 12a8 8 0 0 1 13.7-5.6L20 9M20 4v5h-5"/><path d="M20 12a8 8 0 0 1-13.7 5.6L4 15M4 20v-5h5"/>"#);
icon_svg!(FILM, r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4"/>"#);
icon_svg!(CROP, r#"<path d="M6 2v14a2 2 0 0 0 2 2h14"/><path d="M18 22V8a2 2 0 0 0-2-2H2"/>"#);
icon_svg!(LAYERS, r#"<path d="M12 3l9 5-9 5-9-5 9-5z"/><path d="M3 13l9 5 9-5"/><path d="M3 17l9 5 9-5"/>"#);
icon_svg!(HEAL, r#"<rect x="6" y="6" width="12" height="12" rx="6"/><circle cx="10" cy="10" r="1"/><circle cx="14" cy="14" r="1"/>"#);
icon_svg!(HISTORY, r#"<circle cx="12" cy="12" r="8"/><path d="M12 8v4l3 2"/>"#);
icon_svg!(SHUFFLE, r#"<path d="M4 7h4l8 10h4M17 4l3 3-3 3M4 17h4l2-2.5M14 9.5L16 7h4M17 14l3 3-3 3"/>"#);
icon_svg!(PLAY, r#"<polygon points="7 5 19 12 7 19 7 5"/>"#);
icon_svg!(PAUSE, r#"<rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/>"#);
icon_svg!(HEART, r#"<path d="M12 20s-7-4.5-8.5-8.8A4.8 4.8 0 0 1 12 6.8a4.8 4.8 0 0 1 8.5 4.4C19 15.5 12 20 12 20z"/>"#);
icon_svg_filled!(HEART_FILLED, r#"<path d="M12 20s-7-4.5-8.5-8.8A4.8 4.8 0 0 1 12 6.8a4.8 4.8 0 0 1 8.5 4.4C19 15.5 12 20 12 20z"/>"#);
icon_svg!(STAR, r#"<polygon points="12 3 14.9 9 21 9.8 16.5 14 17.6 20.5 12 17.3 6.4 20.5 7.5 14 3 9.8 9.1 9 12 3"/>"#);
icon_svg_filled!(STAR_FILLED, r#"<polygon points="12 3 14.9 9 21 9.8 16.5 14 17.6 20.5 12 17.3 6.4 20.5 7.5 14 3 9.8 9.1 9 12 3"/>"#);
icon_svg!(CHECK, r#"<path d="M5 13l4 4L19 7"/>"#);
icon_svg!(CLOSE, r#"<path d="M6 6l12 12M18 6L6 18"/>"#);
icon_svg!(SWAP, r#"<path d="M4 8h16M16 4l4 4-4 4M20 16H4M8 12l-4 4 4 4"/>"#);
icon_svg!(COMPASS, r#"<circle cx="12" cy="12" r="9"/><polygon points="15.5 8.5 13.5 13.5 8.5 15.5 10.5 10.5 15.5 8.5"/>"#);
icon_svg!(PLUS, r#"<path d="M12 5v14M5 12h14"/>"#);
icon_svg!(TRASH, r#"<path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13"/>"#);
icon_svg!(INFO, r#"<circle cx="12" cy="12" r="9"/><path d="M12 16v-4M12 8h.01"/>"#);
icon_svg!(PRINTER, r#"<path d="M6 9V3h12v6"/><rect x="6" y="14" width="12" height="7" rx="1"/><path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2"/>"#);
icon_svg!(BOOK_OPEN, r#"<path d="M2 5h7a3 3 0 0 1 3 3v12a2 2 0 0 0-2-2H2V5z"/><path d="M22 5h-7a3 3 0 0 0-3 3v12a2 2 0 0 1 2-2h8V5z"/>"#);
icon_svg!(QR_CODE, r#"<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><path d="M14 14h3v3h-3zM18 18h3v3h-3zM14 20h2"/>"#);
icon_svg!(FOCUS, r#"<circle cx="12" cy="12" r="3"/><path d="M3 7V5a2 2 0 0 1 2-2h2M17 3h2a2 2 0 0 1 2 2v2M21 17v2a2 2 0 0 1-2 2h-2M7 21H5a2 2 0 0 1-2-2v-2"/>"#);
icon_svg!(CROSSHAIR, r#"<circle cx="12" cy="12" r="8"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>"#);
icon_svg!(WIFI, r#"<path d="M5 12.55a11 11 0 0 1 14.08 0"/><path d="M8.53 16.11a6 6 0 0 1 6.95 0"/><circle cx="12" cy="19.5" r="0.8"/>"#);
icon_svg!(CAMERA, r#"<path d="M4 7h3l2-2h6l2 2h3a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2z"/><circle cx="12" cy="13" r="3.5"/>"#);
icon_svg!(ZOOM_IN, r#"<circle cx="11" cy="11" r="7"/><path d="M16.5 16.5L21 21M11 8v6M8 11h6"/>"#);
