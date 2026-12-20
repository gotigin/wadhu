//! Wadhu Connect — WhatsApp Cloud API Tech Provider bridge.
//!
//! Production: Cloud Run behind the public Connect host (README.md, docs/DEPLOY.md).
//! Development: `cargo wadhu-connect-dev` — local only: fake Meta values, a fake Graph
//! and a stub SDK (docs/DEV.md § Dev = local, release = production).

mod clients;
mod config;
mod http;
mod identity;
mod meta;
mod privacy_policy;
mod product_api;
mod store;

use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use config::{Config, FAKE_TOKEN_PREFIX, Mode};
use http::App;
use meta::MetaClient;
use store::Store;

fn main() {
    let app_root = app_root();
    let cfg = match Config::from_env(&app_root) {
        Ok(cfg) => cfg,
        Err(problems) => {
            eprintln!(
                "wadhu-connect ({}): refusing to start, the config breaks the {} rules \
                 (docs/DEV.md § Dev = local, release = production):",
                identity::summary(),
                Mode::of_build().as_str()
            );
            for p in problems {
                eprintln!("  - {p}");
            }
            std::process::exit(2);
        }
    };
    let bind: SocketAddr = format!("{}:{}", cfg.host, cfg.port)
        .parse()
        .unwrap_or_else(|e| {
            eprintln!("invalid HOST/PORT: {e}");
            std::process::exit(2);
        });

    let store = match Store::open(&cfg.data_dir) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("data dir {}: {e}", cfg.data_dir.display());
            std::process::exit(1);
        }
    };
    if cfg.mode == Mode::Development {
        warn_if_connection_is_not_fake(&store, &cfg);
    }
    let clients = match clients::Clients::open(&cfg.data_dir) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("data dir {}: {e}", cfg.data_dir.display());
            std::process::exit(1);
        }
    };
    if !cfg.product_keys.is_empty() {
        let names: Vec<&str> = cfg.product_keys.iter().map(|(p, _)| p.as_str()).collect();
        eprintln!("client API products: {}", names.join(", "));
    }
    let meta = MetaClient::new(&cfg);
    let app = App { cfg, store, meta, clients };

    if let Err(e) = http::serve(app, bind) {
        eprintln!("server error: {e}");
        std::process::exit(1);
    }
}

/// A development data dir may hold a connection from an older run that used real Meta
/// values. The fake Graph refuses such a token; say so once instead of failing quietly.
fn warn_if_connection_is_not_fake(store: &Store, cfg: &Config) {
    let token = store
        .read_connection()
        .and_then(|c| c.get("businessToken").and_then(|t| t.as_str()).map(str::to_string));
    if let Some(token) = token
        && !token.is_empty() && !token.starts_with(FAKE_TOKEN_PREFIX) {
            eprintln!(
                "warning: {} holds a connection that the fake Graph did not issue (an older \
                 run?). Onboard again, or point DATA_DIR at a fresh folder.",
                cfg.data_dir.join("connection.json").display()
            );
        }
}

fn app_root() -> PathBuf {
    if let Ok(p) = env::var("WADHU_CONNECT_ROOT") {
        return PathBuf::from(p);
    }
    // When run via `cargo run -p wadhu-connect`, CARGO_MANIFEST_DIR is the app.
    if let Ok(m) = env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(m);
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}
