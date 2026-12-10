//! Overview page: compact 30-day spend & tokens summary plus clickable
//! provider rows (vector logo · name · dot · "% left" · sleek bar · 30d stats).

use std::collections::BTreeMap;
use std::rc::Rc;

use gtk4 as gtk;
use gtk::prelude::*;

use crate::fmt::{fmt_tokens, fmt_usd, status_color, status_rgba, Status};
use crate::icons::provider_icon_widget;
use crate::models::total_30d_cost_usd;
use crate::providers::{accent_rgb, display_name};
use crate::state::{EntryStatus, Store};
use crate::ui::quota::quota_bar_widget;

pub struct OverviewPage {
    root: gtk::ScrolledWindow,
    list: gtk::Box,
    on_select: Rc<dyn Fn(&str)>,
}

impl OverviewPage {
    pub fn new(on_select: Rc<dyn Fn(&str)>) -> Self {
        let list = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_top(10)
            .margin_bottom(10)
            .margin_start(10)
            .margin_end(10)
            .build();

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .propagate_natural_height(true)
            .max_content_height(crate::ui::window::responsive_max_body_height())
            .vexpand(true)
            .child(&list)
            .build();

        Self {
            root,
            list,
            on_select,
        }
    }

    pub fn root(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    pub fn apply(
        &self,
        store: &Store,
        enabled: &[String],
        tray_windows: &BTreeMap<String, String>,
        now: chrono::DateTime<chrono::Utc>,
        warn: f64,
        critical: f64,
        max_age_secs: u64,
    ) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }

        if enabled.is_empty() && store.providers.is_empty() {
            let empty = crate::ui::cards::status_line("No providers enabled — open Settings to add one.");
            empty.set_halign(gtk::Align::Center);
            empty.set_valign(gtk::Align::Center);
            empty.set_vexpand(true);
            self.list.append(&empty);
            return;
        }

        // Top summary strip: total 30d estimated spend & tokens across enabled providers.
        let mut total_tokens: u64 = 0;
        let mut total_usd: f64 = 0.0;
        let mut any_usd = false;
        for provider in enabled {
            if let Some(snap) = store.providers.get(provider) {
                if let Some(cost) = &snap.cost {
                    if let Some(t) = cost.last30_days_tokens {
                        total_tokens += t;
                    } else {
                        total_tokens += cost.daily.iter().map(|d| d.total_tokens).sum::<u64>();
                    }
                    if let Some(u) = total_30d_cost_usd(cost) {
                        total_usd += u;
                        any_usd = true;
                    }
                }
            }
        }

        let summary_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(3)
            .margin_start(2)
            .margin_end(2)
            .margin_bottom(2)
            .build();

        let s_title = gtk::Label::builder()
            .label("30-DAY OVERVIEW")
            .halign(gtk::Align::Start)
            .build();
        s_title.add_css_class("section-caps");
        summary_box.append(&s_title);

        let metrics = gtk::Box::builder().spacing(20).build();
        let usd_text = if any_usd {
            fmt_usd(total_usd)
        } else {
            "—".to_string()
        };
        let tok_text = if total_tokens > 0 {
            fmt_tokens(total_tokens)
        } else {
            "—".to_string()
        };
        for (k, v) in [("Est. Spend", usd_text.as_str()), ("Tokens", tok_text.as_str())] {
            let cell = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(0)
                .build();
            let kl = gtk::Label::builder().label(k).halign(gtk::Align::Start).build();
            kl.add_css_class("dim");
            let vl = gtk::Label::builder().label(v).halign(gtk::Align::Start).build();
            vl.add_css_class("overlay-title");
            cell.append(&kl);
            cell.append(&vl);
            metrics.append(&cell);
        }
        summary_box.append(&metrics);
        self.list.append(&summary_box);

        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.add_css_class("hairline");
        self.list.append(&sep);

        for provider in enabled {
            let owned_empty;
            let snap = match store.providers.get(provider) {
                Some(s) => s,
                None => {
                    owned_empty = crate::state::ProviderSnapshot::new(provider);
                    &owned_empty
                }
            };
            let pref = tray_windows.get(provider).map(String::as_str);
            let metric = snap.window_metric(pref);
            let inner = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(4)
                .build();

            let top = gtk::Box::builder().spacing(7).build();
            top.append(&provider_icon_widget(provider, 16, None));

            let name = gtk::Label::builder()
                .label(&display_name(provider))
                .halign(gtk::Align::Start)
                .build();
            name.add_css_class("quota-title");
            top.append(&name);

            let status = snap.status(now, max_age_secs);
            let dot_class = match (status, metric) {
                (EntryStatus::Errored, _) => "status-dot-error",
                (EntryStatus::Stale, _) => "status-dot-stale",
                (EntryStatus::Fresh, Some((left, _))) => {
                    match status_color(f64::from(100 - left), warn, critical) {
                        Status::Ok => "status-dot-ok",
                        Status::Warn => "status-dot-warn",
                        Status::Critical => "status-dot-critical",
                    }
                }
                (EntryStatus::Fresh, None) => "status-dot-stale",
            };
            let dot = gtk::Label::new(Some("●"));
            dot.add_css_class(dot_class);
            top.append(&dot);

            if let Some(plan) = snap.entries.iter().find_map(|e| e.plan_label()) {
                let badge = gtk::Label::builder().label(plan).build();
                badge.add_css_class("plan-badge");
                top.append(&badge);
            }

            let right = gtk::Label::builder()
                .halign(gtk::Align::End)
                .hexpand(true)
                .build();
            match metric {
                Some((left, _)) => {
                    right.add_css_class("quota-title");
                    right.set_label(&format!("{left}% left"));
                }
                None => {
                    right.add_css_class("dim");
                    right.set_label(&match status {
                        EntryStatus::Errored => "unavailable".to_string(),
                        _ => "—".to_string(),
                    });
                }
            }
            top.append(&right);
            inner.append(&top);

            if let Some((left, used)) = metric {
                let fill_rgb = match status_color(used, warn, critical) {
                    Status::Ok => accent_rgb(provider),
                    Status::Warn => status_rgba(Status::Warn),
                    Status::Critical => status_rgba(Status::Critical),
                };
                let bar = quota_bar_widget(left, fill_rgb, None);
                bar.set_content_height(6);
                inner.append(&bar);
            }

            // Subtle 30d tokens / $ cost subtitle
            if let Some(cost) = &snap.cost {
                let p_tok = cost
                    .last30_days_tokens
                    .unwrap_or_else(|| cost.daily.iter().map(|d| d.total_tokens).sum());
                let p_usd = total_30d_cost_usd(cost);
                let mut sub_parts = Vec::new();
                if p_tok > 0 {
                    sub_parts.push(format!("30d: {}", fmt_tokens(p_tok)));
                }
                if let Some(u) = p_usd {
                    sub_parts.push(fmt_usd(u));
                }
                if !sub_parts.is_empty() {
                    let sub = gtk::Label::builder()
                        .label(&sub_parts.join(" · "))
                        .halign(gtk::Align::Start)
                        .build();
                    sub.add_css_class("dim");
                    inner.append(&sub);
                }
            }

            let btn = gtk::Button::builder().child(&inner).build();
            btn.add_css_class("flat");
            btn.add_css_class("overview-row");
            let on_select = Rc::clone(&self.on_select);
            let prov = provider.clone();
            btn.connect_clicked(move |_| {
                on_select(&prov);
            });
            self.list.append(&btn);
        }
    }
}
