//! Paragraph direction and caret movement in visual order, on whichever engine the build has.
//! Hebrew letters need a font that has them; with only the bundled one the glyphs are .notdef,
//! but order, clusters, directions and places are the engine's.

use std::sync::Arc;

use weft_base::{Direction, TextAlign};
use weft_text::{
    FontSystem, LayoutOptions, TextLayout, TextRun, TextStyle, contains_rtl, first_strong,
};

fn lay(text: &str, opts: LayoutOptions) -> Arc<TextLayout> {
    let mut fonts = FontSystem::new();
    let runs = [TextRun {
        range: 0..text.len(),
        style: TextStyle {
            size: 16.0,
            ..TextStyle::default()
        },
    }];
    fonts.layout(text, &runs, &opts)
}

fn with(direction: Direction, align: TextAlign, width: Option<f32>) -> LayoutOptions {
    LayoutOptions {
        direction,
        align,
        max_width: width,
        ..LayoutOptions::default()
    }
}

const HEBREW: &str = "\u{5D0}\u{5D1}\u{5D2}";

#[test]
fn the_first_strong_letter_decides_a_paragraph_and_digits_and_marks_do_not() {
    assert_eq!(first_strong("hello"), Some(Direction::Ltr));
    assert_eq!(first_strong(HEBREW), Some(Direction::Rtl));
    assert_eq!(first_strong("12 (3) \u{633}"), Some(Direction::Rtl));
    assert_eq!(first_strong("  42 !"), None);
    assert_eq!(first_strong("\u{200F}a"), Some(Direction::Rtl));
}

#[test]
fn auto_follows_each_paragraph_and_start_alignment_follows_it() {
    let text = format!("ab\n{HEBREW}");
    let l = lay(&text, with(Direction::Auto, TextAlign::Start, Some(200.0)));
    assert_eq!(l.lines.len(), 2);
    assert!(!l.lines[0].rtl);
    assert!(l.lines[1].rtl);
    assert_eq!(
        l.lines[0].x, 0.0,
        "a left-to-right paragraph starts at the left"
    );
    assert!(
        (l.lines[1].x + l.lines[1].width - 200.0).abs() < 0.01,
        "a right-to-left one starts at the right: {:?}",
        l.lines[1]
    );
}

#[test]
fn a_direction_that_is_set_wins_over_the_letters() {
    let rtl = lay("abc", with(Direction::Rtl, TextAlign::Start, Some(200.0)));
    assert!(rtl.lines[0].rtl);
    assert!(
        rtl.lines[0].x > 100.0,
        "latin text in a right-to-left paragraph sits right"
    );
    let ltr = lay(HEBREW, with(Direction::Ltr, TextAlign::Start, Some(200.0)));
    assert!(!ltr.lines[0].rtl);
    assert_eq!(ltr.lines[0].x, 0.0);
    // The letters themselves still run right to left inside it.
    let order: Vec<u32> = ltr.glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(order, [4, 2, 0]);
}

#[test]
fn the_base_direction_orders_neutral_text_around_runs() {
    // "abc 123 !" in a right-to-left paragraph: the run reads left to right, but the paragraph
    // puts what comes first at the right.
    let l = lay("ab \u{5D0}", with(Direction::Rtl, TextAlign::Start, None));
    let order: Vec<u32> = l.glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(
        order,
        [3, 2, 0, 1],
        "hebrew letter, space, then `ab` read left to right"
    );
    let l = lay("ab \u{5D0}", with(Direction::Ltr, TextAlign::Start, None));
    let order: Vec<u32> = l.glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(order, [0, 1, 2, 3]);
}

#[test]
fn end_alignment_and_left_alignment_swap_in_a_right_to_left_paragraph() {
    let start = lay(HEBREW, with(Direction::Rtl, TextAlign::End, Some(200.0)));
    assert_eq!(
        start.lines[0].x, 0.0,
        "the end of a right-to-left paragraph is the left"
    );
    let left = lay(HEBREW, with(Direction::Rtl, TextAlign::Left, Some(200.0)));
    assert_eq!(left.lines[0].x, 0.0);
    let right = lay(HEBREW, with(Direction::Rtl, TextAlign::Right, Some(200.0)));
    assert!(right.lines[0].x > 100.0);
}

#[test]
fn a_mark_added_to_a_line_leaves_its_letters_where_its_paragraph_puts_them() {
    // The last line of each starts with a word of the other direction.
    let cases = [
        (
            "\u{5D0}\u{5D1} \u{5D2}\u{5D3} \u{5D4}\u{5D5} \u{5D6}\u{5D7}",
            "abc \u{5D0}\u{5D1}",
            true,
        ),
        ("hello hello hello hello", "\u{5D0}\u{5D1} abc", false),
    ];
    for (first, last, rtl) in cases {
        let paragraph = format!("{first} {last}");
        let text = format!("{paragraph}\nmore");
        let room = lay(first, with(Direction::Auto, TextAlign::Start, None))
            .size
            .w
            + 1.0;
        let whole = lay(&text, with(Direction::Auto, TextAlign::Start, Some(room)));
        let cut = lay(
            &text,
            LayoutOptions {
                max_lines: Some(2),
                ellipsis: true,
                ..with(Direction::Auto, TextAlign::Start, Some(room))
            },
        );
        // The letters of the second line from left to right.
        let order = |l: &TextLayout| -> Vec<usize> {
            let line = &l.lines[1];
            assert_eq!(&text[line.range.clone()], last);
            assert_eq!(line.rtl, rtl);
            let mut glyphs = l.glyphs[line.glyphs.clone()].to_vec();
            glyphs.sort_by(|a, b| a.x.total_cmp(&b.x));
            glyphs.iter().map(|g| g.cluster as usize).collect()
        };
        let mut want = order(&whole);
        // The mark stands for what comes after the line.
        want.insert(if rtl { 0 } else { want.len() }, paragraph.len());
        assert_eq!(order(&cut), want, "{text:?}");
    }
}

#[test]
fn a_right_to_left_line_that_wraps_keeps_its_visible_letters_inside_the_width() {
    let words = "\u{5D0}\u{5D1} \u{5D2}\u{5D3} \u{5D4}\u{5D5} \u{5D6}\u{5D7}";
    let one = lay(words, with(Direction::Rtl, TextAlign::Start, None))
        .size
        .w;
    let l = lay(
        words,
        with(Direction::Rtl, TextAlign::Start, Some(one * 0.6)),
    );
    assert!(l.lines.len() >= 2);
    for line in &l.lines {
        let glyphs = &l.glyphs[line.glyphs.clone()];
        let left = glyphs.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
        let right = glyphs
            .iter()
            .map(|g| g.x + g.advance)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            left >= -0.01,
            "no letter hangs off the left: {line:?} {left}"
        );
        assert!(
            right <= one * 0.6 + 0.01,
            "nor off the right: {line:?} {right}"
        );
    }
}

/// The caret offsets from the left end of the text to its right end, by `move_visual`.
fn walk_right(l: &TextLayout, from: usize) -> Vec<usize> {
    let mut at = from;
    let mut out = vec![at];
    while let Some(next) = l.move_visual(at, true) {
        out.push(next);
        at = next;
        assert!(out.len() < 64, "it ends");
    }
    out
}

#[test]
fn moving_right_in_a_left_to_right_line_goes_through_the_text_in_order() {
    let l = lay("abc", with(Direction::Auto, TextAlign::Start, None));
    assert_eq!(walk_right(&l, 0), [0, 1, 2, 3]);
    assert_eq!(l.move_visual(3, false), Some(2));
    assert_eq!(l.move_visual(0, false), None);
}

#[test]
fn moving_right_in_a_right_to_left_line_goes_back_through_the_text() {
    let l = lay(HEBREW, with(Direction::Auto, TextAlign::Start, None));
    // Each letter is two bytes: the caret at the left end is at the end of the text, and going
    // right walks the text from its end to its start.
    assert_eq!(walk_right(&l, 6), [6, 4, 2, 0]);
    assert_eq!(walk_right(&l, 0), [0]);
    assert_eq!(l.move_visual(0, false), Some(2));
}

#[test]
fn a_caret_crosses_from_a_left_to_right_run_into_a_right_to_left_one_by_how_it_is_drawn() {
    // "ab " then Hebrew `אב`: drawn as a, b, space, ב, א.
    let text = "ab \u{5D0}\u{5D1}";
    let l = lay(text, with(Direction::Ltr, TextAlign::Start, None));
    let stops = l.caret_stops(0);
    let x_of = |offset: usize| stops.iter().find(|s| s.0 == offset).unwrap().1;
    // Walking right from the start never goes left on the screen, and reaches every letter.
    let mut at = 0;
    let mut seen = vec![at];
    let mut last_x = x_of(at);
    while let Some(next) = l.move_visual(at, true) {
        let x = x_of(next);
        assert!(
            x >= last_x - 0.01,
            "{at} -> {next} went left ({last_x} -> {x})"
        );
        last_x = x;
        at = next;
        seen.push(at);
        assert!(seen.len() < 32);
    }
    for letter in [0, 1, 2, 3, 5] {
        assert!(seen.contains(&letter), "{letter} is visited in {seen:?}");
    }
    // Inside the Hebrew run, right is back through the text.
    let p3 = seen.iter().position(|&o| o == 5).unwrap();
    let p5 = seen.iter().position(|&o| o == 3).unwrap();
    assert!(
        p3 < p5,
        "the second letter's place comes before the first's: {seen:?}"
    );
}

#[test]
fn moving_past_the_end_of_a_line_goes_on_in_the_direction_the_paragraph_reads() {
    let l = lay("ab\ncd", with(Direction::Ltr, TextAlign::Start, None));
    assert_eq!(
        l.move_visual(2, true),
        Some(3),
        "right at the end of a line: the next line"
    );
    assert_eq!(l.move_visual(3, false), Some(2));
    // Two lines of Hebrew, 2 letters each: offsets 0, 2, 4 and then 5, 7, 9.
    let text = format!("{}\n{}", "\u{5D0}\u{5D1}", "\u{5D2}\u{5D3}");
    let l = lay(&text, with(Direction::Auto, TextAlign::Start, None));
    assert_eq!(
        l.move_visual(5, true),
        Some(4),
        "right at the start of line 2 goes back to line 1"
    );
    assert_eq!(
        l.move_visual(4, false),
        Some(5),
        "left at the end of line 1 goes on to line 2"
    );
    assert_eq!(
        l.move_visual(0, true),
        None,
        "and right of the very start there is nothing"
    );
}

#[test]
fn a_selection_across_two_directions_is_two_boxes() {
    // `ab ` + two Hebrew letters + ` cd`: selecting from `b` to the end of the first Hebrew
    // letter covers a piece of each run, and the second run's piece is not next to the first's
    // on the screen.
    let text = "ab \u{5D0}\u{5D1} cd";
    let l = lay(text, with(Direction::Ltr, TextAlign::Start, None));
    let rects = l.selection_rects(1..5);
    assert!(rects.len() >= 2, "{rects:?}");
    let covered: f32 = rects.iter().map(|r| r.w).sum();
    let all: f32 = l.selection_rects(0..text.len()).iter().map(|r| r.w).sum();
    assert!(covered > 0.0 && covered < all);
}

#[test]
fn contains_rtl_detects_alm_and_bidi_controls() {
    assert_eq!(first_strong("\u{061C}123"), Some(Direction::Rtl));
    assert!(contains_rtl("\u{061C}123"));
    assert_eq!(first_strong("\u{200F}123"), Some(Direction::Rtl));
    assert!(contains_rtl("\u{200F}123"));
    assert!(contains_rtl("\u{202B}a"));
    assert!(contains_rtl("\u{202E}a"));
    assert!(contains_rtl("\u{2067}a"));
    assert!(!contains_rtl("plain 123"));
}

#[test]
fn non_finite_max_width_keeps_aligned_lines_and_glyphs_finite() {
    let cases = [
        ("hello\nwide line", Direction::Ltr, TextAlign::Center),
        ("hello\nwide line", Direction::Ltr, TextAlign::Right),
        ("hello\nwide line", Direction::Ltr, TextAlign::End),
        (HEBREW, Direction::Rtl, TextAlign::Start),
    ];
    for (text, dir, align) in cases {
        for mw in [Some(f32::INFINITY), Some(f32::NAN), Some(f32::NEG_INFINITY)] {
            let l = lay(text, with(dir, align, mw));
            assert!(!l.lines.is_empty());
            for line in &l.lines {
                assert!(
                    line.x.is_finite(),
                    "non-finite line.x for dir={dir:?} align={align:?} mw={mw:?}: {line:?}"
                );
            }
            for glyph in &l.glyphs {
                assert!(
                    glyph.x.is_finite(),
                    "non-finite glyph.x for dir={dir:?} align={align:?} mw={mw:?}: {glyph:?}"
                );
            }
        }
    }
}

#[test]
fn caret_stops_ascend_across_ltr_word_in_rtl_paragraph() {
    let text = "\u{5E9}\u{5DC}\u{5D5}\u{5DD} hi";
    let l = lay(text, with(Direction::Rtl, TextAlign::Start, None));
    let stops = l.caret_stops(0);
    let x_of = |offset: usize| {
        stops
            .iter()
            .find(|s| s.0 == offset)
            .unwrap_or_else(|| panic!("missing stop for offset {offset} in {stops:?}"))
            .1
    };
    let space = text.find(' ').unwrap();
    let h = text.find('h').unwrap();
    let i = text.find('i').unwrap();
    let end = text.len();
    let (xh, xi, xend) = (x_of(h), x_of(i), x_of(end));
    assert!(
        xh < xi && xi < xend,
        "expected strictly ascending caret stops for \"hi\" in RTL paragraph: h={xh}, i={xi}, end={xend}, stops={stops:?}"
    );
    // Visual order from left to right: h(9), i(10), end(11), space(8), ם(6), ו(4), ל(2), ש(0).
    assert_eq!(walk_right(&l, h), [h, i, end, space, 6, 4, 2, 0]);
    assert_eq!(l.move_visual(end, false), Some(i));
    assert_eq!(l.move_visual(i, false), Some(h));
    assert_eq!(l.move_visual(h, false), None);
}
