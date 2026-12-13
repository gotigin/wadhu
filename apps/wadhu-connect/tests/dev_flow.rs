//! Integration: Connect as built by this test run, against the fake Graph, on loopback only.
//!
//! Development build (`cargo test`): onboarding (`/api/session` + `/api/complete`), templates,
//! `/api/send-test` and signed `/webhook` events — by hand and through the replayer — all
//! answered by `wadhu-connect-fake-graph`, whose JSONL log must show the expected Graph calls
//! with secrets masked. A `.env` beside the dev file must never be read.
//!
//! Production build (`cargo test --release`, or WADHU_ENV=production): the same local config
//! must be refused — the server exits instead of starting.

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

const CONNECT: &str = env!("CARGO_BIN_EXE_wadhu-connect");
const FAKE_GRAPH: &str = env!("CARGO_BIN_EXE_wadhu-connect-fake-graph");
const MODE: &str = env!("WADHU_ENV");
const MANIFEST: &str = env!("CARGO_MANIFEST_DIR");

/// Kills the child when the test ends, pass or fail.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .expect("free port")
}

/// One HTTP/1.1 request to 127.0.0.1:`port`. Returns (status, body).
fn http(port: u16, method: &str, path: &str, body: Option<&[u8]>, headers: &[(&str, &str)]) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(10))).ok();
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    let body = body.unwrap_or(b"");
    if !body.is_empty() || method == "POST" {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut out = Vec::new();
    let _ = stream.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, body.to_string())
}

fn get_json(port: u16, path: &str) -> (u16, Value) {
    let (s, b) = http(port, "GET", path, None, &[]);
    (s, serde_json::from_str(&b).unwrap_or(Value::Null))
}

fn post_json(port: u16, path: &str, body: &Value) -> (u16, Value) {
    post_json_headers(port, path, body, &[])
}

fn post_json_headers(port: u16, path: &str, body: &Value, extra: &[(&str, &str)]) -> (u16, Value) {
    let text = body.to_string();
    let mut headers = vec![("Content-Type", "application/json")];
    headers.extend_from_slice(extra);
    let (s, b) = http(port, "POST", path, Some(text.as_bytes()), &headers);
    (s, serde_json::from_str(&b).unwrap_or(Value::Null))
}

fn get_json_headers(port: u16, path: &str, extra: &[(&str, &str)]) -> (u16, Value) {
    let (s, b) = http(port, "GET", path, None, extra);
    (s, serde_json::from_str(&b).unwrap_or(Value::Null))
}

const OPS: &[(&str, &str)] = &[("X-Wadhu-Ops-Token", "wadhu-dev-fake-verify-token")];

fn wait_until(what: &str, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if ok() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("timed out waiting for {what}");
}

fn answers(port: u16, path: &str) -> bool {
    TcpStream::connect(("127.0.0.1", port)).is_ok() && http(port, "GET", path, None, &[]).0 == 200
}

fn sign(secret: &str, body: &[u8]) -> String {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

/// The committed `.env.development.example` with this test's ports and data dir.
fn dev_env_file(graph_port: u16, connect_port: u16, data: &Path) -> String {
    let example = fs::read_to_string(Path::new(MANIFEST).join(".env.development.example"))
        .expect("committed .env.development.example");
    let mut out = String::new();
    for line in example.lines() {
        let key = line.split('=').next().unwrap_or("").trim();
        let line = match key {
            "META_GRAPH_BASE" => format!("META_GRAPH_BASE=http://127.0.0.1:{graph_port}"),
            "PUBLIC_ORIGIN" => format!("PUBLIC_ORIGIN=http://127.0.0.1:{connect_port}"),
            "PORT" => format!("PORT={connect_port}"),
            _ => line.to_string(),
        };
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str(&format!("DATA_DIR={}\n", data.display()));
    out
}

/// A `.env` a development build must never read (production-shaped, all fake).
const PRODUCTION_SHAPED_DOT_ENV: &str = "\
META_APP_ID=prod-app-id-must-not-be-read
META_APP_SECRET=prod-secret-must-not-be-read
META_CONFIG_ID=prod-config-must-not-be-read
WEBHOOK_VERIFY_TOKEN=prod-token-must-not-be-read
PUBLIC_ORIGIN=https://connect.example.com
META_GRAPH_BASE=https://graph.example.com
";

struct Fixture {
    root: PathBuf,
    graph_port: u16,
    connect_port: u16,
    graph_log: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("wadhu-connect-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("dev")).unwrap();
        let graph_port = free_port();
        let connect_port = free_port();
        let data = root.join("data");
        fs::write(root.join(".env.development"), dev_env_file(graph_port, connect_port, &data)).unwrap();
        fs::write(root.join(".env"), PRODUCTION_SHAPED_DOT_ENV).unwrap();
        fs::copy(
            Path::new(MANIFEST).join("dev").join("fb-sdk-stub.js"),
            root.join("dev").join("fb-sdk-stub.js"),
        )
        .unwrap();
        let graph_log = root.join("fake-graph.jsonl");
        Self {
            root,
            graph_port,
            connect_port,
            graph_log,
        }
    }

    fn log_file(&self, name: &str) -> Stdio {
        Stdio::from(fs::File::create(self.root.join(name)).unwrap())
    }

    fn start_fake_graph(&self) -> Running {
        let child = Command::new(FAKE_GRAPH)
            .env_clear()
            .args(["serve", "--bind"])
            .arg(format!("127.0.0.1:{}", self.graph_port))
            .arg("--log")
            .arg(&self.graph_log)
            .arg("--env-file")
            .arg(self.root.join(".env.development"))
            .stdout(self.log_file("fake-graph.out"))
            .stderr(self.log_file("fake-graph.err"))
            .spawn()
            .expect("spawn fake graph");
        let running = Running(child);
        let port = self.graph_port;
        wait_until("fake graph", || answers(port, "/__fake_graph/health"));
        running
    }

    /// Connect with an empty process env: everything comes from the root's env file.
    fn connect_command(&self) -> Command {
        let mut cmd = Command::new(CONNECT);
        cmd.env_clear()
            .env("WADHU_CONNECT_ROOT", &self.root)
            .env("PUBLIC_DIR", Path::new(MANIFEST).join("public"))
            .stdout(self.log_file("connect.out"))
            .stderr(self.log_file("connect.err"));
        cmd
    }

    fn connect_stderr(&self) -> String {
        fs::read_to_string(self.root.join("connect.err")).unwrap_or_default()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn connect_runs_against_the_fake_graph_or_refuses_by_mode() {
    match MODE {
        "development" => development_flow(),
        "production" => production_refuses_local_config(),
        other => panic!("unexpected WADHU_ENV {other:?}"),
    }
}

fn development_flow() {
    let fx = Fixture::new("devflow");
    let _graph = fx.start_fake_graph();
    let _connect = Running(fx.connect_command().spawn().expect("spawn connect"));
    let c = fx.connect_port;
    wait_until("connect", || answers(c, "/v1/health"));

    let (_, health) = get_json(c, "/v1/health");
    assert_eq!(health["mode"], "development", "{health}");

    // Config from .env.development only — nothing from the production-shaped .env.
    let (_, config) = get_json(c, "/api/config");
    assert_eq!(config["mode"], "development", "{config}");
    assert_eq!(config["sdkUrl"], "/dev/fb-sdk-stub.js", "{config}");
    assert_eq!(config["publicOrigin"], format!("http://127.0.0.1:{c}"), "{config}");
    assert_eq!(config["appId"], "wadhu-dev-fake-app-id", "{config}");
    assert_eq!(config["ready"], true, "{config}");
    assert!(!config.to_string().contains("must-not-be-read"), "{config}");
    assert!(!config.to_string().contains("secret"), "secrets never reach the page: {config}");

    let (status, stub) = http(c, "GET", "/dev/fb-sdk-stub.js", None, &[]);
    assert_eq!(status, 200);
    assert!(stub.contains("WA_EMBEDDED_SIGNUP") && stub.contains("__wadhuDevStub"));

    // Without the ops token, mutation / status routes refuse and write nothing.
    let session = json!({
        "type": "WA_EMBEDDED_SIGNUP",
        "event": "FINISH",
        "data": { "phone_number_id": "dev-phone-200", "waba_id": "dev-waba-100", "business_id": "dev-business-300" },
        "version": "3",
    });
    assert_eq!(post_json(c, "/api/session", &session).0, 401);
    assert_eq!(
        post_json(
            c,
            "/api/complete",
            &json!({ "code": "dev-fake-code-integration", "phoneNumberId": "dev-phone-200" }),
        )
        .0,
        401
    );
    assert_eq!(post_json(c, "/api/send-test", &json!({ "to": "15555550199", "text": "nope" })).0, 401);
    assert_eq!(get_json(c, "/api/status").0, 401);
    assert_eq!(get_json(c, "/api/templates").0, 401);
    assert!(
        !fx.root.join("data").join("connection.json").exists(),
        "unauthorized session must not create connection.json"
    );

    // Embedded Signup as the stub plays it: the session message, then the code.
    assert_eq!(post_json_headers(c, "/api/session", &session, OPS).0, 200);
    let (status, done) = post_json_headers(
        c,
        "/api/complete",
        &json!({
            "code": "dev-fake-code-integration",
            "phoneNumberId": "dev-phone-200",
            "wabaId": "dev-waba-100",
            "businessId": "dev-business-300",
            "finishEvent": "FINISH",
        }),
        OPS,
    );
    assert_eq!(status, 200, "{done}");
    let r = &done["results"];
    for step in ["tokenExchange", "subscribe", "register", "phoneStatus", "historySync"] {
        assert_eq!(r[step]["ok"], true, "{step}: {done}");
    }
    for probe in ["business_management", "pages_show_list", "pages_read_engagement"] {
        assert_eq!(r["appReviewPrecheck"][probe]["ok"], true, "{probe}: {done}");
    }
    let (_, status) = get_json_headers(c, "/api/status", OPS);
    assert_eq!(status["connected"], true, "{status}");
    assert_eq!(status["connection"]["hasBusinessToken"], true, "{status}");

    // Templates: create, a duplicate is refused like Meta does, list shows both.
    let (status, created) = post_json_headers(c, "/api/templates", &json!({}), OPS);
    assert_eq!(status, 200, "{created}");
    let (status, again) = post_json_headers(c, "/api/templates", &json!({}), OPS);
    assert_eq!(status, 502, "duplicate template must fail: {again}");
    let (_, listed) = get_json_headers(c, "/api/templates", OPS);
    let names: Vec<&str> = listed["templates"]
        .as_array()
        .map(|a| a.iter().filter_map(|t| t["name"].as_str()).collect())
        .unwrap_or_default();
    assert!(names.contains(&"hello_world") && names.contains(&"wadhu_service_update"), "{listed}");

    // Sends reach the fake Graph only.
    let (status, sent) =
        post_json_headers(c, "/api/send-test", &json!({ "to": "15555550199", "text": "dev test" }), OPS);
    assert_eq!(status, 200, "{sent}");
    assert!(sent["graph"]["json"]["messages"][0]["id"].as_str().unwrap_or("").starts_with("wamid.DEV-"), "{sent}");
    let (status, sent) = post_json_headers(
        c,
        "/api/send-test",
        &json!({ "to": "15555550199", "template": "wadhu_service_update", "language": "en_US" }),
        OPS,
    );
    assert_eq!(status, 200, "{sent}");
    assert_eq!(sent["kind"], "template");
    let (status, _) = post_json_headers(
        c,
        "/api/send-test",
        &json!({ "to": "15555550199", "template": "no_such_template" }),
        OPS,
    );
    assert_eq!(status, 502, "unknown template must fail");

    // Webhook: signed with the dev secret → 200 and logged; wrong/missing signature → 401, not logged.
    let fixture = fs::read(Path::new(MANIFEST).join("dev/webhooks/messages-text.json")).unwrap();
    let before = get_json_headers(c, "/api/status", OPS)
        .1["recentWebhooks"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);

    let (status, _) = http(
        c,
        "POST",
        "/webhook",
        Some(&fixture),
        &[("Content-Type", "application/json")],
    );
    assert_eq!(status, 401, "unsigned webhook must be refused");

    let bad_sig = sign("prod-secret-must-not-be-read", &fixture);
    let (status, _) = http(
        c,
        "POST",
        "/webhook",
        Some(&fixture),
        &[
            ("Content-Type", "application/json"),
            ("X-Hub-Signature-256", &bad_sig),
        ],
    );
    assert_eq!(status, 401, "bad webhook signature must be refused");

    let after_bad = get_json_headers(c, "/api/status", OPS)
        .1["recentWebhooks"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);
    assert_eq!(after_bad, before, "failed webhooks must not be logged");

    let good_sig = sign("wadhu-dev-fake-app-secret", &fixture);
    let (status, _) = http(
        c,
        "POST",
        "/webhook",
        Some(&fixture),
        &[
            ("Content-Type", "application/json"),
            ("X-Hub-Signature-256", &good_sig),
        ],
    );
    assert_eq!(status, 200);
    let (_, st) = get_json_headers(c, "/api/status", OPS);
    let last = st["recentWebhooks"]
        .as_array()
        .and_then(|a| a.last())
        .cloned()
        .unwrap_or_default();
    assert_eq!(last["verified"], true, "{last}");

    // The replayer: signs with .env.development, reports what Connect logged.
    let replay = |extra: &[&str]| {
        Command::new(FAKE_GRAPH)
            .env_clear()
            .arg("replay")
            .args(extra)
            .arg("--env-file")
            .arg(fx.root.join(".env.development"))
            .arg("--fixtures")
            .arg(Path::new(MANIFEST).join("dev/webhooks"))
            .output()
            .expect("run replayer")
    };
    let ok = replay(&["messages-text", "statuses-delivered", "template-status-approved"]);
    let ok_out = String::from_utf8_lossy(&ok.stdout).into_owned();
    assert!(ok.status.success(), "{ok_out}\n{}", String::from_utf8_lossy(&ok.stderr));
    assert_eq!(ok_out.matches("verified=true (ok)").count(), 3, "{ok_out}");
    let bad = replay(&["messages-text", "--bad-signature"]);
    let bad_out = String::from_utf8_lossy(&bad.stdout).into_owned();
    assert!(bad.status.success(), "{bad_out}\n{}", String::from_utf8_lossy(&bad.stderr));
    assert!(
        bad_out.contains("verified=false (signature mismatch)") || bad_out.contains("refused bad signature"),
        "{bad_out}"
    );
    // Never a public target, never the production .env.
    let public = replay(&["messages-text", "--to", "https://connect.example.com/webhook"]);
    assert_eq!(public.status.code(), Some(2));
    let dot_env = Command::new(FAKE_GRAPH)
        .env_clear()
        .args(["replay", "messages-text", "--env-file"])
        .arg(fx.root.join(".env"))
        .output()
        .unwrap();
    assert_eq!(dot_env.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&dot_env.stderr).contains("refusing to read"));

    // The fake Graph saw every call Connect makes, with secrets masked.
    let log = fs::read_to_string(&fx.graph_log).expect("fake graph log");
    let entries: Vec<Value> = log.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let routes: Vec<&str> = entries.iter().filter_map(|e| e["route"].as_str()).collect();
    for want in [
        "oauth.access_token",
        "waba.subscribed_apps",
        "phone.register",
        "phone.fields",
        "phone.smb_app_data",
        "me.businesses",
        "me.accounts",
        "page.posts",
        "waba.message_templates.create",
        "waba.message_templates.list",
        "phone.messages",
    ] {
        assert!(routes.contains(&want), "fake graph never saw {want}: {routes:?}");
    }
    assert!(!routes.contains(&"unknown"), "{routes:?}");
    for secret in ["wadhu-dev-fake-app-secret", "dev-fake-business-token", "dev-fake-code-integration"] {
        assert!(!log.contains(secret), "{secret} leaked into the fake graph log");
    }
    for e in entries.iter().filter(|e| e["route"] == "phone.register") {
        assert_eq!(e["body"]["pin"], "<masked>", "{e}");
    }

    // Connect's stored token came from the fake Graph.
    let conn = fs::read_to_string(fx.root.join("data/connection.json")).unwrap();
    let conn: Value = serde_json::from_str(&conn).unwrap();
    assert!(conn["businessToken"].as_str().unwrap_or("").starts_with("dev-fake-"));

    let stderr = fx.connect_stderr();
    assert!(stderr.contains("mode: development"), "{stderr}");
    assert!(stderr.contains(&format!("graph base: http://127.0.0.1:{}", fx.graph_port)), "{stderr}");
}

fn production_refuses_local_config() {
    let fx = Fixture::new("prodrefuse");
    // Its .env (production-shaped) names a non-Meta Graph; the dev values come in by env.
    let example = fs::read_to_string(fx.root.join(".env.development")).unwrap();
    let mut cmd = fx.connect_command();
    for line in example.lines().filter(|l| !l.starts_with('#') && l.contains('=')) {
        let (k, v) = line.split_once('=').unwrap();
        cmd.env(k.trim(), v.trim());
    }
    let mut child = Running(cmd.spawn().expect("spawn connect"));
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "a production build must refuse, not serve");
        thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(status.code(), Some(2));
    let stderr = fx.connect_stderr();
    for key in ["META_GRAPH_BASE", "PUBLIC_ORIGIN", "WEBHOOK_VERIFY_TOKEN", "META_APP_ID"] {
        assert!(stderr.contains(key), "{key}: {stderr}");
    }
    assert!(!stderr.contains("wadhu-dev-fake-app-secret"), "secrets are never printed");
}
