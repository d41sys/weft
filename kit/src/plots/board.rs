//! What the charts of this module are drawn on: a box with a grid, marks that can be reached
//! by pointer and keys, and the words of the one a person is on beside it.

use std::rc::Rc;

use weft::{
    Act, Align, Cross, Cursor, Cx, Direction, El, Justify, Key, KeyEvent, Path, Placement, Point,
    Rect, Role, Side, col, el, overlay, path, row, text,
};

use crate::chart_parts::{ChartBase, LegendEntry};
use crate::choice::{Axis, Move, key_move};
use crate::data_theme::DataTheme;
use crate::line_chart::nice_ticks;
use crate::look::{Handler, overlay_surface};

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

/// A place on the board a person can be on.
pub(super) struct Mark {
    /// The middle, as a share of the width.
    pub(super) x: f32,
    /// The middle in px from the top.
    pub(super) y: f32,
    /// The size in px of what the pointer reaches.
    pub(super) reach: (f32, f32),
    /// What it is and what it says.
    pub(super) words: (String, String),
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
    legend: Vec<LegendEntry>,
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
            legend: Vec::new(),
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

    pub(super) fn legend(&mut self, entries: impl IntoIterator<Item = LegendEntry>) {
        self.legend = entries.into_iter().collect();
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
                let (w, h) = (m.reach.0.max(14.0), m.reach.1.max(14.0));
                plot = plot.child(
                    el().key(format!("{id}:mark:{i}"))
                        .absolute()
                        .start_frac(m.x)
                        .margin_start(-w * 0.5)
                        .top(m.y - h * 0.5)
                        .size(w, h)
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
        if let Some(m) = active.and_then(|a| self.marks.get(a)) {
            plot = plot.children(card(cx, id, m));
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
        let mut out = col()
            .w_full()
            .gap(6.0)
            .dir(Direction::Ltr)
            .child(across.child(plot));
        if !self.x_ticks.is_empty() {
            out = out.child(row().w_full().child(el().w(gutter).shrink(0.0)).child(
                el().grow(1.0).h(size * 1.6).a11y_hidden(true).children(
                    self.x_ticks.into_iter().map(|(x, s)| {
                        row()
                            .absolute()
                            .start_frac(x)
                            .margin_start(-60.0)
                            .top(0.0)
                            .w(120.0)
                            .justify(Justify::Center)
                            .child(words(s))
                    }),
                ),
            ));
        }
        out
    }
}

/// The words of a mark in a card over it, or on the side of it with room.
fn card<S: 'static>(cx: &Cx, id: &str, m: &Mark) -> [El<S>; 2] {
    let t = cx.theme();
    let c = &t.colors;
    let (what, says) = m.words.clone();
    let at = format!("{id}:at");
    [
        el().key(at.clone())
            .absolute()
            .start_frac(m.x)
            .margin_start(m.reach.0 * -0.5)
            .top(m.y - m.reach.1 * 0.5)
            .size(m.reach.0, m.reach.1)
            .ignore_pointer(),
        overlay_surface(
            t,
            overlay()
                .key(format!("{id}:card"))
                .anchor(at)
                .placement(Placement {
                    side: Side::Top,
                    cross: Cross::Center,
                    gap: 6.0,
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
