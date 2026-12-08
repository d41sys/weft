//! AI starter [`PromptGrid`] tiles for empty-state prompt selection.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, el, icon, row, wrap_row};

use crate::card::{Card, CardStyle};
use crate::look::Handler;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// One clickable prompt starter card in a [`PromptGrid`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptCard {
    /// Stable prompt identifier.
    pub id: String,
    /// Card headline.
    pub title: String,
    /// Short prompt preview description.
    pub description: String,
    /// Leading vector icon.
    pub icon: Builtin,
}

impl PromptCard {
    /// Creates a prompt card.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        glyph: Builtin,
    ) -> PromptCard {
        PromptCard {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            icon: glyph,
        }
    }
}

/// Grid of clickable starter prompt tiles.
pub struct PromptGrid<S> {
    key: Key,
    cards: Vec<PromptCard>,
    card_width: f32,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> PromptGrid<S> {
    /// Creates a prompt grid from `cards`.
    pub fn new(key: impl Into<Key>, cards: impl IntoIterator<Item = PromptCard>) -> PromptGrid<S> {
        PromptGrid {
            key: key.into(),
            cards: cards.into_iter().collect(),
            card_width: 184.0,
            on_select: None,
        }
    }

    /// Sets each tile's width in logical px (default `184.0`).
    pub fn card_width(mut self, px: f32) -> Self {
        self.card_width = px.max(130.0);
        self
    }

    /// Called with the clicked card's `id`.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the prompt grid element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();

        let mut grid = wrap_row()
            .key(self.key)
            .role(Role::Group)
            .label("Starter prompts")
            .w_full()
            .gap(t.spacing.s2 + 2.0);

        for card in self.cards {
            let mut tile = Card::new()
                .key(format!("{key_str}:{}", card.id))
                .style(CardStyle::Sunken)
                .pad(t.spacing.s3)
                .child(
                    row()
                        .align(Align::Center)
                        .gap(6.0)
                        .child(
                            el().size(22.0, 22.0)
                                .radius(t.radii.small)
                                .fill(c.raised)
                                .border(1.0, c.line)
                                .center()
                                .child(icon(card.icon).size(12.0).color(c.accent).el()),
                        )
                        .child(
                            Text::new(card.title.clone())
                                .size(TypeSize::Xs)
                                .weight(TypeWeight::Semibold)
                                .ink(TextInk::Strong)
                                .build(cx),
                        ),
                )
                .child(
                    Text::new(card.description)
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .wrap(true)
                        .build(cx),
                );
            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = card.id;
                tile = tile.on_press(card.title, move |s, a| cb(s, a, id.clone()));
            }
            grid = grid.child(tile.build(cx).gap(6.0).w(self.card_width));
        }

        grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_grid_stores_cards() {
        let g = PromptGrid::<()>::new(
            "pg",
            [PromptCard::new("a", "Audit", "Check UI", Builtin::Search)],
        );
        assert_eq!(g.cards.len(), 1);
        assert_eq!(g.cards[0].id, "a");
    }
}
