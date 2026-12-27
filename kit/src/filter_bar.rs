//! Faceted [`FilterBar`] and [`FilterFacet`] pills for data tables and lists.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, el, icon, row, text, wrap_row};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::look::{
    Action, Handler, Inset, Press, Pressing, held_surface, hover_surface, pressable, quick,
};
use crate::tag::{Tag, TagSize};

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
        // A facet holds its chosen values in a tag at the kit's one inset: as far from its end as
        // from its top and bottom, the facet's corners the tag's plus the gap.
        let nest = Inset::of(t);
        let tag = TagSize::Medium;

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

            // What it filters by has the same room before and after it; the chosen values
            // after the line are one inset from the line and from the other three sides.
            let mut name = row()
                .h_full()
                .align(Align::Center)
                .gap(6.0)
                .pad_xy(10.0, 0.0);
            let mut pill = row()
                .key(format!("{}:f:{}", self.key, facet.id))
                .role(Role::Button)
                .label(facet.label.clone())
                .h(nest.frame(tag.height()))
                .shrink(0.0)
                .align(Align::Center)
                .radius(nest.outer())
                .fill(c.raised)
                .hover_fill(hover_surface(t, c.raised))
                .pressed_fill(held_surface(t, c.raised))
                .press(t, Press::Standard)
                .border(1.0, if active { c.line_strong } else { c.line })
                .animate(quick(t));

            if let Some(g) = facet.icon {
                name = name.child(
                    icon(g)
                        .size(13.0)
                        .color(if active { c.text_strong } else { c.text_muted })
                        .el()
                        .shrink(0.0),
                );
            } else if !active {
                name = name.child(icon(Builtin::Plus).size(12.0).color(c.text_muted).el());
            }

            pill = pill.child(
                name.child(
                    text(facet.label)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if active { c.text_strong } else { c.text_body }),
                ),
            );

            if active {
                pill = pill.child(el().w(1.0).h_full().shrink(0.0).fill(c.line));
                let summary = if facet.selected.len() <= 2 {
                    facet.selected.join(", ")
                } else {
                    format!("{} selected", facet.selected.len())
                };
                pill = pill.child(
                    Tag::new(summary)
                        .tone(Tone::Accent)
                        .size(tag)
                        .radius(nest.radius)
                        .build(cx)
                        .margin_xy(nest.pad(1.0), 0.0),
                );
            }

            if let Some(on_toggle) = &self.on_toggle {
                let f = Rc::clone(on_toggle);
                pill = pill.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            bar = bar.child(pressable(t, pill, false));
        }

        if any_active && let Some(on_reset) = self.on_reset {
            let reset = Button::new(format!("{}:reset", self.key), "Reset")
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
                .tone(Tone::Neutral)
                .icon(Builtin::Close)
                .on_press(move |s, a| on_reset(s, a))
                .build(cx)
                .label("Reset filters");
            bar = bar.child(reset);
        }

        bar
    }
}
