//! Crisp Cairo vector logos for providers, tabs, and the top-bar badge.

use gtk4 as gtk;
use gtk::prelude::*;
use std::f64::consts::PI;

/// Draw a normalized vector logo inside a `size × size` square at `(0, 0)`.
pub fn draw_provider_logo(
    cr: &gtk::cairo::Context,
    id: &str,
    size: f64,
    r: f64,
    g: f64,
    b: f64,
    a: f64,
) {
    let _ = cr.save();
    cr.scale(size, size);
    cr.set_source_rgba(r, g, b, a);
    cr.set_line_cap(gtk::cairo::LineCap::Round);
    cr.set_line_join(gtk::cairo::LineJoin::Round);

    match id {
        "overview" => {
            cr.set_line_width(0.085);
            for (x, y) in [(0.16, 0.16), (0.56, 0.16), (0.16, 0.56), (0.56, 0.56)] {
                round_rect(cr, x, y, 0.28, 0.28, 0.06);
                let _ = cr.stroke();
            }
        }
        "antigravity" => {
            // Sleek curved A-arch matching CodexBar's Antigravity icon.
            cr.move_to(0.16, 0.86);
            cr.curve_to(0.32, 0.42, 0.42, 0.14, 0.50, 0.14);
            cr.curve_to(0.58, 0.14, 0.68, 0.42, 0.84, 0.86);
            cr.line_to(0.67, 0.86);
            cr.curve_to(0.60, 0.64, 0.55, 0.45, 0.50, 0.45);
            cr.curve_to(0.45, 0.45, 0.40, 0.64, 0.33, 0.86);
            cr.close_path();
            let _ = cr.fill();
        }
        "zai" => {
            // Bold geometric Z matching CodexBar's z.ai / GLM icon.
            cr.move_to(0.16, 0.18);
            cr.line_to(0.84, 0.18);
            cr.line_to(0.84, 0.31);
            cr.line_to(0.38, 0.69);
            cr.line_to(0.84, 0.69);
            cr.line_to(0.84, 0.82);
            cr.line_to(0.16, 0.82);
            cr.line_to(0.16, 0.69);
            cr.line_to(0.62, 0.31);
            cr.line_to(0.16, 0.31);
            cr.close_path();
            let _ = cr.fill();
        }
        "gemini" => {
            // 4-point curved sparkle star.
            cr.move_to(0.50, 0.08);
            cr.curve_to(0.54, 0.36, 0.64, 0.46, 0.92, 0.50);
            cr.curve_to(0.64, 0.54, 0.54, 0.64, 0.50, 0.92);
            cr.curve_to(0.46, 0.64, 0.36, 0.54, 0.08, 0.50);
            cr.curve_to(0.36, 0.46, 0.46, 0.36, 0.50, 0.08);
            cr.close_path();
            let _ = cr.fill();
        }
        "claude" => {
            // Radiating 8-ray starburst.
            cr.set_line_width(0.095);
            for i in 0..8 {
                let angle = (i as f64) * (PI / 4.0) + 0.15;
                let inner = if i % 2 == 0 { 0.12 } else { 0.15 };
                let outer = if i % 2 == 0 { 0.41 } else { 0.34 };
                cr.move_to(0.5 + inner * angle.cos(), 0.5 + inner * angle.sin());
                cr.line_to(0.5 + outer * angle.cos(), 0.5 + outer * angle.sin());
                let _ = cr.stroke();
            }
            cr.arc(0.5, 0.5, 0.08, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
        "codex" => {
            // Interlocking hexagonal knot / ring.
            cr.set_line_width(0.08);
            for i in 0..6 {
                let angle = (i as f64) * (PI / 3.0);
                let cx = 0.5 + 0.14 * angle.cos();
                let cy = 0.5 + 0.14 * angle.sin();
                cr.arc(cx, cy, 0.22, angle - 0.9, angle + 1.4);
                let _ = cr.stroke();
            }
        }
        "cursor" => {
            // Crisp diagonal cursor arrow + accent bevel.
            cr.move_to(0.20, 0.15);
            cr.line_to(0.84, 0.46);
            cr.line_to(0.55, 0.57);
            cr.line_to(0.44, 0.86);
            cr.close_path();
            let _ = cr.fill();
        }
        "copilot" => {
            // Dual-lens visor silhouette.
            cr.set_line_width(0.085);
            round_rect(cr, 0.14, 0.32, 0.72, 0.40, 0.14);
            let _ = cr.stroke();
            cr.arc(0.50, 0.32, 0.16, PI, 2.0 * PI);
            let _ = cr.stroke();
            cr.arc(0.35, 0.52, 0.075, 0.0, 2.0 * PI);
            let _ = cr.fill();
            cr.arc(0.65, 0.52, 0.075, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
        "openrouter" => {
            // 3-node branching router.
            cr.set_line_width(0.085);
            cr.move_to(0.24, 0.50);
            cr.curve_to(0.46, 0.50, 0.52, 0.26, 0.74, 0.26);
            let _ = cr.stroke();
            cr.move_to(0.24, 0.50);
            cr.curve_to(0.46, 0.50, 0.52, 0.74, 0.74, 0.74);
            let _ = cr.stroke();
            for (nx, ny) in [(0.22, 0.50), (0.76, 0.26), (0.76, 0.74)] {
                cr.arc(nx, ny, 0.10, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
        }
        "deepseek" => {
            // Stylized curved fin / wave.
            cr.move_to(0.16, 0.66);
            cr.curve_to(0.22, 0.24, 0.58, 0.14, 0.84, 0.30);
            cr.curve_to(0.64, 0.36, 0.56, 0.50, 0.68, 0.68);
            cr.curve_to(0.48, 0.82, 0.24, 0.80, 0.16, 0.66);
            cr.close_path();
            let _ = cr.fill();
        }
        "settings" => {
            // Gear ring with 8 teeth.
            cr.set_line_width(0.09);
            cr.arc(0.5, 0.5, 0.22, 0.0, 2.0 * PI);
            let _ = cr.stroke();
            cr.set_line_width(0.10);
            for i in 0..8 {
                let ang = (i as f64) * (PI / 4.0);
                cr.move_to(0.5 + 0.26 * ang.cos(), 0.5 + 0.26 * ang.sin());
                cr.line_to(0.5 + 0.39 * ang.cos(), 0.5 + 0.39 * ang.sin());
                let _ = cr.stroke();
            }
        }
        _ => {
            // Generic circular meter arc + needle.
            cr.set_line_width(0.10);
            cr.arc(0.5, 0.52, 0.34, 0.78 * PI, 2.22 * PI);
            let _ = cr.stroke();
            cr.move_to(0.5, 0.54);
            cr.line_to(0.68, 0.32);
            let _ = cr.stroke();
        }
    }

    let _ = cr.restore();
}

fn round_rect(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

/// Fixed `size × size` vector logo widget for tabs, overview cards, and titles.
pub fn provider_icon_widget(
    id: &str,
    size: i32,
    tint: Option<(f64, f64, f64)>,
) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder()
        .content_width(size)
        .content_height(size)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    let id_owned = id.to_string();
    let (r, g, b) = tint.unwrap_or((0.92, 0.92, 0.94));
    area.set_draw_func(move |_da, cr, w, h| {
        let s = w.min(h) as f64;
        if s > 0.0 {
            let ox = (w as f64 - s) / 2.0;
            let oy = (h as f64 - s) / 2.0;
            let _ = cr.save();
            cr.translate(ox, oy);
            draw_provider_logo(cr, &id_owned, s, r, g, b, 1.0);
            let _ = cr.restore();
        }
    });
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::CURATED_PROVIDERS;

    fn render_pixel_count(id: &str) -> usize {
        let surface = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, 32, 32)
            .expect("icon surface");
        {
            let cr = gtk::cairo::Context::new(&surface).expect("icon ctx");
            draw_provider_logo(&cr, id, 32.0, 1.0, 1.0, 1.0, 1.0);
        }
        let data = surface.take_data().expect("surface bytes");
        data.chunks_exact(4).filter(|px| px[3] > 0).count()
    }

    #[test]
    fn all_curated_and_nav_icons_render_pixels() {
        for meta in CURATED_PROVIDERS {
            let n = render_pixel_count(meta.id);
            assert!(n >= 40, "icon '{}' drew too few pixels ({n})", meta.id);
        }
        for nav in ["overview", "settings", "unknown-provider"] {
            let n = render_pixel_count(nav);
            assert!(n >= 40, "icon '{nav}' drew too few pixels ({n})");
        }
    }
}
