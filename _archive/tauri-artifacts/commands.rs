use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

use crate::engine::{io as engine_io, judge, proxyaddr::ProxyAddr, worker};
use crate::history::{self, HistoryEntry};
use crate::sources::config::AppConfig;
use crate::sources::scheduler::AutoRefreshScheduler;
use crate::sources::{self, dedup};
use crate::telegram::{self, client::LoginOutcome};

#[derive(Default)]
pub struct CheckStats {
    pub checked: AtomicU32,
    pub total: AtomicU32,
    pub running: AtomicBool,
    pub last_checked_snapshot: AtomicU32,
}

/// Resolves relative user-facing paths (proxy list file, working.txt,
/// results.csv, sources.yaml) against the directory containing the running
/// executable rather than the process's current working directory. Those
/// differ under `cargo tauri dev` (its CWD ends up inside `src-tauri/`,
/// which is why a plain "proxy.txt" wasn't found there) but coincide for
/// the packaged app (CWD is the exe's own folder when double-clicked), so
/// this is a no-op for the shipped build and a real fix for local dev.
pub fn resolve_path(input: &str) -> PathBuf {
    let p = Path::new(input);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    match std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.to_path_buf())) {
        Some(dir) => dir.join(p),
        None => p.to_path_buf(),
    }
}

pub struct AppState {
    pub cancel_token: AsyncMutex<Option<CancellationToken>>,
    pub config: AsyncMutex<AppConfig>,
    pub config_path: PathBuf,
    pub fetched: AsyncMutex<Vec<ProxyAddr>>,
    pub fetched_mtproto: AsyncMutex<Vec<ProxyAddr>>,
    pub stats: Arc<CheckStats>,
    pub scheduler: AutoRefreshScheduler,
    pub telegram: telegram::client::TelegramState,
}

#[derive(Serialize, Clone)]
struct ProxyResultPayload {
    proxy: String,
    working: bool,
    anonymity: String,
    latency_ms: u64,
    error: Option<String>,
}

impl From<&worker::CheckResult> for ProxyResultPayload {
    fn from(r: &worker::CheckResult) -> Self {
        Self {
            proxy: r.addr.to_string(),
            working: r.working,
            anonymity: r.anonymity.clone(),
            latency_ms: r.latency_ms,
            error: r.err.clone(),
        }
    }
}

#[tauri::command]
pub async fn start_check(
    app: AppHandle,
    state: State<'_, AppState>,
    file: String,
    concurrency: u32,
    timeout_secs: u32,
) -> Result<(), String> {
    let file_paths: Vec<&str> = file
        .split(|c| c == ',' || c == '\n')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if file_paths.is_empty() {
        return Err("no proxy list file specified".to_string());
    }

    let mut file_addrs = Vec::new();
    for p in &file_paths {
        let resolved = resolve_path(p);
        let (addrs, _warnings) = engine_io::read_proxy_list(&resolved).map_err(|e| e.to_string())?;
        file_addrs.extend(addrs);
    }
    let fetched = state.fetched.lock().await.clone();
    let fetched_mtproto = state.fetched_mtproto.lock().await.clone();
    let combined = dedup::merge_file_and_sources(file_addrs, fetched);
    let combined = dedup::merge_file_and_sources(combined, fetched_mtproto);
    if combined.is_empty() {
        return Err(format!("no valid proxies found in {file} (and no fetched sources)"));
    }

    let timeout = Duration::from_secs(timeout_secs.max(1) as u64);
    let judge_endpoints = state.config.lock().await.judge_endpoints.clone();
    let judges = Arc::new(judge::filter_judges(&judge_endpoints));
    let real_ip = judge::fetch_real_ip(timeout, &judges).await.unwrap_or_default();

    let cancel = CancellationToken::new();
    *state.cancel_token.lock().await = Some(cancel.clone());

    state.stats.checked.store(0, Ordering::SeqCst);
    state.stats.total.store(combined.len() as u32, Ordering::SeqCst);
    state.stats.last_checked_snapshot.store(0, Ordering::SeqCst);
    state.stats.running.store(true, Ordering::SeqCst);

    // Emitted once, upfront, so the results table can show every proxy as
    // CHECKING immediately instead of staying empty until the first result
    // streams in.
    let addr_strings: Vec<String> = combined.iter().map(|a| a.to_string()).collect();
    let _ = app.emit("check-started", &addr_strings);

    let mut rx = worker::start_checks(
        combined,
        concurrency.max(1) as usize,
        timeout,
        judges,
        Arc::new(real_ip),
        cancel,
    );

    let app_handle = app.clone();
    let stats = state.stats.clone();
    let history_file_label = file.clone();
    tokio::spawn(async move {
        let mut results = Vec::new();
        while let Some(r) = rx.recv().await {
            stats.checked.fetch_add(1, Ordering::SeqCst);
            let payload = ProxyResultPayload::from(&r);
            let _ = app_handle.emit("proxy-result", &payload);
            results.push(r);
        }
        stats.running.store(false, Ordering::SeqCst);
        let _ = engine_io::write_working_list(&resolve_path("working.txt"), &results);
        let _ = engine_io::write_csv_report(&resolve_path("results.csv"), &results);

        let alive: Vec<&worker::CheckResult> = results.iter().filter(|r| r.working).collect();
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
            file: history_file_label,
            total: results.len() as u32,
            alive: alive.len() as u32,
            dead: (results.len() - alive.len()) as u32,
            avg_latency_ms,
            concurrency,
        };
        let _ = history::append_entry(&resolve_path("history.jsonl"), &entry);
    });

    Ok(())
}

#[tauri::command]
pub async fn stop_check(state: State<'_, AppState>) -> Result<(), String> {
    if let Some(token) = state.cancel_token.lock().await.take() {
        token.cancel();
    }
    Ok(())
}

#[derive(Serialize)]
pub struct FetchSummary {
    pub total_fetched: usize,
    pub unique: usize,
    pub malformed: usize,
}

fn unix_now() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Shared by the `fetch_sources` command and the auto-refresh scheduler's
/// periodic tick, so both paths behave identically.
pub async fn run_fetch_sources(app: &AppHandle) -> anyhow::Result<FetchSummary> {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().await.clone();
    let client = reqwest::Client::new();
    let timeout = Duration::from_secs(15);

    let mut lists = Vec::new();
    for src in cfg.sources.iter().filter(|s| s.enabled) {
        match sources::fetch_source(&client, timeout, src).await {
            Ok(tokens) => {
                let _ = app.emit(
                    "fetch-progress",
                    serde_json::json!({
                        "name": src.name,
                        "count": tokens.len(),
                        "last_fetch": unix_now(),
                    }),
                );
                lists.push(tokens);
            }
            Err(e) => {
                let _ = app.emit(
                    "fetch-progress",
                    serde_json::json!({
                        "name": src.name,
                        "count": 0,
                        "error": e.to_string(),
                    }),
                );
            }
        }
    }

    let (addrs, summary) = dedup::dedupe(lists);
    *state.fetched.lock().await = addrs;

    Ok(FetchSummary {
        total_fetched: summary.total_fetched,
        unique: summary.unique,
        malformed: summary.malformed,
    })
}

#[tauri::command]
pub async fn fetch_sources(app: AppHandle) -> Result<FetchSummary, String> {
    run_fetch_sources(&app).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn toggle_source(state: State<'_, AppState>, name: String, enabled: bool) -> Result<(), String> {
    let mut cfg = state.config.lock().await;
    if let Some(src) = cfg.sources.iter_mut().find(|s| s.name == name) {
        src.enabled = enabled;
    }
    sources::config::save_config(&state.config_path, &cfg).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_auto_refresh(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
    interval_minutes: u32,
) -> Result<(), String> {
    {
        let mut cfg = state.config.lock().await;
        cfg.auto_refresh = enabled;
        cfg.interval_minutes = interval_minutes.max(1);
        sources::config::save_config(&state.config_path, &cfg).map_err(|e| e.to_string())?;
    }

    if enabled {
        let app_for_tick = app.clone();
        state
            .scheduler
            .set_interval(interval_minutes, move || {
                let app = app_for_tick.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = run_fetch_sources(&app).await;
                });
            })
            .await
            .map_err(|e| e.to_string())?;
    } else {
        state.scheduler.clear().await.map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub async fn write_export_file(filename: String, content: String) -> Result<String, String> {
    let path = resolve_path(&filename);
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn load_history() -> Result<Vec<HistoryEntry>, String> {
    Ok(history::load_entries(&resolve_path("history.jsonl")))
}

#[tauri::command]
pub async fn clear_history() -> Result<(), String> {
    history::clear(&resolve_path("history.jsonl")).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn telegram_session_status() -> Result<bool, String> {
    Ok(telegram::client::session_file_exists())
}

#[tauri::command]
pub async fn telegram_login_start(
    state: State<'_, AppState>,
    api_id: u32,
    api_hash: String,
    phone: String,
) -> Result<(), String> {
    telegram::client::login_start(&state.telegram, api_id as i32, &api_hash, &phone)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn telegram_login_code(state: State<'_, AppState>, code: String) -> Result<LoginOutcome, String> {
    telegram::client::login_code(&state.telegram, &code).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn telegram_login_password(state: State<'_, AppState>, password: String) -> Result<(), String> {
    telegram::client::login_password(&state.telegram, &password)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn telegram_logout(state: State<'_, AppState>) -> Result<(), String> {
    telegram::client::logout(&state.telegram).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn set_telegram_config(
    state: State<'_, AppState>,
    api_id: u32,
    api_hash: String,
    channels: Vec<String>,
) -> Result<(), String> {
    let mut cfg = state.config.lock().await;
    cfg.telegram = Some(sources::config::TelegramConfig { api_id, api_hash, channels });
    sources::config::save_config(&state.config_path, &cfg).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn fetch_telegram_proxies(state: State<'_, AppState>) -> Result<FetchSummary, String> {
    let telegram_cfg = state
        .config
        .lock()
        .await
        .telegram
        .clone()
        .ok_or_else(|| "telegram is not configured yet".to_string())?;

    let client = telegram::client::ensure_connected(&state.telegram, telegram_cfg.api_id as i32)
        .await
        .map_err(|e| e.to_string())?;
    let (addrs, summary) = telegram::scan::scan_channels(&client, &telegram_cfg.channels).await;
    *state.fetched_mtproto.lock().await = addrs;

    Ok(FetchSummary {
        total_fetched: summary.total_fetched,
        unique: summary.unique,
        malformed: summary.malformed,
    })
}

#[tauri::command]
pub async fn set_judge_endpoints(state: State<'_, AppState>, enabled_urls: Vec<String>) -> Result<(), String> {
    let mut cfg = state.config.lock().await;
    cfg.judge_endpoints = enabled_urls;
    sources::config::save_config(&state.config_path, &cfg).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn load_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    Ok(state.config.lock().await.clone())
}

#[tauri::command]
pub async fn save_config(state: State<'_, AppState>) -> Result<(), String> {
    let cfg = state.config.lock().await;
    sources::config::save_config(&state.config_path, &cfg).map_err(|e| e.to_string())
}
