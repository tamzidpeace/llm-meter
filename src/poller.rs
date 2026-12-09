//! Per-provider async pollers: usage every ~90s (+jitter), cost every ~15min,
//! immediate refresh on notify. Events cross into the GTK main loop over a
//! std mpsc drained by a glib timer — the UI thread never blocks on the CLI.

use std::time::Duration;

use tokio::sync::{mpsc, Notify};

use crate::cli::{Cli, CliError};
use crate::models::{CostEntry, UsageEntry};

#[derive(Debug)]
pub enum StoreEvent {
    Started { provider: String },
    Usage { provider: String, result: Result<Vec<UsageEntry>, CliError> },
    Cost { provider: String, result: Result<Vec<CostEntry>, CliError> },
    /// One-line UI feedback (settings actions); shown on the settings page.
    Notice(String),
}

#[derive(Debug, Clone)]
pub struct RefreshReq {
    /// None = refresh all enabled providers.
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct PollerCfg {
    pub usage_interval: Duration,
    pub cost_interval: Duration,
    pub jitter: Duration,
}

pub async fn run_provider(
    provider: String,
    cli: Cli,
    cfg: PollerCfg,
    refresh: std::sync::Arc<Notify>,
    tx: mpsc::UnboundedSender<StoreEvent>,
) {
    let mut last_cost: Option<std::time::Instant> = None;
    loop {
        let _ = tx.send(StoreEvent::Started { provider: provider.clone() });
        let usage = cli.usage(&provider).await;
        let _ = tx.send(StoreEvent::Usage { provider: provider.clone(), result: usage });

        let cost_due = last_cost
            .map(|t| t.elapsed() >= cfg.cost_interval)
            .unwrap_or(true);
        if cost_due {
            let cost = cli.cost(&provider, 30).await;
            let _ = tx.send(StoreEvent::Cost { provider: provider.clone(), result: cost });
            last_cost = Some(std::time::Instant::now());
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
        }
    }
}

/// Spawn one poller per provider on the tokio runtime, plus the refresh-request
/// forwarder. Events are bridged to the UI's std mpsc sender.
pub fn bootstrap(
    rt: &tokio::runtime::Runtime,
    cli: Cli,
    providers: &[String],
    cfg: PollerCfg,
    refreshes: std::collections::BTreeMap<String, std::sync::Arc<Notify>>,
    mut req_rx: mpsc::UnboundedReceiver<RefreshReq>,
    ev_tx: std::sync::mpsc::Sender<StoreEvent>,
) {
    for provider in providers {
        let Some(refresh) = refreshes.get(provider).cloned() else {
            continue;
        };
        let (tx, mut rx) = mpsc::unbounded_channel();
        let bridge_tx = ev_tx.clone();
        let name = provider.clone();
        rt.spawn(async move {
            // Bridge tokio events → std mpsc for the GTK-side poller.
            while let Some(ev) = rx.recv().await {
                if bridge_tx.send(ev).is_err() {
                    break; // UI gone; this task dies with the process anyway
                }
            }
            let _ = name;
        });
        rt.spawn(run_provider(provider.clone(), cli.clone(), cfg, refresh, tx));
    }

    rt.spawn(async move {
        while let Some(req) = req_rx.recv().await {
            match req.provider {
                Some(p) => {
                    if let Some(n) = refreshes.get(&p) {
                        n.notify_one();
                    }
                }
                None => {
                    for n in refreshes.values() {
                        n.notify_one();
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
        Cli { binary: PathBuf::from(script), timeout: Duration::from_secs(1) }
    }

    #[tokio::test]
    async fn poller_emits_started_usage_and_cost_events() {
        let cli = stub_cli("events");
        let cfg = PollerCfg {
            usage_interval: Duration::from_millis(150),
            cost_interval: Duration::from_millis(200),
            jitter: Duration::from_millis(0),
        };
        let refresh = std::sync::Arc::new(Notify::new());
        let (tx, mut rx) = mpsc::unbounded_channel();

        tokio::spawn(run_provider(
            "antigravity".into(),
            cli,
            cfg,
            refresh,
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
                StoreEvent::Notice(_) => {}
            }
        }
    }

    #[tokio::test]
    async fn refresh_notify_triggers_immediate_pass() {
        let cli = stub_cli("notify");
        let cfg = PollerCfg {
            usage_interval: Duration::from_secs(10), // long — only notify should fire
            cost_interval: Duration::from_secs(60),
            jitter: Duration::from_millis(0),
        };
        let refresh = std::sync::Arc::new(Notify::new());
        let (tx, mut rx) = mpsc::unbounded_channel();

        tokio::spawn(run_provider("antigravity".into(), cli, cfg, refresh.clone(), tx));

        // First pass happens immediately on spawn.
        let first = tokio::time::timeout(Duration::from_millis(500), rx.recv())
            .await
            .expect("first event")
            .expect("open");
        assert!(matches!(first, StoreEvent::Started { .. }));

        refresh.notify_one();
        // Pass 1's Usage/Cost events are still queued; a second Started proves
        // the notify broke the sleep and began a new pass.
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
}
