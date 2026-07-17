use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use super::proxyaddr::ProxyAddr;

/// Best-effort MTProto proxy liveness probe: connects, sends a random
/// 64-byte "obfuscated transport"-shaped header, and treats a connection
/// that doesn't immediately reset/close as alive.
///
/// This is deliberately NOT a full MTProto handshake (that requires
/// deriving an AES-CTR keystream from the header and the proxy's secret,
/// then speaking the actual encrypted transport) — it only proves
/// something is listening and willing to hold the connection open, the
/// same bounded scope as the rest of this checker's liveness probes. It
/// cannot be verified against a real Telegram-run MTProto proxy from this
/// sandbox; confirming it against one is left to the user's own testing.
pub async fn check(addr: &ProxyAddr, budget: Duration) -> anyhow::Result<()> {
    let target = format!("{}:{}", addr.host, addr.port);
    let mut stream = timeout(budget, TcpStream::connect(&target)).await??;

    let mut header = [0u8; 64];
    for chunk in header.chunks_mut(16) {
        chunk.copy_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    // The real obfuscated transport forbids a first byte of 0xef (it would
    // collide with the plaintext "abridged" transport's marker); nudge it
    // if a random draw happens to hit it.
    if header[0] == 0xef {
        header[0] = 0x00;
    }

    stream.write_all(&header).await?;

    let read_budget = Duration::from_millis(300).min(budget);
    let mut buf = [0u8; 1];
    match timeout(read_budget, stream.read(&mut buf)).await {
        Ok(Ok(0)) => anyhow::bail!("connection closed immediately"),
        Ok(Ok(_)) => Ok(()),
        Ok(Err(e)) => Err(e.into()),
        // No data within the read window: the proxy is likely waiting for
        // a well-formed handshake before replying, which is the expected
        // "alive" outcome for a real MTProto proxy under this probe.
        Err(_) => Ok(()),
    }
}
