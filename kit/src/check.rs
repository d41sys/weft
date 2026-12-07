//! Choosing with a mark: a checkbox (with a state between on and off), a switch, and a radio
//! group.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{Act, Align, Builtin, Cx, El, Key, KeyEvent, Role, col, el, icon, row, text};

use crate::choice::{Axis, Choice, key_move, reach};
use crate::look::{
    Handler, control_border, held_surface, hover_surface, pop_spring, pressable, quick, snappy,
    switch_spring,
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
            .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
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
        // Track has 1 px border and 2 px padding -> knob_d = track_h - 6.0 yields an exact
        // 2.0 px inset on top, bottom, left, and right.
        match self {
            SwitchSize::Small => (28.0, 16.0, 10.0),
            SwitchSize::Medium => (36.0, 20.0, 14.0),
            SwitchSize::Large => (44.0, 24.0, 18.0),
        }
    }
}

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
        let (track, hover_track, track_border) = if self.on {
            (c.accent, c.accent_hover, c.accent)
        } else {
            (c.sunken, hover_surface(t, c.sunken), control_border(t))
        };
        let knob_fill = if self.on {
            c.on_accent
        } else if t.scheme.is_dark() {
            c.text_muted
        } else {
            c.raised
        };
        let key = self.key.clone();
        let (track_w, track_h, knob_d) = self.size.dims();
        let switch = row()
            .size(track_w, track_h)
            .shrink(0.0)
            .pad(2.0)
            .radius(t.radii.pill)
            .clip()
            .fill(track)
            .border(1.0, track_border)
            .hover_fill(hover_track)
            .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
            .animate(quick(t))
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
            on_select: None,
        }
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
        let c = &t.colors;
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
            let on = self.selected == Some(i);
            let off = self.disabled || choice.disabled;
            let dot = el()
                .size(16.0, 16.0)
                .shrink(0.0)
                .radius(8.0)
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
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                .animate(snappy(t))
                .center()
                .child(if on {
                    el().key(format!("{key}:{i}:dot"))
                        .size(8.0, 8.0)
                        .radius(4.0)
                        .fill(c.accent)
                        .enter(Transition::fade(pop_spring()).scale(0.35))
                } else {
                    el()
                });
            let mut item = row()
                .key(format!("{key}:{i}"))
                .role(Role::Radio)
                .label(choice.label.clone())
                .checked(on)
                .a11y_position(i, count)
                .gap(t.spacing.s2)
                .align(Align::Center)
                .radius(t.radii.small)
                .child(dot)
                .child(
                    text(choice.label.clone())
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            if let Some(h) = &self.on_select {
                let h = Rc::clone(h);
                item = item.on_press_with(move |s, a| h(s, a, i));
            }
            group = group.child(pressable(t, item, off));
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
