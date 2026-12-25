//! Motion with no window and no clock: values that move to a new target, elements that come
//! and go, transforms that hit testing follows, and reduced motion. Time is `advance`.

use serde_json::Value;
use weft_core::motion::Motion;
use weft_core::{
    Align, Color, Cx, El, Justify, Repeat, Runtime, Scheme, Theme, Transition, col, el, row, text,
};
use weft_gfx::{Cmd, Paint};

const FRAME: f32 = 1.0 / 60.0;
const RED: Color = Color::new(0.9, 0.1, 0.1, 1.0);
const BLUE: Color = Color::new(0.1, 0.2, 0.9, 1.0);

// ---- a switch whose knob slides ----

struct Switch {
    on: bool,
    animated: bool,
    presses: u32,
}

fn switch_view(s: &Switch, _: &Cx) -> El<Switch> {
    let m = Theme::for_scheme(Scheme::Light).motion;
    let mut knob = el()
        .key("knob")
        .size(24.0, 24.0)
        .radius(12.0)
        .fill(Color::WHITE);
    let mut track = row()
        .key("track")
        .size(50.0, 30.0)
        .pad(3.0)
        .radius(15.0)
        .fill(if s.on { BLUE } else { RED })
        .align(Align::Center)
        .justify(if s.on { Justify::End } else { Justify::Start })
        .on_press(|s: &mut Switch| {
            s.on = !s.on;
            s.presses += 1;
        });
    if s.animated {
        knob = knob.animate(m.spring_snappy);
        track = track.animate(Motion::ease(m.normal));
    }
    col().pad(20.0).child(track.child(knob))
}

fn switch(animated: bool) -> Runtime<Switch> {
    Runtime::new(
        Switch {
            on: false,
            animated,
            presses: 0,
        },
        switch_view,
        (300.0, 200.0),
        1.0,
        false,
    )
}

fn knob_x(rt: &mut Runtime<Switch>) -> f32 {
    rt.rect_of("knob").expect("the knob is there").x
}

/// Steps frames until nothing moves, at most `limit` seconds. Returns the seconds it took.
fn settle<S: 'static>(rt: &mut Runtime<S>, limit: f32) -> f32 {
    let mut t = 0.0;
    while rt.is_animating() && t < limit {
        rt.advance(FRAME);
        t += FRAME;
    }
    t
}

/// Presses the small button with this key, which changes the state.
fn act<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    assert!(rt.press_key(key), "the button {key} is there");
}

fn press_track(rt: &mut Runtime<Switch>) {
    assert!(rt.press_at(40.0, 35.0), "the press lands on the track");
}

#[test]
fn knob_is_between_its_places_halfway_and_at_the_end_when_settled() {
    let mut still = switch(false);
    let start = knob_x(&mut still);
    press_track(&mut still);
    let end = knob_x(&mut still);
    assert!(end > start + 10.0);

    let mut rt = switch(true);
    assert_eq!(knob_x(&mut rt), start);
    press_track(&mut rt);
    assert!(rt.is_animating(), "the press may start a movement");
    rt.advance(0.0);
    assert!(rt.is_animating(), "the knob has begun to move");
    assert_eq!(knob_x(&mut rt), start, "no time has passed yet");

    rt.advance(0.08);
    let mid = knob_x(&mut rt);
    assert!(mid > start + 0.5 && mid < end, "{start} < {mid} < {end}");

    let took = settle(&mut rt, 3.0);
    assert!(took < 2.0, "the knob settles ({took}s)");
    assert!(!rt.is_animating());
    assert_eq!(knob_x(&mut rt), end, "exactly at the end");
    assert_eq!(rt.state().presses, 1);

    // The tree dump reports where it is drawn.
    let tree = rt.tree();
    let knob = find(&tree, "knob").expect("the knob is in the tree");
    assert_eq!(knob["bounds"]["x"].as_f64(), Some(f64::from(end)));
}

#[test]
fn a_settled_runtime_does_no_work_when_time_passes() {
    let mut rt = switch(true);
    press_track(&mut rt);
    settle(&mut rt, 3.0);
    assert!(!rt.is_animating());
    let list = rt.frame().clone();
    let after_frame = rt.stats();
    for _ in 0..30 {
        rt.advance(FRAME);
    }
    assert_eq!(rt.stats(), after_frame, "no view, layout or list");
    assert_eq!(*rt.frame(), list);
    assert_eq!(rt.stats(), after_frame);
}

#[test]
fn a_view_with_no_motion_never_animates() {
    let mut rt = switch(false);
    press_track(&mut rt);
    rt.advance(0.0);
    assert!(!rt.is_animating());
    let s = rt.stats();
    rt.advance(1.0);
    assert_eq!(rt.stats(), s);
}

#[test]
fn a_change_while_moving_carries_on_from_where_it_is() {
    let mut rt = switch(true);
    press_track(&mut rt);
    for _ in 0..4 {
        rt.advance(FRAME);
    }
    let before = knob_x(&mut rt);
    press_track(&mut rt); // back to the first side
    rt.advance(0.0);
    let after = knob_x(&mut rt);
    assert!(
        (after - before).abs() < 0.5,
        "no jump on retarget: {before} then {after}"
    );
    // A spring keeps its speed: it does not stop dead and start again.
    rt.advance(FRAME);
    let next = knob_x(&mut rt);
    assert!((next - after).abs() < 12.0, "{after} then {next}");
    settle(&mut rt, 3.0);
    let mut home = switch(false);
    assert_eq!(knob_x(&mut rt), knob_x(&mut home));
}

#[test]
fn track_colour_fades_between_its_colours() {
    fn fills(rt: &mut Runtime<Switch>) -> Vec<Color> {
        rt.frame()
            .cmds
            .iter()
            .filter_map(|c| match c {
                Cmd::Rect {
                    paint: Paint::Solid(c),
                    rect,
                    ..
                } if rect.w > 40.0 && rect.h < 40.0 => Some(*c),
                _ => None,
            })
            .collect()
    }
    let mut rt = switch(true);
    assert_eq!(fills(&mut rt), vec![RED]);
    press_track(&mut rt);
    rt.advance(0.0);
    assert_eq!(fills(&mut rt), vec![RED]);
    rt.advance(0.1);
    let mid = fills(&mut rt)[0];
    assert!(
        mid.r < RED.r && mid.r > BLUE.r,
        "red is on its way out: {mid:?}"
    );
    assert!(
        mid.b > RED.b && mid.b < BLUE.b,
        "blue is on its way in: {mid:?}"
    );
    settle(&mut rt, 3.0);
    assert_eq!(fills(&mut rt), vec![BLUE]);
}

// ---- springs ----

struct Slide {
    right: bool,
    motion: Motion,
}

fn control<S: 'static>(key: &'static str, f: fn(&mut S)) -> El<S> {
    el().key(key)
        .absolute()
        .left(0.0)
        .bottom(0.0)
        .size(10.0, 10.0)
        .on_press(f)
}

fn slide_view(s: &Slide, _: &Cx) -> El<Slide> {
    row()
        .child(el().key("box").size(40.0, 40.0).animate(s.motion).fill(RED))
        .child(control("go", |s: &mut Slide| s.right = true))
        .justify(if s.right {
            Justify::End
        } else {
            Justify::Start
        })
}

fn box_x(rt: &mut Runtime<Slide>) -> f32 {
    rt.rect_of("box").expect("the box is there").x
}

#[test]
fn springs_of_the_theme_settle_in_two_seconds_and_stay_finite() {
    let m = Theme::for_scheme(Scheme::Light).motion;
    for (name, spec) in [
        ("gentle", m.spring_gentle),
        ("snappy", m.spring_snappy),
        ("bouncy", m.spring_bouncy),
    ] {
        for step in [FRAME, 1.0 / 240.0, 0.05, 0.5] {
            let mut rt = Runtime::new(
                Slide {
                    right: false,
                    motion: spec.into(),
                },
                slide_view,
                (400.0, 100.0),
                1.0,
                false,
            );
            assert_eq!(box_x(&mut rt), 0.0);
            act(&mut rt, "go");
            rt.advance(0.0);
            assert!(rt.is_animating(), "{name}: starts moving");
            for _ in 0..(2.0 / step).round() as u32 {
                rt.advance(step);
                let x = box_x(&mut rt);
                assert!(x.is_finite(), "{name} at {step}: {x}");
            }
            assert!(!rt.is_animating(), "{name} at {step}: settled within 2s");
            assert_eq!(box_x(&mut rt), 360.0, "{name} at {step}: at the target");
        }
    }
}

#[test]
fn a_bouncy_spring_overshoots_and_comes_back() {
    let m = Theme::for_scheme(Scheme::Light).motion;
    let mut rt = Runtime::new(
        Slide {
            right: false,
            motion: m.spring_bouncy.into(),
        },
        slide_view,
        (400.0, 100.0),
        1.0,
        false,
    );
    act(&mut rt, "go");
    rt.advance(0.0);
    let mut most = 0.0f32;
    for _ in 0..120 {
        rt.advance(FRAME);
        most = most.max(box_x(&mut rt));
    }
    assert!(most > 360.0, "it goes past the target: {most}");
    assert_eq!(box_x(&mut rt), 360.0);
}

#[test]
fn senseless_springs_and_steps_never_make_nan() {
    for motion in [
        Motion::spring(0.0, 10.0),
        Motion::spring(-5.0, 10.0),
        Motion::spring(f32::NAN, 1.0),
        Motion::spring(100.0, f32::NAN),
        Motion::spring(100.0, -4.0),
        Motion::spring(f32::INFINITY, 1.0),
        Motion::ease(0.0),
        Motion::ease(-1.0),
        Motion::ease(f32::NAN),
    ] {
        let mut rt = Runtime::new(
            Slide {
                right: false,
                motion,
            },
            slide_view,
            (400.0, 100.0),
            1.0,
            false,
        );
        act(&mut rt, "go");
        for dt in [f32::NAN, -1.0, 0.0, FRAME, f32::INFINITY, 0.3] {
            rt.advance(dt);
            let x = box_x(&mut rt);
            assert!(x.is_finite(), "{motion:?} stepped by {dt}: {x}");
        }
        for _ in 0..20 {
            rt.advance(1.0);
        }
        assert_eq!(box_x(&mut rt), 360.0, "{motion:?}");
        assert!(!rt.is_animating(), "{motion:?}");
    }
}

// ---- enter and exit ----

struct List {
    items: Vec<u32>,
    pressed: Vec<u32>,
}

fn controls(c: El<List>) -> El<List> {
    c.child(control("pop", |s: &mut List| {
        s.items.pop();
    }))
    .child(
        control("push", |s: &mut List| {
            let next = s.items.last().map_or(1, |l| l + 1);
            s.items.push(next);
        })
        .left(20.0),
    )
    .child(
        control("drop-first", |s: &mut List| {
            s.items.remove(0);
        })
        .left(40.0),
    )
}

fn list_view(s: &List, _: &Cx) -> El<List> {
    controls(el().child(col().gap(4.0).children(s.items.iter().map(|&i| {
        text(format!("item {i}"))
            .key(i)
            .h(20.0)
            .focusable()
            .on_press(move |s: &mut List| s.pressed.push(i))
            .enter(Transition::fade(Motion::ease(0.2)).offset(0.0, 10.0))
            .exit(Transition::fade(Motion::ease(0.2)).offset(0.0, -10.0))
    }))))
}

fn plain_list_view(s: &List, _: &Cx) -> El<List> {
    controls(el().child(col().gap(4.0).children(s.items.iter().map(|&i| {
        text(format!("item {i}"))
            .key(i)
            .h(20.0)
            .focusable()
            .on_press(move |s: &mut List| s.pressed.push(i))
    }))))
}

fn list(view: fn(&List, &Cx) -> El<List>) -> Runtime<List> {
    Runtime::new(
        List {
            items: vec![1, 2, 3],
            pressed: Vec::new(),
        },
        view,
        (200.0, 200.0),
        1.0,
        false,
    )
}

/// The keys of the list's items, in order (not the buttons).
fn keys(tree: &Value) -> Vec<String> {
    tree["children"][0]["children"]
        .as_array()
        .map(|kids| {
            kids.iter()
                .map(|k| k["key"].as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

#[test]
fn an_element_that_goes_stays_leaving_until_its_exit_ends() {
    let mut rt = list(list_view);
    let at = rt.rect_of("3").expect("item 3");
    act(&mut rt, "pop");
    rt.advance(0.0);
    assert!(rt.is_animating());

    let tree = rt.tree();
    assert_eq!(keys(&tree), ["1", "2", "3"]);
    let ghost = find(&tree, "3").expect("item 3 is still there");
    assert_eq!(ghost["leaving"], true);
    assert!(ghost.get("focusable").is_none(), "not an interactive thing");
    assert!(ghost.get("hovered").is_none());
    assert!(find(&tree, "2").unwrap().get("leaving").is_none());
    assert_eq!(find(&tree, "2").unwrap()["focusable"], true);

    // It cannot be pressed, by key or by the pointer, nor given the focus.
    assert!(!rt.press_key("3"));
    assert!(!rt.press_at(at.x + 5.0, at.y + 5.0));
    assert!(!rt.focus("3"));
    assert!(rt.state().pressed.is_empty());
    // The others still can.
    assert!(rt.press_key("2"));
    assert_eq!(rt.state().pressed, [2]);

    // It is still drawn (text), and fades.
    rt.advance(0.1);
    let mid = leaf_opacity(&mut rt);
    assert!(mid > 0.0 && mid < 1.0, "fading: {mid}");
    let drawn = rt.rect_of("3").expect("still placed");
    assert!(
        drawn.y < at.y,
        "it moves up as it goes: {} then {}",
        at.y,
        drawn.y
    );

    rt.advance(0.15);
    let tree = rt.tree();
    assert_eq!(keys(&tree), ["1", "2"], "gone after the exit");
    assert!(rt.rect_of("3").is_none());
    assert!(!rt.is_animating());
}

/// How faint a command is drawn, where it is under 1: a layer's opacity, or the colour of a
/// shape drawn fainter in place of a layer that would hold only it.
fn faint(c: &Cmd) -> Option<f32> {
    let a = match c {
        Cmd::PushLayer(l) => l.opacity,
        Cmd::Rect {
            paint: Paint::Solid(c),
            ..
        } => c.a,
        Cmd::Text { colors, .. } => colors.iter().map(|c| c.a).fold(1.0, f32::min),
        _ => 1.0,
    };
    (a < 1.0).then_some(a)
}

/// The opacity of the one thing drawn part transparent.
fn leaf_opacity<S: 'static>(rt: &mut Runtime<S>) -> f32 {
    rt.frame()
        .cmds
        .iter()
        .find_map(faint)
        .expect("something drawn with an opacity under 1")
}

#[test]
fn an_element_with_no_exit_is_gone_at_once() {
    let mut rt = list(plain_list_view);
    act(&mut rt, "pop");
    rt.advance(0.0);
    assert_eq!(keys(&rt.tree()), ["1", "2"]);
    assert!(rt.rect_of("3").is_none());
    assert!(!rt.is_animating());
}

#[test]
fn the_others_close_the_gap_while_one_leaves() {
    let mut rt = list(list_view);
    assert_eq!(rt.rect_of("3").unwrap().y, 48.0);
    act(&mut rt, "drop-first");
    rt.advance(0.0);
    assert_eq!(rt.rect_of("3").unwrap().y, 24.0, "item 3 moved up at once");
    assert_eq!(rt.rect_of("2").unwrap().y, 0.0);
    // Item 1 is still drawn where it was, over item 2, and does not take the pointer.
    let ghost = find(&rt.tree(), "1").unwrap().clone();
    assert_eq!(ghost["leaving"], true);
    assert_eq!(ghost["bounds"]["y"].as_f64(), Some(0.0));
    assert!(rt.press_at(5.0, 5.0));
    assert_eq!(rt.state().pressed, [2]);
}

#[test]
fn an_element_that_comes_back_while_leaving_stays() {
    let mut rt = list(list_view);
    act(&mut rt, "pop");
    rt.advance(0.05);
    assert_eq!(find(&rt.tree(), "3").unwrap()["leaving"], true);
    act(&mut rt, "push");
    rt.advance(0.0);
    assert!(find(&rt.tree(), "3").unwrap().get("leaving").is_none());
    settle(&mut rt, 2.0);
    assert_eq!(keys(&rt.tree()), ["1", "2", "3"]);
    assert!(rt.press_key("3"));
}

#[test]
fn a_new_element_fades_in_but_the_first_frame_does_not() {
    let mut rt = list(list_view);
    rt.advance(0.0);
    assert!(
        !rt.is_animating(),
        "what is there from the start does not enter"
    );
    act(&mut rt, "push");
    rt.advance(0.0);
    assert!(rt.is_animating());
    let first = rt.rect_of("4").unwrap();
    rt.advance(0.1);
    let mid = leaf_opacity(&mut rt);
    assert!(mid > 0.0 && mid < 1.0, "fading in: {mid}");
    let moving = rt.rect_of("4").unwrap();
    assert!(moving.y < first.y + 10.0 && moving.y > first.y - 20.0);
    settle(&mut rt, 2.0);
    assert!(
        rt.frame()
            .cmds
            .iter()
            .all(|c| !matches!(c, Cmd::PushLayer(_)))
    );
    let end = rt.rect_of("4").unwrap();
    assert_eq!(end.y, 3.0 * 24.0);
}

struct Breath;

fn breath_view(_: &Breath, _: &Cx) -> El<Breath> {
    el().child(
        el().key("dot")
            .w(20.0)
            .h(20.0)
            .fill(RED)
            .enter(Transition::fade(
                Motion::linear(1.0).repeat(Repeat::Forever, true),
            )),
    )
}

#[test]
fn a_looping_enter_plays_from_the_first_frame() {
    let mut rt = Runtime::new(Breath, breath_view, (100.0, 100.0), 1.0, false);
    rt.advance(0.0);
    assert!(rt.is_animating(), "a loop is not an entrance");
    rt.advance(0.5);
    let a = leaf_opacity(&mut rt);
    rt.advance(0.3);
    let b = leaf_opacity(&mut rt);
    assert!(
        a > 0.0 && a < 1.0 && (a - b).abs() > 0.05,
        "it breathes: {a} then {b}"
    );
    rt.set_reduced_motion(true);
    rt.advance(FRAME);
    assert!(!rt.is_animating(), "reduced motion holds the loop still");
}

// ---- reduced motion ----

#[test]
fn reduced_motion_lands_at_once_and_still_fades() {
    let mut rt = list(list_view);
    rt.set_reduced_motion(true);
    rt.advance(0.0);
    act(&mut rt, "push");
    rt.advance(0.0);
    let y = rt.rect_of("4").unwrap().y;
    assert_eq!(y, 3.0 * 24.0, "no offset while it comes in");
    rt.advance(0.03);
    assert_eq!(rt.rect_of("4").unwrap().y, y);
    let mid = leaf_opacity(&mut rt);
    assert!(mid > 0.0 && mid < 1.0, "still fading: {mid}");
    let took = settle(&mut rt, 2.0);
    assert!(took < 0.2, "a short fade: {took}s");

    // Leaving: no move, a short fade, then gone.
    act(&mut rt, "pop");
    rt.advance(0.03);
    assert_eq!(rt.rect_of("4").unwrap().y, y);
    let mid = leaf_opacity(&mut rt);
    assert!(mid > 0.0 && mid < 1.0, "fading out: {mid}");
    settle(&mut rt, 2.0);
    assert!(rt.rect_of("4").is_none());
}

#[test]
fn reduced_motion_puts_a_slide_at_its_place_at_once() {
    let mut rt = switch(true);
    rt.set_reduced_motion(true);
    press_track(&mut rt);
    let mut still = switch(false);
    press_track(&mut still);
    rt.advance(0.0);
    assert_eq!(knob_x(&mut rt), knob_x(&mut still));
    assert!(rt.reduced_motion());
}

#[test]
fn reduced_motion_switched_on_while_moving_finishes_the_movement() {
    let mut rt = switch(true);
    press_track(&mut rt);
    rt.advance(FRAME);
    rt.advance(FRAME);
    assert!(rt.is_animating());
    rt.set_reduced_motion(true);
    let mut still = switch(false);
    press_track(&mut still);
    assert_eq!(knob_x(&mut rt), knob_x(&mut still));
}

// ---- transforms ----

struct Moved {
    pressed: Vec<&'static str>,
}

fn moved_view(_: &Moved, _: &Cx) -> El<Moved> {
    row()
        .gap(10.0)
        .pad_xy(0.0, 30.0)
        .child(
            el().key("a")
                .size(40.0, 40.0)
                .translate(100.0, 0.0)
                .on_press(|s: &mut Moved| s.pressed.push("a")),
        )
        .child(
            el().key("b")
                .size(40.0, 40.0)
                .on_press(|s: &mut Moved| s.pressed.push("b")),
        )
        .child(
            el().key("c")
                .size(40.0, 40.0)
                .scale(2.0)
                .on_press(|s: &mut Moved| s.pressed.push("c"))
                .child(
                    el().key("inner")
                        .size(10.0, 10.0)
                        .on_press(|s: &mut Moved| s.pressed.push("inner")),
                ),
        )
}

fn moved() -> Runtime<Moved> {
    Runtime::new(
        Moved {
            pressed: Vec::new(),
        },
        moved_view,
        (400.0, 100.0),
        1.0,
        false,
    )
}

#[test]
fn a_transform_does_not_move_the_layout_but_hit_testing_follows_it() {
    let mut rt = moved();
    // Layout: a at x 0, b at 50, c at 100 (40 wide each, 10 apart), from y 30.
    let b = rt.rect_of("b").unwrap();
    assert_eq!((b.x, b.y, b.w), (50.0, 30.0, 40.0), "placed as if a stayed");
    // a is drawn 100 px to the right.
    let a = rt.rect_of("a").unwrap();
    assert_eq!((a.x, a.y, a.w), (100.0, 30.0, 40.0));
    // Where it was, there is nothing.
    assert!(!rt.press_at(20.0, 50.0));
    assert!(rt.state().pressed.is_empty());
    // Where it is drawn, a (c is over it only where c is drawn, which starts at 80).
    assert!(rt.press_at(105.0, 50.0 + 25.0));
    assert_eq!(rt.state().pressed, ["c"], "c is drawn over a");
    assert!(rt.press_at(70.0, 50.0));
    assert_eq!(rt.state().pressed, ["c", "b"]);
}

#[test]
fn scale_is_about_the_centre_and_takes_what_is_in_it() {
    let mut rt = moved();
    // c is at x 100..140, y 30..70; doubled about (120, 50): x 80..160, y 10..90.
    let c = rt.rect_of("c").unwrap();
    assert_eq!((c.x, c.y, c.w, c.h), (80.0, 10.0, 80.0, 80.0));
    // The inner element is 10x10 at c's top left: drawn 20x20 from (80, 10).
    let inner = rt.rect_of("inner").unwrap();
    assert_eq!(
        (inner.x, inner.y, inner.w, inner.h),
        (80.0, 10.0, 20.0, 20.0)
    );
    // Outside c's layout box, inside its drawn one, with nothing drawn over it.
    assert!(rt.press_at(85.0, 60.0));
    assert_eq!(rt.state().pressed, ["c"]);
    assert!(rt.press_at(90.0, 20.0));
    assert_eq!(rt.state().pressed, ["c", "inner"]);
    // Past the drawn box, nothing.
    assert!(!rt.press_at(170.0, 50.0));
}

#[test]
fn drawn_transform_shows_in_the_display_list() {
    let mut rt = moved();
    let n = rt
        .frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::PushLayer(l) if !l.transform.is_identity()))
        .count();
    assert_eq!(n, 2, "a is moved and c is scaled");
}

// ---- mirrored ----

struct Flat {
    side: f32,
}

fn flat_view(s: &Flat, _: &Cx) -> El<Flat> {
    col().pad(20.0).child(
        el().key("box")
            .size(60.0, 30.0)
            .fill(RED)
            .scale_xy(s.side, 1.0)
            .animate(Motion::spring(400.0, 8.0)),
    )
}

/// How the box is scaled across, as it is drawn: 1 when it is not, negative when mirrored.
fn side(rt: &mut Runtime<Flat>) -> f32 {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) => Some(l.transform.m[0]),
            _ => None,
        })
        .unwrap_or(1.0)
}

#[test]
fn a_mirrored_element_with_a_motion_is_drawn_whole() {
    let mut rt = Runtime::new(Flat { side: -1.0 }, flat_view, (300.0, 200.0), 1.0, false);
    assert_eq!(side(&mut rt), -1.0);
    assert_eq!(rt.rect_of("box").expect("the box").w, 60.0);
}

#[test]
fn a_spring_that_overshoots_zero_does_not_mirror_the_element() {
    let mut rt = Runtime::new(Flat { side: 1.0 }, flat_view, (300.0, 200.0), 1.0, false);
    rt.frame();
    rt.update(|s, _| s.side = 0.0);
    let mut flat = false;
    for _ in 0..120 {
        rt.advance(FRAME);
        let now = side(&mut rt);
        assert!(now >= 0.0, "mirrored: {now}");
        flat |= now == 0.0;
    }
    assert!(flat, "the spring went past zero");
}

// ---- size ----

struct Grow {
    wide: bool,
}

fn grow_view(s: &Grow, _: &Cx) -> El<Grow> {
    row()
        .child(
            el().key("bar")
                .size(if s.wide { 200.0 } else { 100.0 }, 10.0)
                .fill(RED)
                .animate(Motion::linear(1.0)),
        )
        .child(control("go", |s: &mut Grow| s.wide = true))
}

#[test]
fn a_size_change_moves_to_the_new_size() {
    let mut rt = Runtime::new(Grow { wide: false }, grow_view, (400.0, 100.0), 1.0, false);
    assert_eq!(rt.rect_of("bar").unwrap().w, 100.0);
    act(&mut rt, "go");
    rt.advance(0.0);
    assert_eq!(rt.rect_of("bar").unwrap().w, 100.0);
    rt.advance(0.5);
    let w = rt.rect_of("bar").unwrap().w;
    assert!((w - 150.0).abs() < 1.0, "linear, halfway: {w}");
    rt.advance(1.0);
    assert_eq!(rt.rect_of("bar").unwrap().w, 200.0);
    assert!(!rt.is_animating());
}

// ---- a leaving element does not disturb the others ----

struct Mixed {
    show: bool,
    pokes: u32,
}

fn mixed_view(s: &Mixed, _: &Cx) -> El<Mixed> {
    el().child(
        col()
            .children(s.show.then(|| {
                text("gone")
                    .key("gone")
                    .exit(Transition::fade(Motion::ease(0.2)))
            }))
            .child(text("same").key("same"))
            .child(text("also")),
    )
    .child(control("hide", |s: &mut Mixed| s.show = false))
    .child(control("poke", |s: &mut Mixed| s.pokes += 1))
}

#[test]
fn what_stays_is_not_shaped_or_placed_again_while_another_leaves() {
    let mut rt = Runtime::new(
        Mixed {
            show: true,
            pokes: 0,
        },
        mixed_view,
        (200.0, 100.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    act(&mut rt, "hide");
    rt.advance(0.05);
    assert_eq!(find(&rt.tree(), "gone").unwrap()["leaving"], true);
    let before = rt.stats();
    for _ in 0..3 {
        act(&mut rt, "poke");
        rt.advance(0.01);
    }
    let after = rt.stats();
    assert_eq!(rt.state().pokes, 3);
    assert_eq!(after.views_run, before.views_run + 3);
    assert_eq!(after.layouts_run, before.layouts_run, "no new layout");
    assert_eq!(after.texts_shaped, before.texts_shaped, "no new shaping");
    settle(&mut rt, 2.0);
    assert!(find(&rt.tree(), "gone").is_none());
}

// ---- hover ----

struct Hover;

fn hover_view(_: &Hover, _: &Cx) -> El<Hover> {
    el().child(
        el().key("tile")
            .size(40.0, 40.0)
            .fill(RED)
            .hover_fill(BLUE)
            .animate(Motion::ease(0.2)),
    )
}

#[test]
fn a_hover_fill_fades_in_and_out() {
    fn tile(rt: &mut Runtime<Hover>) -> Color {
        rt.frame()
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Rect {
                    paint: Paint::Solid(c),
                    ..
                } => Some(*c),
                _ => None,
            })
            .expect("the tile is drawn")
    }
    let mut rt = Runtime::new(Hover, hover_view, (100.0, 100.0), 1.0, false);
    assert_eq!(tile(&mut rt), RED);
    rt.pointer_move(10.0, 10.0);
    assert!(rt.is_animating());
    rt.advance(0.0);
    assert_eq!(tile(&mut rt), RED, "it starts from red");
    rt.advance(0.1);
    let mid = tile(&mut rt);
    assert!(mid.r < RED.r && mid.r > BLUE.r, "{mid:?}");
    settle(&mut rt, 1.0);
    assert_eq!(tile(&mut rt), BLUE);
    rt.pointer_leave();
    rt.advance(0.1);
    let back = tile(&mut rt);
    assert!(back.r > BLUE.r && back.r < RED.r, "{back:?}");
    settle(&mut rt, 1.0);
    assert_eq!(tile(&mut rt), RED);
}

// ---- a mark shared by the items it moves between ----

struct Marked {
    at: usize,
    shared: bool,
}

/// Three tabs of different widths; the chosen one has the mark under it, which is a new
/// element each time the choice moves.
fn marked_view(s: &Marked, _: &Cx) -> El<Marked> {
    let m = Theme::for_scheme(Scheme::Light).motion;
    let mut tabs = row().key("tabs").gap(10.0);
    for (i, w) in [40.0, 120.0, 60.0].into_iter().enumerate() {
        let mut tab = col().key(format!("tab:{i}")).w(w).h(30.0);
        if i == s.at {
            let mut mark = el()
                .key(format!("mark:{i}"))
                .h(2.0)
                .w_full()
                .fill(BLUE)
                .animate(m.spring_snappy);
            if s.shared {
                mark = mark.shared("mark");
            }
            tab = tab.child(mark);
        }
        tabs = tabs.child(tab);
    }
    col()
        .pad(20.0)
        .child(tabs)
        .child(control("last", |s: &mut Marked| s.at = 2))
}

fn marked(shared: bool) -> Runtime<Marked> {
    let mut rt = Runtime::new(
        Marked { at: 0, shared },
        marked_view,
        (400.0, 200.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

#[test]
fn a_shared_mark_slides_and_stretches_from_the_item_it_left() {
    let mut rt = marked(true);
    let first = rt
        .rect_of("mark:0")
        .expect("the mark is under the first tab");
    let last_tab = rt.rect_of("tab:2").expect("the last tab");
    act(&mut rt, "last");
    rt.frame();
    let start = rt
        .rect_of("mark:2")
        .expect("the mark moved to the last tab");
    assert!(
        (start.x - first.x).abs() < 1.0 && (start.w - first.w).abs() < 1.0,
        "it starts where the old mark was drawn: {start:?} vs {first:?}"
    );
    rt.advance(0.08);
    let mid = rt.rect_of("mark:2").unwrap();
    assert!(
        mid.x > first.x + 5.0 && mid.x < last_tab.x - 5.0,
        "on its way: {mid:?}"
    );
    assert!(settle(&mut rt, 2.0) < 2.0, "it settles");
    let end = rt.rect_of("mark:2").unwrap();
    assert!(
        (end.x - last_tab.x).abs() < 0.5 && (end.w - last_tab.w).abs() < 0.5,
        "it ends under the last tab, as wide: {end:?} vs {last_tab:?}"
    );
}

#[test]
fn a_mark_that_is_not_shared_and_reduced_motion_land_at_once() {
    let mut rt = marked(false);
    act(&mut rt, "last");
    rt.frame();
    let tab = rt.rect_of("tab:2").unwrap();
    let mark = rt.rect_of("mark:2").unwrap();
    assert!(
        (mark.x - tab.x).abs() < 0.5,
        "a new mark is where it is laid out"
    );

    let mut rt = marked(true);
    rt.set_reduced_motion(true);
    act(&mut rt, "last");
    rt.frame();
    let mark = rt.rect_of("mark:2").unwrap();
    assert!(
        (mark.x - tab.x).abs() < 0.5 && (mark.w - tab.w).abs() < 0.5,
        "reduced motion puts the shared mark in its place: {mark:?}"
    );
}

// ---- rows of a virtual list that come with the state, and rows that come into view ----

struct Rows {
    count: usize,
}

fn rows_view(s: &Rows, _: &Cx) -> El<Rows> {
    col()
        .child(
            col()
                .key("view")
                .size(200.0, 100.0)
                .scroll_y()
                .child(weft_core::list(
                    "rows",
                    s.count,
                    |i| format!("row{i}"),
                    |_: &Rows, _: &Cx, i| {
                        text(format!("row {i}"))
                            .h(20.0)
                            .enter(Transition::fade(Motion::ease(0.2)))
                    },
                )),
        )
        .child(control("more", |s: &mut Rows| s.count += 1).left(0.0))
}

/// Whether a row is drawn part transparent, as a layer or as its text drawn fainter: a row
/// playing its fade. (The bars of the scroll view are drawn see-through at any time.)
fn row_fading(rt: &mut Runtime<Rows>) -> bool {
    rt.frame()
        .cmds
        .iter()
        .any(|c| matches!(c, Cmd::PushLayer(_) | Cmd::Text { .. }) && faint(c).is_some())
}

#[test]
fn a_row_the_state_adds_plays_its_enter_but_a_row_scrolled_into_view_does_not() {
    let mut rt = Runtime::new(Rows { count: 3 }, rows_view, (300.0, 300.0), 1.0, false);
    rt.frame();
    assert!(!row_fading(&mut rt), "the first rows are just there");
    act(&mut rt, "more");
    rt.frame();
    rt.advance(0.05);
    assert!(row_fading(&mut rt), "the row the state added fades in");
    settle(&mut rt, 1.0);

    let mut rt = Runtime::new(Rows { count: 40 }, rows_view, (300.0, 300.0), 1.0, false);
    rt.frame();
    rt.wheel(50.0, 50.0, 0.0, -400.0);
    rt.frame();
    rt.advance(0.05);
    assert!(
        !row_fading(&mut rt),
        "rows that scroll into view do not play their enter"
    );
}

// ---- an offset along the line ----

struct Shown {
    on: bool,
}

fn along_view(s: &Shown, _: &Cx) -> El<Shown> {
    let mut root = el().child(control("show", |s: &mut Shown| s.on = true));
    if s.on {
        root = root.child(
            el().key("panel")
                .size(40.0, 20.0)
                .top(40.0)
                .absolute()
                .enter(
                    Transition::fade(Motion::ease(0.2))
                        .offset(24.0, 0.0)
                        .along_line(),
                ),
        );
    }
    root
}

/// How far the drawn panel is from its place along x, a little after it starts to come in.
fn along_shift(rtl: bool) -> f32 {
    let mut rt = Runtime::new(Shown { on: false }, along_view, (200.0, 200.0), 1.0, false);
    if rtl {
        rt.set_direction(weft_core::Direction::Rtl);
    }
    rt.frame();
    act(&mut rt, "show");
    rt.frame();
    rt.advance(0.02);
    let drawn = rt.rect_of("panel").expect("the panel").x;
    settle(&mut rt, 1.0);
    drawn - rt.rect_of("panel").expect("the panel").x
}

#[test]
fn an_offset_along_the_line_comes_from_the_end_side_in_either_direction() {
    let ltr = along_shift(false);
    let rtl = along_shift(true);
    assert!(ltr > 1.0, "left to right it starts to the right: {ltr}");
    assert!(rtl < -1.0, "right to left it starts to the left: {rtl}");
}
