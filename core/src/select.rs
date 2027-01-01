//! Selecting and copying text that is not in a field.
//!
//! Text is selectable where an element says so: `.selectable()` on an element makes the text
//! of everything in it selectable (a Markdown view, a list row, a whole page), and
//! `.unselectable()` takes a part out again (the label of a button in a selectable page). A
//! press and drag selects from any selectable text to any other, in the order they are in the
//! tree: across paragraphs, blocks and rows of a list.
//!
//! A selection is two positions, an anchor and a focus. A position is not a node: it is the
//! path of keys (or of places, for an element with no key) from the root to a text, and a
//! count of graphemes in it. A row of a long list is named by its key and its place in the list,
//! so the position stays when the row leaves the screen and its elements are dropped, and is
//! found again when the row is built again. What is drawn is the part of the selection that is
//! built; what is copied can be more (see [`El::row_text`]).
//!
//! Copying gives plain text that follows the structure: between two texts is what the first
//! says it wants after it (`copy_after`), else a blank line between paragraphs and a space
//! between texts in one row; an element can put something before its first text (`copy_prefix`,
//! a list marker). Copying as Markdown gives the source of the blocks a selection covers, for
//! elements that say where their text came from (`markdown_source`).

use std::cmp::Ordering;
use std::rc::Rc;

use serde_json::{Value, json};
use weft_edit::grapheme_after;

use crate::act::Act;
use crate::el::{El, Key, SelectionHandler, downcast_mut};

/// What a copy puts between a text and the next one it also copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopySep {
    /// Concatenate text with no separator.
    None,
    /// Separate text with a single ASCII space.
    Space,
    /// Separate text with a horizontal tab.
    Tab,
    /// A line break.
    Line,
    /// A blank line: the break between paragraphs.
    Blank,
}

impl CopySep {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            CopySep::None => "",
            CopySep::Space => " ",
            CopySep::Tab => "\t",
            CopySep::Line => "\n",
            CopySep::Blank => "\n\n",
        }
    }
}

/// The Markdown an element was made from.
#[derive(Clone, Debug)]
pub(crate) struct SourceRef {
    pub text: Rc<str>,
    /// Makes HTML of a piece of that Markdown, for the clipboard.
    pub html: fn(&str) -> String,
}

/// An item an element adds to the menu of the text selected in it.
pub(crate) struct SelectionAction {
    pub label: String,
    pub handler: SelectionHandler,
}

impl<S: 'static> El<S> {
    /// Adds an item to the menu a secondary click opens on selected text, after Copy: `label`
    /// is its name, and `handler` gets what is selected as plain text, the string Cmd+C
    /// ([`Act::copy_selection`]) would copy: cut where the selection is, with the marks of list
    /// items and a tab between the cells of a table. The clipboard is left alone. An element has
    /// one such item; a second call takes the place of the first.
    ///
    /// The item is there when all that is selected is in this element; of elements inside each
    /// other that both hold it, the inner one's is shown. A click on the selection opens this
    /// menu before an [`on_context_menu`](El::on_context_menu) of an element *around* this one;
    /// one on this element, or inside it, still gets the click.
    ///
    /// The selection is read when the item is chosen: when it has gone by then, or has grown out
    /// of the element, or the element has gone, `handler` does not run. The string has no limit
    /// on its length. Rows of a list that are not built give their
    /// [`row_text`](El::row_text), so put this on each message of a
    /// conversation rather than on the list. Give the messages keys, as a selection follows them.
    #[track_caller]
    pub fn selection_action(
        mut self,
        label: impl Into<String>,
        handler: impl Fn(&mut S, &mut Act, &str) + 'static,
    ) -> Self {
        self.p().selection_action = Some(Box::new(SelectionAction {
            label: label.into(),
            handler: Rc::new(move |s, a, text| handler(downcast_mut::<S>(s), a, text)),
        }));
        self
    }
}

impl<S> El<S> {
    /// Makes the text of this element, and of everything in it, selectable by the pointer and
    /// copied by Cmd+C. Elsewhere text is not selectable.
    #[track_caller]
    pub fn selectable(mut self) -> Self {
        self.p().selectable = Some(true);
        self
    }

    /// Takes this element, and what is in it, out of what a `selectable` element around it
    /// made selectable.
    #[track_caller]
    pub fn unselectable(mut self) -> Self {
        self.p().selectable = Some(false);
        self
    }

    /// What a copy puts after the last text in this element when another text follows. When
    /// elements inside and around a text name one, the outermost wins; with none, a blank line
    /// follows a paragraph and a space follows a text that has another in the same row.
    #[track_caller]
    pub fn copy_after(mut self, sep: CopySep) -> Self {
        self.p().copy_after = Some(sep);
        self
    }

    /// What a copy puts before the first text in this element, when the selection takes that
    /// text from its start (a list marker, `- `).
    #[track_caller]
    pub fn copy_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.p().copy_prefix = Some(prefix.into());
        self
    }

    /// Says that this element was made from the Markdown `text`: copying as Markdown gives it
    /// when a selection covers all the text in the element, and a plain copy
    /// writes `html` of it beside the text (so a list pastes as a list, a table as a table).
    #[track_caller]
    pub fn markdown_source(mut self, text: Rc<str>, html: fn(&str) -> String) -> Self {
        self.p().source = Some(Box::new(SourceRef { text, html }));
        self
    }
}

/// `text` as HTML text: the characters that mean something in HTML written as themselves.
pub(crate) fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// `text` as a paragraph of HTML, a line break where it has a newline.
pub(crate) fn paragraph_html(text: &str) -> String {
    format!("<p>{}</p>\n", escape_html(text).replace('\n', "<br>\n"))
}

// ---- Positions ----

/// The end of a text, for a position that does not count graphemes.
pub(crate) const END: usize = usize::MAX;

/// One step of the way to a text: which child.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Seg {
    pub key: Option<Key>,
    /// The child's place among its parent's children, or, for a row of a list, its row.
    pub index: usize,
    /// The child is a row of a long list.
    pub row: bool,
}

/// A place in the text of the tree: the way to an element, and graphemes into its text (`END`
/// for the end of it). A path that ends at a row of a list, rather than at a text in it, is the
/// start of the row (`offset` 0) or the end of it (`END`): a row that is not built is not known
/// further.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pos {
    pub path: Vec<Seg>,
    pub offset: usize,
    /// Where this is in the row's copied text, when it is in a row of a list: what is copied of a
    /// row that is not built when it ends or begins a selection.
    pub chars: Option<RowChars>,
}

/// A place in the copied text of a row, in graphemes. The break between two paragraphs is in no
/// element: a selection that ends at the place has none of the break after it, and one that
/// begins there has none of the break before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowChars {
    /// Where a selection that ends at the place stops.
    pub end: usize,
    /// Where a selection that begins at the place starts: past the break, when one is next.
    pub start: usize,
}

impl Pos {
    /// Which of two places comes first in the document.
    pub fn order(&self, o: &Pos) -> Ordering {
        for (a, b) in self.path.iter().zip(&o.path) {
            match a.index.cmp(&b.index) {
                Ordering::Equal => {}
                other => return other,
            }
        }
        match self.path.len().cmp(&o.path.len()) {
            Ordering::Equal => self.offset.cmp(&o.offset),
            // One ends at a row, the other is inside it.
            Ordering::Less => {
                if self.offset == 0 {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            Ordering::Greater => {
                if o.offset == 0 {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
        }
    }

    pub fn json(&self) -> Value {
        let path: Vec<String> = self
            .path
            .iter()
            .map(|s| match (&s.key, s.row) {
                (Some(k), _) => k.to_string(),
                (None, true) => format!("row#{}", s.index),
                (None, false) => format!("#{}", s.index),
            })
            .collect();
        let offset = if self.offset == END {
            json!("end")
        } else {
            json!(self.offset)
        };
        json!({ "path": path.join(" > "), "offset": offset })
    }
}

/// What is selected: from the anchor, where the press was, to the focus, where the pointer is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Selection {
    pub anchor: Pos,
    pub focus: Pos,
}

impl Selection {
    /// The two ends, the earlier first.
    pub fn ordered(&self) -> (&Pos, &Pos) {
        if self.anchor.order(&self.focus) == Ordering::Greater {
            (&self.focus, &self.anchor)
        } else {
            (&self.anchor, &self.focus)
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor.order(&self.focus) == Ordering::Equal
    }
}

// ---- Graphemes ----

/// How many graphemes `text` has before byte `at`.
pub(crate) fn graphemes_before(text: &str, at: usize) -> usize {
    let at = at.min(text.len());
    if text.is_ascii() && !text.as_bytes().contains(&b'\r') {
        return at;
    }
    let (mut n, mut i) = (0, 0);
    while i < at {
        i = grapheme_after(text, i);
        n += 1;
    }
    n
}

/// The byte offset of grapheme `n` of `text` (its end when it has fewer).
pub(crate) fn byte_of_grapheme(text: &str, n: usize) -> usize {
    if n == END {
        return text.len();
    }
    if text.is_ascii() && !text.as_bytes().contains(&b'\r') {
        return n.min(text.len());
    }
    let mut i = 0;
    for _ in 0..n {
        if i >= text.len() {
            break;
        }
        i = grapheme_after(text, i);
    }
    i
}

// ---- Source alignment ----

/// Where each character of `plain` is in `src`, in bytes: `plain` is what is left of `src`
/// when the marks of Markdown are taken out, so its characters are in `src` in order. A space in
/// `plain` stands for any white space in `src`, which a soft break is. The last entry is the end
/// of the last character.
pub(crate) fn align(src: &str, plain: &str) -> Vec<usize> {
    let mut at = Vec::with_capacity(plain.chars().count() + 1);
    let mut s = src.char_indices().peekable();
    let mut end = 0;
    for c in plain.chars() {
        let mut found = None;
        while let Some(&(i, d)) = s.peek() {
            s.next();
            if d == c || (c.is_whitespace() && d.is_whitespace()) {
                found = Some((i, d.len_utf8()));
                break;
            }
        }
        match found {
            Some((i, len)) => {
                at.push(i);
                end = i + len;
            }
            None => at.push(end),
        }
    }
    at.push(end);
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(index: usize) -> Seg {
        Seg {
            key: None,
            index,
            row: false,
        }
    }

    fn pos(path: &[usize], offset: usize) -> Pos {
        Pos {
            path: path.iter().map(|&i| seg(i)).collect(),
            offset,
            chars: None,
        }
    }

    #[test]
    fn places_are_ordered_by_the_way_to_them_then_by_offset() {
        assert_eq!(pos(&[0, 2], 9).order(&pos(&[0, 3], 0)), Ordering::Less);
        assert_eq!(pos(&[1, 0], 0).order(&pos(&[0, 9], 9)), Ordering::Greater);
        assert_eq!(pos(&[0, 2], 3).order(&pos(&[0, 2], 3)), Ordering::Equal);
        assert_eq!(pos(&[0, 2], 3).order(&pos(&[0, 2], 4)), Ordering::Less);
    }

    #[test]
    fn the_start_of_a_row_is_before_what_is_in_it_and_its_end_after() {
        let inside = pos(&[0, 5, 1], 2);
        assert_eq!(pos(&[0, 5], 0).order(&inside), Ordering::Less);
        assert_eq!(pos(&[0, 5], END).order(&inside), Ordering::Greater);
        assert_eq!(inside.order(&pos(&[0, 5], 0)), Ordering::Greater);
        assert_eq!(inside.order(&pos(&[0, 5], END)), Ordering::Less);
    }

    #[test]
    fn graphemes_are_counted_as_a_person_counts_letters() {
        let t = "ae\u{301}x👍🏽y";
        assert_eq!(graphemes_before(t, 0), 0);
        assert_eq!(graphemes_before(t, "ae\u{301}".len()), 2);
        assert_eq!(graphemes_before(t, t.len()), 5);
        assert_eq!(byte_of_grapheme(t, 2), "ae\u{301}".len());
        assert_eq!(byte_of_grapheme(t, 99), t.len());
        assert_eq!(byte_of_grapheme(t, END), t.len());
        assert_eq!(byte_of_grapheme("abc", 2), 2);
    }

    #[test]
    fn ascii_crlf_keeps_cr_and_lf_as_one_grapheme() {
        // UAX #29 GB3: CR × LF must be one grapheme cluster even in pure-ASCII text.
        assert_eq!(graphemes_before("a\r\nb", 0), 0);
        assert_eq!(graphemes_before("a\r\nb", 1), 1);
        assert_eq!(graphemes_before("a\r\nb", 3), 2);
        assert_eq!(graphemes_before("a\r\nb", 4), 3);
        assert_eq!(
            graphemes_before("a\r\nb", 3),
            graphemes_before("a\r\né", 3),
            "ASCII fast path must match Unicode path for CRLF"
        );

        assert_eq!(byte_of_grapheme("a\r\nb", 0), 0);
        assert_eq!(byte_of_grapheme("a\r\nb", 1), 1);
        assert_eq!(byte_of_grapheme("a\r\nb", 2), 3);
        assert_eq!(byte_of_grapheme("a\r\nb", 3), 4);
        assert_eq!(
            byte_of_grapheme("a\r\nb", 2),
            byte_of_grapheme("a\r\né", 2),
            "ASCII fast path must not split CRLF"
        );

        assert_eq!(graphemes_before("\r\n", 2), 1);
        assert_eq!(byte_of_grapheme("\r\n", 1), 2);
        assert_eq!(graphemes_before("a\r\n\r\nb", 6), 4);
        assert_eq!(byte_of_grapheme("a\r\n\r\nb", 3), 5);
        // Standalone CR is still one grapheme.
        assert_eq!(graphemes_before("a\rb", 2), 2);
        assert_eq!(byte_of_grapheme("a\rb", 2), 2);
    }

    #[test]
    fn the_text_of_a_block_is_found_in_its_source_in_order() {
        let src = "a **bold** and [a link](https://x.y) end";
        let plain = "a bold and a link end";
        let at = align(src, plain);
        assert_eq!(at.len(), plain.chars().count() + 1);
        let from = |word: &str| at[plain.find(word).unwrap()];
        assert_eq!(&src[from("bold")..][..4], "bold");
        assert_eq!(&src[from("link")..][..4], "link");
        assert_eq!(*at.last().unwrap(), src.len());
    }

    #[test]
    fn a_soft_break_is_a_space_in_the_text_and_a_line_break_in_the_source() {
        let src = "one\ntwo";
        let at = align(src, "one two");
        assert_eq!(at[3], 3);
        assert_eq!(at[4], 4);
    }
}
