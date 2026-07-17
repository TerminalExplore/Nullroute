use nullroute_lib::sources::config::{Source, SourceType};
use nullroute_lib::sources::fetch_source;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

/// This is the case the earlier Go version explicitly couldn't handle:
/// IP and port rendered in separate `<td>` cells with no colon joining them
/// in the raw text, so a regex-only extractor can never recombine them.
/// A real HTML parser (the `scraper` crate), reading cell-by-cell, can.
#[tokio::test]
async fn extracts_proxies_from_html_table_with_separate_cells() {
    let server = MockServer::start().await;
    let html = r#"
    <html><body>
    <table>
      <thead><tr><th>IP Address</th><th>Port</th><th>Code</th></tr></thead>
      <tbody>
        <tr><td>1.2.3.4</td><td>8080</td><td>US</td></tr>
        <tr><td>5.6.7.8</td><td>1080</td><td>DE</td></tr>
      </tbody>
    </table>
    </body></html>"#;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(html))
        .mount(&server)
        .await;

    let source = Source {
        name: "test".into(),
        source_type: SourceType::Scrape,
        url: server.uri(),
        enabled: true,
    };
    // .no_proxy(): see judge_test.rs for why — a system-wide proxy on the
    // dev machine can otherwise intercept loopback traffic to the mock server.
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let tokens = fetch_source(&client, std::time::Duration::from_secs(5), &source)
        .await
        .unwrap();

    assert_eq!(tokens, vec!["1.2.3.4:8080".to_string(), "5.6.7.8:1080".to_string()]);
}
