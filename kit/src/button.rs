//! Buttons: [`Button`], [`IconButton`], and [`CopyButton`], in the four looks and three sizes
//! the kit has, with a state for work in progress and a danger tone.

use std::rc::Rc;

use weft::{Act, Builtin, Color, ColorExt, Cursor, Cx, El, Key, Role, Theme, icon, row, text};

use crate::look::{
    Action, PRESS_SCALE, held, held_surface, hover, hover_surface, pressable, quick,
};
use crate::progress::Spinner;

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

/// How big a button is: its height, its text and its room round it (`32` / `36` / `40` px).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    /// Compact 32px height (`h-8`).
    Small,
    /// Standard 36px height (`h-9`).
    #[default]
    Medium,
    /// Prominent 40px height (`h-10`).
    Large,
}

impl ButtonSize {
    /// The height of the button, which is also the width of an icon button.
    pub fn height(self) -> f32 {
        match self {
            ButtonSize::Small => 32.0,
            ButtonSize::Medium => 36.0,
            ButtonSize::Large => 40.0,
        }
    }

    pub(crate) fn glyph(self) -> f32 {
        match self {
            ButtonSize::Small => 14.0,
            ButtonSize::Medium => 16.0,
            ButtonSize::Large => 18.0,
        }
    }

    pub(crate) fn text(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::Small | ButtonSize::Medium => t.text.sm.size,
            ButtonSize::Large => t.text.md.size,
        }
    }

    pub(crate) fn line(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::Small | ButtonSize::Medium => t.text.sm.line,
            ButtonSize::Large => t.text.md.line,
        }
    }

    pub(crate) fn resolved_height(self, t: &Theme) -> f32 {
        let pad_y = match self {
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
            ButtonSize::Small => t.spacing.s3,
            ButtonSize::Medium => t.spacing.s4,
            ButtonSize::Large => t.spacing.s5,
        }
    }

    pub(crate) fn radius(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::Small => t.radii.small,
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
            let fill = if danger && t.scheme.is_dark() {
                tone.mix(Color::BLACK, 0.25)
            } else {
                tone
            };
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
    loading: bool,
    disabled: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> Parts<S> {
    fn new(key: Key, label: String) -> Parts<S> {
        Parts {
            key,
            label,
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            danger: false,
            loading: false,
            disabled: false,
            on_press: None,
        }
    }

    /// The button without its content: its box, its colours, and what a press does. `label` is
    /// the name tools have of it.
    fn frame(&self, cx: &Cx) -> (El<S>, Skin) {
        let t = cx.theme();
        let skin = skin(t, self.variant, self.danger);
        let mut b = row()
            .key(self.key.clone())
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.label.clone())
            .shrink(0.0)
            .center()
            .gap(if self.size == ButtonSize::Small {
                6.0
            } else {
                t.spacing.s2
            })
            .radius(self.size.radius(t))
            .fill(skin.fill)
            .animate(quick(t));
        if let Some(line) = skin.border {
            b = b.border(1.0, line);
            if !self.disabled && !self.loading && !self.danger {
                b = b.hover_border(t.colors.line_strong);
            }
        }
        if !self.disabled && !self.loading {
            b = b
                .hover_fill(skin.hover)
                .pressed_fill(skin.pressed)
                .pressed_scale(PRESS_SCALE);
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
}

/// A button with words, and, if it has one, a picture before them. Space and Enter press it; the
/// ring shows while the keyboard has the focus. While it is [`Button::loading`] a spinner takes
/// the place of the picture, tools are told it is busy, and a press does nothing.
pub struct Button<S> {
    parts: Parts<S>,
    glyph: Option<Builtin>,
}

impl<S: 'static> Button<S> {
    /// `label` is the words on the button (and its name for tools).
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Button<S> {
        Button {
            parts: Parts::new(key.into(), label.into()),
            glyph: None,
        }
    }

    /// Sets the visual style variant.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.parts.variant = variant;
        self
    }

    /// Sets the button size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.parts.size = size;
        self
    }

    /// The danger colour in the place of the accent, for what cannot be undone.
    pub fn danger(mut self, danger: bool) -> Self {
        self.parts.danger = danger;
        self
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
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

    /// Builds the button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (b, skin) = self.parts.frame(cx);
        let size = self.parts.size;
        let mut b = b.h(size.resolved_height(t)).pad_xy(size.pad(t), 0.0);
        if self.parts.loading {
            b = b.child(self.parts.spinner(cx, skin.ink));
        } else if let Some(g) = self.glyph {
            b = b.child(icon(g).size(size.glyph()).color(skin.ink).el());
        }
        b.child(
            text(self.parts.label.clone())
                .font_size(size.text(t))
                .weight(t.text.weight.medium)
                .color(skin.ink),
        )
    }
}

/// A square button with a picture and a name, which is all a tool has of it. The same variants,
/// sizes, loading and danger as [`Button`].
pub struct IconButton<S> {
    parts: Parts<S>,
    glyph: Builtin,
}

impl<S: 'static> IconButton<S> {
    /// Creates an icon button with accessible `label` and `glyph`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, glyph: Builtin) -> IconButton<S> {
        let mut parts = Parts::new(key.into(), label.into());
        parts.variant = ButtonVariant::Ghost;
        IconButton { parts, glyph }
    }

    /// Ghost unless told otherwise.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.parts.variant = variant;
        self
    }

    /// Sets the button size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.parts.size = size;
        self
    }

    /// Uses the danger colour in place of the accent when `true`.
    pub fn danger(mut self, danger: bool) -> Self {
        self.parts.danger = danger;
        self
    }

    /// Shows a spinner and suppresses presses while `true`.
    pub fn loading(mut self, loading: bool) -> Self {
        self.parts.loading = loading;
        self
    }

    /// Disables interaction when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.parts.disabled = disabled;
        self
    }

    /// Sets the press handler.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.parts.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the icon button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let (b, skin) = self.parts.frame(cx);
        let side = self.parts.size.height();
        let b = b.w(side).h(side);
        if self.parts.loading {
            b.child(self.parts.spinner(cx, skin.ink))
        } else {
            b.child(
                icon(self.glyph)
                    .size(self.parts.size.glyph())
                    .color(skin.ink)
                    .el(),
            )
        }
    }
}

/// One-click clipboard copy button that copies `text` via [`Act::copy`] and shows a checkmark
/// confirmation while `copied` is `true`.
pub struct CopyButton<S> {
    key: Key,
    label: String,
    payload: String,
    copied: bool,
    on_copy: Option<Action<S>>,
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
            on_copy: None,
        }
    }

    /// Optional callback invoked after copying (e.g. to flip `copied = true`).
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the copy button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let payload = self.payload;
        let cb = self.on_copy;
        let (glyph, ink) = if self.copied {
            (Builtin::Check, c.success)
        } else {
            (Builtin::Copy, c.text_muted)
        };
        let btn = row()
            .key(self.key)
            .role(Role::Button)
            .label(self.label)
            .size(28.0, 28.0)
            .shrink(0.0)
            .radius(t.radii.small)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
            .animate(quick(t))
            .center()
            .child(icon(glyph).size(14.0).color(ink).el())
            .on_press_with(move |s, a| {
                a.copy(payload.clone());
                if let Some(f) = &cb {
                    f(s, a);
                }
            });
        pressable(t, btn, false)
    }
}
