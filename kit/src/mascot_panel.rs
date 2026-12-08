//! [`MascotPanel`]: a card where a mascot says something and offers what to do next.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Live, Role, col, row, text};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::Action;

/// A card that hosts a mascot (any element: an `AiMascot`, a picture, an avatar) beside or above
/// what it says, a title, the message and a row of actions the app builds (buttons, mostly).
/// Once UI's `MascotPanel` is a character designer; that belongs with the mascot itself, and
/// this is the card a product puts its mascot in. The message is a polite live region, so a
/// new one is told to a person who cannot see it; the panel is a group named by its title (or
/// its message).
pub struct MascotPanel<S> {
    key: Key,
    mascot: El<S>,
    title: Option<String>,
    message: String,
    actions: Vec<El<S>>,
    stacked: bool,
    style: CardStyle,
    dismiss: Option<(String, Action<S>)>,
}

impl<S: 'static> MascotPanel<S> {
    /// A panel where `mascot` says `message`.
    pub fn new(key: impl Into<Key>, mascot: El<S>, message: impl Into<String>) -> Self {
        MascotPanel {
            key: key.into(),
            mascot,
            title: None,
            message: message.into(),
            actions: Vec::new(),
            stacked: false,
            style: CardStyle::Raised,
            dismiss: None,
        }
    }

    /// A title over the message.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Adds an action at the end of the row under the message.
    pub fn action(mut self, action: El<S>) -> Self {
        self.actions.push(action);
        self
    }

    /// Adds actions at the end of the row under the message.
    pub fn actions(mut self, actions: impl IntoIterator<Item = El<S>>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// The mascot above the words, centred, instead of before them.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }

    /// The card's style ([`CardStyle::Raised`] unless told otherwise).
    pub fn style(mut self, style: CardStyle) -> Self {
        self.style = style;
        self
    }

    /// A close button in the corner, named `label`, that runs `f`.
    pub fn dismiss(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.dismiss = Some((label.into(), Rc::new(f)));
        self
    }

    /// Builds the panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let name = self.title.clone().unwrap_or_else(|| self.message.clone());
        let mut words = col()
            .grow(if self.stacked { 0.0 } else { 1.0 })
            .min_w(0.0)
            .gap(t.spacing.s1)
            .align(if self.stacked {
                Align::Center
            } else {
                Align::Start
            });
        if let Some(title) = self.title {
            words = words.child(
                text(title)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
        }
        words = words.child(
            text(self.message)
                .key(format!("{key}:message"))
                .live(Live::Polite)
                .font_size(t.text.sm.size)
                .color(c.text_body),
        );
        if !self.actions.is_empty() {
            words = words.child(
                row()
                    .key(format!("{key}:actions"))
                    .gap(t.spacing.s2)
                    .pad_edges(weft::Edges {
                        top: t.spacing.s2,
                        ..weft::Edges::default()
                    })
                    .children(self.actions),
            );
        }
        let mascot = row()
            .key(format!("{key}:mascot"))
            .shrink(0.0)
            .center()
            .child(self.mascot);
        let body = if self.stacked {
            col()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(mascot)
                .child(words)
        } else {
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(mascot)
                .child(words)
        };
        let mut panel = col()
            .key(key.clone())
            .role(Role::Group)
            .label(name)
            .w_full()
            .pad(t.spacing.s4)
            .child(body);
        if let Some((label, f)) = self.dismiss {
            panel = panel.child(
                IconButton::new(format!("{key}:dismiss"), label, Builtin::Close)
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| f(s, a))
                    .build(cx)
                    .absolute()
                    .top(t.spacing.s2)
                    .right(t.spacing.s2),
            );
        }
        card_frame(t, self.style, panel)
    }
}
