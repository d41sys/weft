//! Regression tests for Issue #306:
//! - WCAG 1.4.4 200% `text_scale` vertical expansion without clipping on `Button` (while keeping
//!   exact 1.0x resting heights and square `IconButton`s).
//! - Non-finite (`INFINITY`, `-INFINITY`, `NAN`) dimension guards on `Avatar::size`,
//!   `ImageZoom::height`, and `DescriptionList::label_width`.
//! - 0 Hz idle settle across all four widgets.

#![forbid(unsafe_code)]

use weft::{Builtin, Cx, El, Picture, Rect, Runtime, SystemSettings, col, row};
use weft_gfx::Cmd;
use weft_kit::{
    Avatar, Badge, Button, ButtonSize, ButtonVariant, DescriptionList, DescriptionRow, IconButton,
    ImageZoom, Tone, ZoomPanModel,
};

fn assert_finite_positive(rect: Rect, name: &str) {
    assert!(
        rect.x.is_finite()
            && rect.y.is_finite()
            && rect.w.is_finite()
            && rect.h.is_finite()
            && rect.w > 0.0
            && rect.h > 0.0,
        "{name}: expected strictly finite positive bounds, got {rect:?}"
    );
}

fn assert_all_cmds_finite(cmds: &[Cmd]) {
    for cmd in cmds {
        match cmd {
            Cmd::Rect { rect, .. }
            | Cmd::Border { rect, .. }
            | Cmd::Shadow { rect, .. }
            | Cmd::Image { rect, .. } => {
                assert!(
                    rect.x.is_finite()
                        && rect.y.is_finite()
                        && rect.w.is_finite()
                        && rect.h.is_finite(),
                    "non-finite command rect: {rect:?}"
                );
            }
            Cmd::Text { origin, layout, .. } => {
                assert!(
                    origin.x.is_finite()
                        && origin.y.is_finite()
                        && layout.size.w.is_finite()
                        && layout.size.h.is_finite(),
                    "non-finite text command: origin={origin:?}, size={:?}",
                    layout.size
                );
            }
            _ => {}
        }
    }
}

#[test]
fn button_scales_vertically_at_200_percent_text_scale_without_clipping() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col()
            .size(640.0, 480.0)
            .pad(16.0)
            .gap(12.0)
            .child(
                row()
                    .gap(12.0)
                    .child(
                        Button::new("btn-sm", "Small Action")
                            .size(ButtonSize::Small)
                            .build(cx),
                    )
                    .child(
                        Button::new("btn-md", "Medium Action")
                            .size(ButtonSize::Medium)
                            .build(cx),
                    )
                    .child(
                        Button::new("btn-lg", "Large Action")
                            .size(ButtonSize::Large)
                            .build(cx),
                    ),
            )
            .child(
                row()
                    .gap(12.0)
                    .child(
                        IconButton::new("ico-sm", "Small icon", Builtin::Settings)
                            .size(ButtonSize::Small)
                            .build(cx),
                    )
                    .child(
                        IconButton::new("ico-md", "Medium icon", Builtin::Settings)
                            .size(ButtonSize::Medium)
                            .build(cx),
                    )
                    .child(
                        IconButton::new("ico-lg", "Large icon", Builtin::Settings)
                            .size(ButtonSize::Large)
                            .build(cx),
                    ),
            )
    }

    let mut rt = Runtime::new((), view, (640.0, 480.0), 1.0, false);
    let scene_1x = rt.frame();
    assert_all_cmds_finite(&scene_1x.cmds);

    // At 1.0x text scale, resting heights and square icon buttons remain exact.
    for (k, expected_h) in [("btn-sm", 32.0), ("btn-md", 36.0), ("btn-lg", 40.0)] {
        let r = rt.rect_of(k).expect(k);
        assert_eq!(r.h, expected_h, "{k} resting height at 1.0x");
    }
    for (k, side) in [("ico-sm", 32.0), ("ico-md", 36.0), ("ico-lg", 40.0)] {
        let r = rt.rect_of(k).expect(k);
        assert_eq!((r.w, r.h), (side, side), "{k} square geometry at 1.0x");
    }

    // Apply WCAG 1.4.4 200% text_scale via SystemSettings (invokes Theme::with_text_scale(2.0))
    // and settle the quick() layout transition.
    rt.set_system(SystemSettings {
        text_scale: 2.0,
        ..SystemSettings::default()
    });
    rt.frame();
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    let scene_2x = rt.frame();
    assert_all_cmds_finite(&scene_2x.cmds);

    let text_boxes: Vec<(f32, f32, f32, f32)> = scene_2x
        .cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Cmd::Text { origin, layout, .. } => {
                Some((origin.x, origin.y, layout.size.w, layout.size.h))
            }
            _ => None,
        })
        .collect();
    assert!(
        !rt.is_animating() && !rt.is_moving(),
        "button text-scale transition must settle to 0 Hz idle"
    );
    assert_eq!(
        text_boxes.len(),
        3,
        "expected exactly 3 button label text commands"
    );

    for (k, min_h) in [("btn-sm", 32.0), ("btn-md", 36.0), ("btn-lg", 40.0)] {
        let btn = rt.rect_of(k).expect(k);
        assert_finite_positive(btn, k);
        assert!(
            btn.h >= min_h,
            "{k} height ({}) must stay at least min height ({min_h})",
            btn.h
        );

        // Locate the text command whose horizontal center lies inside this button.
        let matching: Vec<_> = text_boxes
            .iter()
            .copied()
            .filter(|(tx, _, tw, _)| {
                let cx = tx + tw * 0.5;
                cx >= btn.x && cx <= btn.x + btn.w
            })
            .collect();
        assert_eq!(matching.len(), 1, "expected one label inside {k}");
        let (_tx, ty, _tw, th) = matching[0];
        assert!(th > 0.0 && th.is_finite());
        assert!(
            btn.h >= th,
            "{k} height ({}) must be >= scaled label height ({th}) at text_scale(2.0)",
            btn.h
        );
        assert!(
            ty >= btn.y - 0.5 && ty + th <= btn.y + btn.h + 0.5,
            "{k} label [{ty}..{}] vertically clipped outside button [{}..{}]",
            ty + th,
            btn.y,
            btn.y + btn.h
        );
    }

    // All three button sizes strictly expand past their 1.0x resting heights at 200% scale
    // without stretching smaller siblings in a shared row.
    let sm_h = rt.rect_of("btn-sm").unwrap().h;
    let md_h = rt.rect_of("btn-md").unwrap().h;
    let lg_h = rt.rect_of("btn-lg").unwrap().h;
    assert!(
        sm_h > 32.0,
        "Small button should expand vertically at 200% text_scale (got {sm_h})"
    );
    assert!(
        md_h > 36.0,
        "Medium button should expand vertically at 200% text_scale (got {md_h})"
    );
    assert!(
        lg_h > 40.0,
        "Large button should expand vertically at 200% text_scale (got {lg_h})"
    );
    assert!(
        sm_h < md_h && md_h < lg_h,
        "size hierarchy should hold at 200% text_scale (Small={sm_h}, Medium={md_h}, Large={lg_h})"
    );

    // IconButton remains cleanly square at 200% scale as well.
    for (k, side) in [("ico-sm", 32.0), ("ico-md", 36.0), ("ico-lg", 40.0)] {
        let r = rt.rect_of(k).expect(k);
        assert_eq!((r.w, r.h), (side, side), "{k} square geometry at 2.0x");
    }
}

#[test]
fn avatar_ignores_non_finite_sizes_and_clamps_finite_values() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        row()
            .size(640.0, 240.0)
            .pad(12.0)
            .gap(12.0)
            .child(
                Avatar::new("Inf User", "IU")
                    .key("av-inf")
                    .size(f32::INFINITY)
                    .status(Tone::Success, "Online")
                    .build(cx),
            )
            .child(
                Avatar::new("NegInf User", "NI")
                    .key("av-neginf")
                    .size(f32::NEG_INFINITY)
                    .build(cx),
            )
            .child(
                Avatar::new("NaN User", "NU")
                    .key("av-nan")
                    .size(f32::NAN)
                    .status(Tone::Warning, "Away")
                    .build(cx),
            )
            .child(
                Avatar::new("Tiny User", "TU")
                    .key("av-tiny")
                    .size(4.0)
                    .build(cx),
            )
            .child(
                Avatar::new("Chained User", "CU")
                    .key("av-chain")
                    .size(48.0)
                    .size(f32::NAN)
                    .size(f32::INFINITY)
                    .build(cx),
            )
    }

    let mut rt = Runtime::new((), view, (640.0, 240.0), 1.0, false);
    let scene = rt.frame();
    assert_all_cmds_finite(&scene.cmds);

    for (k, expected) in [
        ("av-inf", 32.0),
        ("av-neginf", 32.0),
        ("av-nan", 32.0),
        ("av-tiny", 12.0),
        ("av-chain", 48.0),
    ] {
        let r = rt.rect_of(k).expect(k);
        assert_finite_positive(r, k);
        assert_eq!((r.w, r.h), (expected, expected), "{k}");
    }
}

#[test]
fn image_zoom_ignores_non_finite_heights_and_clamps_finite_values() {
    struct State {
        picture: Picture,
        inf_model: ZoomPanModel,
        neginf_model: ZoomPanModel,
        nan_model: ZoomPanModel,
        tiny_model: ZoomPanModel,
        chain_model: ZoomPanModel,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        col()
            .size(640.0, 1600.0)
            .pad(12.0)
            .gap(12.0)
            .child(
                ImageZoom::new(
                    "iz-inf",
                    s.picture.clone(),
                    &s.inf_model,
                    |st: &mut State| &mut st.inf_model,
                )
                .title("Inf height")
                .height(f32::INFINITY)
                .build(cx),
            )
            .child(
                ImageZoom::new(
                    "iz-neginf",
                    s.picture.clone(),
                    &s.neginf_model,
                    |st: &mut State| &mut st.neginf_model,
                )
                .height(f32::NEG_INFINITY)
                .build(cx),
            )
            .child(
                ImageZoom::new(
                    "iz-nan",
                    s.picture.clone(),
                    &s.nan_model,
                    |st: &mut State| &mut st.nan_model,
                )
                .height(f32::NAN)
                .build(cx),
            )
            .child(
                ImageZoom::new(
                    "iz-tiny",
                    s.picture.clone(),
                    &s.tiny_model,
                    |st: &mut State| &mut st.tiny_model,
                )
                .height(40.0)
                .build(cx),
            )
            .child(
                ImageZoom::new(
                    "iz-chain",
                    s.picture.clone(),
                    &s.chain_model,
                    |st: &mut State| &mut st.chain_model,
                )
                .height(320.0)
                .height(f32::INFINITY)
                .height(f32::NAN)
                .build(cx),
            )
    }

    let state = State {
        picture: Picture::from_bytes(Vec::<u8>::new()),
        inf_model: ZoomPanModel::new(),
        neginf_model: ZoomPanModel::new(),
        nan_model: ZoomPanModel::new(),
        tiny_model: ZoomPanModel::new(),
        chain_model: ZoomPanModel::new(),
    };
    let mut rt = Runtime::new(state, view, (640.0, 1600.0), 1.0, false);
    let scene = rt.frame();
    assert_all_cmds_finite(&scene.cmds);

    for (k, expected_h) in [
        ("iz-inf:stage", 280.0),
        ("iz-neginf:stage", 280.0),
        ("iz-nan:stage", 280.0),
        ("iz-tiny:stage", 120.0),
        ("iz-chain:stage", 320.0),
    ] {
        let r = rt.rect_of(k).expect(k);
        assert_finite_positive(r, k);
        assert_eq!(r.h, expected_h, "{k}");
    }
    assert_finite_positive(rt.rect_of("iz-inf").expect("iz-inf"), "iz-inf");
}

#[test]
fn description_list_ignores_non_finite_label_widths_and_clamps_finite_values() {
    fn view(_: &(), cx: &Cx) -> El<()> {
        col()
            .size(640.0, 800.0)
            .pad(12.0)
            .gap(12.0)
            .child(
                DescriptionList::new([
                    DescriptionRow::new("Region", "us-east-1").mono(true),
                    DescriptionRow::new("Health", "Healthy").badge(Tone::Success),
                ])
                .key("dl-inf")
                .label_width(f32::INFINITY)
                .build(cx),
            )
            .child(
                DescriptionList::new([DescriptionRow::new("Commit", "abc1234").mono(true)])
                    .key("dl-neginf")
                    .label_width(f32::NEG_INFINITY)
                    .build(cx),
            )
            .child(
                DescriptionList::new([DescriptionRow::new("Owner", "Platform")])
                    .key("dl-nan")
                    .label_width(f32::NAN)
                    .build(cx),
            )
            .child(
                DescriptionList::new([DescriptionRow::new("ID", "42")])
                    .key("dl-tiny")
                    .label_width(10.0)
                    .build(cx),
            )
            .child(
                DescriptionList::new([DescriptionRow::new("Service", "Weft Kit")])
                    .key("dl-chain")
                    .label_width(180.0)
                    .label_width(f32::NAN)
                    .label_width(f32::INFINITY)
                    .build(cx),
            )
    }

    let mut rt = Runtime::new((), view, (640.0, 800.0), 1.0, false);
    let scene = rt.frame();
    assert_all_cmds_finite(&scene.cmds);

    for k in ["dl-inf", "dl-neginf", "dl-nan", "dl-tiny", "dl-chain"] {
        let r = rt.rect_of(k).expect(k);
        assert_finite_positive(r, k);
        assert!(
            r.w <= 640.0,
            "{k} width ({}) must remain bounded within viewport",
            r.w
        );
    }
}

#[test]
fn all_four_widgets_settle_to_zero_hz_idle() {
    struct State {
        picture: Picture,
        zoom: ZoomPanModel,
        clicks: usize,
        closed: bool,
    }

    fn view(s: &State, cx: &Cx) -> El<State> {
        col()
            .size(640.0, 720.0)
            .pad(12.0)
            .gap(12.0)
            .child(
                row()
                    .gap(8.0)
                    .child(
                        Button::new("idle-btn", "Deploy")
                            .variant(ButtonVariant::Primary)
                            .on_press(|st: &mut State, _| st.clicks += 1)
                            .build(cx),
                    )
                    .child(
                        IconButton::new("idle-ico", "Settings", Builtin::Settings)
                            .on_press(|st: &mut State, _| st.clicks += 1)
                            .build(cx),
                    )
                    .child(Badge::new("v1.0").tone(Tone::Accent).build(cx))
                    .child(
                        Avatar::new("Ada Lovelace", "AL")
                            .key("idle-av")
                            .status(Tone::Success, "Online")
                            .build(cx),
                    ),
            )
            .child(
                ImageZoom::new("idle-iz", s.picture.clone(), &s.zoom, |st: &mut State| {
                    &mut st.zoom
                })
                .title("Preview")
                .on_close(|st: &mut State| st.closed = true)
                .build(cx),
            )
            .child(
                DescriptionList::new([
                    DescriptionRow::new("Status", "Active").badge(Tone::Success),
                    DescriptionRow::new("Build", "f33308f").mono(true),
                ])
                .key("idle-dl")
                .build(cx),
            )
    }

    let state = State {
        picture: Picture::from_bytes(Vec::<u8>::new()),
        zoom: ZoomPanModel::new(),
        clicks: 0,
        closed: false,
    };
    let mut rt = Runtime::new(state, view, (640.0, 720.0), 1.0, false);
    let scene = rt.frame();
    assert_all_cmds_finite(&scene.cmds);

    // At rest, zero idle animations or springs should keep waking the event loop (0 Hz idle).
    assert!(
        !rt.is_animating(),
        "idle widgets must not request animation frames"
    );
    assert!(
        !rt.is_moving(),
        "idle widgets must have zero moving springs"
    );

    // After pressing the button and advancing briefly, animations must settle back to 0 Hz idle.
    assert!(rt.press_key("idle-btn"));
    assert_eq!(rt.state().clicks, 1);
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(
        !rt.is_animating() && !rt.is_moving(),
        "widgets must return to 0 Hz idle after interaction settles"
    );
}
