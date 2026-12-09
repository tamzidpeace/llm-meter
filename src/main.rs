//! LLM Meter — macOS CodexBar-style AI usage meter for Linux.
//! See docs/superpowers/specs/2026-12-09-llm-meter-v0.1-design.md.

mod cli;
mod config;
mod fmt;
mod models;
mod state;

use gtk4 as gtk;
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;

fn main() -> glib::ExitCode {
    adw::init().expect("libadwaita init");

    let app = adw::Application::builder()
        .application_id("io.github.tamzidpeace.LLMMeter")
        .build();

    app.connect_activate(|app| {
        let tabs = adw::TabView::new();
        let tab_bar = adw::TabBar::new();
        tab_bar.set_view(Some(&tabs));
        tab_bar.set_autohide(false);

        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&tab_bar));

        let content = adw::ToolbarView::new();
        content.add_top_bar(&header);
        content.set_content(Some(&tabs));

        let placeholder = gtk::Label::new(Some("No data yet"));
        placeholder.set_valign(gtk::Align::Center);
        let page = tabs.append(&placeholder);
        page.set_title("Overview");

        let window = adw::Window::builder()
            .title("LLM Meter")
            .default_width(480)
            .default_height(720)
            .content(&content)
            .build();
        window.set_application(Some(app));
        window.present();
    });

    app.run()
}
