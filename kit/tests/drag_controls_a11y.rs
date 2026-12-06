//! WCAG 2.1.1 keyboard operability and WAI-ARIA 1.2 AccessKit parity tests for drag-driven
//! precision controls: [`ColorPicker`], [`SplitPane`], [`CurveEditor`], and [`ZoomPan`].

#![forbid(unsafe_code)]

mod common;

use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use common::{focused, key, node};
use weft::{Cx, El, KeyEvent, Runtime, col, text};
use weft_kit::{
    ColorPicker, CubicBezier, CurveEditor, Hsv, SplitAxis, SplitPane, ZoomPan, ZoomPanModel,
};

struct Ui {
    color: Hsv,
    h_ratio: f32,
    v_ratio: f32,
    curve: CubicBezier,
    zoom: ZoomPanModel,
}

impl Ui {
    fn new() -> Ui {
        Ui {
            color: Hsv::new(180.0, 0.5, 0.6, 0.5),
            h_ratio: 0.5,
            v_ratio: 0.4,
            curve: CubicBezier::new(0.25, 0.10, 0.75, 0.90),
            zoom: ZoomPanModel::new(),
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .key("root")
        .w(600.0)
        .gap(12.0)
        .child(
            ColorPicker::new("cp", "Accent color", s.color)
                .alpha(true)
                .on_change(|st: &mut Ui, _, hsv| st.color = hsv)
                .build(cx),
        )
        .child(
            SplitPane::new("sph", s.h_ratio, text("Left"), text("Right"))
                .axis(SplitAxis::Horizontal)
                .label("Resize columns")
                .on_change(|st: &mut Ui, _, r| st.h_ratio = r)
                .build(cx)
                .h(80.0),
        )
        .child(
            SplitPane::new("spv", s.v_ratio, text("Top"), text("Bottom"))
                .axis(SplitAxis::Vertical)
                .label("Resize rows")
                .on_change(|st: &mut Ui, _, r| st.v_ratio = r)
                .build(cx)
                .h(80.0),
        )
        .child(
            CurveEditor::new("ce", s.curve)
                .on_change(|st: &mut Ui, _, bez| st.curve = bez)
                .build(cx),
        )
        .child(
            ZoomPan::new(
                "zp",
                "Interactive diagram",
                &s.zoom,
                |st: &mut Ui| &mut st.zoom,
                text("Stage"),
            )
            .build(cx),
        )
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (640.0, 1400.0), 1.0, false);
    rt.advance(0.0);
    rt
}

fn a11y_adjust(
    rt: &mut Runtime<Ui>,
    target_key: &str,
    action: Action,
    data: Option<ActionData>,
) -> bool {
    let id = NodeId(node(rt, target_key)["id"].as_u64().unwrap());
    rt.a11y_action(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: id,
        data,
    })
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

// ---- ColorPicker ----

#[test]
fn color_picker_exposes_slider_roles_labels_ranges_and_value_text() {
    let mut rt = runtime();

    let sv = node(&mut rt, "cp:sv");
    assert_eq!(sv["role"], "slider");
    assert_eq!(sv["name"], "Saturation and value");
    assert_eq!(sv["value"], "S 50%, V 60%");

    let hue = node(&mut rt, "cp:hue");
    assert_eq!(hue["role"], "slider");
    assert_eq!(hue["name"], "Hue");
    assert_eq!(hue["value"], "180°");
    assert_eq!(
        (
            hue["now"].as_f64(),
            hue["min"].as_f64(),
            hue["max"].as_f64()
        ),
        (Some(180.0), Some(0.0), Some(360.0))
    );

    let alpha = node(&mut rt, "cp:alpha");
    assert_eq!(alpha["role"], "slider");
    assert_eq!(alpha["name"], "Alpha");
    assert_eq!(alpha["value"], "50%");
    assert_eq!(
        (
            alpha["now"].as_f64(),
            alpha["min"].as_f64(),
            alpha["max"].as_f64()
        ),
        (Some(0.5), Some(0.0), Some(1.0))
    );
}

#[test]
fn color_picker_sv_pad_responds_to_arrows_shift_and_home_end() {
    let mut rt = runtime();
    assert!(rt.focus("cp:sv"));

    key(&mut rt, "ArrowRight");
    assert!(approx(rt.state().color.s, 0.55));
    assert!(approx(rt.state().color.v, 0.60));

    key(&mut rt, "ArrowUp");
    assert!(approx(rt.state().color.v, 0.65));

    // Fine step with Shift (0.01)
    rt.key_down(&KeyEvent::new("ArrowLeft").shift());
    assert!(approx(rt.state().color.s, 0.54));
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    assert!(approx(rt.state().color.v, 0.64));

    // Modifier chords are ignored
    rt.key_down(&KeyEvent::new("ArrowRight").cmd());
    rt.key_down(&KeyEvent::new("ArrowUp").ctrl());
    rt.key_down(&KeyEvent::new("ArrowLeft").alt());
    assert!(approx(rt.state().color.s, 0.54));
    assert!(approx(rt.state().color.v, 0.64));

    // Home/End clamp to 0.0 / 1.0
    key(&mut rt, "Home");
    assert!(approx(rt.state().color.s, 0.0));
    assert!(approx(rt.state().color.v, 0.0));

    key(&mut rt, "End");
    assert!(approx(rt.state().color.s, 1.0));
    assert!(approx(rt.state().color.v, 1.0));
    assert_eq!(node(&mut rt, "cp:sv")["value"], "S 100%, V 100%");
}

#[test]
fn color_picker_hue_bar_supports_keyboard_and_a11y_adjust() {
    let mut rt = runtime();
    assert!(rt.focus("cp:hue"));

    key(&mut rt, "ArrowRight");
    assert!(approx(rt.state().color.h, 185.0));
    key(&mut rt, "ArrowDown");
    assert!(approx(rt.state().color.h, 180.0));
    key(&mut rt, "PageUp");
    assert!(approx(rt.state().color.h, 210.0));
    key(&mut rt, "PageDown");
    assert!(approx(rt.state().color.h, 180.0));
    key(&mut rt, "Home");
    assert!(approx(rt.state().color.h, 0.0));
    key(&mut rt, "End");
    assert!(rt.state().color.h >= 359.0 && rt.state().color.h < 360.0);

    // AccessKit Adjust actions
    assert!(a11y_adjust(
        &mut rt,
        "cp:hue",
        Action::SetValue,
        Some(ActionData::NumericValue(120.0))
    ));
    assert!(approx(rt.state().color.h, 120.0));

    assert!(a11y_adjust(&mut rt, "cp:hue", Action::Increment, None));
    assert!(approx(rt.state().color.h, 125.0));

    assert!(a11y_adjust(&mut rt, "cp:hue", Action::Decrement, None));
    assert!(approx(rt.state().color.h, 120.0));

    // Non-finite SetValue is ignored
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        a11y_adjust(
            &mut rt,
            "cp:hue",
            Action::SetValue,
            Some(ActionData::NumericValue(bad)),
        );
        assert!(approx(rt.state().color.h, 120.0));
    }

    // Out-of-range finite SetValue clamps cleanly
    assert!(a11y_adjust(
        &mut rt,
        "cp:hue",
        Action::SetValue,
        Some(ActionData::NumericValue(900.0))
    ));
    assert!(rt.state().color.h >= 0.0 && rt.state().color.h < 360.0);
    assert!(a11y_adjust(
        &mut rt,
        "cp:hue",
        Action::SetValue,
        Some(ActionData::NumericValue(-25.0))
    ));
    assert!(approx(rt.state().color.h, 0.0));
}

#[test]
fn color_picker_alpha_bar_supports_keyboard_and_a11y_adjust() {
    let mut rt = runtime();
    assert!(rt.focus("cp:alpha"));

    key(&mut rt, "ArrowRight");
    assert!(approx(rt.state().color.a, 0.55));
    key(&mut rt, "ArrowLeft");
    assert!(approx(rt.state().color.a, 0.50));
    key(&mut rt, "PageUp");
    assert!(approx(rt.state().color.a, 0.70));
    key(&mut rt, "PageDown");
    assert!(approx(rt.state().color.a, 0.50));
    key(&mut rt, "Home");
    assert!(approx(rt.state().color.a, 0.0));
    key(&mut rt, "End");
    assert!(approx(rt.state().color.a, 1.0));

    // AccessKit Adjust actions
    assert!(a11y_adjust(
        &mut rt,
        "cp:alpha",
        Action::SetValue,
        Some(ActionData::NumericValue(0.40))
    ));
    assert!(approx(rt.state().color.a, 0.40));
    assert_eq!(node(&mut rt, "cp:alpha")["value"], "40%");

    assert!(a11y_adjust(&mut rt, "cp:alpha", Action::Increment, None));
    assert!(approx(rt.state().color.a, 0.45));
    assert!(a11y_adjust(&mut rt, "cp:alpha", Action::Decrement, None));
    assert!(approx(rt.state().color.a, 0.40));

    // Non-finite SetValue is ignored
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        a11y_adjust(
            &mut rt,
            "cp:alpha",
            Action::SetValue,
            Some(ActionData::NumericValue(bad)),
        );
        assert!(approx(rt.state().color.a, 0.40));
    }

    // Out-of-range finite SetValue clamps to 0.0..=1.0
    assert!(a11y_adjust(
        &mut rt,
        "cp:alpha",
        Action::SetValue,
        Some(ActionData::NumericValue(4.2))
    ));
    assert!(approx(rt.state().color.a, 1.0));
    assert!(a11y_adjust(
        &mut rt,
        "cp:alpha",
        Action::SetValue,
        Some(ActionData::NumericValue(-1.5))
    ));
    assert!(approx(rt.state().color.a, 0.0));
}

// ---- SplitPane ----

#[test]
fn split_pane_exposes_value_text_and_supports_a11y_adjust_and_keyboard() {
    let mut rt = runtime();

    let div = node(&mut rt, "sph:divider");
    assert_eq!(div["role"], "slider");
    assert_eq!(div["name"], "Resize columns");
    assert_eq!(div["value"], "50%");

    // Keyboard stepping (horizontal)
    assert!(rt.focus("sph:divider"));
    key(&mut rt, "ArrowRight");
    assert!(approx(rt.state().h_ratio, 0.54));
    assert_eq!(node(&mut rt, "sph:divider")["value"], "54%");
    key(&mut rt, "Home");
    assert!(approx(rt.state().h_ratio, 0.15));
    key(&mut rt, "End");
    assert!(approx(rt.state().h_ratio, 0.85));

    // Keyboard stepping (vertical)
    assert!(rt.focus("spv:divider"));
    key(&mut rt, "ArrowDown");
    assert!(approx(rt.state().v_ratio, 0.44));
    key(&mut rt, "ArrowUp");
    assert!(approx(rt.state().v_ratio, 0.40));

    // AccessKit Adjust actions
    assert!(a11y_adjust(
        &mut rt,
        "sph:divider",
        Action::SetValue,
        Some(ActionData::NumericValue(0.60))
    ));
    assert!(approx(rt.state().h_ratio, 0.60));
    assert_eq!(node(&mut rt, "sph:divider")["value"], "60%");

    assert!(a11y_adjust(&mut rt, "sph:divider", Action::Increment, None));
    assert!(approx(rt.state().h_ratio, 0.64));

    assert!(a11y_adjust(&mut rt, "sph:divider", Action::Decrement, None));
    assert!(approx(rt.state().h_ratio, 0.60));

    // Non-finite SetValue is ignored
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        a11y_adjust(
            &mut rt,
            "sph:divider",
            Action::SetValue,
            Some(ActionData::NumericValue(bad)),
        );
        assert!(approx(rt.state().h_ratio, 0.60));
    }

    // Finite out-of-range clamps to [0.15, 0.85]
    assert!(a11y_adjust(
        &mut rt,
        "sph:divider",
        Action::SetValue,
        Some(ActionData::NumericValue(2.0))
    ));
    assert!(approx(rt.state().h_ratio, 0.85));
    assert!(a11y_adjust(
        &mut rt,
        "sph:divider",
        Action::SetValue,
        Some(ActionData::NumericValue(-0.5))
    ));
    assert!(approx(rt.state().h_ratio, 0.15));
}

// ---- CurveEditor ----

#[test]
fn curve_editor_handles_are_focusable_and_keyboard_adjustable() {
    let mut rt = runtime();

    let p1 = node(&mut rt, "ce:p1");
    assert_eq!(p1["role"], "slider");
    assert_eq!(p1["name"], "Control point 1");
    assert_eq!(p1["value"], "x 0.25, y 0.10");

    let p2 = node(&mut rt, "ce:p2");
    assert_eq!(p2["role"], "slider");
    assert_eq!(p2["name"], "Control point 2");
    assert_eq!(p2["value"], "x 0.75, y 0.90");

    // Focus P1 and nudge by 0.05 / 0.01 (Shift)
    assert!(rt.focus("ce:p1"));
    key(&mut rt, "ArrowRight");
    assert!(approx(rt.state().curve.x1, 0.30));
    key(&mut rt, "ArrowUp");
    assert!(approx(rt.state().curve.y1, 0.15));
    rt.key_down(&KeyEvent::new("ArrowLeft").shift());
    assert!(approx(rt.state().curve.x1, 0.29));
    rt.key_down(&KeyEvent::new("ArrowDown").shift());
    assert!(approx(rt.state().curve.y1, 0.14));

    // Switch focus from P1 -> P2 via '2', then nudge P2
    key(&mut rt, "2");
    assert_eq!(focused(&rt), "ce:p2");
    key(&mut rt, "ArrowLeft");
    assert!(approx(rt.state().curve.x2, 0.70));
    key(&mut rt, "ArrowUp");
    assert!(approx(rt.state().curve.y2, 0.95));

    // Clamping to valid CubicBezier bounds (x in 0..=1, y in -0.35..=1.35)
    for _ in 0..20 {
        key(&mut rt, "ArrowUp");
    }
    assert!(approx(rt.state().curve.y2, 1.35));
    key(&mut rt, "Home");
    assert!(approx(rt.state().curve.x2, 0.0));
    assert!(approx(rt.state().curve.y2, 0.0));
    key(&mut rt, "End");
    assert!(approx(rt.state().curve.x2, 1.0));
    assert!(approx(rt.state().curve.y2, 1.0));

    // Switch focus back P2 -> P1 via '1'
    key(&mut rt, "1");
    assert_eq!(focused(&rt), "ce:p1");
}

// ---- ZoomPan ----

#[test]
fn zoom_pan_viewport_supports_keyboard_pan_zoom_and_reset() {
    let mut rt = runtime();

    let vp = node(&mut rt, "zp");
    assert_eq!(vp["role"], "group");
    assert_eq!(vp["name"], "Interactive diagram");
    assert_eq!(vp["value"], "100%");

    assert!(rt.focus("zp"));
    assert_eq!(focused(&rt), "zp");

    // Keyboard panning by 24 px
    key(&mut rt, "ArrowRight");
    assert!(approx(rt.state().zoom.pan_x, -24.0));
    key(&mut rt, "ArrowLeft");
    assert!(approx(rt.state().zoom.pan_x, 0.0));
    key(&mut rt, "ArrowDown");
    assert!(approx(rt.state().zoom.pan_y, -24.0));
    key(&mut rt, "ArrowUp");
    assert!(approx(rt.state().zoom.pan_y, 0.0));

    // Keyboard zoom in (+ / =), zoom out (-), and reset (0)
    rt.key_down(&KeyEvent::new("+").shift());
    assert!(approx(rt.state().zoom.zoom, 1.25));
    assert_eq!(node(&mut rt, "zp")["value"], "125%");

    key(&mut rt, "=");
    assert!(approx(rt.state().zoom.zoom, 1.25 * 1.25));

    key(&mut rt, "-");
    assert!(approx(rt.state().zoom.zoom, 1.25 * 1.25 * 0.8));

    // Pan away then reset with '0'
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowDown");
    assert!(!approx(rt.state().zoom.pan_x, 0.0));
    key(&mut rt, "0");
    assert!(approx(rt.state().zoom.pan_x, 0.0));
    assert!(approx(rt.state().zoom.pan_y, 0.0));
    assert!(approx(rt.state().zoom.zoom, 1.0));

    // Modifier chords are ignored
    rt.key_down(&KeyEvent::new("ArrowRight").cmd());
    rt.key_down(&KeyEvent::new("=").ctrl());
    assert!(approx(rt.state().zoom.pan_x, 0.0));
    assert!(approx(rt.state().zoom.zoom, 1.0));
}
