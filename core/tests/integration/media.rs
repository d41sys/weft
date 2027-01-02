//! Video, sound and the microphone through a runtime with no window: the fake backend runs on the
//! runtime's clock, so frames, positions and permissions are deterministic.

use std::sync::Arc;

use weft_core::media::fake::{Captions, Clip};
use weft_core::media::{MediaError, MicrophonePermission, Recording};
use weft_core::{
    Cx, El, ImageFit, Picture, RecordingEvent, Rect, Runtime, Sound, SoundPhase, Video, VideoPhase,
    col, text, video,
};
use weft_gfx::{Cmd, ImageData};

struct App {
    clip: Video,
    sound: Sound,
    show: bool,
    captions: bool,
    size: Option<(f32, f32)>,
    heard: Vec<String>,
    recording: Option<Recording>,
    poster: Option<Picture>,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let state = cx.video(&s.clip);
    let rec = cx.recorder();
    let mut root =
        col().child(text(format!("{:?} {:.1}", state.phase, state.position)).key("state"));
    root = root.child(
        text(format!(
            "{:?} {:.2} {}",
            cx.sound(&s.sound).phase,
            rec.level,
            rec.active
        ))
        .key("sound"),
    );
    if s.show {
        let mut v = video::<App>(&s.clip)
            .key("video")
            .fit(ImageFit::Contain)
            .label("A clip");
        if let Some((w, h)) = s.size {
            v = v.size(w, h);
        }
        if let Some(poster) = &s.poster {
            v = v.poster(poster);
        }
        if s.captions {
            v = v.captions(cx);
        }
        root = root.child(v);
    }
    root
}

fn app() -> Runtime<App> {
    let mut rt = started(None);
    // The decoder is given its moment to open and deliver a first frame.
    run(&mut rt, 1.5);
    rt
}

fn started(poster: Option<Picture>) -> Runtime<App> {
    let mut rt = Runtime::new(
        App {
            clip: Video::from_bytes(vec![0; 4], "mp4"),
            sound: Sound::from_bytes(vec![0; 4], "wav"),
            show: true,
            captions: false,
            size: None,
            heard: Vec::new(),
            recording: None,
            poster,
        },
        view,
        (400.0, 400.0),
        1.0,
        false,
    );
    rt.on_recording(|s, _, e| {
        s.heard.push(match e {
            RecordingEvent::Permission(p) => format!("permission {p:?}"),
            RecordingEvent::Started => "started".into(),
            RecordingEvent::Finished(r) => {
                s.recording = Some(r.clone());
                "finished".into()
            }
            RecordingEvent::Failed(e) => format!("failed {e:?}"),
        });
    });
    rt.advance(0.0);
    rt
}

fn images(rt: &mut Runtime<App>) -> Vec<(Rect, Arc<ImageData>)> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Image { rect, image, .. } => Some((*rect, Arc::clone(image))),
            _ => None,
        })
        .collect()
}

fn words(rt: &mut Runtime<App>, key: &str) -> String {
    fn find(n: &serde_json::Value, key: &str) -> Option<String> {
        if n["key"] == key {
            return n["text"].as_str().map(str::to_string);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    find(&rt.tree(), key).unwrap()
}

fn all_text(rt: &mut Runtime<App>) -> String {
    fn walk(n: &serde_json::Value, out: &mut String) {
        if let Some(t) = n["text"].as_str() {
            out.push_str(t);
            out.push('\n');
        }
        for c in n["children"].as_array().into_iter().flatten() {
            walk(c, out);
        }
    }
    let mut out = String::new();
    walk(&rt.tree(), &mut out);
    out
}

fn play(rt: &mut Runtime<App>) {
    rt.update(|s, a| a.video_play(&s.clip));
}

fn run(rt: &mut Runtime<App>, seconds: f32) {
    let steps = (seconds * 20.0) as u32;
    for _ in 0..steps {
        rt.advance(0.05);
    }
}

#[test]
fn a_shown_video_opens_and_its_first_frame_is_drawn_before_it_plays() {
    let mut rt = app();
    let clip = rt.update(|s, _| s.clip.clone());
    let st = rt
        .video_state(&clip)
        .expect("opened by the view that shows it");
    assert_eq!(st.phase, VideoPhase::Paused);
    assert_eq!(st.size, Some((64, 36)));
    let shown = images(&mut rt);
    assert_eq!(shown.len(), 1);
    // The element takes the video's shape: 64 x 36 px.
    let r = rt.rect_of("video").unwrap();
    assert_eq!((r.w, r.h), (64.0, 36.0));
    assert_eq!(shown[0].1.width, 64);
    // Not playing: once the decoder had its moment to deliver, nothing asks for frames.
    run(&mut rt, 1.5);
    assert!(!rt.is_animating());
}

#[test]
fn a_video_whose_size_a_command_finds_out_gets_its_box() {
    // A view that shows the video and asks nothing of it, so that only its size moves the layout.
    fn bare(clip: &Video, _: &Cx) -> El<Video> {
        col().child(video::<Video>(clip).key("video"))
    }
    let clip = Video::from_bytes(vec![0; 4], "mp4");
    let mut rt = Runtime::new(clip, bare, (400.0, 400.0), 1.0, false);
    rt.frame();
    rt.update(|clip, a| a.video_play(clip));
    rt.advance(0.05);
    rt.frame();
    let r = rt.rect_of("video").unwrap();
    assert_eq!((r.w, r.h), (64.0, 36.0));
}

#[test]
fn frames_arrive_while_it_plays_into_one_stream_and_stop_when_it_pauses() {
    let mut rt = app();
    let first = images(&mut rt)[0].1.clone();
    play(&mut rt);
    assert!(rt.is_animating());
    run(&mut rt, 0.5);
    let later = images(&mut rt)[0].1.clone();
    assert_ne!(first.id, later.id, "a new frame was delivered");
    assert_eq!(first.stream, later.stream, "of the same video");
    assert_ne!(first.stream, 0);
    assert_ne!(first.rgba, later.rgba);
    assert!(
        words(&mut rt, "state").starts_with("Playing 0.5"),
        "{}",
        words(&mut rt, "state")
    );

    rt.update(|s, a| a.video_pause(&s.clip));
    run(&mut rt, 1.5);
    assert!(!rt.is_animating());
    let held = images(&mut rt)[0].1.id;
    run(&mut rt, 1.0);
    assert_eq!(images(&mut rt)[0].1.id, held);
    assert!(words(&mut rt, "state").starts_with("Paused 0.5"));
}

#[test]
fn a_video_ends_and_a_loop_starts_it_over() {
    let mut rt = app();
    play(&mut rt);
    run(&mut rt, 4.5);
    assert!(
        words(&mut rt, "state").starts_with("Ended 4.0"),
        "{}",
        words(&mut rt, "state")
    );
    assert!(!rt.is_animating());

    rt.update(|s, a| {
        a.video_set_loop(&s.clip, true);
        a.video_play(&s.clip);
    });
    run(&mut rt, 5.0);
    assert!(words(&mut rt, "state").starts_with("Playing"));
    let clip = rt.update(|s, _| s.clip.clone());
    assert!(rt.video_state(&clip).unwrap().position < 4.0);
}

#[test]
fn seeking_moves_the_position_and_delivers_the_frame_there() {
    let mut rt = app();
    rt.advance(0.05);
    let first = images(&mut rt)[0].1.clone();
    rt.update(|s, a| a.video_seek(&s.clip, 3.0));
    rt.advance(0.05);
    assert!(words(&mut rt, "state").starts_with("Paused 3.0"));
    assert_ne!(images(&mut rt)[0].1.rgba, first.rgba);
    rt.update(|s, a| a.video_seek_by(&s.clip, -1.0));
    rt.advance(0.05);
    assert!(words(&mut rt, "state").starts_with("Paused 2.0"));
    rt.update(|s, a| a.video_seek(&s.clip, 99.0));
    rt.advance(0.05);
    assert!(words(&mut rt, "state").starts_with("Paused 4.0"));
}

#[test]
fn a_hidden_window_holds_the_video_and_showing_it_goes_on() {
    let mut rt = app();
    play(&mut rt);
    run(&mut rt, 1.0);
    rt.set_hidden(true);
    rt.advance(0.05);
    assert!(!rt.is_animating(), "a hidden window draws nothing");
    run(&mut rt, 3.0);
    let clip = rt.update(|s, _| s.clip.clone());
    let held = rt.video_state(&clip).unwrap().position;
    assert!((held - 1.0).abs() < 0.2, "held at {held}");
    rt.set_hidden(false);
    run(&mut rt, 1.0);
    let after = rt.video_state(&clip).unwrap();
    assert_eq!(after.phase, VideoPhase::Playing);
    assert!((after.position - (held + 1.0)).abs() < 0.2, "{after:?}");
}

#[test]
fn autoplay_is_held_under_reduced_motion_but_a_press_of_play_is_not() {
    let mut rt = app();
    rt.set_reduced_motion(true);
    rt.update(|s, _| s.clip = Video::from_bytes(vec![1; 4], "mp4").autoplay(true));
    rt.advance(0.05);
    run(&mut rt, 1.0);
    assert!(
        words(&mut rt, "state").starts_with("Paused"),
        "{}",
        words(&mut rt, "state")
    );
    play(&mut rt);
    run(&mut rt, 1.0);
    assert!(words(&mut rt, "state").starts_with("Playing"));

    let mut rt = app();
    rt.update(|s, _| s.clip = Video::from_bytes(vec![2; 4], "mp4").autoplay(true));
    run(&mut rt, 1.0);
    assert!(
        words(&mut rt, "state").starts_with("Playing"),
        "{}",
        words(&mut rt, "state")
    );
    rt.set_reduced_motion(true);
    rt.advance(0.05);
    assert!(words(&mut rt, "state").starts_with("Paused"));
}

#[test]
fn a_video_no_view_shows_any_more_is_closed() {
    let mut rt = app();
    rt.advance(0.05);
    let clip = rt.update(|s, _| s.clip.clone());
    assert!(rt.video_state(&clip).is_some());
    rt.update(|s, _| s.show = false);
    rt.advance(0.05);
    assert!(rt.video_state(&clip).is_none());
    assert!(
        rt.fake_media()
            .unwrap()
            .calls()
            .iter()
            .all(|c| !c.contains("playing")),
        "nothing was played"
    );
}

#[test]
fn a_video_that_cannot_be_opened_fails_and_the_view_says_so() {
    let mut rt = app();
    rt.fake_media().unwrap().fail_next(MediaError::NotFound);
    rt.update(|s, _| s.clip = Video::from_file("missing.mp4"));
    rt.advance(0.05);
    assert!(words(&mut rt, "state").starts_with("Failed"));
    assert!(images(&mut rt).is_empty());
}

#[test]
fn the_element_is_a_video_for_assistive_tools() {
    let mut rt = app();
    fn find<'a>(n: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        if n["key"] == key {
            return Some(n);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let tree = rt.tree();
    let v = find(&tree, "video").unwrap();
    assert_eq!(v["role"], "video");
    assert_eq!(v["label"], "A clip");
}

#[test]
fn a_width_gives_the_height_from_the_video_and_fit_places_the_frame_in_a_box() {
    let mut rt = app();
    rt.update(|s, _| s.size = Some((128.0, 72.0)));
    rt.advance(0.05);
    let r = rt.rect_of("video").unwrap();
    assert_eq!((r.w, r.h), (128.0, 72.0));
    // A box that is not the video's shape: the frame is as wide as the box is, centred.
    rt.update(|s, _| s.size = Some((128.0, 128.0)));
    rt.advance(0.05);
    let shown = images(&mut rt);
    let (at, data) = &shown[0];
    assert_eq!((data.width, data.height), (64, 36));
    assert_eq!((at.w, at.h), (128.0, 72.0));
    let box_ = rt.rect_of("video").unwrap();
    assert!((at.y - (box_.y + 28.0)).abs() < 0.5, "{at:?} in {box_:?}");
}

#[test]
fn captions_follow_the_position_and_the_chosen_track() {
    let mut rt = app();
    rt.fake_media().unwrap().set_clip(Clip {
        captions: vec![Captions {
            label: "English".into(),
            language: Some("en".into()),
            cues: vec![(1.0, 2.0, "Hello there".into())],
        }],
        ..Clip::default()
    });
    rt.update(|s, _| {
        s.clip = Video::from_bytes(vec![3; 4], "mp4");
        s.captions = true;
    });
    rt.advance(0.05);
    let clip = rt.update(|s, _| s.clip.clone());
    let tracks = rt.video_state(&clip).unwrap().captions;
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].label, "English");

    // No track is chosen: nothing is drawn, whatever the time.
    rt.update(|s, a| a.video_seek(&s.clip, 1.5));
    rt.advance(0.05);
    assert!(!all_text(&mut rt).contains("Hello there"));

    rt.update(|s, a| a.video_caption(&s.clip, Some(0)));
    rt.advance(0.05);
    assert!(all_text(&mut rt).contains("Hello there"));
    // Between cues the band is gone, and the view ran again for it.
    rt.update(|s, a| a.video_seek(&s.clip, 3.0));
    rt.advance(0.05);
    assert!(!all_text(&mut rt).contains("Hello there"));
    rt.update(|s, a| a.video_caption(&s.clip, None));
    rt.update(|s, a| a.video_seek(&s.clip, 1.5));
    rt.advance(0.05);
    assert!(!all_text(&mut rt).contains("Hello there"));
}

#[test]
fn a_sidecar_caption_track_is_offered_next_to_the_system_ones() {
    let mut rt = app();
    let vtt = "WEBVTT\n\n00:00:00.500 --> 00:00:01.500\nXin chào\n";
    rt.update(|s, _| {
        s.clip = Video::from_bytes(vec![4; 4], "mp4").captions("Tiếng Việt", "vi", vtt);
        s.captions = true;
    });
    rt.advance(0.05);
    let clip = rt.update(|s, _| s.clip.clone());
    let tracks = rt.video_state(&clip).unwrap().captions;
    assert_eq!(tracks.last().unwrap().language.as_deref(), Some("vi"));
    let at = tracks.len() - 1;
    rt.update(|s, a| {
        a.video_caption(&s.clip, Some(at));
        a.video_seek(&s.clip, 1.0);
    });
    rt.advance(0.05);
    assert!(all_text(&mut rt).contains("Xin chào"));
}

#[test]
fn a_short_sound_plays_stops_and_the_view_follows_it_to_the_end() {
    let mut rt = app();
    assert!(words(&mut rt, "sound").starts_with("Idle"));
    rt.update(|s, a| a.sound_play(&s.sound));
    rt.advance(0.05);
    assert!(
        words(&mut rt, "sound").starts_with("Playing"),
        "{}",
        words(&mut rt, "sound")
    );
    // A sound that sounds wakes the host when it will be over, with no frames asked for.
    let wake = rt.media_delay().expect("a wake for the end of the sound");
    assert!(wake > 0.1 && wake < 0.4, "{wake}");
    assert!(!rt.is_animating());
    rt.advance(0.4);
    assert!(words(&mut rt, "sound").starts_with("Idle"));
    assert!(rt.media_delay().is_none());

    rt.update(|s, a| a.sound_play(&s.sound));
    rt.advance(0.05);
    rt.update(|s, a| a.sound_stop(&s.sound));
    rt.advance(0.05);
    assert!(words(&mut rt, "sound").starts_with("Idle"));
    let sound = rt.update(|s, _| s.sound.clone());
    assert_eq!(rt.sound_state(&sound).unwrap().phase, SoundPhase::Idle);

    rt.update(|s, a| {
        a.sound_set_volume(&s.sound, 0.25);
        a.sound_play(&s.sound);
        a.sound_stop_all();
    });
    rt.advance(0.05);
    assert_eq!(rt.sound_state(&sound).unwrap().volume, 0.25);
    assert!(words(&mut rt, "sound").starts_with("Idle"));
}

#[test]
fn recording_asks_once_then_meters_and_returns_the_bytes() {
    let mut rt = app();
    // Not asked yet: the answer (yes) comes later, and the recording starts with it.
    rt.update(|_, a| a.record_start());
    run(&mut rt, 0.1);
    assert_eq!(
        rt.update(|s, _| s.heard.clone()),
        ["permission Granted", "started"]
    );
    assert_eq!(rt.fake_media().unwrap().asked(), 1);
    assert!(rt.recorder_state().active);

    rt.fake_media().unwrap().set_level(0.7);
    rt.advance(0.1);
    assert!((rt.recorder_state().level - 0.7).abs() < 0.01);
    assert!(
        words(&mut rt, "sound").contains("0.70 true"),
        "{}",
        words(&mut rt, "sound")
    );
    // A recording reads the microphone as time goes by, so the window keeps drawing.
    assert!(rt.is_animating());

    run(&mut rt, 1.0);
    rt.update(|_, a| a.record_stop());
    run(&mut rt, 0.1);
    assert!(!rt.is_animating());
    let heard = rt.update(|s, _| s.heard.clone());
    assert_eq!(heard.last().unwrap(), "finished");
    let rec = rt.update(|s, _| s.recording.clone()).unwrap();
    assert!(rec.data.len() > 44, "a file with a header and samples");
    assert!(rec.duration > 1.0 && rec.duration < 1.4, "{}", rec.duration);
    assert!(!rt.recorder_state().active);
    assert!(words(&mut rt, "sound").contains("false"));

    // Asked once: the second recording does not ask again.
    rt.update(|_, a| a.record_start());
    run(&mut rt, 0.1);
    assert_eq!(rt.fake_media().unwrap().asked(), 1);
}

#[test]
fn a_refused_microphone_is_told_and_nothing_is_recorded() {
    let mut rt = app();
    rt.fake_media()
        .unwrap()
        .set_answer(MicrophonePermission::Denied);
    rt.update(|_, a| a.record_start());
    run(&mut rt, 0.1);
    assert_eq!(
        rt.update(|s, _| s.heard.clone()),
        ["permission Denied", "failed Denied"]
    );
    let st = rt.recorder_state();
    assert_eq!(st.permission, MicrophonePermission::Denied);
    assert!(!st.active);
    assert!(st.error.is_some());
    run(&mut rt, 0.1);
    assert!(!rt.is_animating());

    // Said no before: the person is not asked again, and the answer is the same.
    rt.update(|s, _| s.heard.clear());
    rt.update(|_, a| a.record_start());
    run(&mut rt, 0.1);
    assert_eq!(rt.fake_media().unwrap().asked(), 1);
    assert_eq!(
        rt.update(|s, _| s.heard.clone()),
        ["permission Denied", "failed Denied"]
    );

    // Asking for the permission alone tells it and starts nothing.
    rt.update(|s, _| s.heard.clear());
    rt.update(|_, a| a.request_microphone());
    run(&mut rt, 0.1);
    assert_eq!(rt.update(|s, _| s.heard.clone()), ["permission Denied"]);
}

#[test]
fn a_system_without_a_microphone_fails_as_unsupported() {
    let mut rt = app();
    rt.fake_media()
        .unwrap()
        .set_permission(MicrophonePermission::Unsupported);
    rt.update(|_, a| a.record_start());
    run(&mut rt, 0.1);
    assert_eq!(
        rt.update(|s, _| s.heard.clone()),
        ["permission Unsupported", "failed Unsupported"]
    );
}

#[test]
fn the_poster_is_drawn_until_the_first_frame_and_then_the_video() {
    let red = weft_gfx::RgbaImage {
        width: 2,
        height: 2,
        data: [255, 0, 0, 255].repeat(4),
        space: Default::default(),
    };
    let mut rt = started(Some(Picture::from_bytes(weft_gfx::encode_png(&red))));
    assert!(rt.wait_for_pictures(std::time::Duration::from_secs(10)));
    let before = images(&mut rt);
    assert_eq!(before.len(), 1, "the poster alone");
    assert_eq!(before[0].1.stream, 0, "an ordinary picture, not a frame");
    run(&mut rt, 1.5);
    let after = images(&mut rt);
    assert_eq!(after.len(), 1, "the frame takes the place of the poster");
    assert_ne!(after[0].1.stream, 0);
    assert_eq!((after[0].1.width, after[0].1.height), (64, 36));
}

#[test]
fn video_with_nan_volume_settles_to_idle_with_finite_volume() {
    let mut rt = Runtime::new(
        App {
            clip: Video::from_bytes(vec![0; 4], "mp4").volume(f32::NAN),
            sound: Sound::from_bytes(vec![0; 4], "wav"),
            show: true,
            captions: false,
            size: None,
            heard: Vec::new(),
            recording: None,
            poster: None,
        },
        view,
        (400.0, 400.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    run(&mut rt, 1.5);
    let clip = rt.update(|s, _| s.clip.clone());
    let st = rt.video_state(&clip).expect("opened");
    assert_eq!(st.volume, 1.0);
    assert!(st.progress().is_finite());
    // Must reach 0 Hz idle rather than looping forever on NaN != NaN state diffs.
    run(&mut rt, 1.5);
    assert!(!rt.is_animating());
}

#[test]
fn video_inside_leaving_container_is_closed_immediately() {
    use weft_core::Transition;
    use weft_core::motion::Motion;

    struct Card {
        clip: Video,
        show: bool,
    }

    fn card_view(s: &Card, _: &Cx) -> El<Card> {
        let mut root = col().key("root");
        if s.show {
            root = root.child(
                col()
                    .key("panel")
                    .exit(Transition::fade(Motion::ease(1.0)))
                    .child(video::<Card>(&s.clip).key("vid")),
            );
        }
        root
    }

    let clip = Video::from_bytes(vec![9; 4], "mp4");
    let mut rt = Runtime::new(
        Card {
            clip: clip.clone(),
            show: true,
        },
        card_view,
        (200.0, 200.0),
        1.0,
        false,
    );
    rt.advance(0.0);
    assert!(rt.video_state(&clip).is_some());

    // Removing the container leaves it exiting for 1s, but the video inside it closes immediately.
    rt.update(|s, _| s.show = false);
    rt.advance(0.05);
    assert!(rt.video_state(&clip).is_none());
}

#[test]
fn closing_video_or_releasing_sound_reruns_views_that_asked() {
    struct AudioVideo {
        clip: Video,
        sound: Sound,
    }

    fn av_view(s: &AudioVideo, cx: &Cx) -> El<AudioVideo> {
        let vs = cx.video(&s.clip);
        let cap = cx.video_caption(&s.clip).unwrap_or_default();
        let ss = cx.sound(&s.sound);
        col()
            .child(text(format!("{:?} {:.1}", vs.phase, vs.position)).key("vstate"))
            .child(text(cap).key("cap"))
            .child(text(format!("{:?} {:.2}", ss.phase, ss.volume)).key("sstate"))
    }

    fn find_text(rt: &mut Runtime<AudioVideo>, key: &str) -> String {
        fn find(n: &serde_json::Value, key: &str) -> Option<String> {
            if n["key"] == key {
                return n["text"].as_str().map(str::to_string);
            }
            n["children"].as_array()?.iter().find_map(|c| find(c, key))
        }
        find(&rt.tree(), key).unwrap()
    }

    let clip = Video::from_bytes(vec![7; 4], "mp4");
    let sound = Sound::from_bytes(vec![7; 4], "wav");
    let mut rt = Runtime::new(
        AudioVideo {
            clip: clip.clone(),
            sound: sound.clone(),
        },
        av_view,
        (200.0, 200.0),
        1.0,
        false,
    );
    rt.fake_media().unwrap().set_clip(Clip {
        captions: vec![Captions {
            label: "English".into(),
            language: Some("en".into()),
            cues: vec![(0.0, 3.0, "Hello caption".into())],
        }],
        ..Clip::default()
    });
    rt.advance(0.0);

    // Open video (with caption) and sound via commands, without mounting a <video> element.
    rt.update(|s, a| {
        a.video_play(&s.clip);
        a.video_caption(&s.clip, Some(0));
        a.sound_set_volume(&s.sound, 0.5);
        a.sound_play(&s.sound);
    });
    rt.advance(0.1);
    assert!(find_text(&mut rt, "vstate").starts_with("Playing"));
    assert_eq!(find_text(&mut rt, "cap"), "Hello caption");
    assert_eq!(find_text(&mut rt, "sstate"), "Playing 0.50");

    // Closing the video and releasing the sound (without mutating app state) must re-run the view.
    rt.update(|s, a| {
        a.video_close(&s.clip);
        a.sound_release(&s.sound);
    });
    rt.advance(0.05);
    assert_eq!(find_text(&mut rt, "vstate"), "Loading 0.0");
    assert_eq!(find_text(&mut rt, "cap"), "");
    assert_eq!(find_text(&mut rt, "sstate"), "Idle 1.00");

    // Once closed and updated, advancing further must not spuriously re-run the view.
    let views_after = rt.stats().views_run;
    rt.advance(0.05);
    rt.advance(0.05);
    assert_eq!(rt.stats().views_run, views_after);
}
