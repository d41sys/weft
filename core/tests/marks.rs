//! Marks in a text area, through the runtime: a mention put in by a handler, the caret and the
//! keys over it, copy, undo, the pointer on it, what a tool is told, and the hooks of a form.

use serde_json::Value;
use weft_core::{
    Color, Cx, El, FieldMouse, History, KeyEvent, Mark, Point, Rect, Runtime, col, el, text,
    text_area,
};

#[derive(Default)]
struct Chat {
    text: String,
    marks: Vec<Mark>,
    conceal: bool,
    pressed: Vec<String>,
    context: Vec<String>,
    links: Vec<String>,
    copied: Vec<String>,
    blurs: u32,
    history: Vec<History>,
    downs: Vec<FieldMouse>,
    ups: u32,
    trim_paste: bool,
    upper_copy: bool,
}

fn view(s: &Chat, _: &Cx) -> El<Chat> {
    let mut area = text_area("box")
        .w(240.0)
        .pad(8.0)
        .border(1.0, Color::new(0.5, 0.5, 0.5, 1.0))
        .value(&s.text)
        .marks(&s.marks)
        .on_change(|s: &mut Chat, _, new| s.text = new.to_string())
        .on_marks(|s: &mut Chat, _, marks| s.marks = marks.to_vec())
        .on_mark_press(|s: &mut Chat, _, m, _| s.pressed.push(m.payload.clone()))
        .on_mark_context(|s: &mut Chat, _, m, _| s.context.push(m.payload.clone()))
        .on_link(|s: &mut Chat, _, url| s.links.push(url.to_string()))
        .on_blur(|s: &mut Chat, _| s.blurs += 1)
        .on_history(|s: &mut Chat, _, h| s.history.push(h))
        .on_mouse_down(|s: &mut Chat, _, e| s.downs.push(e))
        .on_mouse_up(|s: &mut Chat, _, _| s.ups += 1);
    if s.upper_copy {
        area = area.on_copy(|s: &mut Chat, _, t| {
            s.copied.push(t.to_string());
            Some(t.to_uppercase())
        });
    }
    if s.trim_paste {
        area = area.on_paste_text(|_: &mut Chat, t| t.trim().to_string());
    }
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .child(area)
        .child(
            el().key("mention")
                .size(80.0, 24.0)
                .focusable()
                .on_press_with(|s: &mut Chat, a| {
                    a.focus("box");
                    let m = if s.conceal {
                        Mark::new(0..0, "mention", "U12").concealing("@Ada")
                    } else {
                        Mark::new(0..0, "mention", "U12")
                    }
                    .named("Ada Lovelace");
                    a.insert_mark("box", if s.conceal { "<@U12>" } else { "@Ada" }, m);
                }),
        )
        .child(
            el().key("other")
                .size(80.0, 24.0)
                .focusable()
                .child(text("x")),
        )
}

fn rt() -> Runtime<Chat> {
    Runtime::new(Chat::default(), view, (320.0, 300.0), 1.0, false)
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

fn key(rt: &mut Runtime<Chat>, name: &str) {
    rt.key_down(&KeyEvent::new(name));
}

fn cmd(rt: &mut Runtime<Chat>, name: &str) {
    rt.key_down(&KeyEvent::new(name).cmd());
}

fn caret(rt: &mut Runtime<Chat>) -> u64 {
    node(rt, "box")["caret"].as_u64().unwrap()
}

/// `hello @Ada ok` typed, with the mention in the middle.
fn with_mention(rt: &mut Runtime<Chat>) {
    assert!(rt.focus("box"));
    rt.type_text("hello ");
    assert!(rt.press_key("mention"));
    rt.type_text(" ok");
    let want = if rt.state().conceal {
        "hello <@U12> ok"
    } else {
        "hello @Ada ok"
    };
    assert_eq!(rt.state().text, want);
}

/// The box a tool has for the mark `n` of the box.
fn mark_rect(rt: &mut Runtime<Chat>, n: usize) -> Rect {
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().expect("a tool is attached");
    fn find(n: &Value, key: &str) -> Option<Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let m = find(&tree, &format!("box/mark-{n}")).expect("a node for the mark");
    let f = |k: &str| m["bounds"][k].as_f64().unwrap() as f32;
    Rect::new(f("x"), f("y"), f("w"), f("h"))
}

fn centre(r: Rect) -> Point {
    Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0)
}

#[test]
fn a_mark_put_in_by_a_handler_is_one_unit_the_app_hears_of() {
    let mut rt = rt();
    with_mention(&mut rt);
    assert_eq!(rt.state().marks.len(), 1);
    let m = &rt.state().marks[0];
    assert_eq!((m.range.clone(), m.payload.as_str()), (6..10, "U12"));
    let marks = node(&mut rt, "box")["marks"].clone();
    assert_eq!(marks[0]["from"], 6);
    assert_eq!(marks[0]["to"], 10);
    assert_eq!(marks[0]["kind"], "mention");
}

#[test]
fn the_caret_goes_over_a_mark_and_backspace_takes_all_of_it() {
    let mut rt = rt();
    with_mention(&mut rt);
    // After " ok" the caret is at 13; three steps left come to the end of the mark.
    for _ in 0..3 {
        key(&mut rt, "ArrowLeft");
    }
    assert_eq!(caret(&mut rt), 10);
    key(&mut rt, "ArrowLeft");
    assert_eq!(caret(&mut rt), 6, "one step over four letters");
    key(&mut rt, "ArrowRight");
    assert_eq!(caret(&mut rt), 10);
    key(&mut rt, "Backspace");
    assert_eq!(rt.state().text, "hello  ok");
    assert!(
        rt.state().marks.is_empty(),
        "the app was told the mark is gone"
    );
    assert_eq!(caret(&mut rt), 6);
}

#[test]
fn shift_arrow_selects_the_whole_mark_and_delete_removes_it() {
    let mut rt = rt();
    with_mention(&mut rt);
    rt.key_down(&KeyEvent::new("ArrowLeft").cmd());
    for _ in 0..6 {
        key(&mut rt, "ArrowRight");
    }
    assert_eq!(caret(&mut rt), 6);
    rt.key_down(&KeyEvent::new("ArrowRight").shift());
    let sel = node(&mut rt, "box")["selection"].clone();
    assert_eq!((sel[0].as_u64(), sel[1].as_u64()), (Some(6), Some(10)));
    key(&mut rt, "Delete");
    assert_eq!(rt.state().text, "hello  ok");
}

#[test]
fn a_word_move_goes_over_a_mark_whole() {
    let mut rt = rt();
    with_mention(&mut rt);
    rt.key_down(&KeyEvent::new("ArrowLeft").cmd());
    rt.key_down(&KeyEvent::new("ArrowRight").alt());
    assert_eq!(caret(&mut rt), 5);
    rt.key_down(&KeyEvent::new("ArrowRight").alt());
    assert_eq!(caret(&mut rt), 10, "the mark is a word");
    rt.key_down(&KeyEvent::new("ArrowLeft").alt());
    assert_eq!(caret(&mut rt), 6);
}

#[test]
fn copy_gives_the_payload_and_undo_brings_the_mark_back() {
    let mut rt = rt();
    with_mention(&mut rt);
    cmd(&mut rt, "a");
    cmd(&mut rt, "c");
    assert_eq!(rt.clipboard().as_deref(), Some("hello U12 ok"));
    // Delete everything, then undo: the mark is there again, in the state too.
    key(&mut rt, "Backspace");
    assert_eq!(rt.state().text, "");
    assert!(rt.state().marks.is_empty());
    cmd(&mut rt, "z");
    assert_eq!(rt.state().text, "hello @Ada ok");
    assert_eq!(rt.state().marks.len(), 1);
    assert_eq!(rt.state().marks[0].range, 6..10);
}

#[test]
fn a_press_on_a_mark_and_a_secondary_press_reach_its_handlers() {
    let mut rt = rt();
    with_mention(&mut rt);
    let at = centre(mark_rect(&mut rt, 0));
    rt.press_at(at.x, at.y);
    assert_eq!(rt.state().pressed, vec!["U12"]);
    assert_eq!(rt.state().downs.len(), 1);
    assert_eq!(
        rt.state().downs[0]
            .mark
            .as_ref()
            .map(|m| m.payload.as_str()),
        Some("U12")
    );
    assert_eq!(rt.state().ups, 1);
    let c = caret(&mut rt);
    assert!(
        c == 6 || c == 10,
        "the caret is beside the mark, not in it: {c}"
    );
    rt.context_click(at.x, at.y);
    assert_eq!(rt.state().context, vec!["U12"]);
    // A press beside it reaches neither.
    rt.press_at(at.x + 120.0, at.y);
    assert_eq!(rt.state().pressed.len(), 1);
    assert_eq!(rt.state().downs.last().unwrap().mark, None);
}

#[test]
fn a_tool_is_told_a_mark_by_its_name() {
    let mut rt = rt();
    with_mention(&mut rt);
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().unwrap();
    let text = serde_json::to_string(&tree).unwrap();
    assert!(text.contains("Ada Lovelace"), "{text}");
    assert!(text.contains("box/mark-0"));
}

#[test]
fn a_link_in_a_field_opens_on_press() {
    let mut rt = rt();
    rt.update(|s, _| {
        s.text = "see the docs now".into();
        s.marks = vec![Mark::link(8..12, "https://example.com/docs")];
    });
    rt.frame();
    let at = centre(mark_rect(&mut rt, 0));
    rt.press_at(at.x, at.y);
    assert_eq!(rt.state().links, vec!["https://example.com/docs"]);
    assert_eq!(rt.state().pressed, vec!["https://example.com/docs"]);
}

#[test]
fn bytes_a_mark_conceals_stay_in_the_model_and_the_text_shows_its_label() {
    let mut rt = rt();
    rt.update(|s, _| s.conceal = true);
    with_mention(&mut rt);
    // The model holds the markup, the screen the label.
    assert_eq!(rt.state().text, "hello <@U12> ok");
    rt.set_a11y_active(true);
    assert!(
        rt.a11y_json().unwrap()["children"]
            .to_string()
            .contains("hello @Ada ok")
    );
    // The caret goes over it as one: from the end of the text, three steps come to its end.
    for _ in 0..3 {
        key(&mut rt, "ArrowLeft");
    }
    assert_eq!(caret(&mut rt), 12);
    key(&mut rt, "ArrowLeft");
    assert_eq!(caret(&mut rt), 6);
    // The caret is drawn where the label ends, not where the bytes do.
    key(&mut rt, "ArrowRight");
    let c = rt.ime_cursor_rect().unwrap();
    let label = mark_rect(&mut rt, 0);
    assert!((c.x - (label.x + label.w)).abs() < 2.5, "{c:?} {label:?}");
    cmd(&mut rt, "a");
    cmd(&mut rt, "c");
    assert_eq!(rt.clipboard().as_deref(), Some("hello U12 ok"));
}

#[test]
fn copy_and_paste_hooks_change_what_goes_to_and_comes_from_the_clipboard() {
    let mut rt = rt();
    rt.update(|s, _| {
        s.upper_copy = true;
        s.trim_paste = true;
    });
    assert!(rt.focus("box"));
    rt.paste_text("  hello  ");
    assert_eq!(rt.state().text, "hello");
    cmd(&mut rt, "a");
    cmd(&mut rt, "c");
    assert_eq!(rt.clipboard().as_deref(), Some("HELLO"));
    assert_eq!(rt.state().copied, vec!["hello"]);
    cmd(&mut rt, "x");
    assert_eq!(rt.clipboard().as_deref(), Some("HELLO"));
    assert_eq!(rt.state().text, "");
}

#[test]
fn the_field_tells_when_it_loses_the_focus_and_when_it_can_undo() {
    let mut rt = rt();
    assert!(rt.focus("box"));
    rt.frame();
    assert_eq!(rt.state().history.last(), Some(&History::default()));
    rt.type_text("abc");
    rt.frame();
    assert_eq!(
        rt.state().history.last(),
        Some(&History {
            can_undo: true,
            can_redo: false
        })
    );
    cmd(&mut rt, "z");
    rt.frame();
    assert_eq!(
        rt.state().history.last(),
        Some(&History {
            can_undo: false,
            can_redo: true
        })
    );
    assert_eq!(
        rt.history_of("box"),
        Some(History {
            can_undo: false,
            can_redo: true
        })
    );
    assert_eq!(rt.state().blurs, 0);
    assert!(rt.focus("other"));
    assert_eq!(rt.state().blurs, 1);
}

#[test]
fn marks_the_app_sets_are_adopted_with_the_text() {
    let mut rt = rt();
    rt.update(|s, _| {
        s.text = "to U12 and U13".into();
        s.marks = vec![
            Mark::new(3..6, "mention", "U12"),
            Mark::new(11..14, "mention", "U13"),
        ];
    });
    rt.frame();
    assert_eq!(rt.marks_of("box").len(), 2);
    // Dropping one in the state drops it in the field.
    rt.update(|s, _| s.marks.truncate(1));
    rt.frame();
    assert_eq!(rt.marks_of("box").len(), 1);
}

#[test]
fn disabled_and_ancestor_disabled_fields_reject_insert_mark() {
    #[derive(Default)]
    struct DisabledChat {
        direct_text: String,
        direct_marks: Vec<Mark>,
        nested_text: String,
        nested_marks: Vec<Mark>,
    }

    fn disabled_view(s: &DisabledChat, _: &Cx) -> El<DisabledChat> {
        col()
            .pad(12.0)
            .gap(8.0)
            .child(
                text_area("direct")
                    .w(200.0)
                    .disabled(true)
                    .value(&s.direct_text)
                    .marks(&s.direct_marks)
                    .on_change(|s: &mut DisabledChat, _, t| s.direct_text = t.to_string())
                    .on_marks(|s: &mut DisabledChat, _, m| s.direct_marks = m.to_vec()),
            )
            .child(
                col().key("wrapper").disabled(true).child(
                    text_area("nested")
                        .w(200.0)
                        .value(&s.nested_text)
                        .marks(&s.nested_marks)
                        .on_change(|s: &mut DisabledChat, _, t| s.nested_text = t.to_string())
                        .on_marks(|s: &mut DisabledChat, _, m| s.nested_marks = m.to_vec()),
                ),
            )
            .child(
                el().key("act-insert")
                    .size(60.0, 24.0)
                    .focusable()
                    .on_press_with(|_: &mut DisabledChat, a| {
                        a.insert_mark("direct", "@Ada", Mark::new(0..0, "mention", "U1"));
                        a.insert_mark("nested", "@Ada", Mark::new(0..0, "mention", "U2"));
                    }),
            )
    }

    let mut rt = Runtime::new(
        DisabledChat {
            direct_text: "hello".into(),
            nested_text: "world".into(),
            ..DisabledChat::default()
        },
        disabled_view,
        (320.0, 240.0),
        1.0,
        false,
    );
    rt.frame();

    assert!(!rt.insert_mark("direct", "@Ada", Mark::new(0..0, "mention", "U1")));
    assert!(!rt.insert_mark("nested", "@Ada", Mark::new(0..0, "mention", "U2")));
    assert!(rt.press_key("act-insert"));
    rt.frame();

    assert_eq!(rt.state().direct_text, "hello");
    assert!(rt.state().direct_marks.is_empty());
    assert!(rt.marks_of("direct").is_empty());
    assert_eq!(rt.state().nested_text, "world");
    assert!(rt.state().nested_marks.is_empty());
    assert!(rt.marks_of("nested").is_empty());
}
