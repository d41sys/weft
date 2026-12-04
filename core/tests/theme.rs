//! Tokens: contrast that people can read, themes that blend, accents that keep their text legible.

use weft_core::{Color, ColorExt, Edges, Margin, Scheme, TextSize, Theme};

fn both() -> [(&'static str, Theme); 2] {
    [("light", Theme::light()), ("dark", Theme::dark())]
}

#[test]
fn colour_helpers_agree_with_known_values() {
    assert_eq!(Color::hex(0xFF8000), Color::rgba8(255, 128, 0, 255));
    assert!((Color::WHITE.luminance() - 1.0).abs() < 1e-4);
    assert!(Color::BLACK.luminance().abs() < 1e-6);
    assert!((Color::WHITE.contrast(Color::BLACK) - 21.0).abs() < 0.01);
    assert!((Color::hex(0x777777).contrast(Color::WHITE) - 4.48).abs() < 0.02);
    let mid = Color::BLACK.mix(Color::WHITE, 0.5);
    assert!((mid.r - 0.5).abs() < 1e-6 && mid.a == 1.0);
}

#[test]
fn body_text_reads_on_page_and_raised_surfaces() {
    for (name, t) in both() {
        let c = &t.colors;
        for (surface, bg) in [("page", c.page), ("raised", c.raised)] {
            for (text, fg) in [("strong", c.text_strong), ("body", c.text_body)] {
                let r = fg.contrast(bg);
                assert!(r >= 4.5, "{name}: {text} on {surface} is {r:.2}");
            }
            let r = c.text_muted.contrast(bg);
            assert!(r >= 3.0, "{name}: muted on {surface} is {r:.2}");
        }
    }
}

#[test]
fn text_steps_down_from_strong_to_faint() {
    for (name, t) in both() {
        let c = &t.colors;
        let r = |fg: Color| fg.contrast(c.page);
        assert!(r(c.text_strong) > r(c.text_body), "{name}: strong > body");
        assert!(r(c.text_body) > r(c.text_muted), "{name}: body > muted");
        assert!(r(c.text_muted) > r(c.text_faint), "{name}: muted > faint");
        assert!(
            c.line_strong.contrast(c.page) > c.line.contrast(c.page),
            "{name}: the strong line is stronger"
        );
    }
}

#[test]
fn default_accents_carry_readable_text() {
    for (name, t) in both() {
        let c = &t.colors;
        assert!(c.on_accent.contrast(c.accent) >= 4.5, "{name}: accent");
        assert!(c.on_accent.contrast(c.accent_hover) >= 4.5, "{name}: hover");
    }
}

#[test]
fn mix_is_exact_at_both_ends() {
    let (a, b) = (Theme::light(), Theme::dark());
    assert_eq!(Theme::mix(&a, &b, 0.0), a);
    assert_eq!(Theme::mix(&a, &b, 1.0), b);
    assert_eq!(Theme::mix(&a, &b, -3.0), a);
    assert_eq!(Theme::mix(&a, &b, 7.0), b);
}

#[test]
fn mix_moves_colours_and_numbers_between_the_ends() {
    let (a, b) = (Theme::light(), Theme::dark());
    let m = Theme::mix(&a, &b, 0.5);
    let page = m.colors.page;
    assert!(page.r < a.colors.page.r && page.r > b.colors.page.r);
    let shadow = m.shadows.mid.color.a;
    assert!(shadow > a.shadows.mid.color.a && shadow < b.shadows.mid.color.a);

    // A number that differs between themes: blend one of ours through a custom theme.
    let mut wide = a.clone();
    wide.spacing.s3 = 20.0;
    wide.radii.medium = 30.0;
    wide.motion.normal = 1.0;
    wide.motion.spring_snappy.stiffness = 1000.0;
    wide.text.md.size = 25.0;
    wide.text.weight.bold = 900;
    let m = Theme::mix(&a, &wide, 0.25);
    assert_eq!(m.spacing.s3, 14.0);
    assert_eq!(m.radii.medium, a.radii.medium * 0.75 + 30.0 * 0.25);
    assert!((m.motion.normal - 0.4).abs() < 1e-6);
    assert!((m.motion.spring_snappy.stiffness - 490.0).abs() < 1e-3);
    assert_eq!(m.text.md.size, a.text.md.size * 0.75 + 25.0 * 0.25);
    assert_eq!(m.text.weight.bold, 750);

    assert_eq!(Theme::mix(&a, &b, 0.25).scheme, Scheme::Light);
    assert_eq!(Theme::mix(&a, &b, 0.75).scheme, Scheme::Dark);
}

#[test]
fn prose_tokens_blend_like_the_rest() {
    let a = Theme::light();
    let mut b = a.clone();
    b.prose.heading_margin[1] = Margin::new(20.0, 10.0);
    b.prose.heading_tracking[1] = -1.0;
    b.prose.rule_margin = Margin::new(8.0, 8.0);
    b.prose.cell_pad = Edges::xy(20.0, 12.0);
    b.prose.quote_text = Some(Color::BLACK);
    b.prose.cell_text = Some(TextSize {
        size: 17.0,
        line: 30.0,
    });
    let m = Theme::mix(&a, &b, 0.25);
    assert_eq!(m.prose.heading_margin[0], Margin::default());
    assert_eq!(m.prose.heading_margin[1], Margin::new(5.0, 2.5));
    assert_eq!(m.prose.heading_tracking[0], 0.0);
    assert_eq!(m.prose.heading_tracking[1], -0.25);
    assert_eq!(m.prose.rule_margin, Margin::new(2.0, 2.0));
    assert_eq!(m.prose.cell_pad, Edges::xy(12.5, 7.5));
    // A value that is there at one end and not at the other switches halfway.
    assert_eq!(Theme::mix(&a, &b, 0.25).prose.quote_text, None);
    assert_eq!(
        Theme::mix(&a, &b, 0.75).prose.quote_text,
        Some(Color::BLACK)
    );
    assert_eq!(m.prose.cell_text, None);
}

#[test]
fn the_prose_defaults_are_the_values_the_blocks_always_had() {
    for (name, t) in both() {
        let p = t.prose;
        assert_eq!(p.heading_margin, [Margin::default(); 6], "{name}");
        assert_eq!(p.heading_tracking, [0.0; 6], "{name}");
        assert_eq!(p.rule_margin, Margin::default(), "{name}");
        assert_eq!((p.quote_pad_x, p.quote_pad_y), (12.0, 12.0), "{name}");
        assert_eq!(p.quote_bar_pad_y, 0.0, "{name}");
        assert_eq!(p.quote_text, None, "{name}");
        assert_eq!((p.code_pad_x, p.code_pad_y), (12.0, 12.0), "{name}");
        assert_eq!(p.cell_text, None, "{name}");
        assert_eq!(p.cell_pad, Edges::xy(10.0, 6.0), "{name}");
    }
}

#[test]
fn light_and_dark_differ_on_every_surface_and_text_colour() {
    let (l, d) = (Theme::light().colors, Theme::dark().colors);
    for (what, a, b) in [
        ("page", l.page, d.page),
        ("raised", l.raised, d.raised),
        ("sunken", l.sunken, d.sunken),
        ("overlay", l.overlay, d.overlay),
        ("text_strong", l.text_strong, d.text_strong),
        ("text_body", l.text_body, d.text_body),
        ("line", l.line, d.line),
    ] {
        assert_ne!(a, b, "{what} is the same in both themes");
    }
    // Light surfaces are light and dark ones are dark.
    for c in [l.page, l.raised, l.sunken, l.overlay] {
        assert!(c.luminance() > 0.7);
    }
    for c in [d.page, d.raised, d.sunken, d.overlay] {
        assert!(c.luminance() < 0.05);
    }
}

#[test]
fn surfaces_are_told_apart() {
    for (name, t) in both() {
        let c = &t.colors;
        assert_ne!(c.page, c.raised, "{name}: page and raised");
        assert_ne!(c.page, c.sunken, "{name}: page and sunken");
        assert_ne!(c.raised, c.sunken, "{name}: raised and sunken");
    }
}

#[test]
fn for_scheme_picks_the_theme() {
    assert_eq!(Theme::for_scheme(Scheme::Light), Theme::light());
    assert_eq!(Theme::for_scheme(Scheme::Dark), Theme::dark());
    assert_eq!(Scheme::from_dark(true), Scheme::Dark);
    assert_eq!(Scheme::Light.other(), Scheme::Dark);
}

#[test]
fn a_new_accent_keeps_its_text_legible() {
    let blue = Color::hex(0x1F6FEB);
    let yellow = Color::hex(0xFFD60A);
    let green = Color::hex(0x14532D);
    for (name, t) in both() {
        for (which, accent) in [("blue", blue), ("yellow", yellow), ("dark green", green)] {
            let t = t.clone().with_accent(accent);
            let c = &t.colors;
            assert_eq!(c.accent, accent);
            let r = c.on_accent.contrast(accent);
            assert!(r >= 4.5, "{name} {which}: on-accent is {r:.2}");
            let r = c.on_accent.contrast(c.accent_hover);
            assert!(r >= 4.5, "{name} {which}: on-accent on hover is {r:.2}");
            assert_ne!(c.accent_hover, accent, "{name} {which}: hover moves");
        }
    }
}

#[test]
fn a_new_accent_recolours_the_ring_and_selection_and_keeps_their_alpha() {
    let before = Theme::light();
    let after = before.clone().with_accent(Color::hex(0xB000B0));
    let (b, a) = (&before.colors, &after.colors);
    assert_eq!((a.focus_ring.r, a.focus_ring.b), (a.accent.r, a.accent.b));
    assert_eq!(a.focus_ring.a, b.focus_ring.a);
    assert_eq!(a.selection.a, b.selection.a);
    assert_eq!(a.page, b.page, "nothing else moved");
}

#[test]
fn scales_only_grow() {
    for (name, t) in both() {
        let s = &t.spacing;
        let v = [s.s1, s.s2, s.s3, s.s4, s.s5, s.s6, s.s7, s.s8];
        assert!(v.windows(2).all(|w| w[0] < w[1]), "{name}: spacing {v:?}");
        assert!(v.iter().all(|x| x % 4.0 == 0.0), "{name}: 4-based {v:?}");
        let r = &t.radii;
        assert!(r.small < r.medium && r.medium < r.large && r.large < r.pill);
        let ty = &t.text;
        let sizes = [ty.xs, ty.sm, ty.md, ty.lg, ty.xl];
        assert!(sizes.windows(2).all(|w| w[0].size < w[1].size));
        assert!(sizes.iter().all(|s| s.line > s.size));
        let m = &t.motion;
        assert!(m.fast < m.normal && m.normal < m.slow);
        let w = &ty.weight;
        assert!(w.regular < w.medium && w.medium < w.semibold && w.semibold < w.bold);
        let sh = &t.shadows;
        assert!(sh.low.blur < sh.mid.blur && sh.mid.blur < sh.high.blur);
    }
}

#[test]
fn code_colours_read_at_aa_on_the_code_surface() {
    for (name, t) in both() {
        let c = &t.code;
        for (what, fg) in [
            ("plain", c.plain),
            ("keyword", c.keyword),
            ("string", c.string),
            ("number", c.number),
            ("comment", c.comment),
            ("function", c.function),
            ("type", c.ty),
            ("punctuation", c.punctuation),
            ("added", c.added),
            ("removed", c.removed),
        ] {
            let r = fg.contrast(c.surface);
            assert!(r >= 4.5, "{name}: {what} on the code surface is {r:.2}");
        }
        let r = t.colors.text_muted.contrast(c.strip);
        assert!(r >= 4.5, "{name}: a language label on the strip is {r:.2}");
    }
}

#[test]
fn code_colours_are_told_apart() {
    for (name, t) in both() {
        let c = &t.code;
        let all = [
            c.keyword, c.string, c.number, c.comment, c.function, c.ty, c.plain,
        ];
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(a, b, "{name}: two code colours are the same");
            }
        }
        assert_ne!(c.surface, t.colors.page, "{name}: code sits off the page");
    }
}

#[test]
fn prose_headings_step_down_and_blend_with_the_theme() {
    let t = Theme::light();
    let p = &t.prose;
    let sizes = [p.h1, p.h2, p.h3, p.h4, p.h5, p.h6];
    for w in sizes.windows(2) {
        assert!(w[0].size > w[1].size && w[0].line >= w[1].line);
    }
    let mid = Theme::mix(&Theme::light(), &Theme::dark(), 0.5);
    let (a, b) = (Theme::light().code.keyword, Theme::dark().code.keyword);
    assert!((mid.code.keyword.r - (a.r + b.r) / 2.0).abs() < 1e-4);
}
