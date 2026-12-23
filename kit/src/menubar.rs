//! Desktop application [`Menubar`] (`File`, `Edit`, `View`, `Help`) with hover-switching when a
//! top-level menu is open and keyboard Left/Right menu traversal.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Key, KeyEvent, Popup, Role, row};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::context_menu::{MenuOption, dropdown_menu};
use crate::look::{Action, Inset, selected_fill};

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
    pub items: Vec<MenuOption<S>>,
}

impl<S> MenubarMenu<S> {
    /// Creates a top-level menubar entry.
    pub fn new(label: impl Into<String>, items: Vec<MenuOption<S>>) -> MenubarMenu<S> {
        MenubarMenu {
            label: label.into(),
            items,
        }
    }
}

type MenubarGetter<S> = fn(&mut S) -> &mut MenubarModel;

/// A horizontal desktop application menu bar (`File`, `Edit`, `View`, `Help`) whose menus are
/// lists of [`MenuOption`]s.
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
        let count = self.menus.len();
        let base = self.key.as_str().to_string();

        // The menus sit the kit's one inset in from the bar on every side and as far apart, the
        // bar's corners their radius plus the inset.
        let nest = Inset::of(t);
        let bar = card_frame(
            t,
            CardStyle::Panel,
            row()
                .key(self.key.clone())
                .role(Role::Toolbar)
                .label("Menu bar")
                .hover_group()
                .h(nest.frame(ButtonSize::Compact.height()))
                .shrink(0.0)
                .align(Align::Center)
                .gap(nest.pad(1.0))
                .pad_xy(nest.pad(1.0), 0.0),
        );
        let mut bar = bar.radius(nest.outer());

        for (i, entry) in self.menus.into_iter().enumerate() {
            let is_open = self.open == Some(i);
            let trig_key = format!("{}:m:{i}", self.key);
            let list_key = format!("{}:list:{i}", self.key);

            let mut button = Button::new(trig_key.clone(), entry.label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact);
            if let Some(get) = self.get {
                button = button.on_press(move |s, _| get(s).toggle(i));
            }
            let mut trig = button
                .build(cx)
                .radius(nest.radius)
                .has_popup(Popup::Menu)
                .expanded(is_open);
            if is_open {
                trig = trig
                    .fill(selected_fill(t))
                    .yield_fill(weft::Color::TRANSPARENT);
            }
            if let Some(get) = self.get {
                trig = trig.on_hover_with(move |s, _, on| {
                    if on {
                        get(s).hover(i);
                    }
                });
            }

            trig = trig.on_key_with(bar_keys(self.get, base.clone(), i, count, false));

            if is_open {
                let close_fn: Action<S> = match self.get {
                    Some(get) => Rc::new(move |s, _| get(s).close()),
                    None => Rc::new(|_, _| {}),
                };
                // The pointer going over another button of the bar opens that one's menu.
                let popup = dropdown_menu(cx, &list_key, &trig_key, entry.items, close_fn)
                    .hover_through(self.key.clone())
                    .on_key_with(bar_keys(self.get, base.clone(), i, count, true));
                trig = trig.child(popup);
            }
            bar = bar.child(trig);
        }

        bar
    }
}

/// The keys of the menu at `i` of the bar's `count`: the arrows go to the menus beside it, the
/// way the bar reads, and open them when one is open. The button has more of them than its open
/// menu (`in_menu`), whose rows walk with Home, End and Down and which closes on Escape itself.
fn bar_keys<S: 'static>(
    get: Option<MenubarGetter<S>>,
    base: String,
    i: usize,
    count: usize,
    in_menu: bool,
) -> impl Fn(&mut S, &mut Act, &KeyEvent) -> bool {
    move |s, a, ev| {
        if ev.mods.ctrl || ev.mods.alt || ev.mods.cmd {
            return false;
        }
        let mut model = get.map(|get| get(s));
        let open = model.as_ref().is_some_and(|m| m.open_index().is_some());
        let (next, back) = ((i + 1) % count, (i + count - 1) % count);
        let to = match ev.key.as_str() {
            "ArrowRight" if a.rtl() => back,
            "ArrowLeft" if a.rtl() => next,
            "ArrowRight" => next,
            "ArrowLeft" => back,
            "Home" if !in_menu => 0,
            "End" if !in_menu => count - 1,
            "ArrowDown" if !in_menu => return model.map(|m| m.open(i)).is_some(),
            "Escape" if !in_menu && open => return model.map(MenubarModel::close).is_some(),
            _ => return false,
        };
        a.focus(format!("{base}:m:{to}"));
        if let Some(m) = &mut model
            && open
        {
            m.open(to);
        }
        true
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
