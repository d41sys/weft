//! Video, sound and the microphone in the runtime: opening what the views show, doing what the
//! handlers asked, asking the decoders where they are as time passes, and telling the views that
//! asked.
//!
//! A runtime with no window has no system behind it and uses the fake backend, which runs on the
//! runtime's own clock; `use_system_shell` (which `run` does) switches to the system's.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::{Runtime, RuntimeCore};
use crate::act::Act;
use crate::cx::{MediaAsk, MediaView};
use crate::el::{AnyState, downcast_mut};
use crate::media::{
    Backend, Fake, MediaError, MicrophonePermission, Player, RecorderState, RecordingEvent, Shown,
    SoundCall, SoundCmd, SoundSlot, VideoCall, VideoCmd, fake,
};
use crate::shell::Event;

/// A position the view is not run again for: a thirtieth of a second.
const POSITION_STEP: f64 = 1.0 / 30.0;

/// A change of level a view is not run again for.
const LEVEL_STEP: f32 = 0.01;

pub(crate) type RecordingHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &RecordingEvent)>;

/// What the runtime keeps of video, sound and the microphone.
pub(crate) struct Media {
    backend: Box<dyn Backend>,
    /// The fake backend's handle while the runtime has no system.
    fake: Option<Fake>,
    videos: HashMap<u64, Player>,
    sounds: HashMap<u64, SoundSlot>,
    recorder: Option<Box<dyn crate::media::Recorder>>,
    pub rec: RecorderState,
    on_recording: Option<RecordingHandler>,
    /// A start was asked while the person had not been asked: it goes on when they answer.
    start_after: bool,
    /// The window is being taken away: nothing starts to play or to record.
    pub(super) gone: bool,
    /// A microphone permission prompt is already in flight.
    asking_permission: bool,
    /// What the view asked, and was told.
    pub asks: Vec<MediaAsk>,
}

impl Media {
    pub(crate) fn new() -> Media {
        let fake = Fake::new();
        Media {
            backend: Box::new(fake.clone()),
            fake: Some(fake),
            videos: HashMap::new(),
            sounds: HashMap::new(),
            recorder: None,
            rec: RecorderState::default(),
            on_recording: None,
            start_after: false,
            gone: false,
            asking_permission: false,
            asks: Vec::new(),
        }
    }
}

/// Whether `s` matches the state a view sees for a video that is not open.
fn video_is_unloaded(s: &crate::media::VideoState) -> bool {
    s.phase == crate::media::Phase::Loading
        && s.position == 0.0
        && s.duration.is_none()
        && s.size.is_none()
        && s.captions.is_empty()
        && s.caption.is_none()
        && s.caption_text.is_none()
        && s.error.is_none()
        && !s.has_frame
}

/// The state a view sees for a sound that is not open.
fn sound_unloaded() -> crate::media::SoundState {
    crate::media::SoundState {
        phase: crate::media::SoundPhase::Idle,
        position: 0.0,
        duration: None,
        volume: 1.0,
        looping: false,
        error: None,
    }
}

/// Whether the view that was told `old` is told something else by `new`.
fn video_differs(old: &crate::media::VideoState, new: &crate::media::VideoState) -> bool {
    let mut a = old.clone();
    a.position = new.position;
    a != *new || (old.position - new.position).abs() >= POSITION_STEP
}

fn recorder_differs(old: &RecorderState, new: &RecorderState) -> bool {
    let mut a = old.clone();
    a.level = new.level;
    a.elapsed = new.elapsed;
    a != *new
        || (old.level - new.level).abs() >= LEVEL_STEP
        || (new.active && (old.elapsed - new.elapsed).abs() >= 0.1)
}

impl<S: 'static> Runtime<S> {
    // ---- What the app sets up ----

    /// Sets what is done with what the microphone does: the person's answer, the start, the
    /// finished recording, a failure.
    pub fn on_recording(&mut self, handler: impl Fn(&mut S, &mut Act, &RecordingEvent) + 'static) {
        self.core.media.on_recording = Some(Rc::new(move |s, a, ev| {
            handler(downcast_mut::<S>(s), a, ev)
        }));
    }
}

impl RuntimeCore {
    /// The fake backend of a runtime with no window: change what its videos are, what the person
    /// says of the microphone, how loud it hears, and read what was played. `None` when the
    /// runtime uses the system's.
    pub fn fake_media(&self) -> Option<&Fake> {
        self.media.fake.as_ref()
    }

    /// Plays and records through `backend` (a test's own).
    pub fn use_media_backend(&mut self, backend: Box<dyn Backend>) {
        self.media.backend = backend;
        self.media.fake = None;
    }

    /// Plays and records through the system.
    pub(crate) fn use_system_media(&mut self) {
        self.media.backend = weft_platform::media::system();
        self.media.fake = None;
    }

    // ---- What the views see ----

    /// What the views are told of videos, sounds and the microphone.
    pub(super) fn media_snapshot(&self) -> MediaView {
        MediaView {
            videos: self
                .media
                .videos
                .iter()
                .map(|(id, p)| (*id, p.state.clone()))
                .collect(),
            sounds: self
                .media
                .sounds
                .iter()
                .map(|(id, s)| (*id, s.state.clone()))
                .collect(),
            recorder: self.media.rec.clone(),
        }
    }

    /// The state of the video `video`, for a test: `None` while nothing has opened it.
    pub fn video_state(&self, video: &crate::media::Video) -> Option<crate::media::VideoState> {
        self.media.videos.get(&video.id).map(|p| p.state.clone())
    }

    /// What the sound `sound` is doing, for a test: `None` while nothing has opened it.
    pub fn sound_state(&self, sound: &crate::media::Sound) -> Option<crate::media::SoundState> {
        self.media.sounds.get(&sound.id).map(|s| s.state.clone())
    }

    /// The microphone and the recording, for a test.
    pub fn recorder_state(&self) -> RecorderState {
        self.media.rec.clone()
    }

    /// The videos views show, opened, and the ones no view shows now closed; each node that
    /// shows one is given its frame and its size. Run when the layout is made again.
    pub(super) fn sync_videos(&mut self) {
        let now = self.clock;
        let mut shown: Vec<crate::media::Video> = Vec::new();
        for &i in &self.pictured {
            if self.is_leaving(i) {
                continue;
            }
            if let Some(spec) = self.nodes[i].props.video.as_deref()
                && !shown.iter().any(|v| v.id == spec.video.id)
            {
                shown.push(spec.video.clone());
            }
        }
        for v in &shown {
            let (reduced, hidden) = (self.reduced, self.hidden);
            let backend = &*self.media.backend;
            let player = self
                .media
                .videos
                .entry(v.id)
                .or_insert_with(|| Player::open(backend, v, v.id, now));
            if !player.shown {
                player.shown = true;
                player.context(reduced, hidden, now);
            }
        }
        // A video a node showed and no node shows now is closed; one the app opened and no view
        // ever showed is the app's to close.
        self.media
            .videos
            .retain(|id, p| !p.shown || shown.iter().any(|v| v.id == *id));
        self.refresh_videos();
    }

    /// Gives each node that shows a video the frame and size the player has.
    pub(super) fn refresh_videos(&mut self) {
        let mut dirty = Vec::new();
        for &i in &self.pictured {
            let n = &mut self.nodes[i];
            let next = n
                .props
                .video
                .as_deref()
                .and_then(|s| self.media.videos.get(&s.video.id))
                .map(|p| Shown {
                    frame: p.frame().cloned(),
                    size: p.state.size,
                });
            let had = n.video.is_some();
            let has = next.is_some();
            n.video = next;
            if had || has {
                dirty.push(i);
            }
        }
        for i in dirty {
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
    }

    // ---- What the handlers asked ----

    fn player(&mut self, video: &crate::media::Video) -> &mut Player {
        let now = self.clock;
        let backend = &*self.media.backend;
        self.media
            .videos
            .entry(video.id)
            .or_insert_with(|| Player::open(backend, video, video.id, now))
    }

    pub(super) fn video_asked(&mut self, call: VideoCall) {
        let now = self.clock;
        if call.cmd == VideoCmd::Close {
            if self.media.videos.remove(&call.video.id).is_some() {
                let unloaded = crate::media::VideoState::loading(&call.video);
                let closed_differs = self.media.asks.iter().any(|a| match a {
                    MediaAsk::Video(id, old) => {
                        *id == call.video.id && video_differs(old, &unloaded)
                    }
                    _ => false,
                });
                if closed_differs {
                    self.view_asked();
                }
            }
            self.media_changed();
            return;
        }
        if self.media.gone && matches!(call.cmd, VideoCmd::Play | VideoCmd::Toggle) {
            return;
        }
        let (reduced, hidden) = (self.reduced, self.hidden);
        let opened = self.media.videos.contains_key(&call.video.id);
        let p = self.player(&call.video);
        let size = p.state.size;
        if !opened {
            // The first thing known of the video: how it is opened is the first poll's.
            p.tick(now, reduced, hidden);
        }
        match call.cmd {
            VideoCmd::Play => p.play(now),
            VideoCmd::Pause => p.pause(now),
            VideoCmd::Toggle => p.toggle(now),
            VideoCmd::Seek(t) => p.seek(t, now),
            VideoCmd::SeekBy(d) => {
                let to = p.state.position + d;
                p.seek(to, now);
            }
            VideoCmd::Looping(on) => p.set_looping(on),
            VideoCmd::Volume(v) => p.set_volume(v),
            VideoCmd::Muted(on) => p.set_muted(on),
            VideoCmd::ToggleMuted => {
                let on = !p.state.muted;
                p.set_muted(on);
            }
            VideoCmd::Caption(t) => p.select_caption(t),
            VideoCmd::Close => {}
        }
        // The frame a seek asks for may be there already.
        p.tick(now, reduced, hidden);
        let sized = p.state.size != size;
        self.refresh_videos();
        self.list = None;
        if sized {
            self.layout_stale = true;
            self.probe_stale = true;
        }
        self.media_changed();
    }

    pub(super) fn sound_asked(&mut self, call: SoundCall) {
        let now = self.clock;
        if call.cmd == SoundCmd::Release {
            if let Some(mut s) = self.media.sounds.remove(&call.sound.id) {
                s.stop();
            }
            self.media_changed();
            return;
        }
        if self.media.gone && call.cmd == SoundCmd::Play {
            return;
        }
        let backend = &*self.media.backend;
        let slot = self
            .media
            .sounds
            .entry(call.sound.id)
            .or_insert_with(|| SoundSlot::open(backend, &call.sound));
        match call.cmd {
            SoundCmd::Play => slot.play(now),
            SoundCmd::Stop => slot.stop(),
            SoundCmd::Volume(v) => slot.set_volume(v),
            SoundCmd::Looping(on) => slot.set_looping(on),
            SoundCmd::Preload | SoundCmd::Release => {}
        }
        self.media_changed();
    }

    pub(super) fn stop_sounds(&mut self) {
        for s in self.media.sounds.values_mut() {
            s.stop();
        }
        self.media_changed();
    }

    /// Pauses the videos, stops the sounds and ends the recording, one that waits for the
    /// person's answer too. Does nothing the second time.
    pub(super) fn stop_media(&mut self) {
        let now = self.clock;
        for player in self.media.videos.values_mut() {
            player.pause(now);
        }
        self.stop_sounds();
        self.stop_recording();
    }

    // ---- The microphone ----

    fn recording_event(&self, event: RecordingEvent) {
        self.shell.events.send(Event::Recording(event));
    }

    pub(super) fn record_asked(&mut self, cmd: crate::media::RecordCmd) {
        use crate::media::RecordCmd;
        match cmd {
            RecordCmd::Stop => self.stop_recording(),
            RecordCmd::Start if self.media.gone => {}
            RecordCmd::Start | RecordCmd::Permission => {
                if cmd == RecordCmd::Start && self.media.recorder.is_some() {
                    return;
                }
                let start = cmd == RecordCmd::Start;
                if self.media.asking_permission {
                    self.media.start_after |= start;
                    return;
                }
                match self.media.backend.microphone_permission() {
                    MicrophonePermission::Undetermined => {
                        self.media.asking_permission = true;
                        self.media.start_after |= start;
                        let events = Arc::clone(&self.shell.events);
                        self.media.backend.request_microphone(Box::new(move |p| {
                            events.send(Event::Microphone(p));
                        }));
                    }
                    p => self.microphone_answered(p, start),
                }
            }
        }
    }

    /// The person's answer (or what they had said): remembered, told, and a start that waited for
    /// it goes on when it is yes.
    pub(super) fn microphone_answered(&mut self, p: MicrophonePermission, start: bool) {
        self.media.asking_permission = false;
        self.media.rec.permission = p;
        self.recording_event(RecordingEvent::Permission(p));
        let start = start || std::mem::take(&mut self.media.start_after);
        if start {
            match p {
                MicrophonePermission::Granted => self.begin_recording(),
                MicrophonePermission::Unsupported => {
                    self.media.rec.error = Some(MediaError::Unsupported.to_string());
                    self.recording_event(RecordingEvent::Failed(MediaError::Unsupported));
                }
                _ => {
                    self.media.rec.error = Some(MediaError::Denied.to_string());
                    self.recording_event(RecordingEvent::Failed(MediaError::Denied));
                }
            }
        }
        self.media_changed();
    }

    fn begin_recording(&mut self) {
        match self.media.backend.start_recording(self.clock) {
            Ok(r) => {
                self.media.recorder = Some(r);
                self.media.rec.active = true;
                self.media.rec.level = 0.0;
                self.media.rec.elapsed = 0.0;
                self.media.rec.error = None;
                self.recording_event(RecordingEvent::Started);
            }
            Err(e) => {
                self.media.rec.error = Some(e.to_string());
                self.recording_event(RecordingEvent::Failed(e));
            }
        }
    }

    /// Ends the recording, or the start that waits for the person's answer.
    fn stop_recording(&mut self) {
        self.media.start_after = false;
        let Some(r) = self.media.recorder.take() else {
            return;
        };
        self.media.rec.active = false;
        self.media.rec.level = 0.0;
        match r.finish(self.clock) {
            Ok(recording) => self.recording_event(RecordingEvent::Finished(recording)),
            Err(e) => {
                self.media.rec.error = Some(e.to_string());
                self.recording_event(RecordingEvent::Failed(e));
            }
        }
        self.media_changed();
    }

    /// Hands a recording event to the app's handler, on the thread of the view.
    pub(super) fn deliver_recording(&mut self, event: RecordingEvent) {
        if let Some(handler) = self.media.on_recording.clone() {
            self.act(|s, a| handler(s, a, &event));
        }
    }

    // ---- Time ----

    /// Whether anything of media asks for frames: a video that plays or is being opened or moved,
    /// a recording whose level is read.
    pub(super) fn media_busy(&self) -> bool {
        !self.hidden
            && (self
                .media
                .videos
                .values()
                .any(|p| p.shown && p.busy(self.clock))
                || self.media.recorder.is_some())
    }

    /// Whether a video is still being opened or moved and is not playing: a video that plays does
    /// not come to rest, as a motion that repeats does not.
    pub(super) fn media_settling(&self) -> bool {
        !self.hidden
            && self.media.videos.values().any(|p| {
                p.shown && p.busy(self.clock) && p.state.phase != crate::media::Phase::Playing
            })
    }

    /// Seconds until a sound that sounds ends, for a window that sleeps to wake at; `None` when
    /// none sounds.
    pub fn media_delay(&self) -> Option<f32> {
        self.media
            .sounds
            .values()
            .filter_map(SoundSlot::remaining)
            .reduce(f64::min)
            .map(|s| (s + 0.02) as f32)
    }

    /// Asks the decoders where they are, now the clock has moved: the frames that arrived are
    /// drawn, the state that changed is told to the views that asked.
    pub(super) fn advance_media(&mut self) {
        let (now, reduced, hidden) = (self.clock, self.reduced, self.hidden);
        let mut frames = false;
        let mut sized = false;
        for p in self.media.videos.values_mut() {
            if !hidden && p.busy(now) {
                let size = p.state.size;
                frames |= p.tick(now, reduced, hidden);
                sized |= p.state.size != size;
            }
        }
        for s in self.media.sounds.values_mut() {
            frames |= s.tick(now);
        }
        if let Some(r) = self.media.recorder.as_mut() {
            self.media.rec.level = r.level(now);
            self.media.rec.elapsed = r.elapsed(now);
        }
        if frames {
            self.refresh_videos();
            self.list = None;
        }
        if sized {
            self.layout_stale = true;
            self.probe_stale = true;
        }
        self.media_changed();
    }

    /// The window is hidden or shown, or reduced motion changed: what plays is held or let go.
    pub(super) fn media_context(&mut self) {
        let (now, reduced, hidden) = (self.clock, self.reduced, self.hidden);
        for p in self.media.videos.values_mut() {
            p.context(reduced, hidden, now);
        }
        self.media_changed();
    }

    /// The view runs again when what it asked about media is not what it was told.
    pub(super) fn media_changed(&mut self) {
        let differs = self.media.asks.iter().any(|a| match a {
            MediaAsk::Video(id, old) => match self.media.videos.get(id) {
                Some(p) => video_differs(old, &p.state),
                None => !video_is_unloaded(old),
            },
            MediaAsk::Caption(id, old) => match self.media.videos.get(id) {
                Some(p) => p.state.caption_text != *old,
                None => old.is_some(),
            },
            MediaAsk::Sound(id, old) => match self.media.sounds.get(id) {
                Some(s) => s.state != *old,
                None => *old != sound_unloaded(),
            },
            MediaAsk::Recorder(old) => recorder_differs(old, &self.media.rec),
        });
        if differs {
            self.view_asked();
        }
    }

    /// The scripted `media-clip` step: what the fake's videos are.
    pub(crate) fn fake_clip(&self, clip: fake::Clip) -> bool {
        match &self.media.fake {
            Some(f) => {
                f.set_clip(clip);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use weft_platform::media::{AudioPlayer, Backend, Source, VideoDecoder};

    use crate::media::{Fake, MediaError, MicrophonePermission, Recorder, RecordingEvent};
    use crate::{Cx, El, Runtime, col};

    type MicCallback = Box<dyn FnOnce(MicrophonePermission) + Send>;

    struct AsyncMicBackend {
        fake: Fake,
        permission: Arc<Mutex<MicrophonePermission>>,
        asked: Arc<AtomicUsize>,
        pending: Arc<Mutex<Vec<MicCallback>>>,
    }

    impl Backend for AsyncMicBackend {
        fn open_video(&self, source: &Source) -> Result<Box<dyn VideoDecoder>, MediaError> {
            self.fake.open_video(source)
        }

        fn open_audio(&self, source: &Source) -> Result<Box<dyn AudioPlayer>, MediaError> {
            self.fake.open_audio(source)
        }

        fn microphone_permission(&self) -> MicrophonePermission {
            *self.permission.lock().unwrap()
        }

        fn request_microphone(&self, done: MicCallback) {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.pending.lock().unwrap().push(done);
        }

        fn start_recording(&self, now: f64) -> Result<Box<dyn Recorder>, MediaError> {
            self.fake.start_recording(now)
        }
    }

    #[test]
    fn concurrent_record_start_coalesces_async_microphone_prompt() {
        let fake = Fake::new();
        let permission = Arc::new(Mutex::new(MicrophonePermission::Undetermined));
        let asked = Arc::new(AtomicUsize::new(0));
        let pending: Arc<Mutex<Vec<MicCallback>>> = Arc::new(Mutex::new(Vec::new()));
        let backend = AsyncMicBackend {
            fake: fake.clone(),
            permission: Arc::clone(&permission),
            asked: Arc::clone(&asked),
            pending: Arc::clone(&pending),
        };

        let mut rt = Runtime::new(
            Vec::<String>::new(),
            |_: &Vec<String>, _: &Cx| -> El<Vec<String>> { col() },
            (100.0, 100.0),
            1.0,
            false,
        );
        rt.use_media_backend(Box::new(backend));
        rt.on_recording(|log, _, ev| {
            log.push(match ev {
                RecordingEvent::Permission(p) => format!("permission {p:?}"),
                RecordingEvent::Started => "started".into(),
                RecordingEvent::Finished(_) => "finished".into(),
                RecordingEvent::Failed(e) => format!("failed {e:?}"),
            });
        });

        // Two duplicate starts + a permission ask while permission is still Undetermined
        // must coalesce into a single request_microphone call.
        rt.update(|_, a| {
            a.record_start();
            a.record_start();
            a.request_microphone();
        });
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert_eq!(pending.lock().unwrap().len(), 1);
        assert!(!rt.recorder_state().active);

        // Answering the single prompt clears asking_permission and starts recording once.
        fake.set_permission(MicrophonePermission::Granted);
        *permission.lock().unwrap() = MicrophonePermission::Granted;
        let done = pending.lock().unwrap().pop().unwrap();
        done(MicrophonePermission::Granted);
        rt.advance(0.05);
        rt.advance(0.05);
        assert_eq!(*rt.state(), ["permission Granted", "started"]);
        assert!(rt.recorder_state().active);

        // Stop, revert permission to Undetermined, and verify asking_permission was cleared
        // so a fresh prompt can be issued later.
        rt.update(|_, a| a.record_stop());
        rt.advance(0.05);
        *permission.lock().unwrap() = MicrophonePermission::Undetermined;
        rt.update(|_, a| a.record_start());
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_recording_stopped_before_the_person_answers_does_not_start() {
        let fake = Fake::new();
        let permission = Arc::new(Mutex::new(MicrophonePermission::Undetermined));
        let pending: Arc<Mutex<Vec<MicCallback>>> = Arc::new(Mutex::new(Vec::new()));
        let mut rt = Runtime::new(
            0usize,
            |_: &usize, _: &Cx| -> El<usize> { col() },
            (100.0, 100.0),
            1.0,
            false,
        );
        rt.use_media_backend(Box::new(AsyncMicBackend {
            fake: fake.clone(),
            permission: Arc::clone(&permission),
            asked: Arc::new(AtomicUsize::new(0)),
            pending: Arc::clone(&pending),
        }));
        rt.on_recording(|started, _, ev| {
            *started += usize::from(matches!(ev, RecordingEvent::Started));
        });
        // A button held to talk, let go while the system still asks.
        rt.update(|_, a| a.record_start());
        rt.update(|_, a| a.record_stop());
        fake.set_permission(MicrophonePermission::Granted);
        *permission.lock().unwrap() = MicrophonePermission::Granted;
        let done = pending.lock().unwrap().pop().unwrap();
        done(MicrophonePermission::Granted);
        rt.advance(0.05);
        rt.advance(0.05);
        assert!(!rt.recorder_state().active);
        assert_eq!(*rt.state(), 0);

        // The next press records, with nothing left to ask.
        rt.update(|_, a| a.record_start());
        rt.advance(0.05);
        assert!(rt.recorder_state().active);
    }

    #[test]
    fn media_changed_invalidates_view_on_video_close_caption_drop_and_sound_release() {
        use crate::media::{Sound, SoundCall, SoundCmd, Video, VideoCall, VideoCmd, fake};

        struct State {
            clip: Video,
            muted_clip: Video,
            sound: Sound,
            ask_video: bool,
            ask_caption: bool,
            ask_sound: bool,
        }

        fn view(s: &State, cx: &Cx) -> El<State> {
            if s.ask_video {
                let _ = cx.video(&s.clip);
                let _ = cx.video(&s.muted_clip);
            }
            if s.ask_caption {
                let _ = cx.video_caption(&s.clip);
            }
            if s.ask_sound {
                let _ = cx.sound(&s.sound);
            }
            col()
        }

        let clip = Video::from_bytes(vec![1; 4], "mp4");
        let muted_clip = Video::from_bytes(vec![2; 4], "mp4").muted(true);
        let sound = Sound::from_bytes(vec![1; 4], "wav");
        let mut rt = Runtime::new(
            State {
                clip: clip.clone(),
                muted_clip,
                sound: sound.clone(),
                ask_video: true,
                ask_caption: false,
                ask_sound: false,
            },
            view,
            (100.0, 100.0),
            1.0,
            false,
        );
        rt.fake_media().unwrap().set_clip(fake::Clip {
            captions: vec![fake::Captions {
                label: "English".into(),
                language: Some("en".into()),
                cues: vec![(0.0, 3.0, "Line one".into())],
            }],
            ..fake::Clip::default()
        });
        rt.advance(0.0);

        // Unopened videos (including one with .muted(true)) must NOT trigger spurious reruns.
        assert!(!rt.core.view_stale);
        rt.core.media_changed();
        assert!(!rt.core.view_stale);

        // 1. Video ask: open + play, re-render so MediaAsk::Video records Playing, then close
        // directly (bypassing act/state_changed) -> media_changed must mark view_stale.
        rt.core.video_asked(VideoCall {
            video: clip.clone(),
            cmd: VideoCmd::Play,
        });
        rt.frame();
        assert!(!rt.core.view_stale);
        rt.core.video_asked(VideoCall {
            video: clip.clone(),
            cmd: VideoCmd::Close,
        });
        assert!(
            rt.core.view_stale,
            "VideoCmd::Close must invalidate view that asked cx.video"
        );
        rt.frame();
        assert!(!rt.core.view_stale);
        rt.core.media_changed();
        assert!(
            !rt.core.view_stale,
            "closed video must stay idle after view updates"
        );

        // 2. Caption ask only: open + select caption, re-render so MediaAsk::Caption records Some,
        // then close directly -> media_changed must mark view_stale.
        rt.update(|s, _| {
            s.ask_video = false;
            s.ask_caption = true;
        });
        rt.core.video_asked(VideoCall {
            video: clip.clone(),
            cmd: VideoCmd::Play,
        });
        rt.core.video_asked(VideoCall {
            video: clip.clone(),
            cmd: VideoCmd::Caption(Some(0)),
        });
        rt.frame();
        assert!(!rt.core.view_stale);
        rt.core.video_asked(VideoCall {
            video: clip.clone(),
            cmd: VideoCmd::Close,
        });
        assert!(
            rt.core.view_stale,
            "VideoCmd::Close must invalidate view that asked cx.video_caption"
        );
        rt.frame();
        assert!(!rt.core.view_stale);
        rt.core.media_changed();
        assert!(!rt.core.view_stale);

        // 3. Sound ask only: play sound, re-render so MediaAsk::Sound records Playing, then
        // release directly -> media_changed must mark view_stale.
        rt.update(|s, _| {
            s.ask_caption = false;
            s.ask_sound = true;
        });
        rt.core.sound_asked(SoundCall {
            sound: sound.clone(),
            cmd: SoundCmd::Play,
        });
        rt.frame();
        assert!(!rt.core.view_stale);
        rt.core.sound_asked(SoundCall {
            sound: sound.clone(),
            cmd: SoundCmd::Release,
        });
        assert!(
            rt.core.view_stale,
            "SoundCmd::Release must invalidate view that asked cx.sound"
        );
        rt.frame();
        assert!(!rt.core.view_stale);
        rt.core.media_changed();
        assert!(
            !rt.core.view_stale,
            "released sound must stay idle after view updates"
        );
    }
}
