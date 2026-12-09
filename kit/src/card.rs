//! [`Card`]: the one framed surface of the kit, in its styles (raised, panel, sunken, a tone), and
//! pressable as a whole.

use std::rc::Rc;

use weft::{Act, Color, ColorExt, Cx, El, Key, Role, Theme, col};

use crate::choice::Tone;
use crate::look::{
    Action, Press, Pressing, held, held_surface, hover, hover_surface, pressable, quick,
    tone_color, tone_tint,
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
    /// No fill and no line until it is hovered or chosen, with the medium radius: a row of a
    /// list that is pressed or chosen as a whole.
    Ghost,
}

impl CardStyle {
    fn fill(self, t: &Theme) -> Color {
        let c = &t.colors;
        match self {
            CardStyle::Raised | CardStyle::Panel => c.raised,
            CardStyle::Sunken => c.sunken,
            CardStyle::Ghost => Color::TRANSPARENT,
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
        CardStyle::Ghost => (Color::TRANSPARENT, t.radii.medium),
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
    selected: Option<bool>,
    expanded: Option<bool>,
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
            selected: None,
            expanded: None,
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

    /// Whether the card is the chosen one of a set (a tile of a picker, a row of a list): when
    /// it is, an accent line runs round it on a wash of the accent. Tools hear it as selected;
    /// a card that stands for a radio or a check adds that role and `checked` itself.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = Some(on);
        self
    }

    /// Makes the pressable card the header of something it opens and closes (a row with its
    /// details): tools hear whether it is `open`, and it does not sink when pressed, as only
    /// what it opens moves.
    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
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
        let on = self.selected == Some(true);
        let fill = if on {
            CardStyle::Tone(Tone::Accent).fill(t)
        } else {
            self.style.fill(t)
        };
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
        if let Some(on) = self.selected {
            card = card.selected(on).animate(quick(t));
            if on {
                card = card.fill(fill).border(1.5, c.accent);
            }
        }
        if let Some(f) = self.on_press {
            let ghost = self.style == CardStyle::Ghost && !on;
            let head = card
                .role(Role::Button)
                .label(self.label.unwrap_or_default())
                .hover_fill(if ghost {
                    hover(t)
                } else {
                    hover_surface(t, fill)
                })
                .hover_border(match (on, ghost) {
                    (true, _) => c.accent,
                    (false, true) => Color::TRANSPARENT,
                    (false, false) => c.line_strong,
                })
                .pressed_fill(if ghost {
                    held(t)
                } else {
                    held_surface(t, fill)
                });
            let head = match self.expanded {
                Some(open) => head.expanded(open).animate(quick(t)),
                None => head.press(t, Press::Card),
            };
            card = pressable(t, head.on_press_with(move |s, a| f(s, a)), false);
        } else if let Some(open) = self.expanded {
            card = card.expanded(open);
        }
        card
    }
}
