use std::sync::OnceLock;

use regex::Regex;

use crate::engine::proxyaddr::ProxyAddr;

fn mtproto_link_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?:tg://proxy|https?://t\.me/proxy)\?[^\s<>"']+"#).expect("valid regex")
    })
}

/// Extracts every MTProto proxy link (`tg://proxy?...` or `https://t.me/proxy?...`)
/// found in a block of message text, parsed into `ProxyAddr`s. Links missing a
/// `server`/`port` query param fail to parse and are silently skipped — same
/// tolerant-parsing precedent as `engine::io::read_proxy_list`.
pub fn extract(text: &str) -> Vec<ProxyAddr> {
    mtproto_link_re()
        .find_iter(text)
        .filter_map(|m| ProxyAddr::parse(m.as_str()).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tg_and_t_me_links_ignoring_surrounding_text() {
        let text = "check this proxy tg://proxy?server=1.2.3.4&port=443&secret=abcd out, \
                     also https://t.me/proxy?server=5.6.7.8&port=8080&secret=ef01 works";
        let found = extract(text);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].host, "1.2.3.4");
        assert_eq!(found[0].port, "443");
        assert_eq!(found[1].host, "5.6.7.8");
    }

    #[test]
    fn ignores_links_missing_required_params() {
        let text = "tg://proxy?server=1.2.3.4";
        assert!(extract(text).is_empty());
    }
}
