//! Per-client connections for product servers (Khaynjo, Moklanjo, …).
//!
//! A **client** is one business a product sells to (a Khaynjo shop). Each product server
//! names its clients by its own reference (`client_ref`, e.g. a shop id); Connect keeps one
//! Cloud API connection per `(product, client_ref)`, apart from the operator's own
//! `connection.json` (Gotigin's number), which nothing here reads or writes.
//!
//! On disk, under `DATA_DIR`:
//!
//! - `clients/<product>/<sha256(client_ref)>.json` — the connection, with its business token.
//! - `signups/<sha256(token)>.json` — a one-time Embedded Signup link a product asked for.
//!   Only the hash of the token is kept, so the data folder never holds a live link.
//! - `events/<product>.jsonl` + `events/<product>.seq` — what Meta's webhook said about the
//!   product's clients (message statuses, inbound messages), numbered for polling.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// How long a sign-up link works.
pub const SIGNUP_TTL_SECS: u64 = 30 * 60;
/// The most events one poll returns.
pub const MAX_EVENTS_PER_POLL: usize = 200;

#[derive(Clone)]
pub struct Clients {
    inner: Arc<Mutex<PathBuf>>,
}

/// A sign-up link as stored (the token itself is not).
#[derive(Clone, Debug, PartialEq)]
pub struct Signup {
    pub product: String,
    pub client_ref: String,
    pub label: String,
    pub expires_at: u64,
    pub used: bool,
}

impl Clients {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        for sub in ["clients", "signups", "events"] {
            fs::create_dir_all(data_dir.join(sub)).map_err(|e| e.to_string())?;
        }
        Ok(Self {
            inner: Arc::new(Mutex::new(data_dir.to_path_buf())),
        })
    }

    fn lock(&self) -> MutexGuard<'_, PathBuf> {
        match self.inner.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        }
    }

    fn client_path(dir: &Path, product: &str, client_ref: &str) -> PathBuf {
        dir.join("clients").join(product).join(format!("{}.json", sha_hex(client_ref)))
    }

    /// The stored connection of one client (with its token: server-side use only).
    pub fn get(&self, product: &str, client_ref: &str) -> Option<Value> {
        let dir = self.lock();
        read_json(&Self::client_path(&dir, product, client_ref))
    }

    /// Merge `patch` into one client's connection (null values are skipped).
    pub fn update(&self, product: &str, client_ref: &str, patch: Value) -> Value {
        let dir = self.lock();
        let path = Self::client_path(&dir, product, client_ref);
        let mut next = read_json(&path).filter(Value::is_object).unwrap_or_else(|| json!({}));
        if let (Some(dst), Some(src)) = (next.as_object_mut(), patch.as_object()) {
            for (k, v) in src {
                if !v.is_null() {
                    dst.insert(k.clone(), v.clone());
                }
            }
            dst.insert("product".into(), json!(product));
            dst.insert("clientRef".into(), json!(client_ref));
            dst.insert("updatedAt".into(), json!(now_secs()));
        }
        write_json(&path, &next);
        next
    }

    /// Forget a client's connection. `true` when there was one.
    pub fn remove(&self, product: &str, client_ref: &str) -> bool {
        let dir = self.lock();
        fs::remove_file(Self::client_path(&dir, product, client_ref)).is_ok()
    }

    /// Every connected client (any product) whose number is `phone_number_id`.
    pub fn by_phone(&self, phone_number_id: &str) -> Vec<(String, String)> {
        let dir = self.lock();
        let mut out = Vec::new();
        let Ok(products) = fs::read_dir(dir.join("clients")) else {
            return out;
        };
        for product in products.flatten() {
            let Ok(files) = fs::read_dir(product.path()) else {
                continue;
            };
            for f in files.flatten() {
                let Some(v) = read_json(&f.path()) else {
                    continue;
                };
                if v.get("phoneNumberId").and_then(Value::as_str) == Some(phone_number_id)
                    && v.get("businessToken").and_then(Value::as_str).is_some_and(|t| !t.is_empty())
                    && let (Some(p), Some(r)) = (
                        v.get("product").and_then(Value::as_str),
                        v.get("clientRef").and_then(Value::as_str),
                    ) {
                        out.push((p.to_string(), r.to_string()));
                    }
            }
        }
        out.sort();
        out
    }

    /// A new one-time sign-up link for a client. Returns the token (shown once).
    pub fn new_signup(&self, product: &str, client_ref: &str, label: &str) -> Result<(String, u64), String> {
        let token = random_hex(32)?;
        let expires_at = now_secs() + SIGNUP_TTL_SECS;
        let dir = self.lock();
        write_json(
            &dir.join("signups").join(format!("{}.json", sha_hex(&token))),
            &json!({
                "product": product,
                "clientRef": client_ref,
                "label": label,
                "expiresAt": expires_at,
                "used": false,
            }),
        );
        Ok((token, expires_at))
    }

    /// The sign-up a token names, if it exists (used or expired ones too: the caller decides).
    pub fn signup(&self, token: &str) -> Option<Signup> {
        if !is_token_shape(token) {
            return None;
        }
        let dir = self.lock();
        let v = read_json(&dir.join("signups").join(format!("{}.json", sha_hex(token))))?;
        Some(Signup {
            product: v.get("product")?.as_str()?.to_string(),
            client_ref: v.get("clientRef")?.as_str()?.to_string(),
            label: v.get("label").and_then(Value::as_str).unwrap_or("").to_string(),
            expires_at: v.get("expiresAt")?.as_u64()?,
            used: v.get("used").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    /// Mark a sign-up used, once: `false` when it was already used (a second tab or a replay).
    pub fn take_signup(&self, token: &str) -> bool {
        if !is_token_shape(token) {
            return false;
        }
        let dir = self.lock();
        let path = dir.join("signups").join(format!("{}.json", sha_hex(token)));
        let Some(mut v) = read_json(&path) else {
            return false;
        };
        if v.get("used").and_then(Value::as_bool).unwrap_or(false) {
            return false;
        }
        if let Some(o) = v.as_object_mut() {
            o.insert("used".into(), json!(true));
            o.insert("usedAt".into(), json!(now_secs()));
        }
        write_json(&path, &v);
        true
    }

    /// Give a used sign-up back (the Meta exchange failed before anything was stored), so
    /// the person can try again from the same link while it lasts.
    pub fn release_signup(&self, token: &str) {
        if !is_token_shape(token) {
            return;
        }
        let dir = self.lock();
        let path = dir.join("signups").join(format!("{}.json", sha_hex(token)));
        if let Some(mut v) = read_json(&path) {
            if let Some(o) = v.as_object_mut() {
                o.insert("used".into(), json!(false));
            }
            write_json(&path, &v);
        }
    }

    /// Append one event for a product; returns its sequence number (1, 2, …).
    pub fn push_event(&self, product: &str, mut event: Value) -> u64 {
        let dir = self.lock();
        let seq_path = dir.join("events").join(format!("{product}.seq"));
        let seq = fs::read_to_string(&seq_path)
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0)
            + 1;
        if let Some(o) = event.as_object_mut() {
            o.insert("seq".into(), json!(seq));
            o.insert("at".into(), json!(now_secs()));
        }
        let line = serde_json::to_string(&event).unwrap_or_else(|_| "{}".into());
        let log = dir.join("events").join(format!("{product}.jsonl"));
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log) {
            let _ = writeln!(f, "{line}");
        }
        let _ = fs::write(&seq_path, seq.to_string());
        seq
    }

    /// A product's events after `after`, at most `limit`, oldest first; and the last seq.
    pub fn events_after(&self, product: &str, after: u64, limit: usize) -> (Vec<Value>, u64) {
        let dir = self.lock();
        let last = fs::read_to_string(dir.join("events").join(format!("{product}.seq")))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let Ok(raw) = fs::read_to_string(dir.join("events").join(format!("{product}.jsonl"))) else {
            return (Vec::new(), last);
        };
        let out = raw
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v.get("seq").and_then(Value::as_u64).is_some_and(|s| s > after))
            .take(limit.clamp(1, MAX_EVENTS_PER_POLL))
            .collect();
        (out, last)
    }
}

/// A client reference a product may use: 1–128 of `A-Z a-z 0-9 . _ : -`.
pub fn valid_client_ref(r: &str) -> bool {
    !r.is_empty()
        && r.len() <= 128
        && r.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

fn is_token_shape(t: &str) -> bool {
    t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn sha_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// `n` random bytes as hex, from the operating system.
pub fn random_hex(n: usize) -> Result<String, String> {
    let mut buf = vec![0u8; n];
    getrandom::getrandom(&mut buf).map_err(|e| format!("random: {e}"))?;
    Ok(hex::encode(buf))
}

/// A random six-digit number (the phone's two-step PIN at registration).
pub fn random_pin() -> Result<String, String> {
    let mut buf = [0u8; 4];
    getrandom::getrandom(&mut buf).map_err(|e| format!("random: {e}"))?;
    Ok(format!("{:06}", 100_000 + u32::from_le_bytes(buf) % 900_000))
}

/// Equal strings, compared in time that does not depend on where they differ.
pub fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (Sha256::digest(a.as_bytes()), Sha256::digest(b.as_bytes()));
    a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

/// Write through a temp file and rename, so a reader never sees half a file.
fn write_json(path: &Path, v: &Value) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(v).unwrap_or_else(|_| "{}".into());
    if fs::write(&tmp, text).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> (Clients, PathBuf) {
        let dir = std::env::temp_dir().join(format!("wadhu-clients-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        (Clients::open(&dir).unwrap(), dir)
    }

    #[test]
    fn clients_of_two_products_never_share_a_slot() {
        let (c, dir) = fresh("slots");
        c.update("khaynjo", "shop-a", json!({ "phoneNumberId": "p1", "businessToken": "t1" }));
        c.update("moklanjo", "shop-a", json!({ "phoneNumberId": "p2", "businessToken": "t2" }));
        assert_eq!(c.get("khaynjo", "shop-a").unwrap()["businessToken"], "t1");
        assert_eq!(c.get("moklanjo", "shop-a").unwrap()["businessToken"], "t2");
        assert!(c.get("khaynjo", "shop-b").is_none());
        assert_eq!(c.by_phone("p1"), vec![("khaynjo".to_string(), "shop-a".to_string())]);
        // The operator's own connection is a different file: untouched.
        assert!(!dir.join("connection.json").exists());
        assert!(c.remove("khaynjo", "shop-a"));
        assert!(c.by_phone("p1").is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_signup_link_works_once_and_only_its_hash_is_stored() {
        let (c, dir) = fresh("signup");
        let (token, exp) = c.new_signup("khaynjo", "shop-a", "Rani Stores").unwrap();
        assert_eq!(token.len(), 64);
        assert!(exp > now_secs());
        let raw: String = fs::read_dir(dir.join("signups"))
            .unwrap()
            .flatten()
            .map(|e| fs::read_to_string(e.path()).unwrap())
            .collect();
        assert!(!raw.contains(&token), "the live token is never on disk");
        let s = c.signup(&token).unwrap();
        assert_eq!((s.product.as_str(), s.client_ref.as_str(), s.used), ("khaynjo", "shop-a", false));
        assert!(c.take_signup(&token));
        assert!(!c.take_signup(&token), "second use refused");
        c.release_signup(&token);
        assert!(c.take_signup(&token), "released after a failed exchange");
        assert!(c.signup("not-a-token").is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn events_are_numbered_per_product_and_paged() {
        let (c, dir) = fresh("events");
        for i in 0..5 {
            c.push_event("khaynjo", json!({ "n": i }));
        }
        c.push_event("moklanjo", json!({ "n": 99 }));
        let (page, last) = c.events_after("khaynjo", 2, 2);
        assert_eq!(last, 5);
        assert_eq!(page.iter().map(|e| e["seq"].as_u64().unwrap()).collect::<Vec<_>>(), vec![3, 4]);
        let (m, mlast) = c.events_after("moklanjo", 0, 50);
        assert_eq!((m.len(), mlast), (1, 1));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn helpers() {
        assert!(valid_client_ref("0b7c6a1e-3c1f-4c55-9a51-111111111111"));
        assert!(!valid_client_ref("../x") && !valid_client_ref("") && !valid_client_ref("a b"));
        assert!(ct_eq("abc", "abc") && !ct_eq("abc", "abd") && !ct_eq("abc", "abcd"));
        let pin = random_pin().unwrap();
        assert!(pin.len() == 6 && pin.bytes().all(|b| b.is_ascii_digit()));
        assert_ne!(random_hex(16).unwrap(), random_hex(16).unwrap());
    }
}
