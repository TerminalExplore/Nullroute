use grammers_client::Client;

use crate::engine::proxyaddr::ProxyAddr;
use crate::sources::dedup::{self, DedupSummary};

use super::extract;

const MESSAGES_PER_CHANNEL: usize = 200;

/// Scans each channel's recent message history for MTProto proxy links,
/// re-parsing extracted tokens through the same dedup pipeline used by the
/// HTTP/scrape sources so counts/summary shape stay consistent across
/// source types.
pub async fn scan_channels(client: &Client, channels: &[String]) -> (Vec<ProxyAddr>, DedupSummary) {
    let mut lists: Vec<Vec<String>> = Vec::new();

    for channel in channels {
        let peer = match client.resolve_username(channel).await {
            Ok(Some(peer)) => peer,
            _ => continue,
        };
        let Ok(Some(peer_ref)) = peer.to_ref().await else {
            continue;
        };

        let mut tokens = Vec::new();
        let mut iter = client.iter_messages(peer_ref).limit(MESSAGES_PER_CHANNEL);
        while let Ok(Some(message)) = iter.next().await {
            for addr in extract::extract(message.text()) {
                tokens.push(addr.to_string());
            }
        }
        lists.push(tokens);
    }

    dedup::dedupe(lists)
}
