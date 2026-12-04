//! Colours from the profile a picture carries to sRGB, which is what the screen is drawn in.
//!
//! Only the profiles that matrices and curves describe are read (the RGB ones of cameras,
//! phones and monitors: Display P3, Adobe RGB, ProPhoto, a gamma 2.2 or a linear sRGB). A
//! profile that is made of lookup tables, a grey one or one of CMYK leaves the colours as they
//! are, as does a profile that already is sRGB.

/// The primaries of sRGB, adapted to the D50 white that profiles connect through (the columns
/// are red, green and blue as XYZ).
const SRGB_D50: [[f32; 3]; 3] = [
    [0.436_065_7, 0.385_151_5, 0.143_078_4],
    [0.222_493_2, 0.716_886_9, 0.060_620_6],
    [0.013_923_9, 0.097_081_3, 0.714_100_9],
];

/// How many steps the curve from linear light to sRGB has.
const ENCODE_STEPS: usize = 16384;

/// What turns the colours of a profile into sRGB: a curve to linear light per channel, a matrix,
/// and the curve of sRGB.
pub(crate) struct ToSrgb {
    linear: [[f32; 256]; 3],
    matrix: [[f32; 3]; 3],
    encode: Vec<u8>,
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn s15(b: &[u8], at: usize) -> Option<f32> {
    Some(be32(b, at)? as i32 as f32 / 65536.0)
}

/// The data of the tag `sig`.
fn tag<'a>(p: &'a [u8], sig: &[u8; 4]) -> Option<&'a [u8]> {
    let n = be32(p, 128)? as usize;
    (0..n.min(256)).find_map(|k| {
        let e = 132 + k * 12;
        if p.get(e..e + 4)? != sig {
            return None;
        }
        let at = be32(p, e + 4)? as usize;
        let len = be32(p, e + 8)? as usize;
        p.get(at..at.checked_add(len)?)
    })
}

fn xyz(p: &[u8], sig: &[u8; 4]) -> Option<[f32; 3]> {
    let t = tag(p, sig)?;
    if t.get(..4)? != b"XYZ " {
        return None;
    }
    Some([s15(t, 8)?, s15(t, 12)?, s15(t, 16)?])
}

/// A tone curve, as a function of 0 to 1.
enum Curve {
    Gamma(f32),
    Table(Vec<f32>),
    /// The parametric curves of the ICC: the function number and its parameters.
    Para(u16, [f32; 7]),
}

impl Curve {
    fn read(p: &[u8], sig: &[u8; 4]) -> Option<Curve> {
        let t = tag(p, sig)?;
        match t.get(..4)? {
            b"curv" => {
                let n = be32(t, 8)? as usize;
                match n {
                    0 => Some(Curve::Gamma(1.0)),
                    1 => Some(Curve::Gamma(f32::from(be16(t, 12)?) / 256.0)),
                    n if n <= 65536 => {
                        let table: Option<Vec<f32>> = (0..n)
                            .map(|i| be16(t, 12 + i * 2).map(|v| f32::from(v) / 65535.0))
                            .collect();
                        Some(Curve::Table(table?))
                    }
                    _ => None,
                }
            }
            b"para" => {
                let kind = be16(t, 8)?;
                let count = match kind {
                    0 => 1,
                    1 => 3,
                    2 => 4,
                    3 => 5,
                    4 => 7,
                    _ => return None,
                };
                let mut v = [0.0; 7];
                for (i, slot) in v.iter_mut().enumerate().take(count) {
                    *slot = s15(t, 12 + i * 4)?;
                }
                Some(Curve::Para(kind, v))
            }
            _ => None,
        }
    }

    fn eval(&self, x: f32) -> f32 {
        let y = match self {
            Curve::Gamma(g) => x.powf(*g),
            Curve::Table(t) => {
                let at = x.clamp(0.0, 1.0) * (t.len() - 1) as f32;
                let i = (at as usize).min(t.len() - 1);
                let j = (i + 1).min(t.len() - 1);
                t[i] + (t[j] - t[i]) * (at - i as f32)
            }
            Curve::Para(kind, [g, a, b, c, d, e, f]) => match kind {
                0 => x.powf(*g),
                1 => {
                    if x >= -b / a {
                        (a * x + b).max(0.0).powf(*g)
                    } else {
                        0.0
                    }
                }
                2 => {
                    if x >= -b / a {
                        (a * x + b).max(0.0).powf(*g) + c
                    } else {
                        *c
                    }
                }
                3 => {
                    if x >= *d {
                        (a * x + b).max(0.0).powf(*g)
                    } else {
                        c * x
                    }
                }
                _ => {
                    if x >= *d {
                        (a * x + b).max(0.0).powf(*g) + e
                    } else {
                        c * x + f
                    }
                }
            },
        };
        y.clamp(0.0, 1.0)
    }
}

fn mul(a: &[[f32; 3]; 3], b: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut o = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}

fn invert(m: &[[f32; 3]; 3]) -> Option<[[f32; 3]; 3]> {
    let c = |r: usize, s: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (s1, s2) = ((s + 1) % 3, (s + 2) % 3);
        m[r1][s1] * m[r2][s2] - m[r1][s2] * m[r2][s1]
    };
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    if det.abs() < 1e-9 {
        return None;
    }
    let mut o = [[0.0; 3]; 3];
    for (s, row) in o.iter_mut().enumerate() {
        for (r, cell) in row.iter_mut().enumerate() {
            *cell = c(r, s) / det;
        }
    }
    Some(o)
}

/// The sRGB curve, from linear light to a code, 0 to 1.
fn srgb_encode(l: f32) -> f32 {
    if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

impl ToSrgb {
    /// The conversion for the colours of `profile`; `None` for a profile that is already sRGB,
    /// or that is not one of matrices and curves.
    pub fn new(profile: &[u8]) -> Option<ToSrgb> {
        // An RGB profile that connects through XYZ (not the lookup tables of a v4 one).
        if profile.get(16..20)? != b"RGB " || profile.get(20..24)? != b"XYZ " {
            return None;
        }
        let (r, g, b) = (
            xyz(profile, b"rXYZ")?,
            xyz(profile, b"gXYZ")?,
            xyz(profile, b"bXYZ")?,
        );
        let curves = [
            Curve::read(profile, b"rTRC")?,
            Curve::read(profile, b"gTRC")?,
            Curve::read(profile, b"bTRC")?,
        ];
        let own = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
        let matrix = mul(&invert(&SRGB_D50)?, &own);
        let mut linear = [[0.0; 256]; 3];
        for (c, curve) in curves.iter().enumerate() {
            for (v, slot) in linear[c].iter_mut().enumerate() {
                *slot = curve.eval(v as f32 / 255.0);
            }
        }
        let encode: Vec<u8> = (0..ENCODE_STEPS)
            .map(|i| {
                let l = i as f32 / (ENCODE_STEPS - 1) as f32;
                (srgb_encode(l) * 255.0 + 0.5) as u8
            })
            .collect();
        let t = ToSrgb {
            linear,
            matrix,
            encode,
        };
        (!t.is_identity()).then_some(t)
    }

    /// Whether this leaves every colour as it is, to within a step.
    fn is_identity(&self) -> bool {
        let near = (0..3).all(|i| {
            (0..3).all(|j| (self.matrix[i][j] - if i == j { 1.0 } else { 0.0 }).abs() < 0.004)
        });
        near && (0..3).all(|c| {
            (0..256).all(|v| {
                let code = self.encode[self.index(self.linear[c][v])];
                (i32::from(code) - v as i32).abs() <= 1
            })
        })
    }

    fn index(&self, l: f32) -> usize {
        (l.clamp(0.0, 1.0) * (ENCODE_STEPS - 1) as f32 + 0.5) as usize
    }

    /// Converts `rgba` (straight alpha, 8 bits) in place.
    pub fn apply(&self, rgba: &mut [u8]) {
        let m = &self.matrix;
        for px in rgba.chunks_exact_mut(4) {
            if px[3] == 0 {
                continue;
            }
            let l = [
                self.linear[0][usize::from(px[0])],
                self.linear[1][usize::from(px[1])],
                self.linear[2][usize::from(px[2])],
            ];
            for c in 0..3 {
                let v = m[c][0] * l[0] + m[c][1] * l[1] + m[c][2] * l[2];
                px[c] = self.encode[self.index(v)];
            }
        }
    }
}
