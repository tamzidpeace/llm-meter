//! LLM Meter — macOS CodexBar-style AI usage meter for Linux.
//! See docs/superpowers/specs/2026-12-09-llm-meter-v0.1-design.md.

mod chart;
mod cli;
mod config;
mod fmt;
mod models;
mod poller;
mod state;
mod ui;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk4 as gtk;
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;

use poller::{PollerCfg, RefreshReq, StoreEvent};
use state::Store;

fn main() -> glib::ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    adw::init().expect("libadwaita init");

    let app = adw::Application::builder()
        .application_id("io.github.tamzidpeace.LLMMeter")
        .build();

    app.connect_activate(|app| {
        let config_existed = config_path().exists();
        let cfg = config::Config::load(&config_path());

        // Load last-good state; aged snapshots render with stale markers.
        let store = Rc::new(RefCell::new(Store::load_cache(&cache_path())));

        let (ev_tx, ev_rx) = std::sync::mpsc::channel::<StoreEvent>();
        let (req_tx, req_rx) = tokio::sync::mpsc::unbounded_channel::<RefreshReq>();
        let req_tx = Rc::new(req_tx);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");

        let cli = cli::Cli {
            binary: PathBuf::from(&cfg.general.codexbar_path),
            timeout: Duration::from_secs(20),
        };

        let fake = std::env::args().any(|a| a == "--fake-data");
        if fake {
            seed_fake_data(&ev_tx);
        } else {
            let refreshes: BTreeMap<String, Arc<tokio::sync::Notify>> = cfg
                .providers
                .enabled
                .iter()
                .map(|p| (p.clone(), Arc::new(tokio::sync::Notify::new())))
                .collect();

            // First run: enable providers in codexbar config so aggregated
            // calls / `serve` behave (design doc ground truth).
            if !config_existed {
                for p in &cfg.providers.enabled {
                    let cli = cli.clone();
                    let p = p.clone();
                    rt.spawn(async move {
                        if let Err(e) = cli.enable(&p).await {
                            tracing::warn!(provider = %p, error = %e, "codexbar config enable failed");
                        }
                    });
                }
            }

            let poller_cfg = PollerCfg {
                usage_interval: Duration::from_secs(cfg.general.usage_interval_secs),
                cost_interval: Duration::from_secs(cfg.general.cost_interval_secs),
                jitter: Duration::from_secs(5),
            };
            poller::bootstrap(&rt, cli, &cfg.providers.enabled, poller_cfg, refreshes, req_rx, ev_tx);
        }

        let ui = Rc::new(RefCell::new(Some(ui::Ui::new(app, &cfg))));
        if let Some(u) = ui.borrow().as_ref() {
            u.show();
        }

        // UI-thread drain: apply events to the store, sync pages, save cache.
        let store_ui = Rc::clone(&store);
        let ui_ui = Rc::clone(&ui);
        let cfg_ui = Rc::new(cfg);
        let cache_ui = cache_path();
        glib::timeout_add_local(Duration::from_millis(100), move || {
            let mut batch = false;
            loop {
                match ev_rx.try_recv() {
                    Ok(ev) => {
                        batch = true;
                        match ev {
                            StoreEvent::Started { provider } => {
                                if let Some(u) = ui_ui.borrow_mut().as_mut() {
                                    u.mark_refreshing(&provider);
                                }
                            }
                            StoreEvent::Usage { provider, result } => {
                                store_ui.borrow_mut().apply_usage(&provider, &result);
                            }
                            StoreEvent::Cost { provider, result } => {
                                store_ui.borrow_mut().apply_cost(&provider, &result);
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            if batch {
                let now = chrono::Utc::now();
                {
                    let mut u_ref = ui_ui.borrow_mut();
                    let s_ref = store_ui.borrow();
                    if let Some(u) = u_ref.as_mut() {
                        u.sync(&s_ref, now, &cfg_ui);
                    }
                }
                let s_ref = store_ui.borrow();
                if let Err(e) = s_ref.save_cache(&cache_ui) {
                    tracing::warn!(error = %e, "cache save failed");
                }
            }
            glib::ControlFlow::Continue
        });

        // Long-lived handles live for the process lifetime (v0.1: no graceful
        // shutdown machinery — quitting the app ends everything).
        std::mem::forget((req_tx, rt));
    });

    app.run()
}

fn config_path() -> PathBuf {
    home_dir().join(".config/llm-meter/config.toml")
}

fn cache_path() -> PathBuf {
    home_dir().join(".cache/llm-meter/last-state.json")
}

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

/// Load the samples/ fixtures through the same event path live data uses —
/// lets us develop and verify the UI without touching the real CLI.
fn seed_fake_data(ev_tx: &std::sync::mpsc::Sender<StoreEvent>) {
    let ag_usage = include_str!("../samples/antigravity.json");
    let ag_cost = include_str!("../samples/antigravity-cost.json");
    let claude_usage = include_str!("../samples/claude.json");
    let zai_usage = include_str!("../samples/zai.json");

    for (provider, json, usage) in [
        ("antigravity", ag_usage, true),
        ("antigravity", ag_cost, false),
        ("claude", claude_usage, true),
        ("zai", zai_usage, true),
    ] {
        let ev = if usage {
            match models::parse_usage(json) {
                Ok(entries) => StoreEvent::Usage { provider: provider.into(), result: Ok(entries) },
                Err(e) => {
                    tracing::warn!(error = %e, "fake usage fixture parse failed");
                    continue;
                }
            }
        } else {
            match models::parse_cost(json) {
                Ok(entries) => StoreEvent::Cost { provider: provider.into(), result: Ok(entries) },
                Err(e) => {
                    tracing::warn!(error = %e, "fake cost fixture parse failed");
                    continue;
                }
            }
        };
        let _ = ev_tx.send(ev);
    }
}
