//! [`Schematic`]: a technical drawing in a blueprint frame: a ruled grid, parts placed on it,
//! the lines between them with the way things flow, callouts and a title block.

use std::rc::Rc;

use weft::{Align, Cap, ColorExt, Cx, El, Join, Key, Path, Point, Rect, Role, col, el, row};

use crate::background::{grid_path, pattern};
use crate::choice::Tone;
use crate::look::{Handler, Press, Pressing, hover_surface, pressable, quick, tone_color};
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

/// A technical drawing in a blueprint frame (Once UI's `Schematic`): a grid of `cell` px
/// cells, parts placed on it in cells, square lines between them with arrows for the way things
/// flow, callouts at points, and a title block of label and value pairs in the corner.
///
/// Given [`Schematic::on_select`], each part is a button named by its label (Enter or Space
/// presses it) and the one given to [`Schematic::selected`] is drawn in the accent. Tools hear
/// the drawing as a group named by its title, the parts as its items.
pub struct Schematic<S> {
    key: Key,
    title: String,
    cells: (u32, u32),
    cell: f32,
    parts: Vec<SchematicPart>,
    lines: Vec<SchematicLine>,
    callouts: Vec<((f32, f32), String)>,
    title_block: Vec<(String, String)>,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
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
            selected: None,
            on_select: None,
        }
    }

    /// The side of a cell, px.
    pub fn cell(mut self, px: f32) -> Self {
        self.cell = px.max(6.0);
        self
    }

    /// Adds a part.
    pub fn part(mut self, part: SchematicPart) -> Self {
        self.parts.push(part);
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

    /// The part drawn as chosen.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// The parts are buttons; `f` runs with the id of the one pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the drawing.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let cell = self.cell;
        let (w, h) = (self.cells.0 as f32 * cell, self.cells.1 as f32 * cell);
        let ink = c.line_strong;
        let blue = c.accent;

        let mut sheet = el()
            .key(format!("{k}:sheet"))
            .size(w, h)
            .clip()
            .fill(c.raised.mix(blue, 0.04))
            .child(
                pattern::<S>(grid_path(w, h, cell), w, h).path_stroke(blue.with_alpha(0.12), 1.0),
            )
            .child(
                pattern::<S>(grid_path(w, h, cell * 5.0), w, h)
                    .path_stroke(blue.with_alpha(0.22), 1.0),
            );

        // The lines, under the parts.
        let mut lines = Path::new();
        let mut heads = Path::new();
        for line in &self.lines {
            let (Some(a), Some(b)) = (
                self.parts.iter().find(|p| p.id == line.from),
                self.parts.iter().find(|p| p.id == line.to),
            ) else {
                continue;
            };
            let pts = route_line(a.rect(cell), b.rect(cell));
            lines.move_to(pts[0]);
            for p in &pts[1..] {
                lines.line_to(*p);
            }
            if line.arrow {
                let (end, before) = (pts[3], pts[2]);
                let (dx, dy) = (end.x - before.x, end.y - before.y);
                let len = dx.hypot(dy).max(0.001);
                let (ux, uy) = (dx / len, dy / len);
                let s = (cell * 0.3).clamp(4.0, 9.0);
                heads
                    .move_to(end)
                    .line_to(Point::new(
                        end.x - ux * s - uy * s * 0.6,
                        end.y - uy * s + ux * s * 0.6,
                    ))
                    .line_to(Point::new(
                        end.x - ux * s + uy * s * 0.6,
                        end.y - uy * s - ux * s * 0.6,
                    ))
                    .close();
            }
        }
        sheet = sheet
            .child(
                pattern::<S>(lines, w, h)
                    .path_stroke(ink, 1.5)
                    .stroke_join(Join::Round)
                    .stroke_cap(Cap::Round),
            )
            .child(pattern::<S>(heads, w, h).path_fill(ink));

        let mut list = el()
            .key(format!("{k}:parts"))
            .role(Role::List)
            .label(self.title.clone())
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(w, h);
        for part in &self.parts {
            let r = part.rect(cell);
            let chosen = self.selected.as_deref() == Some(part.id.as_str());
            let line = match part.state {
                PartState::Normal if chosen => blue,
                PartState::Normal => ink,
                PartState::Warning => tone_color(t, Tone::Warning),
                PartState::Fault => tone_color(t, Tone::Danger),
            };
            let radius = match part.shape {
                PartShape::Box => t.radii.small,
                PartShape::Vessel => r.w.min(r.h) * 0.5,
                PartShape::Circle => r.w.min(r.h) * 0.5,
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
                .fill(c.page)
                .border(
                    if part.state == PartState::Fault || chosen {
                        2.0
                    } else {
                        1.5
                    },
                    line,
                )
                .center()
                .child(
                    Text::new(part.label.clone())
                        .size(TypeSize::Xs)
                        .weight(TypeWeight::Medium)
                        .ink(TextInk::Strong)
                        .wrap(false)
                        .build(cx),
                );
            if let Some(f) = &self.on_select {
                let (f, id) = (Rc::clone(f), part.id.clone());
                shape = pressable(
                    t,
                    shape
                        .role(Role::Button)
                        .checked(chosen)
                        .hover_fill(hover_surface(t, c.page))
                        .focusable()
                        .focus_ring(c.focus_ring)
                        .press(t, Press::Standard)
                        .animate(quick(t))
                        .on_press_with(move |s, a| f(s, a, id.clone())),
                    false,
                );
            }
            list = list.child(shape);
            if let Some(note) = &part.note {
                list = list.child(
                    el().absolute()
                        .left(r.x)
                        .top(r.y + r.h + 2.0)
                        .w(r.w.max(cell * 3.0))
                        .child(
                            Text::new(note.clone())
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .wrap(false)
                                .build(cx)
                                .color(match part.state {
                                    PartState::Normal => c.text_muted,
                                    _ => line,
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
}
