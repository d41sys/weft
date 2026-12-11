//! Behavioral WAI-ARIA AccessKit `Adjust` parity tests for `Waveform`, `DateField`,
//! `TimeField` / `DateTimeField`, and `NumberInput`, plus 0 Hz idle CPU verification.

#![forbid(unsafe_code)]

mod common;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::{has, list, node};
use weft::{Cx, El, Runtime, col};
use weft_kit::{
    DateField, DateOrder, DateTimeField, DateTimeValue, DateValue, HourCycle, NumberEvent,
    NumberInput, NumberModel, TimeField, TimeValue, Waveform,
};

struct Ui {
    progress: f32,
    date: DateValue,
    date_disabled: DateValue,
    time24: TimeValue,
    time12: TimeValue,
    dt: DateTimeValue,
    opacity: f64,
    opacity_model: NumberModel,
    locked_num: f64,
}

impl Ui {
    fn new() -> Self {
        Self {
            progress: 0.4,
            date: DateValue::new(2024, 2, 29),
            date_disabled: DateValue::new(2026, 5, 10),
            time24: TimeValue::new(23, 59, 58),
            time12: TimeValue::new(14, 30, 0),
            dt: DateTimeValue::new(DateValue::new(2024, 2, 29), TimeValue::new(9, 15, 0)),
            opacity: 50.0,
            opacity_model: NumberModel::new(50.0),
            locked_num: 10.0,
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .key("root")
        .w(480.0)
        .gap(12.0)
        .child(
            Waveform::new("wf", "Voice memo", [0.2, 0.5, 0.8, 0.4], s.progress)
                .duration_secs(120.0)
                .on_seek(|st: &mut Ui, _, p| st.progress = p)
                .build(cx),
        )
        .child(
            DateField::new("df", "Release date", s.date)
                .order(DateOrder::Ymd)
                .on_change(|st: &mut Ui, _, d| st.date = d)
                .build(cx),
        )
        .child(
            DateField::new("df-dis", "Locked date", s.date_disabled)
                .disabled(true)
                .on_change(|st: &mut Ui, _, d| st.date_disabled = d)
                .build(cx),
        )
        .child(
            TimeField::new("tf24", "Clock 24h", s.time24)
                .hour_cycle(HourCycle::H24)
                .show_seconds(true)
                .on_change(|st: &mut Ui, _, t| st.time24 = t)
                .build(cx),
        )
        .child(
            TimeField::new("tf12", "Clock 12h", s.time12)
                .hour_cycle(HourCycle::H12)
                .on_change(|st: &mut Ui, _, t| st.time12 = t)
                .build(cx),
        )
        .child(
            DateTimeField::new("dtf", "Schedule", s.dt)
                .on_change(|st: &mut Ui, _, v| st.dt = v)
                .build(cx),
        )
        .child(
            NumberInput::new("nf", "Opacity")
                .scrub("α")
                .unit("%")
                .range(0.0, 100.0)
                .step(2.5)
                .decimals(1)
                .on_change(|st: &mut Ui, _, v| st.opacity = v)
                .bind(&s.opacity_model, |st: &mut Ui| &mut st.opacity_model)
                .build(cx),
        )
        .child(
            NumberInput::new("nf-dis", "Locked width")
                .value(s.locked_num)
                .range(0.0, 100.0)
                .step(5.0)
                .disabled(true)
                .on_change(|st: &mut Ui, _, v| st.locked_num = v)
                .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (520.0, 900.0), 1.0, false);
    rt.set_a11y_active(true);
    let _ = rt.frame();
    rt
}

fn ask(rt: &mut Runtime<Ui>, key: &str, action: Action, data: Option<ActionData>) -> bool {
    let id = NodeId(node(rt, key)["id"].as_u64().unwrap());
    let ok = rt.a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: id,
        data,
    });
    let _ = rt.frame();
    ok
}

fn settle_idle(rt: &mut Runtime<Ui>) {
    for _ in 0..240 {
        if !rt.is_animating() {
            break;
        }
        rt.advance(1.0 / 60.0);
        let _ = rt.frame();
    }
    assert!(
        !rt.is_animating(),
        "controls must settle to 0 Hz idle with zero recurring wakeups"
    );
}

#[test]
fn waveform_exposes_range_and_responds_to_accesskit_adjust() {
    let mut rt = runtime();
    let n = node(&mut rt, "wf");
    assert_eq!(n["role"], "slider");
    assert!((n["now"].as_f64().unwrap() - 0.4).abs() < 1e-6);
    assert_eq!(n["min"].as_f64(), Some(0.0));
    assert_eq!(n["max"].as_f64(), Some(1.0));
    assert_eq!(n["step"].as_f64(), Some(0.05));
    assert_eq!(n["value"], "40%");
    let actions = list(&n, "actions");
    assert!(actions.iter().any(|a| a == "increment"));
    assert!(actions.iter().any(|a| a == "decrement"));
    assert!(actions.iter().any(|a| a == "set-value"));

    assert!(ask(&mut rt, "wf", Action::Increment, None));
    assert!((rt.state().progress - 0.45).abs() < 1e-5);

    assert!(ask(&mut rt, "wf", Action::Decrement, None));
    assert!((rt.state().progress - 0.40).abs() < 1e-5);

    assert!(ask(
        &mut rt,
        "wf",
        Action::SetValue,
        Some(ActionData::NumericValue(0.82))
    ));
    assert!((rt.state().progress - 0.82).abs() < 1e-5);

    assert!(ask(
        &mut rt,
        "wf",
        Action::SetValue,
        Some(ActionData::NumericValue(4.0))
    ));
    assert_eq!(rt.state().progress, 1.0);

    assert!(ask(
        &mut rt,
        "wf",
        Action::SetValue,
        Some(ActionData::NumericValue(-0.5))
    ));
    assert_eq!(rt.state().progress, 0.0);

    // Non-finite values are safely ignored without poisoning progress with NaN.
    assert!(ask(
        &mut rt,
        "wf",
        Action::SetValue,
        Some(ActionData::NumericValue(f64::NAN))
    ));
    assert_eq!(rt.state().progress, 0.0);

    settle_idle(&mut rt);
}

#[test]
fn date_field_segments_expose_ranges_and_respond_to_accesskit_adjust() {
    let mut rt = runtime();
    let y = node(&mut rt, "df:seg:0");
    let m = node(&mut rt, "df:seg:1");
    let d = node(&mut rt, "df:seg:2");
    assert_eq!(y["role"], "spin-button");
    assert_eq!(
        (y["now"].as_f64(), y["min"].as_f64(), y["max"].as_f64()),
        (Some(2024.0), Some(1.0), Some(9999.0))
    );
    assert_eq!(
        (m["now"].as_f64(), m["min"].as_f64(), m["max"].as_f64()),
        (Some(2.0), Some(1.0), Some(12.0))
    );
    assert_eq!(
        (d["now"].as_f64(), d["min"].as_f64(), d["max"].as_f64()),
        (Some(29.0), Some(1.0), Some(29.0))
    );

    // Incrementing Year from 2024-02-29 clamps leap day to 2025-02-28.
    assert!(ask(&mut rt, "df:seg:0", Action::Increment, None));
    assert_eq!(rt.state().date, DateValue::new(2025, 2, 28));

    // Decrementing Year goes to 2024-02-28.
    assert!(ask(&mut rt, "df:seg:0", Action::Decrement, None));
    assert_eq!(rt.state().date, DateValue::new(2024, 2, 28));

    // Direct SetValue on Month and Day clamps to valid bounds.
    assert!(ask(
        &mut rt,
        "df:seg:1",
        Action::SetValue,
        Some(ActionData::NumericValue(4.0))
    ));
    assert_eq!(rt.state().date, DateValue::new(2024, 4, 28));

    assert!(ask(
        &mut rt,
        "df:seg:2",
        Action::SetValue,
        Some(ActionData::NumericValue(35.0))
    ));
    assert_eq!(rt.state().date, DateValue::new(2024, 4, 30));

    // Incrementing Day at end of month wraps to 1, matching ArrowUp.
    assert!(ask(&mut rt, "df:seg:2", Action::Increment, None));
    assert_eq!(rt.state().date, DateValue::new(2024, 4, 1));

    // Disabled DateField rejects AccessKit Adjust.
    assert!(!ask(&mut rt, "df-dis:seg:0", Action::Increment, None));
    assert_eq!(rt.state().date_disabled, DateValue::new(2026, 5, 10));

    settle_idle(&mut rt);
}

#[test]
fn time_and_datetime_fields_expose_spin_button_ranges_and_respond_to_adjust() {
    let mut rt = runtime();

    // 24-hour TimeField with seconds.
    let hh = node(&mut rt, "tf24:hh");
    let mm = node(&mut rt, "tf24:mm");
    let ss = node(&mut rt, "tf24:ss");
    assert_eq!(hh["role"], "spin-button");
    assert_eq!(mm["role"], "spin-button");
    assert_eq!(ss["role"], "spin-button");
    assert_eq!(
        (hh["now"].as_f64(), hh["min"].as_f64(), hh["max"].as_f64()),
        (Some(23.0), Some(0.0), Some(23.0))
    );
    assert_eq!(
        (mm["now"].as_f64(), mm["min"].as_f64(), mm["max"].as_f64()),
        (Some(59.0), Some(0.0), Some(59.0))
    );
    assert_eq!(
        (ss["now"].as_f64(), ss["min"].as_f64(), ss["max"].as_f64()),
        (Some(58.0), Some(0.0), Some(59.0))
    );

    assert!(ask(&mut rt, "tf24:hh", Action::Increment, None));
    assert_eq!(rt.state().time24.hour, 0);
    assert!(ask(&mut rt, "tf24:mm", Action::Increment, None));
    assert_eq!(rt.state().time24.minute, 0);
    assert!(ask(&mut rt, "tf24:ss", Action::Decrement, None));
    assert_eq!(rt.state().time24.second, 57);
    assert!(ask(
        &mut rt,
        "tf24:ss",
        Action::SetValue,
        Some(ActionData::NumericValue(90.0))
    ));
    assert_eq!(rt.state().time24.second, 59);

    // 12-hour TimeField preserves PM when setting hour in 1..=12.
    let h12 = node(&mut rt, "tf12:hh");
    assert_eq!(h12["role"], "spin-button");
    assert_eq!(
        (
            h12["now"].as_f64(),
            h12["min"].as_f64(),
            h12["max"].as_f64()
        ),
        (Some(2.0), Some(1.0), Some(12.0))
    );
    assert!(ask(
        &mut rt,
        "tf12:hh",
        Action::SetValue,
        Some(ActionData::NumericValue(5.0))
    ));
    assert_eq!(rt.state().time12.hour, 17);
    assert!(ask(
        &mut rt,
        "tf12:hh",
        Action::SetValue,
        Some(ActionData::NumericValue(12.0))
    ));
    assert_eq!(rt.state().time12.hour, 12);

    // DateTimeField date + time segments.
    let dy = node(&mut rt, "dtf:yyyy");
    let dm = node(&mut rt, "dtf:mo");
    let dd = node(&mut rt, "dtf:dd");
    assert_eq!(dy["role"], "spin-button");
    assert_eq!(dm["role"], "spin-button");
    assert_eq!(dd["role"], "spin-button");
    assert_eq!(dd["max"].as_f64(), Some(29.0));

    assert!(ask(&mut rt, "dtf:yyyy", Action::Increment, None));
    assert_eq!(rt.state().dt.date, DateValue::new(2025, 2, 28));
    assert!(ask(&mut rt, "dtf:mo", Action::Decrement, None));
    assert_eq!(rt.state().dt.date, DateValue::new(2025, 1, 28));
    assert!(ask(
        &mut rt,
        "dtf:dd",
        Action::SetValue,
        Some(ActionData::NumericValue(15.0))
    ));
    assert_eq!(rt.state().dt.date, DateValue::new(2025, 1, 15));
    assert!(ask(&mut rt, "dtf:time:hh", Action::Increment, None));
    assert_eq!(rt.state().dt.time.hour, 10);
    assert!(ask(
        &mut rt,
        "dtf:time:mm",
        Action::SetValue,
        Some(ActionData::NumericValue(45.0))
    ));
    assert_eq!(rt.state().dt.time.minute, 45);

    settle_idle(&mut rt);
}

#[test]
fn number_field_exposes_range_and_responds_to_accesskit_adjust() {
    let mut rt = runtime();
    let n = node(&mut rt, "nf");
    assert_eq!(n["role"], "group");
    assert_eq!(n["name"], "Opacity");
    assert_eq!(
        (
            n["now"].as_f64(),
            n["min"].as_f64(),
            n["max"].as_f64(),
            n["step"].as_f64()
        ),
        (Some(50.0), Some(0.0), Some(100.0), Some(2.5))
    );
    assert_eq!(n["value"], "50.0 %");

    // Seed an uncommitted draft and confirm Adjust clears it cleanly.
    rt.update(|s, _| s.opacity_model.apply(NumberEvent::Edit("draft".into())));
    let _ = rt.frame();

    assert!(ask(&mut rt, "nf", Action::Increment, None));
    assert_eq!(rt.state().opacity, 52.5);

    assert!(ask(&mut rt, "nf", Action::Decrement, None));
    assert_eq!(rt.state().opacity, 50.0);

    assert!(ask(
        &mut rt,
        "nf",
        Action::SetValue,
        Some(ActionData::NumericValue(73.44))
    ));
    assert_eq!(rt.state().opacity, 73.4);

    assert!(ask(
        &mut rt,
        "nf",
        Action::SetValue,
        Some(ActionData::Value("42.5".into()))
    ));
    assert_eq!(rt.state().opacity, 42.5);

    assert!(ask(
        &mut rt,
        "nf",
        Action::SetValue,
        Some(ActionData::NumericValue(999.0))
    ));
    assert_eq!(rt.state().opacity, 100.0);

    assert!(ask(
        &mut rt,
        "nf",
        Action::SetValue,
        Some(ActionData::NumericValue(-10.0))
    ));
    assert_eq!(rt.state().opacity, 0.0);

    // Disabled NumberInput rejects AccessKit Adjust.
    let dis = node(&mut rt, "nf-dis");
    assert!(has(&dis, "disabled"));
    assert!(!ask(&mut rt, "nf-dis", Action::Increment, None));
    assert!(!ask(
        &mut rt,
        "nf-dis",
        Action::SetValue,
        Some(ActionData::NumericValue(40.0))
    ));
    assert_eq!(rt.state().locked_num, 10.0);

    settle_idle(&mut rt);
}
