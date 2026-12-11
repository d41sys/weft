use super::*;

/// A buffer from a picture of it: `|` is the caret, `[..|]` or `[|..]` a selection with the caret
/// at its end or its start.
fn buf(picture: &str) -> EditBuffer {
    let (mut text, mut anchor, mut head) = (String::new(), None, None);
    for c in picture.chars() {
        match c {
            '[' => anchor = Some(text.len()),
            ']' => {}
            '|' => head = Some(text.len()),
            c => text.push(c),
        }
    }
    let mut b = EditBuffer::new(&text, true);
    let head = head.expect("a picture has a caret");
    let anchor = match (anchor, picture.find('[')) {
        // `[|..]`: the caret is at the start, so the anchor is at the `]`.
        (Some(start), Some(_)) if head == start => {
            let mut at = 0;
            let mut n = 0;
            for c in picture.chars() {
                match c {
                    '[' | '|' => {}
                    ']' => break,
                    c => {
                        n += c.len_utf8();
                        at = n;
                    }
                }
            }
            at
        }
        (Some(start), _) => start,
        (None, _) => head,
    };
    b.set_selection(anchor, head);
    b
}

/// The picture of a buffer, the inverse of `buf`.
fn show(b: &EditBuffer) -> String {
    let sel = b.selection();
    let t = b.text();
    if sel.is_empty() {
        return format!("{}|{}", &t[..sel.start], &t[sel.start..]);
    }
    let inner = &t[sel.clone()];
    let (open, close) = if b.head() == sel.end {
        ("[", "|]")
    } else {
        ("[|", "]")
    };
    format!("{}{open}{inner}{close}{}", &t[..sel.start], &t[sel.end..])
}

fn go(picture: &str, motion: Motion, extend: bool) -> String {
    let mut b = buf(picture);
    b.move_caret(motion, extend, None);
    show(&b)
}

fn back(picture: &str, unit: Unit) -> String {
    let mut b = buf(picture);
    b.delete_backward(unit, None);
    show(&b)
}

fn forward(picture: &str, unit: Unit) -> String {
    let mut b = buf(picture);
    b.delete_forward(unit, None);
    show(&b)
}

/// Text in cells of equal width, wrapped at `cols` columns: enough of a layout to move by lines.
struct Grid {
    lines: Vec<(usize, usize)>,
    text: String,
    cols: usize,
}

impl Grid {
    fn new(text: &str, cols: usize) -> Grid {
        let mut lines = Vec::new();
        let mut start = 0;
        for para in text.split('\n') {
            let mut at = 0;
            let chars: Vec<(usize, char)> = para.char_indices().collect();
            if chars.is_empty() {
                lines.push((start, start));
            }
            while at < chars.len() {
                let end = (at + cols).min(chars.len());
                let from = start + chars[at].0;
                let to = start + chars.get(end).map_or(para.len(), |c| c.0);
                lines.push((from, to));
                at = end;
            }
            start += para.len() + 1;
        }
        Grid {
            lines,
            text: text.to_string(),
            cols,
        }
    }

    fn col(&self, line: usize, offset: usize) -> usize {
        self.text[self.lines[line].0..offset].chars().count()
    }
}

impl LineNav for Grid {
    fn line_count(&self) -> usize {
        self.lines.len()
    }

    fn line_of(&self, offset: usize) -> usize {
        self.lines
            .iter()
            .rposition(|&(s, _)| s <= offset)
            .unwrap_or(0)
    }

    fn line_range(&self, line: usize) -> (usize, usize) {
        self.lines[line]
    }

    fn x_of(&self, offset: usize) -> f32 {
        self.col(self.line_of(offset), offset) as f32 * 10.0
    }

    fn offset_at(&self, line: usize, x: f32) -> usize {
        let (s, e) = self.lines[line];
        let want = (x / 10.0).round() as usize;
        let mut at = s;
        for _ in 0..want {
            match self.text[at..e].chars().next() {
                Some(c) => at += c.len_utf8(),
                None => break,
            }
        }
        at
    }

    fn page_lines(&self) -> usize {
        self.cols.min(2)
    }
}

#[test]
fn the_picture_helpers_round_trip() {
    for p in ["|", "a|b", "[ab|]c", "x[|ab]c", "[|a]"] {
        assert_eq!(show(&buf(p)), p);
    }
}

// ---- Movement ----

#[test]
fn caret_moves_by_grapheme_in_ascii() {
    assert_eq!(go("a|bc", Motion::Right, false), "ab|c");
    assert_eq!(go("a|bc", Motion::Left, false), "|abc");
    assert_eq!(go("|abc", Motion::Left, false), "|abc");
    assert_eq!(go("abc|", Motion::Right, false), "abc|");
    assert_eq!(go("a|bc", Motion::Right, true), "a[b|]c");
    assert_eq!(go("a|bc", Motion::Left, true), "[|a]bc");
}

#[test]
fn a_selection_collapses_to_the_side_the_arrow_points_to() {
    assert_eq!(go("a[bc|]d", Motion::Left, false), "a|bcd");
    assert_eq!(go("a[bc|]d", Motion::Right, false), "abc|d");
    assert_eq!(go("a[|bc]d", Motion::Right, false), "abc|d");
    // With Shift the head moves on from where it is.
    assert_eq!(go("a[bc|]d", Motion::Right, true), "a[bcd|]");
    assert_eq!(go("a[bc|]d", Motion::Left, true), "a[b|]cd");
}

#[test]
fn caret_moves_by_word() {
    assert_eq!(
        go("foo, bar  baz|", Motion::WordLeft, false),
        "foo, bar  |baz"
    );
    assert_eq!(
        go("foo, bar  |baz", Motion::WordLeft, false),
        "foo, |bar  baz"
    );
    assert_eq!(
        go("foo, |bar  baz", Motion::WordLeft, false),
        "|foo, bar  baz"
    );
    assert_eq!(
        go("|foo, bar  baz", Motion::WordRight, false),
        "foo|, bar  baz"
    );
    assert_eq!(
        go("foo|, bar  baz", Motion::WordRight, false),
        "foo, bar|  baz"
    );
    assert_eq!(
        go("foo, bar|  baz", Motion::WordRight, false),
        "foo, bar  baz|"
    );
    // From inside a word, to the start or the end of that word.
    assert_eq!(
        go("foo, b|ar  baz", Motion::WordLeft, false),
        "foo, |bar  baz"
    );
    assert_eq!(
        go("foo, b|ar  baz", Motion::WordRight, false),
        "foo, bar|  baz"
    );
    assert_eq!(
        go("foo, b|ar  baz", Motion::WordLeft, true),
        "foo, [|b]ar  baz"
    );
    assert_eq!(
        go("foo, b|ar  baz", Motion::WordRight, true),
        "foo, b[ar|]  baz"
    );
}

#[test]
fn a_word_keeps_its_apostrophe_and_digits() {
    assert_eq!(go("don't stop|", Motion::WordLeft, false), "don't |stop");
    assert_eq!(go("|don't stop", Motion::WordRight, false), "don't| stop");
    assert_eq!(go("|v2.5 beta", Motion::WordRight, false), "v2.5| beta");
}

#[test]
fn caret_moves_to_the_ends_of_the_paragraph_and_the_text() {
    assert_eq!(go("ab\nc|d\nef", Motion::LineStart, false), "ab\n|cd\nef");
    assert_eq!(go("ab\nc|d\nef", Motion::LineEnd, false), "ab\ncd|\nef");
    assert_eq!(go("ab\nc|d\nef", Motion::DocStart, false), "|ab\ncd\nef");
    assert_eq!(go("ab\nc|d\nef", Motion::DocEnd, false), "ab\ncd\nef|");
    assert_eq!(go("ab\nc|d\nef", Motion::DocStart, true), "[|ab\nc]d\nef");
    assert_eq!(go("ab\nc|d\nef", Motion::LineEnd, true), "ab\nc[d|]\nef");
}

#[test]
fn up_and_down_keep_the_column_across_short_lines() {
    let mut b = buf("abcd\nx\nabcd|");
    b.move_caret(Motion::Up, false, None);
    assert_eq!(show(&b), "abcd\nx|\nabcd");
    b.move_caret(Motion::Up, false, None);
    assert_eq!(show(&b), "abcd|\nx\nabcd");
    b.move_caret(Motion::Down, false, None);
    assert_eq!(show(&b), "abcd\nx|\nabcd");
    b.move_caret(Motion::Down, false, None);
    assert_eq!(show(&b), "abcd\nx\nabcd|");
    // Off the first and the last line, to the start and to the end.
    b.move_caret(Motion::Down, false, None);
    assert_eq!(show(&b), "abcd\nx\nabcd|");
    let mut b = buf("ab|c\nd");
    b.move_caret(Motion::Up, false, None);
    assert_eq!(show(&b), "|abc\nd");
    let mut b = buf("ab\nc|d");
    b.move_caret(Motion::Down, false, None);
    assert_eq!(show(&b), "ab\ncd|");
    let mut b = buf("ab|c\nde");
    b.move_caret(Motion::Down, true, None);
    assert_eq!(show(&b), "ab[c\nde|]");
}

#[test]
fn up_and_down_follow_wrapped_lines_and_keep_the_column() {
    let text = "abcdef\nxy\nabcdef";
    let g = Grid::new(text, 4);
    // Lines: abcd | ef | xy | abcd | ef
    assert_eq!(g.line_count(), 5);
    let mut b = EditBuffer::new(text, true);
    b.set_selection(3, 3);
    b.move_caret(Motion::Down, false, Some(&g));
    assert_eq!(show(&b), "abcdef|\nxy\nabcdef");
    b.move_caret(Motion::Down, false, Some(&g));
    assert_eq!(show(&b), "abcdef\nxy|\nabcdef");
    b.move_caret(Motion::Down, false, Some(&g));
    assert_eq!(show(&b), "abcdef\nxy\nabc|def");
    b.move_caret(Motion::Up, false, Some(&g));
    b.move_caret(Motion::Up, false, Some(&g));
    assert_eq!(show(&b), "abcdef|\nxy\nabcdef");
    b.move_caret(Motion::Up, false, Some(&g));
    assert_eq!(show(&b), "abc|def\nxy\nabcdef");
    b.move_caret(Motion::Up, false, Some(&g));
    assert_eq!(show(&b), "|abcdef\nxy\nabcdef");
    // A move sideways forgets the column.
    let mut b = EditBuffer::new(text, true);
    b.set_selection(3, 3);
    b.move_caret(Motion::Down, false, Some(&g));
    b.move_caret(Motion::Left, false, Some(&g));
    b.move_caret(Motion::Down, false, Some(&g));
    assert_eq!(show(&b), "abcdef\nx|y\nabcdef");
}

#[test]
fn line_start_and_end_with_a_layout_follow_the_visual_line() {
    let text = "abcdef\nxy";
    let g = Grid::new(text, 4);
    let mut b = EditBuffer::new(text, true);
    b.set_selection(5, 5);
    b.move_caret(Motion::LineStart, false, Some(&g));
    assert_eq!(b.head(), 4);
    b.move_caret(Motion::LineEnd, false, Some(&g));
    assert_eq!(b.head(), 6);
    b.set_selection(1, 1);
    b.move_caret(Motion::LineEnd, true, Some(&g));
    assert_eq!(b.selection(), 1..4);
    // Deleting to the start of the visual line: "ab" stays on the first, "x" goes from the second.
    b.set_selection(8, 8);
    b.delete_backward(Unit::Line, Some(&g));
    assert_eq!(show(&b), "abcdef\n|y");
    let mut b = EditBuffer::new(text, true);
    b.set_selection(4, 4);
    b.delete_forward(Unit::Line, Some(&g));
    assert_eq!(show(&b), "abcd|\nxy");
}

#[test]
fn pages_move_by_the_layouts_page() {
    let text = "a\nb\nc\nd\ne";
    let g = Grid::new(text, 4);
    let mut b = EditBuffer::new(text, true);
    b.set_selection(0, 0);
    b.move_caret(Motion::PageDown, false, Some(&g));
    assert_eq!(show(&b), "a\nb\n|c\nd\ne");
    b.move_caret(Motion::PageDown, false, Some(&g));
    assert_eq!(show(&b), "a\nb\nc\nd\n|e");
    b.move_caret(Motion::PageDown, false, Some(&g));
    assert_eq!(show(&b), "a\nb\nc\nd\ne|");
    b.move_caret(Motion::PageUp, false, Some(&g));
    assert_eq!(show(&b), "a\nb\n|c\nd\ne");
}

// ---- Graphemes ----

const PRECOMPOSED: &str = "ti\u{1EBF}ng Vi\u{1EC7}t";
const DECOMPOSED: &str = "tie\u{302}\u{301}ng Vie\u{323}\u{302}t";

#[test]
fn a_vietnamese_letter_is_one_step_precomposed_or_decomposed() {
    for text in [PRECOMPOSED, DECOMPOSED] {
        let n = text.graphemes(true).count();
        assert_eq!(n, 10, "{text:?}");
        let mut b = EditBuffer::new(text, false);
        let mut steps = 0;
        b.set_selection(0, 0);
        while b.head() < text.len() {
            b.move_caret(Motion::Right, false, None);
            steps += 1;
        }
        assert_eq!(steps, 10);
        for _ in 0..10 {
            b.move_caret(Motion::Left, false, None);
        }
        assert_eq!(b.head(), 0);
    }
}

#[test]
fn one_delete_removes_a_letter_with_its_marks() {
    for text in [PRECOMPOSED, DECOMPOSED] {
        // The letter after "ti".
        let mut b = EditBuffer::new(text, false);
        let at = text.grapheme_indices(true).nth(2).unwrap().0;
        let next = text.grapheme_indices(true).nth(3).unwrap().0;
        b.set_selection(next, next);
        b.delete_backward(Unit::Grapheme, None);
        assert_eq!(b.text(), format!("ti{}", &text[next..]));
        assert_eq!(b.head(), at);
        let mut b = EditBuffer::new(text, false);
        b.set_selection(at, at);
        b.delete_forward(Unit::Grapheme, None);
        assert_eq!(b.text(), format!("ti{}", &text[next..]));
        assert_eq!(b.head(), at);
    }
}

#[test]
fn a_caret_inside_a_letter_snaps_to_its_start() {
    let mut b = EditBuffer::new(DECOMPOSED, false);
    // Between the e and its first mark.
    b.set_selection(3, 3);
    assert_eq!(b.head(), 2);
    // In the middle of a two-byte letter.
    let mut b = EditBuffer::new(PRECOMPOSED, false);
    b.set_selection(3, 3);
    assert_eq!(b.head(), 2);
    b.set_selection(100, 100);
    assert_eq!(b.head(), PRECOMPOSED.len());
}

const FLAG: &str = "\u{1F1FB}\u{1F1F3}";
const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
const THUMB: &str = "\u{1F44D}\u{1F3FD}";
const KEYCAP: &str = "1\u{FE0F}\u{20E3}";

#[test]
fn an_emoji_sequence_is_one_step_and_one_delete() {
    for e in [FLAG, FAMILY, THUMB, KEYCAP] {
        let text = format!("a{e}b");
        let mut b = EditBuffer::new(&text, false);
        b.set_selection(1, 1);
        b.move_caret(Motion::Right, false, None);
        assert_eq!(b.head(), 1 + e.len(), "{e:?}");
        b.move_caret(Motion::Left, false, None);
        assert_eq!(b.head(), 1);
        b.set_selection(1 + e.len(), 1 + e.len());
        b.delete_backward(Unit::Grapheme, None);
        assert_eq!(b.text(), "ab", "{e:?}");
        let mut b = EditBuffer::new(&text, false);
        b.set_selection(1, 1);
        b.delete_forward(Unit::Grapheme, None);
        assert_eq!(b.text(), "ab", "{e:?}");
    }
}

#[test]
fn two_flags_in_a_row_are_two_steps() {
    let text = format!("{FLAG}{}", "\u{1F1EF}\u{1F1F5}");
    let mut b = EditBuffer::new(&text, false);
    b.set_selection(0, 0);
    b.move_caret(Motion::Right, false, None);
    assert_eq!(b.head(), FLAG.len());
    b.move_caret(Motion::Right, false, None);
    assert_eq!(b.head(), text.len());
}

#[test]
fn cjk_moves_and_deletes_one_character_at_a_time() {
    let text = "你好，世界";
    let mut b = EditBuffer::new(text, false);
    b.set_selection(0, 0);
    b.move_caret(Motion::Right, false, None);
    assert_eq!(b.head(), 3);
    b.move_caret(Motion::DocEnd, false, None);
    b.delete_backward(Unit::Grapheme, None);
    assert_eq!(b.text(), "你好，世");
    b.move_caret(Motion::Left, false, None);
    b.delete_forward(Unit::Grapheme, None);
    assert_eq!(b.text(), "你好，");
    assert_eq!(b.grapheme_index(b.head()), 3);
}

#[test]
fn cjk_words_are_found_and_selected() {
    let b = EditBuffer::new("你好 world", false);
    assert_eq!(&b.text()[b.word_range_at(1)], "你");
    assert_eq!(&b.text()[b.word_range_at(7)], "world");
    assert_eq!(&b.text()[b.word_range_at(6)], " ");
}

#[test]
fn indices_count_graphemes() {
    let text = format!("a{FAMILY}{DECOMPOSED}");
    let mut b = EditBuffer::new(&text, false);
    b.set_selection(1, 1 + FAMILY.len());
    assert_eq!(b.selection_graphemes(), 1..2);
    b.select_all();
    assert_eq!(b.selection_graphemes(), 0..12);
    assert_eq!(b.grapheme_index(text.len()), 12);
}

// ---- Deleting ----

#[test]
fn backspace_and_delete_remove_a_grapheme_or_the_selection() {
    assert_eq!(back("ab|c", Unit::Grapheme), "a|c");
    assert_eq!(back("|abc", Unit::Grapheme), "|abc");
    assert_eq!(back("a[bc|]d", Unit::Grapheme), "a|d");
    assert_eq!(back("a[|bc]d", Unit::Grapheme), "a|d");
    assert_eq!(forward("a|bc", Unit::Grapheme), "a|c");
    assert_eq!(forward("abc|", Unit::Grapheme), "abc|");
    assert_eq!(forward("a[bc|]d", Unit::Grapheme), "a|d");
    // A selection is what is deleted whatever the unit.
    assert_eq!(back("a[bc|]d", Unit::Word), "a|d");
    assert_eq!(forward("a[bc|]d", Unit::Line), "a|d");
}

#[test]
fn delete_by_word_goes_to_the_edge_of_the_word() {
    assert_eq!(back("foo bar|", Unit::Word), "foo |");
    assert_eq!(back("foo ba|r", Unit::Word), "foo |r");
    assert_eq!(back("foo |bar", Unit::Word), "|bar");
    assert_eq!(back("|foo", Unit::Word), "|foo");
    assert_eq!(forward("|foo bar", Unit::Word), "| bar");
    assert_eq!(forward("fo|o bar", Unit::Word), "fo| bar");
    assert_eq!(forward("foo| bar", Unit::Word), "foo|");
    assert_eq!(forward("foo bar|", Unit::Word), "foo bar|");
}

#[test]
fn delete_by_line_goes_to_the_edge_of_the_paragraph() {
    assert_eq!(back("ab\ncd|ef", Unit::Line), "ab\n|ef");
    assert_eq!(forward("ab\nc|def", Unit::Line), "ab\nc|");
    // At the edge, it takes the line break.
    assert_eq!(back("ab\n|cd", Unit::Line), "ab|cd");
    assert_eq!(forward("ab|\ncd", Unit::Line), "ab|cd");
}

#[test]
fn cut_takes_the_selection_and_copy_leaves_it() {
    let mut b = buf("a[bc|]d");
    assert_eq!(b.copy().as_deref(), Some("bc"));
    assert_eq!(b.text(), "abcd");
    assert_eq!(b.cut().as_deref(), Some("bc"));
    assert_eq!(show(&b), "a|d");
    assert_eq!(b.cut(), None);
    assert_eq!(b.copy(), None);
    assert!(b.undo());
    assert_eq!(show(&b), "a[bc|]d");
}

// ---- Inserting ----

#[test]
fn typing_inserts_at_the_caret_and_replaces_a_selection() {
    let mut b = buf("ab|c");
    b.insert("X", 0.0);
    assert_eq!(show(&b), "abX|c");
    let mut b = buf("a[bc|]d");
    b.insert("XY", 0.0);
    assert_eq!(show(&b), "aXY|d");
    let mut b = buf("a[|bc]d");
    b.insert("", 0.0);
    assert_eq!(show(&b), "a[|bc]d");
}

#[test]
fn newlines_become_spaces_in_a_single_line_buffer() {
    let mut b = EditBuffer::new("", false);
    b.insert("one\ntwo\r\nthree\rfour", 0.0);
    assert_eq!(b.text(), "one two three four");
    let mut b = EditBuffer::new("", true);
    b.insert("one\ntwo\r\nthree\rfour", 0.0);
    assert_eq!(b.text(), "one\ntwo\nthree\nfour");
    let b = EditBuffer::new("a\nb", false);
    assert_eq!(b.text(), "a b");
}

#[test]
fn max_len_counts_graphemes_and_cuts_what_does_not_fit() {
    let mut b = EditBuffer::new("", false);
    b.set_max_len(Some(3));
    b.insert("ab", 0.0);
    b.insert("cdef", 0.0);
    assert_eq!(b.text(), "abc");
    b.insert("g", 0.0);
    assert_eq!(b.text(), "abc");
    // A family is one grapheme, a letter with marks is one.
    let mut b = EditBuffer::new("", false);
    b.set_max_len(Some(3));
    b.insert(FAMILY, 0.0);
    b.insert(DECOMPOSED, 0.0);
    assert_eq!(b.text(), format!("{FAMILY}ti"));
    // Never in the middle of one.
    let mut b = EditBuffer::new("", false);
    b.set_max_len(Some(2));
    b.insert(&format!("a{FAMILY}{FAMILY}"), 0.0);
    assert_eq!(b.text(), format!("a{FAMILY}"));
    // What a selection replaces is given back.
    let mut b = EditBuffer::new("abc", false);
    b.set_max_len(Some(3));
    b.set_selection(0, 2);
    b.insert("xyz", 0.0);
    assert_eq!(b.text(), "xyc");
}

// ---- Undo ----

#[test]
fn undo_and_redo_round_trip() {
    let mut b = EditBuffer::new("", true);
    for (i, c) in "hello".chars().enumerate() {
        b.insert(&c.to_string(), i as f64 * 0.1);
    }
    assert_eq!(b.text(), "hello");
    assert!(b.undo());
    assert_eq!(show(&b), "|");
    assert!(!b.can_undo());
    assert!(b.can_redo());
    assert!(b.redo());
    assert_eq!(show(&b), "hello|");
    assert!(!b.redo());
    assert!(b.undo());
    assert!(b.redo());
    assert!(b.undo());
    assert_eq!(b.text(), "");
}

#[test]
fn typing_a_word_after_a_pause_is_a_new_step() {
    let mut b = EditBuffer::new("", true);
    for (i, c) in "hello".chars().enumerate() {
        b.insert(&c.to_string(), i as f64 * 0.1);
    }
    for (i, c) in "world".chars().enumerate() {
        b.insert(&c.to_string(), 3.0 + i as f64 * 0.1);
    }
    assert_eq!(b.text(), "helloworld");
    b.undo();
    assert_eq!(b.text(), "hello");
    b.undo();
    assert_eq!(b.text(), "");
}

#[test]
fn a_space_starts_a_new_step_for_the_next_word() {
    let mut b = EditBuffer::new("", true);
    for (i, c) in "one two three".chars().enumerate() {
        b.insert(&c.to_string(), i as f64 * 0.05);
    }
    b.undo();
    assert_eq!(b.text(), "one two");
    b.undo();
    assert_eq!(b.text(), "one");
    b.undo();
    assert_eq!(b.text(), "");
}

#[test]
fn a_move_or_a_delete_ends_the_typing_step() {
    let mut b = EditBuffer::new("", true);
    b.insert("a", 0.0);
    b.insert("b", 0.1);
    b.move_caret(Motion::Left, false, None);
    b.move_caret(Motion::Right, false, None);
    b.insert("c", 0.2);
    assert_eq!(b.text(), "abc");
    b.undo();
    assert_eq!(b.text(), "ab");
    b.insert("c", 0.3);
    b.delete_backward(Unit::Grapheme, None);
    b.insert("d", 0.4);
    b.undo();
    assert_eq!(b.text(), "ab");
    b.undo();
    assert_eq!(b.text(), "abc");
}

#[test]
fn undo_brings_back_the_text_and_the_selection() {
    let mut b = buf("a[bc|]d");
    b.insert("X", 0.0);
    assert_eq!(show(&b), "aX|d");
    b.undo();
    assert_eq!(show(&b), "a[bc|]d");
    b.redo();
    assert_eq!(show(&b), "aX|d");
    // A new edit clears what could have been redone.
    b.undo();
    b.insert("Y", 1.0);
    assert!(!b.can_redo());
}

#[test]
fn a_paste_and_a_delete_are_each_a_step() {
    let mut b = EditBuffer::new("", true);
    b.insert("one two", 0.0);
    b.insert(" three", 0.1);
    b.delete_backward(Unit::Word, None);
    assert_eq!(b.text(), "one two ");
    b.undo();
    assert_eq!(b.text(), "one two three");
    b.undo();
    assert_eq!(b.text(), "one two");
    b.undo();
    assert_eq!(b.text(), "");
}

#[test]
fn history_is_bounded() {
    let mut b = EditBuffer::new("", true);
    for i in 0..(MAX_UNDO + 50) {
        b.insert("x\n", i as f64 * 10.0);
    }
    let mut n = 0;
    while b.undo() {
        n += 1;
    }
    assert_eq!(n, MAX_UNDO);
}

// ---- Selecting ----

#[test]
fn select_all_words_and_paragraphs() {
    let mut b = buf("ab |cd ef\ngh");
    b.select_all();
    assert_eq!(show(&b), "[ab cd ef\ngh|]");
    b.select_word_at(4);
    assert_eq!(show(&b), "ab [cd|] ef\ngh");
    b.select_word_at(2);
    assert_eq!(show(&b), "ab[ |]cd ef\ngh");
    b.select_paragraph_at(4);
    assert_eq!(show(&b), "[ab cd ef|]\ngh");
    b.select_paragraph_at(11);
    assert_eq!(show(&b), "ab cd ef\n[gh|]");
    // Past the end, the last word.
    b.select_word_at(100);
    assert_eq!(show(&b), "ab cd ef\n[gh|]");
}

#[test]
fn a_selection_is_snapped_to_graphemes_and_clamped() {
    let mut b = EditBuffer::new(&format!("a{FAMILY}b"), false);
    b.set_selection(2, 100);
    assert_eq!(b.selection(), 1..b.text().len());
    assert_eq!(b.anchor(), 1);
    assert_eq!(b.head(), b.text().len());
}

// ---- Composition ----

#[test]
fn a_preedit_is_drawn_at_the_caret_and_is_not_text() {
    let mut b = buf("ab|cd");
    let rev = b.revision();
    b.set_preedit("tiế", Some(0.."tiế".len()));
    assert_eq!(b.text(), "abcd");
    assert_eq!(b.display_text(), "abtiếcd");
    assert_eq!(b.preedit_range(), Some(2..2 + "tiế".len()));
    assert_eq!(b.preedit_cursor(), Some(2..2 + "tiế".len()));
    assert!(b.is_composing());
    assert_eq!(b.preedit_text(), Some("tiế"));
    assert_eq!(b.revision(), rev);
    assert_eq!(b.to_display(1), 1);
    assert_eq!(b.to_display(2), 2);
    assert_eq!(b.to_display(3), 3 + "tiế".len());
    b.clear_preedit();
    assert_eq!(b.display_text(), "abcd");
    assert!(!b.is_composing());
    assert_eq!(b.preedit_range(), None);
}

#[test]
fn a_preedit_takes_the_place_of_the_selection_and_cancelling_gives_it_back() {
    let mut b = buf("a[bc|]d");
    b.set_preedit("X", None);
    assert_eq!(b.display_text(), "aXd");
    assert_eq!(b.preedit_range(), Some(1..2));
    assert_eq!(b.to_display(0), 0);
    assert_eq!(b.to_display(1), 1);
    assert_eq!(b.to_display(2), 1);
    assert_eq!(b.to_display(3), 2);
    assert_eq!(b.to_display(4), 3);
    b.set_preedit("", None);
    assert_eq!(b.display_text(), "abcd");
    assert_eq!(show(&b), "a[bc|]d");
    b.set_preedit("Y", None);
    b.insert("tiếng", 0.0);
    assert_eq!(show(&b), "atiếng|d");
    assert!(!b.is_composing());
}

#[test]
fn a_preedit_cursor_is_clamped_to_the_preedit() {
    let mut b = buf("|");
    b.set_preedit("ế", Some(1..50));
    let c = b.preedit_cursor().unwrap();
    assert!(c.start <= c.end && c.end <= "ế".len());
    assert!(b.display_text().is_char_boundary(c.start));
}

#[test]
fn a_preedit_can_stand_in_for_letters_that_are_already_in_the_text() {
    let mut b = buf("Vie|t");
    // The input method marks "Vie" again with a rewritten word.
    b.set_preedit_over(0..3, "Viê", Some(0..4));
    assert_eq!(b.text(), "Viet");
    assert_eq!(b.display_text(), "Viêt");
    assert_eq!(b.preedit_over(), Some(0..3));
    assert_eq!(b.preedit_range(), Some(0..4));
    assert_eq!(b.preedit_cursor(), Some(0..4));
    assert_eq!(b.to_display(0), 0);
    assert_eq!(b.to_display(2), 0);
    assert_eq!(b.to_display(3), 4);
    assert_eq!(b.to_display(4), 5);
    // Display places go back to the text: a place inside the composition is one of its edges.
    assert_eq!(b.from_display(4..5), 3..4);
    assert_eq!(b.from_display(1..3), 0..3);
    assert_eq!(b.from_display(0..0), 0..0);
    b.clear_preedit();
    assert_eq!(b.display_text(), "Viet");
}

#[test]
fn a_range_is_replaced_as_one_undoable_change() {
    let mut b = buf("Vie|t");
    b.replace_range(2..3, "ệ", 0.0);
    assert_eq!(show(&b), "Việ|t");
    b.replace_range(0..0, "", 0.0);
    assert_eq!(b.text(), "Việt");
    // Deleting a range.
    b.replace_range(2..5, "", 0.0);
    assert_eq!(b.text(), "Vit");
    assert!(b.undo());
    assert_eq!(b.text(), "Việt");
    assert!(b.undo());
    assert_eq!(b.text(), "Viet");
    // A range inside a character is moved back to its start; one past the end is cut.
    b.replace_range(3..100, "!", 0.0);
    assert_eq!(b.text(), "Vie!");
}

// ---- A text set from outside ----

#[test]
fn a_different_text_from_outside_is_adopted_with_the_caret_kept() {
    let mut b = EditBuffer::new("", false);
    for (i, c) in "hello".chars().enumerate() {
        b.insert(&c.to_string(), i as f64 * 0.1);
        let upper = b.text().to_uppercase();
        b.adopt(&upper);
    }
    assert_eq!(show(&b), "HELLO|");
    // Typed in the middle: the caret is after what was typed.
    b.set_selection(2, 2);
    b.insert("x", 1.0);
    assert_eq!(show(&b), "HEx|LLO");
    assert!(b.adopt("HEX LLO".replace(' ', "").as_str()));
    assert_eq!(show(&b), "HEX|LLO");
    // The history survived, and holds what was typed.
    assert!(b.undo());
    assert_eq!(show(&b), "HE|LLO");
}

#[test]
fn undo_still_removes_what_was_typed_when_the_text_is_changed_from_outside_as_it_goes() {
    let mut b = EditBuffer::new("", false);
    for (i, c) in "abc".chars().enumerate() {
        b.insert(&c.to_string(), i as f64 * 0.1);
        let upper = b.text().to_uppercase();
        b.adopt(&upper);
    }
    assert_eq!(b.text(), "ABC");
    assert!(b.undo());
    assert_eq!(b.text(), "");
    assert!(b.redo());
    assert_eq!(b.text(), "ABC");
}

#[test]
fn a_change_elsewhere_clears_the_history() {
    // Inside what the last edit inserted, the history stays and is patched.
    let mut b = EditBuffer::new("", false);
    b.insert("hello", 0.0);
    assert!(b.adopt("jello"));
    assert!(b.undo());
    assert_eq!(show(&b), "|");
    // Outside it, there is nothing the old steps could be applied to.
    let mut b = EditBuffer::new("", false);
    b.insert("hello", 0.0);
    b.insert(" world", 0.1);
    assert!(b.adopt("jello world"));
    assert!(!b.can_undo());
    assert_eq!(show(&b), "jello world|");
    let mut b = EditBuffer::new("", false);
    b.insert("hello", 0.0);
    assert!(b.adopt(""));
    assert_eq!(show(&b), "|");
    assert!(!b.can_undo());
    assert!(!b.adopt(""));
}

#[test]
fn an_adopted_text_keeps_the_selection_on_what_did_not_change() {
    let mut b = buf("one [two|] three");
    assert!(b.adopt("one two three, four"));
    assert_eq!(show(&b), "one [two|] three, four");
    assert!(b.adopt("zero one two three, four"));
    assert_eq!(show(&b), "zero one [two|] three, four");
    // A caret inside what was replaced goes to the end of the replacement.
    let mut b = buf("ab|cd");
    assert!(b.adopt("aXYZd"));
    assert_eq!(show(&b), "aXYZ|d");
    // A shorter text clamps.
    let mut b = buf("abcdef|");
    assert!(b.adopt("ab"));
    assert_eq!(show(&b), "ab|");
}

#[test]
fn an_adopted_text_is_cut_at_a_character_and_snapped_to_a_grapheme() {
    let mut b = EditBuffer::new("e\u{301}x", false);
    b.set_selection(3, 3);
    assert!(b.adopt("e\u{302}x"));
    assert!(b.text().is_char_boundary(b.head()));
    assert_eq!(b.head(), 3);
    // A text that differs only by a newline in a single-line buffer is the same text.
    let mut b = EditBuffer::new("a b", false);
    assert!(!b.adopt("a\nb"));
}

#[test]
fn adopting_drops_a_composition() {
    let mut b = buf("ab|");
    b.set_preedit("x", None);
    assert!(b.adopt("abc"));
    assert!(!b.is_composing());
}

// ---- Typing text and boundaries ----

#[test]
fn typed_text_is_grouped_as_if_keys_made_it() {
    let mut b = EditBuffer::new("", true);
    b.type_text("one two", 0.0);
    assert_eq!(b.text(), "one two");
    b.undo();
    assert_eq!(b.text(), "one");
    b.undo();
    assert_eq!(b.text(), "");
    // A letter with its marks, and a family, go in whole.
    b.type_text(&format!("{DECOMPOSED}{FAMILY}"), 9.0);
    assert_eq!(b.grapheme_index(b.text().len()), 11);
    let mut b = EditBuffer::new("", false);
    b.set_max_len(Some(2));
    b.type_text(&format!("{FAMILY}{FLAG}{THUMB}"), 0.0);
    assert_eq!(b.text(), format!("{FAMILY}{FLAG}"));
}

#[test]
fn boundaries_are_found_in_any_text() {
    let t = format!("a{FAMILY}e\u{301}");
    assert_eq!(grapheme_start(&t, 0), 0);
    assert_eq!(grapheme_start(&t, 5), 1);
    assert_eq!(grapheme_start(&t, 1000), t.len());
    assert_eq!(grapheme_after(&t, 0), 1);
    assert_eq!(grapheme_after(&t, 1), 1 + FAMILY.len());
    assert_eq!(grapheme_after(&t, t.len()), t.len());
    assert_eq!(grapheme_before(&t, t.len()), 1 + FAMILY.len());
    assert_eq!(grapheme_before(&t, 1), 0);
    assert_eq!(grapheme_before(&t, 0), 0);
}

#[test]
fn a_replacement_made_alone_is_not_joined_by_the_typing_after_it() {
    // The word is mended with one letter, then a letter is typed at once: with the grouping of
    // typing the two would be one step, so undo would take back both.
    let mut b = buf("q|");
    b.replace_range_alone(0..1, "a", 0.0);
    b.insert("b", 0.1);
    assert_eq!(b.text(), "ab");
    b.undo();
    assert_eq!(b.text(), "a");
    b.undo();
    assert_eq!(b.text(), "q");
}

// ---- A secure buffer (a password) ----

fn secure(picture: &str) -> EditBuffer {
    let mut b = buf(picture);
    b.set_secure(true);
    b
}

#[test]
fn a_secure_buffer_neither_copies_nor_cuts() {
    let mut b = secure("[one two|]");
    assert_eq!(b.copy(), None);
    assert_eq!(b.cut(), None);
    assert_eq!(b.display_text(), "one two", "and a cut takes nothing out");
    let mut open = buf("[one two|]");
    assert_eq!(open.copy().as_deref(), Some("one two"));
    assert_eq!(open.cut().as_deref(), Some("one two"));
}

#[test]
fn a_secure_buffer_has_no_words() {
    let b = secure("one two|");
    assert_eq!(b.word_range_at(5), 0..7, "a double click takes all of it");
    let mut b = secure("one |two");
    b.move_caret(Motion::WordLeft, false, None);
    assert_eq!(
        b.selection(),
        0..0,
        "to the start, not to the start of a word"
    );
    let mut b = secure("one |two");
    b.move_caret(Motion::WordRight, false, None);
    assert_eq!(b.selection(), 7..7);
}

// ---- Visual movement ----

/// One line of ASCII drawn right to left: the first letter is at the right end.
struct Mirrored(String);

impl LineNav for Mirrored {
    fn line_count(&self) -> usize {
        1
    }
    fn line_of(&self, _: usize) -> usize {
        0
    }
    fn line_range(&self, _: usize) -> (usize, usize) {
        (0, self.0.len())
    }
    fn x_of(&self, offset: usize) -> f32 {
        (self.0.len() - offset) as f32 * 10.0
    }
    fn offset_at(&self, _: usize, x: f32) -> usize {
        self.0.len() - ((x / 10.0).round() as usize).min(self.0.len())
    }
    fn page_lines(&self) -> usize {
        1
    }
    fn visual_step(&self, offset: usize, right: bool) -> Option<usize> {
        if right {
            offset.checked_sub(1)
        } else {
            (offset < self.0.len()).then_some(offset + 1)
        }
    }
    fn rtl_at(&self, _: usize) -> bool {
        true
    }
}

fn go_visual(picture: &str, motion: Motion, extend: bool) -> String {
    let mut b = buf(picture);
    let nav = Mirrored(b.text().to_string());
    b.move_caret(motion, extend, Some(&nav));
    show(&b)
}

#[test]
fn a_step_to_the_right_in_a_mirrored_line_goes_back_in_the_text() {
    assert_eq!(go_visual("ab|c", Motion::VisualRight, false), "a|bc");
    assert_eq!(go_visual("ab|c", Motion::VisualLeft, false), "abc|");
    assert_eq!(
        go_visual("|abc", Motion::VisualRight, false),
        "|abc",
        "nothing further right"
    );
    assert_eq!(go_visual("abc|", Motion::VisualLeft, false), "abc|");
    assert_eq!(go_visual("ab|c", Motion::VisualRight, true), "a[|b]c");
}

#[test]
fn without_a_layout_a_visual_step_is_a_logical_one() {
    assert_eq!(go("a|bc", Motion::VisualRight, false), "ab|c");
    assert_eq!(go("a|bc", Motion::VisualLeft, false), "|abc");
}

#[test]
fn a_selection_collapses_to_the_end_of_it_on_the_side_of_the_key() {
    // In a mirrored line the start of the text is at the right.
    assert_eq!(go_visual("a[bc|]", Motion::VisualRight, false), "a|bc");
    assert_eq!(go_visual("a[bc|]", Motion::VisualLeft, false), "abc|");
    assert_eq!(go("a[bc|]", Motion::VisualLeft, false), "a|bc");
    assert_eq!(go("a[bc|]", Motion::VisualRight, false), "abc|");
}

#[test]
fn words_and_line_ends_follow_the_direction_of_the_paragraph() {
    let mut b = buf("one |two three");
    let nav = Mirrored(b.text().to_string());
    b.move_caret(Motion::VisualWordLeft, false, Some(&nav));
    assert_eq!(
        show(&b),
        "one two| three",
        "left is later in a right-to-left paragraph"
    );
    b.move_caret(Motion::VisualWordRight, false, Some(&nav));
    assert_eq!(show(&b), "one |two three");
    b.move_caret(Motion::LineLeft, false, Some(&nav));
    assert_eq!(show(&b), "one two three|");
    b.move_caret(Motion::LineRight, false, Some(&nav));
    assert_eq!(show(&b), "|one two three");
    let mut b = buf("one |two three");
    b.move_caret(Motion::VisualWordLeft, false, None);
    assert_eq!(show(&b), "|one two three");
    b.move_caret(Motion::LineRight, false, None);
    assert_eq!(show(&b), "one two three|");
}

#[test]
fn wiping_zeroes_the_text_and_what_undo_remembers_of_it() {
    let mut b = EditBuffer::new("", false);
    b.set_secure(true);
    b.type_text("hunter2 correct horse", 0.0);
    b.set_selection(0, 7);
    b.type_text("x", 5.0);
    let cap_before = b.text.capacity();
    let remembered = b
        .undo
        .iter()
        .any(|e| e.removed.contains("hunter2") || e.inserted.contains("hunter"));
    assert!(remembered, "undo keeps what was typed");
    b.wipe();
    assert_eq!(b.text(), "");
    assert!(b.undo.is_empty() && b.redo.is_empty());
    assert!(b.preedit.is_none());
    // Capacity was wiped in place without reallocating.
    assert_eq!(b.text.capacity(), cap_before);
}

// ---- Marks ----

/// "hi @Ada and a.png ok" with the mention and the file as marks.
fn marked() -> EditBuffer {
    let mut b = EditBuffer::new("hi @Ada and a.png ok", true);
    let ada = b.text().find("@Ada").unwrap();
    let file = b.text().find("a.png").unwrap();
    assert!(b.set_marks(&[
        Mark::new(file..file + 5, "file", "/tmp/a.png"),
        Mark::new(ada..ada + 4, "mention", "U12"),
    ]));
    b
}

#[test]
fn marks_are_kept_in_order_and_bad_ones_are_dropped() {
    let mut b = marked();
    assert_eq!(b.marks()[0].range, 3..7);
    assert_eq!(b.marks()[1].range, 12..17);
    // Empty, overlapping and outside the text.
    b.set_marks(&[
        Mark::new(2..2, "x", ""),
        Mark::new(0..5, "a", ""),
        Mark::new(3..8, "b", ""),
        Mark::new(30..40, "c", ""),
    ]);
    assert_eq!(b.marks().len(), 1);
    assert_eq!(b.marks()[0].kind, "a");
    let same: Vec<Mark> = b.marks().to_vec();
    assert!(!b.set_marks(&same), "the same marks change nothing");
}

#[test]
fn the_caret_goes_over_a_mark_and_never_into_it() {
    let mut b = marked();
    b.set_selection(3, 3);
    b.move_caret(Motion::Right, false, None);
    assert_eq!(b.head(), 7);
    b.move_caret(Motion::Left, false, None);
    assert_eq!(b.head(), 3);
    // A press inside goes to the nearer end.
    b.set_selection(4, 4);
    assert_eq!(b.head(), 3);
    b.set_selection(6, 6);
    assert_eq!(b.head(), 7);
}

#[test]
fn a_word_move_takes_a_mark_as_one_word() {
    let mut b = marked();
    b.set_selection(7, 7);
    b.move_caret(Motion::WordLeft, false, None);
    assert_eq!(b.head(), 3);
    b.move_caret(Motion::WordRight, false, None);
    assert_eq!(b.head(), 7);
    b.set_selection(3, 3);
    b.move_caret(Motion::WordRight, false, None);
    assert_eq!(b.head(), 7);
}

#[test]
fn backspace_and_delete_take_the_whole_mark() {
    let mut b = marked();
    b.set_selection(7, 7);
    b.delete_backward(Unit::Grapheme, None);
    assert_eq!(b.text(), "hi  and a.png ok");
    assert_eq!(b.head(), 3);
    assert_eq!(b.marks().len(), 1);
    assert_eq!(
        b.marks()[0].range,
        8..13,
        "the other mark moved with the text"
    );

    let mut b = marked();
    b.set_selection(3, 3);
    b.delete_forward(Unit::Grapheme, None);
    assert_eq!(b.text(), "hi  and a.png ok");

    let mut b = marked();
    b.set_selection(7, 7);
    b.delete_backward(Unit::Word, None);
    assert_eq!(b.text(), "hi  and a.png ok");
}

#[test]
fn a_selection_that_touches_a_mark_holds_all_of_it() {
    let mut b = marked();
    b.set_selection(1, 5);
    assert_eq!(b.selection(), 1..7);
    b.set_selection(5, 1);
    assert_eq!((b.anchor(), b.head()), (7, 1));
    // Shift+Right from before the mark takes it whole.
    b.set_selection(2, 2);
    b.move_caret(Motion::Right, true, None);
    b.move_caret(Motion::Right, true, None);
    assert_eq!(b.selection(), 2..7);
    // Typing over a selection that cuts a mark replaces the mark.
    b.set_selection(5, 9);
    b.insert("X", 0.0);
    assert_eq!(b.text(), "hi Xnd a.png ok");
    assert_eq!(b.marks().len(), 1);
}

#[test]
fn a_double_click_on_a_mark_selects_it() {
    let mut b = marked();
    b.select_word_at(5);
    assert_eq!(b.selection(), 3..7);
}

#[test]
fn text_typed_beside_a_mark_is_not_in_it() {
    let mut b = marked();
    b.set_selection(7, 7);
    b.insert("!", 0.0);
    assert_eq!(b.text(), "hi @Ada! and a.png ok");
    assert_eq!(b.marks()[0].range, 3..7);
    assert_eq!(b.marks()[1].range, 13..18);
    b.set_selection(3, 3);
    b.insert("-", 1.0);
    assert_eq!(b.marks()[0].range, 4..8);
}

#[test]
fn copy_gives_the_payload_of_a_mark_it_holds_whole() {
    let mut b = marked();
    b.select_all();
    assert_eq!(b.copy().unwrap(), "hi U12 and /tmp/a.png ok");
    // Half of a mark cannot be selected, so the copy has its payload.
    b.set_selection(0, 5);
    assert_eq!(b.copy().unwrap(), "hi U12");
    assert_eq!(b.cut().unwrap(), "hi U12");
    assert_eq!(b.text(), " and a.png ok");
    // A mark with no payload copies its bytes.
    let mut p = EditBuffer::new("see @x", true);
    p.set_marks(&[Mark::new(4..6, "mention", "")]);
    p.select_all();
    assert_eq!(p.copy().unwrap(), "see @x");
}

#[test]
fn marks_survive_undo_and_redo() {
    let mut b = marked();
    b.set_selection(7, 7);
    b.delete_backward(Unit::Grapheme, None);
    assert_eq!(b.marks().len(), 1);
    assert!(b.undo());
    assert_eq!(b.text(), "hi @Ada and a.png ok");
    assert_eq!(b.marks().len(), 2);
    assert_eq!(b.marks()[0].payload, "U12");
    assert!(b.redo());
    assert_eq!(b.marks().len(), 1);
    // A mark that was put in is taken out by one undo, and comes back with one redo.
    let mut b = EditBuffer::new("hello ", true);
    assert!(b.insert_mark("@Bo", Mark::new(0..0, "mention", "U7"), 0.0));
    assert_eq!(b.text(), "hello @Bo");
    assert_eq!(b.marks()[0].range, 6..9);
    assert_eq!(b.head(), 9);
    assert!(b.undo());
    assert_eq!((b.text(), b.marks().len()), ("hello ", 0));
    assert!(b.redo());
    assert_eq!((b.text(), b.marks().len()), ("hello @Bo", 1));
}

#[test]
fn text_set_from_outside_drops_the_marks_it_changes_and_moves_the_rest() {
    let mut b = marked();
    assert!(b.adopt("hey @Ada and a.png ok"));
    assert_eq!(b.marks().len(), 2);
    assert_eq!(b.marks()[0].range, 4..8);
    assert!(b.adopt("hey @Adx and a.png ok"));
    assert_eq!(b.marks().len(), 1);
    assert_eq!(b.marks()[0].kind, "file");
    b.set_text("fresh");
    assert!(b.marks().is_empty());
}

#[test]
fn a_mark_that_is_put_in_over_a_selection_replaces_it() {
    let mut b = EditBuffer::new("ask @a please", true);
    b.set_selection(4, 6);
    assert!(b.insert_mark("@Ada", Mark::new(0..0, "mention", "U1"), 0.0));
    assert_eq!(b.text(), "ask @Ada please");
    assert_eq!(b.marks()[0].range, 4..8);
    // The length limit cannot cut a unit.
    let mut b = EditBuffer::new("ab", true);
    b.set_max_len(Some(4));
    assert!(!b.insert_mark("@Ada", Mark::new(0..0, "mention", "U1"), 0.0));
    assert_eq!(b.text(), "ab");
}

#[test]
fn a_concealed_mark_is_drawn_as_its_label_and_stays_in_the_model() {
    let mut b = EditBuffer::new("hi <@U12> ok", true);
    b.set_marks(&[Mark::new(3..9, "mention", "U12").concealing("@Ada")]);
    assert_eq!(b.text(), "hi <@U12> ok");
    assert_eq!(b.display_text(), "hi @Ada ok");
    assert_eq!(b.to_display(3), 3);
    assert_eq!(b.to_display(9), 7);
    assert_eq!(b.to_display(12), 10);
    assert_eq!(b.to_display(5), 3, "inside it is its start");
    assert_eq!(b.from_display(7..10), 9..12);
    assert_eq!(b.from_display(0..3), 0..3);
    assert_eq!(b.from_display(4..6), 3..9);
    b.set_selection(12, 12);
    b.move_caret(Motion::Left, false, None);
    b.move_caret(Motion::Left, false, None);
    b.move_caret(Motion::Left, false, None);
    assert_eq!(b.head(), 9);
    b.move_caret(Motion::Left, false, None);
    assert_eq!(b.head(), 3);
    // A composition after it is placed in the text as drawn.
    b.set_selection(12, 12);
    b.set_preedit("x", None);
    assert_eq!(b.display_text(), "hi @Ada okx");
    assert_eq!(b.preedit_range(), Some(10..11));
}

#[test]
fn what_a_mark_conceals_is_copied_as_its_payload() {
    let mut b = EditBuffer::new("<@U12> says hi", true);
    b.set_marks(&[Mark::new(0..6, "mention", "U12").concealing("@Ada")]);
    b.select_all();
    assert_eq!(b.copy().unwrap(), "U12 says hi");
}

#[test]
fn multi_caret_inserts_deletes_moves_and_undoes_atomically() {
    let mut b = EditBuffer::new("foo bar foo baz foo", true);
    b.set_selection(0, 3);
    assert!(b.add_next_occurrence());
    assert!(b.add_next_occurrence());
    assert!(!b.add_next_occurrence(), "no fourth occurrence");
    assert!(b.has_multi_caret());
    assert_eq!(b.cursors().len(), 3);
    assert_eq!(b.copy().as_deref(), Some("foo\nfoo\nfoo"));

    // Replace all 3 occurrences simultaneously in one undo step.
    b.insert("qux", 0.0);
    assert_eq!(b.text(), "qux bar qux baz qux");
    assert_eq!(b.cursors().len(), 3);

    // Move all carets left and delete backward simultaneously.
    b.move_caret(Motion::Left, false, None);
    b.delete_backward(Unit::Grapheme, None);
    assert_eq!(b.text(), "qx bar qx baz qx");

    // One undo restores the deleted character at all 3 carets.
    assert!(b.undo());
    assert_eq!(b.text(), "qux bar qux baz qux");
    assert_eq!(b.cursors().len(), 3);

    // Second undo restores all 3 original "foo" selections.
    assert!(b.undo());
    assert_eq!(b.text(), "foo bar foo baz foo");
    assert_eq!(b.cursors().len(), 3);
    assert_eq!(b.copy().as_deref(), Some("foo\nfoo\nfoo"));

    // Redo reapplies cleanly; clear_extra_carets collapses to primary.
    assert!(b.redo());
    assert_eq!(b.text(), "qux bar qux baz qux");
    b.clear_extra_carets();
    assert!(!b.has_multi_caret());
    assert_eq!(b.cursors().len(), 1);
}

#[test]
fn multi_caret_merges_colliding_carets_on_motion() {
    let mut b = EditBuffer::new("ab", false);
    b.set_selection(0, 0);
    b.add_caret(1);
    assert_eq!(b.cursors().len(), 2);
    b.move_caret(Motion::Left, false, None);
    assert_eq!(b.cursors().len(), 1);
    assert!(!b.has_multi_caret());
}

#[test]
fn atomic_inline_pills_display_skip_copy_delete_and_undo() {
    let mut b = EditBuffer::new("Send to ", false);
    b.insert_pill("@Ada", "user:ada", 0.0);
    b.insert(" now", 1.5);
    assert_eq!(b.display_text(), "Send to @Ada now");
    assert_eq!(b.pills().count(), 1);
    assert_eq!(b.pills().next().unwrap().payload, "user:ada");

    // Copy over the pill yields its payload.
    b.select_all();
    assert_eq!(b.copy().as_deref(), Some("Send to user:ada now"));

    // Moving left across the pill skips it atomically, and backspace removes it whole.
    b.set_selection(b.text().len(), b.text().len());
    for _ in 0..4 {
        b.move_caret(Motion::Left, false, None);
    }
    let after_pill = b.head();
    b.delete_backward(Unit::Grapheme, None);
    assert!(b.head() < after_pill);
    assert_eq!(b.display_text(), "Send to  now");
    assert_eq!(b.pills().count(), 0);

    // Undo restores the pill intact.
    assert!(b.undo());
    assert_eq!(b.display_text(), "Send to @Ada now");
    assert_eq!(b.pills().count(), 1);
}

#[test]
fn adopt_remaps_and_clamps_extra_cursors_without_panicking() {
    let mut b = EditBuffer::new("hello world foo", false);
    b.set_selection(0, 5);
    b.add_selection(6, 11);
    b.add_selection(12, 15);
    assert!(b.adopt("hi"));
    for c in b.cursors() {
        assert!(c.anchor <= b.text().len() && c.head <= b.text().len());
        assert!(b.text().is_char_boundary(c.anchor) && b.text().is_char_boundary(c.head));
    }
    b.move_caret(Motion::WordLeft, false, None);
    b.move_caret(Motion::Left, false, None);
    b.delete_backward(Unit::Grapheme, None);

    let mut b = EditBuffer::new("a\u{1F389}b\u{1F389}c", false);
    b.set_selection(0, 0);
    b.add_caret(1 + "\u{1F389}".len() + 1);
    b.add_caret(b.text().len());
    assert!(b.adopt("e\u{0301}x"));
    for c in b.cursors() {
        assert!(c.anchor <= b.text().len() && c.head <= b.text().len());
        assert!(b.text().is_char_boundary(c.anchor) && b.text().is_char_boundary(c.head));
    }
    b.move_caret(Motion::WordLeft, false, None);
    b.delete_backward(Unit::Grapheme, None);

    let mut b = EditBuffer::new("foo bar foo", false);
    b.set_selection(0, 3);
    b.add_selection(8, 11);
    b.insert("ab", 0.0);
    assert_eq!(b.text(), "ab bar ab");
    assert!(b.adopt("AB bar AB"));
    assert!(b.undo());
    assert_eq!(b.text(), "foo bar foo");
    assert!(b.redo());
    assert_eq!(b.text(), "AB bar AB");
    b.move_caret(Motion::Left, false, None);
}

#[test]
fn fit_does_not_underflow_when_replacing_inside_zwj_cluster() {
    let mut b = EditBuffer::new("\u{1F468}\u{200D}\u{1F469}", false);
    b.set_max_len(Some(10));
    b.replace_range(4..11, "x", 0.0);
    assert_eq!(b.text(), "\u{1F468}x");
    assert!(b.text().graphemes(true).count() <= 10);

    let mut b = EditBuffer::new("\u{1F468}\u{200D}\u{1F469}", false);
    b.set_max_len(Some(2));
    b.replace_range(4..7, "x", 0.0);
    assert_eq!(b.text(), "\u{1F468}\u{1F469}");
    assert_eq!(b.text().graphemes(true).count(), 2);
}

#[test]
fn multi_caret_insert_enforces_max_len() {
    let mut b = EditBuffer::new("ab", false);
    b.set_max_len(Some(4));
    b.set_selection(0, 0);
    b.add_caret(2);
    b.insert("XYZ", 0.0);
    assert_eq!(b.text().graphemes(true).count(), 4);

    let rev = b.revision();
    b.insert("!", 1.0);
    assert_eq!(b.text().graphemes(true).count(), 4);
    assert_eq!(b.revision(), rev);

    let mut b = EditBuffer::new("foo bar foo", false);
    b.set_max_len(Some(9));
    b.set_selection(0, 3);
    b.add_selection(8, 11);
    b.insert(&format!("{FAMILY}{FLAG}{THUMB}"), 0.0);
    assert!(b.text().graphemes(true).count() <= 9);
    assert!(b.undo());
    assert_eq!(b.text(), "foo bar foo");
}

#[test]
fn preedit_clauses_shift_into_display_bytes_and_clamp_safely() {
    let mut b = EditBuffer::new("ab", false);
    b.set_selection(2, 2);
    let clauses = [
        PreeditClause {
            range: 0..9,
            selected: false,
        },
        PreeditClause {
            range: 9..15,
            selected: true,
        },
        PreeditClause {
            range: 15..15, // empty: dropped
            selected: false,
        },
        PreeditClause {
            range: 15..999, // past end: clamped
            selected: false,
        },
    ];
    b.set_preedit_over_with_clauses(2..2, "今日はいい天気", Some(9..15), &clauses);
    assert_eq!(b.display_text(), "ab今日はいい天気");
    assert_eq!(
        b.preedit_clauses(),
        vec![
            PreeditClause {
                range: 2..11,
                selected: false,
            },
            PreeditClause {
                range: 11..17,
                selected: true,
            },
            PreeditClause {
                range: 17..23,
                selected: false,
            },
        ]
    );
    b.clear_preedit();
    assert!(b.preedit_clauses().is_empty());
}
