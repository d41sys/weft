//! Regression tests for Issue #313: `no_break` range safety and non-finite layout inputs
//! across both CoreText and Portable backends.

use weft_base::TextAlign;
use weft_text::{FontSystem, LayoutOptions, TextLayout, TextRun, TextStyle};

fn assert_layout_finite(layout: &TextLayout, label: &str) {
    assert!(
        layout.size.w.is_finite() && layout.size.w >= 0.0,
        "{label}: non-finite width {}",
        layout.size.w
    );
    assert!(
        layout.size.h.is_finite() && layout.size.h >= 0.0,
        "{label}: non-finite height {}",
        layout.size.h
    );
    assert!(
        !layout.lines.is_empty(),
        "{label}: expected at least one line"
    );
    for (i, line) in layout.lines.iter().enumerate() {
        assert!(line.x.is_finite(), "{label}: line {i} x = {}", line.x);
        assert!(line.y.is_finite(), "{label}: line {i} y = {}", line.y);
        assert!(
            line.width.is_finite() && line.width >= 0.0,
            "{label}: line {i} width = {}",
            line.width
        );
        assert!(
            line.height.is_finite() && line.height > 0.0,
            "{label}: line {i} height = {}",
            line.height
        );
        assert!(
            line.baseline.is_finite(),
            "{label}: line {i} baseline = {}",
            line.baseline
        );
    }
    for (i, g) in layout.glyphs.iter().enumerate() {
        assert!(g.x.is_finite(), "{label}: glyph {i} x = {}", g.x);
        assert!(g.y.is_finite(), "{label}: glyph {i} y = {}", g.y);
        assert!(
            g.advance.is_finite(),
            "{label}: glyph {i} advance = {}",
            g.advance
        );
        assert!(
            g.size.is_finite() && g.size > 0.0,
            "{label}: glyph {i} size = {}",
            g.size
        );
    }
}

#[test]
fn no_break_inverted_and_mid_utf8_ranges_do_not_panic() {
    let mut fonts = FontSystem::new();
    let opts = LayoutOptions {
        max_width: Some(60.0),
        ..LayoutOptions::default()
    };
    let no_break_style = TextStyle {
        no_break: true,
        ..TextStyle::default()
    };

    // Inverted range (start > end) previously panicked on CoreText slice indexing.
    #[allow(clippy::reversed_empty_ranges)]
    let inverted = [TextRun {
        range: 5..2,
        style: no_break_style.clone(),
    }];
    let l1 = fonts.layout("hello world", &inverted, &opts);
    assert_layout_finite(&l1, "inverted no_break range");

    // Mid-UTF-8 byte range: in "café ", 'é' occupies bytes 3..5 so index 4 is not a char boundary.
    let mid_end = [TextRun {
        range: 0..4,
        style: no_break_style.clone(),
    }];
    let l2 = fonts.layout("café ", &mid_end, &opts);
    assert_layout_finite(&l2, "mid-UTF-8 end no_break range");

    // Mid-UTF-8 start covering a space at byte 5.
    let mid_start = [TextRun {
        range: 4..6,
        style: no_break_style.clone(),
    }];
    let l3 = fonts.layout("café ", &mid_start, &opts);
    assert_layout_finite(&l3, "mid-UTF-8 start no_break range");

    // Out-of-bounds inverted range.
    #[allow(clippy::reversed_empty_ranges)]
    let oob_inverted = [TextRun {
        range: 100..50,
        style: no_break_style,
    }];
    let l4 = fonts.layout("café world", &oob_inverted, &opts);
    assert_layout_finite(&l4, "oob inverted no_break range");
}

#[test]
fn no_break_extreme_usize_ranges_do_not_overflow_or_hang() {
    let mut fonts = FontSystem::new();
    let opts = LayoutOptions {
        max_width: Some(50.0),
        ..LayoutOptions::default()
    };
    let no_break_style = TextStyle {
        no_break: true,
        ..TextStyle::default()
    };

    // Previously overflowed `r.range.start + 1` on portable backend.
    let max_empty = [TextRun {
        range: usize::MAX..usize::MAX,
        style: no_break_style.clone(),
    }];
    let l1 = fonts.layout("hello world", &max_empty, &opts);
    assert_layout_finite(&l1, "usize::MAX..usize::MAX");

    // Previously iterated ~2^64 times (CPU hang) on portable backend.
    let full_usize = [TextRun {
        range: 0..usize::MAX,
        style: no_break_style.clone(),
    }];
    let l2 = fonts.layout("hello world\nsecond line", &full_usize, &opts);
    assert_layout_finite(&l2, "0..usize::MAX");

    let near_max = [TextRun {
        range: (usize::MAX - 1)..usize::MAX,
        style: no_break_style,
    }];
    let l3 = fonts.layout("hello world", &near_max, &opts);
    assert_layout_finite(&l3, "(usize::MAX - 1)..usize::MAX");
}

#[test]
fn non_finite_and_non_positive_line_height_falls_back_to_natural_metrics() {
    let mut fonts = FontSystem::new();
    let opts = LayoutOptions::default();

    for text in ["alpha beta\ngamma delta", ""] {
        let natural = fonts.layout(
            text,
            &[TextRun {
                range: 0..text.len(),
                style: TextStyle {
                    line_height: None,
                    ..TextStyle::default()
                },
            }],
            &opts,
        );
        assert_layout_finite(&natural, "natural line_height");

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0, 0.0] {
            let layout = fonts.layout(
                text,
                &[TextRun {
                    range: 0..text.len(),
                    style: TextStyle {
                        line_height: Some(bad),
                        ..TextStyle::default()
                    },
                }],
                &opts,
            );
            assert_layout_finite(&layout, &format!("line_height={bad:?} text={text:?}"));
            assert_eq!(layout.size, natural.size, "line_height={bad:?}");
            assert_eq!(layout.lines, natural.lines, "line_height={bad:?}");
            assert_eq!(layout.glyphs, natural.glyphs, "line_height={bad:?}");
        }
    }
}

#[test]
fn non_finite_letter_spacing_does_not_poison_glyph_advances() {
    let mut fonts = FontSystem::new();
    let text = "hello world fi";
    let opts = LayoutOptions::default();

    let natural = fonts.layout(
        text,
        &[TextRun {
            range: 0..text.len(),
            style: TextStyle {
                letter_spacing: 0.0,
                ..TextStyle::default()
            },
        }],
        &opts,
    );
    assert_layout_finite(&natural, "letter_spacing=0.0");

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let layout = fonts.layout(
            text,
            &[TextRun {
                range: 0..text.len(),
                style: TextStyle {
                    letter_spacing: bad,
                    ..TextStyle::default()
                },
            }],
            &opts,
        );
        assert_layout_finite(&layout, &format!("letter_spacing={bad:?}"));
        assert_eq!(layout.size, natural.size, "letter_spacing={bad:?}");
        assert_eq!(layout.lines, natural.lines, "letter_spacing={bad:?}");
        assert_eq!(layout.glyphs, natural.glyphs, "letter_spacing={bad:?}");
    }
}

#[test]
fn non_finite_max_width_with_alignment_produces_finite_positions() {
    let mut fonts = FontSystem::new();
    let text = "short\na much longer second line";
    let runs = [TextRun {
        range: 0..text.len(),
        style: TextStyle::default(),
    }];

    for align in [
        TextAlign::Left,
        TextAlign::Right,
        TextAlign::Center,
        TextAlign::Start,
        TextAlign::End,
        TextAlign::Justify,
    ] {
        let unbounded = fonts.layout(
            text,
            &runs,
            &LayoutOptions {
                max_width: None,
                align,
                ..LayoutOptions::default()
            },
        );
        assert_layout_finite(&unbounded, &format!("unbounded align={align:?}"));

        for bad_mw in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            let layout = fonts.layout(
                text,
                &runs,
                &LayoutOptions {
                    max_width: Some(bad_mw),
                    align,
                    ..LayoutOptions::default()
                },
            );
            assert_layout_finite(&layout, &format!("max_width={bad_mw:?} align={align:?}"));
            assert_eq!(
                layout.size, unbounded.size,
                "max_width={bad_mw:?} align={align:?}"
            );
            assert_eq!(
                layout.lines, unbounded.lines,
                "max_width={bad_mw:?} align={align:?}"
            );
            assert_eq!(
                layout.glyphs, unbounded.glyphs,
                "max_width={bad_mw:?} align={align:?}"
            );
        }
    }
}

#[test]
fn non_finite_and_negative_end_reserve_are_sanitized_on_truncated_layout() {
    let mut fonts = FontSystem::new();
    let text = "the quick brown fox jumps over the lazy dog and keeps running far away from here";
    let runs = [TextRun {
        range: 0..text.len(),
        style: TextStyle::default(),
    }];
    let make_opts = |end_reserve: f32| LayoutOptions {
        max_width: Some(150.0),
        max_lines: Some(2),
        ellipsis: true,
        end_reserve,
        ..LayoutOptions::default()
    };

    let baseline = fonts.layout(text, &runs, &make_opts(0.0));
    assert!(baseline.truncated);
    assert_layout_finite(&baseline, "end_reserve=0.0");

    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -40.0] {
        let layout = fonts.layout(text, &runs, &make_opts(bad));
        assert!(
            layout.truncated,
            "end_reserve={bad:?} should stay truncated"
        );
        assert_layout_finite(&layout, &format!("end_reserve={bad:?}"));
        assert_eq!(layout.size, baseline.size, "end_reserve={bad:?}");
        assert_eq!(layout.lines, baseline.lines, "end_reserve={bad:?}");
        assert_eq!(layout.glyphs, baseline.glyphs, "end_reserve={bad:?}");
    }
}

#[test]
fn the_glyphs_between_two_heights_are_those_of_the_lines_there() {
    let mut fonts = FontSystem::new();
    let text = "one\ntwo\n\nfour\nfive";
    let runs = [TextRun {
        range: 0..text.len(),
        style: TextStyle::default(),
    }];
    let layout = fonts.layout(text, &runs, &LayoutOptions::default());
    let all = layout.glyphs_between(f32::NEG_INFINITY, f32::INFINITY);
    assert_eq!(all, &layout.glyphs[..]);
    let mid = |i: usize| layout.lines[i].y + layout.lines[i].height * 0.5;
    assert_eq!(
        layout.glyphs_between(mid(1), mid(3)),
        &layout.glyphs[layout.lines[1].glyphs.start..layout.lines[3].glyphs.end]
    );
    assert!(
        layout.glyphs_between(mid(2), mid(2)).is_empty(),
        "an empty line"
    );
    assert!(layout.glyphs_between(-50.0, -10.0).is_empty());
    assert!(
        layout
            .glyphs_between(layout.size.h + 1.0, f32::INFINITY)
            .is_empty()
    );
    assert!(layout.glyphs_between(10.0, 5.0).len() <= layout.glyphs.len());
}
