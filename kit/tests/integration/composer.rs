//! The composer and the suggestions it offers for `@` and `/`, with no window: what a person
//! types, which rows come up, what the keys do, and what is in the field and sent after.

use crate::common;

use common::{key, rect};
use weft::{Builtin, Cx, El, KeyEvent, Mark, Runtime, col};
use weft_kit::{Attachment, Composer, ComposerModel, Outgoing, Suggestion, Trigger};

struct App {
    composer: ComposerModel,
    sent: Vec<Outgoing>,
}

fn people() -> Vec<Suggestion> {
    [
        ("Cabal", "Ops"),
        ("Anna Brown", "Design"),
        ("Abel", "Designer"),
        ("Zed", "Guest"),
    ]
    .into_iter()
    .map(|(n, d)| {
        Suggestion::new(n)
            .detail(d)
            .icon(Builtin::File)
            .mark("mention", n.to_lowercase().replace(' ', "-"))
    })
    .collect()
}

fn commands() -> Vec<Suggestion> {
    ["summarize", "translate", "shorten"]
        .into_iter()
        .map(|c| Suggestion::new(c).detail("Command").text(format!("/{c} ")))
        .collect()
}

fn composer(s: &App, cx: &Cx) -> El<App> {
    col().w(480.0).pad(12.0).child(
        Composer::new("chat", "Message", "Send")
            .placeholder("Write a message")
            .rows(1, 3)
            .paste_transform(|t| t.replace('\t', "    "))
            .before_send(|m| m.text.len() <= 200)
            .suggestions(
                "Suggestions",
                "No match",
                [Trigger::new('@'), Trigger::new('/').at_line_start()],
                |c| {
                    if c == '@' { people() } else { commands() }
                },
            )
            .bind(&s.composer, |s: &mut App| &mut s.composer)
            .on_send(|s: &mut App, _, m| s.sent.push(m))
            .build(cx),
    )
}

fn app() -> Runtime<App> {
    let mut rt = Runtime::new(
        App {
            composer: ComposerModel::new(),
            sent: Vec::new(),
        },
        composer,
        (520.0, 420.0),
        1.0,
        false,
    );
    rt.focus("chat:field");
    rt
}

fn rows(rt: &mut Runtime<App>) -> usize {
    let json = rt.tree().to_string();
    (0..40)
        .filter(|i| json.contains(&format!("\"key\":\"chat:field:suggest:{i}\"")))
        .count()
}

fn names(rt: &mut Runtime<App>) -> Vec<String> {
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().expect("a tool");
    let mut out = Vec::new();
    fn walk(n: &serde_json::Value, out: &mut Vec<String>) {
        if n["role"] == "list-box-option" || n["role"] == "option" || n["role"] == "list-item" {
            out.push(n["name"].as_str().unwrap_or("").to_string());
        }
        for c in n["children"].as_array().into_iter().flatten() {
            walk(c, out);
        }
    }
    walk(&tree, &mut out);
    out
}

fn open(rt: &mut Runtime<App>) -> bool {
    rt.rect_of("chat:field:suggest:popup").is_some()
}

#[test]
fn typing_at_ab_lists_the_names_with_the_letters_and_enter_takes_the_lit_one() {
    let mut rt = app();
    rt.type_text("hi @ab");
    rt.frame();
    assert!(open(&mut rt), "the list is open");
    assert_eq!(
        rt.focused().map(|k| k.as_str().to_string()).as_deref(),
        Some("chat:field")
    );
    // Best first: a name that starts with the letters, then one that has them in a run, then one
    // that has them spread; the row's name is the name and its detail.
    assert_eq!(rows(&mut rt), 3);
    assert_eq!(
        names(&mut rt),
        ["Abel, Designer", "Cabal, Ops", "Anna Brown, Design"]
    );
    key(&mut rt, "ArrowDown");
    rt.frame();
    key(&mut rt, "Enter");
    rt.frame();
    let m = &rt.state().composer;
    assert_eq!(m.text(), "hi @Cabal");
    assert_eq!(m.marks().len(), 1);
    let mark: &Mark = &m.marks()[0];
    assert_eq!(
        (
            mark.range.clone(),
            mark.kind.as_str(),
            mark.payload.as_str()
        ),
        (3..9, "mention", "cabal")
    );
    rt.advance(1.0);
    rt.frame();
    assert!(
        !open(&mut rt),
        "the list closes: the mark is not a word being typed"
    );
    assert_eq!(
        rt.focused().map(|k| k.as_str().to_string()).as_deref(),
        Some("chat:field")
    );
    let json = rt.tree().to_string();
    assert!(
        json.contains(r#""kind":"mention""#) && json.contains(r#""payload":"cabal""#),
        "{json}"
    );
    // The mark is one unit: Backspace takes the whole mention, and nothing of it is left.
    key(&mut rt, "Backspace");
    rt.frame();
    assert_eq!(rt.state().composer.text(), "hi ");
    assert!(rt.state().composer.marks().is_empty());
}

#[test]
fn the_keys_walk_the_list_and_tab_takes() {
    let mut rt = app();
    rt.type_text("@");
    rt.frame();
    assert_eq!(rows(&mut rt), 4);
    let active = |rt: &mut Runtime<App>| rt.state().composer.suggest_active();
    assert_eq!(active(&mut rt), 0);
    for (k, ctrl, want) in [
        ("ArrowDown", false, 1),
        ("n", true, 2),
        ("End", false, 3),
        ("ArrowDown", false, 0),
        ("ArrowUp", false, 3),
        ("p", true, 2),
        ("Home", false, 0),
        ("PageDown", false, 3),
        ("PageUp", false, 0),
    ] {
        let ev = if ctrl {
            KeyEvent::new(k).ctrl()
        } else {
            KeyEvent::new(k)
        };
        assert!(rt.key_down(&ev), "{k} is taken");
        rt.frame();
        assert_eq!(active(&mut rt), want, "after {k}");
    }
    key(&mut rt, "ArrowDown");
    rt.frame();
    key(&mut rt, "Tab");
    rt.frame();
    assert_eq!(rt.state().composer.text(), "@Anna Brown");
    // Escape closes the list and the field keeps its text.
    let mut rt = app();
    rt.type_text("@z");
    rt.frame();
    assert!(open(&mut rt));
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    rt.frame();
    assert!(!open(&mut rt));
    assert_eq!(rt.state().composer.text(), "@z");
    // Typing on in the same word keeps it closed; a new word opens it again.
    rt.type_text("e");
    rt.frame();
    assert!(!open(&mut rt));
    rt.type_text(" @a");
    rt.frame();
    assert!(open(&mut rt));
}

#[test]
fn nothing_acts_while_an_input_method_composes() {
    let mut rt = app();
    rt.type_text("@a");
    rt.frame();
    assert!(open(&mut rt));
    assert!(rt.ime_preedit("に", None));
    rt.frame();
    let before = rt.state().composer.suggest_active();
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(
        rt.state().composer.suggest_active(),
        before,
        "the arrow was the input method's"
    );
    assert!(
        rt.state().composer.marks().is_empty(),
        "Enter did not take a row"
    );
    assert!(rt.state().sent.is_empty(), "nor did it send");
}

#[test]
fn a_slash_at_the_start_of_a_line_offers_commands_that_go_in_as_words() {
    let mut rt = app();
    rt.type_text("hello /su");
    rt.frame();
    assert!(!open(&mut rt), "a command starts a line");
    let mut rt = app();
    rt.type_text("/su");
    rt.frame();
    assert!(open(&mut rt));
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().composer.text(), "/summarize ");
    assert!(rt.state().composer.marks().is_empty());
    rt.advance(1.0);
    rt.frame();
    assert!(!open(&mut rt));
    // The caret is after the words, so the next letters are typed after them.
    rt.type_text("this");
    rt.frame();
    assert_eq!(rt.state().composer.text(), "/summarize this");
}

#[test]
fn the_list_is_at_the_caret_and_builds_only_the_rows_in_view() {
    let mut rt = Runtime::new(
        ComposerModel::new(),
        |m: &ComposerModel, cx: &Cx| {
            col().w(480.0).pad(12.0).child(
                Composer::new("chat", "Message", "Send")
                    .suggestions("Suggestions", "None", [Trigger::new('@')], |_| {
                        (0..5000)
                            .map(|i| Suggestion::new(format!("Person {i}")))
                            .collect()
                    })
                    .bind(m, |m: &mut ComposerModel| m)
                    .build(cx),
            )
        },
        (520.0, 420.0),
        1.0,
        false,
    );
    rt.focus("chat:field");
    rt.type_text("@per");
    rt.frame();
    let built = rt.stats().rows_built;
    assert!(built <= 30, "rows built: {built}");
    let field = rect(&mut rt, "chat:field");
    let popup = rect(&mut rt, "chat:field:suggest:popup");
    assert!(
        popup.y >= field.y + 10.0,
        "under the line the caret is on: {popup:?} {field:?}"
    );
    // The caret moves right as letters are typed, and the list goes with it.
    rt.type_text("son4");
    rt.frame();
    let moved = rect(&mut rt, "chat:field:suggest:popup");
    assert!(moved.x >= popup.x, "{moved:?} {popup:?}");
    // Down past the rows in view scrolls the active row into view.
    for _ in 0..12 {
        key(&mut rt, "ArrowDown");
        rt.frame();
    }
    let row = rt
        .rect_of("chat:field:suggest:12")
        .expect("row 12 is built");
    let panel = rt.rect_of("chat:field:suggest:popup").unwrap();
    assert!(
        row.y >= panel.y - 1.0 && row.y + row.h <= panel.y + panel.h + 1.0,
        "{row:?} in {panel:?}"
    );
}

#[test]
fn enter_sends_shift_enter_starts_a_line_and_before_send_can_say_no() {
    let mut rt = app();
    rt.type_text("one");
    rt.key_down(&KeyEvent::new("Enter").shift());
    rt.type_text("two");
    rt.frame();
    assert_eq!(rt.state().composer.text(), "one\ntwo");
    // The area grew a row, up to three.
    let h2 = rect(&mut rt, "chat:field").h;
    rt.key_down(&KeyEvent::new("Enter").shift());
    rt.key_down(&KeyEvent::new("Enter").shift());
    rt.key_down(&KeyEvent::new("Enter").shift());
    rt.frame();
    let h5 = rect(&mut rt, "chat:field").h;
    assert!(h5 > h2, "{h5} {h2}");
    rt.key_down(&KeyEvent::new("Enter").shift());
    rt.frame();
    assert_eq!(rect(&mut rt, "chat:field").h, h5, "three rows is the most");
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().sent.len(), 1);
    assert_eq!(rt.state().sent[0].text, "one\ntwo\n\n\n\n");
    assert_eq!(rt.state().composer.text(), "", "it is empty after");
    // Too long to send: nothing happens and the text stays.
    rt.paste_text(&"x".repeat(250));
    rt.frame();
    key(&mut rt, "Enter");
    rt.frame();
    assert_eq!(rt.state().sent.len(), 1);
    assert_eq!(rt.state().composer.text().len(), 250);
    // Nothing is sent for nothing.
    let mut rt = app();
    key(&mut rt, "Enter");
    rt.type_text("   ");
    key(&mut rt, "Enter");
    assert!(rt.state().sent.is_empty());
}

#[test]
fn what_is_pasted_goes_through_the_transform_and_the_send_button_sends() {
    let mut rt = app();
    rt.paste_text("a\tb");
    rt.frame();
    assert_eq!(rt.state().composer.text(), "a    b");
    rt.press_key("chat:send");
    rt.frame();
    assert_eq!(rt.state().sent.len(), 1);
    assert_eq!(rt.state().sent[0].text, "a    b");
}

#[test]
fn attachments_are_a_row_above_the_text_and_go_with_the_message() {
    let mut rt = app();
    rt.update(|s, _| {
        s.composer.attach(Attachment::new("f1", "report.pdf"));
        s.composer.attach(Attachment::new("f2", "photo.png"));
        s.composer.attach(Attachment::new("f1", "again.pdf"));
    });
    rt.frame();
    assert!(rt.rect_of("chat:att:f1").is_some() && rt.rect_of("chat:att:f2").is_some());
    assert!(rt.rect_of("chat:att:f3").is_none());
    let row = rect(&mut rt, "chat:attachments");
    let field = rect(&mut rt, "chat:field");
    assert!(
        row.y + row.h <= field.y + 0.5,
        "above the text: {row:?} {field:?}"
    );
    rt.press_key("chat:att:f1:remove");
    rt.frame();
    // The chip fades out where it was, then is gone.
    rt.advance(1.0);
    rt.frame();
    assert!(rt.rect_of("chat:att:f1").is_none());
    // A message of files alone is a message.
    rt.press_key("chat:send");
    rt.frame();
    rt.advance(1.0);
    rt.frame();
    assert_eq!(rt.state().sent.len(), 1);
    assert_eq!(
        rt.state().sent[0].attachments,
        [Attachment::new("f2", "photo.png")]
    );
    assert!(
        rt.rect_of("chat:att:f2").is_none(),
        "gone from the row once sent"
    );
}
