//! Right-click / `Shift+F10` [`ContextMenu`]: a menu of [`MenuOption`]s drawn with
//! [`OptionRow`](crate::OptionRow). What the menu does is `weft::menu_with`'s.

use std::rc::Rc;

use weft::{Act, Cx, El, Icon, Key, MenuAt, MenuItem, Point, Popup, menu_with};

use crate::look::Action;
use crate::popup_look::KitLook;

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

/// One line of a [`ContextMenu`]: a command, a choice that is on or off, a group's heading, a
/// line between groups, or the door of a submenu. Its row is an [`OptionRow`]; what it does is
/// what a [`MenuItem`] does.
///
/// [`OptionRow`]: crate::OptionRow
pub struct MenuOption<S>(MenuItem<S>);

impl<S: 'static> MenuOption<S> {
    /// A command with these words.
    pub fn new(label: impl Into<String>) -> MenuOption<S> {
        MenuOption(MenuItem::new(label))
    }

    /// A line between groups of items; it takes no focus.
    pub fn separator() -> MenuOption<S> {
        MenuOption(MenuItem::separator())
    }

    /// The name of the group of items that follows: quiet words that take no focus.
    pub fn heading(label: impl Into<String>) -> MenuOption<S> {
        MenuOption(MenuItem::heading(label))
    }

    /// A picture before the words; every item has the room for one when any has it.
    pub fn icon(self, glyph: impl Into<Icon>) -> Self {
        MenuOption(self.0.icon(glyph))
    }

    /// Words in the right column, whatever they are (a chord written as text).
    pub fn hint(self, words: impl Into<String>) -> Self {
        MenuOption(self.0.hint(words))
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
        MenuOption(self.0.badge(words))
    }

    /// The item is a choice that is on (`true`, a check shows) or off.
    pub fn checked(self, on: bool) -> Self {
        MenuOption(self.0.checked(on))
    }

    /// The item does what cannot be undone: it is drawn in the danger colour.
    pub fn danger(self, on: bool) -> Self {
        MenuOption(self.0.danger(on))
    }

    /// The item is dimmed, takes no focus and does nothing.
    pub fn disabled(self, on: bool) -> Self {
        MenuOption(self.0.disabled(on))
    }

    /// The item opens a submenu of `items` beside the menu: with the pointer after it has rested
    /// on the item, and with Right (Left right to left), Enter or Space. Left and Escape close it.
    /// The item's own press is not used.
    pub fn submenu(self, items: Vec<MenuOption<S>>) -> Self {
        MenuOption(self.0.submenu(items.into_iter().map(|i| i.0).collect()))
    }

    /// Runs when the item is pressed, after the menu has been closed.
    pub fn on_press(self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        MenuOption(self.0.on_press_with(f))
    }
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
    menu_at(cx, key, MenuAt::Under(anchor.into()), items, close)
}

pub(crate) fn menu_at<S: 'static>(
    cx: &Cx,
    key: &str,
    at: MenuAt,
    items: Vec<MenuOption<S>>,
    close: Action<S>,
) -> El<S> {
    let items = items.into_iter().map(|i| i.0).collect();
    menu_with(cx, &KitLook, key, at, items, move |s, a| close(s, a))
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

        let get = self.get;
        let close: Action<S> = Rc::new(move |s, _| {
            if let Some(get) = get {
                get(s).close();
            }
        });
        let key = format!("{}:menu", self.key.as_str());
        let menu = menu_at(cx, &key, MenuAt::Point(at), self.items, close);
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
