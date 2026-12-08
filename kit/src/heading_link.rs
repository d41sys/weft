//! [`HeadingLink`]: a heading a reader can link to. Its link button shows while the pointer is
//! over the heading or the button has the focus; pressing it scrolls the heading into view and
//! copies the link to it (`{base}#{slug}`).
//!
//! [`slugify`] makes the anchor from the words, the same way `weft_md::Markdown::headings`
//! makes the anchors of a document's headings, so the two agree;
//! [`crate::TocHeading::from_doc`] turns a Markdown document's headings into an
//! [`crate::AnchorToc`].

use weft::{Act, Align, Cx, El, Key, row};

pub use weft_md::slugify;

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::glyphs::Glyph;
use crate::look::Action;
use crate::typography::{Heading, TypeSize};

/// A heading with a link button. Keys: the heading row is `key`, the button `{key}:link`.
pub struct HeadingLink<S> {
    key: Key,
    words: String,
    slug: String,
    size: TypeSize,
    level: Option<u8>,
    link_label: String,
    base: String,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> HeadingLink<S> {
    /// A heading of `words` whose link button is named `link_label` (`"Copy link"`); its anchor
    /// is `slugify(words)`.
    pub fn new(
        key: impl Into<Key>,
        words: impl Into<String>,
        link_label: impl Into<String>,
    ) -> HeadingLink<S> {
        let words = words.into();
        HeadingLink {
            key: key.into(),
            slug: slugify(&words),
            words,
            size: TypeSize::Lg,
            level: None,
            link_label: link_label.into(),
            base: String::new(),
            on_copy: None,
        }
    }

    /// The anchor, instead of `slugify(words)` (a Markdown heading's [`weft_md::DocHeading`]
    /// slug, which is made unlike earlier ones).
    pub fn slug(mut self, slug: impl Into<String>) -> Self {
        self.slug = slug.into();
        self
    }

    /// The step of the text scale (by default [`TypeSize::Lg`]).
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// The heading's level for assistive tools (1 to 6), and its size: [`TypeSize::Xl`] for 1,
    /// `Lg` for 2, `Md` for 3, `Sm` below; [`HeadingLink::size`] after this overrides it.
    pub fn level(mut self, level: u8) -> Self {
        let level = level.clamp(1, 6);
        self.level = Some(level);
        self.size = match level {
            1 => TypeSize::Xl,
            2 => TypeSize::Lg,
            3 => TypeSize::Md,
            _ => TypeSize::Sm,
        };
        self
    }

    /// The address of the page the heading is on: the link copied is `{base}#{slug}` (by
    /// default `#{slug}`).
    pub fn base(mut self, url: impl Into<String>) -> Self {
        self.base = url.into();
        self
    }

    /// Called after the link was copied (to announce it, or to put the anchor in the address).
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(std::rc::Rc::new(f));
        self
    }

    /// The link the button copies.
    pub fn href(&self) -> String {
        format!("{}#{}", self.base, self.slug)
    }

    /// Builds the heading row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let href = self.href();
        let key = self.key.clone();
        let on_copy = self.on_copy;
        let button = IconButton::new(format!("{key}:link"), self.link_label, Glyph::Link)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::XSmall)
            .on_press(move |s, a| {
                a.scroll_into_view(key.clone());
                a.copy(href.clone());
                if let Some(f) = &on_copy {
                    f(s, a);
                }
            })
            .build(cx)
            .show_on_hover()
            .animate(crate::look::quick(cx.theme()));
        let mut heading = Heading::new(self.words).size(self.size).build(cx);
        if let Some(level) = self.level {
            heading = heading.heading_level(level);
        }
        row()
            .key(self.key)
            .align(Align::Center)
            .gap(6.0)
            .child(heading)
            .child(button)
    }
}
