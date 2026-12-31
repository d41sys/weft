//! Scroll views: the builders that make an element scroll, the state a kept node holds for it
//! (the offset, the size of its content, whether it is stuck to its end, where it was reading),
//! and the geometry of its overlay bars. The runtime applies them (see `runtime/scrolling.rs`).
//!
//! An element that scrolls clips what is in it, and what is in it is laid out at its full size
//! (it does not shrink to fit). The offset is kept on the node, so it survives a rebuild of the
//! view; what is drawn and what a press lands on are carried by the offset (the node's `shift`),
//! and layout never sees it.

use weft_base::{Point, Rect, Size};

use crate::el::El;
use crate::keep::NodeId;
use crate::theme::Scrollbar;

/// How far from the end a vertical scroller that sticks to its end is still counted as at it,
/// in px.
pub(crate) const STICK_SLOP: f64 = 4.0;

/// What one step of an arrow key moves, and so one line of a wheel that counts in lines.
pub(crate) const LINE: f64 = 40.0;

/// The share of the view a page moves.
pub(crate) const PAGE: f64 = 0.875;

/// What an element asks of its kids: whether it scrolls, along which axes, and whether it stays
/// at its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScrollProps {
    pub x: bool,
    pub y: bool,
    pub stick: bool,
    /// The sideways bar is not drawn (a text field scrolls sideways without one).
    pub hide_bar_x: bool,
    /// The vertical bar is not drawn (a compact list scrolls vertically without one).
    pub hide_bar_y: bool,
    /// Rubber-band overscroll past the content edges, springing smoothly back to rest.
    pub bounce: bool,
    /// Keyboard scroll (arrows, page, home/end) glides smoothly on the spring instead of jumping.
    pub smooth: bool,
    /// Horizontal snap detent step in tenths of a logical px (`0` = disabled).
    pub snap_x_tenths: u32,
    /// Vertical snap detent step in tenths of a logical px (`0` = disabled).
    pub snap_y_tenths: u32,
}

impl ScrollProps {
    pub fn any(self) -> bool {
        self.x || self.y
    }

    pub fn snap_x(self) -> f64 {
        f64::from(self.snap_x_tenths) / 10.0
    }

    pub fn snap_y(self) -> f64 {
        f64::from(self.snap_y_tenths) / 10.0
    }
}

/// Duration in seconds over which an overlay scrollbar smoothly widens/shrinks on hover.
pub(crate) const BAR_EXPAND_SECS: f32 = 0.12;
/// Short hold after the last overscroll wheel tick before springing back to the edge.
pub(crate) const OVERSCROLL_HOLD_SECS: f32 = 0.06;
/// Short hold after the last wheel tick on a snapped scroller before gliding to the nearest detent.
pub(crate) const SNAP_HOLD_SECS: f32 = 0.14;
/// Angular frequency of the rubber-band bounce-back spring (crisp, critically damped).
pub(crate) const BOUNCE_OMEGA: f64 = 18.0;

/// Non-linear rubber-band resistance past a scroll edge on a viewport of size `dim`:
/// `d' = (0.55 * d * dim) / (dim + 0.55 * |d|)`. Monotonic and strictly bounded below `dim`.
pub(crate) fn rubber_band(excess: f64, dim: f64) -> f64 {
    if !excess.is_finite() || !dim.is_finite() || dim <= 0.0 || excess == 0.0 {
        return 0.0;
    }
    const C: f64 = 0.55;
    let mag = excess.abs();
    let d = (C * mag * dim) / (dim + C * mag);
    d.copysign(excess)
}

/// Inverse of [`rubber_band`] so repeated wheel ticks past an edge compose continuously.
pub(crate) fn unrubber_band(disp: f64, dim: f64) -> f64 {
    if !disp.is_finite() || !dim.is_finite() || dim <= 0.0 || disp == 0.0 {
        return 0.0;
    }
    const C: f64 = 0.55;
    let mag = disp.abs().min(dim * 0.95);
    let raw = (mag * dim) / (C * (dim - mag));
    raw.copysign(disp)
}

/// Rounds `value` to the nearest multiple of `step` (when `step > 0`), clamped to `0.0..=max`.
pub(crate) fn snap_offset(value: f64, step: f64, max: f64) -> f64 {
    let clamped = value.clamp(0.0, max);
    if !step.is_finite() || step <= 0.0 {
        return clamped;
    }
    ((clamped / step).round() * step).clamp(0.0, max)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
}

/// The element the person was reading, and where it was in the content: when it has moved
/// after a layout, the offset moves with it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Anchor {
    pub id: NodeId,
    /// From the top of the content, whatever the offset.
    pub y: f64,
    /// When the element is a row of a long list: the list and the place of the row in it. The
    /// row may be gone from the tree by the next layout, the list still knows where it is.
    pub row: Option<(NodeId, usize)>,
}

/// What a scroll view is showing, in logical px: where it is, how big its content and its view
/// are, and whether it is at its end. This is what `El::on_scroll` is told, and what
/// `Cx::scroll` and `Runtime::scroll_state` answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollState {
    /// How far the content has gone past the top left of the view.
    pub offset: Point,
    /// The size of the content: what scrolls, from its start to the end of its last child (and
    /// the padding after it). For a long list, with the rows not built as the list guesses them.
    pub content: Size,
    /// The size of the view: the box inside the border.
    pub viewport: Size,
    /// The view is at the end of every axis it scrolls (to within half a px): the bottom of a
    /// view that scrolls up and down, the right edge of one that scrolls sideways.
    pub at_end: bool,
}

/// A scroll on its way to a place: the view eases to `to` on a spring that keeps the speed it
/// has (`vel`, px a second) when the place changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glide {
    pub to: (f64, f64),
    pub vel: (f64, f64),
}

/// A glide is over when it is this near its place (px) and this slow (px a second).
pub(crate) const GLIDE_NEAR: f64 = 0.05;
const GLIDE_SLOW: f64 = 2.0;

/// One step of a critically damped spring of angular speed `omega` taking `x` to `to` in `dt`
/// seconds from the speed `v`: the new place and speed. Exact for any `dt`.
pub(crate) fn spring_step(x: f64, v: f64, to: f64, omega: f64, dt: f64) -> (f64, f64) {
    let d = x - to;
    let c = v + omega * d;
    let e = (-omega * dt).exp();
    let (d, v) = ((d + c * dt) * e, (v - omega * c * dt) * e);
    if d.abs() < GLIDE_NEAR && v.abs() < GLIDE_SLOW {
        (to, 0.0)
    } else {
        (to + d, v)
    }
}

/// How the wheel scrolls, for the whole window (`Runtime::set_wheel`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelSettings {
    /// How far a notch of a wheel that has them moves the content, in logical px. `None` follows
    /// the system where it says (Windows: its lines to a notch), else 120 px.
    pub notch: Option<f32>,
    /// A notch of the wheel does not jump: the view glides to where it lands, and the notches
    /// that follow add to where it is going. A trackpad, which is already smooth, is not
    /// glided.
    pub glide: bool,
}

/// How far a notch moves the content when nothing says, in px.
pub(crate) const NOTCH: f32 = 120.0;

/// What a kept node knows about its scrolling.
#[derive(Clone, Debug)]
pub(crate) struct Scroll {
    /// Where the view is going, when it glides.
    pub glide: Option<Glide>,
    pub x: f64,
    pub y: f64,
    /// How far the content goes past the view, as of the last layout.
    pub max_x: f64,
    pub max_y: f64,
    /// The size of the view (the box inside its border) and of the content, as of the last layout.
    pub view: (f32, f32),
    pub content: (f32, f32),
    /// How far the children reach, for the `placed` of the runtime it was found at.
    pub extent: Option<(u64, (f64, f64))>,
    /// The long column in it that was last looked through for what is read, and whether its
    /// children end one below the other, for the `placed` it was found at.
    pub column: Option<(u64, usize, bool)>,
    /// A vertical scroller that sticks to its end is at it, and goes with it as it grows.
    pub stuck: bool,
    /// It was asked to go to its end, and the rows there are not all built and measured yet.
    pub arriving: bool,
    pub anchor: Option<Anchor>,
    /// What `El::on_scroll` was last told, so that it is told again only when it changed.
    pub reported: Option<ScrollState>,
    /// Seconds of the motion clock since the bars were last called up (by a scroll, by the
    /// pointer being over the view). Infinite until then.
    pub idle: f32,
    /// The pointer is over the bar of this axis.
    pub over: Option<Axis>,
    /// The thumb of this axis is held.
    pub grab: Option<Axis>,
    /// Current rubber-band visual displacement past `0..=max` in logical px (`< 0` = past start,
    /// `> 0` = past end). Zero at rest.
    pub overscroll: (f64, f64),
    /// Spring velocity of rubber-band bounce-back, px/s.
    pub overscroll_vel: (f64, f64),
    /// Seconds remaining before an active overscroll begins springing back.
    pub overscroll_hold: f32,
    /// Seconds remaining before a snapped scroller glides to the nearest detent.
    pub snap_hold: f32,
    /// Eased scrollbar hover expansion progress (`0.0` resting, `1.0` fully expanded).
    pub hover_t: f32,
    /// Which bar axis is currently expanded or shrinking back to rest.
    pub hover_axis: Option<Axis>,
}

impl Scroll {
    pub fn new(stick: bool) -> Scroll {
        Scroll {
            glide: None,
            x: 0.0,
            y: 0.0,
            max_x: 0.0,
            max_y: 0.0,
            view: (0.0, 0.0),
            content: (0.0, 0.0),
            extent: None,
            column: None,
            stuck: stick,
            arriving: false,
            anchor: None,
            reported: None,
            idle: f32::INFINITY,
            over: None,
            grab: None,
            overscroll: (0.0, 0.0),
            overscroll_vel: (0.0, 0.0),
            overscroll_hold: 0.0,
            snap_hold: 0.0,
            hover_t: 0.0,
            hover_axis: None,
        }
    }

    /// True when rubber-band overscroll or a pending snap settle needs time ticks.
    pub fn has_physics(&self) -> bool {
        self.overscroll != (0.0, 0.0) || self.overscroll_vel != (0.0, 0.0) || self.snap_hold > 0.0
    }

    pub fn offset(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
        }
    }

    pub fn max(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.max_x,
            Axis::Y => self.max_y,
        }
    }

    /// The offset is at the end of the content (the same to within half a px).
    pub fn at_end(&self) -> bool {
        self.max_y - self.y < 0.5
    }

    /// What the view shows, for a view that scrolls along the axes of `props`.
    pub fn state(&self, props: ScrollProps) -> ScrollState {
        let at_end =
            (!props.y || self.max_y - self.y < 0.5) && (!props.x || self.max_x - self.x < 0.5);
        ScrollState {
            offset: Point::new(self.x as f32, self.y as f32),
            content: Size::new(self.content.0, self.content.1),
            viewport: Size::new(self.view.0, self.view.1),
            at_end,
        }
    }

    /// The bars are called up: shown in full, and fading out after the theme's hold.
    pub fn wake(&mut self) {
        self.idle = 0.0;
    }

    /// 1 while the bars are held, then down to 0 over the theme's fade.
    pub fn alpha(&self, tb: &Scrollbar) -> f32 {
        if self.idle <= tb.hold {
            1.0
        } else {
            (1.0 - (self.idle - tb.hold) / tb.fade.max(1e-3)).clamp(0.0, 1.0)
        }
    }

    /// The bars are on their way out (shown, not held by the pointer), so time matters.
    pub fn fading(&self, tb: &Scrollbar) -> bool {
        self.idle < tb.hold + tb.fade
    }
}

/// Where the bar of one axis is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bar {
    pub axis: Axis,
    /// The whole bar, as wide as the thumb is when active.
    pub track: Rect,
    pub thumb: Rect,
    /// How far the thumb moves along the track from one end of the content to the other.
    pub travel: f32,
}

/// The bars of a view drawn in `rect` (its box in the space it is drawn in): one per axis that
/// scrolls and has content past the view. `active` names the axis being expanded and its eased
/// progress (`0.0` at rest, `1.0` fully expanded). In a view laid out right to left (`rtl`) the
/// vertical bar is at the left.
pub(crate) fn bars(
    rect: Rect,
    sc: &Scroll,
    props: ScrollProps,
    tb: &Scrollbar,
    active: Option<(Axis, f32)>,
    rtl: bool,
) -> [Option<Bar>; 2] {
    let both = props.x && props.y && sc.max_x > 0.0 && sc.max_y > 0.0;
    let corner = if both {
        tb.width_active + tb.inset
    } else {
        0.0
    };
    let make = |axis: Axis| {
        let (on, max) = match axis {
            Axis::X => (props.x && !props.hide_bar_x, sc.max_x),
            Axis::Y => (props.y && !props.hide_bar_y, sc.max_y),
        };
        if !on || max.is_nan() || max <= 0.0 {
            return None;
        }
        let expand = match active {
            Some((ax, t)) if ax == axis => {
                let t = t.clamp(0.0, 1.0);
                1.0 - (1.0 - t) * (1.0 - t)
            }
            _ => 0.0,
        };
        let w = tb.width + (tb.width_active - tb.width) * expand;
        let (view, content, overscroll) = match axis {
            Axis::X => (sc.view.0, sc.content.0, sc.overscroll.0),
            Axis::Y => (sc.view.1, sc.content.1, sc.overscroll.1),
        };
        let len = match axis {
            Axis::X => rect.w,
            Axis::Y => rect.h,
        } - 2.0 * tb.inset
            - corner;
        if len <= 0.0 {
            return None;
        }
        let base_thumb = (len * view / content.max(1.0))
            .max(tb.min_thumb.min(len))
            .min(len);
        // Subtly compress the thumb while pulled past an edge, matching native rubber-band bars.
        let stretch = overscroll.abs() as f32;
        let thumb_len = if stretch > 0.0 {
            (base_thumb - stretch * 0.5).max(tb.min_thumb.min(base_thumb))
        } else {
            base_thumb
        };
        let travel = len - thumb_len;
        let at = if overscroll < 0.0 {
            0.0
        } else if overscroll > 0.0 {
            travel
        } else {
            (sc.offset(axis) / max).clamp(0.0, 1.0) as f32 * travel
        };
        let (track, thumb) = match axis {
            Axis::Y => {
                let x = if rtl {
                    rect.x + tb.inset
                } else {
                    rect.right() - tb.inset - w
                };
                let y = rect.y + tb.inset;
                (Rect::new(x, y, w, len), Rect::new(x, y + at, w, thumb_len))
            }
            Axis::X => {
                // The corner that the other bar takes is at the end of this one.
                let x = rect.x + tb.inset + if rtl { corner } else { 0.0 };
                let y = rect.bottom() - tb.inset - w;
                (Rect::new(x, y, len, w), Rect::new(x + at, y, thumb_len, w))
            }
        };
        Some(Bar {
            axis,
            track,
            thumb,
            travel,
        })
    };
    [make(Axis::X), make(Axis::Y)]
}

/// The offset that brings `[t, t + h]` into `[o, o + v]` with the least movement, leaving
/// `margin` between it and the edge it came in by. Something too big to fit is brought in by
/// its start, unless that is in view already.
pub(crate) fn into_view(o: f64, v: f64, t: f64, h: f64, margin: f64) -> f64 {
    let m = margin.min(((v - h) / 2.0).max(0.0));
    if h + 2.0 * m > v {
        return if t >= o && t < o + v { o } else { t - m };
    }
    if t - m < o {
        t - m
    } else if t + h + m > o + v {
        t + h + m - v
    } else {
        o
    }
}

impl<S> El<S> {
    /// The content of this element scrolls up and down when it is taller than the element. It is
    /// clipped to the element's box and laid out at its full height; the element needs a height of
    /// its own (a size, `grow` or `h_full`) for there to be anything to scroll. The wheel, a
    /// trackpad, the keys (when it or something in it has the focus) and the overlay bar scroll it,
    /// and `Act::scroll_into_view` brings an element in it into view.
    #[track_caller]
    pub fn scroll_y(mut self) -> Self {
        let p = self.p();
        p.scroll.y = true;
        p.clip = true;
        self
    }

    /// The content scrolls left and right when it is wider than the element (see `scroll_y`).
    #[track_caller]
    pub fn scroll_x(mut self) -> Self {
        let p = self.p();
        p.scroll.x = true;
        p.clip = true;
        self
    }

    /// Hides the horizontal overlay scrollbar while still allowing wheel/trackpad/programmatic
    /// horizontal scrolling (useful for tab strips and compact single-row scrollers).
    #[track_caller]
    pub fn hide_bar_x(mut self) -> Self {
        self.p().scroll.hide_bar_x = true;
        self
    }

    /// Hides the vertical overlay scrollbar while still allowing wheel/trackpad/programmatic
    /// vertical scrolling (useful for dual transfer lists and shortcut sheets).
    #[track_caller]
    pub fn hide_bar_y(mut self) -> Self {
        self.p().scroll.hide_bar_y = true;
        self
    }

    /// The content scrolls along both axes.
    #[track_caller]
    pub fn scroll(self) -> Self {
        self.scroll_x().scroll_y()
    }

    /// A vertical scroller that is at its end stays at its end when its content grows. Scrolling
    /// away from the end (more than a few px) lets go, and reaching the end again takes hold.
    /// It starts at its end. `Act::scroll_to_end` takes hold from anywhere. Content that grows
    /// while a drag selects text in it lets go too: the text stays under the pointer. Implies
    /// `scroll_y`.
    #[track_caller]
    pub fn stick_to_end(mut self) -> Self {
        self.p().scroll.stick = true;
        self.scroll_y()
    }

    /// Enables rubber-band overscroll past the edges of a scrollable view, springing smoothly
    /// back to rest once scrolling stops. Disabled automatically under reduced motion.
    #[track_caller]
    pub fn overscroll_bounce(mut self) -> Self {
        self.p().scroll.bounce = true;
        self
    }

    /// Makes keyboard scrolling (`Arrow`, `PageUp`/`PageDown`, `Home`/`End`) glide smoothly on
    /// the theme's spring instead of jumping immediately. Snaps under reduced motion.
    #[track_caller]
    pub fn smooth_scroll(mut self) -> Self {
        self.p().scroll.smooth = true;
        self
    }

    /// Snaps horizontal scrolling to multiples of `step` logical px after input settles
    /// (pass `0.0` to disable).
    #[track_caller]
    pub fn scroll_snap_x(mut self, step: f32) -> Self {
        let tenths = if step.is_finite() && step > 0.0 {
            (step * 10.0).round().clamp(0.0, u32::MAX as f32) as u32
        } else {
            0
        };
        self.p().scroll.snap_x_tenths = tenths;
        self
    }

    /// Snaps vertical scrolling to multiples of `step` logical px after input settles
    /// (pass `0.0` to disable).
    #[track_caller]
    pub fn scroll_snap_y(mut self, step: f32) -> Self {
        let tenths = if step.is_finite() && step > 0.0 {
            (step * 10.0).round().clamp(0.0, u32::MAX as f32) as u32
        } else {
            0
        };
        self.p().scroll.snap_y_tenths = tenths;
        self
    }
}

impl<S: 'static> El<S> {
    /// Runs when what a scroll view shows changes: the offset, the size of its content or of
    /// its view. It is told once when the view is first laid out, then after each change, with
    /// the numbers as they are (`ScrollState`). It does nothing on an element that does not scroll.
    #[track_caller]
    pub fn on_scroll(self, handler: impl Fn(&mut S, ScrollState) + 'static) -> Self {
        self.on_scroll_with(move |s, _, e| handler(s, e))
    }

    /// `on_scroll`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_scroll_with(
        mut self,
        handler: impl Fn(&mut S, &mut crate::act::Act, ScrollState) + 'static,
    ) -> Self {
        self.p().on_scroll = Some(std::rc::Rc::new(move |s, a, st| {
            handler(crate::el::downcast_mut::<S>(s), a, st)
        }));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_least_movement_brings_a_span_in() {
        // Inside with room to spare: nothing moves.
        assert_eq!(into_view(100.0, 200.0, 150.0, 20.0, 8.0), 100.0);
        // Above: its top goes to the margin.
        assert_eq!(into_view(100.0, 200.0, 50.0, 20.0, 8.0), 42.0);
        // Below: its bottom goes to the margin.
        assert_eq!(into_view(100.0, 200.0, 400.0, 20.0, 8.0), 228.0);
        // Too big: in by its start unless that is showing.
        assert_eq!(into_view(100.0, 200.0, 500.0, 900.0, 8.0), 500.0);
        assert_eq!(into_view(100.0, 200.0, 150.0, 900.0, 8.0), 100.0);
    }

    #[test]
    fn the_thumb_is_proportional_and_never_shorter_than_its_minimum() {
        let tb = crate::Theme::light().scrollbar;
        let mut sc = Scroll::new(false);
        sc.view = (100.0, 200.0);
        sc.content = (100.0, 800.0);
        sc.max_y = 600.0;
        let rect = Rect::new(0.0, 0.0, 100.0, 200.0);
        let props = ScrollProps {
            y: true,
            ..ScrollProps::default()
        };
        let [_, bar] = bars(rect, &sc, props, &tb, None, false);
        let bar = bar.expect("a bar");
        let len = 200.0 - 2.0 * tb.inset;
        assert!((bar.thumb.h - len / 4.0).abs() < 0.01);
        assert_eq!(bar.thumb.y, tb.inset);
        sc.y = 600.0;
        let [_, bar] = bars(rect, &sc, props, &tb, None, false);
        assert!((bar.unwrap().thumb.bottom() - (200.0 - tb.inset)).abs() < 0.01);
        sc.content = (100.0, 200_000.0);
        sc.max_y = 199_800.0;
        let [_, bar] = bars(rect, &sc, props, &tb, None, false);
        assert_eq!(bar.unwrap().thumb.h, tb.min_thumb);
        sc.max_y = 0.0;
        assert!(bars(rect, &sc, props, &tb, None, false)[1].is_none());
    }

    #[test]
    fn a_view_laid_out_right_to_left_has_its_vertical_bar_at_the_left() {
        let tb = crate::Theme::light().scrollbar;
        let mut sc = Scroll::new(false);
        sc.view = (100.0, 200.0);
        sc.content = (300.0, 800.0);
        (sc.max_x, sc.max_y) = (200.0, 600.0);
        let rect = Rect::new(10.0, 0.0, 100.0, 200.0);
        let props = ScrollProps {
            x: true,
            y: true,
            ..ScrollProps::default()
        };
        let [x, y] = bars(rect, &sc, props, &tb, None, false);
        let (x, y) = (x.unwrap(), y.unwrap());
        assert_eq!(y.track.right(), rect.right() - tb.inset);
        assert_eq!(x.track.x, rect.x + tb.inset);
        let [x, y] = bars(rect, &sc, props, &tb, None, true);
        let (x, y) = (x.unwrap(), y.unwrap());
        assert_eq!(y.track.x, rect.x + tb.inset);
        // The horizontal bar keeps clear of the vertical one, which is now at its start.
        assert!(x.track.x >= y.track.right());
        assert_eq!(x.track.right(), rect.right() - tb.inset);
    }

    #[test]
    fn rubber_band_is_monotonic_bounded_and_invertible() {
        let dim = 400.0;
        assert_eq!(rubber_band(0.0, dim), 0.0);
        assert_eq!(rubber_band(f64::NAN, dim), 0.0);
        assert_eq!(rubber_band(50.0, 0.0), 0.0);
        let d1 = rubber_band(40.0, dim);
        let d2 = rubber_band(120.0, dim);
        let d3 = rubber_band(10_000.0, dim);
        assert!(d1 > 0.0 && d2 > d1 && d3 > d2 && d3 < dim);
        assert!((rubber_band(-80.0, dim) + rubber_band(80.0, dim)).abs() < 1e-9);
        assert!((unrubber_band(d2, dim) - 120.0).abs() < 1e-6);
        assert!((unrubber_band(-d1, dim) + 40.0).abs() < 1e-6);
    }

    #[test]
    fn snap_offset_rounds_to_nearest_detent_within_bounds() {
        assert_eq!(snap_offset(45.0, 100.0, 500.0), 0.0);
        assert_eq!(snap_offset(55.0, 100.0, 500.0), 100.0);
        assert_eq!(snap_offset(480.0, 100.0, 450.0), 450.0);
        assert_eq!(snap_offset(137.0, 0.0, 500.0), 137.0);
    }

    #[test]
    fn hovered_bar_width_eases_between_rest_and_active() {
        let tb = crate::Theme::light().scrollbar;
        let mut sc = Scroll::new(false);
        sc.view = (100.0, 200.0);
        sc.content = (100.0, 800.0);
        sc.max_y = 600.0;
        let rect = Rect::new(0.0, 0.0, 100.0, 200.0);
        let props = ScrollProps {
            y: true,
            ..ScrollProps::default()
        };
        let rest = bars(rect, &sc, props, &tb, None, false)[1].unwrap().thumb.w;
        let mid = bars(rect, &sc, props, &tb, Some((Axis::Y, 0.5)), false)[1]
            .unwrap()
            .thumb
            .w;
        let full = bars(rect, &sc, props, &tb, Some((Axis::Y, 1.0)), false)[1]
            .unwrap()
            .thumb
            .w;
        assert_eq!(rest, tb.width);
        assert_eq!(full, tb.width_active);
        assert!(mid > rest && mid < full);
    }
}
