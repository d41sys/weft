//! WAI-ARIA 1.2 semantics, keyboard navigation, and 0 Hz idle guarantees for `SwatchPicker`
//! (ColorSwatches), `Callout`, `StatusDot`, `ResultView`, and `EmptyState`.

#![forbid(unsafe_code)]

mod common;

use std::cell::Cell;

use common::{focused, has, key, node};
use weft::{Color, ColorExt, Cx, Direction, El, KeyEvent, Runtime, col};
use weft_kit::{
    Callout, EmptyState, ResultKind, ResultView, StatusDot, StatusState, Swatch, SwatchPicker, Tone,
};

struct Ui {
    accent: Option<String>,
    rtl: bool,
    views: Cell<u32>,
}

impl Ui {
    fn new() -> Ui {
        Ui {
            accent: Some("cyan".into()),
            rtl: false,
            views: Cell::new(0),
        }
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    s.views.set(s.views.get() + 1);
    col()
        .key("root")
        .w(600.0)
        .pad(16.0)
        .gap(12.0)
        .dir(if s.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        })
        .child(
            SwatchPicker::new(
                "sw",
                "Accent color",
                [
                    Swatch::new("cyan", "Tern Cyan", Color::hex(0x1BA6E0)),
                    Swatch::new("rose", "Rose", Color::hex(0xF06285)),
                    Swatch::new("amber", "Amber", Color::hex(0xE89B2E)),
                ],
                s.accent.as_deref(),
            )
            .on_select(|st: &mut Ui, _, id| st.accent = Some(id))
            .build(cx),
        )
        .child(
            SwatchPicker::new(
                "sw_empty",
                "Empty swatches",
                Vec::<Swatch>::new(),
                None::<&str>,
            )
            .on_select(|st: &mut Ui, _, id| st.accent = Some(id))
            .build(cx),
        )
        .child(
            Callout::new(Tone::Danger)
                .key("co_danger")
                .title("Deploy failed")
                .description("Rollback triggered automatically.")
                .build(cx),
        )
        .child(
            Callout::new(Tone::Warning)
                .key("co_warn")
                .title("Quota low")
                .description("Less than 10% remaining.")
                .build(cx),
        )
        .child(
            Callout::new(Tone::Success)
                .key("co_ok")
                .title("Saved")
                .description("Preferences updated.")
                .build(cx),
        )
        .child(
            Callout::new(Tone::Accent)
                .key("co_accent")
                .description("New version available.")
                .build(cx),
        )
        .child(
            Callout::new(Tone::Neutral)
                .key("co_neutral")
                .description("Note about settings.")
                .build(cx),
        )
        .child(
            StatusDot::state(StatusState::Degraded)
                .key("st_deg_dot")
                .dot_only()
                .build(cx),
        )
        .child(StatusDot::tone(Tone::Danger).key("st_tone").build(cx))
        .child(
            StatusDot::state(StatusState::Online)
                .key("st_online")
                .detail("99.98%")
                .pulse(false)
                .build(cx),
        )
        .child(
            StatusDot::state(StatusState::Offline)
                .key("st_plain")
                .build(cx),
        )
        .child(
            ResultView::new("rv_sub", ResultKind::Success, "Release published")
                .subtitle("Version 2.4 is live across all regions.")
                .build(cx),
        )
        .child(ResultView::new("rv_plain", ResultKind::Info, "Queued").build(cx))
        .child(
            EmptyState::new("es_msg", "No results")
                .message("Try broadening your search query.")
                .build(cx),
        )
        .child(EmptyState::new("es_plain", "Empty inbox").build(cx))
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::new(), view, (640.0, 960.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn swatch_picker_has_radiogroup_role_and_wai_aria_keyboard_navigation() {
    let mut rt = runtime();

    let group = node(&mut rt, "sw");
    assert_eq!(group["role"], "radio-group");
    assert_eq!(group["name"], "Accent color");

    assert!(rt.focus("sw:cyan"));
    assert!(has(&node(&mut rt, "sw:cyan"), "checked"));

    // ArrowRight moves forward and selects.
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().accent.as_deref(), Some("rose"));
    assert_eq!(focused(&rt), "sw:rose");
    assert!(has(&node(&mut rt, "sw:rose"), "checked"));

    // ArrowDown also moves forward.
    assert!(key(&mut rt, "ArrowDown"));
    assert_eq!(rt.state().accent.as_deref(), Some("amber"));
    assert_eq!(focused(&rt), "sw:amber");

    // Wrapping forward from last returns to first.
    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().accent.as_deref(), Some("cyan"));
    assert_eq!(focused(&rt), "sw:cyan");

    // Wrapping backward from first goes to last.
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(rt.state().accent.as_deref(), Some("amber"));
    assert_eq!(focused(&rt), "sw:amber");

    // ArrowUp moves backward.
    assert!(key(&mut rt, "ArrowUp"));
    assert_eq!(rt.state().accent.as_deref(), Some("rose"));
    assert_eq!(focused(&rt), "sw:rose");

    // Home jumps to first; End jumps to last.
    assert!(key(&mut rt, "Home"));
    assert_eq!(rt.state().accent.as_deref(), Some("cyan"));
    assert_eq!(focused(&rt), "sw:cyan");

    assert!(key(&mut rt, "End"));
    assert_eq!(rt.state().accent.as_deref(), Some("amber"));
    assert_eq!(focused(&rt), "sw:amber");

    // Modifier chords must NOT hijack navigation.
    for ev in [
        KeyEvent::new("ArrowLeft").ctrl(),
        KeyEvent::new("ArrowLeft").alt(),
        KeyEvent::new("ArrowLeft").cmd(),
        KeyEvent::new("ArrowLeft").shift(),
        KeyEvent::new("Home").shift(),
    ] {
        assert!(!rt.key_down(&ev), "modified {ev:?} must be ignored");
        assert_eq!(rt.state().accent.as_deref(), Some("amber"));
        assert_eq!(focused(&rt), "sw:amber");
    }
}

#[test]
fn swatch_picker_rtl_flips_horizontal_arrows_and_empty_is_safe() {
    let mut rt = runtime();
    rt.update(|s, _| s.rtl = true);
    rt.frame();

    assert!(rt.focus("sw:cyan"));
    // In RTL, ArrowLeft advances to the next swatch; ArrowRight steps back.
    assert!(key(&mut rt, "ArrowLeft"));
    assert_eq!(rt.state().accent.as_deref(), Some("rose"));
    assert_eq!(focused(&rt), "sw:rose");

    assert!(key(&mut rt, "ArrowRight"));
    assert_eq!(rt.state().accent.as_deref(), Some("cyan"));
    assert_eq!(focused(&rt), "sw:cyan");

    // Empty SwatchPicker still exposes radiogroup role and handles keys safely.
    let empty = node(&mut rt, "sw_empty");
    assert_eq!(empty["role"], "radio-group");
    assert!(empty["children"].is_null() || empty["children"].as_array().is_some_and(Vec::is_empty));
}

#[test]
fn callout_emits_alert_for_warning_and_danger_and_status_otherwise() {
    let mut rt = runtime();

    assert_eq!(node(&mut rt, "co_danger")["role"], "alert");
    assert_eq!(node(&mut rt, "co_warn")["role"], "alert");
    assert_eq!(node(&mut rt, "co_ok")["role"], "status");
    assert_eq!(node(&mut rt, "co_accent")["role"], "status");
    assert_eq!(node(&mut rt, "co_neutral")["role"], "status");
}

#[test]
fn status_dot_always_has_accessible_name_and_exposes_detail_as_description() {
    let mut rt = runtime();

    let dot_only = node(&mut rt, "st_deg_dot");
    assert_eq!(dot_only["role"], "status");
    assert_eq!(dot_only["name"], "Degraded");
    // Dot-only mode must NOT render a visible text label child.
    let dot_only_has_text = dot_only["children"].as_array().is_some_and(|cs| {
        cs.iter()
            .any(|c| c["role"] == "label" || c["name"] == "Degraded")
    });
    assert!(
        !dot_only_has_text,
        "dot_only() must keep the visual text hidden: {dot_only}"
    );

    let tone_only = node(&mut rt, "st_tone");
    assert_eq!(tone_only["role"], "status");
    assert!(
        tone_only["name"]
            .as_str()
            .is_some_and(|n| !n.trim().is_empty()),
        "StatusDot::tone() must still have a non-empty accessible name: {tone_only}"
    );

    let online = node(&mut rt, "st_online");
    assert_eq!(online["role"], "status");
    assert_eq!(online["name"], "Online");
    assert_eq!(online["description"], "99.98%");

    let plain = node(&mut rt, "st_plain");
    assert_eq!(plain["role"], "status");
    assert_eq!(plain["name"], "Offline");
    assert!(plain["description"].is_null());
}

#[test]
fn result_view_exposes_subtitle_as_description() {
    let mut rt = runtime();

    let with_sub = node(&mut rt, "rv_sub");
    assert_eq!(with_sub["role"], "region");
    assert_eq!(with_sub["name"], "Release published");
    assert_eq!(
        with_sub["description"],
        "Version 2.4 is live across all regions."
    );

    let plain = node(&mut rt, "rv_plain");
    assert_eq!(plain["role"], "region");
    assert_eq!(plain["name"], "Queued");
    assert!(plain["description"].is_null());
}

#[test]
fn empty_state_exposes_message_as_description() {
    let mut rt = runtime();

    let with_msg = node(&mut rt, "es_msg");
    assert_eq!(with_msg["role"], "group");
    assert_eq!(with_msg["name"], "No results");
    assert_eq!(with_msg["description"], "Try broadening your search query.");

    let plain = node(&mut rt, "es_plain");
    assert_eq!(plain["role"], "group");
    assert_eq!(plain["name"], "Empty inbox");
    assert!(plain["description"].is_null());
}

#[test]
fn all_five_widgets_idle_at_zero_hz() {
    let mut rt = runtime();
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(!rt.is_animating());
    assert!(!rt.is_moving());

    let before = rt.state().views.get();
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    let after = rt.state().views.get();
    assert_eq!(after - before, 0, "resting widgets must stay at 0 Hz idle");
}
