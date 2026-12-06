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
    Some(u32::from_be_bytes(
        b.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(
        b.get(at..at.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn s15(b: &[u8], at: usize) -> Option<f32> {
    Some(be32(b, at)? as i32 as f32 / 65536.0)
}

/// The data of the tag `sig`.
fn tag<'a>(p: &'a [u8], sig: &[u8; 4]) -> Option<&'a [u8]> {
    if p.len() < 132 {
        return None;
    }
    let n = be32(p, 128)? as usize;
    if n > 256 {
        return None;
    }
    let table_end = 132usize.checked_add(n.checked_mul(12)?)?;
    if table_end > p.len() {
        return None;
    }
    for k in 0..n {
        let e = 132 + k * 12;
        if p.get(e..e + 4)? != sig {
            continue;
        }
        let at = be32(p, e + 4)? as usize;
        let len = be32(p, e + 8)? as usize;
        if at < table_end {
            return None;
        }
        return p.get(at..at.checked_add(len)?);
    }
    None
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
                    1 => {
                        let g = f32::from(be16(t, 12)?) / 256.0;
                        if g <= 0.0 || !g.is_finite() {
                            return None;
                        }
                        Some(Curve::Gamma(g))
                    }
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
                    let param = s15(t, 12 + i * 4)?;
                    if !param.is_finite() {
                        return None;
                    }
                    *slot = param;
                }
                if v[0] <= 0.0 || (kind >= 1 && v[1] <= 0.0) {
                    return None;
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
        if !y.is_finite() {
            0.0
        } else {
            y.clamp(0.0, 1.0)
        }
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
    if !det.is_finite() || det.abs() < 1e-9 {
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
        let own = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
        if !own.iter().flatten().all(|v| v.is_finite())
            || r[1] < 0.0
            || g[1] < 0.0
            || b[1] < 0.0
            || (r[1] + g[1] + b[1]) <= 0.01
            || invert(&own).is_none()
        {
            return None;
        }
        let curves = [
            Curve::read(profile, b"rTRC")?,
            Curve::read(profile, b"gTRC")?,
            Curve::read(profile, b"bTRC")?,
        ];
        let matrix = mul(&invert(&SRGB_D50)?, &own);
        if !matrix.iter().flatten().all(|v| v.is_finite()) {
            return None;
        }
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
        if !l.is_finite() {
            return 0;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY_P3: [[f64; 3]; 3] = [
        [0.51512, 0.24120, -0.00105],
        [0.29198, 0.69225, 0.04189],
        [0.15710, 0.06657, 0.78407],
    ];

    fn encode_s15(v: f64) -> [u8; 4] {
        ((v * 65536.0).round() as i32).to_be_bytes()
    }

    fn xyz_tag(v: [f64; 3]) -> Vec<u8> {
        let mut t = b"XYZ \0\0\0\0".to_vec();
        for c in v {
            t.extend(encode_s15(c));
        }
        t
    }

    fn gamma_curv(raw_u8fixed8: u16) -> Vec<u8> {
        let mut t = b"curv\0\0\0\0\0\0\0\x01".to_vec();
        t.extend(raw_u8fixed8.to_be_bytes());
        t.extend([0, 0]);
        t
    }

    fn para_tag(kind: u16, params: &[f64]) -> Vec<u8> {
        let mut t = b"para\0\0\0\0".to_vec();
        t.extend(kind.to_be_bytes());
        t.extend([0, 0]);
        for &p in params {
            t.extend(encode_s15(p));
        }
        t
    }

    fn srgb_para() -> Vec<u8> {
        para_tag(3, &[2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045])
    }

    fn build_profile(primaries: [[f64; 3]; 3], curve: &[u8]) -> Vec<u8> {
        let tags: Vec<(&[u8; 4], Vec<u8>)> = vec![
            (b"rXYZ", xyz_tag(primaries[0])),
            (b"gXYZ", xyz_tag(primaries[1])),
            (b"bXYZ", xyz_tag(primaries[2])),
            (b"rTRC", curve.to_vec()),
            (b"gTRC", curve.to_vec()),
            (b"bTRC", curve.to_vec()),
        ];
        let base = 128 + 4 + 12 * tags.len();
        let mut table = (tags.len() as u32).to_be_bytes().to_vec();
        let mut body = Vec::new();
        for (sig, data) in &tags {
            table.extend(*sig);
            table.extend(((base + body.len()) as u32).to_be_bytes());
            table.extend((data.len() as u32).to_be_bytes());
            body.extend(data);
            while body.len() % 4 != 0 {
                body.push(0);
            }
        }
        let mut head = vec![0u8; 128];
        head[..4].copy_from_slice(&((128 + table.len() + body.len()) as u32).to_be_bytes());
        head[16..20].copy_from_slice(b"RGB ");
        head[20..24].copy_from_slice(b"XYZ ");
        head[36..40].copy_from_slice(b"acsp");
        [head, table, body].concat()
    }

    #[test]
    fn tag_rejects_short_excessive_count_and_truncated_table() {
        assert!(tag(&[0u8; 131], b"rXYZ").is_none());

        // Tag count > 256 is rejected even if profile is long enough.
        let mut too_many = vec![0u8; 132 + 257 * 12];
        too_many[128..132].copy_from_slice(&257u32.to_be_bytes());
        too_many[132..136].copy_from_slice(b"rXYZ");
        assert!(tag(&too_many, b"rXYZ").is_none());

        // Truncated tag table (table_end > p.len()) is rejected.
        let mut truncated = vec![0u8; 132 + 12];
        truncated[128..132].copy_from_slice(&2u32.to_be_bytes());
        truncated[132..136].copy_from_slice(b"rXYZ");
        assert!(tag(&truncated, b"rXYZ").is_none());
    }

    #[test]
    fn tag_rejects_header_and_table_overlap() {
        let mut p = build_profile(DISPLAY_P3, &srgb_para());
        // Valid baseline passes.
        assert!(ToSrgb::new(&p).is_some());

        // Point first tag (rXYZ) offset to 20, aliasing the header PCS "XYZ " bytes.
        p[136..140].copy_from_slice(&20u32.to_be_bytes());
        p[140..144].copy_from_slice(&20u32.to_be_bytes());
        assert!(tag(&p, b"rXYZ").is_none());
        assert!(ToSrgb::new(&p).is_none());

        // Point offset into the tag table itself (< table_end = 132 + 6 * 12 = 204).
        p[136..140].copy_from_slice(&132u32.to_be_bytes());
        assert!(tag(&p, b"rXYZ").is_none());
        assert!(ToSrgb::new(&p).is_none());

        // Offset right at table_end (204) is accepted.
        p[136..140].copy_from_slice(&204u32.to_be_bytes());
        assert!(tag(&p, b"rXYZ").is_some());
    }

    #[test]
    fn curve_rejects_non_positive_gamma_and_non_positive_para_a() {
        // curv with n == 1 and gamma == 0.0.
        let p = build_profile(DISPLAY_P3, &gamma_curv(0));
        assert!(Curve::read(&p, b"rTRC").is_none());
        assert!(ToSrgb::new(&p).is_none());

        // para kind 0 with g <= 0.
        for g in [0.0, -2.2] {
            let p = build_profile(DISPLAY_P3, &para_tag(0, &[g]));
            assert!(Curve::read(&p, b"rTRC").is_none());
            assert!(ToSrgb::new(&p).is_none());
        }

        // para kind 0 with positive g succeeds (a is unused).
        let p = build_profile(DISPLAY_P3, &para_tag(0, &[2.2]));
        assert!(Curve::read(&p, b"rTRC").is_some());
        assert!(ToSrgb::new(&p).is_some());

        // para kinds 1..=4 reject a <= 0 (div-by-zero / inverted branch) and g <= 0.
        let cases: &[(u16, &[f64])] = &[
            (1, &[2.2, 0.0, 0.0]),
            (1, &[2.2, -1.0, 0.5]),
            (1, &[0.0, 1.0, 0.0]),
            (2, &[2.2, 0.0, 0.0, 0.1]),
            (2, &[2.2, -0.5, 0.5, 0.1]),
            (3, &[2.2, 0.0, 0.0, 0.1, 0.04]),
            (3, &[2.2, -1.0, 0.0, 0.1, 0.04]),
            (4, &[2.2, 0.0, 0.0, 0.1, 0.04, 0.0, 0.0]),
            (4, &[-1.0, 1.0, 0.0, 0.1, 0.04, 0.0, 0.0]),
        ];
        for &(kind, params) in cases {
            let p = build_profile(DISPLAY_P3, &para_tag(kind, params));
            assert!(
                Curve::read(&p, b"rTRC").is_none(),
                "expected rejection for kind {kind} params {params:?}"
            );
            assert!(ToSrgb::new(&p).is_none());
        }
    }

    #[test]
    fn curve_eval_guards_non_finite_output() {
        // Overflowing power in para type 1 produces +inf before guard -> clamped to 0.0.
        let overflow = Curve::Para(1, [1000.0, 2.0, 2.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(overflow.eval(1.0), 0.0);

        // NaN gamma -> 0.0.
        assert_eq!(Curve::Gamma(f32::NAN).eval(0.5), 0.0);

        // Normal gamma stays finite and in [0, 1].
        let y = Curve::Gamma(2.2).eval(0.5);
        assert!(y.is_finite() && y > 0.2 && y < 0.25, "{y}");
    }

    #[test]
    fn to_srgb_rejects_singular_zeroed_and_negative_luminance_primaries() {
        let curve = srgb_para();

        // Zeroed primaries.
        assert!(ToSrgb::new(&build_profile([[0.0; 3]; 3], &curve)).is_none());

        // Singular (collinear) primaries with positive Y.
        let singular = [[0.3, 0.3, 0.3], [0.3, 0.3, 0.3], [0.3, 0.3, 0.3]];
        assert!(ToSrgb::new(&build_profile(singular, &curve)).is_none());

        // Negative luminance on one primary.
        let neg_y = [[0.5, -0.1, 0.0], [0.3, 0.9, 0.05], [0.15, 0.2, 0.8]];
        assert!(ToSrgb::new(&build_profile(neg_y, &curve)).is_none());

        // Non-singular but total luminance <= 0.01.
        let tiny_y = [[0.005, 0.002, 0.0], [0.0, 0.005, 0.0], [0.0, 0.0, 0.002]];
        assert!(ToSrgb::new(&build_profile(tiny_y, &curve)).is_none());

        // Valid Display P3 is accepted.
        assert!(ToSrgb::new(&build_profile(DISPLAY_P3, &curve)).is_some());
    }
}
