//! Thin cargo entrypoint for `cargo wadhu-connect-dev`: Wadhu Connect in development mode,
//! talking only to local services (docs/DEV.md § Dev = local, release = production).
//!
//! 1. Creates `apps/wadhu-connect/.env.development` from the committed
//!    `.env.development.example` (fake Meta values) on the first run. It never reads or
//!    touches `.env`, which holds the production credentials for the deploy script.
//! 2. Builds Connect and the fake Graph with `WADHU_ENV=development`.
//! 3. Starts the fake Graph at `META_GRAPH_BASE` — or reuses one that already answers there —
//!    and stops the one it started when Connect exits.
//! 4. Runs Connect (by default http://127.0.0.1:3847/onboard). Extra arguments go to Connect.
//!
//! The process env wins over `.env.development`, as in Connect itself.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio, exit};
use std::time::{Duration, Instant};

const DEV_ENV: &str = ".env.development";
const DEV_ENV_EXAMPLE: &str = ".env.development.example";
const FAKE_GRAPH_BIN: &str = "wadhu-connect-fake-graph";
const CONNECT_BIN: &str = "wadhu-connect";

fn main() {
    if let Err(e) = run() {
        eprintln!("wadhu-connect-dev: {e}");
        exit(1);
    }
}

fn run() -> Result<(), String> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?);
    let root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .ok_or("tools/wadhu-connect-dev → workspace root")?
        .to_path_buf();
    let app = root.join("apps").join("wadhu-connect");

    let dev_env = ensure_dev_env(&app)?;
    let file = parse_env(&fs::read_to_string(&dev_env).map_err(|e| format!("{}: {e}", dev_env.display()))?);
    let get = |k: &str| {
        env::var(k)
            .ok()
            .or_else(|| file.get(k).cloned())
            .filter(|v| !v.trim().is_empty())
    };

    let graph_base = get("META_GRAPH_BASE").ok_or_else(|| {
        format!(
            "META_GRAPH_BASE is missing from {}: add META_GRAPH_BASE=http://127.0.0.1:3848 \
             (see {DEV_ENV_EXAMPLE})",
            dev_env.display()
        )
    })?;
    let graph_addr = loopback_http_addr(&graph_base)?;
    let origin = get("PUBLIC_ORIGIN").unwrap_or_else(|| "http://127.0.0.1:3847".into());

    // DATA_DIR: process env or .env.development, else the workspace target folder.
    let mut connect_env: Vec<(String, String)> = vec![
        ("WADHU_ENV".into(), "development".into()),
        ("WADHU_CONNECT_ROOT".into(), app.display().to_string()),
        ("CARGO_MANIFEST_DIR".into(), app.display().to_string()),
    ];
    let data_dir = match get("DATA_DIR") {
        Some(d) => PathBuf::from(d),
        None => {
            let d = root.join("target").join("wadhu-connect-data");
            connect_env.push(("DATA_DIR".into(), d.display().to_string()));
            d
        }
    };
    let _ = fs::create_dir_all(&data_dir);

    let exes = build(&root)?;
    let connect_exe = exes
        .get(CONNECT_BIN)
        .ok_or("cargo did not report the wadhu-connect binary")?
        .clone();
    let fake_exe = exes
        .get(FAKE_GRAPH_BIN)
        .ok_or("cargo did not report the wadhu-connect-fake-graph binary")?
        .clone();

    let started = match fake_graph_health(graph_addr) {
        Health::FakeGraph => {
            eprintln!("wadhu-connect-dev: fake Graph already answers at http://{graph_addr}; reusing it (not stopping it later)");
            None
        }
        Health::Other => {
            return Err(format!(
                "something that is not the fake Graph listens on {graph_addr}; stop it or set \
                 another META_GRAPH_BASE port in {}",
                dev_env.display()
            ));
        }
        Health::Down => Some(start_fake_graph(&fake_exe, graph_addr, &dev_env, &data_dir)?),
    };

    eprintln!();
    eprintln!("wadhu-connect-dev: DEVELOPMENT — local services only, nothing reaches Meta");
    eprintln!("  onboard:   {}/onboard", origin.trim_end_matches('/'));
    eprintln!("  fake Graph: http://{graph_addr} (request log: {})", data_dir.join("fake-graph-requests.jsonl").display());
    eprintln!("  config:    {} (fake values; never .env)", dev_env.display());
    eprintln!("  webhooks:  cargo run -p wadhu-connect --bin {FAKE_GRAPH_BIN} -- replay messages-text");
    eprintln!();

    let mut cmd = Command::new(&connect_exe);
    cmd.args(env::args().skip(1)).current_dir(&root);
    for (k, v) in &connect_env {
        cmd.env(k, v);
    }
    run_connect(cmd, started)
}

/// Unix: become Connect (same pid), so stopping this process stops Connect, and the fake
/// Graph we started (watching our pid) stops with it.
#[cfg(unix)]
fn run_connect(mut cmd: Command, _started: Option<Child>) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let err = cmd.exec();
    Err(format!("failed to run wadhu-connect: {err}"))
}

/// Elsewhere: run Connect, then stop the fake Graph we started.
#[cfg(not(unix))]
fn run_connect(mut cmd: Command, started: Option<Child>) -> Result<(), String> {
    let status = cmd.status();
    if let Some(mut child) = started {
        let _ = child.kill();
        let _ = child.wait();
    }
    match status {
        Ok(s) => exit(s.code().unwrap_or(1)),
        Err(e) => Err(format!("failed to run wadhu-connect: {e}")),
    }
}

/// `.env.development`, created from the committed example when missing.
fn ensure_dev_env(app: &Path) -> Result<PathBuf, String> {
    let dev_env = app.join(DEV_ENV);
    if dev_env.is_file() {
        return Ok(dev_env);
    }
    let example = app.join(DEV_ENV_EXAMPLE);
    let text = fs::read_to_string(&example).map_err(|e| format!("{}: {e}", example.display()))?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dev_env)
        .map_err(|e| format!("create {}: {e}", dev_env.display()))?;
    f.write_all(text.as_bytes())
        .map_err(|e| format!("write {}: {e}", dev_env.display()))?;
    eprintln!(
        "wadhu-connect-dev: created {} from {DEV_ENV_EXAMPLE} (fake Meta values; git-ignored)",
        dev_env.display()
    );
    Ok(dev_env)
}

/// Builds both binaries in development mode and returns name → executable path.
fn build(root: &Path) -> Result<HashMap<String, PathBuf>, String> {
    let output = Command::new("cargo")
        .args(["build", "-p", "wadhu-connect", "--bins", "--message-format=json-render-diagnostics"])
        .current_dir(root)
        .env("WADHU_ENV", "development")
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cargo build: {e}"))?;
    if !output.status.success() {
        return Err("cargo build -p wadhu-connect failed".into());
    }
    let mut exes = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if !line.contains("\"reason\":\"compiler-artifact\"") {
            continue;
        }
        let (Some(name), Some(exe)) = (json_str_field(line, "name"), json_str_field(line, "executable")) else {
            continue;
        };
        exes.insert(name, PathBuf::from(exe));
    }
    Ok(exes)
}

/// The string value of the first `"key":"…"` in a cargo JSON message (enough for target
/// names and paths; handles `\\` and `\"`).
fn json_str_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = line.find(&needle)? + needle.len();
    let mut out = String::new();
    let mut chars = line[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
    None
}

/// `http://<loopback host>:<port>` → its socket address (the fake Graph never leaves loopback).
fn loopback_http_addr(base: &str) -> Result<SocketAddr, String> {
    let rest = base.trim().strip_prefix("http://").ok_or_else(|| {
        format!("META_GRAPH_BASE {base:?} must be http://<loopback>:<port> (the local fake Graph)")
    })?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let addrs = authority
        .to_socket_addrs()
        .map_err(|e| format!("META_GRAPH_BASE {base:?}: {e}"))?;
    addrs
        .into_iter()
        .find(|a| a.ip().is_loopback())
        .ok_or_else(|| format!("META_GRAPH_BASE {base:?} is not a loopback address; the dev shim runs the fake Graph on this machine only"))
}

enum Health {
    FakeGraph,
    Other,
    Down,
}

fn fake_graph_health(addr: SocketAddr) -> Health {
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        return Health::Down;
    };
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
    let req = format!("GET /__fake_graph/health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return Health::Other;
    }
    let mut text = String::new();
    let _ = stream.read_to_string(&mut text);
    if text.contains("\"fakeGraph\":true") {
        Health::FakeGraph
    } else {
        Health::Other
    }
}

fn start_fake_graph(exe: &Path, addr: SocketAddr, dev_env: &Path, data_dir: &Path) -> Result<Child, String> {
    let mut child = Command::new(exe)
        .arg("serve")
        .arg("--bind")
        .arg(addr.to_string())
        .arg("--log")
        .arg(data_dir.join("fake-graph-requests.jsonl"))
        .arg("--env-file")
        .arg(dev_env)
        .arg("--parent-pid")
        .arg(std::process::id().to_string())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| format!("start {}: {e}", exe.display()))?;
    let start = Instant::now();
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("the fake Graph exited at start ({status})"));
        }
        if matches!(fake_graph_health(addr), Health::FakeGraph) {
            eprintln!("wadhu-connect-dev: started the fake Graph (pid {}) at http://{addr}", child.id());
            return Ok(child);
        }
        if start.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("the fake Graph did not answer at http://{addr} within 20 s"));
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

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
