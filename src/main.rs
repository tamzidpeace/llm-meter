//! LLM Meter — macOS CodexBar-style AI usage meter for Linux.
//! See docs/superpowers/specs/2026-12-09-llm-meter-v0.1-design.md.

mod cli;
mod config;
mod fmt;
mod models;
mod state;
mod ui;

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
        let cfg = config::Config::load(&config_path());
        let ui = ui::Ui::new(app, &cfg);
        ui.show();
        // v0.1: Ui lives for the whole process; Task 8 adds shared wiring.
        std::mem::forget(ui);
    });

    app.run()
}

fn config_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(home).join(".config/llm-meter/config.toml")
}
