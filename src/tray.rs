//! Tray badge (StatusNotifierItem): crisp 64×64 vector provider logo + status dot,
//! paired with GNOME AppIndicator `XAyatanaLabel` ("85%") so the percentage
//! renders in native crisp top-bar typography right beside the icon.

use gtk4 as gtk;

use crate::fmt::{status_color, status_rgba};
use crate::icons::draw_provider_logo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCmd {
    Toggle,
    RefreshAll,
    Quit,
}

#[derive(Debug, Clone)]
pub struct TrayState {
    pub tightest_provider: Option<String>,
    pub left: Option<u8>,
    pub used_of_tightest: Option<f64>,
    pub summaries: Vec<(String, String)>,
}

#[derive(Clone)]
pub struct TrayService {
    pub cmd_tx: std::sync::mpsc::Sender<TrayCmd>,
    pub tightest_provider: Option<String>,
    pub left: Option<u8>,
    pub used_of_tightest: Option<f64>,
    pub summaries: Vec<(String, String)>,
}

impl ksni::Tray for TrayService {
    fn id(&self) -> String {
        "llm-meter".into()
    }

    fn title(&self) -> String {
        "LLM Meter".into()
    }

    fn x_ayatana_label(&self) -> String {
        match self.left {
            Some(l) => format!("{l}%"),
            None => "–".into(),
        }
    }

    fn x_ayatana_label_guide(&self) -> String {
        "100%".into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            icon_name: String::new(),
            icon_pixmap: Vec::new(),
            title: "LLM Meter".into(),
            description: match self.left {
                Some(l) => format!("Tightest quota: {l}% left"),
                None => "No live quota data".into(),
            },
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![render_badge(
            self.tightest_provider.as_deref(),
            self.left,
            self.used_of_tightest,
        )]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.cmd_tx.send(TrayCmd::Toggle);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        let _ = self.cmd_tx.send(TrayCmd::Toggle);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        use ksni::MenuItem::*;
        let mut items: Vec<ksni::MenuItem<Self>> = Vec::new();
        items.push(Standard(StandardItem {
            label: "Open / Hide Overlay".into(),
            activate: Box::new(|s: &mut Self| {
                let _ = s.cmd_tx.send(TrayCmd::Toggle);
            }),
            ..Default::default()
        }));
        items.push(Separator);
        if !self.summaries.is_empty() {
            for (name, val) in &self.summaries {
                items.push(Standard(StandardItem {
                    label: format!("{name} · {val}"),
                    enabled: false,
                    ..Default::default()
                }));
            }
            items.push(Separator);
        }
        items.push(Standard(StandardItem {
            label: "Refresh all".into(),
            activate: Box::new(|s: &mut Self| {
                let _ = s.cmd_tx.send(TrayCmd::RefreshAll);
            }),
            ..Default::default()
        }));
        items.push(Separator);
        items.push(Standard(StandardItem {
            label: "Quit".into(),
            activate: Box::new(|s: &mut Self| {
                let _ = s.cmd_tx.send(TrayCmd::Quit);
            }),
            ..Default::default()
        }));
        items
    }
}

const BADGE_SIZE: i32 = 64;

/// 64×64 ARGB32 icon: centered white provider vector logo + status dot in the
/// bottom-right corner (never draws tiny unreadable text inside the icon).
pub fn render_badge(
    provider: Option<&str>,
    left: Option<u8>,
    used_of_tightest: Option<f64>,
) -> ksni::Icon {
    use gtk::cairo::Format::ARgb32;

    let size = BADGE_SIZE;
    let surface = gtk::cairo::ImageSurface::create(ARgb32, size, size)
        .expect("badge surface");
    {
        let cr = gtk::cairo::Context::new(&surface).expect("badge context");

        // Provider vector logo centered at ~48px inside 64×64 canvas.
        let logo_id = provider.unwrap_or("meter");
        let logo_size = 48.0;
        let offset = (size as f64 - logo_size) / 2.0;
        let _ = cr.save();
        cr.translate(offset, offset);
        draw_provider_logo(&cr, logo_id, logo_size, 0.94, 0.94, 0.96, 1.0);
        let _ = cr.restore();

        // Status dot in bottom-right corner with dark cutout ring.
        let (r, g, b): (f64, f64, f64) = if left.is_none() && used_of_tightest.is_none() {
            (0.60, 0.60, 0.62)
        } else {
            let used = used_of_tightest.unwrap_or(0.0);
            status_rgba(status_color(used, 80.0, 95.0))
        };
        let cx = size as f64 - 13.0;
        let cy = size as f64 - 13.0;
        cr.set_operator(gtk::cairo::Operator::Clear);
        cr.arc(cx, cy, 11.5, 0.0, 2.0 * std::f64::consts::PI);
        let _ = cr.fill();

        cr.set_operator(gtk::cairo::Operator::Over);
        cr.set_source_rgb(r, g, b);
        cr.arc(cx, cy, 8.5, 0.0, 2.0 * std::f64::consts::PI);
        let _ = cr.fill();
    }

    // Cairo ARGB32 little-endian memory layout is B,G,R,A per pixel;
    // StatusNotifier wants network-order A,R,G,B — reverse each pixel.
    let owned = surface.take_data().expect("surface data");
    let mut data = owned.to_vec();
    for px in data.chunks_exact_mut(4) {
        px.reverse();
    }

    ksni::Icon {
        width: size,
        height: size,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksni::Tray;

    #[test]
    fn badge_dimensions_and_pixels() {
        let icon = render_badge(Some("zai"), Some(85), Some(15.0));
        assert_eq!((icon.width, icon.height), (64, 64));
        assert_eq!(icon.data.len(), 64 * 64 * 4);
        let opaque = icon.data.chunks_exact(4).filter(|p| p[0] > 0).count();
        assert!(opaque >= 300, "logo+dot should cover >=300 px, got {opaque}");
    }

    #[test]
    fn badge_none_state_renders_fallback_and_dot() {
        let icon = render_badge(None, None, None);
        let opaque = icon.data.chunks_exact(4).filter(|p| p[0] > 0).count();
        assert!(opaque >= 200, "fallback+dot should draw, got {opaque}");
    }

    #[test]
    fn ayatana_label_formats_percent_and_empty() {
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut svc = TrayService {
            cmd_tx: tx,
            tightest_provider: Some("zai".into()),
            left: Some(85),
            used_of_tightest: Some(15.0),
            summaries: vec![],
        };
        assert_eq!(svc.x_ayatana_label(), "85%");
        assert_eq!(svc.x_ayatana_label_guide(), "100%");
        svc.left = None;
        assert_eq!(svc.x_ayatana_label(), "–");
    }
}
