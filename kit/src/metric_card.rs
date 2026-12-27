//! [`MetricCard`]: a card that says one number in large type over a plot that fills its width.

use weft::{Align, Cx, Direction, Edges, El, Justify, Key, Role, col, el, row, text};

use crate::card::{CARD_PAD, CardStyle, card_frame};
use crate::containers::RollingText;
use crate::dots::dot_field;
use crate::values::Delta;

/// The size of the number, px.
const FIGURE: f32 = 44.0;

/// What is under the number.
enum Canvas<S> {
    None,
    /// From edge to edge of the card, on its field of dots.
    Full(El<S>),
    /// As far from the edges as the words are, with no field under it.
    Inset(El<S>),
}

/// A card for one number and what is behind it: a name with a control across from it, the number
/// in large type with its change, a canvas that takes the width of the card, and a few small
/// figures under it. The canvas is any element: a [`TrendPlot`](crate::TrendPlot),
/// [`DotColumns`](crate::DotColumns), a [`DotGlobe`](crate::DotGlobe).
///
/// Keep the value under the pointer in the state and give it as the number: it rolls as the
/// plot is read. For a small figure in a row of others use [`StatCard`](crate::StatCard).
pub struct MetricCard<S> {
    key: Key,
    name: String,
    number: RollingText,
    mark: Option<El<S>>,
    control: Option<El<S>>,
    delta: Option<Delta>,
    caption: Option<String>,
    canvas: Canvas<S>,
    figures: Vec<(String, String)>,
    style: CardStyle,
}

impl<S: 'static> MetricCard<S> {
    /// A card called `name` for `value`.
    pub fn new(key: impl Into<Key>, name: impl Into<String>, value: f64) -> MetricCard<S> {
        let key = key.into();
        let number = RollingText::number(format!("{key}:number"), value).font_size(FIGURE);
        MetricCard {
            key,
            name: name.into(),
            number,
            mark: None,
            control: None,
            delta: None,
            caption: None,
            canvas: Canvas::None,
            figures: Vec::new(),
            style: CardStyle::Raised,
        }
    }

    /// Changes how the number is written: its decimals, a prefix, its size (44 px unless set).
    pub fn number(mut self, f: impl FnOnce(RollingText) -> RollingText) -> Self {
        self.number = f(self.number);
        self
    }

    /// A small mark before the name: an icon, a logo.
    pub fn mark(mut self, mark: El<S>) -> Self {
        self.mark = Some(mark);
        self
    }

    /// What is across from the name: the range of time, a menu.
    pub fn control(mut self, control: El<S>) -> Self {
        self.control = Some(control);
        self
    }

    /// The change, beside the number.
    pub fn delta(mut self, delta: Delta) -> Self {
        self.delta = Some(delta);
        self
    }

    /// A line under the number: when it was, what it is of.
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = Some(words.into());
        self
    }

    /// What fills the width of the card under the number, on a field of dots.
    pub fn canvas(mut self, canvas: El<S>) -> Self {
        self.canvas = Canvas::Full(canvas);
        self
    }

    /// What is under the number, as far from the edges as the words are and with no field of
    /// dots: a plot that has dots of its own.
    pub fn canvas_inset(mut self, canvas: El<S>) -> Self {
        self.canvas = Canvas::Inset(canvas);
        self
    }

    /// A small figure in the row at the foot, with its name.
    pub fn figure(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.figures.push((name.into(), value.into()));
        self
    }

    /// How the card is drawn ([`CardStyle::Raised`] unless set).
    pub fn style(mut self, style: CardStyle) -> Self {
        self.style = style;
        self
    }

    /// Builds the card. It is as wide as what holds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let small = |words: String| text(words).font_size(t.text.sm.size).color(c.text_muted);

        let head = row()
            .w_full()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .gap(t.spacing.s3)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .min_w(0.0)
                    .children(self.mark)
                    .child(
                        text(self.name.clone())
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_body)
                            .max_lines(1),
                    ),
            )
            .children(self.control);
        let number = row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(self.number.build(cx))
            .children(self.delta.map(|d| d.build(cx)));
        let words = col()
            .w_full()
            .pad(CARD_PAD)
            .gap(t.spacing.s2)
            .child(head)
            .child(
                col()
                    .w_full()
                    .child(number)
                    .children(self.caption.map(small)),
            );

        let mut top = col().w_full();
        match self.canvas {
            Canvas::None => top = top.child(words),
            Canvas::Full(canvas) => {
                let dots = c
                    .text_strong
                    .with_alpha(if t.scheme.is_dark() { 0.16 } else { 0.15 });
                top = top
                    .child(dot_field(dots, cx.direction() == Some(Direction::Rtl)))
                    .child(words.pad_edges(Edges {
                        bottom: 0.0,
                        ..Edges::all(CARD_PAD)
                    }))
                    .child(canvas);
            }
            Canvas::Inset(canvas) => {
                top = top.child(words).child(
                    el().w_full()
                        .pad_edges(Edges {
                            top: 0.0,
                            ..Edges::all(CARD_PAD)
                        })
                        .child(canvas),
                );
            }
        }
        let mut card = card_frame(t, self.style, col())
            .key(self.key)
            .role(Role::Group)
            .label(self.name)
            .w_full()
            .clip()
            .child(top);
        if !self.figures.is_empty() {
            card = card.child(el().w_full().h(1.0).fill(c.line)).child(
                row().w_full().pad(CARD_PAD).gap(t.spacing.s3).children(
                    self.figures.into_iter().map(|(name, value)| {
                        col()
                            .w(0.0)
                            .grow(1.0)
                            .gap(2.0)
                            .child(
                                text(name)
                                    .font_size(t.text.xs.size)
                                    .color(c.text_muted)
                                    .max_lines(1),
                            )
                            .child(
                                text(value)
                                    .font_size(t.text.sm.size)
                                    .weight(t.text.weight.medium)
                                    .color(c.text_strong)
                                    .tabular_nums()
                                    .max_lines(1),
                            )
                    }),
                ),
            );
        }
        card
    }
}
