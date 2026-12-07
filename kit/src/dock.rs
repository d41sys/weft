//! Spring-animated floating app [`Dock`] with vector icon tiles,
//! active running dots, notification badges, and separator dividers.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, icon, row, text};

use crate::look::{
    Action, held_surface, hover_surface, pressable, quick, slip_spring, solid_danger_fill,
};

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

        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Navigation)
            .label("Application dock")
            .shrink(0.0)
            .align(Align::Center)
            .gap(6.0)
            .pad(8.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large + 4.0);

        for item in self.items {
            let Some(glyph) = item.glyph else {
                bar = bar.child(
                    el().w(1.0)
                        .h(self.tile_size * 0.65)
                        .shrink(0.0)
                        .margin_xy(2.0, 0.0)
                        .fill(c.line),
                );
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
                .radius(t.radii.medium + 2.0)
                .fill(tile_bg)
                .hover_fill(hover_surface(t, tile_bg))
                .pressed_fill(held_surface(t, tile_bg))
                .border(1.0, if item.active { c.line_strong } else { c.line })
                .hover_border(c.line_strong)
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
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
                // Nested raised cutout avoids SDF inner-fill bleed around the danger pill.
                tile = tile.child(
                    row()
                        .absolute()
                        .top(-5.5)
                        .right(-5.5)
                        .pad(1.5)
                        .radius(9.5)
                        .fill(c.raised)
                        .center()
                        .child(
                            row()
                                .h(16.0)
                                .min_w(16.0)
                                .pad_xy(4.0, 0.0)
                                .center()
                                .radius(8.0)
                                .fill(solid_danger_fill(t))
                                .child(
                                    text(badge)
                                        .font_size(11.0)
                                        .weight(t.text.weight.bold)
                                        .color(Color::WHITE),
                                ),
                        ),
                );
            }

            if let Some(f) = item.on_press {
                tile = tile.on_press_with(move |s, a| f(s, a));
            }
            let tile = pressable(t, tile, false).focus_ring(Color::TRANSPARENT);

            let dot = el()
                .size(4.0, 4.0)
                .radius(2.0)
                .fill(if item.active {
                    c.accent
                } else {
                    Color::TRANSPARENT
                })
                .animate(quick(t));

            bar = bar.child(col().align(Align::Center).gap(4.0).child(tile).child(dot));
        }

        bar
    }
}
