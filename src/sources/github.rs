use std::sync::OnceLock;

use regex::Regex;

fn token_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)\b(?:https?|socks[45]a?)://(?:[^\s@/]+@)?[a-zA-Z0-9.\-]+:\d{1,5}\b|\b(?:\d{1,3}\.){3}\d{1,3}:\d{1,5}\b")
            .expect("valid regex")
    })
}

/// GitHub raw proxy lists are plain text, one ip:port (optionally
/// scheme-prefixed) per line — extracted generically since the exact
/// formatting varies slightly between maintainers (TheSpeedX, monosans,
/// clarketm, jetkai all differ in minor ways).
pub fn extract(body: &str) -> Vec<String> {
    token_re().find_iter(body).map(|m| m.as_str().to_string()).collect()
}
