//! Spelling with no window: a word list stands for the system's checker, and the runtime's clock
//! stands for the pause in typing, so nothing here waits for real time or reads a dictionary.
//!
//! That the system's checker marks the words a person would call wrong, in a real window, is
//! checked by hand (see the issue's checklist).

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use weft_core::script::{self, Options};
use weft_core::{Color, Cx, El, KeyEvent, Mods, Runtime, SPELL_PAUSE, Speller, WordList};
use weft_core::{col, text_area, text_field};
use weft_gfx::{Cmd, Paint};
use weft_platform::Scene;

#[derive(Default)]
struct Form {
    area: String,
    line: String,
    vi: String,
    locked: String,
    /// What `on_change` of `area` ran with.
    changes: Vec<String>,
    /// The place the button `fix` puts "the" in.
    fix: Range<usize>,
    /// The button `prepend` puts "so " before the area's text.
    prepended: bool,
    checked_line: bool,
}

fn view(s: &Form, _: &Cx) -> El<Form> {
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .child(
            text_area("area")
                .w(300.0)
                .pad(8.0)
                .value(&s.area)
                .on_change(|s: &mut Form, _, new| {
                    s.area = new.to_string();
                    s.changes.push(new.to_string());
                }),
        )
        .child(
            text_field("line")
                .w(300.0)
                .pad(8.0)
                .spellcheck(s.checked_line)
                .value(&s.line)
                .on_change(|s: &mut Form, _, new| s.line = new.to_string()),
        )
        .child(text_field("plain").w(300.0).pad(8.0).value("teh teh teh"))
        .child(
            text_area("vi")
                .w(300.0)
                .pad(8.0)
                .spell_lang("vi")
                .value(&s.vi)
                .on_change(|s: &mut Form, _, new| s.vi = new.to_string()),
        )
        .child(
            text_area("locked")
                .w(300.0)
                .pad(8.0)
                .read_only(true)
                .value(&s.locked),
        )
        .child(
            col()
                .key("fix")
                .size(60.0, 24.0)
                .on_press_with(|s: &mut Form, a| {
                    a.replace_word("area", s.fix.clone(), "the");
                }),
        )
        .child(
            col()
                .key("toggle-line")
                .size(60.0, 24.0)
                .on_press(|s: &mut Form| s.checked_line = !s.checked_line),
        )
        .child(
            col()
                .key("prepend")
                .size(60.0, 24.0)
                .on_press(|s: &mut Form| {
                    s.area.insert_str(0, "so ");
                    s.prepended = true;
                }),
        )
}

fn words() -> WordList {
    WordList::new()
        .language("en", ["the", "cat", "sat", "on", "mat", "a", "so", "x"])
        .language("vi", ["xin", "chào", "tiếng", "việt", "và"])
}

fn rt() -> Runtime<Form> {
    rt_with(Form::default())
}

fn rt_with(form: Form) -> Runtime<Form> {
    let mut rt = Runtime::new(form, view, (400.0, 600.0), 1.0, false);
    rt.use_speller(Arc::new(words()));
    rt.frame();
    rt
}

fn focus(rt: &mut Runtime<Form>, key: &str) {
    assert!(rt.focus(key), "{key} takes the focus");
    rt.frame();
}

fn typed(rt: &mut Runtime<Form>, text: &str) {
    assert!(rt.type_text(text));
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
const CMD_SHIFT: Mods = Mods {
    shift: true,
    ctrl: false,
    alt: false,
    cmd: true,
};

/// The clock moves `seconds`, in steps of a frame.
fn wait(rt: &mut Runtime<Form>, seconds: f32) {
    let mut left = seconds;
    while left > 1e-4 {
        let step = left.min(1.0 / 60.0);
        rt.advance(step);
        left -= step;
    }
}

/// A list of the one place, for what `misspellings` says.
fn one(range: Range<usize>) -> Vec<Range<usize>> {
    vec![range]
}

/// The marked words of `key`, as the text says them.
fn marked(rt: &mut Runtime<Form>, key: &str) -> Vec<String> {
    let text = match key {
        "area" => rt.state().area.clone(),
        "line" => rt.state().line.clone(),
        "vi" => rt.state().vi.clone(),
        _ => unreachable!("a field of the form that holds its text"),
    };
    rt.misspellings(key)
        .into_iter()
        .map(|r| text[r].to_string())
        .collect()
}

/// How many dots of the misspelled line are in the picture.
fn dots(rt: &mut Runtime<Form>) -> usize {
    let c = rt.theme().colors.misspelled;
    rt.frame()
        .cmds
        .iter()
        .filter(|cmd| matches!(cmd, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == c))
        .count()
}

// ---- When a word is marked ----

#[test]
fn a_typo_is_marked_after_the_pause_and_not_before() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the cat sat on teh mat ");
    assert!(marked(&mut rt, "area").is_empty(), "nothing is checked yet");
    wait(&mut rt, SPELL_PAUSE as f32 - 0.1);
    assert!(
        marked(&mut rt, "area").is_empty(),
        "not before the pause is over"
    );
    wait(&mut rt, 0.2);
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
    // Nothing of it is asked again while the text stays as it is.
    wait(&mut rt, 2.0);
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
}

#[test]
fn every_edit_starts_the_pause_again() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "teh ");
    wait(&mut rt, 0.3);
    typed(&mut rt, "cat ");
    wait(&mut rt, 0.3);
    assert!(
        marked(&mut rt, "area").is_empty(),
        "typing goes on, so it waits"
    );
    wait(&mut rt, 0.2);
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
}

#[test]
fn the_word_under_the_caret_is_not_marked_until_the_caret_leaves_it() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the cat teh");
    wait(&mut rt, 0.6);
    assert!(
        marked(&mut rt, "area").is_empty(),
        "still being typed: the caret is at its end"
    );
    assert_eq!(dots(&mut rt), 0);
    typed(&mut rt, " ");
    assert_eq!(marked(&mut rt, "area"), ["teh"], "the space ended it");
    assert!(dots(&mut rt) > 0);
    // Into the word again with the arrow keys: it is being edited, so it is not marked.
    key(&mut rt, "ArrowLeft");
    key(&mut rt, "ArrowLeft");
    assert!(marked(&mut rt, "area").is_empty());
    assert_eq!(dots(&mut rt), 0);
    // Out of it, the other way.
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowRight");
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
}

#[test]
fn a_field_that_does_not_have_the_focus_marks_every_word() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the cat teh");
    wait(&mut rt, 0.6);
    assert!(marked(&mut rt, "area").is_empty());
    focus(&mut rt, "line");
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
}

// ---- How marks follow the text ----

#[test]
fn an_edit_before_a_mark_moves_it() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh cat ");
    wait(&mut rt, 0.6);
    assert_eq!(rt.misspellings("area"), one(4..7));
    key(&mut rt, "Home");
    typed(&mut rt, "so ");
    assert_eq!(
        rt.misspellings("area"),
        one(7..10),
        "moved by what was typed before it"
    );
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
    // And back, by what is deleted before it.
    for _ in 0..3 {
        key(&mut rt, "Backspace");
    }
    key(&mut rt, "Delete");
    assert_eq!(rt.state().area, "he teh cat ");
    assert_eq!(rt.misspellings("area"), one(3..6));
    key(&mut rt, "Delete");
    assert_eq!(rt.misspellings("area"), one(2..5));
}

#[test]
fn an_edit_inside_a_mark_drops_it_and_an_edit_beside_it_does_not() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh cat teh ");
    wait(&mut rt, 0.6);
    assert_eq!(rt.misspellings("area"), [4..7, 12..15]);
    // A letter inside the second one (the caret is after the space that follows it).
    key(&mut rt, "ArrowLeft");
    key(&mut rt, "ArrowLeft");
    typed(&mut rt, "x");
    assert_eq!(
        rt.misspellings("area"),
        one(4..7),
        "edited, so it waits to be checked again"
    );
    // A space beside the first one changes no word of it.
    for _ in 0..11 {
        key(&mut rt, "ArrowLeft");
    }
    typed(&mut rt, " ");
    assert_eq!(rt.misspellings("area"), one(5..8));
    // So does one put after its end.
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowRight");
    typed(&mut rt, " ");
    assert_eq!(rt.misspellings("area"), one(5..8));
    // A letter put against its end is a new word.
    key(&mut rt, "ArrowLeft");
    typed(&mut rt, "s");
    assert!(rt.misspellings("area").is_empty());
}

#[test]
fn text_the_view_sets_moves_the_marks_too() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh cat ");
    wait(&mut rt, 0.6);
    assert_eq!(rt.misspellings("area"), one(4..7));
    assert!(rt.press_key("prepend"));
    rt.frame();
    assert_eq!(rt.state().area, "so the teh cat ");
    assert_eq!(rt.misspellings("area"), one(7..10));
}

#[test]
fn undo_and_redo_keep_the_marks_on_their_words() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "teh ");
    wait(&mut rt, 0.6);
    typed(&mut rt, "the ");
    assert_eq!(rt.misspellings("area"), one(0..3));
    chord(&mut rt, "z", CMD);
    assert_eq!(rt.state().area, "teh the");
    assert_eq!(rt.misspellings("area"), one(0..3));
    chord(&mut rt, "z", CMD);
    assert_eq!(rt.state().area, "teh");
    focus(&mut rt, "line");
    assert_eq!(rt.misspellings("area"), one(0..3));
    focus(&mut rt, "area");
    chord(&mut rt, "z", CMD);
    assert_eq!(rt.state().area, "");
    assert!(rt.misspellings("area").is_empty(), "the word is gone");
    chord(&mut rt, "z", CMD_SHIFT);
    assert_eq!(rt.state().area, "teh");
    assert!(
        rt.misspellings("area").is_empty(),
        "it is a new text and waits to be checked"
    );
    wait(&mut rt, 0.6);
    focus(&mut rt, "line");
    assert_eq!(rt.misspellings("area"), one(0..3));
}

#[test]
fn a_result_for_old_text_is_ignored() {
    let mut rt = Runtime::new(Form::default(), view, (400.0, 600.0), 1.0, false);
    rt.use_speller_deferred(Arc::new(words()));
    rt.frame();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh ");
    wait(&mut rt, 0.6);
    assert!(marked(&mut rt, "area").is_empty(), "asked, not answered");
    // The text changes while the answer is on its way.
    typed(&mut rt, "cat ");
    rt.finish_spelling();
    assert!(
        marked(&mut rt, "area").is_empty(),
        "the answer was for \"the teh \", which is not the text"
    );
    // The text that is there is asked for in its turn.
    wait(&mut rt, 0.6);
    rt.finish_spelling();
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
}

#[test]
fn an_answer_for_the_text_as_it_is_is_used_though_it_came_late() {
    let mut rt = Runtime::new(Form::default(), view, (400.0, 600.0), 1.0, false);
    rt.use_speller_deferred(Arc::new(words()));
    rt.frame();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh ");
    wait(&mut rt, 0.6);
    wait(&mut rt, 3.0);
    rt.finish_spelling();
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
}

// ---- What is checked ----

/// A checker that keeps the texts it was asked about.
struct Spy {
    inner: WordList,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Speller for Spy {
    fn check(&self, text: &str, lang: &str) -> Vec<Range<usize>> {
        self.seen.lock().unwrap().push(text.to_string());
        self.inner.check(text, lang)
    }

    fn suggest(&self, word: &str, lang: &str) -> Vec<String> {
        self.inner.suggest(word, lang)
    }
}

fn spied() -> (Runtime<Form>, Arc<Mutex<Vec<String>>>) {
    spied_with(Form::default())
}

fn spied_with(form: Form) -> (Runtime<Form>, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut rt = Runtime::new(form, view, (400.0, 600.0), 1.0, false);
    rt.use_speller(Arc::new(Spy {
        inner: words(),
        seen: Arc::clone(&seen),
    }));
    rt.frame();
    (rt, seen)
}

#[test]
fn a_composition_is_not_checked() {
    let (mut rt, seen) = spied();
    focus(&mut rt, "area");
    typed(&mut rt, "the cat ");
    assert!(rt.ime_preedit("teh", Some(3..3)));
    wait(&mut rt, 2.0);
    assert!(
        seen.lock().unwrap().is_empty(),
        "no check while a composition is on, and never of its text: {:?}",
        seen.lock().unwrap()
    );
    assert!(marked(&mut rt, "area").is_empty());
    assert_eq!(dots(&mut rt), 0);
    // Committed, it is text, and is checked like any.
    assert!(rt.ime_commit("teh"));
    wait(&mut rt, 0.6);
    assert_eq!(*seen.lock().unwrap(), ["the cat teh"]);
    focus(&mut rt, "line");
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
}

#[test]
fn no_mark_is_drawn_under_the_letters_a_composition_replaces() {
    let (mut rt, _) = spied();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh cat ");
    wait(&mut rt, 0.6);
    key(&mut rt, "ArrowLeft");
    focus(&mut rt, "line");
    assert!(dots(&mut rt) > 0);
    focus(&mut rt, "area");
    // The input method rewrites the letters of the word: marked text stands in their place.
    assert!(rt.ime_marked("tế", 0..0, Some(4..7)));
    assert_eq!(dots(&mut rt), 0);
}

#[test]
fn only_fields_that_ask_are_checked_and_that_can_be_changed() {
    // A field of one line is off by default (`plain` holds a typo), an area is on, a field can
    // be asked, and what cannot be changed is not (`locked` holds a typo).
    let (mut rt, seen) = spied_with(Form {
        locked: "teh".into(),
        ..Form::default()
    });
    focus(&mut rt, "line");
    typed(&mut rt, "teh ");
    wait(&mut rt, 1.0);
    assert!(marked(&mut rt, "line").is_empty());
    assert!(rt.misspellings("plain").is_empty());
    assert!(rt.misspellings("locked").is_empty());
    assert!(
        seen.lock().unwrap().is_empty(),
        "{:?}",
        seen.lock().unwrap()
    );
    assert!(rt.press_key("toggle-line"));
    rt.frame();
    wait(&mut rt, 1.0);
    assert_eq!(marked(&mut rt, "line"), ["teh"]);
    assert_eq!(*seen.lock().unwrap(), ["teh "]);
}

#[test]
fn what_is_marked_goes_when_the_field_is_not_checked_any_more() {
    let mut rt = rt_with(Form {
        checked_line: true,
        ..Form::default()
    });
    focus(&mut rt, "line");
    typed(&mut rt, "teh ");
    wait(&mut rt, 1.0);
    assert_eq!(marked(&mut rt, "line"), ["teh"]);
    assert!(rt.press_key("toggle-line"));
    rt.frame();
    assert!(marked(&mut rt, "line").is_empty());
    assert_eq!(dots(&mut rt), 0);
}

#[test]
fn vietnamese_is_not_flagged_by_the_vietnamese_list() {
    let mut rt = rt();
    focus(&mut rt, "vi");
    typed(&mut rt, "xin chào và tiếng Việt ");
    wait(&mut rt, 0.6);
    assert!(marked(&mut rt, "vi").is_empty());
    // A word that is not in it is, whether or not it has marks on its letters.
    typed(&mut rt, "tiêng ");
    wait(&mut rt, 0.6);
    assert_eq!(marked(&mut rt, "vi"), ["tiêng"]);
}

#[test]
fn the_same_text_in_a_list_of_another_language_is_all_wrong() {
    let mut rt = rt();
    // The area has no language of its own: every list is asked, so both are known there.
    focus(&mut rt, "area");
    typed(&mut rt, "xin chào the cat ");
    wait(&mut rt, 0.6);
    assert!(marked(&mut rt, "area").is_empty());
    // And a language that was asked for knows only its own.
    focus(&mut rt, "vi");
    typed(&mut rt, "the cat ");
    wait(&mut rt, 0.6);
    assert_eq!(marked(&mut rt, "vi"), ["the", "cat"]);
}

// ---- What a person can ask ----

#[test]
fn suggestions_are_for_the_word_at_the_caret() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the cat teh mat ");
    wait(&mut rt, 0.6);
    assert_eq!(
        rt.misspelling_at("area", 11),
        Some(8..11),
        "at the end of the word"
    );
    assert_eq!(rt.misspelling_at("area", 9), Some(8..11), "inside it");
    assert_eq!(rt.suggestions_at("area", 9), ["the"]);
    assert_eq!(rt.misspelling_at("area", 4), None, "`cat` is right");
    assert!(rt.suggestions_at("area", 4).is_empty());
    assert!(rt.suggestions_at("nothing", 0).is_empty());
}

#[test]
fn replacing_a_word_is_one_change_and_one_undo() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the cat teh mat ");
    wait(&mut rt, 0.6);
    let range = rt.misspellings("area").remove(0);
    let changes = rt.state().changes.len();
    assert!(rt.replace_word("area", range.clone(), "the"));
    assert_eq!(rt.state().area, "the cat the mat ");
    assert_eq!(rt.state().changes.len(), changes + 1, "one on_change");
    assert!(rt.misspellings("area").is_empty());
    // Undo takes back the replacement and nothing of what was typed before it.
    chord(&mut rt, "z", CMD);
    assert_eq!(rt.state().area, "the cat teh mat ");
    // The word is wrong again once the text has been checked again.
    wait(&mut rt, 0.6);
    focus(&mut rt, "line");
    assert_eq!(rt.misspellings("area"), one(8..11));
}

#[test]
fn a_word_replaced_by_one_letter_is_still_a_step_of_its_own() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the q ");
    wait(&mut rt, 0.6);
    let range = rt.misspellings("area").remove(0);
    assert!(rt.replace_word("area", range, "a"));
    typed(&mut rt, "x");
    chord(&mut rt, "z", CMD);
    assert_eq!(rt.state().area, "the a ");
    chord(&mut rt, "z", CMD);
    assert_eq!(rt.state().area, "the q ");
}

#[test]
fn a_replacement_for_a_word_that_is_not_marked_is_not_made() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh cat ");
    wait(&mut rt, 0.6);
    let range = rt.misspellings("area").remove(0);
    // The text moves on: the range is of another text.
    typed(&mut rt, "mat ");
    key(&mut rt, "Home");
    typed(&mut rt, "so ");
    assert!(
        !rt.replace_word("area", range.clone(), "the"),
        "{range:?} is not where it was"
    );
    assert_eq!(rt.state().area, "so the teh cat mat ");
    assert!(!rt.replace_word("nothing", 0..1, "the"));
    // A word that is right is not replaced either.
    assert!(!rt.replace_word("area", 3..6, "teh"));
}

#[test]
fn a_handler_replaces_a_word_with_the_act() {
    // The button of the form puts "the" in the place of 8..11.
    let mut rt = rt_with(Form {
        fix: 8..11,
        ..Form::default()
    });
    focus(&mut rt, "area");
    typed(&mut rt, "the cat teh ");
    wait(&mut rt, 0.6);
    assert_eq!(rt.misspellings("area"), one(8..11));
    assert!(rt.press_key("fix"));
    rt.frame();
    assert_eq!(rt.state().area, "the cat the ");
    chord(&mut rt, "z", CMD);
    assert_eq!(rt.state().area, "the cat teh ");
}

#[test]
fn a_word_that_cannot_be_changed_is_not_replaced() {
    let mut rt = rt_with(Form {
        locked: "teh".into(),
        ..Form::default()
    });
    wait(&mut rt, 1.0);
    assert!(rt.misspellings("locked").is_empty());
    assert!(!rt.replace_word("locked", 0..3, "the"));
}

// ---- The picture ----

#[test]
fn the_marks_are_dots_in_the_themes_colour_under_the_word() {
    let mut rt = rt();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh cat ");
    assert_eq!(dots(&mut rt), 0);
    wait(&mut rt, 0.6);
    let c = rt.theme().colors.misspelled;
    let word = rt.rect_of("area").unwrap();
    let list = rt.frame().clone();
    let under: Vec<_> = list
        .cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Cmd::Rect {
                rect,
                paint: Paint::Solid(p),
                ..
            } if *p == c => Some(*rect),
            _ => None,
        })
        .collect();
    assert!(
        under.len() >= 4,
        "a dotted line, not a dot: {}",
        under.len()
    );
    // They are on one line, inside the area, and alternate in height so that it waves.
    assert!(
        under
            .iter()
            .all(|r| r.x >= word.x && r.right() <= word.right())
    );
    let mut ys: Vec<f32> = under.iter().map(|r| r.y).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup();
    assert_eq!(ys.len(), 2);
    // The theme's own colour, which dark mode changes.
    let mut dark = Runtime::new(Form::default(), view, (400.0, 600.0), 1.0, true);
    assert_ne!(dark.theme().colors.misspelled, c);
    dark.frame();
}

// ---- On a thread of its own ----

/// A checker that notes which thread ran it.
struct Elsewhere {
    inner: WordList,
    ran_on: Arc<Mutex<Vec<ThreadId>>>,
}

impl Speller for Elsewhere {
    fn check(&self, text: &str, lang: &str) -> Vec<Range<usize>> {
        self.ran_on.lock().unwrap().push(thread::current().id());
        self.inner.check(text, lang)
    }

    fn suggest(&self, word: &str, lang: &str) -> Vec<String> {
        self.inner.suggest(word, lang)
    }
}

#[test]
fn a_checker_on_its_own_thread_answers_without_the_frame_waiting() {
    let ran_on = Arc::new(Mutex::new(Vec::new()));
    let mut rt = Runtime::new(Form::default(), view, (400.0, 600.0), 1.0, false);
    let woken = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&woken);
    Scene::attach(
        &mut rt,
        Arc::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }),
    );
    rt.use_speller_thread(Arc::new(Elsewhere {
        inner: words(),
        ran_on: Arc::clone(&ran_on),
    }));
    rt.frame();
    focus(&mut rt, "area");
    typed(&mut rt, "the teh ");
    wait(&mut rt, 0.6);
    // The question is asked; the answer is taken in when it is there.
    let mut turns = 0;
    while marked(&mut rt, "area").is_empty() {
        rt.finish_spelling();
        thread::yield_now();
        turns += 1;
        assert!(turns < 50_000_000, "the checker never answered");
    }
    assert_eq!(marked(&mut rt, "area"), ["teh"]);
    let ids = ran_on.lock().unwrap().clone();
    assert_eq!(ids.len(), 1);
    assert_ne!(ids[0], thread::current().id(), "not the thread that draws");
    assert!(
        woken.load(Ordering::SeqCst) >= 1,
        "the window is woken for the answer"
    );
}

#[test]
fn the_window_is_woken_when_a_pause_ends() {
    let mut rt = rt();
    assert_eq!(rt.spell_delay(), None, "nothing to wait for");
    focus(&mut rt, "area");
    typed(&mut rt, "teh ");
    let d = rt.spell_delay().expect("a check waits");
    assert!((d - SPELL_PAUSE as f32).abs() < 1e-3);
    wait(&mut rt, 0.1);
    let d = rt.spell_delay().expect("still");
    assert!((d - (SPELL_PAUSE as f32 - 0.1)).abs() < 0.02);
    wait(&mut rt, 0.4);
    assert_eq!(rt.spell_delay(), None, "it was checked");
    // While a composition goes on nothing is due.
    rt.ime_preedit("x", Some(1..1));
    typed(&mut rt, "");
    assert_eq!(rt.spell_delay(), None);
}

// ---- Scripts ----

fn script_opts() -> Options {
    Options {
        name: "tests/spell.rs".into(),
        snapshots: std::path::PathBuf::from("tests/snapshots"),
        update: false,
        pictures: false,
        goldens_need_bundled_font: false,
        film: None,
    }
}

#[test]
fn a_script_sees_the_marks() {
    let mut rt = Runtime::new(Form::default(), view, (400.0, 600.0), 1.0, false);
    let source = "\
speller en: the cat sat on mat | vi: xin chào
focus area
type the cat sat on teh
expect-clean area
tick 500
expect-clean area
type  
expect-misspelled area teh
tick 500
expect-misspelled area teh
replace-word area teh the
expect area value = \"the cat sat on the \"
expect-clean area
key z cmd
expect area value = \"the cat sat on teh \"
tick 500
expect-suggestion area teh the
";
    script::run(&mut rt, source, &script_opts()).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_script_says_what_was_marked_when_it_is_not_what_it_wanted() {
    let run = |source: &str| {
        let mut rt = Runtime::new(Form::default(), view, (400.0, 600.0), 1.0, false);
        script::run(&mut rt, source, &script_opts())
            .unwrap_err()
            .message
    };
    let head = "speller en: the cat\nfocus area\ntype teh cat \ntick 500\n";
    let e = run(&format!("{head}expect-misspelled area cta"));
    assert!(e.contains("\"teh\""), "{e}");
    let e = run(&format!("{head}expect-clean area"));
    assert!(e.contains("\"teh\""), "{e}");
    assert!(run("expect-clean nothing").contains("no text field"));
    assert!(run("speller en the").contains("speller"));
    assert!(run("expect-misspelled area").contains("needs"));
}

#[test]
fn ancestor_disabled_field_skips_spellcheck_and_rejects_replace_word() {
    #[derive(Default)]
    struct NestedForm {
        text: String,
        ancestor_disabled: bool,
        changes: usize,
    }

    fn nested_view(s: &NestedForm, _: &Cx) -> El<NestedForm> {
        col().pad(16.0).fill(Color::WHITE).child(
            col().disabled(s.ancestor_disabled).child(
                text_area("nested")
                    .w(260.0)
                    .pad(8.0)
                    .value(&s.text)
                    .on_change(|s: &mut NestedForm, _, v| {
                        s.text = v.to_string();
                        s.changes += 1;
                    }),
            ),
        )
    }

    // 1. Field starting inside a disabled ancestor never runs spellcheck and has 0 Hz idle delay.
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut rt = Runtime::new(
        NestedForm {
            text: "the teh cat ".into(),
            ancestor_disabled: true,
            changes: 0,
        },
        nested_view,
        (360.0, 240.0),
        1.0,
        false,
    );
    rt.use_speller(Arc::new(Spy {
        inner: words(),
        seen: Arc::clone(&seen),
    }));
    rt.frame();
    assert_eq!(
        rt.spell_delay(),
        None,
        "ancestor-disabled field must not schedule spellcheck"
    );
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    assert!(seen.lock().unwrap().is_empty());
    assert!(rt.misspellings("nested").is_empty());
    assert!(!rt.replace_word("nested", 4..7, "the"));
    assert_eq!(rt.state().text, "the teh cat ");
    assert_eq!(rt.state().changes, 0);

    // 2. Field marked while enabled cannot be mutated via replace_word once ancestor disables.
    let mut rt = Runtime::new(
        NestedForm {
            text: "the teh cat ".into(),
            ancestor_disabled: false,
            changes: 0,
        },
        nested_view,
        (360.0, 240.0),
        1.0,
        false,
    );
    rt.use_speller(Arc::new(words()));
    rt.frame();
    for _ in 0..40 {
        rt.advance(1.0 / 60.0);
    }
    assert_eq!(rt.misspellings("nested"), one(4..7));

    rt.update(|s, _| s.ancestor_disabled = true);
    rt.frame();
    // Even before the next spell_tick runs, misspellings/replace_word honor ancestor disabled.
    assert!(rt.misspellings("nested").is_empty());
    assert_eq!(rt.misspelling_at("nested", 5), None);
    assert_eq!(rt.spell_delay(), None);
    assert!(!rt.replace_word("nested", 4..7, "the"));
    assert_eq!(rt.state().text, "the teh cat ");
    assert_eq!(rt.state().changes, 0);

    // 3. Deferred result arriving after ancestor becomes disabled does not re-mark the field.
    let mut rt = Runtime::new(
        NestedForm {
            text: "the teh cat ".into(),
            ancestor_disabled: false,
            changes: 0,
        },
        nested_view,
        (360.0, 240.0),
        1.0,
        false,
    );
    rt.use_speller_deferred(Arc::new(words()));
    rt.frame();
    for _ in 0..40 {
        rt.advance(1.0 / 60.0);
    }
    rt.update(|s, _| s.ancestor_disabled = true);
    rt.frame();
    rt.finish_spelling();
    assert!(rt.misspellings("nested").is_empty());
    assert!(!rt.replace_word("nested", 4..7, "the"));
}
