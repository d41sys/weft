//! WCAG 2.1.2 / 2.4.7 & WAI-ARIA parity tests for `ShortcutRecorder`, `Media` (`MediaControls` +
//! `LevelMeter`), and `RadioCards`.

#![forbid(unsafe_code)]

mod common;

use common::{focused, key, node, rect};
use weft::media::fake::Clip;
use weft::{Cx, El, ImageFit, Mods, Runtime, Video, col, video};
use weft_gfx::Cmd;
use weft_kit::{
    Button, LevelMeter, MediaControls, MediaLabels, MediaModel, RadioCard, RadioCards,
    ShortcutChord, ShortcutRecorder, ShortcutRecorderModel,
};

struct Ui {
    shortcut: ShortcutRecorderModel,
    clip: Video,
    media: MediaModel,
    level: f32,
    plan: Option<usize>,
}

fn media_labels() -> MediaLabels {
    MediaLabels {
        play: "Play".into(),
        pause: "Pause".into(),
        seek: "Position".into(),
        mute: "Mute".into(),
        unmute: "Unmute".into(),
        volume: "Volume".into(),
        full_window: "Fill the window".into(),
        exit_full_window: "Leave full window".into(),
        video: "Preview clip".into(),
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let state = cx.video(&s.clip);
    let stage = video::<Ui>(&s.clip)
        .size(160.0, 90.0)
        .fit(ImageFit::Contain);
    col()
        .key("root")
        .w(520.0)
        .pad(12.0)
        .gap(12.0)
        .child(
            ShortcutRecorder::new("rec", "Quick open", &s.shortcut, |st: &mut Ui| {
                &mut st.shortcut
            })
            .build(cx),
        )
        .child(Button::new("other", "Other").build(cx))
        .child(
            MediaControls::new(
                "m",
                &s.clip,
                &state,
                media_labels(),
                &s.media,
                |st: &mut Ui| &mut st.media,
            )
            .player(stage, cx),
        )
        .child(
            LevelMeter::new("lv", "Input level")
                .level(s.level)
                .build(cx),
        )
        .child(
            RadioCards::new(
                "rc",
                "Plan",
                [
                    RadioCard::new("Starter").description("Best for personal projects"),
                    RadioCard::new("Pro"),
                    RadioCard::new("Team").description("Shared workspaces and billing"),
                ],
            )
            .selected(s.plan)
            .on_select(|st: &mut Ui, _, i| st.plan = Some(i))
            .build(cx),
        )
}

fn app() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            shortcut: ShortcutRecorderModel::new(Some(ShortcutChord::new(
                Mods {
                    cmd: true,
                    ..Mods::default()
                },
                "k",
            ))),
            clip: Video::from_bytes(vec![0; 4], "mp4"),
            media: MediaModel::new(),
            level: 0.65,
            plan: Some(0),
        },
        view,
        (560.0, 640.0),
        1.0,
        false,
    );
    rt.fake_media().unwrap().set_clip(Clip {
        duration: 60.0,
        ..Clip::default()
    });
    rt.frame();
    rt
}

#[test]
fn shortcut_recorder_clear_button_emits_focus_ring_when_tab_focused() {
    let mut rt = app();
    // First Tab lands on the main recorder pill, second Tab lands on the clear button.
    assert!(key(&mut rt, "Tab"));
    assert_eq!(focused(&rt), "rec");
    assert!(key(&mut rt, "Tab"));
    assert_eq!(focused(&rt), "rec:clear");

    let clear_rect = rect(&mut rt, "rec:clear");
    let expected_ring = rt.theme().colors.focus_ring;
    let dl = rt.frame();

    let has_clear_focus_ring = dl.cmds.iter().any(|cmd| match cmd {
        Cmd::Border {
            rect: r, colors, ..
        } => {
            let color_matches = (colors.top.r - expected_ring.r).abs() < 1e-3
                && (colors.top.g - expected_ring.g).abs() < 1e-3
                && (colors.top.b - expected_ring.b).abs() < 1e-3
                && (colors.top.a - expected_ring.a).abs() < 1e-3;
            let surrounds_clear = r.x <= clear_rect.x
                && r.y <= clear_rect.y
                && (r.x + r.w) >= (clear_rect.x + clear_rect.w)
                && (r.y + r.h) >= (clear_rect.y + clear_rect.h)
                && r.w < clear_rect.w + 20.0
                && r.h < clear_rect.h + 20.0;
            color_matches && surrounds_clear
        }
        _ => false,
    });

    assert!(
        has_clear_focus_ring,
        "focused rec:clear button must emit a Cmd::Border with theme focus_ring ({expected_ring:?}) around {clear_rect:?}"
    );
}

#[test]
fn shortcut_recorder_disarms_recording_when_focus_leaves() {
    let mut rt = app();
    assert!(rt.focus("rec"));
    rt.frame();

    // Pressing the recorder pill arms key capture.
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert!(
        rt.update(|s, _| s.shortcut.is_recording()),
        "recorder should be armed after activation"
    );

    // Moving focus to another control must disarm recording (WCAG 2.1.2 No Keyboard Trap).
    assert!(rt.focus("other"));
    rt.frame();
    assert!(
        !rt.update(|s, _| s.shortcut.is_recording()),
        "losing focus while recording must disarm recording mode"
    );
}

#[test]
fn shortcut_recorder_exposes_value_text_across_states() {
    let mut rt = app();

    // Bound chord state.
    let bound = node(&mut rt, "rec");
    assert_eq!(bound["role"], "button");
    assert_eq!(bound["name"], "Quick open");
    assert_eq!(bound["value"], "⌘ K");

    // Recording state.
    assert!(rt.focus("rec"));
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    let recording = node(&mut rt, "rec");
    assert_eq!(recording["value"], "Recording...");

    // Unset / cleared state falls back to placeholder.
    rt.update(|s, _| s.shortcut.clear());
    rt.frame();
    let empty = node(&mut rt, "rec");
    assert_eq!(empty["value"], "Record shortcut");
}

#[test]
fn media_toolbar_has_accessible_label() {
    let mut rt = app();

    let bar = node(&mut rt, "m:bar");
    assert_eq!(bar["role"], "toolbar");
    assert_eq!(bar["name"], "Playback controls");
}

#[test]
fn level_meter_exposes_percentage_value_text() {
    let mut rt = app();

    let meter = node(&mut rt, "lv");
    assert_eq!(meter["role"], "progress-indicator");
    assert_eq!(meter["name"], "Input level");
    assert_eq!(meter["value"], "65%");

    rt.update(|s, _| s.level = 0.0);
    rt.frame();
    assert_eq!(node(&mut rt, "lv")["value"], "0%");

    rt.update(|s, _| s.level = 1.0);
    rt.frame();
    assert_eq!(node(&mut rt, "lv")["value"], "100%");
}

#[test]
fn radio_cards_expose_descriptions_on_radio_nodes() {
    let mut rt = app();

    let starter = node(&mut rt, "rc:0");
    assert_eq!(starter["role"], "radio-button");
    assert_eq!(starter["name"], "Starter");
    assert_eq!(starter["description"], "Best for personal projects");

    let pro = node(&mut rt, "rc:1");
    assert_eq!(pro["role"], "radio-button");
    assert_eq!(pro["name"], "Pro");
    assert!(
        pro.get("description").is_none() || pro["description"].is_null(),
        "card without description should not emit one: {pro}"
    );

    let team = node(&mut rt, "rc:2");
    assert_eq!(team["role"], "radio-button");
    assert_eq!(team["name"], "Team");
    assert_eq!(team["description"], "Shared workspaces and billing");
}
