//! [`TiltFx`]: content that leans toward the pointer, with a glare where the light catches it.

use std::rc::Rc;

use weft::{Act, Color, Cx, El, Key, el};

use super::clock::{FxPointer, PointerGet, Press, fill_parent, pointer_zones};
use crate::look::gentle;

/// The lean of a tilted element with the pointer at `(x, y)` (`0.0..=1.0` over its box) and a
/// `strength` of 1 for the default lean: `(dx, dy, sx, sy)`, a shift in px toward the pointer
/// and the horizontal and vertical scale that foreshortens the side turned away. At rest (no
/// pointer) it is `(0, 0, 1, 1)`.
pub fn tilt_pose(at: Option<(f32, f32)>, strength: f32) -> (f32, f32, f32, f32) {
    let Some((x, y)) = at else {
        return (0.0, 0.0, 1.0, 1.0);
    };
    let nx = (x.clamp(0.0, 1.0) - 0.5) * 2.0;
    let ny = (y.clamp(0.0, 1.0) - 0.5) * 2.0;
    let s = strength.clamp(0.0, 3.0);
    (
        nx * 5.0 * s,
        ny * 5.0 * s,
        1.0 - 0.025 * s * nx.abs(),
        1.0 - 0.025 * s * ny.abs(),
    )
}

/// Content that leans toward the pointer in 3D (Once UI's `TiltFx`): it shifts and foreshortens
/// toward where the pointer is, and a glare follows it. Bind it to
/// an [`FxPointer`] in the state; the view runs again only when the pointer crosses into another
/// of the effect's zones, and the lean moves there on the theme's gentle spring.
///
/// The zones lie over the content, so the content takes no pointer of its own while it is
/// tilted: make the whole card pressable with `on_press`. Keyboard focus is untouched. Under
/// reduced motion it does not lean; the glare still follows the pointer.
pub struct TiltFx<S> {
    key: Key,
    content: El<S>,
    pointer: FxPointer,
    get: Option<PointerGet<S>>,
    strength: f32,
    glare: bool,
    radius: Option<f32>,
    press: Option<Press<S>>,
}

impl<S: 'static> TiltFx<S> {
    /// Tilts `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> TiltFx<S> {
        TiltFx {
            key: key.into(),
            content,
            pointer: FxPointer::new(),
            get: None,
            strength: 1.0,
            glare: true,
            radius: None,
            press: None,
        }
    }

    /// Follows the pointer `get` finds in the state. Unbound, it stays at rest.
    pub fn bind(mut self, pointer: &FxPointer, get: PointerGet<S>) -> Self {
        self.pointer = *pointer;
        self.get = Some(get);
        self
    }

    /// How far it leans, 1 by default (`0.0..=3.0`).
    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = strength.clamp(0.0, 3.0);
        self
    }

    /// Whether a glare follows the pointer (default `true`).
    pub fn glare(mut self, on: bool) -> Self {
        self.glare = on;
        self
    }

    /// The corner radius of the content, so the glare follows its shape (default the
    /// theme's large radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(px.max(0.0));
        self
    }

    /// Runs on a press anywhere on it.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.press = Some(Rc::new(f));
        self
    }

    /// Builds the tilted content.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let radius = self.radius.unwrap_or(t.radii.large);
        let at = self.pointer.at();
        let (dx, dy, sx, sy) = if cx.reduced_motion() {
            tilt_pose(None, 0.0)
        } else {
            tilt_pose(at, self.strength)
        };
        let mut card = el()
            .key(format!("{}:card", self.key))
            .radius(radius)
            .translate(dx, dy)
            .scale_xy(sx, sy)
            .animate(gentle(t))
            .child(self.content);
        if self.glare {
            let (gx, gy) = at.unwrap_or((0.5, 0.0));
            card = card.child(
                fill_parent()
                    .key(format!("{}:glare", self.key))
                    .radius(radius)
                    .clip()
                    .opacity(if at.is_some() { 1.0 } else { 0.0 })
                    .animate(gentle(t))
                    .radial_gradient_at(
                        gx,
                        gy,
                        [
                            (0.0, Color::WHITE.with_alpha(0.22)),
                            (0.45, Color::WHITE.with_alpha(0.05)),
                            (1.0, Color::TRANSPARENT),
                        ],
                    ),
            );
        }
        let k = self.key.as_str().to_owned();
        let mut out = el().key(self.key).child(card);
        if let Some(get) = self.get {
            out = out.child(pointer_zones(&k, get, self.press));
        } else if let Some(p) = self.press {
            out = out.on_press_with(move |s, a| p(s, a));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_leans_toward_the_pointer_and_rests_without_one() {
        assert_eq!(tilt_pose(None, 1.0), (0.0, 0.0, 1.0, 1.0));
        assert_eq!(tilt_pose(Some((0.5, 0.5)), 1.0), (0.0, 0.0, 1.0, 1.0));
        let (dx, dy, sx, sy) = tilt_pose(Some((1.0, 0.0)), 1.0);
        assert!(dx > 0.0 && dy < 0.0, "toward the top right");
        assert!(sx < 1.0 && sy < 1.0, "foreshortened");
        let (dx2, ..) = tilt_pose(Some((1.0, 0.0)), 2.0);
        assert!(dx2 > dx, "stronger leans further");
        assert_eq!(tilt_pose(Some((0.9, 0.1)), 0.0), (0.0, 0.0, 1.0, 1.0));
    }
}
