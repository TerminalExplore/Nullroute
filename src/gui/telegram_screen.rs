use std::sync::{Arc, Mutex};

use grammers_client::Client;
use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Center, Element, Fill, Task};

use crate::engine::proxyaddr::ProxyAddr;
use crate::sources::config::TelegramConfig;
use crate::telegram::client::{self, SignInOutcome};

use super::i18n::{t, tf, Lang};
use super::icons::Icon;
use super::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    NotConnected,
    CodeSent,
    PasswordNeeded,
    Connected,
}

pub struct State {
    stage: Stage,
    api_id: String,
    api_hash: String,
    phone: String,
    code: String,
    password: String,
    new_channel: String,
    channels: Vec<String>,
    fetch_status: Option<String>,
    error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            stage: Stage::NotConnected,
            api_id: String::new(),
            api_hash: String::new(),
            phone: String::new(),
            code: String::new(),
            password: String::new(),
            new_channel: String::new(),
            channels: Vec::new(),
            fetch_status: None,
            error: None,
        }
    }
}

// No `Debug` derive: carries a `grammers_client::Client`, which doesn't
// implement it. iced's Message bound doesn't actually require Debug, only
// button widgets requiring Clone (satisfied below).
#[derive(Clone)]
pub enum Message {
    Refresh,
    ApiIdChanged(String),
    ApiHashChanged(String),
    PhoneChanged(String),
    CodeChanged(String),
    PasswordChanged(String),
    SendCode,
    Connected(Result<(Client, RunnerHandle), String>),
    VerifyCode,
    CodeVerified(Result<bool, String>),
    VerifyPassword,
    PasswordVerified(Result<(), String>),
    NewChannelChanged(String),
    AddChannel,
    RemoveChannel(usize),
    FetchNow,
    FetchDone(Result<(Vec<ProxyAddr>, usize, usize), String>),
    Logout,
    LoggedOut,
}

pub type RunnerHandle = Arc<tokio::task::JoinHandle<()>>;

fn persist_config(app: &App) {
    let cfg = TelegramConfig {
        api_id: app.telegram_screen.api_id.trim().parse().unwrap_or(0),
        api_hash: app.telegram_screen.api_hash.trim().to_string(),
        channels: app.telegram_screen.channels.clone(),
    };
    let mut config = app.config.clone();
    config.telegram = Some(cfg);
    let _ = crate::sources::config::save_config(&app.config_path, &config);
}

pub fn update(app: &mut App, message: Message) -> Task<super::Message> {
    match message {
        Message::Refresh => {
            if let Some(tcfg) = &app.config.telegram {
                app.telegram_screen.api_id = tcfg.api_id.to_string();
                app.telegram_screen.api_hash = tcfg.api_hash.clone();
                app.telegram_screen.channels = tcfg.channels.clone();
            }
            if app.telegram.client.is_some() {
                app.telegram_screen.stage = Stage::Connected;
            } else if client::session_file_exists() {
                // A session file exists from a previous run, but we haven't
                // reconnected in this process yet — treat as "connected"
                // optimistically; the next fetch will surface any real
                // auth failure and let the user log in again from there.
                app.telegram_screen.stage = Stage::Connected;
            }
            Task::none()
        }
        Message::ApiIdChanged(v) => {
            app.telegram_screen.api_id = v;
            Task::none()
        }
        Message::ApiHashChanged(v) => {
            app.telegram_screen.api_hash = v;
            Task::none()
        }
        Message::PhoneChanged(v) => {
            app.telegram_screen.phone = v;
            Task::none()
        }
        Message::CodeChanged(v) => {
            app.telegram_screen.code = v;
            Task::none()
        }
        Message::PasswordChanged(v) => {
            app.telegram_screen.password = v;
            Task::none()
        }
        Message::NewChannelChanged(v) => {
            app.telegram_screen.new_channel = v;
            Task::none()
        }
        Message::AddChannel => {
            let name = app.telegram_screen.new_channel.trim().trim_start_matches('@').to_string();
            if !name.is_empty() && !app.telegram_screen.channels.contains(&name) {
                app.telegram_screen.channels.push(name);
                app.telegram_screen.new_channel.clear();
                persist_config(app);
            }
            Task::none()
        }
        Message::RemoveChannel(idx) => {
            if idx < app.telegram_screen.channels.len() {
                app.telegram_screen.channels.remove(idx);
                persist_config(app);
            }
            Task::none()
        }
        Message::SendCode => {
            app.telegram_screen.error = None;
            let api_id: i32 = match app.telegram_screen.api_id.trim().parse() {
                Ok(n) => n,
                Err(_) => {
                    app.telegram_screen.error = Some(t(app.lang, "telegram.err_api_id_number").to_string());
                    return Task::none();
                }
            };
            let api_hash = app.telegram_screen.api_hash.trim().to_string();
            let phone = app.telegram_screen.phone.trim().to_string();
            if api_hash.is_empty() || phone.is_empty() {
                app.telegram_screen.error = Some(t(app.lang, "telegram.err_fill_fields").to_string());
                return Task::none();
            }

            let token_slot: client::Slot<grammers_client::client::LoginToken> = Arc::new(Mutex::new(None));
            app.telegram.login_token_slot = Some(token_slot.clone());

            Task::perform(
                async move {
                    let (c, h) = client::connect(api_id).await.map_err(|e| e.to_string())?;
                    let token = client::request_code(c.clone(), phone, api_hash).await.map_err(|e| e.to_string())?;
                    *token_slot.lock().unwrap() = Some(token);
                    Ok((c, Arc::new(h)))
                },
                |result| super::Message::Telegram(Message::Connected(result)),
            )
        }
        Message::Connected(Ok((c, h))) => {
            app.telegram.client = Some(c);
            app.telegram.runner = Some(h);
            app.telegram_screen.stage = Stage::CodeSent;
            Task::none()
        }
        Message::Connected(Err(e)) => {
            app.telegram_screen.error = Some(e);
            Task::none()
        }
        Message::VerifyCode => {
            app.telegram_screen.error = None;
            let Some(c) = app.telegram.client.clone() else {
                app.telegram_screen.error = Some(t(app.lang, "telegram.err_not_connected_restart").to_string());
                return Task::none();
            };
            let Some(token_slot) = app.telegram.login_token_slot.clone() else {
                app.telegram_screen.error = Some(t(app.lang, "telegram.err_no_login_restart").to_string());
                return Task::none();
            };
            let code = app.telegram_screen.code.trim().to_string();
            let pw_slot: client::Slot<grammers_client::client::PasswordToken> = Arc::new(Mutex::new(None));
            app.telegram.password_token_slot = Some(pw_slot.clone());

            Task::perform(
                async move {
                    let token = token_slot.lock().unwrap().take().ok_or_else(|| "no login in progress".to_string())?;
                    match client::sign_in(c, token, code).await {
                        Ok(SignInOutcome::LoggedIn) => Ok(false),
                        Ok(SignInOutcome::NeedPassword(pw)) => {
                            *pw_slot.lock().unwrap() = Some(pw);
                            Ok(true)
                        }
                        Err(e) => Err(e.to_string()),
                    }
                },
                |result| super::Message::Telegram(Message::CodeVerified(result)),
            )
        }
        Message::CodeVerified(Ok(true)) => {
            app.telegram_screen.stage = Stage::PasswordNeeded;
            Task::none()
        }
        Message::CodeVerified(Ok(false)) => {
            app.telegram_screen.stage = Stage::Connected;
            persist_config(app);
            Task::none()
        }
        Message::CodeVerified(Err(e)) => {
            app.telegram_screen.error = Some(e);
            Task::none()
        }
        Message::VerifyPassword => {
            app.telegram_screen.error = None;
            let Some(c) = app.telegram.client.clone() else {
                app.telegram_screen.error = Some(t(app.lang, "telegram.err_not_connected_restart").to_string());
                return Task::none();
            };
            let Some(pw_slot) = app.telegram.password_token_slot.clone() else {
                app.telegram_screen.error = Some(t(app.lang, "telegram.err_no_password_step").to_string());
                return Task::none();
            };
            let password = app.telegram_screen.password.clone();
            Task::perform(
                async move {
                    let token = pw_slot.lock().unwrap().take().ok_or_else(|| "no password step pending".to_string())?;
                    client::check_password(c, token, password).await.map_err(|e| e.to_string())
                },
                |result| super::Message::Telegram(Message::PasswordVerified(result)),
            )
        }
        Message::PasswordVerified(Ok(())) => {
            app.telegram_screen.stage = Stage::Connected;
            persist_config(app);
            Task::none()
        }
        Message::PasswordVerified(Err(e)) => {
            app.telegram_screen.error = Some(e);
            Task::none()
        }
        Message::FetchNow => {
            app.telegram_screen.error = None;
            app.telegram_screen.fetch_status = Some(t(app.lang, "sources.fetching").to_string());
            let Some(c) = app.telegram.client.clone() else {
                app.telegram_screen.error = Some(t(app.lang, "telegram.err_not_connected_relogin").to_string());
                return Task::none();
            };
            let channels = app.telegram_screen.channels.clone();
            Task::perform(
                async move {
                    let (addrs, summary) = crate::telegram::scan::scan_channels(&c, &channels).await;
                    Ok::<_, String>((addrs, summary.total_fetched, summary.unique))
                },
                |result| super::Message::Telegram(Message::FetchDone(result)),
            )
        }
        Message::FetchDone(result) => {
            app.telegram_screen.fetch_status = Some(match result {
                Ok((addrs, total, unique)) => {
                    app.fetched_mtproto = addrs;
                    tf(app.lang, "telegram.fetched_summary", &[&total.to_string(), &unique.to_string()])
                }
                Err(e) => {
                    app.telegram_screen.error = Some(e.clone());
                    tf(app.lang, "telegram.error_prefix", &[&e])
                }
            });
            Task::none()
        }
        Message::Logout => {
            let c = app.telegram.client.take();
            let h = app.telegram.runner.take();
            app.telegram.login_token_slot = None;
            app.telegram.password_token_slot = None;
            Task::perform(async move { client::logout(c, h).await }, |_| {
                super::Message::Telegram(Message::LoggedOut)
            })
        }
        Message::LoggedOut => {
            app.telegram_screen.stage = Stage::NotConnected;
            app.telegram_screen.code.clear();
            app.telegram_screen.password.clear();
            Task::none()
        }
    }
}

fn icon_badge(size: f32) -> Element<'static, Message> {
    container(super::icons::icon(Icon::Telegram, super::theme::TELEGRAM, size * 0.5))
        .width(size)
        .height(size)
        .align_x(Center)
        .align_y(Center)
        .style(move |_theme: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(iced::Color { a: 0.14, ..super::theme::TELEGRAM })),
            border: iced::Border { radius: (size / 2.0).into(), ..iced::Border::default() },
            ..container::Style::default()
        })
        .into()
}

fn status_pill(stage: Stage, lang: Lang) -> Element<'static, Message> {
    let (key, color) = match stage {
        Stage::NotConnected => ("telegram.status_not_connected", super::theme::DIM),
        Stage::CodeSent | Stage::PasswordNeeded => ("telegram.status_pending", super::theme::WARNING),
        Stage::Connected => ("telegram.status_connected", super::theme::TELEGRAM),
    };
    container(text(t(lang, key)).size(11).color(color))
        .padding([4, 10])
        .style(move |_theme: &iced::Theme| super::theme::badge(color))
        .into()
}

#[derive(PartialEq)]
enum StepState {
    Done,
    Current,
    Upcoming,
}

fn step_badge(label: &str, state: StepState) -> Element<'_, Message> {
    let (bg_alpha, fg) = match state {
        StepState::Done | StepState::Current => (0.16, super::theme::ACCENT),
        StepState::Upcoming => (0.0, super::theme::DIM),
    };
    let border_color = if state == StepState::Upcoming { super::theme::BORDER_DIM } else { super::theme::ACCENT };
    container(text(label).size(11).color(fg))
        .padding([5, 12])
        .style(move |_theme: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(iced::Color { a: bg_alpha, ..super::theme::ACCENT })),
            border: iced::Border { color: border_color, width: 1.0, radius: 999.0.into() },
            ..container::Style::default()
        })
        .into()
}

fn steps_row(stage: Stage, lang: Lang) -> Element<'static, Message> {
    let step_of = |s: Stage| match s {
        Stage::NotConnected => 1,
        Stage::CodeSent | Stage::PasswordNeeded => 2,
        Stage::Connected => 3,
    };
    let current = step_of(stage);
    let state_for = |n: i32| {
        if n < current {
            StepState::Done
        } else if n == current {
            StepState::Current
        } else {
            StepState::Upcoming
        }
    };
    let sep = || text("—").size(11).color(super::theme::BORDER_DIM);

    row![
        step_badge(t(lang, "telegram.step_connect"), state_for(1)),
        sep(),
        step_badge(t(lang, "telegram.step_verify"), state_for(2)),
        sep(),
        step_badge(t(lang, "telegram.step_ready"), state_for(3)),
    ]
    .spacing(8)
    .align_y(Center)
    .into()
}

fn divider() -> Element<'static, Message> {
    container(iced::widget::Space::new().height(1))
        .width(Fill)
        .style(|_theme: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(super::theme::BORDER_DIM)),
            ..container::Style::default()
        })
        .into()
}

fn field<'a>(label: &'a str, input: Element<'a, Message>) -> Element<'a, Message> {
    column![text(label).size(11).color(super::theme::DIM), input].spacing(6).into()
}

/// Cancel/logout share the same underlying cleanup (`client::logout`
/// aborts the sender-pool task and removes the on-disk session), so a
/// half-finished login (code/password stage) can bail out the same way an
/// already-connected session logs out — just with a "cancel" label since
/// nothing was actually established yet.
fn danger_button_style(_theme: &iced::Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: if hovered { Some(iced::Background::Color(iced::Color { a: 0.1, ..super::theme::DANGER })) } else { None },
        text_color: super::theme::DANGER,
        border: iced::Border { color: super::theme::DANGER, width: 1.0, radius: 6.0.into() },
        ..button::Style::default()
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let s = &app.telegram_screen;

    let header = row![
        icon_badge(40.0),
        column![
            text(t(app.lang, "telegram.title")).size(15).font(super::theme::bold_font()),
            text(t(app.lang, "telegram.tagline")).size(11).color(super::theme::DIM),
        ]
        .spacing(2),
        iced::widget::Space::new().width(Fill),
        status_pill(s.stage, app.lang),
    ]
    .spacing(12)
    .align_y(Center);

    let body: Element<'_, Message> = match s.stage {
        Stage::NotConnected => column![
            text(t(app.lang, "telegram.intro")).size(12).color(super::theme::DIM),
            field(t(app.lang, "telegram.api_id"), text_input("", &s.api_id).on_input(Message::ApiIdChanged).padding(10).into()),
            field(t(app.lang, "telegram.api_hash"), text_input("", &s.api_hash).on_input(Message::ApiHashChanged).padding(10).into()),
            field(
                t(app.lang, "telegram.phone"),
                text_input("+1 415 555 0132", &s.phone).on_input(Message::PhoneChanged).padding(10).into(),
            ),
            button(t(app.lang, "telegram.send_code")).on_press(Message::SendCode).padding(10),
        ]
        .spacing(16)
        .into(),
        Stage::CodeSent => column![
            text(tf(app.lang, "telegram.code_sent_to", &[&s.phone])).size(12).color(super::theme::DIM),
            field(t(app.lang, "telegram.code_label"), text_input("", &s.code).on_input(Message::CodeChanged).padding(10).into()),
            row![
                button(t(app.lang, "telegram.verify_code")).on_press(Message::VerifyCode).padding(10),
                button(t(app.lang, "telegram.cancel")).on_press(Message::Logout).padding(10).style(danger_button_style),
            ]
            .spacing(10),
        ]
        .spacing(16)
        .into(),
        Stage::PasswordNeeded => column![
            text(t(app.lang, "telegram.password_prompt")).size(12).color(super::theme::DIM),
            field(
                t(app.lang, "telegram.password_2fa"),
                text_input("", &s.password).on_input(Message::PasswordChanged).secure(true).padding(10).into(),
            ),
            row![
                button(t(app.lang, "telegram.verify_password")).on_press(Message::VerifyPassword).padding(10),
                button(t(app.lang, "telegram.cancel")).on_press(Message::Logout).padding(10).style(danger_button_style),
            ]
            .spacing(10),
        ]
        .spacing(16)
        .into(),
        Stage::Connected => {
            let channel_rows: Vec<Element<'_, Message>> = s
                .channels
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    row![
                        text(format!("@{c}")).size(12).width(Fill),
                        button(text("×").size(14)).on_press(Message::RemoveChannel(i)).style(danger_button_style).padding([2, 8]),
                    ]
                    .spacing(8)
                    .align_y(Center)
                    .into()
                })
                .collect();

            let channel_list: Element<'_, Message> = if s.channels.is_empty() {
                text(t(app.lang, "telegram.no_channels")).size(11).color(super::theme::DIM).into()
            } else {
                scrollable(column(channel_rows).spacing(6)).height(110).into()
            };

            column![
                column![
                    row![
                        text(t(app.lang, "telegram.channels_heading")).size(12).font(super::theme::bold_font()),
                        iced::widget::Space::new().width(Fill),
                        text(s.channels.len().to_string()).size(11).color(super::theme::DIM),
                    ]
                    .align_y(Center),
                    container(channel_list).padding(10).style(super::theme::glass_panel).width(Fill),
                    row![
                        text_input(t(app.lang, "telegram.channel_placeholder"), &s.new_channel)
                            .on_input(Message::NewChannelChanged)
                            .padding(8)
                            .width(Fill),
                        button(t(app.lang, "telegram.add")).on_press(Message::AddChannel).padding(8),
                    ]
                    .spacing(8),
                ]
                .spacing(10),
                divider(),
                row![
                    button(t(app.lang, "telegram.fetch_now")).on_press(Message::FetchNow).padding(10),
                    text(s.fetch_status.clone().unwrap_or_default()).size(11).color(super::theme::DIM),
                ]
                .spacing(10)
                .align_y(Center),
                button(t(app.lang, "telegram.logout")).on_press(Message::Logout).padding(8).style(danger_button_style),
            ]
            .spacing(16)
            .into()
        }
    };

    let panel = container(column![header, steps_row(s.stage, app.lang), divider(), body].spacing(18))
        .padding(20)
        .style(super::theme::glass_panel)
        .width(Fill);

    let error_row: Element<'_, Message> = if let Some(err) = &s.error {
        text(err.clone()).color(super::theme::DANGER).size(12).into()
    } else {
        iced::widget::Space::new().into()
    };

    column![panel, error_row].spacing(12).width(Fill).into()
}
