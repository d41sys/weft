//! CSS filter functions as colour matrices, and the extents filters add.

use weft_base::{Color, Filter};

/// Affine map of straight (non-premultiplied) RGBA: `out = r · in + off`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColorMatrix {
    pub r: [[f32; 4]; 4],
    pub off: [f32; 4],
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
        let mut r = [[0.0f32; 4]; 4];
        let mut off = o.off;
        for (i, row) in r.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..4).map(|k| o.r[i][k] * self.r[k][j]).sum();
            }
            off[i] += (0..4).map(|k| o.r[i][k] * self.off[k]).sum::<f32>();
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
            off: [c.r, c.g, c.b, 0.0],
        };
        m.r[3][3] = c.a;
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
            Filter::Brightness(a) => Self::scale_rgb(a.max(0.0), 0.0),
            Filter::Contrast(a) => {
                let a = a.max(0.0);
                Self::scale_rgb(a, 0.5 - 0.5 * a)
            }
            Filter::Saturate(s) => {
                let s = s.max(0.0);
                Self::rgb([
                    [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s],
                    [0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s],
                    [0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s],
                ])
            }
            Filter::Grayscale(a) => {
                let s = 1.0 - a.clamp(0.0, 1.0);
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
                let s = 1.0 - a.clamp(0.0, 1.0);
                Self::rgb([
                    [0.393 + 0.607 * s, 0.769 - 0.769 * s, 0.189 - 0.189 * s],
                    [0.349 - 0.349 * s, 0.686 + 0.314 * s, 0.168 - 0.168 * s],
                    [0.272 - 0.272 * s, 0.534 - 0.534 * s, 0.131 + 0.869 * s],
                ])
            }
            Filter::Invert(a) => {
                let a = a.clamp(0.0, 1.0);
                Self::scale_rgb(1.0 - 2.0 * a, a)
            }
            Filter::Opacity(a) => {
                let mut m = ColorMatrix::IDENTITY;
                m.r[3][3] = a.clamp(0.0, 1.0);
                m
            }
            Filter::HueRotate(t) => {
                let (s, c) = t.sin_cos();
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
            Filter::Blur(s) if s > 0.0 => out.push(Step::Blur(s)),
            Filter::DropShadow { x, y, blur, color } => out.push(Step::Shadow {
                x,
                y,
                sigma: (blur / 2.0).max(0.0),
                color,
            }),
            _ => {}
        }
    }
    out
}

/// How far, in logical px, the filters spread content beyond its box (all sides).
pub(crate) fn outset(filters: &[Filter]) -> f32 {
    filters
        .iter()
        .map(|f| match *f {
            Filter::Blur(s) => 3.0 * s.max(0.0),
            Filter::DropShadow { x, y, blur, .. } => {
                3.0 * (blur / 2.0).max(0.0) + x.abs().max(y.abs())
            }
            _ => 0.0,
        })
        .sum()
}
