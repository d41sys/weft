//! How values relate: to each other, to a goal, to where they were and to the whole.

use weft::{
    Align, Cap, ColorExt, Cx, El, Family, Join, Justify, Key, Path, Point, col, el, row, text,
};

use super::board::{Board, Common, Mark, Scale, WIDE, Wide, board_builders, narrow_room};
use super::stats::{amount, span};
use crate::chart_parts::LegendEntry;
use crate::data_theme::run_along;
use crate::look::{draw_in, gentle, ink_on_fill, lands_with_line, mark_in, scaled};

// ---------------------------------------------------------------------------
// ScatterPlot
// ---------------------------------------------------------------------------

/// One thing in a [`ScatterPlot`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScatterPoint {
    /// Where it is across.
    pub x: f64,
    /// Where it is up.
    pub y: f64,
    /// What its area stands for, or `None` for a dot like the others.
    pub size: Option<f64>,
    /// What it is.
    pub name: String,
}

impl ScatterPoint {
    /// The point `name` at (`x`, `y`).
    pub fn new(name: impl Into<String>, x: f64, y: f64) -> ScatterPoint {
        ScatterPoint {
            x,
            y,
            size: None,
            name: name.into(),
        }
    }

    /// A third value, shown by the area of a bubble.
    pub fn size(mut self, size: f64) -> Self {
        self.size = Some(amount(size));
        self
    }
}

/// A named group of points in one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct ScatterSeries {
    /// What the group is called.
    pub name: String,
    /// Its points; one whose place is not a number is left out.
    pub points: Vec<ScatterPoint>,
}

impl ScatterSeries {
    /// The group `name` of `points`.
    pub fn new(
        name: impl Into<String>,
        points: impl IntoIterator<Item = ScatterPoint>,
    ) -> ScatterSeries {
        ScatterSeries {
            name: name.into(),
            points: points
                .into_iter()
                .filter(|p| p.x.is_finite() && p.y.is_finite())
                .collect(),
        }
    }
}

/// The line `(slope, height at 0)` nearest to `points` by least squares, or `None` when they
/// are not spread across.
fn line_through(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = points.len() as f64;
    let (mx, my) = points
        .iter()
        .fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
    let (mut up, mut across) = (0.0, 0.0);
    for (x, y) in points {
        up += (x - mx) * (y - my);
        across += (x - mx).powi(2);
    }
    (across > 1e-12).then(|| (up / across, my - up / across * mx))
}

/// Two values against each other, a dot for each thing, with groups in colours, a third value as
/// the size of a bubble, and a line through each group.
pub struct ScatterPlot<S> {
    common: Common<S>,
    series: Vec<ScatterSeries>,
    trend: bool,
    axes: Option<(String, String)>,
}

impl<S: 'static> ScatterPlot<S> {
    /// A chart called `label` of `series`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        series: impl IntoIterator<Item = ScatterSeries>,
    ) -> ScatterPlot<S> {
        ScatterPlot {
            common: Common::new(key.into(), label.into(), 260.0),
            series: series.into_iter().collect(),
            trend: false,
            axes: None,
        }
    }

    board_builders!();

    /// Draws the straight line nearest to the points of each group.
    pub fn trend(mut self) -> Self {
        self.trend = true;
        self
    }

    /// What the two axes measure: across, then up.
    pub fn axes(mut self, across: impl Into<String>, up: impl Into<String>) -> Self {
        self.axes = Some((across.into(), up.into()));
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        const BIGGEST: f32 = 24.0;
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let shown = |i: usize| !self.common.base.is_hidden(i);
        let all = || self.series.iter().flat_map(|s| &s.points);
        let mut board = Board::new(height);
        let (across, x_ticks) = Scale::round(span(all().map(|p| p.x)), 6);
        let (up, y_ticks) = Scale::round(span(all().map(|p| p.y)), 4);
        board.y_axis(up, &y_ticks, |v| theme.format_value(cx, v));
        let most = all().filter_map(|p| p.size).fold(1e-12, f64::max);
        let n = self.series.len();
        let mut at = 0;
        // More dots than this answer only to the keys.
        let answers = all().count() <= 600;
        for (i, series) in self.series.iter().enumerate() {
            let color = theme.series_color(t, i, n);
            if !shown(i) {
                continue;
            }
            if self.trend {
                let points: Vec<(f64, f64)> = series.points.iter().map(|p| (p.x, p.y)).collect();
                if let Some((slope, base)) = line_through(&points) {
                    let (from, to) = span(points.iter().map(|p| p.0));
                    let place =
                        |x: f64| Point::new(across.share(x) * WIDE, up.y(slope * x + base, height));
                    board.drawn(Path::polyline(&[place(from), place(to)]), |p| {
                        p.path_stroke(color.with_alpha(0.55), 1.5)
                            .stroke_dash([6.0, 5.0])
                            .stroke_cap(Cap::Round)
                            .enter(draw_in(t, i))
                    });
                }
            }
            for p in &series.points {
                let r = p
                    .size
                    .map_or(4.0, |s| (BIGGEST * (s / most).sqrt() as f32).max(3.0));
                let lit = self.common.active == Some(at);
                let (x, y) = (across.share(p.x), up.y(p.y, height));
                board.layer(
                    el().key(format!("{}:dot:{at}", self.common.key))
                        .absolute()
                        .start_frac(x)
                        .margin_start(-r)
                        .top(y - r)
                        .size(r * 2.0, r * 2.0)
                        .radius(r)
                        .linear_gradient(
                            160.0,
                            if p.size.is_some() {
                                [(0.0, color.with_alpha(0.6)), (1.0, color.with_alpha(0.15))]
                            } else {
                                [(0.0, color.with_alpha(0.9)), (1.0, color.with_alpha(0.6))]
                            },
                        )
                        .border(
                            if p.size.is_some() || lit { 1.5 } else { 0.0 },
                            if lit { c.text_strong } else { color },
                        )
                        .opacity(self.common.dim(at))
                        .animate(gentle(t))
                        .enter(mark_in(t, i * 3, 0.0, 6.0)),
                );
                let mut says = format!(
                    "{} · {}",
                    theme.format_value(cx, p.x),
                    theme.format_value(cx, p.y)
                );
                if let Some(s) = p.size {
                    says = format!("{says} · {}", theme.format_value(cx, s));
                }
                let reach = if answers { r * 2.0 } else { 0.0 };
                board.mark(Mark {
                    x,
                    y,
                    wide: Wide::Px(reach),
                    high: reach,
                    words: (p.name.clone(), says),
                });
                at += 1;
            }
        }
        board.x_axis(
            x_ticks
                .iter()
                .map(|v| (across.share(*v), theme.format_value(cx, *v))),
            true,
        );
        if n > 1 {
            board.legend(
                self.series
                    .iter()
                    .enumerate()
                    .map(|(i, s)| LegendEntry::new(s.name.clone(), theme.series_color(t, i, n))),
            );
        }
        board.titles(self.axes);
        board.build(cx, self.common, &theme)
    }
}

// ---------------------------------------------------------------------------
// DumbbellPlot
// ---------------------------------------------------------------------------

/// A row of a [`DumbbellPlot`]: one thing at two times or in two groups.
#[derive(Clone, Debug, PartialEq)]
pub struct DumbbellRow {
    /// What it is.
    pub name: String,
    /// The first value.
    pub from: f64,
    /// The second value.
    pub to: f64,
}

impl DumbbellRow {
    /// `name`, from one value to another.
    pub fn new(name: impl Into<String>, from: f64, to: f64) -> DumbbellRow {
        DumbbellRow {
            name: name.into(),
            from,
            to,
        }
    }
}

/// The column of names asked to be `px` wide: it grows with the text, to a third of the window.
fn names_wide(cx: &Cx, px: f32) -> f32 {
    scaled(cx.theme(), px).min(cx.size().0 * 0.3)
}

/// The words before each row of a chart of rows, `wide` px, as high as the plot beside it.
fn row_names<S: 'static>(
    cx: &Cx,
    names: impl Iterator<Item = String>,
    wide: f32,
    step: f32,
) -> El<S> {
    let t = cx.theme();
    col()
        .w(wide)
        .shrink(0.0)
        .a11y_hidden(true)
        .children(names.map(|n| {
            row().w_full().h(step).align(Align::Center).child(
                text(n)
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_body)
                    .max_lines(1),
            )
        }))
}

/// The way from one value to another for each of a list of things: two dots and the line between
/// them, on one axis.
pub struct DumbbellPlot<S> {
    common: Common<S>,
    rows: Vec<DumbbellRow>,
    ends: (String, String),
    names: f32,
}

impl<S: 'static> DumbbellPlot<S> {
    /// A chart called `label` of `rows`; `ends` are what the first and the second value are, such as two years.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        ends: (impl Into<String>, impl Into<String>),
        rows: impl IntoIterator<Item = DumbbellRow>,
    ) -> DumbbellPlot<S> {
        DumbbellPlot {
            common: Common::new(key.into(), label.into(), 220.0),
            rows: rows.into_iter().collect(),
            ends: (ends.0.into(), ends.1.into()),
            names: 120.0,
        }
    }

    board_builders!();

    /// How wide the column of names is in px, 120 by default.
    pub fn names_width(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.names = px.clamp(24.0, 400.0);
        }
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let n = self.rows.len();
        let step = height / n.max(1) as f32;
        let (scale, ticks) = Scale::round(span(self.rows.iter().flat_map(|r| [r.from, r.to])), 5);
        let (first, second) = (c.text_faint, theme.series_color(t, 0, 2));
        for (i, r) in self.rows.iter().enumerate() {
            let y = step * (i as f32 + 0.5);
            let (a, b) = (scale.share(r.from), scale.share(r.to));
            let dim = self.common.dim(i);
            let mut line = Path::new();
            line.move_to(Point::new(a * WIDE, y))
                .line_to(Point::new(b * WIDE, y));
            board.drawn(line, |p| {
                p.path_stroke_gradient(
                    run_along(
                        90.0,
                        (a.min(b), if a <= b { first } else { second }),
                        (a.max(b), if a <= b { second } else { first }),
                    ),
                    4.0,
                )
                .stroke_cap(Cap::Round)
                .opacity(dim * 0.6)
                .animate(gentle(t))
                .enter(draw_in(t, i))
            });
            for (at, color) in [(a, first), (b, second)] {
                board.layer(
                    el().absolute()
                        .start_frac(at)
                        .margin_start(-6.0)
                        .top(y - 6.0)
                        .size(12.0, 12.0)
                        .radius(6.0)
                        .fill(color)
                        .opacity(dim)
                        .animate(gentle(t))
                        .enter(lands_with_line(t, i)),
                );
            }
            board.mark(Mark {
                x: (a + b) * 0.5,
                y,
                wide: Wide::Share((b - a).abs()),
                high: step,
                words: (
                    r.name.clone(),
                    format!(
                        "{} → {}",
                        theme.format_value(cx, r.from),
                        theme.format_value(cx, r.to)
                    ),
                ),
            });
        }
        board.x_axis(
            ticks
                .iter()
                .map(|v| (scale.share(*v), theme.format_value(cx, *v))),
            true,
        );
        let legend = self
            .common
            .base
            .legend(
                format!("{}:ends", self.common.key),
                vec![
                    LegendEntry::new(self.ends.0, first),
                    LegendEntry::new(self.ends.1, second),
                ],
            )
            .build(cx);
        let wide = names_wide(cx, self.names);
        let names = row_names(cx, self.rows.into_iter().map(|r| r.name), wide, step);
        let plot = board.build(cx, self.common, &theme);
        if n == 0 {
            return plot;
        }
        col().w_full().gap(t.spacing.s3).child(legend).child(
            row()
                .w_full()
                .gap(t.spacing.s3)
                .align(Align::Start)
                .child(names)
                .child(plot.grow(1.0).min_w(0.0)),
        )
    }
}

// ---------------------------------------------------------------------------
// BulletChart
// ---------------------------------------------------------------------------

/// A row of a [`BulletChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct BulletRow {
    /// What is measured.
    pub name: String,
    /// Where it is.
    pub value: f64,
    /// Where it should be.
    pub goal: f64,
    /// Where each grade of the ground ends, from low to high: poor, fair, good.
    pub grades: Vec<f64>,
}

impl BulletRow {
    /// `name` at `value`, to reach `goal`.
    pub fn new(name: impl Into<String>, value: f64, goal: f64) -> BulletRow {
        BulletRow {
            name: name.into(),
            value: amount(value),
            goal: amount(goal),
            grades: Vec::new(),
        }
    }

    /// Where each grade of the ground ends, from low to high.
    pub fn grades(mut self, ends: impl IntoIterator<Item = f64>) -> Self {
        self.grades = ends.into_iter().map(amount).collect();
        self.grades.sort_by(f64::total_cmp);
        self
    }
}

/// Measures against their goals: a bar for where each is, a line where it should be, and a ground
/// in grades. Each row has a scale of its own.
pub struct BulletChart<S> {
    common: Common<S>,
    rows: Vec<BulletRow>,
    names: f32,
}

impl<S: 'static> BulletChart<S> {
    /// A chart called `label` of `rows`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        rows: impl IntoIterator<Item = BulletRow>,
    ) -> BulletChart<S> {
        BulletChart {
            common: Common::new(key.into(), label.into(), 160.0),
            rows: rows.into_iter().collect(),
            names: 120.0,
        }
    }

    board_builders!();

    /// How wide the column of names is in px, 120 by default.
    pub fn names_width(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.names = px.clamp(24.0, 400.0);
        }
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let n = self.rows.len();
        let step = height / n.max(1) as f32;
        let tall = (step * 0.62).min(26.0);
        let color = theme.series_color(t, 0, 1);
        for (i, r) in self.rows.iter().enumerate() {
            let y = step * (i as f32 + 0.5);
            let end = r
                .grades
                .last()
                .copied()
                .unwrap_or(0.0)
                .max(r.value)
                .max(r.goal * 1.1)
                .max(1e-9);
            let share = |v: f64| (v / end) as f32;
            let mut ground = el()
                .absolute()
                .left(0.0)
                .right(0.0)
                .top(y - tall * 0.5)
                .h(tall)
                .radius(t.radii.small)
                .fill(c.sunken)
                .clip();
            // The widest first, so each narrower and darker one lies on it.
            for (g, grade) in r.grades.iter().rev().enumerate() {
                ground = ground.child(
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .w_frac(share(*grade))
                        .h_full()
                        .fill(c.text_strong.with_alpha(0.05 + 0.02 * g as f32)),
                );
            }
            board.layer(ground);
            let bar = el()
                .key(format!("{}:bar:{i}", self.common.key))
                .absolute()
                .left(0.0)
                .top(y - tall * 0.18)
                .w_frac(share(r.value))
                .h(tall * 0.36)
                .radius(2.0)
                .opacity(self.common.dim(i))
                .animate(gentle(t))
                .enter(mark_in(t, i, -8.0, 0.0));
            board.layer(theme.bar(t, bar, color, 90.0));
            board.layer(
                el().absolute()
                    .start_frac(share(r.goal))
                    .margin_start(-1.5)
                    .top(y - tall * 0.34)
                    .size(3.0, tall * 0.68)
                    .radius(1.5)
                    .fill(c.text_strong),
            );
            let reach = share(r.value.max(r.goal));
            board.mark(Mark {
                x: reach * 0.5,
                y,
                wide: Wide::Share(reach),
                high: tall,
                words: (
                    r.name.clone(),
                    format!(
                        "{} / {}",
                        theme.format_value(cx, r.value),
                        theme.format_value(cx, r.goal)
                    ),
                ),
            });
        }
        let values = col()
            .shrink(0.0)
            .a11y_hidden(true)
            .children(self.rows.iter().map(|r| {
                row()
                    .w_full()
                    .h(step)
                    .align(Align::Center)
                    .justify(Justify::End)
                    .child(
                        text(theme.format_value(cx, r.value))
                            .family(Family::Mono)
                            .font_size(t.text.sm.size)
                            .color(c.text_strong)
                            .wrap(false),
                    )
            }));
        let wide = names_wide(cx, self.names);
        let names = row_names(cx, self.rows.into_iter().map(|r| r.name), wide, step);
        let plot = board.build(cx, self.common, &theme);
        if n == 0 {
            return plot;
        }
        row()
            .w_full()
            .gap(t.spacing.s3)
            .align(Align::Start)
            .child(names)
            .child(plot.grow(1.0).min_w(0.0))
            .child(values)
    }
}

// ---------------------------------------------------------------------------
// BumpChart
// ---------------------------------------------------------------------------

/// A line of a [`BumpChart`]: the place one thing took at each time.
#[derive(Clone, Debug, PartialEq)]
pub struct BumpLine {
    /// What it is.
    pub name: String,
    /// Its place at each time, 1 for the first; `None` where it took no part.
    pub places: Vec<Option<u32>>,
}

impl BumpLine {
    /// `name` and its places in order of time.
    pub fn new(name: impl Into<String>, places: impl IntoIterator<Item = Option<u32>>) -> BumpLine {
        BumpLine {
            name: name.into(),
            places: places.into_iter().map(|p| p.filter(|p| *p > 0)).collect(),
        }
    }
}

/// How the order of a few things changes over time: a line each, its dot at the place it took,
/// first at the top.
pub struct BumpChart<S> {
    common: Common<S>,
    times: Vec<String>,
    lines: Vec<BumpLine>,
}

impl<S: 'static> BumpChart<S> {
    /// A chart called `label`: the names of the `times`, and `lines` with a place at each.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        times: impl IntoIterator<Item = impl Into<String>>,
        lines: impl IntoIterator<Item = BumpLine>,
    ) -> BumpChart<S> {
        BumpChart {
            common: Common::new(key.into(), label.into(), 220.0),
            times: times.into_iter().map(Into::into).collect(),
            lines: lines.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        const DOT: f32 = 22.0;
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let n = self.lines.len();
        let times = self.times.len();
        let last = self
            .lines
            .iter()
            .flat_map(|l| l.places.iter().flatten())
            .copied()
            .max()
            .unwrap_or(1)
            .min(200);
        let step = height / last as f32;
        let place = |time: usize, p: u32| {
            (
                (time as f32 + 0.5) / times.max(1) as f32,
                (p.min(last) as f32 - 0.5) * step,
            )
        };
        let size = DOT.min(step - 4.0).max(6.0);
        for (i, line) in self.lines.iter().enumerate() {
            let color = theme.series_color(t, i, n);
            let dim = self.common.dim(i);
            let mut way = Path::new();
            let mut from: Option<(f32, f32)> = None;
            let mut end = None;
            for (time, p) in line.places.iter().take(times).enumerate() {
                let to = p.map(|p| place(time, p));
                match (from, to) {
                    (Some((x0, y0)), Some((x1, y1))) => {
                        let mid = (x0 + x1) * 0.5 * WIDE;
                        way.cubic_to(
                            Point::new(mid, y0),
                            Point::new(mid, y1),
                            Point::new(x1 * WIDE, y1),
                        );
                    }
                    (None, Some((x, y))) => {
                        way.move_to(Point::new(x * WIDE, y));
                    }
                    _ => {}
                }
                if let Some((x, y)) = to {
                    end = Some((x, y, *p));
                }
                from = to;
            }
            board.drawn(way, |p| {
                p.path_stroke(
                    color,
                    if self.common.active == Some(i) {
                        4.0
                    } else {
                        3.0
                    },
                )
                .stroke_join(Join::Round)
                .stroke_cap(Cap::Round)
                .opacity(dim)
                .animate(gentle(t))
                .enter(draw_in(t, i))
            });
            for (time, p) in line.places.iter().take(times).enumerate() {
                let Some(p) = *p else { continue };
                let (x, y) = place(time, p);
                board.layer(
                    row()
                        .absolute()
                        .start_frac(x)
                        .margin_start(-size * 0.5)
                        .top(y - size * 0.5)
                        .size(size, size)
                        .center()
                        .radius(size * 0.5)
                        // What is under a dot that steps back does not show through it.
                        .fill(c.raised.mix(color, dim))
                        .animate(gentle(t))
                        .enter(lands_with_line(t, i))
                        .children((size >= 16.0).then(|| {
                            text(cx.number(f64::from(p), 0))
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .tabular_nums()
                                .color(ink_on_fill(c.raised.mix(color, dim)))
                                .wrap(false)
                        })),
                );
            }
            if let Some((x, y, _)) = end {
                let run: Vec<String> = line
                    .places
                    .iter()
                    .take(times)
                    .map(|p| p.map_or("–".into(), |p| cx.number(f64::from(p), 0)))
                    .collect();
                board.mark(Mark {
                    x,
                    y,
                    wide: Wide::Px(DOT * 2.0),
                    high: step,
                    words: (line.name.clone(), run.join(" → ")),
                });
            }
        }
        board.x_axis(
            self.times
                .iter()
                .enumerate()
                .map(|(i, s)| ((i as f32 + 0.5) / times.max(1) as f32, s.clone())),
            false,
        );
        board.legend(
            self.lines
                .iter()
                .enumerate()
                .map(|(i, l)| LegendEntry::new(l.name.clone(), theme.series_color(t, i, n))),
        );
        board.build(cx, self.common, &theme)
    }
}

// ---------------------------------------------------------------------------
// StreamChart
// ---------------------------------------------------------------------------

/// One layer of a [`StreamChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct StreamSeries {
    /// What it is.
    pub name: String,
    /// How much of it there is at each time.
    pub values: Vec<f64>,
}

impl StreamSeries {
    /// `name` and its amounts in order of time.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> StreamSeries {
        StreamSeries {
            name: name.into(),
            values: values.into_iter().map(amount).collect(),
        }
    }
}

/// A smooth way through `points`, level at each, onto the end of `path`.
fn smooth_onto(path: &mut Path, points: &[Point]) {
    for w in points.windows(2) {
        let mid = (w[0].x + w[1].x) * 0.5;
        path.cubic_to(Point::new(mid, w[0].y), Point::new(mid, w[1].y), w[1]);
    }
}

/// How a whole and its parts swell and shrink over time: layers that flow round a middle line.
pub struct StreamChart<S> {
    common: Common<S>,
    times: Vec<String>,
    series: Vec<StreamSeries>,
}

impl<S: 'static> StreamChart<S> {
    /// A chart called `label`: the names of the `times`, and `series` with an amount at each.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        times: impl IntoIterator<Item = impl Into<String>>,
        series: impl IntoIterator<Item = StreamSeries>,
    ) -> StreamChart<S> {
        StreamChart {
            common: Common::new(key.into(), label.into(), 220.0),
            times: times.into_iter().map(Into::into).collect(),
            series: series.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let n = self.series.len();
        let times = self
            .series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0);
        let shown: Vec<bool> = (0..n).map(|i| !self.common.base.is_hidden(i)).collect();
        let value = |i: usize, time: usize| {
            if shown[i] {
                self.series[i].values.get(time).copied().unwrap_or(0.0)
            } else {
                0.0
            }
        };
        let total = |time: usize| (0..n).map(|i| value(i, time)).sum::<f64>();
        let most = (0..times).map(total).fold(1e-12, f64::max);
        let px = |v: f64| (v / most) as f32 * (height - 8.0);
        let x = |time: usize| time as f32 / times.saturating_sub(1).max(1) as f32;
        let mut top: Vec<f32> = (0..times).map(|i| (height - px(total(i))) * 0.5).collect();
        if times > 1 {
            for (i, seen) in shown.iter().enumerate() {
                let low: Vec<f32> = (0..times).map(|k| top[k] + px(value(i, k))).collect();
                let line = |ys: &[f32]| -> Vec<Point> {
                    ys.iter()
                        .enumerate()
                        .map(|(k, y)| Point::new(x(k) * WIDE, *y))
                        .collect()
                };
                let color = theme.series_color(t, i, n);
                if *seen {
                    let (upper, mut lower) = (line(&top), line(&low));
                    lower.reverse();
                    let mut shape = Path::new();
                    shape.move_to(upper[0]);
                    smooth_onto(&mut shape, &upper);
                    shape.line_to(lower[0]);
                    smooth_onto(&mut shape, &lower);
                    shape.close();
                    board.drawn(shape, |p| {
                        theme
                            .shape(p, color.with_alpha(0.9), |from, to| {
                                run_along(180.0, (0.1, from), (0.9, to))
                            })
                            .opacity(self.common.dim(i))
                            .animate(gentle(t))
                            .enter(mark_in(t, i, 0.0, 6.0))
                    });
                    let wide = (0..times)
                        .max_by(|a, b| value(i, *a).total_cmp(&value(i, *b)))
                        .unwrap_or(0);
                    let thick = low[wide] - top[wide];
                    board.mark(Mark {
                        x: x(wide),
                        y: (low[wide] + top[wide]) * 0.5,
                        wide: Wide::Share(1.0 / times as f32),
                        high: thick,
                        words: (
                            self.series[i].name.clone(),
                            match self.times.get(wide) {
                                Some(when) => {
                                    format!("{} · {when}", theme.format_value(cx, value(i, wide)))
                                }
                                None => theme.format_value(cx, value(i, wide)),
                            },
                        ),
                    });
                }
                top = low;
            }
        }
        let every = self.times.len().div_ceil(8).max(1);
        board.x_axis(
            self.times
                .iter()
                .enumerate()
                .step_by(every)
                .map(|(i, s)| (x(i), s.clone())),
            true,
        );
        board.legend(
            self.series
                .iter()
                .enumerate()
                .map(|(i, s)| LegendEntry::new(s.name.clone(), theme.series_color(t, i, n))),
        );
        board.build(cx, self.common, &theme)
    }
}

// ---------------------------------------------------------------------------
// MarimekkoChart
// ---------------------------------------------------------------------------

/// A column of a [`MarimekkoChart`]: as wide as its share of everything.
#[derive(Clone, Debug, PartialEq)]
pub struct MarimekkoColumn {
    /// What it is.
    pub name: String,
    /// How much of each part it holds, in the order of the parts.
    pub values: Vec<f64>,
}

impl MarimekkoColumn {
    /// `name` and what it holds of each part.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> MarimekkoColumn {
        MarimekkoColumn {
            name: name.into(),
            values: values.into_iter().map(amount).collect(),
        }
    }
}

/// Shares of shares: each column is as wide as its part of the whole and is split by the parts
/// within it, so every area is true to its value.
pub struct MarimekkoChart<S> {
    common: Common<S>,
    parts: Vec<String>,
    columns: Vec<MarimekkoColumn>,
}

impl<S: 'static> MarimekkoChart<S> {
    /// A chart called `label` of `columns`, each split into `parts`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        parts: impl IntoIterator<Item = impl Into<String>>,
        columns: impl IntoIterator<Item = MarimekkoColumn>,
    ) -> MarimekkoChart<S> {
        MarimekkoChart {
            common: Common::new(key.into(), label.into(), 240.0),
            parts: parts.into_iter().map(Into::into).collect(),
            columns: columns.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let parts = self.parts.len();
        let shown: Vec<bool> = (0..parts).map(|i| !self.common.base.is_hidden(i)).collect();
        let sum = |c: &MarimekkoColumn| -> f64 {
            c.values
                .iter()
                .zip(&shown)
                .filter(|(_, s)| **s)
                .map(|(v, _)| *v)
                .sum()
        };
        let whole: f64 = self.columns.iter().map(sum).sum();
        let mut ticks = Vec::new();
        if whole > 0.0 {
            board.y_axis(
                Scale { lo: 0.0, hi: 1.0 },
                &[0.0, 0.25, 0.5, 0.75, 1.0],
                |v| cx.percent(v, 0),
            );
            let mut left = 0.0_f32;
            let mut at = 0;
            for column in &self.columns {
                let total = sum(column);
                let wide = (total / whole) as f32;
                if wide <= 0.0 {
                    continue;
                }
                let mut low = height;
                for (p, v) in column.values.iter().take(parts).enumerate() {
                    if !shown[p] || *v <= 0.0 {
                        continue;
                    }
                    let share = v / total;
                    let h = share as f32 * height;
                    // A part that steps back is paler, and its words are read against that.
                    let color = t
                        .colors
                        .raised
                        .mix(theme.series_color(t, p, parts), self.common.dim(at));
                    let fits =
                        h > t.text.xs.size * 1.8 && wide * narrow_room(cx) > t.text.xs.size * 3.0;
                    board.layer(
                        el().key(format!("{}:part:{at}", self.common.key))
                            .absolute()
                            .start_frac(left)
                            .top(low - h)
                            .w_frac(wide)
                            .h(h)
                            .pad_xy(1.0, 1.0)
                            .enter(mark_in(t, at, 0.0, 8.0))
                            .child(
                                theme
                                    .fill_under_words(t, color)
                                    .on(row().w_full().h_full().center(), 0.0)
                                    .radius(2.0)
                                    .animate(gentle(t))
                                    .children(fits.then(|| {
                                        text(cx.percent(share, 0))
                                            .font_size(t.text.xs.size)
                                            .tabular_nums()
                                            .color(ink_on_fill(color))
                                            .wrap(false)
                                    })),
                            ),
                    );
                    board.mark(Mark {
                        x: left + wide * 0.5,
                        y: low - h * 0.5,
                        wide: Wide::Share(wide),
                        high: h,
                        words: (
                            format!("{} · {}", column.name, self.parts[p]),
                            format!(
                                "{} ({})",
                                theme.format_value(cx, *v),
                                cx.percent(v / whole, 0)
                            ),
                        ),
                    });
                    low -= h;
                    at += 1;
                }
                ticks.push((left + wide * 0.5, column.name.clone()));
                left += wide;
            }
        }
        board.x_names(ticks);
        board.legend(
            self.parts
                .iter()
                .enumerate()
                .map(|(i, s)| LegendEntry::new(s.clone(), theme.series_color(t, i, parts))),
        );
        board.build(cx, self.common, &theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_line_goes_through_points_on_a_line() {
        let (slope, base) = line_through(&[(0.0, 1.0), (1.0, 3.0), (2.0, 5.0)]).unwrap();
        assert!((slope - 2.0).abs() < 1e-9 && (base - 1.0).abs() < 1e-9);
        assert_eq!(line_through(&[(1.0, 1.0), (1.0, 2.0)]), None);
        assert_eq!(line_through(&[]), None);
    }
}
