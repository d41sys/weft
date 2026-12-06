//! Telemetry visualizations: semicircular GPU vector [`Gauge`] (with radial scale ticks,
//! endpoint indicator cap & min/max labels) and interactive [`Sparkline`] (using ezcross
//! quadratic-Bézier smooth rounded-corner curves, hover crosshair & hollow ring marker).

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, Cursor, Cx, El, Family, Join, Key, Path, Point, Rect, Role, col, el,
    path, row, text,
};

use crate::chart::{smooth_rounded_area, smooth_rounded_path, smooth_step_vertices};
use crate::choice::Tone;
use crate::look::{Handler, gentle, slip_spring, tone_color};

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

/// A 220° semicircular GPU vector gauge with radial scale ticks, endpoint cap indicator,
/// min/max bounds, centered metric readout, and tonal threshold coloring.
pub struct Gauge {
    key: Key,
    label: String,
    value: f64,
    min: f64,
    max: f64,
    unit: String,
    size: f32,
    stroke: f32,
    tone: Option<Tone>,
    show_bounds: bool,
}

impl Gauge {
    /// Creates a gauge showing `value` (default range `0.0..=100.0`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f64) -> Gauge {
        Gauge {
            key: key.into(),
            label: label.into(),
            value,
            min: 0.0,
            max: 100.0,
            unit: "%".to_string(),
            size: 118.0,
            stroke: 8.5,
            tone: None,
            show_bounds: true,
        }
    }

    /// Sets the inclusive `[min, max]` range.
    pub fn range(mut self, min: f64, max: f64) -> Self {
        self.min = min.min(max);
        self.max = max.max(min);
        self
    }

    /// Sets the unit suffix shown beside the value (e.g. `"%"`, `"ms"`, `"GB"`).
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Sets the outer diameter in logical px (default `118.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(76.0, 220.0);
        self
    }

    /// Sets the arc stroke thickness in logical px (default `8.5`).
    pub fn stroke(mut self, px: f32) -> Self {
        self.stroke = px.clamp(4.0, 18.0);
        self
    }

    /// Overrides automatic threshold coloring with a fixed semantic [`Tone`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Shows or hides min/max scale labels under the arc endpoints (default `true`).
    pub fn show_bounds(mut self, on: bool) -> Self {
        self.show_bounds = on;
        self
    }

    /// Normalized `[0.0, 1.0]` fill ratio.
    pub fn ratio(&self) -> f32 {
        let span = (self.max - self.min).max(f64::EPSILON);
        ((self.value - self.min) / span).clamp(0.0, 1.0) as f32
    }

    /// Builds the gauge element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let ratio = self.ratio();
        let tone = self.tone.unwrap_or(if ratio >= 0.85 {
            Tone::Danger
        } else if ratio >= 0.65 {
            Tone::Warning
        } else {
            Tone::Success
        });
        let arc_col = tone_color(t, tone);
        let sz = self.size;
        let center = sz * 0.5;
        let radius = (sz - self.stroke * 2.0 - 8.0) * 0.5;
        // 220° sweep from 160° (bottom-left) clockwise to 380° (bottom-right)
        let start = 160.0_f32.to_radians();
        let sweep = 220.0_f32.to_radians();
        let mut arc_path = Path::new();
        arc_path.arc(Point::new(center, center), radius, radius, start, sweep);
        let view = Rect::new(0.0, 0.0, sz, sz);

        // Subtle inner radial tick marks at 0%, 25%, 50%, 75%, 100%
        let mut ticks = Path::new();
        let inner_r = (radius - self.stroke * 0.65 - 4.5).max(8.0);
        let outer_r = (radius - self.stroke * 0.65 - 1.5).max(10.0);
        for i in 0..=4 {
            let ang = start + sweep * (i as f32 / 4.0);
            let (sin_a, cos_a) = ang.sin_cos();
            ticks.move_to(Point::new(
                center + inner_r * cos_a,
                center + inner_r * sin_a,
            ));
            ticks.line_to(Point::new(
                center + outer_r * cos_a,
                center + outer_r * sin_a,
            ));
        }

        let track_col = if t.scheme.is_dark() { c.sunken } else { c.line };
        let track = path(arc_path.clone())
            .view_box(view)
            .path_stroke(track_col, self.stroke)
            .stroke_cap(Cap::Round)
            .size(sz, sz)
            .absolute()
            .left(0.0)
            .top(0.0);
        let fill = path(arc_path)
            .view_box(view)
            .path_stroke(arc_col, self.stroke)
            .stroke_cap(Cap::Round)
            .trim(0.0, ratio.max(0.001))
            .animate(gentle(t))
            .size(sz, sz)
            .absolute()
            .left(0.0)
            .top(0.0);
        let tick_layer = path(ticks)
            .view_box(view)
            .path_stroke(c.line_strong.with_alpha(0.75), 1.25)
            .stroke_cap(Cap::Round)
            .size(sz, sz)
            .absolute()
            .left(0.0)
            .top(0.0);

        // Crisp endpoint indicator dot sitting on the active arc tip
        let tip_angle = start + sweep * ratio;
        let tip_x = center + radius * tip_angle.cos();
        let tip_y = center + radius * tip_angle.sin();
        let tip_d = (self.stroke * 0.62).clamp(4.5, 8.0);
        let tip_dot = el()
            .key(format!("{}:tip", self.key))
            .absolute()
            .left(tip_x - tip_d * 0.5)
            .top(tip_y - tip_d * 0.5)
            .size(tip_d, tip_d)
            .radius(tip_d * 0.5)
            .fill(c.raised)
            .animate(gentle(t));

        let value_str = if (self.value.fract()).abs() < 0.05 {
            format!("{:.0}{}", self.value, self.unit)
        } else {
            format!("{:.1}{}", self.value, self.unit)
        };

        let scale = t.text.sm.size / 13.0;
        let value_size = scaled(t, (sz * 0.175).clamp(13.0, 24.0));
        let dial_h = if scale > 1.0 {
            (sz * 0.78).max(sz * 0.35 + (value_size + t.text.xs.size) * 1.35)
        } else {
            sz * 0.78
        };
        let dial = el()
            .size(sz, dial_h)
            .clip()
            .child(track)
            .child(tick_layer)
            .child(fill)
            .child(tip_dot)
            .child(
                col()
                    .absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(sz * 0.35)
                    .align(Align::Center)
                    .gap(2.0)
                    .child(
                        text(value_str.clone())
                            .family(Family::Mono)
                            .font_size(value_size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.label.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    ),
            );

        let mut out = col()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .value_text(value_str)
            .align(Align::Center)
            .gap(2.0)
            .child(dial);

        if self.show_bounds {
            out = out.child(
                row()
                    .w(sz * 0.84)
                    .align(Align::Center)
                    .child(
                        text(format!("{:.0}", self.min))
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.text_faint)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("{:.0}", self.max))
                            .family(Family::Mono)
                            .font_size(scaled(t, 11.0))
                            .color(c.text_faint),
                    ),
            );
        }
        out
    }
}

/// Interactive inline GPU vector sparkline for tables, KPI cards, and telemetry rows,
/// using ezcross quadratic-Bézier rounded corners (zero overshoot), optional smooth-step mode,
/// hover vertical crosshair, hollow ring marker, and live value readout.
pub struct Sparkline<S = ()> {
    key: Key,
    label: String,
    values: Vec<f64>,
    width: f32,
    height: f32,
    area: bool,
    stepped: bool,
    tone: Option<Tone>,
    color: Option<Color>,
    delta: Option<String>,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> Sparkline<S> {
    /// Creates an inline sparkline from `values`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
    ) -> Sparkline<S> {
        Sparkline {
            key: key.into(),
            label: label.into(),
            values: values.into_iter().collect(),
            width: 124.0,
            height: 32.0,
            area: true,
            stepped: false,
            tone: None,
            color: None,
            delta: None,
            active: None,
            on_hover: None,
        }
    }

    /// Sets the canvas size in logical px (default `124 × 32`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(44.0);
        self.height = height.max(18.0);
        self
    }

    /// Toggles the subtle translucent area wash beneath the trendline (default `true`).
    pub fn area(mut self, on: bool) -> Self {
        self.area = on;
        self
    }

    /// Enables ezcross smooth-step plateaus with rounded transitions (default `false`).
    pub fn stepped(mut self, on: bool) -> Self {
        self.stepped = on;
        self
    }

    /// Sets a semantic [`Tone`] for the line and delta label.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets an explicit stroke color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Appends a compact trend delta readout beside the sparkline (e.g. `"+14.2%"`).
    pub fn delta(mut self, words: impl Into<String>) -> Self {
        self.delta = Some(words.into());
        self
    }

    /// Sets the currently hovered sample index (shows crosshair, hollow dot & live readout).
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Called with `Some(index)` while hovering samples and `None` on leave.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the sparkline element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let auto_tone = if self.values.len() >= 2 {
            if self.values.last() >= self.values.first() {
                Tone::Success
            } else {
                Tone::Danger
            }
        } else {
            Tone::Accent
        };
        let stroke_col = self
            .color
            .unwrap_or_else(|| tone_color(t, self.tone.unwrap_or(auto_tone)));
        let w = self.width;
        let h = self.height;
        let pad = 4.0;
        let inner_w = (w - pad * 2.0).max(1.0);
        let inner_h = (h - pad * 2.0).max(1.0);
        let active_idx = self.active.filter(|&i| i < self.values.len());

        let mut canvas = el().size(w, h).shrink(0.0);
        if self.values.len() >= 2 {
            let mut min_v = f64::INFINITY;
            let mut max_v = f64::NEG_INFINITY;
            for &v in &self.values {
                if v.is_finite() {
                    min_v = min_v.min(v);
                    max_v = max_v.max(v);
                }
            }
            if !min_v.is_finite() || (max_v - min_v).abs() < 1e-6 {
                min_v = 0.0;
                max_v = 1.0;
            }
            let n = self.values.len();
            let raw_pts: Vec<Point> = self
                .values
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let x = pad + (i as f32 / (n - 1) as f32) * inner_w;
                    let norm = ((v - min_v) / (max_v - min_v)).clamp(0.0, 1.0) as f32;
                    let y = pad + (1.0 - norm) * inner_h;
                    Point::new(x, y)
                })
                .collect();

            let curve_pts = if self.stepped {
                smooth_step_vertices(&raw_pts, inner_h)
            } else {
                raw_pts.clone()
            };
            let corner_px = if self.stepped { 5.0 } else { 7.0 };
            let view = Rect::new(0.0, 0.0, w, h);

            if self.area {
                let area_p = smooth_rounded_area(&curve_pts, h - pad, corner_px);
                canvas = canvas.child(
                    path(area_p)
                        .view_box(view)
                        .path_fill(stroke_col.with_alpha(if t.scheme.is_dark() {
                            0.16
                        } else {
                            0.11
                        }))
                        .size(w, h)
                        .absolute()
                        .left(0.0)
                        .top(0.0),
                );
            }
            let line_p = smooth_rounded_path(&curve_pts, corner_px);
            canvas = canvas.child(
                path(line_p)
                    .view_box(view)
                    .path_stroke(stroke_col, 1.75)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            );

            // Ezcross hover crosshair + hollow ring marker (or subtle end-point ring when idle)
            if let Some(idx) = active_idx {
                let pt = raw_pts[idx];
                canvas = canvas
                    .child(
                        el().key(format!("{}:xhair", self.key))
                            .absolute()
                            .left(pt.x - 0.5)
                            .top(pad * 0.5)
                            .size(1.0, h - pad)
                            .fill(c.text_muted.with_alpha(0.6))
                            .animate(slip_spring()),
                    )
                    .child(
                        el().key(format!("{}:dot", self.key))
                            .absolute()
                            .left(pt.x - 3.5)
                            .top(pt.y - 3.5)
                            .size(7.0, 7.0)
                            .radius(3.5)
                            .fill(c.raised)
                            .border(1.75, stroke_col)
                            .animate(slip_spring()),
                    );
            } else if let Some(last) = raw_pts.last() {
                canvas = canvas.child(
                    el().absolute()
                        .left(last.x - 3.0)
                        .top(last.y - 3.0)
                        .size(6.0, 6.0)
                        .radius(3.0)
                        .fill(c.raised)
                        .border(1.75, stroke_col),
                );
            }

            if let Some(on_h) = self.on_hover {
                let mut hit = row()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .cursor(Cursor::Pointer);
                for i in 0..n {
                    let f = Rc::clone(&on_h);
                    hit = hit.child(
                        el().key(format!("{}:h:{i}", self.key))
                            .w(0.0)
                            .grow(1.0)
                            .h_full()
                            .on_hover_with(move |s, a, over| {
                                if over {
                                    f(s, a, Some(i));
                                }
                            }),
                    );
                }
                let f_out = on_h;
                hit = hit.on_hover_with(move |s, a, over| {
                    if !over {
                        f_out(s, a, None);
                    }
                });
                canvas = canvas.child(hit);
            }
        }

        let mut r = row()
            .key(self.key)
            .role(Role::Image)
            .label(self.label)
            .align(Align::Center)
            .gap(8.0)
            .child(canvas);

        if let Some(idx) = active_idx {
            let v = self.values[idx];
            let txt = if (v.round() - v).abs() < 1e-2 {
                format!("{v:.0}")
            } else {
                format!("{v:.1}")
            };
            r = r.child(
                text(txt)
                    .w(54.0)
                    .shrink(0.0)
                    .text_align(weft::TextAlign::End)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
        } else if let Some(delta) = self.delta {
            r = r.child(
                text(delta)
                    .w(54.0)
                    .shrink(0.0)
                    .text_align(weft::TextAlign::End)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(stroke_col),
            );
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauge_ratio_clamps_within_range() {
        let g = Gauge::new("g", "CPU", 75.0).range(0.0, 100.0);
        assert!((g.ratio() - 0.75).abs() < 1e-5);
        let hi = Gauge::new("g2", "Over", 140.0).range(0.0, 100.0);
        assert_eq!(hi.ratio(), 1.0);
        let lo = Gauge::new("g3", "Under", -10.0).range(0.0, 100.0);
        assert_eq!(lo.ratio(), 0.0);
    }

    #[test]
    fn sparkline_stores_values_and_delta() {
        let sp = Sparkline::<()>::new("sp", "Latency", [12.0, 15.0, 9.0, 11.0])
            .stepped(true)
            .delta("-8.3%");
        assert_eq!(sp.values.len(), 4);
        assert!(sp.stepped);
        assert_eq!(sp.delta.as_deref(), Some("-8.3%"));
    }
}
