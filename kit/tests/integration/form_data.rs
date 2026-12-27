//! The form controls (Form, Fieldset, SubmitButton, RadioButton, ColorButton) and the data parts
//! (chart status and legend, Heatmap, BreakdownList, LinearGauge ticks, a button's lead).

use crate::common;

use std::collections::BTreeSet;

use common::{focused, has, key, node, rect};
use weft::{Cx, El, Role, Runtime, col, el};
use weft_kit::{
    BarChart, BarPoint, BreakdownItem, BreakdownList, Button, ColorButton, ColorButtonModel,
    Fieldset, Form, FormField, FormModel, GaugeLabels, Heatmap, HeatmapRow, LineChart, LineSeries,
    LinearGauge, RadioButton, SubmitButton,
};

// ---- Form ----

#[derive(Default)]
struct Signup {
    form: FormModel,
    name: String,
    email: String,
    sent: u32,
    lock_billing: bool,
}

fn control(key: &str) -> El<Signup> {
    el().key(key).role(Role::Textbox).focusable().h(32.0)
}

fn signup(s: &Signup, cx: &Cx) -> El<Signup> {
    col().size(640.0, 600.0).pad(16.0).child(
        Form::new("f", "Sign up")
            .bind(&s.form, |s: &mut Signup| &mut s.form)
            .columns(2)
            .error_title("Fix these")
            .field(
                FormField::new("name", "Name", control("name"))
                    .required(true)
                    .validate(|s: &Signup| s.name.is_empty().then(|| "Say your name".into())),
            )
            .field(
                FormField::new("email", "Email", control("email"))
                    .validate(|s: &Signup| (!s.email.contains('@')).then(|| "Not an email".into())),
            )
            .fieldset(
                Fieldset::new("billing", "Billing")
                    .description("Where invoices go")
                    .disabled(s.lock_billing)
                    .span(2)
                    .field(
                        FormField::new("vat", "VAT number", control("vat"))
                            .validate(|_: &Signup| Some("Unknown VAT number".into())),
                    ),
            )
            .on_submit(|s: &mut Signup, _| s.sent += 1)
            .submit(SubmitButton::new("send", "Send").pending_label("Sending"))
            .build(cx),
    )
}

fn signup_rt(lock_billing: bool) -> Runtime<Signup> {
    let state = Signup {
        lock_billing,
        ..Signup::default()
    };
    Runtime::new(state, signup, (640.0, 600.0), 1.0, false)
}

#[test]
fn a_failed_send_lists_the_errors_and_moves_the_focus_to_the_first_wrong_field() {
    let mut rt = signup_rt(false);
    assert!(rt.press_key("send"));
    rt.frame();
    let ids: Vec<&str> = rt
        .state()
        .form
        .errors()
        .iter()
        .map(|e| e.field_id.as_str())
        .collect();
    assert_eq!(ids, ["name", "email", "vat"]);
    assert_eq!(rt.state().sent, 0);
    assert!(!rt.state().form.is_pending());
    assert_eq!(focused(&rt), "name");
    let summary = node(&mut rt, "f:errors");
    assert_eq!(
        (summary["role"].as_str(), summary["name"].as_str()),
        (Some("alert"), Some("Fix these"))
    );
    assert!(has(&node(&mut rt, "name"), "invalid"));
    assert!(rt.press_key("f:errors:err-email"));
    assert_eq!(focused(&rt), "email");
}

#[test]
fn a_passing_send_turns_pending_once_and_ignores_repeat_presses() {
    let mut rt = signup_rt(true);
    rt.update(|s, _| {
        s.name = "Ada".into();
        s.email = "ada@example.com".into();
    });
    rt.frame();
    assert!(rt.press_key("send"));
    rt.frame();
    assert_eq!(
        rt.state().sent,
        1,
        "the disabled fieldset's check is skipped"
    );
    assert!(rt.state().form.is_pending());
    assert!(rt.state().form.errors().is_empty());
    assert!(has(&node(&mut rt, "f"), "busy"));
    assert_eq!(node(&mut rt, "send")["name"], "Sending");
    rt.press_key("send");
    rt.frame();
    assert_eq!((rt.state().sent, rt.state().form.sends()), (1, 1));
    rt.update(|s, _| s.form.settle());
    rt.frame();
    assert!(rt.press_key("send"));
    assert_eq!(rt.state().sent, 2);
}

#[test]
fn a_disabled_fieldset_disables_its_controls_and_names_its_group() {
    let mut rt = signup_rt(true);
    rt.frame();
    assert!(!rt.focus("vat"));
    let set = node(&mut rt, "billing");
    assert_eq!(
        (set["role"].as_str(), set["name"].as_str()),
        (Some("group"), Some("Billing"))
    );
    assert!(rt.focus("name"));
}

#[test]
fn form_columns_put_fields_side_by_side_and_a_wide_span_on_its_own_row() {
    let mut rt = signup_rt(false);
    rt.frame();
    let (name, email, set) = (
        rect(&mut rt, "name"),
        rect(&mut rt, "email"),
        rect(&mut rt, "billing"),
    );
    assert!((name.y - email.y).abs() < 0.5 && name.x + name.w <= email.x);
    assert!((name.w - email.w).abs() < 0.5);
    assert!(set.y > name.y + name.h && set.w > name.w * 1.9);
}

// ---- RadioButton ----

#[derive(Default)]
struct Pick {
    on: bool,
}

#[test]
fn a_radio_button_is_taken_by_a_press_and_its_error_describes_it() {
    let view = |s: &Pick, cx: &Cx| {
        col().size(300.0, 200.0).child(
            RadioButton::new("rb", "Monthly")
                .description("Billed each month")
                .checked(s.on)
                .error_message("Pick a plan")
                .on_change(|s: &mut Pick, _, on| s.on = on)
                .build(cx),
        )
    };
    let mut rt = Runtime::new(Pick::default(), view, (300.0, 200.0), 1.0, false);
    assert!(rt.press_key("rb"));
    rt.frame();
    assert!(rt.state().on);
    let n = node(&mut rt, "rb");
    assert_eq!(n["role"], "radio-button");
    assert!(has(&n, "checked") && has(&n, "invalid"));
    assert!(rect(&mut rt, "rb:error").y > rect(&mut rt, "rb").y);
}

// ---- ColorButton ----

#[derive(Default)]
struct Paint {
    picker: ColorButtonModel,
}

#[test]
fn a_color_button_opens_its_picker_under_it_and_closes_on_a_second_press() {
    let view = |s: &Paint, cx: &Cx| {
        col().size(500.0, 500.0).pad(16.0).child(
            ColorButton::new("cb", "Brand colour", None)
                .bind(&s.picker, |s: &mut Paint| &mut s.picker)
                .build(cx),
        )
    };
    let mut rt = Runtime::new(Paint::default(), view, (500.0, 500.0), 1.0, false);
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["name"], "Brand colour");
    assert!(rt.rect_of("cb:picker").is_none());
    assert!(rt.press_key("cb"));
    rt.frame();
    assert!(rt.state().picker.is_open());
    assert!(has(&node(&mut rt, "cb"), "expanded"));
    assert!(rect(&mut rt, "cb:picker").y > rect(&mut rt, "cb").y);
    assert!(rt.press_key("cb"));
    rt.frame();
    assert!(!rt.state().picker.is_open());
}

// ---- Chart parts ----

#[derive(Default)]
struct Dash {
    hidden: BTreeSet<usize>,
}

#[test]
fn a_loading_chart_says_so_in_place_of_its_plot() {
    let view = |_: &(), cx: &Cx| {
        col().size(500.0, 400.0).child(
            BarChart::new("bc", "Sales", [BarPoint::new("Jan", 3.0)])
                .title("Sales")
                .loading(true, "Loading sales")
                .build(cx),
        )
    };
    let mut rt = Runtime::new((), view, (500.0, 400.0), 1.0, false);
    rt.frame();
    let tree = format!("{}", {
        rt.set_a11y_active(true);
        rt.a11y_json().expect("a tool is attached")
    });
    assert!(tree.contains("Loading sales"));
    assert!(rt.rect_of("bc:header:title").is_some());
}

#[test]
fn a_legend_entry_hides_and_shows_its_series() {
    let view = |s: &Dash, cx: &Cx| {
        col().size(600.0, 400.0).child(
            LineChart::new(
                "lc",
                "Traffic",
                [
                    LineSeries::new("Visits", [1.0, 2.0, 3.0]),
                    LineSeries::new("Signups", [0.5, 1.0, 0.7]),
                ],
            )
            .x_labels(["a", "b", "c"])
            .hidden(s.hidden.iter().copied())
            .on_toggle(|s: &mut Dash, _, i| weft_kit::toggle_hidden(&mut s.hidden, i))
            .build(cx),
        )
    };
    let mut rt = Runtime::new(Dash::default(), view, (600.0, 400.0), 1.0, false);
    rt.frame();
    assert!(rt.press_key("lc:legend:1"));
    rt.frame();
    assert_eq!(rt.state().hidden, BTreeSet::from([1]));
    assert!(rt.press_key("lc:legend:1"));
    assert!(rt.state().hidden.is_empty());
}

// ---- Heatmap ----

#[test]
fn heatmap_cells_are_named_by_row_column_and_value_and_arrows_walk_them() {
    let view = |_: &(), cx: &Cx| {
        col().size(600.0, 400.0).child(
            Heatmap::new(
                "hm",
                "Visits",
                ["Mon", "Tue", "Wed"],
                [
                    HeatmapRow::new("Morning", [1.0, 4.0, 2.0]),
                    HeatmapRow::sparse("Evening", [Some(3.0), None, Some(8.0)]),
                ],
            )
            .scale("Less", "More")
            .build(cx),
        )
    };
    let mut rt = Runtime::new((), view, (600.0, 400.0), 1.0, false);
    rt.frame();
    assert_eq!(node(&mut rt, "hm:grid")["role"], "grid");
    assert_eq!(node(&mut rt, "hm:cell:1:2")["name"], "Evening, Wed: 8");
    assert!(rt.focus("hm:cell:0:0"));
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "hm:cell:1:1");
    key(&mut rt, "End");
    assert_eq!(focused(&rt), "hm:cell:1:2");
}

// ---- BreakdownList ----

#[derive(Default)]
struct Pages {
    opened: Option<usize>,
}

#[test]
fn a_breakdown_ranks_its_rows_folds_the_rest_and_links_them() {
    let view = |_: &Pages, cx: &Cx| {
        col().size(500.0, 500.0).child(
            BreakdownList::new(
                "bl",
                "Top pages",
                [
                    BreakdownItem::new("/blog", 50.0),
                    BreakdownItem::new("/", 400.0),
                    BreakdownItem::new("/docs", 120.0),
                    BreakdownItem::new("/legal", 5.0),
                ],
            )
            .headings("Page", "Visitors")
            .limit(2, "Other")
            .show_share(true)
            .on_press(|s: &mut Pages, _, i| s.opened = Some(i))
            .build(cx),
        )
    };
    let mut rt = Runtime::new(Pages::default(), view, (500.0, 500.0), 1.0, false);
    rt.frame();
    let (top, second, other) = (
        rect(&mut rt, "bl:row:1"),
        rect(&mut rt, "bl:row:2"),
        rect(&mut rt, "bl:other"),
    );
    assert!(top.y < second.y && second.y < other.y);
    assert!(rt.rect_of("bl:row:0").is_none(), "/blog is folded");
    assert_eq!(node(&mut rt, "bl:row:1")["role"], "link");
    assert!(rt.press_key("bl:row:2"));
    assert_eq!(rt.state().opened, Some(2));
    assert!(!rt.press_key("bl:other"));
}

// ---- LinearGauge ticks ----

#[test]
fn a_tick_gauge_fills_the_ticks_up_to_its_value_and_spreads_its_labels() {
    let view = |_: &(), cx: &Cx| {
        col().size(420.0, 200.0).pad(10.0).child(
            LinearGauge::new("Disk", 0.65)
                .key("g")
                .ticks(20)
                .labels(GaugeLabels::Custom(vec!["Low".into(), "High".into()]))
                .build(cx),
        )
    };
    let mut rt = Runtime::new((), view, (420.0, 200.0), 1.0, false);
    rt.frame();
    let (first, last) = (rect(&mut rt, "g:tick:0"), rect(&mut rt, "g:tick:19"));
    assert!(last.x > first.x + 300.0, "the ticks span the track");
    assert_eq!(node(&mut rt, "g")["role"], "progress-indicator");
}

// ---- Button lead ----

#[test]
fn a_lead_comes_before_the_words_and_the_spinner_takes_its_place_while_loading() {
    let view = |loading: &bool, cx: &Cx| {
        col().size(300.0, 100.0).pad(10.0).child(
            Button::new("b", "Brand")
                .lead(el().key("chip").size(12.0, 12.0))
                .loading(*loading)
                .build(cx),
        )
    };
    let mut rt = Runtime::new(false, view, (300.0, 100.0), 1.0, false);
    rt.frame();
    let (b, chip) = (rect(&mut rt, "b"), rect(&mut rt, "chip"));
    assert!(chip.x > b.x && chip.x + chip.w < b.x + b.w / 2.0);
    rt.update(|s, _| *s = true);
    rt.advance(1.0);
    // The spinner is over the lead's place, and the button is as wide as it was.
    let spinner = rect(&mut rt, "b:busy");
    assert!((spinner.center().x - chip.center().x).abs() < 1.0);
    assert_eq!(rect(&mut rt, "b").w, b.w);
}
