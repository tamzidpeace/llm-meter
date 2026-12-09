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
}
