//! Surfaces that hold or say something: a card, a banner, an empty state.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, icon, row, text};

use crate::choice::Tone;
use crate::look::{
    Action, held, hover, icon_button, pressable, text_button, tone_color, tone_ink, tone_tint_for,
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
        let mut card = col()
            .gap(t.spacing.s3)
            .pad(self.pad)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .children(self.children);
        if let Some(k) = self.key {
            card = card.key(k);
        }
        if let Some(f) = self.on_press {
            card = pressable(
                t,
                card.role(Role::Button)
                    .label(self.label.unwrap_or_default())
                    .hover_fill(hover(t))
                    .hover_border(c.line_strong)
                    .pressed_fill(held(t))
                    .pressed_scale(0.99)
                    .animate(crate::look::quick(t))
                    .on_press_with(move |s, a| f(s, a)),
                false,
            );
        }
        card
    }
}

/// A banner: a message in a tint of its tone across the width of what it sits in, with a title,
/// an action and a way to close it when asked. Warning and danger are an alert for tools, the
/// others a status.
pub struct Banner<S> {
    key: Key,
    tone: Tone,
    title: Option<String>,
    message: String,
    action: Option<(String, Action<S>)>,
    dismiss: Option<(String, Action<S>)>,
}

impl<S: 'static> Banner<S> {
    /// Creates a banner with semantic `tone` and body `message`.
    pub fn new(key: impl Into<Key>, tone: Tone, message: impl Into<String>) -> Banner<S> {
        Banner {
            key: key.into(),
            tone,
            title: None,
            message: message.into(),
            action: None,
            dismiss: None,
        }
    }

    /// Sets an optional bold title line above the message.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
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
        let key = self.key.as_str().to_string();
        let ink = tone_ink(t, self.tone);
        let mark = tone_mark(self.tone, ink, t.colors.on_accent);
        let has_title = self.title.is_some();
        let mut words = col().grow(1.0).gap(2.0);
        if let Some(title) = self.title {
            words = words.child(
                text(title)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(t.colors.text_strong),
            );
        }
        words = words.child(
            text(self.message)
                .font_size(t.text.sm.size)
                .color(if has_title {
                    t.colors.text_muted
                } else {
                    t.colors.text_body
                }),
        );
        let mark_slot = row()
            .h(t.text.sm.line)
            .align(Align::Center)
            .shrink(0.0)
            .child(mark);
        let mut b = row()
            .key(key.clone())
            .role(match self.tone {
                Tone::Warning | Tone::Danger => Role::Alert,
                _ => Role::Status,
            })
            .align(if has_title {
                Align::Start
            } else {
                Align::Center
            })
            .gap(t.spacing.s3)
            .pad_xy(t.spacing.s4, t.spacing.s3)
            .radius(t.radii.medium)
            .fill(tone_tint_for(cx, self.tone))
            .border(
                1.0,
                if self.tone == Tone::Neutral {
                    t.colors.line
                } else {
                    tone_color(t, self.tone).with_alpha(0.32)
                },
            )
            .child(mark_slot)
            .child(words);
        if let Some((label, f)) = self.action {
            b = b.child(text_button(t, format!("{key}:action"), &label, ink, f));
        }
        if let Some((label, f)) = self.dismiss {
            b = b.child(icon_button(
                t,
                format!("{key}:dismiss"),
                &label,
                Builtin::Close,
                t.colors.text_muted,
                f,
            ));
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
            e = e.child(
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
