//! Surfaces that hold or say something: a card, a banner, an empty state.

use std::rc::Rc;

use weft::{Act, Align, Builtin, ColorExt, Cx, El, Key, Role, col, el, icon, row, text};

use crate::choice::Tone;
use crate::look::{
    Action, PRESS_SCALE_CARD, card_surface, held_surface, hover_surface, icon_button,
    panel_surface, pressable, text_button, tone_color, tone_ink,
};

/// A card: a raised surface with an edge and room inside. Given a press it is a button as a
/// whole (a hover, a press and a ring show it), named `label`.
pub struct Card<S> {
    key: Option<Key>,
    label: Option<String>,
    pad: f32,
    children: Vec<El<S>>,
    on_press: Option<Action<S>>,
}

impl<S: 'static> Default for Card<S> {
    fn default() -> Self {
        Card::new()
    }
}

impl<S: 'static> Card<S> {
    /// Creates an empty card with default 20px padding.
    pub fn new() -> Card<S> {
        Card {
            key: None,
            label: None,
            pad: 20.0,
            children: Vec::new(),
            on_press: None,
        }
    }

    /// Sets an element key for the card.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the inner padding in pixels.
    pub fn pad(mut self, px: f32) -> Self {
        self.pad = px;
        self
    }

    /// Appends a child element to the card.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Appends multiple child elements to the card.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// The card is pressable; `label` names it for tools.
    pub fn on_press(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.label = Some(label.into());
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut card = card_surface(
            t,
            col()
                .gap(t.spacing.s3)
                .pad(self.pad)
                .children(self.children),
        );
        if let Some(k) = self.key {
            card = card.key(k);
        }
        if let Some(f) = self.on_press {
            card = pressable(
                t,
                card.role(Role::Button)
                    .label(self.label.unwrap_or_default())
                    .hover_fill(hover_surface(t, c.raised))
                    .hover_border(c.line_strong)
                    .pressed_fill(held_surface(t, c.raised))
                    .pressed_scale(PRESS_SCALE_CARD)
                    .animate(crate::look::quick(t))
                    .on_press_with(move |s, a| f(s, a)),
                false,
            );
        }
        card
    }
}

/// Visual surface style of a [`Banner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BannerVariant {
    /// Tinted semantic wash with a subtle matching border (default).
    #[default]
    Tinted,
    /// Raised card surface with a neutral border and a crisp 2 px vertical left tone rule.
    Callout,
}

/// A banner: a message in a tint of its tone (or a raised [`BannerVariant::Callout`] card with a
/// 2 px vertical accent rule) across the width of what it sits in, with a title, optional body
/// children, an action, and a way to close it when asked. Warning and danger are an alert for
/// tools, the others a status.
pub struct Banner<S> {
    key: Key,
    tone: Tone,
    variant: BannerVariant,
    title: Option<String>,
    message: String,
    children: Vec<El<S>>,
    action: Option<(String, Action<S>)>,
    dismiss: Option<(String, Action<S>)>,
}

impl<S: 'static> Banner<S> {
    /// Creates a tinted banner with semantic `tone` and body `message`.
    pub fn new(key: impl Into<Key>, tone: Tone, message: impl Into<String>) -> Banner<S> {
        Banner {
            key: key.into(),
            tone,
            variant: BannerVariant::Tinted,
            title: None,
            message: message.into(),
            children: Vec::new(),
            action: None,
            dismiss: None,
        }
    }

    /// Creates a flat bordered callout banner with a 2 px vertical tone rule.
    pub fn callout(key: impl Into<Key>, tone: Tone, message: impl Into<String>) -> Banner<S> {
        Banner::new(key, tone, message).variant(BannerVariant::Callout)
    }

    /// Sets the visual variant ([`BannerVariant::Tinted`] or [`BannerVariant::Callout`]).
    pub fn variant(mut self, variant: BannerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets an optional bold title line above the message.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Appends an extra body element below the message.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Appends multiple extra body elements below the message.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// Adds an action button to the banner.
    pub fn action(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(f)));
        self
    }

    /// A close button, named `label`.
    pub fn dismiss(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.dismiss = Some((label.into(), Rc::new(f)));
        self
    }

    /// Builds the banner element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let role = match self.tone {
            Tone::Warning | Tone::Danger => Role::Alert,
            _ => Role::Status,
        };
        let monochrome_accent = self.tone == Tone::Accent && c.accent == c.text_strong;
        let ink = if monochrome_accent {
            c.text_strong
        } else {
            tone_ink(t, self.tone)
        };

        if self.variant == BannerVariant::Callout {
            let accent = tone_color(t, self.tone);
            let glyph = match self.tone {
                Tone::Success => Builtin::CircleCheck,
                Tone::Warning | Tone::Danger => Builtin::Warning,
                Tone::Accent | Tone::Neutral => Builtin::CircleAlert,
            };

            let mut head_left = row()
                .grow(1.0)
                .min_w(0.0)
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(icon(glyph).size(15.0).color(accent).el());

            let has_title = self.title.is_some();
            if let Some(title) = self.title {
                head_left = head_left.child(
                    text(title)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                );
            } else if !self.message.is_empty() {
                head_left = head_left.child(
                    text(self.message.clone())
                        .grow(1.0)
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                );
            }

            let mut head = row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(head_left);
            if let Some((label, f)) = self.action {
                head = head.child(text_button(t, format!("{key}:action"), &label, ink, f));
            }
            if let Some((label, f)) = self.dismiss {
                head = head.child(icon_button(
                    t,
                    format!("{key}:dismiss"),
                    &label,
                    Builtin::Close,
                    c.text_muted,
                    f,
                ));
            }

            let mut body = col().grow(1.0).min_w(0.0).gap(4.0).child(head);
            if has_title && !self.message.is_empty() {
                body = body.child(
                    text(self.message)
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                );
            }
            for child in self.children {
                body = body.child(child);
            }

            return panel_surface(
                t,
                row()
                    .key(key)
                    .role(role)
                    .w_full()
                    .pad(t.spacing.s3)
                    .gap(t.spacing.s3)
                    .child(el().w(2.0).shrink(0.0).radius(t.radii.pill).fill(accent))
                    .child(body),
            );
        }

        let mark = tone_mark(self.tone, ink, c.on_accent);
        let mut words = col().grow(1.0).gap(2.0);
        if let Some(title) = self.title {
            words = words.child(
                text(title)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            );
        }
        words = words.child(
            text(self.message)
                .font_size(t.text.sm.size)
                .color(c.text_body),
        );
        for child in self.children {
            words = words.child(child);
        }
        let mark_slot = row()
            .h(t.text.sm.line)
            .align(Align::Center)
            .shrink(0.0)
            .child(mark);
        let (bg, border) = if self.tone == Tone::Neutral || monochrome_accent {
            (c.raised, c.line)
        } else {
            let base = tone_color(t, self.tone);
            let alpha = if t.scheme.is_dark() { 0.08 } else { 0.06 };
            let fill = if cx.reduce_transparency() {
                c.page.mix(base, alpha)
            } else {
                base.with_alpha(alpha)
            };
            (
                fill,
                base.with_alpha(if t.scheme.is_dark() { 0.24 } else { 0.20 }),
            )
        };
        let mut b = row()
            .key(key.clone())
            .role(role)
            .align(Align::Center)
            .gap(t.spacing.s3)
            .pad_xy(t.spacing.s4, t.spacing.s3)
            .radius(t.radii.medium)
            .fill(bg)
            .border(1.0, border)
            .child(mark_slot)
            .child(words);
        if self.action.is_some() || self.dismiss.is_some() {
            let mut trailing = row().align(Align::Center).gap(t.spacing.s1).shrink(0.0);
            if let Some((label, f)) = self.action {
                trailing = trailing.child(text_button(t, format!("{key}:action"), &label, ink, f));
            }
            if let Some((label, f)) = self.dismiss {
                trailing = trailing.child(icon_button(
                    t,
                    format!("{key}:dismiss"),
                    &label,
                    Builtin::Close,
                    c.text_muted,
                    f,
                ));
            }
            b = b.child(trailing);
        }
        b
    }
}

/// The picture that says a tone: a warning triangle, a check circle, or an info circle.
pub(crate) fn tone_mark<S>(tone: Tone, ink: weft::Color, _on: weft::Color) -> El<S> {
    let glyph = match tone {
        Tone::Warning | Tone::Danger => Builtin::Warning,
        Tone::Success => Builtin::CircleCheck,
        Tone::Accent | Tone::Neutral => Builtin::CircleAlert,
    };
    icon(glyph).size(16.0).color(ink).el().shrink(0.0)
}

/// What a place says when it has nothing to show: a picture, a title, a line, and an action.
pub struct EmptyState<S> {
    key: Key,
    glyph: Option<Builtin>,
    title: String,
    message: Option<String>,
    action: Option<(String, Action<S>)>,
}

impl<S: 'static> EmptyState<S> {
    /// Creates an empty state placeholder with the given key and heading `title`.
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> EmptyState<S> {
        EmptyState {
            key: key.into(),
            glyph: None,
            title: title.into(),
            message: None,
            action: None,
        }
    }

    /// Sets an illustration icon displayed above the title.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Sets descriptive text displayed beneath the title.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Adds a primary action button beneath the message.
    pub fn action(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(f)));
        self
    }

    /// Builds the empty state element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let mut e = col()
            .key(key.clone())
            .role(Role::Group)
            .label(self.title.clone())
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s4, t.spacing.s4);
        if let Some(g) = self.glyph {
            e = e.child(
                row()
                    .size(40.0, 40.0)
                    .radius(20.0)
                    .fill(c.sunken)
                    .center()
                    .child(icon(g).size(18.0).color(c.text_muted).el()),
            );
        }
        e = e.child(
            text(self.title)
                .font_size(t.text.md.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        if let Some(m) = self.message {
            e = e.describe(m.clone()).child(
                text(m)
                    .font_size(t.text.sm.size)
                    .color(c.text_muted)
                    .text_align(weft::TextAlign::Center)
                    .max_w(320.0),
            );
        }
        if let Some((label, f)) = self.action {
            e = e.child(
                text_button(t, format!("{key}:action"), &label, c.text_strong, f)
                    .margin_xy(0.0, t.spacing.s1)
                    .h(32.0)
                    .pad_xy(t.spacing.s3, 0.0)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .hover_border(c.line_strong),
            );
        }
        e
    }
}
