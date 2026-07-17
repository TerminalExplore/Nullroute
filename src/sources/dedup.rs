use std::collections::HashSet;

use crate::engine::proxyaddr::ProxyAddr;

#[derive(Debug, Clone, Copy, Default)]
pub struct DedupSummary {
    pub total_fetched: usize,
    pub unique: usize,
    pub malformed: usize,
}

/// Merges raw tokens from multiple sources, deduping by host:port
/// (case-insensitive, first-seen wins) — same key as the Go version's
/// `dedupeAddrs`. Tokens that fail to parse count toward `malformed` instead
/// of being silently dropped, so the sources screen can show it.
pub fn dedupe(lists: Vec<Vec<String>>) -> (Vec<ProxyAddr>, DedupSummary) {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut malformed = 0usize;

    for list in lists {
        for token in list {
            total += 1;
            match ProxyAddr::parse(&token) {
                Ok(addr) => {
                    let key = addr.host_port().to_lowercase();
                    if seen.insert(key) {
                        out.push(addr);
                    }
                }
                Err(_) => malformed += 1,
            }
        }
    }

    let unique = out.len();
    (
        out,
        DedupSummary {
            total_fetched: total,
            unique,
            malformed,
        },
    )
}

/// Merges the settings-screen file list with sources-screen fetched
/// addresses, file entries winning ties — used when a check starts.
pub fn merge_file_and_sources(file_addrs: Vec<ProxyAddr>, fetched: Vec<ProxyAddr>) -> Vec<ProxyAddr> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for addr in file_addrs.into_iter().chain(fetched) {
        let key = addr.host_port().to_lowercase();
        if seen.insert(key) {
            out.push(addr);
        }
    }
    out
}
