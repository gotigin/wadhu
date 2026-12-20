//! The client API for product servers, the client sign-up page's API, and the webhook relay.
//!
//! Product servers (Khaynjo's cloud, …) authenticate with `Authorization: Bearer <key>`
//! (`CONNECT_PRODUCT_KEYS`). Each acts only on its own clients: the product comes from the
//! key, never from the request. Contract: docs/INTEGRATOR.md § Client API.
//!
//! | Route | What |
//! |---|---|
//! | `POST /v1/clients/{ref}/signup-link` | one-time Embedded Signup link for that client |
//! | `GET /v1/clients/{ref}` | connection state (`?refresh=1` asks Meta) |
//! | `DELETE /v1/clients/{ref}` | forget the connection (and unsubscribe the WABA) |
//! | `POST /v1/clients/{ref}/messages` | send as the client's number (Cloud API message object) |
//! | `POST /v1/clients/{ref}/media` | upload a file (base64) for a later message |
//! | `GET/POST /v1/clients/{ref}/templates` | list / create the client's templates |
//! | `POST /v1/clients/{ref}/template-example` | upload a sample file → `header_handle` for a media header |
//! | `GET /v1/events?after=N` | statuses and inbound messages for the product's clients |
//!
//! The sign-up page (`/signup?t=<token>`, public) uses `GET /api/signup/{token}` and
//! `POST /api/signup/{token}/complete`; the token is the only credential and works once.

use base64::Engine;
use serde_json::{Value, json};

use crate::clients::{self, Clients, MAX_EVENTS_PER_POLL};
use crate::http::App;

type Reply = (u16, &'static str, Vec<u8>);

/// Message types a product may send.
const SEND_TYPES: &[&str] = &["text", "template", "document", "image"];
/// Files a product may upload (Cloud API media types the products need).
const MEDIA_TYPES: &[&str] = &["application/pdf", "image/png", "image/jpeg"];
/// Largest decoded upload (the request body limit is 2 MiB of base64).
const MAX_MEDIA_BYTES: usize = 1_400_000;

fn reply(code: u16, v: Value) -> Reply {
    (code, "application/json; charset=utf-8", v.to_string().into_bytes())
}

fn refuse(code: u16, error: &str, message: &str) -> Reply {
    reply(code, json!({ "ok": false, "error": error, "message": message }))
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

/// The product a bearer key belongs to.
pub fn product_of(app: &App, headers: &[(String, String)]) -> Option<String> {
    let auth = header(headers, "authorization")?;
    let key = auth
        .strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))?
        .trim();
    if key.is_empty() {
        return None;
    }
    // Compare against every key (no early exit on the first match).
    let mut found = None;
    for (product, want) in &app.cfg.product_keys {
        if clients::ct_eq(key, want) && found.is_none() {
            found = Some(product.clone());
        }
    }
    found
}

fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (k == key).then(|| v.to_string())
    })
}

/// `/v1/clients/…` and `/v1/events`.
pub fn handle(
    app: &App,
    method: &str,
    path: &str,
    query: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Reply {
    let Some(product) = product_of(app, headers) else {
        return refuse(401, "unauthorized", "a product key is required (Authorization: Bearer)");
    };
    if path == "/v1/events" {
        if method != "GET" {
            return refuse(405, "method_not_allowed", "GET only");
        }
        let after = query_param(query, "after").and_then(|s| s.parse().ok()).unwrap_or(0);
        let limit = query_param(query, "limit")
            .and_then(|s| s.parse().ok())
            .unwrap_or(MAX_EVENTS_PER_POLL);
        let (events, last) = app.clients.events_after(&product, after, limit);
        return reply(200, json!({ "ok": true, "events": events, "last_seq": last }));
    }
    let rest = path.trim_start_matches("/v1/clients/");
    let (client_ref, action) = rest.split_once('/').unwrap_or((rest, ""));
    if !clients::valid_client_ref(client_ref) {
        return refuse(400, "bad_client_ref", "a client ref is 1-128 of A-Z a-z 0-9 . _ : -");
    }
    let v: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(_) => return refuse(400, "bad_json", "the body is not JSON"),
        }
    };
    match (method, action) {
        ("POST", "signup-link") => signup_link(app, &product, client_ref, &v),
        ("GET", "") => client_status(app, &product, client_ref, query_param(query, "refresh").as_deref() == Some("1")),
        ("DELETE", "") => disconnect(app, &product, client_ref),
        ("POST", "messages") => send(app, &product, client_ref, &v),
        ("POST", "media") => media(app, &product, client_ref, &v),
        ("GET", "templates") => templates(app, &product, client_ref),
        ("POST", "templates") => create_template(app, &product, client_ref, &v),
        ("POST", "template-example") => template_example(app, &product, client_ref, &v),
        _ => refuse(404, "not_found", "no such client route"),
    }
}

fn signup_link(app: &App, product: &str, client_ref: &str, v: &Value) -> Reply {
    if !app.cfg.ready() {
        return refuse(503, "not_ready", "Connect has no Meta app configured");
    }
    let label: String = v
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    match app.clients.new_signup(product, client_ref, label.trim()) {
        Ok((token, expires_at)) => reply(
            200,
            json!({
                "ok": true,
                "url": format!("{}/signup?t={token}", app.cfg.public_origin.trim_end_matches('/')),
                "expires_at": expires_at,
            }),
        ),
        Err(e) => refuse(500, "internal", &e),
    }
}

/// What a product may read of its client's connection (never the token or the PIN).
fn public_view(client_ref: &str, c: Option<&Value>) -> Value {
    let Some(c) = c else {
        return json!({ "ok": true, "client_ref": client_ref, "connected": false });
    };
    let connected = c.get("businessToken").and_then(Value::as_str).is_some_and(|t| !t.is_empty())
        && c.get("phoneNumberId").and_then(Value::as_str).is_some_and(|t| !t.is_empty());
    json!({
        "ok": true,
        "client_ref": client_ref,
        "connected": connected,
        "status": c.get("status"),
        "display_phone_number": c.get("displayPhoneNumber"),
        "verified_name": c.get("verifiedName"),
        "quality_rating": c.get("qualityRating"),
        "phone_status": c.get("phoneStatus"),
        "connected_at": c.get("connectedAt"),
        "updated_at": c.get("updatedAt"),
    })
}

fn client_status(app: &App, product: &str, client_ref: &str, refresh: bool) -> Reply {
    let mut c = app.clients.get(product, client_ref);
    if refresh
        && let Some((phone, token)) = c.as_ref().and_then(creds) {
            let st = app.meta.phone_status(&phone, &token);
            if st.ok {
                c = Some(app.clients.update(product, client_ref, phone_patch(&st.json)));
            }
        }
    reply(200, public_view(client_ref, c.as_ref()))
}

fn creds(c: &Value) -> Option<(String, String)> {
    let phone = c.get("phoneNumberId")?.as_str()?.to_string();
    let token = c.get("businessToken")?.as_str()?.to_string();
    (!phone.is_empty() && !token.is_empty()).then_some((phone, token))
}

fn phone_patch(j: &Value) -> Value {
    json!({
        "displayPhoneNumber": j.get("display_phone_number"),
        "verifiedName": j.get("verified_name"),
        "qualityRating": j.get("quality_rating"),
        "phoneStatus": j.get("status"),
        "platformType": j.get("platform_type"),
    })
}

fn disconnect(app: &App, product: &str, client_ref: &str) -> Reply {
    let c = app.clients.get(product, client_ref);
    let mut unsubscribed = Value::Null;
    if let Some(c) = &c
        && let (Some(waba), Some(token)) = (
            c.get("wabaId").and_then(Value::as_str),
            c.get("businessToken").and_then(Value::as_str),
        ) {
            // Only when no other client still uses this WABA (one owner, two shops).
            let phone = c.get("phoneNumberId").and_then(Value::as_str).unwrap_or("");
            if app.clients.by_phone(phone).len() <= 1 {
                let r = app.meta.unsubscribe_app(waba, token);
                unsubscribed = json!(r.ok);
            }
        }
    let removed = app.clients.remove(product, client_ref);
    if removed {
        app.clients.push_event(product, json!({ "kind": "disconnected", "client_ref": client_ref }));
    }
    reply(200, json!({ "ok": true, "removed": removed, "unsubscribed": unsubscribed }))
}

fn not_connected() -> Reply {
    refuse(409, "not_connected", "this client has not connected a WhatsApp number")
}

/// A Graph answer as the product sees it: ok, message or media id, Meta's error code.
fn graph_reply(r: &crate::meta::GraphResult, id_field: &str, id: Option<&Value>) -> Reply {
    let err = r.json.get("error");
    let code = if r.ok {
        200
    } else if r.status == 0 {
        504
    } else {
        502
    };
    reply(
        code,
        json!({
            "ok": r.ok,
            id_field: id,
            "graph_status": r.status,
            "error_code": err.and_then(|e| e.get("code")),
            "error_subcode": err.and_then(|e| e.get("error_subcode")),
            "error_message": err.and_then(|e| e.get("message")),
            "error_details": err.and_then(|e| e.get("error_data")).and_then(|d| d.get("details")),
        }),
    )
}

fn send(app: &App, product: &str, client_ref: &str, v: &Value) -> Reply {
    let Some((phone, token)) = app.clients.get(product, client_ref).as_ref().and_then(creds) else {
        return not_connected();
    };
    let to: String = v
        .get("to")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    if to.len() < 8 || to.len() > 15 {
        return refuse(400, "bad_to", "to is the customer's number, country code first, 8-15 digits");
    }
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    if !SEND_TYPES.contains(&kind) || v.get(kind).is_none() {
        return refuse(400, "bad_type", "type is text, template, document or image, with its object");
    }
    let mut message = json!({ "to": to, "type": kind });
    message[kind] = v[kind].clone();
    let r = app.meta.send_message(&phone, &token, &message);
    let id = r
        .json
        .get("messages")
        .and_then(|m| m.get(0))
        .and_then(|m| m.get("id"));
    graph_reply(&r, "message_id", id)
}

/// `{ filename, mime_type, data_base64 }` → (filename, mime, bytes), or the refusal.
fn file_of(v: &Value) -> Result<(String, String, Vec<u8>), Reply> {
    let mime = v.get("mime_type").and_then(Value::as_str).unwrap_or("");
    if !MEDIA_TYPES.contains(&mime) {
        return Err(refuse(400, "bad_mime_type", "mime_type is application/pdf, image/png or image/jpeg"));
    }
    let filename = v.get("filename").and_then(Value::as_str).unwrap_or("file").to_string();
    let Some(bytes) = v
        .get("data_base64")
        .and_then(Value::as_str)
        .and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok())
        .filter(|b| !b.is_empty())
    else {
        return Err(refuse(400, "bad_data", "data_base64 is the file, base64 (standard alphabet)"));
    };
    if bytes.len() > MAX_MEDIA_BYTES {
        return Err(refuse(413, "too_large", "the file is larger than Connect accepts"));
    }
    Ok((filename, mime.to_string(), bytes))
}

fn media(app: &App, product: &str, client_ref: &str, v: &Value) -> Reply {
    let Some((phone, token)) = app.clients.get(product, client_ref).as_ref().and_then(creds) else {
        return not_connected();
    };
    let (filename, mime, bytes) = match file_of(v) {
        Ok(f) => f,
        Err(r) => return r,
    };
    let r = app.meta.upload_media(&phone, &token, &filename, &mime, &bytes);
    graph_reply(&r, "media_id", r.json.get("id"))
}

fn template_example(app: &App, product: &str, client_ref: &str, v: &Value) -> Reply {
    let Some((_, token)) = app.clients.get(product, client_ref).as_ref().and_then(creds) else {
        return not_connected();
    };
    let (filename, mime, bytes) = match file_of(v) {
        Ok(f) => f,
        Err(r) => return r,
    };
    let r = app.meta.upload_template_example(&token, &filename, &mime, &bytes);
    graph_reply(&r, "header_handle", r.json.get("h"))
}

fn waba_creds(app: &App, product: &str, client_ref: &str) -> Option<(String, String)> {
    let c = app.clients.get(product, client_ref)?;
    let waba = c.get("wabaId")?.as_str()?.to_string();
    let (_, token) = creds(&c)?;
    Some((waba, token))
}

fn templates(app: &App, product: &str, client_ref: &str) -> Reply {
    let Some((waba, token)) = waba_creds(app, product, client_ref) else {
        return not_connected();
    };
    let r = app.meta.list_templates(&waba, &token);
    if !r.ok {
        return graph_reply(&r, "templates", None);
    }
    let rows: Vec<Value> = r
        .json
        .get("data")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|t| {
                    json!({
                        "name": t.get("name"), "language": t.get("language"),
                        "status": t.get("status"), "category": t.get("category"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    reply(200, json!({ "ok": true, "templates": rows }))
}

fn create_template(app: &App, product: &str, client_ref: &str, v: &Value) -> Reply {
    let Some((waba, token)) = waba_creds(app, product, client_ref) else {
        return not_connected();
    };
    for field in ["name", "language", "category"] {
        if v.get(field).and_then(Value::as_str).is_none_or(str::is_empty) {
            return refuse(400, "bad_template", "a template has name, language, category and components");
        }
    }
    if !v.get("components").is_some_and(Value::is_array) {
        return refuse(400, "bad_template", "a template has name, language, category and components");
    }
    let r = app.meta.create_template(&waba, &token, v);
    graph_reply(&r, "template_id", r.json.get("id"))
}

// ---------------------------------------------------------------------------------------
// The client sign-up page (public; the token is the credential).

fn product_label(product: &str) -> String {
    let mut c = product.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// `/api/signup/{token}` and `/api/signup/{token}/complete`.
pub fn signup_api(app: &App, method: &str, path: &str, body: &[u8]) -> Reply {
    let rest = path.trim_start_matches("/api/signup/");
    let (token, action) = rest.split_once('/').unwrap_or((rest, ""));
    let Some(s) = app.clients.signup(token) else {
        return refuse(404, "unknown_link", "This link is not valid. Ask for a new one from the app.");
    };
    if s.expires_at <= clients::now_secs() {
        return refuse(410, "expired", "This link has expired. Ask for a new one from the app.");
    }
    if s.used {
        return refuse(410, "used", "This link was already used. Ask for a new one from the app.");
    }
    match (method, action) {
        ("GET", "") => reply(
            200,
            json!({
                "ok": true,
                "product": product_label(&s.product),
                "label": s.label,
                "expires_at": s.expires_at,
                "mode": app.cfg.mode.as_str(),
                "sdkUrl": app.cfg.sdk_url(),
                "ready": app.cfg.ready(),
                "appId": app.cfg.app_id,
                "configId": app.cfg.config_id,
                "graphVersion": app.cfg.graph_version,
            }),
        ),
        ("POST", "complete") => complete(app, token, &s, body),
        _ => refuse(404, "not_found", "no such sign-up route"),
    }
}

fn complete(app: &App, token: &str, s: &clients::Signup, body: &[u8]) -> Reply {
    if !app.cfg.ready() {
        return refuse(503, "not_ready", "Connect has no Meta app configured");
    }
    let v: Value = serde_json::from_slice(body).unwrap_or_else(|_| json!({}));
    let field = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let Some(code) = field("code") else {
        return refuse(400, "missing_code", "Meta's sign-up did not finish. Try again.");
    };
    let (Some(phone), Some(waba)) = (field("phoneNumberId"), field("wabaId")) else {
        return refuse(
            400,
            "missing_ids",
            "Meta's sign-up did not name the WhatsApp number. Finish every step in Meta's window.",
        );
    };
    // One completion per link, even with two tabs open.
    if !app.clients.take_signup(token) {
        return refuse(410, "used", "This link was already used. Ask for a new one from the app.");
    }
    let exchanged = app.meta.exchange_code(&code, None);
    let business_token = exchanged
        .json
        .get("access_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if !exchanged.ok || business_token.is_empty() {
        app.clients.release_signup(token);
        return reply(
            502,
            json!({
                "ok": false,
                "error": "token_exchange",
                "message": "Meta did not accept the sign-up. Try again.",
                "graph_status": exchanged.status,
            }),
        );
    }
    let sub = app.meta.subscribe_app(&waba, &business_token);
    let pin = match clients::random_pin() {
        Ok(p) => p,
        Err(e) => return refuse(500, "internal", &e),
    };
    let reg = app.meta.register_phone(&phone, &business_token, &pin);
    let st = app.meta.phone_status(&phone, &business_token);
    let mut patch = json!({
        "status": if st.ok { "connected" } else { "token_exchanged" },
        "businessToken": business_token,
        "phoneNumberId": phone,
        "wabaId": waba,
        "businessId": field("businessId"),
        "finishEvent": field("finishEvent"),
        // Server-side only: Meta asks for it to register the number again.
        "registerPin": if reg.ok { json!(pin) } else { Value::Null },
        "registerOk": reg.ok,
        "subscribeOk": sub.ok,
        "connectedAt": clients::now_secs(),
    });
    if st.ok
        && let (Some(dst), Some(src)) = (patch.as_object_mut(), phone_patch(&st.json).as_object()) {
            for (k, val) in src {
                dst.insert(k.clone(), val.clone());
            }
        }
    let saved = app.clients.update(&s.product, &s.client_ref, patch);
    app.clients.push_event(
        &s.product,
        json!({ "kind": "connected", "client_ref": s.client_ref }),
    );
    let view = public_view(&s.client_ref, Some(&saved));
    reply(
        200,
        json!({
            "ok": true,
            "product": product_label(&s.product),
            "connected": view["connected"],
            "verified_name": view["verified_name"],
            "subscribed": sub.ok,
            "registered": reg.ok,
        }),
    )
}

// ---------------------------------------------------------------------------------------
// Webhook relay: Meta → the products whose clients the event is about.

/// Turn one verified webhook payload into product events. Returns how many were queued.
pub fn relay(clients: &Clients, payload: &Value) -> usize {
    let mut n = 0;
    let entries = payload.get("entry").and_then(Value::as_array).cloned().unwrap_or_default();
    for entry in entries {
        let changes = entry.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
        for change in changes {
            let value = change.get("value").cloned().unwrap_or(Value::Null);
            let Some(phone) = value
                .get("metadata")
                .and_then(|m| m.get("phone_number_id"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            let owners = clients.by_phone(phone);
            if owners.is_empty() {
                continue;
            }
            let mut events = Vec::new();
            for st in value.get("statuses").and_then(Value::as_array).into_iter().flatten() {
                events.push(json!({
                    "kind": "status",
                    "message_id": st.get("id"),
                    "status": st.get("status"),
                    "timestamp": st.get("timestamp"),
                    "recipient": st.get("recipient_id"),
                    "error_code": st.get("errors").and_then(|e| e.get(0)).and_then(|e| e.get("code")),
                    "error_title": st.get("errors").and_then(|e| e.get(0)).and_then(|e| e.get("title")),
                }));
            }
            for m in value.get("messages").and_then(Value::as_array).into_iter().flatten() {
                events.push(json!({
                    "kind": "message",
                    "message_id": m.get("id"),
                    "from": m.get("from"),
                    "timestamp": m.get("timestamp"),
                    "type": m.get("type"),
                    "text": m.get("text").and_then(|t| t.get("body")),
                }));
            }
            for (product, client_ref) in &owners {
                for e in &events {
                    let mut e = e.clone();
                    e["client_ref"] = json!(client_ref);
                    clients.push_event(product, e);
                    n += 1;
                }
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_routes_by_phone_number_id_only_to_its_owners() {
        let dir = std::env::temp_dir().join(format!("wadhu-relay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let c = Clients::open(&dir).unwrap();
        c.update("khaynjo", "shop-a", json!({ "phoneNumberId": "pa", "businessToken": "t" }));
        c.update("khaynjo", "shop-b", json!({ "phoneNumberId": "pb", "businessToken": "t" }));
        let payload = json!({ "entry": [{ "changes": [{ "value": {
            "metadata": { "phone_number_id": "pa" },
            "statuses": [{ "id": "wamid.1", "status": "delivered", "recipient_id": "919800000000" }],
            "messages": [{ "id": "wamid.2", "from": "919800000000", "type": "text", "text": { "body": "hi" } }]
        } }] }, { "changes": [{ "value": { "metadata": { "phone_number_id": "nobody" },
            "statuses": [{ "id": "wamid.3", "status": "read" }] } }] }] });
        assert_eq!(relay(&c, &payload), 2);
        let (ev, _) = c.events_after("khaynjo", 0, 50);
        assert_eq!(ev[0]["kind"], "status");
        assert_eq!(ev[0]["client_ref"], "shop-a");
        assert_eq!(ev[0]["status"], "delivered");
        assert_eq!(ev[1]["text"], "hi");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn product_label_capitalises() {
        assert_eq!(product_label("khaynjo"), "Khaynjo");
        assert_eq!(product_label(""), "");
    }
}
