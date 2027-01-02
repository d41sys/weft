//! Text fields with no window: what a person types, selects, pastes and composes, and what they
//! see of it, through the runtime's input and its tree.

use serde_json::Value;
use weft_core::{
    Color, Cursor, Cx, El, KeyEvent, Mods, Runtime, col, el, row, text, text_area, text_field,
};
use weft_gfx::{Cmd, DisplayList, Paint};

#[derive(Default)]
struct Form {
    line: String,
    area: String,
    other: String,
    /// What `on_change` of `line` ran with, and how many times.
    changes: Vec<String>,
    submits: u32,
    area_submits: u32,
    upper: bool,
    limit: Option<usize>,
    read_only: bool,
    submit_on_enter: bool,
    select_all_on_focus: bool,
    placeholder: Option<&'static str>,
    min_rows: Option<u32>,
    max_rows: Option<u32>,
}

fn view(s: &Form, _: &Cx) -> El<Form> {
    let mut line = text_field("line")
        .w(240.0)
        .pad(8.0)
        .border(1.0, Color::new(0.5, 0.5, 0.5, 1.0))
        .read_only(s.read_only)
        .select_all_on_focus(s.select_all_on_focus)
        .value(&s.line)
        .on_change(|s: &mut Form, _, new| {
            s.line = if s.upper {
                new.to_uppercase()
            } else {
                new.to_string()
            };
            s.changes.push(new.to_string());
        })
        .on_submit(|s: &mut Form, _| s.submits += 1);
    if let Some(n) = s.limit {
        line = line.max_len(n);
    }
    if let Some(p) = s.placeholder {
        line = line.placeholder(p);
    }
    let mut area = text_area("area")
        .w(200.0)
        .pad(8.0)
        .border(1.0, Color::new(0.5, 0.5, 0.5, 1.0))
        .submit_on_enter(s.submit_on_enter)
        .value(&s.area)
        .on_change(|s: &mut Form, _, new| s.area = new.to_string())
        .on_submit(|s: &mut Form, _| s.area_submits += 1);
    if let Some(n) = s.min_rows {
        area = area.min_rows(n);
    }
    if let Some(n) = s.max_rows {
        area = area.max_rows(n);
    }
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .child(line)
        .child(area)
        .child(
            text_field("other")
                .w(240.0)
                .pad(8.0)
                .value(&s.other)
                .on_change(|s: &mut Form, _, new| s.other = new.to_string()),
        )
        .child(
            text_field("off")
                .w(240.0)
                .pad(8.0)
                .disabled(true)
                .value("not for editing"),
        )
        .child(
            el().key("reset")
                .size(60.0, 24.0)
                .focusable()
                .on_press(|s: &mut Form| s.line = "reset".into())
                .child(el().key("reset-dot").size(4.0, 4.0)),
        )
}

fn rt() -> Runtime<Form> {
    Runtime::new(Form::default(), view, (320.0, 560.0), 1.0, false)
}

fn rt_with(setup: impl FnOnce(&mut Form)) -> Runtime<Form> {
    let mut f = Form::default();
    setup(&mut f);
    Runtime::new(f, view, (320.0, 560.0), 1.0, false)
}

fn node(rt: &mut Runtime<Form>, key: &str) -> Value {
    fn find(n: &Value, key: &str) -> Option<Value> {
        if n["key"] == key {
            return Some(n.clone());
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    find(&rt.tree(), key).unwrap_or_else(|| panic!("no element {key}"))
}

fn value(rt: &mut Runtime<Form>, key: &str) -> String {
    node(rt, key)["value"].as_str().unwrap().to_string()
}

fn selection(rt: &mut Runtime<Form>, key: &str) -> (u64, u64) {
    let n = node(rt, key);
    (
        n["selection"][0].as_u64().unwrap(),
        n["selection"][1].as_u64().unwrap(),
    )
}

fn caret(rt: &mut Runtime<Form>, key: &str) -> u64 {
    node(rt, key)["caret"].as_u64().unwrap()
}

fn key(rt: &mut Runtime<Form>, name: &str) {
    rt.key_down(&KeyEvent::new(name));
}

fn chord(rt: &mut Runtime<Form>, name: &str, mods: Mods) {
    rt.key_down(&KeyEvent {
        key: name.to_string(),
        mods,
        repeat: false,
    });
}

const CMD: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
    cmd: true,
};
const ALT: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: true,
    cmd: false,
};
const SHIFT: Mods = Mods {
    shift: true,
    ctrl: false,
    alt: false,
    cmd: false,
};
const CMD_SHIFT: Mods = Mods {
    shift: true,
    ctrl: false,
    alt: false,
    cmd: true,
};
const ALT_SHIFT: Mods = Mods {
    shift: true,
    ctrl: false,
    alt: true,
    cmd: false,
};

fn typed(rt: &mut Runtime<Form>, text: &str) {
    assert!(rt.type_text(text), "a field has the focus");
}

fn focus(rt: &mut Runtime<Form>, key: &str) {
    assert!(rt.focus(key), "{key} takes the focus");
}

/// The clock moves `seconds` in steps of a frame.
fn tick(rt: &mut Runtime<Form>, seconds: f32) {
    let mut left = seconds;
    while left > 0.0 {
        let step = left.min(1.0 / 60.0);
        rt.advance(step);
        left -= step;
    }
    rt.frame();
}

/// Where the caret is drawn, as the input method is told.
fn caret_rect(rt: &mut Runtime<Form>) -> weft_core::Rect {
    rt.ime_cursor_rect()
        .expect("a field that can be changed has the focus")
}

/// The x of the caret when it is after `n` graphemes of the field that has the focus.
fn caret_x(rt: &mut Runtime<Form>, n: usize) -> f32 {
    chord(rt, "ArrowLeft", CMD);
    for _ in 0..n {
        key(rt, "ArrowRight");
    }
    caret_rect(rt).x
}

fn carets(list: &DisplayList) -> usize {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { rect, paint: Paint::Solid(_), .. } if rect.w == 1.5))
        .count()
}

fn highlights(rt: &mut Runtime<Form>) -> usize {
    let color = rt.theme().colors.selection;
    rt.frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == color))
        .count()
}

// ---- Typing and moving ----

#[test]
fn typing_puts_text_at_the_caret() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello");
    assert_eq!(value(&mut rt, "line"), "hello");
    assert_eq!(caret(&mut rt, "line"), 5);
    key(&mut rt, "ArrowLeft");
    key(&mut rt, "ArrowLeft");
    typed(&mut rt, "XY");
    assert_eq!(value(&mut rt, "line"), "helXYlo");
    assert_eq!(caret(&mut rt, "line"), 5);
    // Keys type too, and the app's state is what the field shows.
    key(&mut rt, "!");
    key(&mut rt, "Space");
    assert_eq!(rt.state().line, "helXY! lo");
    assert_eq!(selection(&mut rt, "line"), (7, 7));
}

#[test]
fn a_change_is_one_on_change_for_typed_text() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello there");
    assert_eq!(rt.state().changes, ["hello there"]);
    rt.paste_text("!");
    assert_eq!(rt.state().changes.len(), 2);
}

#[test]
fn the_caret_moves_by_grapheme_word_and_line() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "one two  three");
    chord(&mut rt, "ArrowLeft", ALT);
    assert_eq!(caret(&mut rt, "line"), 9);
    chord(&mut rt, "ArrowLeft", ALT);
    assert_eq!(caret(&mut rt, "line"), 4);
    chord(&mut rt, "ArrowRight", ALT);
    assert_eq!(caret(&mut rt, "line"), 7);
    chord(&mut rt, "ArrowLeft", CMD);
    assert_eq!(caret(&mut rt, "line"), 0);
    chord(&mut rt, "ArrowRight", CMD);
    assert_eq!(caret(&mut rt, "line"), 14);
    key(&mut rt, "Home");
    assert_eq!(caret(&mut rt, "line"), 0);
    key(&mut rt, "End");
    assert_eq!(caret(&mut rt, "line"), 14);
    // Up and Down in one line go to its ends.
    key(&mut rt, "ArrowUp");
    assert_eq!(caret(&mut rt, "line"), 0);
    key(&mut rt, "ArrowDown");
    assert_eq!(caret(&mut rt, "line"), 14);
}

#[test]
fn shift_grows_the_selection() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "alpha beta gamma");
    chord(&mut rt, "ArrowLeft", SHIFT);
    chord(&mut rt, "ArrowLeft", SHIFT);
    assert_eq!(selection(&mut rt, "line"), (14, 16));
    chord(&mut rt, "ArrowLeft", ALT_SHIFT);
    assert_eq!(selection(&mut rt, "line"), (11, 16));
    chord(&mut rt, "ArrowLeft", CMD_SHIFT);
    assert_eq!(selection(&mut rt, "line"), (0, 16));
    // The caret is at the end of the selection that moved, and a move without Shift ends it.
    assert_eq!(caret(&mut rt, "line"), 0);
    key(&mut rt, "ArrowRight");
    let (a, b) = selection(&mut rt, "line");
    assert_eq!(a, b, "a move without Shift ends the selection");
}

#[test]
fn typing_replaces_the_selection() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello world");
    chord(&mut rt, "ArrowLeft", ALT_SHIFT);
    typed(&mut rt, "there");
    assert_eq!(value(&mut rt, "line"), "hello there");
    rt.select_all();
    assert_eq!(selection(&mut rt, "line"), (0, 11));
    key(&mut rt, "Backspace");
    assert_eq!(value(&mut rt, "line"), "");
}

#[test]
fn deleting_by_word_and_to_the_line_ends() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "one two three");
    chord(&mut rt, "Backspace", ALT);
    assert_eq!(value(&mut rt, "line"), "one two ");
    chord(&mut rt, "Backspace", ALT);
    assert_eq!(value(&mut rt, "line"), "one ");
    key(&mut rt, "ArrowLeft");
    key(&mut rt, "ArrowLeft");
    chord(&mut rt, "Delete", ALT);
    assert_eq!(value(&mut rt, "line"), "on ");
    typed(&mut rt, "e two");
    chord(&mut rt, "ArrowLeft", ALT);
    chord(&mut rt, "Backspace", CMD);
    assert_eq!(value(&mut rt, "line"), "two ");
    // At the start there is nothing before it, and Cmd+Delete takes what is after.
    chord(&mut rt, "Backspace", CMD);
    assert_eq!(value(&mut rt, "line"), "two ");
    chord(&mut rt, "ArrowRight", CMD);
    key(&mut rt, "ArrowLeft");
    key(&mut rt, "ArrowLeft");
    chord(&mut rt, "Delete", CMD);
    assert_eq!(value(&mut rt, "line"), "tw");
}

#[test]
fn a_letter_with_marks_and_an_emoji_are_one_step_and_one_delete() {
    let mut rt = rt();
    focus(&mut rt, "line");
    // A thumb with a skin tone, a family, and "ế" as a letter and two marks.
    typed(
        &mut rt,
        "a\u{1F44D}\u{1F3FD}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}e\u{302}\u{301}",
    );
    assert_eq!(caret(&mut rt, "line"), 4);
    key(&mut rt, "Backspace");
    assert_eq!(caret(&mut rt, "line"), 3);
    key(&mut rt, "Backspace");
    assert_eq!(value(&mut rt, "line"), "a\u{1F44D}\u{1F3FD}");
    key(&mut rt, "ArrowLeft");
    assert_eq!(caret(&mut rt, "line"), 1);
    key(&mut rt, "Delete");
    assert_eq!(value(&mut rt, "line"), "a");
    typed(&mut rt, "tiếng Việt");
    chord(&mut rt, "ArrowLeft", ALT);
    chord(&mut rt, "ArrowLeft", ALT);
    assert_eq!(value(&mut rt, "line"), "atiếng Việt");
    // "atiếng" is one word.
    assert_eq!(caret(&mut rt, "line"), 0);
}

// ---- History ----

#[test]
fn undo_takes_back_one_word_of_typing_after_a_pause() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "one");
    tick(&mut rt, 2.0);
    typed(&mut rt, "two");
    chord(&mut rt, "z", CMD);
    assert_eq!(value(&mut rt, "line"), "one");
    chord(&mut rt, "z", CMD);
    assert_eq!(value(&mut rt, "line"), "");
    chord(&mut rt, "Z", CMD_SHIFT);
    assert_eq!(value(&mut rt, "line"), "one");
    chord(&mut rt, "Z", CMD_SHIFT);
    assert_eq!(value(&mut rt, "line"), "onetwo");
}

#[test]
fn typing_with_no_pause_is_one_undo() {
    let mut rt = rt();
    focus(&mut rt, "line");
    for c in ["a", "b", "c"] {
        key(&mut rt, c);
        tick(&mut rt, 0.1);
    }
    chord(&mut rt, "z", CMD);
    assert_eq!(value(&mut rt, "line"), "");
    assert_eq!(rt.state().line, "");
}

#[test]
fn undo_keeps_the_caret_where_the_text_was_changed() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello world");
    tick(&mut rt, 2.0);
    chord(&mut rt, "Backspace", ALT);
    assert_eq!(value(&mut rt, "line"), "hello ");
    chord(&mut rt, "z", CMD);
    assert_eq!(value(&mut rt, "line"), "hello world");
    assert_eq!(caret(&mut rt, "line"), 11);
}

// ---- Clipboard ----

#[test]
fn copy_cut_and_paste_use_the_clipboard() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello world");
    chord(&mut rt, "ArrowLeft", ALT_SHIFT);
    chord(&mut rt, "c", CMD);
    assert_eq!(rt.clipboard().as_deref(), Some("world"));
    chord(&mut rt, "x", CMD);
    assert_eq!(value(&mut rt, "line"), "hello ");
    chord(&mut rt, "ArrowLeft", CMD);
    chord(&mut rt, "v", CMD);
    assert_eq!(value(&mut rt, "line"), "worldhello ");
    chord(&mut rt, "a", CMD);
    assert_eq!(selection(&mut rt, "line"), (0, 11));
}

#[test]
fn a_paste_with_newlines_into_a_line_makes_spaces() {
    let mut rt = rt();
    focus(&mut rt, "line");
    rt.paste_text("one\ntwo\r\nthree");
    assert_eq!(value(&mut rt, "line"), "one two three");
    focus(&mut rt, "area");
    rt.paste_text("one\ntwo\r\nthree");
    assert_eq!(value(&mut rt, "area"), "one\ntwo\nthree");
}

// ---- Limits ----

#[test]
fn max_len_counts_graphemes() {
    let mut rt = rt_with(|f| f.limit = Some(5));
    focus(&mut rt, "line");
    typed(&mut rt, "héllo world");
    assert_eq!(value(&mut rt, "line"), "héllo");
    chord(&mut rt, "a", CMD);
    // A family is one of the five, so are letters with marks.
    typed(
        &mut rt,
        "ab\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}e\u{302}\u{301}xyz",
    );
    assert_eq!(
        value(&mut rt, "line"),
        "ab\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}e\u{302}\u{301}x"
    );
    rt.paste_text("more");
    assert_eq!(caret(&mut rt, "line"), 5);
}

#[test]
fn a_read_only_field_selects_and_copies_but_does_not_change() {
    let mut rt = rt_with(|f| {
        f.read_only = true;
        f.line = "keep this".into();
    });
    focus(&mut rt, "line");
    typed(&mut rt, "x");
    key(&mut rt, "Backspace");
    chord(&mut rt, "x", CMD);
    rt.paste_text("y");
    chord(&mut rt, "z", CMD);
    assert_eq!(value(&mut rt, "line"), "keep this");
    assert!(rt.state().changes.is_empty());
    chord(&mut rt, "a", CMD);
    chord(&mut rt, "c", CMD);
    assert_eq!(rt.clipboard().as_deref(), Some("keep this"));
    key(&mut rt, "ArrowLeft");
    assert_eq!(caret(&mut rt, "line"), 0);
    assert_eq!(node(&mut rt, "line")["read_only"], true);
    // No input method for a text that cannot be changed.
    assert!(rt.ime_cursor_rect().is_none());
    assert!(!rt.ime_preedit("x", None));
}

#[test]
fn a_disabled_field_takes_no_focus_and_no_text() {
    let mut rt = rt();
    assert!(!rt.focus("off"));
    let r = rt.rect_of("off").unwrap();
    rt.press_at(r.x + 10.0, r.y + 10.0);
    assert!(rt.focused().is_none());
    assert!(!rt.type_text("x"));
    assert_eq!(value(&mut rt, "off"), "not for editing");
    assert_eq!(node(&mut rt, "off")["disabled"], true);
}

// ---- Submitting ----

#[test]
fn enter_submits_a_line() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "go");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().submits, 1);
    assert_eq!(value(&mut rt, "line"), "go");
    chord(&mut rt, "Enter", SHIFT);
    assert_eq!(rt.state().submits, 2);
}

#[test]
fn enter_in_a_field_with_no_submit_goes_on_outward() {
    let mut rt = rt();
    focus(&mut rt, "other");
    typed(&mut rt, "go");
    assert!(!rt.key_down(&KeyEvent::new("Enter")));
    assert_eq!(rt.state().submits, 0);
}

#[test]
fn enter_in_an_area_is_a_new_line_and_cmd_enter_submits() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "one");
    key(&mut rt, "Enter");
    typed(&mut rt, "two");
    assert_eq!(value(&mut rt, "area"), "one\ntwo");
    assert_eq!(rt.state().area_submits, 0);
    chord(&mut rt, "Enter", CMD);
    assert_eq!(rt.state().area_submits, 1);
    assert_eq!(value(&mut rt, "area"), "one\ntwo");
}

#[test]
fn an_area_that_submits_on_enter_makes_a_line_with_shift() {
    let mut rt = rt_with(|f| f.submit_on_enter = true);
    focus(&mut rt, "area");
    typed(&mut rt, "one");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().area_submits, 1);
    assert_eq!(value(&mut rt, "area"), "one");
    chord(&mut rt, "Enter", SHIFT);
    typed(&mut rt, "two");
    assert_eq!(value(&mut rt, "area"), "one\ntwo");
    assert_eq!(rt.state().area_submits, 1);
    chord(&mut rt, "Enter", CMD);
    assert_eq!(rt.state().area_submits, 2);
}

#[test]
fn up_and_down_in_an_area_keep_their_column() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "abcdef");
    key(&mut rt, "Enter");
    typed(&mut rt, "ab");
    key(&mut rt, "Enter");
    typed(&mut rt, "abcdef");
    key(&mut rt, "ArrowUp");
    assert_eq!(caret(&mut rt, "area"), 9);
    key(&mut rt, "ArrowUp");
    assert_eq!(caret(&mut rt, "area"), 6);
    key(&mut rt, "ArrowDown");
    assert_eq!(caret(&mut rt, "area"), 9);
    key(&mut rt, "ArrowDown");
    assert_eq!(caret(&mut rt, "area"), 16);
    chord(&mut rt, "ArrowUp", CMD);
    assert_eq!(caret(&mut rt, "area"), 0);
}

// ---- Pointer ----

#[test]
fn a_click_puts_the_caret_at_the_nearest_boundary() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "MMMMMM");
    let r = rt.rect_of("line").unwrap();
    let mid = r.y + r.h / 2.0;
    let xs: Vec<f32> = (0..=6).map(|n| caret_x(&mut rt, n)).collect();
    for n in 0..6 {
        let (a, b) = (xs[n], xs[n + 1]);
        let w = b - a;
        rt.press_at(a + w * 0.3, mid);
        assert_eq!(caret(&mut rt, "line"), n as u64, "left half of glyph {n}");
        rt.press_at(a + w * 0.7, mid);
        assert_eq!(
            caret(&mut rt, "line"),
            n as u64 + 1,
            "right half of glyph {n} goes after it"
        );
    }
    // Past the end of the text, and before its start.
    rt.press_at(r.right() - 4.0, mid);
    assert_eq!(caret(&mut rt, "line"), 6);
    rt.press_at(r.x + 3.0, mid);
    assert_eq!(caret(&mut rt, "line"), 0);
}

#[test]
fn a_click_between_two_marks_of_a_letter_goes_to_its_edges() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "tie\u{302}\u{301}ng");
    let r = rt.rect_of("line").unwrap();
    let mid = r.y + r.h / 2.0;
    let xs: Vec<f32> = (0..=5).map(|n| caret_x(&mut rt, n)).collect();
    // The third grapheme is the letter with its two marks.
    rt.press_at((xs[2] + xs[3]) / 2.0 + 1.0, mid);
    let c = caret(&mut rt, "line");
    assert!(c == 2 || c == 3, "never inside the letter: {c}");
    rt.key_down(&KeyEvent::new("Backspace"));
    assert_eq!(rt.state().line.chars().filter(|c| *c == 'n').count(), 1);
}

#[test]
fn a_double_click_selects_a_word_and_a_triple_a_paragraph() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello brave world");
    let r = rt.rect_of("line").unwrap();
    let mid = r.y + r.h / 2.0;
    let x = caret_x(&mut rt, 8);
    rt.press_at_with(x, mid, 1, Mods::default());
    rt.press_at_with(x, mid, 2, Mods::default());
    assert_eq!(selection(&mut rt, "line"), (6, 11));
    rt.press_at_with(x, mid, 3, Mods::default());
    assert_eq!(selection(&mut rt, "line"), (0, 17));

    focus(&mut rt, "area");
    typed(&mut rt, "first one");
    key(&mut rt, "Enter");
    typed(&mut rt, "second");
    let a = rt.rect_of("area").unwrap();
    let on_first = a.y + 8.0 + 4.0;
    rt.press_at_with(a.x + 30.0, on_first, 3, Mods::default());
    assert_eq!(selection(&mut rt, "area"), (0, 9));
}

#[test]
fn dragging_selects_from_where_the_button_went_down() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "MMMMMMMM");
    let r = rt.rect_of("line").unwrap();
    let mid = r.y + r.h / 2.0;
    let xs: Vec<f32> = (0..=8).map(|n| caret_x(&mut rt, n)).collect();
    rt.pointer_down(xs[2] + 1.0, mid);
    rt.pointer_move(xs[4] + 1.0, mid);
    rt.pointer_move(xs[6] + 1.0, mid);
    assert_eq!(selection(&mut rt, "line"), (2, 6));
    rt.pointer_move(xs[1] - 1.0, mid);
    // The selection is the same either way round; the caret is where the pointer is.
    assert_eq!(selection(&mut rt, "line"), (1, 2));
    assert_eq!(caret(&mut rt, "line"), 1);
    rt.pointer_up(xs[1], mid);
    // The button is up: moving selects nothing more.
    rt.pointer_move(xs[7], mid);
    assert_eq!(selection(&mut rt, "line"), (1, 2));
}

#[test]
fn dragging_after_a_double_click_selects_whole_words() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "aaa bbb ccc ddd");
    let r = rt.rect_of("line").unwrap();
    let mid = r.y + r.h / 2.0;
    let xs: Vec<f32> = (0..=15).map(|n| caret_x(&mut rt, n)).collect();
    rt.press_at_with(xs[5], mid, 1, Mods::default());
    rt.pointer_down_with(xs[5], mid, 2, Mods::default());
    rt.pointer_move(xs[9], mid);
    assert_eq!(selection(&mut rt, "line"), (4, 11));
    rt.pointer_move(xs[1], mid);
    assert_eq!(selection(&mut rt, "line"), (0, 7));
    assert_eq!(caret(&mut rt, "line"), 0);
    rt.pointer_up(xs[1], mid);
}

#[test]
fn shift_click_extends_the_selection() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "MMMMMMMM");
    let r = rt.rect_of("line").unwrap();
    let mid = r.y + r.h / 2.0;
    let xs: Vec<f32> = (0..=8).map(|n| caret_x(&mut rt, n)).collect();
    rt.press_at(xs[3] + 1.0, mid);
    rt.press_at_with(xs[6] + 1.0, mid, 1, SHIFT);
    assert_eq!(selection(&mut rt, "line"), (3, 6));
    rt.press_at_with(xs[1] + 1.0, mid, 1, SHIFT);
    assert_eq!(selection(&mut rt, "line"), (1, 3));
    assert_eq!(caret(&mut rt, "line"), 1);
}

#[test]
fn a_click_in_another_field_moves_the_focus_and_the_caret() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "abc");
    let o = rt.rect_of("other").unwrap();
    rt.press_at(o.x + 20.0, o.y + o.h / 2.0);
    assert_eq!(rt.focused().unwrap().as_str(), "other");
    typed(&mut rt, "xyz");
    assert_eq!(rt.state().other, "xyz");
    assert_eq!(rt.state().line, "abc");
}

#[test]
fn select_all_on_focus() {
    let mut rt = rt_with(|f| {
        f.select_all_on_focus = true;
        f.line = "hello".into();
    });
    focus(&mut rt, "reset");
    focus(&mut rt, "line");
    assert_eq!(selection(&mut rt, "line"), (0, 5));
    // A press that gives it the focus does not undo that; the next one puts the caret.
    focus(&mut rt, "reset");
    let r = rt.rect_of("line").unwrap();
    rt.press_at(r.x + 30.0, r.y + r.h / 2.0);
    assert_eq!(selection(&mut rt, "line"), (0, 5));
    rt.press_at(r.x + 30.0, r.y + r.h / 2.0);
    let (a, b) = selection(&mut rt, "line");
    assert_eq!(a, b);
}

#[test]
fn the_pointer_over_a_field_is_the_text_cursor() {
    let mut rt = rt();
    let r = rt.rect_of("line").unwrap();
    rt.pointer_move(r.x + 20.0, r.y + 10.0);
    assert_eq!(rt.cursor(), Cursor::Text);
    rt.pointer_move(2.0, 2.0);
    assert_eq!(rt.cursor(), Cursor::Default);
}

// ---- Scrolling ----

#[test]
fn a_long_line_keeps_the_caret_in_view() {
    let mut rt = rt();
    focus(&mut rt, "line");
    let r = rt.rect_of("line").unwrap();
    for _ in 0..8 {
        typed(&mut rt, "0123456789");
        let c = caret_rect(&mut rt);
        assert!(
            c.x >= r.x && c.right() <= r.right(),
            "{c:?} is inside {r:?}"
        );
    }
    let (x, _) = rt.scroll_offset("line/view").unwrap();
    assert!(x > 100.0, "scrolled sideways: {x}");
    chord(&mut rt, "ArrowLeft", CMD);
    assert_eq!(rt.scroll_offset("line/view").unwrap().0, 0.0);
    let c = caret_rect(&mut rt);
    assert!(c.x >= r.x && c.right() <= r.right());
    chord(&mut rt, "ArrowRight", CMD);
    assert!(rt.scroll_offset("line/view").unwrap().0 > 100.0);
    // Moving to the middle by words keeps it in view the whole way.
    for _ in 0..3 {
        chord(&mut rt, "ArrowLeft", ALT);
        let c = caret_rect(&mut rt);
        assert!(c.x >= r.x && c.right() <= r.right());
    }
}

#[test]
fn a_line_scrolls_sideways_without_a_bar() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, &"0123456789".repeat(8));
    // The text is wider than the field and no bar is drawn for it.
    let (x, _) = rt.scroll_offset("line/view").unwrap();
    assert!(x > 0.0);
    rt.frame();
    let any_bar = rt.frame().cmds.iter().any(|c| {
        matches!(c, Cmd::Rect { rect, .. } if rect.h <= 6.0 && rect.w > 20.0 && rect.w < 200.0 && rect.h > 1.5)
    });
    assert!(!any_bar, "no sideways bar");
}

#[test]
fn an_area_grows_from_its_least_rows_to_its_most_then_scrolls() {
    let mut rt = rt_with(|f| {
        f.min_rows = Some(2);
        f.max_rows = Some(4);
    });
    focus(&mut rt, "area");
    let height = |rt: &mut Runtime<Form>| rt.rect_of("area/view").unwrap().h;
    let empty = height(&mut rt);
    typed(&mut rt, "1");
    assert_eq!(height(&mut rt), empty, "one line is within the least rows");
    key(&mut rt, "Enter");
    typed(&mut rt, "2");
    assert_eq!(height(&mut rt), empty, "two lines are the least rows");
    key(&mut rt, "Enter");
    typed(&mut rt, "3");
    let three = height(&mut rt);
    assert!(
        three > empty,
        "three lines make it taller: {three} > {empty}"
    );
    assert!(
        (three - empty * 1.5).abs() < 1.5,
        "by one row: {three} vs {empty}"
    );
    key(&mut rt, "Enter");
    typed(&mut rt, "4");
    let four = height(&mut rt);
    assert!((four - empty * 2.0).abs() < 1.5);
    assert_eq!(rt.scroll_offset("area/view").unwrap().1, 0.0);
    for n in 5..=9 {
        key(&mut rt, "Enter");
        typed(&mut rt, &n.to_string());
        assert!(
            (height(&mut rt) - four).abs() < 0.01,
            "stops at the most rows"
        );
        let a = rt.rect_of("area").unwrap();
        let c = caret_rect(&mut rt);
        assert!(
            c.y >= a.y && c.bottom() <= a.bottom(),
            "caret in view at line {n}"
        );
    }
    assert!(rt.scroll_offset("area/view").unwrap().1 > 0.0);
    chord(&mut rt, "ArrowUp", CMD);
    assert_eq!(rt.scroll_offset("area/view").unwrap().1, 0.0);
    assert!(caret_rect(&mut rt).y >= rt.rect_of("area").unwrap().y);
}

#[test]
fn an_area_wraps_to_its_width_and_keeps_the_caret_on_screen() {
    let mut rt = rt_with(|f| f.max_rows = Some(3));
    focus(&mut rt, "area");
    typed(&mut rt, &"alpha ".repeat(30));
    let a = rt.rect_of("area").unwrap();
    let c = caret_rect(&mut rt);
    assert!(c.y >= a.y && c.bottom() <= a.bottom());
    assert!(c.right() <= a.right());
    assert!(rt.scroll_offset("area/view").unwrap().1 > 0.0);
    assert_eq!(rt.scroll_offset("area/view").unwrap().0, 0.0);
}

// ---- Composition ----

#[test]
fn a_composition_is_not_the_value_until_it_is_committed() {
    let mut rt = rt();
    focus(&mut rt, "line");
    assert!(rt.ime_preedit("tie", Some(3..3)));
    assert_eq!(value(&mut rt, "line"), "");
    assert_eq!(node(&mut rt, "line")["preedit"], "tie");
    assert!(rt.ime_preedit("tiế", Some(5..5)));
    assert!(rt.ime_preedit("tiến", Some(6..6)));
    assert_eq!(node(&mut rt, "line")["preedit"], "tiến");
    assert_eq!(value(&mut rt, "line"), "");
    assert!(
        rt.state().changes.is_empty(),
        "no on_change while composing"
    );
    assert!(rt.ime_commit("tiếng"));
    assert_eq!(value(&mut rt, "line"), "tiếng");
    assert_eq!(rt.state().changes, ["tiếng"], "exactly one change");
    assert!(node(&mut rt, "line").get("preedit").is_none());
    assert_eq!(caret(&mut rt, "line"), 5);
}

#[test]
fn a_composition_that_is_cancelled_leaves_the_text_as_it_was() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "ab");
    rt.ime_preedit("x", None);
    assert!(rt.ime_cancel());
    assert_eq!(value(&mut rt, "line"), "ab");
    assert_eq!(rt.state().changes.len(), 1);
    assert!(node(&mut rt, "line").get("preedit").is_none());
    assert!(!rt.ime_cancel(), "nothing left to cancel");
    // An empty composition ends it too.
    rt.ime_preedit("y", None);
    rt.ime_preedit("", None);
    assert!(node(&mut rt, "line").get("preedit").is_none());
}

#[test]
fn a_composition_replaces_the_selection() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello world");
    chord(&mut rt, "ArrowLeft", ALT_SHIFT);
    assert_eq!(selection(&mut rt, "line"), (6, 11));
    rt.ime_preedit("th", Some(2..2));
    // The text is still whole while the composition is in its place.
    assert_eq!(value(&mut rt, "line"), "hello world");
    rt.ime_commit("there");
    assert_eq!(value(&mut rt, "line"), "hello there");
    assert_eq!(caret(&mut rt, "line"), 11);
    // Cancelled, the selection is what it was.
    chord(&mut rt, "ArrowLeft", ALT_SHIFT);
    rt.ime_preedit("zz", None);
    rt.ime_cancel();
    assert_eq!(value(&mut rt, "line"), "hello there");
    assert_eq!(selection(&mut rt, "line"), (6, 11));
}

#[test]
fn keys_are_not_shortcuts_while_composing() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "go");
    rt.ime_preedit("a", None);
    assert!(rt.key_down(&KeyEvent::new("Enter")), "taken, not passed on");
    assert_eq!(rt.state().submits, 0);
    key(&mut rt, "Backspace");
    key(&mut rt, "ArrowLeft");
    chord(&mut rt, "a", CMD);
    assert_eq!(value(&mut rt, "line"), "go");
    assert_eq!(selection(&mut rt, "line"), (2, 2));
    rt.ime_commit("a");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().submits, 1);
}

#[test]
fn a_composition_goes_when_the_focus_does() {
    let mut rt = rt();
    focus(&mut rt, "line");
    rt.ime_preedit("abc", None);
    focus(&mut rt, "other");
    assert!(node(&mut rt, "line").get("preedit").is_none());
    assert_eq!(value(&mut rt, "line"), "");
    assert!(rt.state().changes.is_empty());
}

#[test]
fn a_commit_in_an_area_with_a_newline_is_a_line() {
    let mut rt = rt();
    focus(&mut rt, "area");
    rt.ime_commit("one\ntwo");
    assert_eq!(value(&mut rt, "area"), "one\ntwo");
}

#[test]
fn the_input_method_is_told_where_the_caret_is() {
    let mut rt = rt();
    assert!(rt.ime_cursor_rect().is_none(), "nothing has the focus");
    focus(&mut rt, "line");
    let r = rt.rect_of("line").unwrap();
    let c = caret_rect(&mut rt);
    assert!(c.x >= r.x && c.x <= r.x + 20.0 && c.y >= r.y && c.bottom() <= r.bottom());
    typed(&mut rt, "MMMM");
    let moved = caret_rect(&mut rt);
    assert!(moved.x > c.x + 20.0);
    assert_eq!(moved.y, c.y);
    // While composing, it is at the end of what is composed.
    rt.ime_preedit("MM", Some(2..2));
    let composing = caret_rect(&mut rt);
    assert!(composing.x > moved.x + 10.0);
    focus(&mut rt, "reset");
    assert!(rt.ime_cursor_rect().is_none());
}

// ---- The app owns the text ----

#[test]
fn the_app_can_change_what_was_typed_and_the_caret_stays_where_it_was_expected() {
    let mut rt = rt_with(|f| f.upper = true);
    focus(&mut rt, "line");
    typed(&mut rt, "abc");
    assert_eq!(value(&mut rt, "line"), "ABC");
    assert_eq!(caret(&mut rt, "line"), 3);
    key(&mut rt, "ArrowLeft");
    key(&mut rt, "ArrowLeft");
    typed(&mut rt, "x");
    assert_eq!(value(&mut rt, "line"), "AXBC");
    assert_eq!(caret(&mut rt, "line"), 2);
    typed(&mut rt, "yz");
    assert_eq!(value(&mut rt, "line"), "AXYZBC");
    assert_eq!(caret(&mut rt, "line"), 4);
}

#[test]
fn a_value_the_app_sets_replaces_the_text_and_keeps_the_caret_in_it() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello world");
    assert_eq!(caret(&mut rt, "line"), 11);
    let changes = rt.state().changes.len();
    assert!(rt.press_key("reset"));
    assert_eq!(value(&mut rt, "line"), "reset");
    assert_eq!(
        rt.state().changes.len(),
        changes,
        "no on_change for the app's own text"
    );
    assert!(caret(&mut rt, "line") <= 5);
    // Typing goes on from the caret.
    typed(&mut rt, "!");
    assert!(rt.state().line.contains('!'));
    assert!(rt.state().line.starts_with("rese") || rt.state().line.starts_with("reset"));
}

#[test]
fn undo_after_the_app_sets_a_value_does_not_bring_back_what_it_replaced() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello world");
    tick(&mut rt, 2.0);
    rt.press_key("reset");
    chord(&mut rt, "z", CMD);
    assert_ne!(value(&mut rt, "line"), "hello world");
}

// ---- What is drawn ----

#[test]
fn the_placeholder_shows_until_there_is_text() {
    let mut rt = rt_with(|f| f.placeholder = Some("Your name"));
    let n = node(&mut rt, "line");
    assert_eq!(n["placeholder"], "Your name");
    assert_eq!(n["value"], "");
    let muted = rt.theme().colors.text_muted;
    let shown = |rt: &mut Runtime<Form>| {
        rt.frame()
            .cmds
            .iter()
            .any(|c| matches!(c, Cmd::Text { colors, .. } if colors.first() == Some(&muted)))
    };
    assert!(shown(&mut rt));
    focus(&mut rt, "line");
    assert!(shown(&mut rt), "and while it has the focus");
    typed(&mut rt, "Ada");
    assert!(!shown(&mut rt));
    chord(&mut rt, "a", CMD);
    key(&mut rt, "Backspace");
    assert!(shown(&mut rt), "and again when it is empty");
}

#[test]
fn the_selection_is_highlighted_while_the_field_has_the_focus() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello");
    assert_eq!(highlights(&mut rt), 0);
    chord(&mut rt, "a", CMD);
    assert_eq!(highlights(&mut rt), 1);
    focus(&mut rt, "other");
    assert_eq!(highlights(&mut rt), 0);
    // One piece for each line of an area.
    focus(&mut rt, "area");
    typed(&mut rt, "one");
    key(&mut rt, "Enter");
    typed(&mut rt, "two");
    key(&mut rt, "Enter");
    typed(&mut rt, "three");
    chord(&mut rt, "a", CMD);
    assert_eq!(highlights(&mut rt), 3);
}

#[test]
fn the_field_with_the_focus_has_a_ring_and_the_others_do_not() {
    let mut rt = rt();
    let ring = rt.theme().colors.focus_ring;
    let rings = |rt: &mut Runtime<Form>| {
        rt.frame()
            .cmds
            .iter()
            .filter(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == ring))
            .count()
    };
    assert_eq!(rings(&mut rt), 0);
    let r = rt.rect_of("line").unwrap();
    rt.press_at(r.x + 20.0, r.y + 10.0);
    assert_eq!(rings(&mut rt), 1, "a click shows it too");
    focus(&mut rt, "other");
    assert_eq!(rings(&mut rt), 1);
    focus(&mut rt, "reset");
    assert_eq!(rings(&mut rt), 0);
}

#[test]
fn a_composition_is_drawn_underlined() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "ab");
    let rects = |rt: &mut Runtime<Form>| {
        rt.frame()
            .cmds
            .iter()
            .filter(|c| matches!(c, Cmd::Rect { rect, .. } if rect.h == 1.0))
            .count()
    };
    assert_eq!(rects(&mut rt), 0);
    rt.ime_preedit("tie", Some(0..3));
    assert_eq!(rects(&mut rt), 1);
    rt.ime_commit("tie");
    assert_eq!(rects(&mut rt), 0);
}

#[test]
fn the_tree_says_what_a_field_holds() {
    let mut rt = rt_with(|f| {
        f.placeholder = Some("Name");
        f.line = "tiếng Việt".into();
    });
    focus(&mut rt, "line");
    chord(&mut rt, "ArrowLeft", SHIFT);
    chord(&mut rt, "ArrowLeft", SHIFT);
    let n = node(&mut rt, "line");
    assert_eq!(n["role"], "textbox");
    assert_eq!(n["value"], "tiếng Việt");
    assert_eq!(n["placeholder"], "Name");
    assert_eq!(n["selection"], serde_json::json!([8, 10]));
    assert_eq!(n["multiline"], false);
    assert_eq!(n["read_only"], false);
    assert_eq!(n["focused"], true);
    assert!(
        n.get("children").is_none(),
        "the parts are not elements to read"
    );
    let a = node(&mut rt, "area");
    assert_eq!(a["multiline"], true);
    assert_eq!(a["role"], "textbox");
}

// ---- Time ----

#[test]
fn a_focused_field_blinks_its_caret_and_nothing_else_moves() {
    let mut rt = rt();
    rt.frame();
    assert!(!rt.is_animating(), "no focus, nothing moves");
    focus(&mut rt, "line");
    rt.frame();
    tick(&mut rt, 0.0);
    assert!(rt.is_animating(), "the blink");
    assert!(!rt.is_moving());
    assert_eq!(carets(rt.frame()), 1);
    tick(&mut rt, 0.6);
    assert_eq!(carets(rt.frame()), 0, "the dark half of the blink");
    tick(&mut rt, 0.5);
    assert_eq!(carets(rt.frame()), 1);
    // Typing calls it up and keeps it solid.
    tick(&mut rt, 0.6);
    typed(&mut rt, "a");
    assert_eq!(carets(rt.frame()), 1);
    tick(&mut rt, 0.3);
    key(&mut rt, "b");
    tick(&mut rt, 0.3);
    assert_eq!(carets(rt.frame()), 1);
    // Unfocused: no caret, nothing moves.
    focus(&mut rt, "reset");
    tick(&mut rt, 0.1);
    assert_eq!(carets(rt.frame()), 0);
    assert!(!rt.is_animating());
}

#[test]
fn a_selection_has_no_blinking_caret() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "abc");
    chord(&mut rt, "a", CMD);
    tick(&mut rt, 0.0);
    assert_eq!(carets(rt.frame()), 0);
    assert!(!rt.is_animating());
}

#[test]
fn reduced_motion_keeps_the_caret_solid() {
    let mut rt = rt();
    focus(&mut rt, "line");
    tick(&mut rt, 0.6);
    rt.set_reduced_motion(true);
    tick(&mut rt, 0.0);
    assert_eq!(carets(rt.frame()), 1);
    tick(&mut rt, 0.6);
    assert_eq!(carets(rt.frame()), 1);
    assert!(!rt.is_animating());
}

#[test]
fn a_blink_is_a_new_list_and_no_layout_or_shaping() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello");
    tick(&mut rt, 0.1);
    let before = rt.stats();
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..200 {
        rt.advance(0.05);
        seen.insert(carets(rt.frame()));
    }
    let after = rt.stats();
    assert_eq!(seen.len(), 2, "it was shown and hidden");
    assert_eq!(after.layouts_run, before.layouts_run);
    assert_eq!(after.texts_shaped, before.texts_shaped);
    assert_eq!(after.views_run, before.views_run);
    assert!(after.lists_built > before.lists_built);
    assert!(
        rt.blink_delay()
            .is_some_and(|d| d > 0.0 && d <= 0.53 + 1e-3)
    );
}

/// A focused field with no text, with and without a placeholder, over `seconds`: how many times
/// the caret went on or off, and what the runtime did for it.
fn blink_of_an_empty_field(placeholder: Option<&'static str>) {
    let mut rt = rt_with(|f| f.placeholder = placeholder);
    focus(&mut rt, "line");
    tick(&mut rt, 0.1);
    assert_eq!(value(&mut rt, "line"), "");
    let before = rt.stats();
    let mut last = carets(rt.frame());
    let mut flips = 0u64;
    for _ in 0..400 {
        rt.advance(0.05);
        let now = carets(rt.frame());
        flips += u64::from(now != last);
        last = now;
    }
    let after = rt.stats();
    // 20 s of the clock at a half period of 0.53 s.
    assert!((35..=40).contains(&flips), "{flips} changes of the caret");
    assert_eq!(after.layouts_run, before.layouts_run, "no layout");
    assert_eq!(after.texts_shaped, before.texts_shaped, "nothing shaped");
    assert_eq!(after.views_run, before.views_run, "the view did not run");
    // A new list for each change of the caret, and for nothing else.
    assert_eq!(after.lists_built - before.lists_built, flips);
    assert!(rt.is_animating() && !rt.is_moving());
    assert!(
        rt.blink_delay()
            .is_some_and(|d| d > 0.0 && d <= 0.53 + 1e-3)
    );
}

#[test]
fn a_focused_empty_field_draws_only_when_the_caret_blinks() {
    blink_of_an_empty_field(None);
}

#[test]
fn a_focused_empty_field_with_a_placeholder_draws_only_when_the_caret_blinks() {
    blink_of_an_empty_field(Some("Name"));
}

#[test]
fn a_field_that_sets_things_moving_has_no_blink_delay() {
    let mut rt = rt();
    focus(&mut rt, "line");
    rt.frame();
    assert!(rt.blink_delay().is_some());
    typed(&mut rt, "x");
    assert!(rt.blink_delay().is_none(), "the view has to run first");
    rt.frame();
    assert!(rt.blink_delay().is_some());
}

#[test]
fn disabled_and_ancestor_disabled_fields_block_edit_commands_and_ime() {
    use weft_core::EditCommand;

    #[derive(Default)]
    struct LockForm {
        direct: String,
        nested: String,
        direct_disabled: bool,
        ancestor_disabled: bool,
        changes: usize,
    }

    fn lock_view(s: &LockForm, _: &Cx) -> El<LockForm> {
        col()
            .pad(12.0)
            .gap(8.0)
            .child(
                text_field("direct")
                    .w(200.0)
                    .disabled(s.direct_disabled)
                    .focus_when_disabled()
                    .value(&s.direct)
                    .on_change(|s: &mut LockForm, _, v| {
                        s.direct = v.to_string();
                        s.changes += 1;
                    }),
            )
            .child(col().disabled(s.ancestor_disabled).child(
                text_field("nested").w(200.0).value(&s.nested).on_change(
                    |s: &mut LockForm, _, v| {
                        s.nested = v.to_string();
                        s.changes += 1;
                    },
                ),
            ))
    }

    let mut rt = Runtime::new(LockForm::default(), lock_view, (320.0, 240.0), 1.0, false);
    rt.frame();

    // Seed undo history and selection on `direct`, then disable it while still focused via
    // `focus_when_disabled`.
    assert!(rt.focus("direct"));
    assert!(rt.type_text("hello"));
    rt.select_range("direct", 0, 5);
    let changes_before = rt.state().changes;
    rt.update(|s, _| s.direct_disabled = true);
    rt.frame();

    for cmd in [
        EditCommand::Cut,
        EditCommand::Paste,
        EditCommand::Undo,
        EditCommand::Redo,
        EditCommand::Copy,
        EditCommand::SelectAll,
    ] {
        assert!(
            !rt.can_edit(cmd),
            "disabled field must reject can_edit({cmd:?})"
        );
        assert!(!rt.edit(cmd), "disabled field must reject edit({cmd:?})");
    }
    assert!(!rt.select_all());
    rt.type_text("nope");
    rt.paste_text("nope");
    assert!(rt.ime_cursor_rect().is_none());
    assert!(!rt.ime_preedit("nope", None));
    assert!(
        rt.blink_delay().is_none(),
        "disabled field must stay 0 Hz idle"
    );
    assert_eq!(rt.state().direct, "hello");
    assert_eq!(rt.state().changes, changes_before);
    assert!(rt.clipboard().is_none());

    // Now test ancestor-disabled field: focus and seed history while enabled, then disable the
    // ancestor container. Focus is pruned, and mutating edit commands / IME / blink all refuse.
    rt.update(|s, _| s.direct_disabled = false);
    rt.frame();
    assert!(rt.focus("nested"));
    assert!(rt.type_text("world"));
    rt.select_range("nested", 0, 5);
    let changes_before = rt.state().changes;
    rt.update(|s, _| s.ancestor_disabled = true);
    rt.frame();
    assert!(rt.focused().is_none());

    for cmd in [
        EditCommand::Cut,
        EditCommand::Paste,
        EditCommand::Undo,
        EditCommand::Redo,
        EditCommand::Copy,
    ] {
        assert!(
            !rt.can_edit(cmd),
            "ancestor-disabled field must reject can_edit({cmd:?})"
        );
        assert!(
            !rt.edit(cmd),
            "ancestor-disabled field must reject edit({cmd:?})"
        );
    }
    assert!(!rt.select_all());
    rt.type_text("nope");
    rt.paste_text("nope");
    assert!(rt.ime_cursor_rect().is_none());
    assert!(!rt.ime_preedit("nope", None));
    assert!(rt.blink_delay().is_none());
    assert_eq!(rt.state().nested, "world");
    assert_eq!(rt.state().changes, changes_before);
}

/// A text area in one of the boxes one is put in.
struct Page {
    place: usize,
    text: String,
}

fn page(s: &Page, _: &Cx) -> El<Page> {
    let area = text_area("area")
        .pad(8.0)
        .max_rows(12)
        .value(&s.text)
        .on_change(|s: &mut Page, _, new| s.text = new.to_string());
    let label = text("Label");
    let whole = || col().w_full();
    match s.place {
        0 => whole().child(area.w_full()),
        1 => whole().child(area.w(240.0)),
        2 => whole().child(label).child(row().child(area.grow(1.0))),
        3 => row().w_full().child(col().w(60.0)).child(
            col()
                .grow(1.0)
                .child(row().child(area.grow(1.0)).child(label)),
        ),
        _ => whole().h_full().child(area.w_full().grow(1.0)),
    }
}

/// A key pressed in a paragraph has it laid out at the width it has, not at every width on the
/// way to it: a long one takes longest at no width at all.
#[test]
fn a_key_lays_the_text_out_once() {
    let mut seen = Vec::new();
    for place in 0..5 {
        let text = "some words (and marks), again ".repeat(40);
        let mut rt = Runtime::new(Page { place, text }, page, (420.0, 560.0), 1.0, false);
        assert!(rt.focus("area"));
        rt.frame();
        let before = rt.stats().texts_shaped;
        assert!(rt.type_text("x"));
        rt.frame();
        seen.push(rt.stats().texts_shaped - before);
    }
    assert_eq!(seen, [1; 5]);
}
