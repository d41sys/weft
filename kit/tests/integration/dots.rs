//! What is drawn with dots: the plots of a metric card are read by pointer and keys, the globe
//! turns to a pin and rests, and nothing of it runs the view while it only moves.

use crate::common;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::{focused, has, key, node, rect};
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    AiMascot, DotColumns, DotGlobe, GeoPin, GeoPoint, GlobeModel, MascotLook, MascotState,
    MetricCard, Spinner, SpinnerVariant, StippleShape, TrendPlot,
};

const VALUES: [f64; 5] = [3.0, 5.0, 4.0, 8.0, 6.0];

#[derive(Default)]
struct Ui {
    line: Option<usize>,
    bar: Option<usize>,
    globe: GlobeModel,
    pin: Option<String>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .w(400.0)
        .child(
            MetricCard::new("card", "Price", VALUES[s.line.unwrap_or(4)])
                .canvas(
                    TrendPlot::new("line", "Price", VALUES)
                        .active(s.line)
                        .on_hover(|s: &mut Ui, _, i| s.line = i)
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            DotColumns::new("bars", "Runs", VALUES)
                .active(s.bar)
                .on_hover(|s: &mut Ui, _, i| s.bar = i)
                .build(cx),
        )
        .child(
            DotGlobe::new("globe", "Regions", &s.globe, |s: &mut Ui| &mut s.globe)
                .pins([
                    GeoPin::new("near", "Accra", 5.6, -0.2),
                    GeoPin::new("far", "Suva", -18.1, 178.4),
                ])
                .selected(s.pin.clone())
                .on_select(|s: &mut Ui, _, id| s.pin = Some(id))
                .size(200.0)
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (400.0, 900.0), 1.0, false);
    rt.advance(1.0);
    rt
}

#[test]
fn a_plot_is_read_with_the_arrow_keys_and_let_go_with_escape() {
    let mut rt = runtime();
    assert!(rt.focus("line"));
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(rt.state().line, Some(3), "back from the last value");
    key(&mut rt, "Home");
    assert!(
        key(&mut rt, "ArrowLeft"),
        "the first value is the end of it"
    );
    assert_eq!(rt.state().line, Some(0));
    key(&mut rt, "Escape");
    assert_eq!(rt.state().line, None);
    assert!(!key(&mut rt, "Escape"), "with nothing read it is not taken");
}

#[test]
fn a_tool_steps_and_sets_the_value_a_plot_is_read_at() {
    let mut rt = runtime();
    let ask = |rt: &mut Runtime<Ui>, action, data| {
        let target_node = NodeId(node(rt, "bars")["id"].as_u64().unwrap());
        rt.a11y_action(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node,
            data,
        });
        rt.advance(0.02);
        rt.state().bar
    };
    assert_eq!(ask(&mut rt, Action::Decrement, None), Some(3));
    assert_eq!(ask(&mut rt, Action::Increment, None), Some(4));
    assert_eq!(ask(&mut rt, Action::Increment, None), Some(4), "the end");
    let first = Some(ActionData::NumericValue(1.0));
    assert_eq!(ask(&mut rt, Action::SetValue, first), Some(0));
    let past = Some(ActionData::NumericValue(99.0));
    assert_eq!(ask(&mut rt, Action::SetValue, past), Some(4));
}

#[test]
fn the_pointer_reads_the_value_it_is_over_until_it_leaves() {
    let mut rt = runtime();
    let bars = rect(&mut rt, "bars");
    rt.pointer_move(bars.x + bars.w * 0.5, bars.y + 20.0);
    assert_eq!(rt.state().bar, Some(2));
    let line = rect(&mut rt, "line");
    rt.pointer_move(line.x + 2.0, line.y + 20.0);
    assert_eq!((rt.state().bar, rt.state().line), (None, Some(0)));
    rt.pointer_leave();
    assert_eq!(rt.state().line, None);
}

#[test]
fn a_canvas_fills_the_card_and_the_words_keep_equal_room() {
    let mut rt = runtime();
    let (card, line) = (rect(&mut rt, "card"), rect(&mut rt, "line"));
    assert_eq!(line.x - card.x, 1.0, "up to the line round the card");
    assert_eq!(card.y + card.h - (line.y + line.h), 1.0);
    let number = rect(&mut rt, "card:number");
    assert_eq!(number.x - card.x, 21.0);
}

#[test]
fn a_pin_on_the_far_side_comes_to_the_front_and_the_globe_rests() {
    let mut rt = runtime();
    assert_eq!(rt.timer_delay(), None, "at rest it asks for nothing");
    assert!(rt.focus("globe:pin-near"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().pin.as_deref(), Some("far"));
    assert_eq!(focused(&rt), "globe:pin-far");
    for _ in 0..240 {
        rt.advance(1.0 / 60.0);
    }
    assert!(!rt.state().globe.is_turning());
    assert_eq!(rt.state().globe.facing(), GeoPoint::new(-18.1, 178.4));
    let (globe, pin) = (rect(&mut rt, "globe"), rect(&mut rt, "globe:pin-far"));
    let off = (pin.x + pin.w * 0.5) - (globe.x + globe.w * 0.5);
    assert!(off.abs() < 0.5, "in the middle of the ball: {off}");
    assert!(has(&node(&mut rt, "globe:pin-far"), "selected"));
    assert_eq!(rt.timer_delay(), None);
}

/// Drags the globe to the left in ten frames, holds it for `held` more, and lets go: whether it
/// rolls on.
fn rolls(rt: &mut Runtime<Ui>, held: usize) -> bool {
    let b = rect(rt, "globe");
    let (x, y) = (b.x + b.w * 0.5, b.y + b.h * 0.8);
    rt.pointer_down(x, y);
    for i in 1..=10 {
        rt.pointer_move(x - 6.0 * i as f32, y);
        rt.advance(1.0 / 60.0);
    }
    for _ in 0..held {
        rt.advance(1.0 / 60.0);
    }
    rt.pointer_up(x - 60.0, y);
    assert_ne!(rt.state().globe.facing().lon, 0.0, "it was dragged");
    rt.state().globe.is_turning()
}

#[test]
fn a_globe_rolls_on_only_from_a_drag_let_go_while_it_moves() {
    assert!(rolls(&mut runtime(), 0));
    let mut rt = runtime();
    assert!(!rolls(&mut rt, 30), "held still first");
    assert_eq!(rt.timer_delay(), None);
    let mut rt = runtime();
    rt.set_reduced_motion(true);
    assert!(!rolls(&mut rt, 0), "reduced motion");
}

#[test]
fn reduced_motion_puts_the_globe_where_it_was_going() {
    let mut rt = runtime();
    rt.set_reduced_motion(true);
    rt.update(|s, _| s.globe.turn_to(GeoPoint::new(35.0, 139.0)));
    rt.advance(0.02);
    rt.advance(0.02);
    assert_eq!(rt.state().globe.facing(), GeoPoint::new(35.0, 139.0));
}

#[test]
fn dots_move_without_running_the_view() {
    fn moving(_: &(), cx: &Cx) -> El<()> {
        col()
            .child(
                Spinner::new("spinner", "Uploading")
                    .variant(SpinnerVariant::PixelRise)
                    .build(cx),
            )
            .child(
                AiMascot::new("cat", "Assistant")
                    .look(MascotLook::Stipple(StippleShape::Cat))
                    .state(MascotState::Thinking)
                    .build(cx),
            )
    }
    let mut rt = Runtime::new((), moving, (200.0, 200.0), 1.0, false);
    rt.frame();
    let runs = rt.stats().views_run;
    for _ in 0..20 {
        rt.advance(0.1);
        rt.frame();
    }
    assert!(rt.is_animating());
    assert_eq!(rt.stats().views_run, runs);
}
