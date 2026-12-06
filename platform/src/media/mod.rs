//! Video and audio of the system: decoding a video into frames the GPU can sample, playing a
//! sound, and recording from the microphone.
//!
//! What a program asks is a [`Backend`]: it opens a [`VideoDecoder`] or an [`AudioPlayer`] for a
//! [`Source`], asks for the microphone's permission and starts a [`Recorder`]. [`system`] is the
//! backend of the system the program runs on:
//!
//! | System | Video and audio | Microphone |
//! |---|---|---|
//! | macOS | AVFoundation: `AVPlayer` with a video output whose frames stay on the surfaces the decoder wrote (a Metal texture of each, no copy of the pixels), `AVAudioPlayer` | `AVAudioRecorder`, with the permission of `AVCaptureDevice` |
//! | Windows | Media Foundation: `IMFMediaEngine` plays video and sound; a frame is copied from the engine's surface into memory | WASAPI capture of the default device, read as PCM and kept as WAV |
//! | Linux | `Unsupported`: no media library is linked, so a program builds without one | `Unsupported` |
//! | a page | the page's `<video>` and `<audio>` elements; a frame goes to the GPU from the element itself | `getUserMedia`, read as PCM and kept as WAV |
//!
//! [`fake`] is a backend with no system behind it, driven by a clock the program gives: for
//! tests, scripts and headless runs. A decoder is not `Send`: it belongs to the thread of the
//! window, which polls it once for each frame it draws.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use weft_gfx::NativeTexture;

pub mod fake;
#[cfg(all(target_os = "macos", feature = "media"))]
mod mac;
#[cfg(any(
    not(feature = "media"),
    not(any(target_os = "macos", target_os = "windows", target_family = "wasm"))
))]
mod none;
#[cfg(all(target_family = "wasm", feature = "media"))]
mod web;
#[cfg(all(target_os = "windows", feature = "media"))]
mod win;

/// Where the bytes of a video or a sound are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A file.
    File(PathBuf),
    /// An address the system can stream (`https://…`).
    Url(String),
    /// The bytes of a file, with its extension (`"mp4"`, `"wav"`) for the systems that choose a
    /// decoder by it.
    Bytes(Arc<[u8]>, String),
}

impl Source {
    /// The extension of the file, or the one the bytes were given, without its dot, in lower case.
    pub fn extension(&self) -> Option<String> {
        match self {
            Source::File(p) => p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .filter(|e| !e.is_empty()),
            Source::Url(u) => {
                let without_qf = u.split(['?', '#']).next().unwrap_or(u);
                let path = match without_qf.split_once("://") {
                    Some((_, rest)) => rest.split_once('/')?.1,
                    None => without_qf,
                };
                let name = path.rsplit('/').next().unwrap_or(path);
                let (stem, ext) = name.rsplit_once('.')?;
                (!stem.is_empty() && !ext.is_empty()).then(|| ext.to_ascii_lowercase())
            }
            Source::Bytes(_, e) => {
                let ext = e.trim_start_matches('.');
                (!ext.is_empty()).then(|| ext.to_ascii_lowercase())
            }
        }
    }
}

/// Why a video or a sound was not opened, or stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaError {
    /// This system has no way to do it.
    Unsupported,
    /// The file or the address is not there.
    NotFound,
    /// The person did not allow it (the microphone).
    Denied,
    /// The system says why not: a format it cannot decode, a device that is gone.
    Failed(String),
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MediaError::Unsupported => f.write_str("this system cannot play or record media"),
            MediaError::NotFound => f.write_str("the file is not there"),
            MediaError::Denied => f.write_str("the person did not allow it"),
            MediaError::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for MediaError {}

/// Whether the person has let the program use the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    /// The person was not asked yet.
    Undetermined,
    /// The person allowed microphone access.
    Granted,
    /// The person denied microphone access.
    Denied,
    /// The system has no microphone to ask for, or the program cannot ask (a bundle with no
    /// usage description).
    Unsupported,
}

/// A caption track the system found in a video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionTrack {
    /// What the person is shown: the language or the name the file gives it.
    pub label: String,
    /// A language tag (`"en"`), when the file names one.
    pub language: Option<String>,
}

/// What a decoder knows of its video at a moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Poll {
    /// Seconds from the start.
    pub position: f64,
    /// Seconds in all; `None` while unknown (or a stream with no end).
    pub duration: Option<f64>,
    /// The size of a frame in px; `None` until the decoder knows it.
    pub size: Option<(u32, u32)>,
    /// The video can be played.
    pub ready: bool,
    /// The position reached the end and the decoder stopped there.
    pub ended: bool,
    /// Why the video cannot be played.
    pub error: Option<String>,
    /// The words of the caption on screen now, from the track chosen with `select_caption`.
    pub caption: Option<String>,
}

/// One frame of a video.
pub struct Frame {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Backing pixel data or native GPU surface.
    pub pixels: Pixels,
}

/// Where the pixels of a frame are.
pub enum Pixels {
    /// Red, green, blue, alpha, rows packed.
    Rgba(Vec<u8>),
    /// Blue, green, red, alpha, rows packed.
    Bgra(Vec<u8>),
    /// On the decoder's own surface; the GPU reads it from there.
    Native(Arc<dyn NativeTexture>),
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match &self.pixels {
            Pixels::Rgba(_) => "rgba",
            Pixels::Bgra(_) => "bgra",
            Pixels::Native(_) => "native",
        };
        write!(f, "Frame({}x{}, {kind})", self.width, self.height)
    }
}

/// A video being decoded. The decoder plays by itself once told to (the system has the clock);
/// the program polls it for where it is and for the frame to show.
///
/// `now` is the program's clock in seconds, which a decoder with a clock of its own ignores and
/// one that has none ([`fake`]) is moved by.
pub trait VideoDecoder {
    /// Starts or resumes playback at `now`.
    fn play(&mut self, now: f64);
    /// Pauses playback at `now`.
    fn pause(&mut self, now: f64);
    /// Moves to `seconds`, exactly; the frame there is delivered by the next `frame`.
    fn seek(&mut self, seconds: f64, now: f64);
    /// 0 to 1.
    fn set_volume(&mut self, volume: f32);
    /// Sets whether audio output is muted.
    fn set_muted(&mut self, muted: bool);
    /// Where the video is.
    fn poll(&mut self, now: f64) -> Poll;
    /// The frame for the position now, when it is not the one given last.
    fn frame(&mut self) -> Option<Frame>;
    /// The caption tracks the file has.
    fn captions(&self) -> Vec<CaptionTrack>;
    /// Chooses the track whose words `Poll::caption` gives, or none.
    fn select_caption(&mut self, track: Option<usize>);
}

/// What an audio player knows of its sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioPoll {
    /// Seconds from the start.
    pub position: f64,
    /// Total duration in seconds, or `None` while unknown.
    pub duration: Option<f64>,
    /// It is sounding now.
    pub playing: bool,
    /// Error message if playback failed.
    pub error: Option<String>,
}

/// A sound ready to play. `play` starts it from the beginning when it was stopped, and from where
/// it paused otherwise.
pub trait AudioPlayer {
    /// Starts or resumes playback at `now`.
    fn play(&mut self, now: f64);
    /// Pauses playback at `now`.
    fn pause(&mut self, now: f64);
    /// Stops it and goes back to the start.
    fn stop(&mut self);
    /// Sets output volume from 0 to 1.
    fn set_volume(&mut self, volume: f32);
    /// Plays again from the start when it ends.
    fn set_looping(&mut self, looping: bool);
    /// Polls playback position and state at `now`.
    fn poll(&mut self, now: f64) -> AudioPoll;
}

/// What a recording is: the bytes of a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    /// Encoded audio file bytes.
    pub data: Vec<u8>,
    /// The extension of the file the bytes are of (`"m4a"`, `"wav"`, `"webm"`).
    pub extension: String,
    /// Recorded duration in seconds.
    pub duration: f64,
}

/// The microphone, recording.
pub trait Recorder {
    /// How loud it is now, 0 (silence) to 1 (as loud as can be recorded).
    fn level(&mut self, now: f64) -> f32;
    /// Seconds recorded so far.
    fn elapsed(&mut self, now: f64) -> f64;
    /// Ends the recording and gives what was recorded.
    fn finish(self: Box<Self>, now: f64) -> Result<Recording, MediaError>;
}

/// What a system gives to play and record.
pub trait Backend {
    /// Opens a video decoder for `source`.
    fn open_video(&self, source: &Source) -> Result<Box<dyn VideoDecoder>, MediaError>;
    /// Opens an audio player for `source`.
    fn open_audio(&self, source: &Source) -> Result<Box<dyn AudioPlayer>, MediaError>;
    /// What the person has said of the microphone, without asking.
    fn microphone_permission(&self) -> Permission;
    /// Asks the person to allow the microphone if they were not asked (the system asks once);
    /// `done` is called with the answer, from any thread.
    fn request_microphone(&self, done: Box<dyn FnOnce(Permission) + Send>);
    /// Starts recording from the default microphone. `now` is the program's clock.
    fn start_recording(&self, now: f64) -> Result<Box<dyn Recorder>, MediaError>;
}

/// The backend of the system the program runs on.
pub fn system() -> Box<dyn Backend> {
    #[cfg(all(target_os = "macos", feature = "media"))]
    return Box::new(mac::Mac);
    #[cfg(all(target_os = "windows", feature = "media"))]
    return Box::new(win::Windows);
    #[cfg(all(target_family = "wasm", feature = "media"))]
    return Box::new(web::Page);
    #[cfg(any(
        not(feature = "media"),
        not(any(target_os = "macos", target_os = "windows", target_family = "wasm"))
    ))]
    return Box::new(none::Nothing);
}

/// The bytes of a WAV file of `samples`: one channel of 16-bit PCM at `rate` Hz. What a recorder
/// that reads the microphone as PCM keeps as its recording.
pub fn wav_16(rate: u32, samples: &[i16]) -> Vec<u8> {
    const MAX_SAMPLES: usize = ((u32::MAX - 36) / 2) as usize;
    let samples = &samples[..samples.len().min(MAX_SAMPLES)];
    let bytes = (samples.len() as u32) * 2;
    let mut out = Vec::with_capacity(44usize.saturating_add(bytes as usize));
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&rate.saturating_mul(2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// How loud `samples` (-1 to 1) are, 0 to 1: their RMS in decibels, from -60 dB (silence) to 0.
pub fn level_of(samples: &[f32]) -> f32 {
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for &s in samples {
        if s.is_nan() {
            continue;
        }
        let v = f64::from(s);
        sum += v * v;
        count += 1;
    }
    if count == 0 {
        return 0.0;
    }
    let mean = sum / count as f64;
    if mean.is_infinite() && mean.is_sign_positive() {
        return 1.0;
    }
    if !mean.is_finite() || mean <= 0.0 {
        return 0.0;
    }
    ((10.0 * mean.log10() + 60.0) / 60.0).clamp(0.0, 1.0) as f32
}

/// `seconds` as the clock of a player shows it: `1:05`, or `1:02:03` from an hour on; whole
/// seconds, rounded down (a clock that rounds up shows the end before it is there). Negative and
/// not-a-number times are `0:00`.
pub fn format_time(seconds: f64) -> String {
    let total = if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as u64
    } else {
        0
    };
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_is_shown_as_a_clock() {
        assert_eq!(format_time(0.0), "0:00");
        assert_eq!(format_time(5.99), "0:05");
        assert_eq!(format_time(65.0), "1:05");
        assert_eq!(format_time(3600.0), "1:00:00");
        assert_eq!(format_time(3723.4), "1:02:03");
        assert_eq!(format_time(-4.0), "0:00");
        assert_eq!(format_time(f64::NAN), "0:00");
        assert_eq!(format_time(f64::INFINITY), "0:00");
    }

    #[test]
    fn a_wav_has_its_header_and_its_samples() {
        let w = wav_16(16_000, &[0, 1, -1, i16::MAX]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 8);
        assert_eq!(w.len(), 44 + 8);
        assert_eq!(i16::from_le_bytes(w[48..50].try_into().unwrap()), -1);

        // Extreme sample rates saturate ByteRate instead of overflowing.
        let saturated = wav_16(u32::MAX, &[0, 1]);
        assert_eq!(
            u32::from_le_bytes(saturated[28..32].try_into().unwrap()),
            u32::MAX
        );
        assert_eq!(
            u32::from_le_bytes(saturated[4..8].try_into().unwrap()),
            36 + 4
        );
        assert_eq!(u32::from_le_bytes(saturated[40..44].try_into().unwrap()), 4);
        assert_eq!(saturated.len(), 44 + 4);
    }

    #[test]
    fn a_level_is_silence_at_minus_sixty_decibels_and_one_at_full_scale() {
        assert_eq!(level_of(&[]), 0.0);
        assert_eq!(level_of(&[0.0; 8]), 0.0);
        assert!((level_of(&[1.0, -1.0, 1.0, -1.0]) - 1.0).abs() < 1e-6);
        let half = level_of(&[0.1; 16]); // -20 dB
        assert!((half - 40.0 / 60.0).abs() < 1e-3, "{half}");
        assert_eq!(level_of(&[f32::NAN]), 0.0);
        assert_eq!(level_of(&[f32::NAN, f32::NAN]), 0.0);
        assert!((level_of(&[f32::NAN, 1.0]) - 1.0).abs() < 1e-6);
        assert_eq!(level_of(&[f32::INFINITY]), 1.0);
        assert_eq!(level_of(&[f32::NEG_INFINITY, 0.0]), 1.0);
        assert_eq!(level_of(&[f32::MAX, -f32::MAX]), 1.0);
        assert!(level_of(&[f32::MIN_POSITIVE]).is_finite());
    }

    #[test]
    fn a_source_knows_its_extension() {
        assert_eq!(
            Source::File("a/b/Clip.MP4".into()).extension().as_deref(),
            Some("mp4")
        );
        assert_eq!(Source::File("foo.".into()).extension(), None);
        assert_eq!(
            Source::Url("https://x.org/v/clip.webm?t=1#a".into())
                .extension()
                .as_deref(),
            Some("webm")
        );
        assert_eq!(Source::Url("https://example.com".into()).extension(), None);
        assert_eq!(
            Source::Url("https://example.com?q=clip.mp4".into()).extension(),
            None
        );
        assert_eq!(
            Source::Url("https://example.com#v/clip.mp4".into()).extension(),
            None
        );
        assert_eq!(Source::Url("https://example.com/".into()).extension(), None);
        assert_eq!(
            Source::Url("https://example.com/.hidden".into()).extension(),
            None
        );
        assert_eq!(
            Source::Url("https://example.com/clip.".into()).extension(),
            None
        );
        assert_eq!(
            Source::Url("/local/clip.MOV".into()).extension().as_deref(),
            Some("mov")
        );
        assert_eq!(
            Source::Bytes(Arc::from(&b""[..]), ".wav".into())
                .extension()
                .as_deref(),
            Some("wav")
        );
        assert_eq!(
            Source::Bytes(Arc::from(&b""[..]), "".into()).extension(),
            None
        );
        assert_eq!(
            Source::Bytes(Arc::from(&b""[..]), "...".into()).extension(),
            None
        );
        assert_eq!(Source::Url("https://x.org/stream".into()).extension(), None);
    }
}
