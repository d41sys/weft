//! Compact workspace footer [`StatusBar`] and [`StatusBarItem`] (IDE / desktop app status strip).

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, el, icon, row, wrap_row};

use crate::breakpoint::is_narrow;
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Action, Inset, Press, Pressing, held, hover, pressable};
use crate::status_indicator::{StatusIndicator, StatusSize};
use crate::typography::{Text, TextInk, TypeSize};

/// The height of an item in the bar, which holds it at the kit's one inset: a 28 px strip.
const ITEM_H: f32 = 20.0;

/// One item displayed on the leading or trailing side of a [`StatusBar`].
pub struct StatusBarItem<S> {
    key: Option<Key>,
    label: String,
    icon: Option<Builtin>,
    dot: Option<Tone>,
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
        if let Some(g) = self.icon {
            item = item.child(icon(g).size(12.0).color(c.text_muted).el().shrink(0.0));
        }

        item = item.child(
            Text::new(self.label.clone())
                .size(TypeSize::Xs)
                .ink(TextInk::Muted)
                .mono(self.mono)
                .build(cx),
        );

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
            );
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
        let group = |items: Vec<StatusBarItem<S>>| {
            row()
                .align(Align::Center)
                .gap(nest.pad(1.0))
                .children(items.into_iter().map(|item| item.build(cx)))
        };
        let inner = if is_narrow(cx) {
            // One run of items on as many lines as they take, as far from every edge.
            wrap_row().pad(nest.pad(1.0)).gap(nest.pad(1.0)).children(
                self.leading
                    .into_iter()
                    .chain(self.trailing)
                    .map(|item| item.build(cx)),
            )
        } else {
            row()
                .pad_xy(nest.pad(1.0), 0.0)
                .child(group(self.leading))
                .child(el().grow(1.0))
                .child(group(self.trailing))
        };
        let mut bar = card_frame(
            t,
            CardStyle::Sunken,
            inner
                .w_full()
                .min_h(nest.frame(ITEM_H))
                .shrink(0.0)
                .align(Align::Center)
                .role(Role::ContentInfo),
        );
        bar = bar.radius(nest.outer());
        if let Some(k) = self.key {
            bar = bar.key(k);
        }
        bar
    }
}
