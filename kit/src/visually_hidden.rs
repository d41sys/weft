//! [`VisuallyHidden`]: for assistive tools, not for the eye.

use weft::{Cx, El, Key, el, text};

/// Content that assistive tools read and the eye does not see (Once UI's `VisuallyHidden`): it
/// is out of the flow, takes no room and is not drawn. With [`VisuallyHidden::show_on_focus`] it
/// is drawn, at the top left of what it sits in, while the focus is in it: a "skip to content"
/// link a keyboard user tabs to.
pub struct VisuallyHidden<S> {
    key: Key,
    child: El<S>,
    show_on_focus: bool,
}

impl<S: 'static> VisuallyHidden<S> {
    /// Hides `child` from the eye.
    pub fn new(key: impl Into<Key>, child: El<S>) -> Self {
        VisuallyHidden {
            key: key.into(),
            child,
            show_on_focus: false,
        }
    }

    /// Words for assistive tools alone.
    pub fn text(key: impl Into<Key>, words: impl Into<String>) -> Self {
        VisuallyHidden::new(key, text(words.into()))
    }

    /// Drawn while the focus is in it (`false` unless told otherwise).
    pub fn show_on_focus(mut self, on: bool) -> Self {
        self.show_on_focus = on;
        self
    }

    /// Builds it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let shown = self.show_on_focus && cx.focus_within(self.key.as_str());
        let wrap = el().key(self.key).absolute().left(0.0).top(0.0);
        if shown {
            return wrap.child(self.child);
        }
        wrap.size(1.0, 1.0).clip().opacity(0.0).child(self.child)
    }
}
