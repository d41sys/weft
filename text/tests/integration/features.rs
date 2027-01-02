//! Font features on whichever engine the build has (CoreText on macOS, the portable engine
//! elsewhere and with the `portable` feature). The font is a small one made for this
//! (`fixtures/features.py` makes it): its letters are boxes of known widths, and each feature
//! replaces a glyph by one of another width, so what a feature did is read off the line's width.
//!
//! At a size of 20 a width of 500 units is 10 px.

use std::sync::Arc;

use weft_text::{
    FontFeatures, FontSystem, LayoutOptions, Ligatures, SmallCaps, TextRun, TextStyle,
};

const FONT: &[u8] = include_bytes!("../fixtures/features.ttf");

fn fonts() -> FontSystem {
    let mut f = FontSystem::new();
    let families = f.register_font(FONT.to_vec()).expect("the font loads");
    assert!(
        families.iter().any(|n| n == "Weft Features"),
        "{families:?}"
    );
    f
}

fn style(features: FontFeatures) -> TextStyle {
    TextStyle {
        families: Arc::new(vec!["Weft Features".to_string()]),
        size: 20.0,
        features,
        ..TextStyle::default()
    }
}

/// The width of `text` set in one run of `style`.
fn width(f: &mut FontSystem, text: &str, style: TextStyle) -> f32 {
    let runs = [TextRun {
        range: 0..text.len(),
        style,
    }];
    f.layout(text, &runs, &LayoutOptions::default()).size.w
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.06
}

#[test]
fn the_ligature_is_one_glyph_until_ligatures_are_off_or_the_letters_are_spaced() {
    let mut f = fonts();
    let none = FontFeatures::NONE;
    // f 400 and i 300 are 14 px apart; the ligature is 650: 13.
    assert!(near(width(&mut f, "fi", style(none)), 13.0));
    let off = FontFeatures {
        ligatures: Ligatures::Off,
        ..none
    };
    assert!(near(width(&mut f, "fi", style(off)), 14.0));
    // Letter spacing, whatever is asked: the letters are apart, and each is spaced.
    let mut spaced = style(none);
    spaced.letter_spacing = 1.0;
    assert!(near(width(&mut f, "fi", spaced), 16.0));
}

/// The font with another family name, the same length and the same PostScript name.
fn renamed() -> Vec<u8> {
    let mut font = FONT.to_vec();
    let name = "Weft Features";
    let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
    for name in [name.as_bytes(), &wide] {
        for at in 0..font.len() - name.len() {
            if font[at..].starts_with(name) {
                font[at + name.len() - 1] = b'z';
            }
        }
    }
    font
}

#[test]
fn a_font_with_the_postscript_name_of_one_in_use_is_a_face_of_its_own() {
    let mut f = fonts();
    let face = |f: &mut FontSystem, family: &str| {
        let runs = [TextRun {
            range: 0..1,
            style: TextStyle {
                families: Arc::new(vec![family.to_string()]),
                ..style(FontFeatures::NONE)
            },
        }];
        f.layout("a", &runs, &LayoutOptions::default()).glyphs[0].font
    };
    let old = face(&mut f, "Weft Features");
    f.register_font(renamed()).expect("the font loads");
    let new = face(&mut f, "Weft Featurez");
    assert_eq!(f.font_name(old), f.font_name(new));
    assert_eq!(f.font_family(new), Some("Weft Featurez"));
    // The key given out before still names its own.
    assert_eq!(f.font_family(old), Some("Weft Features"));
}

#[test]
fn discretionary_ligatures_are_off_until_asked_for() {
    let mut f = fonts();
    assert!(near(width(&mut f, "ab", style(FontFeatures::NONE)), 20.0));
    let dlig = FontFeatures {
        ligatures: Ligatures::Discretionary,
        ..FontFeatures::NONE
    };
    assert!(near(width(&mut f, "ab", style(dlig)), 18.0));
    // The common ones stay with them.
    assert!(near(width(&mut f, "fi", style(dlig)), 13.0));
}

#[test]
fn tabular_figures_have_one_width_where_proportional_ones_differ() {
    let mut f = fonts();
    // A one is 300 and a zero 600; tabular, both are 600.
    assert!(near(width(&mut f, "11", style(FontFeatures::NONE)), 12.0));
    assert!(near(width(&mut f, "00", style(FontFeatures::NONE)), 24.0));
    let tnum = FontFeatures {
        tabular_nums: true,
        ..FontFeatures::NONE
    };
    assert!(near(width(&mut f, "11", style(tnum)), 24.0));
    assert!(near(width(&mut f, "00", style(tnum)), 24.0));
}

#[test]
fn small_caps_replace_lower_case_and_all_small_caps_the_capitals_too() {
    let mut f = fonts();
    let lower = FontFeatures {
        small_caps: SmallCaps::Lower,
        ..FontFeatures::NONE
    };
    let all = FontFeatures {
        small_caps: SmallCaps::All,
        ..FontFeatures::NONE
    };
    // a 500 (10 px), its small capital 600 (12), a capital A 700 (14).
    assert!(near(width(&mut f, "a", style(FontFeatures::NONE)), 10.0));
    assert!(near(width(&mut f, "a", style(lower)), 12.0));
    assert!(near(width(&mut f, "A", style(lower)), 14.0));
    assert!(near(width(&mut f, "A", style(all)), 12.0));
}

#[test]
fn a_stylistic_set_picks_its_own_alternate() {
    let mut f = fonts();
    // b is 500; set 1 makes it 800 and set 2 900.
    assert!(near(width(&mut f, "b", style(FontFeatures::NONE)), 10.0));
    assert!(near(
        width(&mut f, "b", style(FontFeatures::NONE.with_set(1))),
        16.0
    ));
    assert!(near(
        width(&mut f, "b", style(FontFeatures::NONE.with_set(2))),
        18.0
    ));
    // A set the font does not have changes nothing.
    assert!(near(
        width(&mut f, "b", style(FontFeatures::NONE.with_set(13))),
        10.0
    ));
}

#[test]
fn features_belong_to_the_run_they_are_set_on_and_are_not_taken_from_the_cache_of_another() {
    let mut f = fonts();
    let text = "fi fi";
    let off = FontFeatures {
        ligatures: Ligatures::Off,
        ..FontFeatures::NONE
    };
    let runs = [
        TextRun {
            range: 0..2,
            style: style(off),
        },
        TextRun {
            range: 2..5,
            style: style(FontFeatures::NONE),
        },
    ];
    // 14 for the first pair, the space (250 units, 5 px), 13 for the second.
    let w = f.layout(text, &runs, &LayoutOptions::default()).size.w;
    assert!(near(w, 14.0 + 5.0 + 13.0), "{w}");
    // The same text with no features anywhere is a layout of its own.
    let plain = width(&mut f, text, style(FontFeatures::NONE));
    assert!(near(plain, 13.0 + 5.0 + 13.0), "{plain}");
}
