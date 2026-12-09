//! LLM Meter — macOS CodexBar-style AI usage meter for Linux.

mod chart;
mod cli;
mod config;
mod fmt;
mod icons;
mod models;
mod poller;
mod pricing;
mod providers;
mod settings;
mod state;
mod tray;
mod ui;
mod zai;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk4 as gtk;
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;

use ksni::TrayMethods;
use poller::{PollerCfg, PollerCmd, StoreEvent};
use settings::UiCmd;
use state::{EntryStatus, Store};
use tray::{TrayCmd, TrayService, TrayState};

struct DrainCtx {
    ui: Rc<RefCell<Option<ui::Ui>>>,
    store: Rc<RefCell<Store>>,
    cfg: Rc<RefCell<config::Config>>,
    ev_rx: std::sync::mpsc::Receiver<StoreEvent>,
    notice_rx: std::sync::mpsc::Receiver<String>,
    ui_cmd_rx: std::sync::mpsc::Receiver<UiCmd>,
    tray_rx: std::sync::mpsc::Receiver<TrayCmd>,
    cache: PathBuf,
    cmd_tx: tokio::sync::mpsc::UnboundedSender<PollerCmd>,
    tray_upd_tx: tokio::sync::mpsc::UnboundedSender<TrayState>,
    app: adw::Application,
    fake: bool,
}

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

    let ui = Rc::new(RefCell::new(None::<ui::Ui>));
    let ui_for_activate = Rc::clone(&ui);

    app.connect_activate(move |app| {
        if let Some(existing) = ui_for_activate.borrow().as_ref() {
            existing.toggle();
            return;
        }

        let config_existed = config_path().exists();
        let cfg = Rc::new(RefCell::new(config::Config::load(&config_path())));
        let store = Rc::new(RefCell::new(Store::load_cache(&cache_path())));

        let (ev_tx, ev_rx) = std::sync::mpsc::channel::<StoreEvent>();
        let (notice_tx, notice_rx) = std::sync::mpsc::channel::<String>();
        let (ui_cmd_tx, ui_cmd_rx) = std::sync::mpsc::channel::<UiCmd>();
        let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel::<PollerCmd>();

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
        let start_in_tray = std::env::args().any(|a| a == "--tray");

        if !fake {
            if !config_existed {
                for p in &cfg.borrow().providers.enabled {
                    if p == "zai" {
                        continue;
                    }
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
            poller::bootstrap(&rt, cli.clone(), &providers_enabled, poller_cfg, cmd_rx, ev_tx);
        } else {
            seed_fake_data(&ev_tx);
        }

        let settings_env = crate::settings::SettingsEnv {
            config: Rc::clone(&cfg),
            cli,
            handle: rt.handle().clone(),
            cmd_tx: cmd_tx.clone(),
            ui_cmd_tx,
            notice_tx: notice_tx.clone(),
            config_path: config_path(),
            autostart_dir: home_dir().join(".config/autostart"),
        };
        let built_ui = ui::Ui::new(app, &cfg.borrow(), Some(settings_env), cmd_tx.clone());
        *ui_for_activate.borrow_mut() = Some(built_ui);

        // Initial render from cached store so the window isn't blank on launch.
        if let Some(u) = ui_for_activate.borrow_mut().as_mut() {
            u.sync(&store.borrow(), chrono::Utc::now(), &cfg.borrow());
        }

        let (tray_tx, tray_rx) = std::sync::mpsc::channel::<TrayCmd>();
        let (tray_upd_tx, mut tray_upd_rx) =
            tokio::sync::mpsc::unbounded_channel::<TrayState>();
        {
            let tray_tx = tray_tx.clone();
            rt.spawn(async move {
                let service = TrayService {
                    cmd_tx: tray_tx,
                    tightest_provider: None,
                    left: None,
                    used_of_tightest: None,
                    summaries: Vec::new(),
                };
                match service.spawn().await {
                    Ok(handle) => {
                        while let Some(st) = tray_upd_rx.recv().await {
                            let _ = handle
                                .update(move |s: &mut TrayService| {
                                    s.tightest_provider = st.tightest_provider;
                                    s.left = st.left;
                                    s.used_of_tightest = st.used_of_tightest;
                                    s.summaries = st.summaries;
                                })
                                .await;
                        }
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "tray unavailable — window remains usable");
                    }
                }
            });
        }

        let _ = tray_upd_tx.send(build_tray_state(&store.borrow(), &cfg.borrow(), chrono::Utc::now()));

        let ctx = DrainCtx {
            ui: Rc::clone(&ui_for_activate),
            store,
            cfg,
            ev_rx,
            notice_rx,
            ui_cmd_rx,
            tray_rx,
            cache: cache_path(),
            cmd_tx: cmd_tx.clone(),
            tray_upd_tx,
            app: app.clone(),
            fake,
        };
        if !start_in_tray {
            if let Some(u) = ui_for_activate.borrow().as_ref() {
                u.show();
            }
        }
        show_and_drain(ctx);

        std::mem::forget((cmd_tx, rt));
    });

    app.run()
}

fn build_tray_state(store: &Store, cfg: &config::Config, now: chrono::DateTime<chrono::Utc>) -> TrayState {
    let max_age = 3 * cfg.general.usage_interval_secs;
    let mut best: Option<(String, u8, f64)> = None;
    let mut summaries = Vec::new();
    for p in &cfg.providers.enabled {
        let name = providers::display_name(p);
        if let Some(snap) = store.providers.get(p) {
            if let Some((l, u)) = snap.tightest() {
                if best.is_none() || l < best.as_ref().unwrap().1 {
                    best = Some((p.clone(), l, u));
                }
                summaries.push((name, format!("{l}% left")));
            } else if snap.status(now, max_age) == EntryStatus::Errored {
                summaries.push((name, "unavailable".to_string()));
            } else {
                summaries.push((name, "—".to_string()));
            }
        } else {
            summaries.push((name, "pending".to_string()));
        }
    }
    TrayState {
        tightest_provider: best.as_ref().map(|b| b.0.clone()),
        left: best.as_ref().map(|b| b.1),
        used_of_tightest: best.as_ref().map(|b| b.2),
        summaries,
    }
}

fn show_and_drain(ctx: DrainCtx) {
    let DrainCtx {
        ui,
        store,
        cfg,
        ev_rx,
        notice_rx,
        ui_cmd_rx,
        tray_rx,
        cache,
        cmd_tx,
        tray_upd_tx,
        app,
        fake,
    } = ctx;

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
        loop {
            match ui_cmd_rx.try_recv() {
                Ok(UiCmd::ToggleProvider { provider, enabled }) => {
                    batch = true;
                    if let Some(u) = ui.borrow_mut().as_mut() {
                        if enabled {
                            u.ensure_page(&provider);
                        } else {
                            u.remove_page(&provider);
                        }
                    }
                }
                Err(_) => break,
            }
        }
        loop {
            match tray_rx.try_recv() {
                Ok(TrayCmd::Toggle) => {
                    if let Some(u) = ui.borrow().as_ref() {
                        u.toggle();
                    }
                }
                Ok(TrayCmd::RefreshAll) => {
                    let _ = cmd_tx.send(PollerCmd::Refresh(None));
                }
                Ok(TrayCmd::Quit) => {
                    app.quit();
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
                let _ = tray_upd_tx.send(build_tray_state(&s_ref, &c_ref, now));
            }
            if !fake {
                let s_ref = store.borrow();
                if let Err(e) = s_ref.save_cache(&cache) {
                    tracing::warn!(error = %e, "cache save failed");
                }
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

fn seed_fake_data(ev_tx: &std::sync::mpsc::Sender<StoreEvent>) {
    let ag_usage = include_str!("../samples/antigravity.json");
    let ag_cost = include_str!("../samples/antigravity-cost.json");
    let claude_usage = include_str!("../samples/claude.json");
    let zai_quota = include_str!("../samples/zai-quota-live.json");
    let zai_cost = include_str!("../samples/zai-model-usage-live.json");

    if let Ok(entries) = models::parse_usage(ag_usage) {
        let _ = ev_tx.send(StoreEvent::Usage {
            provider: "antigravity".into(),
            result: Ok(entries),
        });
    }
    if let Ok(entries) = models::parse_cost(ag_cost) {
        let _ = ev_tx.send(StoreEvent::Cost {
            provider: "antigravity".into(),
            result: Ok(entries),
        });
    }
    if let Ok(entries) = models::parse_usage(claude_usage) {
        let _ = ev_tx.send(StoreEvent::Usage {
            provider: "claude".into(),
            result: Ok(entries),
        });
    }
    if let Ok(entries) = zai::parse_quota_response(zai_quota) {
        let _ = ev_tx.send(StoreEvent::Usage {
            provider: "zai".into(),
            result: Ok(entries),
        });
    }
    if let Ok(entries) = zai::parse_cost_responses(None, zai_cost) {
        let _ = ev_tx.send(StoreEvent::Cost {
            provider: "zai".into(),
            result: Ok(entries),
        });
    }
}
