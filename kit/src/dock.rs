//! Spring-animated floating app [`Dock`] with vector icon tiles,
//! active running dots, notification badges, and separator dividers.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, el, icon, row};

use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Action, Inset, Press, Pressing, held_surface, hover_surface, pressable, quick, slip_spring,
};
use crate::tag::Tag;

/// One icon tile or separator inside a [`Dock`].
pub struct DockItem<S> {
    id: String,
    label: String,
    glyph: Option<Builtin>,
    active: bool,
    badge: Option<String>,
    on_press: Option<Action<S>>,
}

impl<S: 'static> DockItem<S> {
    /// Creates an interactive dock app tile.
    pub fn app(id: impl Into<String>, label: impl Into<String>, glyph: Builtin) -> DockItem<S> {
        DockItem {
            id: id.into(),
            label: label.into(),
            glyph: Some(glyph),
            active: false,
            badge: None,
            on_press: None,
        }
    }

    /// Creates a subtle vertical hairline divider between dock groups.
    pub fn separator() -> DockItem<S> {
        DockItem {
            id: String::new(),
            label: String::new(),
            glyph: None,
            active: false,
            badge: None,
            on_press: None,
        }
    }

    /// Marks the app tile as active/running (shows a crisp indicator dot beneath it).
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// Shows a compact unread badge in the top-right corner of the tile.
    pub fn badge(mut self, count: impl Into<String>) -> Self {
        self.badge = Some(count.into());
        self
    }

    /// Sets the click handler for this dock tile.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }
}

/// A compact floating pill dock bar with spring-animated icon tiles, active running dots, and
/// unread badge pills.
pub struct Dock<S> {
    key: Key,
    items: Vec<DockItem<S>>,
    tile_size: f32,
}

impl<S: 'static> Dock<S> {
    /// Creates a dock from `items`.
    pub fn new(key: impl Into<Key>, items: impl IntoIterator<Item = DockItem<S>>) -> Dock<S> {
        Dock {
            key: key.into(),
            items: items.into_iter().collect(),
            tile_size: 42.0,
        }
    }

    /// Sets the square icon tile size in pixels (default `42.0`).
    pub fn tile_size(mut self, px: f32) -> Self {
        self.tile_size = px.clamp(32.0, 56.0);
        self
    }

    /// Builds the floating dock element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;

        // The tiles sit as far in from the dock's top and bottom as from its ends, their corners
        // concentric with the dock's; between tiles the gap is tighter.
        let dock_r = t.radii.large + 4.0;
        let nest = Inset::at(dock_r, t.spacing.s2 + 1.0);
        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Navigation)
            .label("Application dock")
            .shrink(0.0)
            .align(Align::Center)
            .gap(6.0)
            .pad(nest.pad(1.0))
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(dock_r);

        for item in self.items {
            let Some(glyph) = item.glyph else {
                bar = bar.child(Divider::vertical().inset(self.tile_size * 0.175).build(cx));
                continue;
            };

            let tile_bg = if item.active {
                hover_surface(t, c.sunken)
            } else {
                c.sunken
            };
            let mut tile = el()
                .key(format!("{}:{}", self.key, item.id))
                .role(Role::Button)
                .label(item.label)
                .size(self.tile_size, self.tile_size)
                .shrink(0.0)
                .center()
                .radius(nest.radius)
                .fill(tile_bg)
                .hover_fill(hover_surface(t, tile_bg))
                .pressed_fill(held_surface(t, tile_bg))
                .border(1.0, if item.active { c.line_strong } else { c.line })
                .hover_border(c.line_strong)
                .press(t, Press::Compact)
                .animate(slip_spring())
                .child(
                    icon(glyph)
                        .size(self.tile_size * 0.45)
                        .color(if item.active {
                            c.text_strong
                        } else {
                            c.text_body
                        })
                        .el(),
                );

            if let Some(badge) = item.badge {
                tile = tile.child(
                    Tag::new(badge)
                        .tone(Tone::Danger)
                        .build(cx)
                        .absolute()
                        .top(-7.0)
                        .right(-7.0),
                );
            }

            // The dot of an open app sits in the room under its tile, so the tile stays as far
            // in from the dock's bottom as from its other sides.
            let dot = 4.0;
            tile = tile.child(
                row()
                    .absolute()
                    .start(0.0)
                    .end(0.0)
                    .bottom(-(nest.pad(1.0) + dot) / 2.0)
                    .h(dot)
                    .center()
                    .a11y_hidden(true)
                    .child(
                        el().size(dot, dot)
                            .radius(t.radii.pill)
                            .fill(if item.active {
                                c.accent
                            } else {
                                Color::TRANSPARENT
                            })
                            .animate(quick(t)),
                    ),
            );

            if let Some(f) = item.on_press {
                tile = tile.on_press_with(move |s, a| f(s, a));
            }
            bar = bar.child(pressable(t, tile, false));
        }

        bar
    }
}
