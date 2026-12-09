//! LLM Meter — macOS CodexBar-style AI usage meter for Linux.
//! See docs/superpowers/specs/2026-12-09-llm-meter-v0.1-design.md.

mod chart;
mod cli;
mod config;
mod fmt;
mod models;
mod poller;
mod settings;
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
        let cfg = Rc::new(RefCell::new(config::Config::load(&config_path())));

        // Load last-good state; aged snapshots render with stale markers.
        let store = Rc::new(RefCell::new(Store::load_cache(&cache_path())));

        let (ev_tx, ev_rx) = std::sync::mpsc::channel::<StoreEvent>();
        let (notice_tx, notice_rx) = std::sync::mpsc::channel::<String>();
        let (req_tx, req_rx) = tokio::sync::mpsc::unbounded_channel::<RefreshReq>();
        let req_tx_settings = req_tx.clone();

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");

        let cli = cli::Cli {
            binary: PathBuf::from(&cfg.borrow().general.codexbar_path),
            timeout: Duration::from_secs(20),
        };

        let fake = std::env::args().any(|a| a == "--fake-data");
        let zai_notify = Arc::new(tokio::sync::Notify::new());

        if fake {
            seed_fake_data(&ev_tx);
        } else {
            let refreshes: BTreeMap<String, Arc<tokio::sync::Notify>> = cfg
                .borrow()
                .providers
                .enabled
                .iter()
                .map(|p| (p.clone(), Arc::new(tokio::sync::Notify::new())))
                .collect();
            // Settings' z.ai save triggers the same notify the poller waits on.
            let zai_for_settings = refreshes.get("zai").cloned().unwrap_or(zai_notify);

            // First run: enable providers in codexbar config so aggregated
            // calls / `serve` behave (design doc ground truth).
            if !config_existed {
                for p in &cfg.borrow().providers.enabled {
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
                usage_interval: Duration::from_secs(cfg.borrow().general.usage_interval_secs),
                cost_interval: Duration::from_secs(cfg.borrow().general.cost_interval_secs),
                jitter: Duration::from_secs(5),
            };
            let providers_enabled = cfg.borrow().providers.enabled.clone();
            poller::bootstrap(&rt, cli.clone(), &providers_enabled, poller_cfg, refreshes, req_rx, ev_tx);

            let settings_env = crate::settings::SettingsEnv {
                config: Rc::clone(&cfg),
                cli,
                handle: rt.handle().clone(),
                req_tx: req_tx_settings,
                zai_refresh: zai_for_settings,
                notice_tx: notice_tx.clone(),
                config_path: config_path(),
                autostart_dir: home_dir().join(".config/autostart"),
            };
            let ui = Rc::new(RefCell::new(Some(ui::Ui::new(app, &cfg.borrow(), Some(settings_env)))));
            show_and_drain(&ui, &store, &cfg, ev_rx, notice_rx, &cache_path());
            std::mem::forget((req_tx, rt));
            return;
        }

        // Fake-data mode still gets a Settings tab (default zai notify).
        let settings_env = crate::settings::SettingsEnv {
            config: Rc::clone(&cfg),
            cli,
            handle: rt.handle().clone(),
            req_tx: req_tx_settings,
            zai_refresh: zai_notify,
            notice_tx: notice_tx.clone(),
            config_path: config_path(),
            autostart_dir: home_dir().join(".config/autostart"),
        };
        let ui = Rc::new(RefCell::new(Some(ui::Ui::new(app, &cfg.borrow(), Some(settings_env)))));
        show_and_drain(&ui, &store, &cfg, ev_rx, notice_rx, &cache_path());
        std::mem::forget((req_tx, rt));
    });

    app.run()
}

fn show_and_drain(
    ui: &Rc<RefCell<Option<ui::Ui>>>,
    store: &Rc<RefCell<Store>>,
    cfg: &Rc<RefCell<config::Config>>,
    ev_rx: std::sync::mpsc::Receiver<StoreEvent>,
    notice_rx: std::sync::mpsc::Receiver<String>,
    cache_path: &std::path::Path,
) {
    if let Some(u) = ui.borrow().as_ref() {
        u.show();
    }

    let ui = Rc::clone(ui);
    let store = Rc::clone(store);
    let cfg = Rc::clone(cfg);
    let cache_ui = cache_path.to_path_buf();

    // UI-thread drain: apply events + notices, sync pages, save cache.
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let mut batch = false;
        loop {
            match ev_rx.try_recv() {
                Ok(ev) => {
                    batch = true;
                    match ev {
                        StoreEvent::Started { provider } => {
                            if let Some(u) = ui.borrow_mut().as_mut() {
                                u.mark_refreshing(&provider);
                            }
                        }
                        StoreEvent::Usage { provider, result } => {
                            store.borrow_mut().apply_usage(&provider, &result);
                        }
                        StoreEvent::Cost { provider, result } => {
                            store.borrow_mut().apply_cost(&provider, &result);
                        }
                        StoreEvent::Notice(text) => {
                            if let Some(u) = ui.borrow().as_ref() {
                                u.set_notice(&text);
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
        loop {
            match notice_rx.try_recv() {
                Ok(text) => {
                    if let Some(u) = ui.borrow().as_ref() {
                        u.set_notice(&text);
                    }
                }
                Err(_) => break,
            }
        }
        if batch {
            let now = chrono::Utc::now();
            {
                let mut u_ref = ui.borrow_mut();
                let s_ref = store.borrow();
                let c_ref = cfg.borrow();
                if let Some(u) = u_ref.as_mut() {
                    u.sync(&s_ref, now, &c_ref);
                }
            }
            let s_ref = store.borrow();
            if let Err(e) = s_ref.save_cache(&cache_ui) {
                tracing::warn!(error = %e, "cache save failed");
            }
        }
        glib::ControlFlow::Continue
    });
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
