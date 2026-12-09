//! UI module: tabbed window, provider pages, overview, quota rows, cards.

use gtk4 as gtk;
use gtk::prelude::*;
use libadwaita as adw;

pub mod cards;
pub mod overview;
pub mod provider_tab;
pub mod quota;
pub mod window;

use std::collections::BTreeMap;

use crate::config::Config;
use crate::state::Store;

/// Human tab/page names for known providers; capitalized fallback otherwise.
pub fn display_name(provider: &str) -> String {
    match provider {
        "zai" => "z.ai / GLM".to_string(),
        "antigravity" => "Antigravity".to_string(),
        "claude" => "Claude".to_string(),
        other => {
            let mut c = other.to_string();
            if let Some(first) = c.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            c
        }
    }
}

/// App-wide CSS (quota bar colors, dim/italic status text).
pub const APP_CSS: &str = "
.quota-ok progress { background-image: none; background-color: alpha(#2ec27e, 0.9); }
.quota-warn progress { background-image: none; background-color: alpha(#f5c211, 0.95); }
.quota-critical progress { background-image: none; background-color: alpha(#e01b24, 0.95); }
.dim { opacity: 0.65; font-size: 85%; }
.status-dot-ok { color: #2ec27e; }
.status-dot-warn { color: #f5c211; }
.status-dot-critical { color: #e01b24; }
.status-dot-stale { color: #9a9996; }
.status-dot-error { color: #e01b24; }
.unpriced-badge {
  font-size: 75%;
  border: 1px solid alpha(currentColor, 0.4);
  border-radius: 8px;
  padding: 1px 8px;
  opacity: 0.8;
}
";

pub fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(APP_CSS);
    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().expect("no default display"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

pub struct Ui {
    pub window: adw::Window,
    pub tab_view: adw::TabView,
    pub overview: overview::OverviewPage,
    pub settings: Option<crate::settings::SettingsPage>,
    pub pages: BTreeMap<String, provider_tab::ProviderPage>,
}

impl Ui {
    pub fn new(
        app: &adw::Application,
        cfg: &Config,
        settings_env: Option<crate::settings::SettingsEnv>,
    ) -> Self {
        load_css();
        let (window, tab_view) = window::build(app);

        let overview = overview::OverviewPage::new();
        let overview_tab = tab_view.append(overview.root());
        overview_tab.set_title("Overview");

        let mut ui = Self {
            window,
            tab_view,
            overview,
            settings: None,
            pages: BTreeMap::new(),
        };
        for p in &cfg.providers.enabled {
            ui.ensure_page(p);
        }
        // Settings tab lands after the provider tabs (plan Task 10).
        if let Some(env) = settings_env {
            let page = crate::settings::build_settings_page(env);
            let tab = ui.tab_view.append(page.widget());
            tab.set_title("Settings");
            ui.settings = Some(page);
        }
        ui
    }

    pub fn ensure_page(&mut self, provider: &str) {
        if self.pages.contains_key(provider) {
            return;
        }
        let page = provider_tab::ProviderPage::new(provider);
        let tab = self.tab_view.append(page.root());
        tab.set_title(&display_name(provider));
        self.pages.insert(provider.to_string(), page);
    }

    /// Push the whole store into every page + the overview (the glib receiver
    /// calls this after each event batch).
    pub fn sync(&mut self, store: &Store, now: chrono::DateTime<chrono::Utc>, cfg: &Config) {
        // Design doc: stale = older than 3x the usage interval.
        let max_age = 3 * cfg.general.usage_interval_secs;
        for (provider, snap) in &store.providers {
            self.ensure_page(provider);
            if let Some(page) = self.pages.get_mut(provider) {
                page.apply(
                    snap,
                    now,
                    cfg.general.warn_percent,
                    cfg.general.critical_percent,
                    max_age,
                );
            }
        }
        self.overview.apply(store, now, cfg.general.warn_percent, cfg.general.critical_percent, max_age);
    }

    pub fn mark_refreshing(&mut self, provider: &str) {
        if let Some(page) = self.pages.get_mut(provider) {
            page.set_refreshing();
        }
    }

    pub fn set_notice(&self, text: &str) {
        if let Some(s) = &self.settings {
            s.set_notice(text);
        }
    }

    pub fn show(&self) {
        self.window.present();
    }
}
