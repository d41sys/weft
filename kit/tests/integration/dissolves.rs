//! The parts of `dissolves`: what a person sees and can do with them.

use weft::{Cx, El, Runtime, el, text};
use weft_gfx::{Cmd, Layer};
use weft_kit::{
    Dissolve, LetterBackdrop, LetterKind, LiveBackdrop, LiveKind, PictureFx, PictureLook,
};

struct Ui {
    shown: bool,
    strength: f32,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    weft::col()
        .child(
            Dissolve::new("d", s.shown, el().key("card").size(60.0, 40.0))
                .comes()
                .build(cx),
        )
        .child(
            PictureFx::new("p", PictureLook::Water, el().size(30.0, 30.0))
                .strength(s.strength)
                .build(cx),
        )
        .child(el().key("after").size(10.0, 10.0))
}

fn app() -> Runtime<Ui> {
    let ui = Ui {
        shown: true,
        strength: 0.0,
    };
    Runtime::new(ui, view, (300.0, 200.0), 1.0, false)
}

fn effects(rt: &mut Runtime<Ui>) -> Vec<Layer> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::PushLayer(l) if l.effect.is_some() => Some(l.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn what_dissolves_costs_nothing_at_rest_and_leaves_its_place_at_once() {
    let mut rt = app();
    assert!(
        effects(&mut rt).is_empty(),
        "at rest it is an ordinary element"
    );
    let below = rt.rect_of("after").unwrap().y;
    rt.update(|s, _| s.shown = false);
    rt.advance(0.3);
    assert_eq!(
        effects(&mut rt).len(),
        1,
        "half way it is drawn by the shader"
    );
    assert_eq!(rt.rect_of("after").unwrap().y, below - 40.0);
    rt.advance(1.0);
    assert!(effects(&mut rt).is_empty());
    rt.update(|s, _| s.shown = true);
    rt.advance(0.3);
    assert_eq!(effects(&mut rt).len(), 1, "it comes together the same way");
}

#[test]
fn under_reduced_motion_nothing_comes_apart() {
    let mut rt = app();
    rt.set_reduced_motion(true);
    rt.frame();
    rt.update(|s, _| s.shown = false);
    rt.advance(0.05);
    assert!(effects(&mut rt).is_empty());
}

#[test]
fn a_look_of_no_strength_is_no_look() {
    let mut rt = app();
    assert!(effects(&mut rt).is_empty());
    rt.update(|s, _| s.strength = 1.0);
    assert_eq!(effects(&mut rt).len(), 1);
}

#[test]
fn a_backdrop_is_as_high_as_what_is_in_front_of_it() {
    let view = |_: &(), cx: &Cx| {
        weft::col()
            .child(
                LiveBackdrop::new("live", LiveKind::Pond)
                    .child(el().h(70.0))
                    .build(cx),
            )
            .child(
                LetterBackdrop::new("letters", LetterKind::Tide)
                    .child(text("Hello"))
                    .build(cx)
                    .h(90.0),
            )
    };
    let mut rt = Runtime::new((), view, (300.0, 200.0), 1.0, false);
    assert_eq!(rt.rect_of("live").unwrap().h, 70.0);
    assert_eq!(rt.rect_of("letters").unwrap().h, 90.0);
    assert_eq!(rt.rect_of("live").unwrap().w, 300.0);
}
