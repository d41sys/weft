//! Runs that are kept whole, and room kept at the end of a cut paragraph, on whichever engine
//! the build has.

use std::sync::Arc;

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
