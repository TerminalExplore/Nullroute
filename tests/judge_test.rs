use std::collections::HashMap;
use std::net::SocketAddr;

use nullroute_lib::engine::judge::{check_anonymity, classify_anonymity, JudgeEndpoint};
use nullroute_lib::engine::proxyaddr::{ProxyAddr, Scheme};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

fn headers(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn classifies_elite_when_no_proxy_revealing_headers() {
    let h = headers(&[("user-agent", "test")]);
    assert_eq!(classify_anonymity(&h, "", "203.0.113.7"), "elite");
}

#[test]
fn classifies_anonymous_when_via_header_present() {
    let h = headers(&[("via", "1.1 test-proxy")]);
    assert_eq!(classify_anonymity(&h, "", "203.0.113.7"), "anonymous");
}

#[test]
fn classifies_transparent_via_header_substring_match() {
    let h = headers(&[("x-forwarded-for", "203.0.113.7")]);
    assert_eq!(classify_anonymity(&h, "", "203.0.113.7"), "transparent");
}

#[test]
fn classifies_transparent_via_observed_ip_match() {
    let h = headers(&[]);
    assert_eq!(classify_anonymity(&h, "203.0.113.7", "203.0.113.7"), "transparent");
}

/// A minimal hand-rolled HTTP forward proxy: reads the absolute-form request
/// line reqwest sends when routed through an http-scheme proxy, optionally
/// injects extra headers (to simulate an anonymous/transparent proxy), and
/// relays the response — mirrors the earlier Go version's `judge_test.go`
/// mock proxy so anonymity classification is testable end-to-end without
/// hitting the real internet.
async fn spawn_mock_http_proxy(inject_headers: Vec<(&'static str, &'static str)>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let inject = inject_headers.clone();
            tokio::spawn(async move {
                let target_url = {
                    let mut reader = BufReader::new(&mut socket);
                    let mut request_line = String::new();
                    if reader.read_line(&mut request_line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let target_url = request_line
                        .trim()
                        .split(' ')
                        .nth(1)
                        .unwrap_or_default()
                        .to_string();

                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                            break;
                        }
                        if line.trim().is_empty() {
                            break;
                        }
                    }
                    target_url
                };

                // .no_proxy() matters on dev machines with a system-wide
                // proxy configured (found empirically: reqwest's Windows
                // system-proxy detection can route loopback traffic through
                // it even when the proxy's own bypass list nominally
                // includes 127.*, producing a spurious 502 here).
                let client = reqwest::Client::builder().no_proxy().build().unwrap();
                let mut req = client.get(&target_url);
                for (k, v) in &inject {
                    req = req.header(*k, *v);
                }

                let resp = match req.send().await {
                    Ok(r) => r,
                    Err(_) => return,
                };
                let status = resp.status();
                let body = resp.bytes().await.unwrap_or_default();

                let response = format!(
                    "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    status.as_u16(),
                    status.canonical_reason().unwrap_or(""),
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.write_all(&body).await;
                let _ = socket.shutdown().await;
            });
        }
    });

    addr
}

fn parse_httpbin_shaped_get(body: &[u8]) -> anyhow::Result<(HashMap<String, String>, String)> {
    #[derive(serde::Deserialize)]
    struct R {
        headers: HashMap<String, String>,
        origin: String,
    }
    let r: R = serde_json::from_slice(body)?;
    Ok((r.headers.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect(), r.origin))
}

async fn spawn_mock_judge() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(|req: &wiremock::Request| {
            let mut headers = serde_json::Map::new();
            for (name, value) in req.headers.iter() {
                headers.insert(name.as_str().to_lowercase(), serde_json::json!(value.to_str().unwrap_or("")));
            }
            let body = serde_json::json!({ "headers": headers, "origin": "127.0.0.1" });
            ResponseTemplate::new(200).set_body_json(body)
        })
        .mount(&server)
        .await;
    server
}

async fn proxy_addr_for(mock_addr: SocketAddr) -> ProxyAddr {
    ProxyAddr {
        scheme: Scheme::Http,
        user: String::new(),
        pass: String::new(),
        host: mock_addr.ip().to_string(),
        port: mock_addr.port().to_string(),
        secret: None,
    }
}

#[tokio::test]
async fn check_anonymity_end_to_end_elite() {
    let judge = spawn_mock_judge().await;
    let proxy_addr = spawn_mock_http_proxy(vec![]).await;
    let addr = proxy_addr_for(proxy_addr).await;

    let judges = vec![JudgeEndpoint {
        url: Box::leak(judge.uri().into_boxed_str()),
        parse: parse_httpbin_shaped_get,
    }];

    let anonymity = check_anonymity(&addr, &judges, "203.0.113.7", std::time::Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(anonymity, "elite");
}

#[tokio::test]
async fn check_anonymity_end_to_end_anonymous() {
    let judge = spawn_mock_judge().await;
    let proxy_addr = spawn_mock_http_proxy(vec![("Via", "1.1 test-proxy")]).await;
    let addr = proxy_addr_for(proxy_addr).await;

    let judges = vec![JudgeEndpoint {
        url: Box::leak(judge.uri().into_boxed_str()),
        parse: parse_httpbin_shaped_get,
    }];

    let anonymity = check_anonymity(&addr, &judges, "203.0.113.7", std::time::Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(anonymity, "anonymous");
}

#[tokio::test]
async fn check_anonymity_end_to_end_transparent() {
    let judge = spawn_mock_judge().await;
    let proxy_addr = spawn_mock_http_proxy(vec![("X-Forwarded-For", "203.0.113.7")]).await;
    let addr = proxy_addr_for(proxy_addr).await;

    let judges = vec![JudgeEndpoint {
        url: Box::leak(judge.uri().into_boxed_str()),
        parse: parse_httpbin_shaped_get,
    }];

    let anonymity = check_anonymity(&addr, &judges, "203.0.113.7", std::time::Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(anonymity, "transparent");
}

#[tokio::test]
async fn check_anonymity_dead_proxy_errors() {
    // Nothing listens here; the connection should be refused quickly.
    let addr = ProxyAddr {
        scheme: Scheme::Http,
        user: String::new(),
        pass: String::new(),
        host: "127.0.0.1".to_string(),
        port: "1".to_string(),
        secret: None,
    };
    let judges = vec![JudgeEndpoint {
        url: "http://127.0.0.1:1/",
        parse: parse_httpbin_shaped_get,
    }];

    let result = check_anonymity(&addr, &judges, "203.0.113.7", std::time::Duration::from_secs(2)).await;
    assert!(result.is_err());
}
