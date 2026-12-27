//! Progress, spinner, badge, avatar, banner and toasts: what they show, what a tool is told, and
//! how often they ask for a frame.

use crate::common;

use std::cell::Cell;

use common::{focused, has, key, list, node, rect};
use weft::{Cx, El, Runtime, announced, col};
use weft_kit::{
    Avatar, Banner, Button, ProgressBar, Spinner, StatusIndicator, StatusState, Tag, Toast,
    ToastPlace, ToastStack, Toasts, Tone, Tooltip, TooltipModel,
};

struct Ui {
    value: Option<f64>,
    toasts: Toasts,
    place: ToastPlace,
    actions: Vec<u64>,
    views: Cell<u32>,
    dismissed: bool,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    s.views.set(s.views.get() + 1);
    col()
        .key("root")
        .w(500.0)
        .pad(20.0)
        .gap(10.0)
        .child(
            ProgressBar::new("p", "Upload")
                .value(s.value)
                .value_text("Almost")
                .build(cx),
        )
        .child(Spinner::new("sp", "Working").size(24.0).build(cx))
        .child(Tag::new("99+").tone(Tone::Danger).key("badge").build(cx))
        .child(Tag::dot("Online").key("dot").build(cx))
        .child(
            Avatar::new("Ada Lovelace", "AL")
                .status(Tone::Success, "Online")
                .key("av")
                .build(cx),
        )
        .child(
            Banner::new("warn", Tone::Warning, "Storage is almost full.")
                .title("Storage")
                .action("Free space", |_: &mut Ui, _| {})
                .dismiss("Dismiss", |s: &mut Ui, _| s.dismissed = true)
                .build(cx),
        )
        .child(Banner::new("note", Tone::Accent, "Nothing to do.").build(cx))
        .child(
            ToastStack::new(
                "toasts",
                "Notifications",
                "Close",
                &s.toasts,
                |s: &mut Ui| &mut s.toasts,
            )
            .place(s.place)
            .on_action(|s: &mut Ui, _, id| s.actions.push(id))
            .build(cx),
        )
}

fn ui(value: Option<f64>) -> Ui {
    Ui {
        value,
        toasts: Toasts::new(2),
        place: ToastPlace::BottomRight,
        actions: Vec::new(),
        views: Cell::new(0),
        dismissed: false,
    }
}

fn runtime(value: Option<f64>) -> Runtime<Ui> {
    let mut rt = Runtime::new(ui(value), view, (600.0, 900.0), 1.0, false);
    rt.advance(0.0);
    rt
}

fn frames(rt: &mut Runtime<Ui>, seconds: f32) -> u32 {
    let before = rt.state().views.get();
    for _ in 0..(seconds * 60.0) as u32 {
        rt.advance(1.0 / 60.0);
    }
    rt.state().views.get() - before
}

// ---- Progress and spinner ----

#[test]
fn a_value_outside_the_bar_is_limited_and_the_fill_stays_inside() {
    for (given, now) in [(1.7, 100.0), (-1.0, 0.0), (f64::NAN, 0.0), (0.25, 25.0)] {
        let mut rt = runtime(Some(given));
        let n = node(&mut rt, "p");
        assert_eq!(n["now"].as_f64(), Some(now), "for {given}");
        assert_eq!(n["value"], "Almost");
        let (bar, fill) = (rect(&mut rt, "p"), rect(&mut rt, "p:fill"));
        assert!(fill.x >= bar.x - 0.01 && fill.x + fill.w <= bar.x + bar.w + 0.01);
        assert!(
            (fill.w - bar.w * (now as f32 / 100.0)).abs() < 1.0,
            "for {given}"
        );
    }
}

#[test]
fn a_bar_with_no_end_is_busy_and_runs_back_and_forth_inside_itself() {
    let mut rt = runtime(None);
    let n = node(&mut rt, "p");
    assert!(has(&n, "busy"));
    assert!(n["now"].is_null(), "no value to report");
    let bar = rect(&mut rt, "p");
    let mut seen = Vec::new();
    for _ in 0..40 {
        for _ in 0..4 {
            rt.advance(1.0 / 60.0);
        }
        let run = rect(&mut rt, "p:run");
        assert!(
            run.x >= bar.x - 0.5 && run.x + run.w <= bar.x + bar.w + 0.5,
            "{run:?}"
        );
        seen.push(run.x);
    }
    let (lo, hi) = seen
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), &x| (l.min(x), h.max(x)));
    assert!(hi - lo > bar.w * 0.4, "it travelled: {lo}..{hi}");
    assert!(seen.windows(2).any(|w| w[1] < w[0]), "and came back");
}

#[test]
fn a_bar_with_no_end_and_a_spinner_ask_for_a_frame_ten_to_twenty_times_a_second() {
    let mut rt = runtime(None);
    let ran = frames(&mut rt, 1.0);
    assert!(
        (15..=22).contains(&ran),
        "the view ran {ran} times in one second at sixty frames a second"
    );
}

#[test]
fn when_motion_is_reduced_nothing_runs_by_itself() {
    let mut rt = runtime(None);
    rt.set_reduced_motion(true);
    rt.advance(0.0);
    let before = rect(&mut rt, "p:run");
    let ran = frames(&mut rt, 1.0);
    assert_eq!(ran, 0, "no frame was asked for");
    assert_eq!(rect(&mut rt, "p:run"), before);
    // It rests in the middle, and tools still hear that it is busy.
    let bar = rect(&mut rt, "p");
    assert!((before.x + before.w / 2.0 - (bar.x + bar.w / 2.0)).abs() < 1.0);
    assert!(has(&node(&mut rt, "p"), "busy"));
    assert!(has(&node(&mut rt, "sp"), "busy"));
}

#[test]
fn a_spinner_is_the_size_asked_for_and_is_named() {
    let mut rt = runtime(Some(0.5));
    let s = rect(&mut rt, "sp");
    assert_eq!((s.w, s.h), (24.0, 24.0));
    assert_eq!(node(&mut rt, "sp")["name"], "Working");
}

// ---- Tag, avatar, banner ----

#[test]
fn a_dot_has_a_name_and_no_words_and_an_avatar_names_the_person_and_the_status() {
    let mut rt = runtime(Some(0.5));
    let dot = node(&mut rt, "dot");
    assert_eq!(
        (dot["role"].as_str(), dot["name"].as_str()),
        (Some("image"), Some("Online"))
    );
    assert_eq!(rect(&mut rt, "dot").w, 8.0);
    let av = node(&mut rt, "av");
    assert_eq!(av["name"], "Ada Lovelace, Online");
    assert_eq!(av["role"], "image");
    let (av, badge) = (rect(&mut rt, "av"), rect(&mut rt, "badge"));
    assert_eq!((av.w, av.h), (32.0, 32.0));
    assert!(badge.h < 24.0 && badge.w > badge.h);
}

#[test]
fn a_warning_is_an_alert_a_note_is_a_status_and_the_button_closes_the_banner() {
    let mut rt = runtime(Some(0.5));
    assert_eq!(node(&mut rt, "warn")["role"], "alert");
    assert_eq!(node(&mut rt, "note")["role"], "status");
    assert_eq!(node(&mut rt, "warn:dismiss")["name"], "Dismiss");
    assert!(rt.press_key("warn:dismiss"));
    assert!(rt.state().dismissed);
    let (b, root) = (rect(&mut rt, "warn"), rect(&mut rt, "root"));
    assert!(
        (b.w - (root.w - 40.0)).abs() < 1.0,
        "a banner has the width of what it is in"
    );
}

// ---- Toasts ----

fn push(rt: &mut Runtime<Ui>, toast: Toast) -> u64 {
    let id = rt.update(|s, _| s.toasts.push(toast));
    rt.advance(0.0);
    id
}

#[test]
fn a_stack_sits_in_its_corner_with_a_margin_from_the_window() {
    let mut rt = runtime(Some(0.5));
    let id = push(&mut rt, Toast::new(Tone::Neutral, "Hello"));
    rt.advance(1.0); // its slide in is over
    let t = rect(&mut rt, &format!("toasts:{id}"));
    assert_eq!(t.w, 360.0);
    assert!(
        (t.x + t.w - 584.0).abs() < 0.5 && (t.y + t.h - 884.0).abs() < 0.5,
        "{t:?}"
    );
    rt.update(|s, _| s.place = ToastPlace::TopLeft);
    rt.advance(1.0);
    let t = rect(&mut rt, &format!("toasts:{id}"));
    assert!(
        (t.x - 16.0).abs() < 0.5 && (t.y - 16.0).abs() < 0.5,
        "{t:?}"
    );
}

#[test]
fn a_centred_stack_is_in_the_middle_of_the_window() {
    let mut rt = runtime(Some(0.5));
    rt.update(|s, _| s.place = ToastPlace::TopCenter);
    let id = push(&mut rt, Toast::new(Tone::Neutral, "Hello"));
    // The stack glides to its new place and the notice slides in: measure once both are over.
    rt.advance(1.0);
    let t = rect(&mut rt, &format!("toasts:{id}"));
    assert!((t.x + t.w / 2.0 - 300.0).abs() < 1.0, "{t:?}");
}

#[test]
fn danger_and_warning_are_alerts_the_rest_are_statuses_and_the_stack_is_a_polite_region() {
    let mut rt = runtime(Some(0.5));
    let a = push(&mut rt, Toast::new(Tone::Danger, "Failed").sticky());
    let b = push(&mut rt, Toast::new(Tone::Success, "Saved"));
    assert_eq!(node(&mut rt, &format!("toasts:{a}"))["role"], "alert");
    assert_eq!(node(&mut rt, &format!("toasts:{b}"))["role"], "status");
    assert_eq!(node(&mut rt, "toasts")["name"], "Notifications");
    assert_eq!(node(&mut rt, &format!("toasts:{a}:close"))["name"], "Close");
}

#[test]
fn a_new_toast_is_told_to_a_person_who_cannot_see_it() {
    let mut rt = runtime(Some(0.5));
    rt.set_a11y_active(true);
    rt.a11y_update().expect("the whole tree");
    push(&mut rt, Toast::new(Tone::Success, "Changes saved."));
    let mut told = Vec::new();
    for _ in 0..30 {
        rt.advance(0.1);
        if let Some(update) = rt.a11y_update() {
            told.extend(announced(&update));
        }
    }
    assert!(
        told.iter().any(|(_, text)| text.contains("Changes saved.")),
        "{told:?}"
    );
}

#[test]
fn only_as_many_show_as_the_limit_and_the_others_begin_their_time_when_they_show() {
    let mut rt = runtime(Some(0.5));
    let ids: Vec<u64> = (1..=3)
        .map(|i| {
            push(
                &mut rt,
                Toast::new(Tone::Neutral, format!("m{i}")).stay(2.0),
            )
        })
        .collect();
    assert!(rt.rect_of(&format!("toasts:{}", ids[1])).is_some());
    assert!(
        rt.rect_of(&format!("toasts:{}", ids[2])).is_none(),
        "the third waits"
    );
    for _ in 0..(1.5 * 60.0) as u32 {
        rt.advance(1.0 / 60.0);
    }
    assert!(rt.rect_of(&format!("toasts:{}", ids[0])).is_some());
    for _ in 0..(0.8 * 60.0) as u32 {
        rt.advance(1.0 / 60.0);
    }
    // The first two have gone and the third shows with all of its two seconds.
    assert!(rt.rect_of(&format!("toasts:{}", ids[0])).is_none());
    assert!(rt.rect_of(&format!("toasts:{}", ids[2])).is_some());
    for _ in 0..(1.5 * 60.0) as u32 {
        rt.advance(1.0 / 60.0);
    }
    assert!(rt.rect_of(&format!("toasts:{}", ids[2])).is_some());
}

#[test]
fn time_stands_still_while_the_pointer_or_the_keyboard_is_on_a_toast() {
    let mut rt = runtime(Some(0.5));
    let id = push(&mut rt, Toast::new(Tone::Neutral, "Hold on").stay(1.0));
    let t = rect(&mut rt, &format!("toasts:{id}"));
    rt.pointer_move(t.x + 20.0, t.y + 10.0);
    for _ in 0..(5.0 * 60.0) as u32 {
        rt.advance(1.0 / 60.0);
    }
    assert!(
        rt.rect_of(&format!("toasts:{id}")).is_some(),
        "held by the pointer"
    );
    rt.pointer_leave();
    for _ in 0..(1.3 * 60.0) as u32 {
        rt.advance(1.0 / 60.0);
    }
    assert!(
        rt.rect_of(&format!("toasts:{id}")).is_none(),
        "and gone once it left"
    );

    let id = push(&mut rt, Toast::new(Tone::Neutral, "Keys").stay(1.0));
    assert!(rt.focus(&format!("toasts:{id}:close")));
    for _ in 0..(5.0 * 60.0) as u32 {
        rt.advance(1.0 / 60.0);
    }
    assert!(
        rt.rect_of(&format!("toasts:{id}")).is_some(),
        "held by the keyboard"
    );
    assert_eq!(focused(&rt), format!("toasts:{id}:close"));
}

#[test]
fn a_toast_with_nothing_to_time_does_not_wake_the_window() {
    let mut rt = runtime(Some(0.5));
    // The spinner is what moves otherwise.
    rt.set_reduced_motion(true);
    push(&mut rt, Toast::new(Tone::Danger, "Stuck").sticky());
    let ran = frames(&mut rt, 1.0);
    assert_eq!(ran, 0);
}

#[test]
fn the_action_closes_the_toast_and_tells_the_app_which_one() {
    let mut rt = runtime(Some(0.5));
    let a = push(&mut rt, Toast::new(Tone::Neutral, "One").action("Undo"));
    let b = push(&mut rt, Toast::new(Tone::Neutral, "Two").action("Undo"));
    assert!(rt.press_key(&format!("toasts:{b}:action")));
    assert_eq!(rt.state().actions, [b]);
    rt.advance(1.0);
    assert!(rt.rect_of(&format!("toasts:{b}")).is_none());
    assert!(rt.rect_of(&format!("toasts:{a}")).is_some());
    assert!(rt.press_key(&format!("toasts:{a}:close")));
    assert_eq!(rt.state().actions, [b], "close is not the action");
    assert!(rt.state().toasts.is_empty());
}

// ---- Tooltip & idle wakeups ----

struct TipUi {
    tip: TooltipModel,
    pulse: bool,
}

fn tip_view(s: &TipUi, cx: &Cx) -> El<TipUi> {
    col()
        .key("root")
        .w(500.0)
        .pad(40.0)
        .gap(16.0)
        .child(
            Tooltip::new(
                "tip",
                Button::new("tip-btn", "Command Palette").build(cx),
                "Quick command palette",
            )
            .delay(0.4)
            .bind(&s.tip, |u: &mut TipUi| &mut u.tip)
            .build(cx),
        )
        .child(
            StatusIndicator::state(StatusState::Online)
                .key("st-online")
                .pulse(s.pulse)
                .build(cx),
        )
        .child(
            StatusIndicator::tone(Tone::Success)
                .key("rad-live")
                .label("Live")
                .pulse(s.pulse)
                .dot_only()
                .build(cx),
        )
}

fn tip_runtime(pulse: bool) -> Runtime<TipUi> {
    let mut rt = Runtime::new(
        TipUi {
            tip: TooltipModel::new(),
            pulse,
        },
        tip_view,
        (600.0, 400.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    rt
}

#[test]
fn idle_tooltip_and_paused_status_indicators_schedule_zero_timers() {
    let mut rt = tip_runtime(false);
    assert!(
        rt.timer_delay().is_none(),
        "idle tooltip + paused StatusIndicator must not arm timers, got {:?}",
        rt.timer_delay()
    );

    // Enabling pulse on StatusIndicator arms a phase timer again.
    rt.update(|s, _| s.pulse = true);
    rt.advance(0.0);
    assert!(rt.timer_delay().is_some());
}

#[test]
fn tooltip_arms_timer_only_while_waiting_and_dismisses_on_escape_when_hovered() {
    let mut rt = tip_runtime(false);
    assert!(rt.timer_delay().is_none());

    // Hovering trigger arms the open-delay timer.
    let anchor = rect(&mut rt, "tip:anchor");
    rt.pointer_move(anchor.x + anchor.w / 2.0, anchor.y + anchor.h / 2.0);
    rt.advance(0.0);
    assert!(
        rt.timer_delay().is_some(),
        "hovering must arm the delay timer while waiting to open"
    );
    assert!(rt.rect_of("tip:tip").is_none());

    // Advance past the 0.4s open delay so the tooltip opens and settles.
    for _ in 0..12 {
        rt.advance(0.05);
    }
    assert!(rt.rect_of("tip:tip").is_some());
    assert!(
        rt.timer_delay().is_none(),
        "open stationary tooltip must disarm its timer, got {:?}",
        rt.timer_delay()
    );

    // WCAG 1.4.13 Hoverable: crossing onto the tooltip keeps it open and returns to 0 Hz.
    let bubble = rect(&mut rt, "tip:tip");
    rt.pointer_move(bubble.x + bubble.w / 2.0, bubble.y + bubble.h / 2.0);
    rt.advance(0.0);
    for _ in 0..8 {
        rt.advance(0.05);
    }
    assert!(rt.rect_of("tip:tip").is_some());
    assert!(rt.timer_delay().is_none());

    // WCAG 1.4.13 Dismissible: pressing Escape dismisses a hover-opened tooltip immediately
    // even when focus is not on the trigger.
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert!(rt.rect_of("tip:tip").is_none());
    assert!(rt.timer_delay().is_none());
}

#[test]
fn focused_tooltip_exposes_described_by_and_escape_dismisses_without_moving_focus() {
    let mut rt = tip_runtime(false);
    assert!(rt.focus("tip:anchor"));
    rt.advance(0.0);

    // Focusing opens immediately with 0 Hz idle timer and keeps focus on the trigger.
    assert!(rt.rect_of("tip:tip").is_some());
    assert_eq!(focused(&rt), "tip:anchor");
    assert!(rt.timer_delay().is_none());

    // WAI-ARIA APG Tooltip: trigger exposes described_by -> "{key}:tip" and bubble has tooltip role.
    let anchor = node(&mut rt, "tip:anchor");
    assert_eq!(list(&anchor, "described_by"), vec!["tip:tip"]);
    let tip = node(&mut rt, "tip:tip");
    assert_eq!(tip["role"], "tooltip");
    assert_eq!(tip["name"], "Quick command palette");

    // WCAG 1.4.13: Escape dismisses the tooltip immediately without moving keyboard focus.
    assert!(key(&mut rt, "Escape"));
    rt.advance(1.0);
    assert!(rt.rect_of("tip:tip").is_none());
    assert_eq!(focused(&rt), "tip:anchor");
    assert!(list(&node(&mut rt, "tip:anchor"), "described_by").is_empty());
    assert!(rt.timer_delay().is_none());
}
