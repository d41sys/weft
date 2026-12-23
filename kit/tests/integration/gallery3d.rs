//! The parts of `gallery3d`: what a person sees and can do with them.

use weft::{Cx, El, KeyEvent, Runtime, col, el, text};
use weft_kit::{
    Coin3d, CordModel, CoverFlow, Cube3d, CubeModel, Dice3d, FlipCard, Hotspots, Orbit, PanModel,
    PanoramaView, PullCord, TossModel,
};

struct Ui {
    orbit: Orbit,
    cube: CubeModel,
    turned: bool,
    toss: TossModel,
    heads: bool,
    cord: CordModel,
    on: bool,
    pan: PanModel,
    spot: Option<usize>,
    said: Vec<usize>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let items = ["One", "Two", "Three"]
        .map(|n| (n.to_string(), el().size(60.0, 60.0)))
        .into();
    let faces =
        ["Front", "Right", "Rear", "Left", "Top", "Bottom"].map(|n| (n.to_string(), text(n)));
    col()
        .child(
            CoverFlow::new("flow", "Covers", items, &s.orbit, |s: &mut Ui| &mut s.orbit)
                .size(300.0, 100.0)
                .item_size(60.0, 60.0)
                .on_change(|s: &mut Ui, _, i| s.said.push(i))
                .build(cx),
        )
        .child(
            Cube3d::new("cube", "Box", faces, &s.cube, |s: &mut Ui| &mut s.cube)
                .size(80.0, 80.0)
                .build(cx),
        )
        .child(
            FlipCard::new(
                "card",
                "Pass",
                ["Face".into(), "Code".into()],
                text("Day pass").w(120.0).h(40.0),
                text("4815"),
            )
            .turned(s.turned)
            .on_flip(|s: &mut Ui, _, on| s.turned = on)
            .build(cx),
        )
        .child(
            Coin3d::new(
                "coin",
                "Toss",
                s.heads,
                ["Heads".into(), "Tails".into()],
                "In the air",
                &s.toss,
                |s: &mut Ui| &mut s.toss,
            )
            .size(40.0)
            .on_toss(|s: &mut Ui, _| {
                s.heads = false;
                s.toss.toss();
            })
            .build(cx),
        )
        .child(
            Dice3d::new("dice", "Dice", [0, 9], "Rolling", &s.toss, |s: &mut Ui| {
                &mut s.toss
            })
            .size(40.0)
            .build(cx),
        )
        .child(
            PullCord::new("cord", "Lamp", s.on, &s.cord, |s: &mut Ui| &mut s.cord)
                .length(30.0)
                .on_toggle(|s: &mut Ui, _, on| s.on = on)
                .build(cx),
        )
        .child(
            PanoramaView::new(
                "pan",
                "Bay",
                &weft::Picture::from_rgba(1, 1, vec![0; 4]),
                4.0,
                &s.pan,
                |s: &mut Ui| &mut s.pan,
            )
            .size(200.0, 50.0)
            .build(cx),
        )
        .child(
            Hotspots::new("spots", "Map", el().size(200.0, 100.0), 200.0, 100.0)
                .spot("Camp", 1.0, f32::NAN, text("Water"))
                .open(s.spot)
                .on_open(|s: &mut Ui, _, i| s.spot = i)
                .build(cx),
        )
}

fn app() -> Runtime<Ui> {
    let ui = Ui {
        orbit: Orbit::new(0),
        cube: CubeModel::default(),
        turned: false,
        toss: TossModel::default(),
        heads: true,
        cord: CordModel::default(),
        on: false,
        pan: PanModel::default(),
        spot: None,
        said: Vec::new(),
    };
    let mut rt = Runtime::new(ui, view, (400.0, 1100.0), 1.0, false);
    rt.frame();
    rt
}

/// Every node an assistive tool is told of, as (name, value).
fn told(rt: &mut Runtime<Ui>) -> Vec<(String, String)> {
    fn walk(n: &serde_json::Value, out: &mut Vec<(String, String)>) {
        let word = |k: &str| n[k].as_str().unwrap_or_default().to_string();
        out.push((word("name"), word("value")));
        for child in n["children"].as_array().into_iter().flatten() {
            walk(child, out);
        }
    }
    rt.frame();
    rt.set_a11y_active(true);
    let mut out = Vec::new();
    walk(&rt.a11y_json().expect("a tree"), &mut out);
    out
}

fn value(rt: &mut Runtime<Ui>, name: &str) -> String {
    told(rt)
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("`{name}` is told"))
        .1
}

fn names(rt: &mut Runtime<Ui>) -> Vec<String> {
    told(rt).into_iter().map(|(n, _)| n).collect()
}

fn key(rt: &mut Runtime<Ui>, name: &str) {
    rt.key_down(&KeyEvent::new(name));
}

#[test]
fn keys_turn_a_row_and_its_value_names_what_is_in_front() {
    let mut rt = app();
    rt.focus("flow");
    key(&mut rt, "ArrowRight");
    assert_eq!(value(&mut rt, "Covers"), "Two");
    key(&mut rt, "End");
    assert_eq!(value(&mut rt, "Covers"), "Three");
    key(&mut rt, "ArrowRight");
    assert_eq!(value(&mut rt, "Covers"), "Three", "a row has ends");
    key(&mut rt, "Home");
    assert_eq!(rt.state().said, [1, 2, 0]);
}

#[test]
fn a_cube_turns_by_the_arrows_and_says_which_face_is_up() {
    let mut rt = app();
    rt.focus("cube");
    key(&mut rt, "ArrowLeft");
    assert_eq!(value(&mut rt, "Box"), "Left");
    key(&mut rt, "ArrowUp");
    assert_eq!(value(&mut rt, "Box"), "Top");
    key(&mut rt, "Home");
    assert_eq!(value(&mut rt, "Box"), "Front");
}

#[test]
fn a_card_turns_on_enter_and_hides_the_side_that_is_away() {
    let mut rt = app();
    assert_eq!(value(&mut rt, "Pass"), "Face");
    assert!(!names(&mut rt).contains(&"4815".into()));
    rt.focus("card");
    key(&mut rt, "Enter");
    assert_eq!(value(&mut rt, "Pass"), "Code");
    assert!(names(&mut rt).contains(&"4815".into()));
    assert!(!names(&mut rt).contains(&"Day pass".into()));
}

#[test]
fn a_coin_is_in_the_air_until_it_lands_on_what_was_decided() {
    let mut rt = app();
    assert_eq!(value(&mut rt, "Toss"), "Heads");
    rt.press_key("coin");
    assert_eq!(value(&mut rt, "Toss"), "In the air");
    assert_eq!(value(&mut rt, "Dice"), "Rolling");
    rt.advance(2.0);
    assert_eq!(value(&mut rt, "Toss"), "Tails");
    assert_eq!(value(&mut rt, "Dice"), "1 · 6", "values are held to a die");
    assert!(!rt.state().toss.is_tossing());
}

#[test]
fn a_cord_and_a_pin_are_switches_for_the_keys() {
    let mut rt = app();
    rt.focus("cord");
    key(&mut rt, " ");
    assert!(rt.state().on);
    rt.frame();
    let lamp = rt.tree().to_string();
    assert!(lamp.contains(r#""checked":true"#));
    rt.focus("spots:pin:0");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().spot, Some(0));
    rt.advance(0.5);
    assert!(names(&mut rt).contains(&"Water".into()));
    key(&mut rt, "Escape");
    assert_eq!(rt.state().spot, None);
}

#[test]
fn a_panorama_goes_all_the_way_round() {
    let mut rt = app();
    rt.focus("pan");
    key(&mut rt, "ArrowLeft");
    assert_eq!(value(&mut rt, "Bay"), "345°");
    key(&mut rt, "Home");
    assert_eq!(value(&mut rt, "Bay"), "0°");
}
