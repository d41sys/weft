//! What the system's text input protocol needs that the editing model does not speak: offsets
//! counted in UTF-16 code units, and the commands it sends for keys it does not take as text.
//!
//! An input method asks about and edits the text of a field by ranges of UTF-16 units (a letter
//! outside the first plane counts two, a letter with a mark added by a combining character counts
//! one for each part). The model counts bytes of UTF-8, so every range that comes in is mapped to
//! bytes, and every range that goes out is mapped back. A range is mapped on the boundaries of
//! characters, not of graphemes: an input method that rewrites only the mark of a letter has to
//! be able to name just the mark. What the model gives out as a selection or a caret is already
//! on a grapheme boundary, so what is told to an input method never splits one.

use std::ops::Range;

use crate::el::KeyEvent;

/// The UTF-16 offset of the byte offset `byte` of `s` (cut to the text; a place inside a
/// character is the start of it).
pub(crate) fn to_utf16(s: &str, byte: usize) -> usize {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if i >= byte {
            break;
        }
        units += c.len_utf16();
    }
    units
}

/// `to_utf16` for both ends of a range.
pub(crate) fn range_to_utf16(s: &str, r: Range<usize>) -> Range<usize> {
    to_utf16(s, r.start)..to_utf16(s, r.end)
}

/// The byte offset of the UTF-16 offset `unit` of `s`, on a character boundary. A place in the
/// middle of a character (between the halves of a surrogate pair) is the start of it, or, with
/// `up`, the end of it. Past the end it is the end.
pub(crate) fn from_utf16(s: &str, unit: usize, up: bool) -> usize {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units >= unit {
            return i;
        }
        units += c.len_utf16();
        if units > unit {
            return if up { i + c.len_utf8() } else { i };
        }
    }
    s.len()
}

/// The bytes of `s` a range of UTF-16 units covers: the start rounds down and the end rounds up
/// so that a range is never smaller than what it names. An empty range is a place, which
/// rounds down: a caret named in the middle of a character is before it.
pub(crate) fn range_from_utf16(s: &str, r: Range<usize>) -> Range<usize> {
    let start = from_utf16(s, r.start, false);
    if r.end <= r.start {
        return start..start;
    }
    let end = from_utf16(s, r.end, true);
    start..end.max(start)
}

/// The key a command of the system's text input protocol stands for (what `doCommandBySelector:`
/// is given: `deleteBackward:`, `moveLeft:`, `insertNewline:`). The same keys do the same in a
/// field whichever way they arrive. `None` for a command that is not known, which the window
/// passes on as the key that was pressed.
pub(crate) fn command_key(selector: &str) -> Option<KeyEvent> {
    let name = selector.strip_suffix(':').unwrap_or(selector);
    let (name, extend) = match name.strip_suffix("AndModifySelection") {
        Some(base) => (base, true),
        None => (name, false),
    };
    let mut ev = match name {
        "moveLeft" | "moveBackward" => KeyEvent::new("ArrowLeft"),
        "moveRight" | "moveForward" => KeyEvent::new("ArrowRight"),
        "moveUp" => KeyEvent::new("ArrowUp"),
        "moveDown" => KeyEvent::new("ArrowDown"),
        "moveWordLeft" | "moveWordBackward" => KeyEvent::new("ArrowLeft").alt(),
        "moveWordRight" | "moveWordForward" => KeyEvent::new("ArrowRight").alt(),
        "moveToBeginningOfLine" | "moveToLeftEndOfLine" => KeyEvent::new("ArrowLeft").cmd(),
        "moveToEndOfLine" | "moveToRightEndOfLine" => KeyEvent::new("ArrowRight").cmd(),
        "moveToBeginningOfParagraph" => KeyEvent::new("a").ctrl(),
        "moveToEndOfParagraph" => KeyEvent::new("e").ctrl(),
        "moveToBeginningOfDocument" => KeyEvent::new("ArrowUp").cmd(),
        "moveToEndOfDocument" => KeyEvent::new("ArrowDown").cmd(),
        "pageUp" => KeyEvent::new("PageUp"),
        "pageDown" => KeyEvent::new("PageDown"),
        _ if extend => return None,
        "deleteBackward" | "deleteBackwardByDecomposingPreviousCharacter" => {
            KeyEvent::new("Backspace")
        }
        "deleteForward" => KeyEvent::new("Delete"),
        "deleteWordBackward" => KeyEvent::new("Backspace").alt(),
        "deleteWordForward" => KeyEvent::new("Delete").alt(),
        "deleteToBeginningOfLine" => KeyEvent::new("Backspace").cmd(),
        "deleteToEndOfLine" => KeyEvent::new("Delete").cmd(),
        "insertNewline" | "insertParagraphSeparator" => KeyEvent::new("Enter"),
        "insertNewlineIgnoringFieldEditor" | "insertLineBreak" => KeyEvent::new("Enter").shift(),
        "insertTab" => KeyEvent::new("Tab"),
        "insertBacktab" => KeyEvent::new("Tab").shift(),
        "cancelOperation" => KeyEvent::new("Escape"),
        "selectAll" => KeyEvent::new("a").cmd(),
        "copy" => KeyEvent::new("c").cmd(),
        "cut" => KeyEvent::new("x").cmd(),
        "paste" => KeyEvent::new("v").cmd(),
        "undo" => KeyEvent::new("z").cmd(),
        "redo" => KeyEvent::new("z").cmd().shift(),
        _ => return None,
    };
    ev.mods.shift |= extend;
    Some(ev)
}

#[cfg(test)]
mod tests {
    use super::*;

    // a, a face outside the first plane, e with a combining acute, b.
    const TEXT: &str = "a\u{1F600}e\u{301}b";

    #[test]
    fn units_are_counted_in_utf16() {
        assert_eq!(to_utf16(TEXT, TEXT.len()), 1 + 2 + 2 + 1);
        assert_eq!(to_utf16("", 0), 0);
        assert_eq!(to_utf16(TEXT, 0), 0);
        assert_eq!(to_utf16(TEXT, 1), 1);
        assert_eq!(to_utf16(TEXT, 5), 3);
        assert_eq!(to_utf16(TEXT, 6), 4);
        assert_eq!(to_utf16(TEXT, 8), 5);
        assert_eq!(to_utf16(TEXT, 9), 6);
        assert_eq!(to_utf16(TEXT, 100), 6);
    }

    #[test]
    fn units_map_back_to_bytes() {
        assert_eq!(from_utf16(TEXT, 0, false), 0);
        assert_eq!(from_utf16(TEXT, 1, false), 1);
        assert_eq!(from_utf16(TEXT, 3, false), 5);
        assert_eq!(from_utf16(TEXT, 4, false), 6);
        assert_eq!(from_utf16(TEXT, 6, false), 9);
        assert_eq!(from_utf16(TEXT, 99, false), 9);
        // Between the halves of the face: its start going down, its end going up.
        assert_eq!(from_utf16(TEXT, 2, false), 1);
        assert_eq!(from_utf16(TEXT, 2, true), 5);
        // A combining mark alone can be named.
        assert_eq!(range_from_utf16(TEXT, 4..5), 6..8);
        // The face; the letter with its mark; all of it.
        assert_eq!(range_from_utf16(TEXT, 1..3), 1..5);
        assert_eq!(range_from_utf16(TEXT, 3..5), 5..8);
        assert_eq!(range_from_utf16(TEXT, 0..99), 0..9);
        // Half a face is the whole face, never nothing; a place in it is before it.
        assert_eq!(range_from_utf16(TEXT, 1..2), 1..5);
        assert_eq!(range_from_utf16(TEXT, 2..2), 1..1);
        assert_eq!(range_from_utf16(TEXT, 5..4), 8..8);
        assert_eq!(range_to_utf16(TEXT, 1..8), 1..5);
    }

    #[test]
    fn commands_are_the_keys_they_stand_for() {
        let k = |s: &str| command_key(s);
        assert_eq!(k("deleteBackward:"), Some(KeyEvent::new("Backspace")));
        assert_eq!(k("insertNewline:"), Some(KeyEvent::new("Enter")));
        assert_eq!(k("moveLeft:"), Some(KeyEvent::new("ArrowLeft")));
        assert_eq!(
            k("moveWordRightAndModifySelection:"),
            Some(KeyEvent::new("ArrowRight").alt().shift())
        );
        assert_eq!(
            k("moveToBeginningOfLine:"),
            Some(KeyEvent::new("ArrowLeft").cmd())
        );
        assert_eq!(k("cancelOperation:"), Some(KeyEvent::new("Escape")));
        assert_eq!(k("noop:"), None);
        assert_eq!(k("deleteBackwardAndModifySelection:"), None);
    }
}
