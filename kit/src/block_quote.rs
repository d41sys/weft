//! [`BlockQuote`]: a pulled quotation in a [`QuoteStyle`] (a bar at its edge, a pull quote under a
//! large quote mark, or a framed quote with an accent edge), the words before and after it, who
//! said it and in what role, and where it is from.

use std::rc::Rc;

use weft::{
    Act, Align, Color, ColorExt, Cx, Edges, El, Family, Justify, Key, Path, Picture, Point, Rect,
    Role, col, el, path, row,
};

use crate::avatar::Avatar;
use crate::choice::Tone;
use crate::link::{Link, LinkVariant};
use crate::look::{Action, tone_tint};
use crate::persona::derive_initials;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Where the parts of a [`BlockQuote`] line up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuoteAlign {
    /// At the leading edge.
    #[default]
    Start,
    /// In the middle, with no bar (a quote that stands alone on a page).
    Center,
}

/// How a [`BlockQuote`] is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuoteStyle {
    /// A bar at the start edge beside the quote, in the reading size: a quote in running text.
    #[default]
    Bar,
    /// A pull quote: a large quote mark hung at the start edge (over the quote when centred),
    /// and the quote in the theme's serif face at a display size, set tight.
    Pull,
    /// A framed quote on a faint wash of the accent, an accent edge at its start: a testimonial
    /// or a callout.
    Accent,
}

/// A pulled quotation in a [`QuoteStyle`]: a line before it (`preline`) and after it
/// (`subline`), the author with an avatar and their role, and the source as a citation link.
/// Everything lines up from the start edge, so a layout that runs right to left mirrors it (the
/// bar, the mark and the accent edge go to the right). Tools hear it as a group named by the
/// quote, so the author and the source read with it.
pub struct BlockQuote<S> {
    key: Key,
    quote: String,
    preline: Option<String>,
    subline: Option<String>,
    author: Option<(String, Option<Picture>)>,
    author_role: Option<String>,
    source: Option<(String, Option<Action<S>>)>,
    align: QuoteAlign,
    style: QuoteStyle,
}

impl<S: 'static> BlockQuote<S> {
    /// A quotation of `quote`.
    pub fn new(key: impl Into<Key>, quote: impl Into<String>) -> BlockQuote<S> {
        BlockQuote {
            key: key.into(),
            quote: quote.into(),
            preline: None,
            subline: None,
            author: None,
            author_role: None,
            source: None,
            align: QuoteAlign::Start,
            style: QuoteStyle::Bar,
        }
    }

    /// A short line over the quote.
    pub fn preline(mut self, words: impl Into<String>) -> Self {
        self.preline = Some(words.into());
        self
    }

    /// A short line under the quote.
    pub fn subline(mut self, words: impl Into<String>) -> Self {
        self.subline = Some(words.into());
        self
    }

    /// Who said it, with their initials in an avatar.
    pub fn author(mut self, name: impl Into<String>) -> Self {
        self.author = Some((name.into(), None));
        self
    }

    /// Who said it, with their picture.
    pub fn author_picture(mut self, name: impl Into<String>, picture: Picture) -> Self {
        self.author = Some((name.into(), Some(picture)));
        self
    }

    /// What the author does ("Design lead, Northwind"), under their name, beside a larger
    /// avatar.
    pub fn author_role(mut self, role: impl Into<String>) -> Self {
        self.author_role = Some(role.into());
        self
    }

    /// Where it is from, named `label` ("weft.dev").
    pub fn source(mut self, label: impl Into<String>) -> Self {
        self.source = Some((label.into(), None));
        self
    }

    /// Where it is from, named `label`, as a citation link that runs `f`. It is keyed
    /// `<key>:source`.
    pub fn source_link(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.source = Some((label.into(), Some(Rc::new(f))));
        self
    }

    /// Where the parts line up.
    pub fn align(mut self, align: QuoteAlign) -> Self {
        self.align = align;
        self
    }

    /// How it is set ([`QuoteStyle::Bar`] unless told otherwise).
    pub fn style(mut self, style: QuoteStyle) -> Self {
        self.style = style;
        self
    }

    /// Builds the quotation.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let p = &t.prose;
        let k = self.key.as_str().to_owned();
        let centred = self.align == QuoteAlign::Center;
        let cross = if centred { Align::Center } else { Align::Start };
        let quote_ink = p.quote_text.unwrap_or(c.text_strong);

        // The quote itself: the reading size beside a bar or in a frame, a display size in the
        // serif face for a pull quote, its lines a little tighter as it grows.
        let words = match self.style {
            QuoteStyle::Pull => {
                let size = t.text.xl.size;
                Text::new(self.quote.clone())
                    .size(TypeSize::Xl)
                    .wrap(true)
                    .build(cx)
                    .family(Family::Serif)
                    .line_height((size * 1.25).round())
                    .letter_spacing(-0.01 * size)
            }
            QuoteStyle::Bar | QuoteStyle::Accent => {
                let size = t.text.lg.size;
                Text::new(self.quote.clone())
                    .size(TypeSize::Lg)
                    .weight(TypeWeight::Medium)
                    .wrap(true)
                    .build(cx)
                    .line_height((size * 1.4).round())
                    .letter_spacing(-0.005 * size)
            }
        }
        .color(quote_ink)
        .text_align(if centred {
            weft::TextAlign::Center
        } else {
            weft::TextAlign::Start
        });

        let mut body = col().grow(1.0).min_w(0.0).gap(t.spacing.s2).align(cross);
        if let Some(pre) = self.preline {
            body = body.child(
                Text::new(pre)
                    .size(TypeSize::Xs)
                    .weight(TypeWeight::Medium)
                    .ink(TextInk::Muted)
                    .build(cx),
            );
        }
        body = body.child(words);
        if let Some(sub) = self.subline {
            body = body.child(
                Text::new(sub)
                    .size(TypeSize::Sm)
                    .ink(TextInk::Muted)
                    .wrap(true)
                    .build(cx),
            );
        }
        if self.author.is_some() || self.source.is_some() {
            body = body.child(
                attribution(cx, &k, self.author, self.author_role, self.source).margin_edges(
                    above(if self.style == QuoteStyle::Pull {
                        t.spacing.s3
                    } else {
                        t.spacing.s1
                    }),
                ),
            );
        }

        let out = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.quote)
            .w_full();
        match self.style {
            QuoteStyle::Bar => {
                let out = out.pad_xy(p.quote_pad_x, p.quote_pad_y);
                if centred {
                    out.justify(Justify::Center).child(body)
                } else {
                    out.gap(p.quote_pad_x)
                        .child(
                            el().w(p.quote_bar.max(2.0))
                                .align_self(Align::Stretch)
                                .radius(t.radii.pill)
                                .fill(c.line_strong),
                        )
                        .child(body)
                }
            }
            QuoteStyle::Pull => {
                let mark = quote_mark(cx, c.text_faint);
                if centred {
                    out.justify(Justify::Center)
                        .pad_xy(p.quote_pad_x, p.quote_pad_y)
                        .child(
                            col()
                                .align(Align::Center)
                                .gap(t.spacing.s2)
                                .child(mark)
                                .child(body),
                        )
                } else {
                    // The mark hangs in the margin before the quote, its top on the first line.
                    out.align(Align::Start)
                        .gap(t.spacing.s3)
                        .pad_xy(0.0, p.quote_pad_y)
                        .child(mark.margin_edges(above(t.spacing.s1)))
                        .child(body)
                }
            }
            QuoteStyle::Accent => {
                // The frame clips the edge, so the edge follows its corners on either side.
                let edge = el()
                    .w(p.quote_bar.max(3.0))
                    .align_self(Align::Stretch)
                    .fill(c.accent);
                let frame = out
                    .clip()
                    .radius(t.radii.large)
                    .fill(c.raised.mix(
                        tone_tint(t, Tone::Accent).with_alpha(1.0),
                        0.5 * tone_tint(t, Tone::Accent).a,
                    ))
                    .border(1.0, c.line);
                let inner = row().grow(1.0).min_w(0.0).pad(t.spacing.s5).child(body);
                if centred {
                    frame.child(inner.justify(Justify::Center))
                } else {
                    frame.child(edge).child(inner)
                }
            }
        }
    }
}

/// Who said it and where it is from: the avatar, the name over the role, and after a hairline the
/// source as a citation link or words.
fn attribution<S: 'static>(
    cx: &Cx,
    key: &str,
    author: Option<(String, Option<Picture>)>,
    role: Option<String>,
    source: Option<(String, Option<Action<S>>)>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mut by = row().gap(t.spacing.s3).align(Align::Center);
    if let Some((name, picture)) = author {
        let mut avatar = Avatar::new(name.clone(), derive_initials(&name))
            .size(if role.is_some() { 36.0 } else { 24.0 });
        if let Some(pic) = picture {
            avatar = avatar.picture(pic);
        }
        let mut who = col().align(Align::Start);
        who = who.child(
            Text::new(name)
                .size(TypeSize::Sm)
                .weight(TypeWeight::Semibold)
                .ink(TextInk::Strong)
                .build(cx),
        );
        if let Some(role) = role {
            who = who.child(
                Text::new(role)
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            );
        }
        by = by.child(avatar.build(cx)).child(who);
        if source.is_some() {
            by = by.child(el().w(1.0).h(t.text.sm.line).fill(c.line_strong));
        }
    }
    if let Some((label, f)) = source {
        by = by.child(match f {
            Some(f) => Link::new(format!("{key}:source"), label)
                .variant(LinkVariant::Muted)
                .size(TypeSize::Sm)
                .external(true)
                .on_press(move |s, a| f(s, a))
                .build(cx),
            None => Text::new(label)
                .size(TypeSize::Sm)
                .ink(TextInk::Muted)
                .build(cx),
        });
    }
    by
}

/// Room above a part, and none round the rest of it.
fn above(px: f32) -> Edges {
    Edges {
        top: px,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    }
}

/// A large opening quote mark, drawn: two round heads with tails that rise to the start edge.
fn quote_mark<S>(cx: &Cx, ink: Color) -> El<S> {
    let t = cx.theme();
    let side = (t.text.xl.size * 1.3).round();
    let u = side / 24.0;
    let mut mark = Path::new();
    // Each comma: a round head of radius 4.5 at the foot, and a tail from its top curving up
    // and back to the start, as a filled shape.
    for x in [6.0_f32, 17.0] {
        let (cx0, cy0, r) = (x * u, 15.0 * u, 4.5 * u);
        mark.arc(Point::new(cx0, cy0), r, r, 0.0, std::f32::consts::TAU);
        // The tail, wound the same way round as the head so the two fill as one: up the
        // outside from the head's start side to its tip, and back down the inside.
        mark.move_to(Point::new(cx0 - r, cy0));
        mark.cubic_to(
            Point::new(cx0 - r, cy0 - 4.0 * u),
            Point::new(cx0 - 5.5 * u, cy0 - 10.0 * u),
            Point::new(cx0 + 2.0 * u, cy0 - 13.0 * u),
        );
        mark.line_to(Point::new(cx0 + 3.0 * u, cy0 - 12.0 * u));
        mark.cubic_to(
            Point::new(cx0 - r * 0.2, cy0 - 10.5 * u),
            Point::new(cx0 + r, cy0 - 7.0 * u),
            Point::new(cx0 + r, cy0),
        );
        mark.close();
    }
    path(mark)
        .view_box(Rect::new(0.0, 0.0, side, side))
        .size(side, side)
        .shrink(0.0)
        .path_fill(ink)
        .a11y_hidden(true)
}
