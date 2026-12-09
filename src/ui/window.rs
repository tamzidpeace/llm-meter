//! Borderless CodexBar-style overlay window: top icon-above-label tab strip,
//! crossfading Stack body, and compact menu-style footer rows.

use gtk4 as gtk;
use gtk::prelude::*;
use libadwaita as adw;

pub struct OverlayWindowParts {
    pub window: adw::Window,
    pub tab_strip: gtk::Box,
    pub stack: gtk::Stack,
    pub refresh_btn: gtk::Button,
    pub settings_btn: gtk::Button,
    pub quit_btn: gtk::Button,
}

fn footer_row_button(label: &str, shortcut: &str) -> gtk::Button {
    let row = gtk::Box::builder().spacing(8).build();
    let left = gtk::Label::builder()
        .label(label)
        .halign(gtk::Align::Start)
        .hexpand(true)
        .build();
    let right = gtk::Label::builder()
        .label(shortcut)
        .halign(gtk::Align::End)
        .build();
    right.add_css_class("dim");
    row.append(&left);
    row.append(&right);

    let btn = gtk::Button::builder().child(&row).build();
    btn.add_css_class("flat");
    btn.add_css_class("footer-row");
    btn
}

pub fn build(app: &adw::Application) -> OverlayWindowParts {
    let tab_strip = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(4)
        .halign(gtk::Align::Fill)
        .build();
    tab_strip.add_css_class("tab-strip");

    let tab_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Automatic)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&tab_strip)
        .build();

    let top_sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    top_sep.add_css_class("hairline");

    let stack = gtk::Stack::builder()
        .vexpand(true)
        .hexpand(true)
        .transition_type(gtk::StackTransitionType::Crossfade)
        .transition_duration(120)
        .build();

    let bot_sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    bot_sep.add_css_class("hairline");

    let refresh_btn = footer_row_button("Refresh", "Ctrl+R");
    let settings_btn = footer_row_button("Settings…", "Ctrl+,");
    let quit_btn = footer_row_button("Quit", "Ctrl+Q");

    let footer = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(1)
        .margin_top(4)
        .margin_bottom(6)
        .margin_start(6)
        .margin_end(6)
        .build();
    footer.append(&refresh_btn);
    footer.append(&settings_btn);
    footer.append(&quit_btn);

    let shell = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(0)
        .build();
    shell.add_css_class("overlay-shell");
    shell.append(&tab_scroll);
    shell.append(&top_sep);
    shell.append(&stack);
    shell.append(&bot_sep);
    shell.append(&footer);

    let window = adw::Window::builder()
        .title("LLM Meter")
        .decorated(false)
        .resizable(false)
        .default_width(356)
        .default_height(660)
        .content(&shell)
        .build();
    window.set_application(Some(app));
    window.set_icon_name(Some("llm-meter"));

    // Tray-resident behavior: closing keeps badge + pollers alive.
    window.connect_close_request(|window| {
        window.set_visible(false);
        gtk::glib::Propagation::Stop
    });

    OverlayWindowParts {
        window,
        tab_strip,
        stack,
        refresh_btn,
        settings_btn,
        quit_btn,
    }
}
