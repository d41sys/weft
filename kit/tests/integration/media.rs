//! The controls of a video and the level meter: keys, what a tool is told, and what a drag of the
//! scrubber does to the video it controls.

use crate::common;

use common::{has, key, node, rect};
use weft::media::fake::Clip;
use weft::{Cx, El, ImageFit, Runtime, Sound, SoundPhase, Video, VideoPhase, col, video};
use weft_kit::{LevelMeter, MediaControls, MediaLabels, MediaModel, UiSound, UiSounds};

struct Ui {
    clip: Video,
    media: MediaModel,
    level: f32,
    events: Vec<String>,
}

fn labels() -> MediaLabels {
    MediaLabels {
        play: "Play".into(),
        pause: "Pause".into(),
        seek: "Position".into(),
        mute: "Mute".into(),
        unmute: "Unmute".into(),
        volume: "Volume".into(),
        full_window: "Fill the window".into(),
        exit_full_window: "Leave full window".into(),
        video: "The clip".into(),
    }
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let state = cx.video(&s.clip);
    let stage = video::<Ui>(&s.clip)
        .size(160.0, 90.0)
        .fit(ImageFit::Contain);
    col()
        .key("root")
        .w(480.0)
        .gap(12.0)
        .child(
            MediaControls::new("m", &s.clip, &state, labels(), &s.media, |s: &mut Ui| {
                &mut s.media
            })
            .on_event(|s, _, ev| s.events.push(format!("{ev:?}")))
            .player(stage, cx),
        )
        .child(LevelMeter::new("lv", "Level").level(s.level).build(cx))
}

fn app() -> Runtime<Ui> {
    let mut rt = Runtime::new(
        Ui {
            clip: Video::from_bytes(vec![0; 4], "mp4"),
            media: MediaModel::new(),
            level: 0.0,
            events: Vec::new(),
        },
        view,
        (480.0, 400.0),
        1.0,
        false,
    );
    rt.fake_media().unwrap().set_clip(Clip {
        duration: 60.0,
        ..Clip::default()
    });
    run(&mut rt, 0.2);
    rt
}

fn run(rt: &mut Runtime<Ui>, seconds: f32) {
    for _ in 0..(seconds * 20.0) as u32 {
        rt.advance(0.05);
    }
}

/// The thumb of the scrubber, and where its track runs: between the two clocks.
fn scrubber(rt: &mut Runtime<Ui>) -> (weft::Rect, f32, f32) {
    let thumb = rect(rt, "m:seek");
    let (time, length) = (rect(rt, "m:time"), rect(rt, "m:length"));
    (thumb, time.x + time.w + 8.0, length.x - 8.0)
}

fn state(rt: &mut Runtime<Ui>) -> weft::VideoState {
    let clip = rt.update(|s, _| s.clip.clone());
    rt.video_state(&clip).expect("the stage opened the video")
}

#[test]
fn space_and_k_play_and_pause_from_the_stage_and_from_a_button() {
    let mut rt = app();
    assert!(rt.focus("m:stage"));
    assert!(key(&mut rt, " "));
    run(&mut rt, 0.2);
    assert_eq!(state(&mut rt).phase, VideoPhase::Playing);
    assert!(key(&mut rt, "k"));
    run(&mut rt, 0.2);
    assert_eq!(state(&mut rt).phase, VideoPhase::Paused);

    // With the focus on the play button a press of Space plays once, not twice.
    assert!(rt.focus("m:play"));
    key(&mut rt, " ");
    run(&mut rt, 0.2);
    assert_eq!(state(&mut rt).phase, VideoPhase::Playing);
    key(&mut rt, " ");
    run(&mut rt, 0.2);
    assert_eq!(state(&mut rt).phase, VideoPhase::Paused);
}

#[test]
fn arrows_seek_and_move_the_volume_and_m_mutes() {
    let mut rt = app();
    assert!(rt.focus("m:stage"));
    key(&mut rt, "ArrowRight");
    run(&mut rt, 0.1);
    assert_eq!(state(&mut rt).position, 5.0);
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowLeft");
    run(&mut rt, 0.1);
    assert_eq!(state(&mut rt).position, 5.0);
    key(&mut rt, "End");
    run(&mut rt, 0.1);
    assert_eq!(state(&mut rt).position, 60.0);
    key(&mut rt, "Home");
    run(&mut rt, 0.1);
    assert_eq!(state(&mut rt).position, 0.0);

    key(&mut rt, "ArrowDown");
    run(&mut rt, 0.1);
    assert!((state(&mut rt).volume - 0.95).abs() < 1e-6);
    key(&mut rt, "m");
    run(&mut rt, 0.1);
    assert!(state(&mut rt).muted);
    // Turning it up from a mute lets the sound out.
    key(&mut rt, "ArrowUp");
    run(&mut rt, 0.1);
    assert!(!state(&mut rt).muted);
    key(&mut rt, "m");
    key(&mut rt, "m");
    run(&mut rt, 0.1);
    assert!(!state(&mut rt).muted);
}

#[test]
fn f_fills_the_window_and_escape_goes_back_and_the_app_hears_it() {
    let mut rt = app();
    assert!(rt.focus("m:stage"));
    assert!(!key(&mut rt, "Escape"), "nothing to leave yet");
    key(&mut rt, "f");
    assert!(rt.update(|s, _| s.media.is_full_window()));
    assert!(key(&mut rt, "Escape"));
    assert!(!rt.update(|s, _| s.media.is_full_window()));
    assert_eq!(
        rt.update(|s, _| s.events.clone()),
        ["FullWindow(true)", "FullWindow(false)"]
    );
    // The button does the same, and says what it will do.
    run(&mut rt, 0.1);
    let n = node(&mut rt, "m:full");
    assert_eq!(n["name"], "Fill the window");
    let r = rect(&mut rt, "m:full");
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    run(&mut rt, 0.1);
    assert_eq!(node(&mut rt, "m:full")["name"], "Leave full window");
}

#[test]
fn a_tool_is_told_what_each_part_is_and_where_the_video_is() {
    let mut rt = app();
    let clip = rt.update(|s, _| s.clip.clone());
    rt.update(move |_, a| a.video_seek(&clip, 5.0));
    run(&mut rt, 0.3);

    let stage = node(&mut rt, "m:stage");
    assert_eq!(stage["role"], "video");
    assert_eq!(stage["name"], "The clip");
    assert_eq!(node(&mut rt, "m:bar")["role"], "toolbar");

    let play = node(&mut rt, "m:play");
    assert_eq!(play["role"], "button");
    assert_eq!(play["name"], "Play");

    let seek = node(&mut rt, "m:seek");
    assert_eq!(seek["role"], "slider");
    assert_eq!(seek["name"], "Position");
    assert_eq!(seek["value"], "0:05 / 1:00");
    assert_eq!(seek["max"].as_f64(), Some(60.0));

    let volume = node(&mut rt, "m:volume");
    assert_eq!(volume["name"], "Volume");
    assert_eq!(volume["value"], "100%");

    // Playing changes the name of the button and what it will do.
    let r = rect(&mut rt, "m:play");
    rt.press_at(r.x + r.w / 2.0, r.y + r.h / 2.0);
    run(&mut rt, 0.2);
    assert_eq!(node(&mut rt, "m:play")["name"], "Pause");

    let mute = rect(&mut rt, "m:mute");
    rt.press_at(mute.x + 5.0, mute.y + 5.0);
    run(&mut rt, 0.2);
    let n = node(&mut rt, "m:mute");
    assert_eq!(n["name"], "Unmute");
    assert_eq!(node(&mut rt, "m:volume")["value"], "0%");
    assert!(!has(&n, "disabled"));
}

#[test]
fn dragging_the_scrubber_holds_a_playing_video_seeks_and_plays_on_when_let_go() {
    let mut rt = app();
    let clip = rt.update(|s, _| s.clip.clone());
    rt.update(move |_, a| a.video_play(&clip));
    run(&mut rt, 0.3);
    assert_eq!(state(&mut rt).phase, VideoPhase::Playing);

    let (thumb, left, right) = scrubber(&mut rt);
    let y = thumb.y + thumb.h / 2.0;
    let x = |f: f32| left + 10.0 + (right - left - 20.0) * f;
    rt.pointer_move(thumb.x + 10.0, y);
    rt.pointer_down(thumb.x + 10.0, y);
    rt.pointer_move(x(0.5), y);
    run(&mut rt, 0.1);
    assert_eq!(
        state(&mut rt).phase,
        VideoPhase::Paused,
        "held while dragged"
    );
    assert!(rt.update(|s, _| s.media.is_scrubbing()));
    let at = state(&mut rt).position;
    assert!(
        (at - 30.0).abs() < 3.0,
        "the press moved to the middle: {at}"
    );

    rt.pointer_move(x(0.25), y);
    run(&mut rt, 0.1);
    let at = state(&mut rt).position;
    assert!((at - 15.0).abs() < 3.0, "dragged to a quarter: {at}");

    rt.pointer_up(x(0.25), y);
    run(&mut rt, 0.2);
    assert_eq!(state(&mut rt).phase, VideoPhase::Playing, "plays on");
    assert!(!rt.update(|s, _| s.media.is_scrubbing()));
}

#[test]
fn dragging_the_scrubber_of_a_paused_video_leaves_it_paused() {
    let mut rt = app();
    let (thumb, left, right) = scrubber(&mut rt);
    let y = thumb.y + thumb.h / 2.0;
    let x = left + 10.0 + (right - left - 20.0) * 0.75;
    rt.pointer_move(thumb.x + 10.0, y);
    rt.pointer_down(thumb.x + 10.0, y);
    rt.pointer_move(x, y);
    rt.pointer_up(x, y);
    run(&mut rt, 0.2);
    let st = state(&mut rt);
    assert_eq!(st.phase, VideoPhase::Paused);
    assert!(st.position > 30.0, "{}", st.position);
}

#[test]
fn the_controls_of_a_video_that_failed_cannot_be_pressed() {
    let mut rt = app();
    rt.fake_media()
        .unwrap()
        .fail_next(weft::media::MediaError::NotFound);
    rt.update(|s, _| s.clip = Video::from_file("gone.mp4"));
    run(&mut rt, 0.3);
    assert_eq!(state(&mut rt).phase, VideoPhase::Failed);
    assert!(has(&node(&mut rt, "m:play"), "disabled"));
    assert!(has(&node(&mut rt, "m:seek"), "disabled"));
    assert!(!rt.focus("m:play"));
}

#[test]
fn the_level_meter_says_how_loud_it_is() {
    let mut rt = app();
    rt.update(|s, _| s.level = 0.5);
    run(&mut rt, 0.1);
    let n = node(&mut rt, "lv");
    assert_eq!(n["role"], "progress-indicator");
    assert_eq!(n["name"], "Level");
    assert_eq!(n["now"].as_f64(), Some(50.0));
    let fill = rect(&mut rt, "lv:fill");
    let whole = rect(&mut rt, "lv");
    assert!(
        (fill.w / whole.w - 0.5).abs() < 0.02,
        "{fill:?} of {whole:?}"
    );

    // Out of range or not a number is held to the ends.
    rt.update(|s, _| s.level = f32::NAN);
    run(&mut rt, 0.1);
    assert_eq!(node(&mut rt, "lv")["now"].as_f64(), Some(0.0));
}

#[test]
fn an_interface_sound_plays_at_the_set_volume_and_not_while_muted() {
    let own = Sound::from_bytes(vec![0; 4], "wav");
    let sounds = UiSounds::new().volume(0.5).with(UiSound::Tap, own.clone());
    assert_eq!(sounds.sound(UiSound::Tap), &own);
    let mut rt = Runtime::new(sounds, |_, _| col(), (100.0, 100.0), 1.0, false);

    rt.update(|s, a| s.play(UiSound::Tap, a));
    let state = rt
        .sound_state(&own)
        .expect("the app's own sound was opened");
    assert_eq!((state.phase, state.volume), (SoundPhase::Playing, 0.5));

    let error = rt.update(|s, a| {
        s.set_muted(true);
        s.play(UiSound::Error, a);
        s.sound(UiSound::Error).clone()
    });
    assert!(rt.sound_state(&error).is_none(), "muted, yet it was opened");
    rt.update(|s, a| {
        s.set_muted(false);
        s.play(UiSound::Error, a);
    });
    assert_eq!(rt.sound_state(&error).unwrap().phase, SoundPhase::Playing);
}
