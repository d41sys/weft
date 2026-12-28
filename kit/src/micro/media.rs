//! Buttons of sound and calls: [`RecordButton`] and [`CallButton`].

use std::rc::Rc;

use weft::motion::{Motion, Repeat, Transition};
use weft::{Act, Builtin, Color, ColorExt, Cx, El, Key, Live, el, icon, row, text};

use super::{Cross, face_button, faces, hugging_faces};
use crate::button::{ButtonSize, ButtonVariant};
use crate::look::{Action, Handler, ink_on_fill, quick, slip_spring};

/// Seconds as a clock writes them: `m:ss`, and `h:mm:ss` from an hour.
pub fn clock_words(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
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

/// The words of a [`RecordButton`].
#[derive(Clone, Debug)]
pub struct RecordLabels {
    /// The press that starts ("Record").
    pub start: String,
    /// The press that stops it ("Stop recording").
    pub stop: String,
}

/// A button that records: a red dot that becomes a square while recording, with the time and
/// a level meter that follows the sound the app reports.
pub struct RecordButton<S> {
    key: Key,
    labels: RecordLabels,
    recording: bool,
    level: f32,
    seconds: u64,
    size: ButtonSize,
    change: Option<Handler<S, bool>>,
}

impl<S: 'static> RecordButton<S> {
    /// A button that is `recording` or not.
    pub fn new(key: impl Into<Key>, labels: RecordLabels, recording: bool) -> RecordButton<S> {
        RecordButton {
            key: key.into(),
            labels,
            recording,
            level: 0.0,
            seconds: 0,
            size: ButtonSize::Medium,
            change: None,
        }
    }

    /// How loud it is now, 0 to 1.
    pub fn level(mut self, level: f32) -> Self {
        self.level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// How long it has recorded.
    pub fn seconds(mut self, seconds: u64) -> Self {
        self.seconds = seconds;
        self
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs with whether a press asks to record.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.change = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let size = self.size;
        let on = self.recording;
        let strong = c.text_strong;
        let box_side = size.glyph();
        let dot = if on { box_side * 0.62 } else { box_side * 0.75 };
        let mark = el().size(box_side, box_side).shrink(0.0).center().child(
            el().key(format!("{k}:dot"))
                .size(dot, dot)
                .radius(if on { 2.0 } else { dot / 2.0 })
                .fill(c.danger)
                .animate(slip_spring())
                .a11y_hidden(true),
        );
        let line = size.line(t).max(box_side);
        let time = clock_words(self.seconds);
        // Bars of one level, taller in the middle.
        let mut meter = row()
            .h(box_side)
            .align(weft::Align::Center)
            .gap(2.0)
            .a11y_hidden(true);
        for (i, weight) in [0.55_f32, 0.85, 1.0, 0.7, 0.45].into_iter().enumerate() {
            let high = 3.0 + (box_side - 3.0) * if on { self.level * weight } else { 0.0 };
            meter = meter.child(
                el().key(format!("{k}:bar:{i}"))
                    .w(3.0)
                    .h(high)
                    .radius(1.5)
                    .fill(c.danger)
                    .animate(Motion::ease(t.motion.fast * 0.6)),
            );
        }
        let live_face = row()
            .h(line)
            .center()
            .gap(size.gap(t))
            .child(meter)
            .child(words(cx, size, &time, strong));
        // The two faces are too unlike in width to share a slot: each has its own, eased.
        let slot = hugging_faces(
            &k,
            cx,
            line,
            usize::from(on),
            Cross::Words,
            vec![words(cx, size, &self.labels.start, strong), live_face],
        );
        let face = row().center().gap(size.gap(t)).child(mark).child(slot);
        let change = self.change;
        let press: Option<Action<S>> =
            change.map(|f| Rc::new(move |s: &mut S, a: &mut Act| f(s, a, !on)) as Action<S>);
        let name = if on {
            self.labels.stop
        } else {
            self.labels.start
        };
        let mut b = face_button(
            cx,
            self.key,
            name,
            ButtonVariant::Secondary,
            size,
            false,
            face,
            press,
        )
        .checked(on);
        if on {
            b = b.value_text(time);
        }
        b
    }
}

/// Where a [`CallButton`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CallState {
    /// No call.
    #[default]
    Idle,
    /// Ringing the other end.
    Ringing,
    /// Talking, for this many seconds.
    Talking(u64),
}

/// The words of a [`CallButton`].
#[derive(Clone, Debug)]
pub struct CallLabels {
    /// The press that calls ("Call").
    pub call: String,
    /// While it rings ("Calling").
    pub ringing: String,
    /// The press that hangs up ("End call").
    pub end: String,
}

/// A call button: call, ringing with a shaking handset (a press gives up), and in a call with
/// its time and a press that hangs up.
pub struct CallButton<S> {
    key: Key,
    labels: CallLabels,
    state: CallState,
    size: ButtonSize,
    call: Option<Action<S>>,
    end: Option<Action<S>>,
}

impl<S: 'static> CallButton<S> {
    /// A button in `state`.
    pub fn new(key: impl Into<Key>, labels: CallLabels, state: CallState) -> CallButton<S> {
        CallButton {
            key: key.into(),
            labels,
            state,
            size: ButtonSize::Medium,
            call: None,
            end: None,
        }
    }

    /// The button's size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs when it is pressed with no call.
    pub fn on_call(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.call = Some(Rc::new(f));
        self
    }

    /// Runs when it is pressed while ringing or talking.
    pub fn on_end(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.end = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let size = self.size;
        let state = self.state;
        let idle = state == CallState::Idle;
        let ringing = state == CallState::Ringing;
        let fill = if idle { c.success } else { c.danger };
        let ink = ink_on_fill(fill);
        let glyph = size.glyph();
        // Each face carries its own handset, so the group stays in the middle of the button.
        let handset = || {
            icon(Builtin::Phone)
                .size(glyph)
                .color(ink)
                .el::<S>()
                .shrink(0.0)
        };
        let face = |handset: El<S>, line: El<S>| {
            row().center().gap(size.gap(t)).child(handset).child(line)
        };
        let ringer = if ringing {
            // Keyed by itself, so it starts to shake when it mounts, on the renderer's clock.
            handset().key(format!("{k}:shaking")).enter(
                Transition::new(Motion::linear(0.14).repeat(Repeat::Forever, true)).turn(-22.0),
            )
        } else {
            handset().key(format!("{k}:still"))
        };
        let line = size.line(t).max(glyph);
        let time = match state {
            CallState::Talking(secs) => clock_words(secs),
            _ => clock_words(0),
        };
        let talking = row()
            .center()
            .gap(size.gap(t))
            .child(words(cx, size, &self.labels.end, ink))
            .child(words(cx, size, &time, ink).opacity(0.85));
        let at = match state {
            CallState::Idle => 0,
            CallState::Ringing => 1,
            CallState::Talking(_) => 2,
        };
        let slot = faces(
            &k,
            cx,
            line,
            at,
            Cross::Words,
            0.0,
            vec![
                face(handset(), words(cx, size, &self.labels.call, ink)),
                face(ringer, words(cx, size, &self.labels.ringing, ink)),
                // Hung up, it lies on its side.
                face(handset().rotate(135.0), talking),
            ],
        );
        let (name, press) = match state {
            CallState::Idle => (self.labels.call, self.call),
            CallState::Ringing => (self.labels.ringing, self.end),
            CallState::Talking(_) => (self.labels.end, self.end),
        };
        let hover = fill.mix(c.text_strong, 0.12);
        let mut b = face_button(
            cx,
            self.key,
            name,
            ButtonVariant::Primary,
            size,
            false,
            slot,
            press,
        )
        .fill(fill)
        .hover_fill(hover)
        .pressed_fill(fill.mix(c.text_strong, 0.22))
        .animate(quick(t))
        .live(Live::Polite);
        if matches!(state, CallState::Talking(_)) {
            b = b.value_text(time);
        }
        b
    }
}
