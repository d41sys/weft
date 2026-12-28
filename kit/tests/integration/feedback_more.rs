//! The announce tag, the banner's icon, stacked toasts, the logo loader and the mascot panel.

use crate::common;

use std::cell::Cell;

use common::{has, node, rect};
use weft::{Builtin, Cx, El, Runtime, col, el, text};
use weft_kit::{Banner, Button, LogoLoader, MascotPanel, Tag, Toast, ToastStack, Toasts, Tone};

struct Ui {
    toasts: Toasts,
    loading: bool,
    custom: bool,
    pressed: u32,
    closed: bool,
    views: Cell<u32>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    s.views.set(s.views.get() + 1);
    let mut loader = LogoLoader::new("loader", "Loading").loading(s.loading);
    if s.custom {
        loader = loader.mark(el().key("mark").size(24.0, 24.0));
    }
    col()
        .key("root")
        .w(500.0)
        .pad(20.0)
        .gap(10.0)
        .child(
            Tag::announce("Version 3 is out")
                .key("news")
                .lead("New")
                .on_press(|s: &mut Ui, _| s.pressed += 1)
                .build(cx),
        )
        .child(
            Banner::new("with", Tone::Danger, "Upload failed.")
                .child(el().key("with:probe").size(4.0, 4.0))
                .build(cx),
        )
        .child(
            Banner::new("without", Tone::Danger, "Upload failed.")
                .show_icon(false)
                .child(el().key("without:probe").size(4.0, 4.0))
                .build(cx),
        )
        .child(
            Banner::new("own", Tone::Accent, "Tip.")
                .icon(Builtin::Sparkle)
                .build(cx),
        )
        .child(loader.build(cx))
        .child(
            MascotPanel::new(
                "mascot",
                el().key("mascot:face").size(48.0, 48.0),
                "I sorted your inbox.",
            )
            .title("Done")
            .action(Button::new("mascot:undo", "Undo").build(cx))
            .dismiss("Close", |s: &mut Ui, _| s.closed = true)
            .build(cx),
        )
        .child(
            MascotPanel::new("tall", el().key("tall:face").size(48.0, 48.0), "Hello")
                .stacked(true)
                .build(cx),
        )
        .child(
            ToastStack::new(
                "toasts",
                "Notifications",
                "Close",
                &s.toasts,
                |s: &mut Ui| &mut s.toasts,
            )
            .stacked(true)
            .build(cx),
        )
        .child(text("end"))
}

fn runtime() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            toasts: Toasts::new(3),
            loading: false,
            custom: false,
            pressed: 0,
            closed: false,
            views: Cell::new(0),
        },
        view,
        (600.0, 1000.0),
        1.0,
        false,
    );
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

#[test]
fn an_announcement_is_a_link_named_by_its_words_with_its_badge_in_front() {
    let mut rt = runtime();
    let n = node(&mut rt, "news");
    assert_eq!(n["role"], "link");
    assert_eq!(n["name"], "Version 3 is out");
    let (tag, lead) = (rect(&mut rt, "news"), rect(&mut rt, "news:lead"));
    assert!(
        lead.x - tag.x < 6.0,
        "the badge leads the pill: {tag:?} {lead:?}"
    );
    assert!(rt.press_key("news"));
    assert_eq!(rt.state().pressed, 1);
}

#[test]
fn a_banner_shows_its_severity_icon_unless_told_not_to() {
    let mut rt = runtime();
    let with = rect(&mut rt, "with:probe").x - rect(&mut rt, "with").x;
    let without = rect(&mut rt, "without:probe").x - rect(&mut rt, "without").x;
    assert!(with - without >= 16.0, "{with} {without}");
    assert_eq!(node(&mut rt, "with")["role"], "alert");
}

#[test]
fn an_idle_loader_asks_for_no_frame_and_a_loading_one_steps() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "loader")["role"], "image");
    assert_eq!(frames(&mut rt, 1.0), 0, "idle is still");
    rt.update(|s, _| s.loading = true);
    rt.advance(0.0);
    let n = node(&mut rt, "loader");
    assert_eq!(n["role"], "progress-indicator");
    assert!(has(&n, "busy"));
    let ran = frames(&mut rt, 1.0);
    assert!((9..=11).contains(&ran), "ten steps a second: {ran}");
    assert_eq!(rect(&mut rt, "loader").w, 32.0);
    rt.set_reduced_motion(true);
    rt.advance(0.0);
    assert_eq!(frames(&mut rt, 1.0), 0, "reduced motion is still");
    assert!(!rt.is_animating(), "and asks for no frame");
    assert!(has(&node(&mut rt, "loader"), "busy"));
}

#[test]
fn a_loader_breathes_the_apps_own_mark() {
    let mut rt = runtime();
    rt.update(|s, _| {
        s.loading = true;
        s.custom = true;
    });
    rt.advance(0.0);
    // The mark alone is drawn, in a holder that breathes (a little smaller as it breathes
    // out): no outline of the tiles.
    let mark = rect(&mut rt, "mark").w;
    assert!((22.0..=24.0).contains(&mark), "{mark}");
    assert!(rt.rect_of("loader:breath").is_some());
    assert!(!rt.tree().to_string().contains("loader:line0"));
    // The breath is the renderer's: it moves without the view being built again.
    assert!(rt.is_animating());
    assert_eq!(frames(&mut rt, 1.0), 0, "the view is not built again");
}

#[test]
fn a_spinner_under_reduced_motion_asks_for_no_frame_in_any_style() {
    use weft_kit::{Spinner, SpinnerVariant};
    fn spinners(_: &(), cx: &Cx) -> El<()> {
        use SpinnerVariant::*;
        col().children(
            [
                Ring,
                Dots,
                Arc,
                Bars,
                Grid,
                Orbit,
                Thinking,
                Shimmer,
                Gyro,
                Globe,
                Cube,
                Coin,
                Layers,
                Planet,
                PixelTwinkle,
                PixelScan,
                PixelChase,
                PixelRise,
                PixelRipple,
                Swarm,
                Vortex,
            ]
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                Spinner::new(format!("s{i}"), "Loading")
                    .variant(v)
                    .size(24.0)
                    .build(cx)
            }),
        )
    }
    let mut rt = Runtime::new((), spinners, (300.0, 600.0), 1.0, false);
    rt.advance(0.0);
    rt.advance(0.5);
    assert!(rt.is_animating(), "a spinner turns");
    rt.set_reduced_motion(true);
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
    }
    assert!(
        !rt.is_animating(),
        "held still, nothing moves and no frame is asked for"
    );
}

#[test]
fn a_mascot_panel_names_itself_and_lays_the_mascot_beside_or_over_the_words() {
    let mut rt = runtime();
    assert_eq!(node(&mut rt, "mascot")["name"], "Done");
    let (face, msg) = (
        rect(&mut rt, "mascot:face"),
        rect(&mut rt, "mascot:message"),
    );
    assert!(face.x + face.w <= msg.x, "beside: {face:?} {msg:?}");
    assert!(rt.rect_of("mascot:undo").is_some());
    assert!(rt.press_key("mascot:dismiss"));
    assert!(rt.state().closed);
    let (face, msg) = (rect(&mut rt, "tall:face"), rect(&mut rt, "tall:message"));
    assert!(face.y + face.h <= msg.y, "over: {face:?} {msg:?}");
}

#[test]
fn stacked_toasts_lie_on_one_another_until_the_pointer_is_on_them() {
    let mut rt = runtime();
    let ids: Vec<u64> = (1..=3)
        .map(|i| {
            let id = rt.update(|s, _| {
                s.toasts
                    .push(Toast::new(Tone::Success, format!("Saved {i}")).sticky())
            });
            rt.advance(0.0);
            id
        })
        .collect();
    rt.advance(1.0);
    let front = rect(&mut rt, &format!("toasts:{}", ids[2]));
    let back = rect(&mut rt, &format!("toasts:{}", ids[0]));
    assert!(
        (front.y - back.y).abs() <= 20.0,
        "the oldest is behind the newest: {front:?} {back:?}"
    );
    rt.pointer_move(front.x + 20.0, front.y + front.h / 2.0);
    rt.advance(1.0);
    let front = rect(&mut rt, &format!("toasts:{}", ids[2]));
    let back = rect(&mut rt, &format!("toasts:{}", ids[0]));
    assert!(back.y + back.h <= front.y, "spread: {front:?} {back:?}");
}
