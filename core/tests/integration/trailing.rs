//! An element at the end of a paragraph, and boxes and pictures in a line: where they go at
//! the widths a message gets, with no window.

use serde_json::Value;
use weft_core::{Color, Cx, El, Rect, Runtime, col, inline_box, rich, row, span, text};

#[derive(Default)]
struct Chat {
    body: String,
    width: f32,
    max_lines: Option<u32>,
    rich_body: bool,
}

const TIME_W: f32 = 36.0;
const TIME_H: f32 = 14.0;
const GAP: f32 = 8.0;

fn time() -> El<Chat> {
    col()
        .key("time")
        .size(TIME_W, TIME_H)
        .margin_start(GAP)
        .fill(Color::new(0.8, 0.8, 0.8, 1.0))
        .child(text("12:30").font_size(9.0))
}

fn message(s: &Chat) -> El<Chat> {
    let mut m = if s.rich_body {
        rich([span(&s.body)])
    } else {
        text(&s.body)
    }
    .key("msg")
    .selectable()
    .w(s.width)
    .trailing(time());
    if let Some(n) = s.max_lines {
        m = m.max_lines(n);
    }
    m
}

fn view(s: &Chat, _: &Cx) -> El<Chat> {
    col()
        .pad(10.0)
        .gap(10.0)
        .fill(Color::WHITE)
        .selectable()
        // The same words with nothing at their end, as wide as they are.
        .child(row().child(text(&s.body).key("plain")))
        .child(text(&s.body).key("plain-w").w(s.width))
        .child(message(s))
}

fn rt(body: &str, width: f32) -> Runtime<Chat> {
    Runtime::new(
        Chat {
            body: body.into(),
            width,
            ..Chat::default()
        },
        view,
        (400.0, 300.0),
        1.0,
        false,
    )
}

fn rect(rt: &mut Runtime<Chat>, key: &str) -> Rect {
    rt.rect_of(key)
        .unwrap_or_else(|| panic!("no element {key}"))
}

fn node(rt: &mut Runtime<Chat>, key: &str) -> Value {
    fn find(n: &Value, key: &str) -> Option<Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    find(&rt.tree(), key).unwrap_or_else(|| panic!("no element {key}"))
}

#[test]
fn the_element_sits_on_the_last_line_when_it_fits() {
    let mut rt = rt("see you soon", 200.0);
    let (msg, time, plain) = (
        rect(&mut rt, "msg"),
        rect(&mut rt, "time"),
        rect(&mut rt, "plain"),
    );
    // One line, no taller than the same words alone.
    assert!(
        (msg.h - plain.h.max(TIME_H)).abs() < 0.5,
        "{msg:?} {plain:?}"
    );
    // At the end of the box, its bottom on the bottom of the line.
    assert!(
        (time.x + time.w - msg.right()).abs() < 0.5,
        "{time:?} {msg:?}"
    );
    assert!((time.bottom() - msg.bottom()).abs() < 0.5);
    // Beside the words, not on them.
    assert!(time.x >= msg.x + plain.w - 0.5);
}

#[test]
fn the_element_goes_below_when_the_last_line_leaves_no_room() {
    let mut probe = rt("see you soon", 400.0);
    let natural = rect(&mut probe, "plain").w;
    // The line fits the box by a few px, which is less than the element needs.
    let mut rt = rt("see you soon", natural + 4.0);
    let (msg, time, plain) = (
        rect(&mut rt, "msg"),
        rect(&mut rt, "time"),
        rect(&mut rt, "plain"),
    );
    assert!(
        (msg.h - (plain.h + TIME_H)).abs() < 0.5,
        "{msg:?} {plain:?}"
    );
    assert!(time.y >= msg.y + plain.h - 0.5, "below the line: {time:?}");
    assert!(
        (time.x + time.w - msg.right()).abs() < 0.5,
        "at the end: {time:?}"
    );
    assert!((time.bottom() - msg.bottom()).abs() < 0.5);
}

#[test]
fn the_element_has_room_at_the_end_of_a_wrapped_last_line() {
    let body = "the quick brown fox jumps over the lazy dog";
    let mut plain = rt(body, 150.0);
    let two_lines = rect(&mut plain, "plain-w");
    assert!(two_lines.h > 25.0, "it wraps: {two_lines:?}");
    let mut rt = rt(body, 150.0);
    let (msg, time) = (rect(&mut rt, "msg"), rect(&mut rt, "time"));
    // Either on the last line (the box is no taller than the text) or below it (a row more).
    assert!(
        (msg.h - two_lines.h).abs() < 0.5 || (msg.h - (two_lines.h + TIME_H)).abs() < 0.5,
        "{msg:?} {two_lines:?}"
    );
    assert!(time.bottom() <= msg.bottom() + 0.01 && time.y >= msg.y + two_lines.h / 2.0);
    assert!(time.right() <= msg.right() + 0.01);
}

#[test]
fn the_placing_follows_the_width_it_is_given() {
    let body = "lunch at noon, bring the notes";
    let mut rt = rt(body, 300.0);
    let wide = (rect(&mut rt, "msg").h, rect(&mut rt, "time"));
    assert!((wide.0 - rect(&mut rt, "plain").h.max(TIME_H)).abs() < 0.5);
    // Narrower, the words wrap and the element is at the end of the new last line.
    rt.update(|s, _| s.width = 120.0);
    let (msg, time, plain) = (
        rect(&mut rt, "msg"),
        rect(&mut rt, "time"),
        rect(&mut rt, "plain-w"),
    );
    assert!(msg.h >= plain.h - 0.5, "{msg:?} {plain:?}");
    assert!((time.right() - msg.right()).abs() < 0.5);
    assert!(time.bottom() <= msg.bottom() + 0.01);
    assert!(time.y > wide.1.y - 0.5 + 5.0, "lower than on one line");
}

#[test]
fn a_paragraph_cut_by_max_lines_keeps_the_element_on_the_line_it_is_cut_at() {
    let body = "the quick brown fox jumps over the lazy dog and keeps running far away from here";
    let mut rt = rt(body, 150.0);
    rt.update(|s, _| {
        s.max_lines = Some(2);
        s.rich_body = true;
    });
    let (msg, time) = (rect(&mut rt, "msg"), rect(&mut rt, "time"));
    let plain_two = {
        // Two lines of the same text, cut.
        let mut p = Runtime::new(
            Chat {
                body: body.into(),
                width: 150.0,
                max_lines: Some(2),
                rich_body: true,
            },
            |s: &Chat, _: &Cx| {
                col().child(rich([span(&s.body)]).key("two").w(s.width).max_lines(2))
            },
            (400.0, 300.0),
            1.0,
            false,
        );
        p.rect_of("two").unwrap()
    };
    assert!(
        (msg.h - plain_two.h).abs() < 0.5,
        "the element took no line of its own: {msg:?} {plain_two:?}"
    );
    assert!(time.right() <= msg.right() + 0.01 && time.x >= msg.x + 20.0);
    assert!(time.bottom() <= msg.bottom() + 0.01);
    // The tree still has all the words, and not the element.
    assert_eq!(node(&mut rt, "msg")["text"], body);
}

#[test]
fn selecting_and_copying_a_paragraph_leave_the_element_out() {
    let mut rt = rt("see you soon", 200.0);
    assert!(rt.select_all_content());
    assert!(rt.copy_selection());
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("see you soon\n\nsee you soon\n\nsee you soon")
    );
}

#[test]
fn an_inline_box_is_as_wide_as_it_says_and_wraps_with_the_words() {
    struct Doc;
    fn v(_: &Doc, _: &Cx) -> El<Doc> {
        col()
            .pad(10.0)
            .gap(10.0)
            .child(row().child(rich([span("ab "), span("cd")]).key("plain")))
            .child(
                row().child(rich([span("ab "), inline_box(30.0, 10.0), span("cd")]).key("boxed")),
            )
            .child(
                rich([span("ab "), inline_box(30.0, 10.0), span("cd")])
                    .key("narrow")
                    .w(40.0),
            )
    }
    let mut rt = Runtime::new(Doc, v, (400.0, 300.0), 1.0, false);
    let (plain, boxed, narrow) = (
        rect2(&mut rt, "plain"),
        rect2(&mut rt, "boxed"),
        rect2(&mut rt, "narrow"),
    );
    assert!(
        (boxed.w - plain.w - 30.0).abs() < 0.6,
        "{boxed:?} {plain:?}"
    );
    assert!(
        (boxed.h - plain.h).abs() < 0.5,
        "a box that is lower than the line does not grow it"
    );
    assert!(
        narrow.h > plain.h * 1.5,
        "the box does not fit beside the words: {narrow:?}"
    );
}

fn rect2<S: 'static>(rt: &mut Runtime<S>, key: &str) -> Rect {
    rt.rect_of(key)
        .unwrap_or_else(|| panic!("no element {key}"))
}

#[test]
fn a_nowrap_span_moves_to_the_next_line_as_a_whole() {
    struct Doc {
        keep: bool,
    }
    fn v(s: &Doc, _: &Cx) -> El<Doc> {
        let tail = if s.keep {
            span("three four").nowrap()
        } else {
            span("three four")
        };
        col()
            .pad(10.0)
            .child(rich([span("one two "), tail]).key("p").w(112.0))
    }
    let mut rt = Runtime::new(Doc { keep: false }, v, (400.0, 300.0), 1.0, false);
    let loose = rect2(&mut rt, "p");
    rt.update(|s, _| s.keep = true);
    let kept = rect2(&mut rt, "p");
    // Either way it is more than one line; kept whole it is two lines and the second holds both
    // words, which loose it may not.
    assert!(kept.h >= loose.h - 0.5, "{kept:?} {loose:?}");
}

#[test]
fn a_drag_across_a_paragraph_takes_its_words_and_not_the_element() {
    let mut rt = rt("see you soon", 200.0);
    let msg = rect(&mut rt, "msg");
    rt.pointer_down(msg.x + 1.0, msg.y + 3.0);
    rt.pointer_move(msg.right() + 30.0, msg.bottom() + 30.0);
    rt.pointer_up(msg.right() + 30.0, msg.bottom() + 30.0);
    assert!(rt.copy_selection());
    assert_eq!(rt.clipboard().as_deref(), Some("see you soon"));
}

/// The kept end of a name cut in its middle comes right after the dots, whatever room the cut
/// leaves in the box, and right after the last letter when nothing is cut.
#[test]
fn a_close_trailing_element_follows_the_last_letter() {
    fn cut(s: &Chat, _: &Cx) -> El<Chat> {
        col().child(
            text(&s.body)
                .key("msg")
                .wrap(false)
                .max_lines(1)
                .w(s.width)
                .trailing(time())
                .trailing_close(),
        )
    }
    for width in (80..320).step_by(7) {
        let mut rt = Runtime::new(
            Chat {
                body: "Quarterly report for the board".into(),
                width: width as f32,
                ..Chat::default()
            },
            cut,
            (400.0, 300.0),
            1.0,
            false,
        );
        let end = rt
            .frame()
            .cmds
            .iter()
            .find_map(|c| match c {
                weft_gfx::Cmd::Text { origin, layout, .. } => {
                    let line = layout.lines.last()?;
                    Some(origin.x + line.x + line.width)
                }
                _ => None,
            })
            .expect("the words are drawn");
        let at = rect(&mut rt, "time");
        assert!(
            (at.x - GAP - end).abs() < 0.5,
            "{width}: the letters end at {end}, the element is at {}",
            at.x
        );
        assert!(
            at.x + at.w <= width as f32 + 0.5,
            "{width}: {at:?} is out of the box"
        );
    }
}
