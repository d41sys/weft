//! The portable engine on the bundled font, the same on every machine.

use std::sync::Arc;

use weft_base::{TextAlign, TextWrap};

use super::Engine;
use crate::backend::Backend;
use crate::{GlyphRasterKey, LayoutOptions, TextLayout, TextRun, TextStyle};

fn engine() -> Engine {
    Engine::with(true)
}

fn style(size: f32) -> TextStyle {
    TextStyle {
        size,
        ..TextStyle::default()
    }
}

fn lay(e: &mut Engine, text: &str, opts: &LayoutOptions) -> TextLayout {
    let runs = [TextRun {
        range: 0..text.len(),
        style: style(16.0),
    }];
    e.layout(text, &runs, opts)
}

fn width_of(e: &mut Engine, text: &str) -> f32 {
    lay(e, text, &LayoutOptions::default()).size.w
}

#[test]
fn a_line_has_a_height_a_baseline_and_a_glyph_for_each_letter() {
    let mut e = engine();
    let l = lay(&mut e, "Hello", &LayoutOptions::default());
    assert_eq!(l.lines.len(), 1);
    assert_eq!(l.glyphs.len(), 5);
    assert!(l.size.w > 20.0 && l.size.h >= 16.0);
    let line = &l.lines[0];
    assert!(line.baseline > 0.0 && line.baseline < line.height);
    assert_eq!(
        line.baseline,
        line.baseline.round(),
        "baselines sit on whole pixels"
    );
    assert!(l.glyphs.windows(2).all(|w| w[1].x > w[0].x));
    assert_eq!(
        l.glyphs.iter().map(|g| g.cluster).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
}

#[test]
fn kerning_and_widths_come_from_the_font() {
    let mut e = engine();
    let a = width_of(&mut e, "AV");
    let separate = width_of(&mut e, "A") + width_of(&mut e, "V");
    assert!(a < separate - 0.3, "AV is kerned: {a} vs {separate}");
    assert!(width_of(&mut e, "iiii") < width_of(&mut e, "WWWW"));
}

#[test]
fn text_wraps_at_word_breaks_and_the_space_hangs() {
    let mut e = engine();
    let text = "alpha beta gamma delta";
    let one = width_of(&mut e, "alpha beta");
    let opts = LayoutOptions {
        max_width: Some(one + 1.0),
        ..LayoutOptions::default()
    };
    let l = lay(&mut e, text, &opts);
    let ranges: Vec<&str> = l.lines.iter().map(|x| &text[x.range.clone()]).collect();
    assert_eq!(ranges, ["alpha beta ", "gamma ", "delta"]);
    assert!(l.lines[0].width <= one + 1.0);
    assert!(l.lines[0].width + 0.01 >= one);
}

#[test]
fn a_word_too_long_breaks_between_clusters_or_stays_whole() {
    let mut e = engine();
    let text = "abcdefghijkl";
    let w = width_of(&mut e, text) / 2.0;
    let word = lay(
        &mut e,
        text,
        &LayoutOptions {
            max_width: Some(w),
            ..LayoutOptions::default()
        },
    );
    assert!(word.lines.len() >= 2);
    assert!(word.lines.iter().all(|l| l.width <= w + 0.01));
    let whole = lay(
        &mut e,
        text,
        &LayoutOptions {
            max_width: Some(w),
            wrap: TextWrap::WordsOnly,
            ..LayoutOptions::default()
        },
    );
    assert_eq!(whole.lines.len(), 1);
    let four = width_of(&mut e, "ab c");
    let anywhere = lay(
        &mut e,
        "ab cd",
        &LayoutOptions {
            max_width: Some(four),
            wrap: TextWrap::Anywhere,
            ..LayoutOptions::default()
        },
    );
    assert_eq!(&"ab cd"[anywhere.lines[0].range.clone()], "ab c");
}

#[test]
fn newlines_make_lines_and_a_trailing_one_makes_an_empty_line() {
    let mut e = engine();
    let l = lay(&mut e, "a\r\nb\n", &LayoutOptions::default());
    assert_eq!(l.lines.len(), 3);
    assert_eq!(l.lines[0].range, 0..1);
    assert_eq!(l.lines[1].range, 3..4);
    assert_eq!(l.lines[2].range, 5..5);
    assert!(l.lines[2].height > 0.0);
    assert!(l.lines[1].y > l.lines[0].y);
}

#[test]
fn max_lines_with_an_ellipsis_ends_the_last_line_with_the_mark() {
    let mut e = engine();
    let text = "one two three four five six seven eight";
    let opts = LayoutOptions {
        max_width: Some(width_of(&mut e, "one two thr")),
        max_lines: Some(2),
        ellipsis: true,
        ..LayoutOptions::default()
    };
    let l = lay(&mut e, text, &opts);
    assert_eq!(l.lines.len(), 2);
    assert!(l.truncated);
    assert!(l.lines[1].width <= opts.max_width.unwrap() + 0.01);
    let last = &l.glyphs[l.lines[1].glyphs.clone()];
    let ellipsis = e.fonts.face(last.last().unwrap().font.0);
    assert!(ellipsis.has('\u{2026}'));
    assert_eq!(
        last.last().unwrap().id,
        ellipsis.hb().glyph_index('\u{2026}').unwrap().0
    );
}

#[test]
fn an_unwrapped_line_that_is_too_wide_is_cut_with_an_ellipsis() {
    let mut e = engine();
    let text = "a very long line of text that cannot fit";
    let opts = LayoutOptions {
        max_width: Some(80.0),
        wrap: TextWrap::None,
        ellipsis: true,
        ..LayoutOptions::default()
    };
    let l = lay(&mut e, text, &opts);
    assert_eq!(l.lines.len(), 1);
    assert!(l.truncated);
    assert!(l.lines[0].width <= 80.01 && l.lines[0].width > 60.0);
}

#[test]
fn alignment_moves_the_line_and_its_glyphs() {
    let mut e = engine();
    let left = lay(
        &mut e,
        "ab",
        &LayoutOptions {
            max_width: Some(100.0),
            ..LayoutOptions::default()
        },
    );
    let right = lay(
        &mut e,
        "ab",
        &LayoutOptions {
            max_width: Some(100.0),
            align: TextAlign::End,
            ..LayoutOptions::default()
        },
    );
    let shift = right.lines[0].x;
    assert!((shift - (100.0 - left.lines[0].width)).abs() < 0.01);
    assert!((right.glyphs[0].x - left.glyphs[0].x - shift).abs() < 0.01);
}

#[test]
fn justified_lines_fill_the_width_but_the_last_does_not() {
    let mut e = engine();
    let text = "aa bb cc dd ee ff";
    let w = width_of(&mut e, "aa bb cc d");
    let l = lay(
        &mut e,
        text,
        &LayoutOptions {
            max_width: Some(w),
            align: TextAlign::Justify,
            ..LayoutOptions::default()
        },
    );
    assert!(l.lines.len() >= 2);
    assert!((l.lines[0].width - w).abs() < 0.01);
    let first = &l.glyphs[l.lines[0].glyphs.clone()];
    let last_visible = first
        .iter()
        .rev()
        .find(|g| g.advance > 0.0 && g.id != 0)
        .unwrap();
    assert!(l.lines.last().unwrap().width < w - 1.0);
    assert!(last_visible.x > 0.0);
}

#[test]
fn right_to_left_text_is_laid_out_visually_with_clusters_falling() {
    let mut e = engine();
    // Hebrew letters need a font that has them; the bundled one has none, so the glyphs are
    // .notdef, but order, clusters and direction are still the engine's.
    let text = "\u{5D0}\u{5D1}\u{5D2}";
    let l = lay(&mut e, text, &LayoutOptions::default());
    assert_eq!(l.glyphs.len(), 3);
    let clusters: Vec<u32> = l.glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(clusters, [4, 2, 0], "visual order of a right-to-left run");
    assert!(l.glyphs.windows(2).all(|w| w[1].x >= w[0].x));
}

#[test]
fn a_right_to_left_line_that_is_cut_has_the_mark_at_its_left() {
    let mut e = engine();
    let text = "\u{5D0}\u{5D1} \u{5D2}\u{5D3} \u{5D4}\u{5D5}";
    let room = width_of(&mut e, text) * 0.7;
    for wrap in [TextWrap::Word, TextWrap::None] {
        let opts = LayoutOptions {
            max_width: Some(room),
            max_lines: Some(1),
            ellipsis: true,
            wrap,
            ..LayoutOptions::default()
        };
        let l = lay(&mut e, text, &opts);
        assert!(l.truncated && l.glyphs.len() > 2);
        let left = l.glyphs.iter().min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
        let mark = e.fonts.face(left.font.0).hb().glyph_index('\u{2026}');
        assert_eq!(left.id, mark.unwrap().0);
    }
}

#[test]
fn a_tab_goes_to_the_next_stop_of_its_line_and_no_control_character_is_drawn() {
    let mut e = engine();
    let blank = |e: &mut Engine, g: &crate::GlyphPos| {
        let key = GlyphRasterKey {
            font: g.font,
            id: g.id,
            size_64: 16 * 64,
            subpixel: 0,
        };
        g.id != 0 && e.rasterize(key).is_none()
    };
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    let l = lay(&mut e, "a\tb\t\tc", &LayoutOptions::default());
    assert_eq!(l.glyphs.len(), 6);
    for tab in [1, 3, 4] {
        assert!(blank(&mut e, &l.glyphs[tab]), "glyph {tab}");
    }
    let x: Vec<f32> = l.glyphs.iter().map(|g| g.x).collect();
    assert!(
        near(x[2], 28.0) && near(x[4], 56.0) && near(x[5], 84.0),
        "{x:?}"
    );

    // On the second line it counts from the start of that line.
    let text = "xxxxxxxxxx a\tb";
    let opts = LayoutOptions {
        max_width: Some(width_of(&mut e, "xxxxxxxxxx") + 1.0),
        ..LayoutOptions::default()
    };
    let l = lay(&mut e, text, &opts);
    assert_eq!(l.lines.len(), 2);
    assert!(near(l.glyphs.last().unwrap().x, 28.0));
    assert!(l.lines[1].width > 28.0);

    let l = lay(&mut e, "a\u{1}b", &LayoutOptions::default());
    assert_eq!(l.glyphs.len(), 3);
    assert!(blank(&mut e, &l.glyphs[1]));
    assert_eq!(l.glyphs[1].x, l.glyphs[2].x);
}

#[test]
fn a_right_to_left_word_inside_left_to_right_text_is_reversed_in_place() {
    let mut e = engine();
    let text = "ab \u{5D0}\u{5D1} cd";
    let l = lay(&mut e, text, &LayoutOptions::default());
    let order: Vec<u32> = l.glyphs.iter().map(|g| g.cluster).collect();
    assert_eq!(order, [0, 1, 2, 5, 3, 7, 8, 9]);
}

#[test]
fn runs_take_their_own_style_and_sizes_grow_the_line() {
    let mut e = engine();
    let text = "small BIG";
    let runs = [
        TextRun {
            range: 0..6,
            style: style(12.0),
        },
        TextRun {
            range: 6..9,
            style: TextStyle {
                size: 30.0,
                weight: 700,
                ..TextStyle::default()
            },
        },
    ];
    let l = e.layout(text, &runs, &LayoutOptions::default());
    assert_eq!(l.glyphs[0].run, 0);
    assert_eq!(l.glyphs[7].run, 1);
    assert_eq!(l.glyphs[7].size, 30.0);
    let small = e.layout("small", &runs[..1], &LayoutOptions::default());
    assert!(l.lines[0].height > small.lines[0].height);
    let bold = e.fonts.face(l.glyphs[7].font.0);
    assert_eq!(bold.wght, Some(700.0));
}

#[test]
fn a_line_height_sets_the_line_box() {
    let mut e = engine();
    let mut s = style(16.0);
    s.line_height = Some(40.0);
    let runs = [TextRun {
        range: 0..2,
        style: s,
    }];
    let l = e.layout("ab", &runs, &LayoutOptions::default());
    assert_eq!(l.lines[0].height, 40.0);
}

#[test]
fn letter_spacing_adds_room_after_each_letter() {
    let mut e = engine();
    let mut s = style(16.0);
    let runs = |s: &TextStyle| {
        [TextRun {
            range: 0..3,
            style: s.clone(),
        }]
    };
    let plain = e.layout("abc", &runs(&s), &LayoutOptions::default());
    s.letter_spacing = 2.0;
    let spaced = e.layout("abc", &runs(&s), &LayoutOptions::default());
    assert!((spaced.size.w - plain.size.w - 6.0).abs() < 0.05);
}

#[test]
fn tabular_figures_have_one_width() {
    let mut e = engine();
    let mut s = style(16.0);
    s.features.tabular_nums = true;
    let mut w = |t: &str| {
        let runs = [TextRun {
            range: 0..t.len(),
            style: s.clone(),
        }];
        e.layout(t, &runs, &LayoutOptions::default()).size.w
    };
    assert!((w("1111") - w("0000")).abs() < 0.01);
}

#[test]
fn metrics_are_those_of_the_face() {
    let mut e = engine();
    let m = e.metrics(&style(20.0));
    assert!(m.ascent > 15.0 && m.ascent < 25.0);
    assert!(m.descent > 2.0 && m.descent < 8.0);
    assert!(m.x_height > 8.0 && m.x_height < 13.0);
    assert!(m.cap_height > m.x_height && m.cap_height < m.ascent);
    assert!(m.underline_thickness > 0.0);
}

#[test]
fn a_glyph_is_drawn_as_coverage_at_its_pen_and_a_space_is_not_drawn() {
    let mut e = engine();
    let l = lay(&mut e, "I ", &LayoutOptions::default());
    let key = |g: &crate::GlyphPos, sub| GlyphRasterKey {
        font: g.font,
        id: g.id,
        size_64: (g.size * 64.0) as u32,
        subpixel: sub,
    };
    let bitmap = e.rasterize(key(&l.glyphs[0], 0)).expect("I has ink");
    assert!(!bitmap.color);
    assert_eq!(bitmap.data.len(), (bitmap.width * bitmap.height) as usize);
    assert!(bitmap.data.iter().any(|&a| a > 200));
    assert!(
        bitmap.top > 8 && bitmap.top < 20,
        "the cap rises above the baseline"
    );
    assert!(bitmap.left >= -1 && bitmap.left < 6);
    assert!(e.rasterize(key(&l.glyphs[1], 0)).is_none());
    let shifted = e.rasterize(key(&l.glyphs[0], 2)).unwrap();
    assert_ne!(
        shifted.data, bitmap.data,
        "a sub-pixel phase moves the coverage"
    );
}

#[test]
fn synthetic_slant_leans_the_glyph() {
    let mut e = engine();
    let mut s = style(32.0);
    s.italic = true;
    let runs = [TextRun {
        range: 0..1,
        style: s,
    }];
    let l = e.layout("I", &runs, &LayoutOptions::default());
    let up = e.layout(
        "I",
        &[TextRun {
            range: 0..1,
            style: style(32.0),
        }],
        &LayoutOptions::default(),
    );
    assert_ne!(l.glyphs[0].font, up.glyphs[0].font);
    let raster = |e: &mut Engine, g: &crate::GlyphPos| {
        e.rasterize(GlyphRasterKey {
            font: g.font,
            id: g.id,
            size_64: 32 * 64,
            subpixel: 0,
        })
        .unwrap()
    };
    let slanted = raster(&mut e, &l.glyphs[0]);
    let straight = raster(&mut e, &up.glyphs[0]);
    assert!(slanted.width > straight.width);
}

#[test]
fn a_registered_font_is_found_by_its_family_and_bad_data_is_refused() {
    let mut e = engine();
    assert!(e.register_font(Vec::new()).is_err());
    assert!(e.register_font(vec![1, 2, 3, 4]).is_err());
    let data = include_bytes!("../../fonts/Inter-subset.ttf").to_vec();
    let families = e.register_font(data).unwrap();
    assert_eq!(families, ["Inter"]);
    assert!(e.families().iter().any(|f| f == "Inter"));
    let st = TextStyle {
        families: Arc::new(vec!["Inter".to_string()]),
        ..style(14.0)
    };
    let chain = e.fonts.resolve(&st);
    assert_eq!(e.font_family(crate::FontKey(chain[0])), Some("Inter"));
    assert!(e.font_name(crate::FontKey(chain[0])).is_some());
}

#[test]
fn unknown_families_fall_through_to_the_next_and_generics_always_resolve() {
    let mut e = engine();
    let st = TextStyle {
        families: Arc::new(vec!["No Such Family".to_string(), "monospace".to_string()]),
        ..style(14.0)
    };
    let l = e.layout(
        "x",
        &[TextRun {
            range: 0..1,
            style: st,
        }],
        &LayoutOptions::default(),
    );
    assert_eq!(l.glyphs.len(), 1);
    assert!(e.font_family(l.glyphs[0].font).is_some());
}

#[test]
fn empty_text_is_one_empty_line_with_a_height() {
    let mut e = engine();
    let l = e.layout("", &[], &LayoutOptions::default());
    assert_eq!(l.lines.len(), 1);
    assert!(l.lines[0].height > 0.0);
    assert_eq!(l.size.w, 0.0);
    assert!(l.glyphs.is_empty());
}

#[test]
fn characters_the_font_lacks_use_the_notdef_glyph_and_keep_their_clusters() {
    let mut e = engine();
    let l = lay(&mut e, "a\u{4E2D}b", &LayoutOptions::default());
    assert_eq!(l.glyphs.len(), 3);
    assert_eq!(l.glyphs[2].cluster, 4);
}

#[test]
fn caret_positions_follow_clusters() {
    let mut e = engine();
    let l = lay(&mut e, "abc", &LayoutOptions::default());
    let stops = l.caret_stops(0);
    assert_eq!(stops.len(), 4);
    assert_eq!(stops[0], (0, 0.0));
    assert!((stops[3].1 - l.size.w).abs() < 0.01);
    assert_eq!(l.hit_test(weft_base::Point::new(stops[2].1 + 0.2, 4.0)), 2);
}

#[test]
fn oversized_glyph_rasterize_returns_none_without_allocating_and_normal_large_glyphs_succeed() {
    let mut e = engine();
    let l = lay(&mut e, "I", &LayoutOptions::default());
    let g = &l.glyphs[0];

    // Huge font size well above MAX_RASTER_SIZE: rejected instantly without OOM.
    assert!(
        e.rasterize(GlyphRasterKey {
            font: g.font,
            id: g.id,
            size_64: 100_000 * 64,
            subpixel: 0,
        })
        .is_none()
    );
    assert!(
        e.rasterize(GlyphRasterKey {
            font: g.font,
            id: g.id,
            size_64: u32::MAX,
            subpixel: 0,
        })
        .is_none()
    );

    // Font size within MAX_RASTER_SIZE whose scaled outline still exceeds MAX_EDGE (4096 px):
    // rejected via outline bounds pre-check before swash allocates.
    assert!(
        e.rasterize(GlyphRasterKey {
            font: g.font,
            id: g.id,
            size_64: 10_000 * 64,
            subpixel: 0,
        })
        .is_none()
    );

    // Large legitimate glyph whose bitmap fits within MAX_EDGE still rasterizes cleanly.
    let large = e
        .rasterize(GlyphRasterKey {
            font: g.font,
            id: g.id,
            size_64: 4000 * 64,
            subpixel: 0,
        })
        .expect("large glyph under MAX_EDGE must still rasterize");
    assert!(large.height > 2000 && large.height <= 4096);
    assert!(large.width > 0 && large.width <= 4096);
    assert!(large.data.iter().any(|&a| a > 200));
}
