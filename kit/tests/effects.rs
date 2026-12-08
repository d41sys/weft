//! The effects in a running window: timed ones move on their clocks and stop asking for frames
//! when done, ambient ones ask for none while paused, and none moves under reduced motion.

#![forbid(unsafe_code)]

use serde_json::Value;
use weft::{Cx, El, Runtime, col, text};
use weft_kit::{
    BlobFx, CountFx, CountdownFx, CountdownModel, FlipFx, FlipModel, FxClock, FxPointer, GlitchFx,
    GradientFx, LetterFx, MatrixFx, ParticleFx, ShineFx, TiltFx, TypeFx, WeatherFx, WeatherKind,
};

const FRAME: f32 = 1.0 / 60.0;

#[derive(Default)]
struct State {
    typing: FxClock,
    letters: FxClock,
    count: FxClock,
    countdown: CountdownModel,
    completed: u32,
    flip: FlipModel,
    pointer: FxPointer,
    playing: bool,
}

fn timed(s: &State, cx: &Cx) -> El<State> {
    col()
        .w(600.0)
        .child(
            TypeFx::new("type", ["Hello"])
                .speed(10.0)
                .looping(false)
                .bind(&s.typing, |s: &mut State| &mut s.typing)
                .build(cx),
        )
        .child(
            LetterFx::new("letters", "SIGNAL")
                .bind(&s.letters, |s: &mut State| &mut s.letters)
                .build(cx),
        )
        .child(
            CountFx::new("count", 100.0)
                .duration(1.0)
                .bind(&s.count, |s: &mut State| &mut s.count)
                .build(cx),
        )
        .child(
            CountdownFx::new("countdown", "Launch", 0.0)
                .wheel(false)
                .bind(&s.countdown, |s: &mut State| &mut s.countdown)
                .on_complete(|s: &mut State, _| s.completed += 1)
                .build(cx),
        )
        .child(
            FlipFx::new("flip", "Card", text("Front"), text("Back"))
                .duration(0.5)
                .bind(&s.flip, |s: &mut State| &mut s.flip)
                .build(cx),
        )
        .child(
            TiltFx::new("tilt", col().w(200.0).h(100.0))
                .bind(&s.pointer, |s: &mut State| &mut s.pointer)
                .build(cx),
        )
}

fn ambient(s: &State, cx: &Cx) -> El<State> {
    let p = s.playing;
    col()
        .w(600.0)
        .child(
            GradientFx::new("grad")
                .width(300.0)
                .height(80.0)
                .grain(0.0)
                .playing(p)
                .build(cx),
        )
        .child(
            BlobFx::new("blob")
                .width(300.0)
                .height(80.0)
                .playing(p)
                .build(cx),
        )
        .child(
            WeatherFx::new("storm", WeatherKind::Storm)
                .width(300.0)
                .height(80.0)
                .playing(p)
                .build(cx),
        )
        .child(
            ParticleFx::new("dots")
                .width(300.0)
                .height(80.0)
                .playing(p)
                .build(cx),
        )
        .child(ShineFx::new("shine", "Shine").playing(p).build(cx))
        .child(GlitchFx::text("glitch", "Glitch").playing(p).build(cx))
}

fn runtime(state: State, view: fn(&State, &Cx) -> El<State>, reduced: bool) -> Runtime<State> {
    let mut rt = Runtime::new(state, view, (640.0, 900.0), 1.0, false);
    rt.set_reduced_motion(reduced);
    rt.frame();
    rt
}

/// Lets `seconds` go by a frame at a time, as a window would.
fn run(rt: &mut Runtime<State>, seconds: f32) {
    for _ in 0..(seconds / FRAME).round() as usize {
        rt.advance(FRAME);
        rt.frame();
    }
}

/// Every text shown in the window.
fn texts(rt: &mut Runtime<State>) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(t)) = m.get("text") {
                    out.push(t.clone());
                }
                m.values().for_each(|v| walk(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&rt.tree(), &mut out);
    out
}

fn shows(rt: &mut Runtime<State>, t: &str) -> bool {
    texts(rt).iter().any(|s| s == t)
}

#[test]
fn a_typewriter_types_at_its_speed_then_the_window_sleeps() {
    let mut rt = runtime(State::default(), timed, false);
    assert!(rt.timer_delay().is_some(), "it starts by itself");
    // A frame to start, then 0.35 s at ten letters a second.
    run(&mut rt, FRAME + 0.35);
    let e = rt.state().typing.elapsed();
    assert!((0.3..0.4).contains(&e), "elapsed {e}");
    assert!(shows(&mut rt, "Hel"), "{:?}", texts(&mut rt));
    run(&mut rt, 1.0);
    assert!(rt.state().typing.is_done());
    assert!(shows(&mut rt, "Hello"));
    // Letters and the count are done too.
    assert!(rt.state().letters.is_done() && rt.state().count.is_done());
    assert!(shows(&mut rt, "SIGNAL") && shows(&mut rt, "100"));
    assert_eq!(rt.timer_delay(), None, "nothing asks for a frame once done");
}

#[test]
fn a_count_slows_into_its_value() {
    let mut rt = runtime(State::default(), timed, false);
    run(&mut rt, FRAME + 0.5);
    let shown: Vec<f64> = texts(&mut rt)
        .iter()
        .filter_map(|t| t.parse::<f64>().ok())
        .collect();
    assert!(
        shown.iter().any(|&v| v > 50.0 && v < 100.0),
        "past half way at half time: {shown:?}"
    );
}

#[test]
fn a_countdown_ticks_each_second_and_completes_once() {
    let state = State {
        countdown: CountdownModel::new(3.0),
        ..State::default()
    };
    let mut rt = runtime(state, timed, false);
    assert!(shows(&mut rt, "03"));
    rt.advance(1.0);
    rt.frame();
    assert_eq!(rt.state().countdown.seconds(), 2);
    assert!(shows(&mut rt, "02"));
    for _ in 0..4 {
        rt.advance(1.0);
        rt.frame();
    }
    assert!(rt.state().countdown.is_done());
    assert_eq!(rt.state().completed, 1);
    assert!(shows(&mut rt, "00"));
    run(&mut rt, 2.0);
    assert_eq!(rt.timer_delay(), None);
}

#[test]
fn a_flip_turns_over_on_a_press_and_rests() {
    let mut rt = runtime(State::default(), timed, false);
    run(&mut rt, 2.0);
    assert!(rt.press_key("flip"));
    rt.frame();
    assert!(rt.state().flip.is_flipped() && rt.state().flip.is_turning());
    assert!(rt.timer_delay().is_some());
    run(&mut rt, 0.6);
    assert!(!rt.state().flip.is_turning());
    assert_eq!(rt.timer_delay(), None);
}

#[test]
fn tilt_follows_the_pointer_by_zone_and_rests_when_it_leaves() {
    let mut rt = runtime(State::default(), timed, false);
    let r = rt.rect_of("tilt").expect("tilt is laid out");
    rt.pointer_move(r.x + r.w * 0.9, r.y + r.h * 0.1);
    let (x, y) = rt.state().pointer.at().expect("the pointer is over it");
    assert!(x > 0.75 && y < 0.25, "({x}, {y})");
    rt.pointer_leave();
    assert_eq!(rt.state().pointer.at(), None);
}

#[test]
fn under_reduced_motion_timed_effects_show_their_end_at_once() {
    let mut rt = runtime(
        State {
            flip: FlipModel::new(),
            ..State::default()
        },
        timed,
        true,
    );
    assert!(shows(&mut rt, "Hello") && shows(&mut rt, "SIGNAL") && shows(&mut rt, "100"));
    assert_eq!(rt.timer_delay(), None);
    assert!(!rt.is_animating());
    // A flip changes face at once, without a turn waiting for frames.
    assert!(rt.press_key("flip"));
    rt.frame();
    assert!(rt.state().flip.is_flipped() && !rt.state().flip.is_turning());
    assert_eq!(rt.timer_delay(), None);
}

#[test]
fn ambient_effects_ask_for_nothing_while_paused() {
    let mut rt = runtime(State::default(), ambient, false);
    run(&mut rt, 0.5);
    assert!(!rt.is_animating(), "paused effects do not move");
    assert_eq!(rt.timer_delay(), None, "paused effects ask for no frames");

    rt.update(|s, _| s.playing = true);
    rt.frame();
    run(&mut rt, 0.1);
    assert!(
        rt.is_animating(),
        "drift, fall and twinkle run on the renderer"
    );
    assert!(
        rt.timer_delay().is_some(),
        "shine, glitch and lightning wake the view"
    );

    rt.update(|s, _| s.playing = false);
    rt.frame();
    run(&mut rt, 0.1);
    assert!(!rt.is_animating());
    assert_eq!(rt.timer_delay(), None, "paused again, the window sleeps");
}

#[test]
fn ambient_effects_are_still_under_reduced_motion() {
    let mut rt = runtime(
        State {
            playing: true,
            ..State::default()
        },
        ambient,
        true,
    );
    run(&mut rt, 0.5);
    assert!(!rt.is_animating());
    assert_eq!(rt.timer_delay(), None);
}

#[test]
fn a_matrix_wave_runs_once_and_sleeps_without_flicker() {
    fn view(s: &State, cx: &Cx) -> El<State> {
        MatrixFx::new("matrix")
            .width(200.0)
            .height(80.0)
            .duration(0.5)
            .bind(&s.typing, |s: &mut State| &mut s.typing)
            .build(cx)
    }
    let mut rt = runtime(State::default(), view, false);
    assert!(rt.timer_delay().is_some());
    run(&mut rt, 1.0);
    assert!(rt.state().typing.is_done());
    assert_eq!(rt.timer_delay(), None);
}
