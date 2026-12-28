//! Choosing with a mark: a checkbox (with a state between on and off), a switch, a radio button
//! and a radio group.

use std::rc::Rc;

use weft::{Act, Align, Builtin, ColorExt, Cx, El, Key, KeyEvent, Role, col, el, icon, row, text};

use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::look::{
    Handler, Inset, Press, Pressing, control_border, drawn_check, held_surface, hover_surface,
    ink_on_fill, mark_border, mark_enter, mark_exit, pressable, quick, snappy, switch_spring,
    tone_color,
};

/// Size scale for [`Checkbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckboxSize {
    /// Compact 14 px box with small label.
    Small,
    /// Standard 16 px box with body label (default).
    #[default]
    Medium,
    /// Prominent 20 px box with large label.
    Large,
}

impl CheckboxSize {
    fn box_side(self) -> f32 {
        match self {
            CheckboxSize::Small => 14.0,
            CheckboxSize::Medium => 16.0,
            CheckboxSize::Large => 20.0,
        }
    }

    fn glyph_size(self) -> f32 {
        match self {
            CheckboxSize::Small => 10.0,
            CheckboxSize::Medium => 12.0,
            CheckboxSize::Large => 14.0,
        }
    }
}

/// Visual style for [`Checkbox`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckboxStyle {
    /// Solid accent/tone fill when checked with rounded square corners (default).
    #[default]
    Filled,
    /// Outlined box with tinted accent border & colored checkmark on a raised/transparent fill.
    Outline,
    /// Fully circular checkbox (checklist / task completion feel).
    Circular,
    /// Selectable bordered card wrapping the checkbox, label, and optional description.
    Card,
}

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
    description: Option<String>,
    state: Check,
    size: CheckboxSize,
    style: CheckboxStyle,
    tone: Option<Tone>,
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
            description: None,
            state: Check::Off,
            size: CheckboxSize::Medium,
            style: CheckboxStyle::Filled,
            tone: None,
            disabled: false,
            hide_label: false,
            invalid: false,
            on_change: None,
        }
    }

    /// Sets the box and label size ([`CheckboxSize::Medium`] by default).
    pub fn size(mut self, size: CheckboxSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the visual style ([`CheckboxStyle::Filled`] by default).
    pub fn style(mut self, style: CheckboxStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets a semantic tone for the checked fill/border.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets a muted helper line beneath the checkbox label.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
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
        let accent = self.tone.map_or(c.accent, |tone| tone_color(t, tone));
        let on_fill = match self.tone {
            None | Some(Tone::Accent) => c.on_accent,
            Some(_) => ink_on_fill(accent),
        };
        let is_outline = self.style == CheckboxStyle::Outline;
        let is_card = self.style == CheckboxStyle::Card;
        let (fill, edge, mark_ink) = if filled {
            if is_outline {
                (accent.with_alpha(0.10), accent, accent)
            } else {
                (accent, accent, on_fill)
            }
        } else if self.invalid {
            (c.raised, c.danger, on_fill)
        } else {
            (c.raised, mark_border(t), on_fill)
        };
        let side = self.size.box_side();
        let gsz = self.size.glyph_size();
        let box_r = if self.style == CheckboxStyle::Circular {
            t.radii.pill
        } else {
            4.0
        };
        let key = self.key.clone();
        let mark = match self.state {
            Check::On => drawn_check(t, format!("{key}:mark"), gsz, mark_ink),
            Check::Mixed => el()
                .key(format!("{key}:mixed"))
                .size((side * 0.5).round(), 2.0)
                .radius(1.0)
                .fill(mark_ink)
                .enter(mark_enter())
                .exit(mark_exit(t)),
            Check::Off => el(),
        };
        let hover_on = if is_outline {
            accent.with_alpha(0.16)
        } else if self.tone.is_some() {
            hover_surface(t, accent)
        } else {
            c.accent_hover
        };
        let boxed = el()
            .size(side, side)
            .shrink(0.0)
            .radius(box_r)
            .fill(fill)
            .border(if is_outline && filled { 1.5 } else { 1.0 }, edge)
            .hover_fill(if filled {
                hover_on
            } else {
                hover_surface(t, c.raised)
            })
            .pressed_fill(if filled {
                hover_on
            } else {
                held_surface(t, c.raised)
            })
            .press(t, Press::Compact)
            .animate(snappy(t))
            .center()
            .child(mark);
        let label_size = match self.size {
            CheckboxSize::Small => t.text.sm.size,
            CheckboxSize::Medium => t.text.md.size,
            CheckboxSize::Large => t.text.lg.size,
        };
        let has_desc = self.description.is_some();
        let mut r = row()
            .key(self.key.clone())
            .role(Role::Checkbox)
            .label(self.label.clone())
            .checked(self.state == Check::On)
            .invalid(self.invalid)
            .gap(t.spacing.s2)
            .align(if has_desc {
                Align::Start
            } else {
                Align::Center
            })
            .radius(if is_card {
                t.radii.medium
            } else {
                t.radii.small
            })
            .child(if has_desc {
                boxed.margin_edges(weft::Edges {
                    top: 2.0,
                    ..weft::Edges::default()
                })
            } else {
                boxed
            });
        if is_card {
            let card_bg = if filled {
                accent.with_alpha(if t.scheme.is_dark() { 0.12 } else { 0.06 })
            } else {
                c.raised
            };
            let card_line = if filled {
                accent
            } else if self.invalid {
                c.danger
            } else {
                c.line
            };
            r = r
                .pad_xy(t.spacing.s3, t.spacing.s3)
                .fill(card_bg)
                .border(if filled { 1.5 } else { 1.0 }, card_line)
                .hover_fill(hover_surface(t, card_bg))
                .animate(quick(t));
        }
        if self.state == Check::Mixed {
            r = r.mixed();
        }
        if self.hide_label {
            // Nothing but the box to press: not the width of what it is in.
            r = r.w(side);
        } else if let Some(desc) = self.description {
            r = r.child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(self.label.clone())
                            .font_size(label_size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(text(desc).font_size(t.text.xs.size).color(c.text_muted)),
            );
        } else {
            r = r.child(
                text(self.label.clone())
                    .font_size(label_size)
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

/// The line round the track of a [`SwitchStyle::Outline`] switch.
const OUTLINE_W: f32 = 1.5;

/// The contrast under which a knob of the off colour would vanish into the lit track (an
/// accent of the same colour), and takes the accent's ink instead.
const KNOB_VANISHES: f32 = 1.25;

/// Visual style for [`Switch`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwitchStyle {
    /// Solid pill track with sliding circular thumb (default).
    #[default]
    Solid,
    /// Outlined capsule track with a crisp accent border and accent thumb when on.
    Outline,
    /// Slim horizontal rail with a prominent circular knob riding along it.
    Slim,
    /// Rounded-square modern toggle track and matching square-ish thumb.
    Square,
}

/// An on/off switch: a track that takes the accent and a knob that slides with a spring (a
/// reduced-motion window moves it at once).
pub struct Switch<S> {
    key: Key,
    label: String,
    description: Option<String>,
    on: bool,
    size: SwitchSize,
    style: SwitchStyle,
    tone: Option<Tone>,
    label_start: bool,
    icons: Option<(Builtin, Builtin)>,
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
            description: None,
            on: false,
            size: SwitchSize::Medium,
            style: SwitchStyle::Solid,
            tone: None,
            label_start: false,
            icons: None,
            disabled: false,
            hide_label: false,
            on_change: None,
        }
    }

    /// Sets the visual style ([`SwitchStyle::Solid`] by default).
    pub fn style(mut self, style: SwitchStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets a semantic tone for the active track.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets a muted description line beneath the switch label.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Places the label before the switch track when `true`.
    pub fn label_start(mut self, on: bool) -> Self {
        self.label_start = on;
        self
    }

    /// Draws `on_glyph` inside the thumb when on and `off_glyph` when off.
    pub fn icons(mut self, on_glyph: Builtin, off_glyph: Builtin) -> Self {
        self.icons = Some((on_glyph, off_glyph));
        self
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
        let accent = self.tone.map_or(c.accent, |tone| tone_color(t, tone));
        let accent_hover = if self.tone.is_some() {
            hover_surface(t, accent)
        } else {
            c.accent_hover
        };
        let (track, hover_track) = match self.style {
            SwitchStyle::Outline => {
                if self.on {
                    (
                        accent.with_alpha(if t.scheme.is_dark() { 0.22 } else { 0.14 }),
                        accent.with_alpha(if t.scheme.is_dark() { 0.30 } else { 0.20 }),
                    )
                } else {
                    (weft::Color::TRANSPARENT, hover_surface(t, c.page))
                }
            }
            _ if self.on => (accent, accent_hover),
            _ => {
                let off = control_border(t);
                (off, hover_surface(t, off))
            }
        };
        let knob_off = if t.scheme.is_dark() {
            c.text_strong
        } else {
            c.raised
        };
        let knob_fill = match self.style {
            SwitchStyle::Outline => {
                if self.on {
                    accent
                } else {
                    c.text_muted
                }
            }
            _ => {
                if !self.on || knob_off.contrast(accent) >= KNOB_VANISHES {
                    knob_off
                } else if self
                    .tone
                    .is_some_and(|tone| tone != Tone::Accent && tone != Tone::Neutral)
                {
                    weft::Color::WHITE
                } else {
                    c.on_accent
                }
            }
        };
        let key = self.key.clone();
        let (track_w, track_h, knob_d) = self.size.dims();
        // A line round the track is part of the inset: the knob gives up its width, so it is
        // as far from the frame on all four sides.
        let knob_d = if self.style == SwitchStyle::Outline {
            track_h - 2.0 * Inset::GAP
        } else {
            knob_d
        };
        let sq_nest = Inset::at(t.radii.small, SWITCH_GAP);
        let (track_r, knob_r) = match self.style {
            SwitchStyle::Square => (sq_nest.outer(), sq_nest.radius),
            _ => (t.radii.pill, knob_d * 0.5),
        };
        let mut knob = el()
            .key(format!("{key}:knob"))
            .size(knob_d, knob_d)
            .shrink(0.0)
            .radius(knob_r)
            .fill(knob_fill)
            .center()
            .animate(switch_spring());
        if let Some((on_g, off_g)) = self.icons {
            let g = if self.on { on_g } else { off_g };
            let g_ink = match self.style {
                SwitchStyle::Outline => {
                    if self.on {
                        c.on_accent
                    } else {
                        c.page
                    }
                }
                _ => {
                    if self.on {
                        accent
                    } else {
                        c.text_muted
                    }
                }
            };
            knob = knob.child(icon(g).size((knob_d * 0.62).max(8.0)).color(g_ink).el());
        }
        let switch = if self.style == SwitchStyle::Slim {
            let rail_h = (track_h * 0.42).round().max(6.0);
            let rail = el()
                .absolute()
                .left(2.0)
                .right(2.0)
                .top(((track_h - rail_h) * 0.5).round())
                .h(rail_h)
                .radius(t.radii.pill)
                .fill(track)
                .hover_fill(hover_track)
                .a11y_hidden(true);
            row()
                .size(track_w, track_h)
                .shrink(0.0)
                .pad_xy(1.0, 0.0)
                .press(t, Press::Compact)
                .align(Align::Center)
                .child(rail)
                .child(
                    el().key(format!("{key}:pre"))
                        .w(0.0)
                        .grow(if self.on { 1.0 } else { 0.0 }),
                )
                .child(knob.border(1.0, if self.on { accent } else { c.line_strong }))
                .child(
                    el().key(format!("{key}:post"))
                        .w(0.0)
                        .grow(if self.on { 0.0 } else { 1.0 }),
                )
        } else {
            let mut tr = row()
                .size(track_w, track_h)
                .shrink(0.0)
                .pad(SWITCH_GAP)
                .radius(track_r)
                .clip()
                .fill(track)
                .hover_fill(hover_track)
                .press(t, Press::Compact)
                .align(Align::Center);
            if self.style == SwitchStyle::Outline {
                tr = tr
                    .pad(Inset::GAP - OUTLINE_W)
                    .border(OUTLINE_W, if self.on { accent } else { control_border(t) });
            }
            tr.child(
                el().key(format!("{key}:pre"))
                    .w(0.0)
                    .grow(if self.on { 1.0 } else { 0.0 }),
            )
            .child(knob)
            .child(
                el().key(format!("{key}:post"))
                    .w(0.0)
                    .grow(if self.on { 0.0 } else { 1.0 }),
            )
        };
        let label_el = if self.hide_label {
            None
        } else if let Some(desc) = self.description {
            Some(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(self.label.clone())
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(text(desc).font_size(t.text.xs.size).color(c.text_muted)),
            )
        } else {
            Some(
                text(self.label.clone())
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            )
        };
        let mut r = row()
            .key(self.key)
            .role(Role::Switch)
            .label(self.label)
            .checked(self.on)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .radius(track_r);
        if self.hide_label {
            r = r.w(track_w).child(switch);
        } else if self.label_start {
            if let Some(lbl) = label_el {
                r = r.child(lbl);
            }
            r = r.child(switch);
        } else {
            r = r.child(switch);
            if let Some(lbl) = label_el {
                r = r.child(lbl);
            }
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
    glyph: Option<Builtin>,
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
            glyph: None,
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
                    mark_border(t)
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
                    .enter(mark_enter())
                    .exit(mark_exit(t))
            } else {
                el()
            });
        let label = text(self.label.clone())
            .font_size(words)
            .weight(t.text.weight.medium)
            .color(c.text_strong);
        let label = match self.glyph {
            Some(g) => row()
                .align(Align::Center)
                .gap(t.spacing.s1 + 2.0)
                .child(icon(g).size(words).color(c.text_muted).el().shrink(0.0))
                .child(label),
            None => label,
        };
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
            radio.glyph = choice.icon;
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
