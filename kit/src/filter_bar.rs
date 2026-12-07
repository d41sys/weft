//! Faceted [`FilterBar`] and [`FilterFacet`] pills for data tables and lists.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, el, icon, row, text, wrap_row};

use crate::look::{
    Action, Handler, held, held_surface, hover, hover_surface, pressable, quick, selected_fill,
    snappy,
};

/// One interactive filter facet pill inside a [`FilterBar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterFacet {
    /// Stable facet identifier.
    pub id: String,
    /// Facet category name (e.g. `"Status"`, `"Priority"`).
    pub label: String,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Currently active values shown on the pill (empty means inactive).
    pub selected: Vec<String>,
}

impl FilterFacet {
    /// Creates a filter facet pill.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        selected: impl IntoIterator<Item = impl Into<String>>,
    ) -> FilterFacet {
        FilterFacet {
            id: id.into(),
            label: label.into(),
            icon: None,
            selected: selected.into_iter().map(Into::into).collect(),
        }
    }

    /// Sets an optional leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }
}

/// A horizontal row of faceted filter pills showing active criteria, count badges, click-to-cycle
/// or open callbacks, and a `Reset` button whenever at least one filter is active.
pub struct FilterBar<S> {
    key: Key,
    facets: Vec<FilterFacet>,
    on_toggle: Option<Handler<S, String>>,
    on_reset: Option<Action<S>>,
}

impl<S: 'static> FilterBar<S> {
    /// Creates a filter bar from `facets`.
    pub fn new(key: impl Into<Key>, facets: impl IntoIterator<Item = FilterFacet>) -> FilterBar<S> {
        FilterBar {
            key: key.into(),
            facets: facets.into_iter().collect(),
            on_toggle: None,
            on_reset: None,
        }
    }

    /// Called with the facet `id` when a user clicks a facet pill.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Called when the user clicks the trailing `Reset` button.
    pub fn on_reset(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_reset = Some(Rc::new(f));
        self
    }

    /// Builds the filter bar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let any_active = self.facets.iter().any(|f| !f.selected.is_empty());

        let mut bar = wrap_row()
            .key(self.key.clone())
            .role(Role::Toolbar)
            .label("Filters")
            .w_full()
            .align(Align::Center)
            .gap(6.0);

        for facet in self.facets {
            let active = !facet.selected.is_empty();
            let id = facet.id.clone();

            let mut pill = row()
                .key(format!("{}:f:{}", self.key, facet.id))
                .role(Role::Button)
                .label(facet.label.clone())
                .h(30.0)
                .shrink(0.0)
                .align(Align::Center)
                .gap(7.0)
                .pad_edges(weft::Edges {
                    top: 0.0,
                    right: if active { 4.0 } else { 10.0 },
                    bottom: 0.0,
                    left: 10.0,
                })
                .radius(t.radii.medium)
                .fill(c.raised)
                .hover_fill(hover_surface(t, c.raised))
                .pressed_fill(held_surface(t, c.raised))
                .pressed_scale(crate::look::PRESS_SCALE)
                .border(1.0, if active { c.line_strong } else { c.line })
                .animate(quick(t));

            if let Some(g) = facet.icon {
                pill = pill.child(
                    icon(g)
                        .size(13.0)
                        .color(if active { c.text_strong } else { c.text_muted })
                        .el()
                        .shrink(0.0),
                );
            } else if !active {
                pill = pill.child(icon(Builtin::Plus).size(12.0).color(c.text_muted).el());
            }

            pill = pill.child(
                text(facet.label)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(if active { c.text_strong } else { c.text_body }),
            );

            if active {
                pill = pill.child(el().w(1.0).h(14.0).fill(c.text_muted.with_alpha(0.32)));
                let summary = if facet.selected.len() <= 2 {
                    facet.selected.join(", ")
                } else {
                    format!("{} selected", facet.selected.len())
                };
                pill = pill.child(
                    row()
                        .h(20.0)
                        .pad_xy(7.0, 0.0)
                        .center()
                        .radius(t.radii.small)
                        .fill(selected_fill(t))
                        .child(
                            text(summary)
                                .font_size(11.0)
                                .weight(t.text.weight.medium)
                                .color(c.text_strong),
                        ),
                );
            }

            if let Some(ref on_toggle) = self.on_toggle {
                let f = Rc::clone(on_toggle);
                pill = pill.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            bar = bar.child(pressable(t, pill, false).focus_ring(Color::TRANSPARENT));
        }

        if any_active && let Some(on_reset) = self.on_reset {
            let reset = pressable(
                t,
                row()
                    .key(format!("{}:reset", self.key))
                    .role(Role::Button)
                    .label("Reset filters")
                    .h(30.0)
                    .shrink(0.0)
                    .align(Align::Center)
                    .gap(5.0)
                    .pad_xy(9.0, 0.0)
                    .radius(t.radii.medium)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .pressed_scale(crate::look::PRESS_SCALE)
                    .animate(snappy(t))
                    .child(
                        text("Reset")
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    )
                    .child(icon(Builtin::Close).size(12.0).color(c.text_muted).el())
                    .on_press_with(move |s, a| on_reset(s, a)),
                false,
            )
            .focus_ring(Color::TRANSPARENT);
            bar = bar.child(reset);
        }

        bar
    }
}
