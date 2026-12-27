//! What a message can be asked to do for a long reply: keep prose to a readable width, draw
//! line breaks as they were typed, keep or break long words, toggle a task through a handler,
//! and say which link the pointer is over.

use crate::common;

use common::*;
use weft_md::{Markdown, TaskToggle};

fn width_of(rt: &mut weft::Runtime<Doc>, key: &str) -> f32 {
    let tree = rt.tree();
    bounds(find(&tree, key).unwrap_or_else(|| panic!("{key} in {tree}"))).2
}

fn height_of(rt: &mut weft::Runtime<Doc>, key: &str) -> f32 {
    let tree = rt.tree();
    bounds(find(&tree, key).unwrap_or_else(|| panic!("{key} in {tree}"))).3
}

fn doc(text: &str, f: impl FnOnce(Markdown<Doc>) -> Markdown<Doc>) -> Doc {
    let mut md = f(markdown());
    md.set(text);
    Doc::new(md)
}

// ---- Readable width ----

const WIDE: &str = "A paragraph of words that would run along a whole wide window if it were let to, and it keeps going so that it has more than one line.\n\n# A heading\n\n> a quote\n\n- an item\n\n```rust\nlet a_line_of_code_that_is_long = 1;\n```\n\n| a | b |\n|---|---|\n| one | two |\n\n---\n";

#[test]
fn prose_keeps_to_the_readable_width_and_code_and_tables_do_not() {
    let mut rt = runtime(doc(WIDE, |m| m.readable_width(300.0)), 900.0);
    let tree = rt.tree();
    for (key, what) in [
        ("md/b1", "paragraph"),
        ("md/b2", "heading"),
        ("md/b3", "quote"),
        ("md/b4", "list"),
    ] {
        let w = bounds(find(&tree, key).unwrap_or_else(|| panic!("{what}"))).2;
        assert!(w <= 300.5, "{what} is {w} wide");
        assert!(w > 100.0, "{what} is drawn: {w}");
    }
    // The paragraph needs more than 300 px, so it wraps to several lines.
    assert!(height_of(&mut rt, "md/b1") > 40.0);
    // Code runs the whole width of the message (the window less its padding).
    let code = width_of(&mut rt, "md/b5");
    assert!(code > 800.0, "code: {code}");
    let rule = width_of(&mut rt, "md/b7");
    assert!(rule > 800.0, "rule: {rule}");
    // And so does a table that has the words to fill it: its column is as wide as the message.
    let table = width_of(&mut rt, "md/b6");
    assert!(table > 800.0, "table: {table}");
}

#[test]
fn without_a_readable_width_prose_runs_the_whole_width_and_a_narrow_window_is_unchanged() {
    let mut open = runtime(doc(WIDE, |m| m), 900.0);
    assert!(width_of(&mut open, "md/b1") > 800.0);
    let mut narrow = runtime(doc(WIDE, |m| m.readable_width(600.0)), 300.0);
    let w = width_of(&mut narrow, "md/b1");
    assert!(w > 250.0 && w <= 300.0, "{w}");
    let mut plain = runtime(doc(WIDE, |m| m), 300.0);
    assert_eq!(w, width_of(&mut plain, "md/b1"));
}

// ---- Soft breaks ----

#[test]
fn a_soft_break_is_a_space_or_a_line_break_as_asked() {
    let text = "first line\nsecond line\nthird line";
    let mut spaced = runtime(doc(text, |m| m), 600.0);
    assert!(texts(&spaced.tree()).contains(&"first line second line third line".to_string()));
    let one = height_of(&mut spaced, "md/b1");
    let mut broken = runtime(doc(text, |m| m.soft_breaks(true)), 600.0);
    let t = broken.tree();
    assert!(texts(&t).contains(&text.to_string()), "{:?}", texts(&t));
    let three = height_of(&mut broken, "md/b1");
    assert!(three > one * 2.5, "{three} against {one}");
}

#[test]
fn soft_breaks_set_after_the_text_is_there_read_it_again() {
    let mut md = markdown();
    md.set("a\nb\n\nc\nd");
    let md = md.soft_breaks(true);
    let mut rt = runtime(Doc::new(md), 600.0);
    let t = texts(&rt.tree());
    assert!(
        t.contains(&"a\nb".to_string()) && t.contains(&"c\nd".to_string()),
        "{t:?}"
    );
}

#[test]
fn a_soft_break_stays_a_line_break_while_the_reply_streams() {
    let mut md = markdown().soft_breaks(true);
    md.push_str("one\ntw");
    md.push_str("o\nthree");
    let mut rt = runtime(Doc::new(md), 600.0);
    assert!(texts(&rt.tree()).contains(&"one\ntwo\nthree".to_string()));
}

// ---- Long words ----

#[test]
fn a_word_longer_than_the_line_is_broken_or_kept_whole() {
    let word = "x".repeat(120);
    let mut broken = runtime(doc(&word, |m| m), 200.0);
    let line = {
        let mut one = runtime(doc("x", |m| m), 200.0);
        height_of(&mut one, "md/b1")
    };
    let h = height_of(&mut broken, "md/b1");
    assert!(h > line * 1.5, "broken over lines: {h} against {line}");
    assert!(width_of(&mut broken, "md/b1") <= 200.0);
    let mut whole = runtime(doc(&word, |m| m.break_words(false)), 200.0);
    assert!(
        (height_of(&mut whole, "md/b1") - line).abs() < 0.5,
        "one line"
    );
    // The words round it are still wrapped at spaces.
    let mut mixed = runtime(
        doc(
            &format!("a b c d e f g h i j k l m n o p q r s t u v w {word}"),
            |m| m.break_words(false),
        ),
        200.0,
    );
    assert!(height_of(&mut mixed, "md/b1") > line * 1.5);
}

// ---- Tasks ----

fn with_tasks(text: &str) -> Runtime {
    runtime(
        doc(text, |m| {
            m.on_task(|s: &mut Doc, _, t: TaskToggle| {
                s.md.toggle_task(&t);
                s.tasks.push(t);
            })
        }),
        500.0,
    )
}

type Runtime = weft::Runtime<Doc>;

fn checkbox_states(rt: &mut Runtime) -> Vec<bool> {
    let tree = rt.tree();
    by_role(&tree, "checkbox")
        .iter()
        .map(|n| n["checked"] == true)
        .collect()
}

#[test]
fn pressing_a_task_box_hands_over_where_its_mark_is_and_what_it_becomes() {
    let src = "intro\n\n- [ ] write the test\n- [x] write the code\n";
    let mut rt = with_tasks(src);
    assert_eq!(checkbox_states(&mut rt), [false, true]);
    let parsed = rt.state().md.blocks_parsed();
    assert!(rt.press_key("md/b2/i0/m"));
    let t = rt.state().tasks[0].clone();
    assert_eq!(&src[t.range.clone()], "[ ]");
    assert!(t.done);
    // The handler changed the text: the box is ticked, and the other is as it was.
    assert_eq!(
        rt.state().md.source(),
        "intro\n\n- [x] write the test\n- [x] write the code\n"
    );
    assert_eq!(checkbox_states(&mut rt), [true, true]);
    // Only the block that holds the mark was read again, and it kept its name, so the box that
    // was pressed is the same element (and keeps the focus).
    assert_eq!(rt.state().md.blocks_parsed(), parsed + 1);
    assert!(find(&rt.tree(), "md/b2/i0/m").is_some());
    // Pressed again, it is undone.
    assert!(press_first(&mut rt));
    assert_eq!(rt.state().tasks.len(), 2);
    assert!(!rt.state().tasks[1].done);
    assert_eq!(
        rt.state().md.source(),
        "intro\n\n- [ ] write the test\n- [x] write the code\n"
    );
}

/// Presses the first checkbox, whatever the message calls it now.
fn press_first(rt: &mut Runtime) -> bool {
    let tree = rt.tree();
    let key = by_role(&tree, "checkbox")[0]["key"]
        .as_str()
        .unwrap()
        .to_string();
    rt.press_key(&key)
}

#[test]
fn a_task_in_a_quote_and_a_nested_list_names_its_own_mark() {
    let src = "> - [ ] in a quote\n\n- top\n  - [ ] nested task\n  - [x] done task\n";
    let count = by_role(&with_tasks(src).tree(), "checkbox").len();
    assert_eq!(count, 3);
    for i in 0..count {
        let mut rt = with_tasks(src);
        let tree = rt.tree();
        let key = by_role(&tree, "checkbox")[i]["key"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(rt.press_key(&key), "{key}");
        let t = rt.state().tasks.last().unwrap().clone();
        let mark = ["[ ]", "[ ]", "[x]"][i];
        // The range is where the mark was in the text before the press.
        assert_eq!(&src[t.range.clone()], mark, "task {i}");
        assert_eq!(t.done, mark == "[ ]");
    }
}

#[test]
fn a_task_of_the_block_still_being_written_is_pressed_by_its_place_in_the_text() {
    let mut md = markdown().on_task(|s: &mut Doc, _, t| s.tasks.push(t));
    md.push_str("done above\n\n- [ ] one\n- [ ");
    md.push_str("] two\n- [x] thr");
    let mut rt = runtime(Doc::new(md), 500.0);
    let tree = rt.tree();
    let boxes: Vec<String> = by_role(&tree, "checkbox")
        .iter()
        .map(|n| n["key"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(boxes.len(), 3, "{tree}");
    assert!(rt.press_key(&boxes[1]));
    let t = rt.state().tasks[0].clone();
    assert_eq!(&rt.state().md.source()[t.range], "[ ]");
}

#[test]
fn toggling_a_task_that_the_text_no_longer_has_does_nothing() {
    let mut md: Markdown<()> = Markdown::new();
    md.set("- [ ] a\n");
    let stale = TaskToggle {
        range: 2..5,
        done: true,
    };
    md.set("plain text now\n");
    md.toggle_task(&stale);
    assert_eq!(md.source(), "plain text now\n");
}

#[test]
fn a_task_box_is_not_a_control_without_a_handler() {
    let mut rt = from_text("- [ ] a\n", 500.0);
    let tree = rt.tree();
    let b = by_role(&tree, "checkbox");
    assert_eq!(b.len(), 1);
    assert!(!rt.press_key("md/b1/i0/m"), "nothing to press");
}

#[test]
fn task_checkbox_labels_follow_the_strings_catalog() {
    let mut rt = from_text("- [x] Ship\n- [ ] Polish\n", 500.0);

    // Default English labels from ENGINE_ENGLISH.
    let tree = rt.tree();
    let boxes = by_role(&tree, "checkbox");
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0]["label"], "done");
    assert_eq!(boxes[1]["label"], "to do");
    let items = by_role(&tree, "listitem");
    assert_eq!(items[0]["label"], "done");
    assert!(items[1]["label"].is_null());

    // Switch to a non-English catalog (German) at runtime.
    let de = weft::Strings::new()
        .with_language("de")
        .with(weft::strings::key::TASK_DONE, "erledigt")
        .with(weft::strings::key::TASK_TODO, "offen");
    rt.set_strings(de);

    let tree = rt.tree();
    let boxes = by_role(&tree, "checkbox");
    assert_eq!(boxes[0]["label"], "erledigt");
    assert_eq!(boxes[1]["label"], "offen");
    let items = by_role(&tree, "listitem");
    assert_eq!(items[0]["label"], "erledigt");
    assert!(items[1]["label"].is_null());

    // Verify the AccessKit semantic tree exposes the localized checkbox labels.
    rt.set_a11y_active(true);
    let update = rt.a11y_update().expect("initial a11y tree");
    let a11y_checkboxes: Vec<&str> = update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == accesskit::Role::CheckBox)
        .filter_map(|(_, n)| n.label())
        .collect();
    assert_eq!(a11y_checkboxes, ["erledigt", "offen"]);

    // Partial catalog: only TASK_DONE overridden, TASK_TODO falls back to English.
    let partial = weft::Strings::new()
        .with_language("vi")
        .with(weft::strings::key::TASK_DONE, "đã xong");
    rt.set_strings(partial);
    let tree = rt.tree();
    let boxes = by_role(&tree, "checkbox");
    assert_eq!(boxes[0]["label"], "đã xong");
    assert_eq!(boxes[1]["label"], "to do");
}

// ---- Link hover ----

#[test]
fn the_pointer_over_a_link_reports_it_and_where_it_is_drawn_and_leaving_reports_none() {
    let mut md = markdown().on_link_hover(|s: &mut Doc, _, l| {
        s.hovers.push(l.map(|l| (l.url.clone(), l.rect)));
    });
    md.set("go [here](https://example.org/a) or [there](/b) now");
    let mut rt = runtime(Doc::new(md), 600.0);
    let tree = rt.tree();
    let a = bounds(find(&tree, "md/b1/link-0").unwrap());
    let b = bounds(find(&tree, "md/b1/link-1").unwrap());
    rt.pointer_move(a.0 + a.2 / 2.0, a.1 + a.3 / 2.0);
    assert_eq!(rt.state().hovers.len(), 1);
    let (url, rect) = rt.state().hovers[0].clone().unwrap();
    assert_eq!(url, "https://example.org/a");
    assert!(
        (rect.x - a.0).abs() < 1.0 && (rect.y - a.1).abs() < 1.0,
        "{rect:?} against {a:?}"
    );
    assert!(
        (rect.w - a.2).abs() < 1.0 && (rect.h - a.3).abs() < 1.0,
        "{rect:?} against {a:?}"
    );
    // The next link: leaving the first, then the second.
    rt.pointer_move(b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
    let hovers = rt.state().hovers.clone();
    assert_eq!(hovers.len(), 3, "{hovers:?}");
    assert!(hovers[1].is_none());
    assert_eq!(hovers[2].as_ref().unwrap().0, "/b");
    // Off the links.
    rt.pointer_move(a.0 + 1.0, a.1 + 200.0);
    assert!(rt.state().hovers.last().unwrap().is_none());
    // Nothing is said while the pointer moves within one link.
    let n = rt.state().hovers.len();
    rt.pointer_move(b.0 + 1.0, b.1 + b.3 / 2.0);
    rt.pointer_move(b.0 + 3.0, b.1 + b.3 / 2.0);
    assert_eq!(rt.state().hovers.len(), n + 1);
}

#[test]
fn a_link_that_wraps_reports_the_box_round_all_its_lines() {
    let mut md = markdown().on_link_hover(|s: &mut Doc, _, l| {
        s.hovers.push(l.map(|l| (l.url.clone(), l.rect)));
    });
    md.set("start [a link with many words that must wrap over two lines of the narrow message](/x) end");
    let mut rt = runtime(Doc::new(md), 200.0);
    let tree = rt.tree();
    let link = bounds(find(&tree, "md/b1/link-0").unwrap());
    let para = bounds(find(&tree, "md/b1").unwrap());
    assert!(link.3 > 30.0, "the link is on several lines: {link:?}");
    // On its first line, which starts part way along the line: look along it.
    let mut x = link.0;
    while rt.state().hovers.is_empty() && x < link.0 + link.2 {
        rt.pointer_move(x, link.1 + 3.0);
        x += 4.0;
    }
    let (_, rect) = rt.state().hovers.last().unwrap().clone().unwrap();
    assert!(rect.h > 30.0, "{rect:?}");
    assert!(rect.x >= para.0 - 0.5 && rect.x + rect.w <= para.0 + para.2 + 0.5);
}
