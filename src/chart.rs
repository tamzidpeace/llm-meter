//! Hourly & Daily token charts (Cairo, rounded bars + hover readout) and
//! per-model breakdown rows with optional USD cost.

use gtk4 as gtk;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

use crate::fmt::{fmt_tokens, fmt_usd};
use crate::models::{aggregate_models_with_cost, CostEntry, DailyCost, HourlyPoint, ModelBreakdown};
use crate::pricing::estimate_daily_cost;
use gtk::{Accessible, Buildable, ConstraintTarget};

#[derive(Debug, Clone)]
pub struct BarPoint {
    pub value: u64,
    pub hover_text: String,
}

glib::wrapper! {
    pub struct DailyTokenChart(ObjectSubclass<ChartImp>)
        @extends gtk::DrawingArea, gtk::Widget,
        @implements Accessible, Buildable, ConstraintTarget;
}

impl DailyTokenChart {
    pub fn new(readout: gtk::Label, accent: (f64, f64, f64)) -> Self {
        let obj: Self = glib::Object::builder().build();
        obj.set_height_request(64);
        obj.set_hexpand(true);
        readout.set_label("Hover a bar for details");
        let imp = obj.imp();
        imp.readout.borrow_mut().replace(readout);
        imp.accent.set(accent);
        imp.hovered.set(None);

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
        let pts = daily
            .iter()
            .map(|d| {
                let top_model = d
                    .model_breakdowns
                    .iter()
                    .max_by_key(|m| m.total_tokens)
                    .map(|m| m.model_name.as_str())
                    .unwrap_or("");
                let mut parts = vec![
                    d.date.format("%b %-d").to_string(),
                    fmt_tokens(d.total_tokens),
                ];
                if let Some(c) = estimate_daily_cost(d) {
                    parts.push(fmt_usd(c));
                }
                if !top_model.is_empty() {
                    parts.push(top_model.to_string());
                }
                BarPoint {
                    value: d.total_tokens,
                    hover_text: parts.join(" · "),
                }
            })
            .collect();
        self.set_points(pts);
    }

    pub fn set_hourly(&self, hourly: &[HourlyPoint]) {
        let pts = hourly
            .iter()
            .map(|h| {
                let mut parts = vec![h.label.clone(), fmt_tokens(h.tokens)];
                if h.requests > 0 {
                    parts.push(format!("{} reqs", h.requests));
                }
                BarPoint {
                    value: h.tokens,
                    hover_text: parts.join(" · "),
                }
            })
            .collect();
        self.set_points(pts);
    }

    pub fn set_points(&self, pts: Vec<BarPoint>) {
        let imp = self.imp();
        *imp.data.borrow_mut() = pts;
        imp.hovered.set(None);
        self.queue_draw();
    }
}

pub struct ChartImp {
    data: RefCell<Vec<BarPoint>>,
    readout: RefCell<Option<gtk::Label>>,
    accent: Cell<(f64, f64, f64)>,
    hovered: Cell<Option<usize>>,
}

impl Default for ChartImp {
    fn default() -> Self {
        Self {
            data: RefCell::new(Vec::new()),
            readout: RefCell::new(None),
            accent: Cell::new((0.22, 0.47, 0.85)),
            hovered: Cell::new(None),
        }
    }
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
        let max = data.iter().map(|d| d.value).max().unwrap_or(1).max(1) as f64;
        let slot = w / data.len() as f64;
        let bar_w = (slot * 0.72).max(2.0);
        let accent = self.accent.get();
        let hovered = self.hovered.get();

        for (i, d) in data.iter().enumerate() {
            let x = i as f64 * slot + (slot - bar_w) / 2.0;
            let frac = d.value as f64 / max;
            let bh = if d.value == 0 {
                2.5
            } else {
                ((h - 8.0) * frac).max(4.0)
            };
            let y = h - bh;

            let is_active = hovered == Some(i) || (hovered.is_none() && i == data.len() - 1);
            if d.value == 0 {
                cr.set_source_rgba(accent.0, accent.1, accent.2, 0.28);
            } else if is_active {
                cr.set_source_rgb(
                    (accent.0 + 0.12).min(1.0),
                    (accent.1 + 0.12).min(1.0),
                    (accent.2 + 0.12).min(1.0),
                );
            } else {
                cr.set_source_rgba(accent.0, accent.1, accent.2, 0.78);
            }

            let radius = (bar_w / 2.0).min(3.5).min(bh / 2.0);
            rounded_top_bar(&cr, x, y, bar_w, bh, radius);
            let _ = cr.fill();
        }
    }
}

fn rounded_top_bar(
    cr: &gtk::cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
) {
    if r <= 0.5 {
        cr.rectangle(x, y, w, h);
        return;
    }
    let pi = std::f64::consts::PI;
    cr.new_sub_path();
    cr.move_to(x, y + h);
    cr.line_to(x, y + r);
    cr.arc(x + r, y + r, r, pi, 1.5 * pi);
    cr.line_to(x + w - r, y);
    cr.arc(x + w - r, y + r, r, 1.5 * pi, 2.0 * pi);
    cr.line_to(x + w, y + h);
    cr.close_path();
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
        let idx = ((x / slot).floor().max(0.0) as usize).min(data.len() - 1);
        if self.hovered.get() != Some(idx) {
            self.hovered.set(Some(idx));
            self.obj().queue_draw();
        }
        if let Some(label) = self.readout.borrow().as_ref() {
            label.set_label(&data[idx].hover_text);
        }
    }

    fn clear_readout(&self) {
        if self.hovered.get().is_some() {
            self.hovered.set(None);
            self.obj().queue_draw();
        }
        if let Some(label) = self.readout.borrow().as_ref() {
            label.set_label("Hover a bar for details");
        }
    }
}

/// Per-model totals with optional cost, sorted by tokens desc.
pub fn model_breakdown_rows_list(
    models: &[(String, u64, Option<f64>)],
    heading: &str,
    bar_class: &str,
) -> gtk::Box {
    let box_ = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .margin_top(4)
        .build();

    if !heading.is_empty() {
        let header = gtk::Label::builder()
            .label(heading)
            .halign(gtk::Align::Start)
            .build();
        header.add_css_class("section-caps");
        box_.append(&header);
    }

    let max = models.first().map(|(_, t, _)| *t).unwrap_or(1).max(1) as f64;
    for (name, tokens, cost) in models {
        let row = gtk::Box::builder().spacing(8).build();
        let label = gtk::Label::builder()
            .label(name)
            .halign(gtk::Align::Start)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        label.add_css_class("compact-text");
        row.append(&label);

        let right_text = match cost {
            Some(c) if *c > 0.0 => format!("{} · {}", fmt_tokens(*tokens), fmt_usd(*c)),
            _ => fmt_tokens(*tokens),
        };
        let count = gtk::Label::builder()
            .label(&right_text)
            .halign(gtk::Align::End)
            .hexpand(true)
            .build();
        count.add_css_class("dim");
        row.append(&count);
        box_.append(&row);

        let bar = gtk::ProgressBar::new();
        bar.set_fraction(*tokens as f64 / max);
        bar.add_css_class(bar_class);
        box_.append(&bar);
    }

    if models.is_empty() {
        box_.append(&crate::ui::cards::status_line("No model data yet"));
    }
    box_
}

/// Convenience wrapper for `CostEntry` daily model breakdowns.
pub fn model_breakdown_rows(entries: &[CostEntry], bar_class: &str) -> gtk::Box {
    let models = aggregate_models_with_cost(entries);
    model_breakdown_rows_list(&models, "Models · 30d", bar_class)
}

/// Convenience wrapper for `ModelBreakdown` slices (e.g. hourly z.ai summary).
pub fn model_summary_rows(models: &[ModelBreakdown]) -> gtk::Box {
    let box_ = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    for m in models {
        let row = gtk::Box::builder().spacing(8).build();
        let name = gtk::Label::builder()
            .label(&m.model_name)
            .halign(gtk::Align::Start)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        name.add_css_class("compact-text");
        let val = gtk::Label::builder()
            .label(&fmt_tokens(m.total_tokens))
            .halign(gtk::Align::End)
            .hexpand(true)
            .build();
        val.add_css_class("quota-title");
        row.append(&name);
        row.append(&val);
        box_.append(&row);
    }
    box_
}

#[cfg(test)]
mod tests {
    use crate::models::{aggregate_models, parse_cost};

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
