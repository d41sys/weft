//! [`LineChart`]: series over a shared x axis, drawn as vector paths that stretch over the width
//! the chart is given. A time axis with round ticks, two value axes, a readout card and a
//! crosshair, a legend that toggles and lights a series, marks for a series' extremes and mean,
//! and a zoom window with a brush and a navigator. Thousands of samples are drawn in buckets,
//! so a year of hourly values costs what a plot's width of them does.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use weft::{
    Act, Align, Cap, Color, Cross, Cursor, Cx, Date, Direction, DragEvent, DragPhase, El, Gradient,
    GradientStop, Join, Justify, Key, KeyEvent, Path, Placement, Point, Rect, Role, Side,
    TextAlign, col, el, memo, overlay, path, row, text,
};

use weft::motion::{Motion, Transition};

use crate::button::ButtonSize;
use crate::chart::smooth_step_vertices;
use crate::chart_parts::{ChartBase, ChartSwatch, LegendEntry, chart_builders};
use crate::data_theme::{DataTheme, ValueFormat, run_along};
use crate::look::{
    Handler, draw_in, lands_with_line, mark_in, overlay_surface, quick, scaled, slip_spring,
};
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

    /// What the series reads over `span`: its value (and a band's lower bound) at a sample, or
    /// over a bucket of samples their means, where the line is drawn.
    fn read(&self, span: Range<usize>) -> Option<(f64, Option<f64>)> {
        if span.len() == 1 {
            let i = span.start;
            return self.present(i).then(|| (self.values[i], self.lower_at(i)));
        }
        let mean = |v: &[f64]| {
            let (sum, n) = v
                .get(span.start.min(v.len())..span.end.min(v.len()))?
                .iter()
                .filter(|v| v.is_finite())
                .fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
            (n > 0).then(|| sum / n as f64)
        };
        let hi = mean(&self.values)?;
        match &self.lower {
            Some(l) => Some((hi, Some(mean(l)?))),
            None => Some((hi, None)),
        }
    }

    /// What the legend and the readout write for what the series reads over `span`: its
    /// value, or a band's two bounds.
    fn written(&self, cx: &Cx, theme: &DataTheme, span: Range<usize>) -> Option<String> {
        Some(match self.read(span)? {
            (hi, Some(lo)) => format!(
                "{} – {}",
                self.write(cx, theme, lo),
                self.write(cx, theme, hi)
            ),
            (hi, None) => self.write(cx, theme, hi),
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
    /// The value it marks.
    pub value: f64,
    /// What it is.
    pub label: String,
    /// It is on the second value axis, at the end side.
    pub end_axis: bool,
}

impl LineReference {
    /// A level at `value` on the first value axis, named `label`.
    pub fn new(value: f64, label: impl Into<String>) -> LineReference {
        LineReference {
            value,
            label: label.into(),
            end_axis: false,
        }
    }

    /// Puts the level on the second value axis (a limit of a charge in %).
    pub fn end_axis(mut self, on: bool) -> Self {
        self.end_axis = on;
        self
    }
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

/// The x axis of a [`LineChart`] as time: sample `i` is at `start + i × step` seconds from
/// 1970-01-01 00:00. Without [`TimeAxis::offsets`] those seconds are already in the time the
/// person reads; with them they are universal time, and the zone's offset in force at each
/// sample is added, so a year that crosses a change of clocks keeps its labels and ticks on
/// the wall clock (a day of 23 or 25 samples). The ticks fall on round times (on the quarter
/// hour, the hour, midnight, a Monday) about a dozen across, written as `HH:MM` and, at
/// midnight or for whole days, as the data theme's date.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimeAxis {
    start: i64,
    step: i64,
    /// From each universal time on, the seconds the reader's clock is ahead, in order.
    offsets: Arc<[(i64, i64)]>,
}

impl TimeAxis {
    /// Sample `i` at `start + i × step` seconds.
    pub fn new(start: i64, step: i64) -> TimeAxis {
        TimeAxis {
            start,
            step: step.max(1),
            offsets: Arc::from([]),
        }
    }

    /// The zone's offsets: from each `(universal time, seconds ahead)` on, the reader's clock
    /// is that many seconds ahead; before the first, the first's. The samples' times are then
    /// universal time.
    pub fn offsets(mut self, offsets: impl IntoIterator<Item = (i64, i64)>) -> Self {
        let mut list: Vec<(i64, i64)> = offsets.into_iter().collect();
        list.sort_by_key(|(at, _)| *at);
        self.offsets = Arc::from(list);
        self
    }

    /// The seconds the reader's clock is ahead at universal time `utc`.
    fn offset_at(&self, utc: i64) -> i64 {
        let after = self.offsets.partition_point(|(at, _)| *at <= utc);
        self.offsets
            .get(after.saturating_sub(1))
            .map_or(0, |(_, off)| *off)
    }

    /// The reader's time of sample `i`.
    fn at(&self, i: usize) -> i64 {
        let utc = self.start + i as i64 * self.step;
        utc + self.offset_at(utc)
    }

    /// The first universal time the reader's clock shows `local` or later: the earlier of a
    /// time the clocks went back over, and the moment they jumped past a time they skipped.
    fn utc_of(&self, local: i64) -> i64 {
        let mut best: Option<i64> = None;
        for off in self.offsets.iter().map(|(_, o)| *o).chain([0]) {
            let utc = local - off;
            if self.offset_at(utc) == off {
                best = Some(best.map_or(utc, |b: i64| b.min(utc)));
            }
        }
        best.unwrap_or_else(|| {
            self.offsets
                .iter()
                .map(|(at, _)| *at)
                .find(|at| at + self.offset_at(*at) >= local)
                .unwrap_or(local)
        })
    }

    /// Where the reader's time `local` falls among the samples, in samples from the first.
    fn index_of(&self, local: i64) -> f64 {
        (self.utc_of(local) - self.start) as f64 / self.step as f64
    }

    /// The first sample at the reader's time `local` or later (`0` before the first): where a
    /// day or an hour starts, to zoom to it.
    pub fn sample_at(&self, local: i64) -> usize {
        self.index_of(local).ceil().max(0.0) as usize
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
                        // The data may be shorter than when the window was taken hold of.
                        let width = (to - from).min(last);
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// Room over and under the values in a plot.
const PAD_Y: f32 = 6.0;

/// How far either side of its x a lone sample (with gaps on both sides) is drawn, in view
/// units: with the round cap it is a short dash, not lost.
const LONE: f32 = 1.5;

/// The corner of a stepped line, in px on the screen.
const STEP_CORNER: f32 = 6.0;

/// Past this many samples in view, a line is drawn through the lowest and highest value of each
/// of `BUCKETS` buckets: a plot is not wide enough to show more, and the paths stay small.
const DECIMATE_AT: usize = 1200;

/// The buckets a long line is drawn from.
const BUCKETS: usize = 500;

/// The most pointer columns across the plot, where the samples are pressable buttons; past
/// that a column stands for the sample at its middle. Over buckets there is a column a bucket.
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

/// The sample the pointer `f` of the way across from the start edge reads in `xm`: the one under
/// it, or past `DECIMATE_AT` samples in view the first of the bucket it is in (`BucketPlan`).
fn sample_under(xm: XMap, f: f32, time: Option<&TimeAxis>) -> usize {
    let i = xm.index_at(f);
    if xm.len() > DECIMATE_AT {
        BucketPlan::new(xm.len(), BUCKETS, time)
            .span(i, &(xm.from..xm.to + 1))
            .start
    } else {
        i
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

/// A stretch of samples a long series is drawn from: where its middle is, in samples, and
/// its smallest and largest values with the samples they are at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bucket {
    at: f64,
    lo: (usize, f64),
    hi: (usize, f64),
}

/// What a path draws of each [`Bucket`]: its lowest or its highest value at its middle (a
/// band's bounds), or both where they are, in order, so every peak and dip is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Lo,
    Hi,
    Both,
}

/// How a long series is cut into buckets: `per` samples each, or on a time axis a round time
/// on the reader's clock (an hour, six hours, a day) that starts on such a time, so a day's
/// cycle never beats against the buckets and a change of clocks moves no boundary.
#[derive(Clone, Debug)]
struct BucketPlan {
    per: usize,
    clock: Option<(i64, TimeAxis)>,
}

impl BucketPlan {
    /// Buckets for about `target` across `n` samples.
    fn new(n: usize, target: usize, time: Option<&TimeAxis>) -> BucketPlan {
        let per = n.div_ceil(target.max(1)).max(1);
        let Some(axis) = time else {
            return BucketPlan { per, clock: None };
        };
        let secs = per as i64 * axis.step;
        let round = TIME_STEPS
            .into_iter()
            .find(|s| *s >= secs)
            .unwrap_or_else(|| (secs + 86_399) / 86_400 * 86_400);
        if round % axis.step != 0 {
            return BucketPlan { per, clock: None };
        }
        BucketPlan {
            per: (round / axis.step) as usize,
            clock: Some((round, axis.clone())),
        }
    }

    /// Whether a bucket is a day or more on the reader's clock.
    fn whole_days(&self) -> bool {
        self.clock
            .as_ref()
            .is_some_and(|(round, _)| *round >= 86_400)
    }

    /// The samples of the bucket sample `i` is in, cut to `run`: never empty, and never
    /// before `i` further than the run.
    fn span(&self, i: usize, run: &Range<usize>) -> Range<usize> {
        let (a, b) = match &self.clock {
            Some((round, axis)) => {
                let start = axis.at(i).div_euclid(*round) * round;
                (axis.sample_at(start), axis.sample_at(start + round))
            }
            None => {
                let a = i / self.per * self.per;
                (a, a + self.per)
            }
        };
        a.max(run.start)..b.min(run.end).max(i + 1)
    }
}

/// `run` cut into the buckets of `plan`, in order (the ones at the run's ends may be shorter).
/// A long line is drawn through each one's lowest and highest value, so every peak and every
/// dip is still drawn and the paths stay as small as the plot is wide.
fn buckets(run: Range<usize>, plan: &BucketPlan, v: impl Fn(usize) -> f64) -> Vec<Bucket> {
    let mut out = Vec::with_capacity(run.len() / plan.per.max(1) + 2);
    let mut s = run.start;
    while s < run.end {
        let e = plan.span(s, &run).end;
        let (mut lo, mut hi) = ((s, f64::INFINITY), (s, f64::NEG_INFINITY));
        for i in s..e {
            let x = v(i);
            if x < lo.1 {
                lo = (i, x);
            }
            if x > hi.1 {
                hi = (i, x);
            }
        }
        out.push(Bucket {
            at: (s + e - 1) as f64 / 2.0,
            lo,
            hi,
        });
        s = e;
    }
    out
}

/// The points of `buckets` as `pick` draws them, with `x` of a sample and `y` of a value.
fn bucket_points(
    buckets: &[Bucket],
    pick: Pick,
    x: impl Fn(f64) -> f32,
    y: impl Fn(f64) -> f32,
) -> Vec<Point> {
    let mut out = Vec::with_capacity(buckets.len() * 2);
    for b in buckets {
        match pick {
            Pick::Lo => out.push(Point::new(x(b.at), y(b.lo.1))),
            Pick::Hi => out.push(Point::new(x(b.at), y(b.hi.1))),
            Pick::Both => {
                let (first, last) = if b.lo.0 <= b.hi.0 {
                    (b.lo, b.hi)
                } else {
                    (b.hi, b.lo)
                };
                out.push(Point::new(x(first.0 as f64), y(first.1)));
                if last.0 != first.0 {
                    out.push(Point::new(x(last.0 as f64), y(last.1)));
                }
            }
        }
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
        // Weeks start on a Monday; 1970-01-01 was a Thursday.
        let monday = if step >= 604_800 { 4 * 86_400 } else { 0 };
        let mut t = (a - monday).div_euclid(step) * step + monday;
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
    Time(&'a TimeAxis),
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
                    // A time the clocks jumped over has no tick.
                    .filter(|secs| {
                        let utc = axis.utc_of(*secs);
                        utc + axis.offset_at(utc) == *secs
                    })
                    .map(|secs| {
                        let midnight = secs.rem_euclid(86_400) == 0;
                        let words = if step >= 86_400 || midnight {
                            theme.format_date(cx, civil(secs.div_euclid(86_400)))
                        } else {
                            clock(secs)
                        };
                        let i = axis.index_of(secs);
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

/// How a series of a [`LineChart`] is drawn, worked out from the theme while the view runs.
#[derive(Clone)]
struct SeriesLook {
    color: Color,
    /// The area's colours at the top of the plot and at its foot.
    area: (Color, Color),
    faded: bool,
    line_in: Transition,
    mark_in: Transition,
    area_in: Transition,
}

/// What a [`LineChart`]'s lines, areas, bands and bars are made from, owned, so they are made in
/// a `memo` (`{key}:lines`) only when it changes.
struct Drawing {
    key: String,
    series: Rc<[LineSeries]>,
    shown: Vec<bool>,
    /// Each series' value axis.
    scales: Vec<Scale>,
    looks: Vec<SeriesLook>,
    xm: XMap,
    plan: BucketPlan,
    curve: Curve,
    decimated: bool,
    h: f32,
    stroke_width: f32,
    /// Whether any sample is hovered, which dims the unlit bars.
    bars_dimmed: bool,
    dark: bool,
}

impl Drawing {
    /// The layer over the plot that holds a path of each part of each shown series.
    fn layers<S: 'static>(&self) -> El<S> {
        let Drawing {
            key,
            series,
            shown,
            scales,
            looks,
            xm,
            plan,
            curve,
            decimated,
            h,
            stroke_width,
            bars_dimmed,
            dark,
        } = self;
        let (xm, curve, decimated, h) = (*xm, *curve, *decimated, *h);
        let pad_y = PAD_Y;
        let inner_h = (h - pad_y * 2.0).max(1.0);
        let baseline = pad_y + inner_h;
        let view = Rect::new(0.0, 0.0, VIEW_W, h);
        let (from, to) = (xm.from, xm.to);
        let window = |v: &[f64]| -> Range<usize> { from.min(v.len())..(to + 1).min(v.len()) };
        // Keyed by the curve, so a new curve draws itself in again; a faded series fades
        // to it and back. A line or an area morphs to new values over the same samples;
        // when the window moves along, it is drawn at once.
        let window_token = ((from as u64) << 32) | to as u64;
        let layer = |p: Path, part: &str, si: usize, morph: bool| {
            let mut e = path(p)
                .key(format!("{key}:{part}:{si}:{curve:?}"))
                .view_box_stretched(view)
                .absolute()
                .left(0.0)
                .top(0.0)
                .w_full()
                .h(h)
                .opacity(if looks[si].faded { FADED } else { 1.0 })
                .animate(update_motion());
            if morph {
                e = e.path_morph(window_token);
            }
            if curve == Curve::Stepped {
                e = e.path_round_corners(STEP_CORNER);
            }
            e
        };
        // The points of a run of `vals` on `sc`, in the order they lie across the view: each
        // sample, or past `DECIMATE_AT` the `pick` of each bucket.
        let points = |vals: &dyn Fn(usize) -> f64, run: &Range<usize>, sc: &Scale, pick| {
            let mut pts: Vec<Point> = if decimated {
                bucket_points(
                    &buckets(run.clone(), plan, vals),
                    pick,
                    |i| xm.x_at(i),
                    |v| sc.y(v, pad_y, inner_h),
                )
            } else {
                run.clone()
                    .map(|i| Point::new(xm.x(i), sc.y(vals(i), pad_y, inner_h)))
                    .collect()
            };
            // Steps hold each value until the next sample, so they are built in the order
            // of the samples, mirrored to run left to right, and turned back.
            if curve == Curve::Stepped {
                if xm.rtl {
                    pts.iter_mut().for_each(|p| p.x = VIEW_W - p.x);
                }
                pts = smooth_step_vertices(&pts, inner_h);
                if xm.rtl {
                    pts.iter_mut().for_each(|p| p.x = VIEW_W - p.x);
                }
            }
            if xm.rtl {
                pts.reverse();
            }
            pts
        };
        let mut out = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .w_full()
            .h(h)
            .a11y_hidden(true);
        for (si, ser) in series.iter().enumerate() {
            if !shown[si] || ser.values.is_empty() {
                continue;
            }
            let sc = &scales[si];
            let look = &looks[si];
            let color = look.color;
            let pieces = runs(window(&ser.values), |i| ser.present(i));

            if ser.bars {
                // A bar per sample from the zero line, held inside the plot at its ends.
                let half = VIEW_W * xm.step() * 0.32;
                let zero = sc.y(0.0, pad_y, inner_h);
                let (mut up, mut down) = (Path::new(), Path::new());
                let bar = |into: &mut Path, i: usize| {
                    let v = ser.values[i];
                    let x = xm.x(i);
                    let (x0, x1) = ((x - half).max(0.0), (x + half).min(VIEW_W));
                    let y = sc.y(v, pad_y, inner_h);
                    let (top, bottom) = (y.min(zero), y.max(zero) + 0.5);
                    into.move_to(Point::new(x0, top));
                    into.line_to(Point::new(x1, top));
                    into.line_to(Point::new(x1, bottom));
                    into.line_to(Point::new(x0, bottom));
                    into.close();
                };
                for i in pieces.iter().flat_map(Clone::clone) {
                    bar(
                        if ser.values[i] < 0.0 {
                            &mut down
                        } else {
                            &mut up
                        },
                        i,
                    );
                }
                let alpha = match (*bars_dimmed, *dark) {
                    (false, true) => 0.62,
                    (false, false) => 0.55,
                    (true, _) => 0.38,
                };
                for (p, part, fill) in [
                    (up, "bars", color.with_alpha(alpha)),
                    (
                        down,
                        "bars-neg",
                        ser.negative.unwrap_or(color).with_alpha(alpha),
                    ),
                ] {
                    if !p.is_empty() {
                        // Bars stay where they are: they do not morph.
                        out = out.child(
                            layer(p, part, si, false)
                                .path_fill_gradient(run_along(
                                    180.0,
                                    (pad_y / h, fill),
                                    (
                                        baseline / h,
                                        if look.area.0 == look.area.1 {
                                            fill
                                        } else {
                                            fill.with_alpha(fill.a * 0.4)
                                        },
                                    ),
                                ))
                                .enter(look.mark_in),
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
                out = out.child(
                    layer(band, "band", si, true)
                        .path_fill(color.with_alpha(if *dark { 0.24 } else { 0.18 }))
                        .enter(look.mark_in),
                );
                continue;
            }

            let (mut line, mut area) = (Path::new(), Path::new());
            for run in &pieces {
                let pts = points(&|i| ser.values[i], run, sc, Pick::Both);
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
            // The fill is as strong as it is high on the axis: full at the top of the
            // plot and a third of that at its foot, the same for every series.
            let (top, bottom) = look.area;
            if ser.area && !top.is_transparent() && !area.is_empty() {
                out = out.child(
                    layer(area, "area", si, true)
                        .path_fill_gradient(Gradient::Linear {
                            angle: 180.0,
                            stops: Arc::from([
                                GradientStop {
                                    offset: pad_y / h,
                                    color: top,
                                },
                                GradientStop {
                                    offset: baseline / h,
                                    color: bottom,
                                },
                            ]),
                        })
                        .enter(look.area_in),
                );
            }
            let mut stroke = layer(line, "line", si, true)
                .path_stroke(color, *stroke_width)
                .stroke_cap(Cap::Round)
                .stroke_join(Join::Round)
                .enter(look.line_in);
            if ser.dashed {
                stroke = stroke
                    .stroke_cap(Cap::Butt)
                    .stroke_dash([stroke_width * 3.0, stroke_width * 2.5]);
            }
            out = out.child(stroke);
        }
        out
    }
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
///   which keeps to the side with room. Idle, the legend shows a dash in each value's place,
///   and a dot marks where each line ends. A bar series lights the hovered sample's bar.
/// - **Legend.** With [`LineChart::on_toggle`] each entry hides and shows its series, and the
///   value axes rescale to what is left; with [`LineChart::on_emphasis`] the pointer on an
///   entry, or the focus, lights its series and fades the others.
/// - **Zoom.** Bound to a [`ChartZoom`] ([`LineChart::zoom`]), a drag across the plot brushes a
///   stretch and shows it, and a navigator under the plot moves and resizes the window.
/// - **Size.** Past 1,200 samples in view a line is drawn through the lowest and highest value
///   of each of 500 buckets (on a time axis, round times on the reader's clock), and the pointer
///   reads out the means of the bucket it is over, so a year of hourly values stays light and
///   every peak still shows. The plot reads the pointer on one strip (`{key}:hits`) whatever
///   the length; only a chart whose samples are drawn one by one and pressed
///   ([`LineChart::on_select`]) has a column a sample (`{key}:hit:{i}`), a button tools list.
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

    /// Draws `level` across the plot, dashed, with its label at the end; its axis reaches it.
    /// A level that is not a number is left out.
    pub fn reference(mut self, level: LineReference) -> Self {
        if level.value.is_finite() {
            self.references.push(level);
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

    /// Called with `Some(index)` when the pointer comes over another sample (over buckets, a
    /// bucket's first sample) and `None` when it leaves the plot.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Called with `index` when a sample is clicked (over buckets, the bucket's first sample);
    /// a press let go over another sample selects nothing.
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
        // Past `DECIMATE_AT` samples in view the lines run through buckets, and the hovered
        // sample reads out its bucket, where the line is drawn.
        let decimated = xm.len() > DECIMATE_AT;
        let plan = BucketPlan::new(xm.len(), BUCKETS, self.time.as_ref());
        let active_span = active_idx.map(|i| {
            if decimated {
                plan.span(i, &(from..to + 1))
            } else {
                i..i + 1
            }
        });
        let shown: Vec<bool> = (0..n_series).map(|i| !self.base.is_hidden(i)).collect();
        let emphasis = self.emphasis.filter(|&e| e < n_series && shown[e]);
        let faded = |si: usize| emphasis.is_some_and(|e| e != si);

        // The legend writes each series' value at the hovered sample (a dash while none is),
        // in a slot sized from the series' extremes, then its unit.
        let mut entries = Vec::with_capacity(n_series);
        for (si, ser) in self.series.iter().enumerate() {
            let mut entry =
                LegendEntry::new(ser.name.clone(), colors[si]).slot(ser.slot(cx, &theme));
            if let Some(unit) = &ser.unit {
                entry = entry.unit(unit.clone());
            }
            if shown[si]
                && let Some(words) = active_span
                    .clone()
                    .and_then(|span| ser.written(cx, &theme, span))
            {
                entry = entry.value(words);
            }
            entries.push(entry);
        }
        let mut legend = self
            .base
            .legend(format!("{key}:legend"), entries)
            .series_ink(true)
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
        let x_words = if let Some(axis) = &self.time {
            XWords::Time(axis)
        } else if self.x_labels.is_empty() {
            XWords::None
        } else {
            XWords::Labels(&self.x_labels)
        };
        let x_ticks = x_words.ticks(cx, &theme, xm);
        // A bucket of a day or more is written as its first sample's date.
        let whole_days = decimated && plan.whole_days();
        let hover_words = active_span.clone().and_then(|span| {
            if whole_days && let Some(axis) = &self.time {
                Some(theme.format_date(cx, civil(axis.at(span.start).div_euclid(86_400))))
            } else {
                x_words.of(cx, &theme, span.start, from, to)
            }
        });
        // What tools hear at the hovered sample: its x label, then each shown series' value.
        let sample_words = |i: usize, head: Option<String>| -> String {
            let mut words = head.unwrap_or_default();
            for (si, ser) in self.series.iter().enumerate() {
                let span = if decimated {
                    active_span.clone().unwrap_or(i..i + 1)
                } else {
                    i..i + 1
                };
                if let (true, Some(v)) = (shown[si], ser.written(cx, &theme, span)) {
                    if !words.is_empty() {
                        words.push_str(", ");
                    }
                    words.push_str(&ser.name);
                    words.push(' ');
                    words.push_str(&v);
                    if let Some(u) = &ser.unit {
                        words.push(' ');
                        words.push_str(u);
                    }
                }
            }
            words
        };
        let hover_value = active_idx.map(|i| sample_words(i, hover_words.clone()));
        // A column that does something when pressed is a button named after its sample; only
        // the samples that have a column are written.
        let column_names: Vec<String> = if self.on_select.is_some() && !decimated {
            let n = to + 1 - from;
            (0..n.min(MAX_COLUMNS))
                .map(|c| column_sample(from, n, c))
                .map(|i| sample_words(i, x_words.of(cx, &theme, i, from, to)))
                .collect()
        } else {
            Vec::new()
        };
        let interactive = self.on_hover.is_some()
            || self.on_select.is_some()
            || self.zoom.is_some()
            || self.base.on_toggle.is_some();
        let zoom_words = self.zoom.as_ref().map(|_| {
            let w = |i| x_words.of(cx, &theme, i, 0, max_len.saturating_sub(1));
            match (w(from), w(to)) {
                (Some(a), Some(b)) => format!("{a} – {b}"),
                _ => format!("{} – {}", from + 1, to + 1),
            }
        });

        let time = self.time.clone();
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
        let series: Rc<[LineSeries]> = series.into();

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
            // A plot with controls in it is a group; a plain one, an image.
            if interactive {
                Role::Group
            } else {
                Role::Image
            },
            no_data,
            state_h,
            move || {
                let c = &t.colors;
                let pad_y = PAD_Y;
                let inner_h = (h - pad_y * 2.0).max(1.0);
                let view = Rect::new(0.0, 0.0, VIEW_W, h);
                let window =
                    |v: &[f64]| -> Range<usize> { from.min(v.len())..(to + 1).min(v.len()) };

                // Each axis reaches the shown values in view, zero under bars, and its reference
                // levels. The axis with shown series that leads (the first, else the second)
                // sets the gridlines; the other takes its steps and its headroom, as a share of
                // them.
                let has = |end: bool| {
                    series
                        .iter()
                        .zip(&shown)
                        .any(|(s, on)| *on && s.end_axis == end)
                };
                let lead_end = !has(false) && has(true);
                let scale_of = |end: bool, steps: Option<(usize, f64)>| -> Option<Scale> {
                    let on: Vec<&LineSeries> = series
                        .iter()
                        .zip(&shown)
                        .filter(|(s, on)| **on && s.end_axis == end)
                        .map(|(s, _)| s)
                        .collect();
                    if on.is_empty() && (end || lead_end) {
                        return None;
                    }
                    let mut levels: Vec<f64> = references
                        .iter()
                        .filter(|r| r.end_axis == end)
                        .map(|r| r.value)
                        .collect();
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
                let lead = scale_of(lead_end, None).expect("the leading axis has a scale");
                let room = (lead.top - lead.lo()) / (lead.ticks[lead.ticks.len() - 1] - lead.lo());
                let other = scale_of(!lead_end, Some((lead.ticks.len() - 1, room)));
                // The first axis without series writes no ticks: the second leads.
                let (start_scale, end_scale) = if lead_end {
                    (None, Some(lead))
                } else {
                    (Some(lead), other)
                };
                let grid = start_scale
                    .as_ref()
                    .or(end_scale.as_ref())
                    .expect("one axis leads");
                let scale = |end: bool| -> &Scale {
                    match (end, &start_scale, &end_scale) {
                        (true, _, Some(s)) | (false, Some(s), _) => s,
                        _ => grid,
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
                let (start_axis, start_w) = match &start_scale {
                    Some(sc) => axis_of(sc, &start_units, start_format, false),
                    None => (el().w(0.0).h(h).shrink(0.0), 0.0),
                };
                let end_axis = end_scale
                    .as_ref()
                    .map(|sc| axis_of(sc, &end_units, end_format, true));

                let mut plot = el().key(format!("{key}:plot")).w(0.0).grow(1.0).h(h);
                if theme.grid.horizontal() {
                    // Dashed hairlines on the ticks, and a solid line at zero, or at the lowest
                    // tick when zero is out of view.
                    let ticks = &grid.ticks;
                    let solid = ticks.iter().position(|v| *v == 0.0).unwrap_or(0);
                    let mut dashed = Path::new();
                    for (i, v) in ticks.iter().enumerate() {
                        if i != solid {
                            let y = grid.y(*v, pad_y, inner_h).round() + 0.5;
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
                            .top(grid.y(ticks[solid], pad_y, inner_h).round())
                            .h(1.0)
                            .fill(theme.axis_color(t))
                            .animate(update_motion()),
                    );
                }
                if theme.grid.vertical() && !x_ticks.is_empty() {
                    // A hairline down from each x tick, one path like the gridlines across.
                    let mut down = Path::new();
                    for tk in &x_ticks {
                        let f = tk.at.clamp(0.0, 1.0);
                        let x = VIEW_W * if xm.rtl { 1.0 - f } else { f };
                        down.move_to(Point::new(x, pad_y));
                        down.line_to(Point::new(x, pad_y + inner_h));
                    }
                    plot = plot.child(
                        path(down)
                            .key(format!("{key}:grid-x"))
                            .view_box_stretched(view)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .w_full()
                            .h(h)
                            .path_stroke(theme.grid_color(t), 1.0),
                    );
                }

                // Shaded spans, behind everything drawn from the data.
                if max_len >= 2 {
                    for (i, sp) in spans.iter().enumerate() {
                        let (a, b) = (sp.from.max(from), sp.to.min(to));
                        if b < a {
                            continue;
                        }
                        let color = sp.color.unwrap_or(c.accent);
                        // On bands, or for a span of one sample, it covers half a step either
                        // side of its samples.
                        let (fa, fb) = if xm.bands || a == b {
                            let (fa, fb) = (xm.frac(a as f64 - 0.5), xm.frac(b as f64 + 0.5));
                            (fa.min(fb).max(0.0), fa.max(fb).min(1.0))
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

                let curve = if stepped && !decimated {
                    Curve::Stepped
                } else if smooth && !decimated {
                    Curve::Smooth
                } else {
                    Curve::Straight
                };

                // Where each shown line ends, and its values on the hovered sample.
                let mut ends = Vec::new();
                let mut rings = Vec::new();
                for (si, ser) in series.iter().enumerate() {
                    if !shown[si] || ser.values.is_empty() || ser.bars {
                        continue;
                    }
                    let sc = scale(ser.end_axis);
                    let color = colors[si];
                    if let Some((hi, lo)) = active_span.clone().and_then(|span| ser.read(span)) {
                        // A band rings both of its bounds.
                        for (nth, v) in [Some(hi), lo].into_iter().flatten().enumerate() {
                            rings.push((si, nth, sc.y(v, pad_y, inner_h), color));
                        }
                    }
                    let last = ser.values.len() - 1;
                    // A decimated line ends on its last bucket's extreme, not on the last value.
                    if ser.lower.is_none() && ser.present(last) && last == to && !decimated {
                        ends.push((
                            si,
                            xm.frac(last as f64),
                            sc.y(ser.values[last], pad_y, inner_h),
                            color,
                        ));
                    }
                }

                // The lines, areas, bands and bars, made again only when what they are drawn
                // from changes: the values in view, the window, the series shown and lit, the
                // scales and the colours, and for bars the hovered sample, whose bar is lit. A
                // pointer moving over a line does not make its buckets again.
                let scales: Vec<Scale> = series.iter().map(|s| scale(s.end_axis).clone()).collect();
                let any_bars = series.iter().zip(&shown).any(|(s, on)| *on && s.bars);
                let dark = t.scheme.is_dark();
                let looks: Vec<SeriesLook> = (0..n_series)
                    .map(|si| SeriesLook {
                        color: colors[si],
                        area: theme.area_of(colors[si]),
                        faded: faded(si),
                        line_in: draw_in(t, si),
                        mark_in: mark_in(t, si, 0.0, 0.0),
                        area_in: mark_in(t, 4, 0.0, 0.0),
                    })
                    .collect();
                let version = {
                    let mut hs = DefaultHasher::new();
                    (from, to, curve, decimated, xm.rtl, xm.bands, dark, &shown).hash(&mut hs);
                    (h.to_bits(), stroke_width.to_bits(), time.as_ref()).hash(&mut hs);
                    if any_bars {
                        active_idx.is_some().hash(&mut hs);
                    }
                    for (si, ser) in series.iter().enumerate() {
                        if !shown[si] {
                            continue;
                        }
                        let look = &looks[si];
                        (ser.bars, ser.area, ser.dashed, look.faded).hash(&mut hs);
                        for c in [
                            Some(look.color),
                            ser.negative,
                            Some(look.area.0),
                            Some(look.area.1),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            [c.r, c.g, c.b, c.a].map(f32::to_bits).hash(&mut hs);
                        }
                        let sc = &scales[si];
                        for v in sc.ticks.iter().chain([&sc.top]) {
                            hs.write_u64(v.to_bits());
                        }
                        for vals in std::iter::once(&ser.values).chain(ser.lower.as_ref()) {
                            for v in &vals[window(vals)] {
                                hs.write_u64(v.to_bits());
                            }
                        }
                    }
                    hs.finish()
                };
                let drawn_from = Drawing {
                    key: key.clone(),
                    series: Rc::clone(&series),
                    shown: shown.clone(),
                    scales: scales.clone(),
                    looks: looks.clone(),
                    xm,
                    plan: plan.clone(),
                    curve,
                    decimated,
                    h,
                    stroke_width,
                    bars_dimmed: active_idx.is_some(),
                    dark,
                };
                plot = plot.child(memo(format!("{key}:lines"), version, move || {
                    drawn_from.layers()
                }));
                // Draw the hovered bar outside `{key}:lines` so sliding the pointer across
                // samples never invalidates the memoised lines, areas, bands or bar paths.
                if any_bars
                    && !decimated
                    && let Some(i) = active_idx
                {
                    let half = VIEW_W * xm.step() * 0.32;
                    for (si, ser) in series.iter().enumerate() {
                        if !shown[si] || !ser.bars || !ser.present(i) {
                            continue;
                        }
                        let sc = &scales[si];
                        let zero = sc.y(0.0, pad_y, inner_h);
                        let v = ser.values[i];
                        let x = xm.x(i);
                        let (x0, x1) = ((x - half).max(0.0), (x + half).min(VIEW_W));
                        let y = sc.y(v, pad_y, inner_h);
                        let (top, bottom) = (y.min(zero), y.max(zero) + 0.5);
                        let mut lit = Path::new();
                        lit.move_to(Point::new(x0, top));
                        lit.line_to(Point::new(x1, top));
                        lit.line_to(Point::new(x1, bottom));
                        lit.line_to(Point::new(x0, bottom));
                        lit.close();
                        let color = looks[si].color;
                        let lit_fill = if v < 0.0 {
                            ser.negative.unwrap_or(color)
                        } else {
                            color
                        };
                        plot = plot.child(
                            path(lit)
                                .key(format!("{key}:bars-lit:{si}"))
                                .view_box_stretched(view)
                                .absolute()
                                .left(0.0)
                                .top(0.0)
                                .w_full()
                                .h(h)
                                .a11y_hidden(true)
                                .opacity(if looks[si].faded { FADED } else { 1.0 })
                                .path_fill(lit_fill.with_alpha(0.9)),
                        );
                    }
                }
                // Reference levels: a dashed hairline across, the label at its end.
                for (i, r) in references.iter().enumerate() {
                    let y = scale(r.end_axis).y(r.value, pad_y, inner_h);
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
                                let mark = el()
                                    .key(mark_key)
                                    .absolute()
                                    .left(0.0)
                                    .top(0.0)
                                    .w_full()
                                    .h(h)
                                    .a11y_hidden(true)
                                    .opacity(opacity)
                                    .animate(quick(t))
                                    .child(
                                        el().absolute()
                                            .start_frac(f)
                                            .margin_start(-r)
                                            .top(y - r)
                                            .size(r * 2.0, r * 2.0)
                                            .radius(r)
                                            .fill(colors[si])
                                            .border(1.5, c.raised)
                                            .animate(quick(t)),
                                    )
                                    .child(
                                        slot_at(
                                            f,
                                            0.12,
                                            -r,
                                            row().top(tag_top).w(slot).child(tag),
                                            slot,
                                        )
                                        .animate(quick(t)),
                                    );
                                plot = plot.child(mark);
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
                        let r = 2.5f32;
                        // On a bucket, the crosshair stands at its middle, where its mean is
                        // drawn.
                        let f = match &active_span {
                            Some(span) if decimated => {
                                xm.frac((span.start + span.end - 1) as f64 / 2.0)
                            }
                            _ => xm.frac(idx as f64),
                        };
                        let mut anchor = el()
                            .key(format!("{key}:xhair"))
                            .absolute()
                            .start_frac(f.clamp(0.0, 1.0))
                            .top(0.0)
                            .w(0.0)
                            .h(h)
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
                                    .border(1.25, color)
                                    .opacity(if faded(si) { FADED } else { 1.0 })
                                    .animate(slip_spring()),
                            );
                        }
                        plot = plot.child(anchor);
                        if tooltip {
                            let rows = readout(
                                cx,
                                &theme,
                                &key,
                                &series,
                                &colors,
                                &shown,
                                emphasis,
                                active_span.clone().unwrap_or(idx..idx + 1),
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
                    // Idle: a dot marks where each line ends.
                    _ => {
                        let r = 3.5f32;
                        for (si, f, y, color) in ends {
                            let dot = el()
                                .key(format!("{key}:end:{si}"))
                                .absolute()
                                .start_frac(f.clamp(0.0, 1.0))
                                .margin_start(-r)
                                .top(y - r)
                                .size(r * 2.0, r * 2.0)
                                .radius(r)
                                .fill(color)
                                .border(1.5, c.raised)
                                .opacity(if faded(si) { FADED } else { 1.0 })
                                .animate(quick(t))
                                .enter(lands_with_line(t, si).scale(0.3));
                            plot = plot.child(dot);
                        }
                    }
                }

                // The strip over the plot that the pointer reads: it finds the sample under the
                // pointer from where it is across, a bucket's first sample over buckets, so a
                // chart of any length is one element. Pressable samples that tools list (a select
                // over samples drawn one by one), or a select with no hover to read the sample
                // from, take a column each instead, at most `MAX_COLUMNS` of them. With a zoom the
                // strip brushes too.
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
                    let view = from..to + 1;
                    // The sample `f` of the way across from the start edge stands for.
                    let sample_at: Rc<dyn Fn(f32) -> usize> = {
                        let time = time.clone();
                        Rc::new(move |f| sample_under(xm, f, time.as_ref()))
                    };
                    let columns_wanted = on_select.is_some() && (!decimated || on_hover.is_none());
                    if columns_wanted {
                        let n = xm.len();
                        let columns = n.min(MAX_COLUMNS);
                        // Over buckets, a column a bucket, which stands for its first sample, so
                        // every bucket drawn can be pointed at.
                        let mut next_bucket = from;
                        let count = if decimated { usize::MAX } else { columns };
                        for col_i in 0..count {
                            let (i, share) = if decimated {
                                if next_bucket > to {
                                    break;
                                }
                                let span = plan.span(next_bucket, &view);
                                next_bucket = span.end;
                                let edges = if xm.bands {
                                    0
                                } else {
                                    usize::from(span.start == from)
                                        + usize::from(span.end == to + 1)
                                };
                                (span.start, span.len() as f32 - 0.5 * edges as f32)
                            } else {
                                let i = column_sample(from, n, col_i);
                                let edge =
                                    columns == n && !xm.bands && (col_i == 0 || col_i + 1 == n);
                                (i, if edge { 0.5 } else { 1.0 })
                            };
                            let mut col_hit = el()
                                .key(format!("{key}:hit:{i}"))
                                .w(0.0)
                                .grow(share)
                                .h_full();
                            if let Some(name) = column_names.get(col_i) {
                                col_hit = col_hit.role(Role::Button).label(name.clone());
                            }
                            if let Some(on_h) = &on_hover {
                                let f = Rc::clone(on_h);
                                col_hit = col_hit.on_hover_with(move |s, a, over| {
                                    if over {
                                        f(s, a, Some(i));
                                    }
                                });
                            }
                            let sel = on_select.clone();
                            col_hit = col_hit.on_press_with(move |s, a| match zoom_get {
                                Some(get) if a.clicks() >= 2 => get(s).reset(),
                                _ => match &sel {
                                    Some(f) => f(s, a, i),
                                    None => a.view_unchanged(),
                                },
                            });
                            hit_strip = hit_strip.child(col_hit);
                        }
                    } else {
                        if let Some(on_h) = &on_hover {
                            let (f, sample_at, now) =
                                (Rc::clone(on_h), Rc::clone(&sample_at), active_idx);
                            // Other samples under a pointer at rest (new data, another window)
                            // are read again; the keys' sample stays until the pointer moves.
                            let mut reads = DefaultHasher::new();
                            (from, to, xm.bands, xm.rtl, time.as_ref()).hash(&mut reads);
                            hit_strip = hit_strip.pointer_reads(reads.finish());
                            hit_strip = hit_strip.on_pointer_move_with(move |s, a, at| {
                                let w = a.box_size().map_or(0.0, |b| b.w);
                                let f_at = if w > 0.0 { at.x / w } else { 0.0 };
                                let i = sample_at(if xm.rtl { 1.0 - f_at } else { f_at });
                                if now == Some(i) {
                                    a.view_unchanged();
                                } else {
                                    f(s, a, Some(i));
                                }
                            });
                        }
                        if let Some(get) = zoom_get {
                            // Everything shows again under a pointer that has not moved: the
                            // sample it was on is not where it was, so the next move reads it.
                            let f = on_hover.clone();
                            hit_strip = hit_strip.on_press_with(move |s, a| {
                                if a.clicks() >= 2 {
                                    get(s).reset();
                                    if let Some(f) = &f {
                                        f(s, a, None);
                                    }
                                } else {
                                    a.view_unchanged();
                                }
                            });
                        }
                    }
                    // A click on the strip selects where it is let go, as long as it is let go on
                    // the strip and did not move off its sample (then it brushed). A brush that
                    // zooms reads the sample under the pointer again in the window it shows; one
                    // let go off the strip lets go of the sample, as the pointer is not over it.
                    let strip_select = on_select.clone().filter(|_| !columns_wanted);
                    let strip_hover = on_hover.clone().filter(|_| !columns_wanted);
                    if zoom_get.is_some() || strip_select.is_some() {
                        let time = time.clone();
                        hit_strip = hit_strip.on_drag_with(move |s, a, e: DragEvent| {
                            let across = |x: f32| {
                                let f = if e.size.w > 0.0 { x / e.size.w } else { 0.0 };
                                if e.rtl { 1.0 - f } else { f }
                            };
                            let f = across(e.at.x);
                            let inside = (0.0..e.size.w).contains(&e.at.x)
                                && (0.0..e.size.h).contains(&e.at.y);
                            let end = e.phase == DragPhase::End;
                            let mut changed = match zoom_get {
                                Some(get) => {
                                    let brushed =
                                        get(s).brush_drag(e.phase, xm.index_at(f), max_len);
                                    let (a0, b0) = get(s).span(max_len);
                                    if let Some(on_h) = &strip_hover
                                        && brushed
                                        && inside
                                        && (a0, b0) != (from, to)
                                    {
                                        let shown = XMap {
                                            from: a0,
                                            to: b0,
                                            ..xm
                                        };
                                        on_h(s, a, Some(sample_under(shown, f, time.as_ref())));
                                    }
                                    brushed
                                }
                                None => false,
                            };
                            if let Some(on_h) = &strip_hover
                                && end
                                && !inside
                            {
                                on_h(s, a, None);
                                changed = true;
                            }
                            if let Some(sel) = &strip_select
                                && end
                                && inside
                            {
                                let i = sample_at(f);
                                if sample_at(across(e.at.x - e.dx)) == i {
                                    sel(s, a, i);
                                    changed = true;
                                }
                            }
                            if !changed {
                                a.view_unchanged();
                            }
                        });
                    }
                    if let Some(on_h) = on_hover {
                        // The keyboard reads the samples as the pointer does: the arrows step the
                        // crosshair, Home and End go to the ends of the view, Escape lets go.
                        let f = Rc::clone(&on_h);
                        let now = active_idx;
                        // Over buckets the arrows step a bucket at a time, to its first sample.
                        let step_plan = decimated.then(|| plan.clone());
                        let view = from..to + 1;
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
                                            Some(i) => match &step_plan {
                                                Some(p) if forward => p.span(i, &view).end.min(to),
                                                Some(p) => {
                                                    let here = p.span(i, &view).start;
                                                    if here > from {
                                                        p.span(here - 1, &view).start
                                                    } else {
                                                        from
                                                    }
                                                }
                                                None if forward => (i + 1).min(to),
                                                None => i.saturating_sub(1).max(from),
                                            },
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
                        if let Some(words) = &hover_value {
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
                        cx,
                        &key,
                        &series,
                        &colors,
                        &shown,
                        &z,
                        get,
                        zoom_label,
                        words,
                        max_len,
                        xm.rtl,
                        time.as_ref(),
                        insets,
                    ));
                }
                body
            },
        )
    }
}

/// `slot`, a row `w` wide hung from the place `f` of the way across the box it is in, from the
/// start edge: within `edge` of the start or the end edge it is held inside the box, `inset`
/// from the place and its content at that edge; elsewhere it is centred on the place.
fn slot_at<S: 'static>(f: f32, edge: f32, inset: f32, slot: El<S>, w: f32) -> El<S> {
    let (shift, justify) = if f < edge {
        (inset, Justify::Start)
    } else if f > 1.0 - edge {
        (-w - inset, Justify::End)
    } else {
        (-w * 0.5, Justify::Center)
    };
    slot.absolute()
        .start_frac(f.clamp(0.0, 1.0))
        .margin_start(shift)
        .justify(justify)
}

/// The sample the `c`-th of the columns over `n` samples from `from` stands for: each sample
/// while there are at most `MAX_COLUMNS`, else the middle of each `MAX_COLUMNS`-th of them.
fn column_sample(from: usize, n: usize, c: usize) -> usize {
    if n <= MAX_COLUMNS {
        from + c
    } else {
        from + (c * 2 + 1) * n / (MAX_COLUMNS * 2)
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
/// series with something over `span` (a sample, or a bucket): its swatch, name, value and
/// unit. The lit series' row is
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
    span: Range<usize>,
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
        let Some(value) = ser.written(cx, theme, span.clone()) else {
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
    let label = |f: f32, words: El<S>, at: El<S>| {
        slot_at(
            f,
            0.03,
            0.0,
            at.top(0.0).w(slot).h(x_h).align(Align::Center).child(words),
            slot,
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
            row(),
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
        // It glides with the crosshair.
        let at = row().key(format!("{key}:badge-at")).animate(slip_spring());
        track = track.child(label(f, badge, at));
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
    series: &Rc<[LineSeries]>,
    colors: &[Color],
    shown: &[bool],
    zoom: &ChartZoom,
    get: fn(&mut S) -> &mut ChartZoom,
    label: String,
    words: String,
    n: usize,
    rtl: bool,
    time: Option<&TimeAxis>,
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
    let lines: Vec<(usize, Color)> = series
        .iter()
        .enumerate()
        .filter(|(si, ser)| shown[*si] && !ser.bars && ser.lower.is_none() && ser.values.len() >= 2)
        .map(|(si, _)| (si, colors[si]))
        .collect();
    let nav_ver = {
        let mut hs = DefaultHasher::new();
        (n, rtl, time, shown).hash(&mut hs);
        for &(si, c) in &lines {
            [c.r, c.g, c.b, c.a].map(f32::to_bits).hash(&mut hs);
            series[si].values.len().hash(&mut hs);
            for v in &series[si].values {
                hs.write_u64(v.to_bits());
            }
        }
        hs.finish()
    };
    let series = Rc::clone(series);
    let time_owned = time.cloned();
    let sparklines = memo(format!("{key}:zoom:lines"), nav_ver, move || {
        let plan = BucketPlan::new(n, BUCKETS / 2, time_owned.as_ref());
        let mut group = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .w_full()
            .h(NAV_H)
            .a11y_hidden(true);
        for (si, color) in &lines {
            let values = series[*si].values.as_slice();
            let (lo, hi) = shown_bounds(std::iter::once(values));
            let y = |v: f64| {
                4.0 + (1.0 - ((v - lo) / (hi - lo)).clamp(0.0, 1.0) as f32) * (NAV_H - 8.0)
            };
            let mut line = Path::new();
            for run in runs(0..values.len(), |i| values[i].is_finite()) {
                let mut pts = bucket_points(
                    &buckets(run, &plan, |i| values[i]),
                    Pick::Both,
                    |i| full.x_at(i),
                    y,
                );
                if rtl {
                    pts.reverse();
                }
                line.move_to(pts[0]);
                for &p in &pts[1..] {
                    line.line_to(p);
                }
            }
            group = group.child(
                path(line)
                    .view_box_stretched(view)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h(NAV_H)
                    .path_stroke(color.with_alpha(0.55), 1.0)
                    .stroke_join(Join::Round)
                    .a11y_hidden(true),
            );
        }
        group
    });
    track = track.child(sparklines);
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
    fn a_window_held_while_the_data_gets_shorter_stays_inside_it() {
        let mut zoom = ChartZoom::default();
        zoom.show(10, 60);
        zoom.navigate(DragPhase::Start, 35.0 / 99.0, 0.01, 100);
        zoom.navigate(DragPhase::Move, 0.9, 0.01, 30);
        assert_eq!(zoom.span(30), (0, 29));
    }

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
        let plan = |per| BucketPlan { per, clock: None };
        let b = buckets(0..v.len(), &plan(100), |i| v[i]);
        assert_eq!(b.len(), 100);
        assert!(b.windows(2).all(|w| w[0].at < w[1].at), "in order");
        assert!(b.iter().any(|b| b.hi == (4321, 99.0)) && b.iter().any(|b| b.lo == (777, -50.0)));
        assert_eq!((b[0].at, b[99].at), (49.5, 9_949.5));
        // Both ends of a bucket are drawn where they are, the earlier first.
        let pts = bucket_points(&b[7..8], Pick::Both, |i| i as f32, |v| v as f32);
        assert_eq!(pts, [Point::new(706.0, 6.0), Point::new(777.0, -50.0)]);
        let pts = bucket_points(&b[43..44], Pick::Both, |i| i as f32, |v| v as f32);
        assert_eq!(pts[pts.len() - 1], Point::new(4321.0, 99.0));
        // A short run is a bucket a sample.
        let short = buckets(10..20, &plan(1), |i| v[i]);
        assert_eq!(short.len(), 10);
        assert!(short.iter().all(|b| b.lo == b.hi));
        assert_eq!(short[3].at, 13.0);
        // A year of hours in about 500 buckets: a day each, from midnight.
        let year = TimeAxis::new(20_454 * 86_400, 3600);
        let day = BucketPlan::new(8760, 500, Some(&year));
        assert_eq!((day.per, day.whole_days()), (24, true));
        assert_eq!(day.span(30, &(0..8760)), 24..48);
        // The first bucket in view starts where the view does.
        assert_eq!(day.span(30, &(26..8760)), 26..48);
        let late = TimeAxis::new(20_454 * 86_400 + 5 * 3600, 3600);
        let late = BucketPlan::new(8760, 500, Some(&late));
        assert_eq!(late.span(0, &(0..8760)), 0..19);
        assert_eq!(BucketPlan::new(1000, 500, None).per, 2);
    }

    #[test]
    fn buckets_keep_to_the_wall_clock_across_a_change_of_clocks() {
        // A day of hours a bucket, on a clock an hour ahead in winter and two in summer.
        let axis = TimeAxis::new(20_454 * 86_400 - 3600, 3600).offsets([
            (i64::MIN, 3600),
            (20_541 * 86_400 + 3600, 7200),
            (20_751 * 86_400 + 3600, 3600),
        ]);
        let plan = BucketPlan::new(8760, 500, Some(&axis));
        let all = 0..8760;
        let day = |d: i64| plan.span(axis.sample_at((20_454 + d) * 86_400), &all);
        // 29 March is 23 hours, a June day 24 from midnight, 25 October 25.
        assert_eq!(day(87).len(), 23);
        let june = day(165);
        assert_eq!(june.len(), 24);
        assert_eq!(axis.at(june.start).rem_euclid(86_400), 0, "from midnight");
        assert_eq!(day(297).len(), 25);
        let b = buckets(all, &plan, |i| i as f64);
        assert_eq!(b.len(), 365);
    }

    #[test]
    fn weekly_ticks_fall_on_mondays() {
        // 2026-06-01 is a Monday; ten weeks from a Wednesday before it.
        let start = 20_603 * 86_400;
        let (step, ticks) = time_ticks(start, start + 70 * 86_400, 9);
        assert_eq!(step, 1_209_600);
        assert!(!ticks.is_empty());
        for t in ticks {
            // Monday is day 4 of the week 1970-01-01 starts.
            assert_eq!((t / 86_400 - 4).rem_euclid(7), 0, "{:?}", civil(t / 86_400));
        }
    }

    #[test]
    fn a_change_of_clocks_keeps_the_wall_clock() {
        // Hourly samples in universal time across the spring change, 01:00 on 29 March 2026,
        // from one hour ahead to two, and back on 25 October.
        let mar29 = 20_541 * 86_400;
        let oct25 = 20_751 * 86_400;
        let axis = TimeAxis::new(mar29 - 3600, 3600).offsets([
            (mar29 + 3600, 7200),
            (oct25 + 3600, 3600),
            (i64::MIN, 3600),
        ]);
        // Midnight on the wall clock is the first sample; 01:00 the second; 02:00 is skipped,
        // so the third sample is 03:00.
        assert_eq!(axis.at(0), mar29);
        assert_eq!(axis.at(1), mar29 + 3600);
        assert_eq!(axis.at(2), mar29 + 3 * 3600);
        assert_eq!(axis.sample_at(mar29), 0);
        assert_eq!(
            axis.sample_at(mar29 + 2 * 3600),
            2,
            "the skipped hour starts at 03:00"
        );
        // The next midnight is 23 samples on: a day of 23 hours.
        assert_eq!(axis.sample_at(mar29 + 86_400), 23);
        // In October the clocks go back: 02:00 comes twice and the first is taken.
        let back =
            TimeAxis::new(oct25 - 7200, 3600).offsets([(oct25 + 3600, 3600), (i64::MIN, 7200)]);
        assert_eq!(back.at(0), oct25);
        assert_eq!(back.sample_at(oct25 + 2 * 3600), 2);
        assert_eq!(back.at(3), oct25 + 2 * 3600, "the same wall time again");
        assert_eq!(back.sample_at(oct25 + 86_400), 25, "a day of 25 hours");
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
        assert_eq!(price.written(&cx, &theme, 0..1).as_deref(), Some("0.125"));
        assert_eq!(
            price.written(&cx, &theme, 2..3),
            None,
            "a gap writes nothing"
        );
        assert_eq!(price.slot(&cx, &theme), 6);
        let band = LineSeries::new("P10–P90", [4.0, 6.0]).band([1.0, 2.5]);
        assert_eq!(band.written(&cx, &theme, 1..2).as_deref(), Some("2.5 – 6"));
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
