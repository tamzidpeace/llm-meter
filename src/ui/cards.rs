//! Error/status cards — fail-open UX: show the CLI's message + a remedy hint,
//! never fabricate numbers (spec anti-goal).

use gtk4 as gtk;
use gtk::prelude::*;

/// Dim italic status line ("Refreshing…", "Updated 12s ago").
pub fn status_line(text: &str) -> gtk::Label {
    let l = gtk::Label::builder()
        .label(text)
        .halign(gtk::Align::Start)
        .wrap(true)
        .build();
    l.add_css_class("dim");
    l
}

/// Card with ⚠ title, wrapped message, optional remedy hint.
pub fn error_card(title: &str, message: &str, hint: Option<&str>) -> gtk::Widget {
    let box_ = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    box_.add_css_class("card");
    box_.add_css_class("osd"); // slight tint

    let t = gtk::Label::builder()
        .label(&format!("⚠ {title}"))
        .halign(gtk::Align::Start)
        .wrap(true)
        .build();
    t.add_css_class("heading");
    box_.append(&t);

    let msg = gtk::Label::builder()
        .label(message)
        .halign(gtk::Align::Start)
        .wrap(true)
        .selectable(true)
        .build();
    box_.append(&msg);

    if let Some(h) = hint {
        let hl = gtk::Label::builder()
            .label(h)
            .halign(gtk::Align::Start)
            .wrap(true)
            .build();
        hl.add_css_class("dim");
        box_.append(&hl);
    }

    box_.upcast()
}

/// Remedy hint for known error shapes (design doc: onboarding hints).
pub fn remedy_hint(provider: &str, message: &str) -> Option<&'static str> {
    let m = message.to_lowercase();
    if provider == "zai" && (m.contains("api key") || m.contains("fetch strategy")) {
        return Some("Add your API key in the Settings tab.");
    }
    if provider == "claude"
        && (m.contains("current session") || m.contains("credentials") || m.contains("login"))
    {
        return Some("Run `claude` in a terminal and log in, then click Refresh.");
    }
    None
}
