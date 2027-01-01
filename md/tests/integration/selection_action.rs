//! The item an app adds to the menu of selected text (`El::selection_action`), on the messages of
//! a conversation in a pane that has a context menu of its own.

use serde_json::Value;
use weft::{Cx, El, Runtime, col, list, text};
use weft_md::Markdown;

const REPLY: &str = "A **bold** claim of $\\alpha$ here.\n\n- first item\n- second *item*\n  - nested\n\n```rust\nlet a = 1;\nlet b = 2;\n```\n\nThe end.";

struct Message {
    id: u32,
    md: Markdown<Chat>,
}

fn message(id: u32, words: &str) -> Message {
    let mut md = Markdown::new();
    md.set(words);
    Message { id, md }
}

#[derive(Default)]
struct Chat {
    messages: Vec<Message>,
    /// The message at this place declares nothing.
    silent: Option<u32>,
    quoted: Vec<(u32, String)>,
    asked: Vec<&'static str>,
}

fn row(s: &Chat, cx: &Cx, i: usize) -> El<Chat> {
    let m = &s.messages[i];
    let id = m.id;
    let row = col()
        .key(format!("m{id}"))
        .pad(8.0)
        .selectable()
        .child(m.md.view(cx));
    if s.silent == Some(id) {
        return row;
    }
    row.selection_action("Quote", move |s: &mut Chat, _, words| {
        s.quoted.push((id, words.to_string()));
    })
}

fn view(s: &Chat, _: &Cx) -> El<Chat> {
    let ids: Vec<u32> = s.messages.iter().map(|m| m.id).collect();
    col()
        .key("pane")
        .size(600.0, 600.0)
        .on_context_menu(|s: &mut Chat, _| s.asked.push("pane"))
        .child(text("Title").key("title").h(20.0))
        .child(
            col().key("sc").grow(1.0).min_h(0.0).stick_to_end().child(
                list("chat", ids.len(), move |i| format!("m{}", ids[i]), row)
                    .row_text(|s: &Chat, i| s.messages[i].md.source().to_string()),
            ),
        )
}

fn chat(replies: &[&str]) -> Runtime<Chat> {
    let messages = (0..).zip(replies).map(|(i, r)| message(i, r)).collect();
    let state = Chat {
        messages,
        ..Chat::default()
    };
    let mut rt = Runtime::new(state, view, (600.0, 600.0), 1.0, false);
    rt.frame();
    rt
}

fn drag(rt: &mut Runtime<Chat>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(to.0, to.1);
    rt.pointer_up(to.0, to.1);
}

/// Selects from the start of message `a` to the end of message `b`.
fn select(rt: &mut Runtime<Chat>, a: u32, b: u32) {
    let (a, b) = (
        rt.rect_of(&format!("m{a}")).unwrap(),
        rt.rect_of(&format!("m{b}")).unwrap(),
    );
    drag(rt, (a.x + 8.0, a.y + 12.0), (b.right(), b.bottom() - 10.0));
}

/// A secondary click on the first line of message `m`: the names of the items of the menu of
/// selected text, when that opened.
fn menu_on(rt: &mut Runtime<Chat>, m: u32) -> Vec<String> {
    let r = rt.rect_of(&format!("m{m}")).unwrap();
    assert!(rt.context_click(r.x + 14.0, r.y + 16.0));
    items(rt)
}

fn items(rt: &mut Runtime<Chat>) -> Vec<String> {
    fn walk(n: &Value, out: &mut Vec<String>) {
        if n["role"] == "menuitem" {
            out.push(n["label"].as_str().unwrap_or_default().to_string());
        }
        for c in n["children"].as_array().into_iter().flatten() {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(&rt.tree(), &mut out);
    out
}

fn has_quote(items: &[String]) -> bool {
    items.get(1).is_some_and(|i| i == "Quote")
}

fn choose_quote(rt: &mut Runtime<Chat>) {
    assert!(rt.press_key("weft-context-menu:1"));
    rt.frame();
    assert!(!rt.context_menu_open());
}

#[test]
fn the_handler_gets_what_a_copy_gives_and_the_clipboard_is_left_alone() {
    let mut rt = chat(&[REPLY]);
    let r = rt.rect_of("m0").unwrap();
    let all = rt.state().messages[0].md.plain_text();
    let mut seen: Vec<String> = Vec::new();
    // Every way of dragging between points of a grid over the message: words of a paragraph, a
    // part of the bold ones, items, the code whole and cut.
    let points: Vec<(f32, f32)> = (0..12)
        .flat_map(|j| {
            [10.0, 34.0, 70.0, 300.0].map(|x| (r.x + x, r.y + 6.0 + r.h / 12.0 * j as f32))
        })
        .collect();
    for &from in &points {
        for &to in &points {
            rt.clear_selection();
            drag(&mut rt, from, to);
            if rt.selected_text().is_none_or(|t| t.is_empty()) {
                continue;
            }
            assert!(rt.copy_selection());
            let expected = rt.clipboard().unwrap();
            let writes = rt.clipboard_change_count();
            // A point the selection covers: one of its ends.
            let opened = [from, to].into_iter().any(|(x, y)| {
                rt.context_click(x, y);
                rt.context_menu_open()
            });
            if !opened {
                continue;
            }
            assert!(has_quote(&items(&mut rt)));
            choose_quote(&mut rt);
            let got = rt.update(|s, _| s.quoted.pop());
            let (_, got) = got.expect("the handler ran");
            assert_eq!(got, expected);
            assert!(all.contains(&got), "{got:?} is a piece of the message");
            assert_eq!(rt.clipboard_change_count(), writes);
            seen.push(got);
        }
    }
    let saw = |test: fn(&str) -> bool| seen.iter().any(|s| test(s));
    assert!(seen.contains(&all), "all of it");
    assert!(saw(|s| s.starts_with("- second")), "from an item on");
    assert!(
        saw(|s| s.contains("let b") && !s.contains("let a")),
        "a part of the code"
    );
}

#[test]
fn the_item_is_there_for_a_selection_in_the_element_and_the_pane_keeps_every_other_click() {
    let mut rt = chat(&["one message", "another message", "a third"]);
    // Nothing is selected: the pane has the click.
    assert!(menu_on(&mut rt, 1).is_empty());
    assert_eq!(rt.state().asked.len(), 1);

    select(&mut rt, 1, 1);
    let shown = menu_on(&mut rt, 1);
    assert_eq!(shown[..2], ["Copy", "Quote"]);
    assert_eq!(rt.state().asked.len(), 1);
    choose_quote(&mut rt);
    assert_eq!(rt.state().quoted, [(1, "another message".to_string())]);

    // The selection stays, and a click beside it is the pane's.
    assert!(menu_on(&mut rt, 0).is_empty());
    assert_eq!(rt.state().asked.len(), 2);

    // It reaches into another message, whichever way it was dragged.
    for (a, b) in [(0, 1), (1, 2)] {
        select(&mut rt, a, b);
        assert!(menu_on(&mut rt, 1).is_empty(), "{a} to {b}");
    }
    assert_eq!(rt.state().asked.len(), 4);

    // It ends before the first letter of the next one, of which nothing is selected.
    let (a, b) = (rt.rect_of("m1").unwrap(), rt.rect_of("m2").unwrap());
    drag(&mut rt, (a.x + 8.0, a.y + 12.0), (b.x + 2.0, b.y + 16.0));
    assert!(has_quote(&menu_on(&mut rt, 1)));
    choose_quote(&mut rt);
    assert_eq!(rt.state().quoted[1], (1, "another message".to_string()));

    // The message adds nothing.
    rt.update(|s, _| s.silent = Some(1));
    select(&mut rt, 1, 1);
    assert!(menu_on(&mut rt, 1).is_empty());
    assert_eq!(rt.state().asked.len(), 5);
}

#[test]
fn an_item_chosen_after_its_text_has_gone_or_grown_does_nothing() {
    let mut rt = chat(&["one message", "another message", "a third"]);
    select(&mut rt, 1, 1);
    assert!(has_quote(&menu_on(&mut rt, 1)));
    rt.update(|s, _| s.messages.remove(1));
    choose_quote(&mut rt);
    assert!(rt.state().quoted.is_empty());

    // Nothing is selected by then.
    select(&mut rt, 0, 0);
    assert!(has_quote(&menu_on(&mut rt, 0)));
    rt.clear_selection();
    choose_quote(&mut rt);
    assert!(rt.state().quoted.is_empty());

    // All of the conversation is selected by then.
    select(&mut rt, 0, 0);
    assert!(has_quote(&menu_on(&mut rt, 0)));
    assert!(rt.select_all_content());
    choose_quote(&mut rt);
    assert!(rt.state().quoted.is_empty());
}

#[test]
fn an_item_works_when_new_messages_have_carried_the_text_out_of_the_view() {
    let mut rt = chat(&["one message", "**another** message", "a third"]);
    select(&mut rt, 1, 1);
    assert!(has_quote(&menu_on(&mut rt, 1)));
    for id in 3..400 {
        rt.update(|s, _| s.messages.push(message(id, "more and more")));
        rt.frame();
    }
    assert!(rt.rect_of("m0").is_none(), "the rows around it are gone");
    choose_quote(&mut rt);
    assert_eq!(rt.state().quoted, [(1, "another message".to_string())]);
    rt.frame();
    assert!(rt.rect_of("m1").is_none(), "nothing holds the row any more");
}

/// Two elements inside each other that both add an item, and a handler inside the inner one.
fn nested(_: &Vec<String>, _: &Cx) -> El<Vec<String>> {
    let quote = |name: &'static str| {
        move |s: &mut Vec<String>, _: &mut weft::Act, words: &str| {
            s.push(format!("{name}: {words}"))
        }
    };
    col()
        .key("outer")
        .w(400.0)
        .gap(10.0)
        .selectable()
        .selection_action("Quote the thread", quote("outer"))
        .child(
            col()
                .gap(10.0)
                .key("inner")
                .selection_action("Quote the message", quote("inner"))
                .child(text("alpha").key("a"))
                .child(
                    col()
                        .key("own")
                        .on_context_menu(|s: &mut Vec<String>, _| s.push("own".into()))
                        .child(text("beta").key("b")),
                ),
        )
        .child(text("gamma").key("c"))
}

#[test]
fn the_innermost_element_that_holds_the_selection_is_asked() {
    let mut rt = Runtime::new(Vec::new(), nested, (400.0, 300.0), 1.0, false);
    let mut quote = |from: &str, to: &str, on: &str| {
        let (a, b) = (rt.rect_of(from).unwrap(), rt.rect_of(to).unwrap());
        rt.pointer_down(a.x, a.y + 5.0);
        rt.pointer_move(b.right(), b.bottom() - 2.0);
        rt.pointer_up(b.right(), b.bottom() - 2.0);
        let at = rt.rect_of(on).unwrap();
        assert!(rt.context_click(at.x + 4.0, at.y + 5.0));
        rt.press_key("weft-context-menu:1");
        rt.frame();
        rt.update(|s, _| s.pop())
    };
    assert_eq!(quote("a", "a", "a").as_deref(), Some("inner: alpha"));
    assert_eq!(
        quote("a", "b", "a").as_deref(),
        Some("inner: alpha\n\nbeta")
    );
    assert_eq!(
        quote("a", "c", "a").as_deref(),
        Some("outer: alpha\n\nbeta\n\ngamma")
    );
    assert_eq!(quote("c", "c", "c").as_deref(), Some("outer: gamma"));
    // A handler nearer to the text than any of them has the click.
    assert_eq!(quote("a", "b", "b").as_deref(), Some("own"));
}
