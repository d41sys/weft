//! [`BlockQuote`]: a pulled quotation in a [`QuoteStyle`] (a bar at its edge, a pull quote under a
//! large quote mark, or a framed quote with an accent edge), the words before and after it, who
//! said it and in what role, and where it is from.

use std::rc::Rc;

use weft::{
    Act, Align, ColorExt, Cx, Edges, El, Family, Justify, Key, Picture, Role, col, el, icon, row,
};

use crate::avatar::Avatar;
use crate::breakpoint::{is_narrow, row_or_wrap};
use crate::choice::Tone;
use crate::glyphs::Glyph;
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
    /// A pull quote: a large quote mark before the quote at the start edge (over it when
    /// centred), and the quote in the theme's serif face at a display size, set tight. With
    /// [`BlockQuote::hang`] the mark hangs in the margin outside the quote's box instead.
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
    hang: bool,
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
            hang: false,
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

    /// What the author does ("Design lead, Harbor & Pine"), under their name, beside a larger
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

    /// A start-aligned [`QuoteStyle::Pull`] quote hangs its mark in the margin before its box,
    /// so the words keep to the column of the text around them (`false`, the default, sets the
    /// mark in the box, before the words). The mark is as wide as the theme's largest text
    /// size and a third again, and as far again as the third spacing step from the words: the
    /// margin must have that room.
    pub fn hang(mut self, on: bool) -> Self {
        self.hang = on;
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
                attribution(cx, &k, self.author, self.author_role, self.source)
                    .justify(if centred && is_narrow(cx) {
                        Justify::Center
                    } else {
                        Justify::Start
                    })
                    .margin_edges(Edges::top(if self.style == QuoteStyle::Pull {
                        t.spacing.s3
                    } else {
                        t.spacing.s1
                    })),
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
                let side = (t.text.xl.size * 1.3).round();
                let mark = icon(Glyph::QuoteMark)
                    .size(side)
                    .color(c.text_faint)
                    .el()
                    .a11y_hidden(true);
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
                } else if self.hang {
                    // The mark hangs in the margin before the quote, its top on the first line,
                    // so the words keep to the column of the text around them.
                    out.pad_xy(0.0, p.quote_pad_y)
                        .child(
                            mark.absolute()
                                .start(-(side + t.spacing.s3))
                                .top(p.quote_pad_y + t.spacing.s1),
                        )
                        .child(body)
                } else {
                    // The mark before the words, its top on the first line.
                    out.align(Align::Start)
                        .gap(t.spacing.s3)
                        .pad_xy(0.0, p.quote_pad_y)
                        .child(mark.margin_edges(Edges::top(t.spacing.s1)))
                        .child(body)
                }
            }
            QuoteStyle::Accent => {
                // The line round the wash and the edge over it at the start are laid over the
                // frame, so neither takes room and the edge covers the line where they meet; the
                // frame clips the edge, so it follows the corners on either side.
                let line = el()
                    .absolute()
                    .start(0.0)
                    .end(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .radius(t.radii.large)
                    .border(1.0, c.line);
                let bar = p.quote_bar.max(3.0);
                let edge = el()
                    .absolute()
                    .start(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .w(bar)
                    .fill(c.accent);
                let frame = out.clip().radius(t.radii.large).fill(c.raised.mix(
                    tone_tint(t, Tone::Accent).with_alpha(1.0),
                    0.5 * tone_tint(t, Tone::Accent).a,
                ));
                let inner = row().grow(1.0).min_w(0.0).pad(t.spacing.s5).child(body);
                let frame = frame.child(line);
                if centred {
                    frame.child(inner.justify(Justify::Center))
                } else {
                    frame.child(inner).child(edge)
                }
            }
        }
    }
}

/// Who said it and where it is from: the avatar, the name over the role, and after a hairline the
/// source as a citation link or words, which in a window under 560 px may take a line of its own.
fn attribution<S: 'static>(
    cx: &Cx,
    key: &str,
    author: Option<(String, Option<Picture>)>,
    role: Option<String>,
    source: Option<(String, Option<Action<S>>)>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mut by = row_or_wrap(is_narrow(cx))
        .gap(t.spacing.s3)
        .align(Align::Center);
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
        let avatar = avatar.build(cx);
        by = if is_narrow(cx) {
            // The name stays by its picture when the source goes on to the next line.
            by.child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(avatar)
                    .child(who),
            )
        } else {
            let line = || el().w(1.0).h(t.text.sm.line).fill(c.line_strong);
            by.child(avatar)
                .child(who)
                .children(source.is_some().then(line))
        };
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
