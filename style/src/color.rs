//! CSS `<color>` parsing: hex, named, system colours, `rgb() hsl() hwb() lab()
//! lch() oklab() oklch() color()`, `color-mix()`, `light-dark()`, `currentcolor`.
//!
//! Every colour ends up as non-premultiplied sRGB in `weft_base::Color`;
//! out-of-gamut channels are clipped to 0..1. Colours that depend on the theme
//! or on `currentcolor` call `Env::mark` so the declaration is re-parsed per element.

use cssparser::color::{parse_hash_color, parse_named_color};
use cssparser::{Parser, Token};
use weft_base::{Color, ThemeMode};

use crate::value::{Env, PResult, err, keyword};

type V3 = [f32; 3];
type M3 = [V3; 3];

// ---------------------------------------------------------------------------
// Entry points

/// Parses one `<color>` from `p`.
pub(crate) fn color(p: &mut Parser<'_>, env: &Env) -> PResult<Color> {
    let tok = p.next()?.clone();
    match &tok {
        Token::Hash(h) | Token::IDHash(h) => {
            let (r, g, b, a) = parse_hash_color(h.as_bytes()).or_else(|_| err())?;
            Ok(Color::new(
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                a,
            ))
        }
        Token::Ident(name) => {
            let lower = name.to_ascii_lowercase();
            ident_color(&lower, env)
        }
        Token::Function(name) => {
            let lower = name.to_ascii_lowercase();
            function_color(p, &lower, env)
        }
        _ => err(),
    }
}

fn ident_color(name: &str, env: &Env) -> PResult<Color> {
    if name == "transparent" {
        return Ok(Color::TRANSPARENT);
    }
    if name == "currentcolor" {
        env.mark();
        return Ok(env.current);
    }
    if let Ok((r, g, b)) = parse_named_color(name) {
        return Ok(Color::rgba8(r, g, b, 255));
    }
    match system_color(name) {
        Some((dark, light)) => {
            env.mark();
            Ok(if env.theme == ThemeMode::Light {
                light
            } else {
                dark
            })
        }
        None => err(),
    }
}

fn function_color(p: &mut Parser<'_>, name: &str, env: &Env) -> PResult<Color> {
    match name {
        "rgb" | "rgba" => p.parse_nested_block(rgb_fn),
        "hsl" | "hsla" => p.parse_nested_block(hsl_fn),
        "hwb" => p.parse_nested_block(hwb_fn),
        "lab" => p.parse_nested_block(lab_fn),
        "lch" => p.parse_nested_block(lch_fn),
        "oklab" => p.parse_nested_block(oklab_fn),
        "oklch" => p.parse_nested_block(oklch_fn),
        "color" => p.parse_nested_block(color_fn),
        "color-mix" => p.parse_nested_block(|p| color_mix_fn(p, env)),
        "light-dark" => p.parse_nested_block(|p| {
            env.mark();
            let light = color(p, env)?;
            p.expect_comma()?;
            let dark = color(p, env)?;
            Ok(if env.theme == ThemeMode::Light {
                light
            } else {
                dark
            })
        }),
        _ => err(),
    }
}

// ---------------------------------------------------------------------------
// System colours: (dark, light)

fn hex(h: u32) -> Color {
    Color::rgba8((h >> 16) as u8, (h >> 8) as u8, h as u8, 255)
}

fn system_color(name: &str) -> Option<(Color, Color)> {
    Some(match name {
        "canvas" => (hex(0x1e1e1e), hex(0xffffff)),
        "canvastext" | "fieldtext" | "buttontext" | "marktext" => (hex(0xf2f2f2), hex(0x1a1a1a)),
        "field" => (hex(0x262626), hex(0xffffff)),
        "buttonface" => (hex(0x3a3a3a), hex(0xefefef)),
        "buttonborder" => (hex(0x5a5a5a), hex(0x767676)),
        "linktext" => (hex(0x6cb2ff), hex(0x0b57d0)),
        "visitedtext" => (hex(0xb48cff), hex(0x551a8b)),
        "activetext" => (hex(0xff6b6b), hex(0xee0000)),
        "highlight" => (
            Color::new(59.0 / 255.0, 130.0 / 255.0, 246.0 / 255.0, 0.55),
            Color::new(0.0, 102.0 / 255.0, 1.0, 0.30),
        ),
        "highlighttext" => (hex(0xffffff), hex(0x1a1a1a)),
        "graytext" => (hex(0x8a8a8a), hex(0x6b6b6b)),
        "accentcolor" => (hex(0x3b82f6), hex(0x3b82f6)),
        "accentcolortext" => (hex(0xffffff), hex(0xffffff)),
        "mark" => (hex(0x6b5900), hex(0xfff3a0)),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// Component parsing

/// A `<number>` or `<percentage>` (100% = `pct`); `none` is 0.
fn comp(p: &mut Parser<'_>, pct: f32) -> PResult<f32> {
    let t = p.next()?.clone();
    match &t {
        Token::Number { value, .. } => Ok(*value),
        Token::Percentage { unit_value, .. } => Ok(*unit_value * pct),
        Token::Ident(n) if n.eq_ignore_ascii_case("none") => Ok(0.0),
        _ => err(),
    }
}

/// A hue in degrees: a number or an angle in `deg rad grad turn`; `none` is 0.
fn hue(p: &mut Parser<'_>) -> PResult<f32> {
    let t = p.next()?.clone();
    match &t {
        Token::Number { value, .. } => Ok(*value),
        Token::Dimension { value, unit, .. } => match unit.to_ascii_lowercase().as_str() {
            "deg" => Ok(*value),
            "rad" => Ok(value.to_degrees()),
            "grad" => Ok(*value * 0.9),
            "turn" => Ok(*value * 360.0),
            _ => err(),
        },
        Token::Ident(n) if n.eq_ignore_ascii_case("none") => Ok(0.0),
        _ => err(),
    }
}

/// The optional alpha after the components: `, a` (legacy) or `/ a` (modern).
fn alpha_tail(p: &mut Parser<'_>, legacy: bool) -> PResult<f32> {
    let has = if legacy {
        p.try_parse(|p| p.expect_comma()).is_ok()
    } else {
        p.try_parse(|p| p.expect_delim('/')).is_ok()
    };
    if has {
        Ok(comp(p, 1.0)?.clamp(0.0, 1.0))
    } else {
        Ok(1.0)
    }
}

/// Three components (parsed by `f(parser, index)`) and an alpha. `legacy_ok`
/// allows the comma-separated form, detected by a comma after the first component.
fn triple(
    p: &mut Parser<'_>,
    legacy_ok: bool,
    mut f: impl FnMut(&mut Parser<'_>, usize) -> PResult<f32>,
) -> PResult<(V3, f32)> {
    let a = f(p, 0)?;
    let legacy = legacy_ok && p.try_parse(|p| p.expect_comma()).is_ok();
    let b = f(p, 1)?;
    if legacy {
        p.expect_comma()?;
    }
    let c = f(p, 2)?;
    let alpha = alpha_tail(p, legacy)?;
    Ok(([a, b, c], alpha))
}

fn finish_srgb(c: V3, a: f32) -> Color {
    Color::new(
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
        a,
    )
}

fn rgb_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let (c, a) = triple(p, true, |p, _| comp(p, 255.0))?;
    Ok(finish_srgb(c.map(|v| v / 255.0), a))
}

fn hsl_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let ([h, s, l], a) = triple(p, true, |p, i| if i == 0 { hue(p) } else { comp(p, 100.0) })?;
    Ok(finish_srgb(
        hsl_to_srgb(h, (s / 100.0).clamp(0.0, 1.0), (l / 100.0).clamp(0.0, 1.0)),
        a,
    ))
}

fn hwb_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let ([h, w, b], a) = triple(
        p,
        false,
        |p, i| if i == 0 { hue(p) } else { comp(p, 100.0) },
    )?;
    Ok(finish_srgb(hwb_to_srgb(h, w / 100.0, b / 100.0), a))
}

fn lab_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let ([l, a, b], alpha) = triple(p, false, |p, i| comp(p, if i == 0 { 100.0 } else { 125.0 }))?;
    Ok(finish_srgb(
        Space::Lab.to_srgb([l.clamp(0.0, 100.0), a, b]),
        alpha,
    ))
}

fn lch_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let ([l, c, h], alpha) = triple(p, false, |p, i| match i {
        0 => comp(p, 100.0),
        1 => comp(p, 150.0),
        _ => hue(p),
    })?;
    Ok(finish_srgb(
        Space::Lch.to_srgb([l.clamp(0.0, 100.0), c.max(0.0), h]),
        alpha,
    ))
}

fn oklab_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let ([l, a, b], alpha) = triple(p, false, |p, i| comp(p, if i == 0 { 1.0 } else { 0.4 }))?;
    Ok(finish_srgb(
        Space::Oklab.to_srgb([l.clamp(0.0, 1.0), a, b]),
        alpha,
    ))
}

fn oklch_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let ([l, c, h], alpha) = triple(p, false, |p, i| match i {
        0 => comp(p, 1.0),
        1 => comp(p, 0.4),
        _ => hue(p),
    })?;
    Ok(finish_srgb(
        Space::Oklch.to_srgb([l.clamp(0.0, 1.0), c.max(0.0), h]),
        alpha,
    ))
}

/// `color(<space> c1 c2 c3 [/ a])` for `srgb srgb-linear display-p3 xyz xyz-d65 xyz-d50`.
fn color_fn(p: &mut Parser<'_>) -> PResult<Color> {
    let space = p.expect_ident()?.to_ascii_lowercase();
    let ([a, b, c], alpha) = triple(p, false, |p, _| comp(p, 1.0))?;
    let v = [a, b, c];
    let rgb = match space.as_str() {
        "srgb" => v,
        "srgb-linear" => v.map(linear_to_srgb),
        "display-p3" => {
            let lin = v.map(srgb_to_linear);
            xyz_to_srgb(mul(&P3_TO_XYZ, lin))
        }
        "xyz" | "xyz-d65" => xyz_to_srgb(v),
        "xyz-d50" => xyz_to_srgb(mul(&D50_TO_D65, v)),
        _ => return err(),
    };
    Ok(finish_srgb(rgb, alpha))
}

// ---------------------------------------------------------------------------
// color-mix()

#[derive(Clone, Copy)]
enum HueMethod {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

#[derive(Clone, Copy)]
enum Space {
    Srgb,
    SrgbLinear,
    Oklab,
    Oklch,
    Lab,
    Lch,
    Hsl,
    Hwb,
}

impl Space {
    fn from_name(name: &str) -> Option<Space> {
        Some(match name {
            "srgb" => Space::Srgb,
            "srgb-linear" => Space::SrgbLinear,
            "oklab" => Space::Oklab,
            "oklch" => Space::Oklch,
            "lab" => Space::Lab,
            "lch" => Space::Lch,
            "hsl" => Space::Hsl,
            "hwb" => Space::Hwb,
            _ => return None,
        })
    }

    /// Index of the hue component of a polar space.
    fn hue_index(self) -> Option<usize> {
        match self {
            Space::Hsl | Space::Hwb => Some(0),
            Space::Lch | Space::Oklch => Some(2),
            _ => None,
        }
    }

    /// Components of an sRGB colour in this space; a powerless hue is NaN.
    fn from_srgb(self, c: V3) -> V3 {
        match self {
            Space::Srgb => c,
            Space::SrgbLinear => c.map(srgb_to_linear),
            Space::Oklab => lin_to_oklab(c.map(srgb_to_linear)),
            Space::Oklch => to_polar(lin_to_oklab(c.map(srgb_to_linear)), 2e-4),
            Space::Lab => srgb_to_lab(c),
            Space::Lch => to_polar(srgb_to_lab(c), 0.02),
            Space::Hsl => srgb_to_hsl(c),
            Space::Hwb => {
                let [h, _, _] = srgb_to_hsl(c);
                let max = c[0].max(c[1]).max(c[2]);
                let min = c[0].min(c[1]).min(c[2]);
                [h, min, 1.0 - max]
            }
        }
    }

    /// sRGB (unclipped) from components in this space; NaN components count as 0.
    fn to_srgb(self, v: V3) -> V3 {
        let v = v.map(|x| if x.is_nan() { 0.0 } else { x });
        match self {
            Space::Srgb => v,
            Space::SrgbLinear => v.map(linear_to_srgb),
            Space::Oklab => oklab_to_srgb(v),
            Space::Oklch => oklab_to_srgb(from_polar(v)),
            Space::Lab => lab_to_srgb(v),
            Space::Lch => lab_to_srgb(from_polar(v)),
            Space::Hsl => hsl_to_srgb(v[0], v[1].max(0.0), v[2]),
            Space::Hwb => hwb_to_srgb(v[0], v[1], v[2]),
        }
    }
}

/// A `<percentage>` between 0% and 100% as 0..1.
fn mix_percent(p: &mut Parser<'_>) -> PResult<f32> {
    let t = p.next()?.clone();
    match &t {
        Token::Percentage { unit_value, .. } if (0.0..=1.0).contains(unit_value) => Ok(*unit_value),
        _ => err(),
    }
}

/// `<color> <percentage>?` or `<percentage> <color>`.
fn mix_item(p: &mut Parser<'_>, env: &Env) -> PResult<(Color, Option<f32>)> {
    let before = p.try_parse(mix_percent).ok();
    let c = color(p, env)?;
    let after = if before.is_none() {
        p.try_parse(mix_percent).ok()
    } else {
        None
    };
    Ok((c, before.or(after)))
}

fn color_mix_fn(p: &mut Parser<'_>, env: &Env) -> PResult<Color> {
    p.expect_ident_matching("in")?;
    let space_name = p.expect_ident()?.to_ascii_lowercase();
    let Some(space) = Space::from_name(&space_name) else {
        return err();
    };
    let method = p.try_parse(|p| -> PResult<HueMethod> {
        let m = keyword(
            p,
            &[
                ("shorter", HueMethod::Shorter),
                ("longer", HueMethod::Longer),
                ("increasing", HueMethod::Increasing),
                ("decreasing", HueMethod::Decreasing),
            ],
        )?;
        p.expect_ident_matching("hue")?;
        Ok(m)
    });
    if method.is_ok() && space.hue_index().is_none() {
        return err();
    }
    let method = method.unwrap_or(HueMethod::Shorter);
    p.expect_comma()?;
    let (c1, p1) = mix_item(p, env)?;
    p.expect_comma()?;
    let (c2, p2) = mix_item(p, env)?;
    match mix(space, method, (c1, p1), (c2, p2)) {
        Some(c) => Ok(c),
        None => err(),
    }
}

/// Interpolates two colours in `space` (CSS Color 4 §12): percentages are
/// normalised, rectangular components and alpha are premultiplied, a missing
/// (powerless) component takes the other colour's value.
fn mix(
    space: Space,
    method: HueMethod,
    a: (Color, Option<f32>),
    b: (Color, Option<f32>),
) -> Option<Color> {
    let (p1, p2) = match (a.1, b.1) {
        (None, None) => (0.5, 0.5),
        (Some(x), None) => (x, 1.0 - x),
        (None, Some(y)) => (1.0 - y, y),
        (Some(x), Some(y)) => (x, y),
    };
    let sum = p1 + p2;
    if sum <= 0.0 {
        return None;
    }
    let alpha_mult = sum.min(1.0);
    let (w1, w2) = (p1 / sum, p2 / sum);
    let (a1, a2) = (a.0.a, b.0.a);

    let mut v1 = space.from_srgb([a.0.r, a.0.g, a.0.b]);
    let mut v2 = space.from_srgb([b.0.r, b.0.g, b.0.b]);
    for i in 0..3 {
        if v1[i].is_nan() && !v2[i].is_nan() {
            v1[i] = v2[i];
        } else if v2[i].is_nan() && !v1[i].is_nan() {
            v2[i] = v1[i];
        }
    }
    let nan0 = |x: f32| if x.is_nan() { 0.0 } else { x };
    let hue_idx = space.hue_index();
    if let Some(i) = hue_idx
        && !v1[i].is_nan()
    {
        let (h1, h2) = fix_hues(v1[i], v2[i], method);
        v1[i] = h1;
        v2[i] = h2;
    }

    let alpha = a1 * w1 + a2 * w2;
    let mut out = [0.0; 3];
    for i in 0..3 {
        out[i] = if Some(i) == hue_idx {
            nan0(v1[i]) * w1 + nan0(v2[i]) * w2
        } else {
            let premul = nan0(v1[i]) * a1 * w1 + nan0(v2[i]) * a2 * w2;
            if alpha > 0.0 { premul / alpha } else { 0.0 }
        };
    }
    Some(finish_srgb(space.to_srgb(out), alpha * alpha_mult))
}

/// Adjusts two hues (degrees) so that linear interpolation follows `method`.
fn fix_hues(h1: f32, h2: f32, method: HueMethod) -> (f32, f32) {
    let mut h1 = h1.rem_euclid(360.0);
    let mut h2 = h2.rem_euclid(360.0);
    let d = h2 - h1;
    match method {
        HueMethod::Shorter => {
            if d > 180.0 {
                h1 += 360.0;
            } else if d < -180.0 {
                h2 += 360.0;
            }
        }
        HueMethod::Longer => {
            if 0.0 < d && d < 180.0 {
                h1 += 360.0;
            } else if -180.0 < d && d <= 0.0 {
                h2 += 360.0;
            }
        }
        HueMethod::Increasing => {
            if h2 < h1 {
                h2 += 360.0;
            }
        }
        HueMethod::Decreasing => {
            if h1 < h2 {
                h1 += 360.0;
            }
        }
    }
    (h1, h2)
}

// ---------------------------------------------------------------------------
// Colour-space conversions

fn srgb_to_linear(c: f32) -> f32 {
    let a = c.abs();
    let l = if a <= 0.04045 {
        a / 12.92
    } else {
        ((a + 0.055) / 1.055).powf(2.4)
    };
    l.copysign(c)
}

fn linear_to_srgb(c: f32) -> f32 {
    let a = c.abs();
    let g = if a <= 0.0031308 {
        a * 12.92
    } else {
        1.055 * a.powf(1.0 / 2.4) - 0.055
    };
    g.copysign(c)
}

fn mul(m: &M3, v: V3) -> V3 {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

const SRGB_TO_XYZ: M3 = [
    [0.412_390_8, 0.357_584_34, 0.180_480_8],
    [0.212_639, 0.715_168_7, 0.072_192_32],
    [0.019_330_818, 0.119_194_78, 0.950_532_15],
];

const XYZ_TO_SRGB: M3 = [
    [3.240_97, -1.537_383_2, -0.498_610_76],
    [-0.969_243_65, 1.875_967_5, 0.041_555_06],
    [0.055_630_08, -0.203_976_96, 1.056_971_5],
];

const P3_TO_XYZ: M3 = [
    [0.486_570_95, 0.265_667_7, 0.198_217_29],
    [0.228_974_56, 0.691_738_5, 0.079_286_91],
    [0.0, 0.045_113_38, 1.043_944_4],
];

/// Bradford chromatic adaptation D50 → D65.
const D50_TO_D65: M3 = [
    [0.955_473_4, -0.023_098_55, 0.063_259_24],
    [-0.028_369_71, 1.009_995_4, 0.021_041_44],
    [0.012_314_015, -0.020_507_65, 1.330_365_9],
];

/// Bradford chromatic adaptation D65 → D50.
const D65_TO_D50: M3 = [
    [1.047_929_8, 0.022_946_87, -0.050_192_266],
    [0.029_627_81, 0.990_434_4, -0.017_073_8],
    [-0.009_243_041, 0.015_055_19, 0.751_874_3],
];

/// D50 reference white (XYZ).
const D50_WHITE: V3 = [0.964_295_7, 1.0, 0.825_104_6];

const LAB_EPS: f32 = 216.0 / 24389.0;
const LAB_KAPPA: f32 = 24389.0 / 27.0;

/// XYZ (D65) → gamma-encoded sRGB.
fn xyz_to_srgb(xyz: V3) -> V3 {
    mul(&XYZ_TO_SRGB, xyz).map(linear_to_srgb)
}

fn lab_to_srgb([l, a, b]: V3) -> V3 {
    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;
    let inv = |f: f32| {
        let f3 = f * f * f;
        if f3 > LAB_EPS {
            f3
        } else {
            (116.0 * f - 16.0) / LAB_KAPPA
        }
    };
    let y = if l > LAB_KAPPA * LAB_EPS {
        fy * fy * fy
    } else {
        l / LAB_KAPPA
    };
    let xyz_d50 = [
        inv(fx) * D50_WHITE[0],
        y * D50_WHITE[1],
        inv(fz) * D50_WHITE[2],
    ];
    xyz_to_srgb(mul(&D50_TO_D65, xyz_d50))
}

fn srgb_to_lab(c: V3) -> V3 {
    let xyz_d65 = mul(&SRGB_TO_XYZ, c.map(srgb_to_linear));
    let xyz = mul(&D65_TO_D50, xyz_d65);
    let f = |t: f32| {
        if t > LAB_EPS {
            t.cbrt()
        } else {
            (LAB_KAPPA * t + 16.0) / 116.0
        }
    };
    let fx = f(xyz[0] / D50_WHITE[0]);
    let fy = f(xyz[1] / D50_WHITE[1]);
    let fz = f(xyz[2] / D50_WHITE[2]);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Björn Ottosson's OKLab, from linear sRGB.
fn lin_to_oklab([r, g, b]: V3) -> V3 {
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn oklab_to_srgb([l, a, b]: V3) -> V3 {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_93 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(linear_to_srgb)
}

/// `(L, a, b)` → `(L, C, h°)`; the hue is NaN (powerless) below `eps` chroma.
fn to_polar([l, a, b]: V3, eps: f32) -> V3 {
    let c = a.hypot(b);
    let h = if c < eps {
        f32::NAN
    } else {
        b.atan2(a).to_degrees().rem_euclid(360.0)
    };
    [l, c, h]
}

fn from_polar([l, c, h]: V3) -> V3 {
    let (s, co) = h.to_radians().sin_cos();
    [l, c * co, c * s]
}

fn hsl_to_srgb(h: f32, s: f32, l: f32) -> V3 {
    let h = h.rem_euclid(360.0);
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [f(0.0), f(8.0), f(4.0)]
}

/// `[h°, s, l]`; the hue is NaN for greys.
fn srgb_to_hsl([r, g, b]: V3) -> V3 {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let l = (max + min) / 2.0;
    if d < 1e-6 {
        return [f32::NAN, 0.0, l];
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-9);
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [(h * 60.0).rem_euclid(360.0), s, l]
}

fn hwb_to_srgb(h: f32, w: f32, b: f32) -> V3 {
    let (w, b) = (w.max(0.0), b.max(0.0));
    if w + b >= 1.0 {
        let g = w / (w + b);
        return [g, g, g];
    }
    hsl_to_srgb(h, 1.0, 0.5).map(|c| c * (1.0 - w - b) + w)
}
