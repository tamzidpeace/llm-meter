//! One provider page: account sections with quota rows, status/error cards,
//! and a cost strip (token-first per builder-call #1; the chart lands in T9).

use gtk4 as gtk;
use gtk::prelude::*;

use crate::chart;
use crate::fmt;
use crate::models::UsageEntry;
use crate::state::{EntryStatus, ProviderSnapshot};
use crate::ui::cards::{error_card, remedy_hint, status_line};
use crate::ui::quota::{account_section, quota_row, window_label, Slot};
use crate::ui::display_name;

pub struct ProviderPage {
    provider: String,
    root: gtk::ScrolledWindow,
    status: gtk::Label,
    body: gtk::Box,
}

impl ProviderPage {
    pub fn new(provider: &str) -> Self {
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();

        let title = gtk::Label::builder()
            .label(&display_name(provider))
            .halign(gtk::Align::Start)
            .build();
        title.add_css_class("title-3");
        content.append(&title);

        let status = status_line("Waiting for first refresh…");
        content.append(&status);

        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .build();
        content.append(&body);

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&content)
            .build();

        Self {
            provider: provider.to_string(),
            root,
            status,
            body,
        }
    }

    pub fn root(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    pub fn set_refreshing(&self) {
        self.status.set_label("Refreshing…");
    }

    pub fn apply(
        &self,
        snap: &ProviderSnapshot,
        now: chrono::DateTime<chrono::Utc>,
        warn: f64,
        critical: f64,
        max_age_secs: u64,
    ) {
        // Rebuild the body; title + status label above it stay in place.
        while let Some(child) = self.body.first_child() {
            self.body.remove(&child);
        }

        // Status line
        match snap.status(now, max_age_secs) {
            EntryStatus::Errored => {
                let msg = snap
                    .usage_error
                    .clone()
                    .unwrap_or_else(|| "unknown error".into());
                let hint = remedy_hint(&self.provider, &msg);
                self.body.append(&error_card("Couldn't fetch usage", &msg, hint));
                self.status.set_label("");
            }
            EntryStatus::Stale => {
                let mut t = fmt::fmt_updated_ago(snap.updated_at, now);
                if !t.is_empty() {
                    t.push_str(" · stale");
                }
                self.status.set_label(&if t.is_empty() { "No data yet".into() } else { t });
            }
            EntryStatus::Fresh => {
                let t = fmt::fmt_updated_ago(snap.updated_at, now);
                self.status
                    .set_label(&if t.is_empty() { "No data yet".into() } else { t });
            }
        }

        // Quota sections: one per usage entry (per-account).
        let entries = snap.entries.clone();
        let live: Vec<&UsageEntry> = entries.iter().filter(|e| !e.has_error()).collect();
        for (idx, entry) in live.iter().enumerate() {
            let Some(usage) = &entry.usage else { continue };
            let (section, body) =
                account_section(entry.account_label().as_deref(), idx);
            let labels = entry.rate_window_labels.as_ref();

            let mut rows: Vec<(String, &crate::models::RateWindow)> = Vec::new();
            if let Some(w) = &usage.primary {
                rows.push((window_label(Slot::Primary, None, labels), w));
            }
            if let Some(w) = &usage.secondary {
                rows.push((window_label(Slot::Secondary, None, labels), w));
            }
            if let Some(w) = &usage.tertiary {
                rows.push((window_label(Slot::Tertiary, None, labels), w));
            }
            for extra in &usage.extra_rate_windows {
                rows.push((
                    window_label(Slot::Primary, extra.title.as_deref(), None),
                    &extra.window,
                ));
            }

            for (label, w) in rows {
                let countdown = fmt::fmt_countdown(w.resets_at, now);
                body.append(&quota_row(
                    &label,
                    crate::models::remaining_percent(w),
                    &countdown,
                    w.used_percent,
                    warn,
                    critical,
                ));
            }

            self.body.append(&section);
        }

        // CLI-reported error entries (exit-0 JSON, error field set) get their
        // own cards — spec Goal 5 / Review Focus 3: never a blank fresh tab.
        for entry in entries.iter().filter(|e| e.has_error()) {
            let msg = entry
                .error
                .as_ref()
                .and_then(|e| e.message.clone())
                .unwrap_or_else(|| "unknown provider error".into());
            self.body.append(&error_card(
                "Provider error",
                &msg,
                remedy_hint(&self.provider, &msg),
            ));
        }

        // Cost strip (tokens-first; dollar amounts only where the CLI prices them).
        if let Some(cost) = &snap.cost {
            let strip = self.cost_strip(cost);
            self.body.append(&strip);

            if cost.daily.is_empty() {
                self.body.append(&status_line("No token history yet"));
            } else {
                let readout = status_line("");
                let chart = chart::DailyTokenChart::new(readout.clone());
                chart.set_daily(&cost.daily);
                self.body.append(chart.upcast_ref::<gtk::Widget>());
                self.body.append(&readout);
                self.body.append(&chart::model_breakdown_rows(std::slice::from_ref(cost)));
            }
        } else if let Some(err) = &snap.cost_error {
            let l = status_line(&format!("cost unavailable: {err}"));
            self.body.append(&l);
        }
    }

    fn cost_strip(&self, cost: &crate::models::CostEntry) -> gtk::Widget {
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_top(12)
            .margin_bottom(12)
            .margin_start(12)
            .margin_end(12)
            .build();
        box_.add_css_class("card");

        let header = gtk::Box::builder().spacing(8).build();
        let h = gtk::Label::builder()
            .label("Tokens")
            .halign(gtk::Align::Start)
            .build();
        h.add_css_class("heading");
        header.append(&h);

        let unpriced = matches!(
            &cost.coverage,
            Some(c) if c.unpriced.unwrap_or(0) > 0 && c.priced.unwrap_or(0) == 0
        );
        if unpriced {
            let badge = gtk::Label::builder()
                .label("token-only · unpriced")
                .halign(gtk::Align::End)
                .hexpand(true)
                .build();
            badge.add_css_class("unpriced-badge");
            header.append(&badge);
        }
        box_.append(&header);

        let today = cost
            .daily
            .iter()
            .max_by_key(|d| d.date)
            .map(|d| fmt::fmt_tokens(d.total_tokens))
            .unwrap_or_else(|| "0".into());
        let l30 = cost
            .last30_days_tokens
            .map(fmt::fmt_tokens)
            .unwrap_or_else(|| "—".into());

        let grid = gtk::Box::builder().spacing(24).build();
        for (k, v) in [("Today", today.as_str()), ("30d", l30.as_str())] {
            let cell = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(2)
                .build();
            let kl = gtk::Label::builder().label(k).halign(gtk::Align::Start).build();
            kl.add_css_class("dim");
            let vl = gtk::Label::builder()
                .label(v)
                .halign(gtk::Align::Start)
                .build();
            vl.add_css_class("heading");
            cell.append(&kl);
            cell.append(&vl);
            grid.append(&cell);
        }
        box_.append(&grid);

        box_.upcast()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static GTK: std::sync::Once = std::sync::Once::new();

    fn gtk_once() {
        GTK.call_once(|| gtk::init().expect("gtk init for tests"));
    }

    /// Review Critical 2: CLI-reported error entries (exit-0 JSON with an
    /// error field — samples/claude.json shape) must render an error card,
    /// never a blank fresh-looking tab.
    #[test]
    fn error_entry_renders_card_not_blank() {
        gtk_once();
        let page = ProviderPage::new("claude");
        let mut snap = ProviderSnapshot::new("claude");
        snap.entries = crate::models::parse_usage(include_str!("../../samples/claude.json")).unwrap();
        snap.updated_at = Some(chrono::Utc::now());
        page.apply(&snap, chrono::Utc::now(), 80.0, 95.0, 300);

        let needle = "Missing Current session";
        assert!(
            find_label(page.root().upcast_ref::<gtk::Widget>(), needle),
            "error entry message '{needle}' must render somewhere in the page"
        );
    }

    fn find_label(widget: &gtk::Widget, needle: &str) -> bool {
        if let Some(label) = widget.dynamic_cast_ref::<gtk::Label>() {
            if label.text().contains(needle) {
                return true;
            }
        }
        let mut hit = false;
        let mut child = widget.first_child();
        while let Some(c) = child {
            hit = hit || find_label(&c, needle);
            child = c.next_sibling();
        }
        hit
    }
}
