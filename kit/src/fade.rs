//! [`Fade`]: an edge of a box that dissolves into the surface behind it.

use weft::{Color, Cx, El, el};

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

/// An overlay along one edge of a box that goes from the colour of the surface behind (the
/// page by default) to clear (Once UI's `Fade`): content scrolled under it dissolves instead of
/// being cut. Put it in a box that clips; it lies over its edge, `size` px deep, and takes no
/// presses. A blur ([`Fade::blur`]) also softens what shows through it.
pub struct Fade {
    edge: FadeEdge,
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
            size: 48.0,
            base: None,
            blur: 0.0,
            radius: 0.0,
        }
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
        let mut out = el().absolute().a11y_hidden(true).linear_gradient(
            edge.angle(),
            [
                (0.0, base),
                (0.55, base.with_alpha(base.a * 0.55)),
                (1.0, base.with_alpha(0.0)),
            ],
        );
        out = match edge {
            FadeEdge::Top => out
                .left(0.0)
                .right(0.0)
                .top(0.0)
                .h(self.size)
                .radius_corners([r, r, 0.0, 0.0]),
            FadeEdge::Bottom => out
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .h(self.size)
                .radius_corners([0.0, 0.0, r, r]),
            FadeEdge::Start => out
                .left(0.0)
                .top(0.0)
                .bottom(0.0)
                .w(self.size)
                .radius_corners([r, 0.0, 0.0, r]),
            FadeEdge::End => out
                .right(0.0)
                .top(0.0)
                .bottom(0.0)
                .w(self.size)
                .radius_corners([0.0, r, r, 0.0]),
        };
        if self.blur > 0.0 {
            out = out.backdrop_blur(self.blur);
        }
        out
    }
}
