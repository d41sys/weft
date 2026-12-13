//! Compact workspace footer [`StatusBar`] and [`StatusBarItem`] (IDE / desktop app status strip).

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, el, icon, row};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Action, Inset, Press, Pressing, held, hover, pressable, tone_ink};
use crate::status_indicator::{StatusIndicator, StatusSize};
use crate::tag::{Tag, TagSize};
use crate::typography::{Text, TextInk, TypeSize};

/// The height of an item in the bar, which holds it at the kit's one inset: a 28 px strip.
const ITEM_H: f32 = 20.0;

/// One item displayed on the leading or trailing side of a [`StatusBar`].
pub struct StatusBarItem<S> {
    key: Option<Key>,
    label: String,
    icon: Option<Builtin>,
    dot: Option<Tone>,
    tone: Option<Tone>,
    badge: Option<String>,
    tooltip: Option<String>,
    mono: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> StatusBarItem<S> {
    /// Creates a status bar item displaying `label`.
    pub fn new(label: impl Into<String>) -> StatusBarItem<S> {
        StatusBarItem {
            key: None,
            label: label.into(),
            icon: None,
            dot: None,
            tone: None,
            badge: None,
            tooltip: None,
            mono: false,
            on_press: None,
        }
    }

    /// Sets an element key (recommended on interactive items).
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Prepends a crisp 6 px semantic status dot.
    pub fn dot(mut self, tone: Tone) -> Self {
        self.dot = Some(tone);
        self
    }

    /// Applies a semantic [`Tone`] to the item's icon, label, and optional badge.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Appends a compact trailing badge pill (e.g. a warning count or build tag).
    pub fn badge(mut self, badge: impl Into<String>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Attaches a hover tooltip explaining this status item.
    pub fn tooltip(mut self, words: impl Into<String>) -> Self {
        self.tooltip = Some(words.into());
        self
    }

    /// Uses monospace font (ideal for line/column numbers, FPS, branch SHAs).
    pub fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// Makes the item interactive with subtle hover feedback.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        // As far in from the bar's ends as from its top and bottom, concentric with it.
        let nest = Inset::of(t);
        let mut item = row()
            .min_h(ITEM_H)
            .shrink(0.0)
            .align(Align::Center)
            .gap(5.0)
            .pad_xy(6.0, 0.0)
            .radius(nest.radius);

        if let Some(k) = self.key {
            item = item.key(k);
        }
        if let Some(tone) = self.dot {
            item = item.child(
                StatusIndicator::tone(tone)
                    .dot_only()
                    .size(StatusSize::Small)
                    .build(cx)
                    .a11y_hidden(true),
            );
        }
        let icon_color = match self.tone {
            Some(Tone::Neutral) | None => c.text_muted,
            Some(tone) => tone_ink(t, tone),
        };
        if let Some(g) = self.icon {
            item = item.child(icon(g).size(12.0).color(icon_color).el().shrink(0.0));
        }

        let mut label_text = Text::new(self.label.clone())
            .size(TypeSize::Xs)
            .mono(self.mono);
        label_text = match self.tone {
            Some(Tone::Neutral) | None => label_text.ink(TextInk::Muted),
            Some(tone) => label_text.tone(tone),
        };
        item = item.child(label_text.build(cx));

        if let Some(badge) = self.badge {
            item = item.child(
                Tag::new(badge)
                    .size(TagSize::XSmall)
                    .tone(self.tone.unwrap_or(Tone::Neutral))
                    .build(cx),
            );
        }

        if let Some(f) = self.on_press {
            item = pressable(
                t,
                item.role(Role::Button)
                    .label(self.label)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Standard)
                    .on_press_with(move |s, a| f(s, a)),
                false,
            )
            .focus_ring(Color::TRANSPARENT);
        }

        if let Some(tip) = self.tooltip {
            item = item.tooltip(tip);
        }

        item
    }
}

/// A compact 28 px workspace footer status bar with leading and trailing item groups.
pub struct StatusBar<S> {
    key: Option<Key>,
    leading: Vec<StatusBarItem<S>>,
    trailing: Vec<StatusBarItem<S>>,
}

impl<S: 'static> Default for StatusBar<S> {
    fn default() -> Self {
        StatusBar::new()
    }
}

impl<S: 'static> StatusBar<S> {
    /// Creates an empty status bar.
    pub fn new() -> StatusBar<S> {
        StatusBar {
            key: None,
            leading: Vec::new(),
            trailing: Vec::new(),
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Appends an item to the leading (left) side.
    pub fn leading(mut self, item: StatusBarItem<S>) -> Self {
        self.leading.push(item);
        self
    }

    /// Appends an item to the trailing (right) side.
    pub fn trailing(mut self, item: StatusBarItem<S>) -> Self {
        self.trailing.push(item);
        self
    }

    /// Builds the status bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();

        let nest = Inset::of(t);
        let mut left = row().align(Align::Center).gap(nest.pad(1.0));
        for item in self.leading {
            left = left.child(item.build(cx));
        }

        let mut right = row().align(Align::Center).gap(nest.pad(1.0));
        for item in self.trailing {
            right = right.child(item.build(cx));
        }

        let mut bar = card_frame(
            t,
            CardStyle::Sunken,
            row()
                .w_full()
                .min_h(nest.frame(ITEM_H))
                .shrink(0.0)
                .align(Align::Center)
                .pad_xy(nest.pad(1.0), 0.0)
                .role(Role::ContentInfo)
                .child(left)
                .child(el().grow(1.0))
                .child(right),
        );
        bar = bar.radius(nest.outer());
        if let Some(k) = self.key {
            bar = bar.key(k);
        }
        bar
    }
}
