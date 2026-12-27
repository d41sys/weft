//! Font features and the styles of underlines and strikes, as an app asks for them, with no
//! window. The font is the small one the text crate's tests use: its letters are boxes of known
//! widths, so what a feature did is read off the width of the text.

use weft_core::{Align, Color, Cx, El, Line, Rect, Runtime, Scheme, Theme, col, rich, span, text};
use weft_gfx::{Cmd, Paint};

const FONT: &[u8] = include_bytes!("../../../text/tests/fixtures/features.ttf");
const INK: Color = Color::new(0.1, 0.2, 0.9, 1.0);

#[derive(Default)]
struct S {
    plain: bool,
    big: bool,
}

fn runtime(view: fn(&S, &Cx) -> El<S>) -> Runtime<S> {
    let mut theme = Theme::for_scheme(Scheme::Light);
    theme.text.family_text = "Weft Features";
    let mut rt = Runtime::new(S::default(), view, (400.0, 300.0), 1.0, false);
    rt.register_font(FONT.to_vec()).expect("the font loads");
    rt.set_theme(theme);
    rt
}

fn width(rt: &mut Runtime<S>, key: &str) -> f32 {
    rt.rect_of(key).expect(key).w
}

fn features(s: &S, _: &Cx) -> El<S> {
    // At 20 px the font's `fi` ligature is 13 wide, `f` and `i` apart 14, `11` proportional 12
    // and tabular 24.
    let one = |t: &str| text(t).font_size(20.0).shrink(0.0);
    col()
        .align(Align::Start)
        .child(one("fi").key("lig"))
        .child(if s.plain {
            one("fi").key("off")
        } else {
            one("fi").no_ligatures().key("off")
        })
        .child(one("11").tabular_nums().key("tab"))
        .child(one("11").key("prop"))
        .child(
            rich([span("fi"), span("fi").no_ligatures()])
                .font_size(20.0)
                .key("mixed"),
        )
        .child(
            rich([span("fi").no_ligatures()])
                .font_size(20.0)
                .tabular_nums()
                .key("both"),
        )
        .child(one("b").stylistic_set(1).key("set"))
        .child(one("Aa").small_caps().key("small"))
}

#[test]
fn an_element_and_a_run_ask_for_features_and_the_text_is_set_with_them() {
    let mut rt = runtime(features);
    let near = |a: f32, b: f32| (a - b).abs() < 0.1;
    assert!(near(width(&mut rt, "lig"), 13.0));
    assert!(near(width(&mut rt, "off"), 14.0));
    assert!(near(width(&mut rt, "tab"), 24.0));
    assert!(near(width(&mut rt, "prop"), 12.0));
    assert!(near(width(&mut rt, "mixed"), 13.0 + 14.0), "one run only");
    assert!(
        near(width(&mut rt, "both"), 14.0),
        "an element's own and a run's join"
    );
    assert!(near(width(&mut rt, "set"), 16.0));
    // `A` is 14 and `a` 10; small capitals change the `a` alone (12).
    assert!(near(width(&mut rt, "small"), 14.0 + 12.0));
}

#[test]
fn a_change_of_features_is_shaped_again_not_taken_from_the_text_as_it_was() {
    let mut rt = runtime(features);
    assert!((width(&mut rt, "off") - 14.0).abs() < 0.1);
    rt.update(|s, _| s.plain = true);
    assert!((width(&mut rt, "off") - 13.0).abs() < 0.1);
}

fn lines(s: &S, _: &Cx) -> El<S> {
    let w = if s.big { 2.0 } else { 1.0 };
    col().child(
        rich([
            span("aaaaaaaaaa").underline_with(Line::wavy().color(INK).thickness(w)),
            span(" "),
            span("aaaaaaaaaa").strikethrough_with(Line::dashed()),
            span(" "),
            span("aaaaaaaaaa").underline_with(Line::double()),
            span(" "),
            span("aaaaaaaaaa").underline_with(Line::dotted()),
            span(" "),
            span("aaaaaaaaaa").underline(),
        ])
        .font_size(14.0)
        .key("p"),
    )
}

fn solid_rects(rt: &mut Runtime<S>) -> Vec<Rect> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn each_style_of_line_is_drawn_as_its_shapes_in_its_colour_and_thickness() {
    let mut rt = runtime(lines);
    let list = rt.frame().clone();
    let waves: Vec<_> = list
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Path { stroke, .. } => stroke.as_ref(),
            _ => None,
        })
        .collect();
    assert_eq!(waves.len(), 1, "one wavy line");
    assert_eq!(waves[0].stroke.width, 1.0);
    assert!(
        matches!(waves[0].paint, Paint::Solid(c) if c == INK),
        "its own colour"
    );
    let rects = solid_rects(&mut rt);
    // 1 dash set (several), 2 lines of the double, many dots, and one solid line: more than
    // a rect for each, and rects of three widths: the dots, the dashes and the long lines.
    let dots = rects.iter().filter(|r| r.w == r.h && r.h < 2.0).count();
    assert!(dots >= 8, "{dots} dots in {rects:?}");
    let long = rects.iter().filter(|r| r.w > 60.0 && r.h < 2.0).count();
    assert_eq!(
        long, 3,
        "the two lines of the double one and the solid one: {rects:?}"
    );
    // A thicker one is a thicker line.
    rt.update(|s, _| s.big = true);
    let list = rt.frame().clone();
    let wave = list
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Path { stroke, .. } => stroke.as_ref(),
            _ => None,
        })
        .expect("the wave");
    assert_eq!(wave.stroke.width, 2.0);
}

#[test]
fn degenerate_decoration_thickness_stays_bounded_and_finite() {
    let mut rt = runtime(|_, _| {
        col().child(
            rich([
                span("aaaaaaaaaa").underline_with(Line::dotted().thickness(1e-20)),
                span(" "),
                span("aaaaaaaaaa").underline_with(Line::dashed().thickness(1e-20)),
                span(" "),
                span("aaaaaaaaaa").underline_with(Line::wavy().thickness(1e-20)),
                span(" "),
                span("aaaaaaaaaa").underline_with(Line::solid().thickness(f32::NAN)),
                span(" "),
                span("aaaaaaaaaa").underline_with(Line::double().thickness(-2.0)),
            ])
            .font_size(14.0),
        )
    });
    let list = rt.frame().clone();
    assert!(
        list.cmds.len() < 10_000,
        "commands stay bounded: {}",
        list.cmds.len()
    );
    for cmd in &list.cmds {
        match cmd {
            Cmd::Rect { rect, .. } => {
                assert!(
                    rect.x.is_finite()
                        && rect.y.is_finite()
                        && rect.w.is_finite()
                        && rect.h.is_finite(),
                    "non-finite rect {rect:?}"
                );
            }
            Cmd::Path { path, stroke, .. } => {
                if let Some(s) = stroke {
                    assert!(s.stroke.width.is_finite() && s.stroke.width > 0.0);
                }
                for seg in path.segments() {
                    match *seg {
                        weft_gfx::Seg::Move(p) | weft_gfx::Seg::Line(p) => {
                            assert!(p.x.is_finite() && p.y.is_finite());
                        }
                        weft_gfx::Seg::Quad(c, p) => {
                            assert!(
                                c.x.is_finite()
                                    && c.y.is_finite()
                                    && p.x.is_finite()
                                    && p.y.is_finite()
                            );
                        }
                        weft_gfx::Seg::Cubic(c1, c2, p) => {
                            assert!(
                                c1.x.is_finite()
                                    && c1.y.is_finite()
                                    && c2.x.is_finite()
                                    && c2.y.is_finite()
                                    && p.x.is_finite()
                                    && p.y.is_finite()
                            );
                        }
                        weft_gfx::Seg::Close => {}
                    }
                }
            }
            _ => {}
        }
    }
}
