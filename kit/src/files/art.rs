//! A picture made from a name ([`GeneratedAvatar`]).

use std::f32::consts::{PI, TAU};

use weft::{Cap, Color, Cx, El, Join, Key, Path, Point, Rect, Role, el, path};

use crate::color_picker::Hsv;

// ---- Made from a name ----

/// The way a [`GeneratedAvatar`] is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarStyle {
    /// Slanted bands of light.
    #[default]
    Beams,
    /// Circles inside one another.
    Rings,
    /// A mirrored grid of squares.
    Pixels,
    /// Layers of water.
    Waves,
    /// Soft clouds of colour.
    Marble,
    /// A small face.
    Faces,
}

impl AvatarStyle {
    /// Every style.
    pub const ALL: [AvatarStyle; 6] = [
        AvatarStyle::Beams,
        AvatarStyle::Rings,
        AvatarStyle::Pixels,
        AvatarStyle::Waves,
        AvatarStyle::Marble,
        AvatarStyle::Faces,
    ];
}

/// The same name, the same numbers, on every machine and in every version of the toolchain.
pub(crate) struct Dice(u64);

impl Dice {
    pub(crate) fn of(name: &str) -> Dice {
        // FNV-1a over the bytes.
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for b in name.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        Dice(h)
    }

    pub(crate) fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in `lo..hi`.
    pub(crate) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * ((self.roll() >> 40) as f32 / (1_u64 << 24) as f32)
    }

    fn pick(&mut self, n: u64) -> u64 {
        self.roll() % n.max(1)
    }
}

/// The colours one name is drawn in. They belong to the name, not to the theme, so that a
/// person looks the same in light and dark.
struct Tints {
    base: Color,
    second: Color,
    third: Color,
    pale: Color,
    deep: Color,
}

impl Tints {
    fn roll(dice: &mut Dice) -> Tints {
        let h = dice.range(0.0, 360.0);
        let near = if dice.pick(2) == 0 { 1.0 } else { -1.0 };
        let next = h + near * dice.range(35.0, 75.0);
        let far = h + dice.range(150.0, 210.0);
        let hsv = |h: f32, s: f32, v: f32| Hsv::new(h, s, v, 1.0).to_color();
        Tints {
            base: hsv(h, 0.68, 0.92),
            second: hsv(next, 0.74, 0.86),
            third: hsv(far, 0.52, 0.98),
            pale: hsv(h, 0.14, 0.99),
            deep: hsv(h, 0.72, 0.42),
        }
    }
}

const VIEW: f32 = 100.0;

/// A shape drawn over the whole face, in a `100 x 100` space.
fn layer<S>(shape: Path, size: f32) -> El<S> {
    path(shape)
        .view_box(Rect::new(0.0, 0.0, VIEW, VIEW))
        .absolute()
        .left(0.0)
        .top(0.0)
        .size(size, size)
        .a11y_hidden(true)
}

fn polygon(points: &[(f32, f32)]) -> Path {
    let mut p = Path::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 {
            p.move_to(Point::new(x, y));
        } else {
            p.line_to(Point::new(x, y));
        }
    }
    p.close();
    p
}

fn disc(x: f32, y: f32, r: f32) -> Path {
    Path::circle(Point::new(x, y), r)
}

fn art<S>(style: AvatarStyle, dice: &mut Dice, size: f32) -> (Color, Vec<El<S>>) {
    let t = Tints::roll(dice);
    let fill = |p: Path, c: Color| layer::<S>(p, size).path_fill(c);
    let line = |p: Path, c: Color, w: f32| {
        layer::<S>(p, size)
            .path_stroke(c, w)
            .stroke_cap(Cap::Round)
            .stroke_join(Join::Round)
    };
    match style {
        AvatarStyle::Beams => {
            let turn = dice.range(0.0, PI);
            let (sin, cos) = turn.sin_cos();
            // A band `w` wide, `off` from the middle, long enough to cross the face.
            let band = |off: f32, w: f32| {
                let at = |along: f32, across: f32| {
                    (
                        50.0 + along * cos - across * sin,
                        50.0 + along * sin + across * cos,
                    )
                };
                polygon(&[
                    at(-90.0, off),
                    at(90.0, off),
                    at(90.0, off + w),
                    at(-90.0, off + w),
                ])
            };
            let a = dice.range(-44.0, -20.0);
            let b = dice.range(-4.0, 14.0);
            let thin = dice.range(32.0, 40.0);
            (
                t.base,
                vec![
                    fill(band(a, dice.range(18.0, 30.0)), t.second),
                    fill(band(b, dice.range(12.0, 22.0)), t.third),
                    fill(band(thin, 6.0), t.pale.with_alpha(0.85)),
                    fill(band(a - 9.0, 4.0), t.pale.with_alpha(0.6)),
                ],
            )
        }
        AvatarStyle::Rings => {
            let (mut x, mut y) = (dice.range(32.0, 68.0), dice.range(32.0, 68.0));
            let (dx, dy) = ((50.0 - x) * 0.2, (50.0 - y) * 0.2);
            let inks = [t.base, t.pale, t.second, t.third, t.deep];
            let start = dice.pick(5) as usize;
            let mut out = Vec::new();
            let mut r = 66.0;
            for i in 0..5 {
                out.push(fill(disc(x, y, r), inks[(start + i) % inks.len()]));
                r -= dice.range(10.0, 15.0);
                x += dx;
                y += dy;
            }
            (t.deep, out)
        }
        AvatarStyle::Pixels => {
            // Three columns of five, mirrored: 15 bits, never all empty or all full.
            let mut bits = dice.roll() & 0x7fff;
            if !(4..=11).contains(&bits.count_ones()) {
                bits = 0b101_010_111_010_101;
            }
            let (mut ink, mut mark) = (Path::new(), Path::new());
            let (cell, from) = (13.6, 16.0);
            let accent = dice.roll();
            for row in 0..5 {
                for col in 0..5 {
                    let n = row * 3 + (col as u64).min(4 - col as u64);
                    if bits >> n & 1 == 0 {
                        continue;
                    }
                    let x = from + cell * col as f32;
                    let y = from + cell * row as f32;
                    // A touch over, so neighbours leave no hairline between them.
                    let square = [
                        (x, y),
                        (x + cell + 0.3, y),
                        (x + cell + 0.3, y + cell + 0.3),
                        (x, y + cell + 0.3),
                    ];
                    let into = if accent >> n & 1 == 1 {
                        &mut mark
                    } else {
                        &mut ink
                    };
                    for (i, &(px, py)) in square.iter().enumerate() {
                        if i == 0 {
                            into.move_to(Point::new(px, py));
                        } else {
                            into.line_to(Point::new(px, py));
                        }
                    }
                    into.close();
                }
            }
            (t.pale, vec![fill(ink, t.deep), fill(mark, t.base)])
        }
        AvatarStyle::Waves => {
            let inks = [t.base, t.second, t.deep];
            let mut out = vec![fill(
                disc(dice.range(25.0, 75.0), dice.range(20.0, 34.0), 13.0),
                t.third,
            )];
            for (i, ink) in inks.into_iter().enumerate() {
                let y = 46.0 + 16.0 * i as f32 + dice.range(-5.0, 5.0);
                let a = dice.range(7.0, 16.0) * if dice.pick(2) == 0 { 1.0 } else { -1.0 };
                let shift = dice.range(-24.0, 24.0);
                let mut p = Path::new();
                p.move_to(Point::new(-4.0, y))
                    .cubic_to(
                        Point::new(20.0 + shift, y - a),
                        Point::new(30.0 + shift, y - a),
                        Point::new(50.0 + shift * 0.5, y),
                    )
                    .cubic_to(
                        Point::new(70.0, y + a),
                        Point::new(84.0, y + a),
                        Point::new(104.0, y - a * 0.3),
                    )
                    .line_to(Point::new(104.0, 104.0))
                    .line_to(Point::new(-4.0, 104.0))
                    .close();
                out.push(fill(p, ink));
            }
            (t.pale, out)
        }
        AvatarStyle::Marble => {
            let inks = [t.second, t.third, t.pale, t.deep];
            let mut out = Vec::new();
            for (i, ink) in inks.into_iter().enumerate() {
                // Each cloud starts in its own quarter, so they do not pile up.
                let angle = TAU * (i as f32 / 4.0) + dice.range(-0.5, 0.5);
                let far = dice.range(18.0, 40.0);
                let (x, y) = (50.0 + far * angle.cos(), 50.0 + far * angle.sin());
                let r = dice.range(34.0, 52.0);
                let cloud = [
                    (0.0, ink),
                    (0.3, ink.with_alpha(0.85)),
                    (0.72, ink.with_alpha(0.0)),
                ];
                let d = r * 2.0 * size / VIEW;
                out.push(
                    el().absolute()
                        .left(x * size / VIEW - d / 2.0)
                        .top(y * size / VIEW - d / 2.0)
                        .size(d, d)
                        .radial_circle_gradient_radius(0.5, 0.5, d / 2.0, cloud)
                        .a11y_hidden(true),
                );
            }
            (t.base, out)
        }
        AvatarStyle::Faces => {
            let ink = Hsv::new(Hsv::from_color(t.base).h, 0.6, 0.18, 1.0).to_color();
            let (ox, oy) = (dice.range(-6.0, 6.0), dice.range(-4.0, 6.0));
            let apart = dice.range(13.0, 18.0);
            let (lx, rx, ey) = (50.0 - apart + ox, 50.0 + apart + ox, 42.0 + oy);
            let mut out = vec![fill(
                disc(dice.range(10.0, 90.0), 112.0, dice.range(40.0, 56.0)),
                t.second,
            )];
            let arc = |x: f32, y: f32, r: f32, from: f32, sweep: f32| {
                let mut p = Path::new();
                p.arc(Point::new(x, y), r, r, from, sweep);
                p
            };
            match dice.pick(4) {
                0 => out.push(fill(
                    {
                        let mut p = disc(lx, ey, 5.0);
                        for seg in disc(rx, ey, 5.0).segments() {
                            match *seg {
                                weft::Seg::Move(a) => p.move_to(a),
                                weft::Seg::Line(a) => p.line_to(a),
                                weft::Seg::Quad(a, b) => p.quad_to(a, b),
                                weft::Seg::Cubic(a, b, c) => p.cubic_to(a, b, c),
                                weft::Seg::Close => p.close(),
                            };
                        }
                        p
                    },
                    ink,
                )),
                // Laughing eyes.
                1 => {
                    for x in [lx, rx] {
                        out.push(line(arc(x, ey + 3.0, 6.0, PI * 1.1, PI * 0.8), ink, 4.5));
                    }
                }
                // Glasses.
                2 => {
                    for x in [lx, rx] {
                        out.push(line(disc(x, ey, 9.5), ink, 3.5));
                        out.push(fill(disc(x, ey, 3.5), ink));
                    }
                    out.push(line(
                        polygon(&[(lx + 9.5, ey - 1.0), (rx - 9.5, ey - 1.0)]),
                        ink,
                        3.0,
                    ));
                }
                // A wink.
                _ => {
                    out.push(fill(disc(lx, ey, 5.0), ink));
                    out.push(line(arc(rx, ey - 3.0, 6.0, PI * 0.15, PI * 0.7), ink, 4.5));
                }
            }
            let (mx, my) = (50.0 + ox, 62.0 + oy);
            out.push(match dice.pick(4) {
                0 => line(arc(mx, my - 6.0, 13.0, PI * 0.2, PI * 0.6), ink, 4.5),
                1 => {
                    let mut p = arc(mx, my - 3.0, 12.0, 0.0, PI);
                    p.close();
                    fill(p, ink)
                }
                2 => line(
                    polygon(&[(mx - 9.0, my + 1.0), (mx + 9.0, my - 1.0)]),
                    ink,
                    4.5,
                ),
                _ => fill(disc(mx, my + 2.0, 6.0), ink),
            });
            for x in [lx - 7.0, rx + 7.0] {
                out.push(fill(disc(x, ey + 14.0, 5.0), t.pale.with_alpha(0.45)));
            }
            (t.base, out)
        }
    }
}

/// A picture made from a name: the same name is the same picture everywhere, and two names are
/// rarely alike. Nothing is loaded or kept.
pub struct GeneratedAvatar {
    name: String,
    style: AvatarStyle,
    size: f32,
    square: bool,
    key: Option<Key>,
}

impl GeneratedAvatar {
    /// The picture of `name`, which tools hear.
    pub fn new(name: impl Into<String>) -> GeneratedAvatar {
        GeneratedAvatar {
            name: name.into(),
            style: AvatarStyle::Beams,
            size: 32.0,
            square: false,
            key: None,
        }
    }

    /// How it is drawn.
    pub fn style(mut self, style: AvatarStyle) -> Self {
        self.style = style;
        self
    }

    /// Its side in px, `12..=1024`.
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(12.0, 1024.0);
        }
        self
    }

    /// A rounded square instead of a circle, for a thing rather than a person.
    pub fn square(mut self, on: bool) -> Self {
        self.square = on;
        self
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Builds the picture.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let s = self.size;
        let (ground, shapes) = art::<S>(self.style, &mut Dice::of(&self.name), s);
        let radius = if self.square {
            (s * 0.22).min(t.radii.large)
        } else {
            s / 2.0
        };
        let face = el()
            .role(Role::Image)
            .label(self.name)
            .size(s, s)
            .shrink(0.0)
            .radius(radius)
            .clip()
            .fill(ground)
            .dir(weft::Direction::Ltr)
            .children(shapes);
        match self.key {
            Some(k) => face.key(k),
            None => face,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_always_rolls_the_same() {
        let roll = |n: &str| {
            let mut d = Dice::of(n);
            (d.roll(), d.roll())
        };
        assert_eq!(roll("Ada"), roll("Ada"));
        assert_ne!(roll("Ada"), roll("Ade"));
        // Pinned: a release must not change how people look.
        assert_eq!(Dice::of("a").0, 0xaf63_dc4c_8601_ec8c);
        let mut d = Dice::of("");
        for _ in 0..1000 {
            assert!((2.0..3.0).contains(&d.range(2.0, 3.0)));
        }
    }
}
