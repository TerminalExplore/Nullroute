use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp: u64,
    pub file: String,
    pub total: u32,
    pub alive: u32,
    pub dead: u32,
    pub avg_latency_ms: u32,
    pub concurrency: u32,
}

/// Appends one JSON-per-line record. A plain log file rather than a database
/// since history is small (one line per check run) and only ever read
/// sequentially by the history screen.
pub fn append_entry(path: &Path, entry: &HistoryEntry) -> anyhow::Result<()> {
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(f, "{}", serde_json::to_string(entry)?)?;
    Ok(())
}

/// Reads all entries, newest first. Malformed lines are skipped rather than
/// failing the whole read — the log is append-only and hand-editing it isn't
/// expected, but a half-written line (e.g. after a crash mid-write) shouldn't
/// make the entire history unreadable.
pub fn load_entries(path: &Path) -> Vec<HistoryEntry> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut entries: Vec<HistoryEntry> = content
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    entries.reverse();
    entries
}

pub fn clear(path: &Path) -> anyhow::Result<()> {
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
