//! The wires of a [`Board`](super::Board): the ports of an item, the lines between them, how a
//! line is routed and hit, and what a drag that starts on a port or a bend does.

use std::collections::HashMap;

use weft::{Align, Color, Cx, El, Join, Justify, Path, Point, Rect, Size, el, path, row, text};

use super::{BoardItem, BoardModel, CanvasBox, Eye, Gesture, finite_f32};

/// How near a port or a bend, in screen px, a press takes hold of it.
const GRIP: f32 = 10.0;
/// How near a wire, in screen px, a press or the pointer is on it.
const NEAR: f32 = 8.0;
/// How near a port, in screen px, the loose end of a pulled wire jumps to it.
const REACH: f32 = 22.0;
/// How far a routed wire goes straight out of a port before it turns, in world px.
const STUB: f32 = 24.0;
/// A bend let go this near the straight line past it, in screen px, is taken out.
const STRAIGHT: f32 = 6.0;

/// The edge of an item a port is on, which is the way its wires leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortSide {
    /// The left edge.
    Left,
    /// The top edge.
    Top,
    /// The right edge.
    Right,
    /// The bottom edge.
    Bottom,
}

impl PortSide {
    /// One step out of the item.
    fn out(self) -> (f32, f32) {
        match self {
            PortSide::Left => (-1.0, 0.0),
            PortSide::Top => (0.0, -1.0),
            PortSide::Right => (1.0, 0.0),
            PortSide::Bottom => (0.0, 1.0),
        }
    }

    fn across(self) -> PortSide {
        match self {
            PortSide::Left => PortSide::Right,
            PortSide::Top => PortSide::Bottom,
            PortSide::Right => PortSide::Left,
            PortSide::Bottom => PortSide::Top,
        }
    }
}

/// Which end of a wire a port takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PortFlow {
    /// Wires end here.
    In,
    /// Wires start here.
    Out,
    /// Either.
    #[default]
    Both,
}

/// A place on the edge of a [`BoardItem`] that wires go to.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardPort {
    /// Its id, unique on the item.
    pub id: String,
    /// The edge it is on.
    pub side: PortSide,
    /// How far along that edge, from its left or its top, 0 to 1.
    pub at: f32,
    /// Which end of a wire it takes.
    pub flow: PortFlow,
    /// Whether a wire meets the edge straight across from its other end, wherever that is along
    /// it, instead of at the port's own place.
    pub slides: bool,
}

impl BoardPort {
    /// A port in the middle of `side` that takes either end of a wire.
    pub fn new(id: impl Into<String>, side: PortSide) -> BoardPort {
        BoardPort {
            id: id.into(),
            side,
            at: 0.5,
            flow: PortFlow::Both,
            slides: false,
        }
    }

    /// Puts it `at` of the way along its edge.
    pub fn at(mut self, at: f32) -> Self {
        self.at = finite_f32(at, 0.5).clamp(0.0, 1.0);
        self
    }

    /// Sets which end of a wire it takes.
    pub fn flow(mut self, flow: PortFlow) -> Self {
        self.flow = flow;
        self
    }

    /// Lets a wire meet the edge anywhere along it, straight across from its other end, as the
    /// branches of a long bar do.
    pub fn slides(mut self) -> Self {
        self.slides = true;
        self
    }

    /// Where on `f` a wire from `other` meets it, in world px.
    fn facing(&self, f: CanvasBox, other: Point) -> Point {
        let p = self.on(f);
        if !self.slides || f.rotation_deg != 0.0 {
            return p;
        }
        match self.side {
            PortSide::Top | PortSide::Bottom => {
                Point::new(other.x.clamp(f.x, f.right().max(f.x)), p.y)
            }
            PortSide::Left | PortSide::Right => {
                Point::new(p.x, other.y.clamp(f.y, f.bottom().max(f.y)))
            }
        }
    }

    /// Where it is on `f`, in world px.
    fn on(&self, f: CanvasBox) -> Point {
        let p = match self.side {
            PortSide::Left => Point::new(f.x, f.y + f.h * self.at),
            PortSide::Right => Point::new(f.right(), f.y + f.h * self.at),
            PortSide::Top => Point::new(f.x + f.w * self.at, f.y),
            PortSide::Bottom => Point::new(f.x + f.w * self.at, f.bottom()),
        };
        if f.rotation_deg == 0.0 {
            return p;
        }
        let (sin, cos) = f.rotation_deg.to_radians().sin_cos();
        let (x, y) = (p.x - f.cx(), p.y - f.cy());
        Point::new(f.cx() + x * cos - y * sin, f.cy() + x * sin + y * cos)
    }
}

/// One end of a wire: a port of an item.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WireEnd {
    /// The item's id.
    pub item: String,
    /// The port's id on it.
    pub port: String,
}

impl WireEnd {
    /// Port `port` of item `item`.
    pub fn new(item: impl Into<String>, port: impl Into<String>) -> WireEnd {
        WireEnd {
            item: item.into(),
            port: port.into(),
        }
    }
}

/// How a wire is drawn. Lengths are in world px.
#[derive(Clone, Debug, PartialEq)]
pub struct WireLook {
    /// Its ink; the theme's quiet ink when `None`.
    pub color: Option<Color>,
    /// How thick the line is.
    pub width: f32,
    /// The lengths drawn and left out in turn; none for a whole line.
    pub dash: Vec<f32>,
    /// How round its turns are.
    pub corner: f32,
    /// Whether it ends in an arrow.
    pub arrow: bool,
}

impl Default for WireLook {
    fn default() -> Self {
        WireLook {
            color: None,
            width: 1.5,
            dash: Vec::new(),
            corner: 8.0,
            arrow: false,
        }
    }
}

/// A line between two ports of a [`Board`](super::Board). It takes square turns of its own until it is given
/// bends; then it goes straight from one to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardWire {
    /// Its id, unique among the wires.
    pub id: String,
    /// Where it starts.
    pub from: WireEnd,
    /// Where it ends.
    pub to: WireEnd,
    /// The points it goes through, in world px.
    pub bends: Vec<Point>,
    /// Words at the middle of it.
    pub label: Option<String>,
    /// How it is drawn.
    pub look: WireLook,
}

impl BoardWire {
    /// A plain wire.
    pub fn new(id: impl Into<String>, from: WireEnd, to: WireEnd) -> BoardWire {
        BoardWire {
            id: id.into(),
            from,
            to,
            bends: Vec::new(),
            label: None,
            look: WireLook::default(),
        }
    }
}

/// What a board asks before it lets two ports be joined ([`BoardModel::may_join`]): given the
/// board, where the wire would start and where it would end.
#[derive(Clone, Copy, Debug)]
pub struct JoinRule(pub fn(&BoardModel, &WireEnd, &WireEnd) -> bool);

impl PartialEq for JoinRule {
    fn eq(&self, o: &JoinRule) -> bool {
        std::ptr::fn_addr_eq(self.0, o.0)
    }
}

impl Default for JoinRule {
    /// Joins ports of two different items that are not joined yet.
    fn default() -> Self {
        JoinRule(|m, from, to| {
            from.item != to.item
                && !m
                    .wires
                    .iter()
                    .any(|w| (&w.from == from && &w.to == to) || (&w.from == to && &w.to == from))
        })
    }
}

/// What of the wiring the pointer is over.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Hover {
    /// An item, and its port when it is on one.
    Item(String, Option<String>),
    Wire(String),
}

/// The loose end of a wire that is being pulled out of a port.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pull {
    from: WireEnd,
    side: PortSide,
    start: Point,
    /// The ports it may go to, with where they are.
    open: Vec<(WireEnd, PortSide, Point)>,
    at: Point,
    /// Which of `open` it is at.
    on: Option<usize>,
}

/// A place on the chosen wire to take hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Knob {
    /// The bend it is, or the one it makes when it is dragged.
    bend: usize,
    makes: bool,
    at: Point,
}

/// The items by their ids.
type Index<'a> = HashMap<&'a str, &'a BoardItem>;

fn dist(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// How far `p` is from the piece of a line from `a` to `b`.
fn dist_to_piece(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(p, Point::new(a.x + dx * t, a.y + dy * t))
}

/// How far `p` is from the line through `pts`; infinite for less than two points.
pub fn distance_to_line(p: Point, pts: &[Point]) -> f32 {
    pts.windows(2)
        .map(|w| dist_to_piece(p, w[0], w[1]))
        .fold(f32::INFINITY, f32::min)
}

/// The point half way along the line through `pts`.
fn middle_of(pts: &[Point]) -> Point {
    let half = pts.windows(2).map(|w| dist(w[0], w[1])).sum::<f32>() * 0.5;
    let mut gone = 0.0;
    for w in pts.windows(2) {
        let len = dist(w[0], w[1]);
        if gone + len >= half && len > 0.0 {
            let t = (half - gone) / len;
            return Point::new(
                w[0].x + (w[1].x - w[0].x) * t,
                w[0].y + (w[1].y - w[0].y) * t,
            );
        }
        gone += len;
    }
    pts.first().copied().unwrap_or(Point::new(0.0, 0.0))
}

/// The points of a square line that leaves `a` by its side and comes to `b` by its side, going
/// `STUB` straight out of each before it turns.
///
/// The turns are those of React Flow's smooth step edge (`getSmoothStepPath`, MIT licence), so a
/// diagram drawn there keeps its shape here.
pub fn route_wire(a: Point, a_side: PortSide, b: Point, b_side: PortSide) -> Vec<Point> {
    let (ad, bd) = (a_side.out(), b_side.out());
    let mut ga = Point::new(a.x + ad.0 * STUB, a.y + ad.1 * STUB);
    let mut gb = Point::new(b.x + bd.0 * STUB, b.y + bd.1 * STUB);
    let flat = ad.0 != 0.0;
    // Along the axis `a` leaves on, which way `b` is.
    let toward = match flat {
        true if ga.x < gb.x => 1.0,
        false if ga.y < gb.y => 1.0,
        _ => -1.0,
    };
    let along = |d: (f32, f32)| if flat { d.0 } else { d.1 };
    let across = |d: (f32, f32)| if flat { d.1 } else { d.0 };
    let turns: Vec<Point> = if along(ad) * along(bd) == -1.0 {
        let mid = Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
        let upright = vec![Point::new(mid.x, ga.y), Point::new(mid.x, gb.y)];
        let level = vec![Point::new(ga.x, mid.y), Point::new(gb.x, mid.y)];
        if (along(ad) == toward) == flat {
            upright
        } else {
            level
        }
    } else {
        let a_then_b = Point::new(ga.x, gb.y);
        let b_then_a = Point::new(gb.x, ga.y);
        let ahead = along(ad) == toward;
        let mut turn = if ahead == flat { b_then_a } else { a_then_b };
        if a_side == b_side {
            // Side by side: the two stubs may not lie on each other.
            let apart = if flat {
                (a.x - b.x).abs()
            } else {
                (a.y - b.y).abs()
            };
            if apart <= STUB {
                let by = (STUB - 1.0).min(STUB - apart);
                let (end, dir) = if ahead { (&mut ga, ad) } else { (&mut gb, bd) };
                end.x -= dir.0 * by;
                end.y -= dir.1 * by;
                turn = if ahead == flat {
                    Point::new(gb.x, ga.y)
                } else {
                    Point::new(ga.x, gb.y)
                };
            }
        } else {
            let same = along(ad) == across(bd);
            let (sa, sb) = if flat { (ga.y, gb.y) } else { (ga.x, gb.x) };
            let (past, short) = (sa > sb, sa < sb);
            let flip = if along(ad) == 1.0 {
                (!same && past) || (same && short)
            } else {
                (!same && short) || (same && past)
            };
            if flip {
                turn = if flat { a_then_b } else { b_then_a };
            }
        }
        vec![turn]
    };
    let mut pts = Vec::with_capacity(6);
    for p in [a, ga].into_iter().chain(turns).chain([gb, b]) {
        push_turn(&mut pts, p);
    }
    pts
}

/// Adds `p` to the line, without the points that turn nothing.
fn push_turn(pts: &mut Vec<Point>, p: Point) {
    if pts.last().is_some_and(|&l| dist(l, p) < 0.01) {
        return;
    }
    if let [.., a, b] = pts[..]
        && dist_to_piece(b, a, p) < 0.01
    {
        pts.pop();
    }
    pts.push(p);
}

impl BoardModel {
    /// A board of `items` joined by `wires`.
    pub fn wired(items: Vec<BoardItem>, wires: Vec<BoardWire>) -> BoardModel {
        BoardModel {
            wires,
            ..BoardModel::new(items)
        }
    }

    fn index(&self) -> Index<'_> {
        self.items.iter().map(|i| (i.id.as_str(), i)).collect()
    }

    /// The line of `wire` in world px; `None` when an end is not on the board.
    pub fn line_of(&self, wire: &BoardWire) -> Option<Vec<Point>> {
        let of = |end: &WireEnd| self.items.iter().find(|i| i.id == end.item);
        line_between(wire, of(&wire.from)?, of(&wire.to)?)
    }

    /// The wire within `near` world px of `p`: the nearest one.
    pub fn wire_at(&self, p: Point, near: f32) -> Option<&BoardWire> {
        let index = self.index();
        self.wires
            .iter()
            .filter_map(|w| {
                let d = distance_to_line(p, &line_in(&index, w)?);
                (d <= near).then_some((w, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(w, _)| w)
    }

    /// Chooses wire `id` alone.
    pub fn select_wire(&mut self, id: &str) {
        self.selection.clear();
        self.wire = Some(id.to_string());
    }

    /// Takes the bends out of the chosen wire. False when it has none.
    pub fn straighten(&mut self) -> bool {
        if self.chosen_wire().is_none_or(|w| w.bends.is_empty()) {
            return false;
        }
        self.push_undo();
        let id = self.wire.clone();
        for w in self.wires.iter_mut().filter(|w| Some(&w.id) == id.as_ref()) {
            w.bends.clear();
        }
        true
    }

    /// Chooses the wire under the pointer, or nothing when it is over none.
    pub(super) fn choose_hovered(&mut self) {
        self.selection.clear();
        self.wire = match &self.hover {
            Some(Hover::Wire(id)) => Some(id.clone()),
            _ => None,
        };
    }

    /// Whether [`BoardModel::may_join`] and the flows of the two ports let a wire go between
    /// `a` and `b`, whichever way round, and the way it goes.
    pub fn join_of(&self, a: &WireEnd, b: &WireEnd) -> Option<(WireEnd, WireEnd)> {
        let flow = |e: &WireEnd| {
            let item = self.items.iter().find(|i| i.id == e.item)?;
            Some(item.ports.iter().find(|p| p.id == e.port)?.flow)
        };
        let (from, to) = match (flow(a)?, flow(b)?) {
            (PortFlow::In, PortFlow::In) | (PortFlow::Out, PortFlow::Out) => return None,
            (PortFlow::In, _) | (_, PortFlow::Out) => (b, a),
            _ => (a, b),
        };
        (self.may_join.0)(self, from, to).then(|| (from.clone(), to.clone()))
    }

    /// Joins two ports with a wire that looks as [`BoardModel::new_wires`] says and chooses it.
    /// False when they may not be joined ([`BoardModel::join_of`]).
    pub fn connect(&mut self, a: &WireEnd, b: &WireEnd) -> bool {
        let Some((from, to)) = self.join_of(a, b) else {
            return false;
        };
        self.push_undo();
        let stem = format!("{}.{}-{}.{}", from.item, from.port, to.item, to.port);
        let mut id = stem.clone();
        let mut n = 2;
        while self.wires.iter().any(|w| w.id == id) {
            id = format!("{stem}-{n}");
            n += 1;
        }
        self.select_wire(&id);
        self.wires.push(BoardWire {
            look: self.new_wires.clone(),
            ..BoardWire::new(id, from, to)
        });
        true
    }

    /// The nearest port within `near` world px of `p`.
    fn port_at(
        &self,
        p: Point,
        near: impl Fn(&BoardItem) -> f32,
    ) -> Option<(&BoardItem, &BoardPort)> {
        self.items
            .iter()
            .flat_map(|i| i.ports.iter().map(move |port| (i, port)))
            .map(|(i, port)| (i, port, dist(p, port.on(i.frame))))
            .filter(|(i, _, d)| *d <= near(i))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, port, _)| (i, port))
    }

    /// The port a press at `p` takes hold of: near it from outside the item, nearer from inside,
    /// so that a small item can still be moved.
    fn grip_at(&self, p: Point) -> Option<(&BoardItem, &BoardPort)> {
        let grip = GRIP / self.view.zoom.max(1e-3);
        self.port_at(p, |i| {
            let f = i.frame;
            let inside = p.x > f.x && p.x < f.right() && p.y > f.y && p.y < f.bottom();
            if inside {
                grip.min(f.w.min(f.h) * 0.3)
            } else {
                grip
            }
        })
    }

    /// Where the chosen wire can be bent.
    fn knobs(&self) -> Vec<Knob> {
        let Some(wire) = self.chosen_wire() else {
            return Vec::new();
        };
        let Some(line) = self.line_of(wire) else {
            return Vec::new();
        };
        let made = |bend, at| Knob {
            bend,
            makes: true,
            at,
        };
        if wire.bends.is_empty() {
            return vec![made(0, middle_of(&line))];
        }
        let mut knobs = Vec::with_capacity(line.len() * 2);
        for (i, w) in line.windows(2).enumerate() {
            knobs.push(made(
                i,
                Point::new((w[0].x + w[1].x) * 0.5, (w[0].y + w[1].y) * 0.5),
            ));
        }
        knobs.extend(wire.bends.iter().enumerate().map(|(bend, &at)| Knob {
            bend,
            makes: false,
            at,
        }));
        knobs
    }

    pub(super) fn chosen_wire(&self) -> Option<&BoardWire> {
        let id = self.wire.as_deref()?;
        self.wires.iter().find(|w| w.id == id)
    }

    /// Takes hold of the bend, the port or the wire at `p`, for a press that would otherwise
    /// take the item or the board under it. `lines` is false over an item, which is drawn over
    /// the wires. True when it did.
    pub(super) fn grab_wiring(&mut self, p: Point, lines: bool) -> bool {
        if self.wires.is_empty() && self.items.iter().all(|i| i.ports.is_empty()) {
            return false;
        }
        let z = self.view.zoom.max(1e-3);
        let knob = self
            .knobs()
            .into_iter()
            .filter(|k| dist(k.at, p) <= GRIP / z)
            // A bend that is there before one that would be made.
            .min_by_key(|k| k.makes);
        if let Some(k) = knob {
            self.moved = false;
            self.gesture = Some(Gesture::Bend {
                bend: k.bend,
                makes: k.makes,
            });
            return true;
        }
        if let Some((item, port)) = self.grip_at(p) {
            let from = WireEnd::new(&item.id, &port.id);
            let (side, start) = (port.side, port.on(item.frame));
            let open = self
                .items
                .iter()
                .flat_map(|i| i.ports.iter().map(move |port| (i, port)))
                .filter_map(|(i, port)| {
                    let end = WireEnd::new(&i.id, &port.id);
                    self.join_of(&from, &end)?;
                    Some((end, port.side, port.on(i.frame)))
                })
                .collect();
            // The press that ends the drag is no click on the item.
            self.moved = true;
            self.hover = None;
            self.gesture = Some(Gesture::Pull(Pull {
                from,
                side,
                start,
                open,
                at: p,
                on: None,
            }));
            return true;
        }
        if lines && let Some(id) = self.wire_at(p, NEAR / z).map(|w| w.id.clone()) {
            self.select_wire(&id);
            self.gesture = Some(Gesture::Held);
            return true;
        }
        false
    }

    /// Moves what [`BoardModel::grab_wiring`] took hold of to `p`. False when it holds nothing.
    pub(super) fn move_wiring(&mut self, p: Point) -> bool {
        let z = self.view.zoom.max(1e-3);
        match &mut self.gesture {
            Some(Gesture::Held) => true,
            Some(Gesture::Pull(pull)) => {
                pull.at = p;
                pull.on = pull
                    .open
                    .iter()
                    .enumerate()
                    .map(|(i, o)| (i, dist(o.2, p)))
                    .filter(|(_, d)| *d <= REACH / z)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i);
                true
            }
            Some(Gesture::Bend { bend, makes }) => {
                let (bend, first) = (*bend, std::mem::take(makes));
                if !self.moved {
                    self.moved = true;
                    self.push_undo();
                }
                let id = self.wire.clone();
                if let Some(w) = self.wires.iter_mut().find(|w| Some(&w.id) == id.as_ref()) {
                    if first {
                        w.bends.insert(bend.min(w.bends.len()), p);
                    } else if let Some(b) = w.bends.get_mut(bend) {
                        *b = p;
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Lets go of it: a pulled wire at a port is joined there, and a bend put back in line is
    /// taken out. False when nothing was held.
    pub(super) fn drop_wiring(&mut self) -> bool {
        let z = self.view.zoom.max(1e-3);
        match self.gesture.take() {
            Some(Gesture::Held) => true,
            Some(Gesture::Pull(pull)) => {
                if let Some(on) = pull.on {
                    self.connect(&pull.from, &pull.open[on].0);
                }
                true
            }
            Some(Gesture::Bend { bend, .. }) => {
                let straight = self.moved
                    && self
                        .chosen_wire()
                        .and_then(|w| self.line_of(w))
                        // The line has the start before the bends.
                        .and_then(|l| Some((*l.get(bend)?, *l.get(bend + 1)?, *l.get(bend + 2)?)))
                        .is_some_and(|(a, b, c)| dist_to_piece(b, a, c) <= STRAIGHT / z);
                let id = self.wire.clone();
                if straight
                    && let Some(w) = self.wires.iter_mut().find(|w| Some(&w.id) == id.as_ref())
                {
                    w.bends.remove(bend);
                }
                true
            }
            other => {
                self.gesture = other;
                false
            }
        }
    }

    /// The pointer is at screen point `at` of a board of `size`, or off it. True when what it
    /// is over changed.
    pub(super) fn hover_wiring(&mut self, at: Option<(Point, Size)>) -> bool {
        if self.gesture.is_some() {
            return false;
        }
        let now = at.and_then(|(at, size)| {
            let p = self.to_world(at, size);
            if let Some((i, port)) = self.grip_at(p) {
                return Some(Hover::Item(i.id.clone(), Some(port.id.clone())));
            }
            // The last item is on top.
            let over = self.items.iter().rev().find(|i| {
                let f = i.frame;
                p.x >= f.x && p.x <= f.right() && p.y >= f.y && p.y <= f.bottom()
            });
            match over {
                Some(i) if i.ports.is_empty() => None,
                Some(i) => Some(Hover::Item(i.id.clone(), None)),
                None => self
                    .wire_at(p, NEAR / self.view.zoom.max(1e-3))
                    .map(|w| Hover::Wire(w.id.clone())),
            }
        });
        let changed = self.hover != now;
        self.hover = now;
        changed
    }
}

fn line_in(index: &Index, wire: &BoardWire) -> Option<Vec<Point>> {
    line_between(
        wire,
        index.get(wire.from.item.as_str())?,
        index.get(wire.to.item.as_str())?,
    )
}

fn line_between(wire: &BoardWire, a: &BoardItem, b: &BoardItem) -> Option<Vec<Point>> {
    let port = |i: &BoardItem, id: &str| i.ports.iter().position(|p| p.id == id);
    let start = &a.ports[port(a, &wire.from.port)?];
    let end = &b.ports[port(b, &wire.to.port)?];
    let toward = |bend: Option<&Point>, port: Point| bend.copied().unwrap_or(port);
    let from = start.facing(a.frame, toward(wire.bends.first(), end.on(b.frame)));
    let to = end.facing(b.frame, toward(wire.bends.last(), from));
    if wire.bends.is_empty() {
        return Some(route_wire(from, start.side, to, end.side));
    }
    let mut line = Vec::with_capacity(wire.bends.len() + 2);
    line.push(from);
    line.extend_from_slice(&wire.bends);
    line.push(to);
    Some(line)
}

/// The smallest box around `pts`.
fn bounds(pts: &[Point]) -> (Point, Point) {
    pts.iter().fold(
        (
            Point::new(f32::INFINITY, f32::INFINITY),
            Point::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
        ),
        |(lo, hi), p| {
            (
                Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                Point::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    )
}

/// One line on the board, in world px, and the inks it is drawn with.
struct Stroke<'a> {
    key: String,
    line: &'a [Point],
    look: &'a WireLook,
    ink: Color,
    halo: Option<Color>,
}

/// A line as `eye` sees it; `None` when it is out of sight.
fn stroke<S: 'static>(s: Stroke, eye: &Eye) -> Option<El<S>> {
    let z = eye.zoom;
    let (lo, hi) = bounds(s.line);
    let width = (s.look.width * z).max(0.5);
    let halo = width + 6.0;
    let arrow = if s.look.arrow {
        s.look.width * z * 5.0
    } else {
        0.0
    };
    let pad = (halo * 0.5).max(arrow) + 1.0;
    let at = eye.at(lo);
    let (w, h) = ((hi.x - lo.x) * z + pad * 2.0, (hi.y - lo.y) * z + pad * 2.0);
    let (x, y) = (at.x - pad, at.y - pad);
    if x > eye.size.w || y > eye.size.h || x + w < 0.0 || y + h < 0.0 {
        return None;
    }
    // From the corner of its own box: the same however the board is panned, so that the
    // picture of it is kept.
    let mut pts: Vec<Point> = s
        .line
        .iter()
        .map(|p| Point::new((p.x - lo.x) * z + pad, (p.y - lo.y) * z + pad))
        .collect();
    let mut head = None;
    if arrow > 0.0
        && let [.., a, b] = pts[..]
        && dist(a, b) > 0.01
    {
        let len = dist(a, b);
        let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
        let back = arrow.min(len);
        let foot = Point::new(b.x - ux * back, b.y - uy * back);
        let half = back * 0.45;
        let mut p = Path::new();
        p.move_to(b)
            .line_to(Point::new(foot.x - uy * half, foot.y + ux * half))
            .line_to(Point::new(foot.x + uy * half, foot.y - ux * half))
            .close();
        head = Some(p);
        // The line ends inside the head, not at its tip.
        if let Some(last) = pts.last_mut() {
            *last = Point::new(b.x - ux * back * 0.5, b.y - uy * back * 0.5);
        }
    }
    let mut line = Path::new();
    line.move_to(pts[0]);
    for &p in &pts[1..] {
        line.line_to(p);
    }
    let view = Rect::new(0.0, 0.0, w, h);
    let layer = |p: Path| path(p).view_box(view).absolute().left(x).top(y).size(w, h);
    let drawn = |p: Path, ink: Color, width: f32| {
        layer(p)
            .path_stroke(ink, width)
            .stroke_join(Join::Round)
            .path_round_corners(s.look.corner * z)
    };
    let mut ink = drawn(line.clone(), s.ink, width);
    if !s.look.dash.is_empty() {
        ink = ink.stroke_dash(s.look.dash.iter().map(|d| d * z).collect::<Vec<f32>>());
    }
    let ink = ink.key(s.key).ignore_pointer();
    if s.halo.is_none() && head.is_none() {
        return Some(ink);
    }
    Some(
        el().absolute()
            .left(0.0)
            .top(0.0)
            .size(0.0, 0.0)
            .ignore_pointer()
            .children(s.halo.map(|c| drawn(line, c, halo)))
            .child(ink)
            .children(head.map(|p| layer(p).path_fill(s.ink))),
    )
}

/// The wires of `m`, to go under its items.
pub(super) fn wires<S: 'static>(cx: &Cx, k: &str, m: &BoardModel, eye: &Eye) -> Vec<El<S>> {
    let t = cx.theme();
    let c = &t.colors;
    let index = m.index();
    let z = eye.zoom;
    let mut out = Vec::new();
    let mut words = Vec::new();
    let mut top = None;
    for w in &m.wires {
        let Some(line) = line_in(&index, w) else {
            continue;
        };
        let chosen = m.wire.as_ref() == Some(&w.id);
        let lit = chosen || matches!(&m.hover, Some(Hover::Wire(id)) if *id == w.id);
        let Some(drawn) = stroke(
            Stroke {
                key: format!("{k}:wire:{}", w.id),
                line: &line,
                look: &w.look,
                ink: if chosen {
                    c.accent
                } else {
                    w.look.color.unwrap_or(c.text_muted)
                },
                halo: lit.then(|| c.accent.with_alpha(if chosen { 0.22 } else { 0.14 })),
            },
            eye,
        ) else {
            continue;
        };
        if chosen {
            top = Some(drawn);
        } else {
            out.push(drawn);
        }
        if let Some(label) = &w.label {
            let at = eye.at(middle_of(&line));
            words.push(
                // A point the words are centred on, scaled about it.
                row()
                    .absolute()
                    .left(at.x)
                    .top(at.y)
                    .size(0.0, 0.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .scale(z)
                    .ignore_pointer()
                    .child(
                        text(label.clone())
                            .key(format!("{k}:wire:{}:label", w.id))
                            .wrap(false)
                            .shrink(0.0)
                            .pad_xy(t.spacing.s1, 0.0)
                            .radius(t.radii.small)
                            .fill(c.sunken)
                            .font_size(t.text.xs.size)
                            .color(if chosen { c.accent } else { c.text_muted }),
                    ),
            );
        }
    }
    out.extend(top);
    out.extend(words);
    out
}

/// What is drawn over the items: the ports that can be used now, the wire being pulled, and
/// where the chosen wire can be bent. In screen px, so they keep their size.
pub(super) fn wiring<S: 'static>(cx: &Cx, k: &str, m: &BoardModel, eye: &Eye) -> Vec<El<S>> {
    let c = &cx.theme().colors;
    let mut out = Vec::new();
    let dot = |key: String, at: Point, d: f32, full: bool| {
        let at = eye.at(at);
        el().key(key)
            .absolute()
            .left(at.x - d * 0.5)
            .top(at.y - d * 0.5)
            .size(d, d)
            .radius(d * 0.5)
            .fill(if full { c.accent } else { c.raised })
            .border(1.5, c.accent)
            .a11y_hidden(true)
            .ignore_pointer()
    };
    let port = |e: &WireEnd, at: Point, full: bool| {
        let d = if full { 11.0 } else { 8.0 };
        dot(format!("{k}:port:{}:{}", e.item, e.port), at, d, full)
    };
    if let Some(Gesture::Pull(pull)) = &m.gesture {
        let (end, side) = match pull.on.map(|i| &pull.open[i]) {
            Some((_, side, at)) => (*at, *side),
            None => (pull.at, pull.side.across()),
        };
        out.extend(stroke(
            Stroke {
                key: format!("{k}:pull"),
                line: &route_wire(pull.start, pull.side, end, side),
                look: &m.new_wires,
                ink: c.accent,
                halo: None,
            },
            eye,
        ));
        out.push(port(&pull.from, pull.start, true));
        out.extend(pull.open.iter().enumerate().filter_map(|(i, (e, _, at))| {
            let s = eye.at(*at);
            let seen = s.x > -8.0 && s.y > -8.0 && s.x < eye.size.w + 8.0 && s.y < eye.size.h + 8.0;
            seen.then(|| port(e, *at, pull.on == Some(i)))
        }));
        return out;
    }
    if matches!(m.gesture, None | Some(Gesture::Bend { .. } | Gesture::Held)) {
        for knob in m.knobs() {
            let (name, d) = if knob.makes {
                ("bend-new", 8.0)
            } else {
                ("bend", 11.0)
            };
            out.push(dot(
                format!("{k}:{name}:{}", knob.bend),
                knob.at,
                d,
                !knob.makes,
            ));
        }
    }
    if m.gesture.is_none()
        && let Some(Hover::Item(id, on)) = &m.hover
        && let Some(item) = m.items.iter().find(|i| &i.id == id)
    {
        out.extend(item.ports.iter().map(|p| {
            port(
                &WireEnd::new(id, &p.id),
                p.on(item.frame),
                on.as_ref() == Some(&p.id),
            )
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::PortSide::{Bottom, Left, Right, Top};
    use super::*;

    fn at(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_wire_meets_a_sliding_port_across_from_its_other_end() {
        let bar = CanvasBox {
            x: 0.0,
            y: 0.0,
            w: 400.0,
            h: 6.0,
            rotation_deg: 0.0,
        };
        let items = |x: f32| {
            vec![
                BoardItem::new("bar", "", bar)
                    .ports([BoardPort::new("out", PortSide::Bottom).slides()]),
                BoardItem::new("load", "", CanvasBox::new(x, 100.0, 40.0, 40.0))
                    .ports([BoardPort::new("in", PortSide::Top)]),
            ]
        };
        let wire = BoardWire::new("w", WireEnd::new("bar", "out"), WireEnd::new("load", "in"));
        let line = |x| {
            let m = BoardModel::wired(items(x), vec![wire.clone()]);
            m.line_of(&m.wires[0]).unwrap()
        };
        assert_eq!(line(60.0), [Point::new(80.0, 6.0), Point::new(80.0, 100.0)]);
        assert_eq!(
            line(600.0)[0],
            Point::new(400.0, 6.0),
            "no farther than its end"
        );
    }

    #[test]
    fn a_wire_straight_down_has_no_turn() {
        assert_eq!(
            route_wire(at(10.0, 0.0), Bottom, at(10.0, 200.0), Top),
            [at(10.0, 0.0), at(10.0, 200.0)]
        );
    }

    #[test]
    fn a_wire_between_facing_sides_crosses_half_way() {
        assert_eq!(
            route_wire(at(0.0, 0.0), Bottom, at(100.0, 200.0), Top),
            [
                at(0.0, 0.0),
                at(0.0, 100.0),
                at(100.0, 100.0),
                at(100.0, 200.0)
            ]
        );
        assert_eq!(
            route_wire(at(0.0, 0.0), Right, at(200.0, 60.0), Left),
            [
                at(0.0, 0.0),
                at(100.0, 0.0),
                at(100.0, 60.0),
                at(200.0, 60.0)
            ]
        );
    }

    /// Whatever the sides and wherever the ports, a wire is square, leaves each port outward and
    /// joins the two.
    #[test]
    fn every_route_is_square_and_leaves_its_ports_outward() {
        let sides = [Left, Top, Right, Bottom];
        for a_side in sides {
            for b_side in sides {
                for (x, y) in [
                    (200.0, 150.0),
                    (-200.0, 150.0),
                    (200.0, -150.0),
                    (-200.0, -150.0),
                    (10.0, 200.0),
                    (200.0, 10.0),
                ] {
                    let b = at(x, y);
                    let line = route_wire(at(0.0, 0.0), a_side, b, b_side);
                    let what = format!("{a_side:?} to {b_side:?} at {x},{y}: {line:?}");
                    assert_eq!((line[0], line[line.len() - 1]), (at(0.0, 0.0), b), "{what}");
                    for w in line.windows(2) {
                        assert!(
                            (w[0].x - w[1].x).abs() < 0.01 || (w[0].y - w[1].y).abs() < 0.01,
                            "{what}"
                        );
                    }
                    let leaves = |p: Point, next: Point, side: PortSide| {
                        let (dx, dy) = side.out();
                        (next.x - p.x) * dx + (next.y - p.y) * dy > 0.0
                    };
                    assert!(leaves(line[0], line[1], a_side), "{what}");
                    let n = line.len();
                    assert!(leaves(line[n - 1], line[n - 2], b_side), "{what}");
                }
            }
        }
    }

    #[test]
    fn a_line_is_hit_along_its_pieces_and_not_past_its_ends() {
        let line = [at(0.0, 0.0), at(100.0, 0.0), at(100.0, 50.0)];
        assert_eq!(distance_to_line(at(50.0, 6.0), &line), 6.0);
        assert_eq!(distance_to_line(at(108.0, 25.0), &line), 8.0);
        assert_eq!(distance_to_line(at(-30.0, 40.0), &line), 50.0);
        assert_eq!(distance_to_line(at(0.0, 0.0), &[]), f32::INFINITY);
    }

    #[test]
    fn a_port_goes_round_with_its_item() {
        let mut f = CanvasBox::new(0.0, 0.0, 100.0, 40.0);
        let p = BoardPort::new("out", Right);
        assert_eq!(p.on(f), at(100.0, 20.0));
        f.rotation_deg = 90.0;
        let q = p.on(f);
        assert!(dist(q, at(50.0, 70.0)) < 0.01, "{q:?}");
    }
}
