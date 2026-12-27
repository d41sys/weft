//! Values in rows and cells: how often two answers meet, a race of bars, a hundred dots.

use weft::{Align, ColorExt, Cx, El, Family, Justify, Key, col, el, row, text};

use super::board::{Board, Common, Mark, Wide, board_builders, named_color, narrow_room};
use super::stats::amount;
use crate::chart_parts::LegendEntry;
use crate::look::{eased_width, gentle, ink_on_fill, mark_in, scaled, slip_spring};

/// How often each true answer was given as each other one: rows are what it was, columns what was
/// said, the diagonal is what was right.
pub struct ConfusionMatrix<S> {
    common: Common<S>,
    classes: Vec<String>,
    counts: Vec<Vec<f64>>,
    shares: bool,
}

impl<S: 'static> ConfusionMatrix<S> {
    /// A chart called `label` of `classes`; `counts` has a row for what it was with a number for each it was called.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        classes: impl IntoIterator<Item = impl Into<String>>,
        counts: impl IntoIterator<Item = Vec<f64>>,
    ) -> ConfusionMatrix<S> {
        ConfusionMatrix {
            common: Common::new(key.into(), label.into(), 240.0),
            classes: classes.into_iter().map(Into::into).collect(),
            counts: counts.into_iter().collect(),
            shares: false,
        }
    }

    board_builders!();

    /// Writes the share of its row in each cell in place of the count.
    pub fn shares(mut self) -> Self {
        self.shares = true;
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let names_wide = scaled(t, 96.0).min(cx.size().0 * 0.25);
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let n = self.classes.len();
        let mut board = Board::new(height);
        let step = height / n.max(1) as f32;
        let color = theme.series_color(t, 0, 1);
        for a in 0..n {
            let count = |b: usize| {
                amount(
                    self.counts
                        .get(a)
                        .and_then(|r| r.get(b))
                        .copied()
                        .unwrap_or(0.0),
                )
            };
            let sum: f64 = (0..n).map(count).sum();
            for b in 0..n {
                let share = if sum > 0.0 { count(b) / sum } else { 0.0 };
                // What was right in the chart's colour, what was not in the colour of errors.
                let ink = if a == b { color } else { c.danger };
                let fill = c.sunken.mix(ink, (share as f32).sqrt() * 0.92);
                let at = a * n + b;
                let says = if self.shares {
                    cx.percent(share, 0)
                } else {
                    theme.format_value(cx, count(b))
                };
                let lit = self.common.active == Some(at);
                board.layer(
                    el().absolute()
                        .start_frac(b as f32 / n as f32)
                        .top(a as f32 * step)
                        .w_frac(1.0 / n as f32)
                        .h(step)
                        .pad(1.0)
                        .enter(mark_in(t, a + b, 0.0, 0.0))
                        .child(
                            row()
                                .w_full()
                                .h_full()
                                .center()
                                .radius(t.radii.small)
                                .fill(fill)
                                .border(if lit { 2.0 } else { 0.0 }, c.text_strong)
                                .animate(gentle(t))
                                .child(
                                    text(says.clone())
                                        .font_size(t.text.sm.size)
                                        .tabular_nums()
                                        .color(ink_on_fill(fill))
                                        .wrap(false),
                                ),
                        ),
                );
                board.mark(Mark {
                    x: (b as f32 + 0.5) / n as f32,
                    y: (a as f32 + 0.5) * step,
                    wide: Wide::Share(1.0 / n as f32),
                    high: step,
                    words: (
                        format!("{} → {}", self.classes[a], self.classes[b]),
                        format!(
                            "{} ({})",
                            theme.format_value(cx, count(b)),
                            cx.percent(share, 0)
                        ),
                    ),
                });
            }
        }
        board.x_names(
            self.classes
                .iter()
                .enumerate()
                .map(|(i, s)| ((i as f32 + 0.5) / n as f32, s.clone())),
        );
        let names =
            col()
                .w(names_wide)
                .shrink(0.0)
                .a11y_hidden(true)
                .children(self.classes.iter().map(|s| {
                    row()
                        .w_full()
                        .h(step)
                        .align(Align::Center)
                        .justify(Justify::End)
                        .child(
                            text(s.clone())
                                .font_size(theme.tick_size(t))
                                .color(theme.tick_color(t))
                                .max_lines(1),
                        )
                }));
        let plot = board.build(cx, self.common, &theme);
        if n == 0 {
            return plot;
        }
        row()
            .w_full()
            .gap(t.spacing.s2)
            .align(Align::Start)
            .child(names)
            .child(plot.grow(1.0).min_w(0.0))
    }
}

// ---------------------------------------------------------------------------
// BarRace
// ---------------------------------------------------------------------------

/// A bar of a [`BarRace`] at the moment that is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceBar {
    /// What it is; the bar with the same name is the same one from moment to moment.
    pub name: String,
    /// How long it is now.
    pub value: f64,
}

impl RaceBar {
    /// `name` at `value`.
    pub fn new(name: impl Into<String>, value: f64) -> RaceBar {
        RaceBar {
            name: name.into(),
            value: amount(value),
        }
    }
}

/// The place of each bar, the longest first; equal ones keep their order.
fn race_places(bars: &[RaceBar]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..bars.len()).collect();
    order.sort_by(|a, b| bars[*b].value.total_cmp(&bars[*a].value));
    let mut place = vec![0; bars.len()];
    for (p, i) in order.into_iter().enumerate() {
        place[i] = p;
    }
    place
}

/// Bars that pass each other as their values change: give it the bars of one moment, then those
/// of the next, and each grows and moves to its new place.
pub struct BarRace<S> {
    common: Common<S>,
    bars: Vec<RaceBar>,
    top: usize,
    moment: Option<String>,
}

impl<S: 'static> BarRace<S> {
    /// A chart called `label` of `bars` in an order that stays the same; their places come from their values.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        bars: impl IntoIterator<Item = RaceBar>,
    ) -> BarRace<S> {
        BarRace {
            common: Common::new(key.into(), label.into(), 280.0),
            bars: bars.into_iter().collect(),
            top: 8,
            moment: None,
        }
    }

    board_builders!();

    /// How many places are shown, 8 by default.
    pub fn top(mut self, places: usize) -> Self {
        self.top = places.clamp(1, 40);
        self
    }

    /// The moment that is shown, large behind the bars: a year, a round.
    pub fn moment(mut self, words: impl Into<String>) -> Self {
        self.moment = Some(words.into());
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let n = self.bars.len();
        let step = height / self.top.min(n.max(1)) as f32;
        let most = self.bars.iter().map(|b| b.value).fold(1e-12, f64::max);
        if let Some(moment) = self.moment {
            board.layer(
                text(moment)
                    .absolute()
                    .right(4.0)
                    .bottom(0.0)
                    .font_size(scaled(t, 44.0).min(narrow_room(cx) * 0.14))
                    .weight(t.text.weight.bold)
                    .tabular_nums()
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        let places = race_places(&self.bars);
        // Room at the end for the longest words a bar has.
        let width = |s: &str| {
            cx.measure_text(s, t.text.sm.size, t.text.weight.medium, Family::Text, None)
                .width
        };
        let said = self
            .bars
            .iter()
            .map(|b| width(&b.name) + width(&theme.format_value(cx, b.value)))
            .fold(0.0_f32, f32::max);
        let longest = (1.0 - (said + 2.0 * t.spacing.s2) / narrow_room(cx)).clamp(0.2, 0.72);
        for (i, (bar, place)) in self.bars.iter().zip(&places).enumerate() {
            // One that falls out waits just under the last place, out of sight.
            let shown = *place < self.top;
            let at = (*place).min(self.top) as f32 * step;
            let share = (bar.value / most) as f32 * longest;
            let color = named_color(&theme, t, i, n);
            let high = (step - 6.0).clamp(2.0, 34.0);
            board.layer(
                row()
                    .key(format!("{}:bar:{}", self.common.key, bar.name))
                    .absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(0.0)
                    .h(step)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .translate(0.0, at)
                    .opacity(if shown { 1.0 } else { 0.0 })
                    .animate(slip_spring())
                    // The bar alone steps back: its words stay readable.
                    .child(eased_width(
                        theme
                            .bar(t, el(), c.raised.mix(color, self.common.dim(*place)), 90.0)
                            .w_frac(share.max(0.004))
                            .shrink(0.0)
                            .h(high)
                            .radius(t.radii.small.min(high * 0.5)),
                    ))
                    .child(
                        text(bar.name.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong)
                            .wrap(false),
                    )
                    .child(
                        text(theme.format_value(cx, bar.value))
                            .font_size(t.text.sm.size)
                            .tabular_nums()
                            .color(c.text_muted)
                            .wrap(false),
                    ),
            );
        }
        board.written();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|i| places[*i]);
        for (place, i) in order.into_iter().take(self.top).enumerate() {
            // The bar and the words after it.
            let reach = (self.bars[i].value / most) as f32 * longest + (1.0 - longest);
            board.mark(Mark {
                x: reach * 0.5,
                y: (place as f32 + 0.5) * step,
                wide: Wide::Share(reach),
                high: step,
                words: (
                    self.bars[i].name.clone(),
                    theme.format_value(cx, self.bars[i].value),
                ),
            });
        }
        board.build(cx, self.common, &theme)
    }
}

// ---------------------------------------------------------------------------
// DotMatrix
// ---------------------------------------------------------------------------

/// How many of `dots` each value gets, by the largest remainder, so that they add up.
fn dots_of(values: &[f64], dots: usize) -> Vec<usize> {
    let whole: f64 = values.iter().sum();
    if whole <= 0.0 {
        return vec![0; values.len()];
    }
    let exact: Vec<f64> = values.iter().map(|v| v / whole * dots as f64).collect();
    let mut out: Vec<usize> = exact.iter().map(|e| e.floor() as usize).collect();
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|a, b| exact[*b].fract().total_cmp(&exact[*a].fract()));
    let left = dots.saturating_sub(out.iter().sum());
    for i in order.into_iter().cycle().take(left) {
        out[i] += 1;
    }
    out
}

/// Parts of a hundred as dots that can be counted: “three in ten” is seen, not worked out.
pub struct DotMatrix<S> {
    common: Common<S>,
    parts: Vec<(String, f64)>,
    across: usize,
    down: usize,
}

impl<S: 'static> DotMatrix<S> {
    /// A chart called `label` of `parts`, each a name and an amount.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        parts: impl IntoIterator<Item = (impl Into<String>, f64)>,
    ) -> DotMatrix<S> {
        DotMatrix {
            common: Common::new(key.into(), label.into(), 130.0),
            parts: parts
                .into_iter()
                .map(|(n, v)| (n.into(), amount(v)))
                .collect(),
            across: 20,
            down: 5,
        }
    }

    board_builders!();

    /// How many dots there are across and down, 20 by 5 by default.
    pub fn dots(mut self, across: usize, down: usize) -> Self {
        self.across = across.clamp(1, 60);
        self.down = down.clamp(1, 40);
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let n = self.parts.len();
        let values: Vec<f64> = self
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if self.common.base.is_hidden(i) {
                    0.0
                } else {
                    p.1
                }
            })
            .collect();
        let whole: f64 = values.iter().sum();
        let counts = dots_of(&values, self.across * self.down);
        let step = height / self.down as f32;
        // Smaller where the columns stand close, so no dot touches the next.
        let size = step
            .min(narrow_room(cx) / self.across as f32)
            .mul_add(0.72, 0.0)
            .max(2.0);
        let mut at = 0;
        for (i, count) in counts.iter().enumerate() {
            let color = theme.series_color(t, i, n);
            let first = at;
            for _ in 0..*count {
                let (x, y) = (at / self.down, at % self.down);
                let dot = el()
                    .absolute()
                    .start_frac((x as f32 + 0.5) / self.across as f32)
                    .margin_start(-size * 0.5)
                    .top((y as f32 + 0.5) * step - size * 0.5)
                    .size(size, size)
                    .radius(size * 0.5)
                    .opacity(self.common.dim(i))
                    .animate(gentle(t))
                    .enter(mark_in(t, x, 0.0, 4.0));
                board.layer(theme.bar(t, dot, color, 0.0));
                at += 1;
            }
            let wide = *count as f32 / (self.across * self.down) as f32;
            let from = first as f32 / (self.across * self.down) as f32;
            board.mark(Mark {
                x: from + wide * 0.5,
                y: height * 0.5,
                wide: Wide::Share(wide),
                high: height,
                words: (
                    self.parts[i].0.clone(),
                    format!(
                        "{} ({})",
                        theme.format_value(cx, values[i]),
                        cx.percent(if whole > 0.0 { values[i] / whole } else { 0.0 }, 0)
                    ),
                ),
            });
        }
        board.legend(
            self.parts
                .iter()
                .enumerate()
                .map(|(i, p)| LegendEntry::new(p.0.clone(), theme.series_color(t, i, n))),
        );
        board.build(cx, self.common, &theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dots_add_up() {
        assert_eq!(dots_of(&[1.0, 1.0, 1.0], 100), vec![34, 33, 33]);
        assert_eq!(dots_of(&[0.0, 0.0], 10), vec![0, 0]);
        assert!(dots_of(&[], 10).is_empty());
    }

    #[test]
    fn the_longest_bar_is_first() {
        let bars = [
            RaceBar::new("a", 1.0),
            RaceBar::new("b", 3.0),
            RaceBar::new("c", 3.0),
        ];
        assert_eq!(race_places(&bars), vec![2, 0, 1]);
    }
}
