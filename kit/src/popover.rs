//! A popover: a card that opens against a button and holds what the button is about.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cross, Cx, El, Key, Placement, Role, Side, col, overlay, row, text,
};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CARD_PAD, CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Action, overlay_surface, popover_enter, popover_exit};
use crate::typography::{Heading, Text, TextInk, TypeSize};

/// The widest a card-framed popover grows to hold its content (a long or translated action), from
/// its width at the least.
const CARD_MAX_W: f32 = 360.0;

/// A card of content that opens against the element keyed `anchor` (a button the app draws, which
/// has its `expanded` state to say so), with a title, a few words, and what the app puts in it.
/// Return it where the view has it open, at the end of the root. The focus moves into it when it
/// opens; Escape closes it and gives the focus back; a press outside closes it and reaches
/// whatever was pressed (a press on the anchor only closes it). Close it from `on_dismiss`, which
/// changes the state the view reads. For tools it is a dialog named by its title.
pub struct Popover<S> {
    key: Key,
    anchor: Key,
    title: String,
    description: Option<String>,
    leading: Option<El<S>>,
    side: Side,
    cross: Cross,
    width: f32,
    close_label: Option<String>,
    children: Vec<El<S>>,
    on_dismiss: Option<Action<S>>,
    initial_focus: Option<Key>,
    card: bool,
}

impl<S: 'static> Popover<S> {
    /// Creates a popover anchored to `anchor` with the given key and title.
    pub fn new(
        key: impl Into<Key>,
        anchor: impl Into<Key>,
        title: impl Into<String>,
    ) -> Popover<S> {
        Popover {
            key: key.into(),
            anchor: anchor.into(),
            title: title.into(),
            description: None,
            leading: None,
            side: Side::Bottom,
            cross: Cross::Start,
            width: 280.0,
            close_label: None,
            children: Vec::new(),
            on_dismiss: None,
            initial_focus: None,
            card: false,
        }
    }

    /// Sets descriptive text shown beneath the popover title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Places a leading visual element (such as a status or warning icon) beside the header,
    /// centred on the title's first line.
    pub fn leading(mut self, el: El<S>) -> Self {
        self.leading = Some(el);
        self
    }

    /// Which side of the anchor it opens on when there is room (below by default), and where it
    /// lines up along that side.
    pub fn placement(mut self, side: Side, cross: Cross) -> Self {
        self.side = side;
        self.cross = cross;
        self
    }

    /// Sets the popover width in pixels.
    pub fn width(mut self, px: f32) -> Self {
        self.width = px;
        self
    }

    /// Gives it a close button of this name (the app's words), which runs `on_dismiss`.
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// Appends a child element to the popover body.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Appends multiple child elements to the popover body.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// The element (by key) that takes the focus when it opens, instead of the first.
    pub fn initial_focus(mut self, key: impl Into<Key>) -> Self {
        self.initial_focus = Some(key.into());
        self
    }

    /// Runs on Escape, on a press outside and on the close button.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Draws it as a raised card (the card's frame, room and header type) instead of the
    /// floating surface: for a panel that stands beside the cards of a page. Its width is then
    /// the least it takes; it grows to hold a long action, up to [`CARD_MAX_W`].
    pub(crate) fn framed_as_card(mut self) -> Self {
        self.card = true;
        self
    }

    /// Builds the popover overlay element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let title = if self.card {
            Heading::new(self.title.clone())
                .size(TypeSize::Md)
                .build(cx)
                .key(format!("{key}:title"))
        } else {
            text(self.title.clone())
                .key(format!("{key}:title"))
                .role(Role::Heading)
                .font_size(t.text.md.size)
                .line_height(t.text.md.line)
                .weight(t.text.weight.medium)
                .color(c.text_strong)
        };
        let mut header_text = col().grow(1.0).gap(t.spacing.s1).child(title);
        let described = self.description.clone();
        if let Some(d) = self.description {
            let words = if self.card {
                Text::new(d).ink(TextInk::Muted).build(cx)
            } else {
                text(d).font_size(t.text.sm.size).color(c.text_muted)
            };
            header_text = header_text.child(words.key(format!("{key}:description")));
        }
        let mut head = row().align(Align::Start).gap(t.spacing.s2);
        if let Some(lead) = self.leading {
            // As tall as the title's line, so the mark sits on its middle however the words wrap.
            head = head.child(
                row()
                    .key(format!("{key}:leading"))
                    .h(t.text.md.line)
                    .shrink(0.0)
                    .align(Align::Center)
                    .child(lead),
            );
        }
        head = head.child(header_text);
        if let (Some(label), Some(f)) = (&self.close_label, &self.on_dismiss) {
            let f = Rc::clone(f);
            head = head.child(
                IconButton::new(format!("{key}:close"), label.clone(), Builtin::Close)
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| f(s, a))
                    .build(cx),
            );
        }
        let (room, gap) = if self.card {
            (CARD_PAD, t.spacing.s4)
        } else {
            (t.spacing.s4, t.spacing.s3)
        };
        let body = col().gap(gap).child(head).children(self.children);
        // The overlay itself carries the frame and the popover's enter and exit.
        let shell = if self.card {
            card_frame(
                t,
                CardStyle::Raised,
                overlay().enter(popover_enter(t)).exit(popover_exit(t)),
            )
        } else {
            overlay_surface(t, overlay())
        };
        let mut card = shell
            .key(self.key)
            .role(Role::Dialog)
            .label(self.title)
            .labelled_by(format!("{key}:title"))
            .anchor(self.anchor)
            .placement(
                Placement::default()
                    .side(self.side)
                    .cross(self.cross)
                    .gap(4.0),
            )
            .press_through(true)
            .pad(room)
            .child(body);
        card = if self.card {
            card.min_w(self.width).max_w(CARD_MAX_W)
        } else {
            card.w(self.width)
        };
        if let Some(d) = described {
            card = card.describe(d).described_by(format!("{key}:description"));
        }
        if let Some(k) = self.initial_focus {
            card = card.initial_focus(k);
        }
        if let Some(f) = self.on_dismiss {
            card = card.on_dismiss_with(move |s, a| f(s, a));
        }
        card
    }
}
