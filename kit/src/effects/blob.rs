//! [`BlobFx`]: soft blobs of colour that wander and change shape.

use weft::motion::{Motion, Transition};
use weft::{Color, Cx, El, Key, Repeat, el};

use super::clock::{centred, compose_width, fill_parent, over, palette_or, rand_in, stage};

/// One round part of a blob: centre and radius in px, how far it wanders and grows, and the
/// seconds a wander takes one way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlobPart {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub dx: f32,
    pub dy: f32,
    pub grow: f32,
    pub seconds: f32,
}

/// The parts of blob `i` of `count` in a `w` x `h` box: a body and two lobes that wander on
/// their own periods, so the outline of the three together keeps changing.
pub(crate) fn blob_parts(
    i: usize,
    count: usize,
    w: f32,
    h: f32,
    seed: u64,
    speed: f32,
) -> [BlobPart; 3] {
    let i = i as u64;
    let speed = speed.clamp(0.1, 5.0);
    let lane = (i as f32 + 0.5) / count.max(1) as f32;
    let x = w * (0.15 + 0.7 * lane) + rand_in(seed, i, 1, -0.08, 0.08) * w;
    let y = h * rand_in(seed, i, 2, 0.3, 0.7);
    let r = h.min(w) * rand_in(seed, i, 3, 0.28, 0.4);
    let part = |n: u64, scale: f32, off: f32| {
        let a = rand_in(seed, i * 3 + n, 4, 0.0, std::f32::consts::TAU);
        BlobPart {
            x: x + a.cos() * r * off,
            y: y + a.sin() * r * off,
            r: r * scale,
            dx: rand_in(seed, i * 3 + n, 5, -0.6, 0.6) * r,
            dy: rand_in(seed, i * 3 + n, 6, -0.5, 0.5) * r,
            grow: rand_in(seed, i * 3 + n, 7, 0.8, 1.2),
            seconds: rand_in(seed, i * 3 + n, 8, 4.0, 9.0) / speed,
        }
    };
    [part(0, 1.0, 0.0), part(1, 0.62, 0.55), part(2, 0.5, 0.6)]
}

/// Soft blobs of colour that wander and change shape (Once UI's `BlobFx`), for a lively
/// background. Each blob is three round parts that wander and swell on their own periods under
/// a blur that melts them into one shape, all on the renderer's own clock: the view does not run
/// while it plays. Set `playing(false)` when it is out of view and the window sleeps.
///
/// Under reduced motion the blobs are still.
pub struct BlobFx<S> {
    key: Key,
    colors: Vec<Color>,
    count: usize,
    width: Option<f32>,
    height: f32,
    radius: Option<f32>,
    blur: f32,
    speed: f32,
    seed: u64,
    playing: bool,
    content: Option<El<S>>,
}

impl<S: 'static> BlobFx<S> {
    /// Blobs in the theme's colours.
    pub fn new(key: impl Into<Key>) -> BlobFx<S> {
        BlobFx {
            key: key.into(),
            colors: Vec::new(),
            count: 3,
            width: None,
            height: 240.0,
            radius: None,
            blur: 28.0,
            speed: 1.0,
            seed: 0x626c_6f62,
            playing: true,
            content: None,
        }
    }

    /// The colours of the blobs, one each in turn (default the theme's accent and tones).
    pub fn colors(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// How many blobs (default `3`, up to `8`).
    pub fn count(mut self, n: usize) -> Self {
        self.count = n.clamp(1, 8);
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

    /// How soft the blobs are, as a blur radius in px (default `28`).
    pub fn blur(mut self, px: f32) -> Self {
        self.blur = px.clamp(0.0, 120.0);
        self
    }

    /// How fast they wander, 1 by default.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed.clamp(0.1, 5.0);
        self
    }

    /// Picks other blobs.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Whether they wander (default `true`).
    pub fn playing(mut self, on: bool) -> Self {
        self.playing = on;
        self
    }

    /// Lays `content` over the blobs, centred.
    pub fn child(mut self, content: El<S>) -> Self {
        self.content = Some(content);
        self
    }

    /// Builds the blobs.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let colors = palette_or(t, &self.colors, 4);
        let w = compose_width(cx, self.width);
        let h = self.height;
        let k = self.key.as_str().to_owned();
        let run = u8::from(self.playing);
        let mut out = stage(
            self.key,
            self.width,
            h,
            self.radius.unwrap_or(t.radii.large),
        );
        let mut field = el();
        for i in 0..self.count {
            // Each blob a lit core that falls off to its rim, the later ones a little deeper.
            let base = colors[i % colors.len()];
            let depth = 1.0 - 0.12 * (i % 3) as f32;
            for (n, p) in blob_parts(i, self.count, w, h, self.seed, self.speed)
                .into_iter()
                .enumerate()
            {
                let mut part = el()
                    .key(format!("{k}:blob-{i}-{n}-{run}"))
                    .absolute()
                    .left(p.x - p.r - w / 2.0)
                    .top(p.y - p.r)
                    .size(p.r * 2.0, p.r * 2.0)
                    .radius(p.r)
                    .radial_gradient_at(
                        0.42,
                        0.38,
                        [
                            (0.0, base.with_alpha(0.95 * depth)),
                            (0.75, base.with_alpha(0.7 * depth)),
                            (1.0, base.with_alpha(0.5 * depth)),
                        ],
                    );
                if self.playing {
                    part = part.enter(
                        Transition::new(
                            Motion::ease_in_out(p.seconds).repeat(Repeat::Forever, true),
                        )
                        .offset(p.dx, p.dy)
                        .scale(p.grow),
                    );
                }
                field = field.child(part);
            }
        }
        out = out.child(centred(field));
        if self.blur > 0.0 {
            out = out.child(fill_parent().backdrop_blur(self.blur));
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
    fn each_blob_keeps_to_its_lane_and_its_lobes_touch_its_body() {
        let (w, h) = (900.0, 300.0);
        for i in 0..3 {
            let [body, a, b] = blob_parts(i, 3, w, h, 4, 1.0);
            let lane = w * (i as f32 + 0.5) / 3.0;
            assert!((body.x - lane).abs() < w * 0.25, "blob {i} in its lane");
            for lobe in [a, b] {
                let d = ((lobe.x - body.x).powi(2) + (lobe.y - body.y).powi(2)).sqrt();
                assert!(d < body.r + lobe.r, "a lobe overlaps the body");
                assert!(lobe.r < body.r);
            }
        }
        assert_eq!(
            blob_parts(1, 3, w, h, 4, 1.0),
            blob_parts(1, 3, w, h, 4, 1.0)
        );
    }
}
