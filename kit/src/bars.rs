//! The plot [`BarChart`](crate::BarChart) and [`StackedBarChart`](crate::StackedBarChart) share:
//! bars that stand or lie, alone, in pieces or side by side, that grow in when they are new, are
//! hatched while their value is not settled, and are read along a line to the value axis.

use std::rc::Rc;

use weft::{
    Align, Color, Cursor, Cx, Direction, El, Family, Justify, Path, Point, Rect, Role, Transition,
    col, el, path, row, text,
};

use crate::background::lines_path;
use crate::choice::{Axis, Move, key_move};
use crate::containers::RollingText;
use crate::data_theme::DataTheme;
use crate::look::{Handler, Press, Pressing, gentle, hover, pressable, quick, scaled};

/// How a [`StackedBarChart`](crate::StackedBarChart) puts its series together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarLayout {
    /// One on another, so a bar is as long as their sum.
    #[default]
    Stacked,
    /// Side by side, so each is compared with the others.
    Grouped,
    /// Each as its share of the sum, so every bar is as long as the plot.
    Share,
}

/// The order in which the bars of a chart grow in when it comes into view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarEntrance {
    /// One after another from the first.
    #[default]
    Start,
    /// One after another from the last.
    End,
    /// From the middle to both ends.
    Middle,
    /// From both ends to the middle.
    Edges,
    /// All at once.
    Together,
    /// They do not grow in: they are there.
    Still,
}

impl BarEntrance {
    /// How many bars go before bar `i` of `n`; `None` when nothing grows.
    fn order(self, i: usize, n: usize) -> Option<usize> {
        let to_end = n.saturating_sub(i + 1);
        let from_end = i.min(to_end);
        match self {
            BarEntrance::Start => Some(i),
            BarEntrance::End => Some(to_end),
            BarEntrance::Middle => Some((n.saturating_sub(1) / 2).saturating_sub(from_end)),
            BarEntrance::Edges => Some(from_end),
            BarEntrance::Together => Some(0),
            BarEntrance::Still => None,
        }
    }
}

/// One bar.
pub(crate) struct Bar {
    pub(crate) key: String,
    /// Its colours from its foot to its tip, with how much of it each takes.
    pub(crate) pieces: Vec<(Color, f64)>,
    /// How much of the value axis it covers, 0 to 1.
    pub(crate) share: f32,
}

/// The bars of one category.
pub(crate) struct Group {
    pub(crate) key: String,
    pub(crate) label: String,
    /// Written at the tip of the bar.
    pub(crate) words: Option<String>,
    /// What tools hear of its values.
    pub(crate) said: String,
    pub(crate) bars: Vec<Bar>,
    /// Its value is not settled yet, so its bars are hatched.
    pub(crate) estimated: bool,
}

/// How the bars of a standing chart sit in it, in px.
pub(crate) struct Fit {
    /// Between two categories.
    pub(crate) gap: f32,
    /// At the two ends of the plot.
    pub(crate) inset: f32,
    /// At each side of a category's bars.
    pub(crate) pad: f32,
    /// The widest a bar is.
    pub(crate) thick: f32,
    /// Over the longest bar, for the words at its tip.
    pub(crate) head: f32,
}

/// The bar that is read: a line from its tip to the value axis, where its value is written.
pub(crate) struct Trace {
    /// What the values are, over the figure.
    pub(crate) caption: String,
    /// The bar that is read.
    pub(crate) at: usize,
    /// The value of every bar, as it is written.
    pub(crate) words: Vec<String>,
}

/// The plot of a bar chart.
pub(crate) struct Bars<S> {
    pub(crate) key: String,
    pub(crate) groups: Vec<Group>,
    pub(crate) height: f32,
    pub(crate) fit: Fit,
    /// The bars lie, a category to a row.
    pub(crate) lying: bool,
    pub(crate) entrance: BarEntrance,
    pub(crate) active: Option<usize>,
    pub(crate) trace: Option<Trace>,
    pub(crate) on_hover: Option<Handler<S, Option<usize>>>,
    pub(crate) on_select: Option<Handler<S, usize>>,
}

/// Between the bars of one category, in px.
const APART: f32 = 2.0;
/// How strong the bars are that are not read.
const BACK: f32 = 0.32;

/// How high the row of a category of `bars` lying bars is, before the text is scaled.
pub(crate) fn lying_row(bars: usize) -> f32 {
    if bars > 1 {
        bars as f32 * 14.0 + 10.0
    } else {
        32.0
    }
}

impl<S: 'static> Bars<S> {
    /// Builds the plot with the names of its categories.
    pub(crate) fn build(mut self, cx: &Cx, theme: &DataTheme) -> El<S> {
        let t = cx.theme();
        let trace = self.trace.take();
        let plot = if self.lying {
            self.rows(cx, theme, trace.as_ref().map(|tr| tr.at))
        } else {
            self.columns(cx, theme, trace.as_ref())
        };
        match trace {
            Some(trace) => {
                let label = self.groups.get(trace.at).map(|g| g.label.clone());
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(readout(cx, &self.key, trace, label.unwrap_or_default()))
                    .child(plot)
            }
            None => plot,
        }
    }

    /// Bars that stand on the names of their categories.
    fn columns(&self, cx: &Cx, theme: &DataTheme, trace: Option<&Trace>) -> El<S> {
        let t = cx.theme();
        let (h, fit) = (self.height, &self.fit);
        let room = (h - fit.head).max(1.0);
        let long = |share: f32| {
            if share > 0.0 {
                (share * room).max(3.0)
            } else {
                0.0
            }
        };
        // The values are written at the start of the plot when they are read there.
        let gutter = trace.map_or(0.0, |tr| {
            widest(cx, theme, &tr.words) + 2.0 * BADGE_PAD + fit.gap * 0.5
        });
        let hatch = self.hatch(fit.thick, h);

        let mut bars = row()
            .w_full()
            .h(h)
            .align(Align::End)
            .gap(fit.gap)
            .pad_xy(fit.inset, 0.0)
            .pad_start(gutter + fit.inset);
        let mut names = row()
            .w_full()
            .gap(fit.gap)
            .pad_xy(fit.inset, 0.0)
            .pad_start(gutter + fit.inset);
        let n = self.groups.len();
        for (i, g) in self.groups.iter().enumerate() {
            let lit = self.active == Some(i);
            let order = self.entrance.order(i, n);
            let mut slot = self
                .slot(cx, i, col(), trace.is_some())
                .w(0.0)
                .grow(1.0)
                .h(h)
                .pad_xy(fit.pad, 0.0)
                .align(Align::Center)
                .gap(4.0)
                .child(el().grow(1.0));
            if let Some(words) = &g.words {
                slot = slot.child(tip_words(cx, theme, words, lit, order));
            }
            let back = trace.is_some_and(|tr| tr.at != i);
            let bar = |b: &Bar| {
                let len = long(b.share);
                self.bar(cx, theme, g, b, order, (0.0, len), &hatch)
                    .h(len)
                    .opacity(if back { BACK } else { 1.0 })
            };
            slot = slot.child(match g.bars.as_slice() {
                [one] => bar(one).w_full().max_w(fit.thick),
                many => row()
                    .w_full()
                    .align(Align::End)
                    .justify(Justify::Center)
                    .gap(APART)
                    .children(
                        many.iter()
                            .map(|b| bar(b).w(0.0).grow(1.0).max_w(fit.thick)),
                    ),
            });
            bars = bars.child(slot);
            names = names.child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .center()
                    .child(name(cx, theme, &g.label, lit).min_w(0.0)),
            );
        }

        let mut plot = el().w_full().h(h);
        if theme.grid.horizontal() {
            plot = plot.children((0..4).map(|i| {
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(i as f32 / 3.0 * (h - 1.0))
                    .h(1.0)
                    .fill(theme.grid_color(t))
            }));
        }
        plot = plot.child(bars);
        if let Some(tr) = trace
            && let Some(g) = self.groups.get(tr.at)
            && let Some(b) = g.bars.first()
        {
            let words = tr.words.get(tr.at).cloned().unwrap_or_default();
            plot = plot.child(trace_line(
                cx,
                theme,
                &self.key,
                h - long(b.share),
                gutter - fit.gap * 0.5,
                words,
            ));
        }
        col()
            .w_full()
            .gap(t.spacing.s2)
            .child(self.reached(cx, plot))
            .child(names)
    }

    /// Bars that lie, each in the row of its category's name.
    fn rows(&self, cx: &Cx, theme: &DataTheme, read: Option<usize>) -> El<S> {
        let t = cx.theme();
        let n = self.groups.len();
        let high = self.height / n.max(1) as f32;
        let gap = t.spacing.s2;
        // As wide as they are while lit.
        let weight = t.text.weight.semibold;
        let named = self
            .groups
            .iter()
            .map(|g| {
                cx.measure_text(&g.label, theme.tick_size(t), weight, Family::Text, None)
                    .width
            })
            .fold(0.0_f32, f32::max)
            .ceil()
            .min(scaled(t, 132.0));
        let written: Vec<String> = self.groups.iter().filter_map(|g| g.words.clone()).collect();
        let after = if written.is_empty() {
            0.0
        } else {
            widest(cx, theme, &written) + 6.0
        };
        let reach = cx.size().0;
        let hatch = self.hatch(reach, high);
        let mut plot = el().w_full().h(self.height);
        // The lines at the values stand here, as the axis lies.
        if theme.grid.horizontal() {
            plot = plot.child(
                row()
                    .absolute()
                    .start(gap + named + gap)
                    .end(gap + after)
                    .top(0.0)
                    .bottom(0.0)
                    .justify(Justify::SpaceBetween)
                    .children((0..4).map(|_| el().w(1.0).h_full().fill(theme.grid_color(t)))),
            );
        }
        let mut list = col().w_full();
        for (i, g) in self.groups.iter().enumerate() {
            let lit = self.active == Some(i);
            let order = self.entrance.order(i, n);
            let back = read.is_some_and(|at| at != i);
            let count = g.bars.len().max(1) as f32;
            let thick = if g.bars.len() > 1 {
                ((high - 8.0 - APART * (count - 1.0)) / count).max(2.0)
            } else {
                (high * 0.62).clamp(3.0, self.fit.thick)
            };
            let bars = g.bars.iter().map(|b| {
                let least = if b.share > 0.0 { 3.0 } else { 0.0 };
                let bar = self
                    .bar(cx, theme, g, b, order, (reach * b.share, thick), &hatch)
                    .w_frac(b.share)
                    .min_w(least)
                    .h(thick)
                    .shrink(0.0)
                    .opacity(if back { BACK } else { 1.0 });
                let line = row().w_full().align(Align::Center).gap(6.0).child(bar);
                match &g.words {
                    Some(words) => line.child(tip_words(cx, theme, words, lit, order)),
                    None => line,
                }
            });
            list = list.child(
                self.slot(cx, i, row(), false)
                    .w_full()
                    .h(high)
                    .align(Align::Center)
                    .gap(gap)
                    .pad_xy(gap, 0.0)
                    .child(
                        row()
                            .w(named)
                            .shrink(0.0)
                            .justify(Justify::End)
                            .child(name(cx, theme, &g.label, lit).min_w(0.0)),
                    )
                    .child(
                        col()
                            .w(0.0)
                            .grow(1.0)
                            .pad_end(after)
                            .gap(APART)
                            .children(bars),
                    ),
            );
        }
        self.reached(cx, plot.child(list))
    }

    /// The place of category `i`, which the pointer and the keys reach.
    fn slot(&self, cx: &Cx, i: usize, e: El<S>, reading: bool) -> El<S> {
        let t = cx.theme();
        let lit = self.active == Some(i);
        let g = &self.groups[i];
        let mut slot = e.key(g.key.clone()).radius(t.radii.small);
        // The bar that is read has the others stand back; it needs no light behind it.
        if !reading {
            slot = slot
                .fill(if lit { hover(t) } else { Color::TRANSPARENT })
                .hover_fill(hover(t))
                .animate(quick(t));
        }
        if let Some(f) = &self.on_hover {
            let f = Rc::clone(f);
            slot = slot
                .cursor(Cursor::Pointer)
                .on_hover_with(move |s, a, over| {
                    if over {
                        f(s, a, Some(i));
                    }
                });
        }
        if let Some(f) = &self.on_select {
            let f = Rc::clone(f);
            let button = slot
                .role(Role::Button)
                .label(g.label.clone())
                .value_text(g.said.clone())
                .selected(lit);
            slot = pressable(t, button, false).on_press_with(move |s, a| f(s, a, i));
            // A row that is pressed stays as it is; a column sinks as a button does.
            if !self.lying {
                slot = slot.press(t, Press::Standard);
            }
            if let Some(f) = &self.on_hover {
                let f = Rc::clone(f);
                slot = slot.on_focus_change_with(move |s, a, on| f(s, a, on.then_some(i)));
            }
        }
        slot
    }

    /// `plot` with what the whole of it takes: the pointer leaving, and the arrows, which walk
    /// the bars that can be selected.
    fn reached(&self, cx: &Cx, mut plot: El<S>) -> El<S> {
        if let Some(f) = &self.on_hover {
            let f = Rc::clone(f);
            plot = plot.on_hover_with(move |s, a, over| {
                if !over {
                    f(s, a, None);
                }
            });
        }
        if self.on_select.is_some() {
            let keys: Vec<String> = self.groups.iter().map(|g| g.key.clone()).collect();
            let from = keys.iter().position(|k| cx.is_focused(k));
            let axis = if self.lying {
                Axis::Vertical
            } else {
                Axis::Horizontal
            };
            plot = plot.on_key_with(move |_, a, ev| {
                let (Some(from), Some(to)) = (from, key_move(ev, axis, a.rtl())) else {
                    return false;
                };
                let last = keys.len() - 1;
                a.focus(
                    keys[match to {
                        Move::Previous => from.saturating_sub(1),
                        Move::Next => (from + 1).min(last),
                        Move::First => 0,
                        Move::Last => last,
                    }]
                    .clone(),
                );
                true
            });
        }
        plot
    }

    /// The lines of the bars that are not settled, over `w` by `h` px, when there are any.
    fn hatch(&self, w: f32, h: f32) -> Option<(Path, Rect)> {
        self.groups
            .iter()
            .any(|g| g.estimated)
            .then(|| (lines_path(w, h, 5.0, 45.0), Rect::new(0.0, 0.0, w, h)))
    }

    /// One bar, `from` px from its place (up to its length) when it starts to grow in. The box
    /// round it cuts what is not there yet, so its tip keeps its corners as it comes.
    #[allow(clippy::too_many_arguments)]
    fn bar(
        &self,
        cx: &Cx,
        theme: &DataTheme,
        g: &Group,
        b: &Bar,
        order: Option<usize>,
        (along, across): (f32, f32),
        hatch: &Option<(Path, Rect)>,
    ) -> El<S> {
        let t = cx.theme();
        let tip = match (self.lying, cx.direction()) {
            (false, _) => 0.0,
            (true, Some(Direction::Rtl)) => 270.0,
            (true, _) => 90.0,
        };
        let paint = |e: El<S>, color: Color| match hatch.as_ref().filter(|_| g.estimated) {
            Some((lines, over)) => e
                .clip()
                .fill(color.with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.12 }))
                .border(1.0, color.with_alpha(0.7))
                .child(
                    path(lines.clone())
                        .view_box(*over)
                        .absolute()
                        .start(0.0)
                        .bottom(0.0)
                        .size(over.w, over.h)
                        .path_stroke(color.with_alpha(0.7), 1.25),
                ),
            None => theme.bar(t, e, color, tip),
        };
        let whole: f64 = b.pieces.iter().map(|(_, v)| v).sum();
        let radius = t.radii.small;
        let body = match b.pieces.as_slice() {
            [(color, _)] => paint(el(), *color).radius(radius),
            pieces => {
                let rtl = cx.direction() == Some(Direction::Rtl);
                let piece = |(i, (color, v)): (usize, &(Color, f64))| {
                    // The ends of the stack are round themselves, so an outline follows them.
                    let foot = if i == 0 { radius } else { 0.0 };
                    let top = if i + 1 == pieces.len() { radius } else { 0.0 };
                    let corners = match (self.lying, rtl) {
                        (false, _) => [top, top, foot, foot],
                        (true, false) => [foot, top, top, foot],
                        (true, true) => [top, foot, foot, top],
                    };
                    let share = (v / whole.max(f64::MIN_POSITIVE)) as f32;
                    let e = if self.lying {
                        el().h_full().w(0.0)
                    } else {
                        el().w_full().h(0.0)
                    };
                    paint(e.grow(share).animate(gentle(t)), *color).radius_corners(corners)
                };
                let stack = if self.lying {
                    row().children(pieces.iter().enumerate().map(piece))
                } else {
                    // The first series is at the foot.
                    col().children(pieces.iter().enumerate().rev().map(piece))
                };
                stack.gap(1.0)
            }
        };
        let mut body = body.w_full().h(across).animate(gentle(t));
        if let Some(order) = order {
            let grow = Transition::new(gentle(t).delay(wait(cx, order)));
            body = body.enter(if self.lying {
                grow.offset(-along, 0.0).along_line()
            } else {
                grow.offset(0.0, across)
            });
        }
        el().key(b.key.clone())
            .clip()
            .animate(gentle(t))
            .child(body)
    }
}

/// How long the `order`-th bar waits, in seconds: a long row of them is not waited for.
fn wait(cx: &Cx, order: usize) -> f32 {
    order.min(16) as f32 * cx.theme().motion.fast * 0.25
}

/// How wide the widest of `words` is, as a value is written.
fn widest(cx: &Cx, theme: &DataTheme, words: &[String]) -> f32 {
    let t = cx.theme();
    let (size, weight) = (theme.tick_size(t), t.text.weight.semibold);
    words
        .iter()
        .map(|s| cx.measure_text(s, size, weight, Family::Mono, None).width)
        .fold(0.0, f32::max)
        .ceil()
}

/// The value at the tip of a bar, which comes in with it.
fn tip_words<S>(cx: &Cx, theme: &DataTheme, words: &str, lit: bool, order: Option<usize>) -> El<S> {
    let t = cx.theme();
    let e = text(words)
        .family(Family::Mono)
        .font_size(theme.tick_size(t))
        .weight(if lit {
            t.text.weight.semibold
        } else {
            t.text.weight.medium
        })
        .color(if lit {
            t.colors.text_strong
        } else {
            theme.tick_color(t)
        })
        .wrap(false)
        .shrink(0.0);
    match order {
        Some(order) => e.enter(Transition::fade(gentle(t).delay(wait(cx, order)))),
        None => e,
    }
}

/// The name of a category, cut when it has no room.
fn name<S>(cx: &Cx, theme: &DataTheme, label: &str, lit: bool) -> El<S> {
    let t = cx.theme();
    text(label)
        .font_size(theme.tick_size(t))
        .weight(if lit {
            t.text.weight.semibold
        } else {
            t.text.weight.regular
        })
        .color(if lit {
            t.colors.text_strong
        } else {
            theme.tick_color(t)
        })
        .max_lines(1)
        .tooltip_when_cut()
}

/// At the sides of the value on the axis, in px.
const BADGE_PAD: f32 = 6.0;

/// The line at `y` from the tip of the bar that is read to the axis, `start` px wide, where its
/// value stands. It glides to the next one.
fn trace_line<S: 'static>(
    cx: &Cx,
    theme: &DataTheme,
    key: &str,
    y: f32,
    start: f32,
    words: String,
) -> El<S> {
    let t = cx.theme();
    let ink = t.colors.text_strong;
    let high = (theme.tick_size(t) * 1.3).round() + 6.0;
    let mut line = Path::new();
    line.move_to(Point::new(0.0, 0.5));
    line.line_to(Point::new(1000.0, 0.5));
    row()
        .key(format!("{key}:trace"))
        .absolute()
        .start(0.0)
        .end(0.0)
        .top(y - high * 0.5)
        .h(high)
        .align(Align::Center)
        .ignore_pointer()
        .a11y_hidden(true)
        .animate(gentle(t))
        .child(
            row()
                .key(format!("{key}:trace:value"))
                .w(start)
                .h(high)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .fill(ink)
                .child(
                    text(words)
                        .family(Family::Mono)
                        .font_size(theme.tick_size(t))
                        .weight(t.text.weight.semibold)
                        .color(t.colors.raised)
                        .wrap(false),
                ),
        )
        .child(
            path(line)
                .view_box_stretched(Rect::new(0.0, 0.0, 1000.0, 1.0))
                .w(0.0)
                .grow(1.0)
                .h(1.0)
                .path_stroke(ink, 1.0)
                .stroke_dash([3.0, 3.0]),
        )
        .child(el().size(5.0, 5.0).shrink(0.0).radius(2.5).fill(ink))
}

/// The figure of the bar that is read, over the plot: what it is, how much, and of which.
fn readout<S: 'static>(cx: &Cx, key: &str, trace: Trace, label: String) -> El<S> {
    let t = cx.theme();
    let value = trace.words.get(trace.at).cloned().unwrap_or_default();
    col()
        .key(format!("{key}:readout"))
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .gap(t.spacing.s3)
                .child(
                    text(trace.caption)
                        .font_size(t.text.xs.size)
                        .color(t.colors.text_muted),
                )
                .child(
                    text(label)
                        .key(format!("{key}:reading"))
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(t.colors.text_strong)
                        .max_lines(1)
                        .tooltip_when_cut(),
                ),
        )
        .child(
            RollingText::new(format!("{key}:figure"), value)
                .font_size(t.text.xl.size)
                .bold()
                .build(cx),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_come_in_from_the_side_that_is_named() {
        let orders = |e: BarEntrance, n: usize| (0..n).map(|i| e.order(i, n)).collect::<Vec<_>>();
        let some = |v: &[usize]| v.iter().copied().map(Some).collect::<Vec<_>>();
        assert_eq!(orders(BarEntrance::Start, 4), some(&[0, 1, 2, 3]));
        assert_eq!(orders(BarEntrance::End, 4), some(&[3, 2, 1, 0]));
        assert_eq!(orders(BarEntrance::Middle, 5), some(&[2, 1, 0, 1, 2]));
        assert_eq!(orders(BarEntrance::Middle, 4), some(&[1, 0, 0, 1]));
        assert_eq!(orders(BarEntrance::Edges, 5), some(&[0, 1, 2, 1, 0]));
        assert_eq!(orders(BarEntrance::Together, 3), some(&[0, 0, 0]));
        assert_eq!(orders(BarEntrance::Still, 2), [None, None]);
        assert!(orders(BarEntrance::Middle, 0).is_empty());
    }
}
