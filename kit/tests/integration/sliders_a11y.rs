//! Behavioral AccessKit WAI-ARIA 1.2 `Role::Slider` tests for `AngleSlider`, `Knob`,
//! `ColorWheel`, `CompareSlider`, and `Rating`.

use crate::common;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::{key, list, node, rect};
use serde_json::Value;
use weft::{Cx, El, Runtime, col, el};
use weft_kit::{
    AngleSlider, ColorWheel, CompareSlider, Knob, KnobModel, Rating, RotationRuler, SliderModel,
};

struct Ui {
    angle: SliderModel,
    angle_disabled: SliderModel,
    knob: f64,
    knob_model: KnobModel,
    knob_disabled: f64,
    hue: f32,
    hue_disabled: f32,
    compare: f32,
    rating: u8,
}

impl Ui {
    fn new() -> Self {
        Self {
            angle: SliderModel::new(355.0),
            angle_disabled: SliderModel::new(90.0),
            knob: 25.0,
            knob_model: KnobModel::new(),
            knob_disabled: 30.0,
            hue: 358.0,
            hue_disabled: 120.0,
            compare: 0.5,
            rating: 3,
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .key("root")
        .w(500.0)
        .gap(12.0)
        .child(
            AngleSlider::new("angle", "Gradient angle")
                .bind(&s.angle, |st: &mut Ui| &mut st.angle)
                .build(cx),
        )
        .child(
            AngleSlider::new("angle-off", "Locked angle")
                .disabled(true)
                .bind(&s.angle_disabled, |st: &mut Ui| &mut st.angle_disabled)
                .build(cx),
        )
        .child(
            Knob::new("knob", "Drive", s.knob)
                .range(10.0, 50.0)
                .step(5.0)
                .unit(" dB")
                .bind(&s.knob_model, |st: &mut Ui| &mut st.knob_model)
                .on_change(|st: &mut Ui, _, v| st.knob = v)
                .build(cx),
        )
        .child(
            Knob::new("knob-off", "Locked drive", s.knob_disabled)
                .range(10.0, 50.0)
                .step(5.0)
                .disabled(true)
                .on_change(|st: &mut Ui, _, v| st.knob_disabled = v)
                .build(cx),
        )
        .child(
            ColorWheel::new("wheel", "Accent hue", s.hue)
                .on_change(|st: &mut Ui, _, deg| st.hue = deg)
                .build(cx),
        )
        .child(
            ColorWheel::new("wheel-off", "Locked hue", s.hue_disabled)
                .disabled(true)
                .on_change(|st: &mut Ui, _, deg| st.hue_disabled = deg)
                .build(cx),
        )
        .child(
            CompareSlider::new("compare", "Diff split", s.compare, el(), el())
                .on_change(|st: &mut Ui, _, ratio| st.compare = ratio)
                .build(cx),
        )
        .child(
            Rating::new("rating", "Quality", s.rating)
                .max(5)
                .on_change(|st: &mut Ui, _, stars| st.rating = stars)
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (500.0, 1200.0), 1.0, false);
    rt.advance(0.0);
    rt
}

fn send_a11y(
    rt: &mut Runtime<Ui>,
    key_name: &str,
    action: Action,
    data: Option<ActionData>,
) -> bool {
    let id = NodeId(node(rt, key_name)["id"].as_u64().unwrap());
    rt.a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: id,
        data,
    })
}

fn assert_has_adjust_actions(n: &Value) {
    let actions = list(n, "actions");
    assert!(
        actions.iter().any(|a| a == "increment"),
        "missing increment action: {actions:?}"
    );
    assert!(
        actions.iter().any(|a| a == "decrement"),
        "missing decrement action: {actions:?}"
    );
    assert!(
        actions.iter().any(|a| a == "set-value"),
        "missing set-value action: {actions:?}"
    );
}

fn assert_no_adjust_actions(n: &Value) {
    let actions = list(n, "actions");
    assert!(
        !actions
            .iter()
            .any(|a| a == "increment" || a == "decrement" || a == "set-value"),
        "disabled slider advertised adjust actions: {actions:?}"
    );
}

fn collect_descendants<'a>(n: &'a Value, out: &mut Vec<&'a Value>) {
    if let Some(children) = n["children"].as_array() {
        for child in children {
            out.push(child);
            collect_descendants(child, out);
        }
    }
}

#[test]
fn angle_slider_supports_accesskit_adjust_range_and_disabled() {
    let mut rt = runtime();
    let n = node(&mut rt, "angle:thumb");
    assert_eq!(n["role"], "slider");
    assert_eq!(n["now"].as_f64(), Some(355.0));
    assert_eq!(n["min"].as_f64(), Some(0.0));
    assert_eq!(n["max"].as_f64(), Some(359.0));
    assert_eq!(n["value"], "355°");
    assert_has_adjust_actions(&n);

    assert!(send_a11y(&mut rt, "angle:thumb", Action::Increment, None));
    assert_eq!(rt.state().angle.value(), 356.0);

    assert!(send_a11y(&mut rt, "angle:thumb", Action::Decrement, None));
    assert_eq!(rt.state().angle.value(), 355.0);

    assert!(send_a11y(
        &mut rt,
        "angle:thumb",
        Action::SetValue,
        Some(ActionData::NumericValue(-45.0)),
    ));
    assert_eq!(rt.state().angle.value(), 315.0);

    assert!(send_a11y(
        &mut rt,
        "angle:thumb",
        Action::SetValue,
        Some(ActionData::NumericValue(405.0)),
    ));
    assert_eq!(rt.state().angle.value(), 45.0);

    let updated = node(&mut rt, "angle:thumb");
    assert_eq!(updated["now"].as_f64(), Some(45.0));
    assert_eq!(updated["value"], "45°");

    let disabled = node(&mut rt, "angle-off:thumb");
    assert_no_adjust_actions(&disabled);
    assert!(!send_a11y(
        &mut rt,
        "angle-off:thumb",
        Action::Increment,
        None
    ));
    assert!(!send_a11y(
        &mut rt,
        "angle-off:thumb",
        Action::SetValue,
        Some(ActionData::NumericValue(180.0)),
    ));
    assert_eq!(rt.state().angle_disabled.value(), 90.0);
}

#[test]
fn knob_supports_accesskit_adjust_range_value_text_and_disabled() {
    let mut rt = runtime();
    let n = node(&mut rt, "knob");
    assert_eq!(n["role"], "slider");
    assert_eq!(n["now"].as_f64(), Some(25.0));
    assert_eq!(n["min"].as_f64(), Some(10.0));
    assert_eq!(n["max"].as_f64(), Some(50.0));
    assert_eq!(n["value"], "25 dB");
    assert_has_adjust_actions(&n);

    assert!(send_a11y(&mut rt, "knob", Action::Increment, None));
    assert_eq!(rt.state().knob, 30.0);

    assert!(send_a11y(&mut rt, "knob", Action::Decrement, None));
    assert_eq!(rt.state().knob, 25.0);

    assert!(send_a11y(
        &mut rt,
        "knob",
        Action::SetValue,
        Some(ActionData::NumericValue(43.0)),
    ));
    assert_eq!(rt.state().knob, 45.0);

    assert!(send_a11y(
        &mut rt,
        "knob",
        Action::SetValue,
        Some(ActionData::NumericValue(999.0)),
    ));
    assert_eq!(rt.state().knob, 50.0);

    assert!(send_a11y(
        &mut rt,
        "knob",
        Action::SetValue,
        Some(ActionData::NumericValue(-10.0)),
    ));
    assert_eq!(rt.state().knob, 10.0);

    let updated = node(&mut rt, "knob");
    assert_eq!(updated["now"].as_f64(), Some(10.0));
    assert_eq!(updated["value"], "10 dB");

    let disabled = node(&mut rt, "knob-off");
    assert_no_adjust_actions(&disabled);
    assert!(!send_a11y(&mut rt, "knob-off", Action::Increment, None));
    assert!(!send_a11y(
        &mut rt,
        "knob-off",
        Action::SetValue,
        Some(ActionData::NumericValue(40.0)),
    ));
    assert_eq!(rt.state().knob_disabled, 30.0);
}

#[test]
fn color_wheel_supports_accesskit_adjust_range_wrapping_and_disabled() {
    let mut rt = runtime();
    let n = node(&mut rt, "wheel");
    assert_eq!(n["role"], "slider");
    assert_eq!(n["now"].as_f64(), Some(358.0));
    assert_eq!(n["min"].as_f64(), Some(0.0));
    assert_eq!(n["max"].as_f64(), Some(360.0));
    assert_eq!(n["value"], "358°");
    assert_has_adjust_actions(&n);

    assert!(send_a11y(&mut rt, "wheel", Action::Increment, None));
    assert_eq!(rt.state().hue, 3.0);

    assert!(send_a11y(&mut rt, "wheel", Action::Decrement, None));
    assert_eq!(rt.state().hue, 358.0);

    assert!(send_a11y(
        &mut rt,
        "wheel",
        Action::SetValue,
        Some(ActionData::NumericValue(725.0)),
    ));
    assert_eq!(rt.state().hue, 5.0);

    assert!(send_a11y(
        &mut rt,
        "wheel",
        Action::SetValue,
        Some(ActionData::NumericValue(-30.0)),
    ));
    assert_eq!(rt.state().hue, 330.0);

    let updated = node(&mut rt, "wheel");
    assert_eq!(updated["now"].as_f64(), Some(330.0));
    assert_eq!(updated["value"], "330°");

    let disabled = node(&mut rt, "wheel-off");
    assert_no_adjust_actions(&disabled);
    assert!(!send_a11y(&mut rt, "wheel-off", Action::Increment, None));
    assert!(!send_a11y(
        &mut rt,
        "wheel-off",
        Action::SetValue,
        Some(ActionData::NumericValue(200.0)),
    ));
    assert_eq!(rt.state().hue_disabled, 120.0);
}

#[test]
fn compare_slider_supports_accesskit_adjust_range_and_clamping() {
    let mut rt = runtime();
    let n = node(&mut rt, "compare");
    assert_eq!(n["role"], "slider");
    assert!((n["now"].as_f64().unwrap() - 0.5).abs() < 1e-5);
    assert!((n["min"].as_f64().unwrap() - 0.05).abs() < 1e-5);
    assert!((n["max"].as_f64().unwrap() - 0.95).abs() < 1e-5);
    assert_eq!(n["value"], "50%");
    assert_has_adjust_actions(&n);

    assert!(send_a11y(&mut rt, "compare", Action::Increment, None));
    assert!((rt.state().compare - 0.55).abs() < 1e-5);

    assert!(send_a11y(&mut rt, "compare", Action::Decrement, None));
    assert!((rt.state().compare - 0.50).abs() < 1e-5);

    assert!(send_a11y(
        &mut rt,
        "compare",
        Action::SetValue,
        Some(ActionData::NumericValue(0.75)),
    ));
    assert!((rt.state().compare - 0.75).abs() < 1e-5);

    assert!(send_a11y(
        &mut rt,
        "compare",
        Action::SetValue,
        Some(ActionData::NumericValue(2.0)),
    ));
    assert!((rt.state().compare - 0.95).abs() < 1e-5);

    assert!(send_a11y(
        &mut rt,
        "compare",
        Action::SetValue,
        Some(ActionData::NumericValue(-1.0)),
    ));
    assert!((rt.state().compare - 0.05).abs() < 1e-5);

    let updated = node(&mut rt, "compare");
    assert!((updated["now"].as_f64().unwrap() - 0.05).abs() < 1e-5);
    assert_eq!(updated["value"], "5%");
}

#[test]
fn rating_supports_accesskit_adjust_pointer_click_and_has_no_button_descendants() {
    let mut rt = runtime();
    let n = node(&mut rt, "rating");
    assert_eq!(n["role"], "slider");
    assert_eq!(n["now"].as_f64(), Some(3.0));
    assert_eq!(n["min"].as_f64(), Some(0.0));
    assert_eq!(n["max"].as_f64(), Some(5.0));
    assert_eq!(n["value"], "3 of 5");
    assert_has_adjust_actions(&n);
    assert!(
        list(&n, "actions").iter().any(|a| a == "focus"),
        "Rating slider itself must be focusable"
    );

    let mut descendants = Vec::new();
    collect_descendants(&n, &mut descendants);
    for child in &descendants {
        assert_ne!(
            child["role"], "button",
            "Role::Slider must not expose nested Role::Button descendants: {child}"
        );
        let child_actions = list(child, "actions");
        assert!(
            !child_actions.iter().any(|a| a == "click" || a == "focus"),
            "Role::Slider must not expose interactive descendants: {child}"
        );
    }

    assert!(send_a11y(&mut rt, "rating", Action::Increment, None));
    assert_eq!(rt.state().rating, 4);

    assert!(send_a11y(&mut rt, "rating", Action::Decrement, None));
    assert_eq!(rt.state().rating, 3);

    assert!(send_a11y(
        &mut rt,
        "rating",
        Action::SetValue,
        Some(ActionData::NumericValue(99.0)),
    ));
    assert_eq!(rt.state().rating, 5);

    assert!(send_a11y(
        &mut rt,
        "rating",
        Action::SetValue,
        Some(ActionData::NumericValue(-2.0)),
    ));
    assert_eq!(rt.state().rating, 0);

    let updated = node(&mut rt, "rating");
    assert_eq!(updated["now"].as_f64(), Some(0.0));
    assert_eq!(updated["value"], "0 of 5");

    // Pointer click-to-rate UX remains intact on individual star hit targets.
    let star4 = rect(&mut rt, "rating:s4");
    let (cx, cy) = (star4.x + star4.w * 0.5, star4.y + star4.h * 0.5);
    rt.pointer_move(cx, cy);
    rt.pointer_down(cx, cy);
    rt.pointer_up(cx, cy);
    assert_eq!(rt.state().rating, 4);

    // Keyboard stepping on the focused Role::Slider root works.
    assert!(rt.focus("rating"));
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().rating, 5);
    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().rating, 0);
    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().rating, 5);
}

#[test]
fn angle_slider_color_wheel_and_rotation_ruler_guard_huge_and_non_finite_set_value() {
    let mut rt = runtime();

    // AngleSlider: f64 > f32::MAX (1e300), negative huge, -1e-20, NaN, Inf must never yield NaN.
    for huge in [1e300_f64, -1e300_f64, -1e-20_f64] {
        assert!(send_a11y(
            &mut rt,
            "angle:thumb",
            Action::SetValue,
            Some(ActionData::NumericValue(huge)),
        ));
        let deg = rt.state().angle.value();
        assert!(deg.is_finite() && (0.0..360.0).contains(&deg), "got {deg}");
    }
    let prev_angle = rt.state().angle.value();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let _ = send_a11y(
            &mut rt,
            "angle:thumb",
            Action::SetValue,
            Some(ActionData::NumericValue(bad)),
        );
        assert_eq!(rt.state().angle.value(), prev_angle);
    }

    // ColorWheel: same guarantees for hue.
    for huge in [1e300_f64, -1e300_f64, -1e-20_f64] {
        assert!(send_a11y(
            &mut rt,
            "wheel",
            Action::SetValue,
            Some(ActionData::NumericValue(huge)),
        ));
        let hue = rt.state().hue;
        assert!(hue.is_finite() && (0.0..360.0).contains(&hue), "got {hue}");
    }
    let prev_hue = rt.state().hue;
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let _ = send_a11y(
            &mut rt,
            "wheel",
            Action::SetValue,
            Some(ActionData::NumericValue(bad)),
        );
        assert_eq!(rt.state().hue, prev_hue);
    }

    // RotationRuler: Adjust::Set(NaN / Inf) must never poison state; huge finite clamps cleanly.
    let mut rot_rt = Runtime::new(
        12.5_f32,
        |deg: &f32, cx: &Cx| {
            RotationRuler::new("rot", "Straighten", *deg)
                .on_change(|s: &mut f32, _, next| *s = next)
                .build(cx)
        },
        (480.0, 320.0),
        1.0,
        false,
    );
    rot_rt.advance(0.0);
    let send_rot = |r: &mut Runtime<f32>, v: f64| {
        let id = NodeId(node(r, "rot")["id"].as_u64().unwrap());
        let _ = r.a11y_action(ActionRequest {
            action: Action::SetValue,
            target_tree: TreeId::ROOT,
            target_node: id,
            data: Some(ActionData::NumericValue(v)),
        });
    };
    send_rot(&mut rot_rt, f64::NAN);
    assert_eq!(*rot_rt.state(), 12.5);
    send_rot(&mut rot_rt, f64::INFINITY);
    assert_eq!(*rot_rt.state(), 12.5);
    send_rot(&mut rot_rt, 1e300);
    assert_eq!(*rot_rt.state(), 45.0);
    send_rot(&mut rot_rt, -15.0);
    assert_eq!(*rot_rt.state(), -15.0);
}
