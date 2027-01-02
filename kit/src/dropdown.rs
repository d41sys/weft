//! [`Dropdown`]: a trigger and the panel it opens under it, a menu of [`MenuOption`]s or the
//! app's own content.

use std::rc::Rc;

use weft::{
    Align, Builtin, Cross, Cx, El, Icon, Key, Nav, Placement, Popup, Role, Side, overlay, row,
};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::context_menu::{MenuOption, dropdown_menu};
use crate::look::{Action, overlay_origin, overlay_surface, pressable};
use crate::option_row::menu_surface;

/// Whether a [`Dropdown`] is open, for an app that keeps it in its state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DropdownModel {
    open: bool,
}

impl DropdownModel {
    /// A closed dropdown.
    pub fn new() -> DropdownModel {
        DropdownModel::default()
    }

    /// Whether the panel is showing.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens or closes the panel.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    /// Opens the panel.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes the panel.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Opens a closed panel and closes an open one.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }
}

/// What a dropdown, a menu button or a picker hears when it should open (`true`) or close.
pub(crate) type OnOpen<S> = Rc<dyn Fn(&mut S, bool)>;

enum Trigger<S> {
    Button(Option<Icon>),
    Icon(Builtin),
    Custom(Box<El<S>>),
}

enum Content<S> {
    Items(Vec<MenuOption<S>>),
    /// The app's content; `rows` when it is a list of rows, which sit at the menu's inset,
    /// else it takes a popover's content padding.
    Panel {
        content: Box<El<S>>,
        rows: bool,
    },
}

/// A trigger and the panel it opens: a button with a chevron ([`Dropdown::new`]), an icon
/// button ([`Dropdown::icon`]) or the app's own element ([`Dropdown::custom`], such as a
/// [`User`](crate::User)), over a menu of [`MenuOption`]s ([`Dropdown::items`]) or the app's
/// own content ([`Dropdown::panel`]).
///
/// The trigger is keyed with the dropdown's key, tells tools what it opens and whether it is
/// open, and toggles the panel on a press. A menu moves with the arrow keys and closes when an
/// item is pressed; both close on Escape and on a press outside, and give the focus back to the
/// trigger. The panel is keyed `<key>:menu` (rows `<key>:menu:<n>`) or `<key>:panel`.
pub struct Dropdown<S> {
    key: Key,
    label: String,
    trigger: Trigger<S>,
    content: Content<S>,
    variant: ButtonVariant,
    size: ButtonSize,
    open: bool,
    on_open: Option<OnOpen<S>>,
    side: Side,
    cross: Cross,
    min_width: Option<f32>,
    match_width: bool,
    disabled: bool,
}

impl<S: 'static> Dropdown<S> {
    fn with(key: Key, label: String, trigger: Trigger<S>, variant: ButtonVariant) -> Self {
        Dropdown {
            key,
            label,
            trigger,
            content: Content::Items(Vec::new()),
            variant,
            size: ButtonSize::Medium,
            open: false,
            on_open: None,
            side: Side::Bottom,
            cross: Cross::Start,
            min_width: None,
            match_width: false,
            disabled: false,
        }
    }

    /// A button that says `label`, with a chevron after it. Secondary unless told otherwise.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Dropdown<S> {
        Dropdown::with(
            key.into(),
            label.into(),
            Trigger::Button(None),
            ButtonVariant::Secondary,
        )
    }

    /// A square icon button named `label`, such as a "More" button of three dots. Ghost unless
    /// told otherwise.
    pub fn icon(key: impl Into<Key>, label: impl Into<String>, glyph: Builtin) -> Dropdown<S> {
        Dropdown::with(
            key.into(),
            label.into(),
            Trigger::Icon(glyph),
            ButtonVariant::Ghost,
        )
    }

    /// The app's own element as the trigger, named `label` for tools: it is made pressable and
    /// reachable with the keyboard, and gets the dropdown's key.
    pub fn custom(key: impl Into<Key>, label: impl Into<String>, trigger: El<S>) -> Dropdown<S> {
        Dropdown::with(
            key.into(),
            label.into(),
            Trigger::Custom(Box::new(trigger)),
            ButtonVariant::Ghost,
        )
    }

    /// A picture before the words of a [`Dropdown::new`] button: a glyph, or a mark such as a
    /// [`Brand`](crate::Brand)'s.
    pub fn leading_icon(mut self, glyph: impl Into<Icon>) -> Self {
        if let Trigger::Button(g) = &mut self.trigger {
            *g = Some(glyph.into());
        }
        self
    }

    /// The style of a button trigger.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The size of a button trigger.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// The panel is a menu of these options.
    pub fn items(mut self, items: Vec<MenuOption<S>>) -> Self {
        self.content = Content::Items(items);
        self
    }

    /// The panel holds this content (a picker, a form), on the raised surface of a popover with
    /// a popover's content padding. It closes on Escape and a press outside; the content closes
    /// it itself otherwise, through [`Dropdown::on_open`]. A list of rows goes in
    /// [`Dropdown::rows`].
    pub fn panel(mut self, content: El<S>) -> Self {
        self.content = Content::Panel {
            content: Box::new(content),
            rows: false,
        };
        self
    }

    /// The panel holds the app's own list of [`OptionRow`]s (`in_menu`, `focusable`), at the
    /// inset of a menu's rows, as [`Dropdown::panel`] does otherwise. The list walks with the
    /// arrow keys and is a `hover_group`, so that one row at a time is lit, the keyboard's
    /// included.
    ///
    /// [`OptionRow`]: crate::OptionRow
    pub fn rows(mut self, content: El<S>) -> Self {
        self.content = Content::Panel {
            content: Box::new(content),
            rows: true,
        };
        self
    }

    /// Whether the panel is showing.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with `true` when the trigger asks to open the panel and `false` when it should
    /// close (a press on the trigger, an item, Escape or outside).
    pub fn on_open(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Reads the open state from `model` and keeps it there, through `get`.
    pub fn bind(
        mut self,
        model: &DropdownModel,
        get: impl Fn(&mut S) -> &mut DropdownModel + 'static,
    ) -> Self {
        self.open = model.open;
        self.on_open = Some(Rc::new(move |s, open| get(s).set_open(open)));
        self
    }

    /// Which side of the trigger the panel opens on, and how it lines up along that side.
    /// Below, lined up with the start, by default.
    pub fn placement(mut self, side: Side, cross: Cross) -> Self {
        self.side = side;
        self.cross = cross;
        self
    }

    /// The narrowest the panel may be.
    pub fn min_width(mut self, px: f32) -> Self {
        self.min_width = Some(px);
        self
    }

    /// Makes the panel as wide as the trigger.
    pub fn match_trigger_width(mut self, on: bool) -> Self {
        self.match_width = on;
        self
    }

    /// A disabled trigger takes no press and the panel does not show.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Builds the trigger, and the panel after it while open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let open = self.open && !self.disabled;
        let popup = match self.content {
            Content::Items(_) => Popup::Menu,
            Content::Panel { .. } => Popup::Dialog,
        };
        let on_open = self.on_open;
        let toggle = on_open.clone();
        let press = move |s: &mut S| {
            if let Some(f) = &toggle {
                f(s, !open);
            }
        };

        let trigger = match self.trigger {
            Trigger::Button(glyph) => {
                let mut b = Button::new(self.key.clone(), self.label.clone())
                    .variant(self.variant)
                    .size(self.size)
                    .disabled(self.disabled)
                    .expanded(open)
                    .trailing_icon(Builtin::ChevronDown)
                    .on_press(move |s, _| press(s));
                if let Some(g) = glyph {
                    b = b.icon(g);
                }
                b.build(cx)
            }
            Trigger::Icon(glyph) => IconButton::new(self.key.clone(), self.label.clone(), glyph)
                .variant(self.variant)
                .size(self.size)
                .disabled(self.disabled)
                .expanded(open)
                .on_press(move |s, _| press(s))
                .build(cx),
            Trigger::Custom(el) => {
                let el = (*el)
                    .key(self.key.clone())
                    .role(Role::Button)
                    .label(self.label.clone())
                    .expanded(open);
                let el = pressable(t, el, self.disabled);
                if self.disabled {
                    el
                } else {
                    el.on_press_with(move |s, _| press(s))
                }
            }
        };
        let trigger = trigger.has_popup(popup);

        let mut wrap = row().align(Align::Center).child(trigger);
        if !open {
            return wrap;
        }
        let close: Action<S> = Rc::new(move |s, _| {
            if let Some(f) = &on_open {
                f(s, false);
            }
        });
        let mut panel = match self.content {
            Content::Items(items) => overlay_origin(
                cx,
                dropdown_menu(cx, &format!("{key}:menu"), &key, items, close)
                    .side(self.side)
                    .cross(self.cross),
                self.side,
                self.cross,
            ),
            Content::Panel { content, rows } => overlay_origin(
                cx,
                if rows {
                    menu_surface(t, overlay())
                } else {
                    overlay_surface(t, overlay()).pad(t.spacing.s3)
                },
                self.side,
                self.cross,
            )
            .key(format!("{key}:panel"))
            .role(Role::Dialog)
            .label(self.label)
            .anchor(key.as_str())
            .placement(
                Placement::default()
                    .side(self.side)
                    .cross(self.cross)
                    .gap(4.0),
            )
            .press_through(true)
            .on_dismiss_with(move |s, a| close(s, a))
            .child(if rows {
                content.arrow_nav(Nav::Vertical).hover_group()
            } else {
                *content
            }),
        };
        if let Some(w) = self.min_width {
            panel = panel.min_w(w);
        }
        if self.match_width {
            panel = panel.match_anchor_width();
        }
        wrap = wrap.child(panel);
        wrap
    }
}

#[cfg(test)]
mod tests {
    use super::DropdownModel;

    #[test]
    fn the_model_opens_closes_and_toggles() {
        let mut m = DropdownModel::new();
        assert!(!m.is_open());
        m.toggle();
        assert!(m.is_open());
        m.close();
        assert!(!m.is_open());
        m.open();
        m.set_open(false);
        assert!(!m.is_open());
    }
}
