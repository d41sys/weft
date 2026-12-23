//! [`CurvedText`]: text along a circle, an arc or a wave.

use std::f32::consts::{PI, TAU};

use weft::motion::{Motion, Transition};
use weft::{Cx, El, Key, Repeat, Role, el};

use super::face::{Face, face_options};

/// The curve a [`CurvedText`] is set along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CurveShape {
    /// Round a circle of `radius` px, the middle of the text at the top.
    Circle {
        /// Radius of the line the letters sit on, px.
        radius: f32,
    },
    /// Over the top of a circle of `radius` px, in a box no taller than the arch.
    Arch {
        /// Radius of the line the letters sit on, px.
        radius: f32,
    },
    /// Under the bottom of a circle of `radius` px, reading left to right.
    Smile {
        /// Radius of the line the letters sit on, px.
        radius: f32,
    },
    /// Along a wave.
    Wave {
        /// How far the wave swings from its middle, px.
        amplitude: f32,
        /// The length of one wave, px.
        length: f32,
    },
}

/// The longest text set along a curve, in letters.
const LONGEST: usize = 200;

fn positive(v: f32, otherwise: f32) -> f32 {
    if v.is_finite() && v > 0.0 {
        v.min(4000.0)
    } else {
        otherwise
    }
}

/// Where a letter `along` px from the middle of the text goes on `shape`: across and down from
/// the circle's centre (a wave: from its middle), and how far it is turned, in degrees.
pub fn curve_place(shape: CurveShape, along: f32) -> (f32, f32, f32) {
    let along = if along.is_finite() { along } else { 0.0 };
    match shape {
        CurveShape::Circle { radius } | CurveShape::Arch { radius } => {
            let r = positive(radius, 80.0);
            let a = along / r;
            (r * a.sin(), -r * a.cos(), a.to_degrees())
        }
        CurveShape::Smile { radius } => {
            let r = positive(radius, 80.0);
            let a = PI - along / r;
            (r * a.sin(), -r * a.cos(), (a - PI).to_degrees())
        }
        CurveShape::Wave { amplitude, length } => {
            let amplitude = if amplitude.is_finite() {
                amplitude.clamp(0.0, 1000.0)
            } else {
                0.0
            };
            let k = TAU / positive(length, 200.0);
            let slope = amplitude * k * (along * k).cos();
            (
                along,
                amplitude * (along * k).sin(),
                slope.atan().to_degrees(),
            )
        }
    }
}

/// Text set along a circle, an arch, a smile or a wave, each letter turned to the curve. A
/// circle can turn round and round ([`CurvedText::turning`]) on the renderer's clock; under
/// reduced motion it holds still.
///
/// Letters are placed by their own widths, so joined scripts are better set straight.
/// Assistive tools read the text once.
pub struct CurvedText {
    key: Key,
    text: String,
    shape: CurveShape,
    spacing: f32,
    turning: Option<f32>,
    face: Face,
}

impl CurvedText {
    /// Sets `text` along `shape`.
    pub fn new(key: impl Into<Key>, text: impl Into<String>, shape: CurveShape) -> CurvedText {
        CurvedText {
            key: key.into(),
            text: text.into(),
            shape,
            spacing: 0.0,
            turning: None,
            face: Face::default(),
        }
    }

    face_options!();

    /// Room between letters, px.
    pub fn spacing(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.spacing = px.clamp(-10.0, 100.0);
        }
        self
    }

    /// Turns a circle once every `seconds`.
    pub fn turning(mut self, seconds: f32) -> Self {
        if seconds.is_finite() && seconds > 0.0 {
            self.turning = Some(seconds.max(1.0));
        }
        self
    }

    /// Builds the text.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let ink = self.face.ink(cx, cx.theme().text.md.size);
        let measure = |s: &str| {
            cx.measure_text(s, ink.size, ink.weight, ink.family, None)
                .width
        };
        // A space measured on its own has no width: take what it adds between two letters.
        let space = (measure("n n") - measure("nn")).max(ink.size * 0.2);
        let glyphs: Vec<(char, f32)> = self
            .text
            .chars()
            .take(LONGEST)
            .map(|ch| {
                let w = if ch.is_whitespace() {
                    space
                } else {
                    measure(&ch.to_string())
                };
                (ch, w)
            })
            .collect();
        let gaps = glyphs.len().saturating_sub(1) as f32;
        let total = glyphs.iter().map(|g| g.1).sum::<f32>() + self.spacing * gaps;
        let line = ink.line();
        // The box, and where the curve's origin is in it.
        let (w, h, cx0, cy0) = match self.shape {
            CurveShape::Circle { radius } => {
                let r = positive(radius, 80.0);
                let d = 2.0 * r + line;
                (d, d, d / 2.0, d / 2.0)
            }
            CurveShape::Arch { radius } | CurveShape::Smile { radius } => {
                let r = positive(radius, 80.0);
                let half = (total / 2.0 / r).min(PI);
                let across = if half >= PI / 2.0 { r } else { r * half.sin() };
                let w = 2.0 * across + line;
                let h = r * (1.0 - half.cos()) + line;
                let cy = if matches!(self.shape, CurveShape::Arch { .. }) {
                    r + line / 2.0
                } else {
                    h - r - line / 2.0
                };
                (w, h, w / 2.0, cy)
            }
            CurveShape::Wave { amplitude, .. } => {
                let a = if amplitude.is_finite() {
                    amplitude.clamp(0.0, 1000.0)
                } else {
                    0.0
                };
                let w = total + ink.size;
                let h = 2.0 * a + line;
                (w, h, w / 2.0, h / 2.0)
            }
        };
        let mut ring = el().w(w).h(h);
        let mut at = -total / 2.0;
        for (i, (ch, width)) in glyphs.into_iter().enumerate() {
            let (x, y, angle) = curve_place(self.shape, at + width / 2.0);
            at += width + self.spacing;
            if ch.is_whitespace() {
                continue;
            }
            // A box wider than the letter, so that a rounded measure never wraps it.
            let cell = width + 8.0;
            ring = ring.child(
                el().key(format!("{}:{i}", self.key))
                    .absolute()
                    .left(cx0 + x - cell / 2.0)
                    .top(cy0 + y - line / 2.0)
                    .w(cell)
                    .h(line)
                    .center()
                    .rotate(angle)
                    .child(ink.glyphs(ch.to_string()).wrap(false)),
            );
        }
        if let (Some(seconds), CurveShape::Circle { .. }) = (self.turning, self.shape) {
            let spin = Motion::linear(seconds).repeat(Repeat::Forever, false);
            ring = ring
                .key(format!("{}:ring", self.key))
                .enter(Transition::new(spin).turn(-360.0));
        }
        // Letters go round as they are read, whatever the window's direction.
        el().key(self.key)
            .dir(weft::Direction::Ltr)
            .role(Role::Text)
            .label(self.text)
            .shrink(0.0)
            .child(ring)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_a_circle_is_at_its_top_and_a_quarter_turn_at_its_side() {
        let shape = CurveShape::Circle { radius: 100.0 };
        let (x, y, a) = curve_place(shape, 0.0);
        assert!(x.abs() < 1e-3 && (y + 100.0).abs() < 1e-3 && a.abs() < 1e-3);
        let (x, y, a) = curve_place(shape, 100.0 * PI / 2.0);
        assert!((x - 100.0).abs() < 1e-3 && y.abs() < 1e-3 && (a - 90.0).abs() < 1e-3);
    }

    #[test]
    fn a_smile_reads_left_to_right_along_the_bottom() {
        let shape = CurveShape::Smile { radius: 100.0 };
        let (x0, y0, _) = curve_place(shape, -30.0);
        let (x1, _, _) = curve_place(shape, 30.0);
        assert!(x0 < x1 && y0 > 0.0);
    }

    #[test]
    fn bad_numbers_give_a_place() {
        for shape in [
            CurveShape::Circle { radius: f32::NAN },
            CurveShape::Wave {
                amplitude: f32::INFINITY,
                length: 0.0,
            },
        ] {
            let (x, y, a) = curve_place(shape, f32::NAN);
            assert!(x.is_finite() && y.is_finite() && a.is_finite());
        }
    }
}
