use std::sync::OnceLock;

use regex::Regex;
use serde::Deserialize;

#[derive(Deserialize)]
struct GeonodeResp {
    data: Vec<GeonodeEntry>,
}

#[derive(Deserialize)]
struct GeonodeEntry {
    ip: String,
    port: String,
}

fn ip_port_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}:\d{1,5}\b").expect("valid regex"))
}

/// Tries the known geonode.com JSON shape (`{"data":[{"ip":...,"port":...}]}`)
/// first; falls back to generic ip:port extraction for anything else (e.g.
/// proxyscrape.com's plain-text response), since API response shapes vary
/// enough between providers that a bespoke parser per one isn't worth it.
pub fn extract(body: &str) -> Vec<String> {
    if let Ok(r) = serde_json::from_str::<GeonodeResp>(body) {
        return r.data.into_iter().map(|e| format!("{}:{}", e.ip, e.port)).collect();
    }
    ip_port_re().find_iter(body).map(|m| m.as_str().to_string()).collect()
}
