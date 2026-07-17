use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::judge::{self, JudgeEndpoint};
use super::mtproto_check;
use super::proxyaddr::{ProxyAddr, Scheme};

/// The outcome of checking a single proxy — mirrors the Go version's Result
/// struct (Addr/Working/Anonymity/Latency/Err).
#[derive(Debug, Clone)]
pub struct CheckResult {
    pub addr: ProxyAddr,
    pub working: bool,
    pub anonymity: String,
    pub latency_ms: u64,
    pub err: Option<String>,
}

/// MTProto proxies have no HTTP judge to query (there is no anonymity
/// concept for them), so they get a plain liveness probe instead; every
/// other scheme goes through the usual judge-based anonymity check.
async fn run_check(
    addr: &ProxyAddr,
    timeout: Duration,
    judges: &[JudgeEndpoint],
    real_ip: &str,
) -> anyhow::Result<&'static str> {
    if addr.scheme == Scheme::Mtproto {
        mtproto_check::check(addr, timeout).await?;
        Ok("")
    } else {
        judge::check_anonymity(addr, judges, real_ip, timeout).await
    }
}

async fn check_one(
    addr: ProxyAddr,
    timeout: Duration,
    judges: &[JudgeEndpoint],
    real_ip: &str,
    cancel: &CancellationToken,
) -> CheckResult {
    let start = Instant::now();
    let result = tokio::select! {
        r = run_check(&addr, timeout, judges, real_ip) => r,
        _ = cancel.cancelled() => Err(anyhow::anyhow!("cancelled")),
    };
    let latency_ms = start.elapsed().as_millis() as u64;
    match result {
        Ok(anonymity) => CheckResult {
            addr,
            working: true,
            anonymity: anonymity.to_string(),
            latency_ms,
            err: None,
        },
        Err(e) => CheckResult {
            addr,
            working: false,
            anonymity: String::new(),
            latency_ms: 0,
            err: Some(e.to_string()),
        },
    }
}

/// Launches `concurrency`-bounded workers checking `addrs` and returns a
/// channel that receives one CheckResult per proxy as it completes
/// (completion order, not input order) — mirrors the Go version's
/// `StartChecks`. Cancelling `cancel` stops new checks from starting and
/// aborts in-flight ones; the channel still closes normally afterward.
pub fn start_checks(
    addrs: Vec<ProxyAddr>,
    concurrency: usize,
    timeout: Duration,
    judges: Arc<Vec<JudgeEndpoint>>,
    real_ip: Arc<String>,
    cancel: CancellationToken,
) -> mpsc::Receiver<CheckResult> {
    let (tx, rx) = mpsc::channel(256);
    let semaphore = Arc::new(Semaphore::new(concurrency.max(1)));

    tokio::spawn(async move {
        let mut set = JoinSet::new();
        for addr in addrs {
            if cancel.is_cancelled() {
                break;
            }
            let permit = match semaphore.clone().acquire_owned().await {
                Ok(p) => p,
                Err(_) => break,
            };
            let tx = tx.clone();
            let judges = judges.clone();
            let real_ip = real_ip.clone();
            let cancel_child = cancel.clone();
            set.spawn(async move {
                let _permit = permit;
                let result = check_one(addr, timeout, &judges, &real_ip, &cancel_child).await;
                let _ = tx.send(result).await;
            });
        }
        while set.join_next().await.is_some() {}
    });

    rx
}
