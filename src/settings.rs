//! Settings page + autostart desktop-entry helpers.

use gtk4 as gtk;
use gtk::prelude::*;
use libadwaita as adw;
use adw::prelude::*;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::cli::Cli;
use crate::config::Config;
use crate::poller::PollerCmd;
use crate::providers::CURATED_PROVIDERS;

#[derive(Debug, Clone)]
pub enum UiCmd {
    ToggleProvider { provider: String, enabled: bool },
    SelectTab { tab: String },
    SetTrayWindow { provider: String, window: Option<String> },
}

/// Exact desktop-entry text for autostart.
pub fn autostart_desktop_contents(exec: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=LLM Watch\nExec={exec}\nIcon=llm-watch\nTerminal=false\nCategories=Development;Monitor;\nStartupWMClass=io.github.tamzidpeace.LLMWatch\nX-GNOME-UsesNotifications=false\n"
    )
}

/// Write/remove `<dir>/llm-watch.desktop` (and clean up any legacy `llm-meter.desktop`).
pub fn set_autostart(dir: &Path, exec: &str, on: bool) -> std::io::Result<()> {
    let legacy = dir.join("llm-meter.desktop");
    let _ = std::fs::remove_file(legacy);
    let entry = dir.join("llm-watch.desktop");
    if on {
        std::fs::create_dir_all(dir)?;
        std::fs::write(entry, autostart_desktop_contents(exec))
    } else {
        match std::fs::remove_file(entry) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// Everything the settings page needs to act (UI thread only; async work goes
/// through the tokio handle).
pub struct SettingsEnv {
    pub config: Rc<RefCell<Config>>,
    pub cli: Cli,
    pub handle: tokio::runtime::Handle,
    pub cmd_tx: tokio::sync::mpsc::UnboundedSender<PollerCmd>,
    pub ui_cmd_tx: std::sync::mpsc::Sender<UiCmd>,
    pub notice_tx: std::sync::mpsc::Sender<String>,
    pub config_path: PathBuf,
    pub autostart_dir: PathBuf,
}

pub struct SettingsPage {
    page: adw::PreferencesPage,
    notice: gtk::Label,
    save_btn: gtk::Button,
    key_row: adw::PasswordEntryRow,
}

impl SettingsPage {
    pub fn widget(&self) -> &adw::PreferencesPage {
        &self.page
    }

    pub fn set_notice(&self, text: &str) {
        self.notice.set_label(text);
        self.save_btn.set_sensitive(true);
        if text.starts_with("API key saved") {
            self.key_row.set_text("");
        }
    }
}

pub fn build_settings_page(env: SettingsEnv) -> SettingsPage {
    let page = adw::PreferencesPage::new();
    page.set_size_request(-1, crate::ui::window::responsive_max_body_height().min(540));

    // --- Providers (Core + Popular, live toggle) ---
    let providers_group = adw::PreferencesGroup::new();
    providers_group.set_title("Providers");
    providers_group.set_description(Some(
        "Core and popular AI providers. Toggles apply immediately.",
    ));
    {
        let config = env.config.clone();
        for meta in CURATED_PROVIDERS {
            let row = adw::SwitchRow::builder()
                .title(meta.display_name)
                .subtitle(if meta.core { "Core" } else { "Popular" })
                .build();
            let enabled = config
                .borrow()
                .providers
                .enabled
                .iter()
                .any(|p| p == meta.id);
            row.set_active(enabled);

            let config = config.clone();
            let env_cfg_path = env.config_path.clone();
            let cmd_tx = env.cmd_tx.clone();
            let ui_cmd_tx = env.ui_cmd_tx.clone();
            let id = meta.id;
            row.connect_active_notify(move |row| {
                let on = row.is_active();
                {
                    let mut cfg = config.borrow_mut();
                    if on {
                        if !cfg.providers.enabled.iter().any(|p| p == id) {
                            cfg.providers.enabled.push(id.to_string());
                        }
                    } else {
                        cfg.providers.enabled.retain(|p| p != id);
                    }
                    if let Err(e) = cfg.save(&env_cfg_path) {
                        tracing::warn!(error = %e, "config save failed");
                    }
                }
                if on {
                    let _ = cmd_tx.send(PollerCmd::Enable(id.to_string()));
                } else {
                    let _ = cmd_tx.send(PollerCmd::Disable(id.to_string()));
                }
                let _ = ui_cmd_tx.send(UiCmd::ToggleProvider {
                    provider: id.to_string(),
                    enabled: on,
                });
            });
            providers_group.add(&row);
        }
    }
    page.add(&providers_group);

    // --- z.ai API key ---
    let zai_group = adw::PreferencesGroup::new();
    zai_group.set_title("z.ai / GLM");
    zai_group.set_description(Some(
        "Saved to ~/.config/llm-watch/secrets.toml (0600) and synced to codexbar.",
    ));

    let key_row = adw::PasswordEntryRow::new();
    key_row.set_title("API key");
    zai_group.add(&key_row);

    let initial_status = match crate::zai::key_source() {
        Some(src) => format!("API key detected ({src})"),
        None => "Not configured".to_string(),
    };
    let notice = gtk::Label::builder()
        .label(&initial_status)
        .halign(gtk::Align::Start)
        .wrap(true)
        .build();
    notice.add_css_class("dim");

    let save_btn = gtk::Button::builder()
        .label("Save key")
        .halign(gtk::Align::Start)
        .margin_top(6)
        .build();
    zai_group.add(&save_btn);
    zai_group.add(&notice);

    {
        let cli = env.cli.clone();
        let handle = env.handle.clone();
        let cmd_tx = env.cmd_tx.clone();
        let notice_tx = env.notice_tx.clone();

        let btn_in_closure = save_btn.clone();
        let key_in_closure = key_row.clone();
        save_btn.connect_clicked(move |_btn| {
            let key = key_in_closure.text().to_string();
            if key.trim().is_empty() {
                let _ = notice_tx.send("Enter a key first.".into());
                return;
            }
            key_in_closure.set_text("");
            btn_in_closure.set_sensitive(false);
            let _ = notice_tx.send("Saving key…".into());

            let cli = cli.clone();
            let cmd_tx = cmd_tx.clone();
            let notice_tx = notice_tx.clone();
            handle.spawn(async move {
                let save_res = crate::zai::save_api_key(&key);
                // Best-effort sync into codexbar config as well.
                let _ = cli.set_api_key("zai", &key).await;
                let _ = cli.enable("zai").await;
                drop(key);
                match save_res {
                    Ok(()) => {
                        let _ = cmd_tx.send(PollerCmd::Refresh(Some("zai".into())));
                        let _ = notice_tx.send("API key saved — refreshing z.ai…".into());
                    }
                    Err(e) => {
                        let _ = notice_tx.send(format!("Save failed: {e}"));
                    }
                }
            });
        });
    }
    page.add(&zai_group);

    // --- General ---
    let general_group = adw::PreferencesGroup::new();
    general_group.set_title("General");
    general_group.set_description(Some("Intervals apply on next launch."));

    {
        let cfg = env.config.borrow();
        let usage_row = adw::SpinRow::with_range(30.0, 600.0, 30.0);
        usage_row.set_title("Usage refresh interval (s)");
        usage_row.set_value(cfg.general.usage_interval_secs as f64);

        let cost_row = adw::SpinRow::with_range(300.0, 3600.0, 60.0);
        cost_row.set_title("Cost refresh interval (s)");
        cost_row.set_value(cfg.general.cost_interval_secs as f64);

        let autostart_row = adw::SwitchRow::builder()
            .title("Start automatically at login")
            .build();
        autostart_row.set_active(cfg.general.autostart);

        let config = env.config.clone();
        let cfg_path = env.config_path.clone();
        usage_row.connect_changed(move |row| {
            let mut c = config.borrow_mut();
            c.general.usage_interval_secs = row.value() as u64;
            if let Err(e) = c.save(&cfg_path) {
                tracing::warn!(error = %e, "config save failed");
            }
        });
        let config = env.config.clone();
        let cfg_path = env.config_path.clone();
        cost_row.connect_changed(move |row| {
            let mut c = config.borrow_mut();
            c.general.cost_interval_secs = row.value() as u64;
            if let Err(e) = c.save(&cfg_path) {
                tracing::warn!(error = %e, "config save failed");
            }
        });

        let config = env.config.clone();
        let cfg_path = env.config_path.clone();
        let autostart_dir = env.autostart_dir.clone();
        autostart_row.connect_active_notify(move |row| {
            let on = row.is_active();
            let exec = std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "llm-watch".into());
            if let Err(e) = set_autostart(&autostart_dir, &exec, on) {
                tracing::warn!(error = %e, "autostart toggle failed");
            }
            let mut c = config.borrow_mut();
            c.general.autostart = on;
            if let Err(e) = c.save(&cfg_path) {
                tracing::warn!(error = %e, "config save failed");
            }
        });

        general_group.add(&usage_row);
        general_group.add(&cost_row);
        general_group.add(&autostart_row);
    }
    page.add(&general_group);

    SettingsPage {
        page,
        notice,
        save_btn,
        key_row,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "llm-watch-settings-{tag}-{}-{}",
            std::process::id(),
            fastrand::u64(..)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn autostart_on_writes_entry() {
        let dir = tmpdir("on");
        set_autostart(&dir, "/home/u/.local/bin/llm-watch", true).unwrap();
        let file = dir.join("llm-watch.desktop");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("[Desktop Entry]"));
        assert!(text.contains("Exec=/home/u/.local/bin/llm-watch"));
        assert!(text.contains("Name=LLM Watch"));
    }

    #[test]
    fn autostart_off_idempotent() {
        let dir = tmpdir("off");
        set_autostart(&dir, "/x", true).unwrap();
        set_autostart(&dir, "/x", false).unwrap();
        assert!(!dir.join("llm-watch.desktop").exists());
        set_autostart(&dir, "/x", false).unwrap();
    }

    #[test]
    fn contents_roundtrip_parses() {
        let text = autostart_desktop_contents("/x/llm-watch");
        assert!(text.contains("[Desktop Entry]"));
        assert!(text.contains("Exec=/x/llm-watch"));
    }
}
