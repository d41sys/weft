//! The captions of a video, and the microphone. The clip is a few generated frames bundled with the
//! gallery; headless runs play it through the stand-in player that follows the runtime's
//! clock, a window through the system's.

use weft::{
    Align, Cx, ImageFit, Role, VideoPhase, VideoState, col, el, format_time, row, text, video,
};

use super::parts::{Kind, View, button, caption, samples, section, well};
use crate::App;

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

/// The clip and its captions: the player with every control is the kit's, on Media players.
fn clip(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let st = cx.video(&s.engine.clip);
    let playing = st.phase == VideoPhase::Playing;

    let mut words = format!("{} {}", phase_word(&st), format_time(st.position));
    if let Some(d) = st.duration {
        words.push_str(&format!(" / {}", format_time(d)));
    }
    if let Some(why) = &st.error {
        words.push_str(&format!(": {why}"));
    }

    let choice = |key: String, label: &str, track: Option<usize>| {
        button(
            cx,
            &key,
            label,
            if st.caption == track {
                Kind::Primary
            } else {
                Kind::Secondary
            },
            false,
            move |s, a| a.video_caption(&s.engine.clip, track),
        )
    };
    let tracks = samples(cx)
        .gap(t.spacing.s2)
        .child(choice("clip-caption-off".into(), "Captions off", None))
        .children(
            st.captions
                .iter()
                .enumerate()
                .map(|(i, track)| choice(format!("clip-caption-{i}"), &track.label, Some(i))),
        );

    let controls = col()
        .gap(t.spacing.s3)
        .child(state_line(cx, "clip-state", words))
        .child(row().child(button(
            cx,
            "clip-play",
            if playing { "Pause" } else { "Play" },
            Kind::Primary,
            st.phase == VideoPhase::Failed,
            |s, a| a.video_toggle(&s.engine.clip),
        )))
        .child(tracks)
        .child(caption(
            t,
            "One track is in the clip, the other is the app's own WebVTT text. A hidden window \
             pauses the clip, and so does less motion for one that plays by itself.",
        ));

    let picture = video::<App>(&s.engine.clip)
        .key("clip-video")
        .fit(ImageFit::Contain)
        .radius(t.radii.medium)
        .label("A short clip of generated frames")
        .captions(cx);
    section(
        t,
        "Captions",
        if crate::narrow(cx) {
            col()
                .gap(t.spacing.s3)
                .child(well(t).child(picture.w_full().aspect(16.0 / 9.0)))
                .child(controls)
        } else {
            row()
                .gap(t.spacing.s5)
                .child(well(t).child(picture.size(320.0, 180.0)))
                .child(controls.w(0.0).grow(1.0))
        },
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

fn microphone(s: &App, cx: &Cx) -> View {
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
                        cx,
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
            .child(state_line(cx, "mic-note", s.engine.mic_note.clone())),
    )
}

pub fn media(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    col()
        .gap(t.spacing.s4)
        .child(clip(s, cx))
        .child(microphone(s, cx))
}

/// A caption track the app brings with it, next to the English one inside the clip.
pub const VIETNAMESE_CAPTIONS: &str = "WEBVTT

00:00:00.000 --> 00:00:00.700
Vài khung hình được tạo ra

00:00:00.700 --> 00:00:01.500
và một âm thanh nhẹ
";
