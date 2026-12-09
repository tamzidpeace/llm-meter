//! Native Rust client for z.ai / GLM (ZCode) monitor APIs.
//!
//! Replaces the crashing `codexbar` v0.85.0 z.ai path with direct HTTPS calls
//! to `api.z.ai/api/monitor/usage/{quota/limit,model-usage}` while reading
//! existing keys from env, `~/.config/llm-watch/secrets.toml`, legacy
//! `~/.config/llm-meter/secrets.toml`, or `~/.config/codexbar/config.json`.
//! `~/.config/codexbar/config.json`.

use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::Deserialize;

use crate::cli::CliError;
use crate::models::{
    CostEntry, DailyCost, ExtraWindow, HourlyPoint, ModelBreakdown, QuotaDetail, RateWindow,
    Totals, Usage, UsageEntry,
};

const QUOTA_URL: &str = "https://api.z.ai/api/monitor/usage/quota/limit";
const MODEL_USAGE_URL: &str = "https://api.z.ai/api/monitor/usage/model-usage";

#[derive(Debug, Deserialize, serde::Serialize, Default)]
struct SecretsFile {
    #[serde(default)]
    zai: ZaiSecret,
}

#[derive(Debug, Deserialize, serde::Serialize, Default)]
struct ZaiSecret {
    #[serde(default)]
    api_key: Option<String>,
}

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn secrets_path() -> PathBuf {
    home_dir().join(".config/llm-watch/secrets.toml")
}

fn legacy_secrets_path() -> PathBuf {
    home_dir().join(".config/llm-meter/secrets.toml")
}

fn codexbar_config_path() -> PathBuf {
    home_dir().join(".config/codexbar/config.json")
}

/// Resolve the z.ai API key in order:
/// 1. `Z_AI_API_KEY` environment variable
/// 2. `~/.config/llm-watch/secrets.toml`
/// 3. `~/.config/llm-meter/secrets.toml` (legacy fallback)
/// 4. `~/.config/codexbar/config.json` (read-only fallback)
pub fn load_api_key() -> Option<String> {
    if let Ok(k) = std::env::var("Z_AI_API_KEY") {
        let trimmed = k.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    if let Some(k) = load_from_secrets_file(&secrets_path()) {
        return Some(k);
    }
    if let Some(k) = load_from_secrets_file(&legacy_secrets_path()) {
        return Some(k);
    }
    load_from_codexbar_json(&codexbar_config_path())
}

/// Report where the active z.ai key is loaded from without exposing the secret.
pub fn key_source() -> Option<&'static str> {
    if std::env::var("Z_AI_API_KEY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
    {
        return Some("environment");
    }
    if load_from_secrets_file(&secrets_path()).is_some() {
        return Some("llm-watch secrets");
    }
    if load_from_secrets_file(&legacy_secrets_path()).is_some() {
        return Some("legacy llm-meter secrets");
    }
    if load_from_codexbar_json(&codexbar_config_path()).is_some() {
        return Some("codexbar config");
    }
    None
}

fn load_from_secrets_file(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let parsed: SecretsFile = toml::from_str(&text).ok()?;
    parsed
        .zai
        .api_key
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn load_from_codexbar_json(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    let providers = val.get("providers")?.as_array()?;
    for pr in providers {
        if pr.get("id").and_then(|v| v.as_str()) == Some("zai") {
            if let Some(k) = pr.get("apiKey").and_then(|v| v.as_str()) {
                let k = k.trim();
                if !k.is_empty() {
                    return Some(k.to_string());
                }
            }
        }
    }
    None
}

/// Atomically persist the z.ai API key to `~/.config/llm-watch/secrets.toml` (0600).
pub fn save_api_key(key: &str) -> std::io::Result<()> {
    save_api_key_to(&secrets_path(), key)
}

fn save_api_key_to(path: &std::path::Path, key: &str) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| toml::from_str::<SecretsFile>(&t).ok())
        .unwrap_or_default();
    file.zai.api_key = Some(key.trim().to_string());
    let text = toml::to_string_pretty(&file)
        .map_err(|e| std::io::Error::other(format!("serialize secrets: {e}")))?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    std::fs::rename(&tmp, path)
}

pub fn build_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

#[derive(Debug, Deserialize)]
struct ApiEnvelope<T> {
    #[serde(default)]
    code: Option<i64>,
    #[serde(default)]
    msg: Option<String>,
    #[serde(default)]
    success: Option<bool>,
    #[serde(default)]
    data: Option<T>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuotaData {
    #[serde(default)]
    limits: Vec<QuotaLimit>,
    #[serde(default)]
    level: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuotaLimit {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    unit: Option<u32>,
    #[serde(default)]
    number: Option<u32>,
    #[serde(default)]
    usage: Option<u64>,
    #[serde(default)]
    remaining: Option<u64>,
    #[serde(default)]
    percentage: Option<f64>,
    #[serde(default)]
    next_reset_time: Option<i64>,
    #[serde(default)]
    usage_details: Vec<ToolUsageDetail>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolUsageDetail {
    model_code: String,
    #[serde(default)]
    usage: u64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelUsageData {
    #[serde(rename = "x_time", default)]
    x_time: Vec<String>,
    #[serde(default)]
    model_call_count: Vec<Option<u64>>,
    #[serde(default)]
    tokens_usage: Vec<Option<u64>>,
    #[serde(default)]
    total_usage: Option<TotalUsageData>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TotalUsageData {
    #[serde(default)]
    total_model_call_count: Option<u64>,
    #[serde(default)]
    total_tokens_usage: Option<u64>,
    #[serde(default)]
    model_summary_list: Vec<SummaryModel>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SummaryModel {
    model_name: String,
    #[serde(default)]
    total_tokens: u64,
}

fn capitalize_first(s: &str) -> String {
    let trimmed = s.trim();
    let mut c = trimmed.to_string();
    if let Some(first) = c.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    c
}

pub fn parse_quota_response(json: &str) -> Result<Vec<UsageEntry>, CliError> {
    let env: ApiEnvelope<QuotaData> =
        serde_json::from_str(json).map_err(|e| CliError::Parse(format!("z.ai quota JSON: {e}")))?;
    if env.success == Some(false) || (env.code.is_some() && env.code != Some(200)) {
        return Err(CliError::NonZero {
            stderr: env
                .msg
                .unwrap_or_else(|| "z.ai API returned an error".to_string()),
        });
    }
    let data = env
        .data
        .ok_or_else(|| CliError::Parse("z.ai quota response missing data".into()))?;

    let mut token_window: Option<ExtraWindow> = None;
    let mut mcp_window: Option<ExtraWindow> = None;
    let mut extra_other: Vec<ExtraWindow> = Vec::new();
    let mut token_detail: Option<QuotaDetail> = None;
    let mut mcp_detail: Option<QuotaDetail> = None;
    let mut tool_rows: Vec<QuotaDetail> = Vec::new();

    for lim in &data.limits {
        let used = lim.percentage.unwrap_or(0.0).clamp(0.0, 100.0);
        let resets_at = lim.next_reset_time.and_then(DateTime::from_timestamp_millis);

        if lim.kind == "TOKENS_LIMIT" {
            let mins = match (lim.unit, lim.number) {
                (Some(3), Some(n)) => Some(n * 60),
                _ => Some(300),
            };
            token_window = Some(ExtraWindow {
                title: Some("5-hour".to_string()),
                id: Some("zai-5h".to_string()),
                window: RateWindow {
                    used_percent: used,
                    window_minutes: mins,
                    resets_at,
                    reset_description: None,
                },
            });
            token_detail = Some(QuotaDetail {
                label: "Token quota".to_string(),
                value: format!("{used:.0}% used"),
                subtext: None,
            });
        } else if lim.kind == "TIME_LIMIT" {
            mcp_window = Some(ExtraWindow {
                title: Some("MCP".to_string()),
                id: Some("zai-mcp".to_string()),
                window: RateWindow {
                    used_percent: used,
                    window_minutes: Some(43_200),
                    resets_at,
                    reset_description: None,
                },
            });
            let subtext = match (lim.usage, lim.remaining) {
                (Some(u), Some(r)) => Some(format!("{u} limit · {r} remaining")),
                _ => None,
            };
            mcp_detail = Some(QuotaDetail {
                label: "MCP quota".to_string(),
                value: format!("{used:.0}% used"),
                subtext,
            });
            for td in &lim.usage_details {
                tool_rows.push(QuotaDetail {
                    label: td.model_code.clone(),
                    value: td.usage.to_string(),
                    subtext: None,
                });
            }
        } else {
            extra_other.push(ExtraWindow {
                title: Some(lim.kind.clone()),
                id: None,
                window: RateWindow {
                    used_percent: used,
                    window_minutes: None,
                    resets_at,
                    reset_description: None,
                },
            });
        }
    }

    let mut details = Vec::new();
    if let Some(d) = token_detail {
        details.push(d);
    }
    if let Some(d) = mcp_detail {
        details.push(d);
    }
    details.extend(tool_rows);

    let mut windows = Vec::new();
    if let Some(w) = token_window {
        windows.push(w);
    }
    if let Some(w) = mcp_window {
        windows.push(w);
    }
    windows.extend(extra_other);

    let plan_name = data
        .level
        .as_deref()
        .map(capitalize_first)
        .filter(|s| !s.is_empty());

    Ok(vec![UsageEntry {
        provider: "zai".to_string(),
        source: Some("api".to_string()),
        rate_window_labels: None,
        usage: Some(Usage {
            primary: None,
            secondary: None,
            tertiary: None,
            extra_rate_windows: windows,
            updated_at: Some(Utc::now()),
            identity: None,
            plan_name: plan_name.clone(),
            quota_details: details,
        }),
        plan_name,
        error: None,
    }])
}

fn parse_model_usage_data(json: &str) -> Result<ModelUsageData, CliError> {
    let env: ApiEnvelope<ModelUsageData> = serde_json::from_str(json)
        .map_err(|e| CliError::Parse(format!("z.ai model-usage JSON: {e}")))?;
    if env.success == Some(false) || (env.code.is_some() && env.code != Some(200)) {
        return Err(CliError::NonZero {
            stderr: env
                .msg
                .unwrap_or_else(|| "z.ai model-usage API error".to_string()),
        });
    }
    env.data
        .ok_or_else(|| CliError::Parse("z.ai model-usage missing data".into()))
}

fn sorted_models(data: &ModelUsageData) -> Vec<ModelBreakdown> {
    let mut out: Vec<ModelBreakdown> = data
        .total_usage
        .as_ref()
        .map(|t| {
            t.model_summary_list
                .iter()
                .filter(|m| m.total_tokens > 0)
                .map(|m| ModelBreakdown {
                    model_name: m.model_name.clone(),
                    total_tokens: m.total_tokens,
                    cost: None,
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens).then_with(|| a.model_name.cmp(&b.model_name)));
    out
}

pub fn parse_cost_responses(
    hourly_json: Option<&str>,
    daily_json: &str,
) -> Result<Vec<CostEntry>, CliError> {
    let daily_data = parse_model_usage_data(daily_json)?;
    let hourly_data = hourly_json.and_then(|j| parse_model_usage_data(j).ok());

    let daily_models = sorted_models(&daily_data);
    let top_model = daily_models.first().map(|m| m.model_name.clone());

    let mut daily = Vec::new();
    for (idx, ts) in daily_data.x_time.iter().enumerate() {
        let date_str = ts.split_whitespace().next().unwrap_or(ts);
        let Ok(date) = NaiveDate::parse_from_str(date_str, "%Y-%m-%d") else {
            continue;
        };
        let tokens = daily_data
            .tokens_usage
            .get(idx)
            .and_then(|v| *v)
            .unwrap_or(0);
        let reqs = daily_data
            .model_call_count
            .get(idx)
            .and_then(|v| *v)
            .unwrap_or(0);
        let model_breakdowns = if let Some(ref tm) = top_model {
            if tokens > 0 {
                vec![ModelBreakdown {
                    model_name: tm.clone(),
                    total_tokens: tokens,
                    cost: None,
                }]
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        daily.push(DailyCost {
            date,
            total_tokens: tokens,
            input_tokens: 0,
            output_tokens: 0,
            cache_read_tokens: 0,
            cache_creation_tokens: 0,
            reasoning_tokens: 0,
            model_breakdowns,
            total_cost: None,
            requests: Some(reqs),
        });
    }

    let (hourly, hourly_models) = if let Some(h) = hourly_data {
        let pts = h
            .x_time
            .iter()
            .enumerate()
            .map(|(idx, ts)| {
                let label = ts
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or(ts.as_str())
                    .to_string();
                let tokens = h.tokens_usage.get(idx).and_then(|v| *v).unwrap_or(0);
                let requests = h.model_call_count.get(idx).and_then(|v| *v).unwrap_or(0);
                HourlyPoint {
                    label,
                    tokens,
                    requests,
                }
            })
            .collect();
        let mods = sorted_models(&h);
        (pts, mods)
    } else {
        (Vec::new(), Vec::new())
    };

    let total_tokens = daily_data
        .total_usage
        .as_ref()
        .and_then(|t| t.total_tokens_usage)
        .or_else(|| Some(daily.iter().map(|d| d.total_tokens).sum()));
    let total_requests = daily_data
        .total_usage
        .as_ref()
        .and_then(|t| t.total_model_call_count);

    Ok(vec![CostEntry {
        daily,
        totals: Some(Totals {
            total_tokens,
            input_tokens: None,
            output_tokens: None,
            cache_read_tokens: None,
            cache_creation_tokens: None,
            reasoning_tokens: None,
            coverage: None,
            total_cost: None,
        }),
        last30_days_tokens: total_tokens,
        coverage: None,
        currency_code: Some("USD".to_string()),
        updated_at: Some(Utc::now()),
        session_tokens: None,
        session_cost_usd: None,
        last30_days_cost_usd: None,
        history_days: Some(30),
        projects: Vec::new(),
        hourly,
        hourly_models,
        daily_models,
        total_requests,
    }])
}

async fn get_authed_text(
    client: &reqwest::Client,
    url: &str,
    query: Option<&[(&str, String)]>,
    key: &str,
) -> Result<String, CliError> {
    let mut req = client
        .get(url)
        .header("Authorization", format!("Bearer {key}"))
        .header("Accept", "application/json");
    if let Some(q) = query {
        req = req.query(q);
    }
    let resp = req.send().await.map_err(|e| CliError::Io(e.to_string()))?;
    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| CliError::Io(e.to_string()))?;
    if !status.is_success() {
        return Err(CliError::NonZero {
            stderr: format!("z.ai HTTP {}: {}", status.as_u16(), body.trim()),
        });
    }
    Ok(body)
}

pub async fn fetch_usage(client: &reqwest::Client, key: &str) -> Result<Vec<UsageEntry>, CliError> {
    let body = get_authed_text(client, QUOTA_URL, None, key).await?;
    parse_quota_response(&body)
}

pub async fn fetch_cost(
    client: &reqwest::Client,
    key: &str,
    days: u32,
) -> Result<Vec<CostEntry>, CliError> {
    let now = Local::now();
    let end_str = now.format("%Y-%m-%d %H:%M:%S").to_string();
    let hourly_start = (now - chrono::Duration::hours(24))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let daily_start = (now - chrono::Duration::days(i64::from(days.saturating_sub(1))))
        .format("%Y-%m-%d 00:00:00")
        .to_string();

    let h_q = [("startTime", hourly_start), ("endTime", end_str.clone())];
    let d_q = [("startTime", daily_start), ("endTime", end_str)];

    let (hourly_res, daily_res) = tokio::join!(
        get_authed_text(client, MODEL_USAGE_URL, Some(&h_q), key),
        get_authed_text(client, MODEL_USAGE_URL, Some(&d_q), key),
    );
    let daily_json = daily_res?;
    let hourly_json = hourly_res.ok();
    parse_cost_responses(hourly_json.as_deref(), &daily_json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::remaining_percent;

    const ZAI_QUOTA: &str = include_str!("../samples/zai-quota-live.json");
    const ZAI_MODEL_USAGE: &str = include_str!("../samples/zai-model-usage-live.json");

    #[test]
    fn parses_live_zai_quota() {
        let entries = parse_quota_response(ZAI_QUOTA).expect("parse zai quota");
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.provider, "zai");
        assert_eq!(e.plan_label(), Some("Lite"));
        let windows = e.display_windows();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].0, "5-hour");
        assert_eq!(remaining_percent(windows[0].1), 96);
        assert_eq!(windows[1].0, "MCP");
        assert_eq!(remaining_percent(windows[1].1), 0);

        let details = &e.usage.as_ref().unwrap().quota_details;
        assert_eq!(details.len(), 5);
        assert_eq!(details[0].label, "Token quota");
        assert_eq!(details[0].value, "4% used");
        assert_eq!(details[1].label, "MCP quota");
        assert_eq!(details[1].subtext.as_deref(), Some("100 limit · 0 remaining"));
        assert_eq!(details[2].label, "search-prime");
        assert_eq!(details[2].value, "96");
    }

    #[test]
    fn parses_live_zai_model_usage() {
        let entries = parse_cost_responses(None, ZAI_MODEL_USAGE).expect("parse zai cost");
        assert_eq!(entries.len(), 1);
        let c = &entries[0];
        assert_eq!(c.last30_days_tokens, Some(861_840_349));
        assert_eq!(c.total_requests, Some(5918));
        assert_eq!(c.daily.len(), 2);
        assert_eq!(c.daily[1].total_tokens, 111_450_204);
        // GLM-4.5 has 0 tokens and must be filtered out; remaining 3 sorted desc.
        let names: Vec<&str> = c.daily_models.iter().map(|m| m.model_name.as_str()).collect();
        assert_eq!(names, ["GLM-5.3-Flash", "GLM-5.3", "GLM-5.4"]);
    }

    #[test]
    fn secrets_file_roundtrip_and_codexbar_fallback() {
        let dir = std::env::temp_dir().join(format!(
            "llm-watch-zai-test-{}-{}",
            std::process::id(),
            fastrand::u64(..)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let sec = dir.join("secrets.toml");
        save_api_key_to(&sec, "secret-123").unwrap();
        assert_eq!(load_from_secrets_file(&sec).as_deref(), Some("secret-123"));

        let cb = dir.join("config.json");
        std::fs::write(
            &cb,
            r#"{"providers":[{"id":"claude","enabled":true},{"id":"zai","enabled":true,"apiKey":"cb-456"}]}"#,
        )
        .unwrap();
        assert_eq!(load_from_codexbar_json(&cb).as_deref(), Some("cb-456"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    #[ignore]
    async fn live_zai_smoke_test() {
        let key = load_api_key().expect("z.ai key configured locally");
        let client = build_http_client();
        let usage = fetch_usage(&client, &key).await.expect("live z.ai usage");
        assert!(!usage.is_empty());
        assert_eq!(usage[0].provider, "zai");
        assert!(!usage[0].display_windows().is_empty());
        let cost = fetch_cost(&client, &key, 30).await.expect("live z.ai cost");
        assert!(!cost.is_empty());
        assert!(!cost[0].daily.is_empty());
        assert!(!cost[0].hourly.is_empty());
    }
}
