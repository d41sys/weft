//! AI starter [`PromptGrid`] tiles for empty-state prompt selection.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, Track, el, icon, row};

use crate::breakpoint::{Breakpoint, Layout};
use crate::card::{Card, CardStyle};
use crate::look::{Handler, quick};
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

/// Grid of clickable starter prompt tiles: equal columns that fill the width, tiles of a row
/// as tall as each other, one column on a phone. A tile reached by the pointer or the keyboard
/// shows an arrow at its top end.
pub struct PromptGrid<S> {
    key: Key,
    cards: Vec<PromptCard>,
    columns: usize,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> PromptGrid<S> {
    /// Creates a prompt grid from `cards`.
    pub fn new(key: impl Into<Key>, cards: impl IntoIterator<Item = PromptCard>) -> PromptGrid<S> {
        PromptGrid {
            key: key.into(),
            cards: cards.into_iter().collect(),
            columns: 2,
            on_select: None,
        }
    }

    /// How many columns the tiles fill (2 by default); a phone-wide window shows one.
    pub fn columns(mut self, n: usize) -> Self {
        self.columns = n.clamp(1, 6);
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
        let columns = if Layout::of(cx).at_most(Breakpoint::Xs) {
            1
        } else {
            self.columns
        };

        let mut grid = el()
            .key(self.key)
            .role(Role::Group)
            .label("Starter prompts")
            .w_full()
            .grid(vec![Track::Fr(1.0); columns])
            .gap(t.spacing.s2 + 2.0);

        for card in self.cards {
            let pressable = self.on_select.is_some();
            let mut tile = Card::new()
                .key(format!("{key_str}:{}", card.id))
                .style(CardStyle::Sunken)
                .pad(t.spacing.s3)
                .child(
                    row()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .pad_end(if pressable { 18.0 } else { 0.0 })
                        .child(
                            el().size(22.0, 22.0)
                                .shrink(0.0)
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
            let mut tile = tile.build(cx).gap(6.0).min_w(0.0);
            if pressable {
                tile = tile.hover_border(c.accent.with_alpha(0.5)).child(
                    el().absolute()
                        .top(t.spacing.s3 + 3.0)
                        .end(t.spacing.s3)
                        .a11y_hidden(true)
                        .show_on_hover()
                        .animate(quick(t))
                        .child(icon(Builtin::ArrowUpRight).size(14.0).color(c.accent).el()),
                );
            }
            grid = grid.child(tile);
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
