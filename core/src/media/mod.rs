//! Video and audio: a `video` element that plays a file or a stream, sounds for the interface,
//! and the microphone with a level meter.
//!
//! A [`Video`] is a handle made once and kept in the app's state, as a [`Picture`](crate::Picture)
//! is; [`video`] makes the element for it. The first time a view shows it the
//! runtime opens it with the system's decoder (AVFoundation on macOS, Media Foundation on
//! Windows, the page's `<video>` on the web; Linux has none and the video is `Failed` with that
//! said) and the element draws each frame as it arrives: on macOS the frame stays where the
//! decoder wrote it and the GPU reads it from there. The app plays, pauses and seeks it through
//! `Act` (`video_play`, `video_pause`, `video_seek`, `video_set_volume`, …) and reads where it is
//! with [`Cx::video`](crate::Cx::video). A video that no view shows any longer is closed.
//!
//! - **Hidden and reduced motion.** A window that is hidden pauses the videos in it and plays them
//!   again when it is shown. A video marked [`autoplay`](Video::autoplay) does not start under
//!   reduced motion (the person starts it), and one that autoplayed is paused when reduced motion
//!   is turned on; a video the person started is theirs and plays on.
//! - **Captions.** Tracks the file carries come from the system where it offers them, and
//!   [`Video::captions`] adds a WebVTT file the app has; `Act::video_caption` chooses one and
//!   [`El::captions`](crate::El::captions) draws the words over the video.
//! - **Sounds.** A [`Sound`] is a short file played with `Act::sound_play`; it is opened, and
//!   made ready to start with no wait, by `Act::sound_preload` or the first play. Playing it again
//!   while it sounds starts it over.
//! - **The microphone.** `Act::record_start` asks for the person's leave if it has not been given,
//!   records, and `Act::record_stop` ends it; [`Runtime::on_recording`](crate::Runtime::on_recording)
//!   hears of the answer, the start and the recording. While one runs
//!   [`Cx::recorder`](crate::Cx::recorder) gives its level, 0 to 1, for a meter.
//!
//! A runtime with no window has no system behind it: its videos are colour bars, its sounds keep
//! time and its microphone hears what the test says, all on the runtime's clock
//! ([`RuntimeCore::fake_media`](crate::RuntimeCore::fake_media)).

mod element;
mod player;
pub(crate) mod vtt;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub use weft_platform::media::fake::{self, Captions, Clip, Fake};
pub use weft_platform::media::{
    Backend, CaptionTrack, MediaError, Permission as MicrophonePermission, Recorder, Recording,
    Source, format_time,
};

pub(crate) use element::VideoSpec;
pub use element::video;
pub(crate) use player::{Player, SoundSlot};

/// What a node that shows a video holds: the frame to draw, and how large the video is.
#[derive(Clone)]
pub(crate) struct Shown {
    pub frame: Option<Arc<weft_gfx::ImageData>>,
    pub size: Option<(u32, u32)>,
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// A caption file the app has for a video.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sidecar {
    pub label: String,
    pub language: Option<String>,
    pub cues: Vec<vtt::Cue>,
}

/// A video: where its bytes are, and how it starts. Make it once and keep it in the state: a new
/// one made at every run of the view is a new video to open. Clones are the same video.
#[derive(Clone)]
pub struct Video {
    pub(crate) id: u64,
    pub(crate) source: Source,
    pub(crate) looping: bool,
    pub(crate) muted: bool,
    pub(crate) volume: f32,
    pub(crate) autoplay: bool,
    pub(crate) sidecar: Arc<[Sidecar]>,
}

impl std::fmt::Debug for Video {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Video(#{})", self.id)
    }
}

impl PartialEq for Video {
    fn eq(&self, o: &Video) -> bool {
        self.id == o.id
    }
}

impl Video {
    fn new(source: Source) -> Video {
        Video {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            source,
            looping: false,
            muted: false,
            volume: 1.0,
            autoplay: false,
            sidecar: Arc::from(Vec::new()),
        }
    }

    /// The video in the file at `path`, opened when a view first shows it.
    pub fn from_file(path: impl AsRef<Path>) -> Video {
        Video::new(Source::File(path.as_ref().to_path_buf()))
    }

    /// The video at an address the system can stream (`https://…`).
    pub fn from_url(url: impl Into<String>) -> Video {
        Video::new(Source::Url(url.into()))
    }

    /// The video in these bytes, the contents of a file with this extension (`"mp4"`): the system
    /// chooses its decoder by the extension.
    pub fn from_bytes(bytes: impl Into<Arc<[u8]>>, extension: &str) -> Video {
        Video::new(Source::Bytes(bytes.into(), extension.to_string()))
    }

    /// Plays again from the start when it ends.
    pub fn looping(mut self, on: bool) -> Video {
        self.looping = on;
        self
    }

    /// Opens with the sound off.
    pub fn muted(mut self, on: bool) -> Video {
        self.muted = on;
        self
    }

    /// Opens at this volume, 0 to 1.
    pub fn volume(mut self, volume: f32) -> Video {
        self.volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// Starts playing by itself once it is ready, unless the person wants less motion.
    pub fn autoplay(mut self, on: bool) -> Video {
        self.autoplay = on;
        self
    }

    /// Adds a caption track from the text of a WebVTT file, after the tracks of the video's own.
    /// `language` is a language tag (`"en"`) or empty.
    pub fn captions(mut self, label: impl Into<String>, language: &str, webvtt: &str) -> Video {
        let mut all = self.sidecar.to_vec();
        all.push(Sidecar {
            label: label.into(),
            language: (!language.is_empty()).then(|| language.to_string()),
            cues: vtt::parse(webvtt),
        });
        self.sidecar = Arc::from(all);
        self
    }
}

/// Where a video is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Being opened: the decoder does not know the video yet.
    Loading,
    /// Ready, and not playing: at the start, or where it was paused.
    Paused,
    /// Currently playing.
    Playing,
    /// Played to its end and stopped there; `play` starts it again.
    Ended,
    /// It cannot be played: `VideoState::error` says why.
    Failed,
}

/// What the runtime knows of a video (`Cx::video`).
#[derive(Clone, Debug, PartialEq)]
pub struct VideoState {
    /// Current playback phase of the video.
    pub phase: Phase,
    /// Seconds from the start.
    pub position: f64,
    /// Seconds in all, once known.
    pub duration: Option<f64>,
    /// The size of a frame in px, once known.
    pub size: Option<(u32, u32)>,
    /// 0 to 1.
    pub volume: f32,
    /// Whether audio output is muted.
    pub muted: bool,
    /// Whether playback restarts automatically at the end.
    pub looping: bool,
    /// The caption tracks there are: the file's own, then the app's.
    pub captions: Vec<CaptionTrack>,
    /// The track chosen, an index into `captions`.
    pub caption: Option<usize>,
    /// The words of the caption to show now.
    pub caption_text: Option<String>,
    /// Why the video cannot be played.
    pub error: Option<String>,
    /// A frame has arrived: the element shows the video and not its poster.
    pub has_frame: bool,
}

impl VideoState {
    pub(crate) fn loading(video: &Video) -> VideoState {
        VideoState {
            phase: Phase::Loading,
            position: 0.0,
            duration: None,
            size: None,
            volume: video.volume,
            muted: video.muted,
            looping: video.looping,
            captions: Vec::new(),
            caption: None,
            caption_text: None,
            error: None,
            has_frame: false,
        }
    }

    /// Returns whether the video is currently playing.
    pub fn is_playing(&self) -> bool {
        self.phase == Phase::Playing
    }

    /// How far along it is, 0 to 1 (0 while the duration is unknown).
    pub fn progress(&self) -> f64 {
        match self.duration {
            Some(d) if d.is_finite() && d > 0.0 && self.position.is_finite() => {
                (self.position / d).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }
}

/// A short sound: a file the app plays with `Act::sound_play`. Make it once and keep it in the
/// state. Clones are the same sound.
#[derive(Clone)]
pub struct Sound {
    pub(crate) id: u64,
    pub(crate) source: Source,
}

impl std::fmt::Debug for Sound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sound(#{})", self.id)
    }
}

impl PartialEq for Sound {
    fn eq(&self, o: &Sound) -> bool {
        self.id == o.id
    }
}

impl Sound {
    fn new(source: Source) -> Sound {
        Sound {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            source,
        }
    }

    /// Creates a sound handle backed by a file path.
    pub fn from_file(path: impl AsRef<Path>) -> Sound {
        Sound::new(Source::File(path.as_ref().to_path_buf()))
    }

    /// Creates a sound handle backed by a URL.
    pub fn from_url(url: impl Into<String>) -> Sound {
        Sound::new(Source::Url(url.into()))
    }

    /// The sound in these bytes, the contents of a file with this extension (`"wav"`).
    pub fn from_bytes(bytes: impl Into<Arc<[u8]>>, extension: &str) -> Sound {
        Sound::new(Source::Bytes(bytes.into(), extension.to_string()))
    }

    /// The sound of a finished recording.
    pub fn from_recording(recording: &Recording) -> Sound {
        Sound::from_bytes(recording.data.clone(), &recording.extension)
    }
}

/// What a sound is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoundPhase {
    /// Not opened, or stopped.
    Idle,
    /// Currently playing.
    Playing,
    /// It could not be opened or played: `SoundState::error` says why.
    Failed,
}

/// What the runtime knows of a sound (`Cx::sound`).
#[derive(Clone, Debug, PartialEq)]
pub struct SoundState {
    /// Current playback phase of the sound.
    pub phase: SoundPhase,
    /// Seconds from the start of the sound.
    pub position: f64,
    /// Total duration in seconds, once known.
    pub duration: Option<f64>,
    /// Volume level from 0 to 1.
    pub volume: f32,
    /// Whether playback loops automatically.
    pub looping: bool,
    /// Error message when playback failed.
    pub error: Option<String>,
}

/// What the microphone and the recording are (`Cx::recorder`).
#[derive(Clone, Debug, PartialEq)]
pub struct RecorderState {
    /// What the person has said of the microphone.
    pub permission: MicrophonePermission,
    /// A recording is running.
    pub active: bool,
    /// How loud it is now, 0 to 1.
    pub level: f32,
    /// Seconds recorded.
    pub elapsed: f64,
    /// Why the last start failed.
    pub error: Option<String>,
}

impl Default for RecorderState {
    fn default() -> RecorderState {
        RecorderState {
            permission: MicrophonePermission::Undetermined,
            active: false,
            level: 0.0,
            elapsed: 0.0,
            error: None,
        }
    }
}

/// What `Runtime::on_recording` hears.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordingEvent {
    /// The person's answer when they were asked for the microphone, or what they had said.
    Permission(MicrophonePermission),
    /// The microphone is open and recording.
    Started,
    /// `record_stop`: the recording, as the bytes of a file.
    Finished(Recording),
    /// It did not start, or it broke: not allowed (`MediaError::Denied`), no microphone here
    /// (`Unsupported`), or what the system says.
    Failed(MediaError),
}

/// What a handler asked of a video.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum VideoCmd {
    Play,
    Pause,
    Toggle,
    Seek(f64),
    SeekBy(f64),
    Looping(bool),
    Volume(f32),
    Muted(bool),
    ToggleMuted,
    Caption(Option<usize>),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VideoCall {
    pub video: Video,
    pub cmd: VideoCmd,
}

/// What a handler asked of a sound.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SoundCmd {
    Play,
    Stop,
    Volume(f32),
    Looping(bool),
    Preload,
    Release,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SoundCall {
    pub sound: Sound,
    pub cmd: SoundCmd,
}

/// What a handler asked of the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordCmd {
    Start,
    Stop,
    Permission,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_volume_sanitizes_non_finite_and_clamps_range() {
        let base = Video::from_bytes(vec![0; 4], "mp4");
        assert_eq!(base.clone().volume(f32::NAN).volume, 1.0);
        assert_eq!(base.clone().volume(f32::INFINITY).volume, 1.0);
        assert_eq!(base.clone().volume(f32::NEG_INFINITY).volume, 1.0);
        assert_eq!(base.clone().volume(-0.5).volume, 0.0);
        assert_eq!(base.clone().volume(1.8).volume, 1.0);
        assert_eq!(base.clone().volume(0.35).volume, 0.35);
    }

    #[test]
    fn video_state_progress_is_always_finite_and_clamped() {
        let mut st = VideoState::loading(&Video::from_bytes(vec![0; 4], "mp4"));
        assert_eq!(st.progress(), 0.0);

        st.duration = Some(10.0);
        st.position = 2.5;
        assert_eq!(st.progress(), 0.25);

        st.position = -1.0;
        assert_eq!(st.progress(), 0.0);

        st.position = 15.0;
        assert_eq!(st.progress(), 1.0);

        // Non-finite position or duration must never yield NaN.
        st.position = f64::NAN;
        assert_eq!(st.progress(), 0.0);

        st.position = f64::INFINITY;
        assert_eq!(st.progress(), 0.0);

        st.duration = Some(f64::INFINITY);
        st.position = f64::INFINITY;
        assert_eq!(st.progress(), 0.0);

        st.duration = Some(f64::INFINITY);
        st.position = 5.0;
        assert_eq!(st.progress(), 0.0);

        st.duration = Some(f64::NAN);
        st.position = 5.0;
        assert_eq!(st.progress(), 0.0);

        st.duration = Some(0.0);
        st.position = 0.0;
        assert_eq!(st.progress(), 0.0);

        st.duration = Some(-5.0);
        st.position = 1.0;
        assert_eq!(st.progress(), 0.0);
    }
}
