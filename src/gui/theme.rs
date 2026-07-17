use iced::border;
use iced::widget::container;
use iced::{Border, Color, Theme};

// Dark theme: background oklch(0.19 0.004 260), white text, a single
// accent color oklch(0.65 0.19 41) — both converted to sRGB.
pub const BG: Color = Color::from_rgb(0.0745, 0.0784, 0.0863); // #131416, oklch(0.19 0.004 260)
pub const TEXT: Color = Color::from_rgb(1.0, 1.0, 1.0); // white ("null" in the logo)
pub const ACCENT: Color = Color::from_rgb(0.9176, 0.3569, 0.0941); // #ea5b18, oklch(0.65 0.19 41) ("route" in the logo)
pub const DANGER: Color = Color::from_rgb(0.886, 0.294, 0.290); // #E24B4A
pub const WARNING: Color = Color::from_rgb(0.937, 0.624, 0.153); // #EF9F27
pub const INFO: Color = Color::from_rgb(0.216, 0.541, 0.867); // #378ADD
pub const PURPLE: Color = Color::from_rgb(0.498, 0.467, 0.867); // #7F77DD
pub const TELEGRAM: Color = Color::from_rgb(0.161, 0.663, 0.918); // #29A9EA
/// Logo frame stroke: oklch(0.92 0.003 260), a near-white neutral gray.
pub const FRAME: Color = Color::from_rgb(0.8902, 0.8941, 0.9020); // #e3e4e6
pub const DIM: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.45);
pub const BORDER_DIM: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.15);

pub fn theme() -> Theme {
    Theme::custom(
        "nullroute-dark".to_string(),
        iced::theme::Palette {
            background: BG,
            text: TEXT,
            primary: ACCENT,
            success: ACCENT,
            warning: WARNING,
            danger: DANGER,
        },
    )
}

/// Flat approximation of the old CSS `.glass-panel` (rounded corners + a
/// subtle border + a faint fill to separate it from the page background).
/// iced has no `backdrop-filter` blur equivalent, so this doesn't blur
/// what's behind it — it's the closest a solid-color renderer can get.
pub fn glass_panel(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.03))),
        border: Border {
            color: BORDER_DIM,
            width: 1.0,
            radius: border::radius(10.0),
        },
        text_color: Some(TEXT),
        ..container::Style::default()
    }
}

/// A small colored badge background (source-type / protocol tags), same
/// `rgba(color, .15)` fill + solid-colored text idea as the old `.badge-*`
/// CSS classes.
/// Bold variant of the app's monospace font — used for headings/titles that
/// need more visual weight than the default text size alone gives them.
pub fn bold_font() -> iced::Font {
    iced::Font { weight: iced::font::Weight::Bold, ..iced::Font::with_name("JetBrains Mono") }
}

pub fn badge(color: Color) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(Color { a: 0.15, ..color })),
        text_color: Some(color),
        border: Border {
            radius: border::radius(3.0),
            ..Border::default()
        },
        ..container::Style::default()
    }
}
