//! Paint properties: backgrounds and gradients, shadows, transforms, filters and
//! blend modes.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use cssparser::{Parser, Token};
use weft_base::{BlendMode, Color, Filter};

use crate::color::color as parse_color;
use crate::computed::*;
use crate::value::*;

macro_rules! prop {
    ($name:expr, |$d:ident, $s:ident| $copy:expr, $parse:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|$d: &mut ComputedStyle, $s: &ComputedStyle| $copy),
            parse: $parse,
        }
    };
}

/// A property that is accepted and has no effect.
macro_rules! ignored {
    ($name:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: None,
            parse: parse_ignored,
        }
    };
}

pub(crate) static PROPS: &[PropDef] = &[
    prop!(
        "background-color",
        |d, s| d.background_color = s.background_color,
        parse_background_color
    ),
    prop!(
        "background-image",
        |d, s| d.background_image = s.background_image.clone(),
        parse_background_image
    ),
    prop!(
        "background-size",
        |d, s| d.background_size = s.background_size,
        parse_background_size
    ),
    prop!(
        "background",
        |d, s| {
            d.background_color = s.background_color;
            d.background_image = s.background_image.clone();
            d.background_size = s.background_size;
        },
        parse_background
    ),
    ignored!("background-repeat"),
    ignored!("background-position"),
    ignored!("background-position-x"),
    ignored!("background-position-y"),
    ignored!("background-origin"),
    ignored!("background-clip"),
    ignored!("background-attachment"),
    ignored!("-webkit-background-clip"),
    ignored!("text-shadow"),
    prop!(
        "box-shadow",
        |d, s| d.box_shadow = s.box_shadow.clone(),
        parse_box_shadow
    ),
    prop!(
        "transform",
        |d, s| d.transform = s.transform.clone(),
        parse_transform
    ),
    ignored!("translate"),
    ignored!("scale"),
    ignored!("rotate"),
    prop!(
        "transform-origin",
        |d, s| d.transform_origin = s.transform_origin,
        parse_transform_origin
    ),
    prop!("filter", |d, s| d.filter = s.filter.clone(), parse_filter),
    prop!(
        "backdrop-filter",
        |d, s| d.backdrop_filter = s.backdrop_filter.clone(),
        parse_backdrop_filter
    ),
    prop!(
        "-webkit-backdrop-filter",
        |d, s| d.backdrop_filter = s.backdrop_filter.clone(),
        parse_backdrop_filter
    ),
    prop!(
        "mix-blend-mode",
        |d, s| d.mix_blend_mode = s.mix_blend_mode,
        parse_mix_blend_mode
    ),
];

// ---------------------------------------------------------------------------
// Shared pieces

/// Consumes every remaining token.
fn parse_ignored(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    while p.next_including_whitespace().is_ok() {}
    Ok(nothing())
}

/// An optional `, <arg>` following the first function argument.
fn opt_arg<'i, T>(p: &mut Parser<'i>, f: impl FnOnce(&mut Parser<'i>) -> PResult<T>) -> Option<T> {
    p.try_parse(|p| {
        p.expect_comma()?;
        f(p)
    })
    .ok()
}

/// Consumes one identifier out of `names`; false (and no input consumed) otherwise.
fn skip_keyword(p: &mut Parser<'_>, names: &[&str]) -> bool {
    p.try_parse(|p| -> PResult<()> {
        let id = p.expect_ident()?;
        if names.iter().any(|k| id.eq_ignore_ascii_case(k)) {
            Ok(())
        } else {
            err()
        }
    })
    .is_ok()
}

/// One component of a `<position>`.
#[derive(Clone, Copy)]
enum Pos {
    Left,
    Right,
    Top,
    Bottom,
    Center,
    Len(LengthPct),
}

fn pos_token(p: &mut Parser<'_>, env: &Env) -> PResult<Pos> {
    let table = [
        ("left", Pos::Left),
        ("right", Pos::Right),
        ("top", Pos::Top),
        ("bottom", Pos::Bottom),
        ("center", Pos::Center),
    ];
    if let Ok(k) = p.try_parse(|p| keyword(p, &table)) {
        return Ok(k);
    }
    Ok(Pos::Len(length_pct(p, env)?))
}

fn x_of(p: Pos) -> Option<LengthPct> {
    match p {
        Pos::Left => Some(LengthPct::Percent(0.0)),
        Pos::Right => Some(LengthPct::Percent(1.0)),
        Pos::Center => Some(LengthPct::Percent(0.5)),
        Pos::Len(v) => Some(v),
        _ => None,
    }
}

fn y_of(p: Pos) -> Option<LengthPct> {
    match p {
        Pos::Top => Some(LengthPct::Percent(0.0)),
        Pos::Bottom => Some(LengthPct::Percent(1.0)),
        Pos::Center => Some(LengthPct::Percent(0.5)),
        Pos::Len(v) => Some(v),
        _ => None,
    }
}

/// Resolves one or two position components (keywords in either order) to `(x, y)`.
fn resolve_pair(a: Pos, b: Option<Pos>) -> PResult<(LengthPct, LengthPct)> {
    let half = LengthPct::Percent(0.5);
    let Some(b) = b else {
        return match a {
            Pos::Top | Pos::Bottom => Ok((half, y_of(a).unwrap_or(half))),
            _ => Ok((x_of(a).unwrap_or(half), half)),
        };
    };
    if let (Some(x), Some(y)) = (x_of(a), y_of(b)) {
        return Ok((x, y));
    }
    if let (Some(y), Some(x)) = (y_of(a), x_of(b)) {
        return Ok((x, y));
    }
    err()
}

// ---------------------------------------------------------------------------
// Backgrounds

fn parse_background_color(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let c = parse_color(p, env)?;
    Ok(set(move |s| s.background_color = c))
}

/// `none | url() | <gradient>`; `None` for the `none` keyword.
fn image(p: &mut Parser<'_>, env: &Env) -> PResult<Option<BgImage>> {
    let t = p.next()?.clone();
    match &t {
        Token::Ident(i) if i.eq_ignore_ascii_case("none") => Ok(None),
        Token::UnquotedUrl(u) => Ok(Some(BgImage::Url(u.to_string()))),
        Token::Function(name) => match name.to_ascii_lowercase().as_str() {
            "url" => {
                let text = p.parse_nested_block(|p| {
                    let s = p.expect_string()?.to_string();
                    p.expect_exhausted()?;
                    Ok(s)
                })?;
                Ok(Some(BgImage::Url(text)))
            }
            "linear-gradient" => Ok(Some(linear_gradient(p, env, false)?)),
            "repeating-linear-gradient" => Ok(Some(linear_gradient(p, env, true)?)),
            "radial-gradient" => Ok(Some(radial_gradient(p, env, false)?)),
            "repeating-radial-gradient" => Ok(Some(radial_gradient(p, env, true)?)),
            _ => err(),
        },
        _ => err(),
    }
}

fn parse_background_image(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let images: Vec<BgImage> = comma_list(p, |p| image(p, env))?
        .into_iter()
        .flatten()
        .collect();
    Ok(set(move |s| s.background_image = images.clone()))
}

/// `auto | <length-percentage>` as one `background-size` component (value discarded).
fn size_part(p: &mut Parser<'_>, env: &Env) -> PResult<()> {
    if try_ident(p, "auto") {
        return Ok(());
    }
    length_pct_nonneg(p, env)?;
    Ok(())
}

/// `cover | contain | <size-part>{1,2}`; explicit sizes are approximated by `Auto`.
fn bg_size(p: &mut Parser<'_>, env: &Env) -> PResult<BgSize> {
    if let Ok(s) =
        p.try_parse(|p| keyword(p, &[("cover", BgSize::Cover), ("contain", BgSize::Contain)]))
    {
        return Ok(s);
    }
    size_part(p, env)?;
    let _ = p.try_parse(|p| size_part(p, env));
    Ok(BgSize::Auto)
}

fn parse_background_size(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let size = comma_list(p, |p| bg_size(p, env))?
        .last()
        .copied()
        .unwrap_or(BgSize::Auto);
    Ok(set(move |s| s.background_size = size))
}

/// One shorthand layer.
struct Layer {
    image: Option<BgImage>,
    size: Option<BgSize>,
    color: Option<Color>,
}

/// `<position> [/ <bg-size>]`: the position is parsed and dropped.
fn bg_position_size(p: &mut Parser<'_>, env: &Env) -> PResult<Option<BgSize>> {
    pos_token(p, env)?;
    for _ in 0..3 {
        if p.try_parse(|p| pos_token(p, env)).is_err() {
            break;
        }
    }
    Ok(p.try_parse(|p| {
        p.expect_delim('/')?;
        bg_size(p, env)
    })
    .ok())
}

fn bg_layer(p: &mut Parser<'_>, env: &Env) -> PResult<Layer> {
    const IGNORED: &[&str] = &[
        "repeat",
        "repeat-x",
        "repeat-y",
        "no-repeat",
        "space",
        "round",
        "scroll",
        "fixed",
        "local",
        "border-box",
        "padding-box",
        "content-box",
        "text",
    ];
    let mut layer = Layer {
        image: None,
        size: None,
        color: None,
    };
    let (mut any, mut seen_image, mut seen_pos) = (false, false, false);
    while !p.is_exhausted() {
        any = true;
        if skip_keyword(p, IGNORED) {
            continue;
        }
        if !seen_pos && let Ok(size) = p.try_parse(|p| bg_position_size(p, env)) {
            seen_pos = true;
            if size.is_some() {
                layer.size = size;
            }
            continue;
        }
        if !seen_image && let Ok(img) = p.try_parse(|p| image(p, env)) {
            seen_image = true;
            layer.image = img;
            continue;
        }
        if layer.color.is_none()
            && let Ok(c) = p.try_parse(|p| parse_color(p, env))
        {
            layer.color = Some(c);
            continue;
        }
        return err();
    }
    if any { Ok(layer) } else { err() }
}

fn parse_background(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let layers = comma_list(p, |p| bg_layer(p, env))?;
    let Some((last, rest)) = layers.split_last() else {
        return err();
    };
    if rest.iter().any(|l| l.color.is_some()) {
        return err();
    }
    let color = last.color.unwrap_or(Color::TRANSPARENT);
    let size = layers
        .iter()
        .rev()
        .find_map(|l| l.size)
        .unwrap_or(BgSize::Auto);
    let images: Vec<BgImage> = layers.into_iter().filter_map(|l| l.image).collect();
    Ok(set(move |s| {
        s.background_color = color;
        s.background_image = images.clone();
        s.background_size = size;
    }))
}

// ---------------------------------------------------------------------------
// Gradients

/// A colour stop position: `<length-percentage>` (a bare `0` included).
fn stop_pos(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPct> {
    length_pct(p, env)
}

/// A comma-separated entry of a gradient's stop list.
enum StopItem {
    Stops(Vec<ColorStop>),
    Hint,
}

fn stop_item(p: &mut Parser<'_>, env: &Env) -> PResult<StopItem> {
    let hint = p.try_parse(|p| -> PResult<LengthPct> {
        let v = stop_pos(p, env)?;
        p.expect_exhausted()?;
        Ok(v)
    });
    if hint.is_ok() {
        return Ok(StopItem::Hint);
    }
    let color = parse_color(p, env)?;
    let first = p.try_parse(|p| stop_pos(p, env)).ok();
    let second = if first.is_some() {
        p.try_parse(|p| stop_pos(p, env)).ok()
    } else {
        None
    };
    let mut stops = vec![ColorStop { color, pos: first }];
    if second.is_some() {
        stops.push(ColorStop { color, pos: second });
    }
    Ok(StopItem::Stops(stops))
}

fn gradient_stops(p: &mut Parser<'_>, env: &Env) -> PResult<Vec<ColorStop>> {
    let mut stops = Vec::new();
    for item in comma_list(p, |p| stop_item(p, env))? {
        if let StopItem::Stops(s) = item {
            stops.extend(s);
        }
    }
    if stops.len() < 2 {
        return err();
    }
    Ok(stops)
}

/// `to <side-or-corner>` as an angle (corners approximate the magic-corner rule).
fn to_side(p: &mut Parser<'_>) -> PResult<f32> {
    let (mut h, mut v): (Option<bool>, Option<bool>) = (None, None);
    for _ in 0..2 {
        let Ok(id) = p.try_parse(|p| p.expect_ident().map(|s| s.to_ascii_lowercase())) else {
            break;
        };
        match id.as_str() {
            "left" if h.is_none() => h = Some(false),
            "right" if h.is_none() => h = Some(true),
            "top" if v.is_none() => v = Some(false),
            "bottom" if v.is_none() => v = Some(true),
            _ => return err(),
        }
    }
    match (h, v) {
        (None, None) => err(),
        (Some(false), None) => Ok(3.0 * FRAC_PI_2),
        (Some(true), None) => Ok(FRAC_PI_2),
        (None, Some(false)) => Ok(0.0),
        (None, Some(true)) => Ok(PI),
        (Some(true), Some(false)) => Ok(FRAC_PI_4),
        (Some(true), Some(true)) => Ok(3.0 * FRAC_PI_4),
        (Some(false), Some(true)) => Ok(5.0 * FRAC_PI_4),
        (Some(false), Some(false)) => Ok(7.0 * FRAC_PI_4),
    }
}

fn linear_angle(p: &mut Parser<'_>) -> PResult<f32> {
    let a = if try_ident(p, "to") {
        to_side(p)?
    } else {
        angle(p)?
    };
    p.expect_comma()?;
    Ok(a)
}

fn linear_gradient(p: &mut Parser<'_>, env: &Env, repeating: bool) -> PResult<BgImage> {
    p.parse_nested_block(|p| {
        let angle = p.try_parse(linear_angle).unwrap_or(PI);
        let stops = gradient_stops(p, env)?;
        Ok(BgImage::Linear {
            angle,
            stops,
            repeating,
        })
    })
}

/// `[<shape> || <size>] [at <position>] ,`; size values are parsed and dropped.
fn radial_config(p: &mut Parser<'_>, env: &Env) -> PResult<(RadialShape, (LengthPct, LengthPct))> {
    const SIZES: &[&str] = &[
        "closest-side",
        "closest-corner",
        "farthest-side",
        "farthest-corner",
    ];
    let shapes = [
        ("circle", RadialShape::Circle),
        ("ellipse", RadialShape::Ellipse),
    ];
    let mut shape = RadialShape::Ellipse;
    let mut at = (LengthPct::Percent(0.5), LengthPct::Percent(0.5));
    let mut any = false;
    loop {
        if try_ident(p, "at") {
            let a = pos_token(p, env)?;
            let b = p.try_parse(|p| pos_token(p, env)).ok();
            at = resolve_pair(a, b)?;
            any = true;
            break;
        }
        if let Ok(s) = p.try_parse(|p| keyword(p, &shapes)) {
            shape = s;
        } else if !skip_keyword(p, SIZES) && p.try_parse(|p| len(p, env)).is_err() {
            break;
        }
        any = true;
    }
    if !any {
        return err();
    }
    p.expect_comma()?;
    Ok((shape, at))
}

fn radial_gradient(p: &mut Parser<'_>, env: &Env, repeating: bool) -> PResult<BgImage> {
    p.parse_nested_block(|p| {
        let default = (
            RadialShape::Ellipse,
            (LengthPct::Percent(0.5), LengthPct::Percent(0.5)),
        );
        let (shape, at) = p.try_parse(|p| radial_config(p, env)).unwrap_or(default);
        let stops = gradient_stops(p, env)?;
        Ok(BgImage::Radial {
            shape,
            at,
            stops,
            repeating,
        })
    })
}

// ---------------------------------------------------------------------------
// Shadows

/// `<length>{2,4}`: x, y, blur (≥ 0), spread.
fn shadow_lengths(p: &mut Parser<'_>, env: &Env) -> PResult<[f32; 4]> {
    let x = length(p, env)?;
    let y = length(p, env)?;
    let mut out = [x, y, 0.0, 0.0];
    if let Ok(blur) = p.try_parse(|p| length(p, env)) {
        if blur < 0.0 {
            return err();
        }
        out[2] = blur;
        if let Ok(spread) = p.try_parse(|p| length(p, env)) {
            out[3] = spread;
        }
    }
    Ok(out)
}

fn shadow(p: &mut Parser<'_>, env: &Env) -> PResult<BoxShadow> {
    let mut inset = false;
    let mut color = None;
    let mut lens = None;
    loop {
        if !inset && try_ident(p, "inset") {
            inset = true;
        } else if color.is_none()
            && let Ok(c) = p.try_parse(|p| parse_color(p, env))
        {
            color = Some(c);
        } else if lens.is_none() {
            lens = Some(shadow_lengths(p, env)?);
        } else {
            break;
        }
    }
    let Some([x, y, blur, spread]) = lens else {
        return err();
    };
    let color = match color {
        Some(c) => c,
        None => {
            env.mark();
            env.current
        }
    };
    Ok(BoxShadow {
        x,
        y,
        blur,
        spread,
        color,
        inset,
    })
}

fn parse_box_shadow(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let v = if try_ident(p, "none") {
        Vec::new()
    } else {
        comma_list(p, |p| shadow(p, env))?
    };
    Ok(set(move |s| s.box_shadow = v.clone()))
}

// ---------------------------------------------------------------------------
// Transforms

/// `n` comma-separated numbers.
fn comma_numbers(p: &mut Parser<'_>, env: &Env, n: usize) -> PResult<Vec<f32>> {
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        if i > 0 {
            p.expect_comma()?;
        }
        v.push(number(p, env)?);
    }
    Ok(v)
}

fn transform_fn(p: &mut Parser<'_>, env: &Env) -> PResult<TransformOp> {
    let name = p.expect_function()?.to_ascii_lowercase();
    let zero = LengthPct::Px(0.0);
    p.parse_nested_block(|p| {
        let op = match name.as_str() {
            "translate" => {
                let x = length_pct(p, env)?;
                let y = opt_arg(p, |p| length_pct(p, env)).unwrap_or(zero);
                TransformOp::Translate(x, y)
            }
            "translatex" => TransformOp::Translate(length_pct(p, env)?, zero),
            "translatey" => TransformOp::Translate(zero, length_pct(p, env)?),
            "translate3d" => {
                let x = length_pct(p, env)?;
                p.expect_comma()?;
                let y = length_pct(p, env)?;
                p.expect_comma()?;
                length(p, env)?;
                TransformOp::Translate(x, y)
            }
            "scale" => {
                let x = number_or_percent(p, env)?;
                let y = opt_arg(p, |p| number_or_percent(p, env)).unwrap_or(x);
                TransformOp::Scale(x, y)
            }
            "scalex" => TransformOp::Scale(number_or_percent(p, env)?, 1.0),
            "scaley" => TransformOp::Scale(1.0, number_or_percent(p, env)?),
            "scale3d" => {
                let x = number_or_percent(p, env)?;
                p.expect_comma()?;
                let y = number_or_percent(p, env)?;
                p.expect_comma()?;
                number_or_percent(p, env)?;
                TransformOp::Scale(x, y)
            }
            "rotate" | "rotatez" => TransformOp::Rotate(angle(p)?),
            "skew" => {
                let x = angle(p)?;
                let y = opt_arg(p, angle).unwrap_or(0.0);
                TransformOp::Skew(x, y)
            }
            "skewx" => TransformOp::Skew(angle(p)?, 0.0),
            "skewy" => TransformOp::Skew(0.0, angle(p)?),
            "matrix" => {
                let m = comma_numbers(p, env, 6)?;
                TransformOp::Matrix([m[0], m[1], m[2], m[3], m[4], m[5]])
            }
            "matrix3d" => {
                let m = comma_numbers(p, env, 16)?;
                TransformOp::Matrix([m[0], m[1], m[4], m[5], m[12], m[13]])
            }
            _ => return err(),
        };
        p.expect_exhausted()?;
        Ok(op)
    })
}

fn parse_transform(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let mut ops = Vec::new();
    if !try_ident(p, "none") {
        loop {
            ops.push(transform_fn(p, env)?);
            if p.is_exhausted() {
                break;
            }
        }
    }
    Ok(set(move |s| s.transform = ops.clone()))
}

fn parse_transform_origin(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let a = pos_token(p, env)?;
    let b = p.try_parse(|p| pos_token(p, env)).ok();
    if b.is_some() {
        let _ = p.try_parse(|p| length(p, env));
    }
    let origin = resolve_pair(a, b)?;
    Ok(set(move |s| s.transform_origin = origin))
}

// ---------------------------------------------------------------------------
// Filters

/// `<number> | <percentage>`, default 1; `clamp` caps it at 1 (grayscale, sepia, invert, opacity).
fn filter_amount(p: &mut Parser<'_>, env: &Env, clamp: bool) -> PResult<f32> {
    if p.is_exhausted() {
        return Ok(1.0);
    }
    let v = number_or_percent(p, env)?;
    if v < 0.0 {
        return err();
    }
    Ok(if clamp { v.min(1.0) } else { v })
}

fn drop_shadow(p: &mut Parser<'_>, env: &Env) -> PResult<Filter> {
    let mut color = p.try_parse(|p| parse_color(p, env)).ok();
    let x = length(p, env)?;
    let y = length(p, env)?;
    let blur = match p.try_parse(|p| length(p, env)) {
        Ok(b) if b < 0.0 => return err(),
        Ok(b) => b,
        Err(_) => 0.0,
    };
    if color.is_none() {
        color = p.try_parse(|p| parse_color(p, env)).ok();
    }
    let color = match color {
        Some(c) => c,
        None => {
            env.mark();
            env.current
        }
    };
    Ok(Filter::DropShadow { x, y, blur, color })
}

fn filter_fn(p: &mut Parser<'_>, env: &Env) -> PResult<Filter> {
    let name = p.expect_function()?.to_ascii_lowercase();
    p.parse_nested_block(|p| {
        let f = match name.as_str() {
            "blur" => Filter::Blur(if p.is_exhausted() {
                0.0
            } else {
                length_nonneg(p, env)?
            }),
            "brightness" => Filter::Brightness(filter_amount(p, env, false)?),
            "contrast" => Filter::Contrast(filter_amount(p, env, false)?),
            "saturate" => Filter::Saturate(filter_amount(p, env, false)?),
            "grayscale" => Filter::Grayscale(filter_amount(p, env, true)?),
            "sepia" => Filter::Sepia(filter_amount(p, env, true)?),
            "invert" => Filter::Invert(filter_amount(p, env, true)?),
            "opacity" => Filter::Opacity(filter_amount(p, env, true)?),
            "hue-rotate" => Filter::HueRotate(if p.is_exhausted() { 0.0 } else { angle(p)? }),
            "drop-shadow" => drop_shadow(p, env)?,
            _ => return err(),
        };
        p.expect_exhausted()?;
        Ok(f)
    })
}

fn filter_list(p: &mut Parser<'_>, env: &Env) -> PResult<Vec<Filter>> {
    let mut list = Vec::new();
    if !try_ident(p, "none") {
        loop {
            list.push(filter_fn(p, env)?);
            if p.is_exhausted() {
                break;
            }
        }
    }
    Ok(list)
}

fn parse_filter(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let list = filter_list(p, env)?;
    Ok(set(move |s| s.filter = list.clone()))
}

fn parse_backdrop_filter(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let list = filter_list(p, env)?;
    Ok(set(move |s| s.backdrop_filter = list.clone()))
}

// ---------------------------------------------------------------------------
// Blend mode

fn parse_mix_blend_mode(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let mode = keyword(
        p,
        &[
            ("normal", BlendMode::Normal),
            ("multiply", BlendMode::Multiply),
            ("screen", BlendMode::Screen),
            ("overlay", BlendMode::Overlay),
            ("darken", BlendMode::Darken),
            ("lighten", BlendMode::Lighten),
            ("plus-lighter", BlendMode::Plus),
            ("destination-out", BlendMode::DestinationOut),
            ("destination-in", BlendMode::DestinationIn),
        ],
    )?;
    Ok(set(move |s| s.mix_blend_mode = mode))
}
