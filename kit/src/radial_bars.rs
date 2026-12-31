//! [`RadialBars`]: a ring for each value, one inside the other, on a whole or a half turn.

use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, Cursor, Cx, El, Gradient, GradientStop, Justify, Key, KeyEvent, Path,
    Point, Rect, Role, Transition, col, el, path, row, text,
};

use crate::chart_parts::{ChartBase, LegendEntry, chart_builders};
use crate::choice::{Axis, key_move};
use crate::data_theme::DataVariant;
use crate::donut_chart::step_slice;
use crate::look::{Handler, gentle, meter_track};

/// One ring of a [`RadialBars`].
#[derive(Clone, Debug, PartialEq)]
pub struct RadialItem {
    /// Its name, in the legend and in the middle while it is lit.
    pub label: String,
    /// Its value, not under zero.
    pub value: f64,
    /// Its colour, in place of the data theme's.
    pub color: Option<Color>,
}

impl RadialItem {
    /// A ring named `label` for `value` (0 for one that is not a finite number).
    pub fn new(label: impl Into<String>, value: f64) -> RadialItem {
        RadialItem {
            label: label.into(),
            value: if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            },
            color: None,
        }
    }

    /// Draws it in this colour.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

/// A few values as rings one inside the other, the first outermost, each as long as its value
/// against the largest or [`RadialBars::max_value`]. [`RadialBars::half`] draws them over half a
/// turn. The pointer over a ring (or over its legend entry) lights it and writes it in the
/// middle; so do the arrow keys, Home and End once the rings have the focus, and Escape puts it
/// out. It takes the shared chart parts: a header, the loading, error and empty states, and
/// legend toggles that hide rings.
///
/// For parts of a whole take a [`PieChart`](crate::PieChart), for one value a
/// [`Gauge`](crate::Gauge). Rings on one turn are longer the further out they are, so values
/// that are close are compared better as bars.
///
/// Keys: `{key}:rings`, `{key}:ring:{i}` and `{key}:legend`.
pub struct RadialBars<S = ()> {
    key: Key,
    label: String,
    items: Vec<RadialItem>,
    max_value: Option<f64>,
    size: f32,
    half: bool,
    center: Option<(String, String)>,
    show_legend: bool,
    active: Option<usize>,
    on_hover: Option<Handler<S, Option<usize>>>,
    base: ChartBase<S>,
}

impl<S: 'static> RadialBars<S> {
    /// Rings for `items`, named `label` for tools.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = RadialItem>,
    ) -> RadialBars<S> {
        RadialBars {
            key: key.into(),
            label: label.into(),
            items: items.into_iter().collect(),
            max_value: None,
            size: 168.0,
            half: false,
            center: None,
            show_legend: true,
            active: None,
            on_hover: None,
            base: ChartBase::default(),
        }
    }

    chart_builders!();

    /// The value of a ring that goes all the way (the largest value by default).
    pub fn max_value(mut self, max: f64) -> Self {
        self.max_value = (max.is_finite() && max > 0.0).then_some(max);
        self
    }

    /// Sets the diameter in px (default `168.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(96.0, 360.0);
        self
    }

    /// Draws the rings over the upper half of the turn, from the left to the right.
    pub fn half(mut self, on: bool) -> Self {
        self.half = on;
        self
    }

    /// Sets the value and the caption in the middle while no ring is lit.
    pub fn center(mut self, value: impl Into<String>, caption: impl Into<String>) -> Self {
        self.center = Some((value.into(), caption.into()));
        self
    }

    /// Shows or hides the legend beside the rings (default `true`).
    pub fn show_legend(mut self, on: bool) -> Self {
        self.show_legend = on;
        self
    }

    /// Lights the ring at this position; the others step back.
    pub fn active(mut self, idx: Option<usize>) -> Self {
        self.active = idx;
        self
    }

    /// Called with `Some(index)` when the pointer or a key lights a ring and `None` when it
    /// leaves the rings or the legend, or Escape is pressed.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the chart.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.base.theme();
        let n = self.items.len();
        let shown: Vec<bool> = (0..n).map(|i| !self.base.is_hidden(i)).collect();
        let colors: Vec<Color> = (0..n)
            .map(|i| {
                self.items[i]
                    .color
                    .unwrap_or_else(|| theme.series_color(t, i, n))
            })
            .collect();
        let written: Vec<String> = self
            .items
            .iter()
            .map(|it| theme.format_value(cx, it.value))
            .collect();
        let largest = self.items.iter().map(|it| it.value).fold(0.0, f64::max);
        let max = self.max_value.unwrap_or(largest);
        let active = self.active.filter(|&i| i < n && shown[i]);
        let rings = Rings::new(self.size, n, self.half);

        let legend = self.show_legend.then(|| {
            let entries = self
                .items
                .iter()
                .enumerate()
                .map(|(i, it)| {
                    LegendEntry::new(it.label.clone(), colors[i]).value(written[i].clone())
                })
                .collect();
            let mut legend = self
                .base
                .legend(format!("{}:legend", self.key), entries)
                .column(true)
                .active(active);
            if let Some(h) = &self.on_hover {
                let f = Rc::clone(h);
                legend = legend.on_hover(move |s, a, i| f(s, a, i));
            }
            legend.build(cx).grow(1.0)
        });
        let middle = match active {
            Some(i) => Some((written[i].clone(), self.items[i].label.clone())),
            None => self.center,
        };
        let said = self
            .items
            .iter()
            .zip(&written)
            .map(|(it, v)| format!("{}: {v}", it.label))
            .collect::<Vec<_>>()
            .join(", ");
        let key = self.key.as_str().to_string();
        let name = self.label.clone();
        let on_hover = self.on_hover;

        self.base.frame(
            cx,
            self.key,
            self.label,
            Role::Group,
            n == 0,
            rings.height(),
            move || {
                let c = &t.colors;
                let s = rings.size;
                let view = Rect::new(0.0, 0.0, s, s);
                let over = |e: El<S>| e.view_box(view).absolute().left(0.0).top(0.0).size(s, s);
                let mut plot = el()
                    .key(format!("{key}:rings"))
                    .role(Role::Image)
                    .label(name)
                    .value_text(said)
                    .size(s, rings.height())
                    .shrink(0.0)
                    .clip();
                for (i, item) in self.items.iter().enumerate() {
                    let r = rings.radius(i);
                    let mut arc = Path::new();
                    arc.arc(rings.middle(), r, r, rings.start(), rings.sweep());
                    let end = |whole: bool| if whole { Cap::Butt } else { Cap::Round };
                    plot = plot.child(
                        over(path(arc.clone()))
                            .path_stroke(meter_track(t).with_alpha(0.5), rings.band)
                            .stroke_cap(end(!rings.half)),
                    );
                    let share = if max > 0.0 {
                        (item.value / max).clamp(0.0, 1.0) as f32
                    } else {
                        0.0
                    };
                    if share <= 0.0 || !shown[i] {
                        continue;
                    }
                    let faint = match theme.variant {
                        DataVariant::Gradient => colors[i].with_alpha(colors[i].a * 0.5),
                        _ => colors[i],
                    };
                    let back = active.is_some_and(|on| on != i);
                    let wait = i.min(16) as f32 * t.motion.fast * 0.5;
                    plot = plot.child(
                        over(path(arc))
                            .key(format!("{key}:ring:{i}"))
                            .path_stroke_gradient(
                                rings.along(i, share, faint, colors[i]),
                                rings.band,
                            )
                            // A ring that closes has no end to round.
                            .stroke_cap(end(!rings.half && share >= 1.0))
                            .trim(0.0, share)
                            .opacity(if back { 0.3 } else { 1.0 })
                            .animate(gentle(t))
                            .enter(Transition::new(gentle(t).delay(wait)).draw(0.0)),
                    );
                }
                if let Some((value, caption)) = middle {
                    let (at, room) = rings.hole();
                    plot = plot.child(
                        col()
                            .absolute()
                            .left(at.x)
                            .top(at.y)
                            .size(room.0, room.1)
                            .align(Align::Center)
                            .justify(if rings.half {
                                Justify::End
                            } else {
                                Justify::Center
                            })
                            .gap(1.0)
                            .child(
                                text(value)
                                    .font_size(t.text.lg.size)
                                    .tabular_nums()
                                    .weight(t.text.weight.bold)
                                    .color(c.text_strong)
                                    .wrap(false),
                            )
                            .child(
                                text(caption)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted)
                                    .max_lines(1)
                                    .tooltip_when_cut(),
                            ),
                    );
                }
                if let Some(h) = on_hover {
                    let (enter, leave) = (Rc::clone(&h), Rc::clone(&h));
                    let on = shown.clone();
                    // The keys walk the rings that show.
                    let spans: Vec<(f32, f32)> = shown
                        .iter()
                        .map(|&on| if on { (0.0, 1.0) } else { (0.0, 0.0) })
                        .collect();
                    plot = plot
                        .focusable()
                        .cursor(if active.is_some() {
                            Cursor::Pointer
                        } else {
                            Cursor::Default
                        })
                        .on_pointer_move_with(move |st, a, at| {
                            let hit = rings.at(at).filter(|&i| on[i]);
                            if hit == active {
                                a.view_unchanged();
                            } else {
                                enter(st, a, hit);
                            }
                        })
                        .on_hover_with(move |st, a, over| {
                            if !over {
                                leave(st, a, None);
                            }
                        })
                        .on_key_with(move |st, a: &mut Act, ev: &KeyEvent| {
                            if ev.key == "Escape" {
                                h(st, a, None);
                                return active.is_some();
                            }
                            let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                                return false;
                            };
                            let to = step_slice(&spans, active, mv);
                            if to.is_some() {
                                h(st, a, to);
                            }
                            to.is_some()
                        });
                }
                let body = row().w_full().align(Align::Center).gap(18.0).child(plot);
                match legend {
                    Some(legend) => body.child(legend),
                    None => body,
                }
            },
        )
    }
}

/// Where the rings are on a board `size` px across.
#[derive(Clone, Copy, Debug)]
struct Rings {
    size: f32,
    n: usize,
    /// How wide a ring is.
    band: f32,
    half: bool,
}

/// Between two rings, in px.
const APART: f32 = 3.0;

impl Rings {
    fn new(size: f32, n: usize, half: bool) -> Rings {
        // The middle keeps two fifths of the turn's radius for its words, half of it where the
        // words stand in half a hole.
        let rings = if half { 0.5 } else { 0.6 };
        let room = size * 0.5 * rings / n.max(1) as f32;
        Rings {
            size,
            n,
            band: (room - APART).clamp(2.0, 14.0),
            half,
        }
    }

    /// How high the board is: half a turn ends under the round ends of its rings.
    fn height(&self) -> f32 {
        if self.half {
            (self.size + self.band) * 0.5
        } else {
            self.size
        }
    }

    fn middle(&self) -> Point {
        Point::new(self.size * 0.5, self.size * 0.5)
    }

    /// The radius of the middle of ring `i`, the first outermost.
    fn radius(&self, i: usize) -> f32 {
        ((self.size - self.band) * 0.5 - i as f32 * (self.band + APART)).max(0.5)
    }

    /// Radians clockwise from the right.
    fn start(&self) -> f32 {
        if self.half { -PI } else { -PI * 0.5 }
    }

    fn sweep(&self) -> f32 {
        if self.half { PI } else { TAU }
    }

    /// From `foot` at the start of ring `i` to `tip` at `share` of its way.
    fn along(&self, i: usize, share: f32, foot: Color, tip: Color) -> Gradient {
        // The turn begins before the round end at the foot, which would else take the colour
        // of the tip.
        let lead = if share < 1.0 || self.half {
            self.band * 0.5 / self.radius(i) + 0.02
        } else {
            0.0
        };
        let stop = |offset: f32, color: Color| GradientStop {
            offset: offset.clamp(0.0, 1.0),
            color,
        };
        Gradient::Conic {
            center: Point::new(0.5, 0.5),
            // Degrees clockwise from up.
            angle: (self.start() - lead).to_degrees() + 90.0,
            stops: [
                stop(lead / TAU, foot),
                stop((lead + share * self.sweep()) / TAU, tip),
            ]
            .into(),
        }
    }

    /// The ring under `at`, with half the room between two of them on either side.
    fn at(&self, at: Point) -> Option<usize> {
        let m = self.middle();
        let from_rim = self.size * 0.5 - (at.x - m.x).hypot(at.y - m.y) + APART * 0.5;
        let i = (from_rim / (self.band + APART)).floor();
        (i >= 0.0 && (i as usize) < self.n && at.y <= self.height()).then_some(i as usize)
    }

    /// The box the words in the middle have: its corner and its size.
    fn hole(&self) -> (Point, (f32, f32)) {
        let r = (self.radius(self.n.saturating_sub(1)) - self.band * 0.5 - 4.0).max(0.0);
        let m = self.middle();
        // In a round hole the words' box is as wide as the hole is a little off its middle.
        let wide = r * 0.92;
        // On half a turn they stand on the line the rings end at.
        let high = if self.half {
            r + self.band * 0.5
        } else {
            r * 2.0
        };
        (Point::new(m.x - wide, m.y - r), (wide * 2.0, high))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_under_the_pointer_is_the_one_drawn_there() {
        for half in [false, true] {
            for n in [1, 3, 5, 9] {
                let rings = Rings::new(168.0, n, half);
                let m = rings.middle();
                for i in 0..n {
                    // On the ring, just inside its two edges, straight up from the middle.
                    for off in [-0.45, 0.0, 0.45] {
                        let r = rings.radius(i) + off * rings.band;
                        assert_eq!(rings.at(Point::new(m.x, m.y - r)), Some(i), "{n} {half}");
                    }
                }
                assert_eq!(rings.at(m), None, "{n} {half}");
                assert_eq!(rings.at(Point::new(0.0, 0.0)), None, "{n} {half}");
            }
        }
    }

    #[test]
    fn rings_stay_on_the_board() {
        for n in 1..12 {
            let rings = Rings::new(168.0, n, false);
            assert!(rings.radius(0) + rings.band * 0.5 <= 84.0 + 1e-3);
            assert!(rings.radius(n - 1) - rings.band * 0.5 > 20.0, "{n}");
        }
    }
}
