use std::collections::HashMap;
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;

use super::proxyaddr::ProxyAddr;
use super::socks4;

/// A "judge" page that echoes back the headers/IP it received, letting us
/// detect what a proxy leaks about the caller. Type is a fn pointer (not a
/// trait object) since each endpoint's response shape is fixed at compile time.
#[derive(Debug, Clone, Copy)]
pub struct JudgeEndpoint {
    pub url: &'static str,
    pub parse: fn(&[u8]) -> anyhow::Result<(HashMap<String, String>, String)>,
}

/// Tried in order; a proxy is only marked broken if every endpoint fails.
///
/// Caveat: postman-echo.com sits behind its own infrastructure, which may add
/// its own X-Forwarded-For entries independent of the proxy under test. It's
/// kept only as a fallback for when httpbin.org is unreachable/rate-limited.
///
/// api.ipify.org doesn't echo headers at all, but reliably reports the
/// caller's IP, which keeps direct (no-proxy) real-IP lookup working even
/// when the two header-echoing judges above are down.
pub fn default_judges() -> Vec<JudgeEndpoint> {
    vec![
        JudgeEndpoint {
            url: "http://httpbin.org/get",
            parse: parse_httpbin_get,
        },
        JudgeEndpoint {
            url: "https://postman-echo.com/get",
            parse: parse_postman_echo_get,
        },
        JudgeEndpoint {
            url: "https://api.ipify.org?format=json",
            parse: parse_ipify,
        },
    ]
}

#[derive(Deserialize)]
struct HttpBinResp {
    headers: HashMap<String, String>,
    origin: String,
}

fn parse_httpbin_get(body: &[u8]) -> anyhow::Result<(HashMap<String, String>, String)> {
    let r: HttpBinResp = serde_json::from_slice(body)?;
    let origin = r.origin.split(',').next().unwrap_or("").trim().to_string();
    Ok((lower_keys(r.headers), origin))
}

#[derive(Deserialize)]
struct PostmanEchoResp {
    headers: HashMap<String, String>,
}

fn parse_postman_echo_get(body: &[u8]) -> anyhow::Result<(HashMap<String, String>, String)> {
    let r: PostmanEchoResp = serde_json::from_slice(body)?;
    let headers = lower_keys(r.headers);
    let observed_ip = headers
        .get("x-forwarded-for")
        .map(|v| v.split(',').next().unwrap_or("").trim().to_string())
        .unwrap_or_default();
    Ok((headers, observed_ip))
}

#[derive(Deserialize)]
struct IpifyResp {
    ip: String,
}

fn parse_ipify(body: &[u8]) -> anyhow::Result<(HashMap<String, String>, String)> {
    let r: IpifyResp = serde_json::from_slice(body)?;
    Ok((HashMap::new(), r.ip))
}

/// Narrows the built-in judge list down to the user-enabled subset, in the
/// order given by `enabled_urls` (settings-screen checkboxes) — arbitrary
/// URLs not among the built-ins are ignored since there's no generic parser
/// for them (see the doc comment on `AppConfig::judge_endpoints`).
pub fn filter_judges(enabled_urls: &[String]) -> Vec<JudgeEndpoint> {
    let all = default_judges();
    let mut out: Vec<JudgeEndpoint> = enabled_urls
        .iter()
        .filter_map(|u| all.iter().find(|j| j.url == u).copied())
        .collect();
    if out.is_empty() {
        out = all;
    }
    out
}

fn lower_keys(m: HashMap<String, String>) -> HashMap<String, String> {
    m.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect()
}

async fn query_judge_direct(
    client: &Client,
    ep: &JudgeEndpoint,
) -> anyhow::Result<(HashMap<String, String>, String)> {
    let resp = client.get(ep.url).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("{}: status {}", ep.url, resp.status());
    }
    let body = resp.bytes().await?;
    (ep.parse)(&body)
}

async fn query_judge_via_proxy(
    addr: &ProxyAddr,
    ep: &JudgeEndpoint,
    timeout: Duration,
) -> anyhow::Result<(HashMap<String, String>, String)> {
    if addr.scheme.is_socks4_family() {
        let (status, body) = socks4::fetch(addr, ep.url, timeout).await?;
        if !(200..300).contains(&status) {
            anyhow::bail!("{}: status {}", ep.url, status);
        }
        (ep.parse)(&body)
    } else {
        let client = addr.build_client(timeout)?;
        query_judge_direct(&client, ep).await
    }
}

/// Tries each judge endpoint in order until one responds successfully.
/// Headers matter more than observed_ip here (anonymity classification can
/// fall back to scanning header values), so an empty observed_ip still
/// counts as success.
pub async fn fetch_with_fallback_via_proxy(
    addr: &ProxyAddr,
    judges: &[JudgeEndpoint],
    timeout: Duration,
) -> anyhow::Result<(HashMap<String, String>, String)> {
    let mut last_err: Option<anyhow::Error> = None;
    for ep in judges {
        match query_judge_via_proxy(addr, ep, timeout).await {
            Ok(v) => return Ok(v),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no judge endpoints configured")))
}

/// Makes direct (no-proxy) requests to learn the caller's real IP. Unlike
/// `fetch_with_fallback_via_proxy`, an endpoint that responds but reports no
/// IP is not good enough here — the whole point is the IP — so it keeps
/// trying the remaining endpoints.
pub async fn fetch_real_ip(timeout: Duration, judges: &[JudgeEndpoint]) -> anyhow::Result<String> {
    let client = Client::builder().timeout(timeout).build()?;
    let mut last_err: Option<anyhow::Error> = None;
    for ep in judges {
        match query_judge_direct(&client, ep).await {
            Ok((_, ip)) if !ip.is_empty() => return Ok(ip),
            Ok(_) => last_err = Some(anyhow::anyhow!("{}: no IP reported", ep.url)),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no judge endpoints configured")))
}

/// Buckets a proxy as elite/anonymous/transparent based on what the judge
/// endpoint saw.
pub fn classify_anonymity(headers: &HashMap<String, String>, observed_ip: &str, real_ip: &str) -> &'static str {
    if !real_ip.is_empty() {
        if !observed_ip.is_empty() && observed_ip == real_ip {
            return "transparent";
        }
        if headers.values().any(|v| v.contains(real_ip)) {
            return "transparent";
        }
    }

    const PROXY_REVEALING_HEADERS: [&str; 5] = ["via", "x-forwarded-for", "forwarded", "proxy-connection", "x-real-ip"];
    if PROXY_REVEALING_HEADERS.iter().any(|h| headers.contains_key(*h)) {
        return "anonymous";
    }

    "elite"
}

/// Queries the judge endpoints through this proxy and classifies the
/// anonymity level relative to real_ip.
pub async fn check_anonymity(
    addr: &ProxyAddr,
    judges: &[JudgeEndpoint],
    real_ip: &str,
    timeout: Duration,
) -> anyhow::Result<&'static str> {
    let (headers, observed_ip) = fetch_with_fallback_via_proxy(addr, judges, timeout).await?;
    Ok(classify_anonymity(&headers, &observed_ip, real_ip))
}
