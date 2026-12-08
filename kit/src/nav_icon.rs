//! [`NavIcon`]: the menu button, whose lines turn into a cross while its menu is open.

use std::rc::Rc;

use weft::{Builtin, Cx, El, Key, Popup};

use crate::button::{ButtonSize, IconButton};
use crate::look::snappy;

/// The menu button of a narrow header: three lines that turn a quarter and become a cross while
/// [`NavIcon::active`] (its menu is open), and back. Tools hear a button named by its label
/// that opens a menu and says whether it is open; it stays still under reduced motion.
pub struct NavIcon<S> {
    key: Key,
    label: String,
    active: bool,
    size: ButtonSize,
    on_press: Option<crate::dropdown::OnOpen<S>>,
}

impl<S: 'static> NavIcon<S> {
    /// A menu button keyed `key`, named `label` ("Menu").
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> NavIcon<S> {
        NavIcon {
            key: key.into(),
            label: label.into(),
            active: false,
            size: ButtonSize::Medium,
            on_press: None,
        }
    }

    /// Whether its menu is open: the lines are a cross.
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// The size of the button.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Called on a press with what the menu should be: `true` to open it.
    pub fn on_press(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let active = self.active;
        let glyph = if active {
            Builtin::Close
        } else {
            Builtin::Menu
        };
        let mut b = IconButton::new(self.key, self.label, glyph).size(self.size);
        if let Some(f) = self.on_press {
            b = b.on_press(move |s, _| f(s, !active));
        }
        let b = b.build(cx).has_popup(Popup::Menu).expanded(active);
        if cx.reduced_motion() {
            b
        } else {
            b.rotate(if active { 90.0 } else { 0.0 })
                .animate(snappy(cx.theme()))
        }
    }
}
