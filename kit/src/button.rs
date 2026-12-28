//! Buttons with words or a picture: theme-driven appearances, three sizes, and a busy state.

use std::rc::Rc;

use weft::{Act, Builtin, Color, ColorExt, Cursor, Cx, El, Key, Role, Theme, icon, row, text};

use crate::choice::Tone;
use crate::look::{Action, DISABLED_OPACITY, held, hover, pressable, quick, tone_ink};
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
    /// A raised button with warning text, for an action that deserves caution.
    Warning,
    /// A strong neutral fill that stands out from nearby controls.
    Contrast,
    /// A high-contrast neutral fill for form submission without an accent.
    Submit,
    /// A ghost button with muted text.
    GhostMuted,
    /// A ghost button with the quietest text.
    GhostFaint,
}

/// A fixed visual sample, not a second focus target or an actionable control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonPreview {
    Hover,
    Pressed,
    Focus,
    Disabled,
}

/// How big a button is: its height, its text and its room round it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl ButtonSize {
    /// The height of the button, which is also the width of an icon button.
    pub fn height(self) -> f32 {
        match self {
            ButtonSize::Small => 28.0,
            ButtonSize::Medium => 36.0,
            ButtonSize::Large => 44.0,
        }
    }

    fn glyph(self) -> f32 {
        match self {
            ButtonSize::Small => 14.0,
            ButtonSize::Medium => 16.0,
            ButtonSize::Large => 20.0,
        }
    }

    fn text(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::Small | ButtonSize::Medium => t.text.sm.size,
            ButtonSize::Large => t.text.md.size,
        }
    }

    fn pad(self, t: &Theme) -> f32 {
        match self {
            ButtonSize::Small => t.spacing.s3,
            ButtonSize::Medium => t.spacing.s4,
            ButtonSize::Large => t.spacing.s5,
        }
    }
}

/// The colours of a button in a variant, and in the danger tone or not.
struct Skin {
    fill: Color,
    hover: Color,
    pressed: Color,
    border: Option<Color>,
    ink: Color,
}

fn skin(t: &Theme, variant: ButtonVariant, danger: bool) -> Skin {
    let c = &t.colors;
    let tone = if danger { c.danger } else { c.accent };
    match variant {
        ButtonVariant::Primary => Skin {
            fill: tone,
            hover: if danger {
                tone.mix(c.text_strong, 0.15)
            } else {
                c.accent_hover
            },
            pressed: tone.mix(c.text_strong, 0.3),
            border: None,
            ink: c.on_accent,
        },
        ButtonVariant::Secondary | ButtonVariant::Warning => Skin {
            fill: c.raised,
            hover: hover(t),
            pressed: held(t),
            border: Some(c.line_strong),
            ink: if danger {
                c.danger
            } else if variant == ButtonVariant::Warning {
                tone_ink(t, Tone::Warning)
            } else {
                c.text_strong
            },
        },
        ButtonVariant::Contrast | ButtonVariant::Submit => {
            if danger {
                return skin(t, ButtonVariant::Primary, true);
            }
            let soft = variant == ButtonVariant::Contrast && t.scheme.is_dark();
            let fill = if soft {
                c.text_strong.mix(c.page, 0.66)
            } else {
                c.text_strong
            };
            Skin {
                fill,
                hover: fill.mix(c.page, 0.12),
                pressed: fill.mix(c.page, 0.24),
                border: None,
                ink: if soft { c.text_strong } else { c.page },
            }
        }
        ButtonVariant::Outline => Skin {
            fill: Color::TRANSPARENT,
            hover: tone.with_alpha(0.1),
            pressed: tone.with_alpha(0.2),
            border: Some(tone),
            ink: tone,
        },
        ButtonVariant::Ghost | ButtonVariant::GhostMuted | ButtonVariant::GhostFaint => Skin {
            fill: Color::TRANSPARENT,
            hover: hover(t),
            pressed: held(t),
            border: None,
            ink: if danger {
                c.danger
            } else {
                match variant {
                    ButtonVariant::GhostMuted => c.text_body,
                    ButtonVariant::GhostFaint => c.text_muted,
                    _ => c.text_strong,
                }
            },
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

    /// The box and colours shared by live buttons and fixed samples.
    fn background(&self, t: &Theme, skin: &Skin, fill: Color) -> El<S> {
        let mut b = row()
            .key(self.key.clone())
            .h(self.size.height())
            .shrink(0.0)
            .center()
            .gap(t.spacing.s2)
            .radius(t.radii.medium)
            .fill(fill);
        if let Some(line) = skin.border {
            b = b.border(1.0, line);
        }
        b
    }

    fn frame(&self, cx: &Cx) -> (El<S>, Skin) {
        let t = cx.theme();
        let skin = skin(t, self.variant, self.danger);
        let mut b = self
            .background(t, &skin, skin.fill)
            .role(Role::Button)
            .label(self.label.clone())
            .animate(quick(t));
        if !self.disabled && !self.loading {
            b = b.hover_fill(skin.hover).pressed_fill(skin.pressed);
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

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.parts.variant = variant;
        self
    }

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

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.parts.disabled = disabled;
        self
    }

    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.parts.on_press = Some(Rc::new(f));
        self
    }

    pub fn build(self, cx: &Cx) -> El<S> {
        let (b, skin) = self.parts.frame(cx);
        self.content(cx, b, skin.ink)
    }

    /// Builds a labeled, non-interactive sample with a fixed appearance.
    pub fn preview(self, cx: &Cx, state: ButtonPreview) -> El<S> {
        let t = cx.theme();
        let skin = skin(t, self.parts.variant, self.parts.danger);
        let disabled = self.parts.disabled || state == ButtonPreview::Disabled;
        let fill = match state {
            ButtonPreview::Hover if !disabled && !self.parts.loading => skin.hover,
            ButtonPreview::Pressed if !disabled && !self.parts.loading => skin.pressed,
            _ => skin.fill,
        };
        let b = self.parts.background(t, &skin, fill);
        let b = self.content(cx, b, skin.ink);
        if disabled {
            b.opacity(DISABLED_OPACITY)
        } else if state == ButtonPreview::Focus {
            // Same two-point stroke and gap as the live focus ring.
            row()
                .pad(2.0)
                .radius(t.radii.medium + 4.0)
                .border(2.0, t.colors.focus_ring)
                .child(b)
        } else {
            b
        }
    }

    fn content(self, cx: &Cx, b: El<S>, ink: Color) -> El<S> {
        let t = cx.theme();
        let size = self.parts.size;
        let mut b = b.pad_xy(size.pad(t), 0.0);
        if self.parts.loading {
            b = b.child(self.parts.spinner(cx, ink));
        } else if let Some(g) = self.glyph {
            b = b.child(icon(g).size(size.glyph()).color(ink).el());
        }
        b.child(
            text(self.parts.label)
                .font_size(size.text(t))
                .weight(t.text.weight.semibold)
                .color(ink),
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

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.parts.size = size;
        self
    }

    pub fn danger(mut self, danger: bool) -> Self {
        self.parts.danger = danger;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.parts.loading = loading;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.parts.disabled = disabled;
        self
    }

    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.parts.on_press = Some(Rc::new(f));
        self
    }

    pub fn build(self, cx: &Cx) -> El<S> {
        let (b, skin) = self.parts.frame(cx);
        let side = self.parts.size.height();
        let b = b.w(side);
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
