use iced::widget::{button, center, column, container, row, text};
use iced::{Center, Element, Fill};

use super::i18n::t;
use super::icons::Icon;
use super::{App, Message, Screen};

const CARD_WIDTH: f32 = 280.0;
const BADGE_SIZE: f32 = 64.0;

fn icon_badge(icon: Icon) -> Element<'static, Message> {
    container(super::icons::icon(icon, super::theme::ACCENT, 28.0))
        .width(BADGE_SIZE)
        .height(BADGE_SIZE)
        .align_x(Center)
        .align_y(Center)
        .style(|_theme: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(iced::Color { a: 0.12, ..super::theme::ACCENT })),
            border: iced::Border { radius: (BADGE_SIZE / 2.0).into(), ..iced::Border::default() },
            ..container::Style::default()
        })
        .into()
}

fn card<'a>(icon: Icon, title: &'a str, desc: &'a str, cta: &'a str, target: Screen) -> Element<'a, Message> {
    let body = column![
        icon_badge(icon),
        text(title).size(17).font(super::theme::bold_font()),
        text(desc).size(12).color(super::theme::DIM),
        row![
            text(cta).size(12).color(super::theme::ACCENT).font(super::theme::bold_font()),
            text(" →").size(12).color(super::theme::ACCENT),
        ],
    ]
    .spacing(14)
    .align_x(Center)
    .padding(30)
    .width(CARD_WIDTH);

    button(body)
        .on_press(Message::Navigate(target))
        .style(|theme: &iced::Theme, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let mut style = super::theme::glass_panel(theme);
            if hovered {
                style.border.color = super::theme::ACCENT;
                style.border.width = 1.5;
                style.background = Some(iced::Background::Color(iced::Color { a: 0.06, ..super::theme::TEXT }));
            }
            button::Style {
                background: style.background,
                text_color: style.text_color.unwrap_or(super::theme::TEXT),
                border: style.border,
                ..button::Style::default()
            }
        })
        .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let header = column![
        text(t(app.lang, "home.welcome_title")).size(26).font(super::theme::bold_font()),
        text(t(app.lang, "home.welcome_subtitle")).size(13).color(super::theme::DIM),
    ]
    .spacing(8)
    .align_x(Center);

    let cards = row![
        card(
            Icon::Sources,
            t(app.lang, "home.sources_title"),
            t(app.lang, "home.sources_desc"),
            t(app.lang, "home.open"),
            Screen::Sources,
        ),
        card(
            Icon::FileCheck,
            t(app.lang, "home.file_title"),
            t(app.lang, "home.file_desc"),
            t(app.lang, "home.open"),
            Screen::Settings,
        ),
    ]
    .spacing(24)
    .align_y(Center);

    let content = column![header, cards].spacing(44).align_x(Center);

    container(center(content)).width(Fill).height(Fill).padding(40).into()
}
