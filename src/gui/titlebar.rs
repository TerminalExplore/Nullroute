use iced::mouse;
use iced::widget::canvas::{self, Canvas, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::widget::{button, container, mouse_area, pick_list, row, text};
use iced::{Element, Fill, Point, Rectangle, Renderer, Size, Theme};

use super::i18n::Lang;
use super::Message;

/// Draws the app logo (bordered square + forward-chevron + line) using the
/// exact same geometry as the source SVG (an 88x88 viewBox), scaled to
/// whatever size the canvas widget is given.
struct Logo;

impl canvas::Program<Message> for Logo {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let s = bounds.width / 88.0;
        let pt = |x: f32, y: f32| Point::new(x * s, y * s);

        let rect = Path::rectangle(pt(10.0, 10.0), Size::new(68.0 * s, 68.0 * s));
        frame.stroke(&rect, Stroke::default().with_color(super::theme::FRAME).with_width(3.0 * s));

        let chevron = Path::new(|b| {
            b.move_to(pt(24.0, 34.0));
            b.line_to(pt(38.0, 44.0));
            b.line_to(pt(24.0, 54.0));
        });
        frame.stroke(
            &chevron,
            Stroke::default()
                .with_color(super::theme::ACCENT)
                .with_width(4.0 * s)
                .with_line_cap(LineCap::Square)
                .with_line_join(LineJoin::Miter),
        );

        let line = Path::line(pt(46.0, 54.0), pt(62.0, 54.0));
        frame.stroke(&line, Stroke::default().with_color(super::theme::ACCENT).with_width(4.0 * s));

        vec![frame.into_geometry()]
    }
}

/// Custom titlebar shared by every screen — replaces the OS-drawn one
/// (the window is created with `decorations: false`). Dragging any blank
/// area of it moves the window; the minimize/close buttons are handled by
/// their own click first, so they don't also trigger a drag.
pub fn titlebar(screen_label: &str, lang: Lang) -> Element<'_, Message> {
    let wordmark_font = iced::Font { weight: iced::font::Weight::Bold, ..iced::Font::with_name("JetBrains Mono") };

    let lang_picker = pick_list(Lang::ALL, Some(lang), Message::LanguageChanged).text_size(11);

    let bar = row![
        Canvas::new(Logo).width(20).height(20),
        row![
            text("null").size(15).color(super::theme::TEXT).font(wordmark_font),
            text("route").size(15).color(super::theme::ACCENT).font(wordmark_font),
        ],
        text(screen_label).size(11).color(super::theme::DIM),
        iced::widget::Space::new().width(Fill),
        lang_picker,
        button(text("—").size(13)).style(button::text).on_press(Message::MinimizeWindow),
        button(text("□").size(12)).style(button::text).on_press(Message::MaximizeWindow),
        button(text("×").size(15)).style(button::text).on_press(Message::CloseWindow),
    ]
    .spacing(10)
    .align_y(iced::Center)
    .padding([8, 12]);

    container(mouse_area(bar).on_press(Message::DragWindow))
        .style(|_theme: &Theme| container::Style {
            background: Some(iced::Background::Color(super::theme::BG)),
            border: iced::Border { color: super::theme::BORDER_DIM, width: 0.0, radius: 0.0.into() },
            ..container::Style::default()
        })
        .width(Fill)
        .into()
}
