//! Caret browsing: a caret in text that is not in a field, moved by the keyboard.
//!
//! While it is on, all the text of the window can be selected (what `unselectable` says is
//! still left out) and the arrow keys, Home and End move a caret through it, as they do in a
//! field: by letter, by word (Alt), to the ends of the line (Cmd or Home and End), to the ends
//! of the paragraph (Alt with Up and Down) and of the document (Cmd with Up and Down), going on
//! from one text to the next across paragraphs and boxes. Shift keeps the place the caret began
//! from, so the keys select; Cmd+C copies, as it does for a selection made by the pointer.
//!
//! The caret is the end of the selection (see `select`), a selection with nothing in it: a press
//! puts it where the pointer is. It is drawn steady, with no blink, so that a window that is
//! only reading stays idle. The app turns the mode on and off (`Runtime::set_caret_browsing`,
//! `Act::set_caret_browsing`), and F7 does where the system expects it (see
//! `Runtime::set_caret_browsing_key`). An assistive tool is told the mode, and the caret and
//! selection as a place in the text runs of the texts that hold them.

use weft_base::Rect;
use weft_edit::{EditBuffer, Motion};

use super::RuntimeCore;
use super::selecting::{Flags, Resolved};
use crate::el::KeyEvent;
use crate::field::{Lines, Shown};
use crate::scroll::into_view;
use crate::select::{Selection, byte_of_grapheme, graphemes_before};

/// What a key asks of the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// A move the text of one node knows how to make.
    In(Motion),
    Up,
    Down,
    /// To the start (`false`) or the end (`true`) of the paragraph: the text of the node.
    Paragraph(bool),
    /// To the start or the end of all the text.
    Document(bool),
}

/// The step a key stands for, as the keys of a field do, and whether Shift is held.
fn step_of(ev: &KeyEvent) -> Option<(Step, bool)> {
    let m = ev.mods;
    if m.ctrl {
        return None;
    }
    let step = if m.cmd {
        match ev.key.as_str() {
            "ArrowLeft" => Step::In(Motion::LineLeft),
            "ArrowRight" => Step::In(Motion::LineRight),
            "ArrowUp" | "Home" => Step::Document(false),
            "ArrowDown" | "End" => Step::Document(true),
            _ => return None,
        }
    } else if m.alt {
        match ev.key.as_str() {
            "ArrowLeft" => Step::In(Motion::VisualWordLeft),
            "ArrowRight" => Step::In(Motion::VisualWordRight),
            "ArrowUp" => Step::Paragraph(false),
            "ArrowDown" => Step::Paragraph(true),
            _ => return None,
        }
    } else {
        match ev.key.as_str() {
            "ArrowLeft" => Step::In(Motion::VisualLeft),
            "ArrowRight" => Step::In(Motion::VisualRight),
            "ArrowUp" => Step::Up,
            "ArrowDown" => Step::Down,
            "Home" => Step::In(Motion::LineStart),
            "End" => Step::In(Motion::LineEnd),
            _ => return None,
        }
    };
    Some((step, m.shift))
}

/// A place of the caret: a text and a byte in it.
type At = (usize, usize);

impl RuntimeCore {
    // ---- The mode ----

    /// Whether caret browsing is on.
    pub fn caret_browsing(&self) -> bool {
        self.browse
    }

    /// Turns caret browsing on or off. On, the caret is put where the selection ended, else at
    /// the start of the first text that is in view.
    pub fn set_caret_browsing(&mut self, on: bool) {
        if self.browse == on {
            return;
        }
        self.browse = on;
        self.browse_goal = None;
        self.sel_stale = true;
        self.list = None;
        self.a11y.stale = true;
        if on {
            self.ensure_layout();
            if self.selection.is_none() {
                self.place_caret();
            }
        } else if self.selection.as_ref().is_some_and(Selection::is_empty) {
            self.set_selection(None);
        }
        self.state_changed();
    }

    /// Whether F7 turns caret browsing on and off. It does on Windows and Linux, where programs
    /// that browse with a caret use it for that; on macOS, where F7 is a media key, it does not
    /// unless asked.
    pub fn set_caret_browsing_key(&mut self, on: bool) {
        self.browse_key = on;
    }

    /// Whether the keys follow Apple's habits (macOS, iOS, a page on an Apple system): what
    /// `Act::apple_keys` tells a handler. A host sets it (`weft::run` does); a runtime with no
    /// window follows the other systems until it is told.
    pub fn set_apple_keys(&mut self, on: bool) {
        self.apple_keys = on;
    }

    /// F7 with nothing held: toggles the mode when the system expects it.
    pub(super) fn browse_toggle_key(&mut self, ev: &KeyEvent) -> bool {
        let m = ev.mods;
        if !self.browse_key || ev.key != "F7" || m.shift || m.ctrl || m.alt || m.cmd {
            return false;
        }
        self.set_caret_browsing(!self.browse);
        true
    }

    // ---- Where the caret is ----

    /// The text nodes that hold selectable text, in the order of the tree.
    fn units_in_order(&self, flags: &Flags) -> Vec<usize> {
        let mut out = Vec::new();
        if self.nodes.is_empty() {
            return out;
        }
        let mut stack = vec![0];
        while let Some(i) = stack.pop() {
            if self.nodes[i].leaving {
                continue;
            }
            if flags.unit[i] && self.nodes[i].text.is_some() {
                out.push(i);
            }
            stack.extend(self.nodes[i].children.iter().rev().copied());
        }
        out
    }

    /// The part of the box of node `i` that shows in the window, in window space: its box cut by
    /// the views that scroll around it.
    fn shown_rect(&self, i: usize) -> Option<Rect> {
        let mut r = self.on_screen(i);
        let mut at = self.frame_parent(i);
        while let Some(p) = at {
            if self.nodes[p].scroll.is_some() {
                r = r.intersect(&self.on_screen(p));
            }
            at = self.frame_parent(p);
        }
        let r = r.intersect(&Rect::new(0.0, 0.0, self.size.0, self.size.1));
        (!r.is_empty()).then_some(r)
    }

    /// The caret: its text and its byte, from the end of the selection. A selection that ends in
    /// a row that is built but is not a text is taken to the nearest text in it.
    pub(super) fn caret_at(&self, flags: &Flags) -> Option<At> {
        let sel = self.selection.as_ref()?;
        match self.resolve(&sel.focus) {
            Resolved::Unit(i) if flags.unit[i] => {
                let text = self.nodes[i].props.text.as_deref()?;
                Some((i, byte_of_grapheme(text, sel.focus.offset)))
            }
            Resolved::Node(c) => {
                let units = self.units_in_order(flags);
                let end = self.subtree_end(c);
                let inside = |u: &&usize| (c..=end).contains(*u);
                if sel.focus.offset == crate::select::END {
                    let u = *units.iter().rev().find(inside)?;
                    Some((u, self.nodes[u].props.text.as_deref()?.len()))
                } else {
                    Some((*units.iter().find(inside)?, 0))
                }
            }
            _ => None,
        }
    }

    /// Puts the caret at the start of the first text in view, or of the first there is.
    fn place_caret(&mut self) {
        let flags = self.flags();
        let units = self.units_in_order(&flags);
        let first = units
            .iter()
            .copied()
            .find(|&u| self.shown_rect(u).is_some())
            .or_else(|| units.first().copied());
        if let Some(u) = first {
            self.put_caret((u, 0), None);
        }
    }

    /// Makes the selection from `anchor` (the caret's own place when `None`) to `at`.
    fn put_caret(&mut self, at: At, anchor: Option<At>) {
        let place = |rt: &Self, (u, byte): At| {
            let text = rt.nodes[u].props.text.as_deref().unwrap_or("");
            rt.pos_of(u, graphemes_before(text, byte.min(text.len())))
        };
        let focus = place(self, at);
        let anchor = anchor.map_or_else(|| focus.clone(), |a| place(self, a));
        self.set_selection(Some(Selection { anchor, focus }));
        self.refresh_selection();
        self.reveal_caret(at);
    }

    // ---- Keys ----

    /// A key that no element took, in caret browsing: moves the caret or the end of the
    /// selection. False when it is not a key for that, or when there is no text to move in.
    pub(super) fn browse_key(&mut self, ev: &KeyEvent) -> bool {
        let Some((step, extend)) = step_of(ev) else {
            return false;
        };
        self.ensure_layout();
        let flags = self.flags();
        let units = self.units_in_order(&flags);
        if units.is_empty() {
            return false;
        }
        let Some(caret) = self.caret_at(&flags) else {
            self.place_caret();
            return true;
        };
        let sel = self.selection.clone().expect("a caret is a selection");
        // A selection is left from the side the key goes: Left and Right with nothing held that
        // makes more of it collapse it to that end.
        let plain_horizontal = !extend
            && !sel.is_empty()
            && matches!(step, Step::In(Motion::VisualLeft | Motion::VisualRight));
        let target = if plain_horizontal {
            self.collapse_to(&sel, step, &flags)
        } else {
            self.moved(caret, step, &units)
        };
        let Some(target) = target else {
            // The ends of the text: the key is the caret's, and there is nowhere to go.
            return true;
        };
        if !matches!(step, Step::Up | Step::Down) {
            self.browse_goal = None;
        }
        let anchor = if extend {
            self.anchor_at(&sel, &flags).or(Some(caret))
        } else {
            None
        };
        self.put_caret(target, anchor);
        true
    }

    /// The place of the anchor of `sel`, when it is in a text that is built.
    fn anchor_at(&self, sel: &Selection, flags: &Flags) -> Option<At> {
        match self.resolve(&sel.anchor) {
            Resolved::Unit(i) if flags.unit[i] => {
                let text = self.nodes[i].props.text.as_deref()?;
                Some((i, byte_of_grapheme(text, sel.anchor.offset)))
            }
            _ => None,
        }
    }

    /// Whether the line of node `i` holding `byte` reads right to left.
    fn is_rtl(&self, i: usize, byte: usize) -> bool {
        self.nodes[i]
            .text
            .as_deref()
            .and_then(|l| l.lines.get(l.line_of(byte.min(l.text_len))))
            .map_or(self.nodes[i].rtl, |line| line.rtl)
    }

    /// The end of the selection a Left or Right goes to: the earlier for Left, the later for
    /// Right (on the screen: for a right-to-left paragraph it is the other, as in a field).
    fn collapse_to(&self, sel: &Selection, step: Step, flags: &Flags) -> Option<At> {
        let (a, b) = sel.ordered();
        let right = step == Step::In(Motion::VisualRight);
        let at_of = |pos: &crate::select::Pos| match self.resolve(pos) {
            Resolved::Unit(i) if flags.unit[i] => {
                let text = self.nodes[i].props.text.as_deref()?;
                Some((i, byte_of_grapheme(text, pos.offset)))
            }
            _ => None,
        };
        let rtl = at_of(&sel.focus)
            .or_else(|| at_of(a))
            .or_else(|| at_of(b))
            .is_some_and(|(i, byte)| self.is_rtl(i, byte));
        let pos = if right != rtl { b } else { a };
        at_of(pos)
    }

    /// The text of node `i` as a buffer with its lines, to move in by the rules of a field.
    fn lines_of(&self, i: usize) -> Option<(EditBuffer, Lines)> {
        let n = &self.nodes[i];
        let text = n.props.text.as_deref()?;
        let layout = n.text.clone().filter(|l| l.text_len == text.len())?;
        let row = layout.lines.first().map_or(1.0, |l| l.height).max(1.0);
        let page = ((self.size.1 / row).floor() as usize).max(1);
        Some((
            EditBuffer::new(text, true),
            Lines::new(layout, Shown::plain(text), page),
        ))
    }

    /// Where the caret goes from `from` for `step`, or `None` at the ends of the text.
    fn moved(&mut self, from: At, step: Step, units: &[usize]) -> Option<At> {
        let (u, byte) = from;
        let len = |i: usize| self.nodes[i].props.text.as_deref().map_or(0, str::len);
        let at = units.iter().position(|&x| x == u)?;
        match step {
            Step::Document(end) => {
                let last = *units.last()?;
                Some(if end {
                    (last, len(last))
                } else {
                    (units[0], 0)
                })
            }
            Step::Paragraph(end) => {
                if end {
                    if byte < len(u) {
                        Some((u, len(u)))
                    } else {
                        units.get(at + 1).map(|&n| (n, len(n)))
                    }
                } else if byte > 0 {
                    Some((u, 0))
                } else {
                    at.checked_sub(1).map(|p| (units[p], 0))
                }
            }
            Step::In(motion) => {
                let (mut buf, lines) = self.lines_of(u)?;
                buf.set_selection(byte, byte);
                buf.move_caret(motion, false, Some(&lines));
                let to = buf.head();
                if to != byte {
                    return Some((u, to));
                }
                // At the end of a text the key goes on to the next, at its start to the one
                // before, by a letter or a word, a line or a paragraph the way it was going.
                let rtl = weft_edit::LineNav::rtl_at(&lines, byte);
                let forward = match motion {
                    Motion::VisualRight | Motion::VisualWordRight | Motion::LineRight => !rtl,
                    Motion::VisualLeft | Motion::VisualWordLeft | Motion::LineLeft => rtl,
                    Motion::LineEnd | Motion::Right | Motion::WordRight => true,
                    _ => false,
                };
                let crossing = matches!(
                    motion,
                    Motion::VisualLeft
                        | Motion::VisualRight
                        | Motion::VisualWordLeft
                        | Motion::VisualWordRight
                );
                if !crossing {
                    return None;
                }
                if forward {
                    units.get(at + 1).map(|&n| (n, 0))
                } else {
                    at.checked_sub(1).map(|p| (units[p], len(units[p])))
                }
            }
            Step::Up | Step::Down => self.vertical(from, step == Step::Down, units),
        }
    }

    /// One line up or down, keeping to the column the caret began in (`browse_goal`, in window
    /// px): on the next line of the same text, else in the text nearest above or below.
    fn vertical(&mut self, from: At, down: bool, units: &[usize]) -> Option<At> {
        let (u, byte) = from;
        let (_, lines) = self.lines_of(u)?;
        let origin = self.text_origin(u);
        let goal = *self
            .browse_goal
            .get_or_insert_with(|| origin.x + lines.caret_x(byte));
        // The line the caret is on, and its box.
        let line = weft_edit::LineNav::line_of(&lines, byte);
        let count = weft_edit::LineNav::line_count(&lines);
        let next_line = if down {
            (line + 1 < count).then_some(line + 1)
        } else {
            line.checked_sub(1)
        };
        if let Some(l) = next_line {
            let to = weft_edit::LineNav::offset_at(&lines, l, goal - origin.x);
            return Some((u, to));
        }
        // The line is the last or the first of its text: the text nearest in that direction, by
        // the same measure as a press that is not on text, with the line it is level with.
        let here = lines.line_box(line);
        let (top, bottom) = (origin.y + here.y, origin.y + here.y + here.h);
        let mut best: Option<(f32, usize)> = None;
        for &j in units {
            if j == u {
                continue;
            }
            let Some(r) = self.shown_rect(j) else {
                continue;
            };
            let (gap, ok) = if down {
                (r.y - bottom, r.y >= bottom - 0.5)
            } else {
                (top - r.bottom(), r.bottom() <= top + 0.5)
            };
            if !ok {
                continue;
            }
            let dx = (r.x - goal).max(goal - r.right()).max(0.0);
            let d = gap.max(0.0) * gap.max(0.0) * 4.0 + dx * dx;
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, j));
            }
        }
        let (_, j) = best?;
        let (_, other) = self.lines_of(j)?;
        let target = if down {
            0
        } else {
            weft_edit::LineNav::line_count(&other).saturating_sub(1)
        };
        let to = weft_edit::LineNav::offset_at(&other, target, goal - self.text_origin(j).x);
        Some((j, to))
    }

    // ---- Showing it ----

    /// Scrolls the views around the caret just enough to show it.
    fn reveal_caret(&mut self, (i, byte): At) {
        let Some(layout) = self.nodes[i].text.clone() else {
            return;
        };
        let caret = layout.caret_rect(byte.min(layout.text_len));
        let (pad_x, pad_y) = (
            f64::from(self.nodes[i].padding[3] + self.nodes[i].border[3]),
            f64::from(self.nodes[i].padding[0] + self.nodes[i].border[0]),
        );
        let margin = f64::from(self.theme.spacing.s2);
        let mut at = self.frame_parent(i);
        while let Some(si) = at {
            at = self.frame_parent(si);
            let props = self.nodes[si].props.scroll;
            let Some(sc) = self.nodes[si].scroll.as_deref() else {
                continue;
            };
            let (cx, cy) = self.content_pos(i, si);
            let (ox, oy) = (sc.x, sc.y);
            let view = (f64::from(sc.view.0), f64::from(sc.view.1));
            let nx = if props.x {
                into_view(
                    ox,
                    view.0,
                    cx + pad_x + f64::from(caret.x),
                    f64::from(caret.w.max(1.5)),
                    margin,
                )
            } else {
                ox
            };
            let ny = if props.y {
                into_view(
                    oy,
                    view.1,
                    cy + pad_y + f64::from(caret.y),
                    f64::from(caret.h),
                    margin,
                )
            } else {
                oy
            };
            if (nx - ox).abs() > 0.01 || (ny - oy).abs() > 0.01 {
                self.set_offset(si, nx, ny);
            }
        }
    }

    /// The caret and the selection for an assistive tool: for each end, the node of the text it
    /// is in and the byte in it.
    pub(super) fn selection_ends(&self) -> Option<(At, At)> {
        let flags = self.flags();
        let sel = self.selection.as_ref()?;
        let at = |pos: &crate::select::Pos| match self.resolve(pos) {
            Resolved::Unit(i) if flags.unit[i] => {
                let text = self.nodes[i].props.text.as_deref()?;
                Some((i, byte_of_grapheme(text, pos.offset)))
            }
            _ => None,
        };
        Some((at(&sel.anchor)?, at(&sel.focus)?))
    }
}
