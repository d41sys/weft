//! Editing in the runtime: what a focused text field does with keys, text, the pointer, the
//! clipboard and an input method, and what keeps its caret in view and blinking.
//!
//! Everything here works on the `EditBuffer` of the field's node. A change of the text goes to
//! the app through `on_change` and the view then runs again with the new text; a change of the
//! caret or selection only needs the picture drawn again.

use weft_base::Point;
use weft_edit::{EditBuffer, LineNav};
use weft_platform::EditCommand;

use super::Runtime;
use crate::el::{KeyEvent, Mods};
use crate::field::{BLINK_HALF, CARET_WIDTH, FieldState, Grain, Intent, Lines, Part, SelDrag};
use crate::keep::NodeId;
use crate::scroll::into_view;

impl<S: 'static> Runtime<S> {
    /// The text field that has the focus.
    pub(super) fn focused_field(&self) -> Option<usize> {
        let i = self.index_of(self.focus?)?;
        self.nodes[i].field.is_some().then_some(i)
    }

    /// The text field that has the focus, when it can be changed.
    pub(super) fn editable_field(&self) -> Option<usize> {
        let i = self.focused_field()?;
        let f = self.nodes[i].props.field.as_deref()?;
        (!f.read_only).then_some(i)
    }

    /// The viewport of field `fi` and the text in it.
    pub(super) fn field_parts(&self, fi: usize) -> Option<(usize, usize)> {
        let view = *self.nodes[fi]
            .children
            .iter()
            .find(|&&c| self.nodes[c].props.part == Part::Viewport)?;
        let text = *self.nodes[view].children.first()?;
        Some((view, text))
    }

    /// The top left of the text of a field in the window: where its layout begins.
    pub(super) fn text_origin(&self, t: usize) -> Point {
        let r = self.on_screen(t);
        let n = &self.nodes[t];
        Point::new(
            r.x + n.border[3] + n.padding[3],
            r.y + n.border[0] + n.padding[0],
        )
    }

    /// The lines of the field's text as they are laid out, to move by and to hit. `None` while
    /// it has no layout for the text it shows.
    pub(super) fn field_lines(&self, fi: usize) -> Option<Lines> {
        let (view, text) = self.field_parts(fi)?;
        let n = &self.nodes[text];
        if n.props.part != Part::Text {
            return None;
        }
        let layout = n.text.clone()?;
        let shown = self.nodes[fi].field.as_deref()?.shown_owned();
        if layout.text_len != shown.len() {
            return None;
        }
        let row = layout.lines.first().map_or(1.0, |l| l.height).max(1.0);
        let page = ((self.nodes[view].rect.h / row).floor() as usize).max(1);
        Some(Lines::new(layout, shown, page))
    }

    /// Runs `op` on the buffer of field `fi`. A change of the text is told to the app; a change
    /// of the caret or the selection calls the caret up and has it shown.
    pub(super) fn edit_field<R>(
        &mut self,
        fi: usize,
        op: impl FnOnce(&mut EditBuffer, Option<&dyn LineNav>, f64) -> R,
    ) -> R {
        let lines = self.field_lines(fi);
        let clock = self.clock;
        let st = self.nodes[fi].field.as_deref_mut().expect("a field");
        let (revision, selection) = (st.buf.revision(), (st.buf.anchor(), st.buf.head()));
        let out = op(
            &mut st.buf,
            lines.as_ref().map(|l| l as &dyn LineNav),
            clock,
        );
        let changed = st.buf.revision() != revision;
        if changed || (st.buf.anchor(), st.buf.head()) != selection {
            st.wake();
            self.list = None;
            self.settle_stale = true;
        }
        if changed {
            self.spell_edited(fi);
            self.field_changed(fi);
        }
        out
    }

    /// Tells the app the text of field `fi` changed.
    fn field_changed(&mut self, fi: usize) {
        let handler = self.nodes[fi]
            .props
            .field
            .as_deref()
            .and_then(|f| f.on_change.clone());
        let text = self.nodes[fi]
            .field
            .as_deref()
            .map(|f| f.buf.text().to_string())
            .unwrap_or_default();
        match handler {
            Some(h) => self.act(|s, a| h(s, a, &text)),
            None => self.state_changed(),
        }
    }

    // ---- Keys ----

    /// A key for the field `fi` that has the focus. True when the field took it.
    pub(super) fn field_key(&mut self, fi: usize, ev: &KeyEvent) -> bool {
        // Keys belong to the input method while it composes.
        if self.nodes[fi]
            .field
            .as_deref()
            .is_some_and(|f| f.buf.is_composing())
        {
            return true;
        }
        let Some(f) = self.nodes[fi].props.field.as_deref() else {
            return false;
        };
        let Some(intent) = crate::field::intent(ev, f.multiline, f.submit_on_enter) else {
            return false;
        };
        self.field_intent(fi, intent)
    }

    pub(super) fn field_intent(&mut self, fi: usize, intent: Intent) -> bool {
        let read_only = self.nodes[fi]
            .props
            .field
            .as_deref()
            .is_some_and(|f| f.read_only);
        if read_only && intent.edits() {
            return true;
        }
        match intent {
            Intent::Move(motion, extend) => {
                self.edit_field(fi, |b, nav, _| b.move_caret(motion, extend, nav));
            }
            Intent::Back(unit) => self.edit_field(fi, |b, nav, _| b.delete_backward(unit, nav)),
            Intent::Forward(unit) => self.edit_field(fi, |b, nav, _| b.delete_forward(unit, nav)),
            Intent::Insert(s) => self.edit_field(fi, |b, _, now| b.insert(&s, now)),
            Intent::Newline => self.edit_field(fi, |b, _, now| b.insert("\n", now)),
            Intent::Cut => {
                if let Some(t) = self.edit_field(fi, |b, _, _| b.cut()) {
                    self.copy(t);
                }
            }
            Intent::Paste => self.paste_clipboard(fi),
            Intent::Undo => {
                self.edit_field(fi, |b, _, _| b.undo());
            }
            Intent::Redo => {
                self.edit_field(fi, |b, _, _| b.redo());
            }
            Intent::SelectAll => self.edit_field(fi, |b, _, _| b.select_all()),
            Intent::Copy => {
                let t = self.nodes[fi].field.as_deref().and_then(|f| f.buf.copy());
                if let Some(t) = t {
                    self.copy(t);
                }
            }
            Intent::Submit => {
                let Some(h) = self.nodes[fi]
                    .props
                    .field
                    .as_deref()
                    .and_then(|f| f.on_submit.clone())
                else {
                    return false;
                };
                self.run(&h);
            }
        }
        true
    }

    /// Does what a menu item says (Undo, Redo, Cut, Copy, Paste, Select All) to the text field
    /// that has the focus; with none, Copy copies the selected text outside fields and Select All
    /// selects it. True when it did something. Nothing is done while an input method composes in
    /// the field: the keys belong to it.
    pub fn edit(&mut self, command: EditCommand) -> bool {
        self.ensure_layout();
        let done = match self.focused_field() {
            Some(fi) => {
                let composing = self.nodes[fi]
                    .field
                    .as_deref()
                    .is_some_and(|f| f.buf.is_composing());
                !composing
                    && self.field_intent(
                        fi,
                        match command {
                            EditCommand::Undo => Intent::Undo,
                            EditCommand::Redo => Intent::Redo,
                            EditCommand::Cut => Intent::Cut,
                            EditCommand::Copy => Intent::Copy,
                            EditCommand::Paste => Intent::Paste,
                            EditCommand::SelectAll => Intent::SelectAll,
                        },
                    )
            }
            None => match command {
                EditCommand::Copy => self.copy_selected(false),
                EditCommand::SelectAll => self.select_all_content(),
                _ => false,
            },
        };
        self.settle_focus();
        done
    }

    /// Whether `edit` would do something: what enables the item of a menu. Undo and Redo ask
    /// for a history to go back or forward in, Cut and Paste for a field that can be changed, Cut
    /// and Copy for text selected (a secret is never copied), Select All for a field or text
    /// that can be selected.
    pub fn can_edit(&mut self, command: EditCommand) -> bool {
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return match command {
                EditCommand::Copy => self.selection.as_ref().is_some_and(|s| !s.is_empty()),
                EditCommand::SelectAll => true,
                _ => false,
            };
        };
        self.can_edit_in(fi, command)
    }

    /// `can_edit` for the field at node `fi`, whether or not it has the focus.
    pub(super) fn can_edit_in(&self, fi: usize, command: EditCommand) -> bool {
        let Some(buf) = self.nodes[fi].field.as_deref().map(|f| &f.buf) else {
            return false;
        };
        if buf.is_composing() {
            return false;
        }
        let editable = self.nodes[fi]
            .props
            .field
            .as_deref()
            .is_some_and(|f| !f.read_only);
        match command {
            EditCommand::Undo => editable && buf.can_undo(),
            EditCommand::Redo => editable && buf.can_redo(),
            EditCommand::Cut => editable && buf.copy().is_some(),
            EditCommand::Copy => buf.copy().is_some(),
            EditCommand::Paste => editable,
            EditCommand::SelectAll => true,
        }
    }

    /// Types `text` into the field that has the focus, as text from the keyboard: grouped for
    /// undo like the keys it stands for, and one `on_change` for all of it. False when no field
    /// has the focus.
    pub fn type_text(&mut self, text: &str) -> bool {
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return false;
        };
        if self.editable_field() == Some(fi) {
            self.cancel_composition(fi);
            self.edit_field(fi, |b, _, now| b.type_text(text, now));
        }
        self.settle_focus();
        true
    }

    /// Pastes `text` into the field that has the focus, as one change (newlines become spaces
    /// in a field of one line). False when no field has the focus.
    pub fn paste_text(&mut self, text: &str) -> bool {
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return false;
        };
        if self.editable_field() == Some(fi) {
            self.cancel_composition(fi);
            self.edit_field(fi, |b, _, now| b.insert(text, now));
        }
        self.settle_focus();
        true
    }

    /// Selects all the text of the field that has the focus. False when no field has it.
    pub fn select_all(&mut self) -> bool {
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return false;
        };
        self.cancel_composition(fi);
        self.edit_field(fi, |b, _, _| b.select_all());
        self.settle_focus();
        true
    }

    /// Puts the selection of the field with this key from byte `from` to byte `to` (the caret
    /// is at `to`), without moving the focus: a caret in a field with no focus is kept for when
    /// it has it. A composition in the field ends. False when no field has the key.
    pub(super) fn select_in(&mut self, key: &str, from: usize, to: usize) -> bool {
        let Some(fi) = self
            .find_key(key)
            .filter(|&i| self.nodes[i].field.is_some())
        else {
            return false;
        };
        self.cancel_composition(fi);
        self.edit_field(fi, |b, _, _| b.set_selection(from, to));
        true
    }

    /// Puts the caret of the field with this key at byte `at` of its text, and ends any
    /// selection (`Act::set_caret` in a handler, which waits for the view). It moves no focus.
    /// False when no field has the key.
    pub fn set_caret(&mut self, key: &str, at: usize) -> bool {
        self.select_range(key, at, at)
    }

    /// Selects bytes `from..to` of the text of the field with this key, with the caret at `to`,
    /// and moves no focus. False when no field has the key.
    pub fn select_range(&mut self, key: &str, from: usize, to: usize) -> bool {
        self.ensure_layout();
        let done = self.select_in(key, from, to);
        self.ensure_layout();
        done
    }

    // ---- Composition ----

    /// Ends a composition in field `fi` without a change to the text.
    pub(super) fn cancel_composition(&mut self, fi: usize) -> bool {
        let Some(st) = self.nodes[fi].field.as_deref_mut() else {
            return false;
        };
        if !st.buf.is_composing() {
            return false;
        }
        st.buf.clear_preedit();
        st.wake();
        self.settle_stale = true;
        self.state_changed();
        true
    }

    // ---- Focus ----

    /// The focus moved from `old` to `new`: a field that lost it drops its composition and its
    /// drag, one that got it shows its caret, and selects all when it asks to.
    pub(super) fn field_focus_changed(&mut self, old: Option<NodeId>, new: Option<NodeId>) {
        if let Some(fi) = old
            .and_then(|id| self.index_of(id))
            .filter(|&i| self.nodes[i].field.is_some())
        {
            if let Some(st) = self.nodes[fi].field.as_deref_mut() {
                st.drag = None;
            }
            self.cancel_composition(fi);
        }
        if let Some(fi) = new
            .and_then(|id| self.index_of(id))
            .filter(|&i| self.nodes[i].field.is_some())
        {
            let all = self.nodes[fi]
                .props
                .field
                .as_deref()
                .is_some_and(|f| f.select_all_on_focus);
            if let Some(st) = self.nodes[fi].field.as_deref_mut() {
                st.wake();
                if all {
                    st.buf.select_all();
                }
            }
            self.settle_stale = true;
        }
    }

    // ---- Pointer ----

    /// The offset in the text of field `fi` that the window point `p` is nearest.
    pub(super) fn field_offset(&self, fi: usize, p: Point) -> usize {
        let Some(st) = self.nodes[fi].field.as_deref() else {
            return 0;
        };
        let Some((_, t)) = self.field_parts(fi) else {
            return 0;
        };
        let Some(lines) = self.field_lines(fi) else {
            return if self.nodes[t].props.part == Part::Placeholder {
                0
            } else {
                st.buf.text().len()
            };
        };
        let o = self.text_origin(t);
        lines.hit(Point::new(p.x - o.x, p.y - o.y))
    }

    /// The button went down in field `fi` at `p`: puts the caret there, or selects the word or
    /// paragraph, and begins a drag.
    pub(super) fn field_press(
        &mut self,
        fi: usize,
        p: Point,
        clicks: u8,
        mods: Mods,
        gained: bool,
    ) {
        if self.cancel_composition(fi) {
            return;
        }
        let select_all = self.nodes[fi]
            .props
            .field
            .as_deref()
            .is_some_and(|f| f.select_all_on_focus);
        if gained && select_all {
            return;
        }
        let at = self.field_offset(fi, p);
        let st = self.nodes[fi].field.as_deref_mut().expect("a field");
        let (grain, origin) = match clicks {
            0 | 1 => (Grain::Char, at..at),
            2 => (Grain::Word, st.buf.word_range_at(at)),
            _ => (Grain::Paragraph, st.buf.paragraph_range_at(at)),
        };
        match grain {
            Grain::Char if mods.shift => {
                let anchor = st.buf.anchor();
                st.buf.set_selection(anchor, at);
            }
            Grain::Char => st.buf.set_selection(at, at),
            _ => st.buf.set_selection(origin.start, origin.end),
        }
        // A drag after Shift+click grows from where the selection began.
        let origin = if grain == Grain::Char && mods.shift {
            st.buf.anchor()..st.buf.anchor()
        } else {
            origin
        };
        st.drag = Some(SelDrag { grain, origin });
        st.wake();
        self.list = None;
        self.settle_stale = true;
    }

    /// The pointer moved to `p` with the button down: grows the selection of the field it
    /// went down in, by the unit of that press.
    pub(super) fn field_drag(&mut self, p: Point) {
        let Some(id) = self.press.as_ref().and_then(|pr| pr.field) else {
            return;
        };
        let Some(fi) = self.index_of(id) else {
            return;
        };
        if self.nodes[fi]
            .field
            .as_deref()
            .is_none_or(|f| f.drag.is_none())
        {
            return;
        }
        let at = self.field_offset(fi, p);
        let st = self.nodes[fi].field.as_deref_mut().expect("a field");
        let Some(d) = st.drag.as_ref() else {
            return;
        };
        let origin = d.origin.clone();
        let (anchor, head) = match d.grain {
            Grain::Char => (origin.start, at),
            grain => {
                let r = if grain == Grain::Word {
                    st.buf.word_range_at(at)
                } else {
                    st.buf.paragraph_range_at(at)
                };
                if r.end > origin.end {
                    (origin.start, r.end)
                } else if r.start < origin.start {
                    (origin.end, r.start)
                } else {
                    (origin.start, origin.end)
                }
            }
        };
        if (anchor, head) != (st.buf.anchor(), st.buf.head()) {
            st.buf.set_selection(anchor, head);
            st.wake();
            self.list = None;
            self.settle_stale = true;
        }
    }

    /// The button went up: the drag ends.
    pub(super) fn field_release(&mut self, id: NodeId) {
        if let Some(st) = self
            .index_of(id)
            .and_then(|i| self.nodes[i].field.as_deref_mut())
        {
            st.drag = None;
        }
    }

    // ---- Caret ----

    /// The focused field whose caret is to blink: it can be changed, nothing is selected, and
    /// motion is not reduced.
    fn blinking_field(&self) -> Option<usize> {
        if self.reduced {
            return None;
        }
        let fi = self.editable_field()?;
        let st = self.nodes[fi].field.as_deref()?;
        st.buf.selection().is_empty().then_some(fi)
    }

    /// Whether a caret is blinking, which wants a frame at every change of it.
    pub(super) fn is_blinking(&self) -> bool {
        self.blinking_field().is_some()
    }

    /// Seconds to the next change of the caret, when that is all that is moving: a window can
    /// sleep until then.
    pub fn blink_delay(&self) -> Option<f32> {
        if self.is_moving() {
            return None;
        }
        let st = self.nodes[self.blinking_field()?].field.as_deref()?;
        let phase = st.blink % BLINK_HALF;
        Some((BLINK_HALF - phase).max(0.001))
    }

    /// Seconds to the next change on the screen when that is all that moves at set times: the
    /// caret's blink, the next frame of an animated picture. A window can sleep until then.
    pub fn frame_delay(&self) -> Option<f32> {
        if self.is_moving() || self.is_autoscrolling() {
            return None;
        }
        [self.blink_delay(), self.picture_delay()]
            .into_iter()
            .flatten()
            .min_by(f32::total_cmp)
    }

    /// Moves the blink of the caret `seconds` on.
    pub(super) fn step_blink(&mut self, seconds: f32) {
        let Some(fi) = self.blinking_field() else {
            return;
        };
        let st = self.nodes[fi].field.as_deref_mut().expect("a field");
        st.blink += seconds;
        let on = FieldState::caret_shown(st.blink);
        if on != st.caret_on {
            st.caret_on = on;
            self.list = None;
        }
    }

    /// Scrolls the fields whose caret moved so that it is in view, with a margin: sideways for
    /// a field, up and down for an area. A field whose text is not laid out yet waits.
    pub(super) fn reveal_carets(&mut self) {
        for fi in 0..self.nodes.len() {
            if !self.nodes[fi].field.as_deref().is_some_and(|f| f.reveal) {
                continue;
            }
            let Some((view, t)) = self.field_parts(fi) else {
                continue;
            };
            let Some(layout) = self.nodes[t].text.clone() else {
                continue;
            };
            let st = self.nodes[fi].field.as_deref().expect("a field");
            let shown = st.shown();
            let placeholder = self.nodes[t].props.part == Part::Placeholder;
            if !placeholder && layout.text_len != shown.len() {
                continue;
            }
            let offset = if placeholder {
                0
            } else if let Some(c) = st.buf.preedit_cursor() {
                shown.at(c.end)
            } else if let Some(r) = st.buf.preedit_range() {
                shown.at(r.end)
            } else {
                shown.at(st.buf.head())
            };
            drop(shown);
            let caret = layout.caret_rect(offset.min(layout.text_len));
            let (cx, cy) = self.content_pos(t, view);
            let n = &self.nodes[t];
            let (x, y) = (
                cx + f64::from(n.padding[3] + caret.x),
                cy + f64::from(n.padding[0] + caret.y),
            );
            let v = &self.nodes[view];
            let size = (
                f64::from((v.rect.w - v.border[1] - v.border[3]).max(0.0)),
                f64::from((v.rect.h - v.border[0] - v.border[2]).max(0.0)),
            );
            let Some(sc) = v.scroll.as_deref() else {
                continue;
            };
            let (ox, oy) = (sc.x, sc.y);
            let s = &self.theme.spacing;
            let nx = into_view(
                ox,
                size.0,
                x,
                f64::from(caret.w.max(CARET_WIDTH)),
                f64::from(s.s4),
            );
            let ny = into_view(oy, size.1, y, f64::from(caret.h), f64::from(s.s1));
            self.set_offset(view, nx, ny);
            if let Some(st) = self.nodes[fi].field.as_deref_mut() {
                st.reveal = false;
            }
        }
    }
}
