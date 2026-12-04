//! A view that asks where the focus is (`Cx::is_focused`, `Cx::focus_within`) styles itself
//! by it, and is run again for a change of the answer it was given and for no other.

use weft_core::{Color, Cx, El, KeyEvent, Runtime, col, el, list, text, text_field};
use weft_gfx::{Cmd, DisplayList, Paint};

#[derive(Default)]
struct Form {
    name: String,
    show_name: bool,
    /// Which question the view asks.
    ask: Ask,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Ask {
    /// Is the card's field in focus, or anything in the card.
    #[default]
    Within,
    /// Is the field itself.
    Field,
    /// Nothing.
    Nothing,
}

fn lit() -> Color {
    Color::new(0.1, 0.4, 0.9, 1.0)
}

fn dim() -> Color {
    Color::new(0.8, 0.8, 0.8, 1.0)
}

fn view(s: &Form, cx: &Cx) -> El<Form> {
    let on = match s.ask {
        Ask::Within => cx.focus_within("card"),
        Ask::Field => cx.is_focused("name"),
        Ask::Nothing => false,
    };
    let mut card = col()
        .key("card")
        .pad(8.0)
        .fill(if on { lit() } else { dim() });
    if s.show_name {
        card = card.child(
            text_field("name")
                .w(160.0)
                .value(&s.name)
                .on_change(|s: &mut Form, _, v| s.name = v.to_string()),
        );
    }
    col()
        .gap(8.0)
        .child(card)
        .child(text_field("other").w(160.0))
        .child(el().key("button").size(60.0, 20.0).focusable())
}

fn runtime(ask: Ask) -> Runtime<Form> {
    Runtime::new(
        Form {
            show_name: true,
            ask,
            ..Form::default()
        },
        view,
        (300.0, 200.0),
        1.0,
        false,
    )
}

fn count(list: &DisplayList, color: Color) -> usize {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == color))
        .count()
}

fn lit_now(rt: &mut Runtime<Form>) -> bool {
    let list = rt.frame();
    let (on, off) = (count(list, lit()), count(list, dim()));
    assert_eq!(on + off, 1, "the card is drawn once");
    on == 1
}

fn tab(rt: &mut Runtime<Form>) {
    assert!(rt.key_down(&KeyEvent::new("Tab")));
}

fn focused(rt: &Runtime<Form>) -> Option<String> {
    rt.focused().map(|k| k.to_string())
}

#[test]
fn the_box_is_styled_while_its_field_has_the_focus_in_and_out_by_tab() {
    let mut rt = runtime(Ask::Within);
    assert!(!lit_now(&mut rt));
    tab(&mut rt);
    assert_eq!(focused(&rt).as_deref(), Some("name"));
    assert!(lit_now(&mut rt), "Tab in");
    tab(&mut rt);
    assert_eq!(focused(&rt).as_deref(), Some("other"));
    assert!(!lit_now(&mut rt), "Tab out");
    tab(&mut rt);
    tab(&mut rt);
    assert_eq!(focused(&rt).as_deref(), Some("name"), "round again");
    assert!(lit_now(&mut rt));
    rt.blur();
    assert!(!lit_now(&mut rt), "no focus at all");
}

#[test]
fn a_press_into_the_field_does_it_too() {
    let mut rt = runtime(Ask::Within);
    let r = rt.rect_of("name").unwrap();
    rt.press_at(r.x + 10.0, r.y + 5.0);
    assert!(lit_now(&mut rt));
    let r = rt.rect_of("other").unwrap();
    rt.press_at(r.x + 10.0, r.y + 5.0);
    assert!(!lit_now(&mut rt));
}

#[test]
fn is_focused_is_the_element_itself_and_focus_within_is_what_is_around_it_too() {
    // The card is not what has the focus, the field in it is.
    let mut rt = runtime(Ask::Field);
    tab(&mut rt);
    assert!(lit_now(&mut rt), "the field has it");

    struct Q;
    fn ask(_: &Q, cx: &Cx) -> El<Q> {
        let flags = [
            cx.is_focused("name"),
            cx.is_focused("card"),
            cx.focus_within("name"),
            cx.focus_within("card"),
            cx.focus_within("other"),
            cx.is_focused("missing"),
        ];
        let said: String = flags.iter().map(|&f| if f { 'y' } else { 'n' }).collect();
        col()
            .key("card")
            .child(text(said).key("said"))
            .child(text_field("name").w(100.0))
    }
    let mut rt = Runtime::new(Q, ask, (200.0, 100.0), 1.0, false);
    let said = |rt: &mut Runtime<Q>| {
        let tree = rt.tree();
        fn find(v: &serde_json::Value) -> Option<String> {
            if v["key"] == "said" {
                return v["text"].as_str().map(str::to_string);
            }
            v["children"].as_array()?.iter().find_map(find)
        }
        find(&tree).unwrap()
    };
    assert_eq!(said(&mut rt), "nnnnnn");
    rt.focus("name");
    assert_eq!(
        said(&mut rt),
        "ynyynn",
        "within the field and the card around it"
    );
}

#[test]
fn the_view_runs_again_only_for_an_answer_that_changed() {
    // Asks nothing: moving the focus never runs it.
    let mut rt = runtime(Ask::Nothing);
    rt.frame();
    let runs = rt.stats().views_run;
    tab(&mut rt);
    tab(&mut rt);
    tab(&mut rt);
    rt.frame();
    assert_eq!(rt.stats().views_run, runs, "it did not ask");

    // Asks about the field: the focus going between the others does not run it.
    let mut rt = runtime(Ask::Field);
    rt.frame();
    let runs = rt.stats().views_run;
    rt.focus("other");
    rt.frame();
    rt.focus("button");
    rt.frame();
    assert_eq!(rt.stats().views_run, runs, "the answer was no, and is");
    rt.focus("name");
    rt.frame();
    assert_eq!(rt.stats().views_run, runs + 1, "now it is yes");
    rt.focus("name");
    rt.frame();
    assert_eq!(
        rt.stats().views_run,
        runs + 1,
        "the same focus is no change"
    );
    rt.focus("other");
    rt.frame();
    assert_eq!(rt.stats().views_run, runs + 2, "and no again");
}

#[test]
fn a_field_that_goes_takes_the_focus_and_the_styling_with_it() {
    let mut rt = runtime(Ask::Within);
    tab(&mut rt);
    assert!(lit_now(&mut rt));
    rt.update(|s, _| s.show_name = false);
    rt.frame();
    assert_eq!(rt.focused(), None);
    assert!(
        !lit_now(&mut rt),
        "the card is not lit for a field that is not there"
    );
}

#[test]
fn a_row_of_a_long_list_can_ask_too() {
    struct Rows;
    fn rows(_: &Rows, _: &Cx) -> El<Rows> {
        col().h_full().child(list(
            "l",
            20,
            |i| format!("row{i}"),
            |_: &Rows, cx: &Cx, i| {
                let on = cx.is_focused(&format!("row{i}"));
                el().key(format!("row{i}"))
                    .h(20.0)
                    .focusable()
                    .fill(if on { lit() } else { dim() })
            },
        ))
    }
    let mut rt = Runtime::new(Rows, rows, (100.0, 100.0), 1.0, false);
    let lit_rows = |rt: &mut Runtime<Rows>| count(rt.frame(), lit());
    assert_eq!(lit_rows(&mut rt), 0);
    assert!(rt.focus("row2"));
    assert_eq!(lit_rows(&mut rt), 1);
    assert!(rt.focus("row3"));
    assert_eq!(lit_rows(&mut rt), 1, "one at a time");
    rt.blur();
    assert_eq!(lit_rows(&mut rt), 0);
}
