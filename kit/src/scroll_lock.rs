//! [`ScrollLock`]: freezes a page behind an overlay without moving it.

use weft::El;

/// Freezes the scrolling of the view around it while `locked` (Once UI's `ScrollLock`): the
/// wheel and the trackpad over the page stop moving it, and the page stays where it was.
///
/// Wrap the content of the scroll view, not the view: the lock takes the wheel that nothing
/// inside it scrolls. A region inside it that scrolls (the body of a sheet, a list in a
/// popover) keeps scrolling, and when it reaches its end the wheel stops there instead of
/// going on to the page.
///
/// Limits, from what weft offers: the keys still scroll a page that has the focus (an overlay
/// that takes the focus, as a dialog does, keeps them away from it), and the app can still
/// move it (`Act::scroll_into_view`). An overlay drawn in its own layer is not inside the
/// page, so the page is not under the pointer there and needs no lock.
pub struct ScrollLock<S> {
    content: El<S>,
    locked: bool,
}

impl<S: 'static> ScrollLock<S> {
    /// A lock around `content`, open.
    pub fn new(content: El<S>) -> ScrollLock<S> {
        ScrollLock {
            content,
            locked: false,
        }
    }

    /// Locks the page (while an overlay is open).
    pub fn locked(mut self, on: bool) -> Self {
        self.locked = on;
        self
    }

    /// Builds the content, locked or not.
    pub fn build(self) -> El<S> {
        if self.locked {
            self.content.on_wheel(|_, _| {})
        } else {
            self.content
        }
    }
}
