//! A media backend with no system behind it: videos that are a few colour bars, sounds that
//! only keep time, and a microphone whose level the test sets. It runs on the clock the program
//! passes to `poll`, so a script that advances its own time sees the same frames on every machine.
//!
//! A [`Fake`] is a handle: clones share what it holds, so a test keeps one, gives another to the
//! runtime, and then changes the permission, the level or what the next `open` does, and reads
//! what was played.

use std::cell::RefCell;
use std::rc::Rc;

use super::{
    AudioPlayer, AudioPoll, Backend, CaptionTrack, Frame, MediaError, Permission, Pixels, Poll,
    Recorder, Recording, Source, VideoDecoder,
};

/// One caption track of the clip: its name, and the cues as (from, to, words).
#[derive(Clone, Debug, PartialEq)]
pub struct Captions {
    /// Display name of the caption track.
    pub label: String,
    /// Optional language tag such as `"en"`.
    pub language: Option<String>,
    /// Timed caption cues as `(start_seconds, end_seconds, text)`.
    pub cues: Vec<(f64, f64, String)>,
}

/// What every video the fake opens is.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Total duration of the synthetic clip in seconds.
    pub duration: f64,
    /// Frame dimensions in pixels `(width, height)`.
    pub size: (u32, u32),
    /// Frame rate of the synthetic clip in frames per second.
    pub fps: f64,
    /// Caption tracks available on the synthetic clip.
    pub captions: Vec<Captions>,
}

impl Default for Clip {
    fn default() -> Clip {
        Clip {
            duration: 4.0,
            size: (64, 36),
            fps: 10.0,
            captions: Vec::new(),
        }
    }
}

#[derive(Default)]
struct State {
    clip: Clip,
    /// What a sound lasts, in seconds.
    sound: f64,
    permission: Option<Permission>,
    /// What the person answers when asked.
    answer: Option<Permission>,
    level: f32,
    /// The next `open_video` or `open_audio` fails with this.
    fail: Option<MediaError>,
    log: Vec<String>,
    asked: u32,
}

/// The fake backend. Cloning gives another handle to the same state.
#[derive(Clone)]
pub struct Fake {
    state: Rc<RefCell<State>>,
}

impl Default for Fake {
    fn default() -> Fake {
        Fake::new()
    }
}

impl Fake {
    /// A backend whose videos last 4 s at 10 frames a second, whose sounds last a quarter of a
    /// second, and whose person has not been asked about the microphone and will allow it.
    pub fn new() -> Fake {
        Fake {
            state: Rc::new(RefCell::new(State {
                sound: 0.25,
                permission: Some(Permission::Undetermined),
                answer: Some(Permission::Granted),
                ..State::default()
            })),
        }
    }

    /// The video every `open_video` gives from now on.
    pub fn set_clip(&self, clip: Clip) {
        self.state.borrow_mut().clip = clip;
    }

    /// How long the sounds opened from now on last.
    pub fn set_sound_length(&self, seconds: f64) {
        self.state.borrow_mut().sound = seconds;
    }

    /// What the person has said of the microphone.
    pub fn set_permission(&self, permission: Permission) {
        self.state.borrow_mut().permission = Some(permission);
    }

    /// What the person says when asked (and was not asked before).
    pub fn set_answer(&self, answer: Permission) {
        self.state.borrow_mut().answer = Some(answer);
    }

    /// How loud the microphone hears, 0 to 1.
    pub fn set_level(&self, level: f32) {
        self.state.borrow_mut().level = level;
    }

    /// The next video or sound that is opened fails with `error`.
    pub fn fail_next(&self, error: MediaError) {
        self.state.borrow_mut().fail = Some(error);
    }

    /// What was done, oldest first: `open-video`, `open-audio`, `audio-play`, `audio-stop`,
    /// `audio-volume 0.50`, `record`, and so on.
    pub fn calls(&self) -> Vec<String> {
        self.state.borrow().log.clone()
    }

    /// How often the person was asked for the microphone.
    pub fn asked(&self) -> u32 {
        self.state.borrow().asked
    }

    fn note(&self, line: impl Into<String>) {
        self.state.borrow_mut().log.push(line.into());
    }

    fn failing(&self) -> Result<(), MediaError> {
        match self.state.borrow_mut().fail.take() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

fn check(source: &Source) -> Result<(), MediaError> {
    match source {
        Source::Bytes(b, _) if b.is_empty() => Err(MediaError::Failed("no bytes".into())),
        Source::File(p) if !p.exists() => Err(MediaError::NotFound),
        _ => Ok(()),
    }
}

/// A clock that runs while it is told to and holds a position, which is all the fakes need.
#[derive(Clone, Copy, Debug, Default)]
struct Clock {
    position: f64,
    since: Option<f64>,
}

impl Clock {
    fn now_at(&self, now: f64) -> f64 {
        match self.since {
            Some(t) => self.position + (now - t).max(0.0),
            None => self.position,
        }
    }

    fn start(&mut self, now: f64) {
        if self.since.is_none() {
            self.since = Some(now);
        }
    }

    fn stop(&mut self, now: f64) {
        self.position = self.now_at(now);
        self.since = None;
    }
}

struct Video {
    fake: Fake,
    clip: Clip,
    clock: Clock,
    volume: f32,
    muted: bool,
    ended: bool,
    /// The position of the last poll, which the frame is cut at.
    at: f64,
    /// The frame number last given; a seek forgets it, to give the frame again.
    given: Option<u64>,
    caption: Option<usize>,
}

impl Video {
    fn index(&self, position: f64) -> u64 {
        (position * self.clip.fps).floor().max(0.0) as u64
    }
}

impl VideoDecoder for Video {
    fn play(&mut self, now: f64) {
        self.fake.note("video-play");
        if self.ended {
            self.clock.position = 0.0;
            self.ended = false;
            self.at = 0.0;
            self.given = None;
        }
        self.clock.start(now);
    }

    fn pause(&mut self, now: f64) {
        self.fake.note("video-pause");
        self.clock.stop(now);
    }

    fn seek(&mut self, seconds: f64, now: f64) {
        self.fake.note(format!("video-seek {seconds:.2}"));
        let end = if self.clip.duration.is_finite() {
            self.clip.duration.max(0.0)
        } else {
            0.0
        };
        let at = if seconds.is_finite() {
            seconds.clamp(0.0, end)
        } else {
            0.0
        };
        let running = self.clock.since.is_some();
        self.clock = Clock {
            position: at,
            since: running.then_some(now),
        };
        self.ended = false;
        self.at = at;
        self.given = None;
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
        self.fake.note(format!("video-volume {volume:.2}"));
    }

    fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        self.fake.note(format!("video-muted {muted}"));
    }

    fn poll(&mut self, now: f64) -> Poll {
        let mut position = self.clock.now_at(now);
        if position >= self.clip.duration && self.clock.since.is_some() {
            position = self.clip.duration;
            self.clock = Clock {
                position,
                since: None,
            };
            self.ended = true;
        }
        self.at = position;
        let caption = self
            .caption
            .and_then(|i| self.clip.captions.get(i))
            .and_then(|t| {
                t.cues
                    .iter()
                    .find(|(from, to, _)| (*from..*to).contains(&position))
            })
            .map(|(_, _, words)| words.clone());
        Poll {
            position,
            duration: Some(self.clip.duration),
            size: Some(self.clip.size),
            ready: true,
            ended: self.ended,
            error: None,
            caption,
        }
    }

    fn frame(&mut self) -> Option<Frame> {
        let index = self.index(self.at);
        if self.given == Some(index) {
            return None;
        }
        self.given = Some(index);
        let (w, h) = self.clip.size;
        let progress = if self.clip.duration.is_finite() && self.clip.duration > 0.0 {
            self.at / self.clip.duration
        } else {
            0.0
        };
        Some(Frame {
            width: w,
            height: h,
            pixels: Pixels::Rgba(bars(w, h, index, progress)),
        })
    }

    fn captions(&self) -> Vec<CaptionTrack> {
        self.clip
            .captions
            .iter()
            .map(|t| CaptionTrack {
                label: t.label.clone(),
                language: t.language.clone(),
            })
            .collect()
    }

    fn select_caption(&mut self, track: Option<usize>) {
        self.caption = track.filter(|&i| i < self.clip.captions.len());
    }
}

impl Backend for Fake {
    fn open_video(&self, source: &Source) -> Result<Box<dyn VideoDecoder>, MediaError> {
        self.failing()?;
        check(source)?;
        self.note("open-video");
        Ok(Box::new(Video {
            fake: self.clone(),
            clip: self.state.borrow().clip.clone(),
            clock: Clock::default(),
            volume: 1.0,
            muted: false,
            ended: false,
            at: 0.0,
            given: None,
            caption: None,
        }))
    }

    fn open_audio(&self, source: &Source) -> Result<Box<dyn AudioPlayer>, MediaError> {
        self.failing()?;
        check(source)?;
        self.note("open-audio");
        Ok(Box::new(Sound {
            fake: self.clone(),
            duration: self.state.borrow().sound,
            clock: Clock::default(),
            looping: false,
        }))
    }

    fn microphone_permission(&self) -> Permission {
        self.state
            .borrow()
            .permission
            .unwrap_or(Permission::Undetermined)
    }

    fn request_microphone(&self, done: Box<dyn FnOnce(Permission) + Send>) {
        let answer = {
            let mut s = self.state.borrow_mut();
            let now = s.permission.unwrap_or(Permission::Undetermined);
            if now == Permission::Undetermined {
                s.asked += 1;
                let a = s.answer.unwrap_or(Permission::Denied);
                s.permission = Some(a);
                a
            } else {
                now
            }
        };
        done(answer);
    }

    fn start_recording(&self, now: f64) -> Result<Box<dyn Recorder>, MediaError> {
        match self.microphone_permission() {
            Permission::Granted => {}
            Permission::Unsupported => return Err(MediaError::Unsupported),
            _ => return Err(MediaError::Denied),
        }
        self.note("record");
        Ok(Box::new(Mic {
            fake: self.clone(),
            began: now,
        }))
    }
}

struct Sound {
    fake: Fake,
    duration: f64,
    clock: Clock,
    looping: bool,
}

impl Sound {
    fn settle(&mut self, now: f64) -> bool {
        let at = self.clock.now_at(now);
        if self.clock.since.is_some() && at >= self.duration {
            if self.looping && self.duration > 0.0 {
                self.clock.position = 0.0;
                self.clock.since = Some(now - (at % self.duration));
                return true;
            }
            self.clock = Clock::default();
            return false;
        }
        self.clock.since.is_some()
    }
}

impl AudioPlayer for Sound {
    fn play(&mut self, now: f64) {
        self.fake.note("audio-play");
        // A sound played again while it sounds starts over.
        if self.settle(now) {
            self.clock = Clock::default();
        }
        self.clock.start(now);
    }

    fn pause(&mut self, now: f64) {
        self.fake.note("audio-pause");
        self.clock.stop(now);
    }

    fn stop(&mut self) {
        self.fake.note("audio-stop");
        self.clock = Clock::default();
    }

    fn set_volume(&mut self, volume: f32) {
        self.fake.note(format!("audio-volume {volume:.2}"));
    }

    fn set_looping(&mut self, looping: bool) {
        self.looping = looping;
    }

    fn poll(&mut self, now: f64) -> AudioPoll {
        let playing = self.settle(now);
        AudioPoll {
            position: self.clock.now_at(now).min(self.duration),
            duration: Some(self.duration),
            playing,
            error: None,
        }
    }
}

struct Mic {
    fake: Fake,
    began: f64,
}

impl Recorder for Mic {
    fn level(&mut self, _now: f64) -> f32 {
        let level = self.fake.state.borrow().level;
        if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn elapsed(&mut self, now: f64) -> f64 {
        let dt = now - self.began;
        if dt.is_finite() { dt.max(0.0) } else { 0.0 }
    }

    fn finish(self: Box<Self>, now: f64) -> Result<Recording, MediaError> {
        self.fake.note("record-finish");
        let dt = now - self.began;
        let seconds = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        Ok(Recording {
            data: silence_wav(seconds),
            extension: "wav".into(),
            duration: seconds,
        })
    }
}

/// Cap synthetic silence WAV output at 10 minutes (4.8 MiB) so `36 + samples` cannot overflow
/// and pathological durations cannot OOM.
const MAX_SILENCE_SECONDS: f64 = 600.0;
const MAX_SILENCE_SAMPLES: u32 = 8000 * 600;

/// Cap synthetic colour-bar frame allocations at 64 MiB (16M RGBA pixels).
const MAX_BARS_BYTES: usize = 64 * 1024 * 1024;

/// A WAV of `seconds` of silence, 8 kHz, 8 bits, one channel.
fn silence_wav(seconds: f64) -> Vec<u8> {
    const RATE: u32 = 8000;
    let samples = if seconds.is_finite() && seconds > 0.0 {
        (seconds.min(MAX_SILENCE_SECONDS) * f64::from(RATE))
            .round()
            .min(f64::from(MAX_SILENCE_SAMPLES)) as u32
    } else {
        0
    };
    let mut out = Vec::with_capacity(44 + samples as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + samples).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&samples.to_le_bytes());
    out.resize(44 + samples as usize, 128);
    out
}

/// The colour bars of frame `index` of a clip `w` x `h`: eight bars whose colours turn with
/// the frame, and a white line that grows along the bottom with the position.
pub fn bars(w: u32, h: u32, index: u64, progress: f64) -> Vec<u8> {
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let Some(len) = (w as usize)
        .checked_mul(h as usize)
        .and_then(|px| px.checked_mul(4))
        .filter(|&bytes| bytes <= MAX_BARS_BYTES)
    else {
        return Vec::new();
    };
    let mut px = vec![255u8; len];
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let line = (f64::from(w) * p).round() as u32;
    let phase = (index % 24) * 15;
    for y in 0..h {
        let bottom_bar = h.saturating_sub(y) <= 4;
        let row_offset = y as usize * w as usize;
        for x in 0..w {
            let bar = u64::from(x) * 8 / u64::from(w);
            let hue = ((bar * 45 + phase) % 360) as f32;
            let (r, g, b) = if bottom_bar {
                if x < line {
                    (255, 255, 255)
                } else {
                    (24, 24, 28)
                }
            } else {
                hsv(hue)
            };
            let i = (row_offset + x as usize) * 4;
            px[i..i + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    px
}

fn hsv(hue: f32) -> (u8, u8, u8) {
    let h = hue / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    let c = |v: f32| (v * 200.0 + 40.0) as u8;
    (c(r), c(g), c(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes() -> Source {
        Source::Bytes(Arc::from(&b"x"[..]), "mp4".into())
    }
    use std::sync::Arc;

    #[test]
    fn a_video_plays_on_the_clock_it_is_given_and_ends() {
        let fake = Fake::new();
        let mut v = fake.open_video(&bytes()).unwrap();
        v.play(10.0);
        assert_eq!(v.poll(11.5).position, 1.5);
        let p = v.poll(20.0);
        assert!(p.ended);
        assert_eq!(p.position, 4.0);
        // Playing an ended video starts it again.
        v.play(20.0);
        assert!(!v.poll(20.5).ended);
        assert_eq!(v.poll(20.5).position, 0.5);
    }

    #[test]
    fn the_microphone_asks_once() {
        let fake = Fake::new();
        fake.set_answer(Permission::Denied);
        let got = Arc::new(std::sync::Mutex::new(Vec::new()));
        for _ in 0..2 {
            let got = Arc::clone(&got);
            fake.request_microphone(Box::new(move |p| got.lock().unwrap().push(p)));
        }
        assert_eq!(
            *got.lock().unwrap(),
            [Permission::Denied, Permission::Denied]
        );
        assert_eq!(fake.asked(), 1);
        assert!(matches!(fake.start_recording(0.0), Err(MediaError::Denied)));
    }

    #[test]
    fn bars_make_a_frame_of_the_size_asked() {
        let px = bars(16, 9, 3, 0.5);
        assert_eq!(px.len(), 16 * 9 * 4);
        assert!(px.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn seek_handles_negative_nan_duration_and_non_finite_seconds() {
        for duration in [-5.0, f64::NAN, f64::NEG_INFINITY, f64::INFINITY] {
            let fake = Fake::new();
            fake.set_clip(Clip {
                duration,
                ..Clip::default()
            });
            let mut v = fake.open_video(&bytes()).unwrap();
            v.seek(1.0, 0.0);
            assert_eq!(v.poll(0.0).position, 0.0);
            v.seek(f64::NAN, 0.0);
            assert_eq!(v.poll(0.0).position, 0.0);
            v.seek(f64::INFINITY, 0.0);
            assert_eq!(v.poll(0.0).position, 0.0);
        }

        let fake = Fake::new();
        let mut v = fake.open_video(&bytes()).unwrap();
        v.seek(f64::NAN, 0.0);
        assert_eq!(v.poll(0.0).position, 0.0);
        v.seek(f64::INFINITY, 0.0);
        assert_eq!(v.poll(0.0).position, 0.0);
        v.seek(-2.0, 0.0);
        assert_eq!(v.poll(0.0).position, 0.0);
    }

    #[test]
    fn silence_wav_handles_non_finite_negative_and_huge_durations() {
        for bad in [-1.0, 0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let wav = silence_wav(bad);
            assert_eq!(wav.len(), 44);
            assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36);
            assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 0);
        }

        let capped = silence_wav(1e12);
        assert_eq!(capped.len(), 44 + MAX_SILENCE_SAMPLES as usize);
        assert_eq!(
            u32::from_le_bytes(capped[4..8].try_into().unwrap()),
            36 + MAX_SILENCE_SAMPLES
        );
        assert_eq!(
            u32::from_le_bytes(capped[40..44].try_into().unwrap()),
            MAX_SILENCE_SAMPLES
        );
    }

    #[test]
    fn bars_rejects_zero_overflow_and_huge_dimensions() {
        assert!(bars(0, 10, 0, 0.5).is_empty());
        assert!(bars(10, 0, 0, 0.5).is_empty());
        assert!(bars(u32::MAX, u32::MAX, 0, 0.5).is_empty());
        assert!(bars(100_000, 100_000, 0, 0.5).is_empty());
        assert_eq!(bars(4, 4, u64::MAX, f64::NAN).len(), 4 * 4 * 4);
    }

    #[test]
    fn mic_level_guards_non_finite_values() {
        let fake = Fake::new();
        fake.set_permission(Permission::Granted);
        fake.set_level(f32::NAN);
        let mut rec = fake.start_recording(0.0).unwrap();
        assert_eq!(rec.level(0.0), 0.0);
        fake.set_level(f32::INFINITY);
        assert_eq!(rec.level(0.0), 0.0);
    }
}
