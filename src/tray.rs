//! Tray badge (StatusNotifierItem): meter glyph + tightest "% left" drawn
//! into the icon pixmap — GNOME's AppIndicator host ignores SNI Title text,
//! so the number must be part of the image itself (design Goal 3).

use gtk4 as gtk;

use crate::fmt::{status_color, status_rgba};

pub enum TrayCmd {
    Open,
    RefreshAll,
    Quit,
}

#[derive(Clone)]
pub struct TrayService {
    pub cmd_tx: std::sync::mpsc::Sender<TrayCmd>,
    pub left: Option<u8>,
    pub used_of_tightest: Option<f64>,
}

impl ksni::Tray for TrayService {
    fn id(&self) -> String {
        "llm-meter".into()
    }

    fn title(&self) -> String {
        "LLM Meter".into()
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
        vec![render_badge(self.left, self.used_of_tightest)]
    }

    // On GNOME AppIndicator, clicks open the menu; this Activate callback is
    // best-effort for hosts that support it.
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.cmd_tx.send(TrayCmd::Open);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        use ksni::MenuItem::*;
        let open = StandardItem {
            label: "Open".into(),
            activate: Box::new(|s: &mut Self| {
                let _ = s.cmd_tx.send(TrayCmd::Open);
            }),
            ..Default::default()
        };
        let refresh = StandardItem {
            label: "Refresh all".into(),
            activate: Box::new(|s: &mut Self| {
                let _ = s.cmd_tx.send(TrayCmd::RefreshAll);
            }),
            ..Default::default()
        };
        let quit = StandardItem {
            label: "Quit".into(),
            activate: Box::new(|s: &mut Self| {
                let _ = s.cmd_tx.send(TrayCmd::Quit);
            }),
            ..Default::default()
        };
        vec![Standard(open), Standard(refresh), Separator, Standard(quit)]
    }
}

const BADGE_SIZE: i32 = 96;

/// 96×96 ARGB32 badge: status-colored ring + big centered "NN%" (or "–").
pub fn render_badge(left: Option<u8>, used_of_tightest: Option<f64>) -> ksni::Icon {
    use gtk::cairo::Format::ARgb32;

    let size = BADGE_SIZE;
    let surface = gtk::cairo::ImageSurface::create(ARgb32, size, size)
        .expect("badge surface");
    {
        let cr = gtk::cairo::Context::new(&surface).expect("badge context");

        // Status color: thresholds on the *used* percent of the tightest window.
        let (r, g, b): (f64, f64, f64) = if left.is_none() && used_of_tightest.is_none() {
            (0.6, 0.6, 0.6) // idle gray
        } else {
            let used = used_of_tightest.unwrap_or(0.0);
            status_rgba(status_color(used, 80.0, 95.0))
        };

        // Ring
        cr.set_line_width(10.0);
        cr.set_source_rgb(r, g, b);
        cr.arc(
            size as f64 / 2.0,
            size as f64 / 2.0,
            size as f64 / 2.0 - 7.0,
            0.0,
            2.0 * std::f64::consts::PI,
        );
        let _ = cr.stroke();

        // Percentage text
        let text = match left {
            Some(l) => format!("{l}%"),
            None => "–".to_string(),
        };
        cr.set_source_rgb(0.92, 0.92, 0.92);
        cr.select_font_face("Sans", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
        // Shrink until "100%" fits inside the ring (96px canvas, ~84px usable).
        let mut font_size = 40.0f64;
        let ext = loop {
            cr.set_font_size(font_size);
            let e = cr.text_extents(&text).expect("text extents");
            if e.width() <= 80.0 || font_size <= 22.0 {
                break e;
            }
            font_size -= 4.0;
        };
        let x = (size as f64 - ext.width()) / 2.0;
        let y = (size as f64 + ext.height()) / 2.0;
        cr.move_to(x, y);
        let _ = cr.show_text(&text);
    }

    // Cairo ARGB32 memory layout (little-endian) is B,G,R,A per pixel;
    // StatusNotifier wants network-order A,R,G,B — reverse each pixel.
    let owned = surface.take_data().expect("surface data");
    let mut data = Vec::with_capacity(owned.len());
    for px in owned.iter() {
        data.push(*px);
    }
    let mut data = data; // Vec<u8> in cairo BGRA order
    for px in data.chunks_exact_mut(4) {
        px.reverse();
    }

    ksni::Icon { width: size, height: size, data }
}

/// Render helper: draws and returns ARGB32-network-order bytes.
#[cfg(test)]
fn badge_pixels(left: Option<u8>, used: Option<f64>) -> (i32, i32, Vec<u8>) {
    let icon = render_badge(left, used);
    (icon.width, icon.height, icon.data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_dimensions() {
        let (w, h, data) = badge_pixels(Some(95), Some(5.0));
        assert_eq!((w, h), (96, 96));
        assert_eq!(data.len(), 96 * 96 * 4);
    }

    #[test]
    fn badge_has_pixels() {
        let (_w, _h, data) = badge_pixels(Some(95), Some(5.0));
        let opaque = data.chunks_exact(4).filter(|p| p[0] > 0).count();
        assert!(opaque >= 1000, "ring+text should cover ≥1000 px, got {opaque}");
    }

    #[test]
    fn badge_none_state_has_ring() {
        let (_w, _h, data) = badge_pixels(None, None);
        let opaque = data.chunks_exact(4).filter(|p| p[0] > 0).count();
        assert!(opaque >= 100, "idle ring should still draw, got {opaque}");
    }
}
