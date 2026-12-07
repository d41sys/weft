//! Pressable [`Toggle`], single/multi-select [`ToggleGroup`], and seamless attached
//! [`ButtonGroup`].

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Nav, Role, el, icon, row, text};

use crate::look::{Handler, PRESS_SCALE, held, hover, pressable, quick, selected_fill};

/// Visual style of a [`Toggle`] or [`ToggleGroup`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleVariant {
    /// Transparent at rest; highlights with muted neutral fill on hover or when pressed.
    #[default]
    Default,
    /// Raised surface with `1px` border.
    Outline,
}

/// Height scale of a [`Toggle`] or [`ToggleGroup`] (`32` / `36` / `40` px).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleSize {
    /// Compact 32px height.
    Small,
    /// Standard 36px height.
    #[default]
    Medium,
    /// Prominent 40px height.
    Large,
}

impl ToggleSize {
    fn height(self) -> f32 {
        match self {
            ToggleSize::Small => 32.0,
            ToggleSize::Medium => 36.0,
            ToggleSize::Large => 40.0,
        }
    }

    fn pad_x(self) -> f32 {
        match self {
            ToggleSize::Small => 8.0,
            ToggleSize::Medium => 10.0,
            ToggleSize::Large => 12.0,
        }
    }

    fn glyph(self) -> f32 {
        match self {
            ToggleSize::Small => 14.0,
            ToggleSize::Medium => 15.0,
            ToggleSize::Large => 17.0,
        }
    }
}

/// A two-state pressable toggle button (e.g. Bold, Italic, Mute, Grid view).
pub struct Toggle<S> {
    key: Key,
    label: String,
    glyph: Option<Builtin>,
    show_label: bool,
    pressed: bool,
    variant: ToggleVariant,
    size: ToggleSize,
    disabled: bool,
    on_change: Option<Handler<S, bool>>,
}

impl<S: 'static> Toggle<S> {
    /// Creates a toggle button with accessible `label` and current `pressed` state.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, pressed: bool) -> Toggle<S> {
        Toggle {
            key: key.into(),
            label: label.into(),
            glyph: None,
            show_label: true,
            pressed,
            variant: ToggleVariant::Default,
            size: ToggleSize::Medium,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets a leading icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Controls whether the text label is visually shown beside the icon.
    pub fn show_label(mut self, on: bool) -> Self {
        self.show_label = on;
        self
    }

    /// Sets the visual variant (`Default` or `Outline`).
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the button height scale (`Small`, `Medium`, or `Large`).
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Called with the next pressed state when activated.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the toggle button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let on = self.pressed;
        let next = !on;
        let ink = if on { c.text_strong } else { c.text_muted };
        let fill = if on {
            selected_fill(t)
        } else if self.variant == ToggleVariant::Outline {
            c.raised
        } else {
            Color::TRANSPARENT
        };

        let mut btn = row()
            .key(self.key)
            .role(Role::Button)
            .label(self.label.clone())
            .checked(on)
            .h(self.size.height())
            .min_w(self.size.height())
            .shrink(0.0)
            .center()
            .gap(6.0)
            .pad_xy(
                if self.show_label || self.glyph.is_none() {
                    self.size.pad_x()
                } else {
                    0.0
                },
                0.0,
            )
            .radius(t.radii.small)
            .fill(fill)
            .hover_fill(if on {
                crate::look::hover_selected(t)
            } else {
                hover(t)
            })
            .pressed_fill(held(t))
            .pressed_scale(PRESS_SCALE)
            .animate(quick(t));

        if self.variant == ToggleVariant::Outline {
            btn = btn.border(1.0, c.line).hover_border(c.line_strong);
        }
        if let Some(g) = self.glyph {
            btn = btn.child(icon(g).size(self.size.glyph()).color(ink).el());
        }
        if self.show_label || self.glyph.is_none() {
            btn = btn.child(
                text(self.label)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(ink),
            );
        }
        if let Some(cb) = self.on_change
            && !self.disabled
        {
            btn = btn.on_press_with(move |s, a| cb(s, a, next));
        }
        pressable(t, btn, self.disabled)
    }
}

/// One option inside a [`ToggleGroup`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToggleGroupItem {
    /// Stable option identifier.
    pub id: String,
    /// Accessible label (also displayed unless `show_label` is `false`).
    pub label: String,
    /// Optional leading icon.
    pub icon: Option<Builtin>,
    /// Whether the text label is displayed.
    pub show_label: bool,
    /// Whether this item is disabled.
    pub disabled: bool,
}

impl ToggleGroupItem {
    /// Creates a toggle group option with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ToggleGroupItem {
        ToggleGroupItem {
            id: id.into(),
            label: label.into(),
            icon: None,
            show_label: true,
            disabled: false,
        }
    }

    /// Sets a leading icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Hides the visual label for icon-only groups while keeping it for assistive tools.
    pub fn icon_only(mut self) -> Self {
        self.show_label = false;
        self
    }

    /// Disables this item when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}

/// A horizontal row of related [`ToggleGroupItem`]s supporting single or multi-selection
/// (with arrow-key navigation and seamless outline or spaced layout).
pub struct ToggleGroup<S> {
    key: Key,
    label: String,
    items: Vec<ToggleGroupItem>,
    active: Vec<String>,
    variant: ToggleVariant,
    size: ToggleSize,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> ToggleGroup<S> {
    /// Creates a toggle group with `key`, accessible `label`, and currently active item IDs.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        active: impl IntoIterator<Item = impl Into<String>>,
    ) -> ToggleGroup<S> {
        ToggleGroup {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            active: active.into_iter().map(Into::into).collect(),
            variant: ToggleVariant::Outline,
            size: ToggleSize::Medium,
            on_toggle: None,
        }
    }

    /// Appends one option.
    pub fn item(mut self, item: ToggleGroupItem) -> Self {
        self.items.push(item);
        self
    }

    /// Sets the visual variant (`Default` spaced or `Outline` attached).
    pub fn variant(mut self, variant: ToggleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the height scale (`Small`, `Medium`, or `Large`).
    pub fn size(mut self, size: ToggleSize) -> Self {
        self.size = size;
        self
    }

    /// Called with the toggled item's `id`.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the toggle group element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let attached = self.variant == ToggleVariant::Outline;
        let mut strip = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .shrink(0.0)
            .arrow_nav(Nav::Horizontal);

        if attached {
            strip = strip
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.medium)
                .clip();
        } else {
            strip = strip.gap(t.spacing.s1);
        }

        for (i, item) in self.items.into_iter().enumerate() {
            if attached && i > 0 {
                strip = strip.child(el().w(1.0).h(self.size.height() - 2.0).fill(c.line));
            }
            let on = self.active.iter().any(|id| id == &item.id);
            let ink = if on { c.text_strong } else { c.text_muted };
            let h = if attached {
                self.size.height() - 2.0
            } else {
                self.size.height()
            };
            let mut btn = row()
                .key(format!("{}:{}", self.key, item.id))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(item.label.clone())
                .checked(on)
                .h(h)
                .min_w(h)
                .shrink(0.0)
                .center()
                .gap(6.0)
                .pad_xy(
                    if item.show_label || item.icon.is_none() {
                        self.size.pad_x()
                    } else {
                        0.0
                    },
                    0.0,
                )
                .radius(if attached { 0.0 } else { t.radii.small })
                .fill(if on {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if on {
                    crate::look::hover_selected(t)
                } else {
                    hover(t)
                })
                .pressed_fill(held(t))
                .animate(quick(t));

            if let Some(g) = item.icon {
                btn = btn.child(icon(g).size(self.size.glyph()).color(ink).el());
            }
            if item.show_label || item.icon.is_none() {
                btn = btn.child(
                    text(item.label)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(ink),
                );
            }
            if let Some(cb) = &self.on_toggle
                && !item.disabled
            {
                let cb = Rc::clone(cb);
                let id = item.id;
                btn = btn.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            let item_el = pressable(t, btn, item.disabled);
            strip = strip.child(if attached {
                item_el.focus_ring(Color::TRANSPARENT)
            } else {
                item_el
            });
        }
        strip
    }
}

/// Seamless attached [`ButtonGroup`]: joins related action
/// buttons with shared outer corner radius, hairline dividers,.
pub struct ButtonGroup<S> {
    key: Key,
    label: String,
    items: Vec<El<S>>,
}

impl<S: 'static> ButtonGroup<S> {
    /// Creates a button group container.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ButtonGroup<S> {
        ButtonGroup {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
        }
    }

    /// Appends one interactive button (or text segment) to the attached strip.
    pub fn child(mut self, item: El<S>) -> Self {
        self.items.push(item);
        self
    }

    /// Appends a styled outline-matching group button with `label` and optional `glyph`.
    pub fn button(
        self,
        cx: &Cx,
        key: impl Into<Key>,
        label: impl Into<String>,
        glyph: Option<Builtin>,
        on_press: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        let t = cx.theme();
        let c = &t.colors;
        let label = label.into();
        let mut btn = row()
            .key(key)
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(label.clone())
            .h(34.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(6.0)
            .center()
            .fill(Color::TRANSPARENT)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .on_press_with(on_press);
        if let Some(g) = glyph {
            btn = btn.child(icon(g).size(14.0).color(c.text_strong).el());
        }
        btn = btn.child(
            text(label)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong),
        );
        self.child(pressable(t, btn, false).focus_ring(Color::TRANSPARENT))
    }

    /// Builds the attached button group element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut out = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .shrink(0.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip();
        for (i, item) in self.items.into_iter().enumerate() {
            if i > 0 {
                out = out.child(el().w(1.0).h(34.0).fill(c.line));
            }
            out = out.child(item);
        }
        out
    }
}
