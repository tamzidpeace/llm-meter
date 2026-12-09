//! Pure display helpers shared by the UI and the tray badge.
//! No GTK types here — everything is testable without a display.

use chrono::{DateTime, Datelike, Utc};

/// Human token counts: 1234 → "1.2K", 2_520_366 → "2.5M", 566_000_000 → "566M".
pub fn fmt_tokens(n: u64) -> String {
    const UNITS: [(u64, &str); 4] = [
        (1_000_000_000, "B"),
        (1_000_000, "M"),
        (1_000, "K"),
        (1, ""),
    ];
    for (unit, suffix) in UNITS {
        if n >= unit && unit > 1 {
            let v = n as f64 / unit as f64;
            let s = if v >= 100.0 {
                format!("{v:.0}")
            } else {
                let s = format!("{v:.1}");
                s.strip_suffix(".0").unwrap_or(&s).to_string()
            };
            return format!("{s}{suffix}");
        }
        if unit == 1 {
            return n.to_string();
        }
    }
    unreachable!()
}

/// Reset countdown like the macOS popover: "Resets in 2h 36m", "Resets in 4d 8h",
/// "Resets now". Epoch-zero or past resets render as "Resets now" (matches the
/// macOS screenshot's "Claude/GPT 5-hour 100% left · Resets now" row).
pub fn fmt_countdown(resets_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
    let Some(t) = resets_at else {
        return String::new();
    };
    if t.year() < 2000 || t <= now {
        return "Resets now".to_string();
    }
    let mins = ((t - now).num_seconds() + 59) / 60; // ceil to minutes
    let days = mins / 1440;
    let hours = (mins % 1440) / 60;
    let minutes = mins % 60;
    if days > 0 {
        if hours > 0 {
            format!("Resets in {days}d {hours}h")
        } else {
            format!("Resets in {days}d")
        }
    } else if hours > 0 {
        if minutes > 0 {
            format!("Resets in {hours}h {minutes}m")
        } else {
            format!("Resets in {hours}h")
        }
    } else {
        format!("Resets in {minutes}m")
    }
}

/// "Updated just now" / "Updated 12s ago" / "Updated 3m ago" / "Updated 2h ago".
pub fn fmt_updated_ago(updated_at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
    let Some(t) = updated_at else {
        return String::new();
    };
    let secs = (now - t).num_seconds().max(0);
    if secs < 15 {
        "Updated just now".to_string()
    } else if secs < 60 {
        format!("Updated {secs}s ago")
    } else if secs < 3600 {
        format!("Updated {}m ago", secs / 60)
    } else {
        format!("Updated {}h ago", secs / 3600)
    }
}

/// Human USD currency formatting: "$3.16", "$78.11", "$0.00".
pub fn fmt_usd(amount: f64) -> String {
    format!("${amount:.2}")
}

/// Reserve/pace caption beneath a quota bar, matching Screenshots 1 & 2.
pub fn fmt_pace_caption(
    used_percent: f64,
    window_minutes: Option<u32>,
    resets_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Option<String> {
    let resets = resets_at?;
    if resets.year() < 2000 || resets <= now {
        return None;
    }
    let total_mins = window_minutes? as f64;
    if total_mins <= 0.0 {
        return None;
    }
    let remaining_secs = (resets - now).num_seconds().max(0) as f64;
    let total_secs = total_mins * 60.0;
    let remaining_pct = (100.0 - used_percent).clamp(0.0, 100.0);

    if remaining_pct <= 0.5 && remaining_secs > 86_400.0 {
        return Some("≈ 0% / day to last until reset".to_string());
    }

    let elapsed_secs = (total_secs - remaining_secs).max(0.0);
    let elapsed_frac = (elapsed_secs / total_secs).clamp(0.0, 1.0);
    let used_frac = (used_percent / 100.0).clamp(0.0, 1.0);

    if window_minutes >= Some(1440) && elapsed_frac < 0.02 {
        let remaining_days = (remaining_secs / 86_400.0).max(1.0);
        let per_day = (remaining_pct / remaining_days).round();
        return Some(format!("≈ {per_day:.0}% / day to last until reset"));
    }

    if elapsed_frac > 0.01 {
        let reserve = ((elapsed_frac - used_frac) * 100.0).round();
        if reserve >= 0.0 {
            return Some(format!("{reserve:.0}% in reserve · Lasts until reset"));
        } else {
            return Some(format!(
                "Exceeds pace by {:.0}% · Slow down to last",
                -reserve
            ));
        }
    }

    None
}

/// Fraction of the window duration still remaining `[0.0, 1.0]` for the pace
/// marker tick on quota bars (`None` if window length or reset time unknown).
pub fn expected_remaining_ratio(
    window_minutes: Option<u32>,
    resets_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Option<f64> {
    let resets = resets_at?;
    if resets.year() < 2000 || resets <= now {
        return None;
    }
    let total_mins = window_minutes? as f64;
    if total_mins <= 0.0 {
        return None;
    }
    let remaining_secs = (resets - now).num_seconds().max(0) as f64;
    let total_secs = total_mins * 60.0;
    Some((remaining_secs / total_secs).clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Warn,
    Critical,
}

/// Thresholds are on *used* percent (matching config.warn_percent /
/// critical_percent semantics): 2.9 used → Ok, 85 used (warn 80) → Warn.
pub fn status_color(used_percent: f64, warn: f64, critical: f64) -> Status {
    if used_percent >= critical {
        Status::Critical
    } else if used_percent >= warn {
        Status::Warn
    } else {
        Status::Ok
    }
}

/// (r, g, b) in 0..=1 for drawing: green / amber / red.
pub fn status_rgba(s: Status) -> (f64, f64, f64) {
    match s {
        Status::Ok => (0.30, 0.69, 0.31),
        Status::Warn => (0.95, 0.69, 0.18),
        Status::Critical => (0.84, 0.22, 0.22),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 9, 5, 0, 0).unwrap()
    }
    fn in_secs(secs: i64) -> Option<DateTime<Utc>> {
        Some(now() + chrono::Duration::seconds(secs))
    }

    #[test]
    fn token_formatting() {
        assert_eq!(fmt_tokens(0), "0");
        assert_eq!(fmt_tokens(999), "999");
        assert_eq!(fmt_tokens(1_234), "1.2K");
        assert_eq!(fmt_tokens(2_520_366), "2.5M");
        assert_eq!(fmt_tokens(566_000_000), "566M");
        assert_eq!(fmt_tokens(1_500_000_000), "1.5B");
        assert_eq!(fmt_tokens(950_000), "950K");
    }

    #[test]
    fn countdown_formatting() {
        assert_eq!(fmt_countdown(None, now()), "");
        assert_eq!(fmt_countdown(in_secs(-3600), now()), "Resets now");
        let epoch = DateTime::from_timestamp(0, 0).unwrap();
        assert_eq!(fmt_countdown(Some(epoch), now()), "Resets now");
        assert_eq!(fmt_countdown(in_secs(2 * 3600 + 36 * 60), now()), "Resets in 2h 36m");
        assert_eq!(fmt_countdown(in_secs(45 * 60), now()), "Resets in 45m");
        assert_eq!(fmt_countdown(in_secs(3600), now()), "Resets in 1h");
        assert_eq!(fmt_countdown(in_secs(4 * 86400 + 8 * 3600), now()), "Resets in 4d 8h");
        assert_eq!(fmt_countdown(in_secs(35 * 86400), now()), "Resets in 35d");
    }

    #[test]
    fn updated_ago_formatting() {
        assert_eq!(fmt_updated_ago(None, now()), "");
        assert_eq!(fmt_updated_ago(in_secs(-10), now()), "Updated just now");
        assert_eq!(fmt_updated_ago(in_secs(-30), now()), "Updated 30s ago");
        assert_eq!(fmt_updated_ago(in_secs(-180), now()), "Updated 3m ago");
        assert_eq!(fmt_updated_ago(in_secs(-7200), now()), "Updated 2h ago");
    }

    #[test]
    fn status_thresholds_on_used_percent() {
        assert_eq!(status_color(2.9, 80.0, 95.0), Status::Ok);
        assert_eq!(status_color(79.9, 80.0, 95.0), Status::Ok);
        assert_eq!(status_color(80.0, 80.0, 95.0), Status::Warn);
        assert_eq!(status_color(94.9, 80.0, 95.0), Status::Warn);
        assert_eq!(status_color(95.0, 80.0, 95.0), Status::Critical);
    }

    #[test]
    fn status_colors_are_distinct() {
        let (r, g, b) = status_rgba(Status::Ok);
        let (r2, g2, b2) = status_rgba(Status::Warn);
        let (r3, g3, b3) = status_rgba(Status::Critical);
        assert!((r, g, b) != (r2, g2, b2) && (r2, g2, b2) != (r3, g3, b3));
    }

    #[test]
    fn usd_formatting() {
        assert_eq!(fmt_usd(0.0), "$0.00");
        assert_eq!(fmt_usd(3.162), "$3.16");
        assert_eq!(fmt_usd(78.114), "$78.11");
    }

    #[test]
    fn pace_caption_reserve_and_exhausted() {
        // 50% through 5-hour window, only 10% used -> 40% in reserve.
        let cap = fmt_pace_caption(10.0, Some(300), in_secs(150 * 60), now()).unwrap();
        assert_eq!(cap, "40% in reserve · Lasts until reset");

        // 0% remaining with >1 day left -> 0% / day
        let cap2 = fmt_pace_caption(100.0, Some(43200), in_secs(10 * 86400), now()).unwrap();
        assert_eq!(cap2, "≈ 0% / day to last until reset");

        // Epoch-zero -> None
        let epoch = DateTime::from_timestamp(0, 0).unwrap();
        assert_eq!(fmt_pace_caption(0.0, Some(300), Some(epoch), now()), None);
    }
}
