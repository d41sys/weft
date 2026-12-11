//! [`Card`]: the one framed surface of the kit, in its styles (raised, panel, sunken, a tone,
//! outlined, soft, a well, elevated), with a media slot, a header and a footer, and pressable as a
//! whole.

use std::rc::Rc;

use weft::{Act, Color, ColorExt, Cx, El, Key, Radii, Role, Theme, col, el};

use crate::choice::Tone;
use crate::look::{
    Action, Press, Pressing, control_border_hover, held, held_surface, hover, hover_surface,
    pressable, quick, tone_color, tone_tint,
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
    /// No fill, and a firmer line round it with the large radius: a frame drawn on whatever it
    /// sits on.
    Outline,
    /// A quiet wash of the text colour and no line, with the large radius: a filled card that
    /// keeps its voice down, on any surface.
    Soft,
    /// The deeper of the page and sunken surfaces, a hairline a shade darker round it and a
    /// shade falling in from its top edge, with the medium radius: a well cut into what holds it.
    Well,
    /// One tone up the theme's ladder of surfaces (from raised towards the overlay), lit a little
    /// from the top (a light rim on a dark page, a faint shade at its foot on a light one), with
    /// the large radius. Pressable, it lifts one tone more while hovered.
    Elevated,
}

impl CardStyle {
    fn fill(self, t: &Theme) -> Color {
        let c = &t.colors;
        match self {
            CardStyle::Raised | CardStyle::Panel => c.raised,
            CardStyle::Sunken => c.sunken,
            CardStyle::Ghost | CardStyle::Outline => Color::TRANSPARENT,
            CardStyle::Tone(tone) => c
                .raised
                .mix(tone_tint(t, tone).with_alpha(1.0), tone_tint(t, tone).a),
            CardStyle::Soft => {
                c.text_strong
                    .with_alpha(if t.scheme.is_dark() { 0.045 } else { 0.035 })
            }
            // The deeper of the page and the sunken surface, a little way back up towards raised.
            CardStyle::Well => {
                let deep = if c.page.luminance() <= c.sunken.luminance() {
                    c.page
                } else {
                    c.sunken
                };
                deep.mix(c.raised, 0.3)
            }
            CardStyle::Elevated => c.raised.mix(c.overlay, 0.5),
        }
    }

    /// The fill under the pointer of a card pressed as a whole, from its fill now.
    fn hover_fill(self, t: &Theme, fill: Color) -> Color {
        let c = &t.colors;
        match self {
            CardStyle::Ghost | CardStyle::Outline => hover(t),
            CardStyle::Soft => {
                c.text_strong
                    .with_alpha(if t.scheme.is_dark() { 0.075 } else { 0.06 })
            }
            // Lifted: the next tone up, the overlay's.
            CardStyle::Elevated => c.overlay,
            _ => hover_surface(t, fill),
        }
    }

    /// The fill of a card pressed as a whole while the press is held.
    fn held_fill(self, t: &Theme, fill: Color) -> Color {
        match self {
            CardStyle::Ghost | CardStyle::Outline | CardStyle::Soft => held(t),
            CardStyle::Elevated => hover_surface(t, t.colors.overlay),
            _ => held_surface(t, fill),
        }
    }
}

/// The frame of a card in `style` put on `el`: its fill, its line and its radius. The parts that
/// are framed as a card (an inspector, a collapsible, a callout) use it.
pub(crate) fn card_frame<S>(t: &Theme, style: CardStyle, el: El<S>) -> El<S> {
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    let (line, radius) = card_line(t, style);
    let el = el.fill(style.fill(t)).border(1.0, line).radius(radius);
    match style {
        // A shade falls in from the top edge, as into a cut.
        CardStyle::Well => el.linear_gradient(
            180.0,
            [
                (
                    0.0,
                    Color::BLACK.with_alpha(if dark { 0.22 } else { 0.035 }),
                ),
                (0.22, Color::BLACK.with_alpha(0.0)),
            ],
        ),
        // Lit from the top: on a dark page a little light at the top, on a light page (whose
        // raised surface is already the lightest) a little shade at the foot.
        CardStyle::Elevated if dark => el.linear_gradient(
            180.0,
            [
                (0.0, c.text_strong.with_alpha(0.035)),
                (0.5, c.text_strong.with_alpha(0.0)),
            ],
        ),
        CardStyle::Elevated => el.linear_gradient(
            180.0,
            [
                (0.6, Color::BLACK.with_alpha(0.0)),
                (1.0, Color::BLACK.with_alpha(0.02)),
            ],
        ),
        _ => el,
    }
}

/// The line round a card in `style`, and its corner radius.
fn card_line(t: &Theme, style: CardStyle) -> (Color, f32) {
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    match style {
        CardStyle::Raised => (c.line, t.radii.large),
        CardStyle::Panel | CardStyle::Sunken => (c.line, t.radii.medium),
        CardStyle::Ghost => (Color::TRANSPARENT, t.radii.medium),
        CardStyle::Tone(tone) => (
            tone_color(t, tone).with_alpha(if dark { 0.32 } else { 0.22 }),
            t.radii.medium,
        ),
        CardStyle::Outline => (c.line_strong, t.radii.large),
        CardStyle::Soft => (Color::TRANSPARENT, t.radii.large),
        // A hairline a shade darker than the well, so its edge reads as cut in.
        CardStyle::Well => (
            Color::BLACK.with_alpha(if dark { 0.45 } else { 0.06 }),
            t.radii.medium,
        ),
        // A rim of light on a dark page; the page's line on a light one.
        CardStyle::Elevated => (
            if dark {
                c.text_strong.with_alpha(0.08)
            } else {
                c.line
            },
            t.radii.large,
        ),
    }
}

/// A card: a framed surface with room inside, in a [`CardStyle`]. It can hold a picture or other
/// media flush with its top edge ([`Card::media`]), and a header and a footer parted from its
/// content by hairlines ([`Card::header`], [`Card::footer`]). Given a press it is a button as a
/// whole (a hover, a press and a ring show it), named `label`.
pub struct Card<S> {
    key: Option<Key>,
    label: Option<String>,
    style: CardStyle,
    pad: f32,
    children: Vec<El<S>>,
    media: Option<El<S>>,
    header: Option<El<S>>,
    footer: Option<El<S>>,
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
            media: None,
            header: None,
            footer: None,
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

    /// Puts `media` (a picture, a video, a chart) at the top of the card, flush with its edges
    /// and as wide as the card, its top corners curved inside the card's: give it its height.
    pub fn media(mut self, media: El<S>) -> Self {
        self.media = Some(media);
        self
    }

    /// Puts `header` (a title, with an action at its end) at the top of the card, under its
    /// media, with a hairline across the whole card under it. It has the card's room round it.
    pub fn header(mut self, header: El<S>) -> Self {
        self.header = Some(header);
        self
    }

    /// Puts `footer` (actions, a note) at the bottom of the card, with a hairline across the
    /// whole card over it, on a quiet wash. It has the card's room round it.
    pub fn footer(mut self, footer: El<S>) -> Self {
        self.footer = Some(footer);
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
        let shown = if on {
            CardStyle::Tone(Tone::Accent)
        } else {
            self.style
        };
        let fill = shown.fill(t);
        let content = col()
            .gap(t.spacing.s3)
            .pad(self.pad)
            .children(self.children);
        let inner = if self.media.is_none() && self.header.is_none() && self.footer.is_none() {
            content
        } else {
            // The parts run edge to edge; each brings the card's room, so every inset is even.
            let (_, radius) = card_line(t, self.style);
            let inside = Radii::nested(radius, 1.0);
            let rule = || el().w_full().h(1.0).fill(c.line);
            let mut parts = col();
            if let Some(media) = self.media {
                parts = parts.child(
                    col()
                        .w_full()
                        .clip()
                        .radius_corners([inside, inside, 0.0, 0.0])
                        .child(media.w_full()),
                );
            }
            if let Some(header) = self.header {
                parts = parts
                    .child(col().w_full().pad(self.pad).child(header))
                    .child(rule());
            }
            parts = parts.child(content.w_full());
            if let Some(footer) = self.footer {
                parts = parts.child(rule()).child(
                    col()
                        .w_full()
                        .pad(self.pad)
                        .fill(c.text_strong.with_alpha(if t.scheme.is_dark() {
                            0.025
                        } else {
                            0.02
                        }))
                        .radius_corners([0.0, 0.0, inside, inside])
                        .child(footer),
                );
            }
            parts
        };
        let mut card = card_frame(t, self.style, inner);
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
            let head = card
                .role(Role::Button)
                .label(self.label.unwrap_or_default())
                .hover_fill(shown.hover_fill(t, fill))
                .hover_border(match shown {
                    _ if on => c.accent,
                    CardStyle::Ghost | CardStyle::Soft => Color::TRANSPARENT,
                    CardStyle::Outline => control_border_hover(t),
                    CardStyle::Elevated if t.scheme.is_dark() => c.text_strong.with_alpha(0.14),
                    _ => c.line_strong,
                })
                .pressed_fill(shown.held_fill(t, fill));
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
