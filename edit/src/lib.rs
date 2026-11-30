//! weft-edit: the model behind `<input>` and `<textarea>`. Text, caret and
//! selection, grapheme- and word-aware movement, undo/redo, IME preedit.
//! No drawing; `weft-ui` draws it with a `weft-text` layout.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::ops::Range;
use std::time::{Duration, Instant};

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// Where the caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Up,
    Down,
    DocStart,
    DocEnd,
    PageUp,
    PageDown,
}

/// What a delete removes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    Grapheme,
    Word,
    /// To the start (backward) or end (forward) of the visual line.
    Line,
}

/// Visual line navigation, supplied by whoever laid out the text.
pub trait LineNav {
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
}

/// Undo entries kept before the oldest is dropped.
const MAX_UNDO: usize = 1000;
/// Typing pauses longer than this start a new undo group.
const TYPING_GROUP_WINDOW: Duration = Duration::from_secs(1);
/// Paragraphs per PageUp/PageDown when there is no `LineNav`.
const PARAGRAPHS_PER_PAGE: usize = 10;

/// One undoable text change: `removed` was replaced by `inserted` at `pos`.
#[derive(Clone, Debug)]
struct Edit {
    pos: usize,
    removed: String,
    inserted: String,
    /// (anchor, head) before and after the change.
    before: (usize, usize),
    after: (usize, usize),
}

#[derive(Clone, Debug)]
struct Preedit {
    text: String,
    cursor: Option<Range<usize>>,
}

/// Editable text. All offsets are byte offsets on grapheme boundaries.
#[derive(Clone, Debug)]
pub struct EditBuffer {
    text: String,
    anchor: usize,
    head: usize,
    multiline: bool,
    max_len: Option<usize>,
    preedit: Option<Preedit>,
    undo: VecDeque<Edit>,
    redo: Vec<Edit>,
    /// The newest undo entry may absorb the next typed text.
    typing_open: bool,
    last_edit: Instant,
    /// Horizontal position kept across consecutive Up/Down (with a `LineNav`).
    goal_x: Option<f32>,
    /// Column in graphemes kept across consecutive Up/Down (without one).
    goal_col: Option<usize>,
    revision: u64,
}

impl EditBuffer {
    /// `multiline: false` turns inserted newlines into spaces.
    pub fn new(text: &str, multiline: bool) -> EditBuffer {
        let mut buf = EditBuffer {
            text: String::new(),
            anchor: 0,
            head: 0,
            multiline,
            max_len: None,
            preedit: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            typing_open: false,
            last_edit: Instant::now(),
            goal_x: None,
            goal_col: None,
            revision: 0,
        };
        buf.set_text(text);
        buf
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    /// Replaces everything (not undoable); the caret goes to the end.
    pub fn set_text(&mut self, text: &str) {
        self.text = self.sanitize(text).into_owned();
        self.anchor = self.text.len();
        self.head = self.text.len();
        self.preedit = None;
        self.undo.clear();
        self.redo.clear();
        self.typing_open = false;
        self.reset_goal();
        self.revision += 1;
    }

    /// Characters allowed in total; `None` = unlimited.
    pub fn set_max_len(&mut self, max: Option<usize>) {
        self.max_len = max;
    }

    /// Ordered selection (start <= end); empty = caret.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// The caret end of the selection.
    pub fn head(&self) -> usize {
        self.head
    }

    pub fn set_selection(&mut self, anchor: usize, head: usize) {
        let (anchor, head) = (self.snap(anchor), self.snap(head));
        self.place(anchor, head);
    }

    pub fn select_all(&mut self) {
        self.place(0, self.text.len());
    }

    /// Double-click: the word (or run of spaces/punctuation) around `offset`.
    pub fn select_word_at(&mut self, offset: usize) {
        let offset = self.snap(offset);
        let mut found = None;
        for (start, seg) in self.text.split_word_bound_indices() {
            found = Some((start, start + seg.len()));
            if offset < start + seg.len() {
                break;
            }
        }
        if let Some((start, end)) = found {
            self.place(start, end);
        }
    }

    /// Triple-click: the paragraph around `offset` (without its newline).
    pub fn select_paragraph_at(&mut self, offset: usize) {
        let offset = self.snap(offset);
        let (start, end) = self.paragraph(offset);
        self.place(start, end);
    }

    /// Moves the head; `extend` keeps the anchor (Shift). Without `extend`,
    /// Left/Right on a selection collapse it to that side. `nav` is needed
    /// for Up/Down/LineStart/LineEnd/Page*; without it they act on paragraphs.
    /// Offsets given to `nav` and returned by it are byte offsets in `text()`.
    pub fn move_caret(&mut self, motion: Motion, extend: bool, nav: Option<&dyn LineNav>) {
        let nav = nav.filter(|n| n.line_count() > 0);
        let sel = self.selection();
        let head = self.head;
        let target = match motion {
            Motion::Left if !extend && !sel.is_empty() => sel.start,
            Motion::Right if !extend && !sel.is_empty() => sel.end,
            Motion::Left => self.prev_grapheme(head),
            Motion::Right => self.next_grapheme(head),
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
        let target = self.snap(target);
        if !matches!(
            motion,
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown
        ) {
            self.reset_goal();
        }
        let anchor = if extend { self.anchor } else { target };
        if (anchor, target) != (self.anchor, self.head) {
            self.typing_open = false;
        }
        self.anchor = anchor;
        self.head = target;
    }

    /// Replaces the selection with `s` (typing, paste). Consecutive typing
    /// merges into one undo step.
    pub fn insert(&mut self, s: &str) {
        let s = self.sanitize(s);
        let range = self.selection();
        let s = self.fit(&s, &range);
        if s.is_empty() {
            return;
        }
        let mergeable = !s.contains('\n') && s.graphemes(true).nth(1).is_none();
        self.replace(range, s, mergeable);
    }

    /// Backspace (with a selection: deletes it).
    pub fn delete_backward(&mut self, unit: Unit, nav: Option<&dyn LineNav>) {
        let sel = self.selection();
        if !sel.is_empty() {
            return self.replace(sel, "", false);
        }
        let nav = nav.filter(|n| n.line_count() > 0);
        let mut start = match unit {
            Unit::Grapheme => self.prev_grapheme(self.head),
            Unit::Word => self.word_left(self.head),
            Unit::Line => self.line_start(self.head, nav),
        };
        if start == self.head {
            start = self.prev_grapheme(self.head);
        }
        if start < self.head {
            self.replace(start..self.head, "", false);
        }
    }

    /// Forward delete.
    pub fn delete_forward(&mut self, unit: Unit, nav: Option<&dyn LineNav>) {
        let sel = self.selection();
        if !sel.is_empty() {
            return self.replace(sel, "", false);
        }
        let nav = nav.filter(|n| n.line_count() > 0);
        let mut end = match unit {
            Unit::Grapheme => self.next_grapheme(self.head),
            Unit::Word => self.word_right(self.head),
            Unit::Line => self.line_end(self.head, nav),
        };
        if end == self.head {
            end = self.next_grapheme(self.head);
        }
        if end > self.head {
            self.replace(self.head..end, "", false);
        }
    }

    /// The selected text, if any.
    pub fn copy(&self) -> Option<String> {
        let sel = self.selection();
        (!sel.is_empty()).then(|| self.text[sel].to_string())
    }

    pub fn cut(&mut self) -> Option<String> {
        let copied = self.copy()?;
        self.replace(self.selection(), "", false);
        Some(copied)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.undo.pop_back() else {
            return false;
        };
        let end = edit.pos + edit.inserted.len();
        self.text.replace_range(edit.pos..end, &edit.removed);
        self.after_history(edit.before);
        self.redo.push(edit);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(edit) = self.redo.pop() else {
            return false;
        };
        let end = edit.pos + edit.removed.len();
        self.text.replace_range(edit.pos..end, &edit.inserted);
        self.after_history(edit.after);
        self.undo.push_back(edit);
        true
    }

    /// IME composition shown at the caret, not yet part of `text()`.
    /// `cursor` is a byte range inside `preedit`.
    pub fn set_preedit(&mut self, preedit: &str, cursor: Option<Range<usize>>) {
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
        self.preedit = Some(Preedit {
            text: preedit.to_string(),
            cursor,
        });
    }

    pub fn clear_preedit(&mut self) {
        self.preedit = None;
    }

    /// `text()` with the preedit spliced in at the caret (what to draw).
    pub fn display_text(&self) -> Cow<'_, str> {
        match &self.preedit {
            None => Cow::Borrowed(&self.text),
            Some(p) => {
                let mut s = String::with_capacity(self.text.len() + p.text.len());
                s.push_str(&self.text[..self.head]);
                s.push_str(&p.text);
                s.push_str(&self.text[self.head..]);
                Cow::Owned(s)
            }
        }
    }

    /// Byte range of the preedit in `display_text()`.
    pub fn preedit_range(&self) -> Option<Range<usize>> {
        self.preedit
            .as_ref()
            .map(|p| self.head..self.head + p.text.len())
    }

    /// The IME's cursor/highlight range inside the preedit, in `display_text()` bytes.
    pub fn preedit_cursor(&self) -> Option<Range<usize>> {
        let p = self.preedit.as_ref()?;
        let c = p.cursor.as_ref()?;
        Some(self.head + c.start..self.head + c.end)
    }

    /// Maps an offset in `text()` to `display_text()` (shifts past the preedit).
    pub fn to_display(&self, offset: usize) -> usize {
        match &self.preedit {
            Some(p) if offset > self.head => offset + p.text.len(),
            _ => offset,
        }
    }

    /// Counts edits; changes whenever `text()` changes.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    // ---- internals ----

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
        let used = self.text.chars().count() - self.text[replacing.clone()].chars().count();
        let allowed = max.saturating_sub(used);
        if s.chars().count() <= allowed {
            return s;
        }
        let (mut chars, mut end) = (0, 0);
        for g in s.graphemes(true) {
            let n = g.chars().count();
            if chars + n > allowed {
                break;
            }
            chars += n;
            end += g.len();
        }
        &s[..end]
    }

    /// Replaces `range` with `s`, records undo, and puts the caret after `s`.
    /// `typing` marks single-grapheme input that may merge with adjacent typing.
    fn replace(&mut self, range: Range<usize>, s: &str, typing: bool) {
        let before = (self.anchor, self.head);
        let now = Instant::now();
        let merge = typing
            && self.typing_open
            && range.is_empty()
            && now.duration_since(self.last_edit) < TYPING_GROUP_WINDOW
            && self.undo.back().is_some_and(|e| {
                let word_break = s.starts_with(char::is_whitespace)
                    && e.inserted
                        .chars()
                        .next_back()
                        .is_some_and(|c| !c.is_whitespace());
                e.pos + e.inserted.len() == range.start && !word_break
            });
        let caret = range.start + s.len();
        if merge {
            self.text.insert_str(range.start, s);
            if let Some(e) = self.undo.back_mut() {
                e.inserted.push_str(s);
                e.after = (caret, caret);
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

    /// Clamps `offset` to the text and moves it back to a grapheme boundary.
    fn snap(&self, offset: usize) -> usize {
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
        cursor
            .prev_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(0)
    }

    fn next_grapheme(&self, offset: usize) -> usize {
        let mut cursor = GraphemeCursor::new(offset, self.text.len(), true);
        cursor
            .next_boundary(&self.text, 0)
            .ok()
            .flatten()
            .unwrap_or(self.text.len())
    }

    /// Start of the word before `from` (or of the word `from` is inside).
    fn word_left(&self, from: usize) -> usize {
        self.text[..from]
            .unicode_word_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    /// End of the word after `from` (or of the word `from` is inside).
    fn word_right(&self, from: usize) -> usize {
        self.text[from..]
            .unicode_word_indices()
            .next()
            .map_or(self.text.len(), |(i, w)| from + i + w.len())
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
