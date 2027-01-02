//! The life of a video and of a sound: what the app asked of them, what the decoder says, and
//! the rules between the two (an ended video plays again from the start, a loop starts over, an
//! autoplay waits for the person's wish for less motion, a hidden window holds what plays).
//!
//! Nothing here knows a window or a system: a [`Player`] holds a decoder it is given and a clock
//! the caller passes in, so the rules are tested with the fake decoder on a clock the test moves.

use std::sync::Arc;

use weft_gfx::ImageData;
use weft_platform::media::{AudioPlayer, Backend, CaptionTrack, Pixels, VideoDecoder};

use super::{Phase, Sidecar, SoundPhase, SoundState, Video, VideoState, vtt};

/// Seconds after an open or a seek during which the decoder is still asked for a frame, though
/// nothing plays: the frame at the new place arrives a little later.
const SETTLE: f64 = 1.0;

/// Longest remaining sound duration reported to wake timers (one day), keeping delays safely
/// inside `Duration::from_secs_f32`.
const MAX_REMAINING: f64 = 86_400.0;

fn sanitize_duration(duration: Option<f64>) -> Option<f64> {
    duration.filter(|d| d.is_finite() && *d >= 0.0)
}

fn sanitize_position(position: f64, fallback: f64) -> f64 {
    if position.is_finite() {
        position.max(0.0)
    } else if fallback.is_finite() {
        fallback.max(0.0)
    } else {
        0.0
    }
}

pub(crate) struct Player {
    decoder: Option<Box<dyn VideoDecoder>>,
    pub state: VideoState,
    sidecar: Arc<[Sidecar]>,
    /// How many caption tracks the decoder has (the app's come after).
    system_tracks: usize,
    stream: u64,
    ready: bool,
    ended: bool,
    /// The video is to be playing.
    want_play: bool,
    /// It plays because `autoplay` said so, not because the person pressed play.
    by_autoplay: bool,
    /// `autoplay` is waiting for the decoder to be ready.
    autoplay_pending: bool,
    /// The caption track chosen before the decoder said which there are.
    caption_pending: Option<usize>,
    /// It was playing when the window was hidden and was held.
    suspended: bool,
    settle_until: f64,
    frame: Option<Arc<ImageData>>,
    /// A node has shown it since it was opened.
    pub shown: bool,
}

impl Player {
    /// Opens `video` with the backend. A video that cannot be opened is a player that has failed.
    pub fn open(backend: &dyn Backend, video: &Video, stream: u64, now: f64) -> Player {
        let mut state = VideoState::loading(video);
        let decoder = match backend.open_video(&video.source) {
            Ok(mut d) => {
                d.set_volume(video.volume);
                d.set_muted(video.muted);
                Some(d)
            }
            Err(e) => {
                state.phase = Phase::Failed;
                state.error = Some(e.to_string());
                None
            }
        };
        let opened = decoder.is_some();
        Player {
            decoder,
            state,
            sidecar: Arc::clone(&video.sidecar),
            system_tracks: 0,
            stream,
            ready: false,
            ended: false,
            want_play: false,
            by_autoplay: false,
            autoplay_pending: opened && video.autoplay,
            caption_pending: None,
            suspended: false,
            settle_until: now + SETTLE,
            frame: None,
            shown: false,
        }
    }

    fn phase(&self) -> Phase {
        if self.state.error.is_some() {
            Phase::Failed
        } else if !self.ready {
            Phase::Loading
        } else if self.ended {
            Phase::Ended
        } else if self.want_play {
            Phase::Playing
        } else {
            Phase::Paused
        }
    }

    fn settle(&mut self) {
        self.state.phase = self.phase();
    }

    // ---- What the app asks ----

    pub fn play(&mut self, now: f64) {
        let Some(d) = self.decoder.as_mut() else {
            return;
        };
        if self.ended {
            d.seek(0.0, now);
            self.ended = false;
            self.state.position = 0.0;
        }
        self.want_play = true;
        self.by_autoplay = false;
        self.autoplay_pending = false;
        if !self.suspended {
            d.play(now);
        }
        self.settle();
    }

    pub fn pause(&mut self, now: f64) {
        let Some(d) = self.decoder.as_mut() else {
            return;
        };
        self.want_play = false;
        self.by_autoplay = false;
        self.autoplay_pending = false;
        d.pause(now);
        self.settle();
    }

    pub fn toggle(&mut self, now: f64) {
        if self.want_play && !self.ended {
            self.pause(now);
        } else {
            self.play(now);
        }
    }

    /// Moves to `to` seconds, kept within the video. A video that had ended is paused where it
    /// is moved to; one that played goes on playing.
    pub fn seek(&mut self, to: f64, now: f64) {
        let Some(d) = self.decoder.as_mut() else {
            return;
        };
        let to = if to.is_finite() { to.max(0.0) } else { 0.0 };
        let to = sanitize_duration(self.state.duration).map_or(to, |dur| to.min(dur));
        d.seek(to, now);
        self.ended = false;
        self.state.position = to;
        self.settle_until = now + SETTLE;
        self.refresh_caption(to);
        self.settle();
    }

    pub fn set_volume(&mut self, volume: f32) {
        let v = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.state.volume = v;
        if let Some(d) = self.decoder.as_mut() {
            d.set_volume(v);
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.state.muted = muted;
        if let Some(d) = self.decoder.as_mut() {
            d.set_muted(muted);
        }
    }

    pub fn set_looping(&mut self, looping: bool) {
        self.state.looping = looping;
    }

    /// Chooses the caption track (an index into `state.captions`), or none. Before the tracks are
    /// known the choice is kept until they are.
    pub fn select_caption(&mut self, track: Option<usize>) {
        if !self.ready {
            self.caption_pending = track;
            return;
        }
        let track = track.filter(|&i| i < self.state.captions.len());
        self.state.caption = track;
        if let Some(d) = self.decoder.as_mut() {
            d.select_caption(track.filter(|&i| i < self.system_tracks));
        }
        self.refresh_caption(self.state.position);
    }

    // ---- What the window says ----

    /// The window is hidden or shown, and the person wants less motion or not: a hidden window
    /// holds what plays, and reduced motion holds an autoplay.
    pub fn context(&mut self, reduced: bool, hidden: bool, now: f64) {
        let Some(d) = self.decoder.as_mut() else {
            return;
        };
        if reduced {
            self.autoplay_pending = false;
            if self.by_autoplay && self.want_play {
                self.want_play = false;
                self.by_autoplay = false;
                d.pause(now);
            }
        }
        if hidden && self.want_play && !self.suspended {
            self.suspended = true;
            d.pause(now);
        } else if !hidden && self.suspended {
            self.suspended = false;
            if self.want_play {
                d.play(now);
            }
        }
        self.settle();
    }

    // ---- What the decoder says ----

    /// Whether the decoder is to be asked again: it is loading, playing, or has just been moved.
    pub fn busy(&self, now: f64) -> bool {
        self.decoder.is_some()
            && !self.suspended
            && (!self.ready || (self.want_play && !self.ended) || now < self.settle_until)
    }

    pub fn frame(&self) -> Option<&Arc<ImageData>> {
        self.frame.as_ref()
    }

    /// Asks the decoder where it is and for a new frame. Returns whether the state or the frame
    /// changed.
    pub fn tick(&mut self, now: f64, reduced: bool, hidden: bool) -> bool {
        self.context(reduced, hidden, now);
        let Some(mut d) = self.decoder.take() else {
            return false;
        };
        let before = self.state.clone();
        let p = d.poll(now);
        if let Some(e) = p.error {
            self.state.error = Some(e);
            self.want_play = false;
            self.by_autoplay = false;
            self.autoplay_pending = false;
            self.settle();
            return self.state != before;
        }
        let mut frame_changed = false;

        let duration = sanitize_duration(p.duration);
        self.state.duration = duration;
        if p.size.is_some() {
            self.state.size = p.size;
        }
        if p.ready && !self.ready {
            self.ready = true;
            let system = d.captions();
            self.system_tracks = system.len();
            self.state.captions = system
                .into_iter()
                .chain(self.sidecar.iter().map(|t| CaptionTrack {
                    label: t.label.clone(),
                    language: t.language.clone(),
                }))
                .collect();
            if let Some(i) = self.caption_pending.take()
                && i < self.state.captions.len()
            {
                self.state.caption = Some(i);
                d.select_caption(Some(i).filter(|&i| i < self.system_tracks));
            }
            self.settle_until = now + SETTLE;
            if self.autoplay_pending {
                self.autoplay_pending = false;
                if !reduced {
                    self.want_play = true;
                    self.by_autoplay = true;
                    if !self.suspended {
                        d.play(now);
                    }
                }
            }
        }
        if p.ended && self.want_play && !self.suspended {
            if self.state.looping {
                d.seek(0.0, now);
                d.play(now);
                self.settle_until = now + SETTLE;
            } else {
                self.want_play = false;
                self.by_autoplay = false;
                self.ended = true;
            }
        }
        let pos = sanitize_position(p.position, self.state.position);
        self.state.position = if self.ended {
            duration.unwrap_or(pos)
        } else if p.ended && self.state.looping && self.want_play {
            0.0
        } else {
            pos
        };
        self.state.caption_text = self.caption_at(self.state.position, p.caption);
        if self.ready
            && let Some(f) = d.frame()
        {
            self.frame = Some(match f.pixels {
                Pixels::Rgba(px) => ImageData::frame(self.stream, f.width, f.height, false, px),
                Pixels::Bgra(px) => ImageData::frame(self.stream, f.width, f.height, true, px),
                Pixels::Native(n) => ImageData::native_frame(self.stream, f.width, f.height, n),
            });
            self.state.has_frame = true;
            frame_changed = true;
        }
        self.decoder = Some(d);
        self.settle();
        frame_changed || self.state != before
    }

    fn caption_at(&self, position: f64, system: Option<String>) -> Option<String> {
        let i = self.state.caption?;
        if i < self.system_tracks {
            return system;
        }
        let track = self.sidecar.get(i - self.system_tracks)?;
        vtt::at(&track.cues, position).map(str::to_string)
    }

    fn refresh_caption(&mut self, position: f64) {
        if self.state.caption.is_some_and(|i| i >= self.system_tracks) {
            self.state.caption_text = self.caption_at(position, None);
        } else if self.state.caption.is_none() {
            self.state.caption_text = None;
        }
    }
}

/// A sound that is opened and can be played.
pub(crate) struct SoundSlot {
    player: Option<Box<dyn AudioPlayer>>,
    pub state: SoundState,
}

impl SoundSlot {
    pub fn open(backend: &dyn Backend, sound: &super::Sound) -> SoundSlot {
        let mut state = SoundState {
            phase: SoundPhase::Idle,
            position: 0.0,
            duration: None,
            volume: 1.0,
            looping: false,
            error: None,
        };
        let player = match backend.open_audio(&sound.source) {
            Ok(mut p) => {
                let poll = p.poll(0.0);
                if let Some(e) = poll.error {
                    state.phase = SoundPhase::Failed;
                    state.error = Some(e);
                    None
                } else {
                    state.duration = sanitize_duration(poll.duration);
                    Some(p)
                }
            }
            Err(e) => {
                state.phase = SoundPhase::Failed;
                state.error = Some(e.to_string());
                None
            }
        };
        SoundSlot { player, state }
    }

    pub fn play(&mut self, now: f64) {
        let Some(p) = self.player.as_mut() else {
            return;
        };
        p.set_volume(self.state.volume);
        p.set_looping(self.state.looping);
        p.play(now);
        self.state.phase = SoundPhase::Playing;
        self.state.position = 0.0;
    }

    pub fn stop(&mut self) {
        if let Some(p) = self.player.as_mut() {
            p.stop();
            if self.state.phase == SoundPhase::Playing {
                self.state.phase = SoundPhase::Idle;
            }
            self.state.position = 0.0;
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        let v = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.state.volume = v;
        if let Some(p) = self.player.as_mut() {
            p.set_volume(v);
        }
    }

    pub fn set_looping(&mut self, looping: bool) {
        self.state.looping = looping;
        if let Some(p) = self.player.as_mut() {
            p.set_looping(looping);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.state.phase == SoundPhase::Playing
    }

    /// Seconds until a sound that is playing and does not loop ends.
    pub fn remaining(&self) -> Option<f64> {
        if !self.is_playing() || self.state.looping {
            return None;
        }
        let duration = sanitize_duration(self.state.duration)?;
        let position = sanitize_position(self.state.position, 0.0);
        let left = (duration - position).max(0.0);
        left.is_finite().then(|| left.min(MAX_REMAINING))
    }

    /// Asks the player where it is; true when that is not what the state said.
    pub fn tick(&mut self, now: f64) -> bool {
        if !self.is_playing() {
            return false;
        }
        let Some(p) = self.player.as_mut() else {
            return false;
        };
        let before = self.state.clone();
        let poll = p.poll(now);
        if let Some(e) = poll.error {
            self.player = None;
            self.state.phase = SoundPhase::Failed;
            self.state.error = Some(e);
            return self.state != before;
        }
        self.state.position = sanitize_position(poll.position, self.state.position);
        if poll.duration.is_some() {
            self.state.duration = sanitize_duration(poll.duration);
        }
        if !poll.playing {
            self.state.phase = SoundPhase::Idle;
        }
        self.state != before
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use weft_platform::media::fake::{Captions, Clip, Fake};

    use super::*;

    fn video() -> Video {
        Video::from_bytes(Arc::<[u8]>::from(&b"clip"[..]), "mp4")
    }

    fn open(fake: &Fake, v: &Video) -> Player {
        let mut p = Player::open(fake, v, 7, 0.0);
        p.tick(0.0, false, false);
        p
    }

    #[test]
    fn a_video_loads_plays_pauses_and_ends() {
        let fake = Fake::new();
        let mut p = Player::open(&fake, &video(), 7, 0.0);
        assert_eq!(p.state.phase, Phase::Loading);
        assert!(!p.state.has_frame);
        p.tick(0.0, false, false);
        assert_eq!(p.state.phase, Phase::Paused);
        assert_eq!(p.state.duration, Some(4.0));
        assert!(p.state.has_frame, "the first frame is there before play");

        p.play(0.0);
        p.tick(1.0, false, false);
        assert_eq!(p.state.phase, Phase::Playing);
        assert_eq!(p.state.position, 1.0);

        p.pause(1.0);
        p.tick(3.0, false, false);
        assert_eq!(p.state.phase, Phase::Paused);
        assert_eq!(p.state.position, 1.0, "a paused video does not move");

        p.play(3.0);
        p.tick(9.0, false, false);
        assert_eq!(p.state.phase, Phase::Ended);
        assert_eq!(p.state.position, 4.0);
        assert!(!p.busy(100.0), "an ended video asks for nothing");
    }

    #[test]
    fn playing_an_ended_video_starts_it_over() {
        let fake = Fake::new();
        let mut p = open(&fake, &video());
        p.play(0.0);
        p.tick(5.0, false, false);
        assert_eq!(p.state.phase, Phase::Ended);
        p.play(5.0);
        p.tick(5.5, false, false);
        assert_eq!(p.state.phase, Phase::Playing);
        assert_eq!(p.state.position, 0.5);
    }

    #[test]
    fn a_seek_stays_within_the_video_and_a_seek_after_the_end_pauses() {
        let fake = Fake::new();
        let mut p = open(&fake, &video());
        p.seek(2.5, 0.0);
        assert_eq!(p.state.position, 2.5);
        p.seek(99.0, 0.0);
        assert_eq!(p.state.position, 4.0);
        p.seek(-5.0, 0.0);
        assert_eq!(p.state.position, 0.0);

        p.play(0.0);
        p.tick(5.0, false, false);
        assert_eq!(p.state.phase, Phase::Ended);
        p.seek(1.0, 5.0);
        p.tick(6.0, false, false);
        assert_eq!(
            p.state.phase,
            Phase::Paused,
            "an ended video does not wake on a seek"
        );
        assert_eq!(p.state.position, 1.0);

        // A video that plays goes on playing from the new place.
        p.play(6.0);
        p.seek(3.0, 6.0);
        p.tick(6.5, false, false);
        assert_eq!(p.state.phase, Phase::Playing);
        assert_eq!(p.state.position, 3.5);
    }

    #[test]
    fn a_looping_video_starts_over_instead_of_ending() {
        let fake = Fake::new();
        let mut p = open(&fake, &video().looping(true));
        p.play(0.0);
        p.tick(4.2, false, false);
        assert_eq!(p.state.phase, Phase::Playing, "{:?}", p.state);
        assert!(p.state.position < 0.5, "{}", p.state.position);
        p.tick(7.0, false, false);
        assert_eq!(p.state.phase, Phase::Playing);

        p.set_looping(false);
        p.tick(20.0, false, false);
        assert_eq!(p.state.phase, Phase::Ended);
    }

    #[test]
    fn volume_is_kept_between_zero_and_one_and_mute_is_apart() {
        let fake = Fake::new();
        let mut p = open(&fake, &video());
        p.set_volume(1.7);
        assert_eq!(p.state.volume, 1.0);
        p.set_volume(-1.0);
        assert_eq!(p.state.volume, 0.0);
        p.set_volume(f32::NAN);
        assert_eq!(p.state.volume, 1.0);
        p.set_volume(0.4);
        p.set_muted(true);
        assert!(p.state.muted);
        assert_eq!(p.state.volume, 0.4, "muting keeps the volume to go back to");
        assert!(fake.calls().contains(&"video-muted true".to_string()));
    }

    #[test]
    fn autoplay_waits_for_the_video_and_not_for_a_person_who_wants_less_motion() {
        let fake = Fake::new();
        let mut p = Player::open(&fake, &video().autoplay(true), 1, 0.0);
        assert_eq!(p.state.phase, Phase::Loading);
        p.tick(0.0, false, false);
        assert_eq!(p.state.phase, Phase::Playing);

        // Reduced motion turned on holds what autoplayed.
        p.tick(1.0, true, false);
        assert_eq!(p.state.phase, Phase::Paused);

        // Under reduced motion an autoplay never starts.
        let mut q = Player::open(&fake, &video().autoplay(true), 2, 0.0);
        q.tick(0.0, true, false);
        assert_eq!(q.state.phase, Phase::Paused);
        q.tick(1.0, false, false);
        assert_eq!(
            q.state.phase,
            Phase::Paused,
            "turning it off later does not start it"
        );

        // A video the person started plays on under reduced motion.
        q.play(1.0);
        q.tick(2.0, true, false);
        assert_eq!(q.state.phase, Phase::Playing);
        assert_eq!(q.state.position, 1.0);
    }

    #[test]
    fn a_hidden_window_holds_a_video_and_gives_it_back() {
        let fake = Fake::new();
        let mut p = open(&fake, &video());
        p.play(0.0);
        p.tick(1.0, false, false);
        p.tick(2.0, false, true);
        let held = p.state.position;
        assert_eq!(held, 2.0, "held at the moment it was hidden");
        p.tick(6.0, false, true);
        assert_eq!(p.state.position, held, "hidden time is not played");
        assert!(!p.busy(6.0), "a hidden video asks for nothing");
        p.tick(6.0, false, false);
        p.tick(7.0, false, false);
        assert_eq!(p.state.phase, Phase::Playing);
        assert_eq!(p.state.position, held + 1.0);
    }

    #[test]
    fn a_video_that_cannot_be_opened_has_failed_and_ignores_commands() {
        let fake = Fake::new();
        fake.fail_next(weft_platform::media::MediaError::Unsupported);
        let mut p = Player::open(&fake, &video(), 1, 0.0);
        assert_eq!(p.state.phase, Phase::Failed);
        assert!(
            p.state
                .error
                .as_deref()
                .is_some_and(|e| e.contains("cannot"))
        );
        p.play(0.0);
        p.seek(1.0, 0.0);
        assert!(!p.tick(1.0, false, false));
        assert_eq!(p.state.phase, Phase::Failed);
    }

    #[test]
    fn captions_come_from_the_decoder_then_from_the_app_and_follow_the_position() {
        let fake = Fake::new();
        fake.set_clip(Clip {
            captions: vec![Captions {
                label: "Own".into(),
                language: Some("en".into()),
                cues: vec![(0.0, 1.0, "system words".into())],
            }],
            ..Clip::default()
        });
        let v = video().captions(
            "Vietnamese",
            "vi",
            "WEBVTT\n\n00:01.500 --> 00:02.500\nxin chào\n",
        );
        let mut p = open(&fake, &v);
        let names: Vec<_> = p.state.captions.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(names, ["Own", "Vietnamese"]);
        assert_eq!(p.state.caption_text, None, "no track is chosen");

        p.select_caption(Some(1));
        p.seek(2.0, 0.0);
        assert_eq!(p.state.caption_text.as_deref(), Some("xin chào"));
        p.seek(3.0, 0.0);
        assert_eq!(p.state.caption_text, None);

        p.select_caption(Some(0));
        p.seek(0.5, 0.0);
        p.tick(0.5, false, false);
        assert_eq!(p.state.caption_text.as_deref(), Some("system words"));

        p.select_caption(None);
        assert_eq!(p.state.caption_text, None);
        p.select_caption(Some(9));
        assert_eq!(
            p.state.caption, None,
            "a track that is not there is no track"
        );
    }

    #[test]
    fn frames_are_delivered_for_the_new_place_and_not_again_when_nothing_moved() {
        let fake = Fake::new();
        let mut p = open(&fake, &video());
        let first = p.frame().expect("a frame").id;
        assert!(!p.tick(0.0, false, false), "nothing changed: no new frame");
        assert_eq!(p.frame().unwrap().id, first);
        p.seek(2.0, 0.0);
        assert!(p.tick(0.0, false, false));
        let second = p.frame().unwrap();
        assert_ne!(second.id, first);
        assert_eq!(second.stream, 7, "frames belong to the video's stream");
        assert_eq!((second.width, second.height), (64, 36));
        assert_eq!(second.rgba.len(), 64 * 36 * 4);
    }

    #[test]
    fn a_sound_plays_for_its_length_and_starts_over_when_played_again() {
        let fake = Fake::new();
        fake.set_sound_length(1.0);
        let sound = super::super::Sound::from_bytes(Arc::<[u8]>::from(&b"x"[..]), "wav");
        let mut s = SoundSlot::open(&fake, &sound);
        assert_eq!(s.state.duration, Some(1.0));
        assert_eq!(s.state.phase, SoundPhase::Idle);
        s.play(0.0);
        assert!(s.is_playing());
        assert!(!s.tick(0.0));
        s.tick(0.6);
        assert_eq!(s.remaining().map(|r| (r * 10.0).round()), Some(4.0));
        s.play(0.6);
        s.tick(1.0);
        assert!(s.is_playing(), "played again at 0.6, it sounds until 1.6");
        s.tick(1.7);
        assert_eq!(s.state.phase, SoundPhase::Idle);

        s.set_looping(true);
        s.play(2.0);
        s.tick(9.0);
        assert!(s.is_playing(), "a loop goes on");
        assert_eq!(s.remaining(), None);
        s.stop();
        assert_eq!(s.state.phase, SoundPhase::Idle);
    }

    struct StubVideo {
        polls: std::collections::VecDeque<weft_platform::media::Poll>,
        dropped: Arc<std::sync::atomic::AtomicBool>,
    }

    impl Drop for StubVideo {
        fn drop(&mut self) {
            self.dropped
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    impl VideoDecoder for StubVideo {
        fn play(&mut self, _now: f64) {}
        fn pause(&mut self, _now: f64) {}
        fn seek(&mut self, _seconds: f64, _now: f64) {}
        fn set_volume(&mut self, _volume: f32) {}
        fn set_muted(&mut self, _muted: bool) {}
        fn poll(&mut self, _now: f64) -> weft_platform::media::Poll {
            self.polls.pop_front().unwrap_or_default()
        }
        fn frame(&mut self) -> Option<weft_platform::media::Frame> {
            None
        }
        fn captions(&self) -> Vec<CaptionTrack> {
            Vec::new()
        }
        fn select_caption(&mut self, _track: Option<usize>) {}
    }

    struct StubAudio {
        polls: std::collections::VecDeque<weft_platform::media::AudioPoll>,
        dropped: Arc<std::sync::atomic::AtomicBool>,
    }

    impl Drop for StubAudio {
        fn drop(&mut self) {
            self.dropped
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    impl AudioPlayer for StubAudio {
        fn play(&mut self, _now: f64) {}
        fn pause(&mut self, _now: f64) {}
        fn stop(&mut self) {}
        fn set_volume(&mut self, _volume: f32) {}
        fn set_looping(&mut self, _looping: bool) {}
        fn poll(&mut self, _now: f64) -> weft_platform::media::AudioPoll {
            self.polls.pop_front().unwrap_or_default()
        }
    }

    struct StubBackend {
        video_polls: std::cell::RefCell<std::collections::VecDeque<weft_platform::media::Poll>>,
        audio_polls:
            std::cell::RefCell<std::collections::VecDeque<weft_platform::media::AudioPoll>>,
        video_dropped: Arc<std::sync::atomic::AtomicBool>,
        audio_dropped: Arc<std::sync::atomic::AtomicBool>,
    }

    impl StubBackend {
        fn new(
            video_polls: Vec<weft_platform::media::Poll>,
            audio_polls: Vec<weft_platform::media::AudioPoll>,
        ) -> Self {
            Self {
                video_polls: std::cell::RefCell::new(video_polls.into()),
                audio_polls: std::cell::RefCell::new(audio_polls.into()),
                video_dropped: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                audio_dropped: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            }
        }
    }

    impl Backend for StubBackend {
        fn open_video(
            &self,
            _source: &weft_platform::media::Source,
        ) -> Result<Box<dyn VideoDecoder>, weft_platform::media::MediaError> {
            Ok(Box::new(StubVideo {
                polls: std::mem::take(&mut *self.video_polls.borrow_mut()),
                dropped: Arc::clone(&self.video_dropped),
            }))
        }

        fn open_audio(
            &self,
            _source: &weft_platform::media::Source,
        ) -> Result<Box<dyn AudioPlayer>, weft_platform::media::MediaError> {
            Ok(Box::new(StubAudio {
                polls: std::mem::take(&mut *self.audio_polls.borrow_mut()),
                dropped: Arc::clone(&self.audio_dropped),
            }))
        }

        fn microphone_permission(&self) -> weft_platform::media::Permission {
            weft_platform::media::Permission::Unsupported
        }

        fn request_microphone(
            &self,
            done: Box<dyn FnOnce(weft_platform::media::Permission) + Send>,
        ) {
            done(weft_platform::media::Permission::Unsupported);
        }

        fn start_recording(
            &self,
            _now: f64,
        ) -> Result<Box<dyn weft_platform::media::Recorder>, weft_platform::media::MediaError>
        {
            Err(weft_platform::media::MediaError::Unsupported)
        }
    }

    #[test]
    fn async_video_decode_error_drops_decoder_and_settles_idle() {
        let backend = StubBackend::new(
            vec![weft_platform::media::Poll {
                error: Some("decode failed".into()),
                ..Default::default()
            }],
            vec![],
        );
        let mut p = Player::open(&backend, &video().autoplay(true), 9, 0.0);
        assert!(p.busy(0.0));
        assert!(p.tick(0.1, false, false));
        assert_eq!(p.state.phase, Phase::Failed);
        assert_eq!(p.state.error.as_deref(), Some("decode failed"));
        assert!(
            backend
                .video_dropped
                .load(std::sync::atomic::Ordering::SeqCst),
            "decoder is dropped on async error"
        );
        assert!(
            !p.busy(0.1),
            "a failed player immediately settles to 0 Hz idle"
        );

        // Post-failure commands must not re-arm busy() or leave Phase::Failed.
        p.play(0.2);
        p.seek(1.0, 0.2);
        p.toggle(0.2);
        p.context(false, false, 0.2);
        assert!(!p.busy(0.2));
        assert_eq!(p.state.phase, Phase::Failed);
        assert!(!p.tick(0.3, false, false));
    }

    #[test]
    fn a_caption_track_chosen_while_the_video_loads_is_shown_once_it_is_ready() {
        let chosen = |track| {
            let ready = weft_platform::media::Poll {
                ready: true,
                position: 1.0,
                ..Default::default()
            };
            let backend = StubBackend::new(vec![Default::default(), ready], vec![]);
            let v = video().captions(
                "English",
                "en",
                "WEBVTT\n\n00:00.000 --> 00:02.000\nhello\n",
            );
            let mut p = Player::open(&backend, &v, 11, 0.0);
            p.tick(0.0, false, false);
            p.select_caption(track);
            assert_eq!(p.state.phase, Phase::Loading);
            p.tick(0.1, false, false);
            (p.state.caption, p.state.caption_text)
        };
        assert_eq!(chosen(Some(0)), (Some(0), Some("hello".to_string())));
        assert_eq!(chosen(Some(9)), (None, None), "there is no such track");
    }

    #[test]
    fn video_sanitizes_non_finite_and_negative_position_and_duration() {
        let backend = StubBackend::new(
            vec![
                weft_platform::media::Poll {
                    ready: true,
                    position: 1.5,
                    duration: Some(10.0),
                    ..Default::default()
                },
                weft_platform::media::Poll {
                    ready: true,
                    position: f64::NAN,
                    duration: Some(f64::NAN),
                    ..Default::default()
                },
                weft_platform::media::Poll {
                    ready: true,
                    position: -0.0005,
                    duration: Some(-2.0),
                    ..Default::default()
                },
                weft_platform::media::Poll {
                    ready: true,
                    position: f64::INFINITY,
                    duration: Some(f64::INFINITY),
                    ..Default::default()
                },
            ],
            vec![],
        );
        let mut p = Player::open(&backend, &video(), 10, 0.0);
        p.tick(0.0, false, false);
        assert_eq!(p.state.position, 1.5);
        assert_eq!(p.state.duration, Some(10.0));

        // NaN position falls back to previous finite position; NaN duration becomes None.
        p.tick(0.1, false, false);
        assert_eq!(p.state.position, 1.5);
        assert_eq!(p.state.duration, None);

        // Negative position (even smaller than 1ms) clamps to 0.0; negative duration becomes None.
        p.tick(0.2, false, false);
        assert_eq!(p.state.position, 0.0);
        assert_eq!(p.state.duration, None);

        // Infinite position and duration are sanitized.
        p.tick(0.3, false, false);
        assert_eq!(p.state.position, 0.0);
        assert_eq!(p.state.duration, None);

        // Seeking with non-finite or negative targets never produces negative/NaN positions.
        p.seek(f64::NAN, 0.4);
        assert_eq!(p.state.position, 0.0);
        p.seek(-3.0, 0.4);
        assert_eq!(p.state.position, 0.0);
        p.seek(f64::INFINITY, 0.4);
        assert_eq!(p.state.position, 0.0);
    }

    #[test]
    fn sound_slot_drops_player_on_async_error_and_sanitizes_remaining() {
        let backend = StubBackend::new(
            vec![],
            vec![
                // Poll during open: infinite duration must be sanitized to None.
                weft_platform::media::AudioPoll {
                    position: 0.0,
                    duration: Some(f64::INFINITY),
                    playing: false,
                    error: None,
                },
                // Huge finite duration + NaN position: remaining must be finite & safe for f32 Duration.
                weft_platform::media::AudioPoll {
                    position: f64::NAN,
                    duration: Some(1e40),
                    playing: true,
                    error: None,
                },
                // Negative position + NaN duration: sanitized to 0.0 and None.
                weft_platform::media::AudioPoll {
                    position: -0.5,
                    duration: Some(f64::NAN),
                    playing: true,
                    error: None,
                },
                // Async audio error: drops player and transitions to Failed.
                weft_platform::media::AudioPoll {
                    position: 0.0,
                    duration: Some(2.0),
                    playing: false,
                    error: Some("audio device lost".into()),
                },
            ],
        );
        let sound = super::super::Sound::from_bytes(Arc::<[u8]>::from(&b"x"[..]), "wav");
        let mut s = SoundSlot::open(&backend, &sound);
        assert_eq!(s.state.duration, None);
        assert_eq!(s.remaining(), None);

        s.play(0.0);
        assert!(s.tick(0.1));
        assert_eq!(s.state.position, 0.0);
        let rem = s.remaining().expect("finite capped remaining duration");
        assert!(rem.is_finite() && (0.0..=MAX_REMAINING).contains(&rem));
        let _ = std::time::Duration::from_secs_f32((rem + 0.02) as f32);

        assert!(s.tick(0.2));
        assert_eq!(s.state.position, 0.0);
        assert_eq!(s.state.duration, None);
        assert_eq!(s.remaining(), None);

        assert!(s.tick(0.3));
        assert_eq!(s.state.phase, SoundPhase::Failed);
        assert_eq!(s.state.error.as_deref(), Some("audio device lost"));
        assert!(
            backend
                .audio_dropped
                .load(std::sync::atomic::Ordering::SeqCst),
            "audio player is dropped on async error"
        );
        assert!(!s.is_playing());
        assert_eq!(s.remaining(), None);

        // Post-failure play/tick must not re-arm playing.
        s.play(0.4);
        assert!(!s.is_playing());
        assert_eq!(s.state.phase, SoundPhase::Failed);
        assert!(!s.tick(0.5));
        assert_eq!(s.remaining(), None);
    }
}
