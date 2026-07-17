use std::path::{Path, PathBuf};

/// Resolves relative user-facing paths (proxy list file, working.txt,
/// results.csv, sources.yaml, history.jsonl, telegram.session) against the
/// directory containing the running executable rather than the process's
/// current working directory. Those differ under `cargo run`/`cargo build`
/// (whose CWD is wherever the command was invoked from, not the binary's own
/// folder) but coincide for a double-clicked release binary, so this is a
/// no-op for the shipped build and a real fix for local dev.
pub fn resolve_path(input: &str) -> PathBuf {
    let p = Path::new(input);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    match std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.to_path_buf())) {
        Some(dir) => dir.join(p),
        None => p.to_path_buf(),
    }
}
