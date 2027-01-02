//! An input method in the runtime: what the system's text input protocol asks of the field that
//! has the focus, and what it does to it.
//!
//! The protocol sees one document: the text of the field with the composition (the marked text)
//! in it, counted in UTF-16 units (see `ime`). It asks where the selection and the marked text
//! are, what a range of it says, where on the screen a range is, and which character a point is
//! at; and it changes the text in two ways: it marks text (`ime_marked`), which is drawn in
//! place and is not yet the field's, and it inserts text (`ime_insert`), which is. Both name
//! the range they replace, which may be letters that were committed long ago: a method that
//! puts a tone on a letter typed before does it so. A composition that replaces committed
//! letters leaves them in the text until it is committed; one commit is one change, so one
//! `on_change`.

use std::ops::Range;

use weft_base::{Point, Rect};

use super::RuntimeCore;
use crate::field::Part;
use crate::ime::{command_key, range_from_utf16, range_to_utf16, to_utf16};
use crate::trace::Why;

impl RuntimeCore {
    /// The field the input method works in: the one that has the focus, when it can be changed
    /// and holds no secret: the system's input methods are off in a masked field.
    fn ime_field(&mut self) -> Option<usize> {
        self.ensure_layout();
        let fi = self.editable_field()?;
        let masked = self.nodes[fi].props.field.as_deref()?.masked;
        (!masked).then_some(fi)
    }

    // ---- What the input method asks ----

    /// The selection of the focused field in the document of the input method, in UTF-16
    /// units. While the input method composes it is the caret or the highlighted part it chose
    /// inside the marked text. `None` when the focus is not on a field that can be changed.
    pub fn ime_selected_range(&mut self) -> Option<Range<usize>> {
        let fi = self.ime_field()?;
        let buf = &self.nodes[fi].field.as_deref()?.buf;
        let doc = buf.display_text();
        let r = if let Some(c) = buf.preedit_cursor() {
            c
        } else if let Some(p) = buf.preedit_range() {
            p.end..p.end
        } else {
            let sel = buf.selection();
            buf.to_display(sel.start)..buf.to_display(sel.end)
        };
        Some(range_to_utf16(&doc, r))
    }

    /// The marked text, in UTF-16 units of the document; `None` when there is none.
    pub fn ime_marked_range(&mut self) -> Option<Range<usize>> {
        let fi = self.ime_field()?;
        let buf = &self.nodes[fi].field.as_deref()?.buf;
        let r = buf.preedit_range()?;
        Some(range_to_utf16(&buf.display_text(), r))
    }

    /// What `range` of the document says, and the range it was cut to.
    pub fn ime_text(&mut self, range: Range<usize>) -> Option<(String, Range<usize>)> {
        let fi = self.ime_field()?;
        let buf = &self.nodes[fi].field.as_deref()?.buf;
        let doc = buf.display_text();
        let bytes = range_from_utf16(&doc, range);
        Some((doc[bytes.clone()].to_string(), range_to_utf16(&doc, bytes)))
    }

    /// Where `range` of the document is, in the window, for the input method to put its
    /// candidates beside: the box of the part of it on its first line. An empty range is a
    /// caret.
    pub fn ime_rect(&mut self, range: Range<usize>) -> Option<Rect> {
        let fi = self.ime_field()?;
        let (_, t) = self.field_parts(fi)?;
        let buf = &self.nodes[fi].field.as_deref()?.buf;
        let layout = self.nodes[t].text.clone()?;
        let doc = buf.display_text();
        let placeholder = self.nodes[t].props.part == Part::Placeholder;
        let r = if placeholder {
            0..0
        } else {
            range_from_utf16(&doc, range)
        };
        let r = r.start.min(layout.text_len)..r.end.min(layout.text_len);
        let first = if r.is_empty() {
            layout.caret_rect(r.start)
        } else {
            layout
                .selection_rects(r.clone())
                .first()
                .copied()
                .unwrap_or_else(|| layout.caret_rect(r.start))
        };
        let o = self.text_origin(t);
        Some(Rect::new(
            o.x + first.x,
            o.y + first.y,
            first.w.max(1.0),
            first.h,
        ))
    }

    /// The index in the document, in UTF-16 units, of the character the window point `at` is
    /// nearest; `None` when no field that can be changed has the focus.
    pub fn ime_index_at(&mut self, at: Point) -> Option<usize> {
        let fi = self.ime_field()?;
        let buf = &self.nodes[fi].field.as_deref()?.buf;
        let doc = buf.display_text();
        // The document is the text as drawn: with a composition in it, and a label for a mark.
        let (_, t) = self.field_parts(fi)?;
        let byte = self.field_lines(fi).map_or(doc.len(), |lines| {
            let o = self.text_origin(t);
            lines.hit_shown(Point::new(at.x - o.x, at.y - o.y))
        });
        Some(to_utf16(&doc, byte.min(doc.len())))
    }

    /// Where the caret of the field that has the focus is, in the window, for the input method
    /// to put its candidate list beside. `None` when the focus is not on a field that can be
    /// changed: the input method is not wanted then.
    pub fn ime_cursor_rect(&mut self) -> Option<Rect> {
        self.ensure_layout();
        let fi = self.ime_field()?;
        let (_, t) = self.field_parts(fi)?;
        let st = self.nodes[fi].field.as_deref()?;
        let layout = self.nodes[t].text.clone()?;
        let offset = if self.nodes[t].props.part == Part::Placeholder {
            0
        } else if let Some(c) = st.buf.preedit_cursor() {
            c.end
        } else if let Some(r) = st.buf.preedit_range() {
            r.end
        } else {
            st.buf.to_display(st.buf.head())
        };
        let caret = layout.caret_rect(offset.min(layout.text_len));
        let o = self.text_origin(t);
        Some(Rect::new(
            o.x + caret.x,
            o.y + caret.y,
            caret.w.max(1.0),
            caret.h,
        ))
    }

    // ---- What it does ----

    /// The bytes of the text of field `fi` that a range of the document (UTF-16 units) is, as
    /// far as the text goes: the places in the composition are its edges. A composition that
    /// the range touches is part of it, so that what the input method replaces is all of what it
    /// marked.
    fn ime_region(&self, fi: usize, range: Range<usize>) -> Range<usize> {
        let buf = &self.nodes[fi].field.as_deref().expect("a field").buf;
        let doc = buf.display_text();
        let shown = range_from_utf16(&doc, range);
        let region = buf.from_display(shown.clone());
        match (buf.preedit_over(), buf.preedit_range()) {
            (Some(over), Some(marked))
                if shown.start <= marked.end && marked.start <= shown.end =>
            {
                region.start.min(over.start)..region.end.max(over.end)
            }
            _ => region,
        }
    }

    /// The input method marks `text` as the composition: it is drawn, underlined, in the place
    /// of `replace` (UTF-16 units of the document), or of the marked text it already has, or of
    /// the selection; the text of the field does not have it and `on_change` does not run.
    /// `selected` (UTF-16 units of `text`) is the input method's own caret or highlighted
    /// part. An empty `text` ends the composition. False when the focus is not on a field that
    /// can be changed.
    pub fn ime_marked(
        &mut self,
        text: &str,
        selected: Range<usize>,
        replace: Option<Range<usize>>,
    ) -> bool {
        self.ime_marked_with_clauses(text, selected, replace, &[])
    }

    /// Like [`RuntimeCore::ime_marked`], attaching explicit composition clauses (UTF-8 byte ranges
    /// inside `text`) parsed from the platform attributed string (for example macOS multi-clause
    /// Japanese/Chinese conversion). When `clauses` is empty, behaves identically to `ime_marked`.
    pub fn ime_marked_with_clauses(
        &mut self,
        text: &str,
        selected: Range<usize>,
        replace: Option<Range<usize>>,
        clauses: &[weft_platform::PreeditClause],
    ) -> bool {
        self.note(Why::Input);
        let Some(fi) = self.ime_field() else {
            return false;
        };
        let cursor = range_from_utf16(text, selected);
        let region = replace.map(|r| self.ime_region(fi, r));
        let edit_clauses: Vec<weft_edit::PreeditClause> = clauses
            .iter()
            .map(|c| weft_edit::PreeditClause {
                range: c.range.clone(),
                selected: c.selected,
            })
            .collect();
        self.mark(fi, text, Some(cursor), region, &edit_clauses);
        self.settle_focus();
        true
    }

    /// The input method is composing `text`, with `cursor` (a byte range in it) as its own
    /// caret or highlighted part. The composition is drawn, underlined, in the field that has
    /// the focus, in the place of the selection; the text of the field does not have it and
    /// `on_change` does not run. An empty `text` ends the composition. False when the focus is
    /// not on a field that can be changed.
    pub fn ime_preedit(&mut self, text: &str, cursor: Option<Range<usize>>) -> bool {
        self.note(Why::Input);
        let Some(fi) = self.ime_field() else {
            return false;
        };
        self.mark(fi, text, cursor, None, &[]);
        self.settle_focus();
        true
    }

    /// Puts `text` as the composition of field `fi` over `region` (bytes of its text; by
    /// default what the composition is over, or the selection).
    fn mark(
        &mut self,
        fi: usize,
        text: &str,
        cursor: Option<Range<usize>>,
        region: Option<Range<usize>>,
        clauses: &[weft_edit::PreeditClause],
    ) {
        let st = self.nodes[fi].field.as_deref_mut().expect("a field");
        let was = st.buf.is_composing();
        let over = region
            .or_else(|| st.buf.preedit_over())
            .unwrap_or_else(|| st.buf.selection());
        st.buf
            .set_preedit_over_with_clauses(over, text, cursor, clauses);
        if was || st.buf.is_composing() {
            st.wake();
            self.settle_stale = true;
            self.state_changed();
        }
    }

    /// The input method puts `text` in the text: in the place of `replace` (UTF-16 units of the
    /// document), or, with none, of the composition, or of the selection. It is one change: the
    /// composition ends, the letters it replaced are replaced, and the app is told once. False
    /// when the focus is not on a field that can be changed.
    pub fn ime_insert(&mut self, text: &str, replace: Option<Range<usize>>) -> bool {
        self.note(Why::Input);
        let Some(fi) = self.ime_field() else {
            return false;
        };
        let region = match replace {
            Some(r) => Some(self.ime_region(fi, r)),
            None => self.nodes[fi]
                .field
                .as_deref()
                .and_then(|f| f.buf.preedit_over()),
        };
        let was = self.cancel_composition(fi);
        match region {
            Some(r) => self.edit_field(fi, |b, _, now| b.replace_range(r, text, now)),
            None if !text.is_empty() => self.edit_field(fi, |b, _, now| b.insert(text, now)),
            None => {}
        }
        if was {
            self.settle_stale = true;
            self.state_changed();
        }
        self.settle_focus();
        true
    }

    /// The input method is done: `text` is put in the place of the selection (or of the
    /// composition), as one change. False when the focus is not on a field that can be changed.
    pub fn ime_commit(&mut self, text: &str) -> bool {
        self.ime_insert(text, None)
    }

    /// The input method takes the marking away and leaves the marked text as it is: it becomes
    /// the field's, as one change. False when nothing was marked.
    pub fn ime_unmark(&mut self) -> bool {
        self.note(Why::Input);
        let Some(fi) = self.ime_field() else {
            return false;
        };
        let Some(buf) = self.nodes[fi].field.as_deref().map(|f| &f.buf) else {
            return false;
        };
        let (Some(over), Some(text)) = (buf.preedit_over(), buf.preedit_text().map(str::to_string))
        else {
            return false;
        };
        self.cancel_composition(fi);
        self.edit_field(fi, |b, _, now| b.replace_range(over, &text, now));
        self.settle_focus();
        true
    }

    /// The input method gave up: the composition goes and the text is as it was.
    pub fn ime_cancel(&mut self) -> bool {
        self.note(Why::Input);
        self.ensure_layout();
        let Some(fi) = self.focused_field() else {
            return false;
        };
        let was = self.cancel_composition(fi);
        self.settle_focus();
        was
    }

    /// The input method sends a command for a key it did not take as text (`deleteBackward:`,
    /// `moveLeft:`, `insertNewline:`): the field does what the key it stands for does. A
    /// command while composing changes nothing, like any key then. False for a command that is
    /// not known, or when no field that can be changed has the focus: the key itself is for the
    /// window then.
    pub fn ime_command(&mut self, selector: &str) -> bool {
        self.ime_command_with(selector, false)
    }

    /// `ime_command` for a key the system types again because it is held, when `repeat` is true.
    pub fn ime_command_with(&mut self, selector: &str, repeat: bool) -> bool {
        self.note(Why::Input);
        let Some(mut ev) = command_key(selector) else {
            return false;
        };
        ev.repeat = repeat;
        if self.ime_field().is_none() {
            return false;
        }
        self.dispatch_key(&ev);
        true
    }
}
