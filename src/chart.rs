//! Daily-token chart (Cairo, last ≤30 days) + per-model breakdown rows —
//! the piece the official CodexBar Linux UI is missing.

use gtk4 as gtk;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::RefCell;

use crate::fmt::fmt_tokens;
use crate::models::{aggregate_models, CostEntry, DailyCost};
use gtk::{Accessible, Buildable, ConstraintTarget};

glib::wrapper! {
    pub struct DailyTokenChart(ObjectSubclass<ChartImp>)
        @extends gtk::DrawingArea, gtk::Widget,
        @implements Accessible, Buildable, ConstraintTarget;
}

impl DailyTokenChart {
    /// `readout` gets "Dec 9 · 2.5M · gemini-4-hydrogen" on hover.
    pub fn new(readout: gtk::Label) -> Self {
        let obj: Self = glib::Object::builder().build();
        obj.set_height_request(120);
        obj.set_hexpand(true);
        obj.imp().readout.borrow_mut().replace(readout);

        let weak = obj.downgrade();
        let controller = gtk::EventControllerMotion::new();
        controller.connect_motion(move |_, x, _y| {
            if let Some(obj) = weak.upgrade() {
                obj.imp().hover_at(x);
            }
        });
        let weak_leave = obj.downgrade();
        controller.connect_leave(move |_| {
            if let Some(obj) = weak_leave.upgrade() {
                obj.imp().clear_readout();
            }
        });
        obj.add_controller(controller);
        obj
    }

    pub fn set_daily(&self, daily: &[DailyCost]) {
        let imp = self.imp();
        *imp.data.borrow_mut() = daily
            .iter()
            .map(|d| DailyPoint {
                date: d.date,
                tokens: d.total_tokens,
                top_model: d
                    .model_breakdowns
                    .iter()
                    .max_by_key(|m| m.total_tokens)
                    .map(|m| m.model_name.clone())
                    .unwrap_or_default(),
            })
            .collect();
        self.queue_draw();
    }
}

#[derive(Debug, Clone)]
struct DailyPoint {
    date: chrono::NaiveDate,
    tokens: u64,
    top_model: String,
}

#[derive(Default)]
pub struct ChartImp {
    data: RefCell<Vec<DailyPoint>>,
    readout: RefCell<Option<gtk::Label>>,
}

#[glib::object_subclass]
impl ObjectSubclass for ChartImp {
    const NAME: &'static str = "LlmDailyTokenChart";
    type Type = DailyTokenChart;
    type ParentType = gtk::DrawingArea;
}

impl ObjectImpl for ChartImp {}

impl DrawingAreaImpl for ChartImp {}

impl WidgetImpl for ChartImp {
    fn snapshot(&self, snapshot: &gtk::Snapshot) {
        self.parent_snapshot(snapshot);
        let obj = self.obj();
        let (w, h) = (obj.width() as f64, obj.height() as f64);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let bounds = gtk::graphene::Rect::new(0.0, 0.0, w as f32, h as f32);
        let cr = snapshot.append_cairo(&bounds);

        let data = self.data.borrow();
        if data.is_empty() {
            return;
        }
        let max = data.iter().map(|d| d.tokens).max().unwrap_or(1).max(1) as f64;
        let slot = w / data.len() as f64;
        let bar_w = (slot * 0.7).max(1.0);
        let accent: (f64, f64, f64) = (0.22, 0.47, 0.85);

        for (i, d) in data.iter().enumerate() {
            let frac = d.tokens as f64 / max;
            let bh = (h - 8.0) * frac;
            let x = i as f64 * slot + (slot - bar_w) / 2.0;
            let y = h - bh;
            // Today's bar is brighter than history.
            let (r, g, b) = if i == data.len() - 1 {
                (accent.0 + 0.15, accent.1 + 0.1, accent.2 + 0.05)
            } else {
                accent
            };
            cr.set_source_rgb(r.min(1.0), g.min(1.0), b.min(1.0));
            cr.rectangle(x, y, bar_w, bh);
            let _ = cr.fill();
        }
    }
}

impl ChartImp {
    fn hover_at(&self, x: f64) {
        let data = self.data.borrow();
        if data.is_empty() {
            return;
        }
        let w = self.obj().width() as f64;
        if w <= 0.0 {
            return;
        }
        let slot = w / data.len() as f64;
        let idx = ((x / slot) as usize).min(data.len() - 1);
        let d = &data[idx];
        if let Some(label) = self.readout.borrow().as_ref() {
            label.set_label(&format!(
                "{} · {} · {}",
                d.date.format("%b %-d"),
                fmt_tokens(d.tokens),
                d.top_model
            ));
        }
    }

    fn clear_readout(&self) {
        if let Some(label) = self.readout.borrow().as_ref() {
            label.set_label("");
        }
    }
}

/// Per-model totals across the 30-day window, sorted by tokens (desc).
pub fn model_breakdown_rows(entries: &[CostEntry]) -> gtk::Box {
    let models = aggregate_models(entries);

    let box_ = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .margin_top(4)
        .build();

    let header = gtk::Label::builder()
        .label("Models · 30d")
        .halign(gtk::Align::Start)
        .build();
    header.add_css_class("dim");
    box_.append(&header);

    let max = models.first().map(|(_, t)| *t).unwrap_or(1).max(1) as f64;
    for (name, tokens) in &models {
        let row = gtk::Box::builder().spacing(8).build();
        let label = gtk::Label::builder()
            .label(name)
            .halign(gtk::Align::Start)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        row.append(&label);
        let count = gtk::Label::builder()
            .label(&fmt_tokens(*tokens))
            .halign(gtk::Align::End)
            .hexpand(true)
            .build();
        count.add_css_class("dim");
        row.append(&count);
        box_.append(&row);

        let bar = gtk::ProgressBar::new();
        bar.set_fraction(*tokens as f64 / max);
        bar.add_css_class("quota-ok");
        box_.append(&bar);
    }

    if models.is_empty() {
        box_.append(&crate::ui::cards::status_line("No model data yet"));
    }
    box_
}

/// Public so the UI can pass cost entries straight through.
pub fn aggregate_for_rows(entries: &[CostEntry]) -> Vec<(String, u64)> {
    aggregate_models(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::parse_cost;

    #[test]
    fn aggregate_models_sums_per_model() {
        let entries = parse_cost(include_str!("../samples/antigravity-cost.json")).unwrap();
        let got = aggregate_models(&entries);
        assert_eq!(got, vec![("gemini-4-hydrogen".to_string(), 2_520_366)]);
    }

    #[test]
    fn aggregate_models_sorted_desc() {
        let json = r#"[{"daily":[
            {"date":"2026-12-08","totalTokens":300,"inputTokens":0,"outputTokens":0,"cacheReadTokens":0,"cacheCreationTokens":0,"reasoningTokens":0,
             "modelBreakdowns":[{"modelName":"a","totalTokens":200},{"modelName":"b","totalTokens":100}]},
            {"date":"2026-12-09","totalTokens":700,"inputTokens":0,"outputTokens":0,"cacheReadTokens":0,"cacheCreationTokens":0,"reasoningTokens":0,
             "modelBreakdowns":[{"modelName":"b","totalTokens":700}]}
        ]}]"#;
        let entries = parse_cost(json).unwrap();
        let got = aggregate_models(&entries);
        assert_eq!(got, vec![("b".to_string(), 800), ("a".to_string(), 200)]);
    }

}
