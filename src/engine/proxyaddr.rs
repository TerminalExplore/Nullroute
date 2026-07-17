use std::fmt;
use std::time::Duration;

use reqwest::{Client, Proxy};
use thiserror::Error;

/// Proxy schemes we support. Http/Https/Socks5 go through reqwest's own
/// proxy support; Socks4/Socks4a have no crate coverage (same reasoning as
/// the earlier Go version's hand-rolled client) and are dialed manually in
/// `socks4.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Http,
    Https,
    Socks4,
    Socks4a,
    Socks5,
    /// Telegram MTProto proxy (`tg://proxy?server=...&port=...&secret=...`).
    /// Has no HTTP judge to query, so it's only ever alive/dead + latency
    /// checked (see `engine::mtproto_check`), never anonymity-classified.
    Mtproto,
}

impl Scheme {
    fn as_str(&self) -> &'static str {
        match self {
            Scheme::Http => "http",
            Scheme::Https => "https",
            Scheme::Socks4 => "socks4",
            Scheme::Socks4a => "socks4a",
            Scheme::Socks5 => "socks5",
            Scheme::Mtproto => "mtproto",
        }
    }

    fn parse(s: &str) -> Option<Scheme> {
        match s {
            "http" => Some(Scheme::Http),
            "https" => Some(Scheme::Https),
            "socks4" => Some(Scheme::Socks4),
            "socks4a" => Some(Scheme::Socks4a),
            "socks5" => Some(Scheme::Socks5),
            "mtproto" => Some(Scheme::Mtproto),
            _ => None,
        }
    }

    pub fn is_socks4_family(&self) -> bool {
        matches!(self, Scheme::Socks4 | Scheme::Socks4a)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("unsupported scheme \"{0}\"")]
    UnsupportedScheme(String),
    #[error("missing host:port")]
    MissingHostPort,
    #[error("invalid host:port \"{0}\": missing port")]
    InvalidHostPort(String),
    #[error("missing host or port in \"{0}\"")]
    MissingHostOrPort(String),
}

/// A parsed proxy entry, e.g. "socks5://user:pass@1.2.3.4:1080".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyAddr {
    pub scheme: Scheme,
    pub user: String,
    pub pass: String,
    pub host: String,
    pub port: String,
    /// Only set for `Scheme::Mtproto` (the MTProto proxy's obfuscation
    /// secret); every other scheme leaves this `None`.
    pub secret: Option<String>,
}

/// Parses Telegram's MTProto proxy link shape (`tg://proxy?server=...&port=...&secret=...`
/// or `https://t.me/proxy?...`), which doesn't fit the `scheme://host:port` shape every
/// other entry uses. Returns `None` (not an error) for anything that isn't one of these two
/// link forms, so callers can fall back to the generic parser.
fn parse_mtproto_link(raw: &str) -> Option<ProxyAddr> {
    if !(raw.starts_with("tg://proxy") || raw.contains("t.me/proxy")) {
        return None;
    }
    let parsed = url::Url::parse(raw).ok()?;
    let mut host = None;
    let mut port = None;
    let mut secret = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "server" => host = Some(v.into_owned()),
            "port" => port = Some(v.into_owned()),
            "secret" => secret = Some(v.into_owned()),
            _ => {}
        }
    }
    Some(ProxyAddr {
        scheme: Scheme::Mtproto,
        user: String::new(),
        pass: String::new(),
        host: host?,
        port: port?,
        secret,
    })
}

impl ProxyAddr {
    /// Parses a single proxy-list line of the form
    /// `[scheme://][user:pass@]host:port`. Scheme defaults to "http" when omitted.
    /// MTProto links (a different shape entirely) are tried first — see
    /// `parse_mtproto_link`.
    pub fn parse(raw: &str) -> Result<ProxyAddr, ParseError> {
        if let Some(addr) = parse_mtproto_link(raw) {
            return Ok(addr);
        }

        let mut s = raw;
        let mut scheme = Scheme::Http;

        if let Some(idx) = s.find("://") {
            let scheme_str = s[..idx].to_lowercase();
            scheme = Scheme::parse(&scheme_str)
                .ok_or_else(|| ParseError::UnsupportedScheme(scheme_str.clone()))?;
            s = &s[idx + 3..];
        }

        let mut user = String::new();
        let mut pass = String::new();
        if let Some(at) = s.rfind('@') {
            let cred = &s[..at];
            s = &s[at + 1..];
            if let Some(colon) = cred.find(':') {
                user = cred[..colon].to_string();
                pass = cred[colon + 1..].to_string();
            } else {
                user = cred.to_string();
            }
        }

        if s.is_empty() {
            return Err(ParseError::MissingHostPort);
        }

        let idx = s
            .rfind(':')
            .ok_or_else(|| ParseError::InvalidHostPort(s.to_string()))?;
        let host = s[..idx].to_string();
        let port = s[idx + 1..].to_string();
        if host.is_empty() || port.is_empty() {
            return Err(ParseError::MissingHostOrPort(s.to_string()));
        }

        Ok(ProxyAddr {
            scheme,
            user,
            pass,
            host,
            port,
            secret: None,
        })
    }

    pub fn host_port(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn port_u16(&self) -> Option<u16> {
        self.port.parse().ok()
    }

    /// Builds a reqwest::Client routed through this proxy. Only valid for
    /// http/https/socks5 — socks4/socks4a must use `socks4::fetch` instead,
    /// and mtproto has no HTTP judge to route through at all (see
    /// `engine::mtproto_check`).
    pub fn build_client(&self, timeout: Duration) -> anyhow::Result<Client> {
        if self.scheme.is_socks4_family() {
            anyhow::bail!("socks4/socks4a must be fetched via socks4::fetch, not reqwest::Client");
        }
        if self.scheme == Scheme::Mtproto {
            anyhow::bail!("mtproto proxies have no HTTP judge to route through");
        }

        let mut proxy_url = format!("{}://", self.scheme.as_str());
        if !self.user.is_empty() {
            proxy_url.push_str(&self.user);
            if !self.pass.is_empty() {
                proxy_url.push(':');
                proxy_url.push_str(&self.pass);
            }
            proxy_url.push('@');
        }
        proxy_url.push_str(&self.host_port());

        let proxy = Proxy::all(&proxy_url)?;
        let client = Client::builder().proxy(proxy).timeout(timeout).build()?;
        Ok(client)
    }
}

impl fmt::Display for ProxyAddr {
    /// Re-serializes to the same normalized form accepted by `parse`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.scheme == Scheme::Mtproto {
            write!(f, "tg://proxy?server={}&port={}", self.host, self.port)?;
            if let Some(secret) = &self.secret {
                write!(f, "&secret={secret}")?;
            }
            return Ok(());
        }
        write!(f, "{}://", self.scheme.as_str())?;
        if !self.user.is_empty() {
            write!(f, "{}", self.user)?;
            if !self.pass.is_empty() {
                write!(f, ":{}", self.pass)?;
            }
            write!(f, "@")?;
        }
        write!(f, "{}", self.host_port())
    }
}
