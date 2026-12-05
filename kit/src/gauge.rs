//! Telemetry visualizations: semicircular GPU vector [`Gauge`] (inspired by Mantine & Activity
//! Monitor) and compact inline [`Sparkline`] (inspired by Tremor & Vercel dashboards).

use weft::{
    Align, Cap, Color, Cx, El, Family, Key, Path, Point, Rect, Role, col, el, path, row, text,
};

use crate::choice::Tone;
use crate::look::{gentle, tone_color};

/// A 220° semicircular GPU vector gauge with centered metric readout, unit, and tonal threshold
/// coloring.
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
            size: 112.0,
            stroke: 9.0,
            tone: None,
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

    /// Sets the outer diameter in logical px (default `112.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(72.0, 220.0);
        self
    }

    /// Sets the arc stroke thickness in logical px (default `9.0`).
    pub fn stroke(mut self, px: f32) -> Self {
        self.stroke = px.clamp(4.0, 18.0);
        self
    }

    /// Overrides automatic threshold coloring with a fixed semantic [`Tone`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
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
        let radius = (sz - self.stroke * 2.0) * 0.5;
        // 220° sweep from 160° (bottom-left) clockwise to 380° (bottom-right)
        let start = 160.0_f32.to_radians();
        let sweep = 220.0_f32.to_radians();
        let mut arc_path = Path::new();
        arc_path.arc(Point::new(center, center), radius, radius, start, sweep);
        let view = Rect::new(0.0, 0.0, sz, sz);

        let track = path(arc_path.clone())
            .view_box(view)
            .path_stroke(c.sunken, self.stroke)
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

        let value_str = if (self.value.fract()).abs() < 0.05 {
            format!("{:.0}{}", self.value, self.unit)
        } else {
            format!("{:.1}{}", self.value, self.unit)
        };

        let dial = el()
            .size(sz, sz * 0.82)
            .clip()
            .child(track)
            .child(fill)
            .child(
                col()
                    .absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(sz * 0.34)
                    .align(Align::Center)
                    .gap(2.0)
                    .child(
                        text(value_str.clone())
                            .family(Family::Mono)
                            .font_size((sz * 0.18).clamp(13.0, 24.0))
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(
                        text(self.label.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            );

        col()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .value_text(value_str)
            .align(Align::Center)
            .child(dial)
    }
}

/// Compact inline GPU vector sparkline for tables, KPI cards, and status rows.
pub struct Sparkline {
    key: Key,
    label: String,
    values: Vec<f64>,
    width: f32,
    height: f32,
    area: bool,
    tone: Option<Tone>,
    color: Option<Color>,
    delta: Option<String>,
}

impl Sparkline {
    /// Creates an inline sparkline from `values`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
    ) -> Sparkline {
        Sparkline {
            key: key.into(),
            label: label.into(),
            values: values.into_iter().collect(),
            width: 112.0,
            height: 28.0,
            area: true,
            tone: None,
            color: None,
            delta: None,
        }
    }

    /// Sets the canvas size in logical px (default `112 × 28`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(40.0);
        self.height = height.max(16.0);
        self
    }

    /// Toggles the subtle translucent area wash beneath the trendline (default `true`).
    pub fn area(mut self, on: bool) -> Self {
        self.area = on;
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

    /// Builds the sparkline element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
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
        let pad = 3.0;
        let inner_w = (w - pad * 2.0).max(1.0);
        let inner_h = (h - pad * 2.0).max(1.0);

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
            let pts: Vec<Point> = self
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

            let view = Rect::new(0.0, 0.0, w, h);
            if self.area {
                let mut area_p = Path::new();
                area_p.move_to(Point::new(pts[0].x, h - pad));
                for p in &pts {
                    area_p.line_to(*p);
                }
                area_p.line_to(Point::new(pts[n - 1].x, h - pad));
                area_p.close();
                canvas = canvas.child(
                    path(area_p)
                        .view_box(view)
                        .path_fill(stroke_col.with_alpha(if t.scheme.is_dark() {
                            0.18
                        } else {
                            0.12
                        }))
                        .size(w, h)
                        .absolute()
                        .left(0.0)
                        .top(0.0),
                );
            }
            let mut line_p = Path::new();
            line_p.move_to(pts[0]);
            for p in &pts[1..] {
                line_p.line_to(*p);
            }
            canvas = canvas.child(
                path(line_p)
                    .view_box(view)
                    .path_stroke(stroke_col, 1.75)
                    .stroke_cap(Cap::Round)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            );
            // Highlight final endpoint dot
            let last = pts[n - 1];
            canvas = canvas.child(
                el().absolute()
                    .left(last.x - 2.5)
                    .top(last.y - 2.5)
                    .size(5.0, 5.0)
                    .radius(2.5)
                    .fill(stroke_col),
            );
        }

        let mut out = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(8.0)
            .child(canvas);
        if let Some(d) = self.delta {
            out = out.child(
                text(d)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(if self.tone.is_some() || self.color.is_some() {
                        stroke_col
                    } else {
                        c.text_strong
                    }),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauge_ratio_clamps_within_range() {
        let g = Gauge::new("g", "CPU", 75.0).range(0.0, 100.0);
        assert!((g.ratio() - 0.75).abs() < 1e-6);
        let over = Gauge::new("g2", "Load", 200.0).range(0.0, 100.0);
        assert_eq!(over.ratio(), 1.0);
        let under = Gauge::new("g3", "Temp", -20.0).range(0.0, 100.0);
        assert_eq!(under.ratio(), 0.0);
    }
}
