//! How values are spread: bins, curves, boxes and dots.

use weft::{Cap, ColorExt, Cx, El, Join, Key, Path, Point, el, path};

use super::board::{
    Board, Common, Mark, Scale, WIDE, Wide, board_builders, closed, named_color, narrow_room,
};
use super::stats::{bins_of, density, five_numbers, quantile, sorted, span};
use crate::chart_parts::LegendEntry;
use crate::data_theme::DataTheme;
use crate::data_theme::run_along;
use crate::look::{draw_in, gentle, mark_in};

/// A named sample: everything that was measured in one group.
#[derive(Clone, Debug, PartialEq)]
pub struct SampleGroup {
    /// What the group is called.
    pub name: String,
    /// Its values, in any order; what is not a number is left out.
    pub values: Vec<f64>,
}

impl SampleGroup {
    /// The group `name` of `values`.
    pub fn new(name: impl Into<String>, values: impl IntoIterator<Item = f64>) -> SampleGroup {
        SampleGroup {
            name: name.into(),
            values: values.into_iter().filter(|v| v.is_finite()).collect(),
        }
    }
}

fn span_of(groups: &[SampleGroup]) -> (f64, f64) {
    span(groups.iter().flat_map(|g| g.values.iter().copied()))
}

/// The value axis of `groups`, drawn on `board`.
fn axis<S: 'static>(
    board: &mut Board<S>,
    cx: &Cx,
    theme: &DataTheme,
    groups: &[SampleGroup],
) -> Scale {
    let (scale, ticks) = Scale::round(span_of(groups), 4);
    board.y_axis(scale, &ticks, |v| theme.format_value(cx, v));
    scale
}

/// The middle of place `i` of `n` across a board.
fn slot(i: usize, n: usize) -> f32 {
    (i as f32 + 0.5) / n.max(1) as f32
}

/// The middle and the ends of a sample in words.
fn in_words(cx: &Cx, theme: &DataTheme, values: &[f64]) -> String {
    let v = sorted(values);
    let at = |q| theme.format_value(cx, quantile(&v, q).unwrap_or(0.0));
    format!("{} ({}–{})", at(0.5), at(0.0), at(1.0))
}

/// How often values fall in each of a row of equal steps.
pub struct Histogram<S> {
    common: Common<S>,
    values: Vec<f64>,
    bins: Option<usize>,
    rising: bool,
    count_words: Option<std::rc::Rc<dyn Fn(usize) -> String>>,
}

impl<S: 'static> Histogram<S> {
    /// A chart called `label` of `values`, in any order.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
    ) -> Histogram<S> {
        Histogram {
            common: Common::new(key.into(), label.into(), 220.0),
            values: values.into_iter().collect(),
            bins: None,
            rising: false,
            count_words: None,
        }
    }

    board_builders!();

    /// How many steps there are; without it as many as suit the size of the sample.
    pub fn bins(mut self, count: usize) -> Self {
        self.bins = Some(count);
        self
    }

    /// Each bar counts what is under it too, so the last one is the whole sample.
    pub fn rising(mut self) -> Self {
        self.rising = true;
        self
    }

    /// How a count is said, such as "12 orders"; the bare number without it.
    pub fn count_words(mut self, say: impl Fn(usize) -> String + 'static) -> Self {
        self.count_words = Some(std::rc::Rc::new(say));
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut bins = bins_of(&self.values, self.bins);
        if self.rising {
            let mut sum = 0;
            for b in &mut bins {
                sum += b.2;
                b.2 = sum;
            }
        }
        let mut board = Board::new(height);
        let most = bins.iter().map(|b| b.2).max().unwrap_or(0);
        let (scale, ticks) = Scale::round((0.0, most.max(1) as f64), 4);
        board.y_axis(scale, &ticks, |v| cx.number(v, 0));
        let n = bins.len();
        let color = theme.series_color(t, 0, 1);
        for (i, (from, to, count)) in bins.iter().enumerate() {
            let h = scale.share(*count as f64) * height;
            let lit = self.common.active == Some(i);
            board.layer(
                el().key(format!("{}:bin:{i}", self.common.key))
                    .absolute()
                    .start_frac(i as f32 / n as f32)
                    .bottom(0.0)
                    .w_frac(1.0 / n as f32)
                    .h(h)
                    .pad_xy(0.5, 0.0)
                    .animate(gentle(t))
                    .child(
                        theme
                            .bar(t, el().w_full().h_full(), color, 0.0)
                            .radius(2.0_f32.min(h * 0.5))
                            .opacity(if lit || self.common.active.is_none() {
                                1.0
                            } else {
                                0.45
                            })
                            .animate(gentle(t))
                            .enter(mark_in(t, i, 0.0, 8.0)),
                    ),
            );
            let says = match &self.count_words {
                Some(f) => f(*count),
                None => cx.number(*count as f64, 0),
            };
            board.mark(Mark {
                x: slot(i, n),
                y: height - h * 0.5,
                wide: Wide::Share(1.0 / n as f32),
                high: h,
                words: (
                    format!(
                        "{}–{}",
                        theme.format_value(cx, *from),
                        theme.format_value(cx, *to)
                    ),
                    says,
                ),
            });
        }
        if let (Some(first), Some(last)) = (bins.first(), bins.last()) {
            let scale = Scale {
                lo: first.0,
                hi: last.1.max(first.0 + 1e-9),
            };
            let (_, ticks) = Scale::round((first.0, last.1), 5);
            board.x_axis(
                ticks
                    .into_iter()
                    .filter(|v| *v >= scale.lo && *v <= scale.hi)
                    .map(|v| (scale.share(v), theme.format_value(cx, v))),
                false,
            );
        }
        board.build(cx, self.common, &theme)
    }
}

/// The shape of one sample or of several over each other, as smooth curves; with
/// [`rising`](DensityPlot::rising), the share of each sample that is under a value.
pub struct DensityPlot<S> {
    common: Common<S>,
    groups: Vec<SampleGroup>,
    rising: bool,
}

impl<S: 'static> DensityPlot<S> {
    /// A chart called `label` of `groups`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        groups: impl IntoIterator<Item = SampleGroup>,
    ) -> DensityPlot<S> {
        DensityPlot {
            common: Common::new(key.into(), label.into(), 220.0),
            groups: groups.into_iter().collect(),
            rising: false,
        }
    }

    board_builders!();

    /// The share of the sample under each value, as steps from nothing to all of it.
    pub fn rising(mut self) -> Self {
        self.rising = true;
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        const STEPS: usize = 129;
        let t = cx.theme();
        let theme = self.common.base.theme();
        let height = self.common.height;
        let (scale, ticks) = Scale::round(span_of(&self.groups), 5);
        let mut board = Board::new(height);
        let n = self.groups.len();
        let hidden: Vec<bool> = (0..n).map(|i| self.common.base.is_hidden(i)).collect();
        let curves: Vec<Vec<f64>> = self
            .groups
            .iter()
            .map(|g| {
                if self.rising {
                    let v = sorted(&g.values);
                    (0..STEPS)
                        .map(|i| {
                            let x =
                                scale.lo + (scale.hi - scale.lo) * i as f64 / (STEPS - 1) as f64;
                            v.partition_point(|s| *s <= x) as f64 / v.len().max(1) as f64
                        })
                        .collect()
                } else {
                    density(&g.values, scale.lo, scale.hi, STEPS)
                }
            })
            .collect();
        let most = if self.rising {
            1.0
        } else {
            curves
                .iter()
                .zip(&hidden)
                .filter(|(_, h)| !**h)
                .flat_map(|(c, _)| c.iter().copied())
                .fold(1e-12, f64::max)
                * 1.08
        };
        if self.rising {
            let shares = Scale { lo: 0.0, hi: 1.0 };
            board.y_axis(shares, &[0.0, 0.25, 0.5, 0.75, 1.0], |v| cx.percent(v, 0));
        }
        for (i, (g, curve)) in self.groups.iter().zip(&curves).enumerate() {
            let color = theme.series_color(t, i, n);
            if !hidden[i] {
                let points: Vec<Point> = curve
                    .iter()
                    .enumerate()
                    .map(|(j, d)| {
                        Point::new(
                            WIDE * j as f32 / (STEPS - 1) as f32,
                            height * (1.0 - (d / most) as f32),
                        )
                    })
                    .collect();
                let dim = self.common.dim(i);
                if !self.rising {
                    let mut under = points.clone();
                    under.push(Point::new(WIDE, height));
                    under.push(Point::new(0.0, height));
                    board.drawn(closed(&under), |p| {
                        theme
                            .shape(p, color.with_alpha(0.4), |from, to| {
                                run_along(180.0, (0.0, from), (1.0, to.with_alpha(0.03)))
                            })
                            .opacity(dim)
                            .animate(gentle(t))
                            .enter(mark_in(t, i, 0.0, 6.0))
                    });
                }
                board.drawn(Path::polyline(&points), |p| {
                    p.path_stroke(color, 2.0)
                        .stroke_join(Join::Round)
                        .opacity(dim)
                        .animate(gentle(t))
                        .enter(draw_in(t, i))
                });
            }
            let v = sorted(&g.values);
            let middle = quantile(&v, 0.5).unwrap_or(scale.lo);
            let at = ((scale.share(middle) * (STEPS - 1) as f32) as usize).min(STEPS - 1);
            board.mark(Mark {
                x: scale.share(middle),
                y: height * (1.0 - (curve[at] / most) as f32),
                wide: Wide::Px(44.0),
                high: 44.0,
                words: (g.name.clone(), in_words(cx, &theme, &g.values)),
            });
        }
        if n > 1 {
            board.legend(
                self.groups
                    .iter()
                    .enumerate()
                    .map(|(i, g)| LegendEntry::new(g.name.clone(), theme.series_color(t, i, n))),
            );
        }
        board.x_axis(
            ticks
                .iter()
                .map(|v| (scale.share(*v), theme.format_value(cx, *v))),
            false,
        );
        if n == 0 {
            board = Board::new(height);
        }
        board.build(cx, self.common, &theme)
    }
}

/// The middle half of each group as a box with its median, lines to the ends of the rest, and
/// dots for what is far from it.
pub struct BoxPlot<S> {
    common: Common<S>,
    groups: Vec<SampleGroup>,
}

impl<S: 'static> BoxPlot<S> {
    /// A chart called `label` of `groups`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        groups: impl IntoIterator<Item = SampleGroup>,
    ) -> BoxPlot<S> {
        BoxPlot {
            common: Common::new(key.into(), label.into(), 220.0),
            groups: groups.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        const BOX: f32 = 36.0;
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let scale = axis(&mut board, cx, &theme, &self.groups);
        let n = self.groups.len();
        for (i, g) in self.groups.iter().enumerate() {
            let Some(five) = five_numbers(&g.values) else {
                continue;
            };
            let color = theme.series_color(t, i, n);
            let y = |v| scale.y(v, height);
            let middle = BOX * 0.5 + 4.0;
            let line = |from: f64, to: f64| {
                let mut p = Path::new();
                p.move_to(Point::new(middle, y(from)))
                    .line_to(Point::new(middle, y(to)))
                    .move_to(Point::new(middle - 7.0, y(to)))
                    .line_to(Point::new(middle + 7.0, y(to)));
                p
            };
            let whole = |shape: Path| {
                path(shape)
                    .view_box(weft::Rect::new(0.0, 0.0, BOX + 8.0, height))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(BOX + 8.0, height)
            };
            let mut dots = Path::new();
            for v in &five.outliers {
                dots.move_to(Point::new(middle - 0.01, y(*v)))
                    .line_to(Point::new(middle + 0.01, y(*v)));
            }
            let mut figure = el()
                .key(format!("{}:box:{i}", self.common.key))
                .absolute()
                .start_frac(slot(i, n))
                .margin_start(-middle)
                .top(0.0)
                .size(BOX + 8.0, height)
                .opacity(self.common.dim(i))
                .animate(gentle(t))
                .enter(mark_in(t, i, 0.0, 8.0))
                .child(whole(line(five.q3, five.high)).path_stroke(color, 1.5))
                .child(whole(line(five.q1, five.low)).path_stroke(color, 1.5))
                .child(
                    el().absolute()
                        .left(4.0)
                        .top(y(five.q3))
                        .size(BOX, (y(five.q1) - y(five.q3)).max(2.0))
                        .radius(t.radii.small)
                        .linear_gradient(
                            180.0,
                            [(0.0, color.with_alpha(0.42)), (1.0, color.with_alpha(0.1))],
                        )
                        .border(1.5, color),
                )
                .child(
                    el().absolute()
                        .left(4.0)
                        .top(y(five.median) - 1.25)
                        .size(BOX, 2.5)
                        .fill(c.text_strong),
                );
            if !five.outliers.is_empty() {
                figure = figure.child(whole(dots).path_stroke(color, 5.0).stroke_cap(Cap::Round));
            }
            board.layer(figure);
            board.mark(Mark {
                x: slot(i, n),
                y: (y(five.high) + y(five.low)) * 0.5,
                wide: Wide::Px(BOX + 16.0),
                high: y(five.low) - y(five.high),
                words: (g.name.clone(), in_words(cx, &theme, &g.values)),
            });
        }
        board.x_names(
            self.groups
                .iter()
                .enumerate()
                .map(|(i, g)| (slot(i, n), g.name.clone())),
        );
        board.build(cx, self.common, &theme)
    }
}

/// The shape of each group as a body that is wide where many of its values are, with a dot at
/// the median and a bar over the middle half.
pub struct ViolinPlot<S> {
    common: Common<S>,
    groups: Vec<SampleGroup>,
}

impl<S: 'static> ViolinPlot<S> {
    /// A chart called `label` of `groups`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        groups: impl IntoIterator<Item = SampleGroup>,
    ) -> ViolinPlot<S> {
        ViolinPlot {
            common: Common::new(key.into(), label.into(), 220.0),
            groups: groups.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        const STEPS: usize = 65;
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let mut board = Board::new(height);
        let scale = axis(&mut board, cx, &theme, &self.groups);
        let n = self.groups.len();
        // A narrower body where the groups stand close.
        let body = (narrow_room(cx) / n.max(1) as f32 * 0.85).min(84.0);
        for (i, g) in self.groups.iter().enumerate() {
            let Some(five) = five_numbers(&g.values) else {
                continue;
            };
            let (lo, hi) = span(g.values.iter().copied());
            // A little past the ends, so the body closes instead of being cut.
            let more = (hi - lo) * 0.08;
            let (lo, hi) = ((lo - more).max(scale.lo), (hi + more).min(scale.hi));
            let shape = density(&g.values, lo, hi, STEPS);
            let most = shape.iter().copied().fold(1e-12, f64::max);
            let color = theme.series_color(t, i, n);
            let y = |v| scale.y(v, height);
            let half = body * 0.5;
            let side = |sign: f32| {
                let shape = &shape;
                (0..STEPS).map(move |j| {
                    Point::new(
                        half + sign * (half - 1.0) * (shape[j] / most) as f32,
                        y(lo + (hi - lo) * j as f64 / (STEPS - 1) as f64),
                    )
                })
            };
            let mut outline: Vec<Point> = side(1.0).collect();
            let mut back: Vec<Point> = side(-1.0).collect();
            back.reverse();
            outline.append(&mut back);
            board.layer(
                el().key(format!("{}:body:{i}", self.common.key))
                    .absolute()
                    .start_frac(slot(i, n))
                    .margin_start(-half)
                    .top(0.0)
                    .size(body, height)
                    .opacity(self.common.dim(i))
                    .animate(gentle(t))
                    .enter(mark_in(t, i, 0.0, 8.0))
                    .child(
                        path(closed(&outline))
                            .view_box(weft::Rect::new(0.0, 0.0, body, height))
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(body, height)
                            .path_fill_gradient(run_along(
                                180.0,
                                (0.0, color.with_alpha(0.42)),
                                (1.0, color.with_alpha(0.1)),
                            ))
                            .path_stroke(color, 1.5)
                            .stroke_join(Join::Round),
                    )
                    .child(
                        el().absolute()
                            .left(half - 3.0)
                            .top(y(five.q3))
                            .size(6.0, (y(five.q1) - y(five.q3)).max(2.0))
                            .radius(3.0)
                            .fill(color),
                    )
                    .child(
                        el().absolute()
                            .left(half - 4.5)
                            .top(y(five.median) - 4.5)
                            .size(9.0, 9.0)
                            .radius(4.5)
                            .fill(c.raised)
                            .border(2.0, color),
                    ),
            );
            board.mark(Mark {
                x: slot(i, n),
                y: (y(lo) + y(hi)) * 0.5,
                wide: Wide::Px(body),
                high: y(lo) - y(hi),
                words: (g.name.clone(), in_words(cx, &theme, &g.values)),
            });
        }
        board.x_names(
            self.groups
                .iter()
                .enumerate()
                .map(|(i, g)| (slot(i, n), g.name.clone())),
        );
        board.build(cx, self.common, &theme)
    }
}

/// Where dots of size `dot` go so that none covers another: for each `y` in px, how far it
/// moves aside, in the order they are given.
fn swarm(ys: &[f32], dot: f32) -> Vec<f32> {
    let mut order: Vec<usize> = (0..ys.len()).collect();
    order.sort_by(|a, b| ys[*a].total_cmp(&ys[*b]));
    let mut placed: Vec<(f32, f32)> = Vec::with_capacity(ys.len());
    let mut out = vec![0.0; ys.len()];
    for i in order {
        let y = ys[i];
        let near: Vec<(f32, f32)> = placed
            .iter()
            .rev()
            .take_while(|p| y - p.1 < dot)
            .copied()
            .collect();
        let free = |x: f32| {
            near.iter()
                .all(|p| (p.0 - x).powi(2) + (p.1 - y).powi(2) >= dot * dot * 0.999)
        };
        // The nearest free place is the middle or touches one of the dots that are near.
        let best = std::iter::once(0.0)
            .chain(near.iter().flat_map(|p| {
                let aside = (dot * dot - (p.1 - y).powi(2)).max(0.0).sqrt();
                [p.0 + aside, p.0 - aside]
            }))
            .filter(|x| free(*x))
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0);
        placed.push((best, y));
        out[i] = best;
    }
    out
}

/// Every value of each group as a dot of its own, moved aside only as far as it must be to be
/// seen. For up to a few hundred values a group; more say as much as a [`ViolinPlot`].
pub struct BeeswarmPlot<S> {
    common: Common<S>,
    groups: Vec<SampleGroup>,
    dot: f32,
}

impl<S: 'static> BeeswarmPlot<S> {
    /// A chart called `label` of `groups`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        groups: impl IntoIterator<Item = SampleGroup>,
    ) -> BeeswarmPlot<S> {
        BeeswarmPlot {
            common: Common::new(key.into(), label.into(), 220.0),
            groups: groups.into_iter().collect(),
            dot: 7.0,
        }
    }

    board_builders!();

    /// How large a dot is in px, 7 by default.
    pub fn dot(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.dot = px.clamp(2.0, 24.0);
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
        let scale = axis(&mut board, cx, &theme, &self.groups);
        let n = self.groups.len();
        for (i, g) in self.groups.iter().enumerate() {
            let Some(middle) = quantile(&sorted(&g.values), 0.5) else {
                continue;
            };
            let color = theme.series_color(t, i, n);
            let ys: Vec<f32> = g.values.iter().map(|v| scale.y(*v, height)).collect();
            let mut xs = swarm(&ys, self.dot + 1.0);
            // Dots crowd together before they spill into the next group.
            let most = xs.iter().fold(0.0_f32, |a, x| a.max(x.abs()));
            let room = (narrow_room(cx) / n as f32 * 0.5 - self.dot).max(self.dot);
            if most > room {
                xs.iter_mut().for_each(|x| *x *= room / most);
            }
            let half = most.min(room) + self.dot;
            let mut dots = Path::new();
            for (x, y) in xs.iter().zip(&ys) {
                dots.move_to(Point::new(half + x - 0.01, *y))
                    .line_to(Point::new(half + x + 0.01, *y));
            }
            board.layer(
                el().key(format!("{}:swarm:{i}", self.common.key))
                    .absolute()
                    .start_frac(slot(i, n))
                    .margin_start(-half)
                    .top(0.0)
                    .size(half * 2.0, height)
                    .opacity(self.common.dim(i))
                    .animate(gentle(t))
                    .enter(mark_in(t, i, 0.0, 8.0))
                    .child(
                        path(dots)
                            .view_box(weft::Rect::new(0.0, 0.0, half * 2.0, height))
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(half * 2.0, height)
                            .path_stroke(color.with_alpha(0.85), self.dot)
                            .stroke_cap(Cap::Round),
                    )
                    .child(
                        el().absolute()
                            .left(half - 16.0)
                            .top(scale.y(middle, height) - 1.0)
                            .size(32.0, 2.0)
                            .radius(1.0)
                            .fill(c.text_strong),
                    ),
            );
            let (top, low) = ys
                .iter()
                .fold((height, 0.0_f32), |(a, b), y| (a.min(*y), b.max(*y)));
            board.mark(Mark {
                x: slot(i, n),
                y: (top + low) * 0.5,
                wide: Wide::Px(half * 2.0),
                high: low - top + self.dot,
                words: (g.name.clone(), in_words(cx, &theme, &g.values)),
            });
        }
        board.x_names(
            self.groups
                .iter()
                .enumerate()
                .map(|(i, g)| (slot(i, n), g.name.clone())),
        );
        board.build(cx, self.common, &theme)
    }
}

/// The shapes of many groups in rows that overlap like hills, over one shared value axis.
pub struct RidgePlot<S> {
    common: Common<S>,
    groups: Vec<SampleGroup>,
    overlap: f32,
}

impl<S: 'static> RidgePlot<S> {
    /// A chart called `label` of `groups`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        groups: impl IntoIterator<Item = SampleGroup>,
    ) -> RidgePlot<S> {
        RidgePlot {
            common: Common::new(key.into(), label.into(), 260.0),
            groups: groups.into_iter().collect(),
            overlap: 1.7,
        }
    }

    board_builders!();

    /// How high a hill may be, in rows; more than 1 reaches into the row above.
    pub fn overlap(mut self, rows: f32) -> Self {
        if rows.is_finite() {
            self.overlap = rows.clamp(0.4, 4.0);
        }
        self
    }

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        const STEPS: usize = 129;
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let height = self.common.height;
        let (scale, ticks) = Scale::round(span_of(&self.groups), 5);
        let mut board = Board::new(height);
        let n = self.groups.len();
        let step = height / (n as f32 + self.overlap - 1.0).max(1.0);
        let shapes: Vec<Vec<f64>> = self
            .groups
            .iter()
            .map(|g| density(&g.values, scale.lo, scale.hi, STEPS))
            .collect();
        let most = shapes.iter().flatten().copied().fold(1e-12, f64::max);
        for (i, g) in self.groups.iter().enumerate() {
            let floor = height - (n - 1 - i) as f32 * step;
            let color = named_color(&theme, t, i, n);
            let top: Vec<Point> = shapes[i]
                .iter()
                .enumerate()
                .map(|(j, d)| {
                    Point::new(
                        WIDE * j as f32 / (STEPS - 1) as f32,
                        floor - 1.0 - (d / most) as f32 * (step * self.overlap - 4.0),
                    )
                })
                .collect();
            let mut under = top.clone();
            under.push(Point::new(WIDE, floor));
            under.push(Point::new(0.0, floor));
            let lit = self.common.active == Some(i);
            // Opaque, so a hill hides the feet of the one behind it.
            let fill = c.page.mix(color, if lit { 0.8 } else { 0.5 });
            board.drawn(closed(&under), |p| {
                p.key(format!("{}:hill:{i}", self.common.key))
                    .path_fill_gradient(run_along(
                        180.0,
                        ((floor - step * self.overlap) / height, fill),
                        (floor / height, c.page.mix(color, 0.06)),
                    ))
                    .animate(gentle(t))
                    .enter(mark_in(t, i, 0.0, 8.0))
            });
            board.drawn(Path::polyline(&top), |p| {
                p.path_stroke(color, 1.75)
                    .stroke_join(Join::Round)
                    .enter(draw_in(t, i))
            });
            board.layer(
                weft::text(g.name.clone())
                    .absolute()
                    .start(4.0)
                    .top(floor - theme.tick_size(t) * 1.6)
                    .font_size(theme.tick_size(t))
                    .weight(t.text.weight.medium)
                    .color(c.text_body)
                    .wrap(false),
            );
            let middle = quantile(&sorted(&g.values), 0.5).unwrap_or(scale.lo);
            board.mark(Mark {
                x: scale.share(middle),
                y: floor - step * 0.5,
                wide: Wide::Px(120.0),
                high: step,
                words: (g.name.clone(), in_words(cx, &theme, &g.values)),
            });
        }
        board.x_axis(
            ticks
                .iter()
                .map(|v| (scale.share(*v), theme.format_value(cx, *v))),
            true,
        );
        board.build(cx, self.common, &theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_dot_of_a_swarm_covers_another() {
        let ys: Vec<f32> = (0..80).map(|i| ((i * 37) % 23) as f32).collect();
        let xs = swarm(&ys, 6.0);
        for a in 0..ys.len() {
            for b in 0..a {
                let d = ((xs[a] - xs[b]).powi(2) + (ys[a] - ys[b]).powi(2)).sqrt();
                assert!(d > 5.9, "{a} and {b} are {d} apart");
            }
        }
        assert_eq!(swarm(&[5.0], 6.0), vec![0.0]);
    }
}
