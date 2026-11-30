//! `@media` queries and `@supports` conditions.

use std::cell::Cell;

use cssparser::{Parser, Token};
use weft_base::ThemeMode;

use crate::StyleContext;
use crate::decl::{build_decl, scan_value};
use crate::selector::SelectorSet;
use crate::value::{Env, PResult, err, lp, try_ident};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Width,
    Height,
}

/// `min <= value <= max` over an axis (either side optional, each inclusive or not).
#[derive(Clone, Copy, Debug)]
struct Range {
    axis: Axis,
    min: Option<(f32, bool)>,
    max: Option<(f32, bool)>,
}

#[derive(Clone, Debug)]
enum Feature {
    Range(Range),
    ColorScheme(ThemeMode),
    ReducedMotion(bool),
    Landscape(bool),
    /// A feature whose truth does not depend on the context.
    Fixed(bool),
}

#[derive(Clone, Debug)]
enum Cond {
    Feature(Feature),
    Not(Box<Cond>),
    And(Vec<Cond>),
    Or(Vec<Cond>),
}

#[derive(Clone, Debug)]
struct Query {
    negate: bool,
    /// `screen` / `all` (true) or `print` and others (false).
    type_matches: bool,
    cond: Option<Cond>,
}

/// A comma-separated media query list; true when any query is.
#[derive(Clone, Debug)]
pub(crate) struct MediaList(Vec<Query>);

impl MediaList {
    pub fn parse(p: &mut Parser<'_>) -> PResult<MediaList> {
        p.skip_whitespace();
        if p.is_exhausted() {
            return Ok(MediaList(vec![Query {
                negate: false,
                type_matches: true,
                cond: None,
            }]));
        }
        let queries = p.parse_comma_separated(|p| {
            let q = parse_query(p)?;
            p.expect_exhausted()?;
            Ok(q)
        })?;
        Ok(MediaList(queries))
    }

    pub fn matches(&self, cx: &StyleContext) -> bool {
        self.0.iter().any(|q| {
            let r = q.type_matches && q.cond.as_ref().is_none_or(|c| eval(c, cx));
            r != q.negate
        })
    }
}

fn parse_query(p: &mut Parser<'_>) -> PResult<Query> {
    let negate = try_ident(p, "not");
    if !negate {
        let _ = try_ident(p, "only");
    }
    // Media type, or a bare condition.
    let state = p.state();
    if let Ok(Token::Ident(id)) = p.next().cloned() {
        let lower = id.to_ascii_lowercase();
        let type_matches = match lower.as_str() {
            "all" | "screen" => Some(true),
            "print" | "speech" | "tty" | "tv" | "projection" | "handheld" | "braille"
            | "embossed" | "aural" => Some(false),
            _ => None,
        };
        if let Some(type_matches) = type_matches {
            let cond = if try_ident(p, "and") {
                Some(parse_condition_no_or(p)?)
            } else {
                None
            };
            return Ok(Query {
                negate,
                type_matches,
                cond,
            });
        }
    }
    p.reset(&state);
    let cond = parse_condition(p)?;
    Ok(Query {
        negate,
        type_matches: true,
        cond: Some(cond),
    })
}

/// `<in-parens> [and <in-parens>]*` (after a media type only `and` is allowed).
fn parse_condition_no_or(p: &mut Parser<'_>) -> PResult<Cond> {
    let mut parts = vec![parse_in_parens(p)?];
    while try_ident(p, "and") {
        parts.push(parse_in_parens(p)?);
    }
    Ok(if parts.len() == 1 {
        parts.remove(0)
    } else {
        Cond::And(parts)
    })
}

fn parse_condition(p: &mut Parser<'_>) -> PResult<Cond> {
    if try_ident(p, "not") {
        return Ok(Cond::Not(Box::new(parse_in_parens(p)?)));
    }
    let first = parse_in_parens(p)?;
    if try_ident(p, "and") {
        let mut parts = vec![first, parse_in_parens(p)?];
        while try_ident(p, "and") {
            parts.push(parse_in_parens(p)?);
        }
        Ok(Cond::And(parts))
    } else if try_ident(p, "or") {
        let mut parts = vec![first, parse_in_parens(p)?];
        while try_ident(p, "or") {
            parts.push(parse_in_parens(p)?);
        }
        Ok(Cond::Or(parts))
    } else {
        Ok(first)
    }
}

fn parse_in_parens(p: &mut Parser<'_>) -> PResult<Cond> {
    let t = p.next()?.clone();
    match t {
        Token::ParenthesisBlock => p.parse_nested_block(|p| {
            let state = p.state();
            if let Ok(f) = parse_feature(p)
                && p.is_exhausted()
            {
                return Ok(Cond::Feature(f));
            }
            p.reset(&state);
            let c = parse_condition(p)?;
            p.expect_exhausted()?;
            Ok(c)
        }),
        // `<general-enclosed>`: unknown, evaluates to false.
        Token::Function(_) => {
            p.parse_nested_block(|p| {
                while p.next().is_ok() {}
                Ok::<_, cssparser::ParseError<()>>(())
            })?;
            Ok(Cond::Feature(Feature::Fixed(false)))
        }
        _ => err(),
    }
}

/// A comparison operator: `<`, `<=`, `>`, `>=`, `=`; the bool is "inclusive".
#[derive(Clone, Copy, PartialEq)]
enum Op {
    Lt(bool),
    Gt(bool),
    Eq,
}

fn parse_op(p: &mut Parser<'_>) -> PResult<Op> {
    let t = p.next()?.clone();
    let inclusive = |p: &mut Parser<'_>| {
        p.try_parse(|p| match p.next_including_whitespace()? {
            Token::Delim('=') => Ok(()),
            _ => err(),
        })
        .is_ok()
    };
    match t {
        Token::Delim('<') => Ok(Op::Lt(inclusive(p))),
        Token::Delim('>') => Ok(Op::Gt(inclusive(p))),
        Token::Delim('=') => Ok(Op::Eq),
        _ => err(),
    }
}

fn axis_of(name: &str) -> Option<Axis> {
    match name {
        "width" => Some(Axis::Width),
        "height" => Some(Axis::Height),
        _ => None,
    }
}

fn media_length(p: &mut Parser<'_>) -> PResult<f32> {
    let dep = Cell::new(false);
    let env = Env::probe(&dep);
    let l = lp(p, &env)?;
    if l.pct != 0.0 { err() } else { Ok(l.px) }
}

fn parse_feature(p: &mut Parser<'_>) -> PResult<Feature> {
    let state = p.state();
    // `<value> op name [op <value>]`
    if let Ok(v) = media_length(p) {
        let op1 = parse_op(p)?;
        let name = p.expect_ident()?.to_ascii_lowercase();
        let axis = axis_of(&name).ok_or_else(cssparser::ParseError::unexpected_token)?;
        // `v op1 name`: name op1' v, so `<` becomes a lower bound on name.
        let mut r = Range {
            axis,
            min: None,
            max: None,
        };
        match op1 {
            Op::Lt(inc) => r.min = Some((v, inc)),
            Op::Gt(inc) => r.max = Some((v, inc)),
            Op::Eq => {
                r.min = Some((v, true));
                r.max = Some((v, true));
            }
        }
        if let Ok(op2) = p.try_parse(parse_op) {
            let v2 = media_length(p)?;
            match op2 {
                Op::Lt(inc) => r.max = Some((v2, inc)),
                Op::Gt(inc) => r.min = Some((v2, inc)),
                Op::Eq => return err(),
            }
        }
        return Ok(Feature::Range(r));
    }
    p.reset(&state);
    let name = p.expect_ident()?.to_ascii_lowercase();
    // Boolean context: `(hover)`.
    if p.is_exhausted() {
        return Ok(Feature::Fixed(matches!(
            name.as_str(),
            "hover" | "any-hover" | "pointer" | "any-pointer" | "color"
        )));
    }
    if p.try_parse(|p| p.expect_colon()).is_ok() {
        return plain_feature(p, &name);
    }
    // `name op value`
    let op = parse_op(p)?;
    let axis = axis_of(&name).ok_or_else(cssparser::ParseError::unexpected_token)?;
    let v = media_length(p)?;
    let mut r = Range {
        axis,
        min: None,
        max: None,
    };
    match op {
        Op::Lt(inc) => r.max = Some((v, inc)),
        Op::Gt(inc) => r.min = Some((v, inc)),
        Op::Eq => {
            r.min = Some((v, true));
            r.max = Some((v, true));
        }
    }
    Ok(Feature::Range(r))
}

fn plain_feature(p: &mut Parser<'_>, name: &str) -> PResult<Feature> {
    let (base, bound) = if let Some(b) = name.strip_prefix("min-") {
        (b, Some(true))
    } else if let Some(b) = name.strip_prefix("max-") {
        (b, Some(false))
    } else {
        (name, None)
    };
    if let Some(axis) = axis_of(base) {
        let v = media_length(p)?;
        let r = match bound {
            Some(true) => Range {
                axis,
                min: Some((v, true)),
                max: None,
            },
            Some(false) => Range {
                axis,
                min: None,
                max: Some((v, true)),
            },
            None => Range {
                axis,
                min: Some((v, true)),
                max: Some((v, true)),
            },
        };
        return Ok(Feature::Range(r));
    }
    if bound.is_some() {
        // min-/max- of anything else (resolution, aspect-ratio …): consume, unknown.
        while p.next().is_ok() {}
        return Ok(Feature::Fixed(false));
    }
    let value = p.expect_ident()?.to_ascii_lowercase();
    Ok(match (name, value.as_str()) {
        ("prefers-color-scheme", "dark") => Feature::ColorScheme(ThemeMode::Dark),
        ("prefers-color-scheme", "light") => Feature::ColorScheme(ThemeMode::Light),
        ("prefers-reduced-motion", "reduce") => Feature::ReducedMotion(true),
        ("prefers-reduced-motion", "no-preference") => Feature::ReducedMotion(false),
        ("orientation", "landscape") => Feature::Landscape(true),
        ("orientation", "portrait") => Feature::Landscape(false),
        ("hover" | "any-hover", "hover") | ("pointer" | "any-pointer", "fine") => {
            Feature::Fixed(true)
        }
        ("hover" | "any-hover", "none") | ("pointer" | "any-pointer", "coarse" | "none") => {
            Feature::Fixed(false)
        }
        ("prefers-contrast", "no-preference")
        | ("prefers-reduced-transparency", "no-preference") => Feature::Fixed(true),
        ("display-mode", "standalone") => Feature::Fixed(true),
        _ => Feature::Fixed(false),
    })
}

fn eval(c: &Cond, cx: &StyleContext) -> bool {
    match c {
        Cond::Not(c) => !eval(c, cx),
        Cond::And(v) => v.iter().all(|c| eval(c, cx)),
        Cond::Or(v) => v.iter().any(|c| eval(c, cx)),
        Cond::Feature(f) => match f {
            Feature::Fixed(b) => *b,
            Feature::ColorScheme(t) => cx.theme == *t,
            Feature::ReducedMotion(r) => cx.reduce_motion == *r,
            Feature::Landscape(l) => (cx.viewport.w >= cx.viewport.h) == *l,
            Feature::Range(r) => {
                let v = match r.axis {
                    Axis::Width => cx.viewport.w,
                    Axis::Height => cx.viewport.h,
                };
                let lo = r
                    .min
                    .is_none_or(|(m, inc)| if inc { v >= m } else { v > m });
                let hi = r
                    .max
                    .is_none_or(|(m, inc)| if inc { v <= m } else { v < m });
                lo && hi
            }
        },
    }
}

// ---------------------------------------------------------------------------
// @supports

/// Evaluates an `@supports` condition (true when its declaration parses).
pub(crate) fn supports(p: &mut Parser<'_>) -> PResult<bool> {
    if try_ident(p, "not") {
        return Ok(!supports_in_parens(p)?);
    }
    let mut v = supports_in_parens(p)?;
    loop {
        if try_ident(p, "and") {
            let r = supports_in_parens(p)?;
            v = v && r;
        } else if try_ident(p, "or") {
            let r = supports_in_parens(p)?;
            v = v || r;
        } else {
            return Ok(v);
        }
    }
}

fn supports_in_parens(p: &mut Parser<'_>) -> PResult<bool> {
    let t = p.next()?.clone();
    match t {
        Token::ParenthesisBlock => p.parse_nested_block(|p| {
            let state = p.state();
            if let Ok(Token::Ident(name)) = p.next().cloned()
                && p.try_parse(|p| p.expect_colon()).is_ok()
            {
                let name = name.to_string();
                let (text, important, has_var) = scan_value(p);
                return Ok(build_decl(&name, text, important, has_var).is_ok());
            }
            p.reset(&state);
            let v = supports(p)?;
            p.expect_exhausted()?;
            Ok(v)
        }),
        Token::Function(name) if name.eq_ignore_ascii_case("selector") => {
            p.parse_nested_block(|p| {
                let ok = SelectorSet::parse(p, None).is_ok();
                while p.next().is_ok() {}
                Ok(ok)
            })
        }
        Token::Function(_) => {
            p.parse_nested_block(|p| {
                while p.next().is_ok() {}
                Ok::<_, cssparser::ParseError<()>>(())
            })?;
            Ok(false)
        }
        _ => err(),
    }
}
