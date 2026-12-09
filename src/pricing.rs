//! Public-API fallback pricing estimator (USD per 1M tokens) for Notion Idea #164
//! when CLI output omits priced dollar amounts.

use crate::models::DailyCost;

#[derive(Debug, Clone, Copy)]
struct RateCard {
    input_per_m: f64,
    output_per_m: f64,
    cache_read_per_m: f64,
}

const FALLBACK_RATE: RateCard = RateCard {
    input_per_m: 1.00,
    output_per_m: 4.00,
    cache_read_per_m: 0.20,
};

fn rate_for_model(model: &str) -> RateCard {
    let m = model.to_ascii_lowercase();
    if m.contains("opus") {
        RateCard {
            input_per_m: 15.0,
            output_per_m: 75.0,
            cache_read_per_m: 1.50,
        }
    } else if m.contains("sonnet") {
        RateCard {
            input_per_m: 3.0,
            output_per_m: 15.0,
            cache_read_per_m: 0.30,
        }
    } else if m.contains("haiku") {
        RateCard {
            input_per_m: 0.80,
            output_per_m: 4.0,
            cache_read_per_m: 0.08,
        }
    } else if m.contains("gemini-4-hydrogen")
        || m.contains("gemini-2.5-flash")
        || m.contains("flash")
    {
        RateCard {
            input_per_m: 0.15,
            output_per_m: 0.60,
            cache_read_per_m: 0.04,
        }
    } else if m.contains("gemini-2.5-pro")
        || m.contains("gemini-3")
        || m.contains("gemini-4-neon")
        || m.contains("gemini-4")
    {
        RateCard {
            input_per_m: 1.25,
            output_per_m: 10.0,
            cache_read_per_m: 0.31,
        }
    } else if m.contains("glm-5") || m.contains("glm-4") {
        RateCard {
            input_per_m: 0.50,
            output_per_m: 2.00,
            cache_read_per_m: 0.10,
        }
    } else if m.contains("gpt-4o")
        || m.contains("gpt-5")
        || m.contains("o3")
        || m.contains("codex")
    {
        RateCard {
            input_per_m: 2.50,
            output_per_m: 10.0,
            cache_read_per_m: 1.25,
        }
    } else if m.contains("deepseek") {
        RateCard {
            input_per_m: 0.27,
            output_per_m: 1.10,
            cache_read_per_m: 0.07,
        }
    } else {
        FALLBACK_RATE
    }
}

/// Estimate USD cost for a single model given token count using blended average
/// when input/output split isn't available.
pub fn estimate_model_tokens_cost(model: &str, total_tokens: u64) -> f64 {
    let rate = rate_for_model(model);
    // Conservative blend when only aggregate tokens are known (~75% input/cache, 25% output).
    let blended_per_m = rate.input_per_m * 0.75 + rate.output_per_m * 0.25;
    (total_tokens as f64 / 1_000_000.0) * blended_per_m
}

/// Estimate daily USD cost: prefer CLI-reported `total_cost`, then sum of
/// `model_breakdowns[].cost`, else compute from token counts using the top
/// model's rate card (or fallback rate).
pub fn estimate_daily_cost(day: &DailyCost) -> Option<f64> {
    if let Some(c) = day.total_cost {
        if c > 0.0 {
            return Some(c);
        }
    }

    let breakdown_sum: f64 = day.model_breakdowns.iter().filter_map(|m| m.cost).sum();
    if breakdown_sum > 0.0 {
        return Some(breakdown_sum);
    }

    if day.total_tokens == 0 {
        return None;
    }

    let top_model = day
        .model_breakdowns
        .iter()
        .max_by_key(|m| m.total_tokens)
        .map(|m| m.model_name.as_str())
        .unwrap_or("");
    let rate = rate_for_model(top_model);

    let detailed = day.input_tokens + day.output_tokens + day.cache_read_tokens + day.reasoning_tokens;
    if detailed > 0 {
        let input_cost = (day.input_tokens as f64 / 1_000_000.0) * rate.input_per_m;
        let output_cost =
            ((day.output_tokens + day.reasoning_tokens) as f64 / 1_000_000.0) * rate.output_per_m;
        let cache_cost = (day.cache_read_tokens as f64 / 1_000_000.0) * rate.cache_read_per_m;
        Some(input_cost + output_cost + cache_cost)
    } else {
        Some(estimate_model_tokens_cost(top_model, day.total_tokens))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ModelBreakdown;
    use chrono::NaiveDate;

    fn base_day() -> DailyCost {
        DailyCost {
            date: NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
            total_tokens: 1_000_000,
            input_tokens: 500_000,
            output_tokens: 100_000,
            cache_read_tokens: 400_000,
            cache_creation_tokens: 0,
            reasoning_tokens: 0,
            model_breakdowns: vec![],
            total_cost: None,
            requests: None,
        }
    }

    #[test]
    fn prefers_cli_total_cost() {
        let mut day = base_day();
        day.total_cost = Some(3.16);
        assert!((estimate_daily_cost(&day).unwrap() - 3.16).abs() < 1e-9);
    }

    #[test]
    fn sums_model_breakdown_costs() {
        let mut day = base_day();
        day.model_breakdowns = vec![
            ModelBreakdown {
                model_name: "a".into(),
                total_tokens: 500,
                cost: Some(0.60),
            },
            ModelBreakdown {
                model_name: "b".into(),
                total_tokens: 500,
                cost: Some(0.96),
            },
        ];
        assert!((estimate_daily_cost(&day).unwrap() - 1.56).abs() < 1e-9);
    }

    #[test]
    fn estimates_from_token_split_for_known_model() {
        let mut day = base_day();
        day.model_breakdowns = vec![ModelBreakdown {
            model_name: "claude-sonnet-4".into(),
            total_tokens: 1_000_000,
            cost: None,
        }];
        // 0.5M * 3 + 0.1M * 15 + 0.4M * 0.30 = 1.5 + 1.5 + 0.12 = 3.12
        let est = estimate_daily_cost(&day).unwrap();
        assert!((est - 3.12).abs() < 1e-6);
    }

    #[test]
    fn zero_tokens_returns_none() {
        let mut day = base_day();
        day.total_tokens = 0;
        day.input_tokens = 0;
        day.output_tokens = 0;
        day.cache_read_tokens = 0;
        assert_eq!(estimate_daily_cost(&day), None);
    }
}
