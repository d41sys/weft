//! Where the crate needs a scroller. Until the core has one, a box that is too small for what is
//! in it clips it; each function is the one place to change when it lands.

use weft::El;

/// The content of `e` is wider than it, and must be reachable: it scrolls along x.
///
/// HOOK: the core has no scroll view yet, so the overflow is clipped to the box.
pub(crate) fn scroll_x<S>(e: El<S>) -> El<S> {
    e.clip()
}

/// The content of `e` is taller than it (it has a height of its own): it scrolls along y.
///
/// HOOK: the core has no scroll view yet, so the overflow is clipped to the box.
pub(crate) fn scroll_y<S>(e: El<S>) -> El<S> {
    e.clip()
}
