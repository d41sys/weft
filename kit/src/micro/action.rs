//! Buttons that show work going on: [`ActionButton`], [`GenerateButton`], [`MergeButton`] and
//! [`ConnectButton`].

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Builtin, Color, ColorExt, Cx, El, Icon, Key, Live, Path, Point, Rect, Role, el, icon, path,
    row, text,
};

use super::{Cross, face_button, faces, reach_cover};
use crate::button::{ButtonSize, ButtonVariant, skin};
use crate::choice::Tone;
use crate::look::{
    Action, gentle, ink_on_fill, quick, sheen, solid_success_fill, tone_ink, tone_tint,
};
use crate::progress::Spinner;

/// Seconds a piece of work may take before its spinner shows.
const BUSY_AFTER: f32 = 0.15;

/// The words and picture of one face.
fn label_face<S>(cx: &Cx, size: ButtonSize, lead: El<S>, words: El<S>) -> El<S> {
    row()
        .center()
        .gap(size.gap(cx.theme()))
        .child(lead)
        .child(words)
}

fn words<S>(cx: &Cx, size: ButtonSize, line: &str, ink: Color) -> El<S> {
    let t = cx.theme();
    text(line.to_string())
        .font_size(size.text(t))
        .weight(t.text.weight.medium)
        .color(ink)
        .tabular_nums()
        .wrap(false)
}

fn picture<S>(size: ButtonSize, glyph: impl Into<Icon>, ink: Color) -> El<S> {
    icon(glyph).size(size.glyph()).color(ink).el()
}

/// The spinner of a busy face, or the room it takes while there is none.
fn busy_mark<S>(cx: &Cx, key: &str, size: ButtonSize, busy: bool, ink: Color) -> El<S> {
    let side = size.glyph();
    let slot = el().size(side, side).shrink(0.0);
    if !busy {
        return slot;
    }
    slot.child(
        Spinner::new(format!("{key}:busy"), "")
            .size(side)
            .ink(ink)
            .build(cx)
            .a11y_hidden(true)
            .exit(Transition::fade(quick(cx.theme()))),
    )
}

/// The line height every face of a button of `size` shares.
fn line_of(cx: &Cx, size: ButtonSize) -> f32 {
    size.line(cx.theme()).max(size.glyph())
}

/// Where an [`ActionButton`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionState {
    /// Ready to be pressed.
    #[default]
    Idle,
    /// The work is going on.
    Busy,
    /// It succeeded.
    Done,
    /// It failed; a press tries again.
    Failed,
}

/// The words of an [`ActionButton`], one for each state.
#[derive(Clone, Debug)]
pub struct ActionLabels {
    /// Before the press ("Save").
    pub idle: String,
    /// While the work goes on ("Saving").
    pub busy: String,
    /// Once it succeeded ("Saved").
    pub done: String,
    /// Once it failed ("Retry").
    pub failed: String,
}

/// A button that says how its work goes: idle, busy, done with a check that draws itself, or
/// failed with a shake. The state is the app's. The button is as wide as its widest words, so
/// nothing moves; the spinner and the busy words show only once the work has taken a moment,
/// and tools hear each change.
pub struct ActionButton<S> {
    key: Key,
    labels: ActionLabels,
    state: ActionState,
    glyph: Option<Icon>,
    variant: ButtonVariant,
    size: ButtonSize,
    failures: u64,
    disabled: bool,
    press: Option<Action<S>>,
}

impl<S: 'static> ActionButton<S> {
    /// A primary button in `state`.
    pub fn new(key: impl Into<Key>, labels: ActionLabels, state: ActionState) -> ActionButton<S> {
        ActionButton {
            key: key.into(),
            labels,
            state,
            glyph: None,
            variant: ButtonVariant::Primary,
            size: ButtonSize::Medium,
            failures: 0,
            disabled: false,
            press: None,
        }
    }

    /// A picture before the idle words.
    pub fn icon(mut self, glyph: impl Into<Icon>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// The button's look while idle and busy.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// How many times the work has failed: the button shakes each time the number grows.
    pub fn failures(mut self, count: u64) -> Self {
        self.failures = count;
        self
    }

    /// Dims it and takes no presses.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs when it is pressed while idle or failed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.press = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.size;
        let k = self.key.as_str().to_string();
        let state = self.state;
        let sk = skin(t, self.variant, false);
        let success = tone_ink(t, Tone::Success);
        let danger = tone_ink(t, Tone::Danger);
        let line = line_of(cx, size);

        let idle = match self.glyph {
            Some(g) => label_face(
                cx,
                size,
                picture(size, g, sk.ink),
                words(cx, size, &self.labels.idle, sk.ink),
            ),
            None => words(cx, size, &self.labels.idle, sk.ink),
        };
        let busy = label_face(
            cx,
            size,
            busy_mark(cx, &k, size, state == ActionState::Busy, sk.ink),
            words(cx, size, &self.labels.busy, sk.ink),
        );
        let done = label_face(
            cx,
            size,
            drawn_check(cx, size.glyph(), state == ActionState::Done, success),
            words(cx, size, &self.labels.done, success),
        );
        let failed = label_face(
            cx,
            size,
            picture(size, Builtin::Warning, danger),
            words(cx, size, &self.labels.failed, danger),
        );
        let slot = faces(
            &k,
            cx,
            line,
            state as usize,
            Cross::Words,
            if state == ActionState::Busy {
                BUSY_AFTER
            } else {
                0.0
            },
            vec![idle, busy, done, failed],
        );
        let name = match state {
            ActionState::Idle => self.labels.idle,
            ActionState::Busy => self.labels.busy,
            ActionState::Done => self.labels.done,
            ActionState::Failed => self.labels.failed,
        };
        let pressable = matches!(state, ActionState::Idle | ActionState::Failed);
        let press = self.press.filter(|_| pressable);
        let mut b = face_button(
            cx,
            self.key,
            name,
            self.variant,
            size,
            self.disabled,
            slot,
            press,
        )
        .shake(self.failures)
        .live(Live::Polite)
        .busy(state == ActionState::Busy);
        let tone = match state {
            ActionState::Done => Some(Tone::Success),
            ActionState::Failed => Some(Tone::Danger),
            _ => None,
        };
        if let Some(tone) = tone {
            let tint = tone_tint(t, tone);
            b = b.fill(tint);
            if pressable {
                b = b.hover_fill(tint);
            }
        }
        b
    }
}

/// A check `side` px across that draws itself when `on`.
fn drawn_check<S>(cx: &Cx, side: f32, on: bool, ink: Color) -> El<S> {
    let mut p = Path::new();
    p.move_to(Point::new(side * 0.18, side * 0.54))
        .line_to(Point::new(side * 0.40, side * 0.74))
        .line_to(Point::new(side * 0.82, side * 0.28));
    let motion = if on {
        Motion::ease(cx.theme().motion.fast + 0.16).delay(0.06)
    } else {
        Motion::ease(cx.theme().motion.fast)
    };
    el().size(side, side).shrink(0.0).child(
        path(p)
            .view_box(Rect::new(0.0, 0.0, side, side))
            .size(side, side)
            .path_stroke(ink, 2.0)
            .trim(0.0, if on { 1.0 } else { 0.0 })
            .animate(motion)
            .a11y_hidden(true),
    )
}

/// The words of a [`GenerateButton`].
#[derive(Clone, Debug)]
pub struct GenerateLabels {
    /// The press that starts ("Generate").
    pub generate: String,
    /// The press that stops it ("Stop").
    pub stop: String,
}

/// A button that starts something being made and stops it: idle it offers to generate; while
/// that works it offers to stop, with a sheen crossing its words.
pub struct GenerateButton<S> {
    key: Key,
    labels: GenerateLabels,
    working: bool,
    size: ButtonSize,
    generate: Option<Action<S>>,
    stop: Option<Action<S>>,
}

impl<S: 'static> GenerateButton<S> {
    /// A button that is `working` or not.
    pub fn new(key: impl Into<Key>, labels: GenerateLabels, working: bool) -> GenerateButton<S> {
        GenerateButton {
            key: key.into(),
            labels,
            working,
            size: ButtonSize::Medium,
            generate: None,
            stop: None,
        }
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs when it is pressed while idle.
    pub fn on_generate(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.generate = Some(Rc::new(f));
        self
    }

    /// Runs when it is pressed while working.
    pub fn on_stop(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.stop = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = self.size;
        let k = self.key.as_str().to_string();
        let working = self.working;
        let variant = if working {
            ButtonVariant::Secondary
        } else {
            ButtonVariant::Primary
        };
        let ink = skin(t, ButtonVariant::Primary, false).ink;
        let working_ink = skin(t, ButtonVariant::Secondary, false).ink;
        let idle = label_face(
            cx,
            size,
            picture(size, Builtin::Sparkle, ink),
            words(cx, size, &self.labels.generate, ink),
        );
        let mut line = words(cx, size, &self.labels.stop, working_ink);
        if working && !cx.reduced_motion() {
            line = sheen(line, 0.7, 36.0, 1.6);
        }
        let stop = label_face(cx, size, picture(size, Builtin::Stop, working_ink), line);
        let slot = faces(
            &k,
            cx,
            line_of(cx, size),
            usize::from(working),
            Cross::Words,
            0.0,
            vec![idle, stop],
        );
        let (name, press) = if working {
            (self.labels.stop, self.stop)
        } else {
            (self.labels.generate, self.generate)
        };
        face_button(cx, self.key, name, variant, size, false, slot, press).live(Live::Polite)
    }
}

/// Where a [`MergeButton`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MergeState {
    /// Everything passed: it can be merged.
    #[default]
    Ready,
    /// The checks are running.
    Checking {
        /// How many have passed.
        passed: u32,
        /// How many there are.
        total: u32,
    },
    /// It is merged.
    Merged,
}

impl MergeState {
    /// The share of the checks that have passed, 0 to 1.
    fn share(self) -> f32 {
        match self {
            MergeState::Checking { passed, total } if total > 0 => {
                (passed as f32 / total as f32).min(1.0)
            }
            _ => 0.0,
        }
    }
}

/// The words of a [`MergeButton`].
#[derive(Clone, Debug)]
pub struct MergeLabels {
    /// The press that merges ("Merge pull request").
    pub merge: String,
    /// While the checks run ("Checks running").
    pub checking: String,
    /// Once it is merged ("Merged").
    pub merged: String,
}

/// The button that merges: waiting on its checks with a ring that fills as they pass, ready,
/// then merged.
pub struct MergeButton<S> {
    key: Key,
    labels: MergeLabels,
    state: MergeState,
    size: ButtonSize,
    press: Option<Action<S>>,
}

impl<S: 'static> MergeButton<S> {
    /// A button in `state`.
    pub fn new(key: impl Into<Key>, labels: MergeLabels, state: MergeState) -> MergeButton<S> {
        MergeButton {
            key: key.into(),
            labels,
            state,
            size: ButtonSize::Medium,
            press: None,
        }
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs when it is pressed while ready.
    pub fn on_merge(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.press = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = self.size;
        let k = self.key.as_str().to_string();
        let state = self.state;
        let green = solid_success_fill(t);
        let on_green = ink_on_fill(green);
        let merged_ink = tone_ink(t, Tone::Accent);
        let muted = c.text_strong;

        let ready = label_face(
            cx,
            size,
            picture(size, Builtin::GitMerge, on_green),
            words(cx, size, &self.labels.merge, on_green),
        );
        let (passed, total) = match state {
            MergeState::Checking { passed, total } => (passed.min(total), total),
            _ => (0, 0),
        };
        let checking = label_face(
            cx,
            size,
            progress_ring(size.glyph(), state.share(), c.warning, c.line_strong, cx),
            words(cx, size, &self.labels.checking, muted),
        )
        .child(words(cx, size, &format!("{passed}/{total}"), c.text_muted));
        let merged = label_face(
            cx,
            size,
            picture(size, Builtin::GitMerge, merged_ink),
            words(cx, size, &self.labels.merged, merged_ink),
        );
        let (at, name, variant) = match state {
            MergeState::Ready => (0, self.labels.merge, ButtonVariant::Primary),
            MergeState::Checking { .. } => (1, self.labels.checking, ButtonVariant::Secondary),
            MergeState::Merged => (2, self.labels.merged, ButtonVariant::Secondary),
        };
        let slot = faces(
            &k,
            cx,
            line_of(cx, size),
            at,
            Cross::Words,
            0.0,
            vec![ready, checking, merged],
        );
        let press = self.press.filter(|_| state == MergeState::Ready);
        let mut b = face_button(cx, self.key, name, variant, size, false, slot, press)
            .live(Live::Polite)
            .busy(matches!(state, MergeState::Checking { .. }));
        match state {
            MergeState::Ready => {
                b = b
                    .fill(green)
                    .hover_fill(green.mix(c.text_strong, 0.12))
                    .pressed_fill(green.mix(c.text_strong, 0.22));
            }
            MergeState::Checking { .. } => b = b.value_text(format!("{passed}/{total}")),
            MergeState::Merged => {
                b = b.fill(tone_tint(t, Tone::Accent));
            }
        }
        b
    }
}

/// A ring `side` px across filled to `share`.
fn progress_ring<S>(side: f32, share: f32, ink: Color, track: Color, cx: &Cx) -> El<S> {
    let width = 2.0;
    let r = (side - width) * 0.5;
    let view = Rect::new(0.0, 0.0, side, side);
    let mut circle = Path::new();
    circle.arc(
        Point::new(side * 0.5, side * 0.5),
        r,
        r,
        -std::f32::consts::FRAC_PI_2,
        std::f32::consts::TAU,
    );
    let ring = |stroke: Color| {
        path(circle.clone())
            .view_box(view)
            .size(side, side)
            .path_stroke(stroke, width)
            .absolute()
            .left(0.0)
            .top(0.0)
            .a11y_hidden(true)
    };
    el().size(side, side)
        .shrink(0.0)
        .child(ring(track))
        .child(ring(ink).trim(0.0, share).animate(gentle(cx.theme())))
}

/// Holds back what a press will do until the pointer next enters or leaves the button: right
/// after the press that followed or connected, the button under the pointer does not offer
/// the opposite at once. Keep one in the state beside a [`ConnectButton`] or a
/// [`FollowButton`](crate::FollowButton).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestModel {
    pub(crate) fresh: bool,
}

impl RestModel {
    /// Whether the offer is held back.
    pub fn is_fresh(&self) -> bool {
        self.fresh
    }
}

/// Where a [`ConnectButton`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectState {
    /// Not connected.
    #[default]
    Off,
    /// Connecting.
    Connecting,
    /// Connected.
    On,
}

/// The words of a [`ConnectButton`].
#[derive(Clone, Debug)]
pub struct ConnectLabels {
    /// The press that connects ("Connect").
    pub connect: String,
    /// While it connects ("Connecting").
    pub connecting: String,
    /// Once it is connected ("Connected").
    pub connected: String,
    /// Shown when the pointer is on a connected button ("Disconnect").
    pub disconnect: String,
}

/// A button for a link to something: connect, connecting (a press cancels), connected, and on
/// a connected one the pointer or the keyboard shows that a press disconnects.
pub struct ConnectButton<S> {
    key: Key,
    labels: ConnectLabels,
    state: ConnectState,
    model: RestModel,
    get: fn(&mut S) -> &mut RestModel,
    size: ButtonSize,
    connect: Option<Action<S>>,
    disconnect: Option<Action<S>>,
}

impl<S: 'static> ConnectButton<S> {
    /// A button in `state`, bound to the model `get` finds.
    pub fn new(
        key: impl Into<Key>,
        labels: ConnectLabels,
        state: ConnectState,
        model: &RestModel,
        get: fn(&mut S) -> &mut RestModel,
    ) -> ConnectButton<S> {
        ConnectButton {
            key: key.into(),
            labels,
            state,
            model: *model,
            get,
            size: ButtonSize::Medium,
            connect: None,
            disconnect: None,
        }
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs when it is pressed while not connected.
    pub fn on_connect(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.connect = Some(Rc::new(f));
        self
    }

    /// Runs when it is pressed while connected, or to cancel while connecting.
    pub fn on_disconnect(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.disconnect = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = self.size;
        let k = self.key.as_str().to_string();
        let state = self.state;
        let strong = c.text_strong;
        let on_accent = skin(t, ButtonVariant::Primary, false).ink;
        let line = line_of(cx, size);

        let off = label_face(
            cx,
            size,
            picture(size, Builtin::Link, on_accent),
            words(cx, size, &self.labels.connect, on_accent),
        );
        let working = label_face(
            cx,
            size,
            busy_mark(cx, &k, size, state == ConnectState::Connecting, strong),
            words(cx, size, &self.labels.connecting, strong),
        );
        let dot = el().size(size.glyph(), size.glyph()).center().child(
            el().size(8.0, 8.0)
                .radius(4.0)
                .fill(c.success)
                .a11y_hidden(true),
        );
        let on = label_face(
            cx,
            size,
            dot,
            words(cx, size, &self.labels.connected, strong),
        );
        let danger = tone_ink(t, Tone::Danger);
        let leave_words = |cx: &Cx| {
            label_face(
                cx,
                size,
                picture(size, Builtin::Close, danger),
                words(cx, size, &self.labels.disconnect, danger),
            )
        };
        // The offer to disconnect is never the shown face; it is there for its width.
        let slot = faces(
            &k,
            cx,
            line,
            state as usize,
            Cross::Words,
            0.0,
            vec![off, working, on, leave_words(cx)],
        );
        let (name, variant) = match state {
            ConnectState::Off => (self.labels.connect.clone(), ButtonVariant::Primary),
            ConnectState::Connecting => (self.labels.connecting.clone(), ButtonVariant::Outline),
            ConnectState::On => (self.labels.connected.clone(), ButtonVariant::Outline),
        };
        let get = self.get;
        let off_now = state == ConnectState::Off;
        let then = if off_now {
            self.connect
        } else {
            self.disconnect
        };
        let press: Action<S> = Rc::new(move |s, a| {
            get(s).fresh = off_now;
            if let Some(f) = &then {
                f(s, a);
            }
        });
        let mut b = face_button(cx, self.key, name, variant, size, false, slot, Some(press))
            .live(Live::Polite)
            .role(Role::Button)
            .busy(state == ConnectState::Connecting);
        // Any change of hover ends the rest: the pointer left, or it was never there (a press
        // by key) and has now come.
        b = b.on_hover(move |s, _| get(s).fresh = false);
        if state == ConnectState::On && !self.model.fresh {
            let fill = c.raised.mix(c.danger, 0.1);
            b = b.child(
                reach_cover(cx, size, fill, c.danger.with_alpha(0.45), leave_words(cx))
                    .key(format!("{k}:leave")),
            );
        }
        b
    }
}
