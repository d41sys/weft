//! The effects in a running window: timed ones move on their clocks and stop asking for frames
//! when done, ambient ones ask for none while paused, and none moves under reduced motion.

use serde_json::Value;
use weft::{Cx, El, Runtime, col, text};
use weft_kit::{
    BlobFx, Button, CountFx, CountdownFx, CountdownModel, FlipFx, FlipModel, FxClock, FxPointer,
    GlitchFx, GradientFx, HoldToConfirm, LetterFx, MatrixFx, ParticleFx, ShineFx, TiltCard,
    TiltCardModel, TiltEffect, TiltFx, TypeFx, WeatherFx, WeatherKind,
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
                .sides("Picture", "Words")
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

/// Every text shown in the window, and what each keyed element shows letter by letter: the
/// texts in it, joined.
fn shown(rt: &mut Runtime<State>) -> Vec<String> {
    fn joined(v: &Value, out: &mut String) {
        match v {
            Value::Object(m) => {
                if let Some(Value::String(t)) = m.get("text") {
                    out.push_str(t);
                }
                m.values().for_each(|v| joined(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| joined(v, out)),
            _ => {}
        }
    }
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                if m.contains_key("key") {
                    let mut all = String::new();
                    joined(v, &mut all);
                    out.push(all);
                }
                m.values().for_each(|v| walk(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = texts(rt);
    walk(&rt.tree(), &mut out);
    out
}

fn shows(rt: &mut Runtime<State>, t: &str) -> bool {
    shown(rt).iter().any(|s| s == t)
}

/// The number a count shows on its wheels: on each, the figure in its slot, the leading first.
fn count_shows(rt: &mut Runtime<State>, key: &str) -> Option<f64> {
    fn centre(v: &Value) -> f64 {
        let b = &v["bounds"];
        b["y"].as_f64().unwrap_or(0.0) + b["h"].as_f64().unwrap_or(0.0) / 2.0
    }
    fn figures(v: &Value, out: &mut Vec<(f64, String)>) {
        if let Some(Value::String(t)) = v.get("text") {
            out.push((centre(v), t.clone()));
        }
        if let Some(Value::Array(a)) = v.get("children") {
            a.iter().for_each(|c| figures(c, out));
        }
    }
    fn walk(v: &Value, slot: f64, wheel: &str, out: &mut Vec<(u32, String)>) {
        let key = v.get("key").and_then(Value::as_str).unwrap_or("");
        if let Some(place) = key.strip_prefix(wheel).and_then(|p| p.parse::<u32>().ok()) {
            let mut all = Vec::new();
            figures(v, &mut all);
            if let Some((_, t)) = all
                .into_iter()
                .min_by(|a, b| (a.0 - slot).abs().total_cmp(&(b.0 - slot).abs()))
            {
                out.push((place, t));
            }
            return;
        }
        if let Some(Value::Array(a)) = v.get("children") {
            a.iter().for_each(|c| walk(c, centre(v), wheel, out));
        }
    }
    let mut places = Vec::new();
    walk(&rt.tree(), 0.0, &format!("{key}:p"), &mut places);
    places.sort_by(|a, b| b.0.cmp(&a.0));
    places
        .into_iter()
        .map(|(_, t)| t)
        .collect::<String>()
        .parse()
        .ok()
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
    assert!(shows(&mut rt, "SIGNAL"));
    assert_eq!(count_shows(&mut rt, "count"), Some(100.0));
    assert_eq!(rt.timer_delay(), None, "nothing asks for a frame once done");
}

#[test]
fn a_count_slows_into_its_value() {
    let mut rt = runtime(State::default(), timed, false);
    run(&mut rt, FRAME + 0.5);
    let at = count_shows(&mut rt, "count");
    assert!(
        at.is_some_and(|v| v > 50.0 && v < 100.0),
        "past half way at half time: {at:?}"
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
    assert_eq!(crate::common::node(&mut rt, "flip")["value"], "Picture");
    let told = |rt: &mut Runtime<State>, words: &str| {
        format!("{:?}", rt.a11y_json().expect("a tree")).contains(&format!("\"{words}\""))
    };
    assert!(told(&mut rt, "Front") && !told(&mut rt, "Back"));
    assert!(rt.press_key("flip"));
    rt.frame();
    assert!(rt.state().flip.is_flipped() && rt.state().flip.is_turning());
    assert!(rt.timer_delay().is_some());
    run(&mut rt, 0.6);
    assert!(!rt.state().flip.is_turning());
    assert_eq!(rt.timer_delay(), None);
    assert_eq!(crate::common::node(&mut rt, "flip")["value"], "Words");
    assert!(told(&mut rt, "Back") && !told(&mut rt, "Front"));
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
    assert!(shows(&mut rt, "Hello") && shows(&mut rt, "SIGNAL"));
    assert!(shows(&mut rt, "100") || count_shows(&mut rt, "count") == Some(100.0));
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

#[test]
fn an_autostart_typewriter_scrolled_out_of_view_asks_for_no_timer() {
    fn below(s: &State, cx: &Cx) -> El<State> {
        col().size(400.0, 300.0).child(
            col()
                .key("list")
                .size(400.0, 300.0)
                .scroll_y()
                .child(weft::el().w(10.0).h(1000.0))
                .child(
                    TypeFx::new("type", ["Hello"])
                        .bind(&s.typing, |s: &mut State| &mut s.typing)
                        .build(cx),
                ),
        )
    }
    let mut rt = runtime(State::default(), below, false);
    assert_eq!(rt.timer_delay(), None, "out of sight, it waits to be seen");
    assert!(rt.state().typing.is_idle(), "and has not started");

    assert!(rt.scroll_by("list", 0.0, 1000.0));
    rt.frame();
    assert!(rt.timer_delay().is_some(), "in sight, it starts");
    run(&mut rt, 0.2);
    assert!(rt.state().typing.is_running());
}

#[derive(Default)]
struct TiltCardState {
    model: TiltCardModel,
    clicks: u32,
}

fn tilt_card_view(s: &TiltCardState, cx: &Cx) -> El<TiltCardState> {
    col().size(400.0, 300.0).pad(40.0).child(
        TiltCard::new(
            "demo-tilt",
            col()
                .size(240.0, 150.0)
                .pad(16.0)
                .fill(weft::Color::rgba8(24, 24, 34, 255))
                .child(
                    weft::el()
                        .key("inner-btn")
                        .size(80.0, 32.0)
                        .fill(weft::Color::rgba8(80, 140, 255, 255))
                        .on_press(|s: &mut TiltCardState| s.clicks += 1),
                ),
        )
        .tilt_limit(15.0)
        .scale(1.05)
        .perspective(1200.0)
        .effect(TiltEffect::Evade)
        .spotlight(true)
        .bind(&s.model, |s: &mut TiltCardState| &mut s.model)
        .build(cx),
    )
}

#[test]
fn tilt_card_tracks_pointer_continuously_and_keeps_children_clickable() {
    let mut rt = Runtime::new(
        TiltCardState::default(),
        tilt_card_view,
        (400.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    let r = rt.rect_of("demo-tilt").expect("tilt card laid out");

    // Moving pointer over bottom-right corner sets continuous coordinates and Evade angles.
    rt.pointer_move(r.x + r.w * 0.9, r.y + r.h * 0.9);
    rt.frame();
    assert!(rt.state().model.is_hovered());
    let (px, py) = rt.state().model.position();
    assert!(
        (px - 0.9).abs() < 0.02 && (py - 0.9).abs() < 0.02,
        "({px}, {py})"
    );
    let (rx, ry) = rt.state().model.angles(15.0, TiltEffect::Evade);
    assert!(rx < -10.0 && ry > 10.0, "evade tilt angles: ({rx}, {ry})");

    // Wait for the 0.2s ease-out animation to settle, then click the inner button.
    for _ in 0..20 {
        rt.advance(FRAME);
        rt.frame();
    }
    let btn = rt.rect_of("inner-btn").expect("inner button laid out");
    rt.press_at(btn.x + btn.w * 0.5, btn.y + btn.h * 0.5);
    assert_eq!(
        rt.state().clicks,
        1,
        "spotlight overlay must ignore pointer so inner button stays clickable"
    );

    // Leaving resets hover and angles to rest.
    rt.pointer_leave();
    rt.frame();
    assert!(!rt.state().model.is_hovered());
    assert_eq!(rt.state().model.angles(15.0, TiltEffect::Evade), (0.0, 0.0));
}

#[test]
fn the_side_of_a_flip_card_that_is_up_takes_the_press() {
    fn view(s: &(u32, u32), cx: &Cx) -> El<(u32, u32)> {
        let side = |key: &str| Button::new(key.to_string(), "Go");
        col()
            .key("root")
            .child(
                FlipFx::new(
                    "flip",
                    "Card",
                    side("front")
                        .on_press(|s: &mut (u32, u32), _| s.0 += 1)
                        .build(cx),
                    side("back")
                        .on_press(|s: &mut (u32, u32), _| s.1 += 1)
                        .build(cx),
                )
                .sides("Picture", "Words")
                .pressable(false)
                .build(cx),
            )
            .child(text(format!("{}", s.0)))
    }
    let mut rt = Runtime::new((0, 0), view, (400.0, 300.0), 1.0, false);
    rt.frame();
    let r = rt.rect_of("front").expect("the front's button");
    rt.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.pointer_up(r.x + r.w / 2.0, r.y + r.h / 2.0);
    assert_eq!(*rt.state(), (1, 0));
}

#[test]
fn a_hold_in_an_overlay_that_takes_no_focus_confirms() {
    #[derive(Default)]
    struct Purge {
        holding: bool,
        confirmed: u32,
    }
    fn view(s: &Purge, cx: &Cx) -> El<Purge> {
        let button = HoldToConfirm::new("purge", "Hold to purge", "Purged")
            .holding(s.holding)
            .on_hold(|s: &mut Purge, _, on| s.holding = on)
            .on_confirm(|s: &mut Purge, _| s.confirmed += 1)
            .build(cx);
        col()
            .key("root")
            .child(col().key("anchor").w(200.0).h(20.0))
            .child(
                weft::overlay()
                    .key("pop")
                    .no_focus()
                    .anchor("anchor")
                    .child(button),
            )
    }
    let mut rt = Runtime::new(Purge::default(), view, (400.0, 300.0), 1.0, false);
    rt.frame();
    rt.frame();
    let r = rt.rect_of("purge").unwrap();
    rt.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
    // Longer than two durations, with the button down all the while.
    for _ in 0..150 {
        rt.advance(FRAME);
        rt.frame();
    }
    assert_eq!(rt.state().confirmed, 1);
    // A key held down past it starts no other hold.
    assert!(rt.focus("purge"));
    let again = weft::KeyEvent {
        repeat: true,
        ..weft::KeyEvent::new("Enter")
    };
    rt.key_down(&again);
    for _ in 0..150 {
        rt.advance(FRAME);
        rt.frame();
    }
    assert_eq!(rt.state().confirmed, 1);
}

#[test]
fn a_hold_whose_button_went_away_confirms_nothing_when_it_comes_back() {
    #[derive(Default)]
    struct Purge {
        away: bool,
        holding: bool,
        confirmed: u32,
    }
    fn view(s: &Purge, cx: &Cx) -> El<Purge> {
        let root = col().key("root");
        if s.away {
            return root;
        }
        root.child(
            HoldToConfirm::new("purge", "Hold to purge", "Purged")
                .holding(s.holding)
                .on_hold(|s: &mut Purge, _, on| s.holding = on)
                .on_confirm(|s: &mut Purge, _| s.confirmed += 1)
                .build(cx),
        )
    }
    let mut rt = Runtime::new(Purge::default(), view, (400.0, 300.0), 1.0, false);
    rt.frame();
    assert!(rt.focus("purge"));
    assert!(rt.key_down(&weft::KeyEvent::new("Enter")));
    rt.frame();
    rt.update(|s, _| s.away = true);
    rt.frame();
    rt.update(|s, _| s.away = false);
    for _ in 0..120 {
        rt.advance(FRAME);
        rt.frame();
    }
    assert_eq!(rt.state().confirmed, 0);
}
