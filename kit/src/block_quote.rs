//! [`BlockQuote`]: a pulled quotation with a bar at its edge, the words before and after it, who
//! said it, and where it is from.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, Picture, Role, col, el, row};

use crate::avatar::Avatar;
use crate::link::{Link, LinkVariant};
use crate::look::Action;
use crate::persona::derive_initials;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Where the parts of a [`BlockQuote`] line up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuoteAlign {
    /// At the leading edge, with a bar beside the quote.
    #[default]
    Start,
    /// In the middle, with no bar (a quote that stands alone on a page).
    Center,
}

/// A pulled quotation (Once UI's `BlockQuote`): the quote in the theme's quote colour beside a
/// bar, a line before it (`preline`) and after it (`subline`), the author with an avatar, and the
/// source as a link. Tools hear it as a group named by the quote, so the author and the source
/// read with it.
pub struct BlockQuote<S> {
    key: Key,
    quote: String,
    preline: Option<String>,
    subline: Option<String>,
    author: Option<(String, Option<Picture>)>,
    source: Option<(String, Option<Action<S>>)>,
    align: QuoteAlign,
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
            source: None,
            align: QuoteAlign::Start,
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

    /// Where it is from, named `label` ("once-ui.com").
    pub fn source(mut self, label: impl Into<String>) -> Self {
        self.source = Some((label.into(), None));
        self
    }

    /// Where it is from, named `label`, as a link that runs `f`.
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

    /// Builds the quotation.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let p = &t.prose;
        let k = self.key.as_str().to_owned();
        let centred = self.align == QuoteAlign::Center;
        let cross = if centred { Align::Center } else { Align::Start };
        let quote_ink = p.quote_text.unwrap_or(c.text_strong);

        let mut body = col().grow(1.0).min_w(0.0).gap(t.spacing.s2).align(cross);
        if let Some(pre) = self.preline {
            body = body.child(
                Text::new(pre)
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .build(cx),
            );
        }
        body = body.child(
            Text::new(self.quote.clone())
                .size(TypeSize::Lg)
                .weight(TypeWeight::Medium)
                .build(cx)
                .color(quote_ink),
        );
        if let Some(sub) = self.subline {
            body = body.child(
                Text::new(sub)
                    .size(TypeSize::Sm)
                    .ink(TextInk::Muted)
                    .build(cx),
            );
        }
        if self.author.is_some() || self.source.is_some() {
            let mut by = row().gap(t.spacing.s2).align(Align::Center);
            if let Some((name, picture)) = self.author {
                let mut avatar = Avatar::new(name.clone(), derive_initials(&name)).size(24.0);
                if let Some(pic) = picture {
                    avatar = avatar.picture(pic);
                }
                by = by.child(avatar.build(cx)).child(
                    Text::new(name)
                        .size(TypeSize::Sm)
                        .weight(TypeWeight::Medium)
                        .ink(TextInk::Strong)
                        .build(cx),
                );
            }
            if let Some((label, f)) = self.source {
                by = by.child(match f {
                    Some(f) => Link::new(format!("{k}:source"), label)
                        .variant(LinkVariant::Muted)
                        .external(true)
                        .on_press(move |s, a| f(s, a))
                        .build(cx),
                    None => Text::new(label)
                        .size(TypeSize::Sm)
                        .ink(TextInk::Muted)
                        .build(cx),
                });
            }
            body = body.child(by);
        }

        let mut out = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.quote)
            .w_full()
            .pad_xy(p.quote_pad_x, p.quote_pad_y);
        if !centred {
            out = out.gap(p.quote_pad_x).child(
                el().w(p.quote_bar.max(2.0))
                    .align_self(Align::Stretch)
                    .radius(t.radii.pill)
                    .fill(c.line_strong),
            );
        } else {
            out = out.justify(weft::Justify::Center);
        }
        out.child(body)
    }
}
