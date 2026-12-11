//! Buttons: [`Button`], [`IconButton`], and [`CopyButton`], in the four looks and five sizes
//! (24 to 40 px) the kit has, with a toggle state, a state for work in progress, a tone for
//! their ink and a danger tone. Every button of the kit is one of these.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Builtin, Color, ColorExt, Cursor, Cx, El, Family, Icon, Key, Role, Theme, el, icon, row,
    text,
};

use crate::choice::Tone;
use crate::look::{
    Action, Inset, Press, Pressing, held, held_surface, hover, hover_selected, hover_surface,
    pop_spring, pressable, quick, selected_fill, slip_spring, solid_danger_fill, tone_ink,
};
use crate::progress::Spinner;

/// Where a button sits in a strip of buttons drawn as one, such as the halves of a split button.
/// The strip draws the line of the variant round them, if it has one; a joined button draws no
/// line of its own, fills the height inside the strip's line, and is round only on the strip's
/// outer side, concentric with the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joined {
    /// The first button: round at the start.
    First,
    /// The last button: round at the end.
    Last,
}

/// How a button is drawn, from the one that asks most to the one that asks least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// A fill of the accent (of the danger colour for a danger button): the one thing to do.
    #[default]
    Primary,
    /// A raised fill with a line round it, for the other things.
    Secondary,
    /// A line and words in the accent, and no fill.
    Outline,
    /// Nothing but its words until the pointer is on it.
    Ghost,
}

/// How big a button is: its height, its text and its room round it, from `24` to `40` px. An
/// [`IconButton`] is as wide as it is high.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    /// 24 px: the buttons inside a row, a tag or a field (close, clear, reveal).
    XSmall,
    /// 28 px: toolbars, banners, toasts and the actions of a card.
    Compact,
    /// 32 px (`h-8`).
    Small,
    /// 36 px (`h-9`), the size of a field.
    #[default]
    Medium,
    /// 40 px (`h-10`), for the one thing on a page.
    Large,
}

impl ButtonSize {
    /// The height of the button, which is also the width of an icon button.
    pub fn height(self) -> f32 {
        match self {
            ButtonSize::XSmall => 24.0,
            ButtonSize::Compact => 28.0,
            ButtonSize::Small => 32.0,
            ButtonSize::Medium => 36.0,
            ButtonSize::Large => 40.0,
        }
    }

    /// The size of the picture on a button of this size.
    pub fn glyph(self) -> f32 {
        match self {
            ButtonSize::XSmall | ButtonSize::Compact | ButtonSize::Small => 14.0,
            ButtonSize::Medium => 16.0,
            ButtonSize::Large => 18.0,
        }
    }

    pub(crate) fn text(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::XSmall => t.text.xs.size,
            ButtonSize::Compact | ButtonSize::Small | ButtonSize::Medium => t.text.sm.size,
            ButtonSize::Large => t.text.md.size,
        }
    }

    pub(crate) fn line(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::XSmall => t.text.xs.line,
            ButtonSize::Compact | ButtonSize::Small | ButtonSize::Medium => t.text.sm.line,
            ButtonSize::Large => t.text.md.line,
        }
    }

    pub(crate) fn resolved_height(self, t: &Theme) -> f32 {
        let pad_y = match self {
            ButtonSize::XSmall | ButtonSize::Compact => 4.0,
            ButtonSize::Small => 8.0,
            ButtonSize::Medium | ButtonSize::Large => 12.0,
        };
        let line = self.line(t).max(self.text(t) * 1.35);
        if line.is_finite() {
            self.height().max(line + pad_y)
        } else {
            self.height()
        }
    }

    pub(crate) fn pad(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::XSmall | ButtonSize::Compact => t.spacing.s2,
            ButtonSize::Small => t.spacing.s3,
            ButtonSize::Medium => t.spacing.s4,
            ButtonSize::Large => t.spacing.s5,
        }
    }

    pub(crate) fn gap(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::XSmall | ButtonSize::Compact | ButtonSize::Small => 6.0,
            ButtonSize::Medium | ButtonSize::Large => t.spacing.s2,
        }
    }

    pub(crate) fn radius(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::XSmall | ButtonSize::Compact | ButtonSize::Small => t.radii.small,
            ButtonSize::Medium | ButtonSize::Large => t.radii.medium,
        }
    }
}

/// The colours of a button in a variant, and in the danger tone or not.
pub(crate) struct Skin {
    pub(crate) fill: Color,
    pub(crate) hover: Color,
    pub(crate) pressed: Color,
    pub(crate) border: Option<Color>,
    pub(crate) ink: Color,
}

pub(crate) fn skin(t: &Theme, variant: ButtonVariant, danger: bool) -> Skin {
    let c = &t.colors;
    let tone = if danger { c.danger } else { c.accent };
    match variant {
        ButtonVariant::Primary => {
            let fill = if danger { solid_danger_fill(t) } else { tone };
            let hover_bg = if danger {
                fill.mix(Color::BLACK, 0.12)
            } else {
                c.accent_hover
            };
            let pressed_bg = if danger {
                fill.mix(Color::BLACK, 0.24)
            } else if c.accent.luminance() < 0.03 {
                c.accent.mix(Color::WHITE, 0.22)
            } else if c.accent.luminance() > 0.80 {
                c.accent.mix(Color::BLACK, 0.22)
            } else {
                tone.mix(c.text_strong, 0.26)
            };
            Skin {
                fill,
                hover: hover_bg,
                pressed: pressed_bg,
                border: None,
                ink: if danger { Color::WHITE } else { c.on_accent },
            }
        }
        ButtonVariant::Secondary => Skin {
            fill: c.sunken,
            hover: hover_surface(t, c.sunken),
            pressed: held_surface(t, c.sunken),
            border: None,
            ink: if danger { c.danger } else { c.text_strong },
        },
        ButtonVariant::Outline => Skin {
            fill: c.raised,
            hover: if danger {
                c.raised
                    .mix(c.danger, if t.scheme.is_dark() { 0.16 } else { 0.08 })
            } else {
                hover_surface(t, c.raised)
            },
            pressed: if danger {
                c.raised
                    .mix(c.danger, if t.scheme.is_dark() { 0.26 } else { 0.14 })
            } else {
                held_surface(t, c.raised)
            },
            border: Some(if danger {
                c.danger.with_alpha(0.55)
            } else {
                c.line
            }),
            ink: if danger { c.danger } else { c.text_strong },
        },
        ButtonVariant::Ghost => Skin {
            fill: Color::TRANSPARENT,
            hover: if danger {
                c.danger
                    .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.08 })
            } else {
                hover(t)
            },
            pressed: if danger {
                c.danger
                    .with_alpha(if t.scheme.is_dark() { 0.26 } else { 0.14 })
            } else {
                held(t)
            },
            border: None,
            ink: if danger { c.danger } else { c.text_strong },
        },
    }
}

/// The parts the two buttons share.
struct Parts<S> {
    key: Key,
    label: String,
    variant: ButtonVariant,
    size: ButtonSize,
    danger: bool,
    tone: Option<Tone>,
    selected: Option<bool>,
    expanded: Option<bool>,
    loading: bool,
    disabled: bool,
    on_press: Option<Action<S>>,
    joined: Option<Joined>,
    turn: Option<f32>,
    swap: Option<String>,
}

impl<S: 'static> Parts<S> {
    fn new(key: Key, label: String, variant: ButtonVariant) -> Parts<S> {
        Parts {
            key,
            label,
            variant,
            size: ButtonSize::default(),
            danger: false,
            tone: None,
            selected: None,
            expanded: None,
            loading: false,
            disabled: false,
            on_press: None,
            joined: None,
            turn: None,
            swap: None,
        }
    }

    /// The colours of the button, with its tone and its selected state.
    fn skin(&self, t: &Theme) -> Skin {
        let c = &t.colors;
        let mut sk = skin(t, self.variant, self.danger);
        if self.variant == ButtonVariant::Primary {
            // A primary toggle is lit when on; off, it is a wash of its colour with its colour
            // for ink, so the two states read apart.
            if self.selected == Some(false) {
                let base = if self.danger { c.danger } else { c.accent };
                let dark = t.scheme.is_dark();
                sk.fill = base.with_alpha(if dark { 0.16 } else { 0.10 });
                sk.hover = base.with_alpha(if dark { 0.24 } else { 0.16 });
                sk.pressed = base.with_alpha(if dark { 0.32 } else { 0.22 });
                sk.ink = if self.danger {
                    c.danger
                } else {
                    tone_ink(t, Tone::Accent)
                };
            }
        } else {
            if let Some(on) = self.selected {
                let base = match self.variant {
                    ButtonVariant::Secondary => Some(c.sunken),
                    ButtonVariant::Outline => Some(c.raised),
                    _ => None,
                };
                if on {
                    sk.fill = base.map_or_else(|| selected_fill(t), |b| held_surface(t, b));
                    sk.hover = base.map_or_else(
                        || hover_selected(t),
                        |b| hover_surface(t, held_surface(t, b)),
                    );
                } else if !self.danger {
                    sk.ink = c.text_muted;
                }
            }
            if let Some(tone) = self.tone {
                sk.ink = match tone {
                    Tone::Neutral => c.text_muted,
                    Tone::Accent if c.accent == c.text_strong => c.text_strong,
                    tone => tone_ink(t, tone),
                };
            }
        }
        sk
    }

    /// The button without its content: its box, its colours, and what a press does. `label` is
    /// the name tools have of it.
    fn frame(&self, cx: &Cx, press: Press) -> (El<S>, Skin) {
        let t = cx.theme();
        let skin = self.skin(t);
        let mut b = row()
            .key(self.key.clone())
            .role(Role::Button)
            .label(self.label.clone())
            .shrink(0.0)
            .center()
            .gap(self.size.gap(t))
            .fill(skin.fill)
            .animate(quick(t));
        b = match self.joined {
            None => b.radius(self.size.radius(t)),
            Some(at) => {
                // Inside the strip's line, when the variant has one.
                let line = if skin.border.is_some() { 1.0 } else { 0.0 };
                let r = Inset::at(self.size.radius(t), line).radius;
                b.h_full().radius_corners(match at {
                    Joined::First => [r, 0.0, 0.0, r],
                    Joined::Last => [0.0, r, r, 0.0],
                })
            }
        };
        if let Some(on) = self.selected {
            b = b.checked(on);
            if on && self.variant != ButtonVariant::Primary {
                // In a bar that holds one light (`El::hover_group`), the button under the
                // pointer or the keyboard takes it, and this one shows as it does when off.
                b = b.yield_fill(self::skin(t, self.variant, self.danger).fill);
            }
        }
        if let Some(open) = self.expanded {
            b = b.expanded(open);
        }
        if let Some(line) = skin.border.filter(|_| self.joined.is_none()) {
            b = b.border(1.0, line);
            if !self.disabled && !self.loading && !self.danger {
                b = b.hover_border(t.colors.line_strong);
            }
        }
        if !self.disabled && !self.loading {
            b = b.hover_fill(skin.hover).pressed_fill(skin.pressed);
            if self.expanded.is_none() {
                b = b.press(t, press);
            }
            if let Some(f) = &self.on_press {
                let f = Rc::clone(f);
                b = b.on_press_with(move |s, a| f(s, a));
            }
        }
        let b = pressable(t, b, self.disabled);
        if self.loading {
            // At work: it keeps its place in the order of the keys, says so to tools, and does
            // nothing when pressed.
            return (b.busy(true).cursor(Cursor::Default), skin);
        }
        (b, skin)
    }

    fn spinner(&self, cx: &Cx, ink: Color) -> El<S> {
        Spinner::new(format!("{}:busy", self.key.as_str()), "")
            .size(self.size.glyph())
            .ink(ink)
            .build(cx)
    }

    /// The picture of the button, turned by `turn` if it has one.
    fn glyph(&self, glyph: Icon, ink: Color) -> El<S> {
        let g = icon(glyph).size(self.size.glyph()).color(ink).el();
        if let Some(tag) = &self.swap {
            let swap = Transition::fade(pop_spring()).scale(0.5);
            return g
                .key(format!("{}:glyph:{tag}", self.key.as_str()))
                .enter(swap)
                .exit(swap);
        }
        match self.turn {
            Some(deg) => g
                .key(format!("{}:glyph", self.key.as_str()))
                .rotate(deg)
                .animate(slip_spring()),
            None => g,
        }
    }
}

/// The builder methods the two buttons share, written once.
macro_rules! shared_builders {
    () => {
        /// Sets the visual style variant.
        pub fn variant(mut self, variant: ButtonVariant) -> Self {
            self.parts.variant = variant;
            self
        }

        /// Sets the size, from [`ButtonSize::XSmall`] (24 px) to [`ButtonSize::Large`] (40 px).
        pub fn size(mut self, size: ButtonSize) -> Self {
            self.parts.size = size;
            self
        }

        /// The danger colour in the place of the accent, for what cannot be undone.
        pub fn danger(mut self, danger: bool) -> Self {
            self.parts.danger = danger;
            self
        }

        /// Draws the words and the picture in a tone in place of the variant's ink (not on a
        /// primary button): [`Tone::Neutral`] is the quiet ink of a close or a clear button.
        pub fn tone(mut self, tone: Tone) -> Self {
            self.parts.tone = Some(tone);
            self
        }

        /// Makes the button a toggle that is on (`true`) or off (`false`): tools hear it as
        /// pressed or not, and an `on` button is lit while an `off` one is quiet.
        pub fn selected(mut self, on: bool) -> Self {
            self.parts.selected = Some(on);
            self
        }

        /// Makes the button the header of something it opens and closes (a section, more
        /// lines): tools hear whether it is `open`, and it does not sink when pressed, as only
        /// what it opens moves.
        pub fn expanded(mut self, open: bool) -> Self {
            self.parts.expanded = Some(open);
            self
        }

        /// Work is going on: the button shows a spinner, says it is busy and takes no press.
        pub fn loading(mut self, loading: bool) -> Self {
            self.parts.loading = loading;
            self
        }

        /// Disables pointer and keyboard interaction when `true`.
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.parts.disabled = disabled;
            self
        }

        /// Sets the press handler.
        pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
            self.parts.on_press = Some(Rc::new(f));
            self
        }

        /// Sits the button in a strip of buttons drawn as one, at `at`.
        pub(crate) fn joined(mut self, at: Joined) -> Self {
            self.parts.joined = Some(at);
            self
        }
    };
}

/// A button with words, and, if it has one, a picture before them. Space and Enter press it; the
/// ring shows while the keyboard has the focus. While it is [`Button::loading`] a spinner takes
/// the place of the picture, tools are told it is busy, and a press does nothing. Given
/// [`Button::selected`] it is a toggle.
pub struct Button<S> {
    parts: Parts<S>,
    glyph: Option<Icon>,
    lead: Option<El<S>>,
    trailing: Option<Icon>,
    corner: Option<El<S>>,
    stacked: bool,
    mono: bool,
}

impl<S: 'static> Button<S> {
    /// `label` is the words on the button (and its name for tools). Primary unless told
    /// otherwise.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Button<S> {
        Button {
            parts: Parts::new(key.into(), label.into(), ButtonVariant::Primary),
            glyph: None,
            lead: None,
            trailing: None,
            corner: None,
            stacked: false,
            mono: false,
        }
    }

    shared_builders!();

    /// A picture before the words.
    pub fn icon(mut self, glyph: impl Into<Icon>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// Something drawn before the words in the place of [`Button::icon`], such as a colour
    /// swatch or an avatar. Like the icon, it gives way to the spinner while the button is
    /// loading. It wins over `icon` when both are given.
    pub fn lead(mut self, lead: El<S>) -> Self {
        self.lead = Some(lead);
        self
    }

    /// A picture after the words, such as a chevron or an arrow, at the same size as
    /// [`Button::icon`]. It stays while the button is loading.
    pub fn trailing_icon(mut self, glyph: impl Into<Icon>) -> Self {
        self.trailing = Some(glyph.into());
        self
    }

    /// Lays the picture over the words (a tab of a bottom bar, a tile of a sheet) in place of
    /// beside them. The button is as high as the two need, and at least its size's height.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }

    /// A mark over the top right of the picture of a [`Button::stacked`] button: a count, a dot.
    pub(crate) fn corner(mut self, mark: El<S>) -> Self {
        self.corner = Some(mark);
        self
    }

    /// Sets the words in the monospace family: a secret, a code.
    pub(crate) fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// Builds the button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (b, skin) = self.parts.frame(cx, Press::Standard);
        let size = self.parts.size;
        if self.stacked {
            return self.build_stacked(cx, b, skin);
        }
        let mut b = b.pad_xy(size.pad(t), 0.0);
        if self.parts.joined.is_none() {
            b = b.h(size.resolved_height(t));
        }
        if self.parts.loading {
            b = b.child(self.parts.spinner(cx, skin.ink));
        } else if let Some(lead) = self.lead {
            b = b.child(lead);
        } else if let Some(g) = self.glyph {
            b = b.child(self.parts.glyph(g, skin.ink));
        }
        // A button whose words are empty (its lead says it all) draws none, so no gap is left
        // for them.
        if !self.parts.label.is_empty() {
            let mut words = text(self.parts.label.clone())
                .font_size(size.text(t))
                .weight(t.text.weight.medium)
                .color(skin.ink);
            if self.mono {
                words = words.family(Family::Mono);
            }
            b = b.child(words);
        }
        match self.trailing {
            Some(g) => b.child(icon(g).size(size.glyph()).color(skin.ink).el()),
            None => b,
        }
    }

    /// The picture over the words, in a column inside the button's frame.
    fn build_stacked(self, cx: &Cx, b: El<S>, skin: Skin) -> El<S> {
        let t = cx.theme();
        let size = self.parts.size;
        let mut stack = weft::col().align(weft::Align::Center).gap(2.0);
        if self.parts.loading {
            stack = stack.child(self.parts.spinner(cx, skin.ink));
        } else if let Some(g) = self.glyph {
            let side = size.glyph() + 4.0;
            let picture = icon(g).size(side).color(skin.ink).el();
            stack = stack.child(match self.corner {
                // The mark starts past the middle of the picture and rides over its corner.
                Some(mark) => el()
                    .size(side, side)
                    .child(picture)
                    .child(mark.absolute().left(side * 0.55).top(-6.0)),
                None => picture,
            });
        }
        stack = stack.child(
            text(self.parts.label.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(skin.ink)
                .wrap(false),
        );
        b.min_h(size.height())
            .pad_xy(t.spacing.s2, t.spacing.s1 + 2.0)
            .child(stack)
    }
}

/// A square button with a picture and a name, which is all a tool has of it. The same variants,
/// sizes, tone, toggle state, loading and danger as [`Button`]; ghost unless told otherwise.
pub struct IconButton<S> {
    parts: Parts<S>,
    glyph: Icon,
}

impl<S: 'static> IconButton<S> {
    /// Creates an icon button with accessible `label` and `glyph`: a [`Builtin`] or any
    /// [`Icon`] (an app's or a brand's SVG).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        glyph: impl Into<Icon>,
    ) -> IconButton<S> {
        IconButton {
            parts: Parts::new(key.into(), label.into(), ButtonVariant::Ghost),
            glyph: glyph.into(),
        }
    }

    shared_builders!();

    /// Turns the picture by `degrees`, on a spring when it changes: a chevron that opens a
    /// row, a plus that becomes a cross.
    pub(crate) fn turn(mut self, degrees: f32) -> Self {
        self.parts.turn = Some(degrees);
        self
    }

    /// Keys the picture by `tag`, so a new picture (send that becomes stop) pops in while the
    /// old one shrinks away, and the button itself, with the focus on it, stays.
    pub(crate) fn swap(mut self, tag: impl Into<String>) -> Self {
        self.parts.swap = Some(tag.into());
        self
    }

    /// Builds the icon button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let (b, skin) = self.parts.frame(cx, Press::Compact);
        let side = self.parts.size.height();
        let b = if self.parts.joined.is_some() {
            b.w(side)
        } else {
            b.w(side).h(side)
        };
        if self.parts.loading {
            b.child(self.parts.spinner(cx, skin.ink))
        } else {
            b.child(self.parts.glyph(self.glyph, skin.ink))
        }
    }
}

/// Reads a text from the state when it is needed: what a copy button copies.
pub(crate) type ReadText<S> = Rc<dyn Fn(&S) -> String>;

/// An [`IconButton`] that copies `payload` to the clipboard ([`Act::copy`]) and shows a check
/// in the success tone while `copied` is `true`.
pub struct CopyButton<S> {
    key: Key,
    label: String,
    payload: String,
    copied: bool,
    size: ButtonSize,
    on_copy: Option<Action<S>>,
    from: Option<ReadText<S>>,
}

impl<S: 'static> CopyButton<S> {
    /// Creates a copy button that copies `payload` to the system clipboard when pressed.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        payload: impl Into<String>,
        copied: bool,
    ) -> CopyButton<S> {
        CopyButton {
            key: key.into(),
            label: label.into(),
            payload: payload.into(),
            copied,
            size: ButtonSize::Compact,
            on_copy: None,
            from: None,
        }
    }

    /// Copies what `f` reads from the state when the button is pressed, instead of `payload`:
    /// for a text too long to copy into the button each time it is built.
    pub fn payload_from(mut self, f: impl Fn(&S) -> String + 'static) -> Self {
        self.from = Some(Rc::new(f));
        self
    }

    /// Sets the size ([`ButtonSize::Compact`], 28 px, unless told otherwise).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Optional callback invoked after copying (e.g. to flip `copied = true`).
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the copy button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let payload = self.payload;
        let from = self.from;
        let cb = self.on_copy;
        let (glyph, tone) = if self.copied {
            (Builtin::Check, Tone::Success)
        } else {
            (Builtin::Copy, Tone::Neutral)
        };
        IconButton::new(self.key, self.label, glyph)
            .size(self.size)
            .tone(tone)
            .on_press(move |s, a| {
                a.copy(match &from {
                    Some(f) => f(s),
                    None => payload.clone(),
                });
                if let Some(f) = &cb {
                    f(s, a);
                }
            })
            .build(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_primary_toggle_reads_apart_on_and_off() {
        for t in [Theme::light(), Theme::dark()] {
            let skin = |on: bool| {
                let mut parts =
                    Parts::<()>::new(Key::from("b"), "Bold".into(), ButtonVariant::Primary);
                parts.selected = Some(on);
                parts.skin(&t)
            };
            let (on, off) = (skin(true), skin(false));
            assert_ne!(on.fill, off.fill);
            assert_ne!(on.ink, off.ink);
        }
    }
}
