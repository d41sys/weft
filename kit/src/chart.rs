//! [`BarChart`], and the rounded-corner curves the line charts and sparklines draw with:
//! [`smooth_rounded_path`], [`smooth_rounded_area`] and [`smooth_step_vertices`].

use std::rc::Rc;

use weft::{Act, Color, Cx, El, Key, Path, Point, Role};

use crate::bars::{Bar, BarEntrance, Bars, Fit, Group, Trace, lying_row};
use crate::chart_parts::{ChartBase, chart_builders};
use crate::choice::Tone;
use crate::look::{Handler, scaled, tone_color};

/// Replaces every interior vertex of `pts` with a quadratic-Bézier rounded corner
/// (`corner_px` logical px either side, clamped to 48% of the adjacent segment lengths),
/// producing a smooth rounded-corner curve shape with zero overshoot.
pub(crate) fn smooth_rounded_path(pts: &[Point], corner_px: f32) -> Path {
    let mut p = Path::new();
    if pts.is_empty() {
        return p;
    }
    p.move_to(pts[0]);
    append_rounded_curve(&mut p, pts, corner_px);
    p
}

/// Builds a closed area path under `pts` down to `baseline_y`, sharing the exact same
/// quadratic-Bézier rounded top silhouette as [`smooth_rounded_path`].
pub(crate) fn smooth_rounded_area(pts: &[Point], baseline_y: f32, corner_px: f32) -> Path {
    let mut p = Path::new();
    if pts.len() < 2 {
        return p;
    }
    p.move_to(Point::new(pts[0].x, baseline_y));
    p.line_to(pts[0]);
    append_rounded_curve(&mut p, pts, corner_px);
    p.line_to(Point::new(pts[pts.len() - 1].x, baseline_y));
    p.close();
    p
}

/// Converts sample points into smooth-step vertices (flat plateaus with soft slanted
/// walls before each change), ready for [`smooth_rounded_path`] / [`smooth_rounded_area`].
pub(crate) fn smooth_step_vertices(pts: &[Point], y_span: f32) -> Vec<Point> {
    if pts.len() < 2 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len() * 2);
    out.push(pts[0]);
    for i in 1..pts.len() {
        let prev = pts[i - 1];
        let cur = pts[i];
        let dy = (cur.y - prev.y).abs();
        if dy < 0.25 {
            if i + 1 == pts.len() {
                out.push(cur);
            }
            continue;
        }
        let dx = (cur.x - prev.x).max(0.0);
        let rel = if y_span > 1.0 {
            (dy / y_span).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // Small jumps slant a little wider; large jumps stay crisper and steeper.
        let share = 0.28 + (0.12 - 0.28) * rel;
        let wall = (dx * share).clamp(0.0, dx * 0.45);
        if wall >= 0.5 {
            out.push(Point::new(cur.x - wall, prev.y));
        } else {
            out.push(Point::new(cur.x, prev.y));
        }
        out.push(cur);
    }
    if out.last().copied() != Some(pts[pts.len() - 1]) {
        out.push(pts[pts.len() - 1]);
    }
    out
}

fn append_rounded_curve(p: &mut Path, pts: &[Point], corner_px: f32) {
    if pts.len() <= 2 || corner_px <= 0.5 {
        for &pt in &pts[1..] {
            p.line_to(pt);
        }
        return;
    }
    for k in 1..pts.len() - 1 {
        let prev = pts[k - 1];
        let v = pts[k];
        let next = pts[k + 1];
        let in_dx = v.x - prev.x;
        let in_dy = v.y - prev.y;
        let in_len = in_dx.hypot(in_dy);
        let out_dx = next.x - v.x;
        let out_dy = next.y - v.y;
        let out_len = out_dx.hypot(out_dy);
        let size = corner_px.min(in_len * 0.48).min(out_len * 0.48);
        if size < 0.5 || in_len < 1e-3 || out_len < 1e-3 {
            p.line_to(v);
            continue;
        }
        let a = Point::new(v.x - (in_dx * size) / in_len, v.y - (in_dy * size) / in_len);
        let b = Point::new(
            v.x + (out_dx * size) / out_len,
            v.y + (out_dy * size) / out_len,
        );
        p.line_to(a);
        p.quad_to(v, b);
    }
    p.line_to(pts[pts.len() - 1]);
}

/// One bar entry in a [`BarChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct BarPoint {
    /// Category label shown beneath the bar.
    pub label: String,
    /// Numeric value (`>= 0.0`).
    pub value: f64,
    /// Optional explicit color override (defaults to chart tone).
    pub color: Option<Color>,
    /// The value is not settled yet, so the bar is hatched.
    pub estimated: bool,
}

impl BarPoint {
    /// Creates a bar point with `label` and `value` (0 for one that is not a finite number).
    pub fn new(label: impl Into<String>, value: f64) -> BarPoint {
        BarPoint {
            label: label.into(),
            value: if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            },
            color: None,
            estimated: false,
        }
    }

    /// Hatches the bar: its value is not settled yet (the month still under way, a forecast).
    /// The label is where the app says so in words.
    pub fn estimated(mut self, on: bool) -> Self {
        self.estimated = on;
        self
    }

    /// Overrides the bar's fill color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Interactive bar chart with hairline gridlines, category labels, hover highlighting, click
/// selection, and bars that grow in and move to a new value. They stand, or lie with
/// [`BarChart::horizontal`]. With [`BarChart::trace`] one bar at a time is read off the value
/// axis. With [`BarChart::on_select`] each bar is a button, and the arrow keys walk them. It takes
/// the shared chart parts: a header, the loading, error and empty states, and the data theme's
/// palette, fill, grid and value format.
///
/// Keys: `{key}:col{i}` per category, `{key}:b{i}` on its bar, `{key}:trace` on the line.
pub struct BarChart<S = ()> {
    key: Key,
    label: String,
    points: Vec<BarPoint>,
    height: Option<f32>,
    tone: Option<Tone>,
    show_values: Option<bool>,
    max_value: Option<f64>,
    unit: String,
    horizontal: bool,
    entrance: BarEntrance,
    trace: Option<String>,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, usize>>,
    base: ChartBase<S>,
}

impl<S: 'static> BarChart<S> {
    /// Creates a bar chart with accessible `label` and data `points`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        points: impl IntoIterator<Item = BarPoint>,
    ) -> BarChart<S> {
        BarChart {
            key: key.into(),
            label: label.into(),
            points: points.into_iter().collect(),
            height: None,
            tone: None,
            show_values: None,
            max_value: None,
            unit: String::new(),
            horizontal: false,
            entrance: BarEntrance::default(),
            trace: None,
            active: None,
            on_hover: None,
            on_select: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// Sets the plot area height in logical px (minimum `80.0`); the data theme's otherwise, or
    /// as high as its rows when the bars lie.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px.max(80.0));
        self
    }

    /// Draws bars without their own colour in this tone, in place of the first palette colour.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Shows or hides the value at the tip of each bar (shown, unless one bar is read with
    /// [`BarChart::trace`]).
    pub fn show_values(mut self, on: bool) -> Self {
        self.show_values = Some(on);
        self
    }

    /// Lays the bars down, a category to a row with its name at the start: for names that are
    /// long, or a list in order of size.
    pub fn horizontal(mut self, on: bool) -> Self {
        self.horizontal = on;
        self
    }

    /// Sets the order in which the bars grow in when the chart comes into view.
    pub fn entrance(mut self, entrance: BarEntrance) -> Self {
        self.entrance = entrance;
        self
    }

    /// Reads one bar at a time, the active one or the largest: its figure is written big over
    /// the plot under `caption`, the others step back, and a line runs from its tip to its value
    /// at the axis. Bars that lie have no line, as each already ends in its own row.
    pub fn trace(mut self, caption: impl Into<String>) -> Self {
        self.trace = Some(caption.into());
        self
    }

    /// Sets a unit written after each value (e.g. `"ms"`).
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// Sets an explicit Y-axis upper bound (defaults to max data value).
    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = Some(max.max(1e-6));
        self
    }

    /// Highlights the active/hovered bar index.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Called with `Some(index)` when the pointer enters a bar column and `None` on leave.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Called with `index` when a bar column is clicked.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the bar chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.base.theme();
        let plot_h = self.height.unwrap_or(if self.horizontal {
            scaled(t, lying_row(1)) * self.points.len().max(3) as f32
        } else {
            theme.height
        });
        let key = self.key;
        let no_data = self.points.is_empty();
        let points = self.points;
        let tone = self.tone;
        let max_value = self.max_value;
        let unit = self.unit;
        let active = self.active.filter(|&i| i < points.len());
        let trace = self.trace;
        let show_values = self.show_values.unwrap_or(trace.is_none());
        let (lying, entrance) = (self.horizontal, self.entrance);
        let (on_hover, on_select) = (self.on_hover, self.on_select);
        let body_key = key.as_str().to_string();
        let role = if on_select.is_some() {
            Role::Group
        } else {
            Role::Image
        };
        self.base
            .frame(cx, key, self.label, role, no_data, plot_h, move || {
                let default_fill =
                    tone.map_or_else(|| theme.series_color(t, 0, 1), |tn| tone_color(t, tn));
                let max_v = max_value
                    .unwrap_or_else(|| points.iter().map(|p| p.value).fold(0.0_f64, f64::max))
                    .max(1e-6);
                let write = |v: f64| format!("{}{unit}", theme.format_value(cx, v));
                let trace = trace.map(|caption| Trace {
                    caption,
                    at: active.unwrap_or_else(|| largest(&points)),
                    words: points.iter().map(|p| write(p.value)).collect(),
                });
                let groups = points
                    .into_iter()
                    .enumerate()
                    .map(|(i, pt)| Group {
                        key: format!("{body_key}:col{i}"),
                        words: show_values.then(|| write(pt.value)),
                        said: write(pt.value),
                        label: pt.label,
                        bars: vec![Bar {
                            key: format!("{body_key}:b{i}"),
                            pieces: vec![(pt.color.unwrap_or(default_fill), pt.value)],
                            share: (pt.value / max_v).clamp(0.0, 1.0) as f32,
                        }],
                        estimated: pt.estimated,
                    })
                    .collect();
                Bars {
                    key: body_key,
                    groups,
                    height: plot_h,
                    fit: Fit {
                        gap: t.spacing.s3,
                        inset: t.spacing.s2,
                        pad: 4.0,
                        thick: 44.0,
                        head: 24.0,
                    },
                    lying,
                    entrance,
                    active,
                    trace,
                    on_hover,
                    on_select,
                }
                .build(cx, &theme)
            })
            .w_full()
    }
}

/// The first of the largest of `points`.
fn largest(points: &[BarPoint]) -> usize {
    let mut at = 0;
    for (i, p) in points.iter().enumerate() {
        if p.value > points[at].value {
            at = i;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_step_vertices_build_plateaus_and_slanted_walls() {
        let pts = [
            Point::new(0.0, 50.0),
            Point::new(40.0, 50.0),
            Point::new(80.0, 10.0),
            Point::new(120.0, 30.0),
        ];
        let stepped = smooth_step_vertices(&pts, 60.0);
        assert!(stepped.len() > pts.len());
        assert_eq!(stepped.first().copied(), Some(pts[0]));
        assert_eq!(stepped.last().copied(), Some(pts[3]));
    }
}
