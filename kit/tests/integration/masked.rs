//! The parts of `masked`: what a person sees and can do with them.

use crate::common;

use common::{focused, has, key, node, rect};
use weft::{Cx, El, KeyEvent, Mods, Runtime, col};
use weft_kit::{
    AddressField, AutoWidthInput, CardField, CardLabels, CardModel, CardPart, ExpandingSearch,
    ExpandingSearchLabels, ExpandingSearchModel, InputMask, LimitLabels, LimitedTextArea,
    MaskedInput, MaskedModel, NumberModel, PhoneField, PhoneModel, ScrubNumber, Suggestion,
    TokenInput, TokenInputModel, Trigger, Unit, UnitInput, UnitModel,
};

#[derive(Default)]
struct App {
    view: Option<View>,
    date: MaskedModel,
    card: CardModel,
    phone: PhoneModel,
    ip: MaskedModel,
    width: Option<UnitModel>,
    x: Option<NumberModel>,
    title: String,
    search: ExpandingSearchModel,
    tokens: TokenInputModel,
    bio: String,
}

fn labels() -> CardLabels {
    CardLabels {
        group: "Card".into(),
        number: "Number".into(),
        expiry: "Expiry".into(),
        code: "Code".into(),
        expiry_template: "MM/YY".into(),
        bad_number: "Bad number".into(),
        bad_expiry: "Bad expiry".into(),
        bad_code: "Bad code".into(),
    }
}

type View = fn(&App, &Cx) -> El<App>;

fn root(s: &App, cx: &Cx) -> El<App> {
    let view = s.view.expect("set by run");
    col().w(420.0).pad(12.0).gap(8.0).child(view(s, cx))
}

fn run(view: View, mut state: App) -> Runtime<App> {
    state.view = Some(view);
    let mut rt = Runtime::new(state, root, (460.0, 420.0), 1.0, false);
    rt.frame();
    rt
}

fn value(rt: &mut Runtime<App>, k: &str) -> String {
    node(rt, k)["value"].as_str().unwrap_or("").to_string()
}

fn caret(rt: &mut Runtime<App>, k: &str) -> usize {
    rt.selection_of(k).expect("a field").head
}

fn press(rt: &mut Runtime<App>, k: &str) {
    let r = rect(rt, k);
    rt.pointer_down(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.pointer_up(r.x + r.w / 2.0, r.y + r.h / 2.0);
    rt.frame();
}

fn typed(rt: &mut Runtime<App>, text: &str) {
    for c in text.chars() {
        rt.type_text(&c.to_string());
        rt.frame();
    }
}

fn tap(rt: &mut Runtime<App>, name: &str) {
    key(rt, name);
    rt.frame();
}

fn date_field(s: &App, cx: &Cx) -> El<App> {
    MaskedInput::new("date", "Date", InputMask::new("99/99/9999"))
        .error("Not a date")
        .bind(&s.date, |s: &mut App| &mut s.date)
        .build(cx)
}

#[test]
fn a_masked_field_writes_its_literals_and_keeps_the_caret() {
    let mut rt = run(date_field, App::default());
    rt.focus("date:input");
    typed(&mut rt, "2312");
    assert_eq!(value(&mut rt, "date:input"), "23/12");
    assert_eq!(caret(&mut rt, "date:input"), 5);
    // In the middle: the caret stays by what was typed.
    for _ in 0..3 {
        tap(&mut rt, "ArrowLeft");
    }
    assert_eq!(caret(&mut rt, "date:input"), 2);
    typed(&mut rt, "0");
    assert_eq!(value(&mut rt, "date:input"), "23/01/2");
    assert_eq!(caret(&mut rt, "date:input"), 4);
    // Backspace over the literal takes the digit before it.
    tap(&mut rt, "Backspace");
    tap(&mut rt, "Backspace");
    assert_eq!(value(&mut rt, "date:input"), "21/2");
    assert_eq!(caret(&mut rt, "date:input"), 1);
}

#[test]
fn a_paste_is_shaped_and_a_refusal_lasts_until_typing() {
    let mut rt = run(date_field, App::default());
    rt.focus("date:input");
    rt.paste_text("23.12.20");
    rt.frame();
    assert_eq!(value(&mut rt, "date:input"), "23/12/20");
    assert_eq!(caret(&mut rt, "date:input"), 8);
    rt.update(|s, _| s.date.refuse());
    rt.frame();
    assert!(rt.rect_of("date:error").is_some());
    assert!(has(&node(&mut rt, "date:input"), "invalid"));
    typed(&mut rt, "2");
    rt.advance(1.0);
    rt.frame();
    assert!(rt.rect_of("date:error").is_none());
    assert!(!has(&node(&mut rt, "date:input"), "invalid"));
}

fn card_field(s: &App, cx: &Cx) -> El<App> {
    CardField::new("card", labels())
        .today(2026, 12)
        .bind(&s.card, |s: &mut App| &mut s.card)
        .build(cx)
}

#[test]
fn a_card_hands_the_focus_on_and_back() {
    let mut rt = run(card_field, App::default());
    rt.focus("card:number");
    typed(&mut rt, "4111111111111111");
    assert_eq!(rt.state().card.number(), "4111 1111 1111 1111");
    assert_eq!(focused(&rt), "card:expiry");
    typed(&mut rt, "4");
    assert_eq!(
        rt.state().card.expiry(),
        "04",
        "a month of one digit is filled"
    );
    typed(&mut rt, "30");
    assert_eq!(rt.state().card.expiry(), "04/30");
    assert_eq!(focused(&rt), "card:code");
    tap(&mut rt, "Backspace");
    assert_eq!(focused(&rt), "card:expiry", "an empty part hands back");
    assert_eq!(rt.state().card.expiry(), "04/30", "and takes nothing");
    assert_eq!(caret(&mut rt, "card:expiry"), 5);
}

#[test]
fn a_card_of_another_kind_is_grouped_its_way_and_refused_by_part() {
    let mut rt = run(card_field, App::default());
    rt.focus("card:number");
    typed(&mut rt, "3782822");
    assert_eq!(rt.state().card.number(), "3782 822");
    assert_eq!(caret(&mut rt, "card:number"), 8);
    typed(&mut rt, "46310005");
    assert_eq!(rt.state().card.number(), "3782 822463 10005");
    assert_eq!(focused(&rt), "card:expiry");
    let ok = rt.update(|s, _| s.card.submit(&weft_kit::card_kinds(), None));
    rt.frame();
    assert!(!ok);
    assert_eq!(rt.state().card.refused(), Some(CardPart::Expiry));
    assert!(rt.rect_of("card:error").is_some());
    typed(&mut rt, "1");
    assert_eq!(rt.state().card.refused(), None);
}

fn phone_field(s: &App, cx: &Cx) -> El<App> {
    PhoneField::new("phone", "Phone", "Country")
        .bind(&s.phone, |s: &mut App| &mut s.phone)
        .build(cx)
}

#[test]
fn a_pasted_international_number_chooses_its_country() {
    let mut rt = run(
        phone_field,
        App {
            phone: PhoneModel::new("US"),
            ..App::default()
        },
    );
    rt.focus("phone:input");
    rt.paste_text("+34 612 345 678");
    rt.frame();
    assert_eq!(rt.state().phone.country(), "ES");
    assert_eq!(value(&mut rt, "phone:input"), "612 345 678");
    // The list is walked by keys, and a choice regroups the number.
    press(&mut rt, "phone:country");
    assert_eq!(
        node(&mut rt, "phone:country")["name"].as_str(),
        Some("Country, ES +34")
    );
    rt.advance(0.5);
    rt.frame();
    tap(&mut rt, "Home");
    tap(&mut rt, "Enter");
    assert_eq!(rt.state().phone.country(), "US");
    assert_eq!(value(&mut rt, "phone:input"), "(612) 345-678");
}

#[test]
fn a_phone_number_is_shown_whole_and_keeps_a_zero_that_a_deletion_brought_forward() {
    let digits = |rt: &mut Runtime<App>| -> String {
        value(rt, "phone:input")
            .chars()
            .filter(char::is_ascii_digit)
            .collect()
    };
    // Nine digits in a country whose numbers have eight, and then digits that fit.
    for (number, left) in [("902345678", "02345678"), ("90234567", "0234567")] {
        let mut phone = PhoneModel::new("SG");
        phone.set_number(number);
        let mut rt = run(
            phone_field,
            App {
                phone,
                ..App::default()
            },
        );
        assert_eq!(digits(&mut rt), number);
        rt.focus("phone:input");
        tap(&mut rt, "Home");
        tap(&mut rt, "Delete");
        assert_eq!(digits(&mut rt), left, "{number}");
    }
}

#[test]
fn an_address_takes_only_what_an_address_has() {
    let mut rt = run(
        |s, cx| {
            AddressField::new("ip", "Address")
                .prefix(true)
                .versions("v4", "v6")
                .bind(&s.ip, |s: &mut App| &mut s.ip)
                .build(cx)
        },
        App::default(),
    );
    rt.focus("ip:input");
    typed(&mut rt, "10x.0, 0.1/8");
    assert_eq!(rt.state().ip.text(), "10.0.0.1/8");
    assert!(rt.tree().to_string().contains("v4"));
}

fn unit_field(s: &App, cx: &Cx) -> El<App> {
    let model = s.width.clone().expect("set");
    UnitInput::new(
        "width",
        "Width",
        [Unit::new("px", "px"), Unit::new("rem", "rem").decimals(2)],
    )
    .convert(|v, from, _| if from == "px" { v / 16.0 } else { v * 16.0 })
    .bind(&model, |s: &mut App| s.width.as_mut().expect("set"))
    .build(cx)
}

#[test]
fn a_unit_switch_converts_and_the_keys_step_in_it() {
    let mut rt = run(
        unit_field,
        App {
            width: Some(UnitModel::new(24.0, "px")),
            ..App::default()
        },
    );
    press(&mut rt, "width:unit");
    let m = rt.state().width.clone().unwrap();
    assert_eq!((m.value(), m.unit()), (1.5, "rem"));
    assert_eq!(value(&mut rt, "width:field"), "1.50");
    rt.focus("width:field");
    tap(&mut rt, "ArrowUp");
    assert_eq!(rt.state().width.as_ref().unwrap().value(), 2.5);
}

#[test]
fn a_scrubbed_number_steps_by_drag_and_keys_coarse_and_fine() {
    let mut rt = run(
        |s, cx| {
            let model = s.x.clone().expect("set");
            ScrubNumber::new("x", "X")
                .range(0.0, 1000.0)
                .decimals(1)
                .bind(&model, |s: &mut App| s.x.as_mut().expect("set"))
                .build(cx)
        },
        App {
            x: Some(NumberModel::new(100.0)),
            ..App::default()
        },
    );
    let x = |rt: &Runtime<App>| rt.state().x.as_ref().unwrap().value();
    for (mods, by) in [
        (Mods::default(), 10.0),
        (
            Mods {
                shift: true,
                ..Mods::default()
            },
            100.0,
        ),
        (
            Mods {
                alt: true,
                ..Mods::default()
            },
            1.0,
        ),
    ] {
        let from = x(&rt);
        let r = rect(&mut rt, "x:scrub");
        let (px, py) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        rt.pointer_down_with(px, py, 1, mods);
        rt.pointer_move(px + 40.0, py);
        rt.frame();
        rt.pointer_up(px + 40.0, py);
        rt.frame();
        assert_eq!(x(&rt), from + by);
    }
    rt.focus("x:field");
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    rt.frame();
    assert_eq!(x(&rt), 201.0);
    rt.select_all();
    typed(&mut rt, "7");
    tap(&mut rt, "Enter");
    assert_eq!(x(&rt), 7.0);
}

#[test]
fn an_auto_width_field_grows_with_its_text_up_to_its_limit() {
    let mut rt = run(
        |s, cx| {
            col().align(weft::Align::Start).child(
                AutoWidthInput::new("title", "Title", s.title.clone())
                    .max_width(200.0)
                    .on_change(|s: &mut App, _, v| s.title = v)
                    .build(cx),
            )
        },
        App::default(),
    );
    let empty = rect(&mut rt, "title").w;
    rt.focus("title:input");
    typed(&mut rt, "A longer title");
    let grown = rect(&mut rt, "title").w;
    assert!(grown > empty + 40.0, "{empty} {grown}");
    typed(&mut rt, &" and longer".repeat(8));
    assert!(rect(&mut rt, "title").w < 240.0);
}

#[test]
fn a_search_opens_to_a_field_and_closes_when_left_empty() {
    let mut rt = run(
        |s, cx| {
            ExpandingSearch::new(
                "find",
                ExpandingSearchLabels {
                    search: "Search".into(),
                    clear: "Clear".into(),
                    placeholder: "Search".into(),
                },
            )
            .bind(&s.search, |s: &mut App| &mut s.search)
            .build(cx)
        },
        App::default(),
    );
    press(&mut rt, "find:open");
    rt.advance(1.0);
    rt.frame();
    assert_eq!(focused(&rt), "find:input");
    assert!(rect(&mut rt, "find").w > 200.0);
    typed(&mut rt, "ab");
    tap(&mut rt, "Escape");
    assert_eq!(rt.state().search.text(), "");
    assert!(rt.state().search.is_open(), "the first Escape only empties");
    tap(&mut rt, "Escape");
    assert!(!rt.state().search.is_open());
    rt.advance(1.0);
    rt.frame();
    assert_eq!(focused(&rt), "find:open");
    assert!(rect(&mut rt, "find").w < 40.0);
}

#[test]
fn a_token_is_picked_by_its_trigger_and_goes_whole() {
    let mut rt = run(
        |s, cx| {
            TokenInput::new(
                "subject",
                "Subject",
                "Variables",
                "No match",
                [Trigger::new('{')],
                |_| vec![Suggestion::new("name").mark("var", "name").text("{name}")],
            )
            .bind(&s.tokens, |s: &mut App| &mut s.tokens)
            .build(cx)
        },
        App::default(),
    );
    rt.focus("subject:input");
    typed(&mut rt, "Hi {na");
    assert!(rt.rect_of("subject:input:suggest:popup").is_some());
    tap(&mut rt, "Enter");
    assert_eq!(rt.state().tokens.text(), "Hi {name}");
    assert_eq!(rt.state().tokens.tokens().len(), 1);
    assert_eq!(rt.state().tokens.filled(|_| "Ada".into()), "Hi Ada");
    tap(&mut rt, "Backspace");
    assert_eq!(rt.state().tokens.text(), "Hi ");
    assert!(rt.state().tokens.tokens().is_empty());
}

#[test]
fn a_limit_warns_near_and_past_it_without_stopping_the_typing() {
    let mut rt = run(
        |s, cx| {
            LimitedTextArea::new(
                "bio",
                "About",
                s.bio.clone(),
                10,
                LimitLabels {
                    near: "{n} left".into(),
                    over: "{n} too many".into(),
                },
            )
            .on_change(|s: &mut App, _, v| s.bio = v)
            .build(cx)
        },
        App::default(),
    );
    rt.focus("bio:area");
    typed(&mut rt, "12345678");
    assert!(!rt.tree().to_string().contains("left"));
    typed(&mut rt, "9");
    assert!(rt.tree().to_string().contains("1 left"));
    typed(&mut rt, "012");
    assert_eq!(rt.state().bio.len(), 12);
    assert!(rt.tree().to_string().contains("2 too many"));
    assert!(has(&node(&mut rt, "bio:area"), "invalid"));
}

#[test]
fn bad_values_do_not_panic() {
    run(
        |_, cx| {
            col()
                .child(
                    AutoWidthInput::new("a", "A", "x")
                        .min_width(f32::NAN)
                        .build(cx),
                )
                .child(
                    MaskedInput::new("b", "B", InputMask::new(""))
                        .value("zz")
                        .build(cx),
                )
                .child(UnitInput::new("c", "C", []).build(cx))
                .child(
                    ScrubNumber::new("d", "D")
                        .range(f64::NAN, f64::INFINITY)
                        .build(cx),
                )
                .child(PhoneField::new("e", "E", "F").countries([]).build(cx))
                .child(CardField::new("g", labels()).kinds([]).build(cx))
        },
        App::default(),
    );
}
