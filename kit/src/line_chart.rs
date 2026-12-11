//! [`LineChart`]: series over a shared x axis, drawn as vector paths that stretch over the width
//! the chart is given. A time axis with round ticks, two value axes, a readout card and a
//! crosshair, a legend that toggles and lights a series, marks for a series' extremes and mean,
//! and a zoom window with a brush and a navigator. Thousands of samples are drawn in buckets,
//! so a year of hourly values costs what a plot's width of them does.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use weft::{
    Act, Align, Cap, Color, Cross, Cursor, Cx, Date, Direction, DragEvent, DragPhase, El, Gradient,
    GradientStop, Join, Justify, Key, KeyEvent, Path, Placement, Point, Rect, Role, Seg, Side,
    TextAlign, col, el, overlay, path, row, text,
};

use weft::motion::Motion;

use crate::button::ButtonSize;
use crate::chart::smooth_step_vertices;
use crate::chart_parts::{ChartBase, ChartSwatch, LegendEntry, chart_builders};
use crate::data_theme::{DataTheme, ValueFormat};
use crate::look::{Handler, draw_in, mark_in, overlay_surface, quick, scaled, slip_spring};
use crate::tag::{Tag, TagSize};
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// One series of Y values in a [`LineChart`]: a line, a band between two bounds, or bars. A
/// value that is not a finite number is a gap: the line breaks there.
#[derive(Clone, Debug)]
pub struct LineSeries {
    /// Series name shown in the legend and the readout.
    pub name: String,
    /// Ordered numeric samples; the upper bound of a band.
    pub values: Vec<f64>,
    /// Explicit stroke colour (the data theme's palette otherwise).
    pub color: Option<Color>,
    /// Whether to paint an area under the line that fades towards the baseline.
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
    /// The unit of the values, after the value in the legend and the readout, and once above
    /// the series' value axis.
    pub unit: Option<String>,
    /// How the series writes its values, over the chart's value format.
    pub format: Option<ValueFormat>,
    /// Whether the series is measured on the second value axis, at the end side of the plot.
    pub end_axis: bool,
    /// The marks drawn for the series in view, each with the word written before its value.
    pub marks: Vec<(SeriesMark, String)>,
}

/// A value of a series in view that a [`LineChart`] marks: its smallest and largest with a dot
/// and a tag, its mean with a dashed level across the plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesMark {
    /// The smallest value in view.
    Min,
    /// The largest value in view.
    Max,
    /// The mean of the values in view.
    Mean,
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
            end_axis: false,
            marks: Vec::new(),
        }
    }

    /// Sets an explicit stroke colour.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Fills the area under the line, strongest at the line and fading towards the baseline.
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
    /// such as a P10–P90 interval. The legend and the readout write both bounds.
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

    /// Names the unit of the values (`"kW"`, `"EUR/kWh"`), written after the value in the
    /// legend and the readout, and above the series' value axis.
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Writes this series' values in `format` (a price with three places), over the chart's.
    pub fn format(mut self, format: ValueFormat) -> Self {
        self.format = Some(format);
        self
    }

    /// Measures the series on a second value axis at the end side of the plot, with its own
    /// ticks and unit, such as a state of charge in % beside power in kW. Its ticks fall on the
    /// first axis' gridlines.
    pub fn end_axis(mut self, on: bool) -> Self {
        self.end_axis = on;
        self
    }

    /// Marks the series' smallest or largest value in view, or its mean, with `label` written
    /// before the value.
    pub fn mark(mut self, mark: SeriesMark, label: impl Into<String>) -> Self {
        self.marks.push((mark, label.into()));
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

    /// `v` in the series' format; a value that rounds to zero is written without a sign.
    fn write(&self, cx: &Cx, theme: &DataTheme, v: f64) -> String {
        let words = match &self.format {
            Some(f) => f.format(cx, v),
            None => theme.format_value(cx, v),
        };
        let signed = words.starts_with(['-', '\u{2212}']);
        if signed && !words.chars().any(|c| c.is_ascii_digit() && c != '0') {
            words.trim_start_matches(['-', '\u{2212}']).to_string()
        } else {
            words
        }
    }

    /// What the legend and the readout write for sample `i`: its value, or a band's two
    /// bounds.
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

    /// The sample of the smallest or largest value in `range`, or the mean of the values there.
    fn mark_value(&self, mark: SeriesMark, range: Range<usize>) -> Option<(Option<usize>, f64)> {
        let mut found: Option<(usize, f64)> = None;
        let (mut sum, mut count) = (0.0, 0usize);
        for i in range {
            let Some(v) = self.at(i) else { continue };
            sum += v;
            count += 1;
            let better = match (mark, found) {
                (_, None) => true,
                (SeriesMark::Min, Some((_, best))) => v < best,
                (SeriesMark::Max, Some((_, best))) => v > best,
                (SeriesMark::Mean, Some(_)) => false,
            };
            if better {
                found = Some((i, v));
            }
        }
        match mark {
            SeriesMark::Mean => (count > 0).then(|| (None, sum / count as f64)),
            _ => found.map(|(i, v)| (Some(i), v)),
        }
    }
}

/// A level drawn across a [`LineChart`]'s plot, dashed, with its label at the end: a limit, a
/// target, a threshold.
#[derive(Clone, Debug, PartialEq)]
pub struct LineReference {
    /// The value it marks, on the first value axis.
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

/// The x axis of a [`LineChart`] as time: sample `i` is at `start + i × step` seconds. The
/// seconds count from 1970-01-01 00:00 in the time the person reads, so the app adds its zone's
/// offset. The ticks fall on round times (on the quarter hour, the hour, midnight, the start
/// of a week) about a dozen across, written as `HH:MM` and, at midnight or for whole days, as
/// the data theme's date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeAxis {
    /// The time of the first sample, in seconds.
    pub start: i64,
    /// The seconds between two samples.
    pub step: i64,
}

impl TimeAxis {
    /// Sample `i` at `start + i × step` seconds.
    pub fn new(start: i64, step: i64) -> TimeAxis {
        TimeAxis {
            start,
            step: step.max(1),
        }
    }

    /// The time of sample `i`.
    fn at(self, i: usize) -> i64 {
        self.start + i as i64 * self.step
    }
}

/// The window of samples a [`LineChart`] shows, and the brush or the navigator grab that is
/// changing it: the app keeps one in its state and binds the chart to it
/// ([`LineChart::zoom`]). Dragging across the plot brushes a stretch and shows it; the
/// navigator under the plot moves the window, and its two ends change it; a double click on
/// the plot, or Escape on the navigator, shows everything again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChartZoom {
    window: Option<(usize, usize)>,
    brush: Option<(usize, usize)>,
    grab: Option<Grab>,
}

/// What the navigator holds while it is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// The start end of the window.
    From,
    /// The end end of the window.
    To,
    /// The window, from where it was, the pointer starting `at` of the way across.
    Pan { from: usize, to: usize, at: f32 },
    /// A new window, from the sample the drag started on.
    New(usize),
}

impl ChartZoom {
    /// The samples shown, first and last, when the chart is zoomed in.
    pub fn window(&self) -> Option<(usize, usize)> {
        self.window
    }

    /// The samples being brushed, first and last, while the plot is dragged across.
    pub fn brush(&self) -> Option<(usize, usize)> {
        self.brush.map(|(a, b)| (a.min(b), a.max(b)))
    }

    /// Shows the samples `from` to `to`, both in.
    pub fn show(&mut self, from: usize, to: usize) {
        self.window = Some((from.min(to), from.max(to)));
    }

    /// Shows every sample again.
    pub fn reset(&mut self) {
        *self = ChartZoom::default();
    }

    /// The samples shown of `n`: the window held inside them, or all.
    fn span(&self, n: usize) -> (usize, usize) {
        let last = n.saturating_sub(1);
        match self.window {
            Some((a, b)) if a < last => (a, b.min(last).max(a + 1)),
            _ => (0, last),
        }
    }

    /// The narrowest window over `n` samples, in steps.
    fn min_span(n: usize) -> usize {
        n.saturating_sub(1).min(2)
    }

    /// Sets the window to `from..=to`, or to everything when that is all `n` samples.
    fn set(&mut self, from: usize, to: usize, n: usize) {
        self.window = (from > 0 || to + 1 < n).then_some((from, to));
    }

    /// The plot is dragged across: the brush follows the pointer, on sample `i`, and shows what
    /// it covers when released. Returns whether anything changed.
    fn brush_drag(&mut self, phase: DragPhase, i: usize, n: usize) -> bool {
        let before = *self;
        match phase {
            DragPhase::Start => self.brush = Some((i, i)),
            DragPhase::Move => {
                if let Some((a, _)) = self.brush {
                    self.brush = Some((a, i));
                }
            }
            DragPhase::End => {
                if let Some((a, _)) = self.brush {
                    let (a, b) = (a.min(i), a.max(i));
                    if b - a >= Self::min_span(n).max(1) {
                        self.set(a, b, n);
                    }
                }
                self.brush = None;
            }
        }
        *self != before
    }

    /// The navigator is dragged: `f` of the way across its track from the start edge, which is
    /// `edge` of the track's width either side of an end of the window. Returns whether
    /// anything changed.
    fn navigate(&mut self, phase: DragPhase, f: f32, edge: f32, n: usize) -> bool {
        if n < 2 {
            return false;
        }
        let before = *self;
        let last = n - 1;
        let at = |f: f32| ((f.clamp(0.0, 1.0) * last as f32).round() as usize).min(last);
        let min = Self::min_span(n);
        let (from, to) = self.span(n);
        match phase {
            DragPhase::Start => {
                let (fa, fb) = (from as f32 / last as f32, to as f32 / last as f32);
                self.grab = Some(
                    if (f - fa).abs() <= edge && (f - fa).abs() <= (f - fb).abs() {
                        Grab::From
                    } else if (f - fb).abs() <= edge {
                        Grab::To
                    } else if f > fa && f < fb {
                        Grab::Pan { from, to, at: f }
                    } else {
                        Grab::New(at(f))
                    },
                );
            }
            DragPhase::Move | DragPhase::End => {
                match self.grab {
                    Some(Grab::From) => self.set(at(f).min(to.saturating_sub(min)), to, n),
                    Some(Grab::To) => self.set(from, at(f).max(from + min).min(last), n),
                    Some(Grab::Pan { from, to, at: f0 }) => {
                        let width = to - from;
                        let moved = ((f - f0) * last as f32).round() as i64;
                        let start = (from as i64 + moved).clamp(0, (last - width) as i64) as usize;
                        self.set(start, start + width, n);
                    }
                    Some(Grab::New(a)) => {
                        let b = at(f);
                        if a.abs_diff(b) >= min.max(1) {
                            self.set(a.min(b), a.max(b), n);
                        }
                    }
                    None => {}
                }
                if phase == DragPhase::End {
                    self.grab = None;
                }
            }
        }
        *self != before
    }

    /// A key on the navigator: the arrows move the window by a tenth of it, Home and End take it
    /// to the first and the last sample, `+` and `-` narrow and widen it about its middle, and
    /// Escape shows everything. `rtl` swaps the arrows. Returns whether the key was taken.
    fn key(&mut self, key: &str, rtl: bool, n: usize) -> bool {
        if n < 2 {
            return false;
        }
        let last = n - 1;
        let (from, to) = self.span(n);
        let width = to - from;
        let nudge = (width / 10).max(1) as i64;
        let pan = |by: i64| {
            let start = (from as i64 + by).clamp(0, (last - width) as i64) as usize;
            (start, start + width)
        };
        let (a, b) = match key {
            "ArrowRight" | "ArrowLeft" => {
                let forward = (key == "ArrowRight") != rtl;
                pan(if forward { nudge } else { -nudge })
            }
            "Home" => pan(-(from as i64)),
            "End" => pan((last - to) as i64),
            "+" | "=" => {
                let w = (width * 3 / 4).max(Self::min_span(n));
                let mid = from + width / 2;
                let start = mid.saturating_sub(w / 2).min(last - w);
                (start, start + w)
            }
            "-" => {
                let w = (width * 4 / 3 + 1).min(last);
                let mid = from + width / 2;
                let start = mid.saturating_sub(w / 2).min(last - w);
                (start, start + w)
            }
            "Escape" if self.window.is_some() => (0, last),
            _ => return false,
        };
        self.set(a, b, n);
        true
    }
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

/// The width of the view a [`LineChart`] draws in: x runs from 0 to this, stretched over the
/// plot's width however wide it is laid out.
const VIEW_W: f32 = 1000.0;

/// How far either side of its x a lone sample (with gaps on both sides) is drawn, in view
/// units: with the round cap it is a short dash, not lost.
const LONE: f32 = 1.5;

/// The corner of a stepped line, in px on the screen.
const STEP_CORNER: f32 = 6.0;

/// Past this many samples in view, a line is drawn through the means of `BUCKETS` buckets over
/// the band of their extremes: a plot is not wide enough to show more, and the paths stay small.
const DECIMATE_AT: usize = 1200;

/// The buckets a long line is drawn from.
const BUCKETS: usize = 500;

/// The most pointer columns across the plot; past that a column stands for the sample at its
/// middle.
const MAX_COLUMNS: usize = 240;

/// How strongly a series shows while another is lit.
const FADED: f32 = 0.16;

/// The ticks the x axis has at most.
const X_TICKS: usize = 9;

/// The height of the zoom navigator under the plot.
/// The share of the value range left free over the highest value.
const HEADROOM: f64 = 0.08;
/// How a chart moves to new values: its lines morph to them.
fn update_motion() -> Motion {
    Motion::ease(0.22)
}
const NAV_H: f32 = 32.0;

/// Where the samples in view sit across the plot.
#[derive(Clone, Copy, Debug)]
struct XMap {
    from: usize,
    to: usize,
    /// Each sample in the middle of a band of its own (for bars), not on the edges.
    bands: bool,
    rtl: bool,
}

impl XMap {
    /// How far across from the start edge sample `i` is, `0` to `1`; `i` may be between two.
    fn frac(self, i: f64) -> f32 {
        let (a, b) = (self.from as f64, self.to as f64);
        let f = if self.bands {
            (i - a + 0.5) / (b - a + 1.0)
        } else if b > a {
            (i - a) / (b - a)
        } else {
            0.5
        };
        f as f32
    }

    /// The x of sample `i` in the view, mirrored right to left.
    fn x(self, i: usize) -> f32 {
        self.x_at(i as f64)
    }

    /// The x in the view of a place `i` samples in, which may be between two.
    fn x_at(self, i: f64) -> f32 {
        let f = self.frac(i);
        VIEW_W * if self.rtl { 1.0 - f } else { f }
    }

    /// The sample under the point `f` of the way across from the start edge.
    fn index_at(self, f: f32) -> usize {
        let f = f64::from(f.clamp(0.0, 1.0));
        let (a, b) = (self.from as f64, self.to as f64);
        let i = if self.bands {
            a + (f * (b - a + 1.0)).floor()
        } else {
            a + (f * (b - a)).round()
        };
        (i.max(0.0) as usize).clamp(self.from, self.to)
    }

    /// How many samples are in view.
    fn len(self) -> usize {
        self.to - self.from + 1
    }

    /// The share of the width between two neighbouring samples.
    fn step(self) -> f32 {
        if self.bands {
            1.0 / self.len() as f32
        } else {
            1.0 / (self.len().max(2) - 1) as f32
        }
    }
}

/// A value axis: its round ticks, the first at the bottom of the plot, and the value at its top,
/// the last tick or a little over the highest value.
#[derive(Clone, Debug)]
struct Scale {
    ticks: Vec<f64>,
    top: f64,
}

impl Scale {
    fn lo(&self) -> f64 {
        self.ticks[0]
    }

    fn hi(&self) -> f64 {
        self.top
    }

    /// The y of `v` in a plot whose values run `pad` down to `pad + inner`.
    fn y(&self, v: f64, pad: f32, inner: f32) -> f32 {
        let norm = ((v - self.lo()) / (self.hi() - self.lo())).clamp(0.0, 1.0) as f32;
        pad + (1.0 - norm) * inner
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

/// The smallest of 1, 2, 2.5 and 5 times a power of ten that is at least `raw`.
fn nice_step(raw: f64) -> f64 {
    let raw = raw.max(1e-12);
    let mag = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * mag)
        .find(|s| *s >= raw * 0.999)
        .unwrap_or(10.0 * mag)
}

/// Round values, `count` or a few more steps apart, that cover `lo..=hi`: the value axis of a
/// chart. The first is at or under `lo` and the last at or over `hi`.
pub(crate) fn nice_ticks(lo: f64, hi: f64, count: usize) -> Vec<f64> {
    let span = (hi - lo).abs().max(1e-9);
    let step = nice_step(span / count.max(1) as f64);
    let first = (lo / step).floor();
    let last = (hi / step).ceil().max(first + 1.0);
    (0..=(last - first) as usize)
        .map(|i| (first + i as f64) * step)
        .collect()
}

/// Exactly `steps + 1` round values, one round step apart, that cover `lo..=hi`: a second value
/// axis whose ticks fall on the first one's gridlines.
fn aligned_ticks(lo: f64, hi: f64, steps: usize) -> Vec<f64> {
    let steps = steps.max(1);
    let mut raw = (hi - lo).abs().max(1e-9) / steps as f64;
    loop {
        let step = nice_step(raw);
        let first = (lo / step).floor() * step;
        if first + step * steps as f64 >= hi - step * 1e-9 {
            return (0..=steps).map(|i| first + i as f64 * step).collect();
        }
        // Past `nice_step`'s tolerance, so the next try is the next round step.
        raw = step * 1.01;
    }
}

/// The runs of the samples in `range` that `ok` says yes to: the pieces a line with gaps is
/// drawn in.
fn runs(range: Range<usize>, ok: impl Fn(usize) -> bool) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    let end = range.end;
    for i in range.start..=end {
        match (start, i < end && ok(i)) {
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

/// A stretch of samples a long series is drawn from: where its middle is, in samples, and its
/// smallest, largest and mean value.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bucket {
    at: f64,
    lo: f64,
    hi: f64,
    mean: f64,
}

/// Which value of a [`Bucket`] a path goes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Lo,
    Mean,
    Hi,
}

impl Bucket {
    fn pick(self, pick: Pick) -> f64 {
        match pick {
            Pick::Lo => self.lo,
            Pick::Mean => self.mean,
            Pick::Hi => self.hi,
        }
    }
}

/// How many samples a bucket of `n` holds so there are about `target` of them, and where the
/// first one starts: on a time axis a bucket is a round time (an hour, six hours, a day) that
/// starts on such a time, so a day's cycle never beats against the buckets.
fn bucket_plan(n: usize, target: usize, time: Option<TimeAxis>) -> (usize, usize) {
    let per = n.div_ceil(target.max(1)).max(1);
    let Some(axis) = time else {
        return (per, 0);
    };
    let secs = per as i64 * axis.step;
    let round = TIME_STEPS
        .into_iter()
        .find(|s| *s >= secs)
        .unwrap_or_else(|| (secs + 86_399) / 86_400 * 86_400);
    if round % axis.step != 0 || axis.start % axis.step != 0 {
        return (per, 0);
    }
    let per = (round / axis.step) as usize;
    (
        per,
        (axis.start / axis.step).rem_euclid(per as i64) as usize,
    )
}

/// `run` cut into buckets of `per` samples, in order, each starting where the sample's index
/// plus `phase` is a whole number of buckets (the ones at the run's ends may be shorter). A
/// long line is drawn through their means over the band between their extremes, so every peak
/// and every dip is still drawn and the paths stay as small as the plot is wide.
fn buckets(run: Range<usize>, per: usize, phase: usize, v: impl Fn(usize) -> f64) -> Vec<Bucket> {
    let per = per.max(1);
    let mut out = Vec::with_capacity(run.len() / per + 2);
    let mut s = run.start;
    while s < run.end {
        let e = (((s + phase) / per + 1) * per - phase).min(run.end);
        let (mut lo, mut hi, mut sum) = (f64::INFINITY, f64::NEG_INFINITY, 0.0);
        for i in s..e {
            let x = v(i);
            lo = lo.min(x);
            hi = hi.max(x);
            sum += x;
        }
        out.push(Bucket {
            at: (s + e - 1) as f64 / 2.0,
            lo,
            hi,
            mean: sum / (e - s) as f64,
        });
        s = e;
    }
    out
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

/// The calendar day `days` after 1970-01-01.
fn civil(days: i64) -> Date {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    Date::new(year, month, day)
}

/// `secs` as the time of day, `HH:MM`.
fn clock(secs: i64) -> String {
    let s = secs.rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// The round tick steps of a time axis under a month, in seconds: a minute to two weeks.
const TIME_STEPS: [i64; 14] = [
    60, 300, 600, 900, 1800, 3600, 7200, 10_800, 21_600, 43_200, 86_400, 172_800, 604_800,
    1_209_600,
];

/// The days from 1970-01-01 to the first of `month` (1 to 12) of `year`.
fn month_start(year: i64, month: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The round times from `a` to `b` seconds a time axis ticks at, at most `most` of them, and
/// the step between them: minutes to two weeks apart, or the first of every one, two, three,
/// six or twelve months (a step of 28 days or more, then).
fn time_ticks(a: i64, b: i64, most: usize) -> (i64, Vec<i64>) {
    let span = (b - a).max(1);
    let most = most.max(1) as i64;
    let mut out = Vec::new();
    if let Some(step) = TIME_STEPS.into_iter().find(|s| span / s < most) {
        let mut t = a.div_euclid(step) * step;
        if t < a {
            t += step;
        }
        while t <= b {
            out.push(t);
            t += step;
        }
        return (step, out);
    }
    let first = civil(a.div_euclid(86_400));
    let months = span / (30 * 86_400);
    let every = [1, 2, 3, 6, 12]
        .into_iter()
        .find(|m| months / m < most)
        .unwrap_or_else(|| (months / most / 12 + 1) * 12);
    let mut m = i64::from(first.year) * 12 + i64::from(first.month) - 1;
    m = m.div_euclid(every) * every;
    loop {
        let t = month_start(m.div_euclid(12), m.rem_euclid(12) + 1) * 86_400;
        if t > b {
            break;
        }
        if t >= a {
            out.push(t);
        }
        m += every;
    }
    (every * 28 * 86_400, out)
}

/// Every how many samples a category axis writes a label: a round number that leaves at most
/// `most` labels in `n`.
fn label_every(n: usize, most: usize) -> usize {
    let raw = n.div_ceil(most.max(1)).max(1);
    if let Some(e) = [1, 2, 3, 4, 6, 12, 24].into_iter().find(|e| *e >= raw) {
        return e;
    }
    nice_step(raw as f64).ceil() as usize
}

/// A tick on the x axis: how far across, its words, and whether it starts a day.
struct XTick {
    at: f32,
    words: String,
    strong: bool,
}

/// What the x axis says: its ticks, and how it writes a sample.
enum XWords<'a> {
    None,
    Labels(&'a [String]),
    Time(TimeAxis),
}

impl XWords<'_> {
    /// How sample `i` is written under the crosshair and atop the readout, when the visible
    /// samples run `from..=to`.
    fn of(&self, cx: &Cx, theme: &DataTheme, i: usize, from: usize, to: usize) -> Option<String> {
        match self {
            XWords::None => None,
            XWords::Labels(l) => l.get(i).cloned(),
            XWords::Time(axis) => {
                let secs = axis.at(i);
                let date = theme.format_date(cx, civil(secs.div_euclid(86_400)));
                Some(if axis.step >= 86_400 {
                    date
                } else if axis.at(to) - axis.at(from) >= 86_400 {
                    format!("{date} {}", clock(secs))
                } else {
                    clock(secs)
                })
            }
        }
    }

    /// The ticks of the samples in view.
    fn ticks(&self, cx: &Cx, theme: &DataTheme, xm: XMap) -> Vec<XTick> {
        match self {
            XWords::None => Vec::new(),
            XWords::Labels(l) => {
                let every = label_every(xm.len(), X_TICKS);
                (xm.from..=xm.to.min(l.len().saturating_sub(1)))
                    .filter(|i| i % every == 0 && *i < l.len())
                    .map(|i| XTick {
                        at: xm.frac(i as f64),
                        words: l[i].clone(),
                        strong: false,
                    })
                    .collect()
            }
            XWords::Time(axis) => {
                let (a, b) = (axis.at(xm.from), axis.at(xm.to));
                let (step, times) = time_ticks(a, b, X_TICKS);
                times
                    .into_iter()
                    .map(|secs| {
                        let midnight = secs.rem_euclid(86_400) == 0;
                        let words = if step >= 86_400 || midnight {
                            theme.format_date(cx, civil(secs.div_euclid(86_400)))
                        } else {
                            clock(secs)
                        };
                        let i = (secs - axis.start) as f64 / axis.step as f64;
                        XTick {
                            at: xm.frac(i),
                            words,
                            strong: midnight && step < 86_400,
                        }
                    })
                    .collect()
            }
        }
    }
}

/// `child`, an anchor of no width, at `f` of the way across a box `h` tall from its start edge.
fn at_frac<S: 'static>(f: f32, h: f32, child: El<S>) -> El<S> {
    let f = f.clamp(0.0, 1.0);
    row()
        .absolute()
        .left(0.0)
        .right(0.0)
        .top(0.0)
        .h(h)
        .child(el().w(0.0).grow(f))
        .child(child)
        .child(el().w(0.0).grow(1.0 - f))
}

/// `band` across from `a` to `b` of the way over a box `h` tall from its start edge.
fn over_frac<S: 'static>(a: f32, b: f32, h: f32, band: El<S>) -> El<S> {
    let (a, b) = (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
    row()
        .absolute()
        .left(0.0)
        .right(0.0)
        .top(0.0)
        .h(h)
        .child(el().w(0.0).grow(a))
        .child(band.w(0.0).grow((b - a).max(0.0)))
        .child(el().w(0.0).grow(1.0 - b))
}

/// A [`LineChart`]'s zoom: the window, where it is in the state, and the navigator's name.
type ZoomBinding<S> = (ChartZoom, fn(&mut S) -> &mut ChartZoom, String);

/// Interactive multi-series line chart that fills the width it is given.
///
/// - **Axes.** A value axis of round ticks in tabular figures on dashed hairline gridlines and
///   a solid zero line, with room over the highest value and the series' units named once
///   above it, and a second one at the end side for the series on [`LineSeries::end_axis`],
///   its ticks on the same gridlines. The x axis writes category labels
///   ([`LineChart::x_labels`]) or round times ([`LineChart::time_axis`]), thinned to about
///   nine across.
/// - **Series.** Each is a 2 px line (straight, a smooth monotone curve, or smooth steps with
///   slanted walls, dashed for a forecast) with an optional area as strong as the line is
///   high, a band between two bounds, or bars from the zero line; a value that is not a number
///   leaves a gap. Reference levels, shaded spans and marks of a series' extremes and mean
///   annotate it, and each series writes its values in its own format.
/// - **Hover.** The pointer moves a crosshair that glides from sample to sample, rings every
///   series' value on it, writes its x label in a badge under the plot and the values in the
///   legend, whose figures roll to each one in a slot as wide as its widest value, so the
///   legend never moves. [`LineChart::tooltip`] adds a readout card beside the crosshair,
///   which keeps to the side with room. Idle, the legend shows each series' latest value,
///   marked by a dot at the end of its line. A bar series lights the hovered sample's bar.
/// - **Legend.** With [`LineChart::on_toggle`] each entry hides and shows its series, and the
///   value axes rescale to what is left; with [`LineChart::on_emphasis`] the pointer on an
///   entry, or the focus, lights its series and fades the others.
/// - **Zoom.** Bound to a [`ChartZoom`] ([`LineChart::zoom`]), a drag across the plot brushes a
///   stretch and shows it, and a navigator under the plot moves and resizes the window.
/// - **Size.** Past 1,200 samples in view a line is drawn through the means of 500 buckets over
///   the band of their extremes, and the pointer columns are capped, so a year of hourly values
///   stays light and every peak still shows.
/// - **States.** Loading, an error (with [`LineChart::on_retry`]) and empty take the chart's
///   place at its height, so the card does not move when the data lands.
/// - **Motion.** A line created after the first frame (on a page the app opens) draws itself in
///   over 240 ms; new values morph the lines to them over 220 ms. Under reduced motion a line is
///   there whole at once. In a right-to-left window the x axis runs from the right.
pub struct LineChart<S = ()> {
    key: Key,
    label: String,
    series: Vec<LineSeries>,
    x_labels: Vec<String>,
    time: Option<TimeAxis>,
    references: Vec<LineReference>,
    spans: Vec<LineSpan>,
    height: Option<f32>,
    stroke_width: f32,
    smooth: bool,
    stepped: bool,
    bands: bool,
    tooltip: bool,
    active: Option<usize>,
    emphasis: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    on_select: Option<Handler<S, usize>>,
    on_emphasis: Option<Handler<S, Option<usize>>>,
    zoom: Option<ZoomBinding<S>>,
    pub(crate) base: ChartBase<S>,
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
            time: None,
            references: Vec::new(),
            spans: Vec::new(),
            height: None,
            stroke_width: 2.0,
            smooth: true,
            stepped: false,
            bands: false,
            tooltip: false,
            active: None,
            emphasis: None,
            on_hover: None,
            on_select: None,
            on_emphasis: None,
            zoom: None,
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

    /// Makes the x axis time, in place of category labels: round ticks, and the time of the
    /// hovered sample under the crosshair and atop the readout.
    pub fn time_axis(mut self, axis: TimeAxis) -> Self {
        self.time = Some(axis);
        self
    }

    /// Draws a dashed level across the plot at `value` on the first value axis, with `label`
    /// at its end. The axis reaches it.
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

    /// Puts each sample in the middle of a band of its own, not the first and the last on the
    /// plot's edges: the x axis of bars by category (default `false`).
    pub fn bands(mut self, on: bool) -> Self {
        self.bands = on;
        self
    }

    /// Shows a readout card beside the crosshair while a sample is hovered: the sample's x
    /// label, then each shown series' value and unit. Off by default, when the legend is the
    /// readout: it writes the hovered sample's values and a badge under the plot its x label.
    pub fn tooltip(mut self, on: bool) -> Self {
        self.tooltip = on;
        self
    }

    /// Sets the hovered sample: the crosshair, the rings, the readout and the legend's values
    /// follow it.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Lights the series at this position: the others fade.
    pub fn emphasis(mut self, series: Option<usize>) -> Self {
        self.emphasis = series;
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

    /// Called with `Some(series)` when the pointer comes onto a legend entry and `None` when it
    /// leaves the legend: the series to light with [`LineChart::emphasis`].
    pub fn on_emphasis(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_emphasis = Some(Rc::new(f));
        self
    }

    /// Binds the window of samples shown to `model`, which `get` reaches in the state: a drag
    /// across the plot brushes a stretch and shows it, a double click shows everything, and a
    /// navigator under the plot (a slider tools hear as `label`) moves and resizes the window.
    /// The value axes fit the samples in view.
    pub fn zoom(
        mut self,
        model: &ChartZoom,
        get: fn(&mut S) -> &mut ChartZoom,
        label: impl Into<String>,
    ) -> Self {
        self.zoom = Some((*model, get, label.into()));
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
        let (from, to) = match &self.zoom {
            Some((z, ..)) => z.span(max_len),
            None => (0, max_len.saturating_sub(1)),
        };
        let xm = XMap {
            from,
            to,
            bands: self.bands,
            rtl: cx.direction() == Some(Direction::Rtl),
        };
        let active_idx = self.active.filter(|&i| i >= from && i <= to && i < max_len);
        let shown: Vec<bool> = (0..n_series).map(|i| !self.base.is_hidden(i)).collect();
        let emphasis = self.emphasis.filter(|&e| e < n_series && shown[e]);
        let faded = |si: usize| emphasis.is_some_and(|e| e != si);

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
        let mut legend = self
            .base
            .legend(format!("{key}:legend"), entries)
            .active(emphasis);
        if let Some(f) = &self.on_emphasis {
            let f = Rc::clone(f);
            legend = legend.on_hover(move |s, a, i| f(s, a, i));
        }
        let legend = legend.build(cx);

        // Each unit of the shown series on an axis once, above that axis.
        let units_of = |end: bool| {
            let mut units: Vec<&str> = Vec::new();
            for (ser, _) in self
                .series
                .iter()
                .zip(&shown)
                .filter(|(s, on)| **on && s.end_axis == end)
            {
                if let Some(u) = ser.unit.as_deref()
                    && !units.contains(&u)
                {
                    units.push(u);
                }
            }
            units.join(" · ")
        };
        let (start_units, end_units) = (units_of(false), units_of(true));
        let x_words = if let Some(axis) = self.time {
            XWords::Time(axis)
        } else if self.x_labels.is_empty() {
            XWords::None
        } else {
            XWords::Labels(&self.x_labels)
        };
        let x_ticks = x_words.ticks(cx, &theme, xm);
        let hover_words = active_idx.and_then(|i| x_words.of(cx, &theme, i, from, to));
        let zoom_words = self.zoom.as_ref().map(|_| {
            let w = |i| x_words.of(cx, &theme, i, 0, max_len.saturating_sub(1));
            match (w(from), w(to)) {
                (Some(a), Some(b)) => format!("{a} – {b}"),
                _ => format!("{} – {}", from + 1, to + 1),
            }
        });

        let time = self.time;
        let LineChart {
            key: el_key,
            label,
            series,
            references,
            spans,
            stroke_width,
            smooth,
            stepped,
            tooltip,
            on_hover,
            on_select,
            zoom,
            base,
            ..
        } = self;

        // A state stands in for the legend, the units, the plot, the x axis and the navigator
        // at their height, so the card does not move when the data lands.
        let gap = t.spacing.s2;
        let tick = theme.tick_size(t);
        let units_h = (tick * 1.4).ceil();
        let x_h = scaled(t, 20.0);
        let state_h = h
            + ButtonSize::XSmall.resolved_height(t)
            + gap
            + if start_units.is_empty() && end_units.is_empty() {
                0.0
            } else {
                units_h + gap
            }
            + if matches!(x_words, XWords::None) {
                0.0
            } else {
                x_h + gap
            }
            + if zoom.is_some() { NAV_H + gap } else { 0.0 };
        let strip_label = label.clone();
        base.frame(
            cx,
            el_key,
            label,
            Role::Image,
            no_data,
            state_h,
            move || {
                let c = &t.colors;
                let pad_y = 6.0f32;
                let inner_h = (h - pad_y * 2.0).max(1.0);
                let view = Rect::new(0.0, 0.0, VIEW_W, h);
                let window =
                    |v: &[f64]| -> Range<usize> { from.min(v.len())..(to + 1).min(v.len()) };

                // Each axis reaches the shown values in view, zero under bars, and the first one
                // the reference levels.
                // The second axis takes the first one's steps and its headroom, as a share of them.
                let scale_of = |end: bool, steps: Option<(usize, f64)>| -> Option<Scale> {
                    let on: Vec<&LineSeries> = series
                        .iter()
                        .zip(&shown)
                        .filter(|(s, on)| **on && s.end_axis == end)
                        .map(|(s, _)| s)
                        .collect();
                    if end && on.is_empty() {
                        return None;
                    }
                    let mut levels: Vec<f64> = Vec::new();
                    if !end {
                        levels.extend(references.iter().map(|r| r.value));
                    }
                    if on.iter().any(|s| s.bars) {
                        levels.push(0.0);
                    }
                    let (lo, hi) = shown_bounds(
                        on.iter()
                            .flat_map(|s| {
                                std::iter::once(&s.values[window(&s.values)])
                                    .chain(s.lower.as_deref().map(|l| &l[window(l)]))
                            })
                            .chain(std::iter::once(levels.as_slice())),
                    );
                    Some(match steps {
                        Some((k, room)) => {
                            let ticks = aligned_ticks(lo, hi, k);
                            let (first, last) = (ticks[0], ticks[ticks.len() - 1]);
                            Scale {
                                ticks,
                                top: first + (last - first) * room,
                            }
                        }
                        None => {
                            let ticks = nice_ticks(lo, hi, 4);
                            // Room over the highest value, so a peak never touches the top.
                            let top = ticks[ticks.len() - 1].max(hi + (hi - lo) * HEADROOM);
                            Scale { ticks, top }
                        }
                    })
                };
                let start_scale = scale_of(false, None).expect("the first axis always has a scale");
                let room = (start_scale.top - start_scale.lo())
                    / (start_scale.ticks[start_scale.ticks.len() - 1] - start_scale.lo());
                let end_scale = scale_of(true, Some((start_scale.ticks.len() - 1, room)));
                let scale = |end: bool| -> &Scale {
                    match (&end_scale, end) {
                        (Some(s), true) => s,
                        _ => &start_scale,
                    }
                };

                // A value axis: round ticks in tabular figures against the plot, as wide as its
                // longest tick or the units above it.
                let axis_of = |sc: &Scale, units: &str, format: Option<&ValueFormat>, end: bool| {
                    // A series' places are for its values; a tick writes as many as it needs.
                    let format = format.map(|f| match f {
                        ValueFormat::Number(most) => ValueFormat::Number(
                            (0..*most)
                                .find(|&p| {
                                    let k = 10f64.powi(p as i32);
                                    sc.ticks
                                        .iter()
                                        .all(|v| ((v * k).round() - v * k).abs() < 1e-6)
                                })
                                .unwrap_or(*most),
                        ),
                        f => f.clone(),
                    });
                    let words: Vec<String> = sc
                        .ticks
                        .iter()
                        .map(|&v| match &format {
                            Some(f) => f.format(cx, v),
                            None => theme.format_value(cx, v),
                        })
                        .collect();
                    let w = words
                        .iter()
                        .map(|w| w.chars().count())
                        .chain(std::iter::once(units.chars().count()))
                        .max()
                        .unwrap_or(1) as f32
                        * tick
                        * 0.62
                        + 2.0;
                    let tick_h = (tick * 1.4).ceil();
                    let mut axis = el().w(w).h(h).shrink(0.0).a11y_hidden(true);
                    for (v, words) in sc.ticks.iter().zip(words) {
                        axis = axis.child(
                            text(words)
                                .absolute()
                                .start(0.0)
                                .top(sc.y(*v, pad_y, inner_h) - tick_h * 0.5)
                                .w(w)
                                .text_align(if end {
                                    TextAlign::Start
                                } else {
                                    TextAlign::End
                                })
                                .family(weft::Family::Mono)
                                .font_size(tick)
                                .color(theme.tick_color(t))
                                .wrap(false),
                        );
                    }
                    (axis, w)
                };
                let start_format = series
                    .iter()
                    .zip(&shown)
                    .find(|(s, on)| **on && !s.end_axis)
                    .and_then(|(s, _)| s.format.as_ref());
                let end_format = series
                    .iter()
                    .zip(&shown)
                    .find(|(s, on)| **on && s.end_axis)
                    .and_then(|(s, _)| s.format.as_ref());
                let (start_axis, start_w) =
                    axis_of(&start_scale, &start_units, start_format, false);
                let end_axis = end_scale
                    .as_ref()
                    .map(|sc| axis_of(sc, &end_units, end_format, true));

                let mut plot = el().key(format!("{key}:plot")).w(0.0).grow(1.0).h(h);
                if theme.grid.horizontal() {
                    // Dashed hairlines on the ticks, and a solid line at zero, or at the lowest
                    // tick when zero is out of view.
                    let ticks = &start_scale.ticks;
                    let solid = ticks.iter().position(|v| *v == 0.0).unwrap_or(0);
                    let mut dashed = Path::new();
                    for (i, v) in ticks.iter().enumerate() {
                        if i != solid {
                            let y = start_scale.y(*v, pad_y, inner_h).round() + 0.5;
                            dashed.move_to(Point::new(0.0, y));
                            dashed.line_to(Point::new(VIEW_W, y));
                        }
                    }
                    if !dashed.is_empty() {
                        plot = plot.child(
                            path(dashed)
                                .key(format!("{key}:grid"))
                                .view_box_stretched(view)
                                .absolute()
                                .left(0.0)
                                .top(0.0)
                                .w_full()
                                .h(h)
                                .path_stroke(theme.grid_color(t), 1.0)
                                .stroke_dash([3.0, 3.0]),
                        );
                    }
                    plot = plot.child(
                        el().key(format!("{key}:zero"))
                            .absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(start_scale.y(ticks[solid], pad_y, inner_h).round())
                            .h(1.0)
                            .fill(theme.axis_color(t))
                            .animate(update_motion()),
                    );
                }
                if theme.grid.vertical() {
                    for tk in &x_ticks {
                        plot = plot.child(at_frac(
                            tk.at,
                            h,
                            el().w(0.0).h(h).child(
                                el().absolute()
                                    .left(-0.5)
                                    .top(pad_y)
                                    .size(1.0, inner_h)
                                    .fill(theme.grid_color(t)),
                            ),
                        ));
                    }
                }

                // Shaded spans, behind everything drawn from the data.
                if max_len >= 2 {
                    for (i, sp) in spans.iter().enumerate() {
                        let (a, b) = (sp.from.max(from), sp.to.min(to));
                        if b <= a {
                            continue;
                        }
                        let color = sp.color.unwrap_or(c.accent);
                        let (fa, fb) = if xm.bands {
                            (xm.frac(a as f64 - 0.5), xm.frac(b as f64 + 0.5))
                        } else {
                            (xm.frac(a as f64), xm.frac(b as f64))
                        };
                        plot = plot.child(
                            over_frac(
                                fa,
                                fb,
                                h,
                                col()
                                    .key(format!("{key}:span:{i}"))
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
                            .a11y_hidden(true),
                        );
                    }
                }

                let decimated = xm.len() > DECIMATE_AT;
                let (per, phase) = bucket_plan(xm.len(), BUCKETS, time);
                let curve = if stepped && !decimated {
                    Curve::Stepped
                } else if smooth && !decimated {
                    Curve::Smooth
                } else {
                    Curve::Straight
                };
                let baseline = pad_y + inner_h;
                // Keyed by the curve, so a new curve draws itself in again; a faded series fades
                // to it and back.
                let layer = |p: Path, part: &str, si: usize| {
                    let mut e = path(p)
                        .key(format!("{key}:{part}:{si}:{curve:?}"))
                        .view_box_stretched(view)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .w_full()
                        .h(h)
                        .opacity(if faded(si) { FADED } else { 1.0 })
                        // New values morph the shape to them.
                        .animate(update_motion());
                    if curve == Curve::Stepped {
                        e = e.path_round_corners(STEP_CORNER);
                    }
                    e
                };
                // The points of a run of `vals` on `sc`, in the order they lie across the view: each
                // sample, or past `DECIMATE_AT` the `pick` of each bucket.
                let points = |vals: &dyn Fn(usize) -> f64, run: &Range<usize>, sc: &Scale, pick| {
                    let mut pts: Vec<Point> = if decimated {
                        buckets(run.clone(), per, phase, vals)
                            .into_iter()
                            .map(|b| Point::new(xm.x_at(b.at), sc.y(b.pick(pick), pad_y, inner_h)))
                            .collect()
                    } else {
                        run.clone()
                            .map(|i| Point::new(xm.x(i), sc.y(vals(i), pad_y, inner_h)))
                            .collect()
                    };
                    if xm.rtl {
                        pts.reverse();
                    }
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
                    let sc = scale(ser.end_axis);
                    let color = colors[si];
                    if let Some(idx) = active_idx.filter(|&i| !ser.bars && ser.present(i)) {
                        // A band rings both of its bounds.
                        for (nth, v) in [ser.at(idx), ser.lower_at(idx)]
                            .into_iter()
                            .flatten()
                            .enumerate()
                        {
                            rings.push((si, nth, sc.y(v, pad_y, inner_h), color));
                        }
                    }
                    let pieces = runs(window(&ser.values), |i| ser.present(i));

                    if ser.bars {
                        // A bar per sample from the zero line, held inside the plot at its ends.
                        let half = VIEW_W * xm.step() * 0.32;
                        let zero = sc.y(0.0, pad_y, inner_h);
                        let (mut up, mut down, mut lit) = (Path::new(), Path::new(), Path::new());
                        for i in pieces.iter().flat_map(Clone::clone) {
                            let v = ser.values[i];
                            let x = xm.x(i);
                            let (x0, x1) = ((x - half).max(0.0), (x + half).min(VIEW_W));
                            let y = sc.y(v, pad_y, inner_h);
                            let (top, bottom) = (y.min(zero), y.max(zero) + 0.5);
                            // The hovered sample's bar is drawn apart, lit.
                            let into = if active_idx == Some(i) {
                                &mut lit
                            } else if v < 0.0 {
                                &mut down
                            } else {
                                &mut up
                            };
                            into.move_to(Point::new(x0, top));
                            into.line_to(Point::new(x1, top));
                            into.line_to(Point::new(x1, bottom));
                            into.line_to(Point::new(x0, bottom));
                            into.close();
                        }
                        let alpha = match (active_idx.is_some(), t.scheme.is_dark()) {
                            (false, true) => 0.62,
                            (false, false) => 0.55,
                            (true, _) => 0.38,
                        };
                        let lit_fill = match active_idx.map(|i| ser.values[i]) {
                            Some(v) if v < 0.0 => ser.negative.unwrap_or(color),
                            _ => color,
                        };
                        for (p, part, fill) in [
                            (up, "bars", color.with_alpha(alpha)),
                            (
                                down,
                                "bars-neg",
                                ser.negative.unwrap_or(color).with_alpha(alpha),
                            ),
                            (lit, "bars-lit", lit_fill.with_alpha(0.9)),
                        ] {
                            if !p.is_empty() {
                                plot = plot.child(
                                    layer(p, part, si)
                                        .path_fill(fill)
                                        .enter(mark_in(t, si, 0.0, 0.0)),
                                );
                            }
                        }
                        continue;
                    }

                    if let Some(lower) = &ser.lower {
                        // A band: the upper bound across, then the lower one back.
                        let mut band = Path::new();
                        for run in &pieces {
                            let top = points(&|i| ser.values[i], run, sc, Pick::Hi);
                            let mut under = points(&|i| lower[i], run, sc, Pick::Lo);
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
                    // A decimated line ends on its last bucket's mean, not on the last value.
                    if ser.present(last) && last == to && !decimated {
                        ends.push((
                            si,
                            xm.frac(last as f64),
                            sc.y(ser.values[last], pad_y, inner_h),
                            color,
                        ));
                    }
                    let (mut line, mut area, mut spread) = (Path::new(), Path::new(), Path::new());
                    for run in &pieces {
                        let pts = points(&|i| ser.values[i], run, sc, Pick::Mean);
                        if decimated && pts.len() > 1 {
                            // The band between the buckets' extremes, under their means.
                            let top = points(&|i| ser.values[i], run, sc, Pick::Hi);
                            let mut under = points(&|i| ser.values[i], run, sc, Pick::Lo);
                            under.reverse();
                            spread.move_to(top[0]);
                            append_curve(&mut spread, &top, curve);
                            spread.line_to(under[0]);
                            append_curve(&mut spread, &under, curve);
                            spread.close();
                        }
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
                    if !spread.is_empty() {
                        plot = plot.child(
                            layer(spread, "spread", si)
                                .path_fill(color.with_alpha(if t.scheme.is_dark() {
                                    0.20
                                } else {
                                    0.14
                                }))
                                .enter(mark_in(t, si, 0.0, 0.0)),
                        );
                    }
                    // The fill is as strong as the line is high in the plot.
                    let peak = line
                        .segments()
                        .iter()
                        .filter_map(|seg| match *seg {
                            Seg::Move(p) | Seg::Line(p) | Seg::Cubic(_, _, p) => Some(p.y),
                            _ => None,
                        })
                        .fold(baseline, f32::min);
                    let (top, bottom) = theme.area_of(color, (baseline - peak) / inner_h);
                    // A decimated series shows its spread in place of an area.
                    if ser.area && !decimated && !top.is_transparent() && !area.is_empty() {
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
                    let y = start_scale.y(r.value, pad_y, inner_h);
                    let mut level = Path::new();
                    level.move_to(Point::new(0.0, y));
                    level.line_to(Point::new(VIEW_W, y));
                    plot = plot.child(
                        path(level)
                            .key(format!("{key}:ref:{i}"))
                            .view_box_stretched(view)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .w_full()
                            .h(h)
                            .path_stroke(theme.axis_color(t), 1.0)
                            .stroke_dash([4.0, 3.0]),
                    );
                    plot = plot.child(level_tag(
                        format!("{key}:ref-label:{i}"),
                        Tag::new(r.label.clone()).size(TagSize::XSmall).build(cx),
                        y,
                    ));
                }

                // The marks of each series in view: its mean as a dashed level in its colour, its
                // extremes as a dot with a tag over (the largest) or under (the smallest) it.
                for (si, ser) in series.iter().enumerate() {
                    if !shown[si] || ser.bars {
                        continue;
                    }
                    let sc = scale(ser.end_axis);
                    let opacity = if faded(si) { FADED } else { 1.0 };
                    for (mi, (mark, words)) in ser.marks.iter().enumerate() {
                        let Some((at, v)) = ser.mark_value(*mark, window(&ser.values)) else {
                            continue;
                        };
                        let unit = ser.unit.as_deref().unwrap_or("");
                        let tag_words = format!("{words} {} {unit}", ser.write(cx, &theme, v));
                        let tag = Tag::new(tag_words.trim_end().to_string())
                            .size(TagSize::XSmall)
                            .build(cx);
                        let y = sc.y(v, pad_y, inner_h);
                        let mark_key = format!("{key}:mark:{si}:{mi}");
                        match at {
                            None => {
                                let mut level = Path::new();
                                level.move_to(Point::new(0.0, y));
                                level.line_to(Point::new(VIEW_W, y));
                                plot = plot
                                    .child(
                                        path(level)
                                            .key(format!("{mark_key}:level"))
                                            .view_box_stretched(view)
                                            .absolute()
                                            .left(0.0)
                                            .top(0.0)
                                            .w_full()
                                            .h(h)
                                            .path_stroke(colors[si].with_alpha(0.8), 1.0)
                                            .stroke_dash([5.0, 4.0])
                                            .opacity(opacity)
                                            .animate(quick(t)),
                                    )
                                    .child(level_tag(mark_key, tag, y).opacity(opacity));
                            }
                            Some(i) => {
                                let r = 3.5f32;
                                let tag_h = TagSize::XSmall.height();
                                let above = *mark == SeriesMark::Max;
                                let tag_top = if above {
                                    y - r - tag_h - 3.0
                                } else {
                                    y + r + 3.0
                                };
                                let tag_top = tag_top.clamp(0.0, h - tag_h);
                                let f = xm.frac(i as f64);
                                let slot = 160.0f32;
                                let anchor = el()
                                    .key(mark_key)
                                    .w(0.0)
                                    .h(h)
                                    .a11y_hidden(true)
                                    .opacity(opacity)
                                    .animate(quick(t))
                                    .child(
                                        el().absolute()
                                            .left(-r)
                                            .top(y - r)
                                            .size(r * 2.0, r * 2.0)
                                            .radius(r)
                                            .fill(colors[si])
                                            .border(1.5, c.raised),
                                    )
                                    .child(slot_at(
                                        f,
                                        0.12,
                                        -r,
                                        row().absolute().top(tag_top).w(slot).child(tag),
                                        slot,
                                    ));
                                plot = plot.child(at_frac(f, h, anchor));
                            }
                        }
                    }
                }

                // The brush: the stretch being dragged across, shaded.
                if let Some((a, b)) = zoom.as_ref().and_then(|(z, ..)| z.brush()) {
                    let (a, b) = (a.max(from), b.min(to));
                    plot = plot.child(over_frac(
                        xm.frac(a as f64),
                        xm.frac(b as f64),
                        h,
                        el().key(format!("{key}:brush"))
                            .h_full()
                            .fill(c.accent.with_alpha(0.10))
                            .border(1.0, c.accent.with_alpha(0.45))
                            .a11y_hidden(true),
                    ));
                }

                match active_idx {
                    // The crosshair: an anchor at the sample's x, which glides to the next one.
                    Some(idx) if max_len >= 2 => {
                        let r = 3.5f32;
                        let f = xm.frac(idx as f64);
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
                                    .fill(theme.axis_color(t)),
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
                                    .border(1.5, color)
                                    .opacity(if faded(si) { FADED } else { 1.0 })
                                    .animate(slip_spring()),
                            );
                        }
                        plot = plot.child(at_frac(f, h, anchor));
                        if tooltip {
                            let rows = readout(
                                cx,
                                &theme,
                                &key,
                                &series,
                                &colors,
                                &shown,
                                emphasis,
                                idx,
                                hover_words.clone(),
                            );
                            // The card keeps to the side of the crosshair with room in the plot.
                            let side = if f > 0.55 { Side::Start } else { Side::End };
                            plot = plot.child(overlay_surface(
                                t,
                                overlay()
                                    .key(format!("{key}:tip"))
                                    .anchor(format!("{key}:xhair"))
                                    .placement(Placement {
                                        side,
                                        cross: Cross::Start,
                                        gap: 12.0,
                                        rtl: xm.rtl,
                                        ..Placement::default()
                                    })
                                    .passive()
                                    .min_w(scaled(t, 148.0))
                                    .pad_xy(t.spacing.s3, t.spacing.s2)
                                    .a11y_hidden(true)
                                    .child(rows),
                            ));
                        }
                    }
                    // Idle: a dot marks where each line ends, the value the legend writes.
                    _ => {
                        let r = 3.5f32;
                        for (si, f, y, color) in ends {
                            let dot = el()
                                .key(format!("{key}:end:{si}"))
                                .absolute()
                                .left(-r)
                                .top(y - r)
                                .size(r * 2.0, r * 2.0)
                                .radius(r)
                                .fill(color)
                                .border(1.5, c.raised)
                                .opacity(if faded(si) { FADED } else { 1.0 })
                                .animate(quick(t))
                                .enter(mark_in(t, 16, 0.0, 0.0).scale(0.3));
                            plot = plot.child(at_frac(f, h, el().w(0.0).h(h).child(dot)));
                        }
                    }
                }

                // Pointer columns, each over its sample, at most `MAX_COLUMNS` of them; with a zoom
                // the strip brushes too.
                let zoom_get = zoom.as_ref().map(|(_, get, _)| *get);
                if (on_hover.is_some() || on_select.is_some() || zoom_get.is_some()) && max_len >= 2
                {
                    let mut hit_strip = row()
                        .key(format!("{key}:hits"))
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .h(h)
                        .cursor(if zoom_get.is_some() {
                            Cursor::Crosshair
                        } else {
                            Cursor::Pointer
                        });
                    let n = xm.len();
                    let columns = n.min(MAX_COLUMNS);
                    for col_i in 0..columns {
                        let (i, share) = if columns == n {
                            let i = from + col_i;
                            let edge = !xm.bands && (col_i == 0 || col_i + 1 == n);
                            (i, if edge { 0.5 } else { 1.0 })
                        } else {
                            (from + (col_i * 2 + 1) * n / (columns * 2), 1.0)
                        };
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
                        if on_select.is_some() || zoom_get.is_some() {
                            let sel = on_select.clone();
                            col_hit = col_hit.on_press_with(move |s, a| match zoom_get {
                                Some(get) if a.clicks() >= 2 => get(s).reset(),
                                _ => match &sel {
                                    Some(f) => f(s, a, i),
                                    None => a.view_unchanged(),
                                },
                            });
                        }
                        hit_strip = hit_strip.child(col_hit);
                    }
                    if let Some(get) = zoom_get {
                        hit_strip = hit_strip.on_drag_with(move |s, a, e: DragEvent| {
                            let f = if e.size.w > 0.0 {
                                e.at.x / e.size.w
                            } else {
                                0.0
                            };
                            let f = if e.rtl { 1.0 - f } else { f };
                            if !get(s).brush_drag(e.phase, xm.index_at(f), max_len) {
                                a.view_unchanged();
                            }
                        });
                    }
                    if let Some(on_h) = on_hover {
                        // The keyboard reads the samples as the pointer does: the arrows step the
                        // crosshair, Home and End go to the ends of the view, Escape lets go.
                        let f = Rc::clone(&on_h);
                        let now = active_idx;
                        hit_strip = hit_strip
                            .on_hover_with(move |s, a, over| {
                                if !over {
                                    on_h(s, a, None);
                                }
                            })
                            .focusable()
                            .role(Role::Slider)
                            .label(strip_label)
                            .range(now.unwrap_or(from) as f64, from as f64, to as f64, 1.0)
                            .on_key_with(move |s, a, ev: &KeyEvent| {
                                let m = ev.mods;
                                if m.ctrl || m.alt || m.cmd {
                                    return false;
                                }
                                let next = match ev.key.as_str() {
                                    "ArrowRight" | "ArrowLeft" => {
                                        let forward = (ev.key == "ArrowRight") != a.rtl();
                                        match now {
                                            None => from,
                                            Some(i) if forward => (i + 1).min(to),
                                            Some(i) => i.saturating_sub(1).max(from),
                                        }
                                    }
                                    "Home" => from,
                                    "End" => to,
                                    "Escape" if now.is_some() => {
                                        f(s, a, None);
                                        return true;
                                    }
                                    _ => return false,
                                };
                                f(s, a, Some(next));
                                true
                            });
                        if let Some(words) = &hover_words {
                            hit_strip = hit_strip.value_text(words.clone());
                        }
                    }
                    plot = plot.child(hit_strip);
                }

                let end_w = end_axis.as_ref().map_or(0.0, |(_, w)| *w);
                let mut body = col().w_full().gap(gap).child(legend);
                if !start_units.is_empty() || !end_units.is_empty() {
                    let unit_text = |words: String, w: f32, align: TextAlign| {
                        text(words)
                            .w(w)
                            .text_align(align)
                            .family(weft::Family::Mono)
                            .font_size(tick)
                            .color(theme.tick_color(t))
                            .wrap(false)
                    };
                    let mut units = row()
                        .w_full()
                        .h(units_h)
                        .align(Align::End)
                        .a11y_hidden(true)
                        .child(unit_text(start_units, start_w, TextAlign::End))
                        .child(el().grow(1.0));
                    if end_w > 0.0 {
                        units = units.child(unit_text(end_units, end_w, TextAlign::Start));
                    }
                    body = body.child(units);
                }
                let mut plot_row = row().w_full().gap(gap).child(start_axis).child(plot);
                if let Some((axis, _)) = end_axis {
                    plot_row = plot_row.child(axis);
                }
                body = body.child(plot_row);
                let insets = (start_w + gap, if end_w > 0.0 { end_w + gap } else { 0.0 });
                if !x_ticks.is_empty() {
                    let hover = active_idx
                        .zip(hover_words)
                        .map(|(i, w)| (xm.frac(i as f64), w));
                    body = body.child(x_axis(cx, &theme, &key, x_ticks, hover, xm, insets, x_h));
                }
                if let (Some((z, get, zoom_label)), Some(words)) = (zoom, zoom_words) {
                    body = body.child(navigator(
                        cx, &key, &series, &colors, &shown, &z, get, zoom_label, words, max_len,
                        xm.rtl, time, insets,
                    ));
                }
                body
            },
        )
    }
}

/// `slot`, a row `w` wide hung from an anchor `f` of the way across: within `edge` of the start
/// or the end edge it is held inside the plot, `inset` from its anchor and its content at that
/// edge; elsewhere it is centred on its anchor.
fn slot_at<S: 'static>(f: f32, edge: f32, inset: f32, slot: El<S>, w: f32) -> El<S> {
    if f < edge {
        slot.start(inset).justify(Justify::Start)
    } else if f > 1.0 - edge {
        slot.end(inset).justify(Justify::End)
    } else {
        slot.start(-w * 0.5).justify(Justify::Center)
    }
}

/// A tag at the end of a level at `y` across the plot, over it where there is room.
fn level_tag<S: 'static>(key: String, tag: El<S>, y: f32) -> El<S> {
    let tag_h = TagSize::XSmall.height();
    let top = if y - tag_h - 2.0 >= 0.0 {
        y - tag_h - 2.0
    } else {
        y + 2.0
    };
    row()
        .key(key)
        .absolute()
        .end(4.0)
        .top(top)
        .a11y_hidden(true)
        .child(tag)
}

/// What the readout card beside the crosshair says: the sample's x label, then a row per shown
/// series with something at `idx`: its swatch, name, value and unit. The lit series' row is
/// strong and the others quiet. Keys: `{key}:tip:title`, and `{key}:tip:{series}` on each value.
#[allow(clippy::too_many_arguments)]
fn readout<S: 'static>(
    cx: &Cx,
    theme: &DataTheme,
    key: &str,
    series: &[LineSeries],
    colors: &[Color],
    shown: &[bool],
    emphasis: Option<usize>,
    idx: usize,
    title: Option<String>,
) -> El<S> {
    let t = cx.theme();
    let mut rows = col().gap(4.0);
    if let Some(words) = title {
        rows = rows.child(
            Text::new(words)
                .size(TypeSize::Xs)
                .weight(TypeWeight::Semibold)
                .ink(TextInk::Strong)
                .build(cx)
                .key(format!("{key}:tip:title")),
        );
    }
    for (si, ser) in series.iter().enumerate() {
        if !shown[si] {
            continue;
        }
        let Some(value) = ser.written_at(cx, theme, idx) else {
            continue;
        };
        let quiet = emphasis.is_some_and(|e| e != si);
        let mut line = row()
            .align(Align::Center)
            .gap(6.0)
            .child(ChartSwatch::new(colors[si]).dimmed(quiet).build(cx))
            .child(
                Text::new(ser.name.clone())
                    .size(TypeSize::Xs)
                    .ink(if quiet { TextInk::Muted } else { TextInk::Body })
                    .build(cx),
            )
            .child(el().grow(1.0).min_w(t.spacing.s4))
            .child(
                Text::new(value)
                    .size(TypeSize::Xs)
                    .mono(true)
                    .weight(TypeWeight::Semibold)
                    .ink(if quiet {
                        TextInk::Muted
                    } else {
                        TextInk::Strong
                    })
                    .build(cx)
                    .key(format!("{key}:tip:{si}")),
            );
        if let Some(unit) = &ser.unit {
            line = line.child(
                Text::new(unit.clone())
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            );
        }
        rows = rows.child(line);
    }
    rows
}

/// The x labels under a [`LineChart`]'s plot, each on its tick (the first and the last held
/// inside the plot's edges); a tick near the hovered sample gives way to its label, in a bold
/// badge (`{key}:badge`) that glides with the crosshair. A tick that starts a day is stronger.
#[allow(clippy::too_many_arguments)]
fn x_axis<S: 'static>(
    cx: &Cx,
    theme: &DataTheme,
    key: &str,
    ticks: Vec<XTick>,
    hover: Option<(f32, String)>,
    xm: XMap,
    (inset_start, inset_end): (f32, f32),
    x_h: f32,
) -> El<S> {
    let t = cx.theme();
    let slot = 112.0f32;
    let spacing = if ticks.len() >= 2 {
        (ticks[1].at - ticks[0].at).abs()
    } else {
        xm.step()
    };
    let label = |f: f32, words: El<S>| {
        let words = row()
            .absolute()
            .top(0.0)
            .w(slot)
            .h(x_h)
            .align(Align::Center)
            .child(words);
        at_frac(
            f,
            x_h,
            el().w(0.0).h(x_h).child(slot_at(f, 0.03, 0.0, words, slot)),
        )
    };
    let mut track = el().w(0.0).grow(1.0).h(x_h);
    for tk in ticks {
        if hover
            .as_ref()
            .is_some_and(|(f, _)| (f - tk.at).abs() < spacing * 0.8)
        {
            continue;
        }
        track = track.child(label(
            tk.at,
            text(tk.words)
                .family(weft::Family::Mono)
                .font_size(theme.tick_size(t))
                .weight(if tk.strong {
                    t.text.weight.semibold
                } else {
                    t.text.weight.regular
                })
                .color(if tk.strong {
                    t.colors.text_body
                } else {
                    theme.tick_color(t)
                })
                .wrap(false),
        ));
    }
    if let Some((f, words)) = hover {
        let badge = text(words)
            .key(format!("{key}:badge"))
            .font_size(theme.tick_size(t))
            .weight(t.text.weight.bold)
            .tabular_nums()
            .color(t.colors.text_strong)
            .wrap(false)
            .fill(t.colors.raised)
            .border(1.0, t.colors.line)
            .radius(4.0)
            .pad_xy(6.0, 3.0);
        track = track.child(label(f, badge));
    }
    let mut out = row()
        .w_full()
        .a11y_hidden(true)
        .child(el().w(inset_start).shrink(0.0))
        .child(track);
    if inset_end > 0.0 {
        out = out.child(el().w(inset_end).shrink(0.0));
    }
    out
}

/// The zoom navigator under the plot: every shown line in small over all the samples, the
/// window shaded with a handle at each end. Dragging inside the window moves it, dragging an
/// end resizes it, dragging outside it draws a new one; the arrows, Home, End, `+`, `-` and
/// Escape do the same from the keyboard. Keys: `{key}:zoom`, `{key}:zoom:window`.
#[allow(clippy::too_many_arguments)]
fn navigator<S: 'static>(
    cx: &Cx,
    key: &str,
    series: &[LineSeries],
    colors: &[Color],
    shown: &[bool],
    zoom: &ChartZoom,
    get: fn(&mut S) -> &mut ChartZoom,
    label: String,
    words: String,
    n: usize,
    rtl: bool,
    time: Option<TimeAxis>,
    (inset_start, inset_end): (f32, f32),
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let (from, to) = zoom.span(n);
    let full = XMap {
        from: 0,
        to: n.saturating_sub(1),
        bands: false,
        rtl,
    };
    let view = Rect::new(0.0, 0.0, VIEW_W, NAV_H);
    let (per, phase) = bucket_plan(n, BUCKETS / 2, time);
    let mut track = el()
        .key(format!("{key}:zoom"))
        .role(Role::Slider)
        .label(label)
        .range(from as f64, 0.0, n.saturating_sub(1) as f64, 1.0)
        .value_text(words)
        .focusable()
        .w(0.0)
        .grow(1.0)
        .h(NAV_H)
        .radius(t.radii.small)
        .border(1.0, c.line)
        .clip()
        .cursor(Cursor::Grab);
    // Each shown line in small, scaled to its own extremes, so its shape reads.
    for (si, ser) in series.iter().enumerate() {
        if !shown[si] || ser.bars || ser.lower.is_some() || ser.values.len() < 2 {
            continue;
        }
        let (lo, hi) = shown_bounds(std::iter::once(ser.values.as_slice()));
        let y =
            |v: f64| 4.0 + (1.0 - ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32) * (NAV_H - 8.0);
        let mut line = Path::new();
        for run in runs(0..ser.values.len(), |i| ser.present(i)) {
            let mut pts: Vec<Point> = buckets(run, per, phase, |i| ser.values[i])
                .into_iter()
                .map(|b| Point::new(full.x_at(b.at), y(b.mean)))
                .collect();
            if rtl {
                pts.reverse();
            }
            line.move_to(pts[0]);
            for &p in &pts[1..] {
                line.line_to(p);
            }
        }
        track = track.child(
            path(line)
                .view_box_stretched(view)
                .absolute()
                .left(0.0)
                .top(0.0)
                .w_full()
                .h(NAV_H)
                .path_stroke(colors[si].with_alpha(0.55), 1.0)
                .stroke_join(Join::Round)
                .a11y_hidden(true),
        );
    }
    let handle = |end: bool| {
        let e = el()
            .absolute()
            .top((NAV_H - 16.0) * 0.5 - 1.0)
            .size(6.0, 16.0)
            .radius(3.0)
            .fill(c.raised)
            .border(1.0, c.line_strong);
        if end { e.end(-3.0) } else { e.start(-3.0) }
    };
    track = track.child(over_frac(
        full.frac(from as f64),
        full.frac(to as f64),
        NAV_H,
        el().key(format!("{key}:zoom:window"))
            .h_full()
            .radius(t.radii.small)
            .fill(c.text_muted.with_alpha(0.10))
            .border(1.0, c.line_strong)
            .animate(quick(t))
            .a11y_hidden(true)
            .child(handle(false))
            .child(handle(true)),
    ));
    let track = track
        .on_drag_with(move |s, a, e: DragEvent| {
            let w = e.size.w.max(1.0);
            let f = e.at.x / w;
            let f = if e.rtl { 1.0 - f } else { f };
            if !get(s).navigate(e.phase, f, 8.0 / w, n) {
                a.view_unchanged();
            }
        })
        .on_press_with(move |s, a| {
            if a.clicks() >= 2 {
                get(s).reset();
            } else {
                a.view_unchanged();
            }
        })
        .on_key_with(move |s, a, ev: &KeyEvent| {
            let m = ev.mods;
            if m.ctrl || m.alt || m.cmd {
                return false;
            }
            let rtl = a.rtl();
            get(s).key(&ev.key, rtl, n)
        });
    let mut out = row()
        .w_full()
        .child(el().w(inset_start).shrink(0.0))
        .child(track);
    if inset_end > 0.0 {
        out = out.child(el().w(inset_end).shrink(0.0));
    }
    out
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
    fn a_second_axis_has_as_many_round_steps_as_the_first() {
        for (lo, hi, k) in [
            (12.0, 94.0, 4),
            (0.08, 0.34, 5),
            (-3.0, 7.5, 4),
            (5.0, 6.0, 3),
            // A step of 20 falls just short: the next round one, 25, covers it.
            (69.0, 124.0, 3),
        ] {
            let t = aligned_ticks(lo, hi, k);
            assert_eq!(t.len(), k + 1, "{t:?}");
            assert!(t[0] <= lo && t[k] >= hi - 1e-9, "{t:?} covers {lo}..{hi}");
            let step = t[1] - t[0];
            assert!(
                (nice_step(step) - step).abs() < step * 1e-6,
                "a round step: {t:?}"
            );
        }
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
        assert_eq!(
            runs(0..v.len(), |i| v[i].is_finite()),
            vec![0..2, 3..4, 6..9]
        );
        assert_eq!(runs(4..8, |i| v[i].is_finite()), vec![6..8]);
        assert!(runs(0..3, |_| false).is_empty());
        assert_eq!(runs(0..3, |_| true), vec![0..3]);
    }

    #[test]
    fn buckets_keep_every_peak_and_dip_in_order() {
        let v: Vec<f64> = (0..10_000)
            .map(|i| match i {
                4321 => 99.0,
                777 => -50.0,
                _ => (i % 7) as f64,
            })
            .collect();
        let b = buckets(0..v.len(), 100, 0, |i| v[i]);
        assert_eq!(b.len(), 100);
        assert!(b.windows(2).all(|w| w[0].at < w[1].at), "in order");
        assert!(b.iter().any(|b| b.hi == 99.0) && b.iter().any(|b| b.lo == -50.0));
        assert!(b.iter().all(|b| b.lo <= b.mean && b.mean <= b.hi));
        assert_eq!((b[0].at, b[99].at), (49.5, 9_949.5));
        // A short run is a bucket a sample.
        let short = buckets(10..20, 1, 0, |i| v[i]);
        assert_eq!(short.len(), 10);
        assert!(short.iter().all(|b| b.lo == b.hi && b.hi == b.mean));
        assert_eq!(short[3].at, 13.0);
        // A phase starts the buckets on its boundaries: here every 24 from 22.
        let day = buckets(10..60, 24, 2, |i| v[i]);
        assert_eq!(
            day.iter().map(|b| b.at).collect::<Vec<_>>(),
            vec![15.5, 33.5, 52.5]
        );
        // A year of hours in about 500 buckets: a day each, from midnight.
        let year = TimeAxis::new(20_454 * 86_400, 3600);
        assert_eq!(bucket_plan(8760, 500, Some(year)), (24, 0));
        assert_eq!(
            bucket_plan(
                8760,
                500,
                Some(TimeAxis::new(20_454 * 86_400 + 5 * 3600, 3600))
            ),
            (24, 5)
        );
        assert_eq!(bucket_plan(1000, 500, None), (2, 0));
    }

    #[test]
    fn a_time_axis_ticks_on_round_times() {
        // A day in quarter hours from midnight: every three hours.
        let (step, ticks) = time_ticks(0, 86_400 - 900, 9);
        assert_eq!(step, 10_800);
        assert_eq!(ticks.len(), 8);
        assert!(ticks.iter().all(|t| t % 10_800 == 0));
        // A week from a Wednesday noon: a tick on each midnight.
        let start = 3 * 86_400 + 43_200;
        let (step, ticks) = time_ticks(start, start + 7 * 86_400, 9);
        assert_eq!(step, 86_400);
        assert!(ticks.iter().all(|t| t % 86_400 == 0) && ticks[0] > start);
        assert_eq!(clock(13 * 3600 + 45 * 60), "13:45");
        assert_eq!(civil(0), Date::new(1970, 1, 1));
        assert_eq!(civil(20_625), Date::new(2026, 6, 21));
        // A year: the first of every second month.
        let jan = month_start(2026, 1) * 86_400;
        assert_eq!(jan, 20_454 * 86_400);
        let (_, ticks) = time_ticks(jan, jan + 8759 * 3600, 9);
        let firsts: Vec<Date> = ticks.iter().map(|t| civil(t / 86_400)).collect();
        assert_eq!(firsts.len(), 6);
        assert!(
            firsts.iter().all(|d| d.day == 1 && d.month % 2 == 1),
            "{firsts:?}"
        );
        assert_eq!(label_every(24, 9), 3);
        assert_eq!(label_every(8760, 9), 1000);
    }

    #[test]
    fn a_brush_shows_what_it_covers_and_a_click_does_nothing() {
        let mut z = ChartZoom::default();
        assert!(z.brush_drag(DragPhase::Start, 40, 100));
        assert!(z.brush_drag(DragPhase::Move, 12, 100));
        assert_eq!(z.brush(), Some((12, 40)));
        z.brush_drag(DragPhase::End, 12, 100);
        assert_eq!((z.window(), z.brush()), (Some((12, 40)), None));
        z.brush_drag(DragPhase::Start, 20, 100);
        z.brush_drag(DragPhase::End, 20, 100);
        assert_eq!(z.window(), Some((12, 40)), "a click keeps the window");
        z.reset();
        assert_eq!(z, ChartZoom::default());
    }

    #[test]
    fn the_navigator_moves_resizes_and_draws_the_window() {
        let n = 101;
        let mut z = ChartZoom::default();
        z.show(20, 40);
        // The middle of the window moves it by the pointer's way.
        z.navigate(DragPhase::Start, 0.3, 0.02, n);
        z.navigate(DragPhase::End, 0.5, 0.02, n);
        assert_eq!(z.window(), Some((40, 60)));
        // Its end resizes it, never past the narrowest window.
        z.navigate(DragPhase::Start, 0.6, 0.02, n);
        z.navigate(DragPhase::End, 0.2, 0.02, n);
        assert_eq!(z.window(), Some((40, 42)));
        // Outside it a new one is drawn; a window of everything is no window.
        z.navigate(DragPhase::Start, 0.0, 0.02, n);
        z.navigate(DragPhase::End, 1.0, 0.02, n);
        assert_eq!(z.window(), None);
        // The keys: a tenth across, mirrored right to left, and Escape for all.
        z.show(40, 60);
        assert!(z.key("ArrowRight", false, n));
        assert_eq!(z.window(), Some((42, 62)));
        assert!(z.key("ArrowRight", true, n));
        assert_eq!(z.window(), Some((40, 60)));
        assert!(z.key("End", false, n));
        assert_eq!(z.window(), Some((80, 100)));
        assert!(z.key("Escape", false, n));
        assert_eq!(z.window(), None);
        assert!(!z.key("Escape", false, n), "nothing to reset");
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

    #[test]
    fn marks_find_the_extremes_and_the_mean_in_view() {
        let s = LineSeries::new("Load", [4.0, 9.0, f64::NAN, 1.0, 6.0]);
        assert_eq!(s.mark_value(SeriesMark::Max, 0..5), Some((Some(1), 9.0)));
        assert_eq!(s.mark_value(SeriesMark::Min, 0..5), Some((Some(3), 1.0)));
        assert_eq!(s.mark_value(SeriesMark::Mean, 0..5), Some((None, 5.0)));
        assert_eq!(s.mark_value(SeriesMark::Max, 3..5), Some((Some(4), 6.0)));
        assert_eq!(s.mark_value(SeriesMark::Mean, 2..3), None);
    }
}
