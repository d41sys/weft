//! [`TiltCard`] and [`TiltFx`]: interactive 3D perspective tilt cards with cursor-tracking
//! circular spotlight and glare.

use std::rc::Rc;

use weft::{Act, Color, Cx, El, Key, el, motion::Motion};

use super::clock::{FxPointer, PointerGet, Press, fill_parent, track_pointer};
use crate::look::gentle;

/// Default perspective viewing distance in logical px (matches CSS `perspective(1200px)`).
const DEFAULT_PERSPECTIVE: f32 = 1200.0;

/// Direction a [`TiltCard`] tilts relative to the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TiltEffect {
    /// Tilts away from the pointer (default).
    #[default]
    Evade,
    /// Tilts toward the pointer.
    Gravitate,
}

/// Continuous pointer state for a [`TiltCard`]. Keep one in the app state and bind the card to
/// it via [`TiltCard::bind`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltCardModel {
    hovered: bool,
    pos: (f32, f32),
}

impl Default for TiltCardModel {
    fn default() -> TiltCardModel {
        TiltCardModel {
            hovered: false,
            pos: (0.5, 0.5),
        }
    }
}

impl TiltCardModel {
    /// Creates an idle model with the spotlight parked at the centre `(0.5, 0.5)`.
    pub fn new() -> TiltCardModel {
        TiltCardModel::default()
    }

    /// Whether the pointer is currently over the card.
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Last normalized pointer position `(0.0..=1.0, 0.0..=1.0)` over the card.
    pub fn position(&self) -> (f32, f32) {
        self.pos
    }

    /// Marks the pointer as having entered the card.
    pub fn enter(&mut self) {
        self.hovered = true;
    }

    /// Marks the pointer as having left the card, keeping the last spotlight position while its
    /// opacity fades out.
    pub fn leave(&mut self) {
        self.hovered = false;
    }

    /// Updates the pointer position in normalized `(0.0..=1.0, 0.0..=1.0)` card coordinates.
    pub fn set_pointer(&mut self, fx: f32, fy: f32) {
        self.hovered = true;
        self.pos = (
            if fx.is_finite() {
                fx.clamp(0.0, 1.0)
            } else {
                0.5
            },
            if fy.is_finite() {
                fy.clamp(0.0, 1.0)
            } else {
                0.5
            },
        );
    }

    /// Computes `(rotate_x, rotate_y)` in degrees for `tilt_limit` and `effect`.
    /// Returns `(0.0, 0.0)` while not hovered.
    pub fn angles(&self, tilt_limit: f32, effect: TiltEffect) -> (f32, f32) {
        if !self.hovered || !tilt_limit.is_finite() {
            return (0.0, 0.0);
        }
        let limit = tilt_limit.clamp(0.0, 60.0);
        let dir = match effect {
            TiltEffect::Evade => -1.0,
            TiltEffect::Gravitate => 1.0,
        };
        let (px, py) = self.pos;
        let rot_x = (py - 0.5) * (limit * 2.0) * dir;
        let rot_y = (px - 0.5) * -(limit * 2.0) * dir;
        (rot_x, rot_y)
    }
}

/// Interactive 3D perspective tilt card with a cursor-tracking circular spotlight.
///
/// Tilts smoothly in true 3D (`perspective`, `rotate_x`, `rotate_y`, hover `scale`) as the
/// pointer moves across the card, and overlays a click-through circular radial spotlight that
/// follows the cursor without blocking interactive children inside the card.
///
/// Under reduced motion the 3D tilt and scale stay at rest while the spotlight still fades
/// gently.
pub struct TiltCard<S> {
    key: Key,
    content: El<S>,
    model: TiltCardModel,
    get: Option<fn(&mut S) -> &mut TiltCardModel>,
    tilt_limit: f32,
    scale: f32,
    perspective: f32,
    effect: TiltEffect,
    spotlight: bool,
    radius: Option<f32>,
    motion: Option<Motion>,
}

impl<S: 'static> TiltCard<S> {
    /// Creates a `TiltCard` wrapping `content` with defaults `tilt_limit = 15°`, `scale = 1.05`,
    /// `perspective = 1200 px`, `effect = TiltEffect::Evade`, and `spotlight = true`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> TiltCard<S> {
        TiltCard {
            key: key.into(),
            content,
            model: TiltCardModel::new(),
            get: None,
            tilt_limit: 15.0,
            scale: 1.05,
            perspective: DEFAULT_PERSPECTIVE,
            effect: TiltEffect::Evade,
            spotlight: true,
            radius: None,
            motion: None,
        }
    }

    /// Binds this card to a [`TiltCardModel`] in application state. Unbound, it stays at rest.
    pub fn bind(mut self, model: &TiltCardModel, get: fn(&mut S) -> &mut TiltCardModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Maximum tilt angle in degrees (default `15.0`, clamped to `0.0..=60.0`).
    pub fn tilt_limit(mut self, degrees: f32) -> Self {
        self.tilt_limit = if degrees.is_finite() {
            degrees.clamp(0.0, 60.0)
        } else {
            15.0
        };
        self
    }

    /// Hover scale factor (default `1.05`, clamped to `0.5..=2.0`).
    pub fn scale(mut self, factor: f32) -> Self {
        self.scale = if factor.is_finite() {
            factor.clamp(0.5, 2.0)
        } else {
            1.05
        };
        self
    }

    /// Perspective viewing distance in logical px (default `1200.0`).
    pub fn perspective(mut self, px: f32) -> Self {
        self.perspective = if px.is_finite() { px.max(0.0) } else { 0.0 };
        self
    }

    /// Tilt direction: [`TiltEffect::Evade`] (default) or [`TiltEffect::Gravitate`].
    pub fn effect(mut self, effect: TiltEffect) -> Self {
        self.effect = effect;
        self
    }

    /// Whether to render the cursor-tracking circular spotlight overlay (default `true`).
    pub fn spotlight(mut self, on: bool) -> Self {
        self.spotlight = on;
        self
    }

    /// Corner radius used to clip the card and spotlight (defaults to the theme's large radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(if px.is_finite() { px.max(0.0) } else { 0.0 });
        self
    }

    /// Motion used to animate tilt and hover scale (defaults to `Motion::ease(0.2)`).
    pub fn motion(mut self, motion: impl Into<Motion>) -> Self {
        self.motion = Some(motion.into());
        self
    }

    /// Builds the tilt card element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let radius = self.radius.unwrap_or(t.radii.large);
        let reduced = cx.reduced_motion();
        let hovered = self.model.is_hovered();
        let (rot_x, rot_y) = if reduced {
            (0.0, 0.0)
        } else {
            self.model.angles(self.tilt_limit, self.effect)
        };
        let scale = if hovered && !reduced { self.scale } else { 1.0 };
        let motion = self.motion.unwrap_or_else(|| Motion::ease(0.2));
        let k = self.key.as_str().to_owned();

        let mut card = el()
            .key(format!("{k}:card"))
            .radius(radius)
            .clip()
            .perspective(self.perspective)
            .rotate_x(rot_x)
            .rotate_y(rot_y)
            .scale(scale)
            .animate(motion)
            .child(self.content);

        if self.spotlight {
            let dark = t.scheme.is_dark();
            let (px, py) = self.model.position();
            let spot_opacity = if hovered {
                if dark { 0.5 } else { 1.0 }
            } else {
                0.0
            };
            let glow = Color::WHITE.with_alpha(0.22);
            card = card.child(
                fill_parent()
                    .key(format!("{k}:spotlight"))
                    .radius(radius)
                    .ignore_pointer()
                    .opacity(spot_opacity)
                    .animate(Motion::ease(0.3))
                    .radial_circle_gradient_at(px, py, [(0.0, glow), (0.42, Color::TRANSPARENT)]),
            );
        }

        let mut out = el().key(self.key).child(card);
        if let Some(get) = self.get {
            out = out
                .on_hover_with(move |s, _, on| {
                    let m = get(s);
                    if on {
                        m.enter();
                    } else {
                        m.leave();
                    }
                })
                .on_pointer_move_with(move |s, a, at| {
                    let Some(sz) = a.box_size() else { return };
                    if sz.w <= 0.0 || sz.h <= 0.0 {
                        return;
                    }
                    let fx = (at.x / sz.w).clamp(0.0, 1.0);
                    let fy = (at.y / sz.h).clamp(0.0, 1.0);
                    let m = get(s);
                    let was = m.is_hovered();
                    let prev = m.position();
                    m.set_pointer(fx, fy);
                    if was && (prev.0 - fx).abs() < 0.002 && (prev.1 - fy).abs() < 0.002 {
                        a.view_unchanged();
                    }
                });
        }
        out
    }
}

/// Legacy 2D lean metrics for a tilted element with the pointer at `(x, y)` (`0.0..=1.0` over
/// its box) and `strength` (`0.0..=3.0`): `(dx, dy, sx, sy)`. At rest it is `(0, 0, 1, 1)`.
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

/// 3D tilt angles `(rotate_x, rotate_y)` in degrees for a [`TiltFx`] leaning toward the pointer
/// at `at` (`0.0..=1.0`) with `strength` (`0.0..=3.0`, where `1.0` is ±10°).
pub fn tilt_angles(at: Option<(f32, f32)>, strength: f32) -> (f32, f32) {
    let Some((x, y)) = at else {
        return (0.0, 0.0);
    };
    let s = if strength.is_finite() {
        strength.clamp(0.0, 3.0)
    } else {
        0.0
    };
    let limit = 10.0 * s;
    let rot_x = (y.clamp(0.0, 1.0) - 0.5) * (limit * 2.0);
    let rot_y = (x.clamp(0.0, 1.0) - 0.5) * -(limit * 2.0);
    (rot_x, rot_y)
}

/// Content that leans toward the pointer in 3D: it tilts in perspective toward where the pointer
/// is, a soft circular glare follows it, the far side falls into shade and the rim catches the
/// light. Bind it to an [`FxPointer`] in the state; the view runs again only when the pointer
/// crosses into another zone, and the lean and the light move there on the theme's gentle spring.
///
/// The glare, shade and rim overlays ignore pointer events, so interactive children inside
/// `content` remain clickable; `on_press` runs on a press anywhere on the card. Under reduced
/// motion it does not tilt; the glare still follows the pointer.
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
        let (rot_x, rot_y) = if cx.reduced_motion() {
            (0.0, 0.0)
        } else {
            tilt_angles(at, self.strength)
        };
        let lit = at.is_some();
        let k = self.key.as_str().to_owned();
        let mut card = el()
            .key(format!("{k}:card"))
            .radius(radius)
            .clip()
            .perspective(DEFAULT_PERSPECTIVE)
            .rotate_x(rot_x)
            .rotate_y(rot_y)
            .animate(gentle(t))
            .child(self.content);
        if self.glare {
            let dark = t.scheme.is_dark();
            let (px, py) = at.unwrap_or((0.5, 0.5));
            let (nx, ny) = ((px - 0.5) * 2.0, (py - 0.5) * 2.0);
            // The side away from the light falls into shade.
            let away = (-nx).atan2(ny).to_degrees();
            let depth = nx.hypot(ny).min(1.0) * if dark { 0.22 } else { 0.06 };
            let rim = if dark {
                Color::WHITE.with_alpha(0.16)
            } else {
                t.colors.line_strong
            };
            let on = if lit { 1.0 } else { 0.0 };
            card = card.child(
                fill_parent()
                    .key(format!("{k}:shade"))
                    .radius(radius)
                    .ignore_pointer()
                    .opacity(on)
                    .animate(gentle(t))
                    .linear_gradient(
                        away,
                        [
                            (0.0, Color::TRANSPARENT),
                            (1.0, Color::BLACK.with_alpha(depth)),
                        ],
                    ),
            );
            let glow = Color::WHITE.with_alpha(if dark { 0.16 } else { 0.14 });
            card = card.child(
                fill_parent()
                    .key(format!("{k}:glare"))
                    .radius(radius)
                    .ignore_pointer()
                    .opacity(on)
                    .animate(gentle(t))
                    .radial_circle_gradient_at(
                        px,
                        py,
                        [
                            (0.0, glow),
                            (0.35, glow.with_alpha(0.04)),
                            (0.65, Color::TRANSPARENT),
                        ],
                    ),
            );
            card = card.child(
                fill_parent()
                    .key(format!("{k}:rim"))
                    .radius(radius)
                    .ignore_pointer()
                    .border(1.0, rim)
                    .opacity(on)
                    .animate(gentle(t)),
            );
        }
        let mut out = el().key(self.key).child(card);
        if let Some(get) = self.get {
            out = track_pointer(out, get);
        }
        if let Some(p) = self.press {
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

    #[test]
    fn tilt_card_model_matches_evade_and_gravitate_angles() {
        let mut m = TiltCardModel::new();
        assert!(!m.is_hovered());
        assert_eq!(m.angles(15.0, TiltEffect::Evade), (0.0, 0.0));

        // Bottom-right corner: Evade tilts away (rot_x = -15, rot_y = +15),
        // Gravitate tilts toward (rot_x = +15, rot_y = -15).
        m.set_pointer(1.0, 1.0);
        assert!(m.is_hovered());
        assert_eq!(m.angles(15.0, TiltEffect::Evade), (-15.0, 15.0));
        assert_eq!(m.angles(15.0, TiltEffect::Gravitate), (15.0, -15.0));

        // Centre gives zero tilt even while hovered.
        m.set_pointer(0.5, 0.5);
        assert_eq!(m.angles(15.0, TiltEffect::Evade), (0.0, 0.0));

        // Leaving keeps last position for spotlight fade-out and resets angles to zero.
        m.set_pointer(0.2, 0.8);
        m.leave();
        assert!(!m.is_hovered());
        assert_eq!(m.position(), (0.2, 0.8));
        assert_eq!(m.angles(15.0, TiltEffect::Evade), (0.0, 0.0));
    }

    #[test]
    fn tilt_angles_scale_with_strength_and_rest_at_center() {
        assert_eq!(tilt_angles(None, 1.0), (0.0, 0.0));
        assert_eq!(tilt_angles(Some((0.5, 0.5)), 1.0), (0.0, 0.0));
        let (rx, ry) = tilt_angles(Some((1.0, 0.0)), 1.0);
        assert_eq!((rx, ry), (-10.0, -10.0));
        let (rx2, ry2) = tilt_angles(Some((1.0, 0.0)), 2.0);
        assert_eq!((rx2, ry2), (-20.0, -20.0));
        assert_eq!(tilt_angles(Some((0.9, 0.1)), 0.0), (0.0, 0.0));
    }
}
