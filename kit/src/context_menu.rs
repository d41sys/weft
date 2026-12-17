//! Right-click / `Shift+F10` [`ContextMenu`]: a menu of [`MenuOption`]s drawn with
//! [`OptionRow`], with submenus that open on a resting pointer or the arrow keys.

use std::rc::Rc;

use weft::{
    Act, Cross, Cx, El, Icon, Key, KeyEvent, Nav, Placement, Point, Popup, Rect, Role, Side, col,
    overlay,
};

use crate::divider::Divider;
use crate::look::{Action, overlay_origin};
use crate::option_row::{OptionHeading, OptionRow, menu_surface};

/// Open-position state for a [`ContextMenu`] stored in application state `S`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContextMenuModel {
    at: Option<Point>,
}

impl ContextMenuModel {
    /// Creates a closed context menu model.
    pub fn new() -> ContextMenuModel {
        ContextMenuModel { at: None }
    }

    /// Returns the window point where the menu is currently open, if any.
    pub fn at(&self) -> Option<Point> {
        self.at
    }

    /// Returns `true` when the context menu is open.
    pub fn is_open(&self) -> bool {
        self.at.is_some()
    }

    /// Opens the context menu at `at`.
    pub fn open_at(&mut self, at: Point) {
        self.at = Some(at);
    }

    /// Closes the context menu.
    pub fn close(&mut self) {
        self.at = None;
    }
}

/// What a line of a [`MenuOption`] is.
enum MenuKind<S> {
    Item {
        icon: Option<Icon>,
        hint: Option<String>,
        tag: Option<String>,
        checked: Option<bool>,
        danger: bool,
        disabled: bool,
        submenu: Option<Vec<MenuOption<S>>>,
        on_press: Option<Action<S>>,
    },
    Heading,
    Separator,
}

/// One line of a [`ContextMenu`]: a command, a choice that is on or off, a group's heading, a
/// line between groups, or the door of a submenu. Its row is an [`OptionRow`].
pub struct MenuOption<S> {
    label: String,
    kind: MenuKind<S>,
}

impl<S: 'static> MenuOption<S> {
    /// A command with these words.
    pub fn new(label: impl Into<String>) -> MenuOption<S> {
        MenuOption {
            label: label.into(),
            kind: MenuKind::Item {
                icon: None,
                hint: None,
                tag: None,
                checked: None,
                danger: false,
                disabled: false,
                submenu: None,
                on_press: None,
            },
        }
    }

    /// A line between groups of items; it takes no focus.
    pub fn separator() -> MenuOption<S> {
        MenuOption {
            label: String::new(),
            kind: MenuKind::Separator,
        }
    }

    /// The name of the group of items that follows: quiet words that take no focus.
    pub fn heading(label: impl Into<String>) -> MenuOption<S> {
        MenuOption {
            label: label.into(),
            kind: MenuKind::Heading,
        }
    }

    fn item(mut self, f: impl FnOnce(&mut MenuKind<S>)) -> Self {
        f(&mut self.kind);
        self
    }

    /// A picture before the words; every item has the room for one when any has it.
    pub fn icon(self, glyph: impl Into<Icon>) -> Self {
        let glyph = glyph.into();
        self.item(|k| {
            if let MenuKind::Item { icon, .. } = k {
                *icon = Some(glyph);
            }
        })
    }

    /// Words in the right column, whatever they are (a chord written as text).
    pub fn hint(self, words: impl Into<String>) -> Self {
        let words = words.into();
        self.item(|k| {
            if let MenuKind::Item { hint, .. } = k {
                *hint = Some(words);
            }
        })
    }

    /// Shows the chord of the app's shortcut named `id` (`Runtime::set_shortcuts`) in the right
    /// column; nothing when the table has no such name.
    pub fn shortcut(self, cx: &Cx, id: &str) -> Self {
        match cx.shortcut(id) {
            Some(chord) => self.hint(chord),
            None => self,
        }
    }

    /// A small tag after the words (`3`, `New`); tools hear it after the label.
    pub fn tag(self, words: impl Into<String>) -> Self {
        let words = words.into();
        self.item(|k| {
            if let MenuKind::Item { tag, .. } = k {
                *tag = Some(words);
            }
        })
    }

    /// The item is a choice that is on (`true`, a check shows) or off.
    pub fn checked(self, on: bool) -> Self {
        self.item(|k| {
            if let MenuKind::Item { checked, .. } = k {
                *checked = Some(on);
            }
        })
    }

    /// The item does what cannot be undone: it is drawn in the danger colour.
    pub fn danger(self, on: bool) -> Self {
        self.item(|k| {
            if let MenuKind::Item { danger, .. } = k {
                *danger = on;
            }
        })
    }

    /// The item is dimmed, takes no focus and does nothing.
    pub fn disabled(self, on: bool) -> Self {
        self.item(|k| {
            if let MenuKind::Item { disabled, .. } = k {
                *disabled = on;
            }
        })
    }

    /// The item opens a submenu of `items` beside the menu: with the pointer after it has rested
    /// on the item, and with Right (Left right to left), Enter or Space. Left and Escape close it.
    /// The item's own press is not used.
    pub fn submenu(self, items: Vec<MenuOption<S>>) -> Self {
        self.item(|k| {
            if let MenuKind::Item { submenu, .. } = k {
                *submenu = Some(items);
            }
        })
    }

    /// Runs when the item is pressed, after the menu has been closed.
    pub fn on_press(self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        let f: Action<S> = Rc::new(f);
        self.item(|k| {
            if let MenuKind::Item { on_press, .. } = k {
                *on_press = Some(f);
            }
        })
    }

    fn focusable(&self) -> bool {
        matches!(
            self.kind,
            MenuKind::Item {
                disabled: false,
                ..
            }
        )
    }
}

/// The panel of one level of a menu: its rows keyed `<prefix>:<n>`, with the submenus they open
/// inside them.
fn menu_panel<S: 'static>(
    cx: &Cx,
    prefix: &str,
    items: Vec<MenuOption<S>>,
    close: &Action<S>,
) -> El<S> {
    let t = cx.theme();
    // Every row keeps the column for a check or a picture when any row has one, so the words of
    // the whole menu, and its headings, start at one place.
    let lead = items.iter().any(|i| {
        matches!(
            i.kind,
            MenuKind::Item {
                checked: Some(_),
                ..
            } | MenuKind::Item { icon: Some(_), .. }
        )
    });
    let mut panel = col();
    for (i, item) in items.into_iter().enumerate() {
        let (icon, hint, tag, checked, danger, disabled, submenu, on_press) = match item.kind {
            MenuKind::Separator => {
                panel = panel.child(
                    col()
                        .pad_xy(0.0, t.spacing.s1)
                        .child(Divider::horizontal().build(cx).role(Role::Separator)),
                );
                continue;
            }
            MenuKind::Heading => {
                panel = panel.child(OptionHeading::new(item.label).lead_slot(lead).build(cx));
                continue;
            }
            MenuKind::Item {
                icon,
                hint,
                tag,
                checked,
                danger,
                disabled,
                submenu,
                on_press,
            } => (
                icon, hint, tag, checked, danger, disabled, submenu, on_press,
            ),
        };
        let ikey = format!("{prefix}:{i}");
        let sub_key = format!("{ikey}:sub");
        let has_sub = submenu.is_some();
        // The row whose submenu holds the focus keeps the light at rest; the row under the
        // pointer or the keyboard takes it through the panel's one light.
        let lit = has_sub && cx.focus_within(&sub_key);
        let name = match &tag {
            Some(b) => cx.format(
                weft::strings::key::LABEL_STATUS,
                &[("label", &item.label), ("status", b)],
            ),
            None => item.label.clone(),
        };
        let mut opt = OptionRow::new(ikey.as_str(), item.label.clone())
            .role(Role::MenuItem)
            .in_menu(true)
            .focusable(!disabled)
            .highlighted(lit)
            .lead_slot(lead)
            .danger(danger)
            .disabled(disabled)
            .submenu(has_sub);
        if let Some(on) = checked {
            opt = opt.check(on);
        }
        if let Some(g) = icon {
            opt = opt.icon(g);
        }
        if let Some(b) = tag {
            opt = opt.tag(b);
        }
        if let Some(h) = hint {
            opt = opt.hint(h);
        }
        let hover_key = ikey.clone();
        opt = opt.on_hover(move |_, a, over| {
            a.view_unchanged();
            if over {
                a.menu_hover(hover_key.as_str(), has_sub);
            }
        });
        if !has_sub {
            let shut = Rc::clone(close);
            opt = opt.on_press(move |s, a| {
                shut(s, a);
                if let Some(h) = &on_press {
                    h(s, a);
                }
            });
        }
        let mut row = opt.build(cx).label(name);
        if let Some(subs) = submenu {
            let first: Option<Key> = subs
                .iter()
                .position(MenuOption::focusable)
                .map(|j| format!("{sub_key}:{j}").into());
            let (open_key, go) = (ikey.clone(), first.clone());
            let (press_key, press_go) = (ikey.clone(), first);
            let back = ikey.clone();
            row = row
                .has_popup(Popup::Menu)
                .expanded(false)
                .on_key_with(move |_, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    let forward = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
                    if ev.key != forward || m.shift || m.ctrl || m.alt || m.cmd {
                        return false;
                    }
                    a.menu_open(open_key.as_str(), go.clone());
                    true
                })
                .on_press_with(move |_, a| a.menu_open(press_key.as_str(), press_go.clone()));
            let sub = overlay_origin(cx, menu_surface(t, overlay()), Side::End, Cross::Start)
                .hover_group()
                .key(sub_key.as_str())
                .role(Role::Menu)
                .label(item.label)
                .submenu_of(ikey.as_str())
                .arrow_nav(Nav::Vertical)
                .anchor(ikey.as_str())
                .placement(
                    Placement::default()
                        .side(Side::End)
                        .cross(Cross::Start)
                        .gap(2.0),
                )
                .on_key_with(move |_, a, ev: &KeyEvent| {
                    let m = ev.mods;
                    let backward = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
                    let plain = !(m.shift || m.ctrl || m.alt || m.cmd);
                    if plain && (ev.key == backward || ev.key == "Escape") {
                        a.menu_close(back.as_str(), true);
                        return true;
                    }
                    false
                })
                .child(menu_panel(cx, &sub_key, subs, close));
            row = row.child(sub);
        }
        panel = panel.child(row);
    }
    panel
}

/// A menu of [`MenuOption`]s that opens under the element keyed `anchor`: the list of a menu
/// button, a split button or a menu bar. Its rows are keyed `<key>:<n>`. It closes with `close`
/// on Escape, on a press outside, and when an item is pressed, before that item's handler runs.
pub(crate) fn dropdown_menu<S: 'static>(
    cx: &Cx,
    key: &str,
    anchor: &str,
    items: Vec<MenuOption<S>>,
    close: Action<S>,
) -> El<S> {
    let t = cx.theme();
    let dismiss = Rc::clone(&close);
    overlay_origin(cx, menu_surface(t, overlay()), Side::Bottom, Cross::Start)
        .hover_group()
        .key(key)
        .role(Role::Menu)
        .arrow_nav(Nav::Vertical)
        .press_through(true)
        .anchor(anchor)
        .placement(
            Placement::default()
                .side(Side::Bottom)
                .cross(Cross::Start)
                .gap(4.0),
        )
        .on_dismiss_with(move |s, a| dismiss(s, a))
        .child(menu_panel(cx, key, items, &close))
}

/// Wraps a target element so a secondary click (right-click) or `Shift+F10` opens a menu of
/// [`MenuOption`]s at the pointer. Arrow keys, Home, End and typing a letter move through the
/// items, Enter and Space press the one with the focus, and a press, Escape or a press outside
/// closes it.
pub struct ContextMenu<S> {
    key: Key,
    target: El<S>,
    items: Vec<MenuOption<S>>,
    at: Option<Point>,
    get: Option<fn(&mut S) -> &mut ContextMenuModel>,
}

impl<S: 'static> ContextMenu<S> {
    /// Creates a context menu wrapper for `target`.
    pub fn new(key: impl Into<Key>, target: El<S>) -> ContextMenu<S> {
        ContextMenu {
            key: key.into(),
            target,
            items: Vec::new(),
            at: None,
            get: None,
        }
    }

    /// Sets the menu items shown when the context menu opens.
    pub fn items(mut self, items: Vec<MenuOption<S>>) -> Self {
        self.items = items;
        self
    }

    /// Binds open/close state to a [`ContextMenuModel`] stored in state `S`.
    pub fn bind(
        mut self,
        model: &ContextMenuModel,
        get: fn(&mut S) -> &mut ContextMenuModel,
    ) -> Self {
        self.at = model.at();
        self.get = Some(get);
        self
    }

    /// Builds the target wrapper plus floating context menu when open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let mut target = self.target;
        if let Some(get) = self.get {
            target = target.has_popup(Popup::Menu).on_context_menu(move |s, ev| {
                get(s).open_at(ev.at);
            });
        }

        let Some(at) = self.at else {
            return target;
        };

        let t = cx.theme();
        let get = self.get;
        let close: Action<S> = Rc::new(move |s, _| {
            if let Some(get) = get {
                get(s).close();
            }
        });
        let menu_key = format!("{}:menu", self.key.as_str());
        let dismiss = Rc::clone(&close);
        let menu = menu_surface(t, overlay())
            .hover_group()
            .key(menu_key.as_str())
            .role(Role::Menu)
            .arrow_nav(Nav::Vertical)
            .press_through(true)
            .anchor_rect(Rect::new(at.x, at.y, 0.0, 0.0))
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(0.0),
            )
            .on_dismiss_with(move |s, a| dismiss(s, a))
            .child(menu_panel(cx, &menu_key, self.items, &close));

        target.child(menu)
    }
}

#[cfg(test)]
mod tests {
    use super::{ContextMenuModel, MenuOption, dropdown_menu};
    use std::rc::Rc;
    use weft::{Cx, El, Point, Runtime, col, el};

    struct Menu {
        open: bool,
        ran: u32,
    }

    fn view(s: &Menu, cx: &Cx) -> El<Menu> {
        let mut root = col()
            .size(400.0, 300.0)
            .child(el().key("anchor").size(80.0, 28.0));
        if s.open {
            root = root.child(dropdown_menu(
                cx,
                "dd",
                "anchor",
                vec![
                    MenuOption::new("Rename").on_press(|s: &mut Menu, _| s.ran += 1),
                    MenuOption::new("Delete").danger(true),
                ],
                Rc::new(|s: &mut Menu, _| s.open = false),
            ));
        }
        root
    }

    #[test]
    fn dropdown_opens_under_its_anchor_runs_an_item_and_closes() {
        let mut rt = Runtime::new(
            Menu { open: true, ran: 0 },
            view,
            (400.0, 300.0),
            1.0,
            false,
        );
        rt.frame();
        let anchor = rt.rect_of("anchor").expect("anchor laid out");
        let row = rt.rect_of("dd:0").expect("menu row laid out");
        assert!(
            row.y >= anchor.y + anchor.h,
            "the menu opens under its anchor"
        );
        assert!(rt.press_at(row.x + row.w / 2.0, row.y + row.h / 2.0));
        rt.frame();
        assert_eq!(rt.state().ran, 1, "the item ran");
        assert!(!rt.state().open, "the menu closed");
    }

    #[test]
    fn context_menu_model_opens_and_closes() {
        let mut m = ContextMenuModel::new();
        assert!(!m.is_open());
        m.open_at(Point::new(42.0, 84.0));
        assert_eq!(m.at(), Some(Point::new(42.0, 84.0)));
        m.close();
        assert!(!m.is_open());
    }
}
