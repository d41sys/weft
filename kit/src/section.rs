//! [`Section`]: one band of a page (a hero, a feature row, a grid of cards, a call to action),
//! its heading, words, actions, media and content laid out by a [`SectionLayout`].

use weft::{Cx, El, Key, Role, col, el};

use crate::breakpoint::{Breakpoint, Layout};
use crate::flex::{Corner, Flex, FlexAxis, Place, Space, Surface};
use crate::grid::Grid;
use crate::tag::Tag;
use crate::typography::{Heading, Text, TextInk, TypeSize, TypeWeight};

/// How a [`Section`] lays out its parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SectionLayout {
    /// Everything in one centred column: the heading, the words, the actions, the media, then
    /// the content (a hero).
    #[default]
    Stack,
    /// The heading, words and actions beside the media (the words first), stacked one over the
    /// other at [`Breakpoint::M`] and narrower.
    Split,
    /// [`SectionLayout::Split`] with the media first.
    SplitReverse,
    /// The heading over the content in a grid of this many columns (two at
    /// [`Breakpoint::M`], one at [`Breakpoint::S`]).
    Grid(usize),
    /// A band on a tinted surface with the words at the start and the actions at the end (a call
    /// to action), stacked at [`Breakpoint::S`] and narrower.
    Banner,
}

/// One band of a page (Once UI's page sections): an optional eyebrow tag, a heading, a line of
/// words, actions, a piece of media and content, laid out by one [`SectionLayout`]. Tools hear
/// it as a region named by its heading.
pub struct Section<S> {
    key: Key,
    layout: SectionLayout,
    eyebrow: Option<String>,
    title: String,
    description: Option<String>,
    actions: Vec<El<S>>,
    media: Option<El<S>>,
    children: Vec<El<S>>,
    surface: Surface,
    width_hint: Option<f32>,
}

impl<S: 'static> Section<S> {
    /// A section headed `title`, laid out as a [`SectionLayout::Stack`].
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> Section<S> {
        Section {
            key: key.into(),
            layout: SectionLayout::Stack,
            eyebrow: None,
            title: title.into(),
            description: None,
            actions: Vec::new(),
            media: None,
            children: Vec::new(),
            surface: Surface::None,
            width_hint: None,
        }
    }

    /// How the parts are laid out.
    pub fn layout(mut self, layout: SectionLayout) -> Self {
        self.layout = layout;
        self
    }

    /// A short tag over the heading ("New", "Pricing").
    pub fn eyebrow(mut self, words: impl Into<String>) -> Self {
        self.eyebrow = Some(words.into());
        self
    }

    /// A line of words under the heading.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// Appends an action (a [`Button`](crate::Button), a [`Link`](crate::Link)).
    pub fn action(mut self, action: El<S>) -> Self {
        self.actions.push(action);
        self
    }

    /// The picture, video or demo the section shows.
    pub fn media(mut self, media: El<S>) -> Self {
        self.media = Some(media);
        self
    }

    /// Appends a piece of content (a card of a grid, a row of logos).
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Appends pieces of content.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// The surface behind the section (none by default; a banner is tinted with the accent's
    /// wash unless told otherwise).
    pub fn surface(mut self, surface: Surface) -> Self {
        self.surface = surface;
        self
    }

    /// The width the section has, for its breakpoints: the window's by default.
    pub fn width_hint(mut self, px: f32) -> Self {
        self.width_hint = Some(px);
        self
    }

    /// Builds the section.
    pub fn build(self, cx: &Cx) -> El<S> {
        let k = self.key.as_str().to_owned();
        let width = Layout::of_hint(cx, self.width_hint).width();
        let centred = self.layout == SectionLayout::Stack;
        let place = if centred { Place::Center } else { Place::Start };

        let mut words = Flex::column()
            .key(format!("{k}:words"))
            .gap(Space::S3)
            .horizontal(place)
            .width_hint(width);
        if let Some(eyebrow) = self.eyebrow {
            // A tag centres itself across its parent; a row of its own keeps it on the
            // section's side.
            words = words.child(weft::row().child(Tag::new(eyebrow).build(cx)));
        }
        let size = match self.layout {
            SectionLayout::Banner => TypeSize::Lg,
            _ => TypeSize::Xl,
        };
        words = words.child(
            Heading::new(self.title.clone())
                .size(size)
                .weight(TypeWeight::Semibold)
                .build(cx),
        );
        if let Some(d) = self.description {
            words = words.child(
                Text::new(d)
                    .size(TypeSize::Md)
                    .ink(TextInk::Muted)
                    .build(cx)
                    .max_w(640.0),
            );
        }
        let actions = (!self.actions.is_empty()).then(|| {
            Flex::row()
                .key(format!("{k}:actions"))
                .gap(Space::S2)
                .wrap(true)
                .horizontal(place)
                .vertical(Place::Center)
                .children(self.actions)
                .build(cx)
        });

        let body = match self.layout {
            SectionLayout::Stack => {
                let mut b = words;
                if let Some(a) = actions {
                    b = b.child(a);
                }
                if let Some(m) = self.media {
                    b = b.child(m);
                }
                b.children(self.children)
                    .gap(Space::S5)
                    .fill_width()
                    .build(cx)
            }
            SectionLayout::Split | SectionLayout::SplitReverse => {
                let mut text = words;
                if let Some(a) = actions {
                    text = text.child(a);
                }
                let text = text.children(self.children).gap(Space::S4).build(cx);
                let text = el().grow(1.0).w(0.0).min_w(0.0).child(text);
                let media = el().grow(1.0).w(0.0).min_w(0.0).children(self.media);
                let (a, b) = if self.layout == SectionLayout::Split {
                    (text, media)
                } else {
                    (media, text)
                };
                let stacked = Breakpoint::of(width) <= Breakpoint::M;
                let (a, b) = if stacked {
                    (a.w_full(), b.w_full())
                } else {
                    (a, b)
                };
                Flex::row()
                    .axis_at(Breakpoint::M, FlexAxis::Column)
                    .width_hint(width)
                    .gap(Space::S6)
                    .vertical(Place::Center)
                    .fill_width()
                    .child(a)
                    .child(b)
                    .build(cx)
            }
            SectionLayout::Grid(n) => {
                let n = n.max(1);
                let mut head = words;
                if let Some(a) = actions {
                    head = head.child(a);
                }
                let grid = Grid::new()
                    .key(format!("{k}:grid"))
                    .columns(n)
                    .columns_at(Breakpoint::M, n.min(2))
                    .columns_at(Breakpoint::S, 1)
                    .width_hint(width)
                    .gap(Space::S4)
                    .children(self.children)
                    .build(cx);
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s5)
                    .child(head.build(cx))
                    .children(self.media)
                    .child(grid)
            }
            SectionLayout::Banner => {
                let mut row = Flex::row()
                    .axis_at(Breakpoint::S, FlexAxis::Column)
                    .width_hint(width)
                    .gap(Space::S4)
                    .horizontal(Place::Between)
                    .vertical(Place::Center)
                    .fill_width()
                    .child(words.build(cx));
                if let Some(a) = actions {
                    row = row.child(a);
                }
                let surface = match self.surface {
                    Surface::None => Surface::Tone(crate::choice::Tone::Accent),
                    s => s,
                };
                return Flex::column()
                    .key(self.key)
                    .role(Role::Region)
                    .label(self.title)
                    .fill_width()
                    .pad(Space::S6)
                    .gap(Space::S4)
                    .surface(surface)
                    .corner(Corner::Large)
                    .child(row.build(cx))
                    .children(self.media)
                    .children(self.children)
                    .build(cx);
            }
        };
        Flex::column()
            .key(self.key)
            .role(Role::Region)
            .label(self.title)
            .fill_width()
            .pad_y(Space::S7)
            .pad_x(Space::S5)
            .surface(self.surface)
            .child(body)
            .build(cx)
    }
}
