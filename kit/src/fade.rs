//! [`Fade`] and [`ScrollShadow`]: edge masks that dissolve scrolled content into the surface behind.

use weft::{Color, Cx, El, Key, ScrollState, el};

use crate::look::quick;

/// The edge a [`Fade`] sits on; it fades toward the opposite one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FadeEdge {
    /// The top edge, fading downward.
    Top,
    /// The bottom edge, fading upward.
    #[default]
    Bottom,
    /// The leading edge, fading toward the trailing one.
    Start,
    /// The trailing edge, fading toward the leading one.
    End,
}

impl FadeEdge {
    /// The angle of the gradient, degrees clockwise from up, from the solid edge to the clear
    /// one, in a layout that runs left to right.
    pub fn angle(self) -> f32 {
        match self {
            FadeEdge::Top => 180.0,
            FadeEdge::Bottom => 0.0,
            FadeEdge::Start => 90.0,
            FadeEdge::End => 270.0,
        }
    }
}

/// Visual style of a [`Fade`] or [`ScrollShadow`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FadeStyle {
    /// Smooth gradient from the surface colour to transparent (default).
    #[default]
    Solid,
    /// Deeper eased cubic scrim for legible text/controls over imagery or dense content.
    Scrim,
    /// Crisp 1 px hairline rule at the edge with a subtle soft gradient wash behind it.
    Hairline,
    /// Multi-band progressive backdrop blur stepping from crisp blur at the edge to clear inward,
    /// paired with a gentle surface wash.
    ProgressiveBlur,
}

/// An overlay along one edge of a box that goes from the colour of the surface behind (the
/// page by default) to clear: content scrolled under it dissolves instead of
/// being cut. Put it in a box that clips; it lies over its edge, `size` px deep, and takes no
/// presses. A blur ([`Fade::blur`]) or [`FadeStyle::ProgressiveBlur`] also softens what shows
/// through it.
pub struct Fade {
    edge: FadeEdge,
    style: FadeStyle,
    size: f32,
    base: Option<Color>,
    blur: f32,
    radius: f32,
}

impl Fade {
    /// A fade 48 px deep on `edge`.
    pub fn new(edge: FadeEdge) -> Fade {
        Fade {
            edge,
            style: FadeStyle::Solid,
            size: 48.0,
            base: None,
            blur: 0.0,
            radius: 0.0,
        }
    }

    /// Sets the fade style ([`FadeStyle::Solid`] by default).
    pub fn style(mut self, style: FadeStyle) -> Self {
        self.style = style;
        self
    }

    /// How deep the fade is, px.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(1.0);
        self
    }

    /// The colour it fades from: the surface behind the box (the page's when `None`).
    pub fn base(mut self, color: Color) -> Self {
        self.base = Some(color);
        self
    }

    /// Blurs what shows through, px.
    pub fn blur(mut self, px: f32) -> Self {
        self.blur = px.max(0.0);
        self
    }

    /// Rounds the corners at its edge to match the box, px.
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = px.max(0.0);
        self
    }

    /// Builds the overlay.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let base = self.base.unwrap_or(t.colors.page);
        let rtl = cx.direction() == Some(weft::Direction::Rtl);
        let edge = match (self.edge, rtl) {
            (FadeEdge::Start, true) => FadeEdge::End,
            (FadeEdge::End, true) => FadeEdge::Start,
            (e, _) => e,
        };
        let r = self.radius;
        let place = |mut e: El<S>, depth: f32| -> El<S> {
            e = e.absolute().ignore_pointer().a11y_hidden(true);
            match edge {
                FadeEdge::Top => e
                    .left(0.0)
                    .right(0.0)
                    .top(0.0)
                    .h(depth)
                    .radius_corners([r, r, 0.0, 0.0]),
                FadeEdge::Bottom => e
                    .left(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .h(depth)
                    .radius_corners([0.0, 0.0, r, r]),
                FadeEdge::Start => e
                    .left(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .w(depth)
                    .radius_corners([r, 0.0, 0.0, r]),
                FadeEdge::End => e
                    .right(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .w(depth)
                    .radius_corners([0.0, r, r, 0.0]),
            }
        };
        match self.style {
            FadeStyle::Solid => {
                let mut out = place(
                    el().linear_gradient(
                        edge.angle(),
                        [
                            (0.0, base),
                            (0.55, base.with_alpha(base.a * 0.55)),
                            (1.0, base.with_alpha(0.0)),
                        ],
                    ),
                    self.size,
                );
                if self.blur > 0.0 {
                    out = out.backdrop_blur(self.blur);
                }
                out
            }
            FadeStyle::Scrim => {
                let scrim = self.base.unwrap_or_else(|| {
                    Color::BLACK.with_alpha(if t.scheme.is_dark() { 0.78 } else { 0.58 })
                });
                let mut out = place(
                    el().linear_gradient(
                        edge.angle(),
                        [
                            (0.0, scrim),
                            (0.28, scrim.with_alpha(scrim.a * 0.72)),
                            (0.6, scrim.with_alpha(scrim.a * 0.28)),
                            (0.85, scrim.with_alpha(scrim.a * 0.07)),
                            (1.0, scrim.with_alpha(0.0)),
                        ],
                    ),
                    self.size,
                );
                if self.blur > 0.0 {
                    out = out.backdrop_blur(self.blur);
                }
                out
            }
            FadeStyle::Hairline => {
                let line = match edge {
                    FadeEdge::Top => el().absolute().left(0.0).right(0.0).top(0.0).h(1.0),
                    FadeEdge::Bottom => el().absolute().left(0.0).right(0.0).bottom(0.0).h(1.0),
                    FadeEdge::Start => el().absolute().left(0.0).top(0.0).bottom(0.0).w(1.0),
                    FadeEdge::End => el().absolute().right(0.0).top(0.0).bottom(0.0).w(1.0),
                }
                .fill(t.colors.line)
                .ignore_pointer()
                .a11y_hidden(true);
                let mut out = place(
                    el().linear_gradient(
                        edge.angle(),
                        [
                            (0.0, base.with_alpha(base.a * 0.78)),
                            (0.5, base.with_alpha(base.a * 0.25)),
                            (1.0, base.with_alpha(0.0)),
                        ],
                    ),
                    self.size.min(24.0),
                )
                .child(line);
                if self.blur > 0.0 {
                    out = out.backdrop_blur(self.blur);
                }
                out
            }
            FadeStyle::ProgressiveBlur => {
                let peak = if self.blur > 0.0 { self.blur } else { 12.0 };
                let reduce = cx.reduce_transparency();
                let mut host = place(el(), self.size);
                if !reduce {
                    // Three overlapping bands stepping blur downward from the edge inward.
                    for (frac, sigma) in [(1.0, peak * 0.25), (0.66, peak * 0.5), (0.36, peak)] {
                        host = host
                            .child(place(el(), (self.size * frac).max(1.0)).backdrop_blur(sigma));
                    }
                }
                host.child(place(
                    el().linear_gradient(
                        edge.angle(),
                        [
                            (
                                0.0,
                                base.with_alpha(if reduce { base.a } else { base.a * 0.72 }),
                            ),
                            (
                                0.55,
                                base.with_alpha(if reduce { base.a * 0.55 } else { base.a * 0.28 }),
                            ),
                            (1.0, base.with_alpha(0.0)),
                        ],
                    ),
                    self.size,
                ))
            }
        }
    }

    /// Paired top and bottom fades inside a click-through container overlay.
    pub fn vertical<S>(cx: &Cx, size: f32, style: FadeStyle, base: Option<Color>) -> El<S> {
        let make = |edge| {
            let mut f = Fade::new(edge).size(size).style(style);
            if let Some(c) = base {
                f = f.base(c);
            }
            f.build::<S>(cx)
        };
        el().absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .ignore_pointer()
            .a11y_hidden(true)
            .child(make(FadeEdge::Top))
            .child(make(FadeEdge::Bottom))
    }

    /// Paired start and end fades inside a click-through container overlay.
    pub fn horizontal<S>(cx: &Cx, size: f32, style: FadeStyle, base: Option<Color>) -> El<S> {
        let make = |edge| {
            let mut f = Fade::new(edge).size(size).style(style);
            if let Some(c) = base {
                f = f.base(c);
            }
            f.build::<S>(cx)
        };
        el().absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .ignore_pointer()
            .a11y_hidden(true)
            .child(make(FadeEdge::Start))
            .child(make(FadeEdge::End))
    }

    /// All four edges faded inside a click-through container overlay.
    pub fn vignette<S>(cx: &Cx, size: f32, style: FadeStyle, base: Option<Color>) -> El<S> {
        let make = |edge| {
            let mut f = Fade::new(edge).size(size).style(style);
            if let Some(c) = base {
                f = f.base(c);
            }
            f.build::<S>(cx)
        };
        el().absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .ignore_pointer()
            .a11y_hidden(true)
            .child(make(FadeEdge::Top))
            .child(make(FadeEdge::Bottom))
            .child(make(FadeEdge::Start))
            .child(make(FadeEdge::End))
    }
}

/// Returns `(start_alpha, end_alpha)` in `0.0..=1.0` ramping smoothly over `ramp_px` of scroll
/// distance past each edge.
pub fn scroll_shadow_strength(state: ScrollState, horizontal: bool, ramp_px: f32) -> (f32, f32) {
    let (offset, view, content) = if horizontal {
        (state.offset.x, state.viewport.w, state.content.w)
    } else {
        (state.offset.y, state.viewport.h, state.content.h)
    };
    if !offset.is_finite()
        || !view.is_finite()
        || !content.is_finite()
        || view <= 0.0
        || content <= view + 0.5
    {
        return (0.0, 0.0);
    }
    let ramp = ramp_px.max(1.0);
    let start = (offset / ramp).clamp(0.0, 1.0);
    let end = ((content - (offset + view)) / ramp).clamp(0.0, 1.0);
    (start, end)
}

/// Returns `(has_start, has_end)` indicating whether more scrollable content exists past the
/// leading edge (top/start) or trailing edge (bottom/end) for `state`.
pub fn scroll_shadow_edges(state: ScrollState, horizontal: bool) -> (bool, bool) {
    let (offset, view, content) = if horizontal {
        (state.offset.x, state.viewport.w, state.content.w)
    } else {
        (state.offset.y, state.viewport.h, state.content.h)
    };
    if !offset.is_finite()
        || !view.is_finite()
        || !content.is_finite()
        || view <= 0.0
        || content <= view + 0.5
    {
        return (false, false);
    }
    let has_start = offset > 0.5;
    let has_end = offset + view < content - 0.5;
    (has_start, has_end)
}

/// Reactive edge shadows for a scrollable container.
///
/// Overlays click-through [`Fade`] strips on both edges of the scroll axis (top/bottom by default,
/// or start/end when [`ScrollShadow::horizontal`] is set) that smoothly fade in and out as
/// content overflows past each edge. Drives zero frames at rest.
pub struct ScrollShadow {
    key: Key,
    state: Option<ScrollState>,
    target: Option<Key>,
    horizontal: bool,
    both: bool,
    proportional: bool,
    style: FadeStyle,
    size: f32,
    base: Option<Color>,
    blur: f32,
    radius: f32,
}

impl ScrollShadow {
    /// Creates reactive scroll shadows from an explicit [`ScrollState`].
    pub fn new(key: impl Into<Key>, state: ScrollState) -> ScrollShadow {
        ScrollShadow {
            key: key.into(),
            state: Some(state),
            target: None,
            horizontal: false,
            both: false,
            proportional: false,
            style: FadeStyle::Solid,
            size: 36.0,
            base: None,
            blur: 0.0,
            radius: 0.0,
        }
    }

    /// Creates reactive scroll shadows bound automatically to the keyed scroll container `target`
    /// via [`Cx::scroll`].
    pub fn for_scroll(key: impl Into<Key>, target: impl Into<Key>) -> ScrollShadow {
        ScrollShadow {
            key: key.into(),
            state: None,
            target: Some(target.into()),
            horizontal: false,
            both: false,
            proportional: false,
            style: FadeStyle::Solid,
            size: 36.0,
            base: None,
            blur: 0.0,
            radius: 0.0,
        }
    }

    /// Tracks the horizontal scroll axis (start/end edges) instead of vertical (top/bottom).
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self.both = false;
        self
    }

    /// Tracks both vertical and horizontal scroll overflow simultaneously (all 4 edges).
    pub fn both(mut self) -> Self {
        self.both = true;
        self
    }

    /// Ramps each edge's opacity smoothly with scroll distance (over 24 px) instead of binary
    /// on/off transitions.
    pub fn proportional(mut self, on: bool) -> Self {
        self.proportional = on;
        self
    }

    /// Sets the visual fade style ([`FadeStyle::Solid`] by default).
    pub fn style(mut self, style: FadeStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets the depth of each edge shadow in logical px (default `36.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = if px.is_finite() { px.max(1.0) } else { 36.0 };
        self
    }

    /// Sets the surface colour the shadows dissolve into (defaults to the theme's page surface).
    pub fn base(mut self, color: Color) -> Self {
        self.base = Some(color);
        self
    }

    /// Adds a subtle backdrop blur behind each active edge fade, in logical px.
    pub fn blur(mut self, px: f32) -> Self {
        self.blur = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    /// Rounds the outer corners of the edge fades to match the parent container radius.
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    /// Builds the click-through overlay element. Place it as a sibling over the scroll view inside
    /// a clipping container.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let state = self
            .state
            .or_else(|| self.target.as_ref().and_then(|k| cx.scroll(k.as_str())));
        let alpha_pair = |horiz: bool| -> (f32, f32) {
            match state {
                None => (0.0, 0.0),
                Some(st) if self.proportional => scroll_shadow_strength(st, horiz, 24.0),
                Some(st) => {
                    let (a, b) = scroll_shadow_edges(st, horiz);
                    (if a { 1.0 } else { 0.0 }, if b { 1.0 } else { 0.0 })
                }
            }
        };
        let k = self.key.as_str().to_owned();
        let make = |suffix: &str, edge: FadeEdge, alpha: f32| {
            let mut f = Fade::new(edge)
                .style(self.style)
                .size(self.size)
                .blur(self.blur)
                .radius(self.radius);
            if let Some(c) = self.base {
                f = f.base(c);
            }
            let e = f.build::<S>(cx).key(format!("{k}:{suffix}")).opacity(alpha);
            if self.proportional {
                e
            } else {
                e.animate(quick(t))
            }
        };
        let mut root = el()
            .key(self.key)
            .absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .ignore_pointer()
            .a11y_hidden(true);
        if self.both {
            let (top, bottom) = alpha_pair(false);
            let (start, end) = alpha_pair(true);
            root = root
                .child(make("top", FadeEdge::Top, top))
                .child(make("bottom", FadeEdge::Bottom, bottom))
                .child(make("start", FadeEdge::Start, start))
                .child(make("end", FadeEdge::End, end));
        } else {
            let (has_start, has_end) = alpha_pair(self.horizontal);
            let (start_edge, end_edge) = if self.horizontal {
                (FadeEdge::Start, FadeEdge::End)
            } else {
                (FadeEdge::Top, FadeEdge::Bottom)
            };
            root = root
                .child(make("start", start_edge, has_start))
                .child(make("end", end_edge, has_end));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weft::{Point, Size};

    fn state(ox: f32, oy: f32, cw: f32, ch: f32, vw: f32, vh: f32) -> ScrollState {
        ScrollState {
            offset: Point::new(ox, oy),
            content: Size::new(cw, ch),
            viewport: Size::new(vw, vh),
            at_end: false,
        }
    }

    #[test]
    fn scroll_shadow_edges_tracks_overflow_at_both_ends() {
        // No overflow -> neither edge active.
        assert_eq!(
            scroll_shadow_edges(state(0.0, 0.0, 200.0, 100.0, 200.0, 100.0), false),
            (false, false)
        );
        // At top with overflow -> only bottom active.
        assert_eq!(
            scroll_shadow_edges(state(0.0, 0.0, 200.0, 400.0, 200.0, 100.0), false),
            (false, true)
        );
        // In the middle -> both active.
        assert_eq!(
            scroll_shadow_edges(state(0.0, 120.0, 200.0, 400.0, 200.0, 100.0), false),
            (true, true)
        );
        // At bottom -> only top active.
        assert_eq!(
            scroll_shadow_edges(state(0.0, 300.0, 200.0, 400.0, 200.0, 100.0), false),
            (true, false)
        );
        // Horizontal axis tracks x offset and width.
        assert_eq!(
            scroll_shadow_edges(state(50.0, 0.0, 500.0, 100.0, 200.0, 100.0), true),
            (true, true)
        );
        // Non-finite inputs return false safely.
        assert_eq!(
            scroll_shadow_edges(state(f32::NAN, 0.0, 500.0, 100.0, 200.0, 100.0), true),
            (false, false)
        );
    }

    #[test]
    fn scroll_shadow_strength_ramps_proportionally() {
        let (a, b) =
            scroll_shadow_strength(state(0.0, 12.0, 200.0, 400.0, 200.0, 100.0), false, 24.0);
        assert!((a - 0.5).abs() < 1e-4 && (b - 1.0).abs() < 1e-4);
        let (a, b) =
            scroll_shadow_strength(state(0.0, 294.0, 200.0, 400.0, 200.0, 100.0), false, 24.0);
        assert!((a - 1.0).abs() < 1e-4 && (b - 0.25).abs() < 1e-4);
    }
}
