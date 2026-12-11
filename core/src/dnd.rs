//! Picking an element up and dropping it on another inside the window, and the helper that
//! makes a list of elements reorderable by it.
//!
//! An element with [`draggable`](El::draggable) is picked up when the button goes down on it and
//! the pointer moves a few px. While it is held it is drawn over everything else, where the
//! pointer takes it, and what is under the pointer is found as if it were not there. The
//! deepest element under the pointer with [`on_item_drop`](El::on_item_drop) is the target;
//! letting go there runs its handler, letting go anywhere else, or pressing Escape, puts the
//! element back and runs nothing. A view that wants to show where the element would land (an
//! insertion line, a gap) asks [`Cx::drag`], and runs again when the answer changes.
//!
//! [`Reorder`] is that, for a list: each item is draggable and a target, shows an insertion
//! line while another is over it, and moves with Alt and the arrow keys, which is the
//! alternative for a person who does not use a pointer.

use std::rc::Rc;

use crate::act::Act;
use crate::cx::Cx;
use crate::el::{El, Key, KeyEvent, Role, el};
use weft_base::Size;

/// What was dropped on an element, and where: the pointer's place in the target's box.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemDrop {
    /// What the dropped element carries (`draggable`).
    pub payload: String,
    /// The pointer x coordinate from the target's top left, in px.
    pub x: f32,
    /// The pointer y coordinate from the target's top left, in px.
    pub y: f32,
    /// The width of the target, in px.
    pub w: f32,
    /// The height of the target, in px.
    pub h: f32,
    /// The target is laid out right to left.
    pub rtl: bool,
}

impl ItemDrop {
    /// The pointer is in the half of the target that is after the middle in the direction of
    /// reading: the right half, or the left in a target laid out right to left.
    pub fn after_x(&self) -> bool {
        (self.x > self.w / 2.0) != self.rtl
    }

    /// The pointer is in the lower half of the target.
    pub fn after_y(&self) -> bool {
        self.y > self.h / 2.0
    }

    /// Which third of the target's height the pointer is in: 0 the upper, 1 the middle, 2 the
    /// lower. A tree drops between two rows in the outer thirds and into a row in the middle one.
    pub fn y_third(&self) -> u8 {
        third(self.y, self.h)
    }
}

pub(crate) fn third(y: f32, h: f32) -> u8 {
    if y < h / 3.0 {
        0
    } else if y > h * 2.0 / 3.0 {
        2
    } else {
        1
    }
}

/// The element a held element is over, and which half of it the pointer is in.
#[derive(Clone, Debug, PartialEq)]
pub struct DragOver {
    /// The target's key; `None` when it has none.
    pub key: Option<Key>,
    /// In the half after the middle in the direction of reading (the left in a right-to-left
    /// target).
    pub after_x: bool,
    /// In the lower half of the target.
    pub after_y: bool,
    /// The third of the target's height the pointer is in, 0 the upper (`ItemDrop::y_third`).
    pub y_third: u8,
}

/// A drag in progress, as a view sees it (`Cx::drag`).
#[derive(Clone, Debug, PartialEq)]
pub struct DragView {
    /// What the held element carries.
    pub payload: String,
    /// The held element's key; `None` when it has none.
    pub source: Option<Key>,
    /// The drop target under the pointer, when there is one.
    pub over: Option<DragOver>,
    /// The held element's size as it was laid out, px: a gap opened where it would land can
    /// be as tall.
    pub size: Size,
}

impl<S> El<S> {
    /// The element can be picked up: a press on it (or on something in it that is not
    /// draggable) that moves the pointer more than a few px takes hold of it, and it follows the
    /// pointer until the button goes up. `payload` says what it carries, and reaches the target
    /// in [`ItemDrop`]. A press that never moves is a press, and one that was a drag does not
    /// press on release.
    #[track_caller]
    pub fn draggable(mut self, payload: impl Into<String>) -> Self {
        self.p().draggable = Some(payload.into());
        self
    }
}

impl<S: 'static> El<S> {
    /// The element is a place something draggable can be dropped. Runs when it is let go over
    /// the element (not over something in it that is a target of its own).
    #[track_caller]
    pub fn on_item_drop(self, handler: impl Fn(&mut S, &ItemDrop) + 'static) -> Self {
        self.on_item_drop_with(move |s, _, drop| handler(s, drop))
    }

    /// `on_item_drop`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_item_drop_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, &ItemDrop) + 'static,
    ) -> Self {
        self.p().on_item_drop = Some(Rc::new(move |s, a, drop| {
            handler(crate::el::downcast_mut::<S>(s), a, drop)
        }));
        self
    }
}

/// Moves the item at `from` to be at `to` in the list as it is afterwards (what `remove` and
/// `insert` do): `to` past the end is the end. False, and the list as it was, when `from` is
/// not in it or the item would stay where it is.
///
/// ```
/// let mut items = vec!['a', 'b', 'c', 'd'];
/// assert!(weft_core::move_item(&mut items, 0, 2));
/// assert_eq!(items, ['b', 'c', 'a', 'd']);
/// assert!(!weft_core::move_item(&mut items, 1, 1));
/// ```
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= items.len() {
        return false;
    }
    let to = to.min(items.len() - 1);
    if to == from {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

const PREFIX: &str = "reorder:";

type MoveFn<S> = Rc<dyn Fn(&mut S, usize, usize)>;

/// What makes the items of one list reorderable: a person drags one over another, and the
/// insertion line shows where it would go; Alt with the arrows (Home and End for the ends)
/// moves the focused one by a place. Either way `on_move` is told the position the item was at
/// and the position it is to be at afterwards, so `move_item(&mut list, from, to)` is all it
/// has to do.
///
/// ```
/// use weft_core::{Cx, El, Reorder, col, text};
///
/// struct App {
///     names: Vec<String>,
/// }
///
/// fn view(s: &App, cx: &Cx) -> El<App> {
///     let order = Reorder::new("names", s.names.len(), |s: &mut App, from, to| {
///         weft_core::move_item(&mut s.names, from, to);
///     });
///     col().children(s.names.iter().enumerate().map(|(i, name)| {
///         order.item(cx, i, name.as_str(), text(name.as_str()).pad(6.0))
///     }))
/// }
/// ```
pub struct Reorder<S> {
    list: String,
    count: usize,
    horizontal: bool,
    on_move: MoveFn<S>,
}

impl<S: 'static> Reorder<S> {
    /// The list named `list` (so that two lists on one screen do not take each other's items) of
    /// `count` items.
    pub fn new(
        list: impl Into<String>,
        count: usize,
        on_move: impl Fn(&mut S, usize, usize) + 'static,
    ) -> Reorder<S> {
        Reorder {
            list: list.into(),
            count,
            horizontal: false,
            on_move: Rc::new(on_move),
        }
    }

    /// The items sit side by side: the insertion line is vertical, the pointer's side of an item
    /// is its left or right half, and Alt with Left and Right moves one.
    pub fn horizontal(mut self) -> Reorder<S> {
        self.horizontal = true;
        self
    }

    /// Makes `item` the one at `index` of the list, with the key `key`, which is what stays
    /// with it when the list is moved. It takes the focus (so that Alt and the arrows can find
    /// it), carries its place, is a target for the others, is lifted with a shadow while it is
    /// held, and shows an insertion line on the side the held item would go in. Sets
    /// `Role::ListItem` when the item has no role, and replaces its `on_key`, `on_item_drop` and
    /// what it can be picked up with.
    pub fn item(&self, cx: &Cx, index: usize, key: impl Into<Key>, item: El<S>) -> El<S> {
        let key: Key = key.into();
        let t = cx.theme();
        let mine = format!("{PREFIX}{}:", self.list);
        let held = cx.drag().filter(|d| d.payload.starts_with(&mine));
        let from = held.as_ref().and_then(|d| parse(&d.payload, &mine));
        let mut item = item
            .key(key.clone())
            .focusable()
            .draggable(format!("{mine}{index}"));
        if item.raw.props.role.is_none() {
            item = item.role(Role::ListItem);
        }
        if held
            .as_ref()
            .is_some_and(|d| d.source.as_ref() == Some(&key))
        {
            item = item.shadow(t.shadows.mid).opacity(0.92);
        }
        if let (Some(d), Some(from)) = (&held, from)
            && let Some(over) = d.over.as_ref().filter(|o| o.key.as_ref() == Some(&key))
        {
            let after = if self.horizontal {
                over.after_x
            } else {
                over.after_y
            };
            let slot = index + usize::from(after);
            // Dropping an item where it is, or just after itself, moves nothing.
            if slot != from && slot != from + 1 {
                let line = el()
                    .key(format!("{key}:line"))
                    .absolute()
                    .fill(t.colors.accent)
                    .radius(1.0);
                let line = match (self.horizontal, after) {
                    (false, false) => line.left(0.0).right(0.0).top(-1.0).h(2.0),
                    (false, true) => line.left(0.0).right(0.0).bottom(-1.0).h(2.0),
                    (true, false) => line.top(0.0).bottom(0.0).start(-1.0).w(2.0),
                    (true, true) => line.top(0.0).bottom(0.0).end(-1.0).w(2.0),
                };
                item = item.child(line);
            }
        }
        let (horizontal, count) = (self.horizontal, self.count);
        let on_move = Rc::clone(&self.on_move);
        let drop_move = Rc::clone(&on_move);
        let scope = mine.clone();
        item = item.on_item_drop(move |s, drop| {
            let Some(from) = parse(&drop.payload, &scope) else {
                return;
            };
            let after = if horizontal {
                drop.after_x()
            } else {
                drop.after_y()
            };
            let slot = index + usize::from(after);
            let to = if from < slot { slot - 1 } else { slot };
            if to != from {
                drop_move(s, from, to);
            }
        });
        let name = key.clone();
        item.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
            let m = ev.mods;
            if !m.alt || m.ctrl || m.cmd || m.shift {
                return false;
            }
            let (back, forward) = if horizontal && a.rtl() {
                ("ArrowRight", "ArrowLeft")
            } else if horizontal {
                ("ArrowLeft", "ArrowRight")
            } else {
                ("ArrowUp", "ArrowDown")
            };
            let last = count.saturating_sub(1);
            let to = match ev.key.as_str() {
                k if k == back => index.saturating_sub(1),
                k if k == forward => (index + 1).min(last),
                "Home" => 0,
                "End" => last,
                _ => return false,
            };
            if to != index {
                on_move(s, index, to);
                a.scroll_into_view(name.clone());
            }
            true
        })
    }
}

/// The position a payload of this list carries.
fn parse(payload: &str, scope: &str) -> Option<usize> {
    payload.strip_prefix(scope)?.parse().ok()
}
