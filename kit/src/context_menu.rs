//! Right-click / `Shift+F10` [`ContextMenu`] wrapper around [`weft::context_menu`].

use weft::{Cx, El, Key, MenuItem, Point};

use crate::look::{popover_enter, popover_exit};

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

/// Wraps a target element so secondary clicks (right-click) or `Shift+F10` open a shadow-free
/// floating menu at the pointer or element anchor.
pub struct ContextMenu<S> {
    key: Key,
    target: El<S>,
    items: Vec<MenuItem<S>>,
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
    pub fn items(mut self, items: Vec<MenuItem<S>>) -> Self {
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
            target = target
                .has_popup(weft::Popup::Menu)
                .on_context_menu(move |s, ev| {
                    get(s).open_at(ev.at);
                });
        }

        let Some(at) = self.at else {
            return target;
        };

        let t = cx.theme();
        let menu_key = format!("{}:menu", self.key.as_str());
        let menu_el = if let Some(get) = self.get {
            weft::context_menu(cx, menu_key, at, self.items, move |s| get(s).close())
        } else {
            weft::context_menu(cx, menu_key, at, self.items, |_| {})
        }
        .enter(popover_enter(t))
        .exit(popover_exit(t));

        target.child(menu_el)
    }
}

#[cfg(test)]
mod tests {
    use super::ContextMenuModel;
    use weft::Point;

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
