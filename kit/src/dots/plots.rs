//! [`TrendPlot`] and [`DotColumns`]: a series drawn from edge to edge, with no axis and no words
//! of its own, for a card that says the number in large type and has this under it.

use std::rc::Rc;
use std::sync::Arc;

use weft::motion::Motion;
use weft::{
    Act, Adjust, Cap, Color, Cursor, Cx, Direction, El, Gradient, GradientStop, Join, Key,
    KeyEvent, Path, Point, Rect, Role, el, path, shader,
};

use super::{FIELD_STEP, columns_shader, field_shader};
use crate::choice::Tone;
use crate::look::{Handler, draw_in, lands_with_line, quick, tone_color};

/// The most heights that reach a shader.
const MOST: usize = 48;
/// Room over the highest point and under the lowest one.
const OVER: f32 = 12.0;
const UNDER: f32 = 36.0;
/// Room after the last point, for the mark on it.
const AFTER: f32 = 28.0;
const VIEW_W: f32 = 1000.0;
const LINE: f32 = 2.0;

/// The lowest and highest of the finite `values`; opened up when they are one value.
fn bounds(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (lo, hi) = values
        .filter(|v| v.is_finite())
        .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    if lo > hi {
        (0.0, 1.0)
    } else if hi - lo < f64::EPSILON * hi.abs().max(1.0) {
        // Wide enough to be a difference between numbers of this size.
        let room = (hi.abs() * 1e-9).max(0.5);
        (lo - room, hi + room)
    } else {
        (lo, hi)
    }
}

/// The highest finite value over 0: what a full column stands for.
fn highest(values: &[f64]) -> f64 {
    values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(f64::MIN_POSITIVE, f64::max)
}

/// `values` with each one that is not a number taken from the one before it.
fn whole(mut values: Vec<f64>) -> Vec<f64> {
    let mut last = values
        .iter()
        .copied()
        .find(|v| v.is_finite())
        .unwrap_or(0.0);
    for v in &mut values {
        if v.is_finite() {
            last = *v;
        } else {
            *v = last;
        }
    }
    values
}

/// What the pointer and the keys read of a plot of `count` values.
struct Reading<S> {
    key: Key,
    label: String,
    words: Option<String>,
    count: usize,
    active: Option<usize>,
    /// Each value has a band of its own; otherwise the first and last are on the edges.
    bands: bool,
    on_hover: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> Reading<S> {
    /// The value at the share `across` from the start edge.
    fn at(across: f32, count: usize, bands: bool) -> usize {
        let last = count.saturating_sub(1);
        let x = if bands {
            (across * count as f32).floor()
        } else {
            (across * last as f32).round()
        };
        (x.max(0.0) as usize).min(last)
    }

    /// Makes `plot` the thing that is read: a slider over the values, named by the app.
    fn on(self, cx: &Cx, plot: El<S>) -> El<S> {
        let Reading {
            key,
            label,
            words,
            count,
            active,
            bands,
            on_hover,
        } = self;
        let mut plot = plot.key(key).label(label);
        if let Some(words) = words {
            plot = plot.value_text(words);
        }
        let Some(tell) = on_hover.filter(|_| count > 0) else {
            return plot.role(Role::Image);
        };
        let (moved, left, adjusted) = (Rc::clone(&tell), Rc::clone(&tell), Rc::clone(&tell));
        let now = active.unwrap_or(count - 1);
        plot.role(Role::Slider)
            .range(now as f64 + 1.0, 1.0, count as f64, 1.0)
            .focusable()
            .focus_ring(cx.theme().colors.focus_ring)
            .cursor(Cursor::Crosshair)
            .pointer_reads(count as u64)
            .on_pointer_move_with(move |s, a, at| {
                let w = a.box_size().map_or(0.0, |b| b.w);
                let across = if w > 0.0 { at.x / w } else { 0.0 };
                let across = if a.rtl() { 1.0 - across } else { across };
                let i = Self::at(across, count, bands);
                if active == Some(i) {
                    a.view_unchanged();
                } else {
                    moved(s, a, Some(i));
                }
            })
            .on_hover_with(move |s, a, over| {
                if over {
                    a.view_unchanged();
                } else {
                    left(s, a, None);
                }
            })
            .on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let next = match ev.key.as_str() {
                    "ArrowRight" | "ArrowLeft" if (ev.key == "ArrowRight") != a.rtl() => {
                        Some((now + 1).min(count - 1))
                    }
                    "ArrowRight" | "ArrowLeft" => Some(now.saturating_sub(1)),
                    "Home" => Some(0),
                    "End" => Some(count - 1),
                    "Escape" if active.is_some() => None,
                    _ => return false,
                };
                tell(s, a, next);
                true
            })
            .on_adjust_with(move |s, a, adjust| {
                let next = match adjust {
                    Adjust::Increment => now + 1,
                    Adjust::Decrement => now.saturating_sub(1),
                    // The first value is 1 to a tool.
                    Adjust::Set(v) if v.is_finite() => (v.round() - 1.0).max(0.0) as usize,
                    Adjust::Set(_) => return,
                };
                adjusted(s, a, Some(next.min(count - 1)));
            })
    }
}

macro_rules! plot_options {
    () => {
        /// The height in px. It is as wide as what holds it.
        pub fn height(mut self, px: f32) -> Self {
            if px.is_finite() {
                self.height = px.clamp(64.0, 800.0);
            }
            self
        }

        /// The tone it is drawn in (the accent unless set).
        pub fn tone(mut self, tone: Tone) -> Self {
            self.tone = tone;
            self
        }

        /// The value being read, which the app keeps from `on_hover`.
        pub fn active(mut self, index: Option<usize>) -> Self {
            self.active = index;
            self
        }

        /// What tools hear for the value being read (`"152.75 on Thursday"`).
        pub fn value_text(mut self, words: impl Into<String>) -> Self {
            self.words = Some(words.into());
            self
        }

        /// Runs with the index of the value the pointer or the arrow keys are on, and with
        /// `None` when they leave.
        pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
            self.on_hover = Some(Rc::new(f));
            self
        }
    };
}

/// A line from edge to edge over a wash and a field of dots that is brightest along it, with a
/// ring on the last value or the one being read. New values of the same count morph the line.
pub struct TrendPlot<S> {
    key: Key,
    label: String,
    values: Vec<f64>,
    baseline: Option<f64>,
    height: f32,
    tone: Tone,
    active: Option<usize>,
    words: Option<String>,
    on_hover: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> TrendPlot<S> {
    /// A plot named `label` of `values`, first to last. One that is not a number is drawn as the
    /// one before it.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
    ) -> TrendPlot<S> {
        TrendPlot {
            key: key.into(),
            label: label.into(),
            values: values.into_iter().collect(),
            baseline: None,
            height: 168.0,
            tone: Tone::Accent,
            active: None,
            words: None,
            on_hover: None,
        }
    }

    plot_options!();

    /// A dashed line at `value`: what the series is measured from.
    pub fn baseline(mut self, value: f64) -> Self {
        self.baseline = value.is_finite().then_some(value);
        self
    }

    /// Builds the plot.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let h = self.height;
        let key = self.key.as_str().to_owned();
        let color = tone_color(t, self.tone);
        let rtl = cx.direction() == Some(Direction::Rtl);
        let values = whole(self.values);
        let n = values.len();
        let (lo, hi) = bounds(values.iter().copied().chain(self.baseline));
        let y = |v: f64| OVER + (1.0 - (v - lo) / (hi - lo)) as f32 * (h - OVER - UNDER);
        let across = |i: usize| {
            if n > 1 {
                i as f32 / (n - 1) as f32
            } else {
                1.0
            }
        };
        let read = self.active.filter(|&i| i < n);

        let mut plot = el().h(h).grow(1.0).w(0.0);
        if n > 1 {
            let mut points: Vec<Point> = values
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let x = across(i) * VIEW_W;
                    Point::new(if rtl { VIEW_W - x } else { x }, y(v))
                })
                .collect();
            if rtl {
                points.reverse();
            }
            let mut line = Path::new();
            line.move_to(points[0]);
            for p in &points[1..] {
                line.line_to(*p);
            }
            let mut area = line.clone();
            area.line_to(Point::new(VIEW_W, h));
            area.line_to(Point::new(0.0, h));
            area.close();

            // The curve as the dots under it need it.
            let count = n.min(MOST);
            let heights = (0..count).map(|k| {
                let x = k as f32 / (count - 1) as f32 * (n - 1) as f32;
                let i = (x as usize).min(n - 2);
                let part = f64::from(x - i as f32);
                y(values[i] + (values[i + 1] - values[i]) * part)
            });
            let head = [
                count as f32,
                FIELD_STEP,
                read.map_or(-1.0, across),
                f32::from(u8::from(rtl)),
                color.r,
                color.g,
                color.b,
                color.a,
            ];
            let layer = |p: Path, name: &str| {
                path(p)
                    .key(format!("{key}:{name}"))
                    .view_box_stretched(Rect::new(0.0, 0.0, VIEW_W, h))
                    .path_morph(n as u64)
                    .path_round_corners(3.0)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h(h)
                    .animate(Motion::ease(0.22))
            };
            let wash = if t.scheme.is_dark() { 0.26 } else { 0.18 };
            let stroke = match read {
                // What comes after the value being read stands back.
                Some(i) => {
                    let after = color.with_alpha(color.a * 0.35);
                    let at = if rtl { 1.0 - across(i) } else { across(i) };
                    let (before, after) = if rtl { (after, color) } else { (color, after) };
                    split(90.0, at, before, at, after)
                }
                None => split(90.0, 0.0, color, 1.0, color),
            };
            plot = plot
                .child(
                    layer(area, "area")
                        .path_fill_gradient(split(
                            180.0,
                            OVER / h,
                            color.with_alpha(color.a * wash),
                            1.0,
                            color.with_alpha(0.0),
                        ))
                        .enter(lands_with_line(t, 0)),
                )
                .child(
                    shader(field_shader())
                        .key(format!("{key}:dots"))
                        .shader_values(head.into_iter().chain(heights))
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .w_full()
                        .h(h)
                        .enter(lands_with_line(t, 0)),
                )
                .child(
                    layer(line, "line")
                        .path_stroke_gradient(stroke, LINE)
                        .stroke_cap(Cap::Round)
                        .stroke_join(Join::Round)
                        .enter(draw_in(t, 0)),
                );
        }
        if n > 0 {
            let i = read.unwrap_or(n - 1);
            let at = y(values[i]);
            let (ring, dot) = (18.0, 8.0);
            // A move from value to value follows the pointer closely.
            let near = |e: El<S>, name: &str, wide: f32| {
                e.key(format!("{key}:{name}"))
                    .absolute()
                    .start_frac(across(i))
                    .margin_start(-wide * 0.5)
            };
            plot = plot
                .child(
                    near(el(), "drop", 1.0)
                        .top(at)
                        .size(1.0, h - at)
                        .linear_gradient(
                            180.0,
                            [
                                (0.0, color.with_alpha(color.a * 0.7)),
                                (1.0, color.with_alpha(0.0)),
                            ],
                        )
                        .enter(lands_with_line(t, 0)),
                )
                .child(
                    near(el(), "mark", ring)
                        .top(at - ring * 0.5)
                        .size(ring, ring)
                        .radius(ring * 0.5)
                        .fill(color.with_alpha(color.a * 0.22))
                        .center()
                        .child(
                            el().size(dot, dot)
                                .radius(dot * 0.5)
                                .fill(color)
                                .border(1.5, c.raised),
                        )
                        .enter(lands_with_line(t, 0)),
                );
        }

        let mut root = el().w_full().h(h);
        if let Some(value) = self.baseline {
            let mut line = Path::new();
            line.move_to(Point::new(0.0, 0.5));
            line.line_to(Point::new(VIEW_W, 0.5));
            root = root.child(
                path(line)
                    .key(format!("{key}:base"))
                    .view_box_stretched(Rect::new(0.0, 0.0, VIEW_W, 1.0))
                    .path_stroke(c.text_faint.with_alpha(0.6), 1.0)
                    .stroke_dash([3.0, 4.0])
                    .absolute()
                    .left(0.0)
                    .top((y(value) - 0.5).round())
                    .w_full()
                    .h(1.0)
                    .animate(quick(t)),
            );
        }
        let reading = Reading {
            key: self.key,
            label: self.label,
            words: self.words,
            count: n,
            active: read,
            bands: false,
            on_hover: self.on_hover,
        };
        root.child(
            weft::row()
                .w_full()
                .h(h)
                .child(reading.on(cx, plot))
                .child(el().w(AFTER).shrink(0.0)),
        )
    }
}

/// `from` until the share `a` of the box and `to` from `b`, towards `angle`.
fn split(angle: f32, a: f32, from: Color, b: f32, to: Color) -> Gradient {
    Gradient::Linear {
        angle,
        stops: Arc::from([
            GradientStop {
                offset: a.clamp(0.0, 1.0),
                color: from,
            },
            GradientStop {
                offset: b.clamp(0.0, 1.0),
                color: to,
            },
        ]),
    }
}

/// Columns on a board of dots, each lit as high as its value: amounts per hour, per day, per
/// step. The one being read stays bright while the others stand back.
pub struct DotColumns<S> {
    key: Key,
    label: String,
    values: Vec<f64>,
    top: Option<f64>,
    height: f32,
    tone: Tone,
    active: Option<usize>,
    words: Option<String>,
    on_hover: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> DotColumns<S> {
    /// Columns named `label` for `values`, at most 48; a value below 0 or that is not a number
    /// has none.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
    ) -> DotColumns<S> {
        DotColumns {
            key: key.into(),
            label: label.into(),
            values: values.into_iter().take(MOST).collect(),
            top: None,
            height: 120.0,
            tone: Tone::Accent,
            active: None,
            words: None,
            on_hover: None,
        }
    }

    plot_options!();

    /// The value of a full column (the highest value unless set).
    pub fn top(mut self, value: f64) -> Self {
        self.top = (value.is_finite() && value > 0.0).then_some(value);
        self
    }

    /// Builds the columns.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let color = tone_color(t, self.tone);
        let faint = t
            .colors
            .text_strong
            .with_alpha(if t.scheme.is_dark() { 0.10 } else { 0.08 });
        let n = self.values.len();
        let top = self.top.unwrap_or_else(|| highest(&self.values));
        let read = self.active.filter(|&i| i < n);
        let board = el().w_full().h(self.height);
        let board = if n == 0 {
            board
        } else {
            let head = [
                n as f32,
                read.map_or(-1.0, |i| i as f32),
                f32::from(u8::from(cx.direction() == Some(Direction::Rtl))),
                color.r,
                color.g,
                color.b,
                color.a,
                faint.r,
                faint.g,
                faint.b,
                faint.a,
            ];
            let heights = self.values.iter().map(|&v| {
                if v.is_finite() {
                    (v / top).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                }
            });
            board.child(
                shader(columns_shader())
                    .shader_values(head.into_iter().chain(heights))
                    .w_full()
                    .h(self.height),
            )
        };
        Reading {
            key: self.key,
            label: self.label,
            words: self.words,
            count: n,
            active: read,
            bands: true,
            on_hover: self.on_hover,
        }
        .on(cx, board)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_reads_the_nearest_value_or_the_band_it_is_in() {
        let line = |x| Reading::<()>::at(x, 5, false);
        assert_eq!((line(0.0), line(0.13), line(0.12), line(1.0)), (0, 1, 0, 4));
        let band = |x| Reading::<()>::at(x, 5, true);
        assert_eq!((band(0.0), band(0.19), band(0.21), band(1.0)), (0, 0, 1, 4));
        assert_eq!(line(-3.0), 0);
    }

    #[test]
    fn a_flat_series_and_gaps_have_a_place_to_be_drawn() {
        assert_eq!(bounds([2.0, 2.0].into_iter()), (1.5, 2.5));
        assert_eq!(bounds(std::iter::empty()), (0.0, 1.0));
        let (lo, hi) = bounds([1e16; 3].into_iter());
        assert_eq!((1e16 - lo) / (hi - lo), 0.5);
        assert_eq!(
            whole(vec![f64::NAN, 1.0, f64::NAN, 3.0]),
            [1.0, 1.0, 1.0, 3.0]
        );
    }

    #[test]
    fn the_highest_column_is_a_full_one() {
        assert_eq!(highest(&[1.0; 4]), 1.0);
        assert_eq!(highest(&[3.0, f64::INFINITY, 10.0]), 10.0);
        assert!(highest(&[0.0, -2.0]) > 0.0);
    }
}
