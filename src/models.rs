//! Serde models for `codexbar usage/cost --format json` output and pure helpers on them.
//!
//! Shapes verified against live CLI v0.85.0 fixtures in `samples/` (see REPORT.md §4).
//! Unknown JSON fields are ignored on purpose so upstream additions don't break parsing.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageEntry {
    pub provider: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub rate_window_labels: Option<RateWindowLabels>,
    #[serde(default)]
    pub usage: Option<Usage>,
    #[serde(default)]
    pub plan_name: Option<String>,
    #[serde(default)]
    pub error: Option<ErrorInfo>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateWindowLabels {
    #[serde(default)]
    pub primary: Option<String>,
    #[serde(default)]
    pub secondary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    #[serde(default)]
    pub primary: Option<RateWindow>,
    #[serde(default)]
    pub secondary: Option<RateWindow>,
    #[serde(default)]
    pub tertiary: Option<RateWindow>,
    #[serde(default)]
    pub extra_rate_windows: Vec<ExtraWindow>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub identity: Option<serde_json::Value>,
    #[serde(default)]
    pub plan_name: Option<String>,
    #[serde(default)]
    pub quota_details: Vec<QuotaDetail>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaDetail {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub subtext: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraWindow {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
    pub window: RateWindow,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateWindow {
    pub used_percent: f64,
    #[serde(default)]
    pub window_minutes: Option<u32>,
    #[serde(default)]
    pub resets_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub reset_description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorInfo {
    #[serde(default)]
    pub code: Option<i64>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HourlyPoint {
    pub label: String,
    #[serde(default)]
    pub tokens: u64,
    #[serde(default)]
    pub requests: u64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCost {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub daily: Vec<DailyCost>,
    #[serde(default)]
    pub model_breakdowns: Vec<ModelBreakdown>,
}

impl ProjectCost {
    pub fn display_name(&self) -> String {
        if let Some(n) = self.name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return n.to_string();
        }
        if let Some(p) = self.path.as_deref() {
            if let Some(base) = std::path::Path::new(p).file_name().and_then(|s| s.to_str()) {
                if !base.is_empty() {
                    return base.to_string();
                }
            }
            return p.to_string();
        }
        "Unknown project".to_string()
    }

    pub fn total_tokens(&self) -> u64 {
        let daily_sum: u64 = self.daily.iter().map(|d| d.total_tokens).sum();
        if daily_sum > 0 {
            daily_sum
        } else {
            self.model_breakdowns.iter().map(|m| m.total_tokens).sum()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CostEntry {
    #[serde(default)]
    pub daily: Vec<DailyCost>,
    #[serde(default)]
    pub totals: Option<Totals>,
    #[serde(default)]
    pub last30_days_tokens: Option<u64>,
    #[serde(default)]
    pub coverage: Option<Coverage>,
    #[serde(default)]
    pub currency_code: Option<String>,
    #[serde(default)]
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub session_tokens: Option<u64>,
    #[serde(rename = "sessionCostUSD", default)]
    pub session_cost_usd: Option<f64>,
    #[serde(rename = "last30DaysCostUSD", default)]
    pub last30_days_cost_usd: Option<f64>,
    #[serde(default)]
    pub history_days: Option<u32>,
    #[serde(default)]
    pub projects: Vec<ProjectCost>,
    #[serde(default)]
    pub hourly: Vec<HourlyPoint>,
    #[serde(default)]
    pub hourly_models: Vec<ModelBreakdown>,
    #[serde(default)]
    pub daily_models: Vec<ModelBreakdown>,
    #[serde(default)]
    pub total_requests: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyCost {
    pub date: NaiveDate,
    pub total_tokens: u64,
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_read_tokens: u64,
    #[serde(default)]
    pub cache_creation_tokens: u64,
    #[serde(default)]
    pub reasoning_tokens: u64,
    #[serde(default)]
    pub model_breakdowns: Vec<ModelBreakdown>,
    #[serde(default)]
    pub total_cost: Option<f64>,
    #[serde(default)]
    pub requests: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelBreakdown {
    pub model_name: String,
    pub total_tokens: u64,
    #[serde(default)]
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    #[serde(default)]
    pub total_tokens: Option<u64>,
    #[serde(default)]
    pub input_tokens: Option<u64>,
    #[serde(default)]
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub cache_read_tokens: Option<u64>,
    #[serde(default)]
    pub cache_creation_tokens: Option<u64>,
    #[serde(default)]
    pub reasoning_tokens: Option<u64>,
    #[serde(default)]
    pub coverage: Option<Coverage>,
    #[serde(default)]
    pub total_cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    #[serde(default)]
    pub unpriced: Option<u64>,
    #[serde(default)]
    pub priced: Option<u64>,
    #[serde(default)]
    pub unmetered: Option<u64>,
    #[serde(default)]
    pub estimated: Option<u64>,
}

impl UsageEntry {
    /// Whether the CLI reported a fetch/parse error for this entry.
    pub fn has_error(&self) -> bool {
        self.error.is_some()
    }

    /// Plan label (e.g. "Lite") — checked at entry level and inside `usage`.
    pub fn plan_label(&self) -> Option<&str> {
        self.plan_name
            .as_deref()
            .or_else(|| self.usage.as_ref()?.plan_name.as_deref())
    }

    /// Deduplicated display rate windows: if `extra_rate_windows` is non-empty,
    /// omit `primary`/`secondary`/`tertiary` whenever an extra window already
    /// carries the same `(resets_at, used_percent)` so providers like Antigravity
    /// render 4 windows instead of 6.
    pub fn display_windows(&self) -> Vec<(String, &RateWindow)> {
        let Some(usage) = &self.usage else {
            return Vec::new();
        };
        let labels = self.rate_window_labels.as_ref();
        let matches_extra = |w: &RateWindow| -> bool {
            usage.extra_rate_windows.iter().any(|ex| {
                ex.window.resets_at == w.resets_at
                    && (ex.window.used_percent - w.used_percent).abs() < 0.05
            })
        };

        let mut rows: Vec<(String, &RateWindow)> = Vec::new();
        if let Some(w) = &usage.primary {
            if usage.extra_rate_windows.is_empty() || !matches_extra(w) {
                let lbl = labels
                    .and_then(|l| l.primary.clone())
                    .unwrap_or_else(|| "Primary".to_string());
                rows.push((lbl, w));
            }
        }
        if let Some(w) = &usage.secondary {
            if usage.extra_rate_windows.is_empty() || !matches_extra(w) {
                let lbl = labels
                    .and_then(|l| l.secondary.clone())
                    .unwrap_or_else(|| "Secondary".to_string());
                rows.push((lbl, w));
            }
        }
        if let Some(w) = &usage.tertiary {
            if usage.extra_rate_windows.is_empty() || !matches_extra(w) {
                rows.push(("Tertiary".to_string(), w));
            }
        }
        for ex in &usage.extra_rate_windows {
            let lbl = ex.title.clone().unwrap_or_else(|| "Quota".to_string());
            rows.push((lbl, &ex.window));
        }
        rows
    }

    /// Best-effort human account label from `usage.identity`
    /// (email/user/username/name), else None.
    pub fn account_label(&self) -> Option<String> {
        let id = self.usage.as_ref()?.identity.as_ref()?;
        match id {
            serde_json::Value::String(s) => {
                let s = s.trim();
                (!s.is_empty()).then(|| s.to_string())
            }
            serde_json::Value::Object(map) => ["email", "user", "username", "name"]
                .iter()
                .find_map(|k| map.get(*k).and_then(|v| v.as_str()))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            _ => None,
        }
    }
}

/// Remaining quota for a window, as rendered ("42% left").
pub fn remaining_percent(w: &RateWindow) -> u8 {
    (100.0 - w.used_percent).round().clamp(0.0, 100.0) as u8
}

/// Per-model token totals across all daily entries, sorted desc.
#[allow(dead_code)]
pub fn aggregate_models(entries: &[CostEntry]) -> Vec<(String, u64)> {
    aggregate_models_with_cost(entries)
        .into_iter()
        .map(|(name, tokens, _)| (name, tokens))
        .collect()
}

/// Per-model token totals + optional USD cost, preferring `daily_models` when
/// explicitly supplied (e.g. z.ai summary) and otherwise summing `daily[].model_breakdowns`.
pub fn aggregate_models_with_cost(entries: &[CostEntry]) -> Vec<(String, u64, Option<f64>)> {
    let mut totals: std::collections::BTreeMap<String, (u64, Option<f64>)> =
        std::collections::BTreeMap::new();
    for entry in entries {
        if !entry.daily_models.is_empty() {
            for m in &entry.daily_models {
                if m.total_tokens == 0 {
                    continue;
                }
                let e = totals.entry(m.model_name.clone()).or_insert((0, None));
                e.0 += m.total_tokens;
                if let Some(c) = m.cost {
                    e.1 = Some(e.1.unwrap_or(0.0) + c);
                }
            }
            continue;
        }
        for day in &entry.daily {
            for m in &day.model_breakdowns {
                if m.total_tokens == 0 {
                    continue;
                }
                let e = totals.entry(m.model_name.clone()).or_insert((0, None));
                e.0 += m.total_tokens;
                if let Some(c) = m.cost {
                    e.1 = Some(e.1.unwrap_or(0.0) + c);
                }
            }
        }
    }
    let mut out: Vec<(String, u64, Option<f64>)> = totals
        .into_iter()
        .map(|(k, (t, c))| (k, t, c))
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecentWindowSummary {
    pub title: String,
    pub range: String,
    pub tokens: u64,
    pub cost_usd: Option<f64>,
}

/// Group `cost.daily` into 3 rolling 7-day buckets (`Current window`,
/// `Previous window`, `2 windows ago`) for the Antigravity-style Recent windows card.
pub fn recent_weekly_windows(cost: &CostEntry, now: DateTime<Utc>) -> Vec<RecentWindowSummary> {
    if cost.daily.is_empty() {
        return Vec::new();
    }
    let anchor = now.date_naive();
    let labels = ["Current window", "Previous window", "2 windows ago"];
    let mut out = Vec::new();

    for (idx, title) in labels.iter().enumerate() {
        let end = anchor - chrono::Duration::days((idx as i64) * 7);
        let start = end - chrono::Duration::days(6);
        let mut tokens = 0u64;
        let mut cost_sum = 0.0f64;
        let mut has_cost = false;
        for d in &cost.daily {
            if d.date >= start && d.date <= end {
                tokens += d.total_tokens;
                if let Some(c) = crate::pricing::estimate_daily_cost(d) {
                    cost_sum += c;
                    has_cost = true;
                }
            }
        }
        if tokens > 0 || idx == 0 {
            let range = format!("{} – {}", start.format("%b %-d"), end.format("%b %-d"));
            out.push(RecentWindowSummary {
                title: (*title).to_string(),
                range,
                tokens,
                cost_usd: has_cost.then_some(cost_sum),
            });
        }
    }
    out
}

/// Best-available 30-day USD total (CLI-reported or estimated from daily rows).
pub fn total_30d_cost_usd(cost: &CostEntry) -> Option<f64> {
    if let Some(c) = cost.last30_days_cost_usd {
        if c > 0.0 {
            return Some(c);
        }
    }
    if let Some(c) = cost.totals.as_ref().and_then(|t| t.total_cost) {
        if c > 0.0 {
            return Some(c);
        }
    }
    let mut sum = 0.0f64;
    let mut any = false;
    for d in &cost.daily {
        if let Some(c) = crate::pricing::estimate_daily_cost(d) {
            sum += c;
            any = true;
        }
    }
    if any {
        Some(sum)
    } else if !cost.daily_models.is_empty() {
        let est: f64 = cost
            .daily_models
            .iter()
            .map(|m| m.cost.unwrap_or_else(|| crate::pricing::estimate_model_tokens_cost(&m.model_name, m.total_tokens)))
            .sum();
        (est > 0.0).then_some(est)
    } else {
        None
    }
}

pub fn parse_usage(json: &str) -> Result<Vec<UsageEntry>, serde_json::Error> {
    serde_json::from_str(json)
}

pub fn parse_cost(json: &str) -> Result<Vec<CostEntry>, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANTIGRAVITY: &str = include_str!("../samples/antigravity.json");
    const CLAUDE: &str = include_str!("../samples/claude.json");
    const ZAI: &str = include_str!("../samples/zai.json");
    const AG_COST: &str = include_str!("../samples/antigravity-cost.json");

    #[test]
    fn parses_antigravity_usage_fixture() {
        let entries = parse_usage(ANTIGRAVITY).expect("parse");
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.provider, "antigravity");
        assert!(!e.has_error());
        let u = e.usage.as_ref().unwrap();
        assert_eq!(u.extra_rate_windows.len(), 4);
        let titles: Vec<_> = u
            .extra_rate_windows
            .iter()
            .map(|w| w.title.clone().unwrap())
            .collect();
        assert_eq!(
            titles,
            ["Gemini 5-hour", "Gemini weekly", "Claude/GPT 5-hour", "Claude/GPT weekly"]
        );
        let gem5h = &u.extra_rate_windows[0].window;
        assert!((gem5h.used_percent - 2.9274046421051025).abs() < 1e-9);
        assert_eq!(gem5h.window_minutes, Some(300));
        assert_eq!(
            gem5h.resets_at.unwrap().to_rfc3339(),
            "2026-12-09T07:13:27+00:00"
        );
        assert_eq!(remaining_percent(gem5h), 97);
        let labels = e.rate_window_labels.as_ref().unwrap();
        assert_eq!(labels.primary.as_deref(), Some("Gemini Models"));
        assert_eq!(labels.secondary.as_deref(), Some("Claude and GPT"));
        // Fixture identity is {"providerID":"antigravity"} — no human label present.
        assert_eq!(e.account_label(), None);
    }

    #[test]
    fn parses_claude_error_entry() {
        let entries = parse_usage(CLAUDE).expect("parse");
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert!(e.has_error());
        let err = e.error.as_ref().unwrap();
        assert_eq!(
            err.message.as_deref(),
            Some("Could not parse Claude usage: Missing Current session.")
        );
        assert!(e.usage.is_none());
    }

    #[test]
    fn parses_zai_error_entry() {
        let entries = parse_usage(ZAI).expect("parse");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].provider, "zai");
        assert_eq!(
            entries[0].error.as_ref().unwrap().kind.as_deref(),
            Some("provider")
        );
    }

    #[test]
    fn parses_antigravity_cost_fixture() {
        let entries = parse_cost(AG_COST).expect("parse");
        assert_eq!(entries.len(), 1);
        let c = &entries[0];
        assert_eq!(c.daily.len(), 1);
        let d = &c.daily[0];
        assert_eq!(d.date, NaiveDate::from_ymd_opt(2026, 12, 9).unwrap());
        assert_eq!(d.total_tokens, 2_520_366);
        assert_eq!(d.model_breakdowns.len(), 1);
        assert_eq!(d.model_breakdowns[0].model_name, "gemini-4-hydrogen");
        assert_eq!(d.model_breakdowns[0].total_tokens, 2_520_366);
        let cov = c.coverage.as_ref().unwrap();
        assert_eq!(cov.unpriced, Some(45));
        assert_eq!(cov.priced, Some(0));
        assert_eq!(c.last30_days_tokens, Some(2_520_366));
    }

    /// Provisional z.ai success shape derived from upstream CodexBar docs/Swift
    /// source — the live-shape validation gate lands in Task 10 once the API key
    /// is set (design doc, builder-check outcome #2).
    #[test]
    fn parses_provisional_zai_success_shape() {
        let json = r#"[{
            "provider": "zai", "source": "api", "planName": "Lite",
            "usage": {
                "primary": {"usedPercent": 42.0, "windowMinutes": 300,
                             "resetsAt": "2026-12-09T09:00:00Z"},
                "extraRateWindows": [
                    {"title": "MCP", "id": "zai-mcp",
                     "window": {"usedPercent": 10.0, "windowMinutes": 10080}}
                ],
                "updatedAt": "2026-12-09T05:00:00Z",
                "identity": {"email": "tamjedpeace@gmail.com"}
            }
        }]"#;
        let entries = parse_usage(json).expect("parse");
        let e = &entries[0];
        let u = e.usage.as_ref().unwrap();
        assert_eq!(e.plan_label(), Some("Lite"));
        assert_eq!(e.account_label().as_deref(), Some("tamjedpeace@gmail.com"));
        assert_eq!(remaining_percent(u.primary.as_ref().unwrap()), 58);
        assert_eq!(u.extra_rate_windows[0].title.as_deref(), Some("MCP"));
    }

    #[test]
    fn tolerates_unknown_fields() {
        let doctored = ANTIGRAVITY.replace(
            r#"[{"rateWindowLabels""#,
            r#"[{"futureField":{"x":1},"rateWindowLabels""#,
        );
        assert!(parse_usage(&doctored).is_ok(), "unknown fields must be ignored");
    }

    #[test]
    fn antigravity_display_windows_deduplicates_primary_secondary() {
        let entries = parse_usage(ANTIGRAVITY).expect("parse");
        let rows = entries[0].display_windows();
        let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Gemini 5-hour",
                "Gemini weekly",
                "Claude/GPT 5-hour",
                "Claude/GPT weekly"
            ]
        );
    }

    #[test]
    fn remaining_percent_clamps() {
        let mk = |used: f64| RateWindow {
            used_percent: used,
            window_minutes: None,
            resets_at: None,
            reset_description: None,
        };
        assert_eq!(remaining_percent(&mk(0.0)), 100);
        assert_eq!(remaining_percent(&mk(0.4)), 100); // rounds
        assert_eq!(remaining_percent(&mk(150.0)), 0);
    }
}
