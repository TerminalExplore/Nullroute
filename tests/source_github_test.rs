use nullroute_lib::sources::config::{Source, SourceType};
use nullroute_lib::sources::fetch_source;
use wiremock::matchers::method;
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn extracts_proxies_from_github_raw_list() {
    let server = MockServer::start().await;
    let body = "1.2.3.4:8080\n5.6.7.8:1080\n# comment, not a proxy\ngarbage-line\n";
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(&server)
        .await;

    let source = Source {
        name: "test".into(),
        source_type: SourceType::Github,
        url: server.uri(),
        enabled: true,
    };
    // .no_proxy(): see judge_test.rs for why — a system-wide proxy on the
    // dev machine can otherwise intercept loopback traffic to the mock server.
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let tokens = fetch_source(&client, std::time::Duration::from_secs(5), &source)
        .await
        .unwrap();

    assert_eq!(tokens.len(), 2);
    assert!(tokens.contains(&"1.2.3.4:8080".to_string()));
    assert!(tokens.contains(&"5.6.7.8:1080".to_string()));
}
