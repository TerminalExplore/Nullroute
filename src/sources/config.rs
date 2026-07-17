use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceType {
    Api,
    Github,
    Scrape,
}

/// API ID/hash are obtained by the user themselves from my.telegram.org —
/// never embedded in the app. `channels` is the list of usernames scanned
/// for MTProto proxy links (`tg://proxy?...`) on each fetch.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramConfig {
    pub api_id: u32,
    pub api_hash: String,
    pub channels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    #[serde(rename = "type")]
    pub source_type: SourceType,
    pub url: String,
    pub enabled: bool,
}

fn default_interval() -> u32 {
    10
}

fn default_language() -> String {
    "en".to_string()
}

/// Must stay in sync with the URLs in `engine::judge::default_judges()` —
/// arbitrary user-supplied judge URLs aren't supported since each of the 3
/// built-ins has its own hand-written response parser (see judge.rs), so
/// this list is only ever a subset/reordering of these exact 3 strings.
fn default_judge_endpoints() -> Vec<String> {
    vec![
        "http://httpbin.org/get".into(),
        "https://postman-echo.com/get".into(),
        "https://api.ipify.org?format=json".into(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub sources: Vec<Source>,
    #[serde(default)]
    pub auto_refresh: bool,
    #[serde(default = "default_interval")]
    pub interval_minutes: u32,
    #[serde(default = "default_judge_endpoints")]
    pub judge_endpoints: Vec<String>,
    #[serde(default)]
    pub telegram: Option<TelegramConfig>,
    /// GUI display language, an `i18n::Lang` code ("en"/"ru"/"es"/"de"/"fr"/"zh").
    /// Kept as a plain string here (not the GUI's `Lang` enum) so the
    /// engine-level config type doesn't depend on the GUI layer.
    #[serde(default = "default_language")]
    pub language: String,
}

pub fn load_config(path: &Path) -> anyhow::Result<AppConfig> {
    let data = std::fs::read_to_string(path)?;
    Ok(serde_yaml::from_str(&data)?)
}

pub fn save_config(path: &Path, cfg: &AppConfig) -> anyhow::Result<()> {
    let data = serde_yaml::to_string(cfg)?;
    std::fs::write(path, data)?;
    Ok(())
}

/// Starter config shipped so the sources screen isn't empty on first run.
/// Matches the approved sources.svg mockup exactly (8 enabled entries);
/// us-proxy.org is added disabled by default (from the task's module list)
/// so the mockup's "8 enabled" header stays accurate.
pub fn default_config() -> AppConfig {
    AppConfig {
        sources: vec![
            Source {
                name: "proxyscrape.com".into(),
                source_type: SourceType::Api,
                url: "https://api.proxyscrape.com/v2/?request=getproxies&protocol=http".into(),
                enabled: true,
            },
            Source {
                name: "geonode.com".into(),
                source_type: SourceType::Api,
                url: "https://proxylist.geonode.com/api/proxy-list?limit=500&page=1&sort_by=lastChecked&sort_type=desc".into(),
                enabled: true,
            },
            Source {
                name: "TheSpeedX/PROXY-List".into(),
                source_type: SourceType::Github,
                url: "https://raw.githubusercontent.com/TheSpeedX/PROXY-List/master/http.txt".into(),
                enabled: true,
            },
            Source {
                name: "monosans/proxy-list".into(),
                source_type: SourceType::Github,
                url: "https://raw.githubusercontent.com/monosans/proxy-list/main/proxies/http.txt".into(),
                enabled: true,
            },
            Source {
                name: "clarketm/proxy-list".into(),
                source_type: SourceType::Github,
                url: "https://raw.githubusercontent.com/clarketm/proxy-list/master/proxy-list-raw.txt".into(),
                enabled: true,
            },
            Source {
                name: "jetkai/proxy-list".into(),
                source_type: SourceType::Github,
                url: "https://raw.githubusercontent.com/jetkai/proxy-list/main/txt/proxies-http.txt".into(),
                enabled: true,
            },
            Source {
                name: "free-proxy-list.net".into(),
                source_type: SourceType::Scrape,
                url: "https://free-proxy-list.net/".into(),
                enabled: true,
            },
            Source {
                name: "sslproxies.org".into(),
                source_type: SourceType::Scrape,
                url: "https://www.sslproxies.org/".into(),
                enabled: true,
            },
            Source {
                name: "us-proxy.org".into(),
                source_type: SourceType::Scrape,
                url: "https://www.us-proxy.org/".into(),
                enabled: false,
            },
        ],
        auto_refresh: false,
        interval_minutes: 10,
        judge_endpoints: default_judge_endpoints(),
        telegram: None,
        language: default_language(),
    }
}
