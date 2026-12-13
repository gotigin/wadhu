//! `replay`: POST sample webhook events to a local Connect's `/webhook`, signed like Meta
//! signs them — `X-Hub-Signature-256: sha256=<hex HMAC-SHA256 of the body, keyed with the
//! app secret>` (verified by `verify_signature` in src/http.rs) — then read back from
//! Connect's `/api/status` (with `X-Wadhu-Ops-Token`) whether it accepted the signature.
//! A bad or missing signature must get HTTP 401 and must not be logged.
//!
//! Local targets only: a loopback or private-network Connect, never a public host.

use std::fs;
use std::path::{Path, PathBuf};

use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

use crate::{DevEnv, USAGE, app_root, is_local_host, take_flag, take_opt, url_parts};

pub fn run(mut args: Vec<String>) -> i32 {
    let parsed = (|| -> Result<_, String> {
        let env_file = take_opt(&mut args, "--env-file")?;
        let to = take_opt(&mut args, "--to")?;
        let fixtures = take_opt(&mut args, "--fixtures")?;
        let bad = take_flag(&mut args, "--bad-signature");
        let list = take_flag(&mut args, "--list");
        if let Some(unknown) = args.iter().find(|a| a.starts_with("--")) {
            return Err(format!("unknown option {unknown}"));
        }
        Ok((env_file, to, fixtures, bad, list))
    })();
    let (env_file, to, fixtures, bad_signature, list) = match parsed {
        Ok(p) => p,
        Err(e) => {
            eprintln!("replay: {e}\n{USAGE}");
            return 2;
        }
    };
    let dir = fixtures
        .map(PathBuf::from)
        .unwrap_or_else(|| app_root().join("dev").join("webhooks"));
    if list {
        return list_fixtures(&dir);
    }
    if args.is_empty() {
        eprintln!("replay: name at least one fixture (replay --list shows them)\n{USAGE}");
        return 2;
    }

    let dev = match DevEnv::load(env_file.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("replay: {e}");
            return 2;
        }
    };
    let Some(secret) = dev.get("META_APP_SECRET") else {
        eprintln!(
            "replay: no META_APP_SECRET (looked in the process env and {}); run \
             cargo wadhu-connect-dev once to create .env.development",
            dev.file.display()
        );
        return 2;
    };
    let Some(ops_token) = dev.get("WEBHOOK_VERIFY_TOKEN") else {
        eprintln!(
            "replay: no WEBHOOK_VERIFY_TOKEN (needed to read /api/status); looked in {}",
            dev.file.display()
        );
        return 2;
    };
    let to = to.unwrap_or_else(|| match dev.get("PUBLIC_ORIGIN") {
        Some(origin) => format!("{}/webhook", origin.trim_end_matches('/')),
        None => "http://127.0.0.1:3847/webhook".into(),
    });
    let Some((scheme, host, port)) = url_parts(&to) else {
        eprintln!("replay: --to {to:?} is not an http(s) URL");
        return 2;
    };
    if !is_local_host(&host) {
        eprintln!(
            "replay: refusing to post to {to}: the replayer targets a local Connect only \
             (loopback or private network)"
        );
        return 2;
    }
    let host_part = if host.contains(':') { format!("[{host}]") } else { host };
    let origin = format!("{scheme}://{host_part}:{port}");

    eprintln!(
        "replay: signing with {}{}",
        dev.source("META_APP_SECRET"),
        if bad_signature { " — deliberately WRONG (--bad-signature)" } else { "" }
    );
    let key = if bad_signature {
        format!("{secret}-wrong")
    } else {
        secret
    };

    let mut failures = 0;
    for name in &args {
        let path = fixture_path(&dir, name);
        let body = match fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("replay: {}: {e}", path.display());
                failures += 1;
                continue;
            }
        };
        if !replay_one(&to, &origin, name, &body, &key, &ops_token, !bad_signature) {
            failures += 1;
        }
    }
    if failures == 0 { 0 } else { 1 }
}

fn list_fixtures(dir: &Path) -> i32 {
    let Ok(entries) = fs::read_dir(dir) else {
        eprintln!("replay: no fixtures folder {}", dir.display());
        return 1;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_suffix(".json").map(str::to_string)
        })
        .collect();
    names.sort();
    for n in names {
        println!("{n}");
    }
    0
}

/// `name` is a fixture name (`messages-text`) or a path to a JSON file.
fn fixture_path(dir: &Path, name: &str) -> PathBuf {
    if name.ends_with(".json") || name.contains('/') {
        PathBuf::from(name)
    } else {
        dir.join(format!("{name}.json"))
    }
}

fn sign(key: &str, body: &[u8]) -> String {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key.as_bytes())
        .expect("HMAC accepts any key length");
    mac.update(body);
    hex::encode(mac.finalize().into_bytes())
}

/// Posts one event and checks what Connect logged. True when the outcome is the expected one.
fn replay_one(
    to: &str,
    origin: &str,
    name: &str,
    body: &[u8],
    key: &str,
    ops_token: &str,
    expect_verified: bool,
) -> bool {
    let signature = format!("sha256={}", sign(key, body));
    let posted = ureq::post(to)
        .set("Content-Type", "application/json")
        .set("X-Hub-Signature-256", &signature)
        .send_bytes(body);
    let post_status = match posted {
        Ok(resp) => {
            let status = resp.status();
            let text = resp.into_string().unwrap_or_default();
            println!("replay {name}: POST {to} -> {status} {}", text.trim());
            status
        }
        Err(ureq::Error::Status(status, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            println!("replay {name}: POST {to} -> {status} {}", text.trim());
            status
        }
        Err(e) => {
            println!("replay {name}: POST {to} failed: {e}");
            return false;
        }
    };

    if !expect_verified {
        // Bad signature must be refused and not logged.
        if post_status == 401 {
            println!("replay {name}: Connect refused bad signature (401) — verified=false (signature mismatch)");
            return true;
        }
        println!("replay {name}: expected 401 for bad signature, got {post_status}");
        return false;
    }

    if post_status != 200 {
        println!("replay {name}: expected 200 for good signature, got {post_status}");
        return false;
    }

    let sent: Option<Value> = serde_json::from_slice(body).ok();
    let status_url = format!("{origin}/api/status");
    let logged = ureq::get(&status_url)
        .set("X-Wadhu-Ops-Token", ops_token)
        .call()
        .ok()
        .and_then(|r| r.into_json::<Value>().ok())
        .and_then(|v| v.get("recentWebhooks").and_then(|w| w.as_array()).cloned())
        .and_then(|events| {
            events
                .into_iter()
                .rev()
                .find(|e| sent.is_some() && e.get("payload") == sent.as_ref())
        });
    match logged {
        Some(event) => {
            let verified = event.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
            let reason = event
                .get("verifyReason")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            println!(
                "replay {name}: Connect logged it with verified={verified} ({reason}){}",
                if verified { "" } else { " — NOT what was expected" }
            );
            verified
        }
        None => {
            println!("replay {name}: could not find the event in {status_url} recentWebhooks");
            false
        }
    }
}
