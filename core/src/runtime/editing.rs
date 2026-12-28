//! Editing in the runtime: what a focused text field does with keys, text, the pointer, the
//! clipboard and an input method, and what keeps its caret in view and blinking.
//!
//! Everything here works on the `EditBuffer` of the field's node. A change of the text goes to
//! the app through `on_change` and the view then runs again with the new text; a change of the
//! caret or selection only needs the picture drawn again.

use weft_base::{Point, Rect};
use weft_edit::{EditBuffer, LineNav, Mark};
use weft_platform::EditCommand;

use super::RuntimeCore;
use crate::el::{KeyEvent, Mods};
use crate::field::{
    BLINK_HALF, CARET_WIDTH, FieldMouse, FieldState, Grain, History, Intent, Lines, Part, SelDrag,
};
use crate::keep::NodeId;
use crate::scroll::into_view;
use crate::trace::Why;

impl RuntimeCore {
    /// The text field that has the focus.
    pub(super) fn focused_field(&self) -> Option<usize> {
        let i = self.index_of(self.focus?)?;
        self.nodes[i].field.is_some().then_some(i)
    }

    /// The text field that has the focus, when it can be changed.
    pub(super) fn editable_field(&self) -> Option<usize> {
        let i = self.focused_field()?;
        let f = self.nodes[i].props.field.as_deref()?;
        (!f.read_only && !self.is_disabled(i)).then_some(i)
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
            // Typing takes over from the ring the keyboard brought: the caret shows where the
            // text goes.
            let id = self.nodes[fi].id;
            if self.focus_visible && self.focus == Some(id) {
                self.set_focus(Some(id), false);
            }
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
        let marks_handler = self.nodes[fi]
            .props
            .field
            .as_deref()
            .and_then(|f| f.on_marks.clone());
        let (text, marks) = self.nodes[fi]
            .field
            .as_deref()
            .map(|f| (f.buf.text().to_string(), f.buf.marks().to_vec()))
            .unwrap_or_default();
        if handler.is_none() && marks_handler.is_none() {
            return self.state_changed();
        }
        // The text and the marks are told in one go: the view that follows has both.
        self.act(|s, a| {
            // The view runs again unless every handler said it changed nothing it reads.
            let mut unchanged = true;
            if let Some(h) = &handler {
                h(s, a, &text);
                unchanged &= a.take_kept();
            }
            if let Some(h) = &marks_handler {
                h(s, a, &marks);
                unchanged &= a.take_kept();
            }
            if unchanged {
                a.view_unchanged();
            }
        });
    }

    /// What field `fi` copies for `text`: what its `on_copy` answers, else `text`.
    fn copy_hook(&mut self, fi: usize, text: String) -> String {
        let Some(h) = self.nodes[fi]
            .props
            .field
            .as_deref()
            .and_then(|f| f.on_copy.clone())
        else {
            return text;
        };
        let mut out = None;
        self.act(|s, a| out = h(s, a, &text));
        out.unwrap_or(text)
    }

    /// What field `fi` pastes for `text`: what its `on_paste_text` answers, else `text`.
    pub(super) fn paste_hook(&mut self, fi: usize, text: String) -> String {
        let Some(h) = self.nodes[fi]
            .props
            .field
            .as_deref()
            .and_then(|f| f.on_paste_text.clone())
        else {
            return text;
        };
        let out = h(&mut *self.state, &text);
        self.state_changed();
        out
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
        if self.is_disabled(fi) {
            return false;
        }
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
                    let t = self.copy_hook(fi, t);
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
                    let t = self.copy_hook(fi, t);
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
        self.note(Why::Input);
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
                EditCommand::Copy => self.copy_selection(),
                EditCommand::SelectAll => self.select_all_content(),
                EditCommand::Paste => self.paste_outside_fields(None),
                _ => false,
            },
        };
        self.settle_focus();
        done
    }

    /// Whether `edit` would do something: what enables the item of a menu. Undo and Redo ask
    /// for a history to go back or forward in, Cut and Paste for a field that can be changed
    /// (Paste also for an element that takes a paste, `El::on_text_paste`), Cut and Copy for
    /// text selected (a secret is never copied), Select All for a field or text that can be
    /// selected.
    pub fn can_edit(&mut self, command: EditCommand) -> bool {
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return match command {
                EditCommand::Copy => self.selection.as_ref().is_some_and(|s| !s.is_empty()),
                EditCommand::SelectAll => true,
                EditCommand::Paste => self.text_paste_target().is_some(),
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
        if buf.is_composing() || self.is_disabled(fi) {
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
        self.note(Why::Input);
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
    /// in a field of one line), or into the element around the focus that takes a paste
    /// (`El::on_text_paste`). False when neither has the focus.
    pub fn paste_text(&mut self, text: &str) -> bool {
        self.note(Why::Input);
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return self.paste_outside_fields(Some(text));
        };
        if self.editable_field() == Some(fi) {
            self.cancel_composition(fi);
            let text = self.paste_hook(fi, text.to_string());
            self.edit_field(fi, |b, _, now| b.insert(&text, now));
        }
        self.settle_focus();
        true
    }

    /// Selects all the text of the field that has the focus. False when no field has it.
    pub fn select_all(&mut self) -> bool {
        self.note(Why::Input);
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return false;
        };
        if self.is_disabled(fi) {
            self.settle_focus();
            return false;
        }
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

    /// Puts `text` in the place of the selection of the field with this key as one mark (see
    /// [`Mark`]; the mark's range is the place it lands in), one step for undo, and moves no
    /// focus. False when no field has the key, it cannot be changed, or its length limit would
    /// cut `text`.
    pub fn insert_mark(&mut self, key: &str, text: &str, mark: Mark) -> bool {
        self.ensure_layout();
        let done = self.insert_mark_in(key, text, mark);
        self.ensure_layout();
        done
    }

    /// `insert_mark` for the layout that is there.
    pub(super) fn insert_mark_in(&mut self, key: &str, text: &str, mark: Mark) -> bool {
        let Some(fi) = self
            .find_key(key)
            .filter(|&i| self.nodes[i].field.is_some())
        else {
            return false;
        };
        if self.is_disabled(fi)
            || self.nodes[fi]
                .props
                .field
                .as_deref()
                .is_some_and(|f| f.read_only)
        {
            return false;
        }
        self.cancel_composition(fi);
        self.edit_field(fi, |b, _, now| b.insert_mark(text, mark, now))
    }

    /// The marks of the field with this key, by place, in bytes of its text.
    pub fn marks_of(&mut self, key: &str) -> Vec<Mark> {
        self.ensure_layout();
        self.find_key(key)
            .and_then(|i| self.nodes[i].field.as_deref())
            .map(|f| f.buf.marks().to_vec())
            .unwrap_or_default()
    }

    /// Whether undo and redo of the field with this key have a step to go to.
    pub fn history_of(&mut self, key: &str) -> Option<History> {
        self.ensure_layout();
        let st = self
            .find_key(key)
            .and_then(|i| self.nodes[i].field.as_deref())?;
        Some(History {
            can_undo: st.buf.can_undo(),
            can_redo: st.buf.can_redo(),
        })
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
            if let Some(h) = self.nodes[fi]
                .props
                .field
                .as_deref()
                .and_then(|f| f.on_blur.clone())
            {
                self.act(|s, a| h(s, a));
            }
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
        self.field_press_hooks(fi, p, clicks, mods);
    }

    /// The press is made: tells the field's mouse hook, and a mark under the pointer its own.
    fn field_press_hooks(&mut self, fi: usize, p: Point, clicks: u8, mods: Mods) {
        let Some(f) = self.nodes[fi].props.field.as_deref() else {
            return;
        };
        let (down, on_mark) = (f.on_mouse_down.clone(), f.on_mark_press.clone());
        let link = self.nodes[fi].props.on_link.clone();
        if down.is_none() && on_mark.is_none() && link.is_none() {
            return;
        }
        let ev = self.field_mouse(fi, p, clicks, mods);
        if let Some(h) = down {
            let ev = ev.clone();
            self.act(|s, a| h(s, a, ev));
        }
        let Some(mark) = ev.mark else { return };
        if let Some(h) = on_mark {
            self.act(|s, a| h(s, a, &mark, p));
        }
        if let Some(h) = link.filter(|_| mark.is_link()) {
            let url = mark.payload.clone();
            self.act(|s, a| h.run(s, a, &url));
        }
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
    pub(super) fn field_release(&mut self, id: NodeId, p: Point, clicks: u8, mods: Mods) {
        let Some(fi) = self.index_of(id) else {
            return;
        };
        if let Some(st) = self.nodes[fi].field.as_deref_mut() {
            st.drag = None;
        }
        let handler = self.nodes[fi]
            .props
            .field
            .as_deref()
            .and_then(|f| f.on_mouse_up.clone());
        if let Some(h) = handler {
            let ev = self.field_mouse(fi, p, clicks, mods);
            self.act(|s, a| h(s, a, ev));
        }
    }

    /// What a pointer event at `p` in field `fi` is, for its mouse hooks.
    fn field_mouse(&self, fi: usize, p: Point, clicks: u8, mods: Mods) -> FieldMouse {
        FieldMouse {
            at: p,
            offset: self.field_offset(fi, p),
            clicks,
            mods,
            mark: self.mark_under(fi, p).cloned(),
        }
    }

    /// The mark of field `fi` that the window point `p` is over.
    pub(super) fn mark_under(&self, fi: usize, p: Point) -> Option<&Mark> {
        let st = self.nodes[fi].field.as_deref()?;
        if st.buf.marks().is_empty() {
            return None;
        }
        let (view, t) = self.field_parts(fi)?;
        let layout = self.nodes[t].text.as_ref()?;
        let shown = st.shown();
        if layout.text_len != shown.len() || self.nodes[t].props.part != Part::Text {
            return None;
        }
        let o = self.text_origin(t);
        let r = self.on_screen(view);
        if !r.contains(p) {
            return None;
        }
        st.buf.marks().iter().find(|m| {
            layout
                .selection_rects(shown.range(m.range.clone()))
                .iter()
                .any(|q| weft_base::Rect::new(o.x + q.x, o.y + q.y, q.w, q.h).contains(p))
        })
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
    /// caret's blink, the next frame of an animated picture, scroll bars about to fade. A window
    /// can sleep until then.
    pub fn frame_delay(&self) -> Option<f32> {
        if self.is_moving()
            || self.is_autoscrolling()
            || self.is_gliding()
            || self.drawings_playing()
            || self.media_busy()
        {
            return None;
        }
        [self.blink_delay(), self.picture_delay(), self.bars_hold]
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

    /// Where the caret of the field `fi` is drawn, in the window: no wide, as high as its line.
    /// `None` while the text is not laid out as it is shown.
    pub(super) fn caret_screen_rect(&self, fi: usize) -> Option<Rect> {
        let (_, t) = self.field_parts(fi)?;
        let layout = self.nodes[t].text.clone()?;
        let st = self.nodes[fi].field.as_deref()?;
        let shown = st.shown();
        let placeholder = self.nodes[t].props.part == Part::Placeholder;
        if !placeholder && layout.text_len != shown.len() {
            return None;
        }
        let offset = if placeholder {
            0
        } else {
            shown.at(st.buf.head())
        };
        let c = layout.caret_rect(offset.min(layout.text_len));
        let o = self.text_origin(t);
        Some(Rect::new(o.x + c.x, o.y + c.y, 0.0, c.h))
    }

    /// Scrolls the fields whose caret moved so that it is in view, with a margin: sideways for
    /// a field, up and down for an area. A field whose text is not laid out yet waits.
    pub(super) fn reveal_carets(&mut self) {
        for at in 0..self.stateful.len() {
            let fi = self.stateful[at];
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
                shown.at_display(c.end)
            } else if let Some(r) = st.buf.preedit_range() {
                shown.at_display(r.end)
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
