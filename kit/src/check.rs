//! Choosing with a mark: a checkbox (with a state between on and off), a switch, a radio button
//! and a radio group.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{Act, Align, Builtin, ColorExt, Cx, El, Key, KeyEvent, Role, col, el, icon, row, text};

use crate::choice::{Axis, Choice, key_move, reach};
use crate::look::{
    Handler, Inset, Press, Pressing, control_border, held_surface, hover_surface, pop_spring,
    pressable, quick, snappy, switch_spring,
};

/// What a checkbox shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Check {
    /// Unchecked.
    #[default]
    Off,
    /// Checked.
    On,
    /// Neither: some of what the box stands for is on. A press makes it on.
    Mixed,
}

impl Check {
    /// The state a press leads to: off and mixed become on, on becomes off.
    pub fn toggled(self) -> Check {
        match self {
            Check::On => Check::Off,
            Check::Off | Check::Mixed => Check::On,
        }
    }

    /// Returns `true` when the state is [`Check::On`].
    pub fn is_on(self) -> bool {
        self == Check::On
    }
}

impl From<bool> for Check {
    fn from(on: bool) -> Check {
        if on { Check::On } else { Check::Off }
    }
}

/// A checkbox: a box with a mark and the words beside it. Space and Enter press it. Its name is
/// `label`; with [`Checkbox::hide_label`] the words are not drawn, and only tools hear them.
pub struct Checkbox<S> {
    key: Key,
    label: String,
    state: Check,
    disabled: bool,
    hide_label: bool,
    invalid: bool,
    on_change: Option<Handler<S, Check>>,
}

impl<S: 'static> Checkbox<S> {
    /// Creates an unchecked checkbox with the given key and label.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Checkbox<S> {
        Checkbox {
            key: key.into(),
            label: label.into(),
            state: Check::Off,
            disabled: false,
            hide_label: false,
            invalid: false,
            on_change: None,
        }
    }

    /// Sets the checked state.
    pub fn state(mut self, state: impl Into<Check>) -> Self {
        self.state = state.into();
        self
    }

    /// Disables interaction when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Hides the visible label text while preserving it for assistive tools.
    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    /// The answer is not accepted: the box is drawn in the danger colour and tools are told.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Runs with the state a press asks for (`On` or `Off`).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Check) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the checkbox element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let filled = self.state != Check::Off;
        let (fill, edge) = if filled {
            (c.accent, c.accent)
        } else if self.invalid {
            (c.raised, c.danger)
        } else {
            (c.raised, control_border(t))
        };
        let key = self.key.clone();
        let mark = match self.state {
            Check::On => icon(Builtin::Check)
                .size(12.0)
                .color(c.on_accent)
                .el::<S>()
                .key(format!("{key}:mark"))
                .enter(Transition::fade(pop_spring()).scale(0.45)),
            Check::Mixed => el()
                .key(format!("{key}:mixed"))
                .size(8.0, 2.0)
                .radius(1.0)
                .fill(c.on_accent)
                .enter(Transition::fade(pop_spring()).scale(0.45)),
            Check::Off => el(),
        };
        let boxed = el()
            .size(16.0, 16.0)
            .shrink(0.0)
            .radius(4.0)
            .fill(fill)
            .border(1.0, edge)
            .hover_fill(if filled {
                c.accent_hover
            } else {
                hover_surface(t, c.raised)
            })
            .pressed_fill(if filled {
                c.accent_hover
            } else {
                held_surface(t, c.raised)
            })
            .press(t, Press::Compact)
            .animate(snappy(t))
            .center()
            .child(mark);
        let mut r = row()
            .key(self.key.clone())
            .role(Role::Checkbox)
            .label(self.label.clone())
            .checked(self.state == Check::On)
            .invalid(self.invalid)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .radius(t.radii.small)
            .child(boxed);
        if self.state == Check::Mixed {
            r = r.mixed();
        }
        if self.hide_label {
            // Nothing but the box to press: not the width of what it is in.
            r = r.w(16.0);
        } else {
            r = r.child(
                text(self.label.clone())
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        }
        let next = self.state.toggled();
        if let Some(h) = self.on_change {
            r = r.on_press_with(move |s, a| h(s, a, next));
        }
        pressable(t, r, self.disabled)
    }
}

/// Track & thumb size scale for [`Switch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitchSize {
    /// Compact 28 × 16 px switch.
    Small,
    /// Standard 36 × 20 px switch (default).
    #[default]
    Medium,
    /// Prominent 44 × 24 px switch.
    Large,
}

impl SwitchSize {
    fn dims(self) -> (f32, f32, f32) {
        // The knob is the track's height less [`SWITCH_GAP`] above and below, so it sits the
        // same gap from the track's edge on every side, on and off, at every size.
        let (w, h) = match self {
            SwitchSize::Small => (28.0, 16.0),
            SwitchSize::Medium => (36.0, 20.0),
            SwitchSize::Large => (44.0, 24.0),
        };
        (w, h, h - 2.0 * SWITCH_GAP)
    }
}

/// The room between a switch's knob and the edge of its track, on every side: the room the
/// kit's one inset leaves inside a 1 px line, as round a segment in its track.
const SWITCH_GAP: f32 = Inset::GAP - 1.0;

/// The contrast under which a knob of the off colour would vanish into the lit track (an
/// accent of the same colour), and takes the accent's ink instead.
const KNOB_VANISHES: f32 = 1.25;

/// An on/off switch: a track that takes the accent and a knob that slides with a spring (a
/// reduced-motion window moves it at once).
pub struct Switch<S> {
    key: Key,
    label: String,
    on: bool,
    size: SwitchSize,
    disabled: bool,
    hide_label: bool,
    on_change: Option<Handler<S, bool>>,
}

impl<S: 'static> Switch<S> {
    /// Creates a switch in the off state with the given key and label.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Switch<S> {
        Switch {
            key: key.into(),
            label: label.into(),
            on: false,
            size: SwitchSize::Medium,
            disabled: false,
            hide_label: false,
            on_change: None,
        }
    }

    /// Sets the track & thumb size (`Small`, `Medium`, or `Large`).
    pub fn size(mut self, size: SwitchSize) -> Self {
        self.size = size;
        self
    }

    /// Sets whether the switch is on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Disables interaction when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Hides the visible label text while preserving it for assistive tools.
    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    /// Runs with the state a press asks for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the switch element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        // The track is one fill with no line round it, on and off, so the knob sits the same
        // gap from the track's edge either way. The knob keeps its off colour on the lit track,
        // so the gap reads the same in both states; only on a track of its own colour, where it
        // would vanish, does it take the accent's ink.
        let (track, hover_track) = if self.on {
            (c.accent, c.accent_hover)
        } else {
            let off = control_border(t);
            (off, hover_surface(t, off))
        };
        let knob_off = if t.scheme.is_dark() {
            c.text_strong
        } else {
            c.raised
        };
        let knob_fill = if !self.on || knob_off.contrast(c.accent) >= KNOB_VANISHES {
            knob_off
        } else {
            c.on_accent
        };
        let key = self.key.clone();
        let (track_w, track_h, knob_d) = self.size.dims();
        let switch = row()
            .size(track_w, track_h)
            .shrink(0.0)
            .pad(SWITCH_GAP)
            .radius(t.radii.pill)
            .clip()
            .fill(track)
            .hover_fill(hover_track)
            .press(t, Press::Compact)
            .align(Align::Center)
            .child(
                el().key(format!("{key}:pre"))
                    .w(0.0)
                    .grow(if self.on { 1.0 } else { 0.0 }),
            )
            .child(
                el().key(format!("{key}:knob"))
                    .size(knob_d, knob_d)
                    .shrink(0.0)
                    .radius(knob_d * 0.5)
                    .fill(knob_fill)
                    .animate(switch_spring()),
            )
            .child(
                el().key(format!("{key}:post"))
                    .w(0.0)
                    .grow(if self.on { 0.0 } else { 1.0 }),
            );
        let mut r = row()
            .key(self.key)
            .role(Role::Switch)
            .label(self.label.clone())
            .checked(self.on)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .radius(t.radii.pill)
            .child(switch);
        if self.hide_label {
            r = r.w(track_w);
        } else {
            r = r.child(
                text(self.label)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        }
        let next = !self.on;
        if let Some(h) = self.on_change {
            r = r.on_press_with(move |s, a| h(s, a, next));
        }
        pressable(t, r, self.disabled)
    }
}

/// How big a [`RadioButton`] is: its dot and its words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadioSize {
    /// A 14 px dot with small words.
    Small,
    /// A 16 px dot with body words (default).
    #[default]
    Medium,
    /// A 20 px dot with large words.
    Large,
}

impl RadioSize {
    /// The dot's side in px.
    pub fn dot(self) -> f32 {
        match self {
            RadioSize::Small => 14.0,
            RadioSize::Medium => 16.0,
            RadioSize::Large => 20.0,
        }
    }
}

/// One radio button: a dot, its words and a quiet description under them, and an error message
/// under it all when it is wrong. Pressing it, or Space on it, takes it (a radio is never turned
/// off by a press; another in its group is taken instead). With [`RadioButton::hoverable`] the
/// whole row lights under the pointer. Keys: `key` on the radio, `{key}:dot` on the taken dot,
/// `{key}:error` on the message, which also describes the radio.
pub struct RadioButton<S> {
    key: Key,
    label: String,
    description: Option<String>,
    checked: bool,
    disabled: bool,
    hoverable: bool,
    invalid: bool,
    error_message: Option<String>,
    size: RadioSize,
    position: Option<(usize, usize)>,
    on_change: Option<Handler<S, bool>>,
}

impl<S: 'static> RadioButton<S> {
    /// A radio named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> RadioButton<S> {
        RadioButton {
            key: key.into(),
            label: label.into(),
            description: None,
            checked: false,
            disabled: false,
            hoverable: false,
            invalid: false,
            error_message: None,
            size: RadioSize::Medium,
            position: None,
            on_change: None,
        }
    }

    /// Writes `words` under the label, quietly.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Whether this one is taken.
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = on;
        self
    }

    /// Dims it and takes no presses.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Lights the whole row under the pointer.
    pub fn hoverable(mut self, on: bool) -> Self {
        self.hoverable = on;
        self
    }

    /// Marks it wrong: a danger edge, and invalid for tools.
    pub fn invalid(mut self, on: bool) -> Self {
        self.invalid = on;
        self
    }

    /// Writes `words` under it in the danger colour and marks it invalid.
    pub fn error_message(mut self, words: impl Into<String>) -> Self {
        self.error_message = Some(words.into());
        self.invalid = true;
        self
    }

    /// Sets its size (medium by default).
    pub fn size(mut self, size: RadioSize) -> Self {
        self.size = size;
        self
    }

    /// Tells tools it is the `index`th of `of` in its group.
    pub fn position(mut self, index: usize, of: usize) -> Self {
        self.position = Some((index, of));
        self
    }

    /// Runs with `true` when it is taken by a press.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the radio button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let on = self.checked;
        let side = self.size.dot();
        let words = match self.size {
            RadioSize::Small => t.text.sm.size,
            RadioSize::Medium => t.text.md.size,
            RadioSize::Large => t.text.lg.size,
        };
        let dot = el()
            .size(side, side)
            .shrink(0.0)
            .radius(side * 0.5)
            .fill(c.raised)
            .border(
                1.0,
                if on {
                    c.accent
                } else if self.invalid {
                    c.danger
                } else {
                    control_border(t)
                },
            )
            .hover_fill(hover_surface(t, c.raised))
            .pressed_fill(held_surface(t, c.raised))
            .press(t, Press::Compact)
            .animate(snappy(t))
            .center()
            .child(if on {
                el().key(format!("{key}:dot"))
                    .size(side * 0.5, side * 0.5)
                    .radius(side * 0.25)
                    .fill(c.accent)
                    .enter(Transition::fade(pop_spring()).scale(0.35))
            } else {
                el()
            });
        let label = text(self.label.clone())
            .font_size(words)
            .weight(t.text.weight.medium)
            .color(c.text_strong);
        let described = self.description.is_some();
        let words_el = match self.description {
            Some(d) => col()
                .gap(2.0)
                .child(label)
                .child(text(d).font_size(t.text.sm.size).color(c.text_muted)),
            None => label,
        };
        let mut item = row()
            .key(self.key.clone())
            .role(Role::Radio)
            .label(self.label)
            .checked(on)
            .invalid(self.invalid)
            .gap(t.spacing.s2)
            .align(if described {
                Align::Start
            } else {
                Align::Center
            })
            .radius(t.radii.small)
            .child(dot)
            .child(words_el);
        if let Some((i, of)) = self.position {
            item = item.a11y_position(i, of);
        }
        if self.hoverable {
            item = item
                .pad(t.spacing.s2)
                .hover_fill(crate::look::hover(t))
                .animate(quick(t));
        }
        if self.error_message.is_some() {
            item = item.described_by(format!("{key}:error"));
        }
        if let Some(h) = self.on_change {
            item = item.on_press_with(move |s, a| h(s, a, true));
        }
        // One shape with or without the message, so the radio keeps its place in the tree and
        // its focus when the message comes and goes.
        let mut out = col()
            .gap(t.spacing.s1)
            .child(pressable(t, item, self.disabled));
        if let Some(message) = self.error_message {
            out = out.child(
                text(message)
                    .key(format!("{key}:error"))
                    .font_size(t.text.sm.size)
                    .color(c.danger),
            );
        }
        out
    }
}

/// A group of radio buttons, of which one is taken. The arrow keys walk it and take the one
/// they reach (Home and End the first and last), skipping those that are disabled. Its name is
/// `label`, which the app gives; so is each choice's.
pub struct RadioGroup<S> {
    key: Key,
    label: String,
    choices: Vec<Choice>,
    selected: Option<usize>,
    horizontal: bool,
    disabled: bool,
    invalid: bool,
    size: RadioSize,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> RadioGroup<S> {
    /// Creates a radio group from `choices`.
    pub fn new<C: Into<Choice>>(
        key: impl Into<Key>,
        label: impl Into<String>,
        choices: impl IntoIterator<Item = C>,
    ) -> RadioGroup<S> {
        RadioGroup {
            key: key.into(),
            label: label.into(),
            choices: choices.into_iter().map(Into::into).collect(),
            selected: None,
            horizontal: false,
            disabled: false,
            invalid: false,
            size: RadioSize::Medium,
            on_select: None,
        }
    }

    /// Sets the size of every radio in it (medium by default).
    pub fn size(mut self, size: RadioSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the currently selected choice index.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// The buttons sit side by side.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    /// Disables the entire radio group when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the radio group as invalid when `true`.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Runs with the position of the choice taken, by a press or by a key.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the radio group element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let count = self.choices.len();
        let mut group = if self.horizontal {
            row().gap(t.spacing.s4)
        } else {
            col().gap(t.spacing.s2)
        }
        .key(self.key.clone())
        .role(Role::RadioGroup)
        .label(self.label.clone())
        .vertical(!self.horizontal)
        .invalid(self.invalid)
        .disabled(self.disabled);
        for (i, choice) in self.choices.iter().enumerate() {
            let mut radio = RadioButton::new(format!("{key}:{i}"), choice.label.clone())
                .checked(self.selected == Some(i))
                .disabled(self.disabled || choice.disabled)
                .invalid(self.invalid)
                .size(self.size)
                .position(i, count);
            if let Some(h) = &self.on_select {
                let h = Rc::clone(h);
                radio = radio.on_change(move |s, a, _| h(s, a, i));
            }
            group = group.child(radio.build(cx));
        }
        if let Some(h) = self.on_select {
            let choices = self.choices;
            // Arrows go from where the focus is, which a Tab may have left off the taken one.
            let from = (0..choices.len())
                .find(|i| cx.is_focused(&format!("{key}:{i}")))
                .or(self.selected);
            group = group.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, from, mv) else {
                    return false;
                };
                h(s, a, to);
                a.focus(format!("{key}:{to}"));
                true
            });
        }
        group
    }
}
