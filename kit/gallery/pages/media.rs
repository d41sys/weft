//! Media: the controls of a video, with the keys of a player, and the level meter of a recording.

use weft::{Align, Builtin, Color, Cx, El, ImageFit, col, icon, row, text, video};
use weft_kit::{LevelMeter, MediaControls, MediaLabels, MediaModel};

use super::{button, readout, specimen};
use crate::Kit;

pub fn labels() -> MediaLabels {
    MediaLabels {
        play: "Play".into(),
        pause: "Pause".into(),
        seek: "Position".into(),
        mute: "Mute".into(),
        unmute: "Unmute".into(),
        volume: "Volume".into(),
        full_window: "Fill the window".into(),
        exit_full_window: "Leave full window".into(),
        video: "Sample clip".into(),
    }
}

/// The player: the stage and its controls, as large as it is told.
pub fn player(s: &Kit, cx: &Cx, stage: El<Kit>) -> El<Kit> {
    let state = cx.video(&s.clip);
    MediaControls::new(
        "player",
        &s.clip,
        &state,
        labels(),
        &s.media,
        |s: &mut Kit| -> &mut MediaModel { &mut s.media },
    )
    .on_event(|s: &mut Kit, _, ev| s.media_note = format!("{ev:?}"))
    .player(stage, cx)
}

/// The window with only the player in it, black around it: what the full-window button asks for.
pub fn full_window(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let stage = video::<Kit>(&s.clip)
        .key("clip")
        .fit(ImageFit::Contain)
        .grow(1.0)
        .h(0.0);
    col()
        .key("full-window")
        .fill(Color::BLACK)
        .pad(t.spacing.s3)
        .gap(t.spacing.s3)
        .child(player(s, cx, stage).grow(1.0))
}

pub fn media(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let rec = cx.recorder();
    let stage = video::<Kit>(&s.clip)
        .key("clip")
        .size(480.0, 270.0)
        .fit(ImageFit::Contain)
        .radius(t.radii.medium);

    let player_card = specimen(
        t,
        "Player",
        col()
            .gap(t.spacing.s3)
            .child(player(s, cx, stage))
            .child(readout(t, "media-note", s.media_note.clone()))
            .child(text(
                "Space or K plays, the arrows seek and set the volume, M mutes, F fills the window.",
            )
            .font_size(t.text.sm.size)
            .color(t.colors.text_muted)),
    )
    .w(520.0);

    let active = rec.active;
    let mic = specimen(
        t,
        "Microphone",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        icon(Builtin::Microphone)
                            .size(18.0)
                            .color(t.colors.text_strong)
                            .el(),
                    )
                    .child(
                        button(
                            cx,
                            "record",
                            if active { "Stop" } else { "Record" },
                            move |_| {},
                        )
                        .on_press_with(move |_, a| {
                            if active {
                                a.record_stop();
                            } else {
                                a.record_start();
                            }
                        }),
                    ),
            )
            .child(
                LevelMeter::new("level", "Input level")
                    .level(rec.level)
                    .build(cx),
            )
            .child(readout(t, "mic-note", s.mic_note.clone())),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .child(
            row()
                .gap(t.spacing.s4)
                .child(player_card)
                .child(col().w(0.0).grow(1.0).child(mic)),
        )
        .child(weft::el().h(16.0).shrink(0.0))
}
