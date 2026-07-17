pub mod api;
pub mod config;
pub mod dedup;
pub mod github;
pub mod scrape;

use std::time::Duration;

use reqwest::Client;

use config::{Source, SourceType};

/// Fetches one source's raw body and extracts candidate proxy tokens per its
/// type. Callers (the Sources screen) run this concurrently across enabled
/// sources and pass the results into `dedup::dedupe`.
pub async fn fetch_source(client: &Client, timeout: Duration, source: &Source) -> anyhow::Result<Vec<String>> {
    let resp = client.get(&source.url).timeout(timeout).send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("{}: status {}", source.url, resp.status());
    }
    let body = resp.text().await?;
    let tokens = match source.source_type {
        SourceType::Api => api::extract(&body),
        SourceType::Github => github::extract(&body),
        SourceType::Scrape => scrape::extract(&body),
    };
    Ok(tokens)
}
