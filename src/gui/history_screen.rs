use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Fill, Task};

use crate::history;
use crate::paths::resolve_path;

use super::i18n::t;
use super::App;

#[derive(Default)]
pub struct State {
    entries: Vec<history::HistoryEntry>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Clear,
}

fn format_when(ts: u64) -> String {
    // Kept simple (no chrono formatting dependency for the GUI layer):
    // shown as seconds-since-epoch is unreadable, so convert to a rough
    // local-ish timestamp string via std::time.
    let duration = std::time::Duration::from_secs(ts);
    let datetime = std::time::UNIX_EPOCH + duration;
    format!("{datetime:?}")
}

pub fn update(app: &mut App, message: Message) -> Task<super::Message> {
    match message {
        Message::Refresh => {
            app.history.entries = history::load_entries(&resolve_path("history.jsonl"));
            Task::none()
        }
        Message::Clear => {
            let _ = history::clear(&resolve_path("history.jsonl"));
            app.history.entries.clear();
            Task::none()
        }
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let header = row![
        text(t(app.lang, "history.col_when")).width(Fill),
        text(t(app.lang, "history.col_file")).width(Fill),
        text(t(app.lang, "results.total")).width(60),
        text(t(app.lang, "results.alive")).width(60),
        text(t(app.lang, "results.dead")).width(60),
        text(t(app.lang, "history.col_avg_ms")).width(70),
        text(t(app.lang, "history.col_conc")).width(50),
    ]
    .spacing(8);

    let rows = app.history.entries.iter().map(|e| {
        row![
            text(format_when(e.timestamp)).width(Fill).size(12),
            text(e.file.clone()).width(Fill).size(12),
            text(e.total.to_string()).width(60).size(12),
            text(e.alive.to_string()).width(60).size(12),
            text(e.dead.to_string()).width(60).size(12),
            text(e.avg_latency_ms.to_string()).width(70).size(12),
            text(e.concurrency.to_string()).width(50).size(12),
        ]
        .spacing(8)
        .into()
    });

    let table = container(scrollable(column(rows).spacing(4)))
        .padding(16)
        .style(super::theme::glass_panel)
        .width(Fill)
        .height(Fill);

    column![header, table, button(t(app.lang, "history.clear")).on_press(Message::Clear)]
    .spacing(12)
    .padding(16)
    .width(Fill)
    .height(Fill)
    .into()
}
