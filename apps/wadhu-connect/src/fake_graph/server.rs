//! `serve`: the fake Graph. Meta-shaped answers for every call in src/meta.rs, one JSONL
//! line per request (secrets masked), loopback only.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use serde_json::{Map, Value, json};

use crate::{DevEnv, USAGE, app_root, ensure_parent, take_opt, unix_ms, url_parts};

/// Used when neither --bind nor META_GRAPH_BASE says where to listen.
const DEFAULT_BIND: &str = "127.0.0.1:3848";
/// Every token this fake issues starts with this (Connect's FAKE_TOKEN_PREFIX).
const TOKEN_PREFIX: &str = "dev-fake-";
const MAX_BODY: usize = 1024 * 1024;

pub fn run(mut args: Vec<String>) -> i32 {
    let opts = (|| -> Result<_, String> {
        let env_file = take_opt(&mut args, "--env-file")?;
        let bind = take_opt(&mut args, "--bind")?;
        let log = take_opt(&mut args, "--log")?;
        let parent = take_opt(&mut args, "--parent-pid")?;
        if !args.is_empty() {
            return Err(format!("unknown arguments: {args:?}"));
        }
        Ok((env_file, bind, log, parent))
    })();
    let (env_file, bind, log, parent) = match opts {
        Ok(o) => o,
        Err(e) => {
            eprintln!("fake-graph: {e}\n{USAGE}");
            return 2;
        }
    };
    let dev = match DevEnv::load(env_file.as_deref()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("fake-graph: {e}");
            return 2;
        }
    };

    let bind = match bind {
        Some(b) => b,
        None => match dev.get("META_GRAPH_BASE") {
            Some(base) => match url_parts(&base) {
                Some(("http", host, port)) if host.contains(':') => format!("[{host}]:{port}"),
                Some(("http", host, port)) => format!("{host}:{port}"),
                _ => {
                    eprintln!(
                        "fake-graph: META_GRAPH_BASE {base:?} must be http://<loopback>:<port> \
                         (the fake Graph speaks plain HTTP on this machine only)"
                    );
                    return 2;
                }
            },
            None => DEFAULT_BIND.to_string(),
        },
    };
    let addr = match loopback_addr(&bind) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("fake-graph: {e}");
            return 2;
        }
    };
    let log_path = log.map(PathBuf::from).unwrap_or_else(|| {
        let data = dev
            .get("DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| app_root().join("../../target/wadhu-connect-data"));
        data.join("fake-graph-requests.jsonl")
    });
    ensure_parent(&log_path);
    let log_file = match OpenOptions::new().create(true).append(true).open(&log_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("fake-graph: log {}: {e}", log_path.display());
            return 1;
        }
    };

    let listener = match TcpListener::bind(addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("fake-graph: bind {addr}: {e}");
            return 1;
        }
    };
    if let Some(pid) = parent {
        match pid.parse::<u32>() {
            Ok(pid) => watch_parent(pid),
            Err(_) => {
                eprintln!("fake-graph: --parent-pid {pid:?} is not a process id");
                return 2;
            }
        }
    }

    let app_id = dev.get("META_APP_ID");
    let app_secret = dev.get("META_APP_SECRET");
    eprintln!("fake-graph: fake Meta Graph API on http://{addr} (development only; nothing reaches Meta)");
    eprintln!(
        "fake-graph: env file {} ({}); app credentials from {} / {}",
        dev.file.display(),
        if dev.file_read { "read" } else { "absent" },
        dev.source("META_APP_ID"),
        dev.source("META_APP_SECRET"),
    );
    eprintln!("fake-graph: request log (JSONL, secrets masked): {}", log_path.display());

    let state = Arc::new(Mutex::new(State {
        app_id,
        app_secret,
        log: log_file,
        log_path,
        seq: 0,
        templates: vec![Template {
            waba: None,
            id: "dev-template-hello-world".into(),
            name: "hello_world".into(),
            language: "en_US".into(),
            category: "UTILITY".into(),
            status: "APPROVED".into(),
        }],
    }));
    for stream in listener.incoming().flatten() {
        let state = Arc::clone(&state);
        thread::spawn(move || handle(stream, &state));
    }
    0
}

/// Resolves `bind` and refuses anything but a loopback address.
fn loopback_addr(bind: &str) -> Result<SocketAddr, String> {
    let addrs: Vec<SocketAddr> = bind
        .to_socket_addrs()
        .map_err(|e| format!("bind address {bind:?}: {e}"))?
        .collect();
    addrs
        .iter()
        .copied()
        .find(|a| a.ip().is_loopback())
        .ok_or_else(|| {
            format!("refusing to listen on {bind:?}: the fake Graph binds a loopback address only")
        })
}

/// Stop when the process that started us (the dev shim, which becomes Connect) is gone.
#[cfg(unix)]
fn watch_parent(pid: u32) {
    use std::os::unix::process::parent_id;
    if parent_id() != pid {
        eprintln!("fake-graph: parent {pid} already gone; stopping");
        std::process::exit(0);
    }
    thread::spawn(move || {
        loop {
            thread::sleep(std::time::Duration::from_millis(400));
            if parent_id() != pid {
                eprintln!("fake-graph: parent {pid} exited; stopping");
                std::process::exit(0);
            }
        }
    });
}

#[cfg(not(unix))]
fn watch_parent(pid: u32) {
    // The dev shim stops the fake Graph itself on this platform.
    eprintln!("fake-graph: --parent-pid {pid} is watched on Unix only");
}

struct Template {
    /// `None`: listed on every WABA (Meta's sample template).
    waba: Option<String>,
    id: String,
    name: String,
    language: String,
    category: String,
    status: String,
}

struct State {
    app_id: Option<String>,
    app_secret: Option<String>,
    log: File,
    log_path: PathBuf,
    seq: u64,
    templates: Vec<Template>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    match state.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    }
}

struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn query(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn json(&self) -> Option<Value> {
        serde_json::from_slice(&self.body).ok()
    }

    /// "none", "fake-token" or "not-a-fake-token" — never the token itself.
    fn auth_kind(&self) -> &'static str {
        match self
            .header("authorization")
            .and_then(|v| {
                let v = v.trim();
                // The resumable upload API takes `OAuth <token>`; everything else `Bearer`.
                v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("OAuth "))
            })
        {
            None => "none",
            Some(t) if t.trim().starts_with(TOKEN_PREFIX) => "fake-token",
            Some(_) => "not-a-fake-token",
        }
    }
}

fn handle(mut stream: TcpStream, state: &Mutex<State>) {
    let Ok(raw) = read_http(&mut stream) else {
        return;
    };
    let Some(req) = parse_request(&raw) else {
        let _ = write_json(&mut stream, 400, &json!({ "error": { "message": "bad request" } }));
        return;
    };
    if req.path == "/__fake_graph/health" {
        let st = lock(state);
        let body = json!({
            "ok": true,
            "fakeGraph": true,
            "pid": std::process::id(),
            "log": st.log_path.display().to_string(),
        });
        drop(st);
        let _ = write_json(&mut stream, 200, &body);
        return;
    }
    let (status, body) = {
        let mut st = lock(state);
        st.seq += 1;
        let seq = st.seq;
        let (version, segments) = split_path(&req.path);
        let (route, status, body) = route(&mut st, &req, seq, &segments);
        st.record(seq, &req, version, route, status);
        (status, body)
    };
    let _ = write_json(&mut stream, status, &body);
}

impl State {
    fn record(&mut self, seq: u64, req: &Request, version: Option<&str>, route: &str, status: u16) {
        let mut query = Map::new();
        for (k, v) in &req.query {
            let shown = match k.as_str() {
                "client_secret" | "access_token" => json!("<masked>"),
                "code" => json!(format!("<masked, {} chars>", v.chars().count())),
                _ => json!(v),
            };
            query.insert(k.clone(), shown);
        }
        let body = match req.json() {
            Some(mut v) => {
                if let Some(o) = v.as_object_mut()
                    && o.contains_key("pin") {
                        o.insert("pin".into(), json!("<masked>"));
                    }
                v
            }
            None if req.body.is_empty() => Value::Null,
            None => json!({ "nonJsonBytes": req.body.len() }),
        };
        let line = json!({
            "seq": seq,
            "atMs": unix_ms() as u64,
            "method": req.method,
            "path": req.path,
            "version": version,
            "route": route,
            "query": query,
            "auth": req.auth_kind(),
            "body": body,
            "status": status,
        });
        let _ = writeln!(self.log, "{line}");
        let _ = self.log.flush();
        eprintln!("fake-graph #{seq} {} {} -> {status} ({route})", req.method, req.path);
    }

    fn template_exists(&self, waba: Option<&str>, name: &str, language: &str) -> bool {
        self.templates.iter().any(|t| {
            t.name == name
                && t.language == language
                && (t.waba.is_none() || waba.is_none() || t.waba.as_deref() == waba)
        })
    }
}

/// `/v27.0/a/b` → (Some("v27.0"), ["a", "b"]).
fn split_path(path: &str) -> (Option<&str>, Vec<&str>) {
    let mut segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let is_version = |s: &str| {
        s.strip_prefix('v').is_some_and(|rest| {
            let mut parts = rest.split('.');
            matches!(
                (parts.next(), parts.next(), parts.next()),
                (Some(a), Some(b), None)
                    if !a.is_empty() && !b.is_empty()
                        && a.bytes().all(|c| c.is_ascii_digit())
                        && b.bytes().all(|c| c.is_ascii_digit())
            )
        })
    };
    let version = match segments.first() {
        Some(first) if is_version(first) => Some(segments.remove(0)),
        _ => None,
    };
    (version, segments)
}

fn graph_error(seq: u64, http: u16, code: u32, kind: &str, message: &str) -> (u16, Value) {
    (
        http,
        json!({ "error": {
            "message": message,
            "type": kind,
            "code": code,
            "fbtrace_id": format!("dev-fake-trace-{seq}"),
        }}),
    )
}

fn route(st: &mut State, req: &Request, seq: u64, seg: &[&str]) -> (&'static str, u16, Value) {
    let method = req.method.to_ascii_uppercase();
    let name: &'static str = match (method.as_str(), seg) {
        ("GET", ["oauth", "access_token"]) => "oauth.access_token",
        ("GET", ["me", "businesses"]) => "me.businesses",
        ("GET", ["me", "accounts"]) => "me.accounts",
        ("POST", [_, "subscribed_apps"]) => "waba.subscribed_apps",
        ("GET", [_, "subscribed_apps"]) => "waba.subscribed_apps.list",
        ("DELETE", [_, "subscribed_apps"]) => "waba.subscribed_apps.delete",
        ("POST", [_, "media"]) => "phone.media",
        ("POST", [_, "uploads"]) => "app.uploads.start",
        ("POST", [id]) if id.starts_with("upload:") => "app.uploads.file",
        ("POST", [_, "register"]) => "phone.register",
        ("POST", [_, "messages"]) => "phone.messages",
        ("POST", [_, "smb_app_data"]) => "phone.smb_app_data",
        ("GET", [_, "message_templates"]) => "waba.message_templates.list",
        ("POST", [_, "message_templates"]) => "waba.message_templates.create",
        ("GET", [_, "posts"]) => "page.posts",
        ("GET", [_]) => "phone.fields",
        _ => "unknown",
    };
    if name == "unknown" {
        let (status, body) = graph_error(
            seq,
            400,
            100,
            "GraphMethodException",
            &format!(
                "Unsupported {} request (fake Graph: no such call in src/meta.rs): {}",
                method.to_ascii_lowercase(),
                req.path
            ),
        );
        return (name, status, body);
    }
    if name != "oauth.access_token" && req.auth_kind() != "fake-token" {
        let (status, body) = graph_error(
            seq,
            401,
            190,
            "OAuthException",
            "Invalid OAuth access token - Cannot parse access token (the fake Graph accepts \
             only tokens it issued)",
        );
        return (name, status, body);
    }
    let id = seg.first().copied().unwrap_or("");
    let (status, body) = match name {
        "oauth.access_token" => exchange_code(st, req, seq),
        "me.businesses" => (
            200,
            json!({ "data": [{ "id": "dev-business-300", "name": "Wadhu Dev Fake Business" }] }),
        ),
        "me.accounts" => (
            200,
            json!({ "data": [{
                "id": "dev-page-400",
                "name": "Wadhu Dev Fake Page",
                "access_token": format!("{TOKEN_PREFIX}page-token-400"),
            }] }),
        ),
        "page.posts" => (
            200,
            json!({ "data": [
                { "id": format!("{id}_1002"), "created_time": "2026-12-01T09:00:00+0000" },
                { "id": format!("{id}_1001"), "created_time": "2026-11-20T09:00:00+0000" },
            ] }),
        ),
        "waba.subscribed_apps" => (200, json!({ "success": true })),
        "waba.subscribed_apps.delete" => (200, json!({ "success": true })),
        "phone.media" => upload_media(req, seq),
        "app.uploads.start" => {
            let length = req.query("file_length").and_then(|l| l.parse::<usize>().ok()).unwrap_or(0);
            if st.app_id.as_deref().is_some_and(|want| want != id) {
                graph_error(seq, 400, 100, "OAuthException", "(#100) Unknown application id")
            } else if length == 0 || req.query("file_type").is_none_or(str::is_empty) {
                graph_error(seq, 400, 100, "OAuthException", "(#100) file_length and file_type are required")
            } else {
                (200, json!({ "id": format!("upload:dev-{seq}") }))
            }
        }
        "app.uploads.file" => {
            if req.header("file_offset") != Some("0") || req.body.is_empty() {
                graph_error(seq, 400, 100, "OAuthException", "(#100) file_offset 0 and the file are required")
            } else {
                (200, json!({ "h": format!("dev-header-handle-{seq}") }))
            }
        }
        "waba.subscribed_apps.list" => (
            200,
            json!({ "data": [{ "whatsapp_business_api_data": {
                "id": st.app_id.clone().unwrap_or_default(),
                "name": "Wadhu Connect Dev (fake)",
            } }] }),
        ),
        "phone.register" => {
            let pin = req
                .json()
                .and_then(|v| v.get("pin").and_then(|p| p.as_str()).map(str::to_string))
                .unwrap_or_default();
            if pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit()) {
                (200, json!({ "success": true }))
            } else {
                graph_error(seq, 400, 100, "OAuthException", "(#100) Param pin must be a 6-digit number")
            }
        }
        "phone.fields" => (200, phone_fields(req, id)),
        "phone.smb_app_data" => (
            200,
            json!({ "messaging_product": "whatsapp", "request_id": format!("dev-sync-{seq}") }),
        ),
        "phone.messages" => send_message(st, req, seq),
        "waba.message_templates.list" => {
            let data: Vec<Value> = st
                .templates
                .iter()
                .filter(|t| t.waba.as_deref().is_none_or(|w| w == id))
                .map(|t| {
                    json!({
                        "id": t.id, "name": t.name, "language": t.language,
                        "category": t.category, "status": t.status,
                    })
                })
                .collect();
            (200, json!({ "data": data }))
        }
        "waba.message_templates.create" => create_template(st, req, seq, id),
        _ => graph_error(seq, 400, 100, "GraphMethodException", "unhandled fake route"),
    };
    (name, status, body)
}

fn exchange_code(st: &State, req: &Request, seq: u64) -> (u16, Value) {
    let client_id = req.query("client_id").unwrap_or("");
    let client_secret = req.query("client_secret").unwrap_or("");
    let code = req.query("code").unwrap_or("");
    if st.app_id.as_deref().is_some_and(|want| want != client_id) || client_id.is_empty() {
        return graph_error(seq, 400, 101, "OAuthException", "Error validating application. Invalid application ID.");
    }
    if st.app_secret.as_deref().is_some_and(|want| want != client_secret) || client_secret.is_empty() {
        return graph_error(seq, 400, 1, "OAuthException", "Error validating client secret.");
    }
    if !code.starts_with("dev-fake-code") {
        return graph_error(
            seq,
            400,
            100,
            "OAuthException",
            "Invalid verification code format. (the fake Graph accepts codes from the dev SDK stub)",
        );
    }
    (
        200,
        json!({
            "access_token": format!("{TOKEN_PREFIX}business-token-{seq}"),
            "token_type": "bearer",
            "expires_in": 5_183_944,
        }),
    )
}

fn phone_fields(req: &Request, id: &str) -> Value {
    let all = json!({
        "display_phone_number": "+1 555-555-0100",
        "verified_name": "Wadhu Dev Fake Business",
        "quality_rating": "GREEN",
        "platform_type": "CLOUD_API",
        "is_on_biz_app": false,
        "code_verification_status": "VERIFIED",
        "status": "CONNECTED",
        "name_status": "APPROVED",
    });
    let mut out = Map::new();
    let wanted: Vec<&str> = req
        .query("fields")
        .map(|f| f.split(',').map(str::trim).collect())
        .unwrap_or_default();
    if let Some(all) = all.as_object() {
        for (k, v) in all {
            if wanted.is_empty() || wanted.contains(&k.as_str()) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out.insert("id".into(), json!(id));
    Value::Object(out)
}

fn send_message(st: &State, req: &Request, seq: u64) -> (u16, Value) {
    let Some(body) = req.json() else {
        return graph_error(seq, 400, 100, "OAuthException", "(#100) Invalid JSON body");
    };
    if body.get("messaging_product").and_then(|v| v.as_str()) != Some("whatsapp") {
        return graph_error(seq, 400, 100, "OAuthException", "(#100) The parameter messaging_product is required.");
    }
    let to = body.get("to").and_then(|v| v.as_str()).unwrap_or("");
    if to.is_empty() || !to.bytes().all(|b| b.is_ascii_digit()) {
        return graph_error(seq, 400, 100, "OAuthException", "(#100) Invalid parameter: to");
    }
    let accepted = |extra: Option<&str>| {
        let mut message = json!({ "id": format!("wamid.DEV-{seq}") });
        if let (Some(status), Some(m)) = (extra, message.as_object_mut()) {
            m.insert("message_status".into(), json!(status));
        }
        (
            200,
            json!({
                "messaging_product": "whatsapp",
                "contacts": [{ "input": to, "wa_id": to }],
                "messages": [message],
            }),
        )
    };
    match body.get("type").and_then(|v| v.as_str()) {
        Some("text") => {
            let text = body
                .get("text")
                .and_then(|t| t.get("body"))
                .and_then(|b| b.as_str())
                .unwrap_or("");
            if text.is_empty() {
                graph_error(seq, 400, 100, "OAuthException", "(#100) The parameter text['body'] is required.")
            } else {
                accepted(None)
            }
        }
        Some("template") => {
            let name = body
                .get("template")
                .and_then(|t| t.get("name"))
                .and_then(|n| n.as_str())
                .unwrap_or("");
            let language = body
                .get("template")
                .and_then(|t| t.get("language"))
                .and_then(|l| l.get("code"))
                .and_then(|c| c.as_str())
                .unwrap_or("");
            if st.template_exists(None, name, language) {
                accepted(Some("accepted"))
            } else {
                graph_error(
                    seq,
                    404,
                    132_001,
                    "OAuthException",
                    "(#132001) Template name does not exist in the translation",
                )
            }
        }
        Some(kind @ ("document" | "image")) => {
            let part = body.get(kind);
            let has_media = part
                .and_then(|d| d.get("id").or_else(|| d.get("link")))
                .and_then(|v| v.as_str())
                .is_some_and(|v| !v.is_empty());
            if has_media {
                accepted(None)
            } else {
                graph_error(seq, 400, 100, "OAuthException", &format!("(#100) The parameter {kind}['id'] or {kind}['link'] is required."))
            }
        }
        _ => graph_error(seq, 400, 100, "OAuthException", "(#100) Unsupported message type (fake Graph: text, template, document, image)"),
    }
}

/// `/{phone}/media`: a multipart upload with `messaging_product`, `type` and `file`.
fn upload_media(req: &Request, seq: u64) -> (u16, Value) {
    let ctype = req.header("content-type").unwrap_or("");
    let Some(boundary) = ctype.split("boundary=").nth(1).map(|b| b.trim_matches('"')) else {
        return graph_error(seq, 400, 100, "OAuthException", "(#100) multipart/form-data with a boundary is required");
    };
    let body = String::from_utf8_lossy(&req.body);
    let parts: Vec<&str> = body.split(&format!("--{boundary}")).collect();
    let has = |name: &str| parts.iter().any(|p| p.contains(&format!("name=\"{name}\"")));
    let product_ok = parts
        .iter()
        .any(|p| p.contains("name=\"messaging_product\"") && p.contains("whatsapp"));
    if !product_ok || !has("type") || !has("file") {
        return graph_error(seq, 400, 100, "OAuthException", "(#100) messaging_product, type and file are required");
    }
    (200, json!({ "id": format!("dev-media-{seq}") }))
}

fn create_template(st: &mut State, req: &Request, seq: u64, waba: &str) -> (u16, Value) {
    let body = req.json().unwrap_or(Value::Null);
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let language = body.get("language").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let category = body
        .get("category")
        .and_then(|v| v.as_str())
        .unwrap_or("UTILITY")
        .to_string();
    if name.is_empty() || language.is_empty() {
        return graph_error(seq, 400, 100, "OAuthException", "(#100) Param name and language are required");
    }
    if st.template_exists(Some(waba), &name, &language) {
        let (status, mut err) = graph_error(seq, 400, 100, "OAuthException", "Invalid parameter");
        if let Some(e) = err.get_mut("error").and_then(|e| e.as_object_mut()) {
            e.insert("error_subcode".into(), json!(2_388_024));
            e.insert("error_user_title".into(), json!("Content in This Language Already Exists"));
            e.insert(
                "error_user_msg".into(),
                json!(format!("There's already {language} content for {name}.")),
            );
        }
        return (status, err);
    }
    let id = format!("dev-template-{seq}");
    st.templates.push(Template {
        waba: Some(waba.to_string()),
        id: id.clone(),
        name,
        language,
        category: category.clone(),
        // The fake approves at once, so the dev flow can send it right away.
        status: "APPROVED".into(),
    });
    (200, json!({ "id": id, "status": "APPROVED", "category": category }))
}

fn read_http(stream: &mut TcpStream) -> Result<Vec<u8>, ()> {
    let mut buf = [0u8; 8192];
    let mut data = Vec::new();
    loop {
        let n = stream.read(&mut buf).map_err(|_| ())?;
        if n == 0 {
            return Ok(data);
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(end) = headers_end(&data) {
            let length = content_length(&data[..end]).unwrap_or(0);
            if length > MAX_BODY {
                return Err(());
            }
            while data.len() < end + length {
                let n = stream.read(&mut buf).map_err(|_| ())?;
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n]);
            }
            return Ok(data);
        }
        if data.len() > 64 * 1024 {
            return Err(());
        }
    }
}

fn headers_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
}

fn content_length(head: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(head).ok()?;
    text.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        k.trim()
            .eq_ignore_ascii_case("content-length")
            .then(|| v.trim().parse().ok())
            .flatten()
    })
}

fn parse_request(raw: &[u8]) -> Option<Request> {
    let end = headers_end(raw)?;
    let head = std::str::from_utf8(&raw[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split_whitespace();
    let method = first.next()?.to_string();
    let target = first.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (url_decode(k), url_decode(v))
        })
        .collect();
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    Some(Request {
        method,
        path: path.to_string(),
        query,
        headers,
        body: raw[end..].to_vec(),
    })
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                match std::str::from_utf8(&bytes[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn write_json(stream: &mut TcpStream, status: u16, body: &Value) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let text = body.to_string();
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=UTF-8\r\n\
         Content-Length: {}\r\nConnection: close\r\nX-Fake-Graph: wadhu-connect-dev\r\n\r\n",
        text.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(text.as_bytes())?;
    stream.flush()
}
