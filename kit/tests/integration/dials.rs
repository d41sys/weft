//! The parts of `dials`: what a person sees and can do with them.

use crate::common;

use common::{focused, has, key, node, rect};
use weft::{Color, ColorExt, Cx, Direction, El, Runtime, col};
use weft_kit::{
    AngleSlider, ArcSlider, BalanceSlider, BandsModel, ColorScale, Compass, CubicBezier,
    CurveEditor, CurveLabels, CurveModel, Equalizer, HistogramSlider, Hsv, JoyPad, MeterModel,
    NamedColor, PadModel, PeakMeter, RangeSliderModel, RulerModel, RulerSlider, ScrubSlider,
    ShadeModel, ShadeWheel, SliderModel, StepSlider, StepStop, SwatchGrid, TimelineModel,
    TimelineScrubber, TrimSlider, WaveSlider, XyPad,
};

fn run<S: 'static>(state: S, view: fn(&S, &Cx) -> El<S>) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, (700.0, 700.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.advance(1.0);
    rt
}

fn hit<S: 'static>(rt: &mut Runtime<S>, name: &str) -> bool {
    let taken = key(rt, name);
    rt.advance(1.0);
    taken
}

fn value<S: 'static>(rt: &mut Runtime<S>, key: &str) -> f64 {
    node(rt, key)["now"].as_f64().unwrap_or(f64::NAN)
}

fn words<S: 'static>(rt: &mut Runtime<S>, key: &str) -> String {
    node(rt, key)["value"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// Presses at `from` shares of the element's box, moves to `to`, and keeps the button down.
fn grab<S: 'static>(
    rt: &mut Runtime<S>,
    key: &str,
    from: (f32, f32),
    to: (f32, f32),
) -> (f32, f32) {
    let r = rect(rt, key);
    rt.pointer_down(r.x + r.w * from.0, r.y + r.h * from.1);
    rt.advance(0.1);
    let at = (r.x + r.w * to.0, r.y + r.h * to.1);
    rt.pointer_move(at.0, at.1);
    rt.advance(0.1);
    at
}

fn release<S: 'static>(rt: &mut Runtime<S>, at: (f32, f32)) {
    rt.pointer_up(at.0, at.1);
    rt.advance(1.0);
}

fn scrub(s: &SliderModel, cx: &Cx) -> El<SliderModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        ScrubSlider::new("v", "Volume")
            .step(5.0)
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_dragged_pill_holds_its_value_outside_its_box_and_escape_puts_it_back() {
    let mut rt = run(SliderModel::new(20.0), scrub);
    let at = grab(&mut rt, "v", (0.5, 0.5), (3.0, 8.0));
    assert_eq!(value(&mut rt, "v"), 100.0);
    assert!(rt.state().is_dragging());
    assert_eq!(focused(&rt), "v");
    assert!(hit(&mut rt, "Escape"));
    assert_eq!(value(&mut rt, "v"), 20.0);
    release(&mut rt, at);
    assert_eq!(value(&mut rt, "v"), 20.0);
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "PageUp");
    assert_eq!(value(&mut rt, "v"), 75.0);
    hit(&mut rt, "End");
    assert_eq!(value(&mut rt, "v"), 100.0);
}

#[test]
fn right_to_left_the_arrows_and_the_drag_are_mirrored() {
    let mut rt = run(SliderModel::new(50.0), scrub);
    rt.set_direction(Direction::Rtl);
    rt.advance(1.0);
    rt.focus("v");
    hit(&mut rt, "ArrowLeft");
    assert_eq!(value(&mut rt, "v"), 55.0);
    let at = grab(&mut rt, "v", (0.5, 0.5), (0.25, 0.5));
    release(&mut rt, at);
    assert_eq!(value(&mut rt, "v"), 75.0);
}

fn off(s: &SliderModel, cx: &Cx) -> El<SliderModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        ScrubSlider::new("v", "Volume")
            .disabled(true)
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_disabled_slider_says_so_and_does_not_move() {
    let mut rt = run(SliderModel::new(30.0), off);
    assert!(has(&node(&mut rt, "v"), "disabled"));
    let at = grab(&mut rt, "v", (0.1, 0.5), (0.9, 0.5));
    release(&mut rt, at);
    rt.focus("v");
    hit(&mut rt, "End");
    assert_eq!(rt.state().value(), 30.0);
}

fn balance(s: &SliderModel, cx: &Cx) -> El<SliderModel> {
    col()
        .size(700.0, 700.0)
        .pad(40.0)
        .child(BalanceSlider::new("b", "Balance").bind(s, |s| s).build(cx))
}

#[test]
fn a_balance_holds_at_the_middle() {
    let mut rt = run(SliderModel::new(60.0), balance);
    let track = rect(&mut rt, "b");
    let thumb = rect(&mut rt, "b:thumb");
    let y = thumb.y + thumb.h / 2.0;
    rt.pointer_down(thumb.x + thumb.w / 2.0, y);
    rt.pointer_move(track.x + track.w / 2.0 + 6.0, y);
    rt.advance(0.1);
    assert_eq!(rt.state().value(), 0.0);
    rt.pointer_up(track.x + track.w / 2.0 + 6.0, y);
}

fn histogram(s: &RangeSliderModel, cx: &Cx) -> El<RangeSliderModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        HistogramSlider::new("h", "From", "To", [1.0, f64::NAN, 9.0, 0.0])
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn the_handles_of_a_range_do_not_pass_each_other() {
    let mut rt = run(RangeSliderModel::new(20.0, 40.0), histogram);
    rt.focus("h:low");
    hit(&mut rt, "End");
    assert_eq!((rt.state().start(), rt.state().end()), (40.0, 40.0));
    rt.focus("h:high");
    hit(&mut rt, "PageUp");
    assert_eq!(value(&mut rt, "h:high"), 50.0);
}

fn ruler(s: &RulerModel, cx: &Cx) -> El<RulerModel> {
    col()
        .size(700.0, 700.0)
        .pad(40.0)
        .child(RulerSlider::new("r", "Weight").bind(s, |s| s).build(cx))
}

#[test]
fn a_ruler_pulled_left_goes_up_and_rests_on_a_mark() {
    let mut rt = run(RulerModel::new(50.0), ruler);
    let r = rect(&mut rt, "r");
    let y = r.y + r.h / 2.0;
    rt.pointer_down(r.x + 200.0, y);
    rt.advance(0.1);
    rt.pointer_move(r.x + 200.0 - 92.0, y);
    rt.advance(1.0);
    // Held still, then let go: no throw.
    rt.pointer_up(r.x + 200.0 - 92.0, y);
    rt.advance(1.0);
    assert_eq!(rt.state().value(), 60.0);
    hit(&mut rt, "ArrowDown");
    assert_eq!(rt.state().value(), 59.0);
}

fn steps(s: &SliderModel, cx: &Cx) -> El<SliderModel> {
    let stops = ["Low", "Middle", "High"].map(StepStop::new);
    col().size(700.0, 700.0).pad(40.0).child(
        StepSlider::new("s", "Level", stops)
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_step_slider_says_the_name_of_its_stop() {
    let mut rt = run(SliderModel::new(0.0), steps);
    rt.focus("s:thumb");
    hit(&mut rt, "ArrowRight");
    assert_eq!(words(&mut rt, "s:thumb"), "Middle");
    hit(&mut rt, "End");
    assert_eq!(words(&mut rt, "s:thumb"), "High");
}

fn bands(s: &BandsModel, cx: &Cx) -> El<BandsModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        Equalizer::new("e", "Bands", ["low", "mid", "high"])
            .spread(0.5)
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_dragged_band_bends_its_neighbours_from_where_they_were() {
    let mut rt = run(BandsModel::new([0.0, 0.0, 0.0]), bands);
    let cap = rect(&mut rt, "e:band0:cap");
    let x = cap.x + cap.w / 2.0;
    rt.pointer_down(x, cap.y + cap.h / 2.0);
    rt.advance(0.1);
    // Far above the box, and back down, and above again: no drift.
    rt.pointer_move(x + 300.0, -500.0);
    rt.pointer_move(x, cap.y + 40.0);
    rt.pointer_move(x, -500.0);
    rt.advance(0.1);
    assert_eq!(rt.state().values(), [12.0, 6.0, 3.0]);
    assert!(hit(&mut rt, "Escape"));
    assert_eq!(rt.state().values(), [0.0, 0.0, 0.0]);
    rt.pointer_up(x, 0.0);
    rt.focus("e:band2:cap");
    hit(&mut rt, "ArrowUp");
    assert_eq!(rt.state().values(), [0.0, 0.0, 0.5]);
}

fn easing(s: &CurveModel, cx: &Cx) -> El<CurveModel> {
    let labels = CurveLabels {
        name: "Easing".into(),
        first: "First".into(),
        second: "Second".into(),
        preview: "Preview".into(),
    };
    col().size(700.0, 700.0).pad(16.0).child(
        CurveEditor::new("c", labels, CubicBezier::LINEAR)
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn each_handle_of_a_curve_moves_by_the_arrows() {
    let mut rt = run(CurveModel::new(CubicBezier::LINEAR), easing);
    rt.focus("c:second");
    hit(&mut rt, "ArrowLeft");
    hit(&mut rt, "ArrowDown");
    let c = rt.state().curve();
    assert_eq!((c.x1, c.y1), (0.0, 0.0));
    assert!((c.x2 - 0.95).abs() < 1e-5 && (c.y2 - 0.95).abs() < 1e-5);
}

fn xy(s: &PadModel, cx: &Cx) -> El<PadModel> {
    col()
        .size(700.0, 700.0)
        .pad(40.0)
        .child(XyPad::new("p", "Across", "Up").bind(s, |s| s).build(cx))
}

#[test]
fn a_pad_takes_both_values_from_a_drag_and_from_the_arrows() {
    let mut rt = run(PadModel::new(50.0, 50.0), xy);
    let r = rect(&mut rt, "p:thumb");
    rt.pointer_down(r.x + 12.0, r.y + 12.0);
    rt.advance(0.1);
    rt.pointer_move(900.0, -90.0);
    rt.advance(0.1);
    assert_eq!((rt.state().x(), rt.state().y()), (100.0, 100.0));
    rt.pointer_up(900.0, -90.0);
    rt.advance(1.0);
    hit(&mut rt, "ArrowLeft");
    hit(&mut rt, "ArrowDown");
    assert_eq!((rt.state().x(), rt.state().y()), (99.0, 99.0));
    rt.focus("p:y");
    hit(&mut rt, "Home");
    assert_eq!(rt.state().y(), 0.0);
}

fn stick(s: &PadModel, cx: &Cx) -> El<PadModel> {
    col()
        .size(700.0, 700.0)
        .pad(40.0)
        .child(JoyPad::new("j", "Camera").bind(s, |s| s).build(cx))
}

#[test]
fn a_stick_stays_in_its_ring_and_goes_back_when_let_go() {
    let mut rt = run(PadModel::default(), stick);
    let at = grab(&mut rt, "j", (0.5, 0.5), (4.0, -3.0));
    let (x, y) = (rt.state().x(), rt.state().y());
    assert!(x > 0.0 && y > 0.0 && (x.hypot(y) - 1.0).abs() < 1e-6);
    release(&mut rt, at);
    assert_eq!((rt.state().x(), rt.state().y()), (0.0, 0.0));
    rt.focus("j:stick");
    hit(&mut rt, "ArrowUp");
    assert_eq!(rt.state().y(), 0.25);
    hit(&mut rt, "Escape");
    assert_eq!(rt.state().y(), 0.0);
}

fn angle(s: &SliderModel, cx: &Cx) -> El<SliderModel> {
    col()
        .size(700.0, 700.0)
        .pad(40.0)
        .child(AngleSlider::new("a", "Light").bind(s, |s| s).build(cx))
}

#[test]
fn an_angle_holds_at_an_eighth_and_wraps_past_the_top() {
    let mut rt = run(SliderModel::new(10.0), angle);
    // Just off the right: 90 degrees.
    let at = grab(&mut rt, "a", (0.5, 0.1), (0.98, 0.53));
    assert_eq!(rt.state().value(), 90.0);
    release(&mut rt, at);
    hit(&mut rt, "Home");
    hit(&mut rt, "ArrowLeft");
    assert_eq!(rt.state().value(), 359.0);
}

fn compass(s: &RulerModel, cx: &Cx) -> El<RulerModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        Compass::new("n", "Heading", ["N", "E", "S", "W"])
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_heading_passes_north_both_ways() {
    let mut rt = run(RulerModel::new(0.0), compass);
    rt.focus("n");
    hit(&mut rt, "ArrowLeft");
    assert_eq!(rt.state().value(), -1.0);
    assert_eq!(words(&mut rt, "n"), "359°");
}

fn arc(s: &RangeSliderModel, cx: &Cx) -> El<RangeSliderModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        ArcSlider::between("o", "Opens", "Closes")
            .bind_range(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_handle_dragged_into_the_opening_of_an_arc_stays_at_its_end() {
    let mut rt = run(RangeSliderModel::new(20.0, 90.0), arc);
    // Near the top right of the arc, then straight down, through the gap.
    let at = grab(&mut rt, "o", (0.93, 0.5), (0.5, 1.2));
    assert_eq!((rt.state().start(), rt.state().end()), (20.0, 100.0));
    release(&mut rt, at);
}

#[derive(Default)]
struct Meters {
    model: MeterModel,
}

fn meter(s: &Meters, cx: &Cx) -> El<Meters> {
    col()
        .size(700.0, 700.0)
        .pad(40.0)
        .child(PeakMeter::new("m", ["L", "R"], &s.model).build(cx))
}

#[test]
fn a_meter_is_a_progress_bar_a_channel() {
    let mut s = Meters::default();
    s.model.push([0.5, f32::INFINITY], 0.1);
    let mut rt = run(s, meter);
    assert_eq!(words(&mut rt, "m:channel0"), "50%");
    assert_eq!(words(&mut rt, "m:channel1"), "0%");
}

fn film(s: &TimelineModel, cx: &Cx) -> El<TimelineModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        TimelineScrubber::new("t", "Position", 100.0)
            .chapters([weft_kit::Chapter::new(40.0, "Middle")])
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_timeline_shows_a_card_at_the_pointer_and_seeks() {
    let mut rt = run(TimelineModel::new(10.0), film);
    let track = rect(&mut rt, "t:track");
    rt.pointer_move(track.x + track.w * 0.5, track.y + track.h / 2.0);
    rt.advance(0.5);
    assert!(rt.rect_of("t:card").is_some());
    rt.pointer_down(track.x + track.w * 0.75, track.y + track.h / 2.0);
    rt.pointer_up(track.x + track.w * 0.75, track.y + track.h / 2.0);
    rt.advance(1.0);
    assert!((rt.state().position() - 75.0).abs() < 0.5);
    hit(&mut rt, "ArrowRight");
    assert!((rt.state().position() - 80.0).abs() < 0.5);
    assert!(words(&mut rt, "t:thumb").ends_with("Middle"));
    rt.pointer_move(690.0, 690.0);
    rt.advance(0.5);
    assert!(rt.rect_of("t:card").is_none());
}

fn trim(s: &RangeSliderModel, cx: &Cx) -> El<RangeSliderModel> {
    col().size(700.0, 700.0).pad(40.0).child(
        TrimSlider::new("c", "Start", "End", 60.0)
            .shortest(10.0)
            .bind(s, |s| s)
            .build(cx),
    )
}

#[test]
fn a_trimmer_keeps_the_shortest_part() {
    let mut rt = run(RangeSliderModel::new(0.0, 60.0), trim);
    rt.focus("c:start");
    hit(&mut rt, "End");
    assert_eq!(rt.state().start(), 50.0);
    assert_eq!(rt.state().end(), 60.0);
}

#[derive(Default)]
struct Picked {
    swatch: usize,
    copied: String,
    wheel: Option<ShadeModel>,
}

fn colours(s: &Picked, cx: &Cx) -> El<Picked> {
    let grid = SwatchGrid::new(
        "g",
        "Colour",
        (0..6).map(|i| NamedColor::new(format!("c{i}"), Color::hex(0x101010 * i))),
    )
    .columns(3)
    .selected(s.swatch)
    .on_select(|s: &mut Picked, _, i| s.swatch = i)
    .build(cx);
    let scale = ColorScale::new("k", "Blue", Color::hex(0x3366CC))
        .on_copy(|s: &mut Picked, _, (_, hex)| s.copied = hex)
        .build(cx);
    col().size(700.0, 700.0).pad(16.0).child(grid).child(scale)
}

#[test]
fn the_grid_moves_by_the_arrows_and_the_scale_copies_its_hex() {
    let mut rt = run(Picked::default(), colours);
    rt.focus("g:0");
    hit(&mut rt, "ArrowDown");
    hit(&mut rt, "ArrowRight");
    assert_eq!((rt.state().swatch, focused(&rt).as_str()), (4, "g:4"));
    assert!(rt.press_key("k:5"));
    rt.advance(0.2);
    assert_eq!(rt.state().copied, "#3366CC");
}

fn wheel(s: &Picked, cx: &Cx) -> El<Picked> {
    let model = s.wheel.expect("set");
    col().size(700.0, 700.0).pad(40.0).child(
        ShadeWheel::new("w", "Hue", "Tone")
            .bind(&model, |s: &mut Picked| s.wheel.as_mut().expect("set"))
            .build(cx),
    )
}

#[test]
fn a_drag_that_began_on_the_ring_stays_on_it() {
    let state = Picked {
        wheel: Some(ShadeModel::new(Hsv::new(0.0, 0.5, 0.5, 1.0))),
        ..Picked::default()
    };
    let mut rt = run(state, wheel);
    let hue = rect(&mut rt, "w:hue");
    let (x, y) = (hue.x + 12.0, hue.y + 12.0);
    rt.pointer_down(x, y);
    rt.advance(0.1);
    // Across the middle, where the triangle is: still the hue, now a quarter turn.
    let mid = y + 216.0 / 2.0 - 10.0;
    rt.pointer_move(x + 20.0, mid);
    rt.advance(0.1);
    let v = rt.state().wheel.expect("set").value();
    assert!((60.0..120.0).contains(&v.h), "{}", v.h);
    assert_eq!((v.s, v.v), (0.5, 0.5));
    assert!(hit(&mut rt, "Escape"));
    assert_eq!(rt.state().wheel.expect("set").value().h, 0.0);
    rt.pointer_up(x + 20.0, mid);
    rt.focus("w:tone");
    hit(&mut rt, "ArrowUp");
    assert!(rt.state().wheel.expect("set").value().v > 0.5);
}

fn cramped(s: &SliderModel, cx: &Cx) -> El<SliderModel> {
    col().size(700.0, 700.0).child(
        col()
            .w(200.0)
            .child(ScrubSlider::new("v", "Volume").bind(s, |s| s).build(cx))
            .child(RulerSlider::new("r", "Weight").build(cx))
            .child(
                Compass::new("n", "Heading", ["N", "E", "S", "W"])
                    .tape(true)
                    .build(cx),
            ),
    )
}

#[test]
fn a_track_is_no_wider_than_what_holds_it() {
    let mut rt = run(SliderModel::new(50.0), cramped);
    for key in ["v", "r", "n"] {
        assert_eq!(rect(&mut rt, key).w, 200.0, "{key}");
    }
}

#[test]
fn the_right_arrow_moves_a_wave_right_in_every_script() {
    fn v(at: &f32, cx: &Cx) -> El<f32> {
        col().size(700.0, 700.0).child(
            WaveSlider::new("w", "Level", *at)
                .on_change(|s: &mut f32, _, to| *s = to)
                .build(cx),
        )
    }
    for dir in [Direction::Ltr, Direction::Rtl] {
        let mut rt = run(0.5, v);
        rt.set_direction(dir);
        hit(&mut rt, "Tab");
        assert!(hit(&mut rt, "ArrowRight"));
        assert!((*rt.state() - 0.6).abs() < 1e-3, "{dir:?}: {}", rt.state());
    }
}
