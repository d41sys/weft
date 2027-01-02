//! Runs that are kept whole, and room kept at the end of a cut paragraph, on whichever engine
//! the build has.

use std::sync::Arc;

use weft_base::TextWrap;
use weft_text::{FontSystem, LayoutOptions, TextLayout, TextRun, TextStyle};

fn style(no_break: bool) -> TextStyle {
    TextStyle {
        size: 16.0,
        no_break,
        ..TextStyle::default()
    }
}

fn lay(
    fonts: &mut FontSystem,
    text: &str,
    runs: &[TextRun],
    opts: &LayoutOptions,
) -> Arc<TextLayout> {
    fonts.layout(text, runs, opts)
}

fn whole(text: &str) -> [TextRun; 1] {
    [TextRun {
        range: 0..text.len(),
        style: style(false),
    }]
}

#[test]
fn a_run_kept_whole_moves_to_the_next_line_instead_of_breaking_at_its_spaces() {
    let text = "one two three four";
    let mut fonts = FontSystem::new();
    // Room for "one two three" and not a word more.
    let room = lay(
        &mut fonts,
        "one two three",
        &whole("one two three"),
        &LayoutOptions::default(),
    )
    .size
    .w + 1.0;
    let opts = LayoutOptions {
        max_width: Some(room),
        ..LayoutOptions::default()
    };
    let loose = lay(&mut fonts, text, &whole(text), &opts);
    assert_eq!(loose.lines.len(), 2);
    assert_eq!(
        &text[loose.lines[0].range.clone()].trim_end(),
        &"one two three"
    );

    let runs = [
        TextRun {
            range: 0..8,
            style: style(false),
        },
        TextRun {
            range: 8..18,
            style: style(true),
        },
    ];
    let kept = lay(&mut fonts, text, &runs, &opts);
    assert_eq!(kept.lines.len(), 2);
    assert_eq!(&text[kept.lines[0].range.clone()].trim_end(), &"one two");
    assert_eq!(&text[kept.lines[1].range.clone()], "three four");
    // The text is the same: nothing was replaced for what the caller sees.
    assert_eq!(kept.text_len, text.len());
    assert_eq!(kept.glyphs.len(), loose.glyphs.len());
}

#[test]
fn a_run_kept_whole_that_is_wider_than_the_line_breaks_as_a_long_word_does() {
    let text = "ab cd ef";
    let mut fonts = FontSystem::new();
    let runs = [TextRun {
        range: 0..text.len(),
        style: style(true),
    }];
    let l = lay(
        &mut fonts,
        text,
        &runs,
        &LayoutOptions {
            max_width: Some(30.0),
            ..LayoutOptions::default()
        },
    );
    assert!(l.lines.len() > 1, "it does not run out of the line");
    assert!(l.lines.iter().all(|x| x.width <= 30.5), "{:?}", l.lines);
}

#[test]
fn a_cut_text_at_its_narrowest_is_no_wider_than_its_longest_word_or_the_mark() {
    let mut fonts = FontSystem::new();
    let mut natural = |text: &str| {
        lay(&mut fonts, text, &whole(text), &LayoutOptions::default())
            .size
            .w
    };
    let (word, mark) = (natural("considerable"), natural("\u{2026}"));
    let long = "a considerable number of words that go on for far longer than two lines";
    for (text, wrap, max_lines, most) in [
        (long, TextWrap::WordsOnly, 2, word),
        (long, TextWrap::WordsOnly, 1, mark),
        // One line too wide for the box, and a whole one with more text below it.
        (long, TextWrap::None, 1, mark),
        ("considerable\nmore", TextWrap::WordsOnly, 1, mark),
    ] {
        let opts = LayoutOptions {
            max_width: Some(0.0),
            max_lines: Some(max_lines),
            ellipsis: true,
            wrap,
            ..LayoutOptions::default()
        };
        let l = lay(&mut fonts, text, &whole(text), &opts);
        assert!(l.truncated, "{text:?} {opts:?}");
        assert_eq!(l.lines.len(), max_lines as usize);
        assert!(l.size.w <= most + 0.01, "{} > {most}: {opts:?}", l.size.w);
    }
}

#[test]
fn a_text_at_its_narrowest_is_not_broken_where_it_is_kept_together() {
    let mut fonts = FontSystem::new();
    for (text, no_break) in [
        ("50\u{a0}%", false),
        ("1\u{2007}000", false),
        ("\u{4e2d}\u{a0}\u{6587}", false),
        ("Friday 14 March, 17:30", true),
    ] {
        let runs = [TextRun {
            range: 0..text.len(),
            style: style(no_break),
        }];
        let natural = lay(&mut fonts, text, &runs, &LayoutOptions::default());
        let opts = LayoutOptions {
            max_width: Some(0.0),
            wrap: TextWrap::WordsOnly,
            ..LayoutOptions::default()
        };
        let narrow = lay(&mut fonts, text, &runs, &opts);
        assert_eq!(narrow.lines.len(), 1, "{text:?}");
        assert!((narrow.size.w - natural.size.w).abs() < 0.01, "{text:?}");
    }
}

#[test]
fn text_that_a_cut_line_hides_does_not_make_it_taller() {
    let text = "small words that go on and on until the line ends, and then BIG ones";
    let big = text.find("BIG").unwrap();
    let mut fonts = FontSystem::new();
    let opts = LayoutOptions {
        max_width: Some(120.0),
        max_lines: Some(1),
        ellipsis: true,
        ..LayoutOptions::default()
    };
    let plain = lay(&mut fonts, text, &whole(text), &opts);
    let runs = [
        TextRun {
            range: 0..big,
            style: style(false),
        },
        TextRun {
            range: big..text.len(),
            style: TextStyle {
                size: 40.0,
                ..style(false)
            },
        },
    ];
    let mixed = lay(&mut fonts, text, &runs, &opts);
    assert!(mixed.truncated);
    assert_eq!(mixed.lines[0].height, plain.lines[0].height);
    assert_eq!(mixed.lines[0].baseline, plain.lines[0].baseline);
    // The line still stands for all of the text.
    assert_eq!(mixed.lines[0].range, 0..text.len());
}

#[test]
fn a_cut_paragraph_leaves_the_room_it_is_told_to_at_the_end_of_its_last_line() {
    let text = "the quick brown fox jumps over the lazy dog and keeps running far away from here";
    let mut fonts = FontSystem::new();
    let at = |reserve: f32| LayoutOptions {
        max_width: Some(150.0),
        max_lines: Some(2),
        ellipsis: true,
        end_reserve: reserve,
        ..LayoutOptions::default()
    };
    let plain = lay(&mut fonts, text, &whole(text), &at(0.0));
    let kept = lay(&mut fonts, text, &whole(text), &at(40.0));
    assert!(plain.truncated && kept.truncated);
    assert_eq!(plain.lines.len(), 2);
    assert_eq!(kept.lines.len(), 2);
    let last = |l: &TextLayout| l.lines.last().map(|x| x.x + x.width).unwrap();
    assert!(last(&plain) > 110.0, "it uses the room: {}", last(&plain));
    assert!(
        last(&kept) <= 110.0 + 0.01,
        "it leaves 40 px: {}",
        last(&kept)
    );
    // The first line is not touched.
    assert_eq!(plain.lines[0].range, kept.lines[0].range);
}

#[test]
fn room_kept_for_the_end_does_nothing_to_a_paragraph_that_is_not_cut() {
    let text = "the quick brown fox";
    let mut fonts = FontSystem::new();
    let at = |reserve: f32| LayoutOptions {
        max_width: Some(300.0),
        max_lines: Some(3),
        ellipsis: true,
        end_reserve: reserve,
        ..LayoutOptions::default()
    };
    let a = lay(&mut fonts, text, &whole(text), &at(0.0));
    let b = lay(&mut fonts, text, &whole(text), &at(120.0));
    assert!(!b.truncated);
    assert_eq!(a.size, b.size);
}
