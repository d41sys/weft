//! [`FocusTrap`]: Tab stays inside a part of the window.

use std::rc::Rc;

use weft::{Act, El, Key, KeyEvent};

use crate::look::Action;

/// Keeps Tab and Shift+Tab inside `child` while the focus is in it and the trap is active
/// (Once UI's `FocusTrap`), on the core's focus scope (`El::focus_scope`). The focus is not
/// moved in by the trap: the handler that turns it on focuses the first element (`Act::focus`).
/// Escape inside it runs [`FocusTrap::on_escape`]. Overlays (dialogs, sheets, popovers) already
/// hold their focus; this is for a part of the window that is not one, an inline editor, say.
pub struct FocusTrap<S> {
    key: Key,
    child: El<S>,
    active: bool,
    on_escape: Option<Action<S>>,
}

impl<S: 'static> FocusTrap<S> {
    /// A trap round `child`, active.
    pub fn new(key: impl Into<Key>, child: El<S>) -> Self {
        FocusTrap {
            key: key.into(),
            child,
            active: true,
            on_escape: None,
        }
    }

    /// Whether Tab is held (`true` unless told otherwise).
    pub fn active(mut self, on: bool) -> Self {
        self.active = on;
        self
    }

    /// Runs when Escape is pressed with the focus inside, while the trap is active: the app
    /// lets the focus go (turns the trap off and focuses what opened it).
    pub fn on_escape(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_escape = Some(Rc::new(f));
        self
    }

    /// Builds the trap: `child`, keyed, with the scope on it.
    pub fn build(self) -> El<S> {
        let mut el = self.child.key(self.key).focus_scope(self.active);
        if self.active
            && let Some(f) = self.on_escape
        {
            el = el.on_key_with(move |s, a, ev: &KeyEvent| {
                let m = ev.mods;
                if ev.key == "Escape" && !(m.ctrl || m.alt || m.cmd || m.shift) {
                    f(s, a);
                    return true;
                }
                false
            });
        }
        el
    }
}
