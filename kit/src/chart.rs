//! Interactive token-driven vector charts: [`BarChart`] and [`LineChart`] built on `weft::path`
//! with zero external charting dependencies, smooth rounded-corner curves,
//! interactive hover crosshairs, hollow ring markers, and live readouts.

use std::rc::Rc;
use std::sync::Arc;

use weft::{
    Act, Align, Cap, Color, Cursor, Cx, El, Family, Gradient, GradientStop, Join, Justify, Key,
    Path, Point, Rect, Role, TextAlign, col, el, path, row, text,
};

use crate::chart_parts::{ChartBase, LegendEntry, chart_builders};
use crate::choice::Tone;
use crate::data_theme::{DataTheme, ValueFormat};
use crate::look::{Handler, draw_in, gentle, mark_in, quick, scaled, slip_spring, tone_color};
use crate::tag::{Tag, TagSize};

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
}

impl BarPoint {
    /// Creates a bar point with `label` and `value`.
    pub fn new(label: impl Into<String>, value: f64) -> BarPoint {
        BarPoint {
            label: label.into(),
            value: value.max(0.0),
            color: None,
        }
    }

    /// Overrides the bar's fill color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// Interactive vertical bar chart with hairline gridlines, category labels, hover highlighting,
/// click selection, and spring-animated bars. It takes the shared chart parts: a header, the
/// loading, error and empty states, and the data theme's palette, fill, grid and value format.
pub struct BarChart<S = ()> {
    key: Key,
    label: String,
    points: Vec<BarPoint>,
    height: Option<f32>,
    tone: Option<Tone>,
    show_values: bool,
    max_value: Option<f64>,
    unit: String,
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
            show_values: true,
            max_value: None,
            unit: String::new(),
            active: None,
            on_hover: None,
            on_select: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// Sets the plot area height in logical px (minimum `80.0`); the data theme's otherwise.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px.max(80.0));
        self
    }

    /// Draws bars without their own colour in this tone, in place of the first palette colour.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Shows or hides numeric labels above each bar.
    pub fn show_values(mut self, on: bool) -> Self {
        self.show_values = on;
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
        let plot_h = self.height.unwrap_or(theme.height);
        let key = self.key;
        let no_data = self.points.is_empty();
        let points = self.points;
        let tone = self.tone;
        let show_values = self.show_values;
        let max_value = self.max_value;
        let unit = self.unit;
        let active = self.active;
        let on_hover = self.on_hover;
        let on_select = self.on_select;
        let body_key = key.as_str().to_string();
        self.base
            .frame(
                cx,
                key,
                self.label,
                Role::Image,
                no_data,
                plot_h,
                move || {
                    let c = &t.colors;
                    let default_fill =
                        tone.map_or_else(|| theme.series_color(t, 0, 1), |tn| tone_color(t, tn));
                    let interactive = on_hover.is_some() || on_select.is_some();
                    let max_v = max_value
                        .unwrap_or_else(|| points.iter().map(|p| p.value).fold(0.0_f64, f64::max))
                        .max(1e-6);

                    let mut grid = col().w_full().h(plot_h).absolute().left(0.0).top(0.0);
                    if theme.grid.horizontal() {
                        for i in 0..4 {
                            let y = (i as f32 / 3.0) * (plot_h - 1.0);
                            grid = grid.child(
                                el().absolute()
                                    .left(0.0)
                                    .right(0.0)
                                    .top(y)
                                    .h(1.0)
                                    .fill(theme.grid_color(t)),
                            );
                        }
                    }

                    let mut bars = row()
                        .w_full()
                        .h(plot_h)
                        .align(Align::End)
                        .gap(t.spacing.s3)
                        .pad_xy(t.spacing.s2, 0.0);
                    let mut labels = row().w_full().gap(t.spacing.s3).pad_xy(t.spacing.s2, 0.0);
                    let hover_bg = if t.scheme.is_dark() {
                        Color::rgba8(200, 204, 212, 22)
                    } else {
                        Color::rgba8(148, 152, 164, 34)
                    };

                    for (i, pt) in points.into_iter().enumerate() {
                        let frac = (pt.value / max_v).clamp(0.0, 1.0) as f32;
                        let bar_h =
                            (frac * (plot_h - 24.0)).max(if pt.value > 0.0 { 3.0 } else { 0.0 });
                        let fill = theme.fill_of(t, pt.color.unwrap_or(default_fill));
                        let is_active = active == Some(i);

                        let mut slot = col()
                            .key(format!("{body_key}:col{i}"))
                            .grow(1.0)
                            .h(plot_h)
                            .pad_xy(4.0, 0.0)
                            .radius(t.radii.small)
                            .fill(if is_active {
                                hover_bg
                            } else {
                                Color::TRANSPARENT
                            })
                            .hover_fill(hover_bg)
                            .animate(quick(t))
                            .align(Align::Center)
                            .gap(4.0);
                        if interactive {
                            slot = slot.cursor(Cursor::Pointer);
                        }
                        if let Some(ref on_h) = on_hover {
                            let f = Rc::clone(on_h);
                            slot = slot.on_hover_with(move |s, a, over| {
                                if over {
                                    f(s, a, Some(i));
                                }
                            });
                        }
                        if let Some(ref on_sel) = on_select {
                            let f = Rc::clone(on_sel);
                            slot = slot.on_press_with(move |s, a| f(s, a, i));
                        }
                        slot = slot.child(el().grow(1.0));
                        if show_values {
                            let txt = format!("{}{unit}", theme.format_value(cx, pt.value));
                            slot = slot.child(
                                text(txt)
                                    .family(Family::Mono)
                                    .font_size(theme.tick_size(t))
                                    .weight(if is_active {
                                        t.text.weight.semibold
                                    } else {
                                        t.text.weight.medium
                                    })
                                    .color(if is_active {
                                        c.text_strong
                                    } else {
                                        theme.tick_color(t)
                                    }),
                            );
                        }
                        let mut bar = el()
                            .key(format!("{body_key}:b{i}"))
                            .w_full()
                            .max_w(44.0)
                            .h(bar_h)
                            .radius(t.radii.small)
                            .fill(fill.fill)
                            .animate(gentle(t));
                        if let Some(fade) = fill.fade {
                            bar = bar.linear_gradient(180.0, [(0.0, fill.fill), (1.0, fade)]);
                        }
                        if let Some(edge) = fill.edge {
                            bar = bar.border(1.5, edge);
                        }
                        slot = slot.child(bar);
                        bars = bars.child(slot);

                        labels = labels.child(
                            row().grow(1.0).center().child(
                                text(pt.label)
                                    .font_size(theme.tick_size(t))
                                    .weight(if is_active {
                                        t.text.weight.semibold
                                    } else {
                                        t.text.weight.regular
                                    })
                                    .color(if is_active {
                                        c.text_strong
                                    } else {
                                        theme.tick_color(t)
                                    }),
                            ),
                        );
                    }

                    let mut plot_wrap = el().w_full().h(plot_h).child(grid).child(bars);
                    if let Some(on_h) = on_hover {
                        plot_wrap = plot_wrap.on_hover_with(move |s, a, over| {
                            if !over {
                                on_h(s, a, None);
                            }
                        });
                    }
                    col()
                        .w_full()
                        .gap(t.spacing.s2)
                        .child(plot_wrap)
                        .child(labels)
                },
            )
            .w_full()
    }
}

/// One series of Y values in a [`LineChart`]: a line, a band between two bounds, or bars. A
/// value that is not a finite number is a gap: the line breaks there.
#[derive(Clone, Debug)]
pub struct LineSeries {
    /// Series name shown in the legend.
    pub name: String,
    /// Ordered numeric samples; the upper bound of a band.
    pub values: Vec<f64>,
    /// Semantic tone or explicit stroke color.
    pub color: Option<Color>,
    /// Whether to paint a subtle translucent area fill beneath the curve.
    pub area: bool,
    /// Whether the line is dashed, as a forecast is.
    pub dashed: bool,
    /// The lower bound of a band: with it the series is the shaded area between these values
    /// and `values`, with no line.
    pub lower: Option<Vec<f64>>,
    /// Whether the series is a bar per sample from the zero line, on the same axis.
    pub bars: bool,
    /// The colour of a bar below zero (the series' colour when unset).
    pub negative: Option<Color>,
    /// The unit of the values, after the value in the legend and once above the axis.
    pub unit: Option<String>,
    /// How the series writes its values, over the chart's value format.
    pub format: Option<ValueFormat>,
}

impl LineSeries {
    /// Creates a line series with `name` and `values`.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> LineSeries {
        LineSeries {
            name: name.into(),
            values: values.into_iter().collect(),
            color: None,
            area: false,
            dashed: false,
            lower: None,
            bars: false,
            negative: None,
            unit: None,
            format: None,
        }
    }

    /// Sets an explicit stroke color.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Enables a soft translucent area fill under the line.
    pub fn area(mut self, on: bool) -> Self {
        self.area = on;
        self
    }

    /// Draws the line dashed, as a forecast is.
    pub fn dashed(mut self, on: bool) -> Self {
        self.dashed = on;
        self
    }

    /// Makes the series a band: the area between `lower` and its values (the upper bound),
    /// such as a P10–P90 interval. The legend writes both bounds.
    pub fn band(mut self, lower: impl IntoIterator<Item = f64>) -> Self {
        self.lower = Some(lower.into_iter().collect());
        self
    }

    /// Draws the series as a bar per sample from the zero line, such as a forecast error.
    pub fn bars(mut self, on: bool) -> Self {
        self.bars = on;
        self
    }

    /// Draws the bars below zero in this colour.
    pub fn negative_color(mut self, color: Color) -> Self {
        self.negative = Some(color);
        self
    }

    /// Names the unit of the values (`"kW"`, `"EUR/kWh"`), written after the legend's value
    /// and above the value axis.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Writes this series' values in `format` (a price with three places), over the chart's.
    pub fn format(mut self, format: ValueFormat) -> Self {
        self.format = Some(format);
        self
    }

    /// The value at `i` when it is a finite number.
    fn at(&self, i: usize) -> Option<f64> {
        self.values.get(i).copied().filter(|v| v.is_finite())
    }

    /// The lower bound at `i` of a band, when it is a finite number.
    fn lower_at(&self, i: usize) -> Option<f64> {
        self.lower
            .as_ref()
            .and_then(|l| l.get(i).copied())
            .filter(|v| v.is_finite())
    }

    /// Whether the series has something to draw at `i`.
    fn present(&self, i: usize) -> bool {
        self.at(i).is_some() && (self.lower.is_none() || self.lower_at(i).is_some())
    }

    fn write(&self, cx: &Cx, theme: &DataTheme, v: f64) -> String {
        match &self.format {
            Some(f) => f.format(cx, v),
            None => theme.format_value(cx, v),
        }
    }

    /// What the legend writes for sample `i`: its value, or a band's two bounds.
    fn written_at(&self, cx: &Cx, theme: &DataTheme, i: usize) -> Option<String> {
        let hi = self.at(i)?;
        Some(match &self.lower {
            Some(_) => format!(
                "{} – {}",
                self.write(cx, theme, self.lower_at(i)?),
                self.write(cx, theme, hi)
            ),
            None => self.write(cx, theme, hi),
        })
    }

    /// The figures the legend keeps for the series: its widest value, from its extremes, so a
    /// value written under the pointer never moves the legend.
    fn slot(&self, cx: &Cx, theme: &DataTheme) -> usize {
        let (lo, hi) = self
            .values
            .iter()
            .chain(self.lower.iter().flatten())
            .filter(|v| v.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
                (lo.min(v), hi.max(v))
            });
        let widest = [lo, hi]
            .into_iter()
            .filter(|v| v.is_finite())
            .map(|v| self.write(cx, theme, v).chars().count())
            .max()
            .unwrap_or(0)
            .max(3);
        if self.lower.is_some() {
            widest * 2 + 3
        } else {
            widest
        }
    }
}

/// A level drawn across a [`LineChart`]'s plot, dashed, with its label at the end: a limit, a
/// target, a threshold.
#[derive(Clone, Debug, PartialEq)]
pub struct LineReference {
    /// The value it marks, on the value axis.
    pub value: f64,
    /// What it is.
    pub label: String,
}

/// A stretch of samples a [`LineChart`] shades behind its lines, labelled at its top: a
/// training or a test window, a holiday.
#[derive(Clone, Debug, PartialEq)]
pub struct LineSpan {
    /// The first sample in it.
    pub from: usize,
    /// The last sample in it.
    pub to: usize,
    /// What it is.
    pub label: String,
    /// Its colour (the accent when unset).
    pub color: Option<Color>,
}

impl LineSpan {
    /// The samples `from` to `to`, both in, named `label`.
    pub fn new(from: usize, to: usize, label: impl Into<String>) -> LineSpan {
        LineSpan {
            from,
            to,
            label: label.into(),
            color: None,
        }
    }

    /// Shades the span in `color`.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// The smallest and largest finite values of the series that are shown, opened up when they
/// are equal and `(0, 1)` when there are none.
pub(crate) fn shown_bounds<'a>(values: impl Iterator<Item = &'a [f64]>) -> (f64, f64) {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for v in values.flatten().copied().filter(|v| v.is_finite()) {
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        return (0.0, 1.0);
    }
    if (max_v - min_v).abs() < 1e-6 {
        return ((min_v - 1.0).min(0.0), max_v + 1.0);
    }
    (min_v, max_v)
}

/// Round values, `count` or a few more steps apart, that cover `lo..=hi`: the value axis of a
/// chart. The first is at or under `lo` and the last at or over `hi`.
pub(crate) fn nice_ticks(lo: f64, hi: f64, count: usize) -> Vec<f64> {
    let span = (hi - lo).abs().max(1e-9);
    let raw = span / count.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw * 0.999)
        .unwrap_or(10.0 * mag);
    let first = (lo / step).floor();
    let last = (hi / step).ceil().max(first + 1.0);
    (0..=(last - first) as usize)
        .map(|i| (first + i as f64) * step)
        .collect()
}

/// The runs of the first `n` samples that `ok` says yes to, each as the range of its samples:
/// the pieces a line with gaps is drawn in.
fn runs(n: usize, ok: impl Fn(usize) -> bool) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    for i in 0..=n {
        match (start, i < n && ok(i)) {
            (None, true) => start = Some(i),
            (Some(s), false) => {
                out.push(s..i);
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// How a [`LineChart`] joins its samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Curve {
    Straight,
    /// A monotone cubic: smooth, and never past a sample's value.
    Smooth,
    /// Plateaus with slanted walls, the corners rounded on the screen.
    Stepped,
}

/// Carries `p` on from its current point, which is `pts[0]`, through the rest of `pts`.
fn append_curve(p: &mut Path, pts: &[Point], curve: Curve) {
    match curve {
        Curve::Smooth => append_monotone(p, pts),
        Curve::Straight | Curve::Stepped => {
            for &pt in &pts[1..] {
                p.line_to(pt);
            }
        }
    }
}

/// A smooth curve through `pts` (left to right, or right to left) that never overshoots them:
/// a monotone cubic whose tangent at each sample is the weighted harmonic mean of the slopes on
/// either side, and flat where the slope changes sign (Fritsch and Butland, as PCHIP is), so a
/// peak stays the peak and a flat run stays flat. The path is at `pts[0]` already.
fn append_monotone(p: &mut Path, pts: &[Point]) {
    let n = pts.len();
    if n < 3 {
        for &pt in &pts[1..] {
            p.line_to(pt);
        }
        return;
    }
    let slope = |i: usize| {
        let dx = pts[i + 1].x - pts[i].x;
        if dx.abs() < 1e-6 {
            0.0
        } else {
            (pts[i + 1].y - pts[i].y) / dx
        }
    };
    let tangent = |i: usize| -> f32 {
        if i == 0 {
            return slope(0);
        }
        if i == n - 1 {
            return slope(n - 2);
        }
        let (m0, m1) = (slope(i - 1), slope(i));
        if m0 * m1 <= 0.0 {
            return 0.0;
        }
        let (h0, h1) = (pts[i].x - pts[i - 1].x, pts[i + 1].x - pts[i].x);
        3.0 * (h0 + h1) / ((2.0 * h1 + h0) / m0 + (h1 + 2.0 * h0) / m1)
    };
    let mut t0 = tangent(0);
    for i in 0..n - 1 {
        let t1 = tangent(i + 1);
        let (a, b) = (pts[i], pts[i + 1]);
        let third = (b.x - a.x) / 3.0;
        p.cubic_to(
            Point::new(a.x + third, a.y + t0 * third),
            Point::new(b.x - third, b.y - t1 * third),
            b,
        );
        t0 = t1;
    }
}

/// The width of the view a [`LineChart`] draws in: x runs from 0 to this, stretched over the
/// plot's width however wide it is laid out.
const VIEW_W: f32 = 1000.0;

/// How far either side of its x a lone sample (with gaps on both sides) is drawn, in view
/// units: with the round cap it is a short dash, not lost.
const LONE: f32 = 1.5;

/// The corner of a stepped line, in px on the screen.
const STEP_CORNER: f32 = 6.0;

/// Interactive multi-series line chart that fills the width it is given. Its value axis has
/// round ticks in tabular figures on hairline gridlines, with the series' units named once
/// above it. Each series is a 2 px line (straight, a smooth monotone curve, or smooth steps,
/// dashed for a forecast) with an optional area that fades to the baseline, a band between two
/// bounds, or bars from the zero line; a value that is not a number leaves a gap. Reference
/// lines and shaded spans mark levels and stretches of samples. A line created after the first
/// frame (on a page the app opens) draws itself in; under reduced motion it is there whole.
/// The pointer moves a crosshair that glides from sample to sample, rings every series' value
/// on it and writes the values in the legend, each in a slot as wide as its widest value so the
/// legend never moves, with the sample's x label as a [`Tag`] under the plot. Idle, the legend
/// shows each series' latest value, marked by a dot at the end of its line. With
/// [`LineChart::on_toggle`] each legend entry hides and shows its series and the value axis
/// rescales to what is left.
pub struct LineChart<S = ()> {
    key: Key,
    label: String,
    series: Vec<LineSeries>,
    x_labels: Vec<String>,
    references: Vec<LineReference>,
    spans: Vec<LineSpan>,
    height: Option<f32>,
    stroke_width: f32,
    smooth: bool,
    stepped: bool,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, usize>>,
    base: ChartBase<S>,
}

impl<S: 'static> LineChart<S> {
    /// Creates a line chart with accessible `label` and `series`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        series: impl IntoIterator<Item = LineSeries>,
    ) -> LineChart<S> {
        LineChart {
            key: key.into(),
            label: label.into(),
            series: series.into_iter().collect(),
            x_labels: Vec::new(),
            references: Vec::new(),
            spans: Vec::new(),
            height: None,
            stroke_width: 2.0,
            smooth: true,
            stepped: false,
            active: None,
            on_hover: None,
            on_select: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// Sets category labels along the X axis, one per sample from the first; a sample past the
    /// last label has none.
    pub fn x_labels(mut self, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.x_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Draws a dashed level across the plot at `value`, with `label` at its end. The value
    /// axis reaches it.
    pub fn reference(mut self, value: f64, label: impl Into<String>) -> Self {
        if value.is_finite() {
            self.references.push(LineReference {
                value,
                label: label.into(),
            });
        }
        self
    }

    /// Shades a stretch of samples behind the lines, labelled at its top.
    pub fn span(mut self, span: LineSpan) -> Self {
        self.spans.push(span);
        self
    }

    /// Sets the plot's height in logical px (the data theme's otherwise); the chart takes the
    /// width it is given.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px.max(80.0));
        self
    }

    /// Sets the line stroke thickness (default `2`).
    pub fn stroke_width(mut self, px: f32) -> Self {
        self.stroke_width = px.clamp(1.0, 6.0);
        self
    }

    /// Draws each line as a smooth curve that never overshoots its values (default `true`), or
    /// straight from value to value.
    pub fn smooth(mut self, on: bool) -> Self {
        self.smooth = on;
        self
    }

    /// Draws each line as plateaus with slanted walls and rounded corners (default `false`).
    pub fn stepped(mut self, on: bool) -> Self {
        self.stepped = on;
        self
    }

    /// Sets the hovered sample: the crosshair, the rings and the legend's values follow it.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Called with `Some(index)` while hovering sample columns and `None` on pointer leave.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Called with `index` when a sample column is clicked.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the line chart element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.base.theme();
        let h = self.height.unwrap_or(theme.height);
        let no_data = self.series.iter().all(|s| s.values.is_empty());
        let key = self.key.as_str().to_string();
        let n_series = self.series.len();
        let colors: Vec<Color> = self
            .series
            .iter()
            .enumerate()
            .map(|(i, s)| {
                s.color
                    .unwrap_or_else(|| theme.series_color(t, i, n_series))
            })
            .collect();
        let max_len = self
            .series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0);
        let active_idx = self.active.filter(|&i| i < max_len);
        let shown: Vec<bool> = (0..n_series).map(|i| !self.base.is_hidden(i)).collect();

        // The legend writes each series' value at the hovered sample, or its latest one, in a
        // slot sized from the series' extremes, then its unit.
        let mut entries = Vec::with_capacity(n_series);
        for (si, ser) in self.series.iter().enumerate() {
            let mut entry =
                LegendEntry::new(ser.name.clone(), colors[si]).slot(ser.slot(cx, &theme));
            if let Some(unit) = &ser.unit {
                entry = entry.unit(unit.clone());
            }
            let at = active_idx.or_else(|| (0..ser.values.len()).rev().find(|&i| ser.present(i)));
            if shown[si]
                && let Some(words) = at.and_then(|i| ser.written_at(cx, &theme, i))
            {
                entry = entry.value(words);
            }
            entries.push(entry);
        }
        let legend = self.base.legend(format!("{key}:legend"), entries).build(cx);
        // Each unit of the shown series once, above the value axis.
        let mut units: Vec<&str> = Vec::new();
        for (ser, _) in self.series.iter().zip(&shown).filter(|(_, on)| **on) {
            if let Some(u) = ser.unit.as_deref()
                && !units.contains(&u)
            {
                units.push(u);
            }
        }
        let units = units.join(" · ");

        let LineChart {
            key: el_key,
            label,
            series,
            x_labels,
            references,
            spans,
            stroke_width,
            smooth,
            stepped,
            on_hover,
            on_select,
            base,
            ..
        } = self;

        base.frame(cx, el_key, label, Role::Image, no_data, h, move || {
            let c = &t.colors;
            let tick = theme.tick_size(t);
            let pad_y = 6.0f32;
            let inner_h = (h - pad_y * 2.0).max(1.0);
            let view = Rect::new(0.0, 0.0, VIEW_W, h);

            // The axis reaches every shown value, the reference levels, and zero under bars.
            let mut levels: Vec<f64> = references.iter().map(|r| r.value).collect();
            if series.iter().zip(&shown).any(|(s, on)| *on && s.bars) {
                levels.push(0.0);
            }
            let (min_v, max_v) = shown_bounds(
                series
                    .iter()
                    .zip(&shown)
                    .filter(|(_, on)| **on)
                    .flat_map(|(s, _)| {
                        std::iter::once(s.values.as_slice()).chain(s.lower.as_deref())
                    })
                    .chain(std::iter::once(levels.as_slice())),
            );
            let ticks = nice_ticks(min_v, max_v, 4);
            let (lo, hi) = (ticks[0], ticks[ticks.len() - 1]);
            let y_of = |v: f64| -> f32 {
                let norm = ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32;
                pad_y + (1.0 - norm) * inner_h
            };
            let x_of = |i: usize| -> f32 {
                if max_len <= 1 {
                    VIEW_W * 0.5
                } else {
                    i as f32 / (max_len - 1) as f32 * VIEW_W
                }
            };

            // The value axis: round ticks in tabular figures, right-aligned against the plot,
            // as wide as its longest tick or the units above it.
            let tick_words: Vec<String> =
                ticks.iter().map(|&v| theme.format_value(cx, v)).collect();
            let axis_w = tick_words
                .iter()
                .map(|w| w.chars().count())
                .chain(std::iter::once(units.chars().count()))
                .max()
                .unwrap_or(1) as f32
                * tick
                * 0.62
                + 2.0;
            let tick_h = (tick * 1.4).ceil();
            let mut axis = el().w(axis_w).h(h).shrink(0.0).a11y_hidden(true);
            for (v, words) in ticks.iter().zip(tick_words) {
                axis = axis.child(
                    text(words)
                        .absolute()
                        .left(0.0)
                        .top(y_of(*v) - tick_h * 0.5)
                        .w(axis_w)
                        .text_align(TextAlign::End)
                        .family(Family::Mono)
                        .font_size(tick)
                        .color(theme.tick_color(t))
                        .wrap(false),
                );
            }

            let mut plot = el().key(format!("{key}:plot")).w(0.0).grow(1.0).h(h);
            if theme.grid.horizontal() {
                for (i, v) in ticks.iter().enumerate() {
                    // The baseline is the grid's first line, a shade firmer than the rest.
                    let base_line = i == 0;
                    plot = plot.child(
                        el().absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(y_of(*v).round() - if base_line { 1.0 } else { 0.0 })
                            .h(1.0)
                            .fill(if base_line {
                                theme.axis_color(t)
                            } else {
                                theme.grid_color(t)
                            }),
                    );
                }
            }
            if theme.grid.vertical() && max_len >= 2 {
                let mut lines = row()
                    .absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(pad_y)
                    .h(inner_h)
                    .justify(Justify::SpaceBetween);
                for _ in 0..max_len {
                    lines = lines.child(el().w(1.0).h_full().fill(theme.grid_color(t)));
                }
                plot = plot.child(lines);
            }

            // Shaded spans, behind everything drawn from the data.
            if max_len >= 2 {
                for (i, sp) in spans.iter().enumerate() {
                    let to = sp.to.min(max_len - 1);
                    if to <= sp.from {
                        continue;
                    }
                    let color = sp.color.unwrap_or(c.accent);
                    plot = plot.child(
                        row()
                            .key(format!("{key}:span:{i}"))
                            .absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(0.0)
                            .h(h)
                            .a11y_hidden(true)
                            .child(el().w(0.0).grow(sp.from as f32))
                            .child(
                                col()
                                    .w(0.0)
                                    .grow((to - sp.from) as f32)
                                    .h_full()
                                    .clip()
                                    // No padding across: a padded shade grows from its padding,
                                    // so it would reach past the sample it ends on and overlap
                                    // the next span. The label is centred and clipped.
                                    .pad_xy(0.0, 2.0)
                                    .align(Align::Center)
                                    .fill(color.with_alpha(if t.scheme.is_dark() {
                                        0.12
                                    } else {
                                        0.08
                                    }))
                                    .child(
                                        text(sp.label.clone())
                                            .font_size(tick)
                                            .color(theme.tick_color(t))
                                            .wrap(false),
                                    ),
                            )
                            .child(el().w(0.0).grow((max_len - 1 - to) as f32)),
                    );
                }
            }

            let curve = if stepped {
                Curve::Stepped
            } else if smooth {
                Curve::Smooth
            } else {
                Curve::Straight
            };
            let baseline = pad_y + inner_h;
            // Keyed by the curve, so a new curve draws itself in again.
            let layer = |p: Path, part: &str, si: usize| {
                let mut e = path(p)
                    .key(format!("{key}:{part}:{si}:{curve:?}"))
                    .view_box_stretched(view)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h(h);
                if curve == Curve::Stepped {
                    e = e.path_round_corners(STEP_CORNER);
                }
                e
            };
            let points = |vals: &dyn Fn(usize) -> f64, run: &std::ops::Range<usize>| {
                let pts: Vec<Point> = run
                    .clone()
                    .map(|i| Point::new(x_of(i), y_of(vals(i))))
                    .collect();
                if curve == Curve::Stepped {
                    smooth_step_vertices(&pts, inner_h)
                } else {
                    pts
                }
            };
            let mut ends = Vec::new();
            let mut rings = Vec::new();
            for (si, ser) in series.iter().enumerate() {
                if !shown[si] || ser.values.is_empty() {
                    continue;
                }
                let color = colors[si];
                if let Some(idx) = active_idx.filter(|&i| !ser.bars && ser.present(i)) {
                    // A band rings both of its bounds.
                    for (nth, v) in [ser.at(idx), ser.lower_at(idx)]
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        rings.push((si, nth, y_of(v), color));
                    }
                }
                let pieces = runs(ser.values.len(), |i| ser.present(i));

                if ser.bars {
                    // A bar per sample from the zero line, held inside the plot at its ends.
                    let half = VIEW_W / (max_len.max(2) - 1) as f32 * 0.32;
                    let zero = y_of(0.0);
                    let (mut up, mut down) = (Path::new(), Path::new());
                    for i in (0..ser.values.len()).filter(|&i| ser.present(i)) {
                        let v = ser.values[i];
                        let (x0, x1) = ((x_of(i) - half).max(0.0), (x_of(i) + half).min(VIEW_W));
                        let (top, bottom) = (y_of(v).min(zero), y_of(v).max(zero) + 0.5);
                        let into = if v < 0.0 { &mut down } else { &mut up };
                        into.move_to(Point::new(x0, top));
                        into.line_to(Point::new(x1, top));
                        into.line_to(Point::new(x1, bottom));
                        into.line_to(Point::new(x0, bottom));
                        into.close();
                    }
                    let alpha = if t.scheme.is_dark() { 0.62 } else { 0.55 };
                    for (p, part, fill) in [
                        (up, "bars", color),
                        (down, "bars-neg", ser.negative.unwrap_or(color)),
                    ] {
                        if !p.is_empty() {
                            plot = plot.child(
                                layer(p, part, si)
                                    .path_fill(fill.with_alpha(alpha))
                                    .enter(mark_in(t, si, 0.0, 0.0)),
                            );
                        }
                    }
                    continue;
                }

                if let Some(lower) = &ser.lower {
                    // A band: the upper bound left to right, then the lower one back.
                    let mut band = Path::new();
                    for run in &pieces {
                        let top = points(&|i| ser.values[i], run);
                        let mut under = points(&|i| lower[i], run);
                        under.reverse();
                        band.move_to(top[0]);
                        append_curve(&mut band, &top, curve);
                        band.line_to(under[0]);
                        append_curve(&mut band, &under, curve);
                        band.close();
                    }
                    plot = plot.child(
                        layer(band, "band", si)
                            .path_fill(color.with_alpha(if t.scheme.is_dark() {
                                0.24
                            } else {
                                0.18
                            }))
                            .enter(mark_in(t, si, 0.0, 0.0)),
                    );
                    continue;
                }

                let last = ser.values.len() - 1;
                if ser.present(last) {
                    ends.push((si, y_of(ser.values[last]), color, last + 1 == max_len));
                }
                let (mut line, mut area) = (Path::new(), Path::new());
                for run in &pieces {
                    let pts = points(&|i| ser.values[i], run);
                    if pts.len() == 1 {
                        let p = pts[0];
                        line.move_to(Point::new(p.x - LONE, p.y));
                        line.line_to(Point::new(p.x + LONE, p.y));
                        continue;
                    }
                    line.move_to(pts[0]);
                    append_curve(&mut line, &pts, curve);
                    area.move_to(Point::new(pts[0].x, baseline));
                    area.line_to(pts[0]);
                    append_curve(&mut area, &pts, curve);
                    area.line_to(Point::new(pts[pts.len() - 1].x, baseline));
                    area.close();
                }
                let (top, bottom) = theme.area_of(t, color);
                if ser.area && !top.is_transparent() && !area.is_empty() {
                    plot = plot.child(
                        layer(area, "area", si)
                            .path_fill_gradient(Gradient::Linear {
                                angle: 180.0,
                                stops: Arc::from([
                                    GradientStop {
                                        offset: 0.0,
                                        color: top,
                                    },
                                    GradientStop {
                                        offset: 1.0,
                                        color: bottom,
                                    },
                                ]),
                            })
                            .enter(mark_in(t, 4, 0.0, 0.0)),
                    );
                }
                let mut stroke = layer(line, "line", si)
                    .path_stroke(color, stroke_width)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round)
                    .enter(draw_in(t, si));
                if ser.dashed {
                    stroke = stroke
                        .stroke_cap(Cap::Butt)
                        .stroke_dash([stroke_width * 3.0, stroke_width * 2.5]);
                }
                plot = plot.child(stroke);
            }

            // Reference levels: a dashed hairline across, the label at its end.
            for (i, r) in references.iter().enumerate() {
                let y = y_of(r.value);
                let mut level = Path::new();
                level.move_to(Point::new(0.0, y));
                level.line_to(Point::new(VIEW_W, y));
                plot = plot.child(
                    layer(level, "ref", i)
                        .path_stroke(theme.axis_color(t), 1.0)
                        .stroke_dash([4.0, 3.0]),
                );
                let tag_h = TagSize::XSmall.height();
                let top = if y - tag_h - 2.0 >= 0.0 {
                    y - tag_h - 2.0
                } else {
                    y + 2.0
                };
                plot = plot.child(
                    row()
                        .key(format!("{key}:ref-label:{i}"))
                        .absolute()
                        .right(4.0)
                        .top(top)
                        .a11y_hidden(true)
                        .child(Tag::new(r.label.clone()).size(TagSize::XSmall).build(cx)),
                );
            }

            match active_idx {
                // The crosshair: an anchor at the sample's x, which glides to the next one.
                Some(idx) if max_len >= 2 => {
                    let r = 4.5f32;
                    let mut anchor = el()
                        .key(format!("{key}:xhair"))
                        .w(0.0)
                        .h(h)
                        .shrink(0.0)
                        .animate(slip_spring())
                        .child(
                            el().absolute()
                                .left(-0.5)
                                .top(pad_y)
                                .size(1.0, inner_h)
                                .fill(c.text_muted.with_alpha(0.6)),
                        );
                    for (si, nth, y, color) in rings {
                        anchor = anchor.child(
                            el().key(format!("{key}:dot:{si}:{nth}"))
                                .absolute()
                                .left(-r)
                                .top(y - r)
                                .size(r * 2.0, r * 2.0)
                                .radius(r)
                                .fill(c.raised)
                                .border(2.0, color)
                                .animate(slip_spring()),
                        );
                    }
                    plot = plot.child(
                        row()
                            .absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(0.0)
                            .h(h)
                            .child(el().w(0.0).grow(idx as f32))
                            .child(anchor)
                            .child(el().w(0.0).grow((max_len - 1 - idx) as f32)),
                    );
                }
                // Idle: a dot marks where each line ends, the value the legend writes.
                _ => {
                    let r = 3.5f32;
                    for (si, y, color, at_end) in ends {
                        if !at_end {
                            continue;
                        }
                        plot = plot.child(
                            el().key(format!("{key}:end:{si}"))
                                .absolute()
                                .right(-r)
                                .top(y - r)
                                .size(r * 2.0, r * 2.0)
                                .radius(r)
                                .fill(color)
                                .border(1.5, c.raised)
                                .enter(mark_in(t, 16, 0.0, 0.0).scale(0.3)),
                        );
                    }
                }
            }

            // Pointer columns, each centred on its sample.
            if (on_hover.is_some() || on_select.is_some()) && max_len >= 2 {
                let mut hit_strip = row()
                    .absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(0.0)
                    .h(h)
                    .cursor(Cursor::Pointer);
                for i in 0..max_len {
                    let share = if i == 0 || i + 1 == max_len { 0.5 } else { 1.0 };
                    let mut col_hit = el()
                        .key(format!("{key}:hit:{i}"))
                        .w(0.0)
                        .grow(share)
                        .h_full();
                    if let Some(on_h) = &on_hover {
                        let f = Rc::clone(on_h);
                        col_hit = col_hit.on_hover_with(move |s, a, over| {
                            if over {
                                f(s, a, Some(i));
                            }
                        });
                    }
                    if let Some(on_sel) = &on_select {
                        let f = Rc::clone(on_sel);
                        col_hit = col_hit.on_press_with(move |s, a| f(s, a, i));
                    }
                    hit_strip = hit_strip.child(col_hit);
                }
                if let Some(on_h) = on_hover {
                    hit_strip = hit_strip.on_hover_with(move |s, a, over| {
                        if !over {
                            on_h(s, a, None);
                        }
                    });
                }
                plot = plot.child(hit_strip);
            }

            let gap = t.spacing.s2;
            let mut body = col().w_full().gap(gap).child(legend);
            if !units.is_empty() {
                body = body.child(
                    row().w_full().a11y_hidden(true).child(
                        text(units)
                            .w(axis_w)
                            .text_align(TextAlign::End)
                            .family(Family::Mono)
                            .font_size(tick)
                            .color(theme.tick_color(t))
                            .wrap(false),
                    ),
                );
            }
            body = body.child(row().w_full().gap(gap).child(axis).child(plot));
            if !x_labels.is_empty() {
                body = body.child(x_axis(
                    cx,
                    &theme,
                    x_labels,
                    max_len,
                    active_idx,
                    axis_w + gap,
                ));
            }
            body
        })
    }
}

/// The x labels under a [`LineChart`]'s plot: an anchor per sample, so each label sits on its
/// sample (the first and the last held inside the plot's edges) and a sample past the last
/// label has none. They are thinned to about a dozen; the hovered one is a [`Tag`].
fn x_axis<S: 'static>(
    cx: &Cx,
    theme: &DataTheme,
    labels: Vec<String>,
    samples: usize,
    active: Option<usize>,
    inset: f32,
) -> El<S> {
    let t = cx.theme();
    let samples = samples.max(1);
    let every = samples.div_ceil(12).max(1);
    let x_h = scaled(t, 20.0);
    let slot = 96.0f32;
    let mut track = row().w(0.0).grow(1.0).h(x_h).justify(if samples <= 1 {
        Justify::Center
    } else {
        Justify::SpaceBetween
    });
    let mut labels = labels.into_iter();
    for i in 0..samples {
        let mut anchor = el().w(0.0).h(x_h);
        let lit = active == Some(i);
        let show = lit || (i % every == 0 && active.is_none_or(|a| a.abs_diff(i) * 2 >= every));
        if let Some(words) = labels.next().filter(|_| show) {
            let (left, justify) = if samples <= 1 {
                (-slot * 0.5, Justify::Center)
            } else if i == 0 {
                (0.0, Justify::Start)
            } else if i + 1 == samples {
                (-slot, Justify::End)
            } else {
                (-slot * 0.5, Justify::Center)
            };
            let words_el = if lit {
                Tag::new(words).size(TagSize::XSmall).build(cx)
            } else {
                text(words)
                    .family(Family::Mono)
                    .font_size(theme.tick_size(t))
                    .color(theme.tick_color(t))
                    .wrap(false)
            };
            anchor = anchor.child(
                row()
                    .absolute()
                    .left(left)
                    .top(0.0)
                    .w(slot)
                    .h(x_h)
                    .align(Align::Center)
                    .justify(justify)
                    .child(words_el),
            );
        }
        track = track.child(anchor);
    }
    row()
        .w_full()
        .a11y_hidden(true)
        .child(el().w(inset).shrink(0.0))
        .child(track)
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft::Seg;

    #[test]
    fn shown_bounds_cover_the_shown_values_and_open_a_flat_line() {
        let a = [1.0, 5.0, f64::NAN];
        let b = [-2.0, 3.0];
        assert_eq!(shown_bounds([&a[..], &b[..]].into_iter()), (-2.0, 5.0));
        assert_eq!(shown_bounds([&a[..]].into_iter()), (1.0, 5.0));
        assert_eq!(shown_bounds([&[4.0, 4.0][..]].into_iter()), (0.0, 5.0));
        assert_eq!(shown_bounds(std::iter::empty()), (0.0, 1.0));
    }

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

    /// The cubic pieces of `p`, each with the point it starts from.
    fn cubics(p: &Path) -> Vec<[Point; 4]> {
        let mut at = Point::new(0.0, 0.0);
        let mut out = Vec::new();
        for seg in p.segments() {
            match *seg {
                Seg::Move(q) | Seg::Line(q) => at = q,
                Seg::Cubic(a, b, q) => {
                    out.push([at, a, b, q]);
                    at = q;
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn the_smooth_curve_never_overshoots_a_sample_and_keeps_a_flat_run_flat() {
        // A peak, a valley, a flat run and uneven spacing.
        let pts = [
            Point::new(0.0, 80.0),
            Point::new(10.0, 20.0),
            Point::new(35.0, 90.0),
            Point::new(40.0, 50.0),
            Point::new(70.0, 50.0),
            Point::new(90.0, 50.0),
            Point::new(100.0, 10.0),
        ];
        let mut p = Path::new();
        p.move_to(pts[0]);
        append_monotone(&mut p, &pts);
        let pieces = cubics(&p);
        assert_eq!(pieces.len(), pts.len() - 1);
        for [a, c1, c2, b] in pieces {
            // A cubic stays inside the hull of its control points, so controls inside the
            // span of the two samples mean the curve never leaves it.
            let (lo, hi) = (a.y.min(b.y) - 1e-4, a.y.max(b.y) + 1e-4);
            for c in [c1, c2] {
                assert!(c.y >= lo && c.y <= hi, "{c:?} outside {a:?}..{b:?}");
            }
            if a.y == b.y {
                assert_eq!((c1.y, c2.y), (a.y, a.y), "a flat run stays flat");
            }
        }
    }

    #[test]
    fn nice_ticks_are_round_steps_that_cover_the_values() {
        assert_eq!(
            nice_ticks(0.0, 100.0, 4),
            vec![0.0, 25.0, 50.0, 75.0, 100.0]
        );
        assert_eq!(nice_ticks(3.0, 97.0, 4), vec![0.0, 25.0, 50.0, 75.0, 100.0]);
        let t = nice_ticks(-0.37, 1.42, 4);
        assert!(t[0] <= -0.37 && *t.last().unwrap() >= 1.42, "{t:?}");
        let step = t[1] - t[0];
        assert!((step - 0.5).abs() < 1e-9, "a round step: {t:?}");
        let flat = nice_ticks(5.0, 5.0, 4);
        assert!(flat.len() >= 2, "a flat line still has an axis: {flat:?}");
    }

    #[test]
    fn runs_split_a_series_at_its_gaps() {
        let v = [
            1.0,
            2.0,
            f64::NAN,
            4.0,
            f64::INFINITY,
            f64::NAN,
            7.0,
            8.0,
            9.0,
        ];
        assert_eq!(runs(v.len(), |i| v[i].is_finite()), vec![0..2, 3..4, 6..9]);
        assert!(runs(3, |_| false).is_empty());
        assert_eq!(runs(3, |_| true), vec![0..3]);
    }

    #[test]
    fn a_series_writes_its_own_format_and_keeps_a_slot_for_its_widest_value() {
        let theme = DataTheme::default();
        let cx_theme = weft::Theme::light();
        let cx = Cx::new(&cx_theme, (100.0, 100.0), 1.0, false);
        // The widest of its extremes, "-0.082", is six figures.
        let price = LineSeries::new("Price", [0.125, -0.0815, f64::NAN, 0.3])
            .format(ValueFormat::Number(3));
        assert_eq!(price.written_at(&cx, &theme, 0).as_deref(), Some("0.125"));
        assert_eq!(
            price.written_at(&cx, &theme, 2),
            None,
            "a gap writes nothing"
        );
        assert_eq!(price.slot(&cx, &theme), 6);
        let band = LineSeries::new("P10–P90", [4.0, 6.0]).band([1.0, 2.5]);
        assert_eq!(band.written_at(&cx, &theme, 1).as_deref(), Some("2.5 – 6"));
        assert_eq!(band.slot(&cx, &theme), 3 * 2 + 3);
    }
}
