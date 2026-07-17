use iced::widget::{button, column, container, mouse_area, row, text};
use iced::{Center, Element, Fill};

use super::i18n::{t, Lang};
use super::{Message, Screen};

pub const COLLAPSED_WIDTH: f32 = 56.0;
pub const EXPANDED_WIDTH: f32 = 200.0;
const ICON_SIZE: f32 = 28.0;

struct Entry {
    icon: super::icons::Icon,
    label_key: &'static str,
    target: Screen,
    /// Which screen(s) count as "this entry is active" — Sources and
    /// Telegram both point at `Screen::Sources` (one merged page now), so
    /// both rows should highlight together while it's showing.
    active: fn(Screen) -> bool,
}

const ENTRIES: &[Entry] = &[
    Entry { icon: super::icons::Icon::Home, label_key: "screen.home", target: Screen::Home, active: |s| s == Screen::Home },
    Entry { icon: super::icons::Icon::Sources, label_key: "screen.sources", target: Screen::Sources, active: |s| s == Screen::Sources },
    Entry { icon: super::icons::Icon::Telegram, label_key: "screen.telegram", target: Screen::Sources, active: |s| s == Screen::Sources },
    Entry { icon: super::icons::Icon::FileCheck, label_key: "screen.file_check", target: Screen::Settings, active: |s| s == Screen::Settings },
    Entry { icon: super::icons::Icon::Results, label_key: "screen.results", target: Screen::Results, active: |s| s == Screen::Results },
    Entry { icon: super::icons::Icon::History, label_key: "screen.history", target: Screen::History, active: |s| s == Screen::History },
];

fn entry_row(entry: &Entry, current: Screen, expanded: bool, lang: Lang) -> Element<'static, Message> {
    let is_active = (entry.active)(current);
    let color = if is_active { super::theme::ACCENT } else { super::theme::TEXT };
    let icon_el = super::icons::icon(entry.icon, color, ICON_SIZE);

    let label: Element<'static, Message> = if expanded {
        row![icon_el, text(t(lang, entry.label_key)).size(12)].spacing(12).align_y(Center).into()
    } else {
        icon_el
    };
    let align = if expanded { iced::alignment::Horizontal::Left } else { iced::alignment::Horizontal::Center };
    // Collapsed rows need most of the 48px-wide column for the 20px icon
    // itself — the old fixed [8, 12] padding left only ~8px of content
    // width once the column's own padding was subtracted too, clipping the
    // icon down to nothing. Collapsed rows get minimal horizontal padding.
    let padding = if expanded { [8, 12] } else { [8, 2] };

    button(container(label).padding(padding).width(Fill).align_x(align))
        .on_press(Message::Navigate(entry.target))
        .style(move |_theme: &iced::Theme, status| {
            let hovered = matches!(status, button::Status::Hovered);
            let bg = if is_active {
                Some(iced::Background::Color(iced::Color { a: 0.14, ..super::theme::ACCENT }))
            } else if hovered {
                Some(iced::Background::Color(iced::Color { a: 0.05, ..super::theme::TEXT }))
            } else {
                None
            };
            button::Style {
                background: bg,
                text_color: if is_active { super::theme::ACCENT } else { super::theme::TEXT },
                border: iced::Border { radius: 6.0.into(), ..iced::Border::default() },
                ..button::Style::default()
            }
        })
        .width(Fill)
        .into()
}

/// A hover-expand vertical nav: collapsed to an icon-only strip, widens to
/// show full labels while the pointer is over it (the width itself is
/// animated by `App` — see `Message::SidebarAnimTick` — so this just renders
/// whatever width it's given). This is the *only* navigation in the app now
/// — every screen's own back/next buttons were removed in favor of always
/// being reachable from here.
pub fn sidebar(current: Screen, width: f32, lang: Lang) -> Element<'static, Message> {
    // Only show full labels once there's comfortably enough room for them —
    // avoids clipped/wrapped text during the mid-animation frames.
    let expanded = width > COLLAPSED_WIDTH + (EXPANDED_WIDTH - COLLAPSED_WIDTH) * 0.6;

    let rows = column(ENTRIES.iter().map(|e| entry_row(e, current, expanded, lang))).spacing(4).padding(8);

    mouse_area(
        container(rows)
            .width(width)
            .height(Fill)
            .style(|_theme: &iced::Theme| container::Style {
                background: Some(iced::Background::Color(iced::Color { a: 0.02, ..super::theme::TEXT })),
                ..container::Style::default()
            }),
    )
    .on_enter(Message::SidebarHover(true))
    .on_exit(Message::SidebarHover(false))
    .into()
}
