//! An element with `ease_height` takes the height its content asks for over a motion, and what
//! is laid out after it moves with it: a log that sticks to its end stays on it, a reader who
//! scrolled up is not moved, and nothing asks for a frame once it is at rest.

use weft_core::motion::Motion;
use weft_core::{Color, Cx, El, Runtime, col, el, list, text};

const FRAME: f32 = 1.0 / 60.0;
const ROW: f32 = 20.0;
/// Padding and border round the message: what it asks for is more than its lines.
const EDGE: f32 = 16.0;

fn h(lines: usize) -> f32 {
    lines as f32 * ROW + EDGE
}

struct Ui {
    /// How many rows the easing message holds.
    lines: usize,
    /// Rows of the log before the message, and after it.
    before: usize,
    after: usize,
    motion: Motion,
}

impl Ui {
    fn new(lines: usize) -> Ui {
        Ui {
            lines,
            before: 0,
            after: 0,
            motion: Motion::ease(0.3),
        }
    }
}

fn rows(prefix: &str, n: usize) -> Vec<El<Ui>> {
    (0..n)
        .map(|i| el().key(format!("{prefix}{i}")).h(ROW).shrink(0.0))
        .collect()
}

fn message(s: &Ui) -> El<Ui> {
    let mut lines = col()
        .key("msg")
        .pad(6.0)
        .border(2.0, Color::WHITE)
        .ease_height(s.motion);
    for i in 0..s.lines {
        lines = lines.child(el().key(format!("line{i}")).h(ROW).shrink(0.0));
    }
    lines
}

/// The message alone, above a button that adds a line.
fn alone(s: &Ui, _: &Cx) -> El<Ui> {
    col().child(message(s)).child(el().key("below").h(ROW))
}

/// A log of its own height that sticks to its end: rows, the message, rows.
fn log(s: &Ui, _: &Cx) -> El<Ui> {
    col().child(
        col()
            .key("log")
            .h(200.0)
            .scroll_y()
            .stick_to_end()
            .children(rows("a", s.before))
            .child(message(s))
            .children(rows("z", s.after)),
    )
}

fn runtime(view: fn(&Ui, &Cx) -> El<Ui>, s: Ui) -> Runtime<Ui> {
    let mut rt = Runtime::new(s, view, (300.0, 400.0), 1.0, false);
    rt.frame();
    rt
}

fn height(rt: &mut Runtime<Ui>) -> f32 {
    rt.rect_of("msg").expect("the message is there").h
}

/// The seconds it takes, up to `limit`, for nothing to move.
fn settle(rt: &mut Runtime<Ui>, limit: f32) -> f32 {
    let mut t = 0.0;
    while rt.is_animating() && t < limit {
        rt.advance(FRAME);
        rt.frame();
        t += FRAME;
    }
    t
}

#[test]
fn growth_is_eased_and_reaches_the_height_its_content_asks_for() {
    let mut rt = runtime(alone, Ui::new(2));
    assert_eq!(height(&mut rt), h(2));
    rt.update(|s, _| s.lines = 5);
    rt.frame();
    // The frame that knows of the new line does not show it yet.
    assert_eq!(height(&mut rt), h(2));
    assert!(rt.is_animating());
    let mut seen = vec![height(&mut rt)];
    for _ in 0..8 {
        rt.advance(FRAME);
        rt.frame();
        seen.push(height(&mut rt));
    }
    assert!(
        seen.windows(2).all(|w| w[1] > w[0]),
        "the height grows at each step: {seen:?}"
    );
    assert!(
        seen.last().copied().unwrap() < h(5),
        "it has not arrived yet: {seen:?}"
    );
    let took = settle(&mut rt, 3.0);
    assert!(took < 1.0, "{took}");
    assert_eq!(height(&mut rt), h(5));
    // What is laid out after it is where its height puts it.
    assert_eq!(rt.rect_of("below").unwrap().y, h(5));
}

#[test]
fn a_message_that_gets_shorter_eases_down_and_one_in_motion_carries_on_from_where_it_is() {
    let mut rt = runtime(alone, Ui::new(6));
    rt.update(|s, _| s.lines = 2);
    rt.frame();
    for _ in 0..6 {
        rt.advance(FRAME);
        rt.frame();
    }
    let mid = height(&mut rt);
    assert!(mid < h(6) && mid > h(2), "{mid}");
    // More comes while it is on its way down: it turns from where it is, with no jump.
    rt.update(|s, _| s.lines = 8);
    rt.frame();
    assert!((height(&mut rt) - mid).abs() < 0.5, "no jump at the change");
    settle(&mut rt, 3.0);
    assert_eq!(height(&mut rt), h(8));
}

const LONG: &str = "a long reply wraps onto more lines as the window gets narrower and so asks for a \
                    taller box than it did at first, all at once and not over a motion";

fn wrapped(_: &Ui, _: &Cx) -> El<Ui> {
    col()
        .child(
            col()
                .key("msg")
                .ease_height(Motion::ease(0.3))
                .child(text(LONG)),
        )
        .child(el().key("below").h(ROW))
}

#[test]
fn a_height_it_first_has_and_a_new_width_are_taken_at_once() {
    let mut rt = runtime(wrapped, Ui::new(0));
    let wide = height(&mut rt);
    assert!(wide > 0.0);
    assert!(!rt.is_animating(), "the first height is not eased");
    rt.resize((120.0, 400.0), 1.0);
    rt.frame();
    let narrow = height(&mut rt);
    assert!(narrow > wide, "it wraps onto more lines: {wide} {narrow}");
    assert!(!rt.is_animating(), "a new width is not eased");
    let mut fresh = Runtime::new(Ui::new(0), wrapped, (120.0, 400.0), 1.0, false);
    fresh.frame();
    assert_eq!(narrow, height(&mut fresh));
    assert_eq!(rt.rect_of("below").unwrap().y, narrow);
}

#[test]
fn reduced_motion_takes_the_new_height_at_once() {
    let mut rt = runtime(alone, Ui::new(2));
    rt.set_reduced_motion(true);
    rt.update(|s, _| s.lines = 5);
    rt.frame();
    assert_eq!(height(&mut rt), h(5));
    settle(&mut rt, 1.0);
    assert!(!rt.is_animating());
}

#[test]
fn nothing_moves_and_no_frame_is_asked_for_at_rest() {
    let mut rt = runtime(alone, Ui::new(2));
    assert!(!rt.is_animating());
    assert!(!rt.is_dirty());
    rt.update(|s, _| s.lines = 3);
    assert!(rt.is_dirty());
    rt.frame();
    assert!(rt.is_animating(), "the new height is on its way");
    settle(&mut rt, 3.0);
    assert!(!rt.is_animating());
    assert!(!rt.is_dirty(), "a frame has nothing new to draw");
    // Time passing with nothing moving does not ask for a frame, run the view or lay out.
    let before = rt.stats();
    for _ in 0..30 {
        rt.advance(FRAME);
    }
    let after = rt.stats();
    assert!(!rt.is_dirty());
    assert!(!rt.is_animating());
    assert_eq!(before.views_run, after.views_run);
    assert_eq!(before.layouts_run, after.layouts_run);
    assert_eq!(before.lists_built, after.lists_built);
}

#[test]
fn a_log_that_sticks_to_its_end_stays_on_it_through_every_frame_of_the_growth() {
    let mut rt = runtime(
        log,
        Ui {
            before: 12,
            ..Ui::new(2)
        },
    );
    assert!(rt.scroll_state("log").unwrap().at_end);
    let bottom = |rt: &mut Runtime<Ui>| {
        let r = rt.rect_of("msg").unwrap();
        r.y + r.h
    };
    let at = bottom(&mut rt);
    let mut tops = Vec::new();
    for lines in [3, 4, 6, 7] {
        rt.update(|s, _| s.lines = lines);
        rt.frame();
        for _ in 0..40 {
            let s = rt.scroll_state("log").unwrap();
            assert!(s.at_end, "at its end after every frame: {s:?}");
            assert!(
                (bottom(&mut rt) - at).abs() < 0.01,
                "the end of the message does not move on the screen"
            );
            tops.push(rt.rect_of("msg").unwrap().y);
            if !rt.is_animating() {
                break;
            }
            rt.advance(FRAME);
            rt.frame();
        }
    }
    assert!(
        tops.windows(2).all(|w| w[1] <= w[0] + 0.01),
        "the message rises on the screen and never falls back: {tops:?}"
    );
    assert_eq!(height(&mut rt), h(7));
}

#[test]
fn a_reader_who_scrolled_up_is_not_moved_by_what_grows_below_or_above() {
    // Above: the message is above the row at the top of the view, which stays where it is on
    // the screen while the message grows.
    let ui = Ui {
        before: 10,
        after: 20,
        ..Ui::new(2)
    };
    let mut rt = runtime(log, ui);
    rt.scroll_by("log", 0.0, -10_000.0);
    rt.scroll_by("log", 0.0, 300.0);
    rt.frame();
    let read = rt.rect_of("z3").unwrap().y;
    let offset = rt.scroll_offset("log").unwrap().1;
    assert!(!rt.scroll_state("log").unwrap().at_end);
    rt.update(|s, _| s.lines = 6);
    rt.frame();
    let mut moved = false;
    for _ in 0..90 {
        assert_eq!(
            rt.rect_of("z3").unwrap().y,
            read,
            "what is read stays where it is on the screen"
        );
        moved |= rt.scroll_offset("log").unwrap().1 != offset;
        if !rt.is_animating() {
            break;
        }
        rt.advance(FRAME);
        rt.frame();
    }
    assert!(moved, "the view went along with what grew above it");
    assert_eq!(height(&mut rt), h(6));
    // Below: the message is under the view, which does not move at all.
    let ui = Ui {
        before: 2,
        after: 20,
        ..Ui::new(2)
    };
    let mut rt = runtime(log, ui);
    rt.scroll_by("log", 0.0, -1000.0);
    rt.frame();
    let y = rt.scroll_offset("log").unwrap();
    rt.update(|s, _| s.lines = 5);
    rt.frame();
    for _ in 0..90 {
        assert_eq!(rt.scroll_offset("log").unwrap(), y, "the view did not move");
        if !rt.is_animating() {
            break;
        }
        rt.advance(FRAME);
        rt.frame();
    }
    assert_eq!(height(&mut rt), h(5));
}

/// A list in a log that sticks to its end, whose last row is the one that grows.
struct Rows {
    count: usize,
    lines: usize,
}

fn rows_view(s: &Rows, _: &Cx) -> El<Rows> {
    col().child(
        col()
            .key("log")
            .h(200.0)
            .scroll_y()
            .stick_to_end()
            .child(list(
                "rows",
                s.count,
                |i| format!("r{i}"),
                |s: &Rows, _: &Cx, i| {
                    let mut row = col();
                    if i + 1 == s.count {
                        row = row.ease_height(Motion::ease(0.3));
                    }
                    let n = if i + 1 == s.count { s.lines } else { 2 };
                    row.children((0..n).map(|k| el().key(format!("r{i}l{k}")).h(ROW).shrink(0.0)))
                },
            )),
    )
}

#[test]
fn the_last_row_of_a_list_eases_and_the_list_stays_on_its_end() {
    let mut rt = Runtime::new(
        Rows {
            count: 400,
            lines: 2,
        },
        rows_view,
        (300.0, 400.0),
        1.0,
        false,
    );
    rt.scroll_to_end("log");
    rt.frame();
    settle_rows(&mut rt);
    assert!(rt.scroll_state("log").unwrap().at_end);
    let end = |rt: &mut Runtime<Rows>| {
        let r = rt.rect_of("r399").unwrap();
        r.y + r.h
    };
    let at = end(&mut rt);
    for lines in [3, 5, 9] {
        rt.update(|s, _| s.lines = lines);
        rt.frame();
        let mut steps = vec![rt.rect_of("r399").unwrap().h];
        for _ in 0..90 {
            let s = rt.scroll_state("log").unwrap();
            assert!(s.at_end, "{s:?}");
            assert!((end(&mut rt) - at).abs() < 0.01, "the end holds still");
            if !rt.is_animating() {
                break;
            }
            rt.advance(FRAME);
            rt.frame();
            steps.push(rt.rect_of("r399").unwrap().h);
        }
        assert!(steps.len() > 4, "it took frames: {steps:?}");
        assert!(
            steps.windows(2).all(|w| w[1] >= w[0]),
            "no step back: {steps:?}"
        );
        assert_eq!(*steps.last().unwrap(), lines as f32 * ROW);
    }
}

fn settle_rows(rt: &mut Runtime<Rows>) {
    for _ in 0..200 {
        if !rt.is_animating() {
            break;
        }
        rt.advance(FRAME);
        rt.frame();
    }
}

#[test]
fn reduced_motion_that_comes_while_it_moves_takes_it_to_its_end() {
    let mut rt = runtime(alone, Ui::new(2));
    rt.update(|s, _| s.lines = 6);
    rt.frame();
    rt.advance(FRAME);
    rt.frame();
    assert!(height(&mut rt) < h(6));
    rt.set_reduced_motion(true);
    rt.frame();
    assert_eq!(height(&mut rt), h(6));
    assert!(!rt.is_animating());
}

#[test]
fn ease_height_respects_max_h_and_settles_to_idle() {
    fn capped(s: &Ui, _: &Cx) -> El<Ui> {
        col().child(message(s).max_h(100.0))
    }

    let mut rt = runtime(capped, Ui::new(2));
    assert_eq!(height(&mut rt), h(2));
    rt.update(|s, _| s.lines = 10);
    rt.frame();
    assert!(rt.is_animating());
    let took = settle(&mut rt, 3.0);
    assert!(took < 1.0, "did not settle: {took}");
    assert_eq!(height(&mut rt), 100.0);
    assert!(!rt.is_animating());
    assert!(!rt.is_dirty());
}

#[test]
fn ease_height_handles_max_h_below_min_h_without_panicking() {
    fn inverted(s: &Ui, _: &Cx) -> El<Ui> {
        col().child(message(s).min_h(120.0).max_h(80.0))
    }

    let mut rt = runtime(inverted, Ui::new(2));
    assert_eq!(height(&mut rt), 120.0);
    rt.update(|s, _| s.lines = 8);
    rt.frame();
    settle(&mut rt, 3.0);
    assert_eq!(height(&mut rt), 120.0);
    assert!(!rt.is_animating());
}
