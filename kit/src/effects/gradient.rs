//! [`GradientFx`]: soft bands of colour that drift through each other under film grain.

use weft::motion::{Motion, Transition};
use weft::{Color, Cx, El, Key, Path, Point, Rect, Repeat, el, path};

use super::clock::{
    area_width, centred, compose_width, fill_parent, over, palette_or, rand_in, stage,
};

/// One drifting spot of a mesh gradient: its centre and size as shares of the box, how far it
/// drifts (shares of the box) and the seconds a drift takes one way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MeshSpot {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub dx: f32,
    pub dy: f32,
    pub seconds: f32,
}

/// The spots of a mesh of `count` colours for `seed`, drifting at `speed` (1 by default).
pub(crate) fn mesh_spots(count: usize, seed: u64, speed: f32) -> Vec<MeshSpot> {
    let speed = speed.clamp(0.1, 5.0);
    (0..count as u64)
        .map(|i| {
            // Spread round the box so each colour holds a region of its own.
            let a = i as f32 / count.max(1) as f32 * std::f32::consts::TAU
                + rand_in(seed, i, 1, -0.4, 0.4);
            MeshSpot {
                x: 0.5 + 0.32 * a.cos(),
                y: 0.5 + 0.30 * a.sin(),
                size: rand_in(seed, i, 2, 0.75, 1.15),
                dx: rand_in(seed, i, 3, -0.28, 0.28),
                dy: rand_in(seed, i, 4, -0.22, 0.22),
                seconds: rand_in(seed, i, 5, 7.0, 12.0) / speed,
            }
        })
        .collect()
}

/// Px between grain specks.
const GRAIN_SPACING: f32 = 5.0;

/// Film grain over a `w` x `h` box: specks spread at about one per `spacing`² px, in two paths
/// (light and dark), the same for the same `seed`.
pub(crate) fn grain_paths(w: f32, h: f32, spacing: f32, seed: u64) -> (Path, Path) {
    let mut light = Path::new();
    let mut dark = Path::new();
    let cols = (w / spacing).ceil().max(1.0) as u64;
    let rows = (h / spacing).ceil().max(1.0) as u64;
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            let x = (c as f32 + rand_in(seed, i, 7, 0.0, 1.0)) * spacing;
            let y = (r as f32 + rand_in(seed, i, 8, 0.0, 1.0)) * spacing;
            let into = if rand_in(seed, i, 9, 0.0, 1.0) < 0.5 {
                &mut light
            } else {
                &mut dark
            };
            into.move_to(Point::new(x, y))
                .line_to(Point::new(x + 1.0, y))
                .line_to(Point::new(x + 1.0, y + 1.0))
                .line_to(Point::new(x, y + 1.0))
                .close();
        }
    }
    (light, dark)
}

/// Soft bands of colour that drift through each other under film grain (Once UI's
/// `GradientFx`): the blurred-mesh hero look, from the theme's colours or any palette. Each
/// colour is a wide glow that drifts back and forth on the renderer's own clock, so the view
/// does not run while it plays. Set `playing(false)` when it is out of view and the window
/// sleeps.
///
/// Under reduced motion it is a still mesh.
pub struct GradientFx<S> {
    key: Key,
    colors: Vec<Color>,
    base: Option<Color>,
    width: Option<f32>,
    height: f32,
    radius: Option<f32>,
    speed: f32,
    grain: f32,
    seed: u64,
    playing: bool,
    content: Option<El<S>>,
}

impl<S: 'static> GradientFx<S> {
    /// A mesh gradient.
    pub fn new(key: impl Into<Key>) -> GradientFx<S> {
        GradientFx {
            key: key.into(),
            colors: Vec::new(),
            base: None,
            width: None,
            height: 240.0,
            radius: None,
            speed: 1.0,
            grain: 0.5,
            seed: 0x6772_6164,
            playing: true,
            content: None,
        }
    }

    /// The colours of the mesh (default the theme's accent and tones).
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// The colour under the mesh (default the first colour, darkened).
    pub fn base(mut self, color: Color) -> Self {
        self.base = Some(color);
        self
    }

    /// The width in logical px (default the parent's).
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px.max(1.0));
        self
    }

    /// The height in logical px (default `240`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(1.0);
        self
    }

    /// The corner radius (default the theme's large radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(px.max(0.0));
        self
    }

    /// How fast the colours drift, 1 by default.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed.clamp(0.1, 5.0);
        self
    }

    /// How strong the grain is, `0.0..=1.0` (default `0.5`; 0 for none).
    pub fn grain(mut self, amount: f32) -> Self {
        self.grain = amount.clamp(0.0, 1.0);
        self
    }

    /// Picks another arrangement.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Whether it drifts (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Lays `content` over the mesh, centred.
    pub fn child(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the mesh.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mut colors = palette_or(t, &self.colors);
        if self.colors.is_empty() {
            // The neutrals would wash the mesh out; the accent's family carries it.
            colors.truncate(4);
        }
        let w = compose_width(cx, self.width);
        let h = self.height;
        let k = self.key.as_str().to_owned();
        // Under the glows, the page deepened toward the first colour: the mesh reads as light
        // in a space, not as paint on a card.
        let base = self.base.unwrap_or_else(|| {
            t.colors
                .page
                .lerp(colors[0], if cx.is_dark() { 0.16 } else { 0.22 })
        });
        let mut out = stage(
            self.key,
            self.width,
            h,
            self.radius.unwrap_or(t.radii.large),
        )
        .fill(base);

        let side = w.max(h);
        // A new key when it starts or stops playing, so the drift starts from its place again.
        let run = u8::from(self.playing);
        let mut field = el();
        for (i, (spot, color)) in mesh_spots(colors.len(), self.seed, self.speed)
            .into_iter()
            .zip(&colors)
            .enumerate()
        {
            let size = side * spot.size;
            let glow = el().w(size).h(size).radial_gradient([
                (0.0, color.with_alpha(0.72)),
                (0.3, color.with_alpha(0.4)),
                (0.55, color.with_alpha(0.12)),
                (0.72, Color::TRANSPARENT),
            ]);
            let mut drift = el()
                .key(format!("{k}:spot-{i}-{run}"))
                .absolute()
                .left(spot.x * w - size / 2.0 - w / 2.0)
                .top(spot.y * h - size / 2.0)
                .child(glow);
            if self.playing {
                drift = drift.enter(
                    Transition::new(
                        Motion::ease_in_out(spot.seconds).repeat(Repeat::Forever, true),
                    )
                    .offset(spot.dx * w, spot.dy * h),
                );
            }
            field = field.child(drift);
        }
        out = out.child(centred(field));
        // A sheen from above and a falloff to the edges give the plane its depth.
        out = out
            .child(fill_parent().linear_gradient(
                180.0,
                [
                    (0.0, Color::WHITE.with_alpha(0.08)),
                    (0.45, Color::WHITE.with_alpha(0.0)),
                ],
            ))
            .child(
                fill_parent()
                    .radial_gradient([(0.55, Color::TRANSPARENT), (1.0, base.with_alpha(0.55))]),
            );

        if self.grain > 0.0 {
            let gw = area_width(cx, self.width);
            let (light, dark) = grain_paths(gw, h, GRAIN_SPACING, self.seed);
            let view = Rect::new(0.0, 0.0, gw, h);
            for (p, c) in [
                (light, Color::WHITE.with_alpha(0.10 * self.grain)),
                (dark, Color::BLACK.with_alpha(0.14 * self.grain)),
            ] {
                out = out.child(
                    path(p)
                        .view_box(view)
                        .path_fill(c)
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(gw, h),
                );
            }
        }
        if let Some(content) = self.content {
            out = out.child(over(content));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_are_spread_round_the_box_and_drift_slower_at_lower_speed() {
        let a = mesh_spots(4, 1, 1.0);
        assert_eq!(a.len(), 4);
        for s in &a {
            assert!((0.0..=1.0).contains(&s.x) && (0.0..=1.0).contains(&s.y));
            assert!(s.seconds >= 7.0 && s.seconds <= 12.0);
        }
        let slow = mesh_spots(4, 1, 0.5);
        assert!((slow[0].seconds - a[0].seconds * 2.0).abs() < 1e-4);
        assert_eq!(a, mesh_spots(4, 1, 1.0), "the same for the same seed");
    }

    #[test]
    fn grain_covers_the_box_once_per_cell() {
        let (light, dark) = grain_paths(30.0, 12.0, 3.0, 5);
        // Ten by four cells, each a closed square of a move, three lines and a close.
        let specks = (light.segments().len() + dark.segments().len()) / 5;
        assert_eq!(specks, 40);
        assert!(!light.is_empty() && !dark.is_empty());
    }
}
