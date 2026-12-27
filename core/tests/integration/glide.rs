//! Lists and scroll views that tell which rows are built, sticky section headers in a list of ten
//! thousand rows, bringing an element or a row to the middle of its view on a glide, and what the
//! wheel does with notches, modifiers and a view inside a view.

use weft_base::{Color, Point};
use weft_core::{Align, Cx, El, Mods, Runtime, WheelSettings, col, el, list, text};
use weft_platform::WheelDelta;

const ROW: f32 = 40.0;
const VIEW: f32 = 400.0;
const FRAME: f32 = 1.0 / 60.0;

#[derive(Default)]
struct Ui {
    count: usize,
    /// Every range `on_visible_rows` told.
    told: Vec<(usize, usize)>,
}

fn sections(count: usize) -> usize {
    count.div_ceil(50)
}

fn view(s: &Ui, _: &Cx) -> El<Ui> {
    let n = s.count;
    let rows = list(
        "l",
        n,
        |i| format!("r{i}"),
        |_: &Ui, _: &Cx, i| {
            let header = i % 50 == 0;
            let mut r = col().h(ROW).child(text(format!("row {i}")));
            if header {
                // A header covers what passes under it.
                r = r.fill(Color::rgba8(240, 240, 120, 255));
            }
            r
        },
    )
    .on_visible_rows(|s: &mut Ui, r| s.told.push((r.start, r.end)))
    .sticky_header_rows(sections(n), |k| k * 50);
    col()
        .child(col().key("sc").size(300.0, VIEW).scroll_y().child(rows))
        .child(
            el().key("to 5000")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_row("l", 5000)),
        )
        .child(
            el().key("to 5000 start")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_to_row("l", 5025, Align::Start)),
        )
        .child(
            el().key("to 7000")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_row("l", 7000)),
        )
        .child(
            el().key("stop")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.stop_scroll("sc")),
        )
}

fn runtime(count: usize) -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            count,
            ..Ui::default()
        },
        view,
        (400.0, 600.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn glide_to_rest(rt: &mut Runtime<Ui>) -> usize {
    let mut frames = 0;
    while rt.is_animating() && frames < 600 {
        rt.advance(FRAME);
        rt.frame();
        frames += 1;
    }
    frames
}

fn offset(rt: &mut Runtime<Ui>) -> f32 {
    rt.scroll_offset("sc").unwrap().1
}

// ---- on_visible_rows ----

#[test]
fn the_list_tells_which_rows_are_built_and_again_when_they_change() {
    let mut rt = runtime(10_000);
    let first = *rt.state().told.first().expect("told once rows were built");
    assert_eq!(first.0, 0);
    assert!(
        first.1 >= (VIEW / ROW) as usize && first.1 < 40,
        "the view and its overscan, not the list: {first:?}"
    );
    let n = rt.state().told.len();
    rt.frame();
    rt.frame();
    assert_eq!(
        rt.state().told.len(),
        n,
        "a frame that changed nothing says nothing"
    );
    rt.wheel(150.0, 200.0, 0.0, -4000.0);
    rt.frame();
    let last = *rt.state().told.last().unwrap();
    assert!(
        last.0 <= 100 && 100 < last.1,
        "the rows 4000 px down are built: {last:?}"
    );
    assert!(rt.state().told.len() > n);
}

#[test]
fn a_list_with_no_rows_is_told_as_empty_and_one_that_grows_is_told_again() {
    let mut rt = runtime(0);
    assert_eq!(rt.state().told.last(), Some(&(0, 0)));
    rt.update(|s, _| s.count = 3);
    rt.frame();
    assert_eq!(rt.state().told.last(), Some(&(0, 3)));
}

// ---- sticky headers ----

#[test]
fn a_header_far_above_the_view_stays_built_and_at_the_top_in_a_list_of_ten_thousand() {
    let mut rt = runtime(10_000);
    assert!(rt.press_key("to 5000 start"));
    rt.frame();
    // The row at the top is 5025, in the section of header 5000: that row is built although
    // its place is 25 rows (1000 px) above the view, and is at the top of the view.
    let top = rt
        .rect_of("r5000")
        .expect("the header of the section is built");
    let sc = rt.rect_of("sc").unwrap();
    assert!(
        (top.y - sc.y).abs() < 0.5,
        "the header is at the top of the view: {top:?} in {sc:?}"
    );
    assert!(rt.stats().elements_alive < 300, "{:?}", rt.stats());
    // Scrolling on in the section keeps the same header there.
    rt.wheel(150.0, 200.0, 0.0, -ROW * 10.0);
    rt.frame();
    let top = rt
        .rect_of("r5000")
        .expect("still the header of the section");
    assert!((top.y - sc.y).abs() < 0.5, "{top:?}");
    // The header of the section before is not kept.
    assert!(rt.rect_of("r4950").is_none());
}

#[test]
fn the_next_header_pushes_the_one_at_the_top_up_and_takes_its_place() {
    let mut rt = runtime(10_000);
    assert!(rt.press_key("to 5000 start"));
    rt.frame();
    let sc = rt.rect_of("sc").unwrap();
    // Row 5025 is at the top, under the header of 5000 that stays there (a row put at the start
    // clears the header). Scrolled on by 25 rows and 20 px, the next header, 5050, is 20 px from
    // the top: under the header of 5000, which it pushes up by what they overlap.
    rt.wheel(150.0, 200.0, 0.0, -(25.0 * ROW + 20.0));
    rt.frame();
    let pushed = rt.rect_of("r5000").expect("the old header is still built");
    assert!(
        pushed.y < sc.y - 1.0 && pushed.y + pushed.h > sc.y - 0.01,
        "the old header leaves through the top: {pushed:?} from {sc:?}"
    );
    let next = rt.rect_of("r5050").expect("the next header is built");
    assert!(
        (next.y - (pushed.y + pushed.h)).abs() < 0.6,
        "it takes the place under it: {next:?} under {pushed:?}"
    );
    // Further on, the new header is the one at the top.
    rt.wheel(150.0, 200.0, 0.0, -ROW * 3.0);
    rt.frame();
    let top = rt.rect_of("r5050").unwrap();
    assert!((top.y - sc.y).abs() < 0.5, "{top:?}");
}

// ---- Centring ----

#[test]
fn a_row_that_is_not_built_is_glided_to_and_ends_in_the_middle_of_the_view() {
    let mut rt = runtime(10_000);
    assert!(rt.press_key("to 5000"));
    rt.frame();
    assert!(rt.is_animating(), "it glides, it does not jump");
    assert!(offset(&mut rt) < 5000.0 * ROW / 2.0 || offset(&mut rt) == 0.0);
    let frames = glide_to_rest(&mut rt);
    assert!(frames > 5 && frames < 400, "{frames} frames");
    let r = rt.rect_of("r5000").expect("the row is built where it ends");
    let sc = rt.rect_of("sc").unwrap();
    let middle = r.y + r.h / 2.0 - sc.y;
    assert!((middle - VIEW / 2.0).abs() < 1.0, "{r:?} in {sc:?}");
    assert!(!rt.is_animating());
}

#[test]
fn the_glide_goes_toward_the_row_without_going_past_it_and_keeps_its_speed_when_aimed_again() {
    let mut rt = runtime(10_000);
    assert!(rt.press_key("to 5000"));
    let mut seen = Vec::new();
    for _ in 0..12 {
        rt.advance(FRAME);
        rt.frame();
        seen.push(offset(&mut rt));
    }
    assert!(
        seen.windows(2).all(|w| w[1] > w[0]),
        "it moves on every frame: {seen:?}"
    );
    let step = seen[11] - seen[10];
    // Aimed at another row further on, it keeps going at the speed it had.
    assert!(rt.press_key("to 7000"));
    rt.advance(FRAME);
    rt.frame();
    let after = offset(&mut rt) - seen[11];
    assert!(
        after > step * 0.8,
        "the speed carries over: {after} after {step}"
    );
    glide_to_rest(&mut rt);
    let r = rt
        .rect_of("r7000")
        .expect("it ends at the row it was last aimed at");
    let sc = rt.rect_of("sc").unwrap();
    assert!((r.y + r.h / 2.0 - sc.y - VIEW / 2.0).abs() < 1.0);
}

#[test]
fn stopping_a_glide_leaves_the_view_where_it_is() {
    let mut rt = runtime(10_000);
    assert!(rt.press_key("to 5000"));
    for _ in 0..10 {
        rt.advance(FRAME);
        rt.frame();
    }
    let at = offset(&mut rt);
    assert!(at > 0.0 && rt.is_animating());
    assert!(rt.press_key("stop"));
    for _ in 0..30 {
        rt.advance(FRAME);
        rt.frame();
    }
    assert_eq!(offset(&mut rt), at);
}

#[test]
fn the_person_scrolling_takes_the_view_from_a_glide() {
    let mut rt = runtime(10_000);
    assert!(rt.press_key("to 5000"));
    for _ in 0..10 {
        rt.advance(FRAME);
        rt.frame();
    }
    let at = offset(&mut rt);
    rt.wheel(150.0, 200.0, 0.0, -10.0);
    for _ in 0..30 {
        rt.advance(FRAME);
        rt.frame();
    }
    assert!(
        (offset(&mut rt) - (at + 10.0)).abs() < 0.01,
        "the wheel's 10 px and no more"
    );
}

#[test]
fn reduced_motion_takes_the_row_to_the_middle_at_once() {
    let mut rt = runtime(10_000);
    rt.set_reduced_motion(true);
    assert!(rt.press_key("to 5000"));
    rt.frame();
    rt.advance(FRAME);
    let r = rt.rect_of("r5000").unwrap();
    let sc = rt.rect_of("sc").unwrap();
    assert!((r.y + r.h / 2.0 - sc.y - VIEW / 2.0).abs() < 1.0, "{r:?}");
}

// ---- Wheel ----

struct Plain {
    zooms: Vec<(f32, bool)>,
}

fn wheel_view(_: &Plain, _: &Cx) -> El<Plain> {
    // A scroll view inside one that claims the wheel for Command, and a view inside a view.
    col()
        .key("zoom")
        .size(300.0, 300.0)
        .on_wheel(|s: &mut Plain, e| s.zooms.push((e.dy, e.mods.cmd)))
        .claims_wheel(|m| m.cmd)
        .child(
            col().key("outer").size(300.0, 300.0).scroll_y().child(
                col().h(900.0).child(
                    col()
                        .key("inner")
                        .size(200.0, 200.0)
                        .scroll_y()
                        .child(col().h(600.0)),
                ),
            ),
        )
}

fn plain() -> Runtime<Plain> {
    let mut rt = Runtime::new(
        Plain { zooms: Vec::new() },
        wheel_view,
        (400.0, 400.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

const AT: Point = Point { x: 50.0, y: 50.0 };

#[test]
fn a_claim_takes_the_wheel_from_the_scroll_view_inside_only_with_the_modifier() {
    let mut rt = plain();
    // No modifier: the scroll view inside scrolls, the claimer is not asked.
    assert!(rt.wheel_with(AT, WheelDelta::Pixels(0.0, -30.0), Mods::default()));
    assert!(rt.state().zooms.is_empty());
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 30.0);
    // With Command: the claimer gets it, and nothing scrolls.
    let cmd = Mods {
        cmd: true,
        ..Mods::default()
    };
    assert!(rt.wheel_with(AT, WheelDelta::Pixels(0.0, -30.0), cmd));
    assert_eq!(rt.state().zooms, [(-30.0, true)]);
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 30.0);
    assert_eq!(rt.scroll_offset("outer").unwrap().1, 0.0);
}

#[test]
fn a_view_that_cannot_move_gives_the_wheel_to_the_view_around_it() {
    let mut rt = plain();
    // The inner view is 400 px from its end: 500 px takes it there, the rest goes outside.
    rt.wheel_with(AT, WheelDelta::Pixels(0.0, -400.0), Mods::default());
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 400.0);
    assert!(rt.wheel_with(AT, WheelDelta::Pixels(0.0, -100.0), Mods::default()));
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 400.0);
    assert_eq!(rt.scroll_offset("outer").unwrap().1, 100.0);
}

#[test]
fn a_notch_is_as_far_as_the_app_or_else_the_system_says_and_a_trackpad_is_not_a_notch() {
    let mut rt = plain();
    let notch = |rt: &mut Runtime<Plain>| {
        let before = rt.scroll_offset("inner").unwrap().1;
        rt.wheel_with(AT, WheelDelta::Notches(0.0, -1.0), Mods::default());
        rt.scroll_offset("inner").unwrap().1 - before
    };
    assert_eq!(notch(&mut rt), 120.0, "120 px when nothing says");
    // The system says 5 lines of 40 px.
    rt.set_system(weft_core::SystemSettings {
        wheel_lines: Some(5.0),
        ..Default::default()
    });
    assert_eq!(notch(&mut rt), 200.0);
    // The app's own setting wins over the system's.
    rt.set_wheel(WheelSettings {
        notch: Some(50.0),
        glide: false,
    });
    assert_eq!(notch(&mut rt), 50.0);
    // Pixels are pixels.
    let before = rt.scroll_offset("inner").unwrap().1;
    rt.wheel_with(AT, WheelDelta::Pixels(0.0, -7.0), Mods::default());
    assert_eq!(rt.scroll_offset("inner").unwrap().1 - before, 7.0);
}

#[test]
fn with_glide_on_notches_add_up_and_the_view_eases_to_where_they_end_but_a_trackpad_does_not() {
    let mut rt = plain();
    rt.set_wheel(WheelSettings {
        notch: Some(100.0),
        glide: true,
    });
    rt.wheel_with(AT, WheelDelta::Notches(0.0, -1.0), Mods::default());
    rt.wheel_with(AT, WheelDelta::Notches(0.0, -1.0), Mods::default());
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 0.0, "not there yet");
    assert!(rt.is_animating());
    let mut last = 0.0;
    for _ in 0..300 {
        if !rt.is_animating() {
            break;
        }
        rt.advance(FRAME);
        rt.frame();
        let at = rt.scroll_offset("inner").unwrap().1;
        assert!(at >= last && at <= 200.0 + 0.01, "no overshoot: {at}");
        last = at;
    }
    assert_eq!(last, 200.0, "two notches of 100 px, together");
    // A trackpad is moved at once.
    rt.wheel_with(AT, WheelDelta::Pixels(0.0, -50.0), Mods::default());
    assert_eq!(rt.scroll_offset("inner").unwrap().1, 250.0);
}

// ---- An element in a view that is not a list ----

struct Stack;

fn stack(_: &Stack, _: &Cx) -> El<Stack> {
    col()
        .child(
            col()
                .key("v")
                .size(200.0, 200.0)
                .scroll_y()
                .children((0..30).map(|i| el().key(format!("i{i}")).h(50.0))),
        )
        .child(
            el().key("go")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center("i20")),
        )
}

#[test]
fn an_element_is_glided_to_the_middle_of_its_view() {
    let mut rt = Runtime::new(Stack, stack, (300.0, 400.0), 1.0, false);
    rt.frame();
    assert!(rt.press_key("go"));
    for _ in 0..400 {
        rt.advance(FRAME);
        rt.frame();
    }
    let r = rt.rect_of("i20").unwrap();
    let v = rt.rect_of("v").unwrap();
    assert!(
        (r.y + r.h / 2.0 - v.y - 100.0).abs() < 0.5,
        "{r:?} is in the middle of {v:?}"
    );
}

// ---- An element brought into view on a glide, through a view in a view ----

struct Nested {
    glide: bool,
}

fn nested(s: &Nested, _: &Cx) -> El<Nested> {
    let inner = col()
        .key("inner")
        .size(200.0, 200.0)
        .scroll_y()
        .children((0..30).map(|i| el().key(format!("n{i}")).h(50.0)));
    let glide = s.glide;
    col()
        .child(
            col()
                .key("outer")
                .size(300.0, 300.0)
                .scroll_y()
                .child(el().h(500.0))
                .child(inner),
        )
        .child(el().key("go").size(10.0, 10.0).on_press_with(move |_, a| {
            if glide {
                a.glide_into_view("n25");
            } else {
                a.scroll_into_view("n25");
            }
        }))
}

fn offsets(rt: &mut Runtime<Nested>) -> (f32, f32) {
    (
        rt.scroll_offset("outer").unwrap().1,
        rt.scroll_offset("inner").unwrap().1,
    )
}

fn nested_runtime(glide: bool, reduced: bool) -> Runtime<Nested> {
    let mut rt = Runtime::new(Nested { glide }, nested, (300.0, 400.0), 1.0, false);
    rt.set_reduced_motion(reduced);
    rt.frame();
    assert!(rt.press_key("go"));
    rt.frame();
    rt
}

#[test]
fn glide_into_view_eases_every_view_to_where_scroll_into_view_jumps() {
    let jumped = offsets(&mut nested_runtime(false, false));
    assert!(
        jumped.0 > 0.0 && jumped.1 > 0.0,
        "both views move: {jumped:?}"
    );

    let mut rt = nested_runtime(true, false);
    let first = offsets(&mut rt);
    assert!(
        first.0 < jumped.0 && first.1 < jumped.1,
        "a glide starts on its way, not there: {first:?}"
    );
    assert!(rt.is_animating());
    let mut last = first;
    for _ in 0..400 {
        if !rt.is_animating() {
            break;
        }
        rt.advance(FRAME);
        rt.frame();
        let now = offsets(&mut rt);
        assert!(
            now.0 >= last.0 && now.1 >= last.1,
            "it only goes on: {now:?}"
        );
        last = now;
    }
    assert!(
        (last.0 - jumped.0).abs() < 0.5 && (last.1 - jumped.1).abs() < 0.5,
        "it ends where the jump lands: {last:?} vs {jumped:?}"
    );
    let item = rt.rect_of("n25").unwrap();
    let outer = rt.rect_of("outer").unwrap();
    assert!(
        item.y >= outer.y && item.bottom() <= outer.bottom(),
        "{item:?} in {outer:?}"
    );

    let reduced = offsets(&mut nested_runtime(true, true));
    assert!(
        (reduced.0 - jumped.0).abs() < 0.5 && (reduced.1 - jumped.1).abs() < 0.5,
        "under reduced motion it jumps: {reduced:?}"
    );
}

#[test]
fn smooth_wheel_nan_notch_stays_put_and_invalid_notch_settings_fall_back() {
    let mut rt = plain();
    rt.set_wheel(WheelSettings {
        notch: Some(100.0),
        glide: true,
    });
    for delta in [
        WheelDelta::Notches(0.0, f32::NAN),
        WheelDelta::Notches(f32::NAN, f32::NAN),
        WheelDelta::Notches(0.0, f32::INFINITY),
        WheelDelta::Notches(0.0, f32::NEG_INFINITY),
    ] {
        assert!(!rt.wheel_with(AT, delta, Mods::default()));
        assert!(!rt.is_animating());
        for _ in 0..10 {
            rt.advance(FRAME);
            rt.frame();
        }
        assert_eq!(
            rt.scroll_offset("inner"),
            Some((0.0, 0.0)),
            "non-finite notch {delta:?} must not jump viewport"
        );
    }

    // Invalid WheelSettings::notch falls back to default 120 px and glides cleanly.
    for bad_notch in [f32::NAN, f32::INFINITY, 0.0, -80.0] {
        let mut rt = plain();
        rt.set_wheel(WheelSettings {
            notch: Some(bad_notch),
            glide: true,
        });
        assert_eq!(rt.notch_px(), 120.0);
        assert!(rt.wheel_with(AT, WheelDelta::Notches(0.0, -1.0), Mods::default()));
        for _ in 0..300 {
            if !rt.is_animating() {
                break;
            }
            rt.advance(FRAME);
            rt.frame();
        }
        assert!(!rt.is_animating());
        assert_eq!(rt.scroll_offset("inner"), Some((0.0, 120.0)));
    }
}

#[test]
fn glide_with_non_finite_or_non_positive_stiffness_settles_to_idle() {
    for bad_stiffness in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -100.0] {
        let mut rt = plain();
        let mut theme = rt.theme().clone();
        theme.motion.spring_gentle.stiffness = bad_stiffness;
        rt.set_theme(theme);
        rt.set_wheel(WheelSettings {
            notch: Some(100.0),
            glide: true,
        });
        assert!(rt.wheel_with(AT, WheelDelta::Notches(0.0, -1.0), Mods::default()));
        rt.advance(FRAME);
        rt.frame();
        assert_eq!(
            rt.scroll_offset("inner"),
            Some((0.0, 100.0)),
            "stiffness {bad_stiffness} should settle at target"
        );
        // Advance past scrollbar fade to verify full 0 Hz idle.
        rt.advance(5.0);
        rt.frame();
        assert!(
            !rt.is_animating(),
            "must reach 0 Hz idle for stiffness {bad_stiffness}"
        );
    }
}

// ---- Centring a child element inside an initially unbuilt virtual list row ----

const TALL_ROW: f32 = 600.0;
const MARK_TOP: f32 = 480.0;
const MARK_H: f32 = 20.0;

struct TallList {
    count: usize,
}

fn tall_list_view(s: &TallList, _: &Cx) -> El<TallList> {
    let rows = list(
        "l",
        s.count,
        |i| format!("r{i}"),
        |_: &TallList, _: &Cx, i| {
            if i == 5000 || i == 7000 || i == 9999 {
                col()
                    .h(TALL_ROW)
                    .child(el().h(MARK_TOP))
                    .child(el().key(format!("m-{i}")).h(MARK_H))
            } else {
                col().h(ROW).child(text(format!("row {i}")))
            }
        },
    );
    col()
        .child(col().key("sc").size(300.0, VIEW).scroll_y().child(rows))
        .child(
            el().key("mark 5000")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_in_row("l", 5000, "m-5000")),
        )
        .child(
            el().key("mark 7000")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_in_row("l", 7000, "m-7000")),
        )
        .child(
            el().key("mark 9999")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_in_row("l", 9999, "m-9999")),
        )
        .child(
            el().key("row 5000")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_row("l", 5000)),
        )
        .child(
            el().key("oob row")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_in_row("l", 20_000, "m-20000")),
        )
        .child(
            el().key("missing built")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_in_row("l", 2, "no-such-mark")),
        )
        .child(
            el().key("missing unbuilt")
                .size(10.0, 10.0)
                .on_press_with(|_, a| a.scroll_center_in_row("l", 5000, "no-such-mark")),
        )
}

fn tall_runtime(count: usize) -> Runtime<TallList> {
    let mut rt = Runtime::new(
        TallList { count },
        tall_list_view,
        (400.0, 600.0),
        1.0,
        false,
    );
    rt.frame();
    rt
}

fn settle_tall(rt: &mut Runtime<TallList>) -> usize {
    let mut frames = 0;
    while rt.is_animating() && frames < 600 {
        rt.advance(FRAME);
        rt.frame();
        frames += 1;
    }
    frames
}

#[test]
fn a_mark_inside_an_unbuilt_tall_row_is_materialized_and_centred_at_viewport_midpoint() {
    let mut rt = tall_runtime(10_000);
    assert!(rt.rect_of("r5000").is_none());
    assert!(rt.rect_of("m-5000").is_none());

    assert!(rt.press_key("mark 5000"));
    rt.frame();
    assert!(rt.is_animating(), "it glides rather than jumping");

    let frames = settle_tall(&mut rt);
    assert!(frames > 5 && frames < 600, "settled in {frames} frames");
    assert!(!rt.is_animating(), "settled to 0 Hz idle");

    let sc = rt.rect_of("sc").unwrap();
    let row = rt.rect_of("r5000").expect("tall row 5000 is materialized");
    let mark = rt
        .rect_of("m-5000")
        .expect("target mark inside row 5000 is materialized");
    let mark_mid = mark.y + mark.h / 2.0 - sc.y;
    let row_mid = row.y + row.h / 2.0 - sc.y;

    assert!(
        (mark_mid - VIEW / 2.0).abs() < 1.0,
        "mark midpoint {mark_mid} should be at viewport midpoint {}: mark={mark:?} row={row:?} sc={sc:?}",
        VIEW / 2.0
    );

    // Compare directly against centring row 5000 itself: the row midpoint is at 300 px while
    // the mark midpoint is at 490 px, so the two placements differ by ~190 px.
    let mut row_only = tall_runtime(10_000);
    assert!(row_only.press_key("row 5000"));
    row_only.frame();
    settle_tall(&mut row_only);
    let row_only_mark = row_only.rect_of("m-5000").unwrap();
    let row_only_sc = row_only.rect_of("sc").unwrap();
    let row_only_mark_mid = row_only_mark.y + row_only_mark.h / 2.0 - row_only_sc.y;
    assert!(
        (row_mid - VIEW / 2.0).abs() > 150.0 && (row_only_mark_mid - mark_mid).abs() > 150.0,
        "centring the child mark must differ observably from centring the tall row itself: row_mid={row_mid} mark_mid={mark_mid} row_only_mark_mid={row_only_mark_mid}"
    );
}

#[test]
fn retargeting_scroll_center_in_row_mid_glide_keeps_velocity_and_lands_on_new_mark() {
    let mut rt = tall_runtime(10_000);
    assert!(rt.press_key("mark 5000"));
    let mut seen = Vec::new();
    for _ in 0..12 {
        rt.advance(FRAME);
        rt.frame();
        seen.push(rt.scroll_offset("sc").unwrap().1);
    }
    assert!(
        seen.windows(2).all(|w| w[1] > w[0]),
        "glides forward on every frame: {seen:?}"
    );
    let step = seen[11] - seen[10];

    assert!(rt.press_key("mark 7000"));
    rt.advance(FRAME);
    rt.frame();
    let after = rt.scroll_offset("sc").unwrap().1 - seen[11];
    assert!(
        after > step * 0.8,
        "velocity carries over on retarget: {after} after {step}"
    );

    let frames = settle_tall(&mut rt);
    assert!(frames < 600, "retargeted glide settled in {frames} frames");
    assert!(!rt.is_animating(), "settled to 0 Hz idle");

    let sc = rt.rect_of("sc").unwrap();
    let mark = rt.rect_of("m-7000").expect("retargeted mark is built");
    let mark_mid = mark.y + mark.h / 2.0 - sc.y;
    assert!(
        (mark_mid - VIEW / 2.0).abs() < 1.0,
        "retargeted mark midpoint {mark_mid} should land at {}: {mark:?} in {sc:?}",
        VIEW / 2.0
    );

    // Retargeting to an earlier unbuilt row drops the superseded target and settles there.
    let mut back = tall_runtime(10_000);
    assert!(back.press_key("mark 7000"));
    for _ in 0..5 {
        back.advance(FRAME);
        back.frame();
    }
    assert!(back.press_key("mark 5000"));
    let frames = settle_tall(&mut back);
    assert!(frames < 600, "earlier retarget settled in {frames} frames");
    assert!(!back.is_animating(), "settled to 0 Hz idle");
    let back_sc = back.rect_of("sc").unwrap();
    let back_mark = back.rect_of("m-5000").expect("earlier mark is built");
    let back_mid = back_mark.y + back_mark.h / 2.0 - back_sc.y;
    assert!(
        (back_mid - VIEW / 2.0).abs() < 1.0,
        "earlier retarget midpoint {back_mid} should land at {}",
        VIEW / 2.0
    );
}

#[test]
fn reduced_motion_centres_a_mark_inside_an_unbuilt_tall_row_at_once() {
    let mut rt = tall_runtime(10_000);
    rt.set_reduced_motion(true);
    assert!(rt.press_key("mark 5000"));
    rt.frame();

    let sc = rt.rect_of("sc").unwrap();
    let mark = rt.rect_of("m-5000").expect("mark is materialized at once");
    let mark_mid = mark.y + mark.h / 2.0 - sc.y;
    assert!(
        (mark_mid - VIEW / 2.0).abs() < 1.0,
        "mark midpoint {mark_mid} should land at {} under reduced motion: {mark:?} in {sc:?}",
        VIEW / 2.0
    );
}

#[test]
fn out_of_bounds_row_and_missing_target_terminate_cleanly_without_looping() {
    // 1. Out-of-bounds row on a populated list.
    let mut rt = tall_runtime(10_000);
    assert!(rt.press_key("oob row"));
    rt.frame();
    assert_eq!(rt.scroll_offset("sc").unwrap().1, 0.0);
    assert!(!rt.is_animating());

    // 2. Out-of-bounds row on an empty list.
    let mut empty = tall_runtime(0);
    assert!(empty.press_key("mark 5000"));
    empty.frame();
    assert_eq!(empty.scroll_offset("sc").unwrap().1, 0.0);
    assert!(!empty.is_animating());

    // 3. Missing child target inside an already-built row.
    assert!(rt.press_key("missing built"));
    rt.frame();
    assert_eq!(rt.scroll_offset("sc").unwrap().1, 0.0);
    assert!(!rt.is_animating());

    // 4. Missing child target inside an initially unbuilt row: materializes row, drops target,
    //    and settles to 0 Hz idle without panicking or animating forever.
    assert!(rt.press_key("missing unbuilt"));
    rt.frame();
    let frames = settle_tall(&mut rt);
    assert!(frames < 600, "missing target settled in {frames} frames");
    assert!(!rt.is_animating(), "settled to 0 Hz idle");
    assert!(rt.rect_of("r5000").is_some());

    // 5. Mark near the bottom of the final row clamps cleanly to the end of the list and settles.
    let mut tail = tall_runtime(10_000);
    assert!(tail.press_key("mark 9999"));
    tail.frame();
    let frames = settle_tall(&mut tail);
    assert!(frames < 600, "tail mark settled in {frames} frames");
    assert!(!tail.is_animating(), "settled to 0 Hz idle");
    assert!(tail.rect_of("m-9999").is_some());
    let sc = tail.scroll_state("sc").unwrap();
    assert!(sc.at_end, "clamped cleanly at list end: {sc:?}");
}
