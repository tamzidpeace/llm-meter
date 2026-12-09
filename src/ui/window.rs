//! Window assembly: Adw.Window + HeaderBar + centered TabBar + TabView.

use gtk4 as gtk;
use libadwaita as adw;
use gtk::prelude::*;

pub fn build(app: &adw::Application) -> (adw::Window, adw::TabView) {
    let tabs = adw::TabView::new();
    let tab_bar = adw::TabBar::new();
    tab_bar.set_view(Some(&tabs));
    tab_bar.set_autohide(false);
    tab_bar.set_hexpand(true);

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&tab_bar));

    let content = adw::ToolbarView::new();
    content.add_top_bar(&header);
    content.set_content(Some(&tabs));

    let window = adw::Window::builder()
        .title("LLM Meter")
        .default_width(480)
        .default_height(720)
        .content(&content)
        .build();
    window.set_application(Some(app));

    // Tray-resident behavior: closing the window keeps the badge + pollers
    // alive; Quit lives in the tray menu.
    window.connect_close_request(|window| {
        window.set_visible(false);
        gtk::glib::Propagation::Stop
    });

    (window, tabs)
}
