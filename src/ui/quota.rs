//! Quota row widget (macOS convention: "<label> <remaining>% left" + countdown,
//! bar sized by *remaining*) and account sections.

use gtk4 as gtk;
use gtk::prelude::*;

use crate::fmt::{status_color, Status};

/// One quota window row: bold "Gemini 5-hour 97% left", right-aligned
/// "Resets in 2h 36m", ProgressBar sized by remaining and colored by used%.
pub fn quota_row(
    window_label: &str,
    remaining: u8,
    countdown: &str,
    used_percent: f64,
    warn: f64,
    critical: f64,
) -> gtk::Box {
    let row = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .build();

    let header = gtk::Box::builder().spacing(8).build();
    let title = gtk::Label::builder()
        .label(&format!("{window_label} {remaining}% left"))
        .halign(gtk::Align::Start)
        .build();
    title.add_css_class("heading");
    header.append(&title);

    if !countdown.is_empty() {
        let resets = gtk::Label::builder()
            .label(countdown)
            .halign(gtk::Align::End)
            .hexpand(true)
            .build();
        resets.add_css_class("dim");
        header.append(&resets);
    }

    let bar = gtk::ProgressBar::new();
    bar.set_fraction(f64::from(remaining) / 100.0);
    bar.add_css_class(match status_color(used_percent, warn, critical) {
        Status::Ok => "quota-ok",
        Status::Warn => "quota-warn",
        Status::Critical => "quota-critical",
    });

    row.append(&header);
    row.append(&bar);
    row
}

/// One CLI usage entry → one account section: header label (account email or
/// "Account N" positional fallback per design call #4) + body box for rows.
pub fn account_section(account: Option<&str>, index: usize) -> (gtk::Box, gtk::Box) {
    let section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_top(10)
        .build();

    let header_text = account
        .map(str::to_string)
        .unwrap_or_else(|| format!("Account {}", index + 1));
    let header = gtk::Label::builder()
        .label(&header_text)
        .halign(gtk::Align::Start)
        .build();
    header.add_css_class("dim");

    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .build();

    section.append(&header);
    section.append(&body);
    (section, body)
}

/// Label for a rate window: extra windows use their title, primary/secondary
/// fall back to the provider's rateWindowLabels, then generic names.
pub fn window_label(
    slot: Slot,
    extra_title: Option<&str>,
    labels: Option<&crate::models::RateWindowLabels>,
) -> String {
    if let Some(t) = extra_title {
        return t.to_string();
    }
    match slot {
        Slot::Primary => labels
            .and_then(|l| l.primary.clone())
            .unwrap_or_else(|| "Primary".to_string()),
        Slot::Secondary => labels
            .and_then(|l| l.secondary.clone())
            .unwrap_or_else(|| "Secondary".to_string()),
        Slot::Tertiary => "Tertiary".to_string(),
    }
}

pub enum Slot {
    Primary,
    Secondary,
    Tertiary,
}
