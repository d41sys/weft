//! Submenus of the menus the runtime draws: which are open, the pause before one opens under the
//! pointer, and the safe triangle that lets the pointer cross to an open submenu over the items in
//! between.
//!
//! A menu is stateless (see `menu`): it writes the submenu of an item as an overlay inside the
//! item, with the key `<item>:sub`, and the runtime draws it while the item is in `open`. The
//! items of a submenu are keyed `<item>:sub:<n>`, so that whether one item is inside another's
//! submenu is a matter of its key. A submenu answers the pointer without taking the focus from the
//! menu it hangs from, and the keys go with the focus: Right (Left when laid out right to left) on
//! an item with a submenu opens it and moves the focus in, Left and Escape in a submenu close it
//! and give the focus back to its item.
//!
//! What is open follows the focus and the pointer: the focus on another item of the menu closes
//! the submenu of the item it left, and so does the pointer, unless it is on its way to the
//! submenu (inside the triangle from where it was to the near edge of the submenu), when the item
//! it is over has to wait for `Motion::submenu_delay`.

use weft_base::{Point, Rect};

use super::RuntimeCore;
use crate::el::Key;

/// What the runtime keeps of the submenus.
#[derive(Default)]
pub(super) struct Subs {
    /// The items whose submenu is open, the outermost first.
    pub(super) open: Vec<Key>,
    /// The item the pointer rests on, whose submenu opens when it has rested long enough, and
    /// the clock when it came on it.
    pending: Option<(Key, f64)>,
    /// An item the pointer came on while it was on its way to an open submenu: it takes the
    /// place of the open one when the pointer has stayed on it this long.
    deferred: Option<(Key, bool, f64)>,
    /// Where the pointer was before its last move.
    pub(super) prev: Option<Point>,
}

/// Whether the item `key` is the item `of`, or is inside its submenu, at any depth.
fn under(key: &str, of: &str) -> bool {
    key == of
        || key
            .strip_prefix(of)
            .is_some_and(|rest| rest.starts_with(":sub:"))
}

/// Whether `p` is in the triangle `a`, `b`, `c`.
fn in_triangle(p: Point, a: Point, b: Point, c: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| (p.x - r.x) * (q.y - r.y) - (q.x - r.x) * (p.y - r.y);
    let (d1, d2, d3) = (side(p, a, b), side(p, b, c), side(p, c, a));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

impl RuntimeCore {
    /// Whether the submenu of the menu item with this key is open.
    pub fn submenu_open(&self, item: &str) -> bool {
        self.subs.open.iter().any(|k| k.as_str() == item)
    }

    /// Whether the submenu of the item `of` is open, as the view asks when it makes the menu.
    pub(super) fn is_sub_open(&self, item: &Key) -> bool {
        self.subs.open.contains(item)
    }

    /// The pointer is on the menu item `key`, which has a submenu or not.
    pub(super) fn menu_hover(&mut self, key: Key, has_sub: bool) {
        // On its way to the submenu that is open, the pointer is over the items between: they
        // wait their turn.
        let stale = self
            .subs
            .open
            .iter()
            .find(|e| !under(key.as_str(), e.as_str()));
        if let Some(e) = stale.cloned()
            && self.heading_to(&e)
        {
            if self.subs.deferred.as_ref().is_none_or(|d| d.0 != key) {
                self.subs.deferred = Some((key, has_sub, self.clock));
            }
            return;
        }
        self.menu_enter(key, has_sub);
    }

    /// The item takes the focus, the submenus of other items close, and its own opens after the
    /// pause.
    fn menu_enter(&mut self, key: Key, has_sub: bool) {
        self.subs.deferred = None;
        let before = self.subs.open.len();
        self.subs.open.retain(|e| under(key.as_str(), e.as_str()));
        if self.subs.open.len() != before {
            self.view_asked();
        }
        self.try_focus(key.as_str());
        self.subs.pending =
            (has_sub && !self.subs.open.contains(&key)).then_some((key, self.clock));
    }

    /// Whether the pointer, which was at `prev` a move ago and is at `pointer` now, is going for
    /// the submenu of `item`: it is inside the triangle that has `prev` and the near edge of the
    /// submenu as its corners.
    fn heading_to(&self, item: &Key) -> bool {
        let (Some(from), Some(now)) = (self.subs.prev, self.pointer) else {
            return false;
        };
        let Some(i) = self.find_key(&format!("{}:sub", item.as_str())) else {
            return false;
        };
        let r: Rect = self.on_screen(i);
        if r.contains(from) {
            return false;
        }
        let x = if from.x <= r.x { r.x } else { r.right() };
        in_triangle(now, from, Point::new(x, r.y), Point::new(x, r.bottom()))
    }

    /// Opens the submenu of `item`, and closes the ones that are not around it.
    fn open_sub(&mut self, item: &Key) {
        if self.find_key(item.as_str()).is_none() {
            return;
        }
        let before = self.subs.open.clone();
        self.subs
            .open
            .retain(|e| under(item.as_str(), e.as_str()) && e != item);
        self.subs.open.push(item.clone());
        if self.subs.open != before {
            self.view_asked();
        }
    }

    /// A key or a press asked for the submenu of `item`: it opens; from the keyboard the focus
    /// goes in, to `first`.
    pub(super) fn menu_open(&mut self, item: Key, first: Option<Key>) {
        self.subs.pending = None;
        self.subs.deferred = None;
        self.open_sub(&item);
        if self.keyboard
            && let Some(first) = first
        {
            self.pending_focus = Some(first);
        }
    }

    /// The submenu of `item` and the ones in it close; with `back` the focus goes to `item`.
    pub(super) fn menu_close(&mut self, item: Key, back: bool) {
        let before = self.subs.open.len();
        self.subs.open.retain(|e| !under(e.as_str(), item.as_str()));
        if self.subs.open.len() != before {
            self.view_asked();
        }
        if back {
            self.pending_focus = Some(item);
        }
    }

    /// The focus moved: the submenus that it is not in, and not on the item of, close, and any
    /// pending hover timer for an item it is not under is cancelled.
    pub(super) fn subs_focus_moved(&mut self) {
        if self.subs.open.is_empty() && self.subs.pending.is_none() && self.subs.deferred.is_none()
        {
            return;
        }
        let now = self
            .focus
            .and_then(|id| self.index_of(id))
            .and_then(|i| self.nodes[i].props.key.clone());
        let at = now.as_ref().map_or("", |k| k.as_str());
        if self
            .subs
            .pending
            .as_ref()
            .is_some_and(|(k, _)| !under(at, k.as_str()))
        {
            self.subs.pending = None;
        }
        if self
            .subs
            .deferred
            .as_ref()
            .is_some_and(|(k, ..)| !under(at, k.as_str()))
        {
            self.subs.deferred = None;
        }
        let before = self.subs.open.len();
        self.subs.open.retain(|e| under(at, e.as_str()));
        if self.subs.open.len() != before {
            self.view_asked();
        }
    }

    /// What was open is gone with its menu.
    pub(super) fn prune_subs(&mut self) {
        if self.subs.open.is_empty() && self.subs.pending.is_none() && self.subs.deferred.is_none()
        {
            return;
        }
        let keep: Vec<bool> = self
            .subs
            .open
            .iter()
            .map(|k| self.find_key(k.as_str()).is_some())
            .collect();
        let mut keep = keep.into_iter();
        self.subs.open.retain(|_| keep.next().unwrap_or(false));
        if self
            .subs
            .pending
            .as_ref()
            .is_some_and(|(k, _)| self.find_key(k.as_str()).is_none())
        {
            self.subs.pending = None;
        }
        if self
            .subs
            .deferred
            .as_ref()
            .is_some_and(|(k, ..)| self.find_key(k.as_str()).is_none())
        {
            self.subs.deferred = None;
        }
    }

    /// The pause is over: the submenu the pointer rests on opens, and the item that waited its
    /// turn takes it.
    pub(super) fn subs_tick(&mut self) {
        let delay = f64::from(self.theme.motion.submenu_delay);
        let clock = self.clock;
        if let Some((k, since)) = self.subs.pending.clone()
            && clock - since >= delay
        {
            self.subs.pending = None;
            if self
                .find_key(k.as_str())
                .is_some_and(|i| self.nodes[i].hovered)
            {
                self.open_sub(&k);
            }
        }
        if let Some((k, has_sub, since)) = self.subs.deferred.clone()
            && clock - since >= delay
        {
            self.subs.deferred = None;
            if self
                .find_key(k.as_str())
                .is_some_and(|i| self.nodes[i].hovered)
            {
                self.menu_enter(k, has_sub);
            }
        }
    }

    /// Seconds until a submenu opens or an item takes its turn, when the pointer is waiting.
    pub(crate) fn submenu_delay(&self) -> Option<f32> {
        let delay = f64::from(self.theme.motion.submenu_delay);
        let left = |since: f64| (delay - (self.clock - since)).max(0.0) as f32;
        let a = self.subs.pending.as_ref().map(|(_, s)| left(*s));
        let b = self.subs.deferred.as_ref().map(|(.., s)| left(*s));
        match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_under_its_own_submenu_at_any_depth_and_not_under_a_sibling() {
        assert!(under("m:1", "m:1"));
        assert!(under("m:1:sub:0", "m:1"));
        assert!(under("m:1:sub:0:sub:2", "m:1:sub:0"));
        assert!(under("m:1:sub:0:sub:2", "m:1"));
        assert!(!under("m:10", "m:1"));
        assert!(!under("m:2:sub:0", "m:1"));
        assert!(!under("m:1", "m:1:sub:0"));
    }

    #[test]
    fn the_triangle_holds_the_points_between_the_pointer_and_the_edge() {
        let (a, b, c) = (
            Point::new(0.0, 50.0),
            Point::new(100.0, 0.0),
            Point::new(100.0, 100.0),
        );
        assert!(in_triangle(Point::new(50.0, 50.0), a, b, c));
        assert!(in_triangle(Point::new(90.0, 10.0), a, b, c));
        assert!(!in_triangle(Point::new(50.0, 90.0), a, b, c));
        assert!(!in_triangle(Point::new(50.0, 5.0), a, b, c));
    }
}
