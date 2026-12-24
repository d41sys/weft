//! [`Mask`]: content seen through a soft window, a circle that fades at its edge (that may follow
//! the pointer) or a fade along a line.

use weft::{BlendMode, Color, Cx, El, Key, el};

use crate::effects::{FxPointer, PointerGet, track_pointer};
use crate::look::snappy;

/// The window a [`Mask`] shows its content through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaskShape {
    /// A circle of [`Mask::radius`] round [`Mask::at`], solid in the middle and fading over the
    /// outer [`Mask::feather`] of its radius.
    Radial,
    /// A fade along a line at `angle` degrees clockwise from up (0 to the top, 90 to the right):
    /// solid until `from` of the way along it, gone by `to` (both `0.0..=1.0`).
    Linear {
        /// The direction the content fades toward, in degrees clockwise from up.
        angle: f32,
        /// Where along the line the fade starts.
        from: f32,
        /// Where along the line the content is gone.
        to: f32,
    },
}

/// The stops of a radial mask whose gradient reaches `reach` px: solid out to the part of
/// `radius` px that is not feathered (`feather` `0.0..=1.0` of it), clear from `radius` on.
pub fn mask_stops(radius: f32, feather: f32, reach: f32) -> [(f32, f32); 2] {
    let reach = reach.max(0.01);
    let outer = (radius.max(0.0) / reach).clamp(0.0, 1.0);
    let inner = outer * (1.0 - feather.clamp(0.0, 1.0));
    [(inner, 1.0), (outer.max(inner + 1e-4).min(1.0), 0.0)]
}

/// Content seen through a soft window: a circle round a point that fades at
/// its edge ([`MaskShape::Radial`]), which may follow the pointer ([`Mask::follow`]), or a fade
/// along a line ([`MaskShape::Linear`]). What is outside the window is not drawn, so the
/// surface behind shows through.
///
/// The mask is drawn at the size it is given (`width` × `height`); the content fills it. With
/// [`Mask::follow`], zones over the content tell a bound [`FxPointer`] where the pointer is and
/// the circle moves there on a spring; while the pointer is away it rests at [`Mask::at`].
pub struct Mask<S> {
    key: Key,
    content: El<S>,
    shape: MaskShape,
    width: f32,
    height: f32,
    at: (f32, f32),
    radius: f32,
    feather: f32,
    pointer: Option<(FxPointer, PointerGet<S>)>,
}

impl<S: 'static> Mask<S> {
    /// `content` seen through a circle, `width` × `height` px.
    pub fn radial(key: impl Into<Key>, width: f32, height: f32, content: El<S>) -> Mask<S> {
        Mask::new(key.into(), width, height, content, MaskShape::Radial)
    }

    /// `content` that fades toward `angle` degrees clockwise from up, `width` × `height` px:
    /// solid for the first half of the way, gone at the end (see [`Mask::fade`]).
    pub fn linear(
        key: impl Into<Key>,
        width: f32,
        height: f32,
        angle: f32,
        content: El<S>,
    ) -> Mask<S> {
        let shape = MaskShape::Linear {
            angle,
            from: 0.5,
            to: 1.0,
        };
        Mask::new(key.into(), width, height, content, shape)
    }

    fn new(key: Key, width: f32, height: f32, content: El<S>, shape: MaskShape) -> Mask<S> {
        Mask {
            key,
            content,
            shape,
            width: width.max(1.0),
            height: height.max(1.0),
            at: (0.5, 0.5),
            radius: width.min(height).max(1.0) * 0.5,
            feather: 1.0,
            pointer: None,
        }
    }

    /// The middle of the circle, as fractions of the mask (`(0.5, 0.0)` is the middle of the
    /// top edge; default the middle).
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.at = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        self
    }

    /// The radius of the circle in logical px (default half the shorter side).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = px.max(0.0);
        self
    }

    /// How much of the radius the edge fades over, `0` (a sharp circle) to `100` (a soft fade
    /// from the middle, the default).
    pub fn feather(mut self, percent: f32) -> Self {
        self.feather = (percent / 100.0).clamp(0.0, 1.0);
        self
    }

    /// For a linear mask: solid until `from` of the way along its line, gone by `to`.
    pub fn fade(mut self, from: f32, to: f32) -> Self {
        if let MaskShape::Linear { angle, .. } = self.shape {
            let from = from.clamp(0.0, 1.0);
            self.shape = MaskShape::Linear {
                angle,
                from,
                to: to.clamp(from, 1.0),
            };
        }
        self
    }

    /// The circle follows the pointer that `get` finds in the state.
    pub fn follow(mut self, pointer: &FxPointer, get: PointerGet<S>) -> Self {
        self.pointer = Some((*pointer, get));
        self
    }

    /// Builds the masked content.
    pub fn build(self, cx: &Cx) -> El<S> {
        let k = self.key.as_str().to_owned();
        let (w, h) = (self.width, self.height);
        let window = match self.shape {
            MaskShape::Radial => {
                let (fx, fy) = self.pointer.and_then(|(p, _)| p.at()).unwrap_or(self.at);
                let (x, y) = (fx * w, fy * h);
                // A square round the point that covers every corner of the mask: what is
                // outside the window must be drawn over too, as clear.
                let half = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
                    .iter()
                    .map(|&(px, py): &(f32, f32)| (px - x).hypot(py - y))
                    .fold(1.0_f32, f32::max);
                let reach = half * std::f32::consts::SQRT_2;
                let [(inner, _), (outer, _)] = mask_stops(self.radius, self.feather, reach);
                el().key(format!("{k}:window"))
                    .absolute()
                    .left(x - half)
                    .top(y - half)
                    .size(half * 2.0, half * 2.0)
                    .radial_gradient([
                        (0.0, Color::WHITE),
                        (inner, Color::WHITE),
                        (outer, Color::TRANSPARENT),
                        (1.0, Color::TRANSPARENT),
                    ])
                    .blend(BlendMode::DestinationIn)
                    .ignore_pointer()
                    .animate(snappy(cx.theme()))
            }
            MaskShape::Linear { angle, from, to } => el()
                .key(format!("{k}:window"))
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(w, h)
                .linear_gradient(
                    angle,
                    [
                        (0.0, Color::WHITE),
                        (from, Color::WHITE),
                        (to.max(from + 1e-4), Color::TRANSPARENT),
                        (1.0, Color::TRANSPARENT),
                    ],
                )
                .blend(BlendMode::DestinationIn)
                .ignore_pointer(),
        };
        // The content and the window are drawn in a layer of their own (an opacity a hair under
        // one makes it), so that the window takes away from the content alone and not from
        // what is behind the mask.
        let mut out = el()
            .key(self.key)
            .size(w, h)
            .clip()
            .opacity(0.999)
            .child(self.content.w(w).h(h))
            .child(window);
        if let Some((_, get)) = self.pointer {
            out = track_pointer(out, get);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_solid_inside_the_feather_and_clear_from_the_radius() {
        let [(inner, a), (outer, b)] = mask_stops(50.0, 0.5, 100.0);
        assert_eq!((inner, a, outer, b), (0.25, 1.0, 0.5, 0.0));
        let [(inner, _), (outer, _)] = mask_stops(50.0, 0.0, 100.0);
        assert!(outer > inner && outer - inner < 0.001, "a sharp edge");
        let [(_, _), (outer, _)] = mask_stops(500.0, 1.0, 100.0);
        assert_eq!(outer, 1.0, "never past the gradient's reach");
    }
}
