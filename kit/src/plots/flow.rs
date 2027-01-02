//! Where things go, and what they are made of, as ribbons, rings and wedges.

use std::f32::consts::{FRAC_PI_2, TAU};

use weft::{ColorExt, Cx, El, Family, Key, Path, Point, el, row, text};

use super::board::{Board, Common, Mark, WIDE, Wide, board_builders, named_color, narrow_room};
use super::stats::amount;
use crate::breakpoint::is_narrow;
use crate::chart_parts::LegendEntry;
use crate::data_theme::{run_along, run_outward};
use crate::look::{gentle, ink_on_fill, mark_in, scaled};

/// The point `turn` (0 at the top, clockwise, 1 once round) on the circle of `r` round `middle`.
fn on_circle(middle: Point, r: f32, turn: f32) -> Point {
    let a = turn * TAU - FRAC_PI_2;
    Point::new(middle.x + r * a.cos(), middle.y + r * a.sin())
}

/// A piece of a ring between two radii and two turns.
fn ring_piece(middle: Point, inner: f32, outer: f32, from: f32, to: f32) -> Path {
    let mut p = Path::new();
    let (start, sweep) = (from * TAU - FRAC_PI_2, (to - from) * TAU);
    p.move_to(on_circle(middle, outer, from));
    p.arc(middle, outer, outer, start, sweep);
    if inner > 0.0 {
        p.line_to(on_circle(middle, inner, to));
        p.arc(middle, inner, inner, start + sweep, -sweep);
    } else {
        p.line_to(middle);
    }
    p.close();
    p
}

// ---------------------------------------------------------------------------
// SankeyChart
// ---------------------------------------------------------------------------

/// A flow of a [`SankeyChart`] from one place to another, by their numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowLink {
    /// The place it leaves.
    pub from: usize,
    /// The place it comes to.
    pub to: usize,
    /// How much of it there is.
    pub value: f64,
}

impl FlowLink {
    /// `value` from one place to another.
    pub fn new(from: usize, to: usize, value: f64) -> FlowLink {
        FlowLink {
            from,
            to,
            value: amount(value),
        }
    }
}

/// Where one place of a Sankey chart is: its column, and its top and height in px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    column: usize,
    top: f32,
    high: f32,
    total: f64,
}

/// The column of each of `count` places: one after the last place that leads to it. Links that
/// lead back in a circle do not push a place further than there are places.
fn columns(count: usize, links: &[FlowLink]) -> Vec<usize> {
    let mut at = vec![0usize; count];
    for _ in 0..count {
        let mut moved = false;
        for l in links {
            let next = (at[l.from] + 1).min(count.saturating_sub(1));
            if at[l.to] < next {
                at[l.to] = next;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    at
}

/// Lays `count` places out in a box `height` high with `gap` px between two in a column; each
/// moves towards the middle of what leads to it, so ribbons cross little.
fn lay_out(count: usize, links: &[FlowLink], height: f32, gap: f32) -> Vec<Place> {
    let column = columns(count, links);
    let wide = column.iter().max().map_or(0, |m| m + 1);
    let mut places: Vec<Place> = (0..count)
        .map(|i| {
            let out: f64 = links.iter().filter(|l| l.from == i).map(|l| l.value).sum();
            let into: f64 = links.iter().filter(|l| l.to == i).map(|l| l.value).sum();
            Place {
                column: column[i],
                total: out.max(into),
                ..Place::default()
            }
        })
        .collect();
    let mut order: Vec<Vec<usize>> = vec![Vec::new(); wide];
    for (i, p) in places.iter().enumerate() {
        order[p.column].push(i);
    }
    let scale = order
        .iter()
        .filter_map(|members| {
            let sum: f64 = members.iter().map(|i| places[*i].total).sum();
            let room = (height - gap * members.len().saturating_sub(1) as f32).max(8.0);
            (sum > 0.0).then_some(room / sum as f32)
        })
        .fold(f32::INFINITY, f32::min);
    let scale = if scale.is_finite() { scale } else { 0.0 };
    for p in &mut places {
        p.high = (p.total as f32 * scale).max(1.0);
    }
    for (c, members) in order.iter_mut().enumerate() {
        if c > 0 {
            let centre = |i: usize| {
                let (sum, weight) = links
                    .iter()
                    .filter(|l| l.to == i && column[l.from] < c)
                    .fold((0.0, 0.0), |(s, w), l| {
                        let p = places[l.from];
                        (s + (p.top + p.high * 0.5) as f64 * l.value, w + l.value)
                    });
                if weight > 0.0 { sum / weight } else { f64::MAX }
            };
            let keys: Vec<(usize, f64)> = members.iter().map(|i| (*i, centre(*i))).collect();
            let mut keys = keys;
            keys.sort_by(|a, b| a.1.total_cmp(&b.1));
            *members = keys.into_iter().map(|k| k.0).collect();
        }
        let used: f32 = members.iter().map(|i| places[*i].high).sum::<f32>()
            + gap * members.len().saturating_sub(1) as f32;
        let mut top = (height - used) * 0.5;
        for i in members.iter() {
            places[*i].top = top;
            top += places[*i].high + gap;
        }
    }
    places
}

/// What flows from where to where, as ribbons as thick as the amounts, in columns from start to
/// end.
pub struct SankeyChart<S> {
    common: Common<S>,
    places: Vec<String>,
    links: Vec<FlowLink>,
}

impl<S: 'static> SankeyChart<S> {
    /// A chart called `label` of `places` and the `links` between them, which name places by their numbers.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        places: impl IntoIterator<Item = impl Into<String>>,
        links: impl IntoIterator<Item = FlowLink>,
    ) -> SankeyChart<S> {
        SankeyChart {
            common: Common::new(key.into(), label.into(), 280.0),
            places: places.into_iter().map(Into::into).collect(),
            links: links.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        const BAR: f32 = 10.0;
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        // Taller with larger words, so the names of two columns stay clear of each other.
        let height = scaled(t, self.common.height);
        let n = self.places.len();
        let links: Vec<FlowLink> = self
            .links
            .into_iter()
            .filter(|l| l.from < n && l.to < n && l.from != l.to && l.value > 0.0)
            .collect();
        let mut board = Board::new(height);
        if links.is_empty() {
            return board.build(cx, self.common, &theme);
        }
        let places = lay_out(n, &links, height, 14.0);
        let last = places.iter().map(|p| p.column).max().unwrap_or(0).max(1);
        // The bars stand in from the ends by their own width at any width of the chart, so the
        // ribbons run from middle to middle under them.
        let x = |column: usize| 0.012 + 0.976 * column as f32 / last as f32;
        let mut out: Vec<f32> = places.iter().map(|p| p.top).collect();
        let mut into = out.clone();
        let mut order: Vec<usize> = (0..links.len()).collect();
        order.sort_by(|a, b| {
            let key = |i: usize| (places[links[i].from].top, places[links[i].to].top);
            let (a, b) = (key(*a), key(*b));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        let mut ends = vec![(0.0_f32, 0.0_f32, 0.0_f32); links.len()];
        for &i in &order {
            ends[i].0 = out[links[i].from];
            let from = &places[links[i].from];
            ends[i].2 = (links[i].value / from.total.max(1e-12)) as f32 * from.high;
            out[links[i].from] += ends[i].2;
        }
        order.sort_by(|a, b| {
            let key = |i: usize| (places[links[i].to].top, places[links[i].from].top);
            let (a, b) = (key(*a), key(*b));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        for &i in &order {
            ends[i].1 = into[links[i].to];
            into[links[i].to] += ends[i].2;
        }
        // What the words beside a bar take of the room next to it.
        let name_room = |i: usize| {
            let size = t.text.xs.size;
            let wide = |words: &str, weight| {
                cx.measure_text(words, size, weight, weft::Family::default(), None)
                    .width
            };
            let total = theme.format_value(cx, places[i].total);
            BAR * 0.5
                + 18.0
                + wide(&self.places[i], t.text.weight.medium)
                + wide(&total, t.text.weight.regular)
        };
        for (i, l) in links.iter().enumerate() {
            let (a, b, thick) = ends[i];
            let (x0, x1) = (
                x(places[l.from].column) * WIDE,
                x(places[l.to].column) * WIDE,
            );
            let mid = (x0 + x1) * 0.5;
            let mut ribbon = Path::new();
            ribbon
                .move_to(Point::new(x0, a))
                .cubic_to(Point::new(mid, a), Point::new(mid, b), Point::new(x1, b))
                .line_to(Point::new(x1, b + thick))
                .cubic_to(
                    Point::new(mid, b + thick),
                    Point::new(mid, a + thick),
                    Point::new(x0, a + thick),
                )
                .close();
            // A ribbon goes from the colour of where it comes from to that of where it goes.
            let (color, onto) = (
                named_color(&theme, t, l.from, n),
                named_color(&theme, t, l.to, n),
            );
            let lit = self.common.active == Some(i);
            board.drawn(ribbon, |p| {
                // Lit, the names that lie on it can still be read.
                let a = if lit {
                    0.45
                } else if self.common.active.is_some() {
                    0.12
                } else {
                    0.32
                };
                theme
                    .shape(p, color.with_alpha(a), |from, _| {
                        run_along(90.0, (x0 / WIDE, from), (x1 / WIDE, onto.with_alpha(a)))
                    })
                    .key(format!("{}:link:{i}", self.common.key))
                    .animate(gentle(t))
                    .enter(mark_in(t, i, -6.0, 0.0))
            });
            board.mark(Mark {
                x: mid / WIDE,
                y: (a + b + thick) * 0.5,
                wide: Wide::Between(
                    (x1 - x0).abs() / WIDE,
                    (
                        name_room(l.from),
                        if places[l.to].column == last {
                            name_room(l.to)
                        } else {
                            0.0
                        },
                    ),
                ),
                high: thick,
                words: (
                    format!("{} → {}", self.places[l.from], self.places[l.to]),
                    theme.format_value(cx, l.value),
                ),
            });
        }
        for (i, p) in places.iter().enumerate() {
            if p.total <= 0.0 {
                continue;
            }
            let at = x(p.column);
            board.layer(
                theme.bar(
                    t,
                    el().absolute()
                        .start_frac(at)
                        .margin_start(-BAR * 0.5)
                        .top(p.top)
                        .size(BAR, p.high)
                        .radius(3.0_f32.min(p.high * 0.5)),
                    named_color(&theme, t, i, n),
                    0.0,
                ),
            );
            // A narrow window has room for the names alone; the card has the amounts.
            let total = (cx.size().0 >= scaled(t, 600.0)).then(|| {
                text(theme.format_value(cx, p.total))
                    .font_size(t.text.xs.size)
                    .tabular_nums()
                    .color(c.text_muted)
                    .wrap(false)
            });
            let words = row()
                .gap(6.0)
                .shrink(0.0)
                .child(
                    text(self.places[i].clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong)
                        .wrap(false),
                )
                .children(total);
            // On a phone no wider than the way to the next column, so none goes past the window.
            let apart = if is_narrow(cx) {
                (narrow_room(cx) / last as f32 - 24.0).max(1.0)
            } else {
                f32::INFINITY
            };
            let (wide, high) = (scaled(t, 220.0).min(apart), scaled(t, 20.0));
            let name = row()
                .absolute()
                .start_frac(at)
                .top(p.top + p.high * 0.5 - high * 0.5)
                .size(wide, high)
                .align(weft::Align::Center)
                .ignore_pointer();
            // The last column has no room after it.
            board.layer(if p.column == last {
                name.margin_start(-wide - 6.0 - BAR * 0.5)
                    .justify(weft::Justify::End)
                    .child(words)
            } else {
                name.margin_start(BAR * 0.5 + 6.0).child(words)
            });
        }
        board.build(cx, self.common, &theme)
    }
}

// ---------------------------------------------------------------------------
// ChordChart
// ---------------------------------------------------------------------------

/// What each of a few groups gives each other: the groups round a circle, ribbons between them.
pub struct ChordChart<S> {
    common: Common<S>,
    groups: Vec<String>,
    flows: Vec<Vec<f64>>,
}

impl<S: 'static> ChordChart<S> {
    /// A chart called `label` of `groups`; row by row, `flows` is what each gives to each.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        groups: impl IntoIterator<Item = impl Into<String>>,
        flows: impl IntoIterator<Item = Vec<f64>>,
    ) -> ChordChart<S> {
        ChordChart {
            common: Common::new(key.into(), label.into(), 280.0),
            groups: groups.into_iter().map(Into::into).collect(),
            flows: flows.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let theme = self.common.base.theme();
        let size = self.common.height;
        let mut board = Board::round(size);
        let middle = Point::new(size * 0.5, size * 0.5);
        let n = self.groups.len();
        let shown: Vec<bool> = (0..n).map(|i| !self.common.base.is_hidden(i)).collect();
        let flow = |a: usize, b: usize| {
            if shown[a] && shown[b] {
                amount(
                    self.flows
                        .get(a)
                        .and_then(|r| r.get(b))
                        .copied()
                        .unwrap_or(0.0),
                )
            } else {
                0.0
            }
        };
        let gives: Vec<f64> = (0..n).map(|a| (0..n).map(|b| flow(a, b)).sum()).collect();
        let whole: f64 = gives.iter().sum();
        if whole > 0.0 {
            let shown_count = gives.iter().filter(|g| **g > 0.0).count();
            let gap = if shown_count > 1 { 0.012_f32 } else { 0.0 };
            let turn = |v: f64| (v / whole) as f32 * (1.0 - gap * shown_count as f32);
            let mut start = vec![0.0_f32; n];
            let mut at = 0.0;
            for (i, g) in gives.iter().enumerate() {
                start[i] = at;
                if *g > 0.0 {
                    at += turn(*g) + gap;
                }
            }
            // Where on its arc group `a` gives to `b`.
            let slot = |a: usize, b: usize| {
                let from = start[a] + (0..b).map(|k| turn(flow(a, k))).sum::<f32>();
                (from, from + turn(flow(a, b)))
            };
            let outer = size * 0.5 - 1.0;
            let ring = (size * 0.045).clamp(6.0, 14.0);
            let r = outer - ring - 3.0;
            let mut order = 0;
            for a in 0..n {
                for b in a..n {
                    let (ab, ba) = (flow(a, b), flow(b, a));
                    if ab <= 0.0 && ba <= 0.0 {
                        continue;
                    }
                    let ((a0, a1), (b0, b1)) = (slot(a, b), slot(b, a));
                    let mut p = Path::new();
                    p.move_to(on_circle(middle, r, a0));
                    p.arc(middle, r, r, a0 * TAU - FRAC_PI_2, (a1 - a0) * TAU);
                    if a != b {
                        p.quad_to(middle, on_circle(middle, r, b0));
                        p.arc(middle, r, r, b0 * TAU - FRAC_PI_2, (b1 - b0) * TAU);
                    }
                    p.quad_to(middle, on_circle(middle, r, a0));
                    p.close();
                    let more = if ab >= ba { a } else { b };
                    let lit = self.common.active.is_none_or(|on| on == a || on == b);
                    let color = theme.series_color(t, more, n);
                    board.drawn(p, |p| {
                        theme
                            .shape(
                                p,
                                color.with_alpha(if lit { 0.6 } else { 0.1 }),
                                |rim, mid| run_outward((0.0, mid), (r, rim)),
                            )
                            .animate(gentle(t))
                            .enter(mark_in(t, order, 0.0, 0.0))
                    });
                    order += 1;
                }
            }
            for i in 0..n {
                if gives[i] <= 0.0 {
                    continue;
                }
                let (from, to) = (start[i], start[i] + turn(gives[i]));
                let color = theme.series_color(t, i, n);
                board.drawn(ring_piece(middle, outer - ring, outer, from, to), |p| {
                    theme
                        .shape(p, color, |rim, mid| {
                            run_outward((outer - ring * 2.0, mid), (outer, rim))
                        })
                        .opacity(self.common.dim(i))
                        .animate(gentle(t))
                });
                let p = on_circle(middle, outer - ring, (from + to) * 0.5);
                board.mark(Mark {
                    x: p.x / size,
                    y: p.y,
                    wide: Wide::Px(44.0),
                    high: 44.0,
                    words: (self.groups[i].clone(), theme.format_value(cx, gives[i])),
                });
            }
        }
        board.legend(
            self.groups
                .iter()
                .enumerate()
                .map(|(i, s)| LegendEntry::new(s.clone(), theme.series_color(t, i, n))),
        );
        board.build(cx, self.common, &theme)
    }
}

// ---------------------------------------------------------------------------
// SunburstChart
// ---------------------------------------------------------------------------

/// A part of a [`SunburstChart`] and the parts it is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct SunburstNode {
    /// What it is.
    pub name: String,
    /// How much it is, when it has no parts; else it is their sum.
    pub value: f64,
    /// What it is made of.
    pub parts: Vec<SunburstNode>,
}

impl SunburstNode {
    /// A part with nothing in it.
    pub fn new(name: impl Into<String>, value: f64) -> SunburstNode {
        SunburstNode {
            name: name.into(),
            value: amount(value),
            parts: Vec::new(),
        }
    }

    /// A part made of others.
    pub fn of(
        name: impl Into<String>,
        parts: impl IntoIterator<Item = SunburstNode>,
    ) -> SunburstNode {
        SunburstNode {
            name: name.into(),
            value: 0.0,
            parts: parts.into_iter().collect(),
        }
    }

    /// How much it is, with everything in it.
    pub fn total(&self) -> f64 {
        if self.parts.is_empty() {
            self.value
        } else {
            self.parts.iter().map(SunburstNode::total).sum()
        }
    }

    /// How many rings it and what is in it take.
    fn depth(&self) -> usize {
        1 + self
            .parts
            .iter()
            .map(SunburstNode::depth)
            .max()
            .unwrap_or(0)
    }
}

/// One piece of a sunburst: which ring, from and to in turns, which of the first ring it is
/// in, its way there and how much it is.
struct Piece {
    ring: usize,
    from: f32,
    to: f32,
    root: usize,
    way: String,
    name: String,
    value: f64,
}

fn pieces(
    nodes: &[SunburstNode],
    ring: usize,
    from: f32,
    whole: f64,
    root: Option<usize>,
    way: &str,
    out: &mut Vec<Piece>,
) {
    let mut at = from;
    for (i, n) in nodes.iter().enumerate() {
        let value = n.total();
        let to = at + (value / whole) as f32;
        if value > 0.0 {
            let root = root.unwrap_or(i);
            let way = if way.is_empty() {
                n.name.clone()
            } else {
                format!("{way} › {}", n.name)
            };
            out.push(Piece {
                ring,
                from: at,
                to,
                root,
                way: way.clone(),
                name: n.name.clone(),
                value,
            });
            pieces(&n.parts, ring + 1, at, whole, Some(root), &way, out);
        }
        at = to;
    }
}

/// Parts within parts as rings: the first ring is the whole split once, each ring outside it
/// splits the one within.
pub struct SunburstChart<S> {
    common: Common<S>,
    nodes: Vec<SunburstNode>,
}

impl<S: 'static> SunburstChart<S> {
    /// A chart called `label` of the parts in `nodes`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        nodes: impl IntoIterator<Item = SunburstNode>,
    ) -> SunburstChart<S> {
        SunburstChart {
            common: Common::new(key.into(), label.into(), 300.0),
            nodes: nodes.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let size = self.common.height;
        let mut board = Board::round(size);
        let middle = Point::new(size * 0.5, size * 0.5);
        let whole: f64 = self.nodes.iter().map(SunburstNode::total).sum();
        let mut all = Vec::new();
        if whole > 0.0 {
            pieces(&self.nodes, 0, 0.0, whole, None, "", &mut all);
        }
        let rings = self
            .nodes
            .iter()
            .map(SunburstNode::depth)
            .max()
            .unwrap_or(1);
        let hole = size * 0.16;
        let band = (size * 0.5 - hole) / rings as f32;
        let n = self.nodes.len();
        for (i, piece) in all.iter().enumerate() {
            let inner = hole + band * piece.ring as f32;
            // Each ring is paler than the one it splits, and a piece that steps back is paler
            // still, its words with it.
            let color = c.raised.mix(
                theme
                    .series_color(t, piece.root, n)
                    .mix(c.raised, 0.18 * piece.ring as f32),
                self.common.dim(i),
            );
            board.drawn(
                ring_piece(middle, inner, inner + band, piece.from, piece.to),
                |p| {
                    let far = theme.fill_under_words(t, color).fade.unwrap_or(color);
                    p.path_fill_gradient(run_outward((inner, far), (inner + band, color)))
                        .path_stroke(c.raised, 1.5)
                        .animate(gentle(t))
                        .enter(mark_in(t, i, 0.0, 0.0))
                },
            );
            let at = on_circle(middle, inner + band * 0.5, (piece.from + piece.to) * 0.5);
            let round = (piece.to - piece.from) * TAU * (inner + band * 0.5);
            let room = cx.measure_text(
                &piece.name,
                t.text.xs.size,
                t.text.weight.regular,
                Family::Text,
                None,
            );
            let (w, h) = (room.width, t.text.xs.size * 1.2);
            // Only words that stay inside their own piece, give or take a px or two.
            let fits = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
                .iter()
                .all(|(sx, sy)| {
                    let (dx, dy): (f32, f32) = (
                        at.x + sx * w * 0.5 - middle.x,
                        at.y + sy * h * 0.5 - middle.y,
                    );
                    let r = dx.hypot(dy);
                    let turn = (dx.atan2(-dy) / TAU).rem_euclid(1.0);
                    (inner - 2.0..=inner + band + 2.0).contains(&r)
                        && (piece.from - 0.01..=piece.to + 0.01).contains(&turn)
                });
            if fits {
                board.layer(
                    row()
                        .absolute()
                        .left(at.x - w)
                        .top(at.y - h)
                        .size(w * 2.0, h * 2.0)
                        .center()
                        .ignore_pointer()
                        .child(
                            text(piece.name.clone())
                                .font_size(t.text.xs.size)
                                .color(ink_on_fill(color))
                                .wrap(false),
                        ),
                );
            }
            board.mark(Mark {
                x: at.x / size,
                y: at.y,
                wide: Wide::Px(round.min(band * 1.2)),
                high: band * 0.9,
                words: (
                    piece.way.clone(),
                    format!(
                        "{} ({})",
                        theme.format_value(cx, piece.value),
                        cx.percent(piece.value / whole, 0)
                    ),
                ),
            });
        }
        if whole > 0.0 {
            board.layer(
                row()
                    .absolute()
                    .left(middle.x - hole)
                    .top(middle.y - scaled(t, 12.0))
                    .size(hole * 2.0, scaled(t, 24.0))
                    .center()
                    .ignore_pointer()
                    .child(
                        text(theme.format_value(cx, whole))
                            .font_size(t.text.lg.size)
                            .weight(t.text.weight.semibold)
                            .tabular_nums()
                            .color(c.text_strong)
                            .wrap(false),
                    ),
            );
        }
        board.build(cx, self.common, &theme)
    }
}

// ---------------------------------------------------------------------------
// PolarAreaChart
// ---------------------------------------------------------------------------

/// A wedge of a [`PolarAreaChart`].
#[derive(Clone, Debug, PartialEq)]
pub struct PolarPart {
    /// What it is.
    pub name: String,
    /// How much it is: the area of its wedge.
    pub value: f64,
}

impl PolarPart {
    /// `name`, as large as `value`.
    pub fn new(name: impl Into<String>, value: f64) -> PolarPart {
        PolarPart {
            name: name.into(),
            value: amount(value),
        }
    }
}

/// A few amounts that belong round a clock (months, hours, winds): wedges of one angle, each as
/// large in area as its value.
pub struct PolarAreaChart<S> {
    common: Common<S>,
    parts: Vec<PolarPart>,
}

impl<S: 'static> PolarAreaChart<S> {
    /// A chart called `label` of `parts`, clockwise from the top.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        parts: impl IntoIterator<Item = PolarPart>,
    ) -> PolarAreaChart<S> {
        PolarAreaChart {
            common: Common::new(key.into(), label.into(), 280.0),
            parts: parts.into_iter().collect(),
        }
    }

    board_builders!();

    /// Builds the element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let theme = self.common.base.theme();
        let size = self.common.height;
        let mut board = Board::round(size);
        let middle = Point::new(size * 0.5, size * 0.5);
        let n = self.parts.len();
        let most = self.parts.iter().map(|p| p.value).fold(1e-12, f64::max);
        let outer = size * 0.5 - scaled(t, 22.0);
        // One amount, so one colour: the names say which wedge is which.
        let color = theme.series_color(t, 0, 1);
        if n > 0 {
            for ring in 1..=3 {
                // Rings at equal steps of value, so they stand closer the further out they are.
                let r = outer * (ring as f32 / 3.0).sqrt();
                board.drawn(Path::circle(middle, r), |p| {
                    p.path_stroke(theme.grid_color(t), 1.0)
                });
            }
        }
        for (i, part) in self.parts.iter().enumerate() {
            let (from, to) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let r = outer * (part.value / most).sqrt() as f32;
            board.drawn(ring_piece(middle, 0.0, r.max(0.5), from, to), |p| {
                p.path_fill_gradient(run_outward(
                    (0.0, color.with_alpha(0.15)),
                    (r.max(1.0), color.with_alpha(0.75)),
                ))
                .path_stroke(color, 1.5)
                .opacity(self.common.dim(i))
                .animate(gentle(t))
                .enter(mark_in(t, i, 0.0, 0.0))
            });
            let turn = (from + to) * 0.5;
            let name = on_circle(middle, outer + scaled(t, 12.0), turn);
            let (w, h) = (scaled(t, 80.0), scaled(t, 16.0));
            board.layer(
                row()
                    .absolute()
                    .left(name.x - w * 0.5)
                    .top(name.y - h * 0.5)
                    .size(w, h)
                    .center()
                    .ignore_pointer()
                    .child(
                        text(part.name.clone())
                            .font_size(theme.tick_size(t))
                            .color(c.text_muted)
                            .wrap(false),
                    ),
            );
            let at = on_circle(middle, (r * 0.62).max(12.0), turn);
            let wide = (TAU / n as f32 * r * 0.6).max(16.0);
            board.mark(Mark {
                x: at.x / size,
                y: at.y,
                wide: Wide::Px(wide),
                high: wide,
                words: (part.name.clone(), theme.format_value(cx, part.value)),
            });
        }
        board.build(cx, self.common, &theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_stand_after_what_leads_to_them_and_do_not_overlap() {
        let links = [
            FlowLink::new(0, 2, 5.0),
            FlowLink::new(1, 2, 3.0),
            FlowLink::new(2, 3, 6.0),
            FlowLink::new(2, 4, 2.0),
            FlowLink::new(0, 4, 1.0),
        ];
        let p = lay_out(5, &links, 200.0, 10.0);
        let columns: Vec<usize> = p.iter().map(|p| p.column).collect();
        assert_eq!(columns, [0, 0, 1, 2, 2]);
        assert_eq!(p[2].total, 8.0);
        assert!(p[1].top >= p[0].top + p[0].high + 9.9 || p[0].top >= p[1].top + p[1].high + 9.9);
        assert!(p.iter().all(|p| p.top >= -0.01 && p.top + p.high <= 200.01));
    }

    #[test]
    fn a_circle_of_links_ends() {
        let links = [FlowLink::new(0, 1, 1.0), FlowLink::new(1, 0, 1.0)];
        assert_eq!(lay_out(2, &links, 100.0, 8.0).len(), 2);
    }

    #[test]
    fn a_part_is_the_sum_of_what_is_in_it() {
        let n = SunburstNode::of(
            "a",
            [SunburstNode::new("b", 2.0), SunburstNode::new("c", 3.0)],
        );
        assert_eq!((n.total(), n.depth()), (5.0, 2));
        assert_eq!(SunburstNode::new("x", f64::NAN).total(), 0.0);
    }
}
