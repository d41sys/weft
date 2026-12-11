//! A picture the person can zoom and move about in, and the gestures that reach any element.
//!
//! [`picture_view`] is an [`image`](crate::image) that a pinch on the trackpad (or two fingers on
//! a touch screen) zooms, that a smart zoom (the two-finger double tap of a Mac) or a double click
//! zooms in on and back out of, that is moved by dragging or by the wheel while it is zoomed, and
//! that the keys `+`, `-`, `0` and the arrows work while it has the focus. Cmd+C (Ctrl+C elsewhere)
//! copies the picture. The zoom is of the picture as it fits the element (`1` is the fit), about the
//! point the fingers are over; the picture cannot be moved off the element. It is drawn from pixels
//! decoded for the size it is drawn at, so a zoomed picture is decoded again, larger, as it
//! zooms.
//!
//! [`El::on_gesture`] is the same events for an element that does something of its own with them.

use std::rc::Rc;

use weft_base::{Point, Rect};
use weft_platform::{GestureEvent, GestureKind, GesturePhase};

use crate::act::Act;
use crate::el::{Cursor, El, Role};
use crate::image::{Picture, image};

/// The least a `picture_view` may zoom out to when `zoom_range` says so.
const MIN_ZOOM: f32 = 0.01;
/// The most a `picture_view` zooms in unless `zoom_range` says another.
const MAX_ZOOM: f32 = 8.0;
/// What one key press or one step of the buttons zooms by.
pub(crate) const STEP: f32 = 1.25;
/// A smart zoom or a double click that zooms in goes this far, as far as the range allows.
const SMART: f32 = 2.5;
/// How far an arrow key moves a zoomed picture, in px.
pub(crate) const NUDGE: f32 = 48.0;

/// Where a zoomed picture is: the zoom (`1` is as it fits the element) and how far its middle is
/// from the middle of the element, in logical px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomView {
    /// Current zoom scale factor (`1.0` fits the element).
    pub scale: f32,
    /// Horizontal pan offset from center, in logical px.
    pub x: f32,
    /// Vertical pan offset from center, in logical px.
    pub y: f32,
}

impl ZoomView {
    /// The picture as it fits.
    pub const FIT: ZoomView = ZoomView {
        scale: 1.0,
        x: 0.0,
        y: 0.0,
    };

    pub(crate) fn is_fit(&self) -> bool {
        *self == ZoomView::FIT
    }

    /// The box `at` (where the picture goes unzoomed) drawn zoomed about the middle of `inner`.
    pub(crate) fn applied(&self, at: Rect, inner: Rect) -> Rect {
        if self.is_fit() {
            return at;
        }
        let (cx, cy) = (inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
        let (mx, my) = (at.x + at.w / 2.0, at.y + at.h / 2.0);
        let (w, h) = (at.w * self.scale, at.h * self.scale);
        let (x, y) = (
            cx + (mx - cx) * self.scale + self.x,
            cy + (my - cy) * self.scale + self.y,
        );
        Rect::new(x - w / 2.0, y - h / 2.0, w, h)
    }

    /// This with the picture kept on the element: as far from the middle as the zoomed picture
    /// is wider (taller) than `inner`, and not at all along a side it does not fill.
    pub(crate) fn within(mut self, at: Rect, inner: Rect) -> ZoomView {
        if !self.scale.is_finite() || self.scale <= 0.0 {
            self.scale = ZoomView::FIT.scale;
        }
        if !self.x.is_finite() {
            self.x = 0.0;
        }
        if !self.y.is_finite() {
            self.y = 0.0;
        }
        if !rect_is_finite(at) || !rect_is_finite(inner) {
            self.x = 0.0;
            self.y = 0.0;
            return self;
        }
        let room = |picture: f32, view: f32| {
            let r = (picture.max(0.0) * self.scale - view.max(0.0)) / 2.0;
            if r.is_finite() && r > 0.0 { r } else { 0.0 }
        };
        let (rx, ry) = (room(at.w, inner.w), room(at.h, inner.h));
        self.x = self.x.clamp(-rx, rx);
        self.y = self.y.clamp(-ry, ry);
        self
    }

    /// The zoom `scale` (kept between `min` and `max`) that leaves what is under `focus` where
    /// it is.
    pub(crate) fn zoomed(
        self,
        scale: f32,
        focus: Point,
        at: Rect,
        inner: Rect,
        range: (f32, f32),
    ) -> ZoomView {
        let base = self.within(at, inner);
        let (min, max) = range;
        if !scale.is_finite()
            || scale <= 0.0
            || !min.is_finite()
            || !max.is_finite()
            || min <= 0.0
            || max < min
        {
            return base;
        }
        let to = scale.clamp(min, max);
        let (cx, cy) = (inner.x + inner.w / 2.0, inner.y + inner.h / 2.0);
        let fx = if focus.x.is_finite() { focus.x } else { cx };
        let fy = if focus.y.is_finite() { focus.y } else { cy };
        let ratio = to / base.scale;
        let (x, y) = if ratio.is_finite() && cx.is_finite() && cy.is_finite() {
            let k = 1.0 - ratio;
            (
                base.x + (fx - cx - base.x) * k,
                base.y + (fy - cy - base.y) * k,
            )
        } else {
            (base.x, base.y)
        };
        ZoomView { scale: to, x, y }.within(at, inner)
    }

    /// What a smart zoom or a double click does at `focus`: from the fit, in to `SMART` (or as far
    /// as the range goes) on what is there; from anywhere else, back to the fit.
    pub(crate) fn smart(self, focus: Point, at: Rect, inner: Rect, range: (f32, f32)) -> ZoomView {
        if self.is_fit() || self.scale <= range.0 * 1.001 && self.x == 0.0 && self.y == 0.0 {
            ZoomView::FIT.zoomed(SMART.max(range.0), focus, at, inner, range)
        } else {
            ZoomView::FIT
        }
    }
}

pub(crate) type ZoomHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, &ZoomView)>;
pub(crate) type GestureHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, &GestureEvent)>;

/// What makes an element a `picture_view`.
pub(crate) struct ZoomSpec {
    pub min: f32,
    pub max: f32,
    pub on_zoom: Option<ZoomHandler>,
}

impl ZoomSpec {
    pub(crate) fn range(&self) -> (f32, f32) {
        (self.min, self.max)
    }
}

/// An element that shows `picture` as `image` does and that the person can zoom and move about in
/// (see the module). Give it a size; the picture is fit in it, and the keys and the pointer work
/// on it once it has the focus or the pointer is over it.
///
/// ```
/// use weft_core::{Picture, picture_view};
///
/// let photo = Picture::from_file("holiday.jpg");
/// let _view = picture_view::<()>(&photo)
///     .size(480.0, 320.0)
///     .label("The beach")
///     .on_zoom(|_, zoom| println!("{}%", (zoom.scale * 100.0).round()));
/// ```
pub fn picture_view<S>(picture: &Picture) -> El<S> {
    let mut e = image(picture)
        .role(Role::Image)
        .focusable()
        .cursor(Cursor::Grab);
    e.raw.props.zoom = Some(Box::new(ZoomSpec {
        min: 1.0,
        max: MAX_ZOOM,
        on_zoom: None,
    }));
    e
}

impl<S> El<S> {
    /// For a `picture_view`: the least and the most it zooms, as a multiple of the fit (`1` and
    /// `8` unless said). A least under 1 lets the picture be made smaller than the element.
    /// Non-finite or non-positive bounds are ignored.
    #[track_caller]
    pub fn zoom_range(mut self, min: f32, max: f32) -> Self {
        match self.p().zoom.as_deref_mut() {
            Some(z) => {
                if min.is_finite() && min > 0.0 {
                    z.min = min.max(MIN_ZOOM);
                }
                if max.is_finite() && max > 0.0 {
                    z.max = max.max(z.min);
                } else if z.max < z.min {
                    z.max = z.min;
                }
            }
            None => panic!("`zoom_range` is for a `picture_view`"),
        }
        self
    }
}

impl<S: 'static> El<S> {
    /// For a `picture_view`: runs when the zoom or the place of the picture changed, with where it
    /// is now: from a gesture, the pointer, a key, or `Act::set_zoom`.
    #[track_caller]
    pub fn on_zoom(self, handler: impl Fn(&mut S, &ZoomView) + 'static) -> Self {
        self.on_zoom_with(move |s, _, z| handler(s, z))
    }

    /// `on_zoom`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_zoom_with(mut self, handler: impl Fn(&mut S, &mut Act, &ZoomView) + 'static) -> Self {
        match self.p().zoom.as_deref_mut() {
            Some(z) => {
                z.on_zoom = Some(Rc::new(move |s, a, v| {
                    handler(crate::el::downcast_mut::<S>(s), a, v)
                }))
            }
            None => panic!("`on_zoom` is for a `picture_view`"),
        }
        self
    }

    /// Runs for the steps of a pinch, a rotation or a smart zoom over the element (the deepest
    /// element with a handler that the fingers are over, from the `Begin` to the `End` of a
    /// gesture): see `GestureEvent`. A trackpad's pinch comes with the pointer's place; two
    /// fingers on a touch screen with the middle between them. A `picture_view` takes its own
    /// pinch and smart zoom, and tells this handler too.
    #[track_caller]
    pub fn on_gesture(self, handler: impl Fn(&mut S, &GestureEvent) + 'static) -> Self {
        self.on_gesture_with(move |s, _, ev| handler(s, ev))
    }

    /// `on_gesture`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_gesture_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, &GestureEvent) + 'static,
    ) -> Self {
        self.p().on_gesture = Some(Rc::new(move |s, a, ev| {
            handler(crate::el::downcast_mut::<S>(s), a, ev)
        }));
        self
    }
}

fn rect_is_finite(r: Rect) -> bool {
    r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite()
}

/// Whether the step of a gesture is a change of zoom, and by how much.
pub(crate) fn pinch_step(ev: &GestureEvent) -> Option<f32> {
    (ev.kind == GestureKind::Pinch
        && ev.phase != GesturePhase::End
        && ev.scale.is_finite()
        && ev.scale > 0.0)
        .then_some(ev.scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INNER: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 400.0,
        h: 300.0,
    };

    #[test]
    fn zooming_about_a_point_leaves_what_is_under_it_where_it_is() {
        // The picture fills the element; the point is 100 px right of the middle.
        let focus = Point::new(300.0, 150.0);
        let z = ZoomView::FIT.zoomed(2.0, focus, INNER, INNER, (1.0, 8.0));
        let drawn = z.applied(INNER, INNER);
        // The picture's point that was at x = 300 is now at 300 still: its fraction of the
        // width is the same before and after.
        let before = (300.0 - INNER.x) / INNER.w;
        let after = (300.0 - drawn.x) / drawn.w;
        assert!((before - after).abs() < 1e-5, "{before} {after}");
        assert_eq!(drawn.w, 800.0);
    }

    #[test]
    fn a_zoomed_picture_cannot_be_moved_off_the_element_nor_at_all_along_a_side_it_does_not_fill() {
        let z = ZoomView {
            scale: 2.0,
            x: 900.0,
            y: -900.0,
        }
        .within(INNER, INNER);
        // 800 wide in 400: it may be 200 off the middle; 600 tall in 300: 150.
        assert_eq!((z.x, z.y), (200.0, -150.0));
        // A picture a third of the width of the element, zoomed 2x, still has room to spare.
        let narrow = Rect::new(150.0, 0.0, 100.0, 300.0);
        let z = ZoomView {
            scale: 2.0,
            x: 50.0,
            y: 0.0,
        }
        .within(narrow, INNER);
        assert_eq!(z.x, 0.0);
    }

    #[test]
    fn the_scale_stays_in_the_range_and_the_fit_is_the_floor_by_default() {
        let z = ZoomView::FIT.zoomed(0.2, Point::new(0.0, 0.0), INNER, INNER, (1.0, 8.0));
        assert_eq!(z, ZoomView::FIT);
        let z = ZoomView::FIT.zoomed(50.0, Point::new(200.0, 150.0), INNER, INNER, (1.0, 8.0));
        assert_eq!(z.scale, 8.0);
    }

    #[test]
    fn a_smart_zoom_goes_in_from_the_fit_and_out_from_anywhere_else() {
        let z = ZoomView::FIT.smart(Point::new(300.0, 150.0), INNER, INNER, (1.0, 8.0));
        assert_eq!(z.scale, SMART);
        assert!(
            z.x < 0.0,
            "the picture moves left to bring the right of it to the middle"
        );
        assert_eq!(
            z.smart(Point::new(300.0, 150.0), INNER, INNER, (1.0, 8.0)),
            ZoomView::FIT
        );
    }

    fn is_finite_view(z: ZoomView) -> bool {
        z.scale.is_finite() && z.scale > 0.0 && z.x.is_finite() && z.y.is_finite()
    }

    #[test]
    fn within_sanitizes_non_finite_state_and_rects() {
        let poisoned = ZoomView {
            scale: f32::NAN,
            x: f32::NAN,
            y: f32::INFINITY,
        };
        assert_eq!(poisoned.within(INNER, INNER), ZoomView::FIT);

        let zero_scale = ZoomView {
            scale: 0.0,
            x: 100.0,
            y: -100.0,
        };
        assert_eq!(zero_scale.within(INNER, INNER), ZoomView::FIT);

        let neg_scale = ZoomView {
            scale: -2.0,
            x: 50.0,
            y: 50.0,
        };
        assert_eq!(neg_scale.within(INNER, INNER), ZoomView::FIT);

        let bad_rect = Rect::new(f32::NAN, 0.0, f32::INFINITY, 300.0);
        let z = ZoomView {
            scale: 2.0,
            x: 40.0,
            y: -20.0,
        };
        assert_eq!(
            z.within(bad_rect, INNER),
            ZoomView {
                scale: 2.0,
                x: 0.0,
                y: 0.0,
            }
        );
        assert_eq!(
            z.within(INNER, bad_rect),
            ZoomView {
                scale: 2.0,
                x: 0.0,
                y: 0.0,
            }
        );
    }

    #[test]
    fn zoomed_rejects_bad_scale_range_and_recovers_from_zero_or_nan_base() {
        let current = ZoomView {
            scale: 2.0,
            x: 50.0,
            y: -25.0,
        };
        let center = Point::new(200.0, 150.0);

        for bad_scale in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -3.0] {
            let next = current.zoomed(bad_scale, center, INNER, INNER, (1.0, 8.0));
            assert_eq!(next, current, "bad scale {bad_scale:?} should be a no-op");
        }

        for bad_range in [
            (f32::INFINITY, f32::INFINITY),
            (f32::NAN, 8.0),
            (1.0, f32::NAN),
            (0.0, 8.0),
            (-1.0, 8.0),
            (8.0, 1.0),
        ] {
            let next = current.zoomed(3.0, center, INNER, INNER, bad_range);
            assert_eq!(next, current, "bad range {bad_range:?} should be a no-op");
        }

        // Division by zero / NaN base scale must never yield INF or NaN.
        for bad_base in [
            ZoomView {
                scale: 0.0,
                x: 0.0,
                y: 0.0,
            },
            ZoomView {
                scale: -1.0,
                x: 10.0,
                y: -10.0,
            },
            ZoomView {
                scale: f32::NAN,
                x: f32::NAN,
                y: f32::NAN,
            },
            ZoomView {
                scale: f32::INFINITY,
                x: f32::NEG_INFINITY,
                y: 0.0,
            },
        ] {
            let next = bad_base.zoomed(2.0, center, INNER, INNER, (1.0, 8.0));
            assert!(is_finite_view(next), "{bad_base:?} -> {next:?}");
            assert_eq!(next.scale, 2.0);
        }

        // Non-finite focus falls back to viewport center.
        let z = ZoomView::FIT.zoomed(
            2.0,
            Point::new(f32::NAN, f32::INFINITY),
            INNER,
            INNER,
            (1.0, 8.0),
        );
        assert_eq!(
            z,
            ZoomView {
                scale: 2.0,
                x: 0.0,
                y: 0.0,
            }
        );
    }

    #[test]
    fn pinch_step_rejects_non_finite_and_non_positive_scales() {
        let at = Point::new(100.0, 100.0);
        assert_eq!(
            pinch_step(&GestureEvent::pinch(GesturePhase::Update, at, 1.5)),
            Some(1.5)
        );
        for bad in [0.0, -0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                pinch_step(&GestureEvent::pinch(GesturePhase::Update, at, bad)),
                None,
                "{bad:?}"
            );
        }
        assert_eq!(
            pinch_step(&GestureEvent::pinch(GesturePhase::End, at, 2.0)),
            None
        );
    }

    #[test]
    fn zoom_range_ignores_non_finite_and_non_positive_bounds() {
        let pic = Picture::from_bytes(Vec::new());
        let range_of = |min: f32, max: f32| {
            let e = picture_view::<()>(&pic).zoom_range(min, max);
            e.raw.props.zoom.as_deref().unwrap().range()
        };

        assert_eq!(range_of(0.5, 4.0), (0.5, 4.0));
        assert_eq!(range_of(0.001, 4.0), (MIN_ZOOM, 4.0));
        assert_eq!(range_of(5.0, 2.0), (5.0, 5.0));
        assert_eq!(range_of(f32::INFINITY, f32::INFINITY), (1.0, MAX_ZOOM));
        assert_eq!(range_of(f32::NAN, f32::NAN), (1.0, MAX_ZOOM));
        assert_eq!(range_of(0.0, 0.0), (1.0, MAX_ZOOM));
        assert_eq!(range_of(-2.0, -1.0), (1.0, MAX_ZOOM));
        assert_eq!(range_of(0.5, f32::INFINITY), (0.5, MAX_ZOOM));
        assert_eq!(range_of(20.0, f32::NAN), (20.0, 20.0));
        assert_eq!(range_of(f32::NAN, 4.0), (1.0, 4.0));
    }
}
