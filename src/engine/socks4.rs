use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use hyper::client::conn::http1;
use hyper::Request;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout as tokio_timeout;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::ClientConfig;
use tokio_rustls::TlsConnector;

use super::proxyaddr::ProxyAddr;

/// Minimal SOCKS4/4a CONNECT client (RFC: SOCKS4 protocol). Neither reqwest
/// nor any maintained crate supports SOCKS4 — only SOCKS5 — so this is a
/// direct port of the hand-rolled Go client from the earlier TUI version.
pub struct Socks4Dialer {
    pub proxy_addr: String,
    pub user: String,
    pub socks4a: bool,
    pub timeout: Duration,
}

impl Socks4Dialer {
    pub async fn dial(&self, target_host: &str, target_port: u16) -> io::Result<TcpStream> {
        let mut stream = tokio_timeout(self.timeout, TcpStream::connect(&self.proxy_addr))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks4: connect to proxy timed out"))??;

        let (ip, use_hostname): (Ipv4Addr, bool) = match target_host.parse::<IpAddr>() {
            Ok(IpAddr::V4(v4)) => (v4, false),
            Ok(IpAddr::V6(_)) => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "socks4: IPv6 targets are not supported",
                ));
            }
            Err(_) => {
                if !self.socks4a {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!("socks4: hostname \"{target_host}\" requires socks4a"),
                    ));
                }
                (Ipv4Addr::new(0, 0, 0, 1), true) // 0.0.0.x (x != 0) signals SOCKS4a remote resolution
            }
        };

        let mut req = Vec::with_capacity(32);
        req.push(0x04); // VN = 4
        req.push(0x01); // CD = 1 (CONNECT)
        req.extend_from_slice(&target_port.to_be_bytes());
        req.extend_from_slice(&ip.octets());
        req.extend_from_slice(self.user.as_bytes());
        req.push(0x00);
        if use_hostname {
            req.extend_from_slice(target_host.as_bytes());
            req.push(0x00);
        }

        tokio_timeout(self.timeout, stream.write_all(&req))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks4: write request timed out"))??;

        let mut reply = [0u8; 8];
        tokio_timeout(self.timeout, stream.read_exact(&mut reply))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks4: read reply timed out"))??;

        if reply[0] != 0x00 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("socks4: malformed reply (VN={})", reply[0]),
            ));
        }
        if reply[1] != 0x5a {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionRefused,
                format!("socks4: request rejected (code=0x{:02x})", reply[1]),
            ));
        }

        Ok(stream)
    }
}

/// Fetches a single URL through a SOCKS4/4a proxy: dial the tunnel, then
/// drive one HTTP/1.1 request over it directly with hyper (TLS-wrapped for
/// https targets), since reqwest's Client can't be handed an
/// already-connected, already-tunneled socket in its stable public API.
pub async fn fetch(addr: &ProxyAddr, url_str: &str, timeout: Duration) -> anyhow::Result<(u16, Vec<u8>)> {
    let url = url::Url::parse(url_str)?;
    let is_https = url.scheme() == "https";
    let target_host = url
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("socks4: URL has no host: {url_str}"))?
        .to_string();
    let target_port = url.port_or_known_default().unwrap_or(if is_https { 443 } else { 80 });

    let dialer = Socks4Dialer {
        proxy_addr: addr.host_port(),
        user: addr.user.clone(),
        socks4a: matches!(addr.scheme, super::proxyaddr::Scheme::Socks4a),
        timeout,
    };

    let stream = dialer.dial(&target_host, target_port).await?;

    let path_and_query = match url.query() {
        Some(q) => format!("{}?{}", url.path(), q),
        None => url.path().to_string(),
    };

    if is_https {
        let tls_config = build_tls_config()?;
        let connector = TlsConnector::from(Arc::new(tls_config));
        let server_name = ServerName::try_from(target_host.clone())
            .map_err(|_| anyhow::anyhow!("socks4: invalid DNS name for TLS: {target_host}"))?;
        let tls_stream = tokio_timeout(timeout, connector.connect(server_name, stream))
            .await
            .map_err(|_| anyhow::anyhow!("socks4: TLS handshake timed out"))??;
        send_request(TokioIo::new(tls_stream), &target_host, &path_and_query).await
    } else {
        send_request(TokioIo::new(stream), &target_host, &path_and_query).await
    }
}

async fn send_request<T>(io: TokioIo<T>, host: &str, path_and_query: &str) -> anyhow::Result<(u16, Vec<u8>)>
where
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, conn) = http1::handshake(io).await?;
    tokio::spawn(async move {
        let _ = conn.await;
    });

    let req = Request::builder()
        .uri(path_and_query)
        .header("Host", host)
        .header("Connection", "close")
        .header("User-Agent", "nullroute")
        .body(Empty::<Bytes>::new())?;

    let res = sender.send_request(req).await?;
    let status = res.status().as_u16();
    let body = BodyExt::collect(res.into_body()).await?.to_bytes();
    Ok((status, body.to_vec()))
}

fn build_tls_config() -> anyhow::Result<ClientConfig> {
    let mut roots = tokio_rustls::rustls::RootCertStore::empty();
    for cert in rustls_native_certs::load_native_certs().certs {
        let _ = roots.add(cert);
    }
    Ok(ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth())
}
