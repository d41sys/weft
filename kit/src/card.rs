//! [`Card`]: the one framed surface of the kit, in its styles (raised, panel, sunken, a tone,
//! outlined, soft, a well, elevated), with a media slot, a header and a footer, and pressable as a
//! whole.

use std::rc::Rc;

use weft::{Act, Color, ColorExt, Cx, El, Key, Path, Point, Rect, Role, Theme, col, el, path, row};

use crate::choice::Tone;
use crate::look::{
    Action, Inset, Press, Pressing, control_border_hover, held, held_surface, hover, hover_surface,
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
    /// The deeper of the page and sunken surfaces and a hairline a shade darker round it, with
    /// the medium radius: a well cut into what holds it.
    Well,
    /// One tone up the theme's ladder of surfaces (from raised towards the overlay) with a rim
    /// of light, and the large radius. A light theme's ladder tops out at its raised surface,
    /// so there it is a raised card with the large radius, and its tone shows against the page.
    /// Pressable, it lifts one tone more while hovered.
    Elevated,
    /// Translucent frosted glass surface (`backdrop_blur`) with a luminous rim border and the
    /// large radius. Falls back cleanly to a solid surface when reduced transparency is enabled.
    Frosted,
    /// Transparent surface framed by a crisp dashed outline and the large radius — ideal for
    /// placeholders, add-item slots, and draft zones.
    Dashed,
    /// Raised panel with a 3 px vertical leading accent stripe in `Tone` and the medium radius.
    AccentBar(Tone),
    /// Borderless raised surface with the large radius: clean elevation on a sunken or page canvas
    /// without any stroke.
    Flat,
    /// Subtle multi-stop linear surface gradient tinted with the theme's accent and a delicate
    /// accent-tinted rim border.
    Gradient,
}

impl CardStyle {
    pub(crate) fn fill(self, t: &Theme) -> Color {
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
            CardStyle::Frosted => c
                .raised
                .with_alpha(if t.scheme.is_dark() { 0.66 } else { 0.72 }),
            CardStyle::Dashed => Color::TRANSPARENT,
            CardStyle::AccentBar(_) | CardStyle::Flat | CardStyle::Gradient => c.raised,
        }
    }

    /// The fill under the pointer of a card pressed as a whole, from its fill now.
    fn hover_fill(self, t: &Theme, fill: Color) -> Color {
        let c = &t.colors;
        match self {
            CardStyle::Ghost | CardStyle::Outline | CardStyle::Dashed => hover(t),
            CardStyle::Soft => {
                c.text_strong
                    .with_alpha(if t.scheme.is_dark() { 0.075 } else { 0.06 })
            }
            CardStyle::Frosted => c
                .raised
                .with_alpha(if t.scheme.is_dark() { 0.78 } else { 0.84 }),
            // Lifted: the next tone up, the overlay's on a dark page; on a light one, whose
            // raised and overlay surfaces are alike, a step off its own.
            CardStyle::Elevated if t.scheme.is_dark() => c.overlay,
            _ => hover_surface(t, fill),
        }
    }

    /// The fill of a card pressed as a whole while the press is held.
    fn held_fill(self, t: &Theme, fill: Color) -> Color {
        match self {
            CardStyle::Ghost | CardStyle::Outline | CardStyle::Soft | CardStyle::Dashed => held(t),
            CardStyle::Elevated if t.scheme.is_dark() => hover_surface(t, t.colors.overlay),
            _ => held_surface(t, fill),
        }
    }
}

/// The room inside a card, from its line to what it holds, on every side.
pub(crate) const CARD_PAD: f32 = 20.0;

/// The frame of a card in `style` put on `el`: its fill, its line and its radius. The parts that
/// are framed as a card (an inspector, a collapsible, a callout) use it.
pub(crate) fn card_frame<S>(t: &Theme, style: CardStyle, el: El<S>) -> El<S> {
    let (line, radius) = card_line(t, style);
    let mut framed = el.fill(style.fill(t)).border(1.0, line).radius(radius);
    if style == CardStyle::Gradient {
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let tint = c.raised.mix(c.accent, if dark { 0.10 } else { 0.06 });
        let tail = c.raised.mix(c.sunken, if dark { 0.35 } else { 0.25 });
        framed = framed.linear_gradient(145.0, [(0.0, tint), (0.55, c.raised), (1.0, tail)]);
    }
    framed
}

/// The line round a card in `style`, and its corner radius.
fn card_line(t: &Theme, style: CardStyle) -> (Color, f32) {
    let c = &t.colors;
    let dark = t.scheme.is_dark();
    match style {
        CardStyle::Raised => (c.line, t.radii.large),
        CardStyle::Panel | CardStyle::Sunken | CardStyle::AccentBar(_) => (c.line, t.radii.medium),
        CardStyle::Ghost => (Color::TRANSPARENT, t.radii.medium),
        CardStyle::Flat | CardStyle::Dashed => (Color::TRANSPARENT, t.radii.large),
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
        // A rim of light on a dark page; the raised card's line on a light one.
        CardStyle::Elevated => (
            if dark {
                c.text_strong.with_alpha(0.08)
            } else {
                c.line
            },
            t.radii.large,
        ),
        CardStyle::Frosted => (
            if dark {
                c.text_strong.with_alpha(0.14)
            } else {
                c.text_strong.with_alpha(0.10)
            },
            t.radii.large,
        ),
        CardStyle::Gradient => (
            c.accent.with_alpha(if dark { 0.24 } else { 0.18 }),
            t.radii.large,
        ),
    }
}

/// Builds a rounded-rectangle border path of `w` × `h` with corner radius `r`, inset by 0.5 px.
fn dashed_border_path(w: f32, h: f32, r: f32) -> Path {
    let inset = 0.75;
    let rw = (w - inset * 2.0).max(1.0);
    let rh = (h - inset * 2.0).max(1.0);
    let r = r.min(rw * 0.5).min(rh * 0.5).max(0.0);
    let (x0, y0, x1, y1) = (inset, inset, inset + rw, inset + rh);
    let mut p = Path::new();
    p.move_to(Point::new(x0 + r, y0));
    p.line_to(Point::new(x1 - r, y0));
    if r > 0.0 {
        p.arc_to(r, r, 0.0, false, true, Point::new(x1, y0 + r));
    }
    p.line_to(Point::new(x1, y1 - r));
    if r > 0.0 {
        p.arc_to(r, r, 0.0, false, true, Point::new(x1 - r, y1));
    }
    p.line_to(Point::new(x0 + r, y1));
    if r > 0.0 {
        p.arc_to(r, r, 0.0, false, true, Point::new(x0, y1 - r));
    }
    p.line_to(Point::new(x0, y0 + r));
    if r > 0.0 {
        p.arc_to(r, r, 0.0, false, true, Point::new(x0 + r, y0));
    }
    p.close();
    p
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
            pad: CARD_PAD,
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
            // Inside the line, which is thicker on a chosen card.
            let inside = Inset::at(radius, if on { 1.5 } else { 1.0 }).radius;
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
        let inner = if let CardStyle::AccentBar(tone) = self.style {
            let accent = tone_color(t, tone);
            row()
                .w_full()
                .child(el().w(3.0).shrink(0.0).fill(accent))
                .child(inner.grow(1.0).min_w(0.0))
        } else {
            inner
        };
        let mut card = card_frame(t, self.style, inner);
        if matches!(self.style, CardStyle::AccentBar(_)) {
            card = card.clip();
        }
        if self.style == CardStyle::Frosted {
            if cx.reduce_transparency() {
                card = card.fill(c.raised);
            } else {
                card = card.backdrop_blur(16.0);
            }
        }
        if self.style == CardStyle::Dashed {
            let (bw, bh) = (240.0, 120.0);
            let dash = path(dashed_border_path(bw, bh, t.radii.large))
                .view_box_stretched(Rect::new(0.0, 0.0, bw, bh))
                .absolute()
                .left(0.0)
                .top(0.0)
                .w_full()
                .h_full()
                .ignore_pointer()
                .a11y_hidden(true)
                .path_stroke(c.line_strong, 1.25)
                .stroke_dash([6.0, 4.0]);
            card = card.child(dash);
        }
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
                    CardStyle::Ghost | CardStyle::Soft | CardStyle::Flat | CardStyle::Dashed => {
                        Color::TRANSPARENT
                    }
                    CardStyle::Outline => control_border_hover(t),
                    CardStyle::Elevated if t.scheme.is_dark() => c.text_strong.with_alpha(0.14),
                    CardStyle::Frosted => c.accent.with_alpha(0.35),
                    CardStyle::Gradient => c.accent.with_alpha(0.45),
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
