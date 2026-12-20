//! Config for Wadhu Connect, per build mode. Secrets never go to the browser.
//!
//! Dev = local, release = production (docs/DEV.md § Dev = local, release = production).
//! The mode is baked into the binary by `build.rs` (`identity::ENV`):
//!
//! - **development** (`cargo wadhu-connect-dev`, `cargo test`) reads only
//!   `.env.development` (fake Meta values; the dev shim creates it from the committed
//!   `.env.development.example`), never `.env`. Its Graph base must be a local fake Graph
//!   (`META_GRAPH_BASE`) and its `PUBLIC_ORIGIN` a loopback or private-network origin.
//! - **production** (the Dockerfile builds with `WADHU_ENV=production`) reads the process env
//!   (Cloud Run) plus `.env` when one is present, as before. It talks only to Meta's Graph host
//!   and refuses a loopback/private `PUBLIC_ORIGIN`, a missing or placeholder verify token and
//!   the fake development values.
//!
//! In both modes the process env wins over the file. A config that breaks a rule is refused:
//! the server does not start.
//!
//! This file is one of the dev/prod switch files `scripts/check-dev-endpoints.sh` allows to
//! name Meta's production hosts.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use crate::identity;

/// Meta's Graph API — the only Graph base a production build accepts.
pub const PRODUCTION_GRAPH_BASE: &str = "https://graph.facebook.com";
/// Meta's JS SDK (Embedded Signup popup). The onboard page loads it in production only.
pub const PRODUCTION_SDK_URL: &str = "https://connect.facebook.net/en_US/sdk.js";
/// The development stand-in for Meta's SDK (`dev/fb-sdk-stub.js`), served by development
/// builds only.
pub const DEV_SDK_PATH: &str = "/dev/fb-sdk-stub.js";
/// Gotigin Page for the App Review engagement precheck. Production default only.
const PRODUCTION_PAGE_ID: &str = "1233972929807232";
/// The verify token `.env.example` ships with. Production refuses it.
pub const PLACEHOLDER_VERIFY_TOKEN: &str = "wadhu_connect_verify_change_me";

/// The fake values in `.env.development.example` (a test keeps them in step).
/// Production refuses every one of them.
pub const FAKE_APP_ID: &str = "wadhu-dev-fake-app-id";
pub const FAKE_APP_SECRET: &str = "wadhu-dev-fake-app-secret";
pub const FAKE_CONFIG_ID: &str = "wadhu-dev-fake-config-id";
pub const FAKE_VERIFY_TOKEN: &str = "wadhu-dev-fake-verify-token";
/// Every token the fake Graph issues starts with this.
pub const FAKE_TOKEN_PREFIX: &str = "dev-fake-";
/// The development product key in `.env.development.example` (`CONNECT_PRODUCT_KEYS`).
/// Production refuses any key that holds `dev-fake`.
pub const FAKE_PRODUCT_KEY: &str = "wadhu-dev-fake-product-key-khaynjo";
/// A production product key is at least this long (a random secret, not a word).
pub const MIN_PRODUCT_KEY_LEN: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Development,
    Production,
}

impl Mode {
    /// The mode baked into this binary by `build.rs` (`WADHU_ENV`).
    pub fn of_build() -> Self {
        if identity::is_development() {
            Mode::Development
        } else {
            Mode::Production
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Development => "development",
            Mode::Production => "production",
        }
    }

    /// The only env file this mode reads, relative to the app folder.
    pub fn env_file(self) -> &'static str {
        match self {
            Mode::Development => ".env.development",
            Mode::Production => ".env",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    pub app_id: String,
    pub app_secret: String,
    pub config_id: String,
    /// `https://graph.facebook.com` in production; the local fake Graph in development.
    pub graph_base: String,
    pub graph_version: String,
    pub verify_token: String,
    pub public_origin: String,
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub public_dir: PathBuf,
    /// App folder: the env file and (development) `dev/` assets live here.
    pub app_root: PathBuf,
    /// Optional Page id for `pages_read_engagement` precheck (Gotigin Page in production).
    pub page_id: String,
    /// Product servers allowed to use the client API (`/v1/clients/…`, `/v1/events`):
    /// `(product, key)` from `CONNECT_PRODUCT_KEYS=khaynjo=<key>,moklanjo=<key>`.
    pub product_keys: Vec<(String, String)>,
}

impl Config {
    /// This build's config: the process env, then this mode's env file under `app_root`.
    /// `Err` lists every rule the config breaks; the server must not start then.
    pub fn from_env(app_root: &Path) -> Result<Self, Vec<String>> {
        Self::load(Mode::of_build(), app_root, &|k| env::var(k).ok())
    }

    /// [`Config::from_env`] with the mode and the process env passed in (tests).
    pub fn load(
        mode: Mode,
        app_root: &Path,
        process_env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Self, Vec<String>> {
        let file = read_env_file(&app_root.join(mode.env_file()));
        let get = |k: &str| process_env(k).or_else(|| file.get(k).cloned());
        let cfg = Self::resolve(mode, app_root, &get);
        let mut problems = cfg.problems();
        if let Some(runtime) = process_env("WADHU_ENV").filter(|v| !v.trim().is_empty())
            && runtime.trim() != mode.as_str() {
                problems.push(format!(
                    "this binary was built for {} but WADHU_ENV={} at run time; rebuild with \
                     WADHU_ENV={}",
                    mode.as_str(),
                    runtime.trim(),
                    runtime.trim()
                ));
            }
        if problems.is_empty() {
            Ok(cfg)
        } else {
            Err(problems)
        }
    }

    fn resolve(mode: Mode, app_root: &Path, get: &dyn Fn(&str) -> Option<String>) -> Self {
        let data_dir = get("DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| app_root.join("data"));
        let public_dir = get("PUBLIC_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| app_root.join("public"));
        let port = get("PORT")
            .and_then(|p| p.trim().parse().ok())
            .unwrap_or(3847);
        let host = get("HOST").unwrap_or_else(|| "127.0.0.1".into());
        let public_origin = get("PUBLIC_ORIGIN").unwrap_or_else(|| default_origin(&host, port));
        let graph_base = match mode {
            Mode::Production => get("META_GRAPH_BASE").unwrap_or_else(|| PRODUCTION_GRAPH_BASE.into()),
            // No default: a development build must be pointed at a fake Graph explicitly.
            Mode::Development => get("META_GRAPH_BASE").unwrap_or_default(),
        };
        let page_id = match mode {
            Mode::Production => get("META_PAGE_ID").unwrap_or_else(|| PRODUCTION_PAGE_ID.into()),
            Mode::Development => get("META_PAGE_ID").unwrap_or_default(),
        };

        Self {
            mode,
            app_id: get("META_APP_ID").unwrap_or_default(),
            app_secret: get("META_APP_SECRET").unwrap_or_default(),
            config_id: get("META_CONFIG_ID").unwrap_or_default(),
            graph_base: graph_base.trim().trim_end_matches('/').to_string(),
            graph_version: get("META_GRAPH_VERSION").unwrap_or_else(|| "v27.0".into()),
            verify_token: get("WEBHOOK_VERIFY_TOKEN")
                .unwrap_or_else(|| PLACEHOLDER_VERIFY_TOKEN.into()),
            public_origin,
            host,
            port,
            data_dir,
            public_dir,
            app_root: app_root.to_path_buf(),
            page_id,
            product_keys: parse_product_keys(&get("CONNECT_PRODUCT_KEYS").unwrap_or_default()),
        }
    }

    /// Every dev/prod rule this config breaks (empty = may start). Values of secrets are
    /// never quoted.
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        match self.mode {
            Mode::Production => {
                if self.graph_base != PRODUCTION_GRAPH_BASE {
                    p.push(format!(
                        "META_GRAPH_BASE must be {PRODUCTION_GRAPH_BASE} in a production build \
                         (got {:?}); a fake or local Graph is for development builds only",
                        self.graph_base
                    ));
                }
                let public = url_host(&self.public_origin)
                    .is_some_and(|h| !is_local_host(&h) && !is_unspecified(&h));
                if !public {
                    p.push(format!(
                        "PUBLIC_ORIGIN must be the public origin in a production build, not a \
                         loopback or private-network address (got {:?})",
                        self.public_origin
                    ));
                }
                let token = self.verify_token.trim();
                if token.is_empty() || token == PLACEHOLDER_VERIFY_TOKEN || token == FAKE_VERIFY_TOKEN {
                    p.push(
                        "WEBHOOK_VERIFY_TOKEN is missing, the .env.example placeholder or the \
                         development fake: set the real token (Secret Manager / .env)"
                            .into(),
                    );
                }
                if self.app_id == FAKE_APP_ID {
                    p.push("META_APP_ID is the development fake app id".into());
                }
                if self.app_secret == FAKE_APP_SECRET {
                    p.push("META_APP_SECRET is the development fake secret".into());
                }
                if self.config_id == FAKE_CONFIG_ID {
                    p.push("META_CONFIG_ID is the development fake config id".into());
                }
                for (product, key) in &self.product_keys {
                    if key == FAKE_PRODUCT_KEY || key.contains("dev-fake") || key.len() < MIN_PRODUCT_KEY_LEN {
                        p.push(format!(
                            "CONNECT_PRODUCT_KEYS: the key for {product:?} is the development \
                             fake or shorter than {MIN_PRODUCT_KEY_LEN} characters"
                        ));
                    }
                }
            }
            Mode::Development => {
                if self.graph_base.is_empty() {
                    p.push(format!(
                        "META_GRAPH_BASE is required in a development build: the local fake \
                         Graph, e.g. http://127.0.0.1:<port> (cargo wadhu-connect-dev creates \
                         {} from .env.development.example)",
                        Mode::Development.env_file()
                    ));
                } else {
                    match url_host(&self.graph_base) {
                        Some(h) if is_meta_host(&h) => p.push(format!(
                            "a development build never calls Meta's Graph ({:?}); point \
                             META_GRAPH_BASE at the local fake Graph",
                            self.graph_base
                        )),
                        Some(h) if is_local_host(&h) => {}
                        _ => p.push(format!(
                            "META_GRAPH_BASE must be a local fake Graph in a development build \
                             (got {:?})",
                            self.graph_base
                        )),
                    }
                }
                if !url_host(&self.public_origin).is_some_and(|h| is_local_host(&h)) {
                    p.push(format!(
                        "PUBLIC_ORIGIN must be a loopback or private-network origin in a \
                         development build (got {:?})",
                        self.public_origin
                    ));
                }
            }
        }
        p
    }

    /// The SDK the onboard page loads: Meta's in production, the local stub in development.
    pub fn sdk_url(&self) -> &'static str {
        match self.mode {
            Mode::Production => PRODUCTION_SDK_URL,
            Mode::Development => DEV_SDK_PATH,
        }
    }

    /// The env file this build reads (it may be absent; the process env wins).
    pub fn env_file_path(&self) -> PathBuf {
        self.app_root.join(self.mode.env_file())
    }

    pub fn ready(&self) -> bool {
        !self.app_id.is_empty() && !self.app_secret.is_empty() && !self.config_id.is_empty()
    }

    pub fn missing(&self) -> Vec<&'static str> {
        let mut m = Vec::new();
        if self.app_id.is_empty() {
            m.push("META_APP_ID");
        }
        if self.app_secret.is_empty() {
            m.push("META_APP_SECRET");
        }
        if self.config_id.is_empty() {
            m.push("META_CONFIG_ID");
        }
        m
    }
}

/// `product=key` pairs, comma separated. A product name is lower-case letters, digits and
/// `-`; a pair that is not of that shape, or repeats a product, is dropped (and so refused).
pub fn parse_product_keys(raw: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for pair in raw.split(',') {
        let Some((product, key)) = pair.trim().split_once('=') else {
            continue;
        };
        let (product, key) = (product.trim(), key.trim());
        let ok_name = !product.is_empty()
            && product.len() <= 32
            && product
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !ok_name || key.is_empty() || out.iter().any(|(p, _)| p == product) {
            continue;
        }
        out.push((product.to_string(), key.to_string()));
    }
    out
}

/// `http://<host>:<port>`; an any-address host (`0.0.0.0`, `::`) becomes 127.0.0.1.
fn default_origin(host: &str, port: u16) -> String {
    match host.trim().parse::<IpAddr>() {
        Ok(ip) if ip.is_unspecified() => format!("http://127.0.0.1:{port}"),
        Ok(IpAddr::V6(v6)) => format!("http://[{v6}]:{port}"),
        _ => format!("http://{}:{port}", host.trim()),
    }
}

/// Host of an `http(s)://host[:port][/…]` URL: lower case, IPv6 without brackets.
/// `None` when the URL is not of that shape (refused by both modes' rules).
pub fn url_host(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        let end = bracketed.find(']')?;
        let after = &bracketed[end + 1..];
        if !after.is_empty() && after.strip_prefix(':')?.parse::<u16>().is_err() {
            return None;
        }
        &bracketed[..end]
    } else {
        match authority.split_once(':') {
            Some((h, port)) => {
                port.parse::<u16>().ok()?;
                h
            }
            None => authority,
        }
    };
    if host.is_empty() {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

/// Loopback or private-network host — the same rule as `isLocalHost` in
/// `sites/_shared/client/dev-mode.js` (localhost, *.localhost, 127/8, ::1, 10/8, 172.16/12,
/// 192.168/16).
pub fn is_local_host(host: &str) -> bool {
    let h = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if h == "localhost" || h.ends_with(".localhost") {
        return true;
    }
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.is_loopback() || v4.is_private(),
        Ok(IpAddr::V6(v6)) => v6.is_loopback(),
        Err(_) => false,
    }
}

fn is_unspecified(host: &str) -> bool {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_unspecified())
}

/// Meta's hosts (facebook.com / facebook.net and their subdomains).
fn is_meta_host(host: &str) -> bool {
    ["facebook.com", "facebook.net"]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// `KEY=VALUE` lines (comments, blanks skipped; one pair of matching quotes stripped).
/// A missing file is an empty map.
fn read_env_file(path: &Path) -> HashMap<String, String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    parse_env(&raw)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Values a real production deploy has (none of them real).
    const PROD_OK: &[(&str, &str)] = &[
        ("META_APP_ID", "1234567890"),
        ("META_APP_SECRET", "prod-secret-for-tests"),
        ("META_CONFIG_ID", "9876543210"),
        ("WEBHOOK_VERIFY_TOKEN", "a-real-verify-token"),
        ("PUBLIC_ORIGIN", "https://connect.example.com"),
        ("HOST", "0.0.0.0"),
        ("PORT", "8080"),
    ];

    /// A development config with a fake Graph on a test port.
    const DEV_OK: &[(&str, &str)] = &[
        ("META_APP_ID", FAKE_APP_ID),
        ("META_APP_SECRET", FAKE_APP_SECRET),
        ("META_CONFIG_ID", FAKE_CONFIG_ID),
        ("WEBHOOK_VERIFY_TOKEN", FAKE_VERIFY_TOKEN),
        ("META_GRAPH_BASE", "http://127.0.0.1:4999"),
        ("PUBLIC_ORIGIN", "http://127.0.0.1:4998"),
    ];

    fn no_root() -> &'static Path {
        Path::new("/nonexistent/wadhu-connect-config-test")
    }

    /// `base` with `overrides` applied; a value of `None` removes the key.
    fn load(
        mode: Mode,
        base: &[(&str, &str)],
        overrides: &[(&str, Option<&str>)],
    ) -> Result<Config, Vec<String>> {
        let mut map: HashMap<String, String> = base
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        for (k, v) in overrides {
            match v {
                Some(v) => map.insert(k.to_string(), v.to_string()),
                None => map.remove(*k),
            };
        }
        Config::load(mode, no_root(), &|k| map.get(k).cloned())
    }

    fn err_mentions(r: Result<Config, Vec<String>>, needle: &str) -> bool {
        match r {
            Ok(_) => false,
            Err(problems) => problems.iter().any(|p| p.contains(needle)),
        }
    }

    #[test]
    fn production_accepts_a_real_deploy_and_talks_to_meta() {
        let cfg = load(Mode::Production, PROD_OK, &[]).expect("production config");
        assert_eq!(cfg.graph_base, PRODUCTION_GRAPH_BASE);
        assert_eq!(cfg.sdk_url(), PRODUCTION_SDK_URL);
        assert_eq!(cfg.public_origin, "https://connect.example.com");
    }

    #[test]
    fn production_refuses_any_other_graph_base() {
        for base in [
            "http://127.0.0.1:4999",
            "http://localhost:4999",
            "https://graph.example.com",
            "http://graph.facebook.com",
        ] {
            let r = load(Mode::Production, PROD_OK, &[("META_GRAPH_BASE", Some(base))]);
            assert!(err_mentions(r, "META_GRAPH_BASE"), "{base} must be refused");
        }
        // The exact production base (trailing slash or not) is fine.
        for base in ["https://graph.facebook.com", "https://graph.facebook.com/"] {
            let cfg = load(Mode::Production, PROD_OK, &[("META_GRAPH_BASE", Some(base))])
                .unwrap_or_else(|e| panic!("{base}: {e:?}"));
            assert_eq!(cfg.graph_base, PRODUCTION_GRAPH_BASE);
        }
    }

    #[test]
    fn production_refuses_a_loopback_or_private_public_origin() {
        for origin in [
            "http://127.0.0.1:8080",
            "http://localhost:8080",
            "http://app.localhost",
            "http://10.1.2.3:8080",
            "http://172.16.0.5",
            "http://172.31.255.1",
            "http://192.168.1.20:8080",
            "http://[::1]:8080",
            "http://0.0.0.0:8080",
            "not a url",
            "",
        ] {
            let r = load(Mode::Production, PROD_OK, &[("PUBLIC_ORIGIN", Some(origin))]);
            assert!(err_mentions(r, "PUBLIC_ORIGIN"), "{origin:?} must be refused");
        }
        // Unset: the HOST/PORT fallback (0.0.0.0 → 127.0.0.1) is local, so refused too.
        let r = load(Mode::Production, PROD_OK, &[("PUBLIC_ORIGIN", None)]);
        assert!(err_mentions(r, "PUBLIC_ORIGIN"));
        // 172.32/12 is outside the private range.
        assert!(load(Mode::Production, PROD_OK, &[("PUBLIC_ORIGIN", Some("http://172.32.0.1"))]).is_ok());
    }

    #[test]
    fn production_refuses_the_placeholder_or_a_missing_verify_token() {
        for token in [Some(PLACEHOLDER_VERIFY_TOKEN), Some(FAKE_VERIFY_TOKEN), Some(""), Some("  "), None] {
            let r = load(Mode::Production, PROD_OK, &[("WEBHOOK_VERIFY_TOKEN", token)]);
            assert!(err_mentions(r, "WEBHOOK_VERIFY_TOKEN"), "{token:?} must be refused");
        }
    }

    #[test]
    fn production_refuses_the_fake_development_values() {
        let r = load(Mode::Production, PROD_OK, &[("META_APP_ID", Some(FAKE_APP_ID))]);
        assert!(err_mentions(r, "META_APP_ID"));
        let r = load(Mode::Production, PROD_OK, &[("META_APP_SECRET", Some(FAKE_APP_SECRET))]);
        assert!(err_mentions(r, "META_APP_SECRET"));
        let r = load(Mode::Production, PROD_OK, &[("META_CONFIG_ID", Some(FAKE_CONFIG_ID))]);
        assert!(err_mentions(r, "META_CONFIG_ID"));
        // The whole development example is refused by a production build.
        let example = parse_env(include_str!("../.env.development.example"));
        let r = Config::load(Mode::Production, no_root(), &|k| example.get(k).cloned());
        let problems = r.expect_err("dev example must not start a production build");
        for key in ["META_GRAPH_BASE", "PUBLIC_ORIGIN", "WEBHOOK_VERIFY_TOKEN", "META_APP_ID"] {
            assert!(problems.iter().any(|p| p.contains(key)), "{key}: {problems:?}");
        }
    }

    #[test]
    fn production_problems_never_quote_secrets() {
        let r = load(
            Mode::Production,
            PROD_OK,
            &[
                ("META_APP_SECRET", Some(FAKE_APP_SECRET)),
                ("WEBHOOK_VERIFY_TOKEN", Some(PLACEHOLDER_VERIFY_TOKEN)),
            ],
        );
        let problems = r.expect_err("refused");
        for p in &problems {
            assert!(!p.contains(FAKE_APP_SECRET) && !p.contains(PLACEHOLDER_VERIFY_TOKEN), "{p}");
        }
    }

    #[test]
    fn page_id_default_applies_only_in_production() {
        let prod = load(Mode::Production, PROD_OK, &[]).unwrap();
        assert_eq!(prod.page_id, PRODUCTION_PAGE_ID);
        let dev = load(Mode::Development, DEV_OK, &[]).unwrap();
        assert_eq!(dev.page_id, "");
        let dev = load(Mode::Development, DEV_OK, &[("META_PAGE_ID", Some("dev-page-1"))]).unwrap();
        assert_eq!(dev.page_id, "dev-page-1");
    }

    #[test]
    fn development_accepts_a_local_fake_graph_and_loads_the_stub_sdk() {
        let cfg = load(Mode::Development, DEV_OK, &[]).expect("development config");
        assert_eq!(cfg.graph_base, "http://127.0.0.1:4999");
        assert_eq!(cfg.sdk_url(), DEV_SDK_PATH);
        // A LAN fake Graph and a LAN origin are local too.
        let cfg = load(
            Mode::Development,
            DEV_OK,
            &[
                ("META_GRAPH_BASE", Some("http://192.168.1.20:4999/")),
                ("PUBLIC_ORIGIN", Some("http://192.168.1.20:4998")),
            ],
        )
        .expect("LAN development config");
        assert_eq!(cfg.graph_base, "http://192.168.1.20:4999");
    }

    #[test]
    fn development_refuses_meta_graph_and_any_non_local_graph() {
        for base in [
            PRODUCTION_GRAPH_BASE,
            "https://graph.facebook.com/",
            "https://graph.beta.facebook.com",
            "https://facebook.com",
            "https://graph.example.com",
            "ftp://127.0.0.1",
        ] {
            let r = load(Mode::Development, DEV_OK, &[("META_GRAPH_BASE", Some(base))]);
            assert!(err_mentions(r, "META_GRAPH_BASE"), "{base} must be refused");
        }
        // No default: unset is refused, never silently Meta.
        let r = load(Mode::Development, DEV_OK, &[("META_GRAPH_BASE", None)]);
        assert!(err_mentions(r, "META_GRAPH_BASE is required"));
    }

    #[test]
    fn development_refuses_a_non_local_public_origin() {
        for origin in ["https://connect.example.com", "http://8.8.8.8:4998", "http://0.0.0.0:4998", ""] {
            let r = load(Mode::Development, DEV_OK, &[("PUBLIC_ORIGIN", Some(origin))]);
            assert!(err_mentions(r, "PUBLIC_ORIGIN"), "{origin:?} must be refused");
        }
        // Unset with HOST=0.0.0.0 (LAN testing) falls back to the loopback origin.
        let cfg = load(
            Mode::Development,
            DEV_OK,
            &[("PUBLIC_ORIGIN", None), ("HOST", Some("0.0.0.0")), ("PORT", Some("4998"))],
        )
        .expect("fallback origin");
        assert_eq!(cfg.public_origin, "http://127.0.0.1:4998");
    }

    #[test]
    fn a_binary_refuses_to_run_as_the_other_mode() {
        let r = load(Mode::Development, DEV_OK, &[("WADHU_ENV", Some("production"))]);
        assert!(err_mentions(r, "built for development"));
        let r = load(Mode::Production, PROD_OK, &[("WADHU_ENV", Some("development"))]);
        assert!(err_mentions(r, "built for production"));
        assert!(load(Mode::Production, PROD_OK, &[("WADHU_ENV", Some("production"))]).is_ok());
    }

    #[test]
    fn development_reads_only_env_development_never_env() {
        let dir = std::env::temp_dir().join(format!(
            "wadhu-connect-config-files-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(".env"),
            "META_APP_ID=prod-app\nMETA_APP_SECRET=prod-secret\nMETA_CONFIG_ID=prod-config\n\
             WEBHOOK_VERIFY_TOKEN=prod-token\nPUBLIC_ORIGIN=https://connect.example.com\n",
        )
        .unwrap();
        fs::write(dir.join(".env.development"), include_str!("../.env.development.example")).unwrap();
        let none = |_: &str| None;

        let example = parse_env(include_str!("../.env.development.example"));
        let dev = Config::load(Mode::Development, &dir, &none).expect("dev config from file");
        assert_eq!(dev.app_id, FAKE_APP_ID);
        assert_eq!(dev.app_secret, FAKE_APP_SECRET);
        assert_eq!(dev.public_origin, example["PUBLIC_ORIGIN"]);
        assert_ne!(dev.public_origin, "https://connect.example.com");
        assert_eq!(dev.env_file_path(), dir.join(".env.development"));

        // Production reads .env (as before) and never .env.development.
        let prod = Config::load(Mode::Production, &dir, &none).expect("prod config from .env");
        assert_eq!(prod.app_id, "prod-app");
        assert_eq!(prod.graph_base, PRODUCTION_GRAPH_BASE);

        // Without .env.development a development build has no Graph base and refuses to start.
        fs::remove_file(dir.join(".env.development")).unwrap();
        let r = Config::load(Mode::Development, &dir, &none);
        assert!(err_mentions(r, "META_GRAPH_BASE is required"));

        // The process env wins over the file.
        let env = |k: &str| (k == "META_APP_ID").then(|| "from-process-env".to_string());
        let prod = Config::load(Mode::Production, &dir, &env).unwrap();
        assert_eq!(prod.app_id, "from-process-env");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dev_example_matches_the_fake_constants_and_is_a_valid_dev_config() {
        let example = parse_env(include_str!("../.env.development.example"));
        assert_eq!(example["META_APP_ID"], FAKE_APP_ID);
        assert_eq!(example["META_APP_SECRET"], FAKE_APP_SECRET);
        assert_eq!(example["META_CONFIG_ID"], FAKE_CONFIG_ID);
        assert_eq!(example["WEBHOOK_VERIFY_TOKEN"], FAKE_VERIFY_TOKEN);
        assert_eq!(example["CONNECT_PRODUCT_KEYS"], format!("khaynjo={FAKE_PRODUCT_KEY}"));
        let cfg = Config::load(Mode::Development, no_root(), &|k| example.get(k).cloned())
            .expect("the committed example is a valid development config");
        assert!(cfg.ready());
        assert!(url_host(&cfg.graph_base).is_some_and(|h| is_local_host(&h)));
    }

    #[test]
    fn local_host_rule_matches_dev_mode_js() {
        for h in [
            "localhost", "LOCALHOST", "app.localhost", "127.0.0.1", "127.8.9.10", "::1", "[::1]",
            "10.0.0.1", "10.255.255.254", "172.16.0.1", "172.31.255.255", "192.168.0.1",
        ] {
            assert!(is_local_host(h), "{h} is local");
        }
        for h in [
            "example.com", "8.8.8.8", "172.15.0.1", "172.32.0.1", "192.169.0.1", "11.0.0.1",
            "0.0.0.0", "::", "fe80::1", "localhost.example.com", "",
        ] {
            assert!(!is_local_host(h), "{h} is not local");
        }
    }

    #[test]
    fn product_keys_parse_and_production_refuses_weak_ones() {
        assert_eq!(
            parse_product_keys(" khaynjo = abc , bad name=x, moklanjo=def,khaynjo=dup, =z, q="),
            vec![("khaynjo".to_string(), "abc".to_string()), ("moklanjo".to_string(), "def".to_string())]
        );
        let strong = "k".repeat(MIN_PRODUCT_KEY_LEN);
        let good = format!("khaynjo={strong}");
        let cfg = load(Mode::Production, PROD_OK, &[("CONNECT_PRODUCT_KEYS", Some(&good))])
            .expect("a strong key is accepted");
        assert_eq!(cfg.product_keys.len(), 1);
        for weak in [format!("khaynjo={FAKE_PRODUCT_KEY}"), "khaynjo=short".to_string()] {
            let r = load(Mode::Production, PROD_OK, &[("CONNECT_PRODUCT_KEYS", Some(&weak))]);
            assert!(err_mentions(r, "CONNECT_PRODUCT_KEYS"), "{weak}");
        }
    }

    #[test]
    fn url_host_parses_origins() {
        assert_eq!(url_host("https://Example.com/x?y#z").as_deref(), Some("example.com"));
        assert_eq!(url_host("http://127.0.0.1:4999").as_deref(), Some("127.0.0.1"));
        assert_eq!(url_host("http://[::1]:4999/").as_deref(), Some("::1"));
        assert_eq!(url_host("http://host:notaport"), None);
        assert_eq!(url_host("http://user@host"), None);
        assert_eq!(url_host("ws://host"), None);
        assert_eq!(url_host("http://"), None);
    }
}
