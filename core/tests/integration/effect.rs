//! `El::effect` and `El::blur`: the layers they put an element in, as it rests, comes and goes.

use weft_base::Filter;
use weft_core::motion::Motion;
use weft_core::{Cx, El, Runtime, Shader, Transition, col, el};
use weft_gfx::{Cmd, Layer};

struct Ui {
    shader: Shader,
    here: bool,
    only_away: bool,
    progress: f32,
    blur: f32,
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    let card = || {
        let card = el()
            .key("card")
            .size(60.0, 40.0)
            .fill(weft_core::Color::BLACK)
            .blur(s.blur)
            .animate(Motion::linear(0.2))
            .effect(&s.shader)
            .shader_values([3.0])
            .effect_reach(10.0)
            .effect_progress(s.progress)
            .exit(Transition::new(Motion::linear(0.2)).effect(1.0).blur(4.0));
        if s.only_away {
            card.effect_only_away()
        } else {
            card
        }
    };
    col().children(s.here.then(card))
}

fn app(only_away: bool) -> Runtime<Ui> {
    let shader = Shader::effect("fn paint(at: vec2f) -> vec4f { return content(at); }")
        .expect("it is right");
    let ui = Ui {
        shader,
        here: true,
        only_away,
        progress: 0.0,
        blur: 0.0,
    };
    Runtime::new(ui, view, (300.0, 200.0), 1.0, false)
}

fn layer(rt: &mut Runtime<Ui>) -> Option<Layer> {
    rt.frame().cmds.iter().find_map(|c| match c {
        Cmd::PushLayer(l) => Some(l.clone()),
        _ => None,
    })
}

#[test]
fn an_effect_is_a_layer_of_the_element_and_its_reach() {
    let mut rt = app(false);
    let l = layer(&mut rt).expect("it has a layer");
    let e = l.effect.expect("with the effect");
    assert_eq!((e.rect.w, e.rect.h), (60.0, 40.0));
    assert_eq!((l.bounds.w, l.bounds.h), (80.0, 60.0));
    assert_eq!((e.values.as_slice(), e.progress), ([3.0].as_slice(), 0.0));
}

#[test]
fn one_only_away_costs_no_layer_at_rest_and_takes_the_element_away() {
    let mut rt = app(true);
    assert_eq!(layer(&mut rt), None);
    let views = {
        rt.update(|s, _| s.here = false);
        rt.frame();
        rt.stats().views_run
    };
    rt.advance(0.1);
    let l = layer(&mut rt).expect("on its way out");
    let gone = l.effect.expect("with the effect").progress;
    assert!((0.4..=0.6).contains(&gone), "half way: {gone}");
    assert!(
        matches!(l.filters.as_slice(), [Filter::Blur(b)] if (1.6..=2.4).contains(b)),
        "{:?}",
        l.filters
    );
    rt.advance(0.2);
    assert_eq!(layer(&mut rt), None, "it is gone");
    assert_eq!(rt.stats().views_run, views, "without the view");
}

#[test]
fn a_new_progress_and_blur_are_moved_to() {
    let mut rt = app(true);
    rt.frame();
    rt.update(|s, _| (s.progress, s.blur) = (0.8, 6.0));
    rt.frame();
    rt.advance(0.1);
    let l = layer(&mut rt).expect("it draws");
    let at = l.effect.expect("with the effect").progress;
    assert!((0.3..=0.5).contains(&at), "half way: {at}");
    rt.advance(0.2);
    let l = layer(&mut rt).expect("it draws");
    assert_eq!(l.effect.expect("with the effect").progress, 0.8);
    assert_eq!(l.filters, [Filter::Blur(6.0)]);
}

#[test]
fn reduced_motion_fades_what_a_shader_would_take_away() {
    let mut rt = app(true);
    rt.set_reduced_motion(true);
    rt.frame();
    rt.update(|s, _| s.here = false);
    rt.frame();
    rt.advance(0.05);
    let faint = rt.frame().cmds.iter().any(|c| match c {
        Cmd::PushLayer(l) => l.effect.is_some() || !l.filters.is_empty(),
        _ => false,
    });
    assert!(!faint, "no shader and no blur");
    rt.advance(1.0);
    assert!(rt.rect_of("card").is_none());
}

fn shaking(n: &u64, _: &Cx) -> El<u64> {
    el().key("box").size(40.0, 40.0).shake(*n)
}

/// How far out the box swings, frame by frame, until nothing moves.
fn swings(rt: &mut Runtime<u64>) -> Vec<f32> {
    let mut out = Vec::new();
    while rt.is_animating() && out.len() < 300 {
        rt.advance(1.0 / 120.0);
        out.push(rt.rect_of("box").expect("it is there").x);
    }
    out
}

#[test]
fn a_new_attempt_shakes_once_and_settles_where_it_was() {
    let mut rt = Runtime::new(4, shaking, (100.0, 100.0), 1.0, false);
    rt.frame();
    assert!(!rt.is_animating(), "the first number shakes nothing");
    rt.update(|n, _| *n = 5);
    rt.frame();
    let way = swings(&mut rt);
    let (left, right) = way
        .iter()
        .fold((0.0f32, 0.0f32), |(l, r), x| (l.min(*x), r.max(*x)));
    assert!(
        (3.0..=9.0).contains(&right) && left < -2.0,
        "{left} {right}"
    );
    let secs = way.len() as f32 / 120.0;
    assert!((0.2..=0.6).contains(&secs), "it took {secs} s");
    assert_eq!(rt.rect_of("box").expect("it is there").x, 0.0);

    rt.set_reduced_motion(true);
    rt.update(|n, _| *n = 6);
    rt.frame();
    assert!(!rt.is_animating());
}
