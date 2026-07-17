use nullroute_lib::engine::proxyaddr::{ParseError, ProxyAddr, Scheme};

fn case(scheme: Scheme, user: &str, pass: &str, host: &str, port: &str) -> ProxyAddr {
    ProxyAddr {
        scheme,
        user: user.to_string(),
        pass: pass.to_string(),
        host: host.to_string(),
        port: port.to_string(),
        secret: None,
    }
}

#[test]
fn parses_bare_host_port() {
    let got = ProxyAddr::parse("1.2.3.4:8080").unwrap();
    assert_eq!(got, case(Scheme::Http, "", "", "1.2.3.4", "8080"));
}

#[test]
fn parses_http_scheme() {
    let got = ProxyAddr::parse("http://1.2.3.4:8080").unwrap();
    assert_eq!(got, case(Scheme::Http, "", "", "1.2.3.4", "8080"));
}

#[test]
fn parses_https_scheme() {
    let got = ProxyAddr::parse("https://1.2.3.4:8443").unwrap();
    assert_eq!(got, case(Scheme::Https, "", "", "1.2.3.4", "8443"));
}

#[test]
fn parses_socks5_with_auth() {
    let got = ProxyAddr::parse("socks5://user:pass@5.6.7.8:1080").unwrap();
    assert_eq!(got, case(Scheme::Socks5, "user", "pass", "5.6.7.8", "1080"));
}

#[test]
fn parses_socks4() {
    let got = ProxyAddr::parse("socks4://9.9.9.9:1080").unwrap();
    assert_eq!(got, case(Scheme::Socks4, "", "", "9.9.9.9", "1080"));
}

#[test]
fn parses_socks4a_with_hostname() {
    let got = ProxyAddr::parse("socks4a://proxy.example.com:1080").unwrap();
    assert_eq!(got, case(Scheme::Socks4a, "", "", "proxy.example.com", "1080"));
}

#[test]
fn parses_user_without_password() {
    let got = ProxyAddr::parse("socks5://user@5.6.7.8:1080").unwrap();
    assert_eq!(got, case(Scheme::Socks5, "user", "", "5.6.7.8", "1080"));
}

#[test]
fn parses_mtproto_tg_link() {
    let got = ProxyAddr::parse("tg://proxy?server=1.2.3.4&port=443&secret=deadbeef").unwrap();
    assert_eq!(got.scheme, Scheme::Mtproto);
    assert_eq!(got.host, "1.2.3.4");
    assert_eq!(got.port, "443");
    assert_eq!(got.secret.as_deref(), Some("deadbeef"));
}

#[test]
fn parses_mtproto_t_me_link() {
    let got = ProxyAddr::parse("https://t.me/proxy?server=5.6.7.8&port=8080&secret=abc123").unwrap();
    assert_eq!(got.scheme, Scheme::Mtproto);
    assert_eq!(got.host, "5.6.7.8");
    assert_eq!(got.port, "8080");
}

#[test]
fn rejects_mtproto_link_missing_server() {
    assert!(ProxyAddr::parse("tg://proxy?port=443&secret=deadbeef").is_err());
}

#[test]
fn rejects_invalid_scheme() {
    let err = ProxyAddr::parse("ftp://1.2.3.4:21").unwrap_err();
    assert_eq!(err, ParseError::UnsupportedScheme("ftp".to_string()));
}

#[test]
fn rejects_missing_port() {
    assert!(ProxyAddr::parse("1.2.3.4").is_err());
}

#[test]
fn rejects_empty() {
    assert!(ProxyAddr::parse("").is_err());
}

#[test]
fn string_round_trip() {
    for s in [
        "http://1.2.3.4:8080",
        "socks5://user:pass@5.6.7.8:1080",
        "socks4a://proxy.example.com:1080",
        "tg://proxy?server=1.2.3.4&port=443&secret=deadbeef",
    ] {
        let addr = ProxyAddr::parse(s).unwrap();
        assert_eq!(addr.to_string(), s);
    }
}
