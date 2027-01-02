//! Controls for a video: play and pause, a scrubber, the time, the volume and the full-window
//! button; [`MediaPlayer`], the video with its controls; and a meter for the level of the
//! microphone.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, ImageFit, Key, KeyEvent, Picture, Placement, Role, Video,
    VideoPhase, VideoState, col, el, format_time, icon, overlay, row, text, video,
};

use crate::breakpoint::is_narrow;
use crate::button::{ButtonSize, IconButton};
use crate::look::quick;
use crate::meter::LinearGauge;
use crate::progress::Spinner;
use crate::slider::{Slider, SliderEvent, SliderModel};
use crate::typography::{Text, TextInk, TypeSize};

/// How far an arrow key moves a video, in seconds, and how much one moves the volume.
const SEEK_KEY: f64 = 5.0;
const VOLUME_KEY: f64 = 0.05;

/// The words of the controls, which the app gives (the kit has none of its own): the names a tool
/// says for the buttons and the sliders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaLabels {
    /// Accessible label for the play button.
    pub play: String,
    /// Accessible label for the pause button.
    pub pause: String,
    /// The name of the scrubber.
    pub seek: String,
    /// Accessible label for the mute button.
    pub mute: String,
    /// Accessible label for the unmute button.
    pub unmute: String,
    /// The name of the volume slider.
    pub volume: String,
    /// Accessible label for entering full-window mode.
    pub full_window: String,
    /// Accessible label for exiting full-window mode.
    pub exit_full_window: String,
    /// What the video is called for a tool, when the controls are given the stage to hold.
    pub video: String,
}

/// What the controls tell the app and the model keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MediaEvent {
    /// The pointer took hold of the scrubber; `resume` is whether the video was playing, so that
    /// it plays on when the pointer lets go.
    ScrubBegin {
        /// Whether playback was active when scrubbing started.
        resume: bool,
    },
    /// The scrubber is at this many seconds.
    Scrub(f64),
    /// The pointer let go of the scrubber.
    ScrubEnd,
    /// The person asked for the video to fill the window, or to go back. The app lays the window
    /// out (the model remembers which).
    FullWindow(bool),
}

/// What the controls need the app to keep: where the scrubber is while the pointer holds it, and
/// whether the video fills the window.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaModel {
    scrub: SliderModel,
    resume: bool,
    full_window: bool,
}

impl Default for MediaModel {
    fn default() -> Self {
        MediaModel::new()
    }
}

impl MediaModel {
    /// Creates a new media controls model in its default non-scrubbing, windowed state.
    pub fn new() -> MediaModel {
        MediaModel {
            scrub: SliderModel::new(0.0),
            resume: false,
            full_window: false,
        }
    }

    /// Whether the person asked for the video to fill the window.
    pub fn is_full_window(&self) -> bool {
        self.full_window
    }

    /// Sets it, as the app does when something else (Escape, a menu) ends full-window.
    pub fn set_full_window(&mut self, on: bool) {
        self.full_window = on;
    }

    /// Whether the pointer holds the scrubber.
    pub fn is_scrubbing(&self) -> bool {
        self.scrub.is_dragging()
    }

    /// Updates the model state from a media control event.
    pub fn apply(&mut self, ev: MediaEvent) {
        match ev {
            MediaEvent::ScrubBegin { resume } => {
                self.resume = resume;
                self.scrub.apply(SliderEvent::Begin);
            }
            MediaEvent::Scrub(v) => self.scrub.apply(SliderEvent::Drag(v)),
            MediaEvent::ScrubEnd => self.scrub.apply(SliderEvent::End),
            MediaEvent::FullWindow(on) => self.full_window = on,
        }
    }
}

type Model<S> = fn(&mut S) -> &mut MediaModel;

/// The controls of a video: a play/pause button, the time, a scrubber, the length, a mute button
/// and a volume slider, and a button for the video to fill the window.
///
/// The controls do what they say: they play, pause, seek and set the volume of the `Video`
/// through the `Act` of the handler; what they show is `state` (`Cx::video`) and the model
/// (`MediaModel`, bound with `get`). Keys (when the focus is in the controls, or in the stage
/// that [`player`](MediaControls::player) holds with them):
///
/// - Space and `K` play and pause; `M` mutes; `F` fills the window (and Escape, in the filled
///   window, goes back);
/// - Left and Right move five seconds (Shift: ten times the volume's step for Up and Down); Home
///   and End go to the ends; Up and Down move the volume;
/// - on the scrubber and the volume slider, the keys of a slider.
///
/// The buttons and the sliders are named by `labels`, and the scrubber says the time for a tool
/// ("1:05 / 3:20").
pub struct MediaControls<S> {
    key: Key,
    video: Video,
    state: VideoState,
    labels: MediaLabels,
    get: Model<S>,
    model: MediaModel,
    on_event: Option<crate::look::Handler<S, MediaEvent>>,
}

impl<S: 'static> MediaControls<S> {
    /// Creates media playback controls bound to `video`, its `state`, and `model`.
    pub fn new(
        key: impl Into<Key>,
        video: &Video,
        state: &VideoState,
        labels: MediaLabels,
        model: &MediaModel,
        get: fn(&mut S) -> &mut MediaModel,
    ) -> MediaControls<S> {
        MediaControls {
            key: key.into(),
            video: video.clone(),
            state: state.clone(),
            labels,
            get,
            model: model.clone(),
            on_event: None,
        }
    }

    /// Tells the app what the controls did to the model, after the model has it: for an app that
    /// lays the window out again when the video fills it.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, MediaEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// The handler of the keys of a player.
    fn keys(&self) -> impl Fn(&mut S, &mut Act, &KeyEvent) -> bool + 'static {
        let video = self.video.clone();
        let phase = self.state.phase;
        let (muted, volume) = (self.state.muted, f64::from(self.state.volume));
        let full = self.model.full_window;
        let get = self.get;
        let emit = self.on_event.clone();
        move |s, a, ev| {
            let m = ev.mods;
            if m.cmd || m.ctrl || m.alt {
                return false;
            }
            match ev.key.as_str() {
                " " | "Space" | "k" | "K" => a.video_toggle(&video),
                "m" | "M" => a.video_toggle_muted(&video),
                "f" | "F" => full_window(s, a, get, &emit, !full),
                "Escape" if full => full_window(s, a, get, &emit, false),
                "ArrowLeft" => a.video_seek_by(&video, if a.rtl() { SEEK_KEY } else { -SEEK_KEY }),
                "ArrowRight" => a.video_seek_by(&video, if a.rtl() { -SEEK_KEY } else { SEEK_KEY }),
                "ArrowUp" => set_volume(a, &video, muted, volume + VOLUME_KEY),
                "ArrowDown" => set_volume(a, &video, muted, volume - VOLUME_KEY),
                "Home" => a.video_seek(&video, 0.0),
                "End" => {
                    if phase != VideoPhase::Loading {
                        a.video_seek(&video, f64::MAX);
                    }
                }
                _ => return false,
            }
            true
        }
    }

    /// The bar alone.
    pub fn build(self, cx: &Cx) -> El<S> {
        let keys = self.keys();
        self.bar(cx).on_key_with(keys)
    }

    /// The `stage` (a `video` element, which this makes a place the focus can rest on, named by
    /// `labels.video`) with the bar below it, and the keys of a player for both. A click on the
    /// stage plays and pauses it.
    pub fn player(self, stage: El<S>, cx: &Cx) -> El<S> {
        let keys = self.keys();
        let video = self.video.clone();
        let key = self.key.clone();
        let t = cx.theme();
        let ring = t.colors.focus_ring;
        let label = self.labels.video.clone();
        let stage = stage
            .key(format!("{key}:stage"))
            .label(label)
            .focusable()
            .focus_ring(ring)
            .on_press_with(move |_, a| a.video_toggle(&video));
        col()
            .key(format!("{key}:player"))
            .child(stage)
            .child(self.bar(cx))
            .on_key_with(keys)
    }

    fn bar(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.to_string();
        let state = self.state;
        let playing = state.phase == VideoPhase::Playing;
        let failed = matches!(state.phase, VideoPhase::Failed);
        let loading = state.phase == VideoPhase::Loading;
        let ink = c.text_strong;
        let video = self.video;
        let labels = self.labels;
        let get = self.get;
        let emit = self.on_event;
        let model = self.model;

        let position = if model.scrub.is_dragging() {
            model.scrub.value()
        } else {
            state.position
        };
        let duration = state.duration.unwrap_or(0.0);

        let play_button = {
            let v = video.clone();
            button(
                cx,
                format!("{key}:play"),
                if playing { &labels.pause } else { &labels.play },
                if playing {
                    Builtin::Pause
                } else {
                    Builtin::Play
                },
                failed,
                move |_, a| a.video_toggle(&v),
            )
        };

        let scrub_value_text = match state.duration {
            Some(d) => format!("{} / {}", format_time(position), format_time(d)),
            None => format_time(position),
        };
        let step = (duration / 50.0).clamp(0.1, 5.0);
        let scrubber = {
            let (v, emit) = (video.clone(), emit.clone());
            Slider::<S>::new(format!("{key}:seek"), labels.seek.clone())
                .range(0.0, duration)
                .step(step)
                .value(position)
                .dragging(model.scrub.is_dragging())
                .value_text(scrub_value_text)
                .disabled(failed || loading || state.duration.is_none())
                .on_event(move |s, a, ev| {
                    let note = |s: &mut S, a: &mut Act, e: MediaEvent| {
                        (get)(s).apply(e);
                        if let Some(f) = &emit {
                            f(s, a, e);
                        }
                    };
                    match ev {
                        SliderEvent::Begin => {
                            // A video that plays is held while the pointer drags, and plays on
                            // when it lets go.
                            if playing {
                                a.video_pause(&v);
                            }
                            note(s, a, MediaEvent::ScrubBegin { resume: playing });
                        }
                        SliderEvent::Drag(to) => {
                            a.video_seek(&v, to);
                            note(s, a, MediaEvent::Scrub(to));
                        }
                        SliderEvent::Step(to) => a.video_seek(&v, to),
                        SliderEvent::End => {
                            let resume = (get)(s).resume;
                            note(s, a, MediaEvent::ScrubEnd);
                            if resume {
                                a.video_play(&v);
                            }
                        }
                        SliderEvent::Cancel => {
                            let resume = (get)(s).resume;
                            note(s, a, MediaEvent::ScrubEnd);
                            if resume {
                                a.video_play(&v);
                            }
                        }
                    }
                })
                .build(cx)
                .grow(1.0)
        };

        let shown_volume = if state.muted {
            0.0
        } else {
            f64::from(state.volume)
        };
        let mute_button = {
            let v = video.clone();
            button(
                cx,
                format!("{key}:mute"),
                if state.muted {
                    &labels.unmute
                } else {
                    &labels.mute
                },
                if state.muted || state.volume <= 0.0 {
                    Builtin::VolumeOff
                } else {
                    Builtin::Volume
                },
                failed,
                move |_, a| a.video_toggle_muted(&v),
            )
        };
        let volume = {
            let (v, muted) = (video.clone(), state.muted);
            Slider::<S>::new(format!("{key}:volume"), labels.volume.clone())
                .range(0.0, 1.0)
                .step(0.05)
                .value(shown_volume)
                .value_text(format!("{}%", (shown_volume * 100.0).round() as i32))
                .disabled(failed)
                .on_event(move |_, a, ev| match ev {
                    SliderEvent::Drag(to) | SliderEvent::Step(to) => set_volume(a, &v, muted, to),
                    _ => {}
                })
                .build(cx)
                .w(80.0)
                .shrink(0.0)
        };

        let full = model.full_window;
        let full_button = button(
            cx,
            format!("{key}:full"),
            if full {
                &labels.exit_full_window
            } else {
                &labels.full_window
            },
            if full {
                Builtin::Shrink
            } else {
                Builtin::Expand
            },
            false,
            move |s, a| full_window(s, a, get, &emit, !full),
        );

        let clock = |name: &str, shown: String| {
            text(shown)
                .key(format!("{key}:{name}"))
                .font_size(t.text.sm.size)
                .color(c.text_muted)
                .min_w(36.0)
                .shrink(0.0)
        };

        let time = clock("time", format_time(position));
        let length = clock(
            "length",
            state
                .duration
                .map_or_else(|| "–:––".to_string(), format_time),
        );
        let line = || row().gap(t.spacing.s2).align(Align::Center);
        let bar = if is_narrow(cx) {
            // The track keeps a length to drag along on a line of its own, over the buttons.
            col()
                .gap(t.spacing.s1)
                .child(
                    line()
                        .w_full()
                        .pad_xy(t.spacing.s1, 0.0)
                        .child(time)
                        .child(scrubber)
                        .child(length.text_align(weft::TextAlign::End)),
                )
                .child(
                    line()
                        .w_full()
                        .child(play_button)
                        .child(mute_button)
                        .child(volume)
                        .child(el().grow(1.0))
                        .child(full_button),
                )
        } else {
            line()
                .child(play_button)
                .child(time.text_align(weft::TextAlign::End))
                .child(scrubber)
                .child(length)
                .child(mute_button)
                .child(volume)
                .child(full_button)
        };
        bar.key(format!("{key}:bar"))
            .role(Role::Toolbar)
            .label("Playback controls")
            .pad(6.0)
            .fill(c.raised)
            .radius(t.radii.medium)
            .animate(quick(t))
            .color(ink)
    }
}

/// The width over the height of a player's stage: the video's own once its frame size is known,
/// else `fallback`.
pub fn stage_aspect(state: &VideoState, fallback: f32) -> f32 {
    match state.size {
        Some((w, h)) if w > 0 && h > 0 => w as f32 / h as f32,
        _ => fallback,
    }
}

/// A video player: the video on a black stage at its own
/// proportions, its poster until the first frame arrives, the chosen captions, a spinner while
/// it opens and the reason when it cannot play, and [`MediaControls`] under it with all their
/// keys. While the model says so ([`MediaModel::is_full_window`], the `F` key or the button) it
/// fills the window over everything else, and Escape brings it back.
pub struct MediaPlayer<S> {
    key: Key,
    video: Video,
    labels: MediaLabels,
    model: MediaModel,
    get: Model<S>,
    poster: Option<Picture>,
    aspect: f32,
    loading_label: Option<String>,
    on_event: Option<crate::look::Handler<S, MediaEvent>>,
}

impl<S: 'static> MediaPlayer<S> {
    /// A player for `video`, its controls named by `labels`, its scrubbing and full window kept
    /// in `model`.
    pub fn new(
        key: impl Into<Key>,
        video: &Video,
        labels: MediaLabels,
        model: &MediaModel,
        get: fn(&mut S) -> &mut MediaModel,
    ) -> MediaPlayer<S> {
        MediaPlayer {
            key: key.into(),
            video: video.clone(),
            labels,
            model: model.clone(),
            get,
            poster: None,
            aspect: 16.0 / 9.0,
            loading_label: None,
            on_event: None,
        }
    }

    /// The picture shown until the first frame arrives, and after the video fails.
    pub fn poster(mut self, picture: &Picture) -> Self {
        self.poster = Some(picture.clone());
        self
    }

    /// The stage's width over its height until the video's own is known (16 / 9 by default).
    pub fn aspect(mut self, ratio: f32) -> Self {
        if ratio.is_finite() && ratio > 0.0 {
            self.aspect = ratio;
        }
        self
    }

    /// The name of the spinner shown while the video opens ("Loading video"); without it the
    /// spinner is not shown.
    pub fn loading_label(mut self, words: impl Into<String>) -> Self {
        self.loading_label = Some(words.into());
        self
    }

    /// Tells the app what the controls did to the model, as [`MediaControls::on_event`].
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, MediaEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Builds the player.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_owned();
        let state = cx.video(&self.video);
        let full = self.model.is_full_window();

        let mut stage = video(&self.video).fit(ImageFit::Contain).w_full();
        if let Some(p) = &self.poster {
            stage = stage.poster(p);
        }
        stage = stage.captions(cx);
        stage = if full {
            stage.grow(1.0).h(0.0)
        } else {
            stage.aspect(stage_aspect(&state, self.aspect))
        };
        match state.phase {
            VideoPhase::Loading => {
                if let Some(words) = self.loading_label.clone() {
                    stage = stage.child(
                        el().key(format!("{k}:loading"))
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .w_full()
                            .h_full()
                            .center()
                            .child(
                                Spinner::new(format!("{k}:spinner"), words)
                                    .ink(Color::WHITE)
                                    .build(cx),
                            ),
                    );
                }
            }
            VideoPhase::Failed => {
                let mut why = col()
                    .key(format!("{k}:failed"))
                    .role(Role::Alert)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h_full()
                    .center()
                    .gap(t.spacing.s2)
                    .pad(t.spacing.s4)
                    .fill(Color::BLACK.with_alpha(0.6))
                    .child(
                        icon(Builtin::CircleAlert)
                            .size(24.0)
                            .color(Color::WHITE)
                            .el(),
                    );
                if let Some(err) = state.error.clone() {
                    why = why.label(err.clone()).child(
                        Text::new(err)
                            .size(TypeSize::Sm)
                            .ink(TextInk::Strong)
                            .build(cx)
                            .color(Color::WHITE),
                    );
                }
                stage = stage.child(why);
            }
            _ => {}
        }

        let mut controls = MediaControls::new(
            k.clone(),
            &self.video,
            &state,
            self.labels,
            &self.model,
            self.get,
        );
        if let Some(f) = self.on_event {
            controls = controls.on_event(move |s, a, ev| f(s, a, ev));
        }
        let player = controls.player(stage, cx);
        if !full {
            return player
                .w_full()
                .radius(t.radii.medium)
                .clip()
                .fill(t.colors.raised);
        }
        let (w, h) = cx.size();
        overlay()
            .key(format!("{k}:full"))
            .placement(Placement::default().margin(0.0))
            .size(w, h)
            .fill(Color::BLACK)
            .child(player.w_full().h_full().fill(t.colors.raised))
    }
}

fn full_window<S: 'static>(
    s: &mut S,
    a: &mut Act,
    get: Model<S>,
    emit: &Option<crate::look::Handler<S, MediaEvent>>,
    on: bool,
) {
    let ev = MediaEvent::FullWindow(on);
    get(s).apply(ev);
    if let Some(f) = emit {
        f(s, a, ev);
    }
}

/// Sets the volume, and takes the mute off when it is raised from silence.
fn set_volume(a: &mut Act, video: &Video, muted: bool, to: f64) {
    let to = to.clamp(0.0, 1.0);
    a.video_set_volume(video, to as f32);
    if muted && to > 0.0 {
        a.video_set_muted(video, false);
    }
}

/// A square button with a picture and a name.
fn button<S: 'static>(
    cx: &Cx,
    key: String,
    label: &str,
    glyph: Builtin,
    disabled: bool,
    action: impl Fn(&mut S, &mut Act) + 'static,
) -> El<S> {
    IconButton::new(key, label, glyph)
        .size(ButtonSize::Compact)
        .disabled(disabled)
        .on_press(action)
        .build(cx)
}

/// A bar for how loud the microphone hears, 0 to 1, as a recording runs. It is a progress bar for
/// a tool, named by `label`; it turns to the warning colour near the top, where a recording
/// clips.
pub struct LevelMeter {
    key: Key,
    label: String,
    level: f32,
}

impl LevelMeter {
    /// Creates a level meter with the given key and accessible label.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> LevelMeter {
        LevelMeter {
            key: key.into(),
            label: label.into(),
            level: 0.0,
        }
    }

    /// Sets the current audio level in `0.0..=1.0`.
    pub fn level(mut self, level: f32) -> Self {
        self.level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Builds the level meter element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        LinearGauge::new(self.label, self.level)
            .key(self.key)
            .thresholds(0.9, 1.01)
            .readout(format!("{:.0}%", self.level * 100.0))
            .height(8.0)
            .bar_only(true)
            .animated(false)
            .build(cx)
            .min_w(48.0)
    }
}
