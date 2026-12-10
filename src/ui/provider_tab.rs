//! One provider page (compact CodexBar-density layout): vector logo + title +
//! plan badge, flat quota rows with pace ticks & captions, QUOTA DETAILS,
//! HOURLY TOKENS, Tokens & Cost 2×2 grid, daily chart, Recent windows,
//! per-model breakdown, Projects · 30d, and Usage Dashboard row.

use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;

use crate::chart;
use crate::fmt;
use crate::icons::provider_icon_widget;
use crate::models::{recent_weekly_windows, total_30d_cost_usd, CostEntry, UsageEntry};
use crate::pricing::estimate_daily_cost;
use crate::providers::{accent_rgb, dashboard_url, display_name};
use crate::state::{EntryStatus, ProviderSnapshot};
use crate::ui::cards::{error_card, remedy_hint, status_line};
use crate::ui::provider_bar_class;
use crate::ui::quota::{account_section, quota_row};

pub struct ProviderPage {
    provider: String,
    root: gtk::ScrolledWindow,
    plan_badge: gtk::Label,
    status: gtk::Label,
    account_hdr: gtk::Label,
    body: gtk::Box,
    on_select_tray_window: Rc<dyn Fn(&str, Option<String>)>,
}

impl ProviderPage {
    #[allow(dead_code)]
    pub fn new(provider: &str) -> Self {
        Self::with_tray_window(provider, Rc::new(|_, _| {}))
    }

    pub fn with_tray_window(
        provider: &str,
        on_select_tray_window: Rc<dyn Fn(&str, Option<String>)>,
    ) -> Self {
        Self::build(provider, on_select_tray_window)
    }

    #[allow(dead_code)]
    pub fn with_refresh(provider: &str, _on_refresh: Rc<dyn Fn(&str)>) -> Self {
        Self::new(provider)
    }

    fn build(
        provider: &str,
        on_select_tray_window: Rc<dyn Fn(&str, Option<String>)>,
    ) -> Self {
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_top(10)
            .margin_bottom(8)
            .margin_start(12)
            .margin_end(12)
            .build();

        let title_row = gtk::Box::builder().spacing(7).build();
        title_row.append(&provider_icon_widget(provider, 18, None));

        let title = gtk::Label::builder()
            .label(&display_name(provider))
            .halign(gtk::Align::Start)
            .build();
        title.add_css_class("overlay-title");
        title_row.append(&title);

        let plan_badge = gtk::Label::builder()
            .label("")
            .halign(gtk::Align::End)
            .hexpand(true)
            .visible(false)
            .build();
        plan_badge.add_css_class("plan-badge");
        title_row.append(&plan_badge);
        content.append(&title_row);

        let sub_row = gtk::Box::builder().spacing(6).build();
        let status = status_line("Waiting for first refresh…");
        let account_hdr = gtk::Label::builder()
            .label("")
            .halign(gtk::Align::End)
            .hexpand(true)
            .visible(false)
            .build();
        account_hdr.add_css_class("dim");
        sub_row.append(&status);
        sub_row.append(&account_hdr);
        content.append(&sub_row);

        let body = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .build();
        content.append(&body);

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .propagate_natural_height(true)
            .max_content_height(crate::ui::window::responsive_max_body_height())
            .vexpand(true)
            .child(&content)
            .build();

        Self {
            provider: provider.to_string(),
            root,
            plan_badge,
            status,
            account_hdr,
            body,
            on_select_tray_window,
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
        selected_tray_window: Option<&str>,
        now: chrono::DateTime<chrono::Utc>,
        warn: f64,
        critical: f64,
        max_age_secs: u64,
    ) {
        while let Some(child) = self.body.first_child() {
            self.body.remove(&child);
        }

        let plan = snap.entries.iter().find_map(|e| e.plan_label());
        if let Some(p) = plan {
            self.plan_badge.set_label(p);
            self.plan_badge.set_visible(true);
        } else {
            self.plan_badge.set_visible(false);
        }

        let live: Vec<&UsageEntry> = snap.entries.iter().filter(|e| !e.has_error()).collect();
        if live.len() == 1 {
            if let Some(acc) = live[0].account_label() {
                self.account_hdr.set_label(&acc);
                self.account_hdr.set_visible(true);
            } else {
                self.account_hdr.set_visible(false);
            }
        } else {
            self.account_hdr.set_visible(false);
        }

        // Status line
        match snap.status(now, max_age_secs) {
            EntryStatus::Errored => {
                let msg = snap
                    .usage_error
                    .clone()
                    .unwrap_or_else(|| "unknown error".into());
                let hint = remedy_hint(&self.provider, &msg);
                self.body
                    .append(&error_card("Couldn't fetch usage", &msg, hint));
                self.status.set_label("");
            }
            EntryStatus::Stale => {
                let mut t = fmt::fmt_updated_ago(snap.updated_at, now);
                if !t.is_empty() {
                    t.push_str(" · stale");
                }
                self.status.set_label(&if t.is_empty() {
                    "No data yet".into()
                } else {
                    t
                });
            }
            EntryStatus::Fresh => {
                let t = fmt::fmt_updated_ago(snap.updated_at, now);
                self.status.set_label(&if t.is_empty() {
                    "No data yet".into()
                } else {
                    t
                });
            }
        }

        let accent = accent_rgb(&self.provider);
        let bar_class = provider_bar_class(&self.provider);

        // Quota sections: one per live usage entry.
        let total_live = live.len();
        for (idx, entry) in live.iter().enumerate() {
            let Some(usage) = &entry.usage else {
                continue;
            };
            self.body.append(&hairline());
            let acct = if total_live > 1 {
                entry.account_label()
            } else {
                None
            };
            let (section, body) = account_section(acct.as_deref(), idx, total_live);
            for (label, w) in entry.display_windows() {
                let countdown = fmt::fmt_countdown(w.resets_at, now);
                let pace = fmt::fmt_pace_caption(w.used_percent, w.window_minutes, w.resets_at, now);
                let expected = fmt::expected_remaining_ratio(w.window_minutes, w.resets_at, now);
                body.append(&quota_row(
                    &label,
                    crate::models::remaining_percent(w),
                    &countdown,
                    w.used_percent,
                    warn,
                    critical,
                    pace.as_deref(),
                    accent,
                    expected,
                ));
            }
            self.body.append(&section);

            if !usage.quota_details.is_empty() {
                self.body.append(&hairline());
                self.body.append(&self.quota_details_section(&usage.quota_details));
            }
        }

        let labels = snap.available_window_labels();
        if !labels.is_empty() {
            self.body.append(&hairline());
            self.body
                .append(&self.tray_metric_selector_section(&labels, selected_tray_window));
        }

        // CLI-reported error entries render explicit error cards.
        for entry in snap.entries.iter().filter(|e| e.has_error()) {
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

        // Hourly + daily tokens / cost sections.
        if let Some(cost) = &snap.cost {
            if !cost.hourly.is_empty() {
                self.body.append(&hairline());
                self.body.append(&self.hourly_section(cost, accent));
            }

            self.body.append(&hairline());
            self.body.append(&self.cost_strip(cost));

            if cost.daily.is_empty() {
                self.body.append(&status_line("No token history yet"));
            } else {
                let readout = status_line("");
                let chart = chart::DailyTokenChart::new(readout.clone(), accent);
                chart.set_daily(&cost.daily);
                self.body.append(chart.upcast_ref::<gtk::Widget>());
                self.body.append(&readout);

                let windows = recent_weekly_windows(cost, now);
                if !windows.is_empty() {
                    self.body.append(&hairline());
                    self.body.append(&self.recent_windows_section(&windows));
                }

                self.body.append(&hairline());
                self.body
                    .append(&chart::model_breakdown_rows(std::slice::from_ref(cost), bar_class));
            }

            if !cost.projects.is_empty() {
                self.body.append(&hairline());
                self.body.append(&self.projects_section(&cost.projects));
            }
        } else if let Some(err) = &snap.cost_error {
            let l = status_line(&format!("cost unavailable: {err}"));
            self.body.append(&l);
        }

        if let Some(dash) = self.dashboard_footer_row() {
            self.body.append(&hairline());
            self.body.append(&dash);
        }
    }

    fn tray_metric_selector_section(
        &self,
        labels: &[String],
        selected: Option<&str>,
    ) -> gtk::Widget {
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .margin_top(2)
            .margin_bottom(2)
            .build();

        let hdr = gtk::Label::builder()
            .label("TOP BAR METRIC")
            .halign(gtk::Align::Start)
            .build();
        hdr.add_css_class("section-caps");
        box_.append(&hdr);

        let flow = gtk::FlowBox::builder()
            .homogeneous(false)
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(6)
            .column_spacing(4)
            .row_spacing(4)
            .activate_on_single_click(false)
            .build();

        let active_matches_label = selected
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("auto"))
            .is_some_and(|sel| labels.iter().any(|l| l.eq_ignore_ascii_case(sel)));

        let add_pill = |label_text: &str, active: bool, target: Option<String>| {
            let btn = gtk::Button::builder().label(label_text).build();
            btn.add_css_class("flat");
            btn.add_css_class("metric-pill");
            if active {
                btn.add_css_class("metric-pill-active");
            }
            let cb = Rc::clone(&self.on_select_tray_window);
            let prov = self.provider.clone();
            btn.connect_clicked(move |_| {
                cb(&prov, target.clone());
            });
            flow.insert(&btn, -1);
        };

        add_pill("Auto", !active_matches_label, None);
        for lbl in labels {
            let is_active = selected
                .map(str::trim)
                .is_some_and(|sel| lbl.eq_ignore_ascii_case(sel));
            add_pill(lbl, is_active, Some(lbl.clone()));
        }

        box_.append(&flow);
        box_.upcast()
    }

    fn quota_details_section(&self, details: &[crate::models::QuotaDetail]) -> gtk::Widget {
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(3)
            .margin_top(2)
            .margin_bottom(2)
            .build();

        let hdr = gtk::Label::builder()
            .label("QUOTA DETAILS")
            .halign(gtk::Align::Start)
            .build();
        hdr.add_css_class("section-caps");
        box_.append(&hdr);

        for d in details {
            let row = gtk::Box::builder().spacing(8).build();
            let k = gtk::Label::builder()
                .label(&d.label)
                .halign(gtk::Align::Start)
                .build();
            k.add_css_class("compact-text");
            let v = gtk::Label::builder()
                .label(&d.value)
                .halign(gtk::Align::End)
                .hexpand(true)
                .build();
            v.add_css_class("quota-title");
            row.append(&k);
            row.append(&v);
            box_.append(&row);

            if let Some(sub) = &d.subtext {
                let s = gtk::Label::builder()
                    .label(sub)
                    .halign(gtk::Align::End)
                    .build();
                s.add_css_class("dim");
                box_.append(&s);
            }
        }

        box_.upcast()
    }

    fn hourly_section(&self, cost: &CostEntry, accent: (f64, f64, f64)) -> gtk::Widget {
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .margin_top(2)
            .margin_bottom(2)
            .build();

        let hdr = gtk::Label::builder()
            .label("HOURLY TOKENS")
            .halign(gtk::Align::Start)
            .build();
        hdr.add_css_class("section-caps");
        box_.append(&hdr);

        if !cost.hourly_models.is_empty() {
            box_.append(&chart::model_summary_rows(&cost.hourly_models));
        }

        let readout = status_line("");
        let h_chart = chart::DailyTokenChart::new(readout.clone(), accent);
        h_chart.set_hourly(&cost.hourly);
        box_.append(h_chart.upcast_ref::<gtk::Widget>());
        box_.append(&readout);

        box_.upcast()
    }

    fn cost_strip(&self, cost: &CostEntry) -> gtk::Widget {
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .margin_top(2)
            .margin_bottom(2)
            .build();

        let header = gtk::Box::builder().spacing(6).build();
        let h = gtk::Label::builder()
            .label("TOKENS & COST")
            .halign(gtk::Align::Start)
            .build();
        h.add_css_class("section-caps");
        header.append(&h);

        let cli_unpriced = matches!(
            &cost.coverage,
            Some(c) if c.unpriced.unwrap_or(0) > 0 && c.priced.unwrap_or(0) == 0
        );
        let has_cli_cost = cost.session_cost_usd.unwrap_or(0.0) > 0.0
            || cost.last30_days_cost_usd.unwrap_or(0.0) > 0.0
            || cost
                .totals
                .as_ref()
                .and_then(|t| t.total_cost)
                .unwrap_or(0.0)
                > 0.0;
        if cli_unpriced && !has_cli_cost {
            let badge = gtk::Label::builder()
                .label("est. API price")
                .halign(gtk::Align::End)
                .hexpand(true)
                .build();
            badge.add_css_class("unpriced-badge");
            header.append(&badge);
        }
        box_.append(&header);

        let latest_day = cost.daily.iter().max_by_key(|d| d.date);
        let today_val = latest_day
            .and_then(|d| {
                estimate_daily_cost(d)
                    .map(fmt::fmt_usd)
                    .or_else(|| Some(fmt::fmt_tokens(d.total_tokens)))
            })
            .unwrap_or_else(|| "0".into());

        let l30_usd = total_30d_cost_usd(cost);
        let l30_tok = cost
            .last30_days_tokens
            .or_else(|| cost.totals.as_ref().and_then(|t| t.total_tokens))
            .unwrap_or_else(|| cost.daily.iter().map(|d| d.total_tokens).sum());

        let row1 = gtk::Box::builder().spacing(16).homogeneous(true).build();
        let row2 = gtk::Box::builder().spacing(16).homogeneous(true).build();

        let d30_val = l30_usd
            .map(fmt::fmt_usd)
            .unwrap_or_else(|| fmt::fmt_tokens(l30_tok));
        for (k, v) in [("Today", today_val.as_str()), ("30d", d30_val.as_str())] {
            row1.append(&metric_cell(k, v));
        }
        box_.append(&row1);

        let tok_str = fmt::fmt_tokens(l30_tok);
        let req_str = cost
            .total_requests
            .map(fmt::fmt_tokens)
            .unwrap_or_else(|| "—".to_string());
        row2.append(&metric_cell("30d tokens", &tok_str));
        if cost.total_requests.is_some() {
            row2.append(&metric_cell("Requests", &req_str));
        } else if let Some(sess_tok) = cost.session_tokens {
            row2.append(&metric_cell("Session", &fmt::fmt_tokens(sess_tok)));
        }
        box_.append(&row2);

        box_.upcast()
    }

    fn recent_windows_section(&self, windows: &[crate::models::RecentWindowSummary]) -> gtk::Widget {
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(3)
            .margin_top(2)
            .margin_bottom(2)
            .build();

        let hdr = gtk::Label::builder()
            .label("RECENT WINDOWS")
            .halign(gtk::Align::Start)
            .build();
        hdr.add_css_class("section-caps");
        box_.append(&hdr);

        for w in windows {
            let row = gtk::Box::builder().spacing(8).build();
            let title = gtk::Label::builder()
                .label(&w.title)
                .halign(gtk::Align::Start)
                .build();
            title.add_css_class("quota-title");

            let right_text = match w.cost_usd {
                Some(c) if c > 0.0 => format!("≥ {} · ≥ {}", fmt::fmt_usd(c), fmt::fmt_tokens(w.tokens)),
                _ => fmt::fmt_tokens(w.tokens),
            };
            let val = gtk::Label::builder()
                .label(&right_text)
                .halign(gtk::Align::End)
                .hexpand(true)
                .build();
            val.add_css_class("quota-title");

            row.append(&title);
            row.append(&val);
            box_.append(&row);

            let range = gtk::Label::builder()
                .label(&w.range)
                .halign(gtk::Align::Start)
                .build();
            range.add_css_class("dim");
            box_.append(&range);
        }

        box_.upcast()
    }

    fn projects_section(&self, projects: &[crate::models::ProjectCost]) -> gtk::Widget {
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(3)
            .margin_top(2)
            .margin_bottom(2)
            .build();

        let hdr = gtk::Label::builder()
            .label("PROJECTS · 30D")
            .halign(gtk::Align::Start)
            .build();
        hdr.add_css_class("section-caps");
        box_.append(&hdr);

        let mut sorted: Vec<(&crate::models::ProjectCost, u64)> = projects
            .iter()
            .map(|p| (p, p.total_tokens()))
            .filter(|(_, t)| *t > 0)
            .collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1));

        for (proj, tokens) in sorted.into_iter().take(6) {
            let row = gtk::Box::builder().spacing(8).build();
            let name = gtk::Label::builder()
                .label(&proj.display_name())
                .halign(gtk::Align::Start)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            name.add_css_class("compact-text");
            let val = gtk::Label::builder()
                .label(&fmt::fmt_tokens(tokens))
                .halign(gtk::Align::End)
                .hexpand(true)
                .build();
            val.add_css_class("dim");
            row.append(&name);
            row.append(&val);
            box_.append(&row);
        }

        box_.upcast()
    }

    fn dashboard_footer_row(&self) -> Option<gtk::Widget> {
        let url = dashboard_url(&self.provider)?;
        let row_box = gtk::Box::builder().spacing(6).build();
        let lbl = gtk::Label::builder()
            .label("Usage Dashboard")
            .halign(gtk::Align::Start)
            .hexpand(true)
            .build();
        let arrow = gtk::Label::builder()
            .label("↗")
            .halign(gtk::Align::End)
            .build();
        arrow.add_css_class("dim");
        row_box.append(&lbl);
        row_box.append(&arrow);

        let btn = gtk::Button::builder().child(&row_box).build();
        btn.add_css_class("flat");
        btn.add_css_class("footer-row");
        btn.connect_clicked(move |_| {
            let _ = std::process::Command::new("xdg-open")
                .arg(url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        });
        Some(btn.upcast())
    }
}

fn hairline() -> gtk::Separator {
    let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    sep.add_css_class("hairline");
    sep
}

fn metric_cell(k: &str, v: &str) -> gtk::Box {
    let cell = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(0)
        .build();
    let kl = gtk::Label::builder()
        .label(k)
        .halign(gtk::Align::Start)
        .build();
    kl.add_css_class("dim");
    let vl = gtk::Label::builder()
        .label(v)
        .halign(gtk::Align::Start)
        .build();
    vl.add_css_class("quota-title");
    cell.append(&kl);
    cell.append(&vl);
    cell
}

#[cfg(test)]
mod tests {
    use super::*;

    static GTK: std::sync::Once = std::sync::Once::new();

    fn gtk_once() {
        GTK.call_once(|| gtk::init().expect("gtk init for tests"));
    }

    #[test]
    fn error_entry_and_tray_metric_pills_render() {
        gtk_once();
        let claude_page = ProviderPage::new("claude");
        let mut claude_snap = ProviderSnapshot::new("claude");
        claude_snap.entries =
            crate::models::parse_usage(include_str!("../../samples/claude.json")).unwrap();
        claude_snap.updated_at = Some(chrono::Utc::now());
        claude_page.apply(&claude_snap, None, chrono::Utc::now(), 80.0, 95.0, 300);

        let needle = "Missing Current session";
        assert!(
            find_label(claude_page.root().upcast_ref::<gtk::Widget>(), needle),
            "error entry message '{needle}' must render somewhere in the page"
        );

        let ag_page = ProviderPage::new("antigravity");
        let mut ag_snap = ProviderSnapshot::new("antigravity");
        ag_snap.entries =
            crate::models::parse_usage(include_str!("../../samples/antigravity.json")).unwrap();
        ag_snap.updated_at = Some(chrono::Utc::now());
        ag_page.apply(
            &ag_snap,
            Some("Gemini 5-hour"),
            chrono::Utc::now(),
            80.0,
            95.0,
            300,
        );
        let root = ag_page.root().upcast_ref::<gtk::Widget>();
        assert!(find_label(root, "TOP BAR METRIC"));
        assert!(find_label(root, "Auto"));
        assert!(find_label(root, "Gemini 5-hour"));
        assert!(find_label(root, "Gemini weekly"));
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
