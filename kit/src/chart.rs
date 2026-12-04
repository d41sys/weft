//! Minimal token-driven vector charts: [`BarChart`] and [`LineChart`] built on `weft::path`
//! with zero external charting dependencies.

use weft::{
    Align, Cap, Color, Cx, El, Join, Key, Path, Point, Rect, Role, col, el, path, row, text,
};

use crate::choice::Tone;
use crate::look::{gentle, tone_color};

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

/// A clean vertical bar chart with hairline gridlines, category labels, and spring-animated bars.
pub struct BarChart {
    key: Key,
    label: String,
    points: Vec<BarPoint>,
    height: f32,
    tone: Tone,
    show_values: bool,
    max_value: Option<f64>,
}

impl BarChart {
    /// Creates a bar chart with accessible `label` and data `points`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        points: impl IntoIterator<Item = BarPoint>,
    ) -> BarChart {
        BarChart {
            key: key.into(),
            label: label.into(),
            points: points.into_iter().collect(),
            height: 180.0,
            tone: Tone::Accent,
            show_values: true,
            max_value: None,
        }
    }

    /// Sets the plot area height in logical px (minimum `80.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(80.0);
        self
    }

    /// Sets the default semantic tone for bars without an explicit color.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shows or hides numeric labels above each bar.
    pub fn show_values(mut self, on: bool) -> Self {
        self.show_values = on;
        self
    }

    /// Sets an explicit Y-axis upper bound (defaults to max data value).
    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = Some(max.max(1e-6));
        self
    }

    /// Builds the bar chart element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let default_fill = tone_color(t, self.tone);
        let plot_h = self.height;
        let max_v = self
            .max_value
            .unwrap_or_else(|| self.points.iter().map(|p| p.value).fold(0.0_f64, f64::max))
            .max(1e-6);

        let mut grid = col().w_full().h(plot_h).absolute().left(0.0).top(0.0);
        for i in 0..4 {
            let y = (i as f32 / 3.0) * (plot_h - 1.0);
            grid = grid.child(
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(y)
                    .h(1.0)
                    .fill(c.line.with_alpha(0.6)),
            );
        }

        let mut bars = row()
            .w_full()
            .h(plot_h)
            .align(Align::End)
            .gap(t.spacing.s3)
            .pad_xy(t.spacing.s2, 0.0);

        let mut labels = row().w_full().gap(t.spacing.s3).pad_xy(t.spacing.s2, 0.0);

        for (i, pt) in self.points.into_iter().enumerate() {
            let frac = (pt.value / max_v).clamp(0.0, 1.0) as f32;
            let bar_h = (frac * (plot_h - 22.0)).max(if pt.value > 0.0 { 3.0 } else { 0.0 });
            let fill = pt.color.unwrap_or(default_fill);
            let mut slot = col().grow(1.0).h(plot_h).align(Align::Center).gap(4.0);
            slot = slot.child(el().grow(1.0));
            if self.show_values {
                let txt = if (pt.value.round() - pt.value).abs() < 1e-3 {
                    format!("{:.0}", pt.value)
                } else {
                    format!("{:.1}", pt.value)
                };
                slot = slot.child(
                    text(txt)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                );
            }
            slot = slot.child(
                el().key(format!("{}:b{i}", self.key))
                    .w_full()
                    .max_w(44.0)
                    .h(bar_h)
                    .radius(t.radii.small)
                    .fill(fill)
                    .animate(gentle(t)),
            );
            bars = bars.child(slot);

            labels = labels.child(
                row()
                    .grow(1.0)
                    .center()
                    .child(text(pt.label).font_size(t.text.xs.size).color(c.text_muted)),
            );
        }

        col()
            .key(self.key)
            .role(Role::Image)
            .label(self.label)
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(el().w_full().h(plot_h).child(grid).child(bars))
            .child(labels)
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

/// A clean multi-series vector line chart with optional area fill, hairline gridlines, and legend.
pub struct LineChart {
    key: Key,
    label: String,
    series: Vec<LineSeries>,
    x_labels: Vec<String>,
    width: f32,
    height: f32,
    stroke_width: f32,
}

impl LineChart {
    /// Creates a line chart with accessible `label` and `series`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        series: impl IntoIterator<Item = LineSeries>,
    ) -> LineChart {
        LineChart {
            key: key.into(),
            label: label.into(),
            series: series.into_iter().collect(),
            x_labels: Vec::new(),
            width: 360.0,
            height: 170.0,
            stroke_width: 2.0,
        }
    }

    /// Sets category labels along the X axis.
    pub fn x_labels(mut self, labels: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.x_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the plot canvas size in logical px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(120.0);
        self.height = height.max(80.0);
        self
    }

    /// Sets the line stroke thickness (default `2.0`).
    pub fn stroke_width(mut self, px: f32) -> Self {
        self.stroke_width = px.clamp(1.0, 6.0);
        self
    }

    /// Builds the line chart element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let palette = [c.accent, c.success, c.warning, c.danger];
        let (w, h) = (self.width, self.height);
        let pad = 8.0f32;
        let inner_w = (w - pad * 2.0).max(1.0);
        let inner_h = (h - pad * 2.0).max(1.0);
        let view = Rect::new(0.0, 0.0, w, h);

        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        for s in &self.series {
            for &v in &s.values {
                if v.is_finite() {
                    min_v = min_v.min(v);
                    max_v = max_v.max(v);
                }
            }
        }
        if !min_v.is_finite() || !max_v.is_finite() {
            min_v = 0.0;
            max_v = 1.0;
        }
        if (max_v - min_v).abs() < 1e-6 {
            min_v = (min_v - 1.0).min(0.0);
            max_v += 1.0;
        }

        let mut plot = el().size(w, h).shrink(0.0);
        for i in 0..4 {
            let y = pad + (i as f32 / 3.0) * inner_h;
            plot = plot.child(
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(y)
                    .h(1.0)
                    .fill(c.line.with_alpha(0.6)),
            );
        }

        let mut legend = row().gap(t.spacing.s3).align(Align::Center);

        for (si, ser) in self.series.into_iter().enumerate() {
            let color = ser.color.unwrap_or(palette[si % palette.len()]);
            legend = legend.child(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(el().size(8.0, 8.0).radius(4.0).fill(color))
                    .child(
                        text(ser.name)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_body),
                    ),
            );
            if ser.values.len() < 2 {
                continue;
            }
            let n = ser.values.len();
            let pts: Vec<Point> = ser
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

            if ser.area {
                let mut area = Path::new();
                area.move_to(Point::new(pts[0].x, pad + inner_h));
                for &p in &pts {
                    area.line_to(p);
                }
                area.line_to(Point::new(pts[n - 1].x, pad + inner_h));
                area.close();
                plot = plot.child(
                    path(area)
                        .view_box(view)
                        .size(w, h)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .path_fill(color.with_alpha(0.14)),
                );
            }

            let line_path = Path::polyline(&pts);
            plot = plot.child(
                path(line_path)
                    .view_box(view)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .path_stroke(color, self.stroke_width)
                    .stroke_cap(Cap::Round)
                    .stroke_join(Join::Round),
            );

            for p in pts {
                plot = plot.child(
                    el().absolute()
                        .left(p.x - 3.0)
                        .top(p.y - 3.0)
                        .size(6.0, 6.0)
                        .radius(3.0)
                        .fill(c.raised)
                        .border(1.5, color),
                );
            }
        }

        let mut root = col()
            .key(self.key)
            .role(Role::Image)
            .label(self.label)
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(legend)
            .child(plot);

        if !self.x_labels.is_empty() {
            let mut xrow = row().w(w).align(Align::Center);
            for (i, lbl) in self.x_labels.into_iter().enumerate() {
                if i > 0 {
                    xrow = xrow.child(el().grow(1.0));
                }
                xrow = xrow.child(text(lbl).font_size(t.text.xs.size).color(c.text_muted));
            }
            root = root.child(xrow);
        }
        root
    }
}
