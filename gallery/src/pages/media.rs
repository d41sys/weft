//! Video, sounds and the microphone. The clip is a few generated frames bundled with the
//! gallery; headless runs play it through the stand-in player that follows the runtime's
//! clock, a window through the system's.

use weft::{
    Align, Cx, ImageFit, Role, SoundPhase, VideoPhase, VideoState, col, el, format_time, row, text,
    video,
};

use crate::Gallery;
use crate::kit::{Kind, View, button, caption, section, switch, well};

/// A line of what a thing is doing, which a script reads.
fn state_line(cx: &Cx, key: &str, line: String) -> View {
    let t = cx.theme();
    text(line)
        .key(key)
        .font_size(t.text.sm.size)
        .weight(t.text.weight.medium)
        .color(t.colors.text_strong)
}

fn phase_word(state: &VideoState) -> &'static str {
    match state.phase {
        VideoPhase::Loading => "Loading",
        VideoPhase::Paused => "Paused",
        VideoPhase::Playing => "Playing",
        VideoPhase::Ended => "Ended",
        VideoPhase::Failed => "Unavailable",
    }
}

fn clip(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let st = cx.video(&s.clip);
    let playing = st.phase == VideoPhase::Playing;
    let failed = st.phase == VideoPhase::Failed;
    let looping = st.looping;

    let screen = |key: &str, fit: ImageFit, w: f32, h: f32| {
        video::<Gallery>(&s.clip)
            .key(key)
            .size(w, h)
            .fit(fit)
            .radius(t.radii.medium)
            .label("A short clip of generated frames")
    };
    let stage = col()
        .gap(t.spacing.s2)
        .child(screen("clip-video", ImageFit::Contain, 320.0, 180.0).captions(cx))
        .child(
            row()
                .gap(t.spacing.s3)
                .child(
                    col()
                        .gap(t.spacing.s1)
                        .child(screen("clip-contain", ImageFit::Contain, 152.0, 152.0))
                        .child(caption(t, "Contain")),
                )
                .child(
                    col()
                        .gap(t.spacing.s1)
                        .child(screen("clip-cover", ImageFit::Cover, 152.0, 152.0))
                        .child(caption(t, "Cover")),
                ),
        );

    let mut words = format!("{} {}", phase_word(&st), format_time(st.position));
    if let Some(d) = st.duration {
        words.push_str(&format!(" / {}", format_time(d)));
    }
    if let (true, Some(why)) = (failed, &st.error) {
        words.push_str(&format!(": {why}"));
    }

    let mut captions = row().gap(t.spacing.s2).child(button(
        t,
        "clip-caption-off",
        "Captions off",
        if st.caption.is_none() {
            Kind::Primary
        } else {
            Kind::Secondary
        },
        false,
        |s, a| a.video_caption(&s.clip, None),
    ));
    for (i, track) in st.captions.iter().enumerate() {
        captions = captions.child(button(
            t,
            &format!("clip-caption-{i}"),
            &track.label,
            if st.caption == Some(i) {
                Kind::Primary
            } else {
                Kind::Secondary
            },
            false,
            move |s, a| a.video_caption(&s.clip, Some(i)),
        ));
    }

    let controls = col()
        .gap(t.spacing.s3)
        .child(state_line(cx, "clip-state", words))
        .child(
            row()
                .gap(t.spacing.s2)
                .child(button(
                    t,
                    "clip-play",
                    if playing { "Pause" } else { "Play" },
                    Kind::Primary,
                    failed,
                    |s, a| a.video_toggle(&s.clip),
                ))
                .child(button(
                    t,
                    "clip-restart",
                    "Restart",
                    Kind::Secondary,
                    failed,
                    |s, a| {
                        a.video_seek(&s.clip, 0.0);
                        a.video_play(&s.clip);
                    },
                ))
                .child(button(
                    t,
                    "clip-back",
                    "Back 1 s",
                    Kind::Secondary,
                    failed,
                    |s, a| a.video_seek_by(&s.clip, -1.0),
                )),
        )
        .child(
            row()
                .gap(t.spacing.s3)
                .align(Align::Center)
                .child(switch(t, "clip-loop", "Loop", looping, move |s, a| {
                    a.video_set_loop(&s.clip, !looping);
                }))
                .child(caption(t, "Loop"))
                .child(switch(t, "clip-mute", "Mute", st.muted, |s, a| {
                    a.video_toggle_muted(&s.clip)
                }))
                .child(caption(t, "Mute")),
        )
        .child(captions)
        .child(caption(
            t,
            "Frames reach the screen as textures of their own; a hidden window pauses the clip, and so does less motion for one that plays by itself.",
        ));

    section(
        t,
        "Video",
        row()
            .gap(t.spacing.s5)
            .child(well(t).child(stage))
            .child(controls.w(0.0).grow(1.0)),
    )
}

fn sound(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let st = cx.sound(&s.tone);
    let line = match st.phase {
        SoundPhase::Idle => "Silent".to_string(),
        SoundPhase::Playing => "Sounding".to_string(),
        SoundPhase::Failed => format!("Unavailable: {}", st.error.clone().unwrap_or_default()),
    };
    section(
        t,
        "Sounds",
        col()
            .gap(t.spacing.s3)
            .child(caption(
                t,
                "A short tone, opened ahead of time so that playing it has no wait: what an interface plays for a tap.",
            ))
            .child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(button(
                        t,
                        "tone-play",
                        "Tap",
                        Kind::Primary,
                        st.phase == SoundPhase::Failed,
                        |s, a| a.sound_play(&s.tone),
                    ))
                    .child(button(t, "tone-stop", "Stop", Kind::Secondary, false, |s, a| {
                        a.sound_stop(&s.tone)
                    }))
                    .child(state_line(cx, "tone-state", line)),
            ),
    )
}

fn meter(cx: &Cx, level: f32) -> View {
    let t = cx.theme();
    let level = level.clamp(0.0, 1.0);
    row()
        .key("mic-meter")
        .role(Role::ProgressBar)
        .label("Level")
        .range(f64::from(level) * 100.0, 0.0, 100.0, 1.0)
        .w(240.0)
        .h(8.0)
        .radius(t.radii.pill)
        .fill(t.colors.line)
        .clip()
        .child(
            el().key("mic-level")
                .grow(level)
                .radius(t.radii.pill)
                .fill(if level >= 0.9 {
                    t.colors.warning
                } else {
                    t.colors.success
                }),
        )
        .child(el().grow(1.0 - level))
}

fn microphone(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    let rec = cx.recorder();
    let permission = format!("{:?}", rec.permission).to_lowercase();
    let active = rec.active;
    let line = if rec.active {
        format!("Recording {}", format_time(rec.elapsed))
    } else {
        format!("Not recording (microphone: {permission})")
    };
    section(
        t,
        "Microphone",
        col()
            .gap(t.spacing.s3)
            .child(caption(
                t,
                "The first recording asks for leave; a no is told and nothing is recorded.",
            ))
            .child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(button(
                        t,
                        "mic-record",
                        if active { "Stop" } else { "Record" },
                        if active {
                            Kind::Secondary
                        } else {
                            Kind::Primary
                        },
                        false,
                        move |_, a| {
                            if active {
                                a.record_stop();
                            } else {
                                a.record_start();
                            }
                        },
                    ))
                    .child(state_line(cx, "mic-state", line)),
            )
            .child(meter(cx, rec.level))
            .child(state_line(cx, "mic-note", s.mic_note.clone())),
    )
}

pub fn media(s: &Gallery, cx: &Cx) -> View {
    let t = cx.theme();
    col()
        .gap(t.spacing.s4)
        .child(clip(s, cx))
        .child(sound(s, cx))
        .child(microphone(s, cx))
}

/// A caption track the app brings with it, next to the English one inside the clip.
pub const VIETNAMESE_CAPTIONS: &str = "WEBVTT

00:00:00.000 --> 00:00:00.700
Vài khung hình được tạo ra

00:00:00.700 --> 00:00:01.500
và một âm thanh nhẹ
";
