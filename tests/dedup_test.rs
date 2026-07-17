use nullroute_lib::engine::proxyaddr::{ProxyAddr, Scheme};
use nullroute_lib::sources::dedup::{dedupe, merge_file_and_sources};

fn addr(host: &str, port: &str) -> ProxyAddr {
    ProxyAddr {
        scheme: Scheme::Http,
        user: String::new(),
        pass: String::new(),
        host: host.to_string(),
        port: port.to_string(),
        secret: None,
    }
}

#[test]
fn dedupe_counts_and_first_seen_wins() {
    let lists = vec![
        vec!["1.1.1.1:1".to_string(), "2.2.2.2:2".to_string()],
        vec![
            "2.2.2.2:2".to_string(),
            "3.3.3.3:3".to_string(),
            "not-a-valid-proxy".to_string(),
        ],
    ];
    let (addrs, summary) = dedupe(lists);
    assert_eq!(summary.total_fetched, 5);
    assert_eq!(summary.unique, 3);
    assert_eq!(summary.malformed, 1);

    let strs: Vec<String> = addrs.iter().map(|a| a.host_port()).collect();
    assert_eq!(strs, vec!["1.1.1.1:1", "2.2.2.2:2", "3.3.3.3:3"]);
}

#[test]
fn merge_file_and_sources_dedupes_across_lists() {
    let file = vec![addr("1.1.1.1", "1")];
    let fetched = vec![addr("1.1.1.1", "1"), addr("2.2.2.2", "2")];
    let merged = merge_file_and_sources(file, fetched);
    assert_eq!(merged.len(), 2);
}
