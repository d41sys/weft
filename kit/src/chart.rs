//! Interactive token-driven vector charts: [`BarChart`] and [`LineChart`] built on `weft::path`
//! with zero external charting dependencies, smooth rounded-corner curves,
//! interactive hover crosshairs, hollow ring markers, and live readouts.

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, Cursor, Cx, El, Family, Join, Key, Path, Point, Rect, Role, col, el,
    path, row, text,
};

use crate::chart_parts::{ChartBase, LegendEntry, chart_builders};
use crate::choice::Tone;
use crate::look::{Handler, gentle, quick, scaled, slip_spring, tone_color};
use crate::tag::Tag;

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

/// One series of Y values in a [`LineChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct LineSeries {
    /// Series name shown in the legend.
    pub name: String,
    /// Ordered numeric samples.
    pub values: Vec<f64>,
    /// Semantic tone or explicit stroke color.
    pub color: Option<Color>,
    /// Whether to paint a subtle translucent area fill beneath the curve.
    pub area: bool,
}

impl LineSeries {
    /// Creates a line series with `name` and `values`.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> LineSeries {
        LineSeries {
            name: name.into(),
            values: values.into_iter().collect(),
            color: None,
            area: false,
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

/// Interactive multi-series vector line chart with smooth rounded-corner curves,
/// optional smooth-step mode, hover vertical crosshair, hollow ring markers, and live readouts.
/// The legend names each series in its palette colour and writes its value under the cursor;
/// with [`LineChart::on_toggle`] each entry hides and shows its series and the value axis
/// rescales to what is left.
pub struct LineChart<S = ()> {
    key: Key,
    label: String,
    series: Vec<LineSeries>,
    x_labels: Vec<String>,
    width: f32,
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
            width: 360.0,
            height: None,
            stroke_width: 1.8,
            smooth: true,
            stepped: false,
            active: None,
            on_hover: None,
            on_select: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// Sets category labels along the X axis.
    pub fn x_labels(mut self, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.x_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the plot canvas size in logical px; the height is the data theme's otherwise.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(120.0);
        self.height = Some(height.max(80.0));
        self
    }

    /// Sets the line stroke thickness (default `1.8`).
    pub fn stroke_width(mut self, px: f32) -> Self {
        self.stroke_width = px.clamp(1.0, 6.0);
        self
    }

    /// Enables or disables quadratic-Bézier corner rounding (default `true`).
    pub fn smooth(mut self, on: bool) -> Self {
        self.smooth = on;
        self
    }

    /// Enables smooth-step plateaus with soft rounded S-transitions (default `false`).
    pub fn stepped(mut self, on: bool) -> Self {
        self.stepped = on;
        self
    }

    /// Sets the currently hovered/active sample index (renders crosshair, hollow ring markers &
    /// live legend values).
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
        let (w, h) = (self.width, self.height.unwrap_or(theme.height));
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

        let mut entries = Vec::with_capacity(n_series);
        for (si, ser) in self.series.iter().enumerate() {
            let mut entry = LegendEntry::new(ser.name.clone(), colors[si]);
            if let Some(v) = active_idx.and_then(|idx| ser.values.get(idx).copied())
                && !self.base.is_hidden(si)
            {
                entry = entry.value(theme.format_value(cx, v));
            }
            entries.push(entry);
        }
        let legend = self.base.legend(format!("{key}:legend"), entries).build(cx);
        let shown: Vec<bool> = (0..n_series).map(|i| !self.base.is_hidden(i)).collect();

        let LineChart {
            key: el_key,
            label,
            series,
            x_labels,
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
            let pad_x = 18.0f32;
            let pad_y = 10.0f32;
            let inner_w = (w - pad_x * 2.0).max(1.0);
            let inner_h = (h - pad_y * 2.0).max(1.0);
            let view = Rect::new(0.0, 0.0, w, h);

            let (min_v, max_v) = shown_bounds(
                series
                    .iter()
                    .zip(&shown)
                    .filter(|(_, on)| **on)
                    .map(|(s, _)| s.values.as_slice()),
            );
            // Subtle 6% vertical headroom so peaks never clip against the top gridline.
            let span_v = max_v - min_v;
            let plot_min = min_v - span_v * 0.06;
            let plot_max = max_v + span_v * 0.06;
            let corner_px = if smooth { 10.0 } else { 0.0 };

            let mut plot = el().size(w, h).shrink(0.0);
            if theme.grid.horizontal() {
                for i in 0..4 {
                    let y = pad_y + (i as f32 / 3.0) * inner_h;
                    plot = plot.child(
                        el().absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(y)
                            .h(1.0)
                            .fill(theme.grid_color(t)),
                    );
                }
            }
            if theme.grid.vertical() && max_len >= 2 {
                for i in 0..max_len {
                    let x = pad_x + (i as f32 / (max_len - 1) as f32) * inner_w;
                    plot = plot.child(
                        el().absolute()
                            .left(x)
                            .top(pad_y)
                            .size(1.0, inner_h)
                            .fill(theme.grid_color(t)),
                    );
                }
            }

            let mut active_markers: Vec<(Point, Color)> = Vec::new();
            let mut crosshair_x: Option<f32> = None;

            for (si, ser) in series.iter().enumerate() {
                if !shown[si] || ser.values.len() < 2 {
                    continue;
                }
                let color = colors[si];
                let n = ser.values.len();
                let raw_pts: Vec<Point> = ser
                    .values
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| {
                        let x = pad_x + (i as f32 / (n - 1) as f32) * inner_w;
                        let norm = ((v - plot_min) / (plot_max - plot_min)).clamp(0.0, 1.0) as f32;
                        let y = pad_y + (1.0 - norm) * inner_h;
                        Point::new(x, y)
                    })
                    .collect();

                if let Some(idx) = active_idx.filter(|&idx| idx < raw_pts.len()) {
                    crosshair_x = Some(raw_pts[idx].x);
                    active_markers.push((raw_pts[idx], color));
                }

                let curve_pts = if stepped {
                    smooth_step_vertices(&raw_pts, inner_h)
                } else {
                    raw_pts.clone()
                };

                let (area_fill, _) = theme.area_of(t, color);
                if ser.area && !area_fill.is_transparent() {
                    let area = smooth_rounded_area(&curve_pts, pad_y + inner_h, corner_px);
                    plot = plot.child(
                        path(area)
                            .view_box(view)
                            .size(w, h)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .path_fill(area_fill),
                    );
                }

                let line = smooth_rounded_path(&curve_pts, corner_px);
                plot = plot.child(
                    path(line)
                        .view_box(view)
                        .size(w, h)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .path_stroke(color, stroke_width)
                        .stroke_cap(Cap::Round)
                        .stroke_join(Join::Round),
                );

                // Subtle data dots when idle; active sample uses crisp hollow rings below.
                if active_idx.is_none() {
                    for &pt in &raw_pts {
                        plot = plot.child(
                            el().absolute()
                                .left(pt.x - 2.5)
                                .top(pt.y - 2.5)
                                .size(5.0, 5.0)
                                .radius(2.5)
                                .fill(c.raised)
                                .border(1.5, color),
                        );
                    }
                }
            }

            // Active crosshair line & hollow-ring markers
            if let Some(cx_x) = crosshair_x {
                plot = plot.child(
                    el().key(format!("{key}:xhair"))
                        .absolute()
                        .left(cx_x - 0.5)
                        .top(pad_y)
                        .size(1.0, inner_h)
                        .fill(c.text_muted.with_alpha(0.65))
                        .animate(slip_spring()),
                );
                for (mi, (pt, color)) in active_markers.into_iter().enumerate() {
                    plot = plot.child(
                        el().key(format!("{key}:dot:{mi}"))
                            .absolute()
                            .left(pt.x - 4.5)
                            .top(pt.y - 4.5)
                            .size(9.0, 9.0)
                            .radius(4.5)
                            .fill(c.raised)
                            .border(2.0, color)
                            .animate(slip_spring()),
                    );
                }
            }

            // Interactive pointer hit columns across all samples
            if (on_hover.is_some() || on_select.is_some()) && max_len >= 2 {
                let mut hit_strip = row()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .cursor(Cursor::Pointer);
                for i in 0..max_len {
                    let mut col_hit = el().key(format!("{key}:hit:{i}")).w(0.0).grow(1.0).h_full();
                    if let Some(ref on_h) = on_hover {
                        let f = Rc::clone(on_h);
                        col_hit = col_hit.on_hover_with(move |s, a, over| {
                            if over {
                                f(s, a, Some(i));
                            }
                        });
                    }
                    if let Some(ref on_sel) = on_select {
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

            let mut top = row()
                .w_full()
                .gap(t.spacing.s3)
                .align(Align::Center)
                .child(legend);
            // Active X-label pill in legend corner when hovering
            if let Some(idx) = active_idx
                && let Some(lbl) = x_labels.get(idx)
            {
                top = top
                    .child(el().grow(1.0))
                    .child(Tag::new(lbl.clone()).build(cx));
            }

            let mut body = col().gap(t.spacing.s2).child(top).child(plot);
            if !x_labels.is_empty() {
                let count = x_labels.len();
                let slot_w = (pad_x * 2.0).max(36.0);
                let x_h = scaled(t, 16.0);
                let mut x_row = el().w(w).h(x_h).shrink(0.0);
                for (i, lbl) in x_labels.into_iter().enumerate() {
                    let is_act = active_idx == Some(i);
                    let x_center = if count <= 1 {
                        w * 0.5
                    } else {
                        pad_x + (i as f32 / (count - 1) as f32) * inner_w
                    };
                    x_row = x_row.child(
                        row()
                            .absolute()
                            .left((x_center - slot_w * 0.5).clamp(0.0, (w - slot_w).max(0.0)))
                            .top(0.0)
                            .w(slot_w)
                            .h(x_h)
                            .center()
                            .child(
                                text(lbl)
                                    .family(Family::Mono)
                                    .font_size(theme.tick_size(t))
                                    .weight(if is_act {
                                        t.text.weight.semibold
                                    } else {
                                        t.text.weight.regular
                                    })
                                    .color(if is_act {
                                        c.text_strong
                                    } else {
                                        theme.tick_color(t)
                                    })
                                    .wrap(false),
                            ),
                    );
                }
                body = body.child(x_row);
            }
            body
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
