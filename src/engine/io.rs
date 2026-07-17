use std::fs;
use std::io::Write;
use std::path::Path;

use super::proxyaddr::ProxyAddr;
use super::worker::CheckResult;

const BOM_PREFIX: char = '\u{feff}';

/// Reads a proxy.txt-style file, returning the parsed addresses and a
/// human-readable warning per skipped/invalid line. Strips a leading UTF-8
/// BOM on the first line (some editors, e.g. Notepad, add one by default) —
/// a real bug found and fixed in the earlier Go version, ported forward here
/// rather than reintroduced.
pub fn read_proxy_list(path: &Path) -> anyhow::Result<(Vec<ProxyAddr>, Vec<String>)> {
    let content = fs::read_to_string(path)?;
    let mut addrs = Vec::new();
    let mut warnings = Vec::new();

    for (i, mut line) in content.lines().enumerate() {
        let line_no = i + 1;
        if line_no == 1 {
            line = line.strip_prefix(BOM_PREFIX).unwrap_or(line);
        }
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match ProxyAddr::parse(line) {
            Ok(addr) => addrs.push(addr),
            Err(e) => warnings.push(format!("line {line_no}: {e}")),
        }
    }

    Ok((addrs, warnings))
}

pub fn write_working_list(path: &Path, results: &[CheckResult]) -> anyhow::Result<()> {
    let mut f = fs::File::create(path)?;
    for r in results {
        if r.working {
            writeln!(f, "{}", r.addr)?;
        }
    }
    Ok(())
}

pub fn write_csv_report(path: &Path, results: &[CheckResult]) -> anyhow::Result<()> {
    let mut w = csv::Writer::from_path(path)?;
    w.write_record(["proxy", "status", "anonymity", "latency_ms"])?;
    for r in results {
        let status = if r.working { "working" } else { "down" };
        let anonymity = if r.working { r.anonymity.as_str() } else { "" };
        let latency = if r.working { r.latency_ms.to_string() } else { String::new() };
        w.write_record([r.addr.to_string(), status.to_string(), anonymity.to_string(), latency])?;
    }
    w.flush()?;
    Ok(())
}
