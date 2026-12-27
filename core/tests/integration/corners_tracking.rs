//! The radius of each corner, the room between letters, and the serif family.

use weft_base::Radii;
use weft_core::{Color, Cx, El, Family, Runtime, Theme, col, el, rich, row, span, text};
use weft_gfx::{Cmd, DisplayList, Paint};

const RED: Color = Color::new(0.9, 0.1, 0.1, 1.0);

struct Page {
    corners: [f32; 4],
}

fn view(s: &Page, _: &Cx) -> El<Page> {
    col().fill(Color::WHITE).pad(20.0).child(
        el().key("card")
            .size(100.0, 60.0)
            .fill(RED)
            .radius_corners(s.corners),
    )
}

fn rt(corners: [f32; 4], scale: f32) -> Runtime<Page> {
    Runtime::new(Page { corners }, view, (140.0, 100.0), scale, false)
}

fn fills(list: &DisplayList) -> Vec<Radii> {
    list.cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                radii,
                paint: Paint::Solid(p),
                ..
            } if *p == RED => Some(*radii),
            _ => None,
        })
        .collect()
}

#[test]
fn each_corner_is_drawn_with_its_own_radius() {
    let mut rt = rt([30.0, 12.0, 0.0, 6.0], 1.0);
    assert_eq!(
        fills(rt.frame()),
        [Radii {
            tl: 30.0,
            tr: 12.0,
            br: 0.0,
            bl: 6.0
        }]
    );
}

#[test]
fn radii_that_do_not_fit_a_side_are_scaled_down_together() {
    // 60 + 60 along a 60 px side: half of each.
    let mut rt = rt([60.0, 0.0, 0.0, 60.0], 1.0);
    assert_eq!(
        fills(rt.frame()),
        [Radii {
            tl: 30.0,
            tr: 0.0,
            br: 0.0,
            bl: 30.0
        }]
    );
}

#[test]
fn radius_is_the_same_radius_at_all_four_corners() {
    struct One;
    fn one(_: &One, _: &Cx) -> El<One> {
        el().key("card").size(50.0, 50.0).fill(RED).radius(9.0)
    }
    let mut rt = Runtime::new(One, one, (60.0, 60.0), 1.0, false);
    assert_eq!(fills(rt.frame()), [Radii::all(9.0)]);
}

fn picture(rt: &mut Runtime<Page>) -> Option<weft_core::RgbaImage> {
    match rt.snapshot() {
        Ok(image) => Some(image),
        Err(e) if std::env::var_os("WEFT_NO_GPU").is_some() => {
            eprintln!("SKIPPED picture check: WEFT_NO_GPU is set ({e})");
            None
        }
        Err(e) => panic!("no picture: {e}"),
    }
}

fn px(image: &weft_core::RgbaImage, x: f32, y: f32) -> [u8; 3] {
    let i = (y as usize * image.width as usize + x as usize) * 4;
    [image.data[i], image.data[i + 1], image.data[i + 2]]
}

fn red(p: [u8; 3]) -> bool {
    p[0] > 200 && p[1] < 60 && p[2] < 60
}

fn white(p: [u8; 3]) -> bool {
    p.iter().all(|&c| c > 245)
}

#[test]
fn the_pixels_at_a_round_corner_are_the_page_and_at_a_square_one_the_card() {
    // The card is at (20, 20), 100 x 60. Only the top left corner is round, by 30 px; at its
    // outer pixel the page shows, 12 px in along the diagonal the card does.
    for scale in [1.0, 2.0] {
        let mut rt = rt([30.0, 0.0, 0.0, 0.0], scale);
        let Some(image) = picture(&mut rt) else {
            return;
        };
        let at = |x: f32, y: f32| px(&image, x * scale, y * scale);
        assert!(
            white(at(21.0, 21.0)),
            "scale {scale}: the round corner is cut"
        );
        assert!(red(at(35.0, 35.0)), "scale {scale}: inside the arc");
        assert!(red(at(60.0, 22.0)), "scale {scale}: the straight top edge");
        assert!(
            red(at(119.0, 21.0)),
            "scale {scale}: the top right corner is square"
        );
        assert!(
            red(at(119.0, 79.0)),
            "scale {scale}: the bottom right corner is square"
        );
        assert!(
            red(at(21.0, 79.0)),
            "scale {scale}: the bottom left corner is square"
        );
    }
    // The other way round: only the bottom right is round.
    let mut rt = rt([0.0, 0.0, 30.0, 0.0], 1.0);
    let Some(image) = picture(&mut rt) else {
        return;
    };
    assert!(white(px(&image, 119.0, 79.0)), "bottom right is cut");
    assert!(red(px(&image, 21.0, 21.0)), "top left is square");
    assert!(red(px(&image, 21.0, 79.0)));
    assert!(red(px(&image, 119.0, 21.0)));
}

#[test]
fn a_change_of_radii_moves_with_animate() {
    struct Moving(bool);
    fn moving(s: &Moving, _: &Cx) -> El<Moving> {
        el().key("card")
            .size(100.0, 60.0)
            .fill(RED)
            .radius_corners(if s.0 {
                [30.0, 0.0, 0.0, 0.0]
            } else {
                [0.0, 0.0, 0.0, 30.0]
            })
            .animate(weft_core::motion::Motion::ease(0.2))
    }
    let mut rt = Runtime::new(Moving(false), moving, (140.0, 100.0), 1.0, false);
    assert_eq!(
        fills(rt.frame()),
        [Radii {
            tl: 0.0,
            tr: 0.0,
            br: 0.0,
            bl: 30.0
        }]
    );
    rt.update(|s, _| s.0 = true);
    rt.advance(0.1);
    let mid = fills(rt.frame())[0];
    assert!(
        mid.tl > 0.0 && mid.tl < 30.0 && mid.bl > 0.0 && mid.bl < 30.0,
        "{mid:?}"
    );
    for _ in 0..30 {
        rt.advance(0.1);
    }
    assert_eq!(
        fills(rt.frame()),
        [Radii {
            tl: 30.0,
            tr: 0.0,
            br: 0.0,
            bl: 0.0
        }]
    );
}

// ---- Letter spacing ----

struct Words {
    build: Box<dyn Fn() -> El<Words>>,
}

fn shown(s: &Words, _: &Cx) -> El<Words> {
    (s.build)()
}

/// The width of the text (or paragraph) `build` makes, as a row lays it out.
fn width_of(build: impl Fn() -> El<Words> + 'static) -> f32 {
    let build: Box<dyn Fn() -> El<Words>> = Box::new(move || row().child(build().key("t")));
    let mut rt = Runtime::new(Words { build }, shown, (800.0, 200.0), 1.0, false);
    rt.rect_of("t").expect("the text").w
}

#[test]
fn letter_spacing_adds_its_room_after_each_letter() {
    let word = "Spacing";
    let plain = width_of(move || text(word));
    for px in [1.0_f32, 2.5, 4.0] {
        let spaced = width_of(move || text(word).letter_spacing(px));
        let n = word.chars().count() as f32;
        assert!(
            (spaced - plain - n * px).abs() < 0.05,
            "{px}: {spaced} against {plain} for {n} letters"
        );
    }
    // Negative closes it up.
    let tight = width_of(move || text(word).letter_spacing(-1.0));
    assert!(
        (plain - tight - 7.0).abs() < 0.05,
        "{tight} against {plain}"
    );
}

#[test]
fn a_run_takes_the_spacing_of_its_paragraph_unless_it_names_its_own() {
    let plain = width_of(|| rich([span("ab"), span("cd")]));
    let all = width_of(|| rich([span("ab"), span("cd")]).letter_spacing(2.0));
    assert!((all - plain - 8.0).abs() < 0.05, "{all} against {plain}");
    let one = width_of(|| rich([span("ab").letter_spacing(3.0), span("cd")]));
    assert!((one - plain - 6.0).abs() < 0.05, "{one} against {plain}");
    let own = width_of(|| rich([span("ab").letter_spacing(3.0), span("cd")]).letter_spacing(2.0));
    assert!(
        (own - plain - 6.0 - 4.0).abs() < 0.05,
        "{own} against {plain}"
    );
}

#[test]
fn spacing_makes_text_wrap_earlier() {
    fn view(_: &(), _: &Cx) -> El<()> {
        row().child(
            col()
                .w(120.0)
                .child(text("aaaa bbbb cccc").key("t").letter_spacing(0.0)),
        )
    }
    fn spaced(_: &(), _: &Cx) -> El<()> {
        row().child(
            col()
                .w(120.0)
                .child(text("aaaa bbbb cccc").key("t").letter_spacing(6.0)),
        )
    }
    let mut plain = Runtime::new((), view, (300.0, 300.0), 1.0, false);
    let mut wide = Runtime::new((), spaced, (300.0, 300.0), 1.0, false);
    let (a, b) = (plain.rect_of("t").unwrap(), wide.rect_of("t").unwrap());
    assert!(b.h > a.h, "{b:?} has more lines than {a:?}");
}

// ---- The serif family ----

#[test]
fn the_theme_has_a_serif_family_and_a_text_can_use_it() {
    if !weft_text::system_fonts() {
        eprintln!("skipped: the bundled font has no serif face (run without WEFT_FONTS=bundled)");
        return;
    }
    let t = Theme::light();
    assert_eq!(t.text.family_serif, "ui-serif");
    let sample = "Serif sample: Wxyz";
    let sans = width_of(move || text(sample));
    let serif = width_of(move || text(sample).family(Family::Serif));
    let mono = width_of(move || text(sample).family(Family::Mono));
    assert!(serif > 0.0);
    assert!(
        (serif - sans).abs() > 1.0,
        "serif {serif} is not the text family's {sans}"
    );
    assert!(
        (serif - mono).abs() > 1.0,
        "serif {serif} is not the monospace's {mono}"
    );
    // A run names it too, and the paragraph's family is what the others take.
    let run = width_of(move || rich([span(sample).serif()]));
    assert!((run - serif).abs() < 0.05, "{run} against {serif}");
    let para = width_of(move || rich([span(sample)]).family(Family::Serif));
    assert!((para - serif).abs() < 0.05, "{para} against {serif}");
}

#[test]
fn the_serif_token_is_what_the_text_is_set_in() {
    // A theme whose serif is the monospace family sets serif text in monospace.
    let build: Box<dyn Fn() -> El<Words>> =
        Box::new(|| row().child(text("Serif sample: Wxyz").key("t").family(Family::Serif)));
    let mut mono_rt = Runtime::new(Words { build }, shown, (800.0, 200.0), 1.0, false);
    let mut theme = Theme::light();
    theme.text.family_serif = theme.text.family_mono;
    mono_rt.set_theme(theme);
    let as_mono = mono_rt.rect_of("t").unwrap().w;
    let want = width_of(|| text("Serif sample: Wxyz").family(Family::Mono));
    assert!((as_mono - want).abs() < 0.05, "{as_mono} against {want}");
}
