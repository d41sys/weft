//! Repeating motion: a value that runs back and forth or again and again, ends at the view's
//! value after a number of plays, and is not played with reduced motion or a hidden window.

use weft_core::motion::Motion;
use weft_core::{Color, Cx, El, Repeat, Runtime, Transition, col, el};
use weft_gfx::{Cmd, Paint};

struct Dot {
    /// The dot is dim (the target is 0.2), or at rest (1).
    dim: bool,
    motion: Motion,
    shifted: bool,
}

fn view(s: &Dot, _: &Cx) -> El<Dot> {
    col().child(
        el().key("dot")
            .size(10.0, 10.0)
            .fill(Color::BLACK)
            .opacity(if s.dim { 0.2 } else { 1.0 })
            .translate(if s.shifted { 40.0 } else { 0.0 }, 0.0)
            .animate(s.motion),
    )
}

fn dot(motion: Motion) -> Runtime<Dot> {
    let mut rt = Runtime::new(
        Dot {
            dim: false,
            motion,
            shifted: false,
        },
        view,
        (100.0, 50.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

/// The dot's opacity as drawn: of its layer, or of its black fill, drawn fainter in place of a
/// layer that would hold only it.
fn opacity(rt: &mut Runtime<Dot>) -> f32 {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) => Some(l.opacity),
            Cmd::Rect {
                paint: Paint::Solid(c),
                ..
            } => Some(c.a),
            _ => None,
        })
        .unwrap_or(1.0)
}

fn dim(rt: &mut Runtime<Dot>) {
    rt.update(|s, _| s.dim = true);
    rt.frame();
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

const STEP: f32 = 0.25;

/// 1 → 0.2 and back, linear, in a second each way.
fn breathing() -> Motion {
    Motion::linear(1.0).repeat(Repeat::Forever, true)
}

#[test]
fn a_repeating_value_goes_there_and_back_and_never_stops() {
    let mut rt = dot(breathing());
    dim(&mut rt);
    let mut seen = Vec::new();
    for _ in 0..24 {
        rt.advance(STEP);
        seen.push(opacity(&mut rt));
        assert!(rt.is_animating(), "still breathing");
    }
    // Down for a second, up for a second, again; three turns in all.
    let wave = |t: f32| {
        let phase = t % 2.0;
        let down = if phase <= 1.0 { phase } else { 2.0 - phase };
        1.0 - 0.8 * down
    };
    for (i, v) in seen.iter().enumerate() {
        let t = (i + 1) as f32 * STEP;
        assert!(near(*v, wave(t)), "t={t}: {v} vs {}", wave(t));
    }
    assert!(seen.iter().any(|&v| near(v, 0.2)) && seen.iter().any(|&v| near(v, 1.0)));
}

#[test]
fn without_alternating_every_play_starts_again_from_where_the_first_started() {
    let mut rt = dot(Motion::linear(1.0).repeat(Repeat::Forever, false));
    dim(&mut rt);
    let mut at = |dt: f32| {
        rt.advance(dt);
        opacity(&mut rt)
    };
    assert!(near(at(0.5), 0.6));
    assert!(near(at(0.4), 0.28), "nearly at the end of the first play");
    assert!(
        near(at(0.1), 1.0),
        "it starts again at the start, not back down the way"
    );
    assert!(near(at(0.25), 0.8));
    assert!(near(at(0.5), 0.4));
}

#[test]
fn a_number_of_plays_ends_at_the_views_value() {
    // Three plays toward it, with the two runs back between them: five seconds.
    let mut rt = dot(Motion::linear(1.0).repeat(Repeat::Times(3), true));
    dim(&mut rt);
    let mut t = 0.0;
    while rt.is_animating() {
        rt.advance(STEP);
        t += STEP;
        assert!(t < 10.0, "it ended");
    }
    assert!(near(t, 5.0), "five legs of a second: {t}");
    assert!(near(opacity(&mut rt), 0.2), "at the view's value");

    // Plays that start again do not run back: two of them are two seconds.
    let mut rt = dot(Motion::linear(1.0).repeat(Repeat::Times(2), false));
    dim(&mut rt);
    let mut t = 0.0;
    while rt.is_animating() {
        rt.advance(STEP);
        t += STEP;
    }
    assert!(near(t, 2.0), "{t}");
    assert!(near(opacity(&mut rt), 0.2));
}

#[test]
fn one_play_is_no_repeat() {
    for times in [Repeat::Times(0), Repeat::Times(1)] {
        let mut rt = dot(Motion::linear(1.0).repeat(times, true));
        dim(&mut rt);
        let mut t = 0.0;
        while rt.is_animating() {
            rt.advance(STEP);
            t += STEP;
        }
        assert!(near(t, 1.0), "{t}");
    }
}

#[test]
fn a_spring_repeats_too_and_comes_to_rest() {
    let mut rt = dot(Motion::spring(200.0, 20.0).repeat(Repeat::Times(2), true));
    dim(&mut rt);
    let mut t = 0.0;
    while rt.is_animating() {
        rt.advance(STEP);
        t += STEP;
        assert!(t < 40.0, "it settled");
    }
    assert!(near(opacity(&mut rt), 0.2));
}

#[test]
fn a_new_target_ends_the_loop() {
    let mut rt = dot(breathing());
    dim(&mut rt);
    rt.advance(0.5);
    rt.advance(1.0);
    assert!(rt.is_animating());
    // The view has the dot at rest again, with an ordinary motion.
    rt.update(|s, _| {
        s.dim = false;
        s.motion = Motion::linear(0.5);
    });
    rt.frame();
    let mut t = 0.0;
    while rt.is_animating() {
        rt.advance(0.1);
        t += 0.1;
        assert!(t < 3.0);
    }
    assert!(near(opacity(&mut rt), 1.0));
}

#[test]
fn something_else_changing_does_not_restart_the_loop() {
    let mut rt = dot(breathing());
    dim(&mut rt);
    rt.advance(0.75);
    let before = opacity(&mut rt);
    // A change that does not touch the dot's value: the loop goes on from where it is.
    rt.update(|_, a| a.request_frame());
    rt.frame();
    assert!(near(opacity(&mut rt), before));
    rt.advance(0.25);
    assert!(near(opacity(&mut rt), 0.2));
}

#[test]
fn reduced_motion_stops_it_and_holds_the_middle() {
    let mut rt = dot(breathing());
    dim(&mut rt);
    rt.advance(0.25);
    assert!(rt.is_animating());

    rt.set_reduced_motion(true);
    rt.frame();
    assert!(!rt.is_animating(), "nothing keeps the window drawing");
    let held = opacity(&mut rt);
    assert!(near(held, 0.6), "the middle of 1 and 0.2: {held}");
    rt.advance(5.0);
    assert!(near(opacity(&mut rt), 0.6), "and it stays");
    assert!(!rt.is_animating());

    // Switched off again, it breathes.
    rt.set_reduced_motion(false);
    rt.frame();
    assert!(rt.is_animating());
    rt.advance(0.4);
    assert!((opacity(&mut rt) - 0.6).abs() > 0.05, "it moves");
}

#[test]
fn a_loop_that_starts_with_reduced_motion_on_never_plays() {
    let mut rt = dot(breathing());
    rt.set_reduced_motion(true);
    dim(&mut rt);
    assert!(!rt.is_animating());
    assert!(near(opacity(&mut rt), 0.6));
    // The dot going back to rest is a fade of no more than a moment, and no loop.
    rt.update(|s, _| {
        s.dim = false;
        s.motion = Motion::ease(0.3);
    });
    rt.frame();
    let mut t = 0.0;
    while rt.is_animating() {
        rt.advance(0.05);
        t += 0.05;
        assert!(t < 1.0);
    }
    assert!(near(opacity(&mut rt), 1.0));
}

#[test]
fn a_place_that_loops_holds_the_middle_under_reduced_motion_too() {
    let mut rt = dot(breathing());
    rt.update(|s, _| s.shifted = true);
    rt.frame();
    rt.advance(0.5);
    let x = rt.rect_of("dot").unwrap().x;
    assert!(near(x, 20.0), "half way out: {x}");
    rt.set_reduced_motion(true);
    rt.frame();
    assert!(!rt.is_animating());
    assert!(near(rt.rect_of("dot").unwrap().x, 20.0));
    rt.advance(3.0);
    assert!(near(rt.rect_of("dot").unwrap().x, 20.0));
}

#[test]
fn a_hidden_window_pauses_it_and_a_shown_one_goes_on_from_where_it_was() {
    let mut rt = dot(breathing());
    dim(&mut rt);
    rt.advance(0.5);
    let at = opacity(&mut rt);
    rt.set_hidden(true);
    rt.frame();
    assert!(!rt.is_animating(), "no frames are asked of a hidden window");
    rt.advance(3.0);
    assert!(near(opacity(&mut rt), at), "no time passed for the dot");
    rt.set_hidden(false);
    assert!(rt.is_animating());
    rt.advance(0.25);
    assert!(
        near(opacity(&mut rt), at - 0.2),
        "and it goes on: {}",
        opacity(&mut rt)
    );
}

#[test]
fn an_ordinary_motion_is_not_paused_by_a_hidden_window() {
    let mut rt = dot(Motion::linear(1.0));
    rt.set_hidden(true);
    dim(&mut rt);
    assert!(rt.is_animating(), "the rest of the screen still arrives");
    rt.advance(1.5);
    assert!(near(opacity(&mut rt), 0.2));
}

/// A dot that breathes for ever next to a box that grows once.
struct Pair {
    dim: bool,
    wide: bool,
}

fn pair_view(s: &Pair, _: &Cx) -> El<Pair> {
    col()
        .child(
            el().key("dot")
                .size(10.0, 10.0)
                .fill(Color::BLACK)
                .opacity(if s.dim { 0.2 } else { 1.0 })
                .animate(breathing()),
        )
        .child(
            el().key("box")
                .size(if s.wide { 80.0 } else { 40.0 }, 10.0)
                .fill(Color::BLACK)
                .animate(Motion::ease(0.3)),
        )
}

fn pair() -> Runtime<Pair> {
    Runtime::new(
        Pair {
            dim: false,
            wide: false,
        },
        pair_view,
        (200.0, 100.0),
        1.0,
        false,
    )
}

fn run_script(
    rt: &mut Runtime<Pair>,
    source: &str,
) -> Result<weft_core::script::Report, weft_core::script::ScriptError> {
    let dir = std::env::temp_dir();
    let mut options = weft_core::script::Options::new("repeat.weft", &dir);
    options.pictures = false;
    weft_core::script::run(rt, source, &options)
}

#[test]
fn settle_ends_with_a_dot_that_breathes_and_leaves_it_breathing() {
    let mut rt = pair();
    rt.frame();
    // The dot is moving for ever; the box grows over 0.3 s. `settle` waits for the box only.
    rt.update(|s, _| {
        s.dim = true;
        s.wide = true;
    });
    run_script(&mut rt, "settle\nexpect box w = 80\n").expect("settles");
    assert!(rt.is_animating(), "the dot still breathes");
    assert!(rt.is_moving(), "and the window is still drawn for it");
    assert!(!rt.is_settling(), "but nothing is on its way to rest");
}

#[test]
fn settle_is_the_same_on_every_run_with_the_dot_breathing() {
    let phase = || {
        let mut rt = pair();
        rt.frame();
        rt.update(|s, _| {
            s.dim = true;
            s.wide = true;
        });
        run_script(&mut rt, "settle\n").expect("settles");
        first_layer_opacity(&mut rt)
    };
    assert_eq!(phase(), phase());
}

fn first_layer_opacity(rt: &mut Runtime<Pair>) -> f32 {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) => Some(l.opacity),
            _ => None,
        })
        .unwrap_or(1.0)
}

#[test]
fn settle_still_waits_for_plays_that_end() {
    let mut rt = dot(Motion::linear(1.0).repeat(Repeat::Times(3), true));
    dim(&mut rt);
    let dir = std::env::temp_dir();
    let mut options = weft_core::script::Options::new("repeat.weft", &dir);
    options.pictures = false;
    weft_core::script::run(&mut rt, "settle\n", &options).expect("settles");
    assert!(!rt.is_animating(), "five legs of a second, then at rest");
    assert!(near(opacity(&mut rt), 0.2));
}

/// A box that its `enter` turns for as long as it is there.
fn turning(motion: &Motion, _: &Cx) -> El<Motion> {
    col().child(
        el().key("spin")
            .size(20.0, 10.0)
            .fill(Color::BLACK)
            .enter(Transition::new(*motion).turn(-360.0)),
    )
}

/// Whether the box is drawn turned: in a layer of its own.
fn turned(rt: &mut Runtime<Motion>) -> bool {
    rt.frame()
        .cmds
        .iter()
        .any(|c| matches!(c, Cmd::PushLayer(l) if !l.transform.is_identity()))
}

#[test]
fn reduced_motion_leaves_an_element_that_spins_upright_and_it_spins_again_after() {
    for alternate in [false, true] {
        let motion = Motion::linear(1.0).repeat(Repeat::Forever, alternate);
        let mut rt = Runtime::new(motion, turning, (100.0, 50.0), 1.0, false);
        rt.frame();
        rt.advance(0.3);
        assert!(turned(&mut rt));

        rt.set_reduced_motion(true);
        assert!(!turned(&mut rt), "upright at once");
        rt.advance(1.0);
        assert!(!turned(&mut rt) && !rt.is_animating());

        rt.set_reduced_motion(false);
        rt.frame();
        assert!(rt.is_animating());
        rt.advance(0.3);
        assert!(turned(&mut rt), "it spins again");
    }
}
