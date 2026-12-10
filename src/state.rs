//! In-memory provider state: last-good snapshots, tightest-quota metric,
//! and the on-disk cache (`~/.cache/llm-watch/last-state.json`).
//!
//! Fail-open rule (spec): errors are recorded, last-good entries are kept,
//! and the UI must never render fabricated numbers.

use std::collections::BTreeMap;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::cli::CliError;
use crate::models::{remaining_percent, CostEntry, UsageEntry};

const CACHE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderSnapshot {
    pub provider: String,
    pub entries: Vec<UsageEntry>,
    #[serde(default)]
    pub usage_error: Option<String>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub cost: Option<CostEntry>,
    #[serde(default)]
    pub cost_error: Option<String>,
    #[serde(default)]
    pub cost_updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStatus {
    Fresh,
    Stale,
    Errored,
}

impl ProviderSnapshot {
    pub fn new(provider: &str) -> Self {
        Self {
            provider: provider.to_string(),
            entries: Vec::new(),
            usage_error: None,
            updated_at: None,
            cost: None,
            cost_error: None,
            cost_updated_at: None,
        }
    }

    pub fn status(&self, now: DateTime<Utc>, max_age_secs: u64) -> EntryStatus {
        if self.usage_error.is_some() {
            return EntryStatus::Errored;
        }
        let stale = match self.updated_at {
            None => true,
            Some(t) => (now - t).num_seconds() as u64 > max_age_secs,
        };
        if stale {
            EntryStatus::Stale
        } else {
            EntryStatus::Fresh
        }
    }

    /// Headline windows for Overview & Tray badge: excludes auxiliary MCP
    /// windows (`id == "zai-mcp"` or `title == "MCP"`) whenever at least one
    /// non-MCP window exists, falling back to all windows otherwise.
    fn headline_windows<'a>(&'a self, usage: &'a crate::models::Usage) -> Vec<&'a crate::models::RateWindow> {
        let is_mcp = |ex: &crate::models::ExtraWindow| {
            ex.id.as_deref() == Some("zai-mcp") || ex.title.as_deref() == Some("MCP")
        };
        let core: Vec<&crate::models::RateWindow> = [
            usage.primary.as_ref(),
            usage.secondary.as_ref(),
            usage.tertiary.as_ref(),
        ]
        .into_iter()
        .flatten()
        .chain(
            usage
                .extra_rate_windows
                .iter()
                .filter(|w| !is_mcp(w))
                .map(|w| &w.window),
        )
        .collect();
        if !core.is_empty() {
            core
        } else {
            usage.extra_rate_windows.iter().map(|w| &w.window).collect()
        }
    }

    /// Min "% left" over every live headline window of non-errored entries;
    /// None when this provider has nothing live (error or empty).
    /// Tightest window as (left%, used%) — tray badge payload.
    pub fn tightest(&self) -> Option<(u8, f64)> {
        if self.usage_error.is_some() {
            return None;
        }
        let mut best: Option<(u8, f64)> = None;
        for entry in &self.entries {
            if entry.has_error() {
                continue;
            }
            let Some(usage) = &entry.usage else {
                continue;
            };
            for w in self.headline_windows(usage) {
                let left = remaining_percent(w);
                if best.is_none() || left < best.unwrap().0 {
                    best = Some((left, w.used_percent));
                }
            }
        }
        best
    }

    pub fn tightest_left(&self) -> Option<u8> {
        self.tightest().map(|(left, _)| left)
    }

    /// Unique rate-window labels across non-errored entries, preserving order.
    pub fn available_window_labels(&self) -> Vec<String> {
        let mut labels = Vec::new();
        for entry in &self.entries {
            if entry.has_error() {
                continue;
            }
            for (label, _) in entry.display_windows() {
                if !labels.iter().any(|l: &String| l.eq_ignore_ascii_case(&label)) {
                    labels.push(label);
                }
            }
        }
        labels
    }

    /// Look up `(left%, used%)` for a preferred window label (case-insensitive),
    /// falling back to `self.tightest()` when `preferred_label` is absent, `"auto"`,
    /// or not present in current entries. Returns `None` if errored or empty.
    pub fn window_metric(&self, preferred_label: Option<&str>) -> Option<(u8, f64)> {
        if self.usage_error.is_some() {
            return None;
        }
        if let Some(pref) = preferred_label.map(str::trim) {
            if !pref.is_empty() && !pref.eq_ignore_ascii_case("auto") {
                for entry in &self.entries {
                    if entry.has_error() {
                        continue;
                    }
                    for (label, w) in entry.display_windows() {
                        if label.eq_ignore_ascii_case(pref) {
                            return Some((remaining_percent(w), w.used_percent));
                        }
                    }
                }
            }
        }
        self.tightest()
    }
}

#[derive(Debug, Default)]
pub struct Store {
    pub providers: BTreeMap<String, ProviderSnapshot>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheFile {
    version: u32,
    providers: BTreeMap<String, ProviderSnapshot>,
}

impl Store {
    pub fn apply_usage(&mut self, provider: &str, result: &Result<Vec<UsageEntry>, CliError>) {
        let snap = self
            .providers
            .entry(provider.to_string())
            .or_insert_with(|| ProviderSnapshot::new(provider));
        match result {
            Ok(entries) => {
                snap.entries = entries.clone();
                snap.usage_error = None;
                snap.updated_at = Some(Utc::now());
            }
            Err(e) => {
                snap.usage_error = Some(e.to_string());
            }
        }
    }

    pub fn apply_cost(&mut self, provider: &str, result: &Result<Vec<CostEntry>, CliError>) {
        let snap = self
            .providers
            .entry(provider.to_string())
            .or_insert_with(|| ProviderSnapshot::new(provider));
        match result {
            Ok(entries) => {
                snap.cost = entries.first().cloned();
                snap.cost_error = None;
                snap.cost_updated_at = Some(Utc::now());
            }
            Err(e) => {
                snap.cost_error = Some(e.to_string());
            }
        }
    }

    /// Store-wide min remaining. Kept as public API (tray uses `tightest()`
    /// which also carries used%); tests pin this view.
    #[allow(dead_code)]
    pub fn tightest_left(&self) -> Option<u8> {
        self.providers
            .values()
            .filter_map(|s| s.tightest_left())
            .min()
    }

    /// Store-wide tightest window (left%, used%).
    #[allow(dead_code)]
    pub fn tightest(&self) -> Option<(u8, f64)> {
        self.providers
            .values()
            .filter_map(|s| s.tightest())
            .min_by_key(|(left, _)| *left)
    }

    pub fn save_cache(&self, path: &Path) -> std::io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = CacheFile {
            version: CACHE_VERSION,
            providers: self.providers.clone(),
        };
        let text = serde_json::to_string(&file)
            .map_err(|e| std::io::Error::other(format!("serialize cache: {e}")))?;
        // Atomic write (kill mid-write must not lose last-good data) + 0600:
        // the cache can carry account identity strings from CLI output.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
        std::fs::rename(&tmp, path)
    }

    pub fn load_cache(path: &Path) -> Store {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Store::default();
        };
        let Ok(file) = serde_json::from_str::<CacheFile>(&text) else {
            tracing::warn!(path = %path.display(), "corrupt cache — starting empty");
            return Store::default();
        };
        if file.version != CACHE_VERSION {
            tracing::warn!(version = file.version, "unknown cache version — starting empty");
            return Store::default();
        }
        Store {
            providers: file.providers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{parse_cost, parse_usage};
    use std::path::PathBuf;

    const AG: &str = include_str!("../samples/antigravity.json");
    const AG_COST: &str = include_str!("../samples/antigravity-cost.json");

    fn now() -> DateTime<Utc> {
        Utc::now()
    }

    fn tmpfile(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "llm-watch-state-{tag}-{}-{}.json",
            std::process::id(),
            fastrand::u64(..)
        ));
        p
    }

    #[test]
    fn tightest_across_windows() {
        let mut store = Store::default();
        let usage = parse_usage(AG).unwrap();
        store.apply_usage("antigravity", &Ok(usage));
        // Windows remaining: gemini-5h 97, gemini-weekly 94, 3p-5h 100, 3p-weekly 98.
        // Tightest = lowest remaining = 94 (gemini weekly, 6.24% used).
        assert_eq!(store.tightest_left(), Some(94));
        let (left, used) = store.tightest().expect("tightest present");
        assert_eq!(left, 94);
        assert!((used - 6.239384412765503).abs() < 1e-6, "used = {used}");
    }

    #[test]
    fn partial_failure_keeps_live_windows() {
        let mut store = Store::default();
        store.apply_usage("antigravity", &Ok(parse_usage(AG).unwrap()));
        store.apply_usage("claude", &Err(CliError::NonZero {
            stderr: "Missing Current session.".into(),
        }));
        let ag = store.providers.get("antigravity").unwrap();
        assert_eq!(ag.tightest_left(), Some(94));
        let cl = store.providers.get("claude").unwrap();
        assert_eq!(cl.status(now(), 300), EntryStatus::Errored);
        assert_eq!(cl.tightest_left(), None);
        assert_eq!(store.tightest_left(), Some(94));
    }

    #[test]
    fn stale_marking() {
        let mut snap = ProviderSnapshot::new("zai");
        snap.updated_at = Some(now() - chrono::Duration::seconds(400));
        assert_eq!(snap.status(now(), 300), EntryStatus::Stale);
        snap.updated_at = Some(now() - chrono::Duration::seconds(10));
        assert_eq!(snap.status(now(), 300), EntryStatus::Fresh);
        snap.usage_error = Some("boom".into());
        assert_eq!(snap.status(now(), 300), EntryStatus::Errored);
    }

    #[test]
    fn no_data_is_not_fresh() {
        let snap = ProviderSnapshot::new("zai");
        assert_eq!(snap.status(now(), 300), EntryStatus::Stale);
        assert_eq!(snap.tightest_left(), None);
    }

    #[test]
    fn cache_roundtrip() {
        let path = tmpfile("roundtrip");
        let mut store = Store::default();
        store.apply_usage("antigravity", &Ok(parse_usage(AG).unwrap()));
        store.apply_cost("antigravity", &Ok(parse_cost(AG_COST).unwrap()));
        store.save_cache(&path).unwrap();
        let loaded = Store::load_cache(&path);
        let ag = loaded.providers.get("antigravity").expect("provider present");
        assert_eq!(ag.cost.as_ref().unwrap().daily[0].total_tokens, 2_520_366);
        assert_eq!(ag.tightest_left(), Some(94));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn cache_corrupt_is_empty() {
        let path = tmpfile("corrupt");
        std::fs::write(&path, "{").unwrap();
        assert!(Store::load_cache(&path).providers.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn zai_overview_uses_token_quota_not_mcp() {
        let mut store = Store::default();
        let entries = crate::zai::parse_quota_response(include_str!("../samples/zai-quota-live.json")).unwrap();
        store.apply_usage("zai", &Ok(entries));
        let zai = store.providers.get("zai").unwrap();
        assert_eq!(zai.tightest_left(), Some(96));
    }

    #[test]
    fn cache_wrong_version_is_empty() {
        let path = tmpfile("version");
        std::fs::write(&path, r#"{"version":99,"providers":{}}"#).unwrap();
        assert!(Store::load_cache(&path).providers.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn window_metric_and_available_labels_for_antigravity_and_zai() {
        let mut store = Store::default();
        store.apply_usage("antigravity", &Ok(parse_usage(AG).unwrap()));
        let ag = store.providers.get("antigravity").unwrap();

        assert_eq!(
            ag.available_window_labels(),
            vec![
                "Gemini 5-hour",
                "Gemini weekly",
                "Claude/GPT 5-hour",
                "Claude/GPT weekly"
            ]
        );
        assert_eq!(ag.window_metric(Some("Gemini 5-hour")).map(|x| x.0), Some(97));
        assert_eq!(ag.window_metric(Some("gemini weekly")).map(|x| x.0), Some(94));
        assert_eq!(ag.window_metric(Some("Claude/GPT 5-hour")).map(|x| x.0), Some(100));
        assert_eq!(ag.window_metric(None).map(|x| x.0), Some(94));
        assert_eq!(ag.window_metric(Some("auto")).map(|x| x.0), Some(94));
        assert_eq!(ag.window_metric(Some("nonexistent")).map(|x| x.0), Some(94));

        let zai_entries =
            crate::zai::parse_quota_response(include_str!("../samples/zai-quota-live.json"))
                .unwrap();
        store.apply_usage("zai", &Ok(zai_entries));
        let zai = store.providers.get("zai").unwrap();
        assert_eq!(zai.available_window_labels(), vec!["5-hour", "MCP"]);
        assert_eq!(zai.window_metric(Some("5-hour")).map(|x| x.0), Some(96));
        assert_eq!(zai.window_metric(Some("MCP")).map(|x| x.0), Some(0));
    }
}
