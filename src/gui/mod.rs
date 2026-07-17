mod history_screen;
mod home_screen;
pub mod i18n;
mod icons;
mod results;
mod settings;
mod sidebar;
mod sources_screen;
mod telegram_screen;
pub mod theme;
mod titlebar;

use std::path::PathBuf;
use std::time::Instant;

use iced::widget::{column, row};
use iced::{Element, Subscription, Task};

use crate::engine::proxyaddr::ProxyAddr;
use crate::paths::resolve_path;
use crate::sources::config::AppConfig;
use crate::telegram::client::TelegramState;
use i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Settings,
    Sources,
    Results,
    History,
}

pub struct App {
    screen: Screen,
    window_id: Option<iced::window::Id>,
    sidebar_expanded: bool,
    /// Eased toward `sidebar::COLLAPSED_WIDTH`/`EXPANDED_WIDTH` depending on
    /// `sidebar_expanded`, instead of jumping straight there, so hovering
    /// the sidebar actually slides it open rather than snapping.
    sidebar_width: f32,
    lang: Lang,
    config: AppConfig,
    config_path: PathBuf,
    fetched: Vec<ProxyAddr>,
    fetched_mtproto: Vec<ProxyAddr>,
    telegram: TelegramState,
    settings: settings::State,
    sources: sources_screen::State,
    telegram_screen: telegram_screen::State,
    results: results::State,
    history: history_screen::State,
}

// No `Debug` derive: Telegram(telegram_screen::Message) transitively carries
// a grammers_client::Client, which doesn't implement it.
#[derive(Clone)]
pub enum Message {
    Navigate(Screen),
    Tick(Instant),
    WindowIdReady(Option<iced::window::Id>),
    DragWindow,
    MinimizeWindow,
    MaximizeWindow,
    CloseWindow,
    LanguageChanged(Lang),
    SidebarHover(bool),
    SidebarAnimTick,
    Settings(settings::Message),
    Sources(sources_screen::Message),
    Telegram(telegram_screen::Message),
    Results(results::Message),
    History(history_screen::Message),
}

impl App {
    fn boot() -> (Self, Task<Message>) {
        let config_path = resolve_path("sources.yaml");
        let config = if config_path.exists() {
            crate::sources::config::load_config(&config_path).unwrap_or_else(|_| crate::sources::config::default_config())
        } else {
            let cfg = crate::sources::config::default_config();
            let _ = crate::sources::config::save_config(&config_path, &cfg);
            cfg
        };

        let lang = Lang::from_code(&config.language);

        let app = Self {
            screen: Screen::Home,
            window_id: None,
            sidebar_expanded: false,
            sidebar_width: sidebar::COLLAPSED_WIDTH,
            lang,
            config,
            config_path,
            fetched: Vec::new(),
            fetched_mtproto: Vec::new(),
            telegram: TelegramState::default(),
            settings: settings::State::default(),
            sources: sources_screen::State::default(),
            telegram_screen: telegram_screen::State::default(),
            results: results::State::default(),
            history: history_screen::State::default(),
        };

        // Since decorations are disabled (custom titlebar), the OS-drawn
        // move/minimize/close no longer exist — dragging/minimizing/closing
        // the window has to be done explicitly via its Id, which we don't
        // have until the runtime creates the window and reports it back.
        let fetch_window_id = iced::window::latest().map(Message::WindowIdReady);

        (app, fetch_window_id)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(screen) => {
                self.screen = screen;
                match screen {
                    Screen::History => Task::done(Message::History(history_screen::Message::Refresh)),
                    Screen::Sources => Task::done(Message::Telegram(telegram_screen::Message::Refresh)),
                    _ => Task::none(),
                }
            }
            Message::Tick(now) => {
                let sources_task = sources_screen::tick(self, now);
                let results_task = results::tick(self, now);
                Task::batch([sources_task, results_task])
            }
            Message::WindowIdReady(id) => {
                self.window_id = id;
                Task::none()
            }
            Message::DragWindow => match self.window_id {
                Some(id) => iced::window::drag(id),
                None => Task::none(),
            },
            Message::MinimizeWindow => match self.window_id {
                Some(id) => iced::window::minimize(id, true),
                None => Task::none(),
            },
            Message::MaximizeWindow => match self.window_id {
                Some(id) => iced::window::toggle_maximize(id),
                None => Task::none(),
            },
            Message::CloseWindow => match self.window_id {
                Some(id) => iced::window::close(id),
                None => Task::none(),
            },
            Message::LanguageChanged(lang) => {
                self.lang = lang;
                self.config.language = lang.code().to_string();
                let _ = crate::sources::config::save_config(&self.config_path, &self.config);
                Task::none()
            }
            Message::SidebarHover(hovered) => {
                self.sidebar_expanded = hovered;
                Task::none()
            }
            Message::SidebarAnimTick => {
                let target = if self.sidebar_expanded { sidebar::EXPANDED_WIDTH } else { sidebar::COLLAPSED_WIDTH };
                let diff = target - self.sidebar_width;
                self.sidebar_width = if diff.abs() < 0.5 { target } else { self.sidebar_width + diff * 0.3 };
                Task::none()
            }
            Message::Settings(msg) => settings::update(self, msg),
            Message::Sources(msg) => sources_screen::update(self, msg),
            Message::Telegram(msg) => telegram_screen::update(self, msg),
            Message::Results(msg) => results::update(self, msg),
            Message::History(msg) => history_screen::update(self, msg),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let (label_key, body) = match self.screen {
            Screen::Home => ("screen.home", home_screen::view(self)),
            Screen::Settings => ("screen.file_check", settings::view(self).map(Message::Settings)),
            Screen::Sources => ("screen.sources", sources_screen::view(self)),
            Screen::Results => ("screen.results", results::view(self).map(Message::Results)),
            Screen::History => ("screen.history", history_screen::view(self).map(Message::History)),
        };
        let label = i18n::t(self.lang, label_key);

        let nav = sidebar::sidebar(self.screen, self.sidebar_width, self.lang);

        column![titlebar::titlebar(label, self.lang), row![nav, body].height(iced::Fill)]
            .width(iced::Fill)
            .height(iced::Fill)
            .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        let target = if self.sidebar_expanded { sidebar::EXPANDED_WIDTH } else { sidebar::COLLAPSED_WIDTH };
        let sidebar_anim = if (target - self.sidebar_width).abs() > 0.5 {
            iced::time::every(std::time::Duration::from_millis(16)).map(|_| Message::SidebarAnimTick)
        } else {
            Subscription::none()
        };

        Subscription::batch([
            iced::time::every(std::time::Duration::from_secs(1)).map(Message::Tick),
            results::subscription(self).map(Message::Results),
            sidebar_anim,
        ])
    }

    fn theme(&self) -> iced::Theme {
        theme::theme()
    }
}

/// Window/taskbar icon — same square+chevron+line mark as the titlebar's
/// canvas-drawn `Logo`, pre-rasterized to raw RGBA (128x128) since it needs
/// to reach `winit`/the OS as pixels rather than a redrawable canvas.
fn app_icon() -> Option<iced::window::Icon> {
    const RGBA: &[u8] = include_bytes!("../assets/icons/app_icon.rgba");
    iced::window::icon::from_rgba(RGBA.to_vec(), 128, 128).ok()
}

pub fn run() -> iced::Result {
    iced::application(App::boot, App::update, App::view)
        .subscription(App::subscription)
        .theme(App::theme)
        .font(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf").as_slice())
        .default_font(iced::Font::with_name("JetBrains Mono"))
        // Low CPU usage but a visibly laggy/delayed feel is the classic
        // vsync-induced input latency symptom on some GPU/driver/compositor
        // combinations — vsync defaults to on in iced, disabling it is the
        // documented way to improve rendering responsiveness.
        .settings(iced::Settings { vsync: false, ..iced::Settings::default() })
        .window(iced::window::Settings {
            size: iced::Size::new(860.0, 720.0),
            min_size: Some(iced::Size::new(600.0, 500.0)),
            resizable: true,
            decorations: false,
            icon: app_icon(),
            ..iced::window::Settings::default()
        })
        .title("Nullroute")
        .run()
}
