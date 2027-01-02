//! Picking elements up and dropping them on others inside the window (`draggable`,
//! `on_item_drop`), and the handle that drags an area taller or shorter (`resizable`).

use weft_base::{Point, Rect, Size};

use super::{Press, RuntimeCore};
use crate::cx::READ_DRAG;
use crate::dnd::{DragOver, DragView, ItemDrop};
use crate::field::Part;
use crate::keep::NodeId;

/// How far the pointer goes from where the button went down before a press on something
/// draggable becomes a drag, in px.
pub(super) const SLOP: f32 = 4.0;

/// A press on a draggable element, which a move of the pointer turns into a drag.
pub(super) struct Pick {
    pub id: NodeId,
    pub start: Point,
    pub payload: String,
}

/// An element held by the pointer.
pub(super) struct Carry {
    pub id: NodeId,
    pub payload: String,
    pub start: Point,
    pub at: Point,
}

/// The handle of a resizable area, held.
#[derive(Clone, Copy)]
pub(super) struct Grip {
    pub field: NodeId,
    pub start_y: f32,
    pub start_h: f32,
}

impl RuntimeCore {
    /// What a view that asks `Cx::drag` is told now.
    pub(super) fn drag_view(&self) -> Option<DragView> {
        let c = self.carry.as_ref()?;
        let source = self
            .index_of(c.id)
            .and_then(|i| self.nodes[i].props.key.clone());
        let over = self.drop_target(c.at).map(|(i, x, y, w, h)| DragOver {
            key: self.nodes[i].props.key.clone(),
            after_x: (x > w / 2.0) != self.nodes[i].rtl,
            after_y: y > h / 2.0,
            y_third: crate::dnd::third(y, h),
        });
        let size = self.index_of(c.id).map_or(Size::new(0.0, 0.0), |i| {
            let r = self.nodes[i].rect;
            Size::new(r.w, r.h)
        });
        Some(DragView {
            payload: c.payload.clone(),
            source,
            over,
            size,
        })
    }

    /// What is being dragged, and what it is over: for tests and scripts.
    pub fn dragging(&mut self) -> Option<DragView> {
        self.ensure_layout();
        self.drag_view()
    }

    /// The drop target under `p`, and where `p` is in it: `(node, x, y, w, h)`. The held element
    /// is not there for the pointer.
    fn drop_target(&self, p: Point) -> Option<(usize, f32, f32, f32, f32)> {
        let path = self.path_at(p);
        let i = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].props.on_item_drop.is_some() && !self.is_disabled(i))?;
        let r: Rect = self.on_screen(i);
        Some((i, p.x - r.x, p.y - r.y, r.w, r.h))
    }

    /// Tells the view that the drag changed, when it asked about it.
    fn drag_changed(&mut self) {
        let now = self.drag_view();
        if now != self.drag_seen {
            self.drag_seen = now;
            if self.view_reads & READ_DRAG != 0 {
                self.state_changed();
            }
        }
        self.list = None;
        self.a11y.stale = true;
    }

    /// The pointer moved to `p`: a press on a draggable element that has gone far enough picks
    /// it up, and a held element follows.
    pub(super) fn dnd_move(&mut self, p: Point) {
        if self.carry.is_none() {
            let Some(pick) = self.press.as_ref().and_then(|pr| pr.pick.as_ref()) else {
                return;
            };
            if (p.x - pick.start.x).hypot(p.y - pick.start.y) < SLOP {
                return;
            }
            let Some(press) = self.press.as_mut() else {
                return;
            };
            let pick = press.pick.take().expect("a pick");
            // The press is a drag now: it presses nothing, drags nothing else, selects nothing.
            let target = press.target.take();
            press.drag = None;
            press.field = None;
            press.select = None;
            if let Some(i) = target.and_then(|id| self.index_of(id)) {
                self.set_pressed(i, false);
            }
            if self.index_of(pick.id).is_none() {
                return;
            }
            self.carry = Some(Carry {
                id: pick.id,
                payload: pick.payload,
                start: pick.start,
                at: p,
            });
        }
        let Some(c) = self.carry.as_mut() else { return };
        c.at = p;
        let (id, dx, dy) = (c.id, p.x - c.start.x, p.y - c.start.y);
        if let Some(i) = self.index_of(id) {
            self.nodes[i].lift = Some((dx, dy));
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
        self.drag_changed();
    }

    /// The button went up at `p` with an element held: it is dropped on the target under the
    /// pointer, whose handler runs. True when one did.
    pub(super) fn dnd_release(&mut self, p: Point) -> bool {
        let Some(c) = self.carry.take() else {
            return false;
        };
        self.press = None;
        let target = self.drop_target(p);
        if let Some(i) = self.index_of(c.id) {
            self.nodes[i].lift = None;
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
        self.drag_changed();
        let Some((i, x, y, w, h)) = target else {
            return false;
        };
        let Some(handler) = self.nodes[i].props.on_item_drop.clone() else {
            return false;
        };
        let drop = ItemDrop {
            payload: c.payload,
            x,
            y,
            w,
            h,
            rtl: self.nodes[i].rtl,
        };
        self.act(|s, a| handler(s, a, &drop));
        true
    }

    /// Puts the held element back, with nothing run. True when one was held.
    pub(super) fn dnd_cancel(&mut self) -> bool {
        let Some(c) = self.carry.take() else {
            return false;
        };
        self.press = None;
        if let Some(i) = self.index_of(c.id) {
            self.nodes[i].lift = None;
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
        self.drag_changed();
        true
    }

    /// An element is held.
    pub(super) fn carrying(&self) -> bool {
        self.carry.is_some()
    }

    /// Lets go of a held element that the view no longer has.
    pub(super) fn dnd_prune(&mut self) {
        let Some(at) = self.carry.as_ref().map(|c| self.index_of(c.id)) else {
            return;
        };
        if at.is_none_or(|i| self.is_leaving(i)) {
            if let Some(i) = at {
                self.nodes[i].lift = None;
                crate::keep::invalidate_paint(&mut self.nodes, i);
            }
            self.carry = None;
            self.press = None;
            self.drag_changed();
        }
    }

    // ---- The handle of a resizable area ----

    /// A press at `p` on the handle of an area. True when it was: the press is the handle's.
    pub(super) fn grip_press(&mut self, path: &[usize], p: Point) -> bool {
        let Some(&g) = path
            .iter()
            .rev()
            .find(|&&i| self.nodes[i].props.part == Part::Grip)
        else {
            return false;
        };
        let Some(f) = self.nodes[g].parent else {
            return false;
        };
        let Some(state) = self.nodes[f].field.as_deref() else {
            return false;
        };
        let _ = state;
        self.press = Some(Press {
            grip: Some(Grip {
                field: self.nodes[f].id,
                start_y: p.y,
                start_h: self.nodes[f].rect.h,
            }),
            ..Press::default()
        });
        true
    }

    /// The pointer moved with the handle held: the area is as tall as the pointer has taken
    /// it, between its limits. Runs `on_resize` when that is not the height it had.
    pub(super) fn grip_drag(&mut self, p: Point) {
        let Some(g) = self.press.as_ref().and_then(|pr| pr.grip) else {
            return;
        };
        let Some(i) = self.index_of(g.field) else {
            return;
        };
        let Some((min, max)) = self.nodes[i].props.field.as_deref().and_then(|f| f.resize) else {
            return;
        };
        if !(min.is_finite()
            && max.is_finite()
            && min <= max
            && g.start_h.is_finite()
            && g.start_y.is_finite()
            && p.y.is_finite())
        {
            return;
        }
        let raw_h = g.start_h + (p.y - g.start_y);
        if !raw_h.is_finite() {
            return;
        }
        let h = raw_h.clamp(min, max);
        let Some(state) = self.nodes[i].field.as_deref_mut() else {
            return;
        };
        if state.height.is_some_and(|old| (old - h).abs() < 0.01) {
            return;
        }
        state.height = Some(h);
        self.layout_stale = true;
        self.probe_stale = true;
        self.list = None;
        if let Some(handler) = self.nodes[i]
            .props
            .field
            .as_deref()
            .and_then(|f| f.on_resize.clone())
        {
            self.act(|s, a| handler(s, a, h));
        }
    }
}

/// The button went down on a `picture_view`; the picture follows the pointer from `last`.
pub(super) struct Pan {
    pub id: NodeId,
    pub last: Point,
}

/// A press on an element that can be dragged out of the window (`draggable_file`).
pub(super) struct OutPick {
    pub id: NodeId,
    pub start: Point,
}

impl RuntimeCore {
    /// The button went down on `path`: the innermost element on it that can be dragged out.
    pub(super) fn out_press(&self, path: &[usize], at: Point) -> Option<OutPick> {
        path.iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].props.drag_out.is_some())
            .map(|i| OutPick {
                id: self.nodes[i].id,
                start: at,
            })
    }

    /// The pointer moved to `p`: a press on an element that goes out of the window, moved far
    /// enough, takes it out. The press ends (the system's drag has the pointer from here).
    pub(super) fn out_move(&mut self, p: Point) {
        let Some(pick) = self.press.as_ref().and_then(|pr| pr.out.as_ref()) else {
            return;
        };
        if (p.x - pick.start.x).hypot(p.y - pick.start.y) < SLOP {
            return;
        }
        let id = pick.id;
        let Some(i) = self.index_of(id) else {
            return;
        };
        let Some(items) = self.out_items(i) else {
            // What it carries cannot be read: it is not a drag, and the press goes on as one.
            if let Some(pr) = self.press.as_mut() {
                pr.out = None;
            }
            return;
        };
        if let Some(press) = self.press.take()
            && let Some(t) = press.target.and_then(|id| self.index_of(id))
        {
            self.set_pressed(t, false);
        }
        self.drag_out = Some(weft_platform::DragOut { items, at: p });
    }

    /// What dragging element `i` out of the window takes along. `None` when a picture cannot be
    /// read or decoded.
    fn out_items(&self, i: usize) -> Option<Vec<weft_platform::DragItem>> {
        use crate::drops::OutSpec;
        use weft_platform::DragItem;
        Some(vec![match self.nodes[i].props.drag_out.as_deref()? {
            OutSpec::File(p) => DragItem::File(p.clone()),
            OutSpec::Image(picture) => DragItem::Image {
                png: picture.png().ok()?,
                name: picture.file_name(),
            },
        }])
    }

    /// The drag out of the window the person began, once: what a window starts the system's drag
    /// with. Also for a test or a script, which see what would have gone.
    pub fn take_drag_out(&mut self) -> Option<weft_platform::DragOut> {
        self.drag_out.take()
    }

    /// Whether an element at `at` can be dragged out of the window.
    pub fn can_drag_out(&self, at: Point) -> bool {
        self.path_at(at)
            .iter()
            .any(|&i| self.nodes[i].props.drag_out.is_some() && !self.is_disabled(i))
    }

    /// Whether a finger that goes down at `at` drags what is there: an element with an
    /// `on_drag`, the field that has the focus (its selection), a scroll grip, a zoomable
    /// picture. Any other finger scrolls what it is on, or taps (see `weft_platform::touch`).
    pub fn touch_drags(&self, at: Point) -> bool {
        self.path_at(at).into_iter().any(|i| {
            let n = &self.nodes[i];
            !self.is_disabled(i)
                && (n.props.on_drag.is_some()
                    || n.props.zoom.is_some()
                    || n.props.part == Part::Grip
                    || (n.field.is_some() && self.focus == Some(n.id)))
        })
    }

    /// What dragging out the element at `at` takes along: for a page, whose browser starts the
    /// drag from the element's own event.
    pub fn drag_out_at(&mut self, at: Point) -> Option<weft_platform::DragOut> {
        self.ensure_layout();
        let i = self
            .path_at(at)
            .into_iter()
            .rev()
            .find(|&i| self.nodes[i].props.drag_out.is_some() && !self.is_disabled(i))?;
        Some(weft_platform::DragOut {
            items: self.out_items(i)?,
            at,
        })
    }
}
