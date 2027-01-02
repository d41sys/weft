//! What the charts of this module are drawn on: a box with a grid, marks that can be reached
//! by pointer and keys, and the words of the one a person is on beside it.

use std::rc::Rc;

use weft::{
    Act, Align, ColorExt, Cross, Cursor, Cx, Direction, Edges, El, Family, Justify, Key, KeyEvent,
    Path, Placement, Point, Rect, Role, Side, col, el, overlay, path, row, text,
};

use crate::breakpoint::is_narrow;
use crate::chart_parts::{ChartBase, LegendEntry};
use crate::choice::{Axis, Move, key_move};
use crate::data_theme::{DataMode, DataTheme};
use crate::line_chart::nice_ticks;
use crate::look::{Handler, overlay_surface, scaled};

/// What a path over the whole board is drawn in: x from 0 to this, stretched to the width it is
/// given.
pub(super) const WIDE: f32 = 1000.0;

/// What each chart keeps besides its data.
pub(super) struct Common<S> {
    pub(super) key: Key,
    pub(super) label: String,
    pub(super) height: f32,
    pub(super) active: Option<usize>,
    pub(super) on_active: Option<Handler<S, Option<usize>>>,
    pub(super) base: ChartBase<S>,
}

impl<S: 'static> Common<S> {
    pub(super) fn new(key: Key, label: String, height: f32) -> Common<S> {
        Common {
            key,
            label,
            height,
            active: None,
            on_active: None,
            base: ChartBase::framed(false),
        }
    }

    /// How strong mark `i` is: the others step back while one is active.
    pub(super) fn dim(&self, i: usize) -> f32 {
        if self.active.is_none_or(|a| a == i) {
            1.0
        } else {
            0.32
        }
    }
}

/// The builders each of these charts has: the ones all charts share, its height, and the mark a
/// person is on.
macro_rules! board_builders {
    () => {
        $crate::chart_parts::chart_builders!(common.base);

        /// How high the plot is in px.
        pub fn height(mut self, px: f32) -> Self {
            if px.is_finite() {
                self.common.height = px.clamp(40.0, 1200.0);
            }
            self
        }

        /// The mark a person is on, which the app keeps.
        pub fn active(mut self, mark: Option<usize>) -> Self {
            self.common.active = mark;
            self
        }

        /// Runs as the pointer or the arrow keys reach a mark, with `None` when they leave.
        /// Without it the chart is a picture.
        pub fn on_active(
            mut self,
            f: impl Fn(&mut S, &mut weft::Act, Option<usize>) + 'static,
        ) -> Self {
            self.common.on_active = Some(std::rc::Rc::new(f));
            self
        }
    };
}
pub(super) use board_builders;

/// About how wide a plot is in this window, for what has to fit before it is laid out: the
/// window less the padding of a page and a card.
pub(super) fn narrow_room(cx: &Cx) -> f32 {
    (cx.size().0 - scaled(cx.theme(), 96.0)).max(120.0)
}

/// The colour of one of `n` things that each have their name written by them. Past the four
/// colours of the theme they come round again, in place of more hues.
pub(super) fn named_color(theme: &DataTheme, t: &weft::Theme, i: usize, n: usize) -> weft::Color {
    if theme.mode == DataMode::Categorical && n > 4 {
        // The second time round a colour is lighter, so no two neighbours are the same.
        let light = ((i / 4) as f32 * 0.45).min(0.7);
        theme.series_color(t, i % 4, 4).mix(t.colors.raised, light)
    } else {
        theme.series_color(t, i, n)
    }
}

/// How wide the thing of a mark is: in px, or as a share of the width of the board.
#[derive(Clone, Copy)]
pub(super) enum Wide {
    Px(f32),
    Share(f32),
    /// A share with names at its ends, so no card goes beside it, and the px each of the two
    /// names takes of it: the card stands between them.
    Between(f32, (f32, f32)),
}

/// A place on the board a person can be on.
pub(super) struct Mark {
    /// The middle, as a share of the width.
    pub(super) x: f32,
    /// The middle in px from the top.
    pub(super) y: f32,
    /// How wide the thing is that the pointer reaches.
    pub(super) wide: Wide,
    /// How high it is in px.
    pub(super) high: f32,
    /// What it is and what it says.
    pub(super) words: (String, String),
}

impl Mark {
    /// A box over the thing, at least `least` px each way.
    fn over<S>(&self, key: String, least: f32) -> El<S> {
        let high = self.high.max(least);
        let e = el().key(key).absolute().top(self.y - high * 0.5).h(high);
        match self.wide {
            Wide::Px(w) => {
                let w = w.max(least);
                e.start_frac(self.x).margin_start(-w * 0.5).w(w)
            }
            Wide::Share(s) | Wide::Between(s, _) => {
                e.start_frac(self.x - s * 0.5).w_frac(s).min_w(least)
            }
        }
    }
}

/// A value axis: `lo` at the bottom of a board, `hi` at its top.
#[derive(Clone, Copy)]
pub(super) struct Scale {
    pub(super) lo: f64,
    pub(super) hi: f64,
}

impl Scale {
    /// An axis with round ends around `span`, and its ticks.
    pub(super) fn round(span: (f64, f64), count: usize) -> (Scale, Vec<f64>) {
        let ticks = nice_ticks(span.0, span.1, count);
        let lo = ticks.first().copied().unwrap_or(0.0);
        let hi = ticks.last().copied().unwrap_or(1.0);
        (Scale { lo, hi }, ticks)
    }

    /// How far up the axis `v` is, 0 to 1.
    pub(super) fn share(self, v: f64) -> f32 {
        let span = self.hi - self.lo;
        if v.is_finite() && span > 0.0 {
            ((v - self.lo) / span).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    /// Where `v` is in px from the top of a board of `height`.
    pub(super) fn y(self, v: f64, height: f32) -> f32 {
        (1.0 - self.share(v)) * height
    }
}

/// The board itself.
pub(super) struct Board<S> {
    height: f32,
    /// A width in px, for what is round; the width it is given without one.
    width: Option<f32>,
    layers: Vec<El<S>>,
    marks: Vec<Mark>,
    y_ticks: Vec<(f32, String)>,
    x_ticks: Vec<(f32, String)>,
    x_lines: bool,
    /// The words under the plot are names, cut short where they stand close; else they are
    /// steps of a scale, and only as many are written as fit.
    x_named: bool,
    /// Each mark has its words written by it, so no card says them.
    written: bool,
    legend: Vec<LegendEntry>,
    /// What is measured across, and up.
    titles: Option<(String, String)>,
}

impl<S: 'static> Board<S> {
    pub(super) fn new(height: f32) -> Board<S> {
        Board {
            height,
            width: None,
            layers: Vec::new(),
            marks: Vec::new(),
            y_ticks: Vec::new(),
            x_ticks: Vec::new(),
            x_lines: false,
            x_named: false,
            written: false,
            legend: Vec::new(),
            titles: None,
        }
    }

    /// A board as wide as it is high.
    pub(super) fn round(size: f32) -> Board<S> {
        let mut b = Board::new(size);
        b.width = Some(size);
        b
    }

    pub(super) fn layer(&mut self, layer: El<S>) {
        self.layers.push(layer);
    }

    /// A path over the whole board: x in 0..[`WIDE`], y in px.
    pub(super) fn drawn(&mut self, shape: Path, paint: impl FnOnce(El<S>) -> El<S>) {
        let view = Rect::new(0.0, 0.0, self.width.unwrap_or(WIDE), self.height);
        let layer = path(shape);
        let layer = if self.width.is_some() {
            layer.view_box(view)
        } else {
            layer.view_box_stretched(view)
        };
        self.layers.push(paint(
            layer.absolute().left(0.0).top(0.0).w_full().h(self.height),
        ));
    }

    pub(super) fn mark(&mut self, mark: Mark) {
        self.marks.push(mark);
    }

    /// Lines across at the ticks of `scale`, with what each says.
    pub(super) fn y_axis(&mut self, scale: Scale, ticks: &[f64], say: impl Fn(f64) -> String) {
        self.y_ticks = ticks
            .iter()
            .map(|v| (scale.y(*v, self.height), say(*v)))
            .collect();
    }

    /// Words under the plot at shares of its width; `lines` also draws a line up from each.
    pub(super) fn x_axis(&mut self, ticks: impl IntoIterator<Item = (f32, String)>, lines: bool) {
        self.x_ticks = ticks.into_iter().collect();
        self.x_lines = lines;
    }

    /// Names under the plot, each at the middle of its own part of it.
    pub(super) fn x_names(&mut self, names: impl IntoIterator<Item = (f32, String)>) {
        self.x_ticks = names.into_iter().collect();
        self.x_named = true;
    }

    /// The marks say what they are where they stand.
    pub(super) fn written(&mut self) {
        self.written = true;
    }

    pub(super) fn legend(&mut self, entries: impl IntoIterator<Item = LegendEntry>) {
        self.legend = entries.into_iter().collect();
    }

    /// What the two axes measure: across, then up.
    pub(super) fn titles(&mut self, titles: Option<(String, String)>) {
        self.titles = titles;
    }

    /// The chart: the board in the frame every chart has.
    pub(super) fn build(self, cx: &Cx, common: Common<S>, theme: &DataTheme) -> El<S> {
        let t = cx.theme();
        let Common {
            key,
            label,
            active,
            on_active,
            base,
            ..
        } = common;
        let id = key.as_str().to_string();
        let no_data = self.layers.is_empty();
        let height = self.height;
        let legend = (!self.legend.is_empty()).then(|| {
            base.legend(format!("{id}:legend"), self.legend.clone())
                .build(cx)
        });
        let name = label.clone();
        let role = if on_active.is_some() {
            Role::Group
        } else {
            Role::Image
        };
        base.frame(cx, key, label, role, no_data, height, || {
            let plot = self.plot(cx, &id, name, active, on_active, theme);
            col()
                .w_full()
                .gap(t.spacing.s3)
                .children(legend)
                .child(plot)
        })
    }

    fn plot(
        self,
        cx: &Cx,
        id: &str,
        name: String,
        active: Option<usize>,
        on_active: Option<Handler<S, Option<usize>>>,
        theme: &DataTheme,
    ) -> El<S> {
        let t = cx.theme();
        let height = self.height;
        let size = theme.tick_size(t);
        let ink = theme.tick_color(t);
        let words = |s: String| {
            text(s)
                .font_size(size)
                .color(ink)
                .tabular_nums()
                .wrap(false)
                .shrink(0.0)
        };
        let active = active.filter(|a| *a < self.marks.len());

        let mut plot = el()
            .key(format!("{id}:plot"))
            .role(Role::Image)
            .label(match active {
                Some(a) => {
                    let (what, says) = &self.marks[a].words;
                    format!("{name}: {what}, {says}")
                }
                None => name,
            })
            .h(height)
            .radius(t.radii.small);
        plot = match self.width {
            Some(w) => plot.w(w).shrink(0.0),
            None => plot.grow(1.0).min_w(0.0),
        };
        if theme.grid.horizontal() {
            plot = plot.children(self.y_ticks.iter().map(|(y, _)| {
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .top(y.min(height - 1.0))
                    .h(1.0)
                    .fill(theme.grid_color(t))
            }));
        }
        if self.x_lines {
            plot = plot.children(self.x_ticks.iter().map(|(x, _)| {
                el().absolute()
                    .start_frac(*x)
                    .top(0.0)
                    .size(1.0, height)
                    .fill(theme.grid_color(t))
            }));
        }
        plot = plot.children(self.layers);

        if let Some(f) = on_active {
            let count = self.marks.len();
            for (i, m) in self.marks.iter().enumerate() {
                let f = Rc::clone(&f);
                plot = plot.child(
                    m.over(format!("{id}:mark:{i}"), 14.0)
                        .cursor(Cursor::Pointer)
                        .on_hover_with(move |s, a, over| {
                            if over {
                                f(s, a, Some(i));
                            }
                        }),
                );
            }
            let leave = Rc::clone(&f);
            plot = plot
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .on_hover_with(move |s, a, over| {
                    if !over {
                        leave(s, a, None);
                    }
                })
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    if ev.key == "Escape" {
                        f(s, a, None);
                        return active.is_some();
                    }
                    let to = key_move(ev, Axis::Both, false).and_then(|m| step(count, active, m));
                    if to.is_some() {
                        f(s, a, to);
                    }
                    to.is_some()
                });
        }
        if let Some(m) = active.and_then(|a| self.marks.get(a))
            && !self.written
        {
            plot = plot.children(card(cx, id, m, height, self.width));
        }

        let gutter = self
            .y_ticks
            .iter()
            .map(|(_, s)| s.chars().count())
            .max()
            .map_or(0.0, |n| (n as f32 * size * 0.6).ceil() + 8.0);
        let mut across = row().w_full();
        if self.width.is_some() {
            across = across.justify(Justify::Center);
        }
        if gutter > 0.0 {
            // Room for the upper half of the word at the top of the axis.
            across = across.margin_edges(Edges {
                top: size * 0.7,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            });
            across = across.child(
                el().w(gutter)
                    .h(height)
                    .shrink(0.0)
                    .a11y_hidden(true)
                    .children(self.y_ticks.into_iter().map(|(y, s)| {
                        row()
                            .absolute()
                            .left(0.0)
                            .right(8.0)
                            .top(y - size)
                            .h(size * 2.0)
                            .align(Align::Center)
                            .justify(Justify::End)
                            .child(words(s))
                    })),
            );
        }
        let (x_title, y_title) = self.titles.unzip();
        let mut out = col()
            .w_full()
            .gap(6.0)
            .dir(Direction::Ltr)
            .children(y_title.map(words))
            .child(across.child(plot));
        if !self.x_ticks.is_empty() {
            // Less on a phone, or the box of a word near the end goes past the window.
            let most = if is_narrow(cx) {
                narrow_room(cx) * 0.25
            } else {
                f32::INFINITY
            };
            let wide = scaled(t, 120.0).min(most);
            let under: Vec<El<S>> = if self.x_named {
                let at: Vec<f32> = self.x_ticks.iter().map(|(x, _)| *x).collect();
                self.x_ticks
                    .into_iter()
                    .enumerate()
                    .map(|(i, (x, s))| {
                        // As wide as the way to the nearest neighbour or end allows.
                        let near = [i.checked_sub(1), Some(i + 1)]
                            .into_iter()
                            .flatten()
                            .filter_map(|j| at.get(j))
                            .map(|n| (n - x).abs())
                            .fold(2.0 * x.min(1.0 - x), f32::min);
                        row()
                            .absolute()
                            .start_frac(x - near * 0.5)
                            .top(0.0)
                            .w_frac(near)
                            .justify(Justify::Center)
                            .pad_xy(1.0, 0.0)
                            .child(words(s).shrink(1.0).min_w(0.0).max_lines(1))
                    })
                    .collect()
            } else {
                let widest = self
                    .x_ticks
                    .iter()
                    .map(|(_, s)| {
                        let weight = t.text.weight.regular;
                        cx.measure_text(s, size, weight, Family::Text, None).width
                    })
                    .fold(0.0_f32, f32::max);
                // An end's words start or end at it, so its neighbour needs half as much more.
                let apart = (widest + 6.0) * 1.5 / (narrow_room(cx) - gutter).max(1.0);
                let mut last = f32::NEG_INFINITY;
                self.x_ticks
                    .into_iter()
                    .filter(|(x, _)| {
                        let fits = x - last >= apart;
                        if fits {
                            last = *x;
                        }
                        fits
                    })
                    .map(|(x, s)| {
                        let at = row().absolute().start_frac(x).top(0.0).w(wide);
                        // The words at the ends stay inside the plot.
                        if x <= 0.03 {
                            at.justify(Justify::Start)
                        } else if x >= 0.97 {
                            at.margin_start(-wide).justify(Justify::End)
                        } else {
                            at.margin_start(-wide * 0.5).justify(Justify::Center)
                        }
                        .child(words(s))
                    })
                    .collect()
            };
            out = out.child(
                row().w_full().child(el().w(gutter).shrink(0.0)).child(
                    el().grow(1.0)
                        .h(size * 1.6)
                        .a11y_hidden(true)
                        .children(under),
                ),
            );
        }
        out.children(x_title.map(|s| row().w_full().justify(Justify::End).child(words(s))))
    }
}

/// The words of a mark in a card that covers neither it nor what is above the plot: beside it
/// toward the middle of the plot, over or under what takes up most of the width, and outside a
/// round chart, beside it or under it as the window has the room.
fn card<S: 'static>(cx: &Cx, id: &str, m: &Mark, height: f32, round: Option<f32>) -> [El<S>; 2] {
    let t = cx.theme();
    let c = &t.colors;
    let (what, says) = m.words.clone();
    let at = format!("{id}:at");
    let upper = m.y <= height * 0.5;
    let outward = round.is_some_and(|w| (cx.size().0 - w) * 0.5 >= scaled(t, 220.0));
    let beside = cx.size().0 >= scaled(t, 600.0)
        && !matches!(m.wide, Wide::Between(..))
        && !matches!(m.wide, Wide::Share(s) if s >= 0.6);
    let (side, cross, gap) = if outward {
        // Past the names that stand round the ring.
        let side = if m.x < 0.5 { Side::Start } else { Side::End };
        (side, Cross::Center, scaled(t, 40.0))
    } else if round.is_some() {
        (Side::Bottom, Cross::Center, 6.0)
    } else if beside {
        let side = if m.x > 0.5 { Side::Start } else { Side::End };
        (side, if upper { Cross::Start } else { Cross::End }, 8.0)
    } else {
        // Where the plot has more room beside the thing.
        let side = if height - (m.y + m.high * 0.5) >= m.y - m.high * 0.5 {
            Side::Bottom
        } else {
            Side::Top
        };
        // Near an end of the plot the card starts or ends with the thing.
        let cross = match m.x {
            _ if matches!(m.wide, Wide::Between(..)) => Cross::Center,
            x if x < 0.2 => Cross::Start,
            x if x > 0.8 => Cross::End,
            _ => Cross::Center,
        };
        (side, cross, 6.0)
    };
    let anchor = match round {
        // The whole width of the ring, level with the mark.
        Some(_) if outward => el()
            .key(at.clone())
            .absolute()
            .left(0.0)
            .right(0.0)
            .top(m.y - 1.0)
            .h(2.0),
        // All of the ring.
        Some(_) => el()
            .key(at.clone())
            .absolute()
            .left(0.0)
            .right(0.0)
            .top(0.0)
            .h(height),
        None => match m.wide {
            // Between the words that stand on its two ends.
            Wide::Between(_, (start, end)) => m
                .over(format!("{at}:whole"), 1.0)
                .pad_start(start)
                .pad_end(end)
                .child(el().key(at.clone()).grow(1.0).h_full()),
            _ => m.over(at.clone(), 1.0),
        },
    };
    [
        anchor.ignore_pointer(),
        overlay_surface(
            t,
            overlay()
                .key(format!("{id}:card"))
                .anchor(at)
                .placement(Placement {
                    side,
                    cross,
                    gap,
                    ..Placement::default()
                })
                .passive()
                .pad_xy(t.spacing.s2, 5.0)
                .gap(1.0)
                .a11y_hidden(true)
                .child(
                    text(what)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                )
                .child(
                    text(says)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .tabular_nums()
                        .color(c.text_strong)
                        .wrap(false),
                ),
        ),
    ]
}

/// The mark a key's move reaches from `at` among `count`; the ends are joined.
fn step(count: usize, at: Option<usize>, mv: Move) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (mv, at) {
        (Move::First, _) | (Move::Next, None) => 0,
        (Move::Last, _) | (Move::Previous, None) => last,
        (Move::Next, Some(i)) => (i + 1) % count,
        (Move::Previous, Some(i)) => (i + last) % count,
    })
}

/// A closed shape through `points`.
pub(super) fn closed(points: &[Point]) -> Path {
    let mut p = Path::polyline(points);
    p.close();
    p
}
