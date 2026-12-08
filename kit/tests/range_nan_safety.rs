//! Regression suite for Issue #258: non-finite (`NaN` / `Infinity`) safety across `Slider`,
//! `RangeSlider`, `NumberInput`, `Split`, and `ProgressCircle`, plus `ProgressCircle` `value_text`,
//! `11.0px` Hallmark Floor text minimum, and `0 Hz` idle settle.

#![forbid(unsafe_code)]

mod common;

use std::cell::Cell;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::node;
use serde_json::Value;
use weft::{Cx, El, Runtime, col, el, text};
use weft_kit::{
    NumberInput, NumberModel, ProgressCircle, RangeSlider, RangeSliderModel, Slider, SliderModel,
    Split, SplitModel,
};

struct Ui {
    slider: SliderModel,
    range: RangeSliderModel,
    stepper: NumberModel,
    split: SplitModel,
    progress: f64,
    views: Cell<u32>,
}

impl Ui {
    fn new() -> Self {
        Self {
            slider: SliderModel::new(50.0),
            range: RangeSliderModel::new(20.0, 80.0),
            stepper: NumberModel::new(4.0),
            split: SplitModel::new(240.0).range(100.0, 500.0),
            progress: 0.62,
            views: Cell::new(0),
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    s.views.set(s.views.get() + 1);
    col()
        .key("root")
        .w(600.0)
        .h(700.0)
        .gap(12.0)
        .child(
            Slider::new("sl", "Volume")
                .range(0.0, 100.0)
                .step(5.0)
                .bind(&s.slider, |s: &mut Ui| &mut s.slider)
                .build(cx),
        )
        .child(
            RangeSlider::new("rs", "Price")
                .range(0.0, 100.0)
                .step(1.0)
                .bind(&s.range, |s: &mut Ui| &mut s.range)
                .build(cx),
        )
        .child(
            NumberInput::new("st", "Quantity")
                .steppers("Fewer", "More")
                .range(0.0, 10.0)
                .decimals(1)
                .bind(&s.stepper, |s: &mut Ui| &mut s.stepper)
                .build(cx),
        )
        .child(
            el().w(600.0).h(120.0).child(
                Split::new("sp", "Panels", text("First"), text("Second"))
                    .bind(&s.split, |s: &mut Ui| &mut s.split)
                    .build(cx),
            ),
        )
        .child(
            ProgressCircle::new("pc", "Sync")
                .value(Some(s.progress))
                .size(44.0)
                .show_value(true)
                .build(cx),
        )
        .child(
            ProgressCircle::new("pc_small", "Compact sync")
                .value(Some(s.progress))
                .size(32.0)
                .show_value(true)
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (640.0, 760.0), 1.0, false);
    rt.advance(0.0);
    rt
}

fn set_numeric_value<S: 'static>(rt: &mut Runtime<S>, key: &str, value: f64) {
    let id = NodeId(node(rt, key)["id"].as_u64().unwrap());
    let _ = rt.a11y_action(ActionRequest {
        action: Action::SetValue,
        target_tree: TreeId::ROOT,
        target_node: id,
        data: Some(ActionData::NumericValue(value)),
    });
    rt.advance(0.0);
}

fn collect_text(n: &Value, out: &mut Vec<String>) {
    if (n["role"] == "label" || n["role"] == "text")
        && let Some(name) = n["name"].as_str()
    {
        out.push(name.to_string());
    }
    if let Some(children) = n["children"].as_array() {
        for c in children {
            collect_text(c, out);
        }
    }
}

fn first_text_height(n: &Value) -> Option<f64> {
    if let Some(children) = n["children"].as_array() {
        for c in children {
            if (c["role"] == "label" || c["role"] == "text") && c["name"].is_string() {
                return c["bounds"]["h"].as_f64();
            }
            if let Some(h) = first_text_height(c) {
                return Some(h);
            }
        }
    }
    None
}

#[test]
fn slider_ignores_non_finite_adjust_and_guards_builder_values() {
    let mut rt = runtime();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        set_numeric_value(&mut rt, "sl", bad);
        assert_eq!(
            rt.state().slider.value(),
            50.0,
            "Slider must ignore non-finite Adjust::Set({bad})"
        );
        let n = node(&mut rt, "sl");
        assert_eq!(n["now"].as_f64(), Some(50.0));
    }

    // Valid finite SetValue still works.
    set_numeric_value(&mut rt, "sl", 75.0);
    assert_eq!(rt.state().slider.value(), 75.0);

    // Non-finite builder `.value(...)` must never emit NaN into AccessKit.
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut bad_rt = Runtime::new(
            bad,
            |v: &f64, cx: &Cx| {
                Slider::new("sl_bad", "Bad")
                    .range(10.0, 90.0)
                    .step(5.0)
                    .value(*v)
                    .build(cx)
            },
            (300.0, 80.0),
            1.0,
            false,
        );
        bad_rt.advance(0.0);
        let n = node(&mut bad_rt, "sl_bad");
        assert_eq!(
            n["now"].as_f64(),
            Some(10.0),
            "Slider::value({bad}) should fall back cleanly to min"
        );
    }
}

#[test]
fn range_slider_ignores_non_finite_adjust_and_guards_builder_values() {
    let mut rt = runtime();
    for handle in ["rs:start", "rs:end"] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            set_numeric_value(&mut rt, handle, bad);
            assert_eq!(
                (rt.state().range.start(), rt.state().range.end()),
                (20.0, 80.0),
                "RangeSlider {handle} must ignore non-finite Adjust::Set({bad})"
            );
        }
    }

    // Valid finite SetValue still updates both thumbs cleanly.
    set_numeric_value(&mut rt, "rs:start", 35.0);
    set_numeric_value(&mut rt, "rs:end", 65.0);
    assert_eq!(
        (rt.state().range.start(), rt.state().range.end()),
        (35.0, 65.0)
    );

    // Non-finite builder `.values(...)` must produce finite ordered AccessKit bounds.
    for (bad_lo, bad_hi) in [
        (f64::NAN, f64::NAN),
        (f64::NAN, 80.0),
        (20.0, f64::NAN),
        (f64::INFINITY, f64::NEG_INFINITY),
    ] {
        let mut bad_rt = Runtime::new(
            (bad_lo, bad_hi),
            |&(lo, hi): &(f64, f64), cx: &Cx| {
                RangeSlider::new("rs_bad", "Bad range")
                    .range(0.0, 100.0)
                    .step(1.0)
                    .values(lo, hi)
                    .build(cx)
            },
            (300.0, 80.0),
            1.0,
            false,
        );
        bad_rt.advance(0.0);
        let lo_now = node(&mut bad_rt, "rs_bad:start")["now"].as_f64();
        let hi_now = node(&mut bad_rt, "rs_bad:end")["now"].as_f64();
        assert!(
            lo_now.is_some_and(|v| v.is_finite()) && hi_now.is_some_and(|v| v.is_finite()),
            "RangeSlider::values({bad_lo}, {bad_hi}) emitted non-finite a11y bounds: {lo_now:?}, {hi_now:?}"
        );
        assert!(lo_now.unwrap() <= hi_now.unwrap());
    }
}

#[test]
fn stepper_ignores_non_finite_adjust_and_guards_builder_values() {
    let mut rt = runtime();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        set_numeric_value(&mut rt, "st", bad);
        assert_eq!(
            rt.state().stepper.value(),
            4.0,
            "NumberInput must ignore non-finite Adjust::Set({bad})"
        );
        let n = node(&mut rt, "st");
        assert_eq!(n["now"].as_f64(), Some(4.0));
    }

    // Valid finite SetValue still works.
    set_numeric_value(&mut rt, "st", 6.5);
    assert_eq!(rt.state().stepper.value(), 6.5);

    // Non-finite builder `.value(...)` must never emit NaN into AccessKit (bounded & default).
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut bad_rt = Runtime::new(
            bad,
            |v: &f64, cx: &Cx| {
                col()
                    .child(
                        NumberInput::new("st_bounded", "Bounded")
                            .steppers("Dec", "Inc")
                            .range(2.0, 10.0)
                            .decimals(1)
                            .value(*v)
                            .build(cx),
                    )
                    .child(
                        NumberInput::new("st_default", "Default")
                            .steppers("Dec", "Inc")
                            .value(*v)
                            .build(cx),
                    )
            },
            (300.0, 120.0),
            1.0,
            false,
        );
        bad_rt.advance(0.0);
        let nb = node(&mut bad_rt, "st_bounded");
        assert!(
            nb["now"]
                .as_f64()
                .is_some_and(|x| x.is_finite() && (2.0..=10.0).contains(&x)),
            "bounded NumberInput::value({bad}) emitted {:?}",
            nb["now"]
        );
        assert_ne!(nb["value"].as_str(), Some("NaN"));
        let nd = node(&mut bad_rt, "st_default");
        assert_eq!(
            nd["now"].as_f64(),
            Some(0.0),
            "default-range NumberInput::value({bad}) should fall back cleanly to 0.0"
        );
    }
}

#[test]
fn split_ignores_non_finite_adjust_and_set_size() {
    let mut rt = runtime();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1.0e300] {
        set_numeric_value(&mut rt, "sp:divider", bad);
        assert_eq!(
            rt.state().split.size(),
            240.0,
            "Split must ignore non-finite / f32-overflowing Adjust::Set({bad})"
        );
        let n = node(&mut rt, "sp:divider");
        assert_eq!(n["now"].as_f64(), Some(240.0));
    }

    // Valid finite SetValue still works.
    set_numeric_value(&mut rt, "sp:divider", 320.0);
    assert_eq!(rt.state().split.size(), 320.0);

    // Public SplitModel::set_size rejects non-finite f32.
    let mut m = SplitModel::new(240.0).range(100.0, 500.0);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        m.set_size(bad);
        assert_eq!(
            m.size(),
            240.0,
            "SplitModel::set_size({bad}) must be ignored"
        );
    }
}

#[test]
fn progress_circle_guards_nan_emits_value_text_and_respects_11px_floor() {
    let mut rt = runtime();

    // Normal finite value emits value_text and clean range.
    let pc = node(&mut rt, "pc");
    assert_eq!(pc["now"].as_f64(), Some(62.0));
    assert_eq!(pc["value"].as_str(), Some("62%"));

    // 11.0px Hallmark Floor: 32px ring (32 * 0.25 = 8.0 -> clamped to 11.0) must have the same
    // text height as the 44px ring (44 * 0.25 = 11.0).
    let pc_small = node(&mut rt, "pc_small");
    assert_eq!(pc_small["value"].as_str(), Some("62%"));
    let h_44 = first_text_height(&pc).expect("44px ring should render percentage text");
    let h_32 = first_text_height(&pc_small).expect("32px ring should render percentage text");
    assert!(
        (h_32 - h_44).abs() < 0.5,
        "32px ProgressCircle text height ({h_32}) dropped below 11.0px Hallmark Floor (44px height: {h_44})"
    );

    // Non-finite inputs must never emit NaN into AccessKit or render "NaN%".
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        rt.update(|s, _| s.progress = bad);
        rt.advance(0.0);
        let n = node(&mut rt, "pc");
        assert_eq!(
            n["now"].as_f64(),
            Some(0.0),
            "ProgressCircle::value({bad}) must clamp AccessKit range to 0.0"
        );
        assert_eq!(
            n["value"].as_str(),
            Some("0%"),
            "ProgressCircle::value({bad}) must emit value_text \"0%\""
        );
        let mut texts = Vec::new();
        collect_text(&n, &mut texts);
        assert!(
            texts
                .iter()
                .all(|t| !t.contains("NaN") && !t.contains("inf")),
            "ProgressCircle::value({bad}) rendered non-finite label text: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "0%"),
            "ProgressCircle::value({bad}) should render \"0%\", got {texts:?}"
        );
    }
}

#[test]
fn all_five_controls_settle_at_zero_hz_idle() {
    let mut rt = runtime();
    set_numeric_value(&mut rt, "sl", f64::NAN);
    set_numeric_value(&mut rt, "sl", 70.0);
    set_numeric_value(&mut rt, "rs:start", f64::INFINITY);
    set_numeric_value(&mut rt, "rs:start", 30.0);
    set_numeric_value(&mut rt, "st", f64::NAN);
    set_numeric_value(&mut rt, "st", 6.0);
    set_numeric_value(&mut rt, "sp:divider", f64::NAN);
    set_numeric_value(&mut rt, "sp:divider", 280.0);
    rt.update(|s, _| s.progress = f64::NAN);

    // Let springs settle completely.
    for _ in 0..120 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(!rt.is_moving(), "all five controls must settle cleanly");
    assert!(!rt.is_animating(), "no idle animation should remain");

    // Verify 0 Hz idle: advancing a full second produces zero view rebuilds.
    let before = rt.state().views.get();
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    assert_eq!(
        rt.state().views.get() - before,
        0,
        "settled controls must remain at 0 Hz idle CPU"
    );
}
