//! Input methods with no window: what the system's text input protocol asks of the focused
//! field and does to it, through the runtime's calls and through scripts that replay a recorded
//! session.
//!
//! No real input method runs here: that a person types Telex, Pinyin and Japanese in a window and
//! gets what they meant is checked by hand (see the issue's checklist).

use serde_json::Value;
use weft_core::script::{self, Options};
use weft_core::{Color, Cx, El, KeyEvent, Point, Runtime, col, el, text, text_area, text_field};

#[derive(Default)]
struct Form {
    line: String,
    area: String,
    /// What `on_change` of `line` ran with, in order.
    changes: Vec<String>,
    submits: u32,
    /// The Enter keys that reached the window and not a field.
    enters: u32,
    /// The line has been taken out of the view.
    gone: bool,
}

fn view(s: &Form, _: &Cx) -> El<Form> {
    let line = text_field("line")
        .w(240.0)
        .pad(8.0)
        .value(&s.line)
        .on_change(|s: &mut Form, _, new| {
            s.line = new.to_string();
            s.changes.push(new.to_string());
        })
        .on_submit(|s: &mut Form, _| s.submits += 1);
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .on_key_with(|s: &mut Form, _, ev| {
            let enter = ev.key == "Enter";
            s.enters += u32::from(enter);
            enter
        })
        .children((!s.gone).then_some(line))
        .child(
            text_area("area")
                .w(240.0)
                .pad(8.0)
                .value(&s.area)
                .on_change(|s: &mut Form, _, new| s.area = new.to_string()),
        )
        .child(
            text_field("locked")
                .w(240.0)
                .pad(8.0)
                .read_only(true)
                .value("fixed"),
        )
        .child(text(s.changes.len().to_string()).key("changes"))
        .child(text(s.submits.to_string()).key("submits"))
        .child(text(s.enters.to_string()).key("enters"))
        .child(el().key("reset").size(60.0, 24.0).focusable())
}

fn rt() -> Runtime<Form> {
    Runtime::new(Form::default(), view, (320.0, 400.0), 1.0, false)
}

fn focus(rt: &mut Runtime<Form>, key: &str) {
    assert!(rt.focus(key), "{key} takes the focus");
    rt.frame();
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

fn preedit(rt: &mut Runtime<Form>, key: &str) -> Option<String> {
    node(rt, key)["preedit"].as_str().map(str::to_string)
}

fn caret(rt: &mut Runtime<Form>, key: &str) -> u64 {
    node(rt, key)["caret"].as_u64().unwrap()
}

/// Runs a script of the folder `tests/ime` against a fresh form and says what it left.
fn session(name: &str, source: &str) -> Runtime<Form> {
    let mut rt = rt();
    let opts = Options {
        name: format!("tests/ime/{name}.weft"),
        snapshots: std::path::PathBuf::from("tests/snapshots"),
        update: false,
        pictures: false,
        goldens_need_bundled_font: false,
        film: None,
    };
    if let Err(e) = script::run(&mut rt, source, &opts) {
        panic!("{e}");
    }
    rt
}

// ---- Sessions ----

#[test]
fn telex_types_tieesng_vieejt_exactly() {
    let mut rt = session("telex", include_str!("ime/telex.weft"));
    assert_eq!(value(&mut rt, "line"), "tiếng Việt");
    assert_eq!(caret(&mut rt, "line"), 10);
    // One on_change for each commit, and none for the marks.
    assert_eq!(
        rt.state().changes,
        [
            "tiếng ",
            "tiếng V",
            "tiếng Vi",
            "tiếng Vie",
            "tiếng Viê",
            "tiếng Việ",
            "tiếng Việt",
        ]
    );
}

#[test]
fn pinyin_commits_the_candidate_the_space_picks() {
    let mut rt = session("pinyin", include_str!("ime/pinyin.weft"));
    assert_eq!(value(&mut rt, "line"), "你好谢谢。");
    assert_eq!(rt.state().changes, ["你好", "你好谢谢", "你好谢谢。"]);
}

#[test]
fn japanese_enter_confirms_and_does_not_submit() {
    let mut rt = session("japanese", include_str!("ime/japanese.weft"));
    assert_eq!(value(&mut rt, "line"), "日本語");
    assert_eq!(rt.state().changes, ["日本語"]);
    assert_eq!(rt.state().submits, 1, "only the Enter after the commit");
}

#[test]
fn a_session_that_asks_for_what_is_not_there_names_its_line() {
    let mut rt = rt();
    let opts = Options::new("s.weft", "tests/snapshots");
    let err = script::run(&mut rt, "ime-unmark\n", &opts).unwrap_err();
    assert!(err.to_string().contains("s.weft:1"), "{err}");
    focus(&mut rt, "line");
    let err = script::run(&mut rt, "ime-unmark\n", &opts).unwrap_err();
    assert!(err.to_string().contains("nothing is marked"), "{err}");
    let err = script::run(&mut rt, "ime-marked \"abc 3 0\n", &opts).unwrap_err();
    assert!(err.to_string().contains("closing quote"), "{err}");
    let err = script::run(&mut rt, "ime-marked abc x 0\n", &opts).unwrap_err();
    assert!(err.to_string().contains("whole number"), "{err}");
    // The words are the text; a place needs both its numbers.
    let err = script::run(&mut rt, "ime-insert abc 4\n", &opts).unwrap_err();
    assert!(err.to_string().contains("length"), "{err}");
}

// ---- Replacing letters that are already in the text ----

fn typed(rt: &mut Runtime<Form>, text: &str) {
    assert!(rt.type_text(text));
}

#[test]
fn a_replacement_range_edits_letters_that_were_committed() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "Viet");
    let before = rt.state().changes.len();
    // The input method rewrites the e, which is the third unit of the text.
    assert!(rt.ime_insert("ê", Some(2..3)));
    assert_eq!(value(&mut rt, "line"), "Viêt");
    assert_eq!(rt.state().changes.len(), before + 1, "one change");
    assert_eq!(caret(&mut rt, "line"), 3, "after what it put in");
    // Typing goes on after it.
    typed(&mut rt, "!");
    assert_eq!(value(&mut rt, "line"), "Viê!t");
    assert_eq!(rt.state().changes.last().unwrap(), "Viê!t");
}

#[test]
fn marked_text_over_committed_letters_is_one_change_when_it_is_kept() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello Viet");
    let before = rt.state().changes.len();
    // The input method takes "Viet" back to mark it again as it works out the tone.
    assert!(rt.ime_marked("Viet", 4..4, Some(6..10)));
    assert_eq!(rt.ime_marked_range(), Some(6..10));
    assert_eq!(preedit(&mut rt, "line").as_deref(), Some("Viet"));
    assert!(rt.ime_marked("Việt", 4..4, Some(6..10)));
    assert_eq!(preedit(&mut rt, "line").as_deref(), Some("Việt"));
    // The text is the field's own until it is kept.
    assert_eq!(value(&mut rt, "line"), "hello Viet");
    assert_eq!(rt.state().changes.len(), before, "no change for a mark");
    assert_eq!(rt.ime_text(0..99).unwrap().0, "hello Việt");
    // Kept, it replaces what it stood for.
    assert!(rt.ime_insert("Việt", None));
    assert_eq!(value(&mut rt, "line"), "hello Việt");
    assert_eq!(rt.state().changes.len(), before + 1);
    assert_eq!(rt.ime_marked_range(), None);
    // One step of undo takes the rewrite back.
    rt.key_down(&KeyEvent::new("z").cmd());
    assert_eq!(value(&mut rt, "line"), "hello Viet");
}

#[test]
fn a_clear_field_shows_its_composition_without_revealing_the_surrounding_text() {
    let mut rt = Runtime::new(
        (),
        |_, cx| {
            col()
                .child(
                    text_field("clear")
                        .w(240.0)
                        .value("a--b")
                        .color(Color::TRANSPARENT)
                        .caret_color(Color::TRANSPARENT),
                )
                .child(
                    text(
                        cx.composing("clear")
                            .map_or_else(String::new, |c| format!("{}:{:?}", c.text, c.over)),
                    )
                    .key("composing"),
                )
        },
        (320.0, 100.0),
        1.0,
        false,
    );
    assert!(rt.focus("clear"));
    assert!(rt.ime_marked("に", 1..1, Some(1..3)));
    let strong = rt.theme().colors.text_strong;
    assert!(rt.frame().cmds.iter().any(|cmd| {
        matches!(cmd, weft_gfx::Cmd::Text { colors, .. }
            if colors.as_ref() == [Color::TRANSPARENT, strong, Color::TRANSPARENT])
    }));
    assert_eq!(rt.ime_text(0..99).unwrap().0, "aにb");
    assert!(rt.tree().to_string().contains("に:1..3"));
    assert!(rt.ime_cancel());
    assert!(!rt.tree().to_string().contains("に:1..3"));
}

#[test]
fn marked_text_that_is_given_up_leaves_the_letters_it_stood_for() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "Viet");
    assert!(rt.ime_marked("Việt", 4..4, Some(0..4)));
    assert!(rt.ime_marked("", 0..0, None), "empty marks nothing");
    assert_eq!(value(&mut rt, "line"), "Viet");
    assert_eq!(rt.ime_marked_range(), None);
    assert!(rt.ime_marked("Việt", 4..4, Some(0..4)));
    assert!(rt.ime_cancel());
    assert_eq!(value(&mut rt, "line"), "Viet");
}

#[test]
fn a_mark_replaces_the_selection_and_unmarking_keeps_what_was_marked() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "one two");
    rt.key_down(&KeyEvent::new("ArrowLeft").alt().shift());
    assert_eq!(rt.ime_selected_range(), Some(4..7));
    assert!(rt.ime_marked("ba", 2..2, None));
    assert_eq!(rt.ime_marked_range(), Some(4..6));
    assert_eq!(
        rt.ime_selected_range(),
        Some(6..6),
        "its caret, in the document"
    );
    let before = rt.state().changes.len();
    assert!(rt.ime_unmark());
    assert_eq!(value(&mut rt, "line"), "one ba");
    assert_eq!(rt.state().changes.len(), before + 1);
    assert!(!rt.ime_unmark(), "nothing is marked now");
    assert_eq!(rt.ime_selected_range(), Some(6..6));
}

#[test]
fn what_the_input_method_marks_inside_its_text_is_where_the_selection_is() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "ab");
    // A conversion with its first part chosen: units 0 to 2 of the three it marks.
    assert!(rt.ime_marked("日本語", 0..2, None));
    assert_eq!(rt.ime_marked_range(), Some(2..5));
    assert_eq!(rt.ime_selected_range(), Some(2..4));
    assert_eq!(node(&mut rt, "line")["preedit"], "日本語");
}

// ---- UTF-16 ----

/// a, a face from outside the first plane, e with a combining acute, b.
const MIXED: &str = "a\u{1F600}e\u{301}b";

#[test]
fn places_are_utf16_units_over_a_face_and_a_combining_mark() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, MIXED);
    // 1 + 2 + 1 + 1 + 1 units, the caret at the end.
    assert_eq!(rt.ime_selected_range(), Some(6..6));
    assert_eq!(caret(&mut rt, "line"), 4, "four graphemes");
    // The face is two units.
    assert_eq!(rt.ime_text(1..3), Some(("\u{1F600}".to_string(), 1..3)));
    // Half of it is the whole of it, never half.
    assert_eq!(rt.ime_text(2..3), Some(("\u{1F600}".to_string(), 1..3)));
    assert_eq!(rt.ime_text(1..2), Some(("\u{1F600}".to_string(), 1..3)));
    // The letter and its mark are two units, and the mark alone can be named.
    assert_eq!(rt.ime_text(3..5), Some(("e\u{301}".to_string(), 3..5)));
    assert_eq!(rt.ime_text(4..5), Some(("\u{301}".to_string(), 4..5)));
    // Cut to the text.
    assert_eq!(rt.ime_text(5..50), Some(("b".to_string(), 5..6)));
    assert_eq!(rt.ime_text(50..60), Some((String::new(), 6..6)));
}

#[test]
fn a_replacement_over_a_face_or_a_mark_never_cuts_one_in_half() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, MIXED);
    // The letter with its mark becomes one precomposed letter.
    assert!(rt.ime_insert("\u{E9}", Some(3..5)));
    assert_eq!(value(&mut rt, "line"), "a\u{1F600}\u{E9}b");
    // A range that begins between the halves of the face replaces the whole face.
    assert!(rt.ime_insert("x", Some(2..3)));
    assert_eq!(value(&mut rt, "line"), "ax\u{E9}b");
    // The mark alone is replaced by another, leaving its letter.
    let mut rt = rt_with_text("e\u{301}");
    assert!(rt.ime_insert("\u{302}", Some(1..2)));
    assert_eq!(value(&mut rt, "line"), "e\u{302}");
}

fn rt_with_text(text: &str) -> Runtime<Form> {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, text);
    rt
}

#[test]
fn marked_text_is_counted_in_units_too() {
    let mut rt = rt_with_text("a\u{1F600}");
    assert!(rt.ime_marked("\u{1F600}b", 2..3, None));
    // The document is a, face, face, b: the marked part is units 1 to 5 with the caret between
    // the face and the b (the place 2 units into its text).
    assert_eq!(rt.ime_marked_range(), Some(3..6));
    assert_eq!(rt.ime_selected_range(), Some(5..6));
    // A caret that is named in the middle of the face is moved to the edge of it.
    assert!(rt.ime_marked("\u{1F600}b", 1..1, None));
    assert_eq!(rt.ime_selected_range(), Some(3..3));
}

// ---- Commands ----

#[test]
fn commands_do_what_their_keys_do() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "hello world");
    assert!(rt.ime_command("deleteBackward:"));
    assert_eq!(value(&mut rt, "line"), "hello worl");
    assert!(rt.ime_command("moveLeft:"));
    assert!(rt.ime_command("deleteForward:"));
    assert_eq!(value(&mut rt, "line"), "hello wor");
    assert!(rt.ime_command("deleteWordBackward:"));
    assert_eq!(value(&mut rt, "line"), "hello ");
    assert!(rt.ime_command("moveToBeginningOfLine:"));
    assert_eq!(caret(&mut rt, "line"), 0);
    assert!(rt.ime_command("moveWordRightAndModifySelection:"));
    assert_eq!(
        node(&mut rt, "line")["selection"],
        serde_json::json!([0, 5])
    );
    // Enter in a field is its submit.
    assert!(rt.ime_command("insertNewline:"));
    assert_eq!(rt.state().submits, 1);
    // Not known: the window passes on the key that was pressed.
    assert!(!rt.ime_command("noop:"));
    assert!(!rt.ime_command("makeBaseWritingDirectionRightToLeft:"));
}

#[test]
fn a_newline_command_in_an_area_makes_a_line() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "one");
    assert!(rt.ime_command("insertNewline:"));
    typed(&mut rt, "two");
    assert_eq!(value(&mut rt, "area"), "one\ntwo");
}

#[test]
fn a_command_while_composing_changes_nothing() {
    let mut rt = rt_with_text("go");
    assert!(rt.ime_marked("に", 1..1, None));
    assert!(rt.ime_command("insertNewline:"));
    assert!(rt.ime_command("deleteBackward:"));
    assert!(rt.ime_command("moveLeft:"));
    assert_eq!(
        rt.state().submits,
        0,
        "Enter while composing does not submit"
    );
    assert_eq!(value(&mut rt, "line"), "go");
    assert_eq!(preedit(&mut rt, "line").as_deref(), Some("に"));
    assert_eq!(rt.ime_selected_range(), Some(3..3));
}

#[test]
fn a_command_with_no_field_is_the_windows() {
    let mut rt = rt();
    assert!(!rt.ime_command("deleteBackward:"));
    focus(&mut rt, "reset");
    assert!(!rt.ime_command("insertNewline:"));
}

// ---- Where ----

#[test]
fn the_input_method_is_told_where_a_range_is() {
    let mut rt = rt_with_text("MMMM tion");
    let field = rt.rect_of("line").unwrap();
    let all = rt.ime_rect(0..9).unwrap();
    let first = rt.ime_rect(0..1).unwrap();
    let last = rt.ime_rect(8..9).unwrap();
    for r in [all, first, last] {
        assert!(r.x >= field.x && r.right() <= field.right() && r.y >= field.y);
        assert!(r.h > 4.0 && r.h <= field.h);
    }
    // The first letter starts where the text does, the last ends where it ends.
    assert!((first.x - all.x).abs() < 0.5);
    assert!(last.x > first.x + 20.0);
    assert!((last.right() - all.right()).abs() < 0.5);
    // A caret is as wide as the line allows, a range as wide as its letters.
    assert!(rt.ime_rect(2..2).unwrap().w <= 2.0);
    assert!(rt.ime_rect(0..4).unwrap().w > 20.0);
    // The caret is where it was told before.
    let caret = rt.ime_rect(9..9).unwrap();
    let told = rt.ime_cursor_rect().unwrap();
    assert!((caret.x - told.x).abs() < 0.5 && (caret.y - told.y).abs() < 0.5);
}

#[test]
fn a_range_in_an_area_is_the_box_of_its_part_on_its_first_line() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "one\ntwo three");
    let line1 = rt.ime_rect(0..3).unwrap();
    let line2 = rt.ime_rect(4..7).unwrap();
    assert!(line2.y > line1.y + 5.0);
    // A range of both lines is the box of the first.
    let both = rt.ime_rect(0..13).unwrap();
    assert!((both.y - line1.y).abs() < 0.5);
    assert!(both.w >= line1.w - 0.5);
}

#[test]
fn a_point_is_the_index_of_the_character_nearest_it() {
    let mut rt = rt_with_text("ab\u{1F600}cd");
    // Units: a 0, b 1, face 2..4, c 4, d 5, end 6.
    let r = |rt: &mut Runtime<Form>, a: usize| rt.ime_rect(a..a).unwrap();
    let at = |rt: &mut Runtime<Form>, a: usize| {
        let c = r(rt, a);
        rt.ime_index_at(Point::new(c.x + 0.25, c.y + c.h / 2.0))
    };
    assert_eq!(at(&mut rt, 0), Some(0));
    assert_eq!(at(&mut rt, 1), Some(1));
    assert_eq!(at(&mut rt, 2), Some(2));
    assert_eq!(at(&mut rt, 4), Some(4), "after the whole face");
    assert_eq!(at(&mut rt, 6), Some(6));
    // Far to the right and below: the end.
    assert_eq!(rt.ime_index_at(Point::new(5000.0, 5000.0)), Some(6));
}

// ---- Where it is not wanted ----

#[test]
fn nothing_is_asked_of_a_field_that_cannot_be_changed_or_is_not_in_focus() {
    let mut rt = rt();
    assert_eq!(rt.ime_selected_range(), None);
    assert_eq!(rt.ime_marked_range(), None);
    assert_eq!(rt.ime_text(0..1), None);
    assert!(rt.ime_rect(0..0).is_none());
    assert!(!rt.ime_marked("a", 1..1, None));
    assert!(!rt.ime_insert("a", None));
    assert!(!rt.ime_unmark());
    focus(&mut rt, "locked");
    assert_eq!(rt.ime_selected_range(), None);
    assert!(!rt.ime_insert("a", None));
    assert_eq!(value(&mut rt, "locked"), "fixed");
}

#[test]
fn a_composition_goes_when_the_focus_does_and_is_not_a_change() {
    let mut rt = rt_with_text("ab");
    let before = rt.state().changes.len();
    assert!(rt.ime_marked("xyz", 3..3, Some(0..2)));
    focus(&mut rt, "area");
    assert_eq!(preedit(&mut rt, "line"), None);
    assert_eq!(value(&mut rt, "line"), "ab");
    assert_eq!(rt.state().changes.len(), before);
}

// ---- Cases from the field ----

#[test]
fn chinese_punctuation_with_no_candidate_window_is_full_width_text() {
    let mut rt = session(
        "chinese-punctuation",
        include_str!("ime/chinese-punctuation.weft"),
    );
    assert_eq!(value(&mut rt, "line"), "你好，。？！");
    assert_eq!(
        rt.state().changes,
        [
            "你好",
            "你好，",
            "你好，。",
            "你好，。？",
            "你好，。？“",
            "你好，。？“”",
            "你好，。？！"
        ]
    );
}

#[test]
fn an_input_source_change_keeps_the_conversion_that_was_on_screen() {
    let mut rt = session(
        "input-source-change",
        include_str!("ime/input-source-change.weft"),
    );
    assert_eq!(value(&mut rt, "line"), "今日は日本ok");
    assert_eq!(rt.state().changes.first().unwrap(), "今日は");
    assert_eq!(
        rt.state().changes[1],
        "今日は日本",
        "one change for the conversion"
    );
}

#[test]
fn return_reaches_the_app_when_the_focused_field_is_removed_during_a_composition() {
    let mut rt = rt();
    let opts = Options::new("field-removed", "tests/snapshots");
    script::run(
        &mut rt,
        "size 320 200\nfocus line\nime-preedit にほん\nexpect line preedit = にほん\n",
        &opts,
    )
    .unwrap();
    // The app takes the field away while the input method composes in it: a reply arrives, a
    // timer runs out. It is not a key of the person's.
    rt.proxy().send(|s: &mut Form, _| s.gone = true);
    script::run(
        &mut rt,
        "expect-missing line\n\
         expect enters text = 0\n\
         key Enter\n\
         expect enters text = 1\n\
         expect submits text = 0\n",
        &opts,
    )
    .unwrap();
    assert_eq!(rt.ime_marked_range(), None, "nothing is marked in no field");
    assert!(
        !rt.ime_marked("に", 1..1, None),
        "the input method is told there is no field to compose in"
    );
    // A field of the same key that comes back starts clean.
    rt.proxy().send(|s: &mut Form, _| s.gone = false);
    rt.frame();
    focus(&mut rt, "line");
    assert_eq!(preedit(&mut rt, "line"), None);
    assert_eq!(value(&mut rt, "line"), "");
}

#[test]
fn shift_space_that_types_a_zero_width_joiner_types_it_and_no_space() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "\u{645}\u{6CC}");
    // A layout whose Shift+Space is the joiner: the host sends the character it made.
    assert!(rt.key_down(&KeyEvent::new("\u{200D}").shift()));
    assert_eq!(value(&mut rt, "line"), "\u{645}\u{6CC}\u{200D}");
    assert_eq!(
        caret(&mut rt, "line"),
        2,
        "the joiner is one grapheme with the letter before it"
    );
    typed(&mut rt, "\u{646}");
    assert_eq!(value(&mut rt, "line"), "\u{645}\u{6CC}\u{200D}\u{646}");
    // Backspace takes the letter and then the joiner with its letter: no stray space is left.
    rt.key_down(&KeyEvent::new("Backspace"));
    rt.key_down(&KeyEvent::new("Backspace"));
    assert_eq!(value(&mut rt, "line"), "\u{645}");
    assert!(!value(&mut rt, "line").contains(' '));
    // The same joiner pressed with Shift and Space as a named key is a space: not what that
    // layout means, and the host does not send it (the window library's space bar names that character).
    rt.key_down(&KeyEvent::new("Space").shift());
    assert_eq!(value(&mut rt, "line"), "\u{645} ");
}

#[test]
fn a_shortcut_chord_with_a_letter_of_another_script_types_nothing() {
    let mut rt = rt();
    focus(&mut rt, "line");
    typed(&mut rt, "до");
    for chord in [
        KeyEvent::new("я").cmd(),
        KeyEvent::new("я").ctrl(),
        KeyEvent::new("я").cmd().shift(),
        KeyEvent::new("ж").cmd(),
        KeyEvent::new("ж").alt().cmd(),
    ] {
        rt.key_down(&chord);
        assert_eq!(value(&mut rt, "line"), "до", "{chord:?}");
    }
    // What the host sends for Ctrl+Я on a Russian layout is the key of the same place on a
    // Latin one, and that is the chord: undo.
    assert!(rt.key_down(&KeyEvent::new("z").cmd()));
    assert_eq!(value(&mut rt, "line"), "");
}
