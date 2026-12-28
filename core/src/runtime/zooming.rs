//! Gestures to the elements under them, and the zoom of a `picture_view`.

use weft_base::{Point, Rect, Size};
use weft_platform::{
    ClipboardImage, ClipboardItem, GestureEvent, GestureKind, GesturePhase, ImageFormat,
};

use super::{RuntimeCore, dragging};
use crate::el::Key;
use crate::keep::NodeId;
use crate::zoom::{GestureStep, NUDGE, STEP, ZoomView};
use crate::{KeyEvent, Mods};

impl RuntimeCore {
    /// A step of a pinch, a rotation or a smart zoom at `ev.at`. It goes to the deepest element
    /// there that is a `picture_view` or has `on_gesture`; a pinch or a rotation, once begun,
    /// keeps going to the element it began on until it ends. True when an element took it.
    pub fn gesture(&mut self, ev: &GestureEvent) -> bool {
        self.note(crate::trace::Why::Input);
        self.ensure_layout();
        if ev.kind != GestureKind::SmartZoom && ev.phase == GesturePhase::Begin {
            self.gesturing = None;
        }
        let held = self
            .gesturing
            .filter(|_| ev.kind != GestureKind::SmartZoom)
            .and_then(|id| self.index_of(id))
            .filter(|&i| {
                !self.is_disabled(i)
                    && !self.is_leaving(i)
                    && self.top_overlay().is_none_or(|top| self.within(i, top))
                    && (self.nodes[i].props.on_gesture.is_some()
                        || self.nodes[i].props.zoom.is_some())
            });
        if ev.kind != GestureKind::SmartZoom && held.is_none() {
            self.gesturing = None;
        }
        let target = held.or_else(|| {
            self.path_at(ev.at).into_iter().rev().find(|&i| {
                let p = &self.nodes[i].props;
                !self.is_disabled(i)
                    && !self.is_leaving(i)
                    && (p.on_gesture.is_some() || p.zoom.is_some())
            })
        });
        if ev.kind != GestureKind::SmartZoom {
            self.gesturing = match ev.phase {
                GesturePhase::End => None,
                _ => target.map(|i| self.nodes[i].id),
            };
        }
        let Some(i) = target else {
            return false;
        };
        let r = self.on_screen(i);
        let step = GestureStep {
            kind: ev.kind,
            phase: ev.phase,
            at: Point::new(ev.at.x - r.x, ev.at.y - r.y),
            size: Size::new(r.w, r.h),
            scale: ev.scale,
            rotation: ev.rotation,
        };
        if self.nodes[i].props.zoom.is_some() {
            if let Some(factor) = step.pinch() {
                self.zoom_to(i, |z, at, inner, range| {
                    z.zoomed(z.scale * factor, ev.at, at, inner, range)
                });
            } else if ev.kind == GestureKind::SmartZoom {
                self.zoom_to(i, |z, at, inner, range| z.smart(ev.at, at, inner, range));
            }
        }
        if let Some(h) = self.nodes[i].props.on_gesture.clone() {
            self.act(|s, a| h(s, a, &step));
        }
        true
    }

    /// Where the `picture_view` with this key is zoomed and moved to.
    pub fn zoom_view(&mut self, key: &str) -> Option<ZoomView> {
        self.ensure_layout();
        let i = self
            .find_key(key)
            .filter(|&i| self.nodes[i].props.zoom.is_some())?;
        Some(self.drawn_zoom(i))
    }

    /// The box inside the border and padding of node `i`, and the box its picture goes in there
    /// unzoomed (the whole of it before the picture is there).
    fn view_boxes(&self, i: usize) -> (Rect, Rect) {
        let n = &self.nodes[i];
        let inner = self.picture_inner(n);
        let at = n
            .picture
            .as_ref()
            .map_or(inner, |shown| self.placed_picture(n, shown).1);
        (inner, at)
    }

    /// The zoom of node `i` as it is drawn: kept on the element.
    pub(super) fn drawn_zoom(&self, i: usize) -> ZoomView {
        let (inner, at) = self.view_boxes(i);
        self.nodes[i].zoom.within(at, inner)
    }

    /// Changes the zoom of `picture_view` node `i` to what `f` makes of it (given where it is
    /// drawn, the box the picture is in and the range). True when it moved; the picture is
    /// decoded larger when that takes it past its pixels, and `on_zoom` is told.
    pub(super) fn zoom_to(
        &mut self,
        i: usize,
        f: impl FnOnce(ZoomView, Rect, Rect, (f32, f32)) -> ZoomView,
    ) -> bool {
        let Some(range) = self.nodes[i].props.zoom.as_deref().map(|z| z.range()) else {
            return false;
        };
        let (inner, at) = self.view_boxes(i);
        let now = self.nodes[i].zoom.within(at, inner);
        let next = f(now, at, inner, range).within(at, inner);
        if next == now {
            return false;
        }
        self.nodes[i].zoom = next;
        crate::keep::invalidate_paint(&mut self.nodes, i);
        self.list = None;
        self.fit_pictures();
        if let Some(h) = self.nodes[i]
            .props
            .zoom
            .as_deref()
            .and_then(|z| z.on_zoom.clone())
        {
            self.act(|s, a| h(s, a, &next));
        }
        true
    }

    /// The picture of `picture_view` node `i` is zoomed to `scale` about its middle (`None`: back
    /// to the fit).
    pub(super) fn zoom_request(&mut self, key: Key, scale: Option<f32>) {
        self.ensure_layout();
        let Some(i) = self.find_key(key.as_str()) else {
            return;
        };
        self.zoom_to(i, |z, at, inner, range| match scale {
            None => ZoomView::FIT,
            Some(s) => {
                let middle = Point::new(inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
                z.zoomed(s, middle, at, inner, range)
            }
        });
    }

    /// The button went down on `path`, which has a `picture_view`: dragging moves the picture.
    pub(super) fn zoom_press(&self, path: &[usize], at: Point) -> Option<dragging::Pan> {
        path.iter()
            .rev()
            .copied()
            .find(|&i| {
                self.nodes[i].props.zoom.is_some() && !self.is_disabled(i) && !self.is_leaving(i)
            })
            .map(|i| dragging::Pan {
                id: self.nodes[i].id,
                last: at,
            })
    }

    /// The pointer moved to `to` with the button down on a `picture_view`: the picture goes
    /// with it while it is zoomed.
    pub(super) fn zoom_drag(&mut self, to: Point) {
        let Some(pan) = self.press.as_mut().and_then(|p| p.pan.as_mut()) else {
            return;
        };
        let (id, last) = (pan.id, pan.last);
        pan.last = to;
        if let Some(i) = self.index_of(id)
            && !self.is_disabled(i)
            && !self.is_leaving(i)
        {
            let (dx, dy) = (to.x - last.x, to.y - last.y);
            self.zoom_to(i, |z, _, _, _| ZoomView {
                x: z.x + dx,
                y: z.y + dy,
                ..z
            });
        }
    }

    /// The second press of a double click let go on `picture_view` node `id`.
    pub(super) fn zoom_double(&mut self, id: NodeId, at: Point) {
        if let Some(i) = self.index_of(id)
            && !self.is_disabled(i)
            && !self.is_leaving(i)
        {
            self.zoom_to(i, |z, a, inner, range| z.smart(at, a, inner, range));
        }
    }

    /// The wheel over `picture_view` node `i`: moves the picture while it is zoomed.
    pub(super) fn zoom_wheel(&mut self, i: usize, dx: f32, dy: f32) -> bool {
        if self.nodes[i].props.zoom.is_none()
            || self.is_disabled(i)
            || self.is_leaving(i)
            || self.nodes[i].zoom.is_fit()
        {
            return false;
        }
        self.zoom_to(i, |z, _, _, _| ZoomView {
            x: z.x + dx,
            y: z.y + dy,
            ..z
        })
    }

    /// A key at `picture_view` node `i` that zooms or moves its picture, or copies it.
    pub(super) fn zoom_key(&mut self, i: usize, ev: &KeyEvent) -> bool {
        if self.nodes[i].props.zoom.is_none() || self.is_disabled(i) || self.is_leaving(i) {
            return false;
        }
        let Mods { cmd, ctrl, alt, .. } = ev.mods;
        if cmd && !ctrl && !alt && ev.key.eq_ignore_ascii_case("c") {
            return self.copy_picture_of(i);
        }
        if cmd || ctrl || alt {
            return false;
        }
        let middle = |inner: Rect| Point::new(inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
        match ev.key.as_str() {
            "+" | "=" => self.zoom_to(i, |z, at, inner, range| {
                z.zoomed(z.scale * STEP, middle(inner), at, inner, range)
            }),
            "-" | "_" => self.zoom_to(i, |z, at, inner, range| {
                z.zoomed(z.scale / STEP, middle(inner), at, inner, range)
            }),
            "0" => self.zoom_to(i, |_, _, _, _| ZoomView::FIT),
            k @ ("ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown")
                if !self.nodes[i].zoom.is_fit() =>
            {
                // The picture goes the way the arrow points: its far side comes into view.
                let (dx, dy) = match k {
                    "ArrowLeft" => (NUDGE, 0.0),
                    "ArrowRight" => (-NUDGE, 0.0),
                    "ArrowUp" => (0.0, NUDGE),
                    _ => (0.0, -NUDGE),
                };
                self.zoom_to(i, |z, _, _, _| ZoomView {
                    x: z.x + dx,
                    y: z.y + dy,
                    ..z
                })
            }
            _ => false,
        }
    }

    /// Puts the picture of node `i` on the clipboard.
    fn copy_picture_of(&mut self, i: usize) -> bool {
        let Some(picture) = self.nodes[i]
            .props
            .image
            .as_deref()
            .map(|s| s.picture.clone())
        else {
            return false;
        };
        self.copy_picture(&picture)
    }

    /// Puts `picture` on the clipboard as a PNG: its own file when that is one, else decoded at
    /// full size and written. False when it cannot be read or decoded.
    pub(super) fn copy_picture(&mut self, picture: &crate::image::Picture) -> bool {
        match picture.png() {
            Ok(data) => {
                self.copy_item(ClipboardItem {
                    image: Some(ClipboardImage {
                        format: ImageFormat::Png,
                        data,
                    }),
                    ..ClipboardItem::default()
                });
                true
            }
            Err(_) => false,
        }
    }
}
