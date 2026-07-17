use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::mouse;
use iced::task::sipper;
use iced::widget::canvas::{self, Canvas, Geometry, Path, Stroke};
use iced::widget::{button, center, column, container, mouse_area, opaque, pick_list, row, scrollable, stack, text, text_input};
use iced::{Center, Color, Element, Fill, Point, Rectangle, Renderer, Subscription, Task, Theme};
use tokio_util::sync::CancellationToken;

use crate::engine::io as engine_io;
use crate::engine::judge::JudgeEndpoint;
use crate::engine::proxyaddr::ProxyAddr;
use crate::engine::worker::{self, CheckResult};
use crate::history::{self, HistoryEntry};
use crate::paths::resolve_path;

use super::i18n::{t, tf, Lang};
use super::App;

const SPARKLINE_LEN: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterTab {
    All,
    Alive,
    Dead,
    Elite,
    Anon,
    Trans,
}

impl FilterTab {
    const ALL: &'static [FilterTab] = &[
        FilterTab::All,
        FilterTab::Alive,
        FilterTab::Dead,
        FilterTab::Elite,
        FilterTab::Anon,
        FilterTab::Trans,
    ];

    fn label(self, lang: Lang) -> &'static str {
        match self {
            FilterTab::All => t(lang, "results.tab_all"),
            FilterTab::Alive => t(lang, "results.tab_alive"),
            FilterTab::Dead => t(lang, "results.tab_dead"),
            FilterTab::Elite => t(lang, "results.tab_elite"),
            FilterTab::Anon => t(lang, "results.tab_anon"),
            FilterTab::Trans => t(lang, "results.tab_trans"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Proxy,
    Status,
    Anon,
    Latency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowStatus {
    Checking,
    Alive,
    Dead,
}

#[derive(Debug, Clone)]
pub struct RowData {
    pub proxy: String,
    pub status: RowStatus,
    pub anonymity: String,
    pub latency_ms: u64,
    pub error: Option<String>,
}

fn protocol_of(proxy: &str) -> &str {
    match proxy.find("://") {
        Some(idx) => &proxy[..idx],
        None => "http",
    }
}

pub fn passes_filter(row: &RowData, filter: FilterTab) -> bool {
    match filter {
        FilterTab::All => true,
        FilterTab::Alive => row.status == RowStatus::Alive,
        FilterTab::Dead => row.status == RowStatus::Dead,
        FilterTab::Elite => row.status == RowStatus::Alive && row.anonymity == "elite",
        FilterTab::Anon => row.status == RowStatus::Alive && row.anonymity == "anonymous",
        FilterTab::Trans => row.status == RowStatus::Alive && row.anonymity == "transparent",
    }
}

pub fn passes_protocol(row: &RowData, protocol: &str) -> bool {
    protocol == "all" || protocol_of(&row.proxy) == protocol
}

pub fn passes_search(row: &RowData, query: &str) -> bool {
    query.is_empty() || row.proxy.to_lowercase().contains(&query.to_lowercase())
}

fn rank_status(status: &RowStatus) -> u8 {
    match status {
        RowStatus::Alive => 0,
        RowStatus::Checking => 1,
        RowStatus::Dead => 2,
    }
}

pub fn compare_rows(a: &RowData, b: &RowData, key: SortKey, asc: bool) -> std::cmp::Ordering {
    let ord = match key {
        SortKey::Status => rank_status(&a.status).cmp(&rank_status(&b.status)),
        SortKey::Anon => a.anonymity.cmp(&b.anonymity),
        SortKey::Latency => a.latency_ms.cmp(&b.latency_ms),
        SortKey::Proxy => a.proxy.cmp(&b.proxy),
    };
    if asc { ord } else { ord.reverse() }
}

pub struct State {
    rows: Vec<RowData>,
    row_index: HashMap<String, usize>,
    filter: FilterTab,
    protocol: String,
    search: String,
    sort_key: SortKey,
    sort_asc: bool,
    running: bool,
    checked: u32,
    total_expected: u32,
    file_label: String,
    concurrency: u32,
    timeout: Duration,
    cancel_token: Option<CancellationToken>,
    task_handle: Option<iced::task::Handle>,
    sparkline: Vec<u32>,
    last_checked_for_rate: u32,
    selected: Option<String>,
    export_status: Option<String>,
    /// Eases toward the real checked/total percentage instead of jumping to
    /// it, so the progress bar fill animates smoothly. Purely cosmetic —
    /// `checked`/`total_expected` (the exact counts shown as text) aren't
    /// affected.
    display_progress_pct: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            row_index: HashMap::new(),
            filter: FilterTab::All,
            protocol: "all".to_string(),
            search: String::new(),
            sort_key: SortKey::Proxy,
            sort_asc: true,
            running: false,
            checked: 0,
            total_expected: 0,
            file_label: String::new(),
            concurrency: 0,
            timeout: Duration::from_secs(8),
            cancel_token: None,
            task_handle: None,
            sparkline: vec![0; SPARKLINE_LEN],
            last_checked_for_rate: 0,
            selected: None,
            export_status: None,
            display_progress_pct: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    RealIpReady {
        combined: Vec<ProxyAddr>,
        judges: Arc<Vec<JudgeEndpoint>>,
        real_ip: Arc<String>,
        concurrency: u32,
        timeout: Duration,
        file_label: String,
    },
    ProxyChecked(CheckResult),
    CheckFinished(Vec<CheckResult>),
    ToggleRun,
    FilterChanged(FilterTab),
    SearchChanged(String),
    ProtocolChanged(String),
    SortChanged(SortKey),
    RowClicked(String),
    CloseModal,
    Export,
    ExportDone(Result<String, String>),
    AnimationTick,
}

/// Resets the table/stats to a fresh in-progress state. Called synchronously
/// from `settings::start_check` right before the async real-IP fetch begins.
pub fn begin(app: &mut App, file_label: String, total: u32, concurrency: u32, timeout: Duration) {
    let s = &mut app.results;
    s.rows.clear();
    s.row_index.clear();
    s.filter = FilterTab::All;
    s.running = true;
    s.checked = 0;
    s.total_expected = total;
    s.file_label = file_label;
    s.concurrency = concurrency;
    s.timeout = timeout;
    s.sparkline = vec![0; SPARKLINE_LEN];
    s.last_checked_for_rate = 0;
    s.selected = None;
    s.export_status = None;
    s.display_progress_pct = 0.0;
}

fn target_progress_pct(s: &State) -> f32 {
    if s.total_expected > 0 { (s.checked as f32 / s.total_expected as f32) * 100.0 } else { 0.0 }
}

pub fn tick(app: &mut App, _now: Instant) -> Task<super::Message> {
    if app.results.running {
        let checked = app.results.checked;
        let rate = checked.saturating_sub(app.results.last_checked_for_rate);
        app.results.last_checked_for_rate = checked;
        app.results.sparkline.remove(0);
        app.results.sparkline.push(rate);
    }
    Task::none()
}

pub fn subscription(app: &App) -> Subscription<Message> {
    // Only ticks (at a smooth ~60fps) while the displayed bar hasn't caught
    // up to the real percentage yet — no animation frames wasted once it
    // settles, but still catches the tail end of a fast-finishing check.
    if (target_progress_pct(&app.results) - app.results.display_progress_pct).abs() > 0.05 {
        iced::time::every(Duration::from_millis(16)).map(|_| Message::AnimationTick)
    } else {
        Subscription::none()
    }
}

fn write_outputs_and_history(results: &[CheckResult], file_label: &str, concurrency: u32) {
    let _ = engine_io::write_working_list(&resolve_path("working.txt"), results);
    let _ = engine_io::write_csv_report(&resolve_path("results.csv"), results);

    let alive: Vec<&CheckResult> = results.iter().filter(|r| r.working).collect();
    let avg_latency_ms = if alive.is_empty() {
        0
    } else {
        (alive.iter().map(|r| r.latency_ms).sum::<u64>() / alive.len() as u64) as u32
    };
    let entry = HistoryEntry {
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        file: file_label.to_string(),
        total: results.len() as u32,
        alive: alive.len() as u32,
        dead: (results.len() - alive.len()) as u32,
        avg_latency_ms,
        concurrency,
    };
    let _ = history::append_entry(&resolve_path("history.jsonl"), &entry);
}

pub fn update(app: &mut App, message: Message) -> Task<super::Message> {
    match message {
        Message::RealIpReady { combined, judges, real_ip, concurrency, timeout, file_label } => {
            app.results.rows = combined
                .iter()
                .map(|a| RowData {
                    proxy: a.to_string(),
                    status: RowStatus::Checking,
                    anonymity: String::new(),
                    latency_ms: 0,
                    error: None,
                })
                .collect();
            app.results.row_index = app.results.rows.iter().enumerate().map(|(i, r)| (r.proxy.clone(), i)).collect();

            let cancel = CancellationToken::new();
            app.results.cancel_token = Some(cancel.clone());

            let (task, handle) = Task::sip(
                sipper(async move |mut progress| {
                    let mut rx = worker::start_checks(combined, concurrency as usize, timeout, judges, real_ip, cancel);
                    let mut results = Vec::new();
                    while let Some(r) = rx.recv().await {
                        let _ = progress.send(r.clone()).await;
                        results.push(r);
                    }
                    write_outputs_and_history(&results, &file_label, concurrency);
                    results
                }),
                |r| super::Message::Results(Message::ProxyChecked(r)),
                |results| super::Message::Results(Message::CheckFinished(results)),
            )
            .abortable();

            app.results.task_handle = Some(handle);
            task
        }
        Message::ProxyChecked(r) => {
            app.results.checked += 1;
            let proxy = r.addr.to_string();
            let row = RowData {
                proxy: proxy.clone(),
                status: if r.working { RowStatus::Alive } else { RowStatus::Dead },
                anonymity: r.anonymity.clone(),
                latency_ms: r.latency_ms,
                error: r.err.clone(),
            };
            if let Some(&idx) = app.results.row_index.get(&proxy) {
                app.results.rows[idx] = row;
            } else {
                app.results.row_index.insert(proxy, app.results.rows.len());
                app.results.rows.push(row);
            }
            Task::none()
        }
        Message::CheckFinished(_) => {
            app.results.running = false;
            Task::none()
        }
        Message::ToggleRun => {
            if app.results.running {
                if let Some(token) = app.results.cancel_token.take() {
                    token.cancel();
                }
                if let Some(handle) = app.results.task_handle.take() {
                    handle.abort();
                }
                app.results.running = false;
                Task::none()
            } else {
                super::settings::start_check(app)
            }
        }
        Message::FilterChanged(f) => {
            app.results.filter = f;
            Task::none()
        }
        Message::SearchChanged(q) => {
            app.results.search = q;
            Task::none()
        }
        Message::ProtocolChanged(p) => {
            app.results.protocol = p;
            Task::none()
        }
        Message::SortChanged(key) => {
            if app.results.sort_key == key {
                app.results.sort_asc = !app.results.sort_asc;
            } else {
                app.results.sort_key = key;
                app.results.sort_asc = true;
            }
            Task::none()
        }
        Message::RowClicked(proxy) => {
            app.results.selected = Some(proxy);
            Task::none()
        }
        Message::CloseModal => {
            app.results.selected = None;
            Task::none()
        }
        Message::Export => {
            let mut visible: Vec<&RowData> = app
                .results
                .rows
                .iter()
                .filter(|r| passes_filter(r, app.results.filter))
                .filter(|r| passes_protocol(r, &app.results.protocol))
                .filter(|r| passes_search(r, &app.results.search))
                .collect();
            visible.sort_by(|a, b| compare_rows(a, b, app.results.sort_key, app.results.sort_asc));

            let mut csv = String::from("proxy,status,anonymity,latency_ms\n");
            for r in &visible {
                let status = match r.status {
                    RowStatus::Alive => "alive",
                    RowStatus::Dead => "dead",
                    RowStatus::Checking => "checking",
                };
                csv.push_str(&format!("{},{},{},{}\n", r.proxy, status, r.anonymity, r.latency_ms));
            }
            let filename = format!(
                "export_{}.csv",
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
            );
            Task::perform(
                async move {
                    let path = resolve_path(&filename);
                    std::fs::write(&path, csv).map(|_| path.display().to_string()).map_err(|e| e.to_string())
                },
                |r| super::Message::Results(Message::ExportDone(r)),
            )
        }
        Message::ExportDone(result) => {
            app.results.export_status = Some(match result {
                Ok(path) => tf(app.lang, "results.saved_to", &[&path]),
                Err(e) => tf(app.lang, "results.export_failed", &[&e]),
            });
            Task::none()
        }
        Message::AnimationTick => {
            let target = target_progress_pct(&app.results);
            let current = app.results.display_progress_pct;
            let diff = target - current;
            app.results.display_progress_pct = if diff.abs() < 0.05 { target } else { current + diff * 0.25 };
            Task::none()
        }
    }
}

fn stat_row<'a>(label: &'a str, value: String, color: Option<Color>) -> Element<'a, Message> {
    let value_text = match color {
        Some(c) => text(value).color(c),
        None => text(value),
    };
    row![text(label).size(11).color(super::theme::DIM), iced::widget::Space::new().width(Fill), value_text]
        .width(Fill)
        .into()
}

/// checks/sec over the last `SPARKLINE_LEN` seconds. Beyond just a line, this
/// draws: a filled area under the curve, a dim 50%-of-peak gridline with its
/// value labeled (so the shape has an actual scale to read), the line itself
/// smoothed into quadratic-bezier segments (control point at each real
/// sample, endpoint at the midpoint to the next one) instead of raw jagged
/// straight segments, and a highlighted dot on the current (rightmost) value.
struct Sparkline<'a> {
    samples: &'a [u32],
}

impl<'a, Message> canvas::Program<Message> for Sparkline<'a> {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let max_v = self.samples.iter().copied().max().unwrap_or(1).max(1) as f32;
        let n = self.samples.len().max(2);
        let step = bounds.width / (n - 1) as f32;

        // 8% headroom top/bottom so the peak/trough don't sit flush on the edge.
        let plot_h = bounds.height * 0.84;
        let plot_top = bounds.height * 0.08;
        let y_for = |v: u32| plot_top + plot_h - (v as f32 / max_v) * plot_h;

        let mid_y = y_for((max_v / 2.0) as u32);
        let grid = Path::line(Point::new(0.0, mid_y), Point::new(bounds.width, mid_y));
        frame.stroke(&grid, Stroke::default().with_color(Color { a: 0.10, ..super::theme::TEXT }).with_width(1.0));

        let points: Vec<Point> = self.samples.iter().enumerate().map(|(i, &v)| Point::new(i as f32 * step, y_for(v))).collect();

        let smooth = |b: &mut canvas::path::Builder| {
            b.move_to(points[0]);
            for w in points.windows(2) {
                let mid = Point::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0);
                b.quadratic_curve_to(w[0], mid);
            }
            b.line_to(*points.last().unwrap());
        };

        let area = Path::new(|b| {
            b.move_to(Point::new(0.0, bounds.height));
            b.line_to(points[0]);
            smooth(b);
            b.line_to(Point::new(bounds.width, bounds.height));
            b.close();
        });
        frame.fill(&area, Color { a: 0.14, ..super::theme::ACCENT });

        let line = Path::new(smooth);
        frame.stroke(&line, Stroke::default().with_color(super::theme::ACCENT).with_width(1.6));

        if let Some(&last) = points.last() {
            frame.fill(&Path::circle(last, 2.6), super::theme::ACCENT);
        }

        vec![frame.into_geometry()]
    }
}

fn modal<'a>(base: impl Into<Element<'a, Message>>, content: impl Into<Element<'a, Message>>, on_blur: Message) -> Element<'a, Message> {
    stack![
        base.into(),
        opaque(
            mouse_area(center(opaque(content)).style(|_theme| container::Style {
                background: Some(Color { a: 0.7, ..Color::BLACK }.into()),
                ..container::Style::default()
            }))
            .on_press(on_blur)
        )
    ]
    .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let s = &app.results;

    let tabs = row(FilterTab::ALL.iter().map(|&f| {
        let selected = s.filter == f;
        button(text(f.label(app.lang)).size(12))
            .on_press(Message::FilterChanged(f))
            .style(if selected { button::primary } else { button::secondary })
            .into()
    }))
    .spacing(6);

    let protocol_options: Vec<String> =
        ["all", "http", "https", "socks4", "socks4a", "socks5", "mtproto"].iter().map(|p| p.to_string()).collect();
    let protocol_pick = pick_list(protocol_options, Some(s.protocol.clone()), Message::ProtocolChanged);

    let toolbar = row![
        button(if s.running { t(app.lang, "results.stop") } else { t(app.lang, "results.start") }).on_press(Message::ToggleRun),
        text_input(t(app.lang, "results.search_placeholder"), &s.search).on_input(Message::SearchChanged).width(200),
        protocol_pick,
        iced::widget::Space::new().width(Fill),
        button(t(app.lang, "results.export")).on_press(Message::Export),
    ]
    .spacing(10)
    .align_y(Center);

    let mut visible: Vec<&RowData> = s
        .rows
        .iter()
        .filter(|r| passes_filter(r, s.filter))
        .filter(|r| passes_protocol(r, &s.protocol))
        .filter(|r| passes_search(r, &s.search))
        .collect();
    visible.sort_by(|a, b| compare_rows(a, b, s.sort_key, s.sort_asc));

    let header: Element<'_, Message> = row![
        button(text(t(app.lang, "results.col_hostport")).size(11)).on_press(Message::SortChanged(SortKey::Proxy)).style(button::text).width(Fill),
        button(text(t(app.lang, "results.col_status")).size(11)).on_press(Message::SortChanged(SortKey::Status)).style(button::text).width(70),
        button(text(t(app.lang, "results.col_anon")).size(11)).on_press(Message::SortChanged(SortKey::Anon)).style(button::text).width(70),
        button(text(t(app.lang, "results.col_latency")).size(11)).on_press(Message::SortChanged(SortKey::Latency)).style(button::text).width(70),
    ]
    .spacing(8)
    .into();

    let rows: Vec<Element<'_, Message>> = visible
        .iter()
        .map(|r| {
            let status_text = match r.status {
                RowStatus::Alive => t(app.lang, "results.status_alive"),
                RowStatus::Dead => t(app.lang, "results.status_dead"),
                RowStatus::Checking => t(app.lang, "results.status_checking"),
            };
            let status_color = match r.status {
                RowStatus::Alive => super::theme::ACCENT,
                RowStatus::Dead => super::theme::DANGER,
                RowStatus::Checking => super::theme::WARNING,
            };
            let latency_text = if r.status == RowStatus::Alive { format!("{}ms", r.latency_ms) } else { "-".to_string() };
            button(
                row![
                    text(r.proxy.clone()).width(Fill).size(12),
                    text(status_text).color(status_color).size(12).width(70),
                    text(r.anonymity.clone()).size(12).width(70),
                    text(latency_text).size(12).width(70),
                ]
                .spacing(8),
            )
            .on_press(Message::RowClicked(r.proxy.clone()))
            .style(button::text)
            .width(Fill)
            .into()
        })
        .collect();

    let table = container(column![header, scrollable(column(rows).spacing(2))].spacing(6))
        .padding(12)
        .style(super::theme::glass_panel)
        .width(Fill)
        .height(Fill);

    let alive_count = s.rows.iter().filter(|r| r.status == RowStatus::Alive).count();
    let dead_count = s.rows.iter().filter(|r| r.status == RowStatus::Dead).count();
    let checking_count = s.rows.iter().filter(|r| r.status == RowStatus::Checking).count();
    let elite = s.rows.iter().filter(|r| r.status == RowStatus::Alive && r.anonymity == "elite").count();
    let anon = s.rows.iter().filter(|r| r.status == RowStatus::Alive && r.anonymity == "anonymous").count();
    let trans = s.rows.iter().filter(|r| r.status == RowStatus::Alive && r.anonymity == "transparent").count();

    let sidebar = container(
        column![
            text(t(app.lang, "results.stats")).size(11).color(super::theme::DIM),
            stat_row(t(app.lang, "results.total"), s.rows.len().to_string(), None),
            stat_row(t(app.lang, "results.alive"), alive_count.to_string(), Some(super::theme::ACCENT)),
            stat_row(t(app.lang, "results.dead"), dead_count.to_string(), None),
            stat_row(t(app.lang, "results.checking"), checking_count.to_string(), Some(super::theme::WARNING)),
            text(t(app.lang, "results.anonymity")).size(11).color(super::theme::DIM),
            stat_row(t(app.lang, "results.elite"), elite.to_string(), Some(super::theme::ACCENT)),
            stat_row(t(app.lang, "results.col_anon"), anon.to_string(), Some(super::theme::INFO)),
            stat_row(t(app.lang, "results.trans"), trans.to_string(), Some(super::theme::WARNING)),
        ]
        .spacing(8),
    )
    .padding(16)
    .style(super::theme::glass_panel)
    .width(180)
    .height(Fill);

    // Text shows the exact counts (no reason to animate integers); only the
    // bar's fill eases toward them, via `display_progress_pct`.
    let progress_pct = target_progress_pct(s);
    let progress = column![
        text(format!("{} / {} · {:.0}%", s.checked, s.total_expected, progress_pct)).size(11).color(super::theme::DIM),
        iced::widget::progress_bar(0.0..=100.0, s.display_progress_pct),
    ]
    .spacing(4);

    let current_rate = s.sparkline.last().copied().unwrap_or(0);
    let peak_rate = s.sparkline.iter().copied().max().unwrap_or(0);
    let sparkline_panel = container(
        column![
            row![
                text(t(app.lang, "results.checks_per_sec")).size(11).color(super::theme::DIM),
                text(current_rate.to_string()).size(13).color(super::theme::ACCENT),
                iced::widget::Space::new().width(Fill),
                text(t(app.lang, "results.peak")).size(11).color(super::theme::DIM),
                text(peak_rate.to_string()).size(11),
            ]
            .spacing(6)
            .align_y(Center),
            Canvas::new(Sparkline { samples: &s.sparkline }).width(Fill).height(40),
        ]
        .spacing(4),
    )
    .padding(10)
    .style(super::theme::glass_panel)
    .width(Fill);

    let content: Element<'_, Message> = column![
        text(tf(app.lang, "results.proxies_count", &[&s.rows.len().to_string()])).size(11).color(super::theme::DIM),
        tabs,
        progress,
        toolbar,
        row![sidebar, table].spacing(14).height(Fill),
        sparkline_panel,
        text(s.export_status.clone().unwrap_or_default()).size(11).color(super::theme::DIM),
    ]
    .spacing(10)
    .padding(16)
    .width(Fill)
    .height(Fill)
    .into();

    if let Some(proxy) = &s.selected {
        if let Some(row) = s.rows.iter().find(|r| &r.proxy == proxy) {
            let status_text = match row.status {
                RowStatus::Alive => t(app.lang, "results.status_alive"),
                RowStatus::Dead => t(app.lang, "results.status_dead"),
                RowStatus::Checking => t(app.lang, "results.status_checking"),
            };
            let detail = container(
                column![
                    text(row.proxy.clone()).size(16),
                    stat_row(t(app.lang, "results.modal_protocol"), protocol_of(&row.proxy).to_string(), None),
                    stat_row(t(app.lang, "results.col_status"), status_text.to_string(), None),
                    stat_row(t(app.lang, "results.anonymity"), row.anonymity.clone(), None),
                    stat_row(
                        t(app.lang, "results.col_latency"),
                        if row.status == RowStatus::Alive { format!("{}ms", row.latency_ms) } else { "-".to_string() },
                        None,
                    ),
                    stat_row(t(app.lang, "results.modal_error"), row.error.clone().unwrap_or_default(), None),
                    button(t(app.lang, "results.close")).on_press(Message::CloseModal),
                ]
                .spacing(10),
            )
            .padding(20)
            .style(super::theme::glass_panel)
            .width(380);

            return modal(content, detail, Message::CloseModal);
        }
    }

    content
}
