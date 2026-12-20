//! Integration: the client API for product servers (one connection per client), the
//! client sign-up page's API and the webhook relay, against the fake Graph on loopback.
//!
//! Development build only (`cargo test`); a production build refuses the local config, which
//! `dev_flow.rs` already proves, so this test returns at once there.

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
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}


const KEY: &str = "wadhu-dev-fake-product-key-khaynjo";

fn bearer() -> String {
    format!("Bearer {KEY}")
}

fn call(port: u16, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
    let auth = bearer();
    let text = body.map(|b| b.to_string()).unwrap_or_default();
    let mut headers = vec![("Authorization", auth.as_str())];
    if body.is_some() {
        headers.push(("Content-Type", "application/json"));
    }
    let (s, b) = http(port, method, path, body.map(|_| text.as_bytes()), &headers);
    (s, serde_json::from_str(&b).unwrap_or(Value::Null))
}

/// Ask for a link, then finish Embedded Signup on it as the page does, with `phone`.
fn sign_up(c: u16, client: &str, label: &str, phone: &str) -> String {
    let (s, link) = call(c, "POST", &format!("/v1/clients/{client}/signup-link"), Some(&json!({ "label": label })));
    assert_eq!(s, 200, "{link}");
    let url = link["url"].as_str().unwrap();
    assert!(url.starts_with(&format!("http://127.0.0.1:{c}/signup?t=")), "{url}");
    let token = url.rsplit("t=").next().unwrap().to_string();
    let (s, done) = post_json(
        c,
        &format!("/api/signup/{token}/complete"),
        &json!({ "code": "dev-fake-code-test", "phoneNumberId": phone, "wabaId": "dev-waba-100",
                 "businessId": "dev-business-300", "finishEvent": "FINISH" }),
    );
    assert_eq!(s, 200, "{done}");
    assert_eq!(done["connected"], true, "{done}");
    assert_eq!(done["product"], "Khaynjo", "{done}");
    token
}

fn graph_calls(fx: &Fixture) -> Vec<Value> {
    fs::read_to_string(&fx.graph_log)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

#[test]
fn product_clients_connect_send_and_hear_back_each_on_their_own_number() {
    if MODE != "development" {
        return;
    }
    let fx = Fixture::new("clientapi");
    let _graph = fx.start_fake_graph();
    let _connect = Running(fx.connect_command().spawn().expect("spawn connect"));
    let c = fx.connect_port;
    wait_until("connect", || answers(c, "/v1/health"));

    // No key, a wrong key, the ops token: refused.
    let (s, _) = get_json(c, "/v1/clients/shop-a");
    assert_eq!(s, 401);
    let (s, _) = get_json_headers(c, "/v1/clients/shop-a", &[("Authorization", "Bearer nope")]);
    assert_eq!(s, 401);
    let (s, _) = get_json_headers(c, "/v1/events", OPS);
    assert_eq!(s, 401, "the operator token is not a product key");
    let (s, _) = call(c, "GET", "/v1/clients/..%2Fx", None);
    assert_eq!(s, 400);

    let (s, st) = call(c, "GET", "/v1/clients/shop-a", None);
    assert_eq!((s, st["connected"].clone()), (200, json!(false)), "{st}");
    let (s, _) = call(c, "POST", "/v1/clients/shop-a/messages", Some(&json!({ "to": "919800000001", "type": "text", "text": { "body": "x" } })));
    assert_eq!(s, 409, "no connection yet");

    // The sign-up page: served, and its API names the product and the shop.
    let (s, page) = http(c, "GET", "/signup", None, &[]);
    assert!(s == 200 && page.contains("/signup.js"), "{page}");
    let (s, link) = call(c, "POST", "/v1/clients/shop-a/signup-link", Some(&json!({ "label": "Rani Stores" })));
    assert_eq!(s, 200, "{link}");
    let token = link["url"].as_str().unwrap().rsplit("t=").next().unwrap().to_string();
    let (s, info) = get_json(c, &format!("/api/signup/{token}"));
    assert_eq!(s, 200, "{info}");
    assert_eq!((info["product"].as_str(), info["label"].as_str()), (Some("Khaynjo"), Some("Rani Stores")));
    assert_eq!(info["sdkUrl"], "/dev/fb-sdk-stub.js");
    assert!(!info.to_string().contains("secret"), "{info}");
    // Meta's ids missing: refused, and the link still works.
    let (s, miss) = post_json(c, &format!("/api/signup/{token}/complete"), &json!({ "code": "dev-fake-code-1" }));
    assert_eq!((s, miss["error"].as_str()), (400, Some("missing_ids")), "{miss}");
    // A code Meta refuses: 502, and the link still works.
    let (s, bad) = post_json(c, &format!("/api/signup/{token}/complete"),
        &json!({ "code": "not-a-dev-code", "phoneNumberId": "dev-phone-a", "wabaId": "dev-waba-100" }));
    assert_eq!(s, 502, "{bad}");
    let (s, ok) = post_json(c, &format!("/api/signup/{token}/complete"),
        &json!({ "code": "dev-fake-code-1", "phoneNumberId": "dev-phone-a", "wabaId": "dev-waba-100" }));
    assert_eq!(s, 200, "{ok}");
    assert_eq!(ok["connected"], true, "{ok}");
    // The link works once.
    let (s, again) = post_json(c, &format!("/api/signup/{token}/complete"),
        &json!({ "code": "dev-fake-code-2", "phoneNumberId": "dev-phone-x", "wabaId": "dev-waba-100" }));
    assert_eq!((s, again["error"].as_str()), (410, Some("used")), "{again}");
    let (s, _) = get_json(c, &format!("/api/signup/{token}"));
    assert_eq!(s, 410);
    let (s, _) = get_json(c, &format!("/api/signup/{}", "0".repeat(64)));
    assert_eq!(s, 404);

    // A second shop on another number.
    sign_up(c, "shop-b", "Arif Mart", "dev-phone-b");

    let (_, a) = call(c, "GET", "/v1/clients/shop-a?refresh=1", None);
    assert_eq!(a["connected"], true, "{a}");
    assert_eq!(a["verified_name"], "Wadhu Dev Fake Business", "{a}");
    assert!(a["display_phone_number"].is_string(), "{a}");
    let text = a.to_string();
    assert!(!text.contains("dev-fake-business-token") && !text.contains("Pin") && !text.contains("token"), "{a}");

    // The operator's own slot is untouched by client sign-ups.
    let (_, ops) = get_json_headers(c, "/api/status", OPS);
    assert_eq!(ops["connected"], false, "{ops}");

    // Sends go out as each client's own number.
    let before = graph_calls(&fx).len();
    let (s, sent) = call(c, "POST", "/v1/clients/shop-a/messages",
        Some(&json!({ "to": "+91 98000 00001", "type": "text", "text": { "body": "Your bill" } })));
    assert_eq!(s, 200, "{sent}");
    assert!(sent["message_id"].as_str().unwrap().starts_with("wamid.DEV-"), "{sent}");
    let (s, _) = call(c, "POST", "/v1/clients/shop-b/messages",
        Some(&json!({ "to": "919800000002", "type": "text", "text": { "body": "Hi" } })));
    assert_eq!(s, 200);
    let paths: Vec<String> = graph_calls(&fx)[before..]
        .iter()
        .filter(|l| l["route"] == "phone.messages")
        .map(|l| l["path"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert!(paths[0].ends_with("/dev-phone-a/messages") && paths[1].ends_with("/dev-phone-b/messages"), "{paths:?}");
    let first = &graph_calls(&fx)[before];
    assert_eq!(first["body"]["to"], "919800000001", "digits only: {first}");
    assert_eq!(first["body"]["messaging_product"], "whatsapp");

    // Bad sends are refused before Meta.
    let (s, _) = call(c, "POST", "/v1/clients/shop-a/messages", Some(&json!({ "to": "12", "type": "text", "text": { "body": "x" } })));
    assert_eq!(s, 400);
    let (s, _) = call(c, "POST", "/v1/clients/shop-a/messages", Some(&json!({ "to": "919800000001", "type": "location", "location": {} })));
    assert_eq!(s, 400);

    // Media, then a document by its id.
    let pdf = base64_std(b"%PDF-1.4 test bill");
    let (s, up) = call(c, "POST", "/v1/clients/shop-a/media",
        Some(&json!({ "filename": "bill-1.pdf", "mime_type": "application/pdf", "data_base64": pdf })));
    assert_eq!(s, 200, "{up}");
    let media = up["media_id"].as_str().unwrap().to_string();
    let (s, _) = call(c, "POST", "/v1/clients/shop-a/media",
        Some(&json!({ "filename": "x.exe", "mime_type": "application/x-msdownload", "data_base64": pdf })));
    assert_eq!(s, 400);
    let (s, doc) = call(c, "POST", "/v1/clients/shop-a/messages",
        Some(&json!({ "to": "919800000001", "type": "document", "document": { "id": media, "filename": "bill-1.pdf" } })));
    assert_eq!(s, 200, "{doc}");

    // A sample file for a document header: Meta's resumable upload gives a handle.
    let (s, ex) = call(c, "POST", "/v1/clients/shop-a/template-example",
        Some(&json!({ "filename": "sample.pdf", "mime_type": "application/pdf", "data_base64": pdf })));
    assert_eq!(s, 200, "{ex}");
    assert!(ex["header_handle"].as_str().unwrap().starts_with("dev-header-handle-"), "{ex}");

    // Templates: an unknown one fails with Meta's code; created ones list and send.
    let (s, miss) = call(c, "POST", "/v1/clients/shop-a/messages",
        Some(&json!({ "to": "919800000001", "type": "template", "template": { "name": "shop_bill", "language": { "code": "en" } } })));
    assert_eq!(s, 502, "{miss}");
    assert_eq!(miss["error_code"], 132001, "{miss}");
    let tpl = json!({ "name": "shop_bill", "language": "en", "category": "UTILITY",
        "components": [{ "type": "BODY", "text": "Your bill {{1}} from {{2}}.", "example": { "body_text": [["B-1", "Rani Stores"]] } }] });
    let (s, made) = call(c, "POST", "/v1/clients/shop-a/templates", Some(&tpl));
    assert_eq!(s, 200, "{made}");
    let (s, _) = call(c, "POST", "/v1/clients/shop-a/templates", Some(&json!({ "name": "x" })));
    assert_eq!(s, 400);
    let (_, list) = call(c, "GET", "/v1/clients/shop-a/templates", None);
    assert!(list["templates"].as_array().unwrap().iter().any(|t| t["name"] == "shop_bill" && t["status"] == "APPROVED"), "{list}");
    let (s, sent) = call(c, "POST", "/v1/clients/shop-a/messages",
        Some(&json!({ "to": "919800000001", "type": "template", "template": { "name": "shop_bill", "language": { "code": "en" },
            "components": [{ "type": "body", "parameters": [{ "type": "text", "text": "B-1" }, { "type": "text", "text": "Rani" }] }] } })));
    assert_eq!(s, 200, "{sent}");

    // Meta's webhook about shop-a's number reaches the product as shop-a's events.
    let hook = json!({ "object": "whatsapp_business_account", "entry": [{ "id": "dev-waba-100", "changes": [{ "field": "messages", "value": {
        "messaging_product": "whatsapp",
        "metadata": { "display_phone_number": "15555550100", "phone_number_id": "dev-phone-a" },
        "statuses": [{ "id": sent["message_id"], "status": "delivered", "timestamp": "1765360900", "recipient_id": "919800000001" }]
    } }] }] }).to_string();
    let sig = sign("wadhu-dev-fake-app-secret", hook.as_bytes());
    let (s, _) = http(c, "POST", "/webhook", Some(hook.as_bytes()),
        &[("Content-Type", "application/json"), ("X-Hub-Signature-256", &sig)]);
    assert_eq!(s, 200);
    let (s, ev) = call(c, "GET", "/v1/events?after=0", None);
    assert_eq!(s, 200, "{ev}");
    let events = ev["events"].as_array().unwrap();
    let kinds: Vec<(&str, &str)> = events
        .iter()
        .map(|e| (e["kind"].as_str().unwrap(), e["client_ref"].as_str().unwrap()))
        .collect();
    assert_eq!(kinds, vec![("connected", "shop-a"), ("connected", "shop-b"), ("status", "shop-a")], "{ev}");
    assert_eq!(events[2]["status"], "delivered");
    assert_eq!(events[2]["message_id"], sent["message_id"]);
    let last = ev["last_seq"].as_u64().unwrap();
    let (_, none) = call(c, "GET", &format!("/v1/events?after={last}"), None);
    assert_eq!(none["events"].as_array().unwrap().len(), 0);

    // Disconnect: shop-a stops sending; shop-b goes on.
    let (s, gone) = call(c, "DELETE", "/v1/clients/shop-a", None);
    assert_eq!((s, gone["removed"].clone()), (200, json!(true)), "{gone}");
    let (s, _) = call(c, "POST", "/v1/clients/shop-a/messages", Some(&json!({ "to": "919800000001", "type": "text", "text": { "body": "x" } })));
    assert_eq!(s, 409);
    let (_, b) = call(c, "GET", "/v1/clients/shop-b", None);
    assert_eq!(b["connected"], true);
    let (_, ev) = call(c, "GET", &format!("/v1/events?after={last}"), None);
    assert_eq!(ev["events"][0]["kind"], "disconnected", "{ev}");
}

fn base64_std(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
