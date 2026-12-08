//! [`Card`]: the one framed surface of the kit, in its styles (raised, panel, sunken, a tone), and
//! pressable as a whole.

use std::rc::Rc;

use weft::{Act, ColorExt, Cx, El, Key, Role, Theme, col};

use crate::choice::Tone;
use crate::look::{
    Action, PRESS_SCALE_CARD, held_surface, hover_surface, pressable, quick, tone_color, tone_tint,
};

/// How a [`Card`] is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardStyle {
    /// The raised surface with a line round it and the large radius: a card on a page.
    #[default]
    Raised,
    /// The raised surface with the medium radius: a panel, a section of a form, a callout.
    Panel,
    /// The sunken surface with the medium radius: a well inside a card.
    Sunken,
    /// The wash of a tone with a line in it and the medium radius: a card that says how
    /// something is.
    Tone(Tone),
}

impl CardStyle {
    fn fill(self, t: &Theme) -> weft::Color {
        let c = &t.colors;
        match self {
            CardStyle::Raised | CardStyle::Panel => c.raised,
            CardStyle::Sunken => c.sunken,
            CardStyle::Tone(tone) => c
                .raised
                .mix(tone_tint(t, tone).with_alpha(1.0), tone_tint(t, tone).a),
        }
    }
}

/// The frame of a card in `style` put on `el`: its fill, its line and its radius. The parts that
/// are framed as a card (an inspector, a collapsible, a callout) use it.
pub(crate) fn card_frame<S>(t: &Theme, style: CardStyle, el: El<S>) -> El<S> {
    let c = &t.colors;
    let (line, radius) = match style {
        CardStyle::Raised => (c.line, t.radii.large),
        CardStyle::Panel | CardStyle::Sunken => (c.line, t.radii.medium),
        CardStyle::Tone(tone) => (
            tone_color(t, tone).with_alpha(if t.scheme.is_dark() { 0.32 } else { 0.22 }),
            t.radii.medium,
        ),
    };
    el.fill(style.fill(t)).border(1.0, line).radius(radius)
}

/// A card: a framed surface with room inside, in a [`CardStyle`]. Given a press it is a button as
/// a whole (a hover, a press and a ring show it), named `label`.
pub struct Card<S> {
    key: Option<Key>,
    label: Option<String>,
    style: CardStyle,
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
    /// Creates an empty raised card with 20 px of room inside.
    pub fn new() -> Card<S> {
        Card {
            key: None,
            label: None,
            style: CardStyle::Raised,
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

    /// Sets how the card is drawn ([`CardStyle::Raised`] unless told otherwise).
    pub fn style(mut self, style: CardStyle) -> Self {
        self.style = style;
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
        let fill = self.style.fill(t);
        let mut card = card_frame(
            t,
            self.style,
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
                    .hover_fill(hover_surface(t, fill))
                    .hover_border(c.line_strong)
                    .pressed_fill(held_surface(t, fill))
                    .pressed_scale(PRESS_SCALE_CARD)
                    .animate(quick(t))
                    .on_press_with(move |s, a| f(s, a)),
                false,
            );
        }
        card
    }
}
