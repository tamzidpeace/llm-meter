//! Overview page: one summary row per provider (name · status dot · tightest
//! "% left"), mirroring the macOS popover's Overview tab.

use gtk4 as gtk;
use gtk::prelude::*;

use crate::fmt::{status_color, Status};
use crate::state::{EntryStatus, Store};
use crate::ui::display_name;

pub struct OverviewPage {
    root: gtk::ScrolledWindow,
    list: gtk::Box,
}

impl OverviewPage {
    pub fn new() -> Self {
        let list = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();

        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();

        Self { root, list }
    }

    pub fn root(&self) -> &gtk::ScrolledWindow {
        &self.root
    }

    pub fn apply(
        &self,
        store: &Store,
        now: chrono::DateTime<chrono::Utc>,
        warn: f64,
        critical: f64,
        max_age_secs: u64,
    ) {
        // Rebuild from scratch — few providers, cheap, avoids stale rows.
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }

        if store.providers.is_empty() {
            let empty = crate::ui::cards::status_line("Waiting for first refresh…");
            empty.set_halign(gtk::Align::Center);
            empty.set_valign(gtk::Align::Center);
            empty.set_vexpand(true);
            self.list.append(&empty);
            return;
        }

        for (provider, snap) in &store.providers {
            let row = gtk::Box::builder().spacing(10).build();

            let name = gtk::Label::builder()
                .label(&display_name(provider))
                .halign(gtk::Align::Start)
                .build();
            name.add_css_class("heading");
            row.append(&name);

            let status = snap.status(now, max_age_secs);
            let dot_class = match (status, snap.tightest_left()) {
                (EntryStatus::Errored, _) => "status-dot-error",
                (EntryStatus::Stale, _) => "status-dot-stale",
                (EntryStatus::Fresh, Some(left)) => {
                    // left ≈ 100 - used, so thresholds invert back cleanly.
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
            row.append(&dot);

            let right = gtk::Label::builder()
                .halign(gtk::Align::End)
                .hexpand(true)
                .build();
            match snap.tightest_left() {
                Some(left) => {
                    right.add_css_class("heading");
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
            row.append(&right);

            self.list.append(&row);

            let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
            self.list.append(&sep);
        }
    }
}
