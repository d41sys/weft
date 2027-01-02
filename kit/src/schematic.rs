//! [`Schematic`]: a technical drawing in a blueprint frame: a ruled grid, parts placed on it,
//! the lines between them with the way things flow, callouts and a title block; with a
//! [`SchematicModel`], parts to choose and move on the grid with their lines following.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Align, Cap, ColorExt, Cursor, Cx, DragEvent, DragPhase, El, Join, Key, KeyEvent, Path, Point,
    Rect, Role, Theme, col, el, row,
};

use crate::background::{grid_path, pattern};
use crate::choice::Tone;
use crate::look::{Action, hover_surface, mark_border, pressable, quick, tone_color, tone_ink};
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// The outline of a [`SchematicPart`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PartShape {
    /// A box: a unit, a block, a module.
    #[default]
    Box,
    /// A box with round ends: a vessel, a tank.
    Vessel,
    /// A circle: an instrument, a pump.
    Circle,
}

/// How a [`SchematicPart`] is doing. A part takes a tone only when something is wrong, and its
/// note says it in words too, so the state reads without colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PartState {
    /// Nothing to say.
    #[default]
    Normal,
    /// Something to watch.
    Warning,
    /// Something wrong.
    Fault,
}

/// One part of a [`Schematic`], placed in grid cells.
#[derive(Clone, Debug, PartialEq)]
pub struct SchematicPart {
    /// What the app knows the part by; lines name their ends by it.
    pub id: String,
    /// Its name, drawn in it.
    pub label: String,
    /// Its top left corner, in cells.
    pub at: (f32, f32),
    /// Its size, in cells.
    pub size: (f32, f32),
    /// Its outline.
    pub shape: PartShape,
    /// How it is doing.
    pub state: PartState,
    /// A line under it (a reading, a state in words).
    pub note: Option<String>,
}

impl SchematicPart {
    /// A box part `id` named `label` at `(x, y)` cells, `w` × `h` cells.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        at: (f32, f32),
        size: (f32, f32),
    ) -> SchematicPart {
        SchematicPart {
            id: id.into(),
            label: label.into(),
            at,
            size: (size.0.max(0.5), size.1.max(0.5)),
            shape: PartShape::Box,
            state: PartState::Normal,
            note: None,
        }
    }

    /// Its outline.
    pub fn shape(mut self, shape: PartShape) -> Self {
        self.shape = shape;
        self
    }

    /// How it is doing, with the words that say so.
    pub fn state(mut self, state: PartState, note: impl Into<String>) -> Self {
        self.state = state;
        self.note = Some(note.into());
        self
    }

    /// A line under it.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = Some(words.into());
        self
    }

    fn rect(&self, cell: f32) -> Rect {
        Rect::new(
            self.at.0 * cell,
            self.at.1 * cell,
            self.size.0 * cell,
            self.size.1 * cell,
        )
    }
}

/// A line from one part to another, drawn square (along, then across) with an arrow at the end
/// it flows to.
#[derive(Clone, Debug, PartialEq)]
pub struct SchematicLine {
    /// The id of the part it starts at.
    pub from: String,
    /// The id of the part it flows to.
    pub to: String,
    /// Whether an arrow shows the way it flows (default `true`).
    pub arrow: bool,
}

impl SchematicLine {
    /// A line flowing from part `from` to part `to`.
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> SchematicLine {
        SchematicLine {
            from: from.into(),
            to: to.into(),
            arrow: true,
        }
    }

    /// Whether an arrow shows the way it flows.
    pub fn arrow(mut self, on: bool) -> Self {
        self.arrow = on;
        self
    }
}

/// Where the edge of `r` is on the way from its middle toward `(x, y)`, for a line along one
/// axis (`horizontal`).
fn edge_point(r: Rect, x: f32, y: f32, horizontal: bool) -> Point {
    let (mx, my) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    if horizontal {
        Point::new(if x >= mx { r.x + r.w } else { r.x }, my)
    } else {
        Point::new(mx, if y >= my { r.y + r.h } else { r.y })
    }
}

/// The points of a square line from part rect `a` to part rect `b`: out of `a` along the axis
/// they are farther apart on, across at the half way mark, into `b`.
pub fn route_line(a: Rect, b: Rect) -> Vec<Point> {
    let (ax, ay) = (a.x + a.w * 0.5, a.y + a.h * 0.5);
    let (bx, by) = (b.x + b.w * 0.5, b.y + b.h * 0.5);
    let horizontal = (bx - ax).abs() >= (by - ay).abs();
    let start = edge_point(a, bx, by, horizontal);
    let end = edge_point(b, ax, ay, horizontal);
    if horizontal {
        let mid = (start.x + end.x) * 0.5;
        vec![start, Point::new(mid, start.y), Point::new(mid, end.y), end]
    } else {
        let mid = (start.y + end.y) * 0.5;
        vec![start, Point::new(start.x, mid), Point::new(end.x, mid), end]
    }
}

/// Draws the square line through `pts` onto `path`, each turn an elbow of up to `radius` px
/// (less where a leg is too short for it); a leg of no length makes no turn.
fn elbow_path(path: &mut Path, pts: &[Point], radius: f32) {
    let Some((&first, rest)) = pts.split_first() else {
        return;
    };
    path.move_to(first);
    let mut prev = first;
    for (i, &corner) in rest.iter().enumerate() {
        let Some(&next) = rest.get(i + 1) else {
            path.line_to(corner);
            break;
        };
        let into = (corner.x - prev.x).hypot(corner.y - prev.y);
        let out = (next.x - corner.x).hypot(next.y - corner.y);
        let r = radius.min(into * 0.5).min(out * 0.5);
        if r < 0.5 {
            path.line_to(corner);
        } else {
            let a = Point::new(
                corner.x - (corner.x - prev.x) / into * r,
                corner.y - (corner.y - prev.y) / into * r,
            );
            let b = Point::new(
                corner.x + (next.x - corner.x) / out * r,
                corner.y + (next.y - corner.y) / out * r,
            );
            path.line_to(a).quad_to(corner, b);
        }
        prev = corner;
    }
}

/// A part that is moving: its id, where it started and how far from there it was drawn, in
/// cells. Held by id, as the app may change the parts under a drag.
type Grab = (String, (f32, f32), (f32, f32));

/// The parts of an editable [`Schematic`] and what a person does to them: which are chosen,
/// which the pointer is over, and a move in progress. Keep one in the state and give the
/// drawing a function to it ([`Schematic::model`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SchematicModel {
    /// The parts, in the order they are drawn.
    pub parts: Vec<SchematicPart>,
    /// The ids of the chosen parts.
    pub selection: Vec<String>,
    /// The part the pointer is over: its lines and ports are drawn in the accent.
    pub hover: Option<String>,
    /// The parts moving.
    grab: Option<Vec<Grab>>,
    /// How far from its place each part is drawn, in cells: a held part is under the pointer,
    /// its place the cell it would land on, and a part let go or moved by a key glides there.
    off: Vec<(String, (f32, f32))>,
    /// Once the held parts have moved, the gesture is no longer a click.
    moved: bool,
}

impl SchematicModel {
    /// A drawing of `parts`, none chosen.
    pub fn new(parts: impl IntoIterator<Item = SchematicPart>) -> SchematicModel {
        SchematicModel {
            parts: parts.into_iter().collect(),
            ..SchematicModel::default()
        }
    }

    /// Whether part `id` is chosen.
    pub fn is_selected(&self, id: &str) -> bool {
        self.selection.iter().any(|s| s == id)
    }

    /// Chooses `id`; with `add`, toggles it in the choice instead of choosing it alone.
    pub fn select(&mut self, id: &str, add: bool) {
        if !add {
            self.selection = vec![id.to_string()];
        } else if let Some(i) = self.selection.iter().position(|s| s == id) {
            self.selection.remove(i);
        } else {
            self.selection.push(id.to_string());
        }
    }

    /// Whether a part is being moved.
    pub fn moving(&self) -> bool {
        self.grab.is_some()
    }

    /// How far part `id` is drawn from its place, in cells.
    fn offset(&self, id: &str) -> (f32, f32) {
        self.off
            .iter()
            .find(|(j, _)| j == id)
            .map_or((0.0, 0.0), |&(_, off)| off)
    }

    fn set_offset(&mut self, id: &str, off: (f32, f32)) {
        self.off.retain(|(j, _)| j != id);
        if off != (0.0, 0.0) {
            self.off.push((id.to_string(), off));
        }
    }

    /// Moves the parts that glide to their places on by `dt` seconds.
    fn settle(&mut self, dt: f32) {
        /// How fast a part goes to its place, a second: most of the way in a tenth of one.
        const RATE: f32 = 22.0;
        let k = (-dt * RATE).exp();
        self.off.retain_mut(|(_, off)| {
            *off = (off.0 * k, off.1 * k);
            off.0.abs().max(off.1.abs()) > 0.005
        });
    }

    /// Moves the chosen parts by `(dx, dy)` cells, each kept on a sheet of `cells`.
    pub fn nudge(&mut self, dx: f32, dy: f32, cells: (u32, u32)) {
        for i in 0..self.parts.len() {
            let p = &mut self.parts[i];
            if !self.selection.contains(&p.id) {
                continue;
            }
            let was = p.at;
            p.at = clamp_at((was.0 + dx, was.1 + dy), p.size, cells);
            let at = p.at;
            let id = p.id.clone();
            let off = self.offset(&id);
            self.set_offset(&id, (off.0 + was.0 - at.0, off.1 + was.1 - at.1));
        }
    }

    /// A drag on part `id` of a sheet of `cells` cells of `cell` px: the part is chosen (alone,
    /// unless it already was or `add`, Shift, puts it with the others) and the choice moves with
    /// the pointer, staying on the sheet. Its place ([`SchematicPart::at`]) goes by whole cells,
    /// to the cell it lands on when it is let go. Returns true when it ended having moved
    /// something.
    pub fn drag_part(
        &mut self,
        id: &str,
        ev: DragEvent,
        cell: f32,
        cells: (u32, u32),
        add: bool,
    ) -> bool {
        match ev.phase {
            DragPhase::Start => {
                self.moved = false;
                let keep = add || self.is_selected(id);
                self.grab = Some(
                    self.parts
                        .iter()
                        .filter(|p| p.id == id || (keep && self.is_selected(&p.id)))
                        .map(|p| (p.id.clone(), p.at, self.offset(&p.id)))
                        .collect(),
                );
                false
            }
            DragPhase::Move => {
                let Some(grab) = self.grab.take() else {
                    return false;
                };
                let cell = cell.max(1.0);
                for (held, at, off) in &grab {
                    let (at, off) = (*at, *off);
                    let Some(p) = self.parts.iter_mut().find(|p| p.id == *held) else {
                        continue;
                    };
                    let (dx, dy) = (off.0 + ev.dx / cell, off.1 + ev.dy / cell);
                    let under = clamp_at((at.0 + dx, at.1 + dy), p.size, cells);
                    let to = clamp_at((at.0 + dx.round(), at.1 + dy.round()), p.size, cells);
                    self.moved |= to != at;
                    p.at = to;
                    self.set_offset(held, (under.0 - to.0, under.1 - to.1));
                }
                self.grab = Some(grab);
                if self.moved && !self.is_selected(id) {
                    self.select(id, add);
                }
                false
            }
            DragPhase::End => {
                self.grab = None;
                std::mem::take(&mut self.moved)
            }
        }
    }
}

/// The side of the dot where a line meets a part, px.
const PORT: f32 = 7.0;

/// The corner of `part`, drawn in `r`.
fn part_radius(t: &Theme, part: &SchematicPart, r: Rect) -> f32 {
    match part.shape {
        PartShape::Box => t.radii.small,
        PartShape::Vessel | PartShape::Circle => r.w.min(r.h) * 0.5,
    }
}

/// `at` held so that a part of `size` stays on a sheet of `cells`.
fn clamp_at(at: (f32, f32), size: (f32, f32), cells: (u32, u32)) -> (f32, f32) {
    (
        at.0.clamp(0.0, (cells.0 as f32 - size.0).max(0.0)),
        at.1.clamp(0.0, (cells.1 as f32 - size.1).max(0.0)),
    )
}

/// Where a [`Schematic`] finds its model in the state.
type ModelAt<S> = fn(&mut S) -> &mut SchematicModel;

/// A technical drawing in a blueprint frame: a grid of `cell` px
/// cells, parts placed on it in cells, square lines between them with rounded elbows and arrows
/// for the way things flow, a port where each line meets a part, callouts at points, and a
/// title block of label and value pairs in the corner.
///
/// Given a [`SchematicModel`] ([`Schematic::model`]), the drawing is editable: a press chooses
/// a part (Shift adds it to the choice or takes it out, a press on the empty sheet clears it),
/// a drag moves the choice under the pointer with its lines following, an outline marks the
/// cells it lands on, and let go it glides there; with the focus on a part the arrows move the
/// choice a cell and Escape clears it. The part under the pointer and
/// the chosen ones draw their lines and ports in the accent. Tools hear the drawing as a group
/// named by its title, the parts as its items.
pub struct Schematic<S> {
    key: Key,
    title: String,
    cells: (u32, u32),
    cell: f32,
    parts: Vec<SchematicPart>,
    lines: Vec<SchematicLine>,
    callouts: Vec<((f32, f32), String)>,
    title_block: Vec<(String, String)>,
    model: Option<(SchematicModel, ModelAt<S>)>,
    on_change: Option<Action<S>>,
}

impl<S: 'static> Schematic<S> {
    /// A drawing titled `title`, `columns` × `rows` cells of 24 px.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        columns: u32,
        rows: u32,
    ) -> Schematic<S> {
        Schematic {
            key: key.into(),
            title: title.into(),
            cells: (columns.max(1), rows.max(1)),
            cell: 24.0,
            parts: Vec::new(),
            lines: Vec::new(),
            callouts: Vec::new(),
            title_block: Vec::new(),
            model: None,
            on_change: None,
        }
    }

    /// The side of a cell, px.
    pub fn cell(mut self, px: f32) -> Self {
        self.cell = px.max(6.0);
        self
    }

    /// Adds a part to a drawing that is only looked at. A drawing given a model
    /// ([`Schematic::model`]) draws the model's parts and not these.
    pub fn part(mut self, part: SchematicPart) -> Self {
        self.parts.push(part);
        self
    }

    /// Makes the drawing editable: its parts are `model`'s, which `get` finds in the state, and
    /// none added with [`Schematic::part`].
    pub fn model(mut self, model: &SchematicModel, get: fn(&mut S) -> &mut SchematicModel) -> Self {
        self.model = Some((model.clone(), get));
        self
    }

    /// Runs when a move ended or the choice changed.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Adds a line between two parts.
    pub fn line(mut self, line: SchematicLine) -> Self {
        self.lines.push(line);
        self
    }

    /// Adds a callout: a numbered mark at `(x, y)` cells, and its words in the title block's
    /// list of notes.
    pub fn callout(mut self, at: (f32, f32), words: impl Into<String>) -> Self {
        self.callouts.push((at, words.into()));
        self
    }

    /// Adds a row of the title block ("Rev", "B").
    pub fn title_row(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.title_block.push((label.into(), value.into()));
        self
    }

    /// Builds the drawing.
    pub fn build(mut self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let cell = self.cell;
        let cells = self.cells;
        let (w, h) = (cells.0 as f32 * cell, cells.1 as f32 * cell);
        let ink = mark_border(t);
        let blue = c.accent;
        let model = self.model.take();
        debug_assert!(
            model.is_none() || self.parts.is_empty(),
            "a Schematic given a model draws the model's parts: put them there, not in `part`"
        );
        let moving = model.as_ref().is_some_and(|(m, _)| m.moving());
        let (parts, chosen, hover) = match &model {
            Some((m, _)) => {
                let mut parts = m.parts.clone();
                // With less motion a part let go is at its place at once.
                if moving || !cx.reduced_motion() {
                    for (id, off) in &m.off {
                        if let Some(p) = parts.iter_mut().find(|p| p.id == *id) {
                            p.at = (p.at.0 + off.0, p.at.1 + off.1);
                        }
                    }
                }
                (parts, m.selection.clone(), m.hover.clone())
            }
            None => (std::mem::take(&mut self.parts), Vec::new(), None),
        };
        let active = |id: &str| hover.as_deref() == Some(id) || chosen.iter().any(|c| c == id);
        let tell = self.on_change.clone();

        let paper = c.raised.mix(blue, 0.04);
        let mut sheet = el()
            .key(format!("{k}:sheet"))
            .size(w, h)
            .clip()
            .fill(paper)
            .child(
                pattern::<S>(grid_path(w, h, cell), w, h).path_stroke(blue.with_alpha(0.10), 1.0),
            )
            .child(
                pattern::<S>(grid_path(w, h, cell * 5.0), w, h)
                    .path_stroke(blue.with_alpha(0.2), 1.0),
            );
        if let Some((_, get)) = &model {
            let (get, tell) = (*get, tell.clone());
            sheet = sheet.on_press_with(move |s, a| {
                let m = get(s);
                if !m.selection.is_empty() {
                    m.selection.clear();
                    if let Some(f) = &tell {
                        f(s, a);
                    }
                }
            });
        }

        if let Some((m, get)) = &model
            && !moving
            && !m.off.is_empty()
        {
            let get = *get;
            // As often as the screen draws: it is there only until the parts are in place.
            sheet = sheet.child(
                el().key(format!("{k}:settle"))
                    .absolute()
                    .size(0.0, 0.0)
                    .on_interval_with(1.0 / 240.0, move |s, a| get(s).settle(a.elapsed())),
            );
        }

        // The lines, under the parts: the ones of the part under the pointer and of the chosen
        // ones in the accent, over the rest. A port where each meets a part.
        let (mut lines, mut lit) = (Path::new(), Path::new());
        let (mut heads, mut lit_heads) = (Path::new(), Path::new());
        // Each port is drawn by its part, so a press on it is a press on the part.
        let mut ports: Vec<(&str, Point, bool)> = Vec::new();
        let elbow = (cell * 0.35).clamp(3.0, 12.0);
        for line in &self.lines {
            let (Some(a), Some(b)) = (
                parts.iter().find(|p| p.id == line.from),
                parts.iter().find(|p| p.id == line.to),
            ) else {
                continue;
            };
            let on = active(&a.id) || active(&b.id);
            let pts = route_line(a.rect(cell), b.rect(cell));
            elbow_path(if on { &mut lit } else { &mut lines }, &pts, elbow);
            for (part, p) in [(a.id.as_str(), pts[0]), (b.id.as_str(), pts[3])] {
                match ports.iter_mut().find(|(id, q, _)| *id == part && *q == p) {
                    Some(port) => port.2 |= on,
                    None => ports.push((part, p, on)),
                }
            }
            if line.arrow {
                let (end, before) = (pts[3], pts[2]);
                let (dx, dy) = (end.x - before.x, end.y - before.y);
                let len = dx.hypot(dy).max(0.001);
                let (ux, uy) = (dx / len, dy / len);
                let s = (cell * 0.3).clamp(4.0, 9.0);
                // The arrow stops at the port's rim.
                let tip = Point::new(end.x - ux * 3.0, end.y - uy * 3.0);
                (if on { &mut lit_heads } else { &mut heads })
                    .move_to(tip)
                    .line_to(Point::new(
                        tip.x - ux * s - uy * s * 0.6,
                        tip.y - uy * s + ux * s * 0.6,
                    ))
                    .line_to(Point::new(
                        tip.x - ux * s + uy * s * 0.6,
                        tip.y - uy * s - ux * s * 0.6,
                    ))
                    .close();
            }
        }
        let stroke = |p: Path, color, width| {
            pattern::<S>(p, w, h)
                .path_stroke(color, width)
                .stroke_join(Join::Round)
                .stroke_cap(Cap::Round)
        };
        sheet = sheet
            .child(stroke(lines, ink, 1.5))
            .child(pattern::<S>(heads, w, h).path_fill(ink))
            .child(stroke(lit, blue, 2.0))
            .child(pattern::<S>(lit_heads, w, h).path_fill(blue));

        let mut list = el()
            .key(format!("{k}:parts"))
            .role(Role::List)
            .label(self.title.clone())
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(w, h);
        // Where the held parts land.
        if let Some((m, _)) = &model
            && let Some(grab) = &m.grab
            && m.moved
        {
            for p in grab
                .iter()
                .filter_map(|(id, ..)| m.parts.iter().find(|p| p.id == *id))
            {
                let r = p.rect(cell);
                list = list.child(
                    el().absolute()
                        .left(r.x)
                        .top(r.y)
                        .size(r.w, r.h)
                        .radius(part_radius(t, p, r))
                        .fill(blue.with_alpha(0.06))
                        .border(1.0, blue.with_alpha(0.35))
                        .a11y_hidden(true),
                );
            }
        }
        for part in &parts {
            let r = part.rect(cell);
            let is_chosen = chosen.iter().any(|c| c == &part.id);
            let line = match part.state {
                PartState::Normal if is_chosen => blue,
                PartState::Normal => ink,
                PartState::Warning => tone_color(t, Tone::Warning),
                PartState::Fault => tone_color(t, Tone::Danger),
            };
            let radius = part_radius(t, part, r);
            if is_chosen {
                // A ring 3 px out, concentric with the part.
                let out = 3.0;
                list = list.child(
                    el().key(format!("{k}:ring:{}", part.id))
                        .absolute()
                        .left(r.x - out)
                        .top(r.y - out)
                        .size(r.w + out * 2.0, r.h + out * 2.0)
                        .radius(radius + out)
                        .border(1.0, blue.with_alpha(0.45))
                        .a11y_hidden(true)
                        .enter(Transition::fade(quick(t)).scale(1.04)),
                );
            }
            let border = if part.state == PartState::Fault || is_chosen {
                2.0
            } else {
                1.5
            };
            let mut shape = col()
                .key(format!("{k}:part:{}", part.id))
                .role(Role::ListItem)
                .label(part.label.clone())
                .absolute()
                .left(r.x)
                .top(r.y)
                .size(r.w, r.h)
                .radius(radius)
                .fill(if is_chosen && moving {
                    c.raised.mix(blue, 0.12)
                } else {
                    c.raised
                })
                .border(border, line)
                .center()
                .child(
                    Text::new(part.label.clone())
                        .size(TypeSize::Xs)
                        .weight(TypeWeight::Medium)
                        .ink(TextInk::Strong)
                        .wrap(false)
                        .build(cx),
                );
            // Its ports, over its outline: dots that light with its lines.
            for (i, (_, p, on)) in ports
                .iter()
                .enumerate()
                .filter(|(_, (id, ..))| *id == part.id)
            {
                shape = shape.child(
                    el().key(format!("{k}:port:{i}"))
                        .absolute()
                        .left(p.x - r.x - border - PORT * 0.5)
                        .top(p.y - r.y - border - PORT * 0.5)
                        .size(PORT, PORT)
                        .radius(PORT * 0.5)
                        .fill(if *on { blue } else { c.raised })
                        .border(1.5, if *on { blue } else { ink })
                        .a11y_hidden(true)
                        .animate(quick(t)),
                );
            }
            if let Some((_, get)) = &model {
                shape = self.editable(shape, part, *get, &tell, cx, is_chosen);
            }
            list = list.child(shape);
            if let Some(note) = &part.note {
                // Beside a line that meets the part's lower edge, not over it.
                let below = ports
                    .iter()
                    .find(|(id, p, _)| *id == part.id && p.y >= r.y + r.h)
                    .map_or(r.x, |(_, p, _)| p.x + PORT);
                list = list.child(
                    // On a patch of the paper, so a line that runs under the words does not
                    // cross them out.
                    el().absolute()
                        .left(below - 2.0)
                        // Clear of a port on the part's lower edge.
                        .top(r.y + r.h + PORT)
                        .max_w(r.w.max(cell * 3.0))
                        .pad_xy(2.0, 0.0)
                        .fill(paper)
                        .child(
                            Text::new(note.clone())
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .build(cx)
                                .color(match part.state {
                                    PartState::Normal => c.text_muted,
                                    PartState::Warning => tone_ink(t, Tone::Warning),
                                    PartState::Fault => tone_ink(t, Tone::Danger),
                                }),
                        ),
                );
            }
        }
        for (i, ((x, y), _)) in self.callouts.iter().enumerate() {
            let d = 18.0;
            list = list.child(
                el().absolute()
                    .left(x * cell - d * 0.5)
                    .top(y * cell - d * 0.5)
                    .size(d, d)
                    .radius(d * 0.5)
                    .fill(blue)
                    .center()
                    .a11y_hidden(true)
                    .child(
                        Text::new((i + 1).to_string())
                            .size(TypeSize::Xs)
                            .weight(TypeWeight::Bold)
                            .build(cx)
                            .color(c.on_accent),
                    ),
            );
        }
        sheet = sheet.child(list);

        // The title block: the title, then the rows and the notes of the callouts.
        let mut block = col()
            .key(format!("{k}:title"))
            .border(1.0, ink)
            .fill(c.page)
            .child(
                row().pad_xy(t.spacing.s2, t.spacing.s1).child(
                    Text::new(self.title.clone())
                        .size(TypeSize::Sm)
                        .weight(TypeWeight::Semibold)
                        .ink(TextInk::Strong)
                        .build(cx),
                ),
            );
        for (label, value) in self.title_block {
            block = block.child(
                row()
                    .border(1.0, ink.with_alpha(0.5))
                    .pad_xy(t.spacing.s2, 2.0)
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(
                        Text::new(label)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .mono(true)
                            .build(cx)
                            .w(56.0),
                    )
                    .child(
                        Text::new(value)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Strong)
                            .mono(true)
                            .build(cx),
                    ),
            );
        }
        for (i, (_, words)) in self.callouts.into_iter().enumerate() {
            block = block.child(
                row()
                    .pad_xy(t.spacing.s2, 2.0)
                    .gap(t.spacing.s2)
                    .child(
                        Text::new(format!("{}.", i + 1))
                            .size(TypeSize::Xs)
                            .mono(true)
                            .build(cx),
                    )
                    .child(
                        Text::new(words)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Body)
                            .build(cx),
                    ),
            );
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.title)
            .pad(t.spacing.s2)
            .gap(t.spacing.s2)
            .border(1.5, ink)
            .radius(t.radii.small)
            .fill(c.page)
            .align(Align::End)
            .align_self(Align::Start)
            .child(el().border(1.0, ink.with_alpha(0.6)).child(sheet))
            .child(block)
    }

    /// `shape`, a part of an editable drawing: it is chosen by a press, moved by a drag and the
    /// arrows, and tells the model when the pointer is over it.
    fn editable(
        &self,
        shape: El<S>,
        part: &SchematicPart,
        get: fn(&mut S) -> &mut SchematicModel,
        tell: &Option<Action<S>>,
        cx: &Cx,
        chosen: bool,
    ) -> El<S> {
        let t = cx.theme();
        let (cell, cells) = (self.cell, self.cells);
        let id = part.id.clone();
        let (id_drag, id_press, id_hover, id_key) = (id.clone(), id.clone(), id.clone(), id);
        let (tell_drag, tell_press, tell_key) = (tell.clone(), tell.clone(), tell.clone());
        let told = |f: &Option<Action<S>>, s: &mut S, a: &mut weft::Act| {
            if let Some(f) = f {
                f(s, a);
            }
        };
        pressable(
            t,
            shape
                .role(Role::Button)
                .checked(chosen)
                .hover_fill(hover_surface(t, t.colors.raised))
                .on_hover(move |s, on| {
                    let m = get(s);
                    if on {
                        m.hover = Some(id_hover.clone());
                    } else if m.hover.as_deref() == Some(id_hover.as_str()) {
                        m.hover = None;
                    }
                })
                .on_drag_with(move |s, a, ev| {
                    if get(s).drag_part(&id_drag, ev, cell, cells, a.mods().shift) {
                        a.cancel_press();
                        told(&tell_drag, s, a);
                    }
                })
                .on_press_with(move |s, a| {
                    let before = get(s).selection.clone();
                    get(s).select(&id_press, a.mods().shift);
                    if get(s).selection != before {
                        told(&tell_press, s, a);
                    }
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let m = get(s);
                    let (dx, dy) = match ev.key.as_str() {
                        // The sheet is a drawing, laid out the same either way: the arrows
                        // move a part the way they point.
                        "ArrowLeft" => (-1.0, 0.0),
                        "ArrowRight" => (1.0, 0.0),
                        "ArrowUp" => (0.0, -1.0),
                        "ArrowDown" => (0.0, 1.0),
                        "Escape" if !m.selection.is_empty() => {
                            m.selection.clear();
                            told(&tell_key, s, a);
                            return true;
                        }
                        _ => return false,
                    };
                    if !m.is_selected(&id_key) {
                        m.select(&id_key, false);
                    }
                    m.nudge(dx, dy, cells);
                    told(&tell_key, s, a);
                    true
                }),
            false,
        )
        .cursor(Cursor::Grab)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_leaves_along_the_wider_gap_and_turns_half_way() {
        let a = Rect::new(0.0, 0.0, 20.0, 20.0);
        let b = Rect::new(100.0, 40.0, 20.0, 20.0);
        let pts = route_line(a, b);
        assert_eq!(pts[0], Point::new(20.0, 10.0), "out of a's right edge");
        assert_eq!(pts[1], Point::new(60.0, 10.0));
        assert_eq!(pts[2], Point::new(60.0, 50.0));
        assert_eq!(pts[3], Point::new(100.0, 50.0), "into b's left edge");
        let down = route_line(a, Rect::new(0.0, 100.0, 20.0, 20.0));
        assert_eq!(down[0], Point::new(10.0, 20.0));
        assert_eq!(down[3], Point::new(10.0, 100.0));
    }

    fn ev(phase: DragPhase, dx: f32, dy: f32) -> DragEvent {
        DragEvent {
            phase,
            dx,
            dy,
            at: Point::new(0.0, 0.0),
            size: weft::Size::new(10.0, 10.0),
            within: weft::Size::new(10.0, 10.0),
            rtl: false,
        }
    }

    fn model() -> SchematicModel {
        SchematicModel::new([
            SchematicPart::new("a", "A", (1.0, 1.0), (2.0, 2.0)),
            SchematicPart::new("b", "B", (5.0, 1.0), (2.0, 1.0)),
        ])
    }

    #[test]
    fn a_drag_moves_the_choice_by_whole_cells_and_keeps_it_on_the_sheet() {
        let mut m = model();
        m.select("a", false);
        m.select("b", true);
        assert!(!m.drag_part("a", ev(DragPhase::Start, 0.0, 0.0), 20.0, (8, 4), false));
        // 29 px is 1.45 cells: one cell. B may go one cell right before the edge.
        m.drag_part("a", ev(DragPhase::Move, 29.0, 31.0), 20.0, (8, 4), false);
        assert_eq!(m.parts[0].at, (2.0, 2.0));
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-4;
        assert!(
            near(m.offset("a"), (0.45, 0.0)),
            "under the pointer, on the sheet"
        );
        assert!(near(m.offset("b"), (0.0, -0.45)), "each up to its own edge");
        m.drag_part("a", ev(DragPhase::Move, 200.0, 0.0), 20.0, (8, 4), false);
        assert_eq!(m.parts[0].at, (6.0, 1.0));
        assert_eq!(m.parts[1].at, (6.0, 1.0), "held at the right edge");
        assert!(m.drag_part("a", ev(DragPhase::End, 200.0, 0.0), 20.0, (8, 4), false));
    }

    #[test]
    fn a_part_let_go_glides_to_its_cell_and_can_be_caught_on_the_way() {
        let mut m = model();
        m.drag_part("a", ev(DragPhase::Start, 0.0, 0.0), 20.0, (8, 4), false);
        m.drag_part("a", ev(DragPhase::Move, 28.0, 0.0), 20.0, (8, 4), false);
        m.drag_part("a", ev(DragPhase::End, 28.0, 0.0), 20.0, (8, 4), false);
        assert_eq!(m.parts[0].at, (2.0, 1.0));
        m.settle(0.02);
        let on_the_way = m.offset("a").0;
        assert!((0.1..0.4).contains(&on_the_way), "{on_the_way}");
        m.drag_part("a", ev(DragPhase::Start, 0.0, 0.0), 20.0, (8, 4), false);
        m.drag_part("a", ev(DragPhase::Move, 0.0, 0.0), 20.0, (8, 4), false);
        assert!((m.offset("a").0 - on_the_way).abs() < 1e-4, "no jump");
        m.drag_part("a", ev(DragPhase::End, 0.0, 0.0), 20.0, (8, 4), false);
        m.settle(1.0);
        assert!(m.off.is_empty());
        // A key's step glides too.
        m.select("a", false);
        m.nudge(1.0, 0.0, (8, 4));
        assert_eq!((m.parts[0].at, m.offset("a")), ((3.0, 1.0), (-1.0, 0.0)));
    }

    #[test]
    fn a_shift_drag_moves_the_existing_selection_with_the_new_part() {
        let mut m = model();
        m.select("a", false);
        m.drag_part("b", ev(DragPhase::Start, 0.0, 0.0), 20.0, (8, 4), true);
        m.drag_part("b", ev(DragPhase::Move, 0.0, 20.0), 20.0, (8, 4), true);
        assert!(m.drag_part("b", ev(DragPhase::End, 0.0, 20.0), 20.0, (8, 4), true));
        assert_eq!(m.parts[0].at, (1.0, 2.0));
        assert_eq!(m.parts[1].at, (5.0, 2.0));
        assert_eq!(m.selection, ["a", "b"]);
        m.select("b", false);
        assert_eq!(m.selection, ["b"]);
    }
}
