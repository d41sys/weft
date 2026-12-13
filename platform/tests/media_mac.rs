//! The real backend of macOS, on the sample clip the gallery bundles: AVFoundation opens it, says
//! how long and how large it is, plays it to its end and gives frames, and finds its caption
//! track. These run without a window or a person, so they cannot say anything about the
//! microphone.
//!
//! AVFoundation loads a file and reports it through the main thread's run loop, so this test has
//! no harness: it runs its cases on the main thread, one after the other, turning the run loop
//! between polls the way a window's event loop does.

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use weft_platform::media::{Frame, Pixels, Poll, Source, VideoDecoder, system};

    const CLIP: &[u8] = include_bytes!("../../gallery/assets/sample.mp4");
    const TONE: &[u8] = include_bytes!("../../gallery/assets/tone.wav");

    fn clip() -> Source {
        Source::Bytes(Arc::from(CLIP), "mp4".into())
    }

    fn turn_run_loop() {
        use objc2_core_foundation::{CFRunLoop, kCFRunLoopDefaultMode};
        // SAFETY: `kCFRunLoopDefaultMode` is an immutable CoreFoundation global constant.
        let mode = unsafe { kCFRunLoopDefaultMode };
        CFRunLoop::run_in_mode(mode, 0.01, false);
    }

    fn until(v: &mut dyn VideoDecoder, done: impl Fn(&Poll) -> bool) -> Poll {
        let start = Instant::now();
        loop {
            let p = v.poll(0.0);
            if done(&p) || p.error.is_some() {
                return p;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timed out at {p:?}"
            );
            turn_run_loop();
        }
    }

    fn until_frame(v: &mut dyn VideoDecoder, label: &str) -> Frame {
        let start = Instant::now();
        loop {
            if let Some(frame) = v.frame() {
                return frame;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "timed out waiting for {label}"
            );
            turn_run_loop();
        }
    }

    fn the_sample_opens_plays_and_ends() {
        let mut v = system().open_video(&clip()).expect("the clip opens");
        let p = until(&mut *v, |p| p.ready);
        assert!(p.error.is_none(), "{p:?}");
        assert_eq!(p.size, Some((192, 108)));
        let d = p.duration.expect("a duration");
        assert!((1.3..1.7).contains(&d), "{d}");

        // Paused at the start, the first frame is there to show (allow AVPlayerItemVideoOutput
        // to latch the first pixel buffer across run-loop turns).
        let first = until_frame(&mut *v, "the first frame");
        assert_eq!((first.width, first.height), (192, 108));
        let Pixels::Native(n) = &first.pixels else {
            panic!("a frame stays on the decoder's surface");
        };
        let px = n.copy().expect("a copy of the frame");
        assert_eq!(px.len(), 192 * 108 * 4);
        assert!(
            px.chunks(4).any(|p| p[..3] != px[..3]),
            "a test pattern, not one colour"
        );

        v.play(0.0);
        let p = until(&mut *v, |p| p.ended);
        assert!(p.ended && p.position >= d - 0.1, "{p:?}");

        // Playing an ended video starts it again.
        v.play(0.0);
        let p = until(&mut *v, |p| p.position > 0.2 && !p.ended);
        assert!(!p.ended);
        v.pause(0.0);
        v.seek(1.0, 0.0);
        let p = until(&mut *v, |p| (p.position - 1.0).abs() < 0.05);
        assert!((p.position - 1.0).abs() < 0.05, "{p:?}");
        let seeked = until_frame(&mut *v, "a frame after seek");
        assert_eq!((seeked.width, seeked.height), (192, 108));
        let Pixels::Native(n) = &seeked.pixels else {
            panic!("a seeked frame stays on the decoder's surface");
        };
        let seeked_px = n.copy().expect("a copy of the seeked frame");
        assert_ne!(seeked_px, px, "a seek brings the frame at the new position");
    }

    fn the_sample_has_a_caption_track_that_says_its_words() {
        let mut v = system().open_video(&clip()).expect("the clip opens");
        until(&mut *v, |p| p.ready);
        let tracks = v.captions();
        assert_eq!(tracks.len(), 1, "{tracks:?}");
        assert_eq!(tracks[0].language.as_deref(), Some("en"));
        v.select_caption(Some(0));
        v.seek(0.2, 0.0);
        v.play(0.0);
        let p = until(&mut *v, |p| p.caption.is_some());
        assert_eq!(p.caption.as_deref(), Some("A few generated frames"));
    }

    fn a_missing_file_is_not_found_and_garbage_fails_to_play() {
        assert!(matches!(
            system().open_video(&Source::File("/no/such/clip.mp4".into())),
            Err(weft_platform::media::MediaError::NotFound)
        ));
        let mut v = system()
            .open_video(&Source::Bytes(Arc::from(&b"not a video"[..]), "mp4".into()))
            .expect("opening is lazy");
        let p = until(&mut *v, |p| p.ready);
        assert!(p.error.is_some() && !p.ready, "{p:?}");
    }

    fn a_sound_plays_and_stops() {
        let mut s = system()
            .open_audio(&Source::Bytes(Arc::from(TONE), "wav".into()))
            .expect("the tone opens");
        let p = s.poll(0.0);
        assert!(
            p.duration.is_some_and(|d| (0.25..0.35).contains(&d)),
            "{p:?}"
        );
        s.set_volume(0.0);
        s.play(0.0);
        assert!(s.poll(0.0).playing);
        s.stop();
        assert!(!s.poll(0.0).playing);
    }

    pub fn main() {
        let cases: [(&str, fn()); 4] = [
            (
                "the sample opens, plays and ends",
                the_sample_opens_plays_and_ends,
            ),
            (
                "the sample has a caption track that says its words",
                the_sample_has_a_caption_track_that_says_its_words,
            ),
            (
                "a missing file is not found and garbage fails to play",
                a_missing_file_is_not_found_and_garbage_fails_to_play,
            ),
            ("a sound plays and stops", a_sound_plays_and_stops),
        ];
        let mut failed = 0;
        for (name, case) in cases {
            match std::panic::catch_unwind(case) {
                Ok(()) => println!("test {name} ... ok"),
                Err(_) => {
                    println!("test {name} ... FAILED");
                    failed += 1;
                }
            }
        }
        if failed > 0 {
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
