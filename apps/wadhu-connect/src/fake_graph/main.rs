//! `wadhu-connect-fake-graph` — a fake Meta Graph API and a signed webhook replayer for
//! Wadhu Connect development and tests. Never shipped: the Dockerfile builds only
//! `--bin wadhu-connect`, and `scripts/check-dev-endpoints.sh` checks the release binary.
//!
//! ```text
//! wadhu-connect-fake-graph [serve] [--bind 127.0.0.1:3848] [--log FILE] [--env-file FILE]
//!                          [--parent-pid PID]
//! wadhu-connect-fake-graph replay <fixture>... [--to URL] [--env-file FILE]
//!                          [--fixtures DIR] [--bad-signature]
//! wadhu-connect-fake-graph replay --list
//! ```
//!
//! `serve` answers, on a loopback address only, the Graph calls Connect makes (src/meta.rs)
//! with Meta-shaped fake data, and appends every request to a JSONL log with secrets masked.
//! `replay` POSTs sample events (`dev/webhooks/*.json`, fake ids only) to Connect's `/webhook`,
//! signed with the development app secret the way Meta signs them (`X-Hub-Signature-256`,
//! verified by src/http.rs), then reads back whether Connect accepted the signature.
//!
//! Both read `.env.development` (or `--env-file`) and the process env, which wins — the same
//! order as a development build of Connect. Neither ever reads `.env` (production values).
//! docs/DEV.md § Dev = local, release = production.

mod replay;
mod server;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::exit;

const USAGE: &str = "\
usage:
  wadhu-connect-fake-graph [serve] [--bind 127.0.0.1:3848] [--log FILE] [--env-file FILE] [--parent-pid PID]
  wadhu-connect-fake-graph replay <fixture>... [--to URL] [--env-file FILE] [--fixtures DIR] [--bad-signature]
  wadhu-connect-fake-graph replay --list

serve   fake Meta Graph API on a loopback address (default: META_GRAPH_BASE of .env.development)
replay  POST signed sample webhooks (dev/webhooks/<fixture>.json) to Connect's /webhook
        (default: PUBLIC_ORIGIN of .env.development + /webhook)";

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    let cmd = match args.first().map(String::as_str) {
        Some("serve" | "replay" | "help" | "--help" | "-h") => args.remove(0),
        _ => "serve".to_string(),
    };
    let code = match cmd.as_str() {
        "serve" => server::run(args),
        "replay" => replay::run(args),
        _ => {
            println!("{USAGE}");
            0
        }
    };
    exit(code);
}

/// The Connect app folder: `WADHU_CONNECT_ROOT`, else the manifest dir of a `cargo run`,
/// else the folder this dev tool was built from.
fn app_root() -> PathBuf {
    if let Ok(p) = env::var("WADHU_CONNECT_ROOT") {
        return PathBuf::from(p);
    }
    if let Ok(m) = env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(m);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Removes `--name VALUE` from `args` and returns VALUE.
fn take_opt(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(i) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    if i + 1 >= args.len() {
        return Err(format!("{name} needs a value"));
    }
    let value = args.remove(i + 1);
    args.remove(i);
    Ok(Some(value))
}

/// Removes `--name` from `args`; true when it was there.
fn take_flag(args: &mut Vec<String>, name: &str) -> bool {
    match args.iter().position(|a| a == name) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

/// The development env: the process env first, then `.env.development` (or `--env-file`).
struct DevEnv {
    file: PathBuf,
    file_values: HashMap<String, String>,
    file_read: bool,
}

impl DevEnv {
    /// Reads `path` (default: `<app>/.env.development`). Refuses a file named `.env`:
    /// that is the production credentials file and no dev tool may read it.
    fn load(path: Option<&str>) -> Result<Self, String> {
        let file = path
            .map(PathBuf::from)
            .unwrap_or_else(|| app_root().join(".env.development"));
        if file.file_name().is_some_and(|n| n == ".env") {
            return Err(format!(
                "refusing to read {}: .env holds the production Meta credentials; dev tools \
                 read .env.development only",
                file.display()
            ));
        }
        let (file_values, file_read) = match fs::read_to_string(&file) {
            Ok(raw) => (parse_env(&raw), true),
            Err(_) => (HashMap::new(), false),
        };
        Ok(Self {
            file,
            file_values,
            file_read,
        })
    }

    fn get(&self, key: &str) -> Option<String> {
        env::var(key)
            .ok()
            .or_else(|| self.file_values.get(key).cloned())
            .filter(|v| !v.trim().is_empty())
    }

    /// Where `key` came from, for logs (never the value).
    fn source(&self, key: &str) -> String {
        if env::var(key).is_ok_and(|v| !v.trim().is_empty()) {
            format!("${key} (process env)")
        } else if self.file_values.contains_key(key) {
            format!("{key} in {}", self.file.display())
        } else {
            format!("{key} (unset)")
        }
    }
}

/// `KEY=VALUE` lines, as Connect's src/config.rs reads them.
fn parse_env(raw: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let mut val = val.trim().to_string();
        if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            val = val[1..val.len() - 1].to_string();
        }
        out.insert(key.trim().to_string(), val);
    }
    out
}

/// `(scheme, host, port)` of an `http(s)://host[:port][/…]` URL; IPv6 without brackets.
fn url_parts(url: &str) -> Option<(&'static str, String, u16)> {
    let url = url.trim();
    let (scheme, rest, default_port) = if let Some(r) = url.strip_prefix("https://") {
        ("https", r, 443)
    } else if let Some(r) = url.strip_prefix("http://") {
        ("http", r, 80)
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let end = bracketed.find(']')?;
        let after = &bracketed[end + 1..];
        let port = if after.is_empty() {
            default_port
        } else {
            after.strip_prefix(':')?.parse().ok()?
        };
        (&bracketed[..end], port)
    } else {
        match authority.split_once(':') {
            Some((h, p)) => (h, p.parse().ok()?),
            None => (authority, default_port),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme, host.to_ascii_lowercase(), port))
}

/// Loopback or private-network host (the rule of src/config.rs and dev-mode.js).
fn is_local_host(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".localhost") {
        return true;
    }
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.is_loopback() || v4.is_private(),
        Ok(IpAddr::V6(v6)) => v6.is_loopback(),
        Err(_) => false,
    }
}

fn unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn ensure_parent(path: &Path) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
}
