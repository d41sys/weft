//! [`HoloFx`]: a holographic sheen over content that shifts with the pointer.

use weft::{BlendMode, Color, Cx, El, Key, Path, Point, Rect, el, path};

use super::clock::{FxPointer, PointerGet, fill_parent, pointer_zones};
use crate::look::gentle;

/// The angle of the rainbow of a holographic sheen, in degrees, with the pointer at `(x, y)`
/// (`0.0..=1.0` over the box): it turns with the pointer's place, 115° at rest.
pub fn holo_angle(at: Option<(f32, f32)>) -> f32 {
    match at {
        None => 115.0,
        Some((x, y)) => 115.0 + (x - 0.5) * 70.0 - (y - 0.5) * 40.0,
    }
}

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

/// A holographic sheen (Once UI's `HoloFx`): a foil rainbow and a fine diagonal grain over the
/// content, screen-blended so it lights what is under it, and a hot spot where the pointer is.
/// Bound to an [`FxPointer`], the rainbow turns and the spot follows as the pointer moves over
/// it (the view runs again only when the pointer crosses into another zone); unbound it is a
/// still sheen. Nothing moves by itself, so it never keeps the window awake.
///
/// The zones lie over the content, so bind it only over content that takes no pointer of its
/// own (an image, a card face).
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
        let radius = self.radius.unwrap_or(t.radii.large);
        let at = self.pointer.at();
        let k = self.key.as_str().to_owned();
        let a = self.intensity;
        let hover = if at.is_some() { 1.0 } else { 0.6 };
        let foil_stops = foil().map(|(o, c)| (o, c.with_alpha(0.32 * a * hover)));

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
        let (sx, sy) = at.unwrap_or((0.3, 0.2));

        let sheen = fill_parent()
            .key(format!("{k}:sheen"))
            .radius(radius)
            .clip()
            .blend(BlendMode::Screen)
            .child(
                fill_parent()
                    .linear_gradient(holo_angle(at), foil_stops)
                    .animate(gentle(t)),
            )
            .child(
                path(grain)
                    .view_box(Rect::new(0.0, 0.0, 100.0, 100.0))
                    .path_stroke(Color::WHITE.with_alpha(0.05 * a), 0.4)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w_full()
                    .h_full(),
            )
            .child(fill_parent().radial_gradient_at(
                sx,
                sy,
                [
                    (0.0, Color::WHITE.with_alpha(0.30 * a * hover)),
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
            out = out.child(pointer_zones(&k, get, None));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rainbow_turns_with_the_pointer() {
        assert_eq!(holo_angle(None), 115.0);
        assert_eq!(holo_angle(Some((0.5, 0.5))), 115.0);
        assert!(holo_angle(Some((1.0, 0.5))) > holo_angle(Some((0.0, 0.5))));
        assert!(holo_angle(Some((0.5, 1.0))) < holo_angle(Some((0.5, 0.0))));
    }
}
