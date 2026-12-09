//! Per-provider async pollers: usage every ~90s (+jitter), cost every ~15min,
//! immediate refresh on notify, and live enable/disable from Settings.
//! Events cross into the GTK main loop over a std mpsc drained by a glib timer.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{mpsc, watch, Notify};

use crate::cli::{Cli, CliError};
use crate::models::{CostEntry, UsageEntry};

#[derive(Debug)]
pub enum StoreEvent {
    Started { provider: String },
    Usage { provider: String, result: Result<Vec<UsageEntry>, CliError> },
    Cost { provider: String, result: Result<Vec<CostEntry>, CliError> },
}

#[derive(Debug, Clone)]
pub enum PollerCmd {
    /// `None` = refresh all active providers.
    Refresh(Option<String>),
    /// Start polling a newly enabled provider.
    Enable(String),
    /// Stop polling a disabled provider.
    Disable(String),
}

#[derive(Debug, Clone, Copy)]
pub struct PollerCfg {
    pub usage_interval: Duration,
    pub cost_interval: Duration,
    pub jitter: Duration,
}

async fn fetch_usage_one(
    provider: &str,
    cli: &Cli,
    http: &reqwest::Client,
) -> Result<Vec<UsageEntry>, CliError> {
    if provider == "zai" {
        let Some(key) = crate::zai::load_api_key() else {
            return Err(CliError::NonZero {
                stderr: "z.ai API key not configured".to_string(),
            });
        };
        return crate::zai::fetch_usage(http, &key).await;
    }
    cli.usage(provider).await
}

async fn fetch_cost_one(
    provider: &str,
    cli: &Cli,
    http: &reqwest::Client,
) -> Result<Vec<CostEntry>, CliError> {
    if provider == "zai" {
        let Some(key) = crate::zai::load_api_key() else {
            return Err(CliError::NonZero {
                stderr: "z.ai API key not configured".to_string(),
            });
        };
        return crate::zai::fetch_cost(http, &key, 30).await;
    }
    cli.cost(provider, 30).await
}

pub async fn run_provider(
    provider: String,
    cli: Cli,
    http: reqwest::Client,
    cfg: PollerCfg,
    refresh: Arc<Notify>,
    mut stop: watch::Receiver<bool>,
    tx: mpsc::UnboundedSender<StoreEvent>,
) {
    let mut last_cost: Option<std::time::Instant> = None;
    loop {
        if *stop.borrow() {
            break;
        }
        let _ = tx.send(StoreEvent::Started {
            provider: provider.clone(),
        });

        let cost_due = last_cost
            .map(|t| t.elapsed() >= cfg.cost_interval)
            .unwrap_or(true);

        let usage_fut = async {
            let u = fetch_usage_one(&provider, &cli, &http).await;
            let _ = tx.send(StoreEvent::Usage {
                provider: provider.clone(),
                result: u,
            });
        };

        if cost_due {
            let cost_fut = async {
                let c = fetch_cost_one(&provider, &cli, &http).await;
                let _ = tx.send(StoreEvent::Cost {
                    provider: provider.clone(),
                    result: c,
                });
            };
            tokio::join!(usage_fut, cost_fut);
            last_cost = Some(std::time::Instant::now());
        } else {
            usage_fut.await;
        }

        if *stop.borrow() {
            break;
        }

        let jitter_ms = if cfg.jitter.as_millis() == 0 {
            0
        } else {
            fastrand::u64(..cfg.jitter.as_millis() as u64 + 1)
        };
        let sleep_for = cfg.usage_interval + Duration::from_millis(jitter_ms);
        tokio::select! {
            _ = tokio::time::sleep(sleep_for) => {}
            _ = refresh.notified() => {}
            _ = stop.changed() => {
                if *stop.borrow() {
                    break;
                }
            }
        }
    }
}

struct ActiveWorker {
    refresh: Arc<Notify>,
    stop_tx: watch::Sender<bool>,
}

fn spawn_worker(
    handle: &tokio::runtime::Handle,
    provider: String,
    cli: Cli,
    http: reqwest::Client,
    cfg: PollerCfg,
    ev_tx: std::sync::mpsc::Sender<StoreEvent>,
) -> ActiveWorker {
    let refresh = Arc::new(Notify::new());
    let (stop_tx, stop_rx) = watch::channel(false);
    let (tx, mut rx) = mpsc::unbounded_channel();
    handle.spawn(async move {
        while let Some(ev) = rx.recv().await {
            if ev_tx.send(ev).is_err() {
                break;
            }
        }
    });
    handle.spawn(run_provider(
        provider,
        cli,
        http,
        cfg,
        refresh.clone(),
        stop_rx,
        tx,
    ));
    ActiveWorker { refresh, stop_tx }
}

/// Spawn one poller per enabled provider on the tokio runtime, plus the
/// command supervisor that handles Refresh / Enable / Disable live.
pub fn bootstrap(
    rt: &tokio::runtime::Runtime,
    cli: Cli,
    providers: &[String],
    cfg: PollerCfg,
    mut cmd_rx: mpsc::UnboundedReceiver<PollerCmd>,
    ev_tx: std::sync::mpsc::Sender<StoreEvent>,
) {
    let http = crate::zai::build_http_client();
    let handle = rt.handle().clone();

    let mut workers: BTreeMap<String, ActiveWorker> = BTreeMap::new();
    for provider in providers {
        if !workers.contains_key(provider) {
            let w = spawn_worker(
                &handle,
                provider.clone(),
                cli.clone(),
                http.clone(),
                cfg,
                ev_tx.clone(),
            );
            workers.insert(provider.clone(), w);
        }
    }

    rt.spawn(async move {
        while let Some(cmd) = cmd_rx.recv().await {
            match cmd {
                PollerCmd::Refresh(Some(p)) => {
                    if let Some(w) = workers.get(&p) {
                        w.refresh.notify_one();
                    }
                }
                PollerCmd::Refresh(None) => {
                    for w in workers.values() {
                        w.refresh.notify_one();
                    }
                }
                PollerCmd::Enable(p) => {
                    if !workers.contains_key(&p) {
                        if p != "zai" {
                            let cli_en = cli.clone();
                            let p_en = p.clone();
                            handle.spawn(async move {
                                let _ = cli_en.enable(&p_en).await;
                            });
                        }
                        let w = spawn_worker(
                            &handle,
                            p.clone(),
                            cli.clone(),
                            http.clone(),
                            cfg,
                            ev_tx.clone(),
                        );
                        workers.insert(p, w);
                    }
                }
                PollerCmd::Disable(p) => {
                    if let Some(w) = workers.remove(&p) {
                        let _ = w.stop_tx.send(true);
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    const AG: &str = include_str!("../samples/antigravity.json");
    const AG_COST: &str = include_str!("../samples/antigravity-cost.json");

    fn stub_cli(tag: &str) -> Cli {
        let dir = std::env::temp_dir().join(format!(
            "llm-meter-poller-{tag}-{}-{}",
            std::process::id(),
            fastrand::u64(..)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let fix = dir.join("ag.json");
        let fix_cost = dir.join("ag-cost.json");
        std::fs::write(&fix, AG).unwrap();
        std::fs::write(&fix_cost, AG_COST).unwrap();
        let script = dir.join("fake-codexbar");
        std::fs::write(
            &script,
            format!(
                "#!/usr/bin/env bash\ncase \"$1\" in\n  usage) cat '{}' ;;\n  cost) cat '{}' ;;\nesac\nexit 0\n",
                fix.display(),
                fix_cost.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        Cli {
            binary: PathBuf::from(script),
            timeout: Duration::from_secs(1),
        }
    }

    #[tokio::test]
    async fn poller_emits_started_usage_and_cost_events() {
        let cli = stub_cli("events");
        let cfg = PollerCfg {
            usage_interval: Duration::from_millis(150),
            cost_interval: Duration::from_millis(200),
            jitter: Duration::from_millis(0),
        };
        let refresh = Arc::new(Notify::new());
        let (_stop_tx, stop_rx) = watch::channel(false);
        let (tx, mut rx) = mpsc::unbounded_channel();

        tokio::spawn(run_provider(
            "antigravity".into(),
            cli,
            reqwest::Client::new(),
            cfg,
            refresh,
            stop_rx,
            tx,
        ));

        let mut started = 0;
        let mut usage_ok = 0;
        let mut cost_ok = 0;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while started < 2 || usage_ok < 2 || cost_ok < 1 {
            if std::time::Instant::now() > deadline {
                panic!(
                    "events incomplete within 2s: started={started} usage_ok={usage_ok} cost_ok={cost_ok}"
                );
            }
            let ev = tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv())
                .await
                .expect("event within 500ms")
                .expect("channel open");
            match ev {
                StoreEvent::Started { .. } => started += 1,
                StoreEvent::Usage { result, .. } => {
                    assert!(result.is_ok());
                    usage_ok += 1;
                }
                StoreEvent::Cost { result, .. } => {
                    assert!(result.is_ok());
                    cost_ok += 1;
                }
            }
        }
    }

    #[tokio::test]
    async fn refresh_notify_triggers_immediate_pass() {
        let cli = stub_cli("notify");
        let cfg = PollerCfg {
            usage_interval: Duration::from_secs(10),
            cost_interval: Duration::from_secs(60),
            jitter: Duration::from_millis(0),
        };
        let refresh = Arc::new(Notify::new());
        let (_stop_tx, stop_rx) = watch::channel(false);
        let (tx, mut rx) = mpsc::unbounded_channel();

        tokio::spawn(run_provider(
            "antigravity".into(),
            cli,
            reqwest::Client::new(),
            cfg,
            refresh.clone(),
            stop_rx,
            tx,
        ));

        let first = tokio::time::timeout(Duration::from_millis(500), rx.recv())
            .await
            .expect("first event")
            .expect("open");
        assert!(matches!(first, StoreEvent::Started { .. }));

        refresh.notify_one();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            assert!(
                std::time::Instant::now() < deadline,
                "no second Started within 2s of notify"
            );
            let ev = tokio::time::timeout(Duration::from_millis(500), rx.recv())
                .await
                .expect("event after notify")
                .expect("open");
            if matches!(ev, StoreEvent::Started { .. }) {
                break;
            }
        }
    }

    #[tokio::test]
    async fn stop_signal_terminates_worker() {
        let cli = stub_cli("stop");
        let cfg = PollerCfg {
            usage_interval: Duration::from_secs(10),
            cost_interval: Duration::from_secs(60),
            jitter: Duration::from_millis(0),
        };
        let refresh = Arc::new(Notify::new());
        let (stop_tx, stop_rx) = watch::channel(false);
        let (tx, mut rx) = mpsc::unbounded_channel();

        let h = tokio::spawn(run_provider(
            "antigravity".into(),
            cli,
            reqwest::Client::new(),
            cfg,
            refresh,
            stop_rx,
            tx,
        ));
        let _ = rx.recv().await;
        let _ = stop_tx.send(true);
        tokio::time::timeout(Duration::from_secs(1), h)
            .await
            .expect("worker stopped within 1s")
            .unwrap();
    }
}
