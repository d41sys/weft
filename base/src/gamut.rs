//! Colours beyond sRGB.
//!
//! A `Color` holds extended sRGB: the sRGB primaries and transfer curve, with components that
//! may leave 0..=1 so that a colour of a wider gamut has a place. `Color::display_p3` makes one
//! from Display P3 numbers (the same curve, wider primaries), which is how a token names a
//! colour no sRGB screen can show; `Color::to_display_p3` gives the numbers a Display P3 surface
//! wants for any colour. A renderer that draws for a narrower screen clamps the components, which
//! is the nearest colour the screen has.

use crate::Color;

/// Linear sRGB to linear Display P3 (D65 white for both).
const SRGB_TO_P3: [[f32; 3]; 3] = [
    [0.822_462, 0.177_538, 0.0],
    [0.033_194, 0.966_806, 0.0],
    [0.017_083, 0.072_397, 0.910_52],
];

/// Linear Display P3 to linear sRGB.
const P3_TO_SRGB: [[f32; 3]; 3] = [
    [1.224_94, -0.224_94, 0.0],
    [-0.042_057, 1.042_057, 0.0],
    [-0.019_638, -0.078_636, 1.098_274],
];

/// The sRGB curve taken off, extended to the whole line by its odd symmetry.
pub(crate) fn decode(c: f32) -> f32 {
    let a = c.abs();
    let v = if a <= 0.04045 {
        a / 12.92
    } else {
        ((a + 0.055) / 1.055).powf(2.4)
    };
    v.copysign(c)
}

/// The sRGB curve put on, extended to the whole line by its odd symmetry.
fn encode(l: f32) -> f32 {
    let a = l.abs();
    let v = if a <= 0.003_130_8 {
        a * 12.92
    } else {
        1.055 * a.powf(1.0 / 2.4) - 0.055
    };
    v.copysign(l)
}

fn through(m: &[[f32; 3]; 3], c: Color) -> Color {
    let (r, g, b) = (decode(c.r), decode(c.g), decode(c.b));
    let row = |m: &[f32; 3]| encode(m[0] * r + m[1] * g + m[2] * b);
    Color::new(row(&m[0]), row(&m[1]), row(&m[2]), c.a)
}

impl Color {
    /// The colour whose Display P3 components are `r`, `g`, `b` (0..=1 for a colour the P3
    /// gamut has), kept as extended sRGB: one that sRGB cannot show has a component below 0 or
    /// above 1.
    pub fn display_p3(r: f32, g: f32, b: f32, a: f32) -> Color {
        through(&P3_TO_SRGB, Color::new(r, g, b, a))
    }

    /// The components of this colour in Display P3, straight alpha. Anything the gamut does not
    /// have is outside 0..=1.
    pub fn to_display_p3(self) -> Color {
        through(&SRGB_TO_P3, self)
    }

    /// Whether sRGB can show this colour (a component outside 0..=1 says it cannot, within the
    /// small error of the conversion).
    pub fn in_srgb(&self) -> bool {
        const EPS: f32 = 0.5 / 255.0;
        [self.r, self.g, self.b]
            .iter()
            .all(|c| (-EPS..=1.0 + EPS).contains(c))
    }

    /// The colour with every component brought into 0..=1: what a screen that has only sRGB
    /// shows of it. `NaN` channels are mapped to `0.0`.
    pub fn clamped(self) -> Color {
        let clamp = |c: f32| {
            if c.is_nan() { 0.0 } else { c.clamp(0.0, 1.0) }
        };
        Color::new(clamp(self.r), clamp(self.g), clamp(self.b), clamp(self.a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color, b: Color) {
        let d = (a.r - b.r)
            .abs()
            .max((a.g - b.g).abs())
            .max((a.b - b.b).abs());
        assert!(d < 2e-3, "{a:?} is not {b:?}");
    }

    #[test]
    fn white_black_and_grey_are_the_same_in_both_gamuts() {
        for v in [0.0, 0.2, 0.5, 1.0] {
            let g = Color::new(v, v, v, 1.0);
            close(g.to_display_p3(), g);
            close(Color::display_p3(v, v, v, 1.0), g);
        }
    }

    #[test]
    fn a_round_trip_keeps_the_colour() {
        let c = Color::new(0.8, 0.1, 0.35, 0.5);
        let q = c.to_display_p3();
        close(Color::display_p3(q.r, q.g, q.b, q.a), c);
        assert_eq!(c.to_display_p3().a, 0.5);
        let p = Color::display_p3(0.2, 0.9, 0.4, 1.0);
        close(p.to_display_p3(), Color::new(0.2, 0.9, 0.4, 1.0));
    }

    #[test]
    fn the_srgb_primaries_are_inside_p3_and_the_p3_ones_are_outside_srgb() {
        let red = Color::new(1.0, 0.0, 0.0, 1.0).to_display_p3();
        assert!(red.r < 1.0 && red.g > 0.0 && red.b > 0.0, "{red:?}");
        // Known value: sRGB red is (0.9175, 0.2003, 0.1386) in Display P3.
        assert!((red.r - 0.9175).abs() < 2e-3 && (red.g - 0.2003).abs() < 2e-3);
        let green = Color::display_p3(0.0, 1.0, 0.0, 1.0);
        assert!(!green.in_srgb());
        assert!(green.r < 0.0, "{green:?}");
        assert!(green.clamped().in_srgb());
        assert!(Color::new(0.3, 0.6, 0.9, 1.0).in_srgb());
    }

    #[test]
    fn clamped_sanitizes_nan_and_infinities() {
        let c = Color::new(f32::NAN, f32::NEG_INFINITY, f32::INFINITY, f32::NAN).clamped();
        assert_eq!(c, Color::new(0.0, 0.0, 1.0, 0.0));
        assert!(
            [c.r, c.g, c.b, c.a]
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        );

        let exact = Color::new(-0.25, 0.5, 1.75, 0.8).clamped();
        assert_eq!(exact, Color::new(0.0, 0.5, 1.0, 0.8));
    }
}
