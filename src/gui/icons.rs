use iced::widget::svg::{self, Svg};
use iced::{Color, Element};

/// Real embedded SVG assets (src/assets/icons/*.svg), not hand-coded canvas
/// paths — the canvas approach used for the titlebar logo turned out fragile
/// for small icon sizes (distorted/undersized when collapsed), whereas the
/// `svg` widget scales properly and lets us tint a monochrome icon via
/// `svg::Style::color` for the active/inactive states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Sources,
    Telegram,
    FileCheck,
    Results,
    History,
}

impl Icon {
    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Home => include_bytes!("../assets/icons/home.svg"),
            Icon::Sources => include_bytes!("../assets/icons/sources.svg"),
            Icon::Telegram => include_bytes!("../assets/icons/telegram.svg"),
            Icon::FileCheck => include_bytes!("../assets/icons/file_check.svg"),
            Icon::Results => include_bytes!("../assets/icons/results.svg"),
            Icon::History => include_bytes!("../assets/icons/history.svg"),
        }
    }
}

pub fn icon<'a, Message: 'a>(kind: Icon, color: Color, size: f32) -> Element<'a, Message> {
    Svg::new(svg::Handle::from_memory(kind.bytes()))
        .width(size)
        .height(size)
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}
