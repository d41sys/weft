//! AI starter [`PromptGrid`] tiles (inspired by Ant Design X `Prompts` & ChatGPT/Claude
//! empty-state starter cards).

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, el, icon, row, text, wrap_row};

use crate::look::{Handler, held_surface, hover_surface, pressable, quick};

fn scaled(t: &weft::Theme, px: f32) -> f32 {
    px * (t.text.sm.size / 13.0)
}

/// One clickable prompt starter card in a [`PromptGrid`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptCard {
    /// Stable prompt identifier.
    pub id: String,
    /// Card headline.
    pub title: String,
    /// Short prompt preview description.
    pub description: String,
    /// Leading Solar Linear icon.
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
            let mut tile = col()
                .key(format!("{key_str}:{}", card.id))
                .role(Role::Button)
                .label(card.title.clone())
                .w(self.card_width)
                .pad(t.spacing.s3)
                .gap(6.0)
                .fill(c.sunken)
                .border(1.0, c.line)
                .hover_fill(hover_surface(t, c.sunken))
                .hover_border(c.line_strong)
                .pressed_fill(held_surface(t, c.sunken))
                .pressed_scale(0.98)
                .animate(quick(t))
                .radius(t.radii.medium)
                .child(
                    row()
                        .align(Align::Center)
                        .gap(6.0)
                        .child(
                            el().size(22.0, 22.0)
                                .radius(6.0)
                                .fill(c.raised)
                                .border(1.0, c.line)
                                .center()
                                .child(icon(card.icon).size(12.0).color(c.accent).el()),
                        )
                        .child(
                            text(card.title)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong),
                        ),
                )
                .child(
                    text(card.description)
                        .font_size(scaled(t, 11.0))
                        .color(c.text_muted),
                );
            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = card.id;
                tile = tile.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            grid = grid.child(pressable(t, tile, false));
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
