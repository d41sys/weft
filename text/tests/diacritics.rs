//! Letters that carry marks, on whichever engine the build has (CoreText, or the portable engine
//! with `--features portable`): Vietnamese with its marks together or apart, and the scripts
//! whose marks above and below a letter are the writing itself (Thai, Devanagari, Arabic with its
//! vowel marks, Hebrew with points).
//!
//! The portable engine run with `WEFT_FONTS=bundled` has one Latin font and nothing for the other
//! scripts, so there the glyphs of Thai, Devanagari, Arabic and Hebrew are `.notdef`; what is
//! checked of them is what does not depend on the font: where each cluster begins, and the places
//! a caret can be.

use unicode_segmentation::UnicodeSegmentation;
use weft_text::{FontSystem, GlyphRasterKey, LayoutOptions, TextLayout, TextRun, TextStyle};

const SIZE: f32 = 16.0;

fn style(line_height: Option<f32>) -> TextStyle {
    TextStyle {
        size: SIZE,
        line_height,
        ..TextStyle::default()
    }
}

fn lay(fonts: &mut FontSystem, text: &str, line_height: Option<f32>) -> std::sync::Arc<TextLayout> {
    let runs = [TextRun {
        range: 0..text.len(),
        style: style(line_height),
    }];
    fonts.layout(text, &runs, &LayoutOptions::default())
}

/// Whether only the bundled font is there, so scripts it has no letters for are `.notdef`.
fn bundled_only() -> bool {
    weft_text::ENGINE != "coretext"
        && std::env::var("WEFT_FONTS").is_ok_and(|v| v.eq_ignore_ascii_case("bundled"))
}

/// Vietnamese, with the marks of each letter together (precomposed) and apart (a base letter and
/// its combining marks): the same letters in two spellings.
const TOGETHER: &str = "Tiếng Việt: Ặ Ế Ể Ỗ Ự Đ đ";
const APART: &str = "Tie\u{302}\u{301}ng Vie\u{323}\u{302}t: A\u{323}\u{306} E\u{302}\u{301} E\u{302}\u{309} O\u{302}\u{303} U\u{31b}\u{323} \u{110} \u{111}";

/// Every place between graphemes of `text` is a place the caret can be put: on the line of the
/// layout, there is a stop for each, and all the stops are places the text can be cut at.
fn assert_stops_at_graphemes(fonts: &mut FontSystem, text: &str) {
    let l = lay(fonts, text, None);
    let stops: Vec<usize> = l.caret_stops(0).iter().map(|(o, _)| *o).collect();
    for (at, _) in text.grapheme_indices(true) {
        assert!(
            stops.contains(&at),
            "{text:?}: no caret stop at the grapheme starting at byte {at}: {stops:?}"
        );
    }
    assert!(
        stops.contains(&text.len()),
        "{text:?}: no caret stop at the end: {stops:?}"
    );
    for &s in &stops {
        assert!(
            text.is_char_boundary(s),
            "{text:?}: the stop {s} is inside a letter"
        );
    }
}

#[test]
fn vietnamese_with_marks_apart_is_laid_out_as_with_marks_together() {
    let mut fonts = FontSystem::new();
    let (a, b) = (
        lay(&mut fonts, TOGETHER, None),
        lay(&mut fonts, APART, None),
    );
    assert_eq!(a.lines.len(), 1);
    assert_eq!(b.lines.len(), 1);
    // The marks are drawn on their letter: the text is as wide in either spelling, and a mark
    // adds no room.
    assert!(
        (a.size.w - b.size.w).abs() < 1.0,
        "{} wide together, {} apart",
        a.size.w,
        b.size.w
    );
    assert_eq!(a.size.h, b.size.h);
    // And no letter is a hole: the font has Vietnamese, with either spelling.
    for l in [&a, &b] {
        assert!(
            l.glyphs.iter().all(|g| g.id != 0),
            "a letter of Vietnamese is .notdef"
        );
    }
    // One glyph for each letter and its marks, where the font has the letter with them
    // (the same number of places for the caret in either spelling).
    let stops = |l: &TextLayout| l.caret_stops(0).len();
    assert_eq!(
        stops(&a),
        stops(&b),
        "{:?} / {:?}",
        a.caret_stops(0),
        b.caret_stops(0)
    );
    assert_eq!(stops(&a), TOGETHER.graphemes(true).count() + 1);
}

#[test]
fn the_caret_can_be_put_between_every_two_letters_of_each_script() {
    let mut fonts = FontSystem::new();
    for text in [
        TOGETHER,
        APART,
        "ก้ำ ผู้ ปี่ ภาษาไทย",
        "हिन्दी कर्मा क्षत्रिय",
        // No ligature: a font that joins letters into one glyph (lam and lam and heh) has one
        // place for the caret in it.
        "بِسْمِ مُحَمَّدٌ كِتَابٌ",
        "שָׁלוֹם עוֹלָם בְּרֵאשִׁית",
        "e\u{301}\u{323}", // marks in either order are one letter
    ] {
        assert_stops_at_graphemes(&mut fonts, text);
    }
}

#[test]
fn no_caret_stop_is_in_the_middle_of_a_letter_and_its_marks_in_vietnamese() {
    let mut fonts = FontSystem::new();
    let l = lay(&mut fonts, APART, None);
    let boundaries: Vec<usize> = APART
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .chain([APART.len()])
        .collect();
    for (offset, x) in l.caret_stops(0) {
        assert!(
            boundaries.contains(&offset),
            "a caret at byte {offset} (x {x}) splits a letter from its marks"
        );
    }
}

#[test]
fn other_scripts_are_drawn_when_a_font_for_them_is_there() {
    if bundled_only() {
        return;
    }
    let mut fonts = FontSystem::new();
    for (name, text) in [
        ("Thai", "ก้ำ ผู้ ปี่"),
        ("Devanagari", "हिन्दी कर्मा"),
        ("Arabic", "بِسْمِ مُحَمَّدٌ"),
        ("Hebrew", "שָׁלוֹם"),
    ] {
        let l = lay(&mut fonts, text, None);
        assert!(!l.glyphs.is_empty(), "{name}");
        assert!(
            l.glyphs.iter().all(|g| g.id != 0),
            "{name} has a .notdef glyph although the system fonts are there"
        );
    }
}

/// How far above the top of a line the ink of the stacked marks of Vietnamese capitals reaches, in
/// px (negative: it stays inside).
fn ink_above_line(fonts: &mut FontSystem, text: &str, line_height: Option<f32>) -> f32 {
    let l = lay(fonts, text, line_height);
    let scale = 2.0;
    let baseline = l.lines[0].baseline;
    let mut highest = f32::MIN;
    for g in &l.glyphs {
        let key = GlyphRasterKey {
            font: g.font,
            id: g.id,
            size_64: (SIZE * scale * 64.0) as u32,
            subpixel: 0,
        };
        if let Some(b) = fonts.rasterize(key) {
            highest = highest.max(b.top as f32 / scale - baseline);
        }
    }
    highest
}

#[test]
fn stacked_marks_of_vietnamese_capitals_stay_inside_a_line_of_the_themes_height() {
    let mut fonts = FontSystem::new();
    let capitals = "ẾỂỄỆẶẬẲẴ";
    // The theme's body text is set at 1.5 times its size: the marks on top of a capital rise
    // into the room above the letters, and nothing is cut off at the top of a box that holds the
    // line.
    let over = ink_above_line(&mut fonts, capitals, Some(SIZE * 1.5));
    assert!(over <= 0.5, "the marks rise {over} px above a 1.5 line");
    // At the font's own line height the marks of the tallest capitals can reach past the box by
    // a pixel or two: a box that clips to one line of that height wants a little padding. The
    // overshoot is small and it is the same in either spelling.
    let natural = ink_above_line(&mut fonts, capitals, None);
    assert!(
        natural <= 3.0,
        "the marks rise {natural} px above the natural line"
    );
    let apart = ink_above_line(
        &mut fonts,
        "E\u{302}\u{301}E\u{302}\u{309}E\u{302}\u{303}E\u{323}\u{302}A\u{323}\u{306}A\u{323}\u{302}A\u{309}\u{306}A\u{303}\u{306}",
        None,
    );
    assert!(
        (apart - natural).abs() < 1.0,
        "{apart} apart, {natural} together"
    );
}
