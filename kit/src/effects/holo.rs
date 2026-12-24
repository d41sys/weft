//! [`HoloFx`]: a holographic sheen over content that shifts with the pointer.

use weft::{BlendMode, Color, Cx, El, Key, Path, Point, Rect, el, path};

use super::clock::{FxPointer, PointerGet, fill_parent, track_pointer};
use crate::look::gentle;

/// How far the foil reaches past the box, px, and so how far it can sweep.
const HOLO_REACH: f32 = 140.0;

/// The colours of the foil, from red round to violet and back.
fn foil() -> [(f32, Color); 7] {
    [
        (0.0, Color::rgba8(255, 92, 138, 255)),
        (0.18, Color::rgba8(255, 196, 92, 255)),
        (0.34, Color::rgba8(160, 255, 140, 255)),
        (0.5, Color::rgba8(96, 224, 255, 255)),
        (0.66, Color::rgba8(132, 132, 255, 255)),
        (0.82, Color::rgba8(222, 120, 255, 255)),
        (1.0, Color::rgba8(255, 92, 138, 255)),
    ]
}

/// A holographic sheen: bands of foil rainbow and a fine diagonal grain
/// over the content (lighting it on a dark page, tinting it on a light one), a streak of light
/// across the foil, and a hot spot where the pointer is. Bound to an [`FxPointer`], the foil
/// sweeps after the pointer and the streak further, on the theme's gentle spring, so the layers
/// part as on a real foil (the view runs again only when the pointer crosses into another
/// zone); unbound it is a still sheen. Nothing moves by itself, so it never keeps the window awake.
///
/// The sheen ignores pointer events, so interactive children inside `content` stay clickable.
pub struct HoloFx<S> {
    key: Key,
    content: El<S>,
    pointer: FxPointer,
    get: Option<PointerGet<S>>,
    intensity: f32,
    radius: Option<f32>,
}

impl<S: 'static> HoloFx<S> {
    /// Lays the sheen over `content`.
    pub fn new(key: impl Into<Key>, content: El<S>) -> HoloFx<S> {
        HoloFx {
            key: key.into(),
            content,
            pointer: FxPointer::new(),
            get: None,
            intensity: 1.0,
            radius: None,
        }
    }

    /// Follows the pointer `get` finds in the state.
    pub fn bind(mut self, pointer: &FxPointer, get: PointerGet<S>) -> Self {
        self.pointer = *pointer;
        self.get = Some(get);
        self
    }

    /// How strong the sheen is, 1 by default (`0.0..=2.0`).
    pub fn intensity(mut self, v: f32) -> Self {
        self.intensity = v.clamp(0.0, 2.0);
        self
    }

    /// The corner radius of the content (default the theme's large radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(px.max(0.0));
        self
    }

    /// Builds the content under its sheen.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let dark = t.scheme.is_dark();
        let radius = self.radius.unwrap_or(t.radii.large);
        let at = self.pointer.at();
        let k = self.key.as_str().to_owned();
        let a = self.intensity * if at.is_some() { 1.0 } else { 0.55 };
        let (px, py) = at.unwrap_or((0.3, 0.2));
        let (nx, ny) = ((px - 0.5) * 2.0, (py - 0.5) * 2.0);
        // The foil runs twice across a layer wider than the box, so it can sweep either way.
        let tint = if dark { 0.3 } else { 0.15 } * a;
        let bands = foil();
        let foil_stops: Vec<(f32, Color)> = bands
            .iter()
            .map(|&(o, c)| (o / 2.0, c.with_alpha(tint)))
            .chain(
                bands
                    .iter()
                    .skip(1)
                    .map(|&(o, c)| (0.5 + o / 2.0, c.with_alpha(tint))),
            )
            .collect();
        let layer = |name: &str, dx: f32, dy: f32| {
            el().key(format!("{k}:{name}"))
                .absolute()
                .left(-HOLO_REACH)
                .right(-HOLO_REACH)
                .top(-HOLO_REACH / 2.0)
                .bottom(-HOLO_REACH / 2.0)
                .translate(dx, dy)
                .animate(gentle(t))
        };

        // Fine diagonal lines in a 100 x 100 space fitted into the box; they run well past it
        // so a box of any shape is covered, and what is outside is cut away.
        let mut grain = Path::new();
        let mut d = -400.0;
        while d < 400.0 {
            grain
                .move_to(Point::new(d, -150.0))
                .line_to(Point::new(d + 400.0, 250.0));
            d += 2.5;
        }
        let (ink, mode) = if dark {
            (Color::WHITE, BlendMode::Screen)
        } else {
            (Color::BLACK, BlendMode::Multiply)
        };
        // White light: on a pale card it falls on the card and leaves the ink of the words.
        let light = if dark {
            BlendMode::Normal
        } else {
            BlendMode::Overlay
        };
        let streak = Color::WHITE.with_alpha(if dark { 0.22 } else { 0.3 } * a);
        let sheen = fill_parent()
            .key(format!("{k}:sheen"))
            .radius(radius)
            .clip()
            .ignore_pointer()
            .child(
                layer("foil", nx * HOLO_REACH * 0.6, ny * HOLO_REACH * 0.2)
                    .blend(mode)
                    .linear_gradient(115.0, foil_stops),
            )
            .child(
                path(grain)
                    .view_box(Rect::new(0.0, 0.0, 100.0, 100.0))
                    .path_stroke(ink.with_alpha(if dark { 0.05 } else { 0.035 } * a), 0.4)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h_full(),
            )
            .child(
                layer("streak", nx * HOLO_REACH * 0.95, ny * HOLO_REACH * 0.3)
                    .blend(light)
                    .linear_gradient(
                        115.0,
                        [
                            (0.0, Color::TRANSPARENT),
                            (0.42, Color::TRANSPARENT),
                            (0.5, streak),
                            (0.58, Color::TRANSPARENT),
                            (1.0, Color::TRANSPARENT),
                        ],
                    ),
            )
            .child(fill_parent().blend(light).radial_gradient_at(
                px,
                py,
                [
                    (
                        0.0,
                        Color::WHITE.with_alpha(if dark { 0.3 } else { 0.25 } * a),
                    ),
                    (0.35, Color::WHITE.with_alpha(0.06 * a)),
                    (1.0, Color::TRANSPARENT),
                ],
            ));

        let mut out = el()
            .key(self.key)
            .radius(radius)
            .clip()
            .child(self.content)
            .child(sheen);
        if let Some(get) = self.get {
            out = track_pointer(out, get);
        }
        out
    }
}
