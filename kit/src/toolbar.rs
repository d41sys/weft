//! A toolbar: a row of commands that the arrow keys walk, with separators and room between.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Nav, Role, el, icon, row, text};

use crate::look::{Action, held, hover, pressable, quick, selected_fill};

enum Kind<S> {
    Button {
        key: Key,
        label: String,
        glyph: Option<Builtin>,
        show_label: bool,
        toggled: Option<bool>,
        disabled: bool,
        on_press: Option<Action<S>>,
    },
    Separator,
    Spacer,
}

/// One thing in a toolbar: a button, a separator, or room.
pub struct ToolbarItem<S>(Kind<S>);

impl<S: 'static> ToolbarItem<S> {
    /// A button. Its `label` is its name for tools and, with [`ToolbarItem::show_label`], its
    /// words; give it a picture with [`ToolbarItem::icon`].
    pub fn button(key: impl Into<Key>, label: impl Into<String>) -> ToolbarItem<S> {
        ToolbarItem(Kind::Button {
            key: key.into(),
            label: label.into(),
            glyph: None,
            show_label: true,
            toggled: None,
            disabled: false,
            on_press: None,
        })
    }

    /// A vertical hairline divider between toolbar items.
    pub fn separator() -> ToolbarItem<S> {
        ToolbarItem(Kind::Separator)
    }

    /// Room that takes what is left, to push what follows to the end.
    pub fn spacer() -> ToolbarItem<S> {
        ToolbarItem(Kind::Spacer)
    }

    /// Sets the icon displayed on a toolbar button.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        if let Kind::Button { glyph: g, .. } = &mut self.0 {
            *g = Some(glyph);
        }
        self
    }

    /// Whether the words are drawn; a button with a picture and no words still has its name.
    pub fn show_label(mut self, show: bool) -> Self {
        if let Kind::Button { show_label, .. } = &mut self.0 {
            *show_label = show;
        }
        self
    }

    /// The button is on or off (a bold button while the text is bold).
    pub fn toggled(mut self, on: bool) -> Self {
        if let Kind::Button { toggled, .. } = &mut self.0 {
            *toggled = Some(on);
        }
        self
    }

    /// Disables the toolbar button when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let Kind::Button { disabled: d, .. } = &mut self.0 {
            *d = disabled;
        }
        self
    }

    /// Sets the press handler for a toolbar button.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        if let Kind::Button { on_press, .. } = &mut self.0 {
            *on_press = Some(Rc::new(f));
        }
        self
    }
}

/// A toolbar: left and right walk its buttons (Home and End to the first and last), which are
/// pressed with Space and Enter. It is a toolbar named `label` for tools, and a toggled button
/// is a pressed one.
pub struct Toolbar<S> {
    key: Key,
    label: String,
    items: Vec<ToolbarItem<S>>,
}

impl<S: 'static> Toolbar<S> {
    /// Creates a toolbar with accessible `label` and `items`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: impl IntoIterator<Item = ToolbarItem<S>>,
    ) -> Toolbar<S> {
        Toolbar {
            key: key.into(),
            label: label.into(),
            items: items.into_iter().collect(),
        }
    }

    /// Builds the toolbar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut bar = row()
            .key(self.key)
            .role(Role::Toolbar)
            .label(self.label)
            .vertical(false)
            .align(Align::Center)
            .gap(t.spacing.s1)
            .pad(t.spacing.s1)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .arrow_nav(Nav::Horizontal);
        for item in self.items {
            bar = bar.child(match item.0 {
                Kind::Separator => el()
                    .role(Role::Separator)
                    .vertical(true)
                    .w(1.0)
                    .h(18.0)
                    .fill(c.line),
                Kind::Spacer => el().grow(1.0),
                Kind::Button {
                    key,
                    label,
                    glyph,
                    show_label,
                    toggled,
                    disabled,
                    on_press,
                } => {
                    let on = toggled == Some(true);
                    let ink = if on { c.text_strong } else { c.text_muted };
                    let mut b = row()
                        .key(key)
                        .role(Role::Button)
                        .label(label.clone())
                        .align(Align::Center)
                        .gap(6.0)
                        .pad_xy(t.spacing.s2, t.spacing.s1 + 2.0)
                        .radius(t.radii.small)
                        .fill(if on {
                            selected_fill(t)
                        } else {
                            weft::Color::TRANSPARENT
                        })
                        .hover_fill(if on {
                            crate::look::hover_selected(t)
                        } else {
                            hover(t)
                        })
                        .pressed_fill(held(t))
                        .pressed_scale(0.96)
                        .animate(quick(t));
                    if let Some(on) = toggled {
                        b = b.checked(on);
                    }
                    if let Some(g) = glyph {
                        b = b.child(icon(g).size(15.0).color(ink).el());
                    }
                    if show_label || glyph.is_none() {
                        b = b.child(
                            text(label)
                                .font_size(t.text.sm.size)
                                .weight(t.text.weight.medium)
                                .color(ink),
                        );
                    }
                    if let Some(f) = on_press {
                        b = b.on_press_with(move |s, a| f(s, a));
                    }
                    pressable(t, b, disabled)
                }
            });
        }
        bar
    }
}
