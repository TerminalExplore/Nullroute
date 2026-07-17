use std::sync::Arc;
use std::time::Duration;

use iced::widget::{button, checkbox, column, container, scrollable, text, text_input};
use iced::{Element, Fill, Task};

use crate::engine::io as engine_io;
use crate::engine::judge;
use crate::paths::resolve_path;
use crate::sources::dedup;

use super::i18n::{t, tf};
use super::{results, App, Screen};

// Must match the URLs in engine::judge::default_judges() — arbitrary URLs
// aren't supported since each built-in has its own response parser.
const KNOWN_JUDGES: &[(&str, &str)] = &[
    ("http://httpbin.org/get", "httpbin.org"),
    ("https://postman-echo.com/get", "postman-echo.com"),
    ("https://api.ipify.org?format=json", "api.ipify.org"),
];

pub struct State {
    pub file: String,
    pub concurrency: String,
    pub timeout: String,
    pub error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            file: "proxy.txt".to_string(),
            concurrency: "50".to_string(),
            timeout: "8s".to_string(),
            error: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    FileChanged(String),
    ConcurrencyChanged(String),
    TimeoutChanged(String),
    JudgeToggled(String, bool),
    Start,
}

/// Accepts forms like "8s", "500ms", "2m", "1h" — mirrors the old settings.js
/// `parseDurationToSecs`.
fn parse_duration_secs(text: &str) -> Option<f64> {
    let trimmed = text.trim().to_lowercase();
    let (num_part, unit) = if let Some(n) = trimmed.strip_suffix("ms") {
        (n, "ms")
    } else if let Some(n) = trimmed.strip_suffix('s') {
        (n, "s")
    } else if let Some(n) = trimmed.strip_suffix('m') {
        (n, "m")
    } else if let Some(n) = trimmed.strip_suffix('h') {
        (n, "h")
    } else {
        return None;
    };
    let value: f64 = num_part.parse().ok()?;
    let multiplier = match unit {
        "ms" => 0.001,
        "s" => 1.0,
        "m" => 60.0,
        "h" => 3600.0,
        _ => return None,
    };
    Some(value * multiplier)
}

pub fn update(app: &mut App, message: Message) -> Task<super::Message> {
    match message {
        Message::FileChanged(v) => {
            app.settings.file = v;
            Task::none()
        }
        Message::ConcurrencyChanged(v) => {
            app.settings.concurrency = v;
            Task::none()
        }
        Message::TimeoutChanged(v) => {
            app.settings.timeout = v;
            Task::none()
        }
        Message::JudgeToggled(url, enabled) => {
            let set: std::collections::HashSet<String> = app.config.judge_endpoints.iter().cloned().collect();
            let mut set: std::collections::HashSet<String> = set;
            if enabled {
                set.insert(url);
            } else {
                set.remove(&url);
            }
            app.config.judge_endpoints = KNOWN_JUDGES
                .iter()
                .map(|(u, _)| u.to_string())
                .filter(|u| set.contains(u))
                .collect();
            let _ = crate::sources::config::save_config(&app.config_path, &app.config);
            Task::none()
        }
        Message::Start => start_check(app),
    }
}

pub(super) fn start_check(app: &mut App) -> Task<super::Message> {
    app.settings.error = None;

    let concurrency: u32 = match app.settings.concurrency.trim().parse() {
        Ok(n) if n >= 1 => n,
        _ => {
            app.settings.error = Some(t(app.lang, "settings.err_concurrency").to_string());
            return Task::none();
        }
    };

    let timeout_secs = match parse_duration_secs(&app.settings.timeout) {
        Some(v) if v > 0.0 => v,
        _ => {
            app.settings.error = Some(t(app.lang, "settings.err_timeout").to_string());
            return Task::none();
        }
    };
    let timeout = Duration::from_secs_f64(timeout_secs.max(0.001));

    let file_label = app.settings.file.trim().to_string();
    if file_label.is_empty() {
        app.settings.error = Some(t(app.lang, "settings.err_file_empty").to_string());
        return Task::none();
    }

    let file_paths: Vec<String> = file_label
        .split([',', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let mut file_addrs = Vec::new();
    for p in &file_paths {
        let resolved = resolve_path(p);
        match engine_io::read_proxy_list(&resolved) {
            Ok((addrs, _warnings)) => file_addrs.extend(addrs),
            Err(e) => {
                app.settings.error = Some(format!("{p}: {e}"));
                return Task::none();
            }
        }
    }

    let combined = dedup::merge_file_and_sources(file_addrs, app.fetched.clone());
    let combined = dedup::merge_file_and_sources(combined, app.fetched_mtproto.clone());
    if combined.is_empty() {
        app.settings.error = Some(tf(app.lang, "settings.err_no_proxies", &[&file_label]));
        return Task::none();
    }

    let judges = Arc::new(judge::filter_judges(&app.config.judge_endpoints));

    app.screen = Screen::Results;
    results::begin(app, file_label.clone(), combined.len() as u32, concurrency, timeout);

    let judges_for_fetch = judges.clone();
    Task::perform(
        async move { judge::fetch_real_ip(timeout, &judges_for_fetch).await.unwrap_or_default() },
        move |real_ip| {
            super::Message::Results(results::Message::RealIpReady {
                combined,
                judges,
                real_ip: Arc::new(real_ip),
                concurrency,
                timeout,
                file_label,
            })
        },
    )
}

fn field<'a>(label: &'a str, value: &'a str, on_change: fn(String) -> Message) -> iced::widget::Column<'a, Message> {
    column![
        text(label).size(11).color(super::theme::DIM),
        text_input("", value).on_input(on_change).padding(8),
    ]
    .spacing(6)
}

pub fn view(app: &App) -> Element<'_, Message> {
    let judge_checkboxes = column(KNOWN_JUDGES.iter().map(|(url, label)| {
        let enabled = app.config.judge_endpoints.iter().any(|u| u == url);
        let url = url.to_string();
        checkbox(enabled).label(*label).on_toggle(move |v| Message::JudgeToggled(url.clone(), v)).into()
    }))
    .spacing(6);

    let panel = container(
        column![
            field(t(app.lang, "settings.file_label"), &app.settings.file, Message::FileChanged),
            field(t(app.lang, "settings.concurrency_label"), &app.settings.concurrency, Message::ConcurrencyChanged),
            field(t(app.lang, "settings.timeout_label"), &app.settings.timeout, Message::TimeoutChanged),
            column![text(t(app.lang, "settings.judge_endpoints")).size(11).color(super::theme::DIM), judge_checkboxes].spacing(6),
            button(text(t(app.lang, "settings.start_check"))).on_press(Message::Start).padding(10),
        ]
        .spacing(16),
    )
    .padding(20)
    .style(super::theme::glass_panel)
    .width(Fill);

    let error_row: Element<'_, Message> = if let Some(err) = &app.settings.error {
        text(err.clone()).color(super::theme::DANGER).size(12).into()
    } else {
        iced::widget::Space::new().into()
    };

    let content = column![panel, error_row].spacing(12).padding(16).width(Fill);

    scrollable(content).width(Fill).height(Fill).into()
}
