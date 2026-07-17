use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::task::sipper;
use iced::widget::{button, checkbox, column, container, row, scrollable, text};
use iced::{Element, Fill, Task};

use crate::engine::proxyaddr::ProxyAddr;
use crate::sources::config::SourceType;
use crate::sources::dedup::{self, DedupSummary};

use super::i18n::{t, tf};
use super::App;

#[derive(Debug, Clone)]
struct SourceStatus {
    last_fetch: Option<String>,
    found: Option<usize>,
    error: bool,
}

pub struct State {
    status: HashMap<String, SourceStatus>,
    total_fetched: usize,
    total_unique: usize,
    fetching: bool,
    next_refresh_at: Option<Instant>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            status: HashMap::new(),
            total_fetched: 0,
            total_unique: 0,
            fetching: false,
            next_refresh_at: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceProgress {
    name: String,
    count: Option<usize>,
    error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    ToggleSource(String, bool),
    FetchNow,
    SourceProgress(SourceProgress),
    FetchResult(Vec<ProxyAddr>, DedupSummary),
    ToggleAutoRefresh,
    IntervalChanged(i32),
}

pub fn update(app: &mut App, message: Message) -> Task<super::Message> {
    match message {
        Message::ToggleSource(name, enabled) => {
            if let Some(src) = app.config.sources.iter_mut().find(|s| s.name == name) {
                src.enabled = enabled;
            }
            let _ = crate::sources::config::save_config(&app.config_path, &app.config);
            Task::none()
        }
        Message::FetchNow => fetch_sources_task(app),
        Message::SourceProgress(p) => {
            let entry = app.sources.status.entry(p.name).or_insert(SourceStatus { last_fetch: None, found: None, error: false });
            if let Some(err) = p.error {
                entry.error = true;
                entry.found = None;
                let _ = err;
            } else {
                entry.error = false;
                entry.found = p.count;
                entry.last_fetch = Some(t(app.lang, "sources.just_now").to_string());
            }
            Task::none()
        }
        Message::ToggleAutoRefresh => {
            app.config.auto_refresh = !app.config.auto_refresh;
            app.sources.next_refresh_at = if app.config.auto_refresh {
                Some(Instant::now() + Duration::from_secs(app.config.interval_minutes as u64 * 60))
            } else {
                None
            };
            let _ = crate::sources::config::save_config(&app.config_path, &app.config);
            Task::none()
        }
        Message::IntervalChanged(delta) => {
            let next = (app.config.interval_minutes as i32 + delta).clamp(1, 60) as u32;
            app.config.interval_minutes = next;
            if app.config.auto_refresh {
                app.sources.next_refresh_at = Some(Instant::now() + Duration::from_secs(next as u64 * 60));
            }
            let _ = crate::sources::config::save_config(&app.config_path, &app.config);
            Task::none()
        }
        Message::FetchResult(addrs, summary) => {
            app.fetched = addrs;
            app.sources.total_fetched = summary.total_fetched;
            app.sources.total_unique = summary.unique;
            app.sources.fetching = false;
            Task::none()
        }
    }
}

fn fetch_sources_task(app: &mut App) -> Task<super::Message> {
    app.sources.fetching = true;
    let sources: Vec<crate::sources::config::Source> = app.config.sources.iter().filter(|s| s.enabled).cloned().collect();

    Task::sip(
        sipper(async move |mut progress| {
            let client = reqwest::Client::new();
            let timeout = Duration::from_secs(15);
            let mut lists = Vec::new();
            for src in &sources {
                match crate::sources::fetch_source(&client, timeout, src).await {
                    Ok(tokens) => {
                        let _ = progress
                            .send(SourceProgress { name: src.name.clone(), count: Some(tokens.len()), error: None })
                            .await;
                        lists.push(tokens);
                    }
                    Err(e) => {
                        let _ = progress
                            .send(SourceProgress { name: src.name.clone(), count: None, error: Some(e.to_string()) })
                            .await;
                    }
                }
            }
            dedup::dedupe(lists)
        }),
        |p| super::Message::Sources(Message::SourceProgress(p)),
        |(addrs, summary): (Vec<ProxyAddr>, DedupSummary)| super::Message::Sources(Message::FetchResult(addrs, summary)),
    )
}

pub fn tick(app: &mut App, now: Instant) -> Task<super::Message> {
    if !app.config.auto_refresh {
        return Task::none();
    }
    match app.sources.next_refresh_at {
        None => {
            app.sources.next_refresh_at = Some(now + Duration::from_secs(app.config.interval_minutes as u64 * 60));
            Task::none()
        }
        Some(at) if now >= at => {
            app.sources.next_refresh_at = Some(now + Duration::from_secs(app.config.interval_minutes as u64 * 60));
            fetch_sources_task(app)
        }
        _ => Task::none(),
    }
}

fn badge_color(t: SourceType) -> iced::Color {
    match t {
        SourceType::Api => super::theme::INFO,
        SourceType::Github => super::theme::PURPLE,
        SourceType::Scrape => super::theme::WARNING,
    }
}

fn badge_label(t: SourceType) -> &'static str {
    match t {
        SourceType::Api => "API",
        SourceType::Github => "GITHUB",
        SourceType::Scrape => "SCRAPE",
    }
}

fn sources_section(app: &App) -> Element<'_, Message> {
    let enabled_count = app.config.sources.iter().filter(|s| s.enabled).count();

    let rows: Vec<Element<'_, Message>> = app
        .config
        .sources
        .iter()
        .map(|src| {
            let status = app.sources.status.get(&src.name);
            let last_fetch = status.and_then(|s| s.last_fetch.clone()).unwrap_or_else(|| "—".to_string());
            let found = status
                .map(|s| {
                    if s.error {
                        t(app.lang, "sources.error").to_string()
                    } else {
                        s.found.map(|f| f.to_string()).unwrap_or_else(|| "—".to_string())
                    }
                })
                .unwrap_or_else(|| "—".to_string());

            let name = src.name.clone();
            row![
                checkbox(src.enabled).on_toggle(move |v| Message::ToggleSource(name.clone(), v)),
                text(src.name.clone()).width(Fill),
                container(text(badge_label(src.source_type)).size(10).color(badge_color(src.source_type))).padding([2, 6]),
                text(last_fetch).width(80),
                text(found).width(60),
            ]
            .spacing(8)
            .align_y(iced::Center)
            .into()
        })
        .collect();

    let source_list = container(scrollable(column(rows).spacing(6))).padding(12).style(super::theme::glass_panel).width(Fill).height(180);

    let auto_refresh_label =
        if app.config.auto_refresh { t(app.lang, "sources.auto_refresh_on") } else { t(app.lang, "sources.auto_refresh_off") };
    let auto_refresh_row = row![
        button(auto_refresh_label).on_press(Message::ToggleAutoRefresh),
        text(t(app.lang, "sources.every")).size(12),
        button("-").on_press(Message::IntervalChanged(-1)),
        text(tf(app.lang, "sources.min", &[&app.config.interval_minutes.to_string()])).size(12),
        button("+").on_press(Message::IntervalChanged(1)),
    ]
    .spacing(8)
    .align_y(iced::Center);

    let fetch_label = if app.sources.fetching { t(app.lang, "sources.fetching") } else { t(app.lang, "sources.fetch_now") };

    let content = column![
        text(tf(app.lang, "sources.enabled_count", &[&enabled_count.to_string()])).size(11).color(super::theme::DIM),
        source_list,
        row![
            text(t(app.lang, "sources.total_fetched")).size(12).color(super::theme::DIM),
            iced::widget::Space::new().width(Fill),
            text(app.sources.total_fetched.to_string()).size(12),
        ],
        row![
            text(t(app.lang, "sources.unique_after_dedup")).size(12).color(super::theme::DIM),
            iced::widget::Space::new().width(Fill),
            text(app.sources.total_unique.to_string()).size(12).color(super::theme::ACCENT),
        ],
        auto_refresh_row,
        button(fetch_label).on_press(Message::FetchNow),
    ]
    .spacing(12)
    .width(Fill);

    content.into()
}

/// The Sources and Telegram screens were merged into one page — the sidebar
/// still lists them as two separate entries (both navigate here) for
/// direct-access convenience, but there's only one `Screen` variant
/// (`Screen::Sources`) and one view function now.
pub fn view(app: &App) -> Element<'_, super::Message> {
    let telegram_section = super::telegram_screen::view(app).map(super::Message::Telegram);

    scrollable(column![sources_section(app).map(super::Message::Sources), telegram_section].spacing(24).padding(16))
        .width(Fill)
        .height(Fill)
        .into()
}
