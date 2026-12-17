//! Surfaces that say something: a banner and an empty state.

use std::rc::Rc;

use weft::{Act, Align, Builtin, ColorExt, Cx, El, Key, Role, col, el, icon, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Action, tone_color, tone_ink};

/// Visual surface style of a [`Banner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BannerVariant {
    /// Tinted semantic wash with a subtle matching border (default).
    #[default]
    Tinted,
    /// Raised card surface with a neutral border and a crisp 2 px vertical left tone rule.
    Callout,
    /// High-emphasis solid semantic fill with contrasting inverted text and controls.
    Solid,
    /// Transparent surface framed by a crisp semantic tone border.
    Outline,
    /// Quiet borderless semantic wash for low-noise inline notices.
    Soft,
    /// Raised card surface crowned with a crisp 2.5 px top tone accent bar.
    TopRule,
    /// Full-bleed square-corner announcement strip with subtle top and bottom hairline rules.
    Ribbon,
    /// Dense single-line inline notice with compact vertical padding and small text.
    Compact,
}

/// A banner: an inline message of a severity (the tone: accent or
/// neutral is info, then success, warning and danger) in a tint of its tone (or a raised
/// [`BannerVariant::Callout`] card with a 2 px vertical accent rule) across the width of what it
/// sits in, with the severity's icon, a title, optional body children, an action, and a way to
/// close it when asked. Warning and danger are an alert for tools, the others a status.
pub struct Banner<S> {
    key: Key,
    tone: Tone,
    variant: BannerVariant,
    glyph: Option<Builtin>,
    show_icon: bool,
    title: Option<String>,
    message: String,
    children: Vec<El<S>>,
    action: Option<(String, Action<S>)>,
    secondary_action: Option<(String, Action<S>)>,
    dismiss: Option<(String, Action<S>)>,
}

impl<S: 'static> Banner<S> {
    /// Creates a tinted banner with semantic `tone` and body `message`.
    pub fn new(key: impl Into<Key>, tone: Tone, message: impl Into<String>) -> Banner<S> {
        Banner {
            key: key.into(),
            tone,
            variant: BannerVariant::Tinted,
            glyph: None,
            show_icon: true,
            title: None,
            message: message.into(),
            children: Vec::new(),
            action: None,
            secondary_action: None,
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

    /// Draws this icon in place of the severity's own.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Whether the icon shows (`true` unless told otherwise).
    pub fn show_icon(mut self, on: bool) -> Self {
        self.show_icon = on;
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

    /// Adds a secondary ghost action button beside the primary action.
    pub fn secondary_action(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.secondary_action = Some((label.into(), Rc::new(f)));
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
        let tone = self.tone;
        let monochrome_accent = self.tone == Tone::Accent && c.accent == c.text_strong;
        let ink = if monochrome_accent {
            c.text_strong
        } else {
            tone_ink(t, self.tone)
        };
        let glyph = self
            .show_icon
            .then(|| self.glyph.unwrap_or_else(|| tone_glyph(self.tone)));

        if self.variant == BannerVariant::Callout {
            let accent = tone_color(t, self.tone);
            let mut head_left = row()
                .grow(1.0)
                .min_w(0.0)
                .align(Align::Center)
                .gap(t.spacing.s2);
            if let Some(g) = glyph {
                head_left = head_left.child(icon(g).size(15.0).color(accent).el());
            }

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
            if let Some((label, f)) = self.secondary_action {
                head = head.child(
                    Button::new(format!("{key}:secondary"), label)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .on_press(move |s, a| f(s, a))
                        .build(cx),
                );
            }
            if let Some((label, f)) = self.action {
                head = head.child(action_button(cx, format!("{key}:action"), label, tone, f));
            }
            if let Some((label, f)) = self.dismiss {
                head = head.child(close_button(cx, format!("{key}:dismiss"), label, f));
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

            return card_frame(
                t,
                CardStyle::Panel,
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

        let solid = self.variant == BannerVariant::Solid;
        let compact =
            self.variant == BannerVariant::Compact || self.variant == BannerVariant::Ribbon;
        let on_solid = if self.tone == Tone::Neutral {
            c.page
        } else {
            weft::Color::WHITE
        };
        let glyph_ink = if solid { on_solid } else { ink };
        let title_ink = if solid { on_solid } else { c.text_strong };
        let body_ink = if solid {
            on_solid.with_alpha(0.92)
        } else {
            c.text_body
        };
        let body_size = if compact {
            t.text.xs.size
        } else {
            t.text.sm.size
        };
        let mark = glyph.map(|g| {
            if compact {
                icon(g).size(14.0).color(glyph_ink).el().shrink(0.0)
            } else {
                tone_mark(g, glyph_ink)
            }
        });
        let mut words = col().grow(1.0).min_w(0.0).gap(2.0);
        if let Some(title) = self.title {
            words = words.child(
                text(title)
                    .font_size(body_size)
                    .weight(t.text.weight.medium)
                    .color(title_ink),
            );
        }
        words = words.child(text(self.message).font_size(body_size).color(body_ink));
        for child in self.children {
            words = words.child(child);
        }
        let mark_slot = mark.map(|m| {
            row()
                .h(if compact {
                    t.text.xs.line
                } else {
                    t.text.sm.line
                })
                .align(Align::Center)
                .shrink(0.0)
                .child(m)
        });
        let tint_pair = || {
            if self.tone == Tone::Neutral || monochrome_accent {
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
            }
        };
        let (bg, border) = match self.variant {
            BannerVariant::Tinted | BannerVariant::Compact | BannerVariant::Ribbon => tint_pair(),
            BannerVariant::Solid => {
                let fill = if self.tone == Tone::Neutral {
                    c.text_strong
                } else {
                    tone_color(t, self.tone)
                };
                (fill, weft::Color::TRANSPARENT)
            }
            BannerVariant::Outline => {
                let line = if self.tone == Tone::Neutral || monochrome_accent {
                    c.line_strong
                } else {
                    tone_color(t, self.tone).with_alpha(if t.scheme.is_dark() {
                        0.55
                    } else {
                        0.45
                    })
                };
                (weft::Color::TRANSPARENT, line)
            }
            BannerVariant::Soft => (tint_pair().0, weft::Color::TRANSPARENT),
            BannerVariant::TopRule => (c.raised, c.line),
            BannerVariant::Callout => unreachable!(),
        };
        let pad_x = if compact { t.spacing.s3 } else { t.spacing.s4 };
        let pad_y = if compact { t.spacing.s2 } else { t.spacing.s3 };
        let mut inner = row()
            .align(Align::Center)
            .gap(if compact { t.spacing.s2 } else { t.spacing.s3 })
            .pad_xy(pad_x, pad_y);
        if let Some(slot) = mark_slot {
            inner = inner.child(slot);
        }
        inner = inner.child(words);
        if self.secondary_action.is_some() || self.action.is_some() || self.dismiss.is_some() {
            let mut trailing = row().align(Align::Center).gap(t.spacing.s1).shrink(0.0);
            if let Some((label, f)) = self.secondary_action {
                trailing = trailing.child(
                    Button::new(format!("{key}:secondary"), label)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .on_press(move |s, a| f(s, a))
                        .build(cx),
                );
            }
            if let Some((label, f)) = self.action {
                trailing = trailing.child(if solid {
                    Button::new(format!("{key}:action"), label)
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Small)
                        .on_press(move |s, a| f(s, a))
                        .build(cx)
                } else {
                    action_button(cx, format!("{key}:action"), label, tone, f)
                });
            }
            if let Some((label, f)) = self.dismiss {
                trailing = trailing.child(close_button(cx, format!("{key}:dismiss"), label, f));
            }
            inner = inner.child(trailing);
        }
        match self.variant {
            BannerVariant::TopRule => {
                let accent = tone_color(t, self.tone);
                col()
                    .key(key)
                    .role(role)
                    .w_full()
                    .clip()
                    .radius(t.radii.medium)
                    .fill(bg)
                    .border(1.0, border)
                    .child(el().w_full().h(2.5).fill(accent))
                    .child(inner.w_full())
            }
            BannerVariant::Ribbon => col()
                .key(key)
                .role(role)
                .w_full()
                .fill(bg)
                .child(el().w_full().h(1.0).fill(border))
                .child(inner.w_full())
                .child(el().w_full().h(1.0).fill(border)),
            _ => inner
                .key(key)
                .role(role)
                .radius(t.radii.medium)
                .fill(bg)
                .border(1.0, border),
        }
    }
}

/// The icon of a severity: an info circle, a check circle, a warning triangle, an x circle.
pub(crate) fn tone_glyph(tone: Tone) -> Builtin {
    match tone {
        Tone::Accent | Tone::Neutral => Builtin::Info,
        Tone::Success => Builtin::CircleCheck,
        Tone::Warning => Builtin::Warning,
        Tone::Danger => Builtin::CircleX,
    }
}

/// A severity's icon at the size a banner or a toast draws it.
pub(crate) fn tone_mark<S>(glyph: Builtin, ink: weft::Color) -> El<S> {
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
                    .radius(t.radii.pill)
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
                Button::new(format!("{key}:action"), label)
                    .variant(ButtonVariant::Outline)
                    .size(ButtonSize::Small)
                    .on_press(move |s, a| f(s, a))
                    .build(cx)
                    .margin_xy(0.0, t.spacing.s1),
            );
        }
        e
    }
}

/// The action of a banner: a compact ghost [`Button`] in the banner's tone (the strong ink for a
/// neutral banner).
fn action_button<S: 'static>(
    cx: &Cx,
    key: String,
    label: String,
    tone: Tone,
    f: Action<S>,
) -> El<S> {
    let mut b = Button::new(key, label)
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::Compact)
        .on_press(move |s, a| f(s, a));
    if tone != Tone::Neutral {
        b = b.tone(tone);
    }
    b.build(cx)
}

/// The close button of a banner: an extra-small quiet [`IconButton`].
fn close_button<S: 'static>(cx: &Cx, key: String, label: String, f: Action<S>) -> El<S> {
    IconButton::new(key, label, Builtin::Close)
        .size(ButtonSize::XSmall)
        .tone(Tone::Neutral)
        .on_press(move |s, a| f(s, a))
        .build(cx)
}
