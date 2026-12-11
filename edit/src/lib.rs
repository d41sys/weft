//! weft-edit: the model behind a text field. Text, caret and
//! selection, grapheme- and word-aware movement, undo/redo, IME preedit.
//! No drawing; the caller draws it with a `weft-text` layout. Nothing here reads a clock:
//! typing is grouped for undo by the `now` (seconds, from any steady clock) the caller
//! passes to `insert`.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::collections::VecDeque;
use std::ops::Range;

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// Where the caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    /// One grapheme backward in logical order.
    Left,
    /// One grapheme forward in logical order.
    Right,
    /// One word backward in logical order.
    WordLeft,
    /// One word forward in logical order.
    WordRight,
    /// Start of the current visual line (or paragraph without `LineNav`).
    LineStart,
    /// End of the current visual line (or paragraph without `LineNav`).
    LineEnd,
    /// One line up, preserving the goal column or x position.
    Up,
    /// One line down, preserving the goal column or x position.
    Down,
    /// Start of the document.
    DocStart,
    /// End of the document.
    DocEnd,
    /// One page up.
    PageUp,
    /// One page down.
    PageDown,
    /// One place to the left on the screen: in a right-to-left run that is the next
    /// grapheme. Needs `LineNav::visual_step`; without a `nav` it is `Left`.
    VisualLeft,
    /// One place to the right on the screen: in a right-to-left run that is the previous
    /// grapheme. Needs `LineNav::visual_step`; without a `nav` it is `Right`.
    VisualRight,
    /// The word to the left on the screen, as the paragraph the caret is in reads:
    /// in a right-to-left paragraph the left word is the next one.
    VisualWordLeft,
    /// The word to the right on the screen, as the paragraph the caret is in reads:
    /// in a right-to-left paragraph the right word is the previous one.
    VisualWordRight,
    /// The left end of the line on the screen: the end of a line in a right-to-left paragraph.
    LineLeft,
    /// The right end of the line on the screen: the start of a line in a right-to-left paragraph.
    LineRight,
}

/// What a delete removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// A single grapheme cluster.
    Grapheme,
    /// A word boundary step.
    Word,
    /// To the start (backward) or end (forward) of the visual line.
    Line,
}

/// Visual line navigation, supplied by whoever laid out the text.
pub trait LineNav {
    /// Total number of visual lines.
    fn line_count(&self) -> usize;
    /// Line holding byte `offset`.
    fn line_of(&self, offset: usize) -> usize;
    /// (start, end) byte range of `line`, end excluding the newline.
    fn line_range(&self, line: usize) -> (usize, usize);
    /// Horizontal position of the caret at `offset`.
    fn x_of(&self, offset: usize) -> f32;
    /// Byte offset on `line` nearest `x`.
    fn offset_at(&self, line: usize, x: f32) -> usize;
    /// Lines per page for PageUp/PageDown.
    fn page_lines(&self) -> usize;
    /// The place the caret goes to one step to the left (`right` false) or right of `offset`
    /// on the screen, going on to the next line at the end of one; `None` at the ends of the
    /// text. Offsets are byte offsets in `text()`.
    fn visual_step(&self, _offset: usize, _right: bool) -> Option<usize> {
        None
    }
    /// Whether the paragraph holding byte `offset` is set right to left.
    fn rtl_at(&self, _offset: usize) -> bool {
        false
    }
}

/// A stretch of the text that is one unit: a mention, an attached file, a link. The caret
/// goes over it and not into it, a delete takes all of it, a selection that touches it holds
/// all of it, and a copy gives its `payload`. Its `range` is bytes of `EditBuffer::text()`; the
/// buffer keeps it in place as text is typed before it and after it, and it is gone when an
/// edit replaces part of it. The marks of a buffer do not overlap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// Byte range in `EditBuffer::text()` covered by this mark.
    pub range: Range<usize>,
    /// What the app calls it (`"mention"`, `"file"`); the buffer does not look at it.
    pub kind: String,
    /// What a copy gives for it: an identifier, a path, an address. The bytes of the mark
    /// themselves when it is empty.
    pub payload: String,
    /// What is drawn in place of the bytes of the mark, when they are to be hidden: the model
    /// holds `<@U12>` and the person sees `@Ada`. `None` draws the bytes.
    pub shown: Option<String>,
    /// What assistive tools call it, when that is not what is drawn (`Ada Lovelace` for the
    /// `@Ada` that is drawn); what is drawn when `None`.
    pub name: Option<String>,
}

impl Mark {
    /// The kind of a link: pressing it opens its payload, the address.
    pub const LINK: &'static str = "link";
    /// The kind of an inline pill/chip (mention, file attachment, or structured token).
    pub const PILL: &'static str = "pill";

    /// Creates a mark covering `range` with the given `kind` and copy `payload`.
    pub fn new(range: Range<usize>, kind: impl Into<String>, payload: impl Into<String>) -> Mark {
        Mark {
            range,
            kind: kind.into(),
            payload: payload.into(),
            shown: None,
            name: None,
        }
    }

    /// A link to `url` over `range`.
    pub fn link(range: Range<usize>, url: impl Into<String>) -> Mark {
        Mark::new(range, Mark::LINK, url)
    }

    /// An atomic inline pill covering `range` that displays `label` and copies as `payload`.
    pub fn pill(range: Range<usize>, label: impl Into<String>, payload: impl Into<String>) -> Mark {
        let label = label.into();
        Mark::new(range, Mark::PILL, payload)
            .concealing(label.clone())
            .named(label)
    }

    /// Returns `true` if this mark is a link (`kind == Mark::LINK`).
    pub fn is_link(&self) -> bool {
        self.kind == Mark::LINK
    }

    /// Returns `true` if this mark is an atomic pill (`kind == Mark::PILL`).
    pub fn is_pill(&self) -> bool {
        self.kind == Mark::PILL
    }

    /// What assistive tools say for the mark.
    pub fn named(mut self, name: impl Into<String>) -> Mark {
        self.name = Some(name.into());
        self
    }

    /// Draws `label` in the place of the bytes of the mark.
    pub fn concealing(mut self, label: impl Into<String>) -> Mark {
        self.shown = Some(label.into());
        self
    }
}

/// The grapheme boundary at or before `offset` in `text` (clamped to it).
pub fn grapheme_start(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let mut cursor = GraphemeCursor::new(offset, text.len(), true);
    if cursor.is_boundary(text, 0).unwrap_or(true) {
        offset
    } else {
        cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0)
    }
}

/// The grapheme boundary after `offset` in `text`; the end of the text from its last one.
pub fn grapheme_after(text: &str, offset: usize) -> usize {
    let offset = grapheme_start(text, offset);
    GraphemeCursor::new(offset, text.len(), true)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(text.len())
}

/// The grapheme boundary before `offset` in `text`; 0 from the first one.
pub fn grapheme_before(text: &str, offset: usize) -> usize {
    let offset = grapheme_start(text, offset);
    GraphemeCursor::new(offset, text.len(), true)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(0)
}

/// Undo entries kept before the oldest is dropped.
const MAX_UNDO: usize = 1000;
/// Typing pauses longer than this many seconds start a new undo group.
const TYPING_GROUP_WINDOW: f64 = 1.0;
/// Paragraphs per PageUp/PageDown when there is no `LineNav`.
const PARAGRAPHS_PER_PAGE: usize = 10;

/// A caret or selection range inside an [`EditBuffer`] (byte offsets on grapheme boundaries).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    /// Stationary end of the selection (equals `head` for a collapsed caret).
    pub anchor: usize,
    /// Moving caret end of the selection.
    pub head: usize,
}

impl Cursor {
    /// Creates a collapsed caret at `offset`.
    pub fn caret(offset: usize) -> Cursor {
        Cursor {
            anchor: offset,
            head: offset,
        }
    }

    /// Creates a selection cursor from `anchor` to `head`.
    pub fn selection_range(anchor: usize, head: usize) -> Cursor {
        Cursor { anchor, head }
    }

    /// Ordered byte range (`start <= end`); empty when collapsed.
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// Returns `true` when `anchor == head`.
    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

/// One undoable text change: `removed` was replaced by `inserted` at `pos`.
#[derive(Clone, Debug)]
struct Edit {
    pos: usize,
    removed: String,
    inserted: String,
    /// (anchor, head) before and after the change.
    before: (usize, usize),
    after: (usize, usize),
    /// Secondary cursors before and after the change (empty for single-caret edits).
    extra_before: Vec<Cursor>,
    extra_after: Vec<Cursor>,
    /// The marks before and after the change.
    marks_before: Vec<Mark>,
    marks_after: Vec<Mark>,
}

/// One clause (segment) inside an active IME preedit, with its byte range inside the preedit
/// (or inside `display_text()` when returned from [`EditBuffer::preedit_clauses`]) and whether
/// it is the currently selected/active clause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreeditClause {
    /// Byte range on valid UTF-8 character boundaries.
    pub range: Range<usize>,
    /// True when this clause is the active conversion clause (drawn with a thicker underline).
    pub selected: bool,
}

#[derive(Clone, Debug)]
struct Preedit {
    text: String,
    cursor: Option<Range<usize>>,
    /// Clauses inside `text` (byte ranges relative to `text`); empty for single-clause preedits.
    clauses: Vec<PreeditClause>,
    /// The bytes of `text()` the composition stands in for: the selection when it began, or
    /// what the input method asked to replace.
    over: Range<usize>,
}

/// Editable text. All offsets are byte offsets on grapheme boundaries.
#[derive(Clone, Debug)]
pub struct EditBuffer {
    text: String,
    anchor: usize,
    head: usize,
    /// Additional cursors beyond the primary `(anchor, head)` for multi-caret editing.
    extra_cursors: Vec<Cursor>,
    multiline: bool,
    max_len: Option<usize>,
    preedit: Option<Preedit>,
    undo: VecDeque<Edit>,
    redo: Vec<Edit>,
    /// The newest undo entry may absorb the next typed text.
    typing_open: bool,
    /// When the last text change was made, in the caller's seconds.
    last_edit: f64,
    /// Horizontal position kept across consecutive Up/Down (with a `LineNav`).
    goal_x: Option<f32>,
    /// Column in graphemes kept across consecutive Up/Down (without one).
    goal_col: Option<usize>,
    revision: u64,
    secure: bool,
    /// True once this buffer has ever been marked secure, ensuring drop always zeroizes it even
    /// if the field was toggled visible ("show password") before unmounting.
    ever_secure: bool,
    /// Sorted by place, none overlapping, none empty.
    marks: Vec<Mark>,
}

impl Drop for EditBuffer {
    fn drop(&mut self) {
        if self.secure || self.ever_secure {
            self.wipe();
        }
    }
}

/// Overwrites all the room `text` has with zeros, in a way the compiler may not drop, and empties it.
fn wipe(text: &mut String) {
    use zeroize::Zeroize;
    let cap = text.capacity();
    text.clear();
    // Fill the entire owned capacity with NUL bytes without reallocating so spare capacity
    // left over from earlier edits is also overwritten before `zeroize()` volatile-clears it.
    while text.len() < cap {
        text.push('\0');
    }
    text.zeroize();
}

fn take_graphemes(s: &str, max: usize) -> (&str, usize) {
    let mut end = 0;
    let mut count = 0;
    for g in s.graphemes(true) {
        if count == max {
            return (&s[..end], count);
        }
        end += g.len();
        count += 1;
    }
    (s, count)
}

impl EditBuffer {
    /// Overwrites the text, what undo and redo hold of it and a composition with zeros. A secure
    /// buffer does it when it is dropped, so a password does not outlive its field in memory it
    /// owns; anyone else may call it.
    pub fn wipe(&mut self) {
        wipe(&mut self.text);
        for edit in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            wipe(&mut edit.removed);
            wipe(&mut edit.inserted);
        }
        self.undo.clear();
        self.redo.clear();
        if let Some(preedit) = &mut self.preedit {
            wipe(&mut preedit.text);
        }
        for mark in &mut self.marks {
            wipe(&mut mark.kind);
            wipe(&mut mark.payload);
            if let Some(shown) = &mut mark.shown {
                wipe(shown);
            }
            if let Some(name) = &mut mark.name {
                wipe(name);
            }
        }
        self.marks.clear();
        self.preedit = None;
        self.anchor = 0;
        self.head = 0;
        self.extra_cursors.clear();
        self.revision += 1;
    }

    /// `multiline: false` turns inserted newlines into spaces.
    pub fn new(text: &str, multiline: bool) -> EditBuffer {
        let mut buf = EditBuffer {
            text: String::new(),
            anchor: 0,
            head: 0,
            extra_cursors: Vec::new(),
            multiline,
            max_len: None,
            preedit: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            typing_open: false,
            last_edit: 0.0,
            goal_x: None,
            goal_col: None,
            revision: 0,
            secure: false,
            ever_secure: false,
            marks: Vec::new(),
        };
        buf.set_text(text);
        buf
    }

    /// Current text content of the buffer.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns `true` if newlines are preserved rather than replaced with spaces.
    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    /// A secure buffer (a password) has no word boundaries for the caret and the pointer, and
    /// copies nothing: `copy` and `cut` return `None` and leave the text alone.
    pub fn set_secure(&mut self, on: bool) {
        self.secure = on;
        if on {
            self.ever_secure = true;
            for mark in &mut self.marks {
                wipe(&mut mark.kind);
                wipe(&mut mark.payload);
                if let Some(shown) = &mut mark.shown {
                    wipe(shown);
                }
                if let Some(name) = &mut mark.name {
                    wipe(name);
                }
            }
            self.marks.clear();
        }
    }

    /// Returns `true` if the buffer is in secure (password) mode.
    pub fn is_secure(&self) -> bool {
        self.secure
    }

    /// Replaces everything (not undoable); the caret goes to the end.
    pub fn set_text(&mut self, text: &str) {
        self.text = self.sanitize(text).into_owned();
        self.marks.clear();
        self.anchor = self.text.len();
        self.head = self.text.len();
        self.extra_cursors.clear();
        self.preedit = None;
        self.undo.clear();
        self.redo.clear();
        self.typing_open = false;
        self.reset_goal();
        self.revision += 1;
    }

    /// Graphemes allowed in total (typing and paste are cut to fit); `None` = unlimited.
    pub fn set_max_len(&mut self, max: Option<usize>) {
        self.max_len = max;
    }

    /// Ordered selection (start <= end); empty = caret.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// The stationary end of the selection.
    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// The caret end of the selection.
    pub fn head(&self) -> usize {
        self.head
    }

    /// Returns `true` when more than one caret/selection is active.
    pub fn has_multi_caret(&self) -> bool {
        !self.extra_cursors.is_empty()
    }

    /// All active cursors (primary plus any secondary carets), sorted by start byte offset.
    pub fn cursors(&self) -> Vec<Cursor> {
        let mut all = Vec::with_capacity(1 + self.extra_cursors.len());
        all.push(Cursor {
            anchor: self.anchor,
            head: self.head,
        });
        all.extend_from_slice(&self.extra_cursors);
        all.sort_by_key(|c| (c.range().start, c.range().end));
        all
    }

    /// Adds an additional collapsed caret at `offset` (snapped to grapheme/mark boundaries).
    /// Overlapping or duplicate cursors are merged cleanly.
    pub fn add_caret(&mut self, offset: usize) {
        let at = self.snap(offset);
        self.add_selection(at, at);
    }

    /// Adds an additional selection cursor from `anchor` to `head`, merging any overlap.
    pub fn add_selection(&mut self, anchor: usize, head: usize) {
        let (anchor, head) = self.snap_pair(anchor, head);
        self.extra_cursors.push(Cursor { anchor, head });
        self.normalize_cursors();
        self.typing_open = false;
    }

    /// Collapses multi-caret mode back to the primary caret/selection.
    pub fn clear_extra_carets(&mut self) {
        self.extra_cursors.clear();
    }

    /// Selects the word under the primary caret if nothing is selected; otherwise finds the next
    /// occurrence of the primary selection (wrapping around) and adds it as an extra cursor.
    /// Returns `true` when a new selection or cursor was added.
    pub fn add_next_occurrence(&mut self) -> bool {
        if self.secure {
            return false;
        }
        let sel = self.selection();
        if sel.is_empty() {
            let r = self.word_range_at(self.head);
            if r.is_empty() {
                return false;
            }
            self.place(r.start, r.end);
            return true;
        }
        let needle = self.text[sel.clone()].to_string();
        if needle.is_empty() {
            return false;
        }
        let existing = self.cursors();
        let last_end = existing.last().map_or(sel.end, |c| c.range().end);
        let occupied = |cand: &Range<usize>| {
            existing.iter().any(|c| {
                let r = c.range();
                r.start < cand.end && cand.start < r.end
            })
        };
        let search = |from: usize, to: usize| -> Option<Range<usize>> {
            let mut pos = from;
            while pos + needle.len() <= to {
                if let Some(rel) = self.text[pos..to].find(&needle) {
                    let start = pos + rel;
                    let end = start + needle.len();
                    let cand = start..end;
                    if !occupied(&cand) {
                        return Some(cand);
                    }
                    pos = start + needle.len().max(1);
                } else {
                    break;
                }
            }
            None
        };
        let found = search(last_end, self.text.len()).or_else(|| search(0, last_end));
        if let Some(r) = found {
            self.add_selection(r.start, r.end);
            true
        } else {
            false
        }
    }

    /// Inserts an atomic inline pill displaying `label` (copied as `payload`) at the caret,
    /// replacing any active selection, in one undoable step.
    pub fn insert_pill(&mut self, label: impl Into<String>, payload: impl Into<String>, now: f64) {
        if self.secure {
            return;
        }
        let label = label.into();
        let payload = payload.into();
        self.clear_extra_carets();
        let sel = self.selection();
        let start = sel.start;
        // Object replacement character keeps a single atomic grapheme slot in `text()`.
        const SENTINEL: &str = "\u{FFFC}";
        self.replace(sel, SENTINEL, false, now);
        let pill = Mark::pill(start..start + SENTINEL.len(), label, payload);
        self.marks.push(pill);
        self.marks.sort_by_key(|m| m.range.start);
        if let Some(last) = self.undo.back_mut() {
            last.marks_after.clone_from(&self.marks);
        }
    }

    /// Iterates over all inline pill marks currently in the buffer.
    pub fn pills(&self) -> impl Iterator<Item = &Mark> {
        self.marks.iter().filter(|m| m.is_pill())
    }

    /// Sets the selection anchor and head, snapping to grapheme and mark boundaries.
    pub fn set_selection(&mut self, anchor: usize, head: usize) {
        self.extra_cursors.clear();
        let (anchor, head) = self.snap_pair(anchor, head);
        self.place(anchor, head);
    }

    fn snap_pair(&self, anchor: usize, head: usize) -> (usize, usize) {
        let (anchor, head) = (self.snap_grapheme(anchor), self.snap_grapheme(head));
        if self.marks.is_empty() {
            (anchor, head)
        } else if anchor < head {
            (self.floor_mark(anchor), self.ceil_mark(head))
        } else if anchor > head {
            (self.ceil_mark(anchor), self.floor_mark(head))
        } else {
            let at = self.nearest_mark(anchor);
            (at, at)
        }
    }

    fn normalize_cursors(&mut self) {
        if self.extra_cursors.is_empty() {
            return;
        }
        let primary_range = self.selection();
        let mut all = Vec::with_capacity(1 + self.extra_cursors.len());
        all.push((
            Cursor {
                anchor: self.anchor,
                head: self.head,
            },
            true,
        ));
        for &c in &self.extra_cursors {
            all.push((c, false));
        }
        all.sort_by_key(|(c, _)| (c.range().start, c.range().end));
        let mut merged: Vec<(Cursor, bool)> = Vec::with_capacity(all.len());
        for (cur, is_primary) in all {
            if let Some((prev, prev_primary)) = merged.last_mut() {
                let pr = prev.range();
                let cr = cur.range();
                let overlaps = if pr.is_empty() && cr.is_empty() {
                    pr.start == cr.start
                } else {
                    cr.start < pr.end || (cr.is_empty() && cr.start <= pr.end)
                };
                if overlaps {
                    let start = pr.start.min(cr.start);
                    let end = pr.end.max(cr.end);
                    let forward = prev.head >= prev.anchor;
                    *prev = if forward {
                        Cursor {
                            anchor: start,
                            head: end,
                        }
                    } else {
                        Cursor {
                            anchor: end,
                            head: start,
                        }
                    };
                    *prev_primary |= is_primary;
                    continue;
                }
            }
            merged.push((cur, is_primary));
        }
        self.extra_cursors.clear();
        let mut found_primary = false;
        for (c, is_primary) in merged {
            if is_primary && !found_primary {
                self.anchor = c.anchor;
                self.head = c.head;
                found_primary = true;
            } else {
                self.extra_cursors.push(c);
            }
        }
        if !found_primary {
            self.anchor = primary_range.start;
            self.head = primary_range.end;
        }
    }

    /// Selects the entire text.
    pub fn select_all(&mut self) {
        self.extra_cursors.clear();
        self.place(0, self.text.len());
    }

    /// The word (or run of spaces/punctuation) around `offset`; what a double-click selects. A
    /// secure buffer has no words: it is all one.
    pub fn word_range_at(&self, offset: usize) -> Range<usize> {
        if self.secure {
            return 0..self.text.len();
        }
        let offset = self.snap(offset);
        if let Some(m) = self.marks.iter().find(|m| m.range.contains(&offset)) {
            return m.range.clone();
        }
        let mut found = 0..0;
        for (start, seg) in self.text.split_word_bound_indices() {
            found = start..start + seg.len();
            if offset < start + seg.len() {
                break;
            }
        }
        self.cover(found)
    }

    /// The paragraph around `offset`, without its newline; what a triple-click selects.
    pub fn paragraph_range_at(&self, offset: usize) -> Range<usize> {
        let offset = self.snap(offset);
        let (start, end) = self.paragraph(offset);
        start..end
    }

    /// Double-click: selects the word around `offset`.
    pub fn select_word_at(&mut self, offset: usize) {
        let r = self.word_range_at(offset);
        self.place(r.start, r.end);
    }

    /// Triple-click: selects the paragraph around `offset`.
    pub fn select_paragraph_at(&mut self, offset: usize) {
        let r = self.paragraph_range_at(offset);
        self.place(r.start, r.end);
    }

    /// The selection as indices of graphemes (start <= end), for readers that do not count bytes.
    pub fn selection_graphemes(&self) -> Range<usize> {
        let sel = self.selection();
        self.grapheme_index(sel.start)..self.grapheme_index(sel.end)
    }

    /// The grapheme index of the byte offset `offset`.
    pub fn grapheme_index(&self, offset: usize) -> usize {
        let offset = self.snap(offset);
        self.text[..offset].graphemes(true).count()
    }

    /// Takes `text` as the new content when the owner of the text sets one that differs from
    /// what is held (a controlled field). The caret and the selection stay where they were
    /// relative to what did not change, and the history stays when the change lies inside what
    /// the last edit inserted (a field that upper-cases what is typed); any other change makes
    /// the history meaningless and clears it. Any composition is dropped. True when the text
    /// changed.
    pub fn adopt(&mut self, text: &str) -> bool {
        let new = self.sanitize(text).into_owned();
        if new == self.text {
            return false;
        }
        let old = std::mem::take(&mut self.text);
        let mut prefix = old
            .bytes()
            .zip(new.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !(old.is_char_boundary(prefix) && new.is_char_boundary(prefix)) {
            prefix -= 1;
        }
        let room = old.len().min(new.len()) - prefix;
        let mut suffix = old
            .bytes()
            .rev()
            .zip(new.bytes().rev())
            .take(room)
            .take_while(|(a, b)| a == b)
            .count();
        while !(old.is_char_boundary(old.len() - suffix)
            && new.is_char_boundary(new.len() - suffix))
        {
            suffix -= 1;
        }
        let (old_end, new_end) = (old.len() - suffix, new.len() - suffix);
        let map = |x: usize| {
            if x <= prefix {
                x
            } else if x >= old_end {
                x - old_end + new_end
            } else {
                new_end
            }
        };
        let (anchor, head) = (map(self.anchor), map(self.head));
        let mapped_extras: Vec<(usize, usize)> = self
            .extra_cursors
            .iter()
            .map(|c| (map(c.anchor), map(c.head)))
            .collect();
        let delta = new_end as isize - old_end as isize;
        self.marks.retain_mut(|m| {
            if m.range.end <= prefix {
                true
            } else if m.range.start >= old_end {
                m.range = m.range.start.saturating_add_signed(delta)
                    ..m.range.end.saturating_add_signed(delta);
                true
            } else {
                false
            }
        });
        let inside_last = self
            .undo
            .back()
            .is_some_and(|e| e.pos <= prefix && old_end <= e.pos + e.inserted.len());
        self.text = new;
        self.preedit = None;
        let (anchor, head) = self.snap_pair(anchor, head);
        self.anchor = anchor;
        self.head = head;
        self.extra_cursors = mapped_extras
            .into_iter()
            .map(|(a, h)| {
                let (anchor, head) = self.snap_pair(a, h);
                Cursor { anchor, head }
            })
            .collect();
        self.normalize_cursors();
        if inside_last {
            if let Some(e) = self.undo.back_mut() {
                let from = prefix - e.pos;
                let to = old_end - e.pos;
                e.inserted
                    .replace_range(from..to, &self.text[prefix..new_end]);
                e.after = (self.anchor, self.head);
                e.extra_after.clone_from(&self.extra_cursors);
                e.marks_after.clone_from(&self.marks);
            }
            if self
                .undo
                .back()
                .is_some_and(|e| e.inserted.is_empty() && e.removed.is_empty())
            {
                self.undo.pop_back();
            }
        } else {
            self.undo.clear();
        }
        self.redo.clear();
        self.reset_goal();
        self.revision += 1;
        true
    }

    // ---- Marks ----

    /// The marks, by place.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// The mark that has the byte `offset` in it (its first byte up to its last).
    pub fn mark_at(&self, offset: usize) -> Option<&Mark> {
        self.marks.iter().find(|m| m.range.contains(&offset))
    }

    /// Takes `marks` as the marks of the text: a controlled field is told by its owner which
    /// they are. A mark that is empty, outside the text or over another is dropped, and the
    /// ends of the others are moved to grapheme boundaries. Not an edit: the history is kept,
    /// and so is what it holds. True when they are not the marks held.
    pub fn set_marks(&mut self, marks: &[Mark]) -> bool {
        if self.secure {
            return false;
        }
        let mut fresh: Vec<Mark> = Vec::with_capacity(marks.len());
        let mut sorted: Vec<&Mark> = marks.iter().collect();
        sorted.sort_by_key(|m| (m.range.start, m.range.end));
        let mut floor = 0;
        for m in sorted {
            let start = self.snap_grapheme(m.range.start);
            let end = if m.range.end >= self.text.len() {
                self.text.len()
            } else {
                self.snap_grapheme(m.range.end)
            };
            if start < floor || end <= start {
                continue;
            }
            floor = end;
            fresh.push(Mark {
                range: start..end,
                ..m.clone()
            });
        }
        if fresh == self.marks {
            return false;
        }
        self.marks = fresh;
        let (anchor, head) = (self.anchor, self.head);
        self.set_selection(anchor, head);
        self.revision += 1;
        true
    }

    /// Puts `text` in the place of the selection as one unit: `mark` says what it is (its
    /// `range` is ignored). One change for undo, and the caret goes after it. Nothing is done
    /// (false) when the length limit would cut `text`, since a unit cannot be cut.
    pub fn insert_mark(&mut self, text: &str, mark: Mark, now: f64) -> bool {
        if text.is_empty() || self.secure || text.contains(['\r', '\n']) {
            return false;
        }
        let range = self.fit_marks(self.selection());
        if self.fit(text, &range).len() != text.len() {
            return false;
        }
        self.replace(range.clone(), text, false, now);
        let at = range.start..range.start + text.len();
        let pos = self.marks.partition_point(|m| m.range.start < at.start);
        self.marks.insert(pos, Mark { range: at, ..mark });
        if let Some(e) = self.undo.back_mut() {
            e.marks_after.clone_from(&self.marks);
        }
        true
    }

    /// The text of `range` as a copy gives it: a mark inside it as its payload (or its bytes
    /// when it has none), what is outside as it is.
    pub fn text_for_copy(&self, range: Range<usize>) -> String {
        let range = self.clamp_range(range);
        let mut out = String::new();
        let mut at = range.start;
        for m in self.marks.iter().filter(|m| m.range.end > range.start) {
            if m.range.start >= range.end {
                break;
            }
            let (a, b) = (m.range.start.max(range.start), m.range.end.min(range.end));
            out.push_str(&self.text[at..a]);
            if m.range.start >= range.start && m.range.end <= range.end && !m.payload.is_empty() {
                out.push_str(&m.payload);
            } else {
                out.push_str(&self.text[a..b]);
            }
            at = b;
        }
        out.push_str(&self.text[at..range.end]);
        out
    }

    /// `range` widened to take in the whole of each mark it touches inside.
    fn cover(&self, range: Range<usize>) -> Range<usize> {
        if self.marks.is_empty() {
            return range;
        }
        self.floor_mark(range.start)..self.ceil_mark(range.end)
    }

    /// As `cover`, but a range with nothing in it goes to the nearer end of the mark it is in:
    /// text typed there lands beside the mark, not in it.
    fn fit_marks(&self, range: Range<usize>) -> Range<usize> {
        if self.marks.is_empty() {
            range
        } else if range.is_empty() {
            let at = self.nearest_mark(range.start);
            at..at
        } else {
            self.cover(range)
        }
    }

    /// `offset`, or the start of the mark it is inside.
    fn floor_mark(&self, offset: usize) -> usize {
        match self
            .marks
            .iter()
            .find(|m| m.range.start < offset && offset < m.range.end)
        {
            Some(m) => m.range.start,
            None => offset,
        }
    }

    /// `offset`, or the end of the mark it is inside.
    fn ceil_mark(&self, offset: usize) -> usize {
        match self
            .marks
            .iter()
            .find(|m| m.range.start < offset && offset < m.range.end)
        {
            Some(m) => m.range.end,
            None => offset,
        }
    }

    /// `offset`, or the nearer end of the mark it is inside (the start when level).
    fn nearest_mark(&self, offset: usize) -> usize {
        match self
            .marks
            .iter()
            .find(|m| m.range.start < offset && offset < m.range.end)
        {
            Some(m) if offset - m.range.start <= m.range.end - offset => m.range.start,
            Some(m) => m.range.end,
            None => offset,
        }
    }

    /// Moves the head; `extend` keeps the anchor (Shift). Without `extend`,
    /// Left/Right on a selection collapse it to that side. `nav` is needed
    /// for Up/Down/LineStart/LineEnd/Page*; without it they act on paragraphs.
    /// Offsets given to `nav` and returned by it are byte offsets in `text()`.
    pub fn move_caret(&mut self, motion: Motion, extend: bool, nav: Option<&dyn LineNav>) {
        if !self.extra_cursors.is_empty() {
            let saved_primary = (self.anchor, self.head);
            let extras = std::mem::take(&mut self.extra_cursors);
            self.move_single_caret(motion, extend, nav);
            let moved_primary = (self.anchor, self.head);
            let mut moved_extras = Vec::with_capacity(extras.len());
            for c in extras {
                self.anchor = c.anchor;
                self.head = c.head;
                self.reset_goal();
                self.move_single_caret(motion, extend, nav);
                moved_extras.push(Cursor {
                    anchor: self.anchor,
                    head: self.head,
                });
            }
            self.anchor = moved_primary.0;
            self.head = moved_primary.1;
            self.extra_cursors = moved_extras;
            self.normalize_cursors();
            if (self.anchor, self.head) != saved_primary {
                self.typing_open = false;
            }
            return;
        }
        self.move_single_caret(motion, extend, nav);
    }

    fn move_single_caret(&mut self, motion: Motion, extend: bool, nav: Option<&dyn LineNav>) {
        let nav = nav.filter(|n| n.line_count() > 0);
        let sel = self.selection();
        let head = self.head;
        let target = match motion {
            Motion::Left if !extend && !sel.is_empty() => sel.start,
            Motion::Right if !extend && !sel.is_empty() => sel.end,
            Motion::Left => self.prev_grapheme(head),
            Motion::Right => self.next_grapheme(head),
            Motion::VisualLeft | Motion::VisualRight => {
                let right = motion == Motion::VisualRight;
                match nav {
                    // A selection collapses to the end of it that is on that side.
                    Some(n) if !extend && !sel.is_empty() => {
                        let (a, b) = (sel.start, sel.end);
                        if (n.x_of(a) <= n.x_of(b)) != right {
                            a
                        } else {
                            b
                        }
                    }
                    Some(n) => n.visual_step(head, right).unwrap_or(head),
                    None if !extend && !sel.is_empty() => {
                        if right {
                            sel.end
                        } else {
                            sel.start
                        }
                    }
                    None if right => self.next_grapheme(head),
                    None => self.prev_grapheme(head),
                }
            }
            Motion::VisualWordLeft | Motion::VisualWordRight => {
                let right = motion == Motion::VisualWordRight;
                if nav.is_some_and(|n| n.rtl_at(head)) == right {
                    self.word_left(head)
                } else {
                    self.word_right(head)
                }
            }
            Motion::LineLeft | Motion::LineRight => {
                let right = motion == Motion::LineRight;
                if nav.is_some_and(|n| n.rtl_at(head)) == right {
                    self.line_start(head, nav)
                } else {
                    self.line_end(head, nav)
                }
            }
            Motion::WordLeft => self.word_left(head),
            Motion::WordRight => self.word_right(head),
            Motion::LineStart => self.line_start(head, nav),
            Motion::LineEnd => self.line_end(head, nav),
            Motion::DocStart => 0,
            Motion::DocEnd => self.text.len(),
            Motion::Up => self.vertical(true, 1, nav),
            Motion::Down => self.vertical(false, 1, nav),
            Motion::PageUp => self.vertical(
                true,
                nav.map_or(PARAGRAPHS_PER_PAGE, |n| n.page_lines().max(1)),
                nav,
            ),
            Motion::PageDown => self.vertical(
                false,
                nav.map_or(PARAGRAPHS_PER_PAGE, |n| n.page_lines().max(1)),
                nav,
            ),
        };
        // A move that lands inside a mark goes on over it, the way it was going.
        let vertical = matches!(
            motion,
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown
        );
        let target = if vertical || target == head {
            self.snap(target)
        } else if target < head {
            self.snap_grapheme(self.floor_mark(target))
        } else {
            self.snap_grapheme(self.ceil_mark(target))
        };
        if !vertical {
            self.reset_goal();
        }
        let anchor = if extend { self.anchor } else { target };
        if (anchor, target) != (self.anchor, self.head) {
            self.typing_open = false;
        }
        self.anchor = anchor;
        self.head = target;
    }

    /// Replaces the selection with `s` (typing, paste, a committed composition). A single
    /// grapheme typed right after the last one, with no pause of a second between them (`now`
    /// is the caller's clock, in seconds) and no word boundary in between, joins the same undo
    /// step; so typing a word, pausing and typing another makes two.
    pub fn insert(&mut self, s: &str, now: f64) {
        if s.is_empty() {
            return;
        }
        if !self.extra_cursors.is_empty() {
            let sanitized = self.sanitize(s).into_owned();
            if sanitized.is_empty() {
                return;
            }
            self.apply_multi_edit(|_, c| (c.range(), sanitized.clone()), now);
            return;
        }
        self.replace_range(self.selection(), s, now);
    }

    /// Replaces the bytes `range` (on character boundaries; cut to the text) with `s`, as one
    /// undoable change, and puts the caret after `s`: what an input method asks for when it
    /// rewrites letters that are already in the text. An empty `s` deletes `range`. Grouped for
    /// undo like `insert`.
    pub fn replace_range(&mut self, range: Range<usize>, s: &str, now: f64) {
        self.replace_grouped(range, s, true, now);
    }

    /// As `replace_range`, but always a step of its own: what is typed after it is not joined
    /// to it, so one undo takes back this change and nothing else. For a correction chosen from
    /// a list.
    pub fn replace_range_alone(&mut self, range: Range<usize>, s: &str, now: f64) {
        self.replace_grouped(range, s, false, now);
    }

    fn replace_grouped(&mut self, range: Range<usize>, s: &str, group: bool, now: f64) {
        let range = self.clamp_range(range);
        let s = self.sanitize(s);
        let s = self.fit(&s, &range);
        if s.is_empty() && range.is_empty() {
            return;
        }
        let mergeable = group && !s.contains('\n') && s.graphemes(true).nth(1).is_none();
        self.replace(range, s, mergeable, now);
    }

    /// Types `s` one grapheme at a time, as keys would: the same grouping for undo as typing
    /// each of them at `now`, and the same limit on the length.
    pub fn type_text(&mut self, s: &str, now: f64) {
        for g in s.graphemes(true) {
            self.insert(g, now);
        }
    }

    /// Backspace (with a selection: deletes it).
    pub fn delete_backward(&mut self, unit: Unit, nav: Option<&dyn LineNav>) {
        let nav = nav.filter(|n| n.line_count() > 0);
        if !self.extra_cursors.is_empty() {
            let now = self.last_edit;
            self.apply_multi_edit(
                |buf, c| {
                    let sel = c.range();
                    if !sel.is_empty() {
                        return (sel, String::new());
                    }
                    let mut start = match unit {
                        Unit::Grapheme => buf.prev_grapheme(c.head),
                        Unit::Word => buf.word_left(c.head),
                        Unit::Line => buf.line_start(c.head, nav),
                    };
                    if start == c.head {
                        start = buf.prev_grapheme(c.head);
                    }
                    (start..c.head, String::new())
                },
                now,
            );
            return;
        }
        let sel = self.selection();
        if !sel.is_empty() {
            return self.replace(sel, "", false, self.last_edit);
        }
        let mut start = match unit {
            Unit::Grapheme => self.prev_grapheme(self.head),
            Unit::Word => self.word_left(self.head),
            Unit::Line => self.line_start(self.head, nav),
        };
        if start == self.head {
            start = self.prev_grapheme(self.head);
        }
        if start < self.head {
            self.replace(start..self.head, "", false, self.last_edit);
        }
    }

    /// Forward delete.
    pub fn delete_forward(&mut self, unit: Unit, nav: Option<&dyn LineNav>) {
        let nav = nav.filter(|n| n.line_count() > 0);
        if !self.extra_cursors.is_empty() {
            let now = self.last_edit;
            self.apply_multi_edit(
                |buf, c| {
                    let sel = c.range();
                    if !sel.is_empty() {
                        return (sel, String::new());
                    }
                    let mut end = match unit {
                        Unit::Grapheme => buf.next_grapheme(c.head),
                        Unit::Word => buf.word_right(c.head),
                        Unit::Line => buf.line_end(c.head, nav),
                    };
                    if end == c.head {
                        end = buf.next_grapheme(c.head);
                    }
                    (c.head..end, String::new())
                },
                now,
            );
            return;
        }
        let sel = self.selection();
        if !sel.is_empty() {
            return self.replace(sel, "", false, self.last_edit);
        }
        let mut end = match unit {
            Unit::Grapheme => self.next_grapheme(self.head),
            Unit::Word => self.word_right(self.head),
            Unit::Line => self.line_end(self.head, nav),
        };
        if end == self.head {
            end = self.next_grapheme(self.head);
        }
        if end > self.head {
            self.replace(self.head..end, "", false, self.last_edit);
        }
    }

    /// The selected text, if any; never in a secure buffer, so `cut` takes nothing either.
    pub fn copy(&self) -> Option<String> {
        if self.secure {
            return None;
        }
        if !self.extra_cursors.is_empty() {
            let parts: Vec<String> = self
                .cursors()
                .into_iter()
                .filter_map(|c| {
                    let r = c.range();
                    (!r.is_empty()).then(|| self.text_for_copy(r))
                })
                .collect();
            return (!parts.is_empty()).then(|| parts.join("\n"));
        }
        let sel = self.selection();
        (!sel.is_empty()).then(|| self.text_for_copy(sel))
    }

    /// Copies and deletes the selected text; returns `None` if nothing is selected or secure.
    pub fn cut(&mut self) -> Option<String> {
        let copied = self.copy()?;
        if !self.extra_cursors.is_empty() {
            let now = self.last_edit;
            self.apply_multi_edit(|_, c| (c.range(), String::new()), now);
            return Some(copied);
        }
        self.replace(self.selection(), "", false, self.last_edit);
        Some(copied)
    }

    /// Returns `true` if there is an edit to undo.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Returns `true` if there is an edit to redo.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Reverts the most recent edit, returning `true` if anything was undone.
    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.undo.pop_back() else {
            return false;
        };
        let end = edit.pos + edit.inserted.len();
        self.text.replace_range(edit.pos..end, &edit.removed);
        self.marks.clone_from(&edit.marks_before);
        self.extra_cursors.clone_from(&edit.extra_before);
        self.after_history(edit.before);
        self.redo.push(edit);
        true
    }

    /// Reapplies the most recently undone edit, returning `true` if anything was redone.
    pub fn redo(&mut self) -> bool {
        let Some(edit) = self.redo.pop() else {
            return false;
        };
        let end = edit.pos + edit.removed.len();
        self.text.replace_range(edit.pos..end, &edit.inserted);
        self.marks.clone_from(&edit.marks_after);
        self.extra_cursors.clone_from(&edit.extra_after);
        self.after_history(edit.after);
        self.undo.push_back(edit);
        true
    }

    /// IME composition shown at the caret, not yet part of `text()`: it takes the place of
    /// the selection while it lasts, and `text()` is not changed until a commit (`insert`).
    /// `cursor` is a byte range inside `preedit`; an empty `preedit` ends the composition.
    pub fn set_preedit(&mut self, preedit: &str, cursor: Option<Range<usize>>) {
        self.set_preedit_over(self.selection(), preedit, cursor);
    }

    /// As `set_preedit`, but the composition takes the place of the bytes `over` of `text()`
    /// (cut to the text, on character boundaries) instead of the selection: an input method
    /// that rewrites letters already typed marks them again with new ones. The letters stay in
    /// `text()` until a commit.
    pub fn set_preedit_over(
        &mut self,
        over: Range<usize>,
        preedit: &str,
        cursor: Option<Range<usize>>,
    ) {
        self.set_preedit_over_with_clauses(over, preedit, cursor, &[]);
    }

    /// As `set_preedit_over`, with explicit composition clauses (`range` in UTF-8 bytes of
    /// `preedit`, clamped to character boundaries; empty clauses are dropped).
    pub fn set_preedit_over_with_clauses(
        &mut self,
        over: Range<usize>,
        preedit: &str,
        cursor: Option<Range<usize>>,
        clauses: &[PreeditClause],
    ) {
        if preedit.is_empty() {
            self.preedit = None;
            return;
        }
        let clamp = |mut i: usize| {
            i = i.min(preedit.len());
            while !preedit.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let cursor = cursor.map(|r| clamp(r.start)..clamp(r.end).max(clamp(r.start)));
        let clauses: Vec<PreeditClause> = clauses
            .iter()
            .filter_map(|c| {
                let start = clamp(c.range.start);
                let end = clamp(c.range.end);
                (start < end).then_some(PreeditClause {
                    range: start..end,
                    selected: c.selected,
                })
            })
            .collect();
        let over = self.clamp_range(over);
        self.preedit = Some(Preedit {
            text: preedit.to_string(),
            cursor,
            clauses,
            over,
        });
    }

    /// Ends any active IME composition without modifying `text()`.
    pub fn clear_preedit(&mut self) {
        self.preedit = None;
    }

    /// Whether a composition is in progress.
    pub fn is_composing(&self) -> bool {
        self.preedit.is_some()
    }

    /// The composition's text, if any.
    pub fn preedit_text(&self) -> Option<&str> {
        self.preedit.as_ref().map(|p| p.text.as_str())
    }

    /// The bytes of `text()` the composition stands in for.
    pub fn preedit_over(&self) -> Option<Range<usize>> {
        self.preedit.as_ref().map(|p| p.over.clone())
    }

    /// `text()` as it is drawn: a concealed mark shows its label, and the preedit is spliced in
    /// where it stands.
    pub fn display_text(&self) -> Cow<'_, str> {
        let subs = self.subs();
        if subs.is_empty() {
            return Cow::Borrowed(&self.text);
        }
        let mut s = String::with_capacity(self.text.len());
        let mut at = 0;
        for (over, shown) in subs {
            s.push_str(&self.text[at..over.start]);
            s.push_str(shown);
            at = over.end;
        }
        s.push_str(&self.text[at..]);
        Cow::Owned(s)
    }

    /// Byte range of the preedit in `display_text()`.
    pub fn preedit_range(&self) -> Option<Range<usize>> {
        let p = self.preedit.as_ref()?;
        let start = p
            .over
            .start
            .saturating_add_signed(self.conceal_shift(p.over.start));
        Some(start..start + p.text.len())
    }

    /// The IME's cursor/highlight range inside the preedit, in `display_text()` bytes.
    pub fn preedit_cursor(&self) -> Option<Range<usize>> {
        let p = self.preedit.as_ref()?;
        let c = p.cursor.as_ref()?;
        let start = p
            .over
            .start
            .saturating_add_signed(self.conceal_shift(p.over.start));
        Some(start + c.start..start + c.end)
    }

    /// Explicit composition clauses inside the preedit, shifted into `display_text()` bytes.
    /// Empty when no composition is active or when the input method did not supply clause spans.
    pub fn preedit_clauses(&self) -> Vec<PreeditClause> {
        let Some(p) = self.preedit.as_ref() else {
            return Vec::new();
        };
        if p.clauses.is_empty() {
            return Vec::new();
        }
        let start = p
            .over
            .start
            .saturating_add_signed(self.conceal_shift(p.over.start));
        p.clauses
            .iter()
            .map(|c| PreeditClause {
                range: start + c.range.start..start + c.range.end,
                selected: c.selected,
            })
            .collect()
    }

    /// Maps an offset in `text()` to `display_text()`: what lies after a place that is drawn as
    /// something else (the composition's, a concealed mark's) shifts by the length of what is
    /// drawn there less the place's, and what lies inside it goes to its start.
    pub fn to_display(&self, offset: usize) -> usize {
        let mut shift: isize = 0;
        for (over, shown) in self.subs() {
            if offset <= over.start {
                break;
            }
            if offset >= over.end {
                shift += shown.len() as isize - over.len() as isize;
            } else {
                return over.start.saturating_add_signed(shift);
            }
        }
        offset.saturating_add_signed(shift)
    }

    /// Maps a byte range of `display_text()` to the bytes of `text()` it covers: a place
    /// inside what is drawn for another goes to the start of what it stands in for when it
    /// begins the range and to the end of it when it ends it. The inverse of `to_display` for
    /// what lies outside such places.
    pub fn from_display(&self, range: Range<usize>) -> Range<usize> {
        let subs = self.subs();
        if subs.is_empty() {
            return self.clamp_range(range);
        }
        let map = |d: usize, end: bool| {
            let mut shift: isize = 0;
            for (over, shown) in &subs {
                let from = over.start.saturating_add_signed(shift);
                let to = from + shown.len();
                if d <= from {
                    break;
                }
                if d >= to {
                    shift += shown.len() as isize - over.len() as isize;
                } else {
                    return if end { over.end } else { over.start };
                }
            }
            d.saturating_add_signed(-shift)
        };
        let (start, end) = (map(range.start, false), map(range.end, true));
        self.clamp_range(start..end.max(start))
    }

    /// The places of `text()` drawn as something else, by place: concealed marks (those the
    /// composition stands in for are left out) and the composition.
    fn subs(&self) -> Vec<(Range<usize>, &str)> {
        let over = self.preedit.as_ref().map(|p| p.over.clone());
        let mut out: Vec<(Range<usize>, &str)> = self
            .marks
            .iter()
            .filter_map(|m| {
                let label = m.shown.as_deref()?;
                let hidden = over
                    .as_ref()
                    .is_some_and(|o| m.range.start < o.end && o.start < m.range.end);
                (!hidden).then_some((m.range.clone(), label))
            })
            .collect();
        if let Some(p) = &self.preedit {
            out.push((p.over.clone(), p.text.as_str()));
            out.sort_by_key(|(r, _)| (r.start, r.end));
        }
        out
    }

    /// How much longer `display_text()` is than `text()` before byte `at`, for the concealed
    /// marks that end by it.
    fn conceal_shift(&self, at: usize) -> isize {
        self.marks
            .iter()
            .filter(|m| m.range.end <= at)
            .filter_map(|m| Some(m.shown.as_deref()?.len() as isize - m.range.len() as isize))
            .sum()
    }

    /// Counts edits; changes whenever `text()` changes.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    // ---- internals ----

    /// `range` ordered, cut to the text and moved back to character boundaries.
    fn clamp_range(&self, range: Range<usize>) -> Range<usize> {
        let floor = |mut i: usize| {
            i = i.min(self.text.len());
            while !self.text.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        let (a, b) = (floor(range.start), floor(range.end));
        a..b.max(a)
    }

    /// Newlines become spaces in single-line mode; line endings are `\n` otherwise.
    fn sanitize<'a>(&self, s: &'a str) -> Cow<'a, str> {
        if !s.contains(['\r', '\n']) {
            return Cow::Borrowed(s);
        }
        let replacement = if self.multiline { '\n' } else { ' ' };
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    out.push(replacement);
                }
                '\n' => out.push(replacement),
                c => out.push(c),
            }
        }
        Cow::Owned(out)
    }

    /// The longest grapheme-aligned prefix of `s` that fits `max_len` once
    /// `replacing` is removed.
    fn fit<'a>(&self, s: &'a str, replacing: &Range<usize>) -> &'a str {
        let Some(max) = self.max_len else {
            return s;
        };
        let used = self.text[..replacing.start].graphemes(true).count()
            + self.text[replacing.end..].graphemes(true).count();
        take_graphemes(s, max.saturating_sub(used)).0
    }

    /// Applies an edit across all active cursors in one atomic undoable transaction.
    fn apply_multi_edit(
        &mut self,
        mut op: impl FnMut(&Self, Cursor) -> (Range<usize>, String),
        now: f64,
    ) {
        let before = (self.anchor, self.head);
        let extra_before = self.extra_cursors.clone();
        let marks_before = self.marks.clone();

        let mut ops: Vec<(Range<usize>, String, bool)> =
            Vec::with_capacity(1 + self.extra_cursors.len());
        let p_cur = Cursor {
            anchor: self.anchor,
            head: self.head,
        };
        let (pr, ps) = op(self, p_cur);
        ops.push((self.fit_marks(self.clamp_range(pr)), ps, true));
        for &c in &self.extra_cursors {
            let (r, s) = op(self, c);
            ops.push((self.fit_marks(self.clamp_range(r)), s, false));
        }
        ops.sort_by_key(|(r, _, _)| (r.start, r.end));

        // Filter out overlapping ops (keeping the earlier one) and skip pure no-ops.
        let mut clean: Vec<(Range<usize>, String, bool)> = Vec::with_capacity(ops.len());
        for (r, s, is_primary) in ops {
            if let Some((prev_r, _, prev_primary)) = clean.last_mut()
                && r.start < prev_r.end
            {
                *prev_primary |= is_primary;
                continue;
            }
            clean.push((r, s, is_primary));
        }
        if let Some(max) = self.max_len {
            let mut kept = 0;
            let mut pos = 0;
            for (r, _, _) in &clean {
                kept += self.text[pos..r.start].graphemes(true).count();
                pos = r.end;
            }
            kept += self.text[pos..].graphemes(true).count();
            let mut remaining = max.saturating_sub(kept);
            for (_, s, _) in &mut clean {
                if !s.is_empty() {
                    let (prefix, used) = take_graphemes(s, remaining);
                    let keep_len = prefix.len();
                    s.truncate(keep_len);
                    remaining -= used;
                }
            }
        }
        if clean.iter().all(|(r, s, _)| r.is_empty() && s.is_empty()) {
            return;
        }

        let span_start = clean.first().map_or(0, |(r, _, _)| r.start);
        let span_end = clean.last().map_or(0, |(r, _, _)| r.end);
        let removed_span = self.text[span_start..span_end].to_string();

        // Build replacement text and track final caret positions & shifted marks in one forward pass.
        let mut inserted_span = String::new();
        let mut cur_old = span_start;
        let mut new_cursors: Vec<(usize, bool)> = Vec::with_capacity(clean.len());
        let mut edits_for_marks: Vec<(Range<usize>, usize)> = Vec::with_capacity(clean.len());
        for (r, s, is_primary) in &clean {
            inserted_span.push_str(&self.text[cur_old..r.start]);
            let caret = span_start + inserted_span.len() + s.len();
            inserted_span.push_str(s);
            new_cursors.push((caret, *is_primary));
            edits_for_marks.push((r.clone(), s.len()));
            cur_old = r.end;
        }
        inserted_span.push_str(&self.text[cur_old..span_end]);

        self.text
            .replace_range(span_start..span_end, &inserted_span);

        // Update marks in reverse order so byte shifts compose cleanly.
        for (r, slen) in edits_for_marks.into_iter().rev() {
            let delta = slen as isize - r.len() as isize;
            self.marks.retain_mut(|m| {
                if m.range.end <= r.start {
                    true
                } else if m.range.start >= r.end {
                    m.range = m.range.start.saturating_add_signed(delta)
                        ..m.range.end.saturating_add_signed(delta);
                    true
                } else {
                    false
                }
            });
        }

        self.extra_cursors.clear();
        let mut found_primary = false;
        for (pos, is_primary) in new_cursors {
            if is_primary && !found_primary {
                self.anchor = pos;
                self.head = pos;
                found_primary = true;
            } else {
                self.extra_cursors.push(Cursor::caret(pos));
            }
        }
        self.normalize_cursors();

        self.undo.push_back(Edit {
            pos: span_start,
            removed: removed_span,
            inserted: inserted_span,
            before,
            after: (self.anchor, self.head),
            extra_before,
            extra_after: self.extra_cursors.clone(),
            marks_before,
            marks_after: self.marks.clone(),
        });
        if self.undo.len() > MAX_UNDO {
            self.undo.pop_front();
        }
        self.redo.clear();
        self.preedit = None;
        self.typing_open = false;
        self.last_edit = now;
        self.reset_goal();
        self.revision += 1;
    }

    /// Replaces `range` with `s`, records undo, and puts the caret after `s`.
    /// `typing` marks single-grapheme input that may merge with adjacent typing.
    fn replace(&mut self, range: Range<usize>, s: &str, typing: bool, now: f64) {
        let range = self.fit_marks(range);
        let before = (self.anchor, self.head);
        let extra_before = std::mem::take(&mut self.extra_cursors);
        let marks_before = self.marks.clone();
        let delta = s.len() as isize - range.len() as isize;
        self.marks.retain_mut(|m| {
            if m.range.end <= range.start {
                true
            } else if m.range.start >= range.end {
                m.range = m.range.start.saturating_add_signed(delta)
                    ..m.range.end.saturating_add_signed(delta);
                true
            } else {
                false
            }
        });
        let merge = typing
            && self.typing_open
            && extra_before.is_empty()
            && range.is_empty()
            && now - self.last_edit < TYPING_GROUP_WINDOW
            && self.undo.back().is_some_and(|e| {
                let word_break = s.starts_with(char::is_whitespace)
                    && e.inserted
                        .chars()
                        .next_back()
                        .is_some_and(|c| !c.is_whitespace());
                e.extra_before.is_empty()
                    && e.extra_after.is_empty()
                    && e.pos + e.inserted.len() == range.start
                    && !word_break
            });
        let caret = range.start + s.len();
        if merge {
            self.text.insert_str(range.start, s);
            if let Some(e) = self.undo.back_mut() {
                e.inserted.push_str(s);
                e.after = (caret, caret);
                e.marks_after.clone_from(&self.marks);
            }
        } else {
            let removed = self.text[range.clone()].to_string();
            self.text.replace_range(range.clone(), s);
            self.undo.push_back(Edit {
                pos: range.start,
                removed,
                inserted: s.to_string(),
                before,
                after: (caret, caret),
                extra_before,
                extra_after: Vec::new(),
                marks_before,
                marks_after: self.marks.clone(),
            });
            if self.undo.len() > MAX_UNDO {
                self.undo.pop_front();
            }
        }
        self.redo.clear();
        self.anchor = caret;
        self.head = caret;
        self.preedit = None;
        self.typing_open = typing;
        self.last_edit = now;
        self.reset_goal();
        self.revision += 1;
    }

    fn after_history(&mut self, selection: (usize, usize)) {
        self.anchor = selection.0;
        self.head = selection.1;
        self.preedit = None;
        self.typing_open = false;
        self.reset_goal();
        self.revision += 1;
    }

    /// Sets the selection; a real change ends the current typing group.
    fn place(&mut self, anchor: usize, head: usize) {
        if (anchor, head) != (self.anchor, self.head) {
            self.typing_open = false;
        }
        self.anchor = anchor;
        self.head = head;
        self.reset_goal();
    }

    fn reset_goal(&mut self) {
        self.goal_x = None;
        self.goal_col = None;
    }

    /// Clamps `offset` to the text, moves it back to a grapheme boundary and out of a mark.
    fn snap(&self, offset: usize) -> usize {
        let at = self.snap_grapheme(offset);
        if self.marks.is_empty() {
            at
        } else {
            self.nearest_mark(at)
        }
    }

    /// Clamps `offset` to the text and moves it back to a grapheme boundary.
    fn snap_grapheme(&self, offset: usize) -> usize {
        let len = self.text.len();
        let mut offset = offset.min(len);
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let mut cursor = GraphemeCursor::new(offset, len, true);
        if cursor.is_boundary(&self.text, 0).unwrap_or(true) {
            offset
        } else {
            cursor
                .prev_boundary(&self.text, 0)
                .ok()
                .flatten()
                .unwrap_or(0)
        }
    }

    fn prev_grapheme(&self, offset: usize) -> usize {
        let mut cursor = GraphemeCursor::new(offset, self.text.len(), true);
        let at = cursor
            .prev_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(0);
        self.floor_mark(at)
    }

    fn next_grapheme(&self, offset: usize) -> usize {
        let mut cursor = GraphemeCursor::new(offset, self.text.len(), true);
        let at = cursor
            .next_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(self.text.len());
        self.ceil_mark(at)
    }

    /// Start of the word before `from` (or of the word `from` is inside).
    fn word_left(&self, from: usize) -> usize {
        if self.secure {
            return 0;
        }
        if let Some(m) = self.marks.iter().find(|m| m.range.end == from) {
            return m.range.start;
        }
        let at = self.text[..from]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        self.floor_mark(at)
    }

    /// End of the word after `from` (or of the word `from` is inside).
    fn word_right(&self, from: usize) -> usize {
        if self.secure {
            return self.text.len();
        }
        if let Some(m) = self.marks.iter().find(|m| m.range.start == from) {
            return m.range.end;
        }
        let at = self.text[from..]
            .unicode_word_indices()
            .next()
            .map_or(self.text.len(), |(i, w)| from + i + w.len());
        self.ceil_mark(at)
    }

    /// (start, end) of the paragraph holding `offset`, newline excluded.
    fn paragraph(&self, offset: usize) -> (usize, usize) {
        let start = self.text[..offset].rfind('\n').map_or(0, |i| i + 1);
        let end = self.text[offset..]
            .find('\n')
            .map_or(self.text.len(), |i| offset + i);
        (start, end)
    }

    fn line_start(&self, offset: usize, nav: Option<&dyn LineNav>) -> usize {
        match nav {
            Some(n) => n.line_range(n.line_of(offset)).0,
            None => self.paragraph(offset).0,
        }
    }

    fn line_end(&self, offset: usize, nav: Option<&dyn LineNav>) -> usize {
        match nav {
            Some(n) => n.line_range(n.line_of(offset)).1,
            None => self.paragraph(offset).1,
        }
    }

    /// Target of Up/Down (`lines` = 1) and Page* (`lines` = page size).
    /// Moving off the first/last line goes to the document start/end.
    fn vertical(&mut self, up: bool, lines: usize, nav: Option<&dyn LineNav>) -> usize {
        let head = self.head;
        let len = self.text.len();
        if let Some(nav) = nav {
            let line = nav.line_of(head);
            let x = *self.goal_x.get_or_insert_with(|| nav.x_of(head));
            return if up {
                if line == 0 {
                    0
                } else {
                    nav.offset_at(line.saturating_sub(lines), x)
                }
            } else if line + 1 >= nav.line_count() {
                len
            } else {
                nav.offset_at((line + lines).min(nav.line_count() - 1), x)
            };
        }
        let (mut start, mut end) = self.paragraph(head);
        let col = match self.goal_col {
            Some(c) => c,
            None => self.text[start..head].graphemes(true).count(),
        };
        self.goal_col = Some(col);
        for _ in 0..lines {
            if up {
                if start == 0 {
                    return 0;
                }
                (start, end) = self.paragraph(start - 1);
            } else {
                if end >= len {
                    return len;
                }
                (start, end) = self.paragraph(end + 1);
            }
        }
        let mut offset = start;
        for _ in 0..col {
            if offset >= end {
                break;
            }
            offset = self.next_grapheme(offset);
        }
        offset.min(end)
    }
}

#[cfg(test)]
mod tests;
