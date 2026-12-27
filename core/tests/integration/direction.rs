//! Layout direction: what a right-to-left box mirrors.

use weft_core::{Align, Cx, Direction, El, Runtime, col, el, row};

struct App {
    dir: Option<Direction>,
}

fn view(app: &App, _: &Cx) -> El<App> {
    let root = match app.dir {
        Some(d) => col().dir(d),
        None => col(),
    };
    root.child(
        row()
            .key("row")
            .w(400.0)
            .pad_start(10.0)
            .pad_end(30.0)
            .gap(5.0)
            .child(el().key("a").w(40.0).h(20.0))
            .child(el().key("b").w(60.0).h(20.0).margin_start(7.0)),
    )
    .child(
        col()
            .key("col")
            .w(400.0)
            .align(Align::Start)
            .child(el().key("c").w(50.0).h(20.0)),
    )
    .child(
        col().key("pos").w(400.0).h(50.0).child(
            el().key("abs")
                .absolute()
                .start(12.0)
                .top(3.0)
                .w(20.0)
                .h(20.0),
        ),
    )
    .child(
        col().key("frac").w(400.0).h(50.0).child(
            el().key("at")
                .absolute()
                .start_frac(0.25)
                .margin_start(-10.0)
                .top(0.0)
                .w(20.0)
                .h(20.0),
        ),
    )
    .child(
        el().w(200.0)
            .h(4.0)
            .child(el().key("share").w_frac(0.25).h(4.0)),
    )
    .child(
        col().key("left").w(400.0).h(50.0).child(
            el().key("phys")
                .absolute()
                .left(12.0)
                .top(3.0)
                .w(20.0)
                .h(20.0),
        ),
    )
}

fn rt(dir: Option<Direction>) -> Runtime<App> {
    Runtime::new(App { dir }, view, (400.0, 400.0), 1.0, false)
}

#[test]
fn a_row_runs_from_the_right_and_start_padding_is_on_the_right() {
    let mut r = rt(Some(Direction::Ltr));
    let (a, b) = (r.rect_of("a").unwrap(), r.rect_of("b").unwrap());
    assert_eq!((a.x, b.x), (10.0, 10.0 + 40.0 + 5.0 + 7.0));
    let mut r = rt(Some(Direction::Rtl));
    let (a, b) = (r.rect_of("a").unwrap(), r.rect_of("b").unwrap());
    // The row's start padding is on its right, its end padding on its left.
    assert_eq!(a.right(), 400.0 - 10.0);
    assert_eq!(b.right(), 400.0 - 10.0 - 40.0 - 5.0 - 7.0);
}

#[test]
fn start_aligned_children_sit_on_the_right_and_physical_left_stays_left() {
    let mut r = rt(Some(Direction::Rtl));
    assert_eq!(r.rect_of("c").unwrap().right(), 400.0);
    // `start` is the right edge here; `left` is the left edge in either direction.
    assert_eq!(r.rect_of("abs").unwrap().right(), 400.0 - 12.0);
    assert_eq!(r.rect_of("phys").unwrap().x, 12.0);
    let mut l = rt(Some(Direction::Ltr));
    assert_eq!(l.rect_of("c").unwrap().x, 0.0);
    assert_eq!(l.rect_of("abs").unwrap().x, 12.0);
}

#[test]
fn changing_the_window_direction_mirrors_the_layout() {
    let mut r = rt(None);
    let before = r.rect_of("a").unwrap().x;
    r.set_direction(Direction::Rtl);
    assert!(r.rect_of("a").unwrap().x > before);
}

mod caret {
    use super::*;
    use serde_json::Value;
    use weft_core::{KeyEvent, text_field};

    struct Form {
        value: String,
        dir: Direction,
    }

    fn view(s: &Form, _: &Cx) -> El<Form> {
        col().dir(s.dir).w(400.0).pad(10.0).child(
            text_field("line")
                .w(300.0)
                .value(&s.value)
                .on_change(|s: &mut Form, _, v| s.value = v.to_string()),
        )
    }

    fn form(value: &str, dir: Direction) -> Runtime<Form> {
        let mut rt = Runtime::new(
            Form {
                value: value.to_string(),
                dir,
            },
            view,
            (400.0, 200.0),
            1.0,
            false,
        );
        rt.frame();
        rt.update(|_, a| {
            a.focus("line");
            a.set_caret("line", 0);
        });
        rt.frame();
        rt
    }

    fn caret(rt: &mut Runtime<Form>) -> u64 {
        fn find(n: &Value) -> Option<u64> {
            if n["key"] == "line" {
                return n["caret"].as_u64();
            }
            n["children"].as_array()?.iter().find_map(find)
        }
        find(&rt.tree()).expect("the field has a caret")
    }

    fn press(rt: &mut Runtime<Form>, key: &str) {
        rt.key_down(&KeyEvent::new(key));
        rt.frame();
    }

    /// Three Hebrew letters. The tree counts the caret in characters.
    const HEBREW: &str = "\u{5d0}\u{5d1}\u{5d2}";

    #[test]
    fn in_right_to_left_text_the_left_arrow_goes_on_through_the_text() {
        let mut rt = form(HEBREW, Direction::Auto);
        assert_eq!(caret(&mut rt), 0);
        // The text starts at the right: the left arrow goes to the next letter.
        let mut seen = vec![];
        for _ in 0..3 {
            press(&mut rt, "ArrowLeft");
            seen.push(caret(&mut rt));
        }
        assert_eq!(seen, [1, 2, 3]);
        // The right arrow comes back the way it went.
        for want in [2, 1, 0] {
            press(&mut rt, "ArrowRight");
            assert_eq!(caret(&mut rt), want);
        }
        // There is nothing further to the right of the start.
        press(&mut rt, "ArrowRight");
        assert_eq!(caret(&mut rt), 0);
    }

    #[test]
    fn in_left_to_right_text_the_arrows_are_as_they_were() {
        let mut rt = form("abc", Direction::Auto);
        press(&mut rt, "ArrowRight");
        press(&mut rt, "ArrowRight");
        assert_eq!(caret(&mut rt), 2);
        press(&mut rt, "ArrowLeft");
        assert_eq!(caret(&mut rt), 1);
    }

    #[test]
    fn the_caret_crosses_a_run_of_the_other_direction_in_the_order_it_is_seen() {
        // "ab " then three Hebrew letters then " cd": the letters are read from the right.
        let text = format!("ab {HEBREW} cd");
        let mut rt = form(&text, Direction::Ltr);
        let mut seen = vec![0u64];
        for _ in 0..text.chars().count() + 1 {
            press(&mut rt, "ArrowRight");
            seen.push(caret(&mut rt));
        }
        // To the right of the start of the run the caret goes to its other end first, so the
        // offsets are not simply going up.
        assert!(
            seen.windows(2).any(|w| w[1] < w[0]),
            "the visual order went against the logical one somewhere: {seen:?}"
        );
        // Every press moves the caret to somewhere new until it is at the right end.
        let end = text.chars().count() as u64;
        let at_end = seen.iter().position(|&o| o == end).unwrap();
        let mut walk = seen[..=at_end].to_vec();
        let n = walk.len();
        walk.sort_unstable();
        walk.dedup();
        assert_eq!(walk.len(), n, "no place twice: {seen:?}");
        assert!(seen[at_end..].iter().all(|&o| o == end), "{seen:?}");
        // The run of three letters is crossed in three steps, not skipped.
        assert!(at_end >= text.chars().count() - 1, "{seen:?}");
        // The left arrow comes back to the start the same way, one place per press.
        let mut back = vec![end];
        for _ in 0..seen.len() {
            press(&mut rt, "ArrowLeft");
            back.push(caret(&mut rt));
        }
        let at_start = back.iter().position(|&o| o == 0).unwrap();
        let mut walk = back[..=at_start].to_vec();
        let n = walk.len();
        walk.sort_unstable();
        walk.dedup();
        assert_eq!(walk.len(), n, "no place twice: {back:?}");
        assert!(at_start >= text.chars().count() - 1, "{back:?}");
    }

    /// Where a click lands: `frac` of the way across the letter `k` of the text (counted in
    /// characters, all in the first plane), from its left edge.
    fn click_in(rt: &mut Runtime<Form>, k: usize, frac: f32) -> u64 {
        let r = rt.ime_rect(k..k + 1).expect("the letter has a place");
        assert!(r.w > 1.0, "letter {k} has a width: {r:?}");
        rt.press_at(r.x + r.w * frac, r.y + r.h / 2.0);
        rt.frame();
        caret(rt)
    }

    /// Arabic and Latin in one line, under a paragraph that reads from the left and under one
    /// that reads from the right: the click lands before or after the letter it is on, by the
    /// half of it it is in as the letter is seen, whichever way the letter runs.
    const ARABIC: &str = "\u{645}\u{631}\u{62d}\u{628}\u{627}";

    #[test]
    fn a_click_in_mixed_arabic_and_latin_lands_on_the_half_of_the_letter_it_is_in() {
        // "ab " 0..3, the Arabic 3..8 read from the right, " cd" 8..11.
        let text = format!("ab {ARABIC} cd");
        let mut rt = form(&text, Direction::Ltr);
        for (k, name) in [(0, "a"), (1, "b"), (9, "c"), (10, "d")] {
            assert_eq!(click_in(&mut rt, k, 0.2), k as u64, "left of {name}");
            assert_eq!(click_in(&mut rt, k, 0.8), k as u64 + 1, "right of {name}");
        }
        // In the Arabic the left half of a letter is after it.
        for k in 3..8 {
            assert_eq!(
                click_in(&mut rt, k, 0.2),
                k as u64 + 1,
                "left half of letter {k}"
            );
            assert_eq!(
                click_in(&mut rt, k, 0.8),
                k as u64,
                "right half of letter {k}"
            );
        }
        // Past either end of the line: the visual start is the left of the paragraph, the end the
        // right.
        let line = rt.rect_of("line").unwrap();
        rt.press_at(line.x + 1.0, line.y + line.h / 2.0);
        rt.frame();
        assert_eq!(caret(&mut rt), 0);
        rt.press_at(line.right() - 1.0, line.y + line.h / 2.0);
        rt.frame();
        assert_eq!(caret(&mut rt), 11);
    }

    #[test]
    fn a_click_in_latin_inside_arabic_lands_on_the_half_of_the_letter_it_is_in() {
        // The paragraph reads from the right: the Arabic first (0..5), then " hello 12".
        let text = format!("{ARABIC} hello");
        let mut rt = form(&text, Direction::Auto);
        for k in 0..5 {
            assert_eq!(
                click_in(&mut rt, k, 0.2),
                k as u64 + 1,
                "left half of letter {k}"
            );
            assert_eq!(
                click_in(&mut rt, k, 0.8),
                k as u64,
                "right half of letter {k}"
            );
        }
        // The English is to the left of the Arabic, and reads from the left.
        for k in 6..11 {
            assert_eq!(
                click_in(&mut rt, k, 0.2),
                k as u64,
                "left half of letter {k}"
            );
            assert_eq!(
                click_in(&mut rt, k, 0.8),
                k as u64 + 1,
                "right half of letter {k}"
            );
        }
        // The right end of the line is where the paragraph starts, the left end where it ends.
        let line = rt.rect_of("line").unwrap();
        rt.press_at(line.right() - 1.0, line.y + line.h / 2.0);
        rt.frame();
        assert_eq!(caret(&mut rt), 0);
        rt.press_at(line.x + 1.0, line.y + line.h / 2.0);
        rt.frame();
        assert_eq!(caret(&mut rt), 11);
    }

    #[test]
    fn a_field_in_a_right_to_left_window_is_mirrored_in_its_parent() {
        let mut ltr = form("abc", Direction::Ltr);
        let mut rtl = form("abc", Direction::Rtl);
        assert_eq!(ltr.rect_of("line").unwrap().x, 10.0);
        assert_eq!(rtl.rect_of("line").unwrap().right(), 390.0);
    }
}

#[test]
fn auto_takes_the_direction_of_the_first_strong_letter() {
    struct Page(&'static str);
    fn page(s: &Page, _: &Cx) -> El<Page> {
        col().dir(Direction::Auto).w(400.0).child(
            col()
                .child(weft_core::text("123 !?"))
                .child(weft_core::text(s.0))
                .child(
                    row()
                        .key("row")
                        .w(400.0)
                        .child(el().key("first").w(40.0).h(10.0)),
                ),
        )
    }
    let run = |text: &'static str| {
        let mut rt = Runtime::new(Page(text), page, (400.0, 200.0), 1.0, false);
        rt.rect_of("first").unwrap().x
    };
    assert_eq!(run("hello"), 0.0);
    // Numbers and punctuation have no direction of their own: the first letter decides.
    assert_eq!(run("\u{5e9}\u{5dc}\u{5d5}\u{5dd}"), 360.0);
    assert_eq!(run("\u{645}\u{631}\u{62d}\u{628}\u{627}"), 360.0);
}

#[test]
fn what_a_person_types_does_not_turn_a_page_around_and_an_inner_direction_wins() {
    struct Page {
        typed: &'static str,
    }
    fn page(s: &Page, _: &Cx) -> El<Page> {
        col()
            .dir(Direction::Auto)
            .w(400.0)
            .child(weft_core::text_field("name").value(s.typed).w(100.0))
            .child(weft_core::text("plain"))
            .child(
                row()
                    .key("outer")
                    .w(400.0)
                    .child(el().key("a").w(40.0).h(10.0)),
            )
            .child(
                row()
                    .key("inner")
                    .dir(Direction::Rtl)
                    .w(400.0)
                    .child(el().key("b").w(40.0).h(10.0)),
            )
    }
    let mut rt = Runtime::new(
        Page {
            typed: "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
        },
        page,
        (400.0, 200.0),
        1.0,
        false,
    );
    assert_eq!(
        rt.rect_of("a").unwrap().x,
        0.0,
        "the field's text is not read"
    );
    assert_eq!(rt.rect_of("b").unwrap().x, 360.0);
}

mod words {
    use super::*;
    use accesskit::Role as Ak;
    use weft_core::{Formats, Plural, Strings, text_field};

    struct App {
        files: f64,
        name: String,
    }

    fn view(s: &App, cx: &Cx) -> El<App> {
        col()
            .w(400.0)
            .pad(10.0)
            .gap(6.0)
            .child(
                text_field("name")
                    .w(200.0)
                    .value(&s.name)
                    .on_change(|s: &mut App, _, v| s.name = v.to_string()),
            )
            .child(weft_core::text(cx.plural("files", s.files, &[])).key("count"))
            .child(weft_core::text(cx.number(1234.5, 1)).key("number"))
            .child(weft_core::text(cx.date(weft_core::Date::new(2026, 3, 9))).key("date"))
            .child(weft_core::text(cx.text("custom")).key("custom"))
    }

    fn french() -> Strings {
        Strings::new()
            .with_language("fr")
            .with(weft_core::strings::key::EDIT_CUT, "Couper")
            .with(weft_core::strings::key::EDIT_COPY, "Copier")
            .with(weft_core::strings::key::EDIT_PASTE, "Coller")
            .with(
                weft_core::strings::key::EDIT_SELECT_ALL,
                "Tout sélectionner",
            )
            .with(weft_core::strings::key::FIELD_MENU, "Édition")
            .with("custom", "Bonjour")
            .with_plural(
                "files",
                &[
                    (Plural::One, "{count} fichier"),
                    (Plural::Other, "{count} fichiers"),
                ],
            )
    }

    fn rt() -> Runtime<App> {
        let mut rt = Runtime::new(
            App {
                files: 1.0,
                name: "hello".into(),
            },
            view,
            (400.0, 300.0),
            1.0,
            false,
        );
        rt.frame();
        rt
    }

    fn texts(rt: &mut Runtime<App>, key: &str) -> String {
        fn find(n: &serde_json::Value, key: &str) -> Option<String> {
            if n["key"] == key {
                return n["text"].as_str().map(str::to_string);
            }
            n["children"].as_array()?.iter().find_map(|c| find(c, key))
        }
        find(&rt.tree(), key).unwrap_or_else(|| panic!("no {key}"))
    }

    #[test]
    fn what_was_never_set_is_english() {
        let mut rt = rt();
        assert_eq!(texts(&mut rt, "custom"), "custom");
        assert_eq!(texts(&mut rt, "count"), "files");
        assert_eq!(texts(&mut rt, "number"), "1234.5");
        assert_eq!(texts(&mut rt, "date"), "2026-03-09");
    }

    #[test]
    fn the_table_reaches_the_menu_of_a_field_and_what_a_tool_is_told() {
        let mut rt = rt();
        rt.set_strings(french());
        let r = rt.rect_of("name").unwrap();
        assert!(rt.context_click(r.x + 4.0, r.y + r.h / 2.0));
        let shown = rt.tree().to_string();
        for word in ["Couper", "Copier", "Coller", "Tout sélectionner"] {
            assert!(shown.contains(word), "{word} in the menu: {shown}");
        }
        for word in ["\"Cut\"", "\"Paste\""] {
            assert!(!shown.contains(word), "no English left: {shown}");
        }
        let update = rt.a11y_tree_update();
        let names: Vec<(Ak, String)> = update
            .nodes
            .iter()
            .filter_map(|(_, n)| Some((n.role(), n.label()?.to_string())))
            .collect();
        for word in ["Couper", "Copier", "Coller", "Tout sélectionner"] {
            assert!(
                names.iter().any(|(r, n)| *r == Ak::MenuItem && n == word),
                "{word} is a menu item of the tree: {names:?}"
            );
        }
        assert!(
            names.iter().any(|(r, n)| *r == Ak::Menu && n == "Édition"),
            "the menu is named: {names:?}"
        );
    }

    #[test]
    fn the_app_reads_its_words_and_plurals_and_changing_the_table_runs_the_view() {
        let mut rt = rt();
        rt.set_strings(french());
        assert_eq!(texts(&mut rt, "custom"), "Bonjour");
        assert_eq!(texts(&mut rt, "count"), "1 fichier");
        rt.update(|s, _| s.files = 0.0);
        // French counts nought with the singular.
        assert_eq!(texts(&mut rt, "count"), "0 fichier");
        rt.update(|s, _| s.files = 12.0);
        assert_eq!(texts(&mut rt, "count"), "12 fichiers");
    }

    #[test]
    fn number_and_date_hooks_reach_the_view() {
        let mut rt = rt();
        rt.set_formats(
            Formats::new()
                .with_number(|v, d| format!("{v:.d$}").replace('.', ","))
                .with_date(|d| format!("{:02}.{:02}.{}", d.day, d.month, d.year)),
        );
        assert_eq!(texts(&mut rt, "number"), "1234,5");
        assert_eq!(texts(&mut rt, "date"), "09.03.2026");
    }

    #[test]
    fn the_count_of_a_plural_is_written_by_the_number_hook() {
        let mut rt = rt();
        rt.set_strings(french());
        rt.set_formats(Formats::new().with_number(|v, _| format!("<{v}>")));
        rt.update(|s, _| s.files = 3.0);
        assert_eq!(texts(&mut rt, "count"), "<3> fichiers");
    }
}

#[test]
fn a_share_across_is_from_the_start_edge_and_mirrors_right_to_left() {
    let mut r = rt(Some(Direction::Ltr));
    let (frac, at) = (r.rect_of("frac").unwrap(), r.rect_of("at").unwrap());
    assert!(
        (at.x - (frac.x + 100.0 - 10.0)).abs() < 0.01,
        "{at:?} in {frac:?}"
    );
    let mut r = rt(Some(Direction::Rtl));
    let (frac, at) = (r.rect_of("frac").unwrap(), r.rect_of("at").unwrap());
    let end = at.x + at.w;
    assert!(
        (end - (frac.x + 300.0 + 10.0)).abs() < 0.01,
        "{at:?} in {frac:?}"
    );
}

#[test]
fn a_share_of_a_width_is_one_of_the_box_it_is_in() {
    assert_eq!(rt(None).rect_of("share").unwrap().w, 50.0);
}
