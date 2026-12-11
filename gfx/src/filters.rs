//! CSS filter functions as colour matrices, and the extents filters add.

use weft_base::{Color, Filter};

/// Affine map of straight (non-premultiplied) RGBA: `out = r · in + off`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColorMatrix {
    pub r: [[f32; 4]; 4],
    pub off: [f32; 4],
}

/// Upper bound on unbounded CSS filter multipliers (`brightness`, `contrast`, `saturate`) so
/// chained colour matrices remain finite and free of `Inf - Inf = NaN`.
const MAX_FACTOR: f32 = 1.0e4;

/// Upper bound on composed colour-matrix entries.
const MAX_MATRIX_ENTRY: f64 = 1.0e6;

fn unit_or(v: f32, default: f32) -> f32 {
    if v.is_nan() {
        default
    } else {
        v.clamp(0.0, 1.0)
    }
}

fn factor_or_one(v: f32) -> f32 {
    if v.is_nan() {
        1.0
    } else {
        v.clamp(0.0, MAX_FACTOR)
    }
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

impl ColorMatrix {
    pub const IDENTITY: ColorMatrix = ColorMatrix {
        r: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        off: [0.0; 4],
    };

    /// `self` first, then `o`.
    pub fn then(&self, o: &ColorMatrix) -> ColorMatrix {
        let clamp = |v: f64| {
            if v.is_finite() {
                v.clamp(-MAX_MATRIX_ENTRY, MAX_MATRIX_ENTRY) as f32
            } else {
                0.0
            }
        };
        let mut r = [[0.0f32; 4]; 4];
        let mut off = [0.0f32; 4];
        for (i, row) in r.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                let sum: f64 = (0..4)
                    .map(|k| f64::from(o.r[i][k]) * f64::from(self.r[k][j]))
                    .sum();
                *cell = clamp(sum);
            }
            let sum: f64 = f64::from(o.off[i])
                + (0..4)
                    .map(|k| f64::from(o.r[i][k]) * f64::from(self.off[k]))
                    .sum::<f64>();
            off[i] = clamp(sum);
        }
        ColorMatrix { r, off }
    }

    /// Columns for the GPU (`mat4x4` is column-major).
    pub fn columns(&self) -> [[f32; 4]; 4] {
        let mut c = [[0.0f32; 4]; 4];
        for (j, col) in c.iter_mut().enumerate() {
            for (i, v) in col.iter_mut().enumerate() {
                *v = self.r[i][j];
            }
        }
        c
    }

    /// Replaces the colour with `c` and scales alpha by `c.a` (drop-shadow tint).
    pub fn tint(c: Color) -> ColorMatrix {
        let mut m = ColorMatrix {
            r: [[0.0; 4]; 4],
            off: [
                finite_or_zero(c.r),
                finite_or_zero(c.g),
                finite_or_zero(c.b),
                0.0,
            ],
        };
        m.r[3][3] = unit_or(c.a, 0.0);
        m
    }

    fn rgb(rows: [[f32; 3]; 3]) -> ColorMatrix {
        let mut m = ColorMatrix::IDENTITY;
        for (dst, src) in m.r.iter_mut().zip(rows) {
            dst[..3].copy_from_slice(&src);
        }
        m
    }

    fn scale_rgb(s: f32, off: f32) -> ColorMatrix {
        let mut m = ColorMatrix::IDENTITY;
        for i in 0..3 {
            m.r[i][i] = s;
            m.off[i] = off;
        }
        m
    }

    /// Matrices from the Filter Effects spec; `None` for blur and drop-shadow.
    pub fn from_filter(f: &Filter) -> Option<ColorMatrix> {
        Some(match *f {
            Filter::Brightness(a) => Self::scale_rgb(factor_or_one(a), 0.0),
            Filter::Contrast(a) => {
                let a = factor_or_one(a);
                Self::scale_rgb(a, 0.5 - 0.5 * a)
            }
            Filter::Saturate(s) => {
                let s = factor_or_one(s);
                Self::rgb([
                    [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s],
                    [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s],
                    [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s],
                ])
            }
            Filter::Grayscale(a) => {
                let s = 1.0 - unit_or(a, 0.0);
                Self::rgb([
                    [
                        0.2126 + 0.7874 * s,
                        0.7152 - 0.7152 * s,
                        0.0722 - 0.0722 * s,
                    ],
                    [
                        0.2126 - 0.2126 * s,
                        0.7152 + 0.2848 * s,
                        0.0722 - 0.0722 * s,
                    ],
                    [
                        0.2126 - 0.2126 * s,
                        0.7152 - 0.7152 * s,
                        0.0722 + 0.9278 * s,
                    ],
                ])
            }
            Filter::Sepia(a) => {
                let s = 1.0 - unit_or(a, 0.0);
                Self::rgb([
                    [0.393 + 0.607 * s, 0.769 - 0.769 * s, 0.189 - 0.189 * s],
                    [0.349 - 0.349 * s, 0.686 + 0.314 * s, 0.168 - 0.168 * s],
                    [0.272 - 0.272 * s, 0.534 - 0.534 * s, 0.131 + 0.869 * s],
                ])
            }
            Filter::Invert(a) => {
                let a = unit_or(a, 0.0);
                Self::scale_rgb(1.0 - 2.0 * a, a)
            }
            Filter::Opacity(a) => {
                let mut m = ColorMatrix::IDENTITY;
                m.r[3][3] = unit_or(a, 1.0);
                m
            }
            Filter::HueRotate(t) => {
                let (s, c) = finite_or_zero(t).sin_cos();
                Self::rgb([
                    [
                        0.213 + c * 0.787 - s * 0.213,
                        0.715 - c * 0.715 - s * 0.715,
                        0.072 - c * 0.072 + s * 0.928,
                    ],
                    [
                        0.213 - c * 0.213 + s * 0.143,
                        0.715 + c * 0.285 + s * 0.140,
                        0.072 - c * 0.072 - s * 0.283,
                    ],
                    [
                        0.213 - c * 0.213 - s * 0.787,
                        0.715 - c * 0.715 + s * 0.715,
                        0.072 + c * 0.928 + s * 0.072,
                    ],
                ])
            }
            Filter::Blur(_) | Filter::DropShadow { .. } => return None,
        })
    }
}

/// One executable step: adjacent colour functions are merged into a single matrix.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Step {
    Matrix(ColorMatrix),
    /// Gaussian blur, standard deviation in logical px.
    Blur(f32),
    /// `sigma` is the standard deviation (CSS blur radius / 2).
    Shadow {
        x: f32,
        y: f32,
        sigma: f32,
        color: Color,
    },
}

pub(crate) fn plan(filters: &[Filter]) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::with_capacity(filters.len());
    for f in filters {
        if let Some(m) = ColorMatrix::from_filter(f) {
            if let Some(Step::Matrix(prev)) = out.last_mut() {
                *prev = prev.then(&m);
            } else {
                out.push(Step::Matrix(m));
            }
            continue;
        }
        match *f {
            Filter::Blur(s) if s.is_finite() && s > 0.0 => out.push(Step::Blur(s)),
            Filter::DropShadow { x, y, blur, color } => out.push(Step::Shadow {
                x: finite_or_zero(x),
                y: finite_or_zero(y),
                sigma: (finite_or_zero(blur) * 0.5).max(0.0),
                color: Color::new(
                    finite_or_zero(color.r),
                    finite_or_zero(color.g),
                    finite_or_zero(color.b),
                    unit_or(color.a, 0.0),
                ),
            }),
            _ => {}
        }
    }
    out
}

/// How far, in logical px, the filters spread content beyond its box (all sides).
pub(crate) fn outset(filters: &[Filter]) -> f32 {
    let mut total = 0.0f64;
    for f in filters {
        let add = match *f {
            Filter::Blur(s) if s.is_finite() && s > 0.0 => 3.0 * f64::from(s),
            Filter::DropShadow { x, y, blur, .. } => {
                let b = if blur.is_finite() && blur > 0.0 {
                    3.0 * (f64::from(blur) * 0.5)
                } else {
                    0.0
                };
                let dx = if x.is_finite() {
                    f64::from(x).abs()
                } else {
                    0.0
                };
                let dy = if y.is_finite() {
                    f64::from(y).abs()
                } else {
                    0.0
                };
                b + dx.max(dy)
            }
            _ => 0.0,
        };
        total += add;
    }
    if total.is_finite() {
        total.clamp(0.0, f64::from(f32::MAX)) as f32
    } else {
        f32::MAX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_finite_matrix(m: &ColorMatrix) -> bool {
        m.r.iter().flatten().all(|v| v.is_finite()) && m.off.iter().all(|v| v.is_finite())
    }

    #[test]
    fn from_filter_sanitizes_non_finite_inputs_across_all_variants() {
        let non_finite = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
        for &v in &non_finite {
            let variants = [
                Filter::Brightness(v),
                Filter::Contrast(v),
                Filter::Saturate(v),
                Filter::Grayscale(v),
                Filter::Sepia(v),
                Filter::Invert(v),
                Filter::Opacity(v),
                Filter::HueRotate(v),
            ];
            for f in &variants {
                let m = ColorMatrix::from_filter(f).expect("color filter produces matrix");
                assert!(is_finite_matrix(&m), "non-finite matrix for {f:?}: {m:?}");
            }
        }

        // NaN inputs fall back to neutral identity for every color filter.
        let nan_variants = [
            Filter::Brightness(f32::NAN),
            Filter::Contrast(f32::NAN),
            Filter::Saturate(f32::NAN),
            Filter::Grayscale(f32::NAN),
            Filter::Sepia(f32::NAN),
            Filter::Invert(f32::NAN),
            Filter::Opacity(f32::NAN),
            Filter::HueRotate(f32::NAN),
        ];
        for f in &nan_variants {
            let m = ColorMatrix::from_filter(f).unwrap();
            assert_eq!(m, ColorMatrix::IDENTITY, "expected identity for {f:?}");
        }
    }

    #[test]
    fn chained_extreme_color_filters_never_produce_nan_or_inf() {
        let steps = plan(&[
            Filter::Brightness(f32::INFINITY),
            Filter::Contrast(f32::INFINITY),
            Filter::Saturate(f32::INFINITY),
            Filter::Brightness(1.0e38),
            Filter::Contrast(1.0e38),
            Filter::Saturate(1.0e38),
            Filter::HueRotate(f32::INFINITY),
            Filter::Grayscale(f32::NAN),
            Filter::Sepia(f32::NEG_INFINITY),
            Filter::Invert(f32::INFINITY),
            Filter::Opacity(f32::NAN),
        ]);
        assert_eq!(steps.len(), 1);
        match steps[0] {
            Step::Matrix(m) => assert!(is_finite_matrix(&m), "{m:?}"),
            other => panic!("expected matrix step, got {other:?}"),
        }

        // Repeatedly composing large multipliers remains finite.
        let mut acc = ColorMatrix::IDENTITY;
        let big = ColorMatrix::from_filter(&Filter::Brightness(MAX_FACTOR)).unwrap();
        let sat = ColorMatrix::from_filter(&Filter::Saturate(MAX_FACTOR)).unwrap();
        for _ in 0..32 {
            acc = acc.then(&big).then(&sat);
            assert!(is_finite_matrix(&acc), "{acc:?}");
        }
    }

    #[test]
    fn plan_rejects_non_finite_blur_and_sanitizes_drop_shadow() {
        let steps = plan(&[
            Filter::Blur(f32::NAN),
            Filter::Blur(f32::INFINITY),
            Filter::Blur(f32::NEG_INFINITY),
            Filter::Blur(0.0),
            Filter::Blur(-4.0),
            Filter::Blur(3.5),
            Filter::DropShadow {
                x: f32::NAN,
                y: f32::INFINITY,
                blur: f32::NEG_INFINITY,
                color: Color::new(f32::NAN, f32::INFINITY, -1.0, f32::NAN),
            },
            Filter::DropShadow {
                x: 4.0,
                y: -6.0,
                blur: 8.0,
                color: Color::new(0.1, 0.2, 0.3, 0.5),
            },
        ]);
        assert_eq!(steps.len(), 3);
        match steps[0] {
            Step::Blur(s) => assert_eq!(s, 3.5),
            other => panic!("expected blur, got {other:?}"),
        }
        match steps[1] {
            Step::Shadow { x, y, sigma, color } => {
                assert_eq!(x, 0.0);
                assert_eq!(y, 0.0);
                assert_eq!(sigma, 0.0);
                assert_eq!(color, Color::new(0.0, 0.0, -1.0, 0.0));
                let tint = ColorMatrix::tint(color);
                assert!(is_finite_matrix(&tint), "{tint:?}");
            }
            other => panic!("expected sanitized shadow, got {other:?}"),
        }
        match steps[2] {
            Step::Shadow { x, y, sigma, .. } => {
                assert_eq!((x, y, sigma), (4.0, -6.0, 4.0));
            }
            other => panic!("expected valid shadow, got {other:?}"),
        }
    }

    #[test]
    fn outset_always_returns_finite_non_negative_value() {
        assert_eq!(
            outset(&[
                Filter::Blur(f32::NAN),
                Filter::Blur(f32::INFINITY),
                Filter::Blur(f32::NEG_INFINITY),
                Filter::Blur(-5.0),
                Filter::DropShadow {
                    x: f32::NAN,
                    y: f32::INFINITY,
                    blur: f32::NEG_INFINITY,
                    color: Color::BLACK,
                },
            ]),
            0.0
        );
        let huge = outset(&[
            Filter::Blur(f32::MAX),
            Filter::Blur(f32::MAX),
            Filter::DropShadow {
                x: f32::MAX,
                y: f32::MAX,
                blur: f32::MAX,
                color: Color::BLACK,
            },
        ]);
        assert!(huge.is_finite() && huge >= 0.0, "huge={huge}");
        assert_eq!(
            outset(&[
                Filter::Blur(4.0),
                Filter::DropShadow {
                    x: -10.0,
                    y: 3.0,
                    blur: 6.0,
                    color: Color::BLACK,
                },
            ]),
            12.0 + 9.0 + 10.0
        );
    }
}
