//! Compact CodexBar-style quota row widget: custom 6px Cairo bar with rounded
//! ends + optional pace-marker tick, crisp typography, and account sections.

use gtk4 as gtk;
use gtk::prelude::*;
use std::f64::consts::PI;

use crate::fmt::{status_color, status_rgba, Status};

/// Custom 6px-tall rounded progress bar with optional vertical pace-marker tick.
pub fn quota_bar_widget(
    remaining: u8,
    fill_rgb: (f64, f64, f64),
    expected_remaining_ratio: Option<f64>,
) -> gtk::DrawingArea {
    let bar = gtk::DrawingArea::builder()
        .content_height(8)
        .hexpand(true)
        .build();
    let frac = (f64::from(remaining) / 100.0).clamp(0.0, 1.0);
    let (r, g, b) = fill_rgb;
    bar.set_draw_func(move |_da, cr, w, h| {
        let wf = w as f64;
        let hf = h as f64;
        if wf <= 2.0 || hf <= 2.0 {
            return;
        }
        let bar_h = 6.0_f64.min(hf);
        let y0 = (hf - bar_h) / 2.0;
        let rad = bar_h / 2.0;

        // Track
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.13);
        pill_path(cr, 0.0, y0, wf, bar_h, rad);
        let _ = cr.fill();

        // Fill
        let fill_w = wf * frac;
        if fill_w > 1.0 {
            let _ = cr.save();
            pill_path(cr, 0.0, y0, wf, bar_h, rad);
            cr.clip();
            cr.set_source_rgba(r, g, b, 0.95);
            pill_path(cr, 0.0, y0, fill_w.max(bar_h), bar_h, rad);
            let _ = cr.fill();
            let _ = cr.restore();
        }

        // Optional vertical pace-marker tick (2px dark notch + 1px light tick)
        if let Some(tick_frac) = expected_remaining_ratio {
            let tx = (wf * tick_frac.clamp(0.02, 0.98)).round();
            cr.set_source_rgba(0.08, 0.08, 0.10, 0.85);
            let _ = cr.rectangle(tx - 1.5, y0 - 1.0, 3.0, bar_h + 2.0);
            let _ = cr.fill();
            cr.set_source_rgba(0.95, 0.95, 0.97, 0.90);
            let _ = cr.rectangle(tx - 0.5, y0 - 1.0, 1.0, bar_h + 2.0);
            let _ = cr.fill();
        }
    });
    bar
}

fn pill_path(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

/// One quota window row: compact "Gemini 5-hour 100% left" + right-aligned
/// "Resets in 2h 36m", 6px rounded bar with pace tick, and optional pace caption.
#[allow(clippy::too_many_arguments)]
pub fn quota_row(
    window_label: &str,
    remaining: u8,
    countdown: &str,
    used_percent: f64,
    warn: f64,
    critical: f64,
    pace_caption: Option<&str>,
    accent_rgb: (f64, f64, f64),
    expected_remaining: Option<f64>,
) -> gtk::Box {
    let row = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();

    let header = gtk::Box::builder().spacing(6).build();
    let title = gtk::Label::builder()
        .label(&format!("{window_label} {remaining}% left"))
        .halign(gtk::Align::Start)
        .build();
    title.add_css_class("quota-title");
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

    let fill_rgb = match status_color(used_percent, warn, critical) {
        Status::Ok => accent_rgb,
        Status::Warn => status_rgba(Status::Warn),
        Status::Critical => status_rgba(Status::Critical),
    };
    let bar = quota_bar_widget(remaining, fill_rgb, expected_remaining);

    row.append(&header);
    row.append(&bar);

    if let Some(cap) = pace_caption {
        let cl = gtk::Label::builder()
            .label(cap)
            .halign(gtk::Align::Start)
            .wrap(true)
            .build();
        cl.add_css_class("dim");
        row.append(&cl);
    }

    row
}

/// One CLI usage entry → one account section: compact header label (account email
/// or "Account N" positional fallback) + body box for rows.
pub fn account_section(account: Option<&str>, index: usize, total: usize) -> (gtk::Box, gtk::Box) {
    let section = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .margin_top(2)
        .build();

    if total > 1 || account.is_some() {
        let header_text = account
            .map(str::to_string)
            .unwrap_or_else(|| format!("Account {}", index + 1));
        let header = gtk::Label::builder()
            .label(&header_text)
            .halign(gtk::Align::Start)
            .build();
        header.add_css_class("dim");
        section.append(&header);
    }

    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(7)
        .build();

    section.append(&body);
    (section, body)
}
