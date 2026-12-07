//! Desktop application [`Menubar`] (`File`, `Edit`, `View`, `Help`) with hover-switching when a
//! top-level menu is open and keyboard Left/Right menu traversal.

use weft::{Align, Color, Cx, El, Key, KeyEvent, MenuItem, Popup, Role, menu, row, text};

use crate::look::{held, hover, popover_enter, popover_exit, pressable, quick, selected_fill};

/// Open-menu index state for a [`Menubar`] stored in application state `S`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenubarModel {
    open: Option<usize>,
}

impl MenubarModel {
    /// Creates a closed menubar model.
    pub fn new() -> MenubarModel {
        MenubarModel { open: None }
    }

    /// Returns the currently open top-level menu index, if any.
    pub fn open_index(&self) -> Option<usize> {
        self.open
    }

    /// Opens menu `index`.
    pub fn open(&mut self, index: usize) {
        self.open = Some(index);
    }

    /// Toggles menu `index` open or closed.
    pub fn toggle(&mut self, index: usize) {
        if self.open == Some(index) {
            self.open = None;
        } else {
            self.open = Some(index);
        }
    }

    /// Switches to `index` only if another menu is already open (classic desktop hover-switch).
    pub fn hover(&mut self, index: usize) {
        if self.open.is_some() {
            self.open = Some(index);
        }
    }

    /// Closes any open menu.
    pub fn close(&mut self) {
        self.open = None;
    }

    /// Moves the open menu left or right across `count` top-level menus.
    pub fn step(&mut self, delta: isize, count: usize) {
        if count == 0 {
            self.open = None;
            return;
        }
        if let Some(cur) = self.open {
            self.open = Some((cur as isize + delta).rem_euclid(count as isize) as usize);
        }
    }
}

/// One top-level menu entry in a [`Menubar`].
pub struct MenubarMenu<S> {
    /// Visible top-level trigger label (e.g. `"File"`).
    pub label: String,
    /// Items shown inside the menu when open.
    pub items: Vec<MenuItem<S>>,
}

impl<S> MenubarMenu<S> {
    /// Creates a top-level menubar entry.
    pub fn new(label: impl Into<String>, items: Vec<MenuItem<S>>) -> MenubarMenu<S> {
        MenubarMenu {
            label: label.into(),
            items,
        }
    }
}

type MenubarGetter<S> = fn(&mut S) -> &mut MenubarModel;

/// A horizontal desktop application menu bar (`File`, `Edit`, `View`, `Help`) built on Weft's
/// shadow-free [`weft::menu`].
pub struct Menubar<S> {
    key: Key,
    menus: Vec<MenubarMenu<S>>,
    open: Option<usize>,
    get: Option<MenubarGetter<S>>,
}

impl<S: 'static> Menubar<S> {
    /// Creates a menubar with top-level `menus`.
    pub fn new(key: impl Into<Key>, menus: impl IntoIterator<Item = MenubarMenu<S>>) -> Menubar<S> {
        Menubar {
            key: key.into(),
            menus: menus.into_iter().collect(),
            open: None,
            get: None,
        }
    }

    /// Binds open/hover-switch state to a [`MenubarModel`] stored in state `S`.
    pub fn bind(mut self, model: &MenubarModel, get: MenubarGetter<S>) -> Self {
        self.open = model.open_index();
        self.get = Some(get);
        self
    }

    /// Builds the menubar element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let count = self.menus.len();
        let base = self.key.as_str().to_string();

        let mut bar = row()
            .key(self.key.clone())
            .role(Role::Toolbar)
            .label("Menu bar")
            .h(34.0)
            .shrink(0.0)
            .align(Align::Center)
            .gap(2.0)
            .pad_xy(3.0, 0.0)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium);

        for (i, entry) in self.menus.into_iter().enumerate() {
            let is_open = self.open == Some(i);
            let trig_key = format!("{}:m:{i}", self.key);
            let list_key = format!("{}:list:{i}", self.key);

            let mut trig = row()
                .key(trig_key.clone())
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(entry.label.clone())
                .has_popup(Popup::Menu)
                .expanded(is_open)
                .h(26.0)
                .pad_xy(10.0, 0.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .fill(if is_open {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_open {
                    crate::look::hover_selected(t)
                } else {
                    hover(t)
                })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    text(entry.label)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(if is_open { c.text_strong } else { c.text_body }),
                );

            if let Some(get) = self.get {
                trig = trig
                    .on_press_with(move |s, _| get(s).toggle(i))
                    .on_hover_with(move |s, _, on| {
                        if on {
                            get(s).hover(i);
                        }
                    });
            }

            let get_opt = self.get;
            let key_base = base.clone();
            trig = trig.on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.ctrl || ev.mods.alt || ev.mods.cmd || count == 0 {
                    return false;
                }
                match ev.key.as_str() {
                    "ArrowRight" => {
                        let next = (i + 1) % count;
                        a.focus(format!("{key_base}:m:{next}"));
                        if let Some(get) = get_opt {
                            let m = get(s);
                            if m.open_index().is_some() {
                                m.step(1, count);
                            }
                        }
                        true
                    }
                    "ArrowLeft" => {
                        let prev = (i + count - 1) % count;
                        a.focus(format!("{key_base}:m:{prev}"));
                        if let Some(get) = get_opt {
                            let m = get(s);
                            if m.open_index().is_some() {
                                m.step(-1, count);
                            }
                        }
                        true
                    }
                    "Home" => {
                        a.focus(format!("{key_base}:m:0"));
                        if let Some(get) = get_opt {
                            let m = get(s);
                            if m.open_index().is_some() {
                                m.open(0);
                            }
                        }
                        true
                    }
                    "End" => {
                        let last = count - 1;
                        a.focus(format!("{key_base}:m:{last}"));
                        if let Some(get) = get_opt {
                            let m = get(s);
                            if m.open_index().is_some() {
                                m.open(last);
                            }
                        }
                        true
                    }
                    "ArrowDown" => {
                        if let Some(get) = get_opt {
                            get(s).open(i);
                            true
                        } else {
                            false
                        }
                    }
                    "Escape" => {
                        if let Some(get) = get_opt {
                            let m = get(s);
                            if m.open_index().is_some() {
                                m.close();
                                return true;
                            }
                        }
                        false
                    }
                    _ => false,
                }
            });

            let mut trig = pressable(t, trig, false);
            if is_open {
                let close_fn: Box<dyn Fn(&mut S)> = match self.get {
                    Some(get) => Box::new(move |s| get(s).close()),
                    None => Box::new(|_| {}),
                };
                let mut popup = menu(cx, list_key, trig_key, entry.items, close_fn)
                    .enter(popover_enter(t))
                    .exit(popover_exit(t));
                if let Some(get) = self.get {
                    let menu_base = base.clone();
                    popup = popup.on_key_with(move |s, a, ev: &KeyEvent| {
                        if ev.mods.ctrl || ev.mods.alt || ev.mods.cmd || count == 0 {
                            return false;
                        }
                        match ev.key.as_str() {
                            "ArrowRight" => {
                                let next = (i + 1) % count;
                                a.focus(format!("{menu_base}:m:{next}"));
                                get(s).step(1, count);
                                true
                            }
                            "ArrowLeft" => {
                                let prev = (i + count - 1) % count;
                                a.focus(format!("{menu_base}:m:{prev}"));
                                get(s).step(-1, count);
                                true
                            }
                            _ => false,
                        }
                    });
                }
                trig = trig.child(popup);
            }
            bar = bar.child(trig);
        }

        bar
    }
}

#[cfg(test)]
mod tests {
    use super::MenubarModel;

    #[test]
    fn menubar_hover_only_switches_while_open_and_steps_wrap() {
        let mut m = MenubarModel::new();
        m.hover(1);
        assert_eq!(m.open_index(), None);
        m.toggle(0);
        assert_eq!(m.open_index(), Some(0));
        m.hover(2);
        assert_eq!(m.open_index(), Some(2));
        m.step(1, 3);
        assert_eq!(m.open_index(), Some(0));
        m.close();
        assert_eq!(m.open_index(), None);
    }
}
