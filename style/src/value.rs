//! Shared value-parsing machinery: the parse environment, `calc()`, lengths,
//! angles, times, keywords, timing functions and the `Setter` / `Motion`
//! types that property parsers produce.
//!
//! A declaration is parsed once, when the sheet is parsed, against a probe
//! `Env`. If the result depends on the element (`em`, `rem`, `vw`, `currentColor`,
//! `light-dark()`, relative `font-size`, …) the parser calls `Env::mark` and the
//! declaration is re-parsed per element at compute time with the real `Env`.
//! Otherwise the produced `Setter` is final and reused for every element.

use std::cell::Cell;
use std::sync::Arc;

use cssparser::{ParseError, Parser, Token};
use weft_base::{Color, Easing, StepPosition, ThemeMode};

use crate::StyleContext;
use crate::calc::{CalcId, Expr};
use crate::computed::*;

pub(crate) type PResult<T> = Result<T, ParseError<()>>;

/// The standard "this value is not valid" error.
pub(crate) fn err<T>() -> PResult<T> {
    Err(ParseError::unexpected_token())
}

/// Writes one declaration's effect into the style under construction.
/// The `Motion` argument collects `transition-*` / `animation-*` lists, which
/// are merged into `ComputedStyle::{transitions, animations}` after the cascade.
pub(crate) type Setter = Arc<dyn Fn(&mut ComputedStyle, &mut Motion) + Send + Sync>;

/// What a property parser returns. `early` runs in the first cascade pass
/// (only `font-size`, `color` and the `font` shorthand's size part: everything
/// that `em` and `currentColor` depend on); `rest` runs in the second.
#[derive(Clone, Default)]
pub(crate) struct Parsed {
    pub early: Option<Setter>,
    pub rest: Option<Setter>,
}

/// A setter that only touches the style (the common case), run in the second pass.
pub(crate) fn set<F>(f: F) -> Parsed
where
    F: Fn(&mut ComputedStyle) + Send + Sync + 'static,
{
    Parsed {
        early: None,
        rest: Some(Arc::new(move |s, _| f(s))),
    }
}

/// A setter run in the first pass (`font-size`, `color`).
pub(crate) fn set_early<F>(f: F) -> Parsed
where
    F: Fn(&mut ComputedStyle) + Send + Sync + 'static,
{
    Parsed {
        early: Some(Arc::new(move |s, _| f(s))),
        rest: None,
    }
}

/// A setter that fills the motion lists.
pub(crate) fn set_motion<F>(f: F) -> Parsed
where
    F: Fn(&mut Motion) + Send + Sync + 'static,
{
    Parsed {
        early: None,
        rest: Some(Arc::new(move |_, m| f(m))),
    }
}

/// A declaration that is valid but has no effect (`will-change`, …).
pub(crate) fn nothing() -> Parsed {
    Parsed::default()
}

/// Static description of one CSS property (longhand or shorthand).
pub(crate) struct PropDef {
    pub name: &'static str,
    /// Whether `unset` means `inherit` (true) or `initial` (false).
    pub inherited: bool,
    /// Copies this property's first-pass part (size/colour) from `src`; used for
    /// `inherit` and `initial`. `None` when the property has no first-pass part.
    pub copy_early: Option<fn(&mut ComputedStyle, &ComputedStyle)>,
    /// Copies the second-pass part of the property from `src`. `None` when everything
    /// is in `copy_early`.
    pub copy: Option<fn(&mut ComputedStyle, &ComputedStyle)>,
    /// Parses the whole value (the parser is delimited at the end of the declaration;
    /// `!important` is already stripped). Must consume all input or fail; the caller
    /// checks exhaustion. `Env::mark` must be called when the result depends on `env`.
    pub parse: for<'i> fn(&mut Parser<'i>, &Env) -> PResult<Parsed>,
}

/// Environment values a declaration may depend on.
#[derive(Clone, Copy)]
pub(crate) struct Env<'a> {
    /// `1em` in px: the element's font size (the parent's when parsing `font-size`).
    pub em: f32,
    pub rem: f32,
    /// Viewport size in px.
    pub vw: f32,
    pub vh: f32,
    pub theme: ThemeMode,
    /// What `currentColor` is.
    pub current: Color,
    /// The parent's computed font size (relative `font-size` values).
    pub parent_font_size: f32,
    dep: &'a Cell<bool>,
}

impl<'a> Env<'a> {
    /// Environment used when a sheet is parsed: neutral numbers, and every use of
    /// a context-dependent unit is recorded in `dep`.
    pub fn probe(dep: &'a Cell<bool>) -> Env<'a> {
        Env {
            em: 16.0,
            rem: 16.0,
            vw: 800.0,
            vh: 600.0,
            theme: ThemeMode::Dark,
            current: Color::BLACK,
            parent_font_size: 16.0,
            dep,
        }
    }

    pub fn new(
        dep: &'a Cell<bool>,
        cx: &StyleContext,
        em: f32,
        parent_font_size: f32,
        current: Color,
    ) -> Env<'a> {
        Env {
            em,
            rem: cx.root_font_size,
            vw: cx.viewport.w,
            vh: cx.viewport.h,
            theme: cx.theme,
            current,
            parent_font_size,
            dep,
        }
    }

    /// Records that the parsed value depends on the environment.
    pub fn mark(&self) {
        self.dep.set(true);
    }

    /// The same environment with a different `em` (used by `font-size`, whose `em`
    /// is the parent's font size). The dependency flag stays shared.
    pub fn with_em(self, em: f32) -> Env<'a> {
        Env { em, ..self }
    }
}

// ---------------------------------------------------------------------------
// Motion lists

/// `transition-*` and `animation-*` longhand lists gathered during the cascade.
#[derive(Default)]
pub(crate) struct Motion {
    pub t_property: Option<Vec<TransitionProperty>>,
    pub t_duration: Option<Vec<f32>>,
    pub t_delay: Option<Vec<f32>>,
    pub t_easing: Option<Vec<Easing>>,
    /// An empty string means `none`.
    pub a_name: Option<Vec<String>>,
    pub a_duration: Option<Vec<f32>>,
    pub a_delay: Option<Vec<f32>>,
    pub a_easing: Option<Vec<Easing>>,
    pub a_iterations: Option<Vec<f32>>,
    pub a_direction: Option<Vec<AnimationDirection>>,
    pub a_fill: Option<Vec<FillMode>>,
    pub a_running: Option<Vec<bool>>,
}

fn cycle<T: Copy>(list: &Option<Vec<T>>, i: usize, default: T) -> T {
    match list {
        Some(l) if !l.is_empty() => l[i % l.len()],
        _ => default,
    }
}

impl Motion {
    /// Builds `transitions` and `animations` from the collected lists.
    /// The property / name list decides the count; the other lists repeat to fit.
    pub fn finish(self, s: &mut ComputedStyle) {
        let any_t = self.t_property.is_some()
            || self.t_duration.is_some()
            || self.t_delay.is_some()
            || self.t_easing.is_some();
        if any_t {
            let props = self
                .t_property
                .clone()
                .unwrap_or_else(|| vec![TransitionProperty::All]);
            s.transitions = props
                .iter()
                .enumerate()
                .map(|(i, &property)| Transition {
                    property,
                    duration: cycle(&self.t_duration, i, 0.0),
                    delay: cycle(&self.t_delay, i, 0.0),
                    easing: cycle(&self.t_easing, i, Easing::EASE),
                })
                .collect();
        }
        if let Some(names) = &self.a_name {
            s.animations = names
                .iter()
                .enumerate()
                .filter(|(_, n)| !n.is_empty())
                .map(|(i, n)| Animation {
                    name: n.clone(),
                    duration: cycle(&self.a_duration, i, 0.0),
                    delay: cycle(&self.a_delay, i, 0.0),
                    easing: cycle(&self.a_easing, i, Easing::EASE),
                    iterations: cycle(&self.a_iterations, i, 1.0),
                    direction: cycle(&self.a_direction, i, AnimationDirection::Normal),
                    fill_mode: cycle(&self.a_fill, i, FillMode::None),
                    running: cycle(&self.a_running, i, true),
                })
                .collect();
        }
    }
}

// ---------------------------------------------------------------------------
// Lengths and calc()

/// `px + pct·basis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LP {
    pub px: f32,
    pub pct: f32,
}

impl LP {
    pub const ZERO: LP = LP { px: 0.0, pct: 0.0 };

    pub fn to_length_pct(self) -> LengthPct {
        if self.pct == 0.0 {
            LengthPct::Px(self.px)
        } else if self.px == 0.0 {
            LengthPct::Percent(self.pct)
        } else {
            LengthPct::Calc {
                px: self.px,
                pct: self.pct,
            }
        }
    }

    fn expr(self) -> Expr {
        Expr::Lin {
            px: self.px,
            pct: self.pct,
        }
    }

    fn scale(self, k: f32) -> LP {
        LP {
            px: self.px * k,
            pct: self.pct * k,
        }
    }
}

/// A `calc()` intermediate: a plain number, a length/percentage, or a
/// `min()`/`max()` whose winner depends on the percentage basis.
#[derive(Clone, Debug)]
enum Node {
    Num(f32),
    Len(LP),
    Expr(Expr),
}

impl Node {
    fn into_expr(self) -> PResult<Expr> {
        match self {
            Node::Len(l) => Ok(l.expr()),
            Node::Expr(e) => Ok(e),
            Node::Num(_) => err(),
        }
    }
}

/// A parsed `<length-percentage>`: linear, or deferred to layout.
pub(crate) enum Len {
    Lin(LP),
    Expr(Expr),
}

pub(crate) fn auto_of(l: LengthPct) -> LengthPctAuto {
    match l {
        LengthPct::Px(v) => LengthPctAuto::Px(v),
        LengthPct::Percent(v) => LengthPctAuto::Percent(v),
        LengthPct::Calc { px, pct } => LengthPctAuto::Calc { px, pct },
        LengthPct::Expr(e) => LengthPctAuto::Expr(e),
    }
}

fn is_math_fn(name: &str) -> bool {
    ["calc", "min", "max", "clamp", "-webkit-calc"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
}

/// A unit that is a length, as px. Marks `env` for relative units.
fn unit_px(unit: &str, v: f32, env: &Env) -> Option<f32> {
    let lower = unit.to_ascii_lowercase();
    Some(match lower.as_str() {
        "px" => v,
        "pt" => v * (96.0 / 72.0),
        "pc" => v * 16.0,
        "in" => v * 96.0,
        "cm" => v * (96.0 / 2.54),
        "mm" => v * (96.0 / 25.4),
        "q" => v * (96.0 / 101.6),
        "em" => {
            env.mark();
            v * env.em
        }
        "ex" | "ch" => {
            env.mark();
            v * env.em * 0.5
        }
        "rem" => {
            env.mark();
            v * env.rem
        }
        "vw" | "vi" | "svw" | "lvw" | "dvw" => {
            env.mark();
            v * env.vw / 100.0
        }
        "vh" | "vb" | "svh" | "lvh" | "dvh" => {
            env.mark();
            v * env.vh / 100.0
        }
        "vmin" | "svmin" | "lvmin" | "dvmin" => {
            env.mark();
            v * env.vw.min(env.vh) / 100.0
        }
        "vmax" | "svmax" | "lvmax" | "dvmax" => {
            env.mark();
            v * env.vw.max(env.vh) / 100.0
        }
        _ => return None,
    })
}

fn add_nodes(a: Node, b: Node, sign: f32) -> PResult<Node> {
    match (a, b) {
        (Node::Num(x), Node::Num(y)) => Ok(Node::Num(x + sign * y)),
        (Node::Len(x), Node::Len(y)) => Ok(Node::Len(LP {
            px: x.px + sign * y.px,
            pct: x.pct + sign * y.pct,
        })),
        (a, b) => Ok(Node::Expr(Expr::sum(
            a.into_expr()?,
            b.into_expr()?.scale(sign),
        ))),
    }
}

fn mul_nodes(a: Node, b: Node) -> PResult<Node> {
    match (a, b) {
        (Node::Num(x), Node::Num(y)) => Ok(Node::Num(x * y)),
        (Node::Num(k), Node::Len(l)) | (Node::Len(l), Node::Num(k)) => Ok(Node::Len(l.scale(k))),
        (Node::Num(k), Node::Expr(e)) | (Node::Expr(e), Node::Num(k)) => Ok(Node::Expr(e.scale(k))),
        _ => err(),
    }
}

fn div_nodes(a: Node, b: Node) -> PResult<Node> {
    match (a, b) {
        (Node::Num(x), Node::Num(y)) if y != 0.0 => Ok(Node::Num(x / y)),
        (Node::Len(l), Node::Num(k)) if k != 0.0 => Ok(Node::Len(l.scale(1.0 / k))),
        (Node::Expr(e), Node::Num(k)) if k != 0.0 => Ok(Node::Expr(e.scale(1.0 / k))),
        _ => err(),
    }
}

/// `min`/`max` of two operands. Lengths with the same percentage part compare
/// by px now; otherwise the comparison waits for the layout basis.
fn pick(a: Node, b: Node, want_max: bool) -> PResult<Node> {
    match (a, b) {
        (Node::Num(x), Node::Num(y)) => Ok(Node::Num(if want_max { x.max(y) } else { x.min(y) })),
        (Node::Len(x), Node::Len(y)) if x.pct == y.pct => {
            let first = if want_max { x.px >= y.px } else { x.px <= y.px };
            Ok(Node::Len(if first { x } else { y }))
        }
        (a, b) => Ok(Node::Expr(Expr::pick(
            a.into_expr()?,
            b.into_expr()?,
            want_max,
        ))),
    }
}

fn math_function(p: &mut Parser<'_>, name: &str, env: &Env) -> PResult<Node> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "calc" | "-webkit-calc" => p.parse_nested_block(|p| {
            let n = parse_sum(p, env)?;
            p.expect_exhausted()?;
            Ok(n)
        }),
        "min" | "max" => {
            let want_max = lower == "max";
            let args = p.parse_nested_block(|p| p.parse_comma_separated(|p| parse_sum(p, env)))?;
            let mut it = args.into_iter();
            let mut acc = it.next().ok_or_else(ParseError::unexpected_token)?;
            for n in it {
                acc = pick(acc, n, want_max)?;
            }
            Ok(acc)
        }
        "clamp" => {
            let args = p.parse_nested_block(|p| p.parse_comma_separated(|p| parse_sum(p, env)))?;
            let Ok([lo, val, hi]) = <[Node; 3]>::try_from(args) else {
                return err();
            };
            // clamp(min, val, max) = max(min, min(val, max))
            let inner = pick(val, hi, false)?;
            pick(lo, inner, true)
        }
        _ => err(),
    }
}

fn parse_value_node(p: &mut Parser<'_>, env: &Env) -> PResult<Node> {
    let t = p.next()?.clone();
    match &t {
        Token::Number { value, .. } => Ok(Node::Num(*value)),
        Token::Percentage { unit_value, .. } => Ok(Node::Len(LP {
            px: 0.0,
            pct: *unit_value,
        })),
        Token::Dimension { value, unit, .. } => match unit_px(unit, *value, env) {
            Some(px) => Ok(Node::Len(LP { px, pct: 0.0 })),
            None => err(),
        },
        Token::ParenthesisBlock => p.parse_nested_block(|p| {
            let n = parse_sum(p, env)?;
            p.expect_exhausted()?;
            Ok(n)
        }),
        Token::Function(name) if is_math_fn(name) => math_function(p, name, env),
        _ => err(),
    }
}

fn parse_product(p: &mut Parser<'_>, env: &Env) -> PResult<Node> {
    let mut acc = parse_value_node(p, env)?;
    loop {
        let state = p.state();
        match p.next() {
            Ok(Token::Delim('*')) => acc = mul_nodes(acc, parse_value_node(p, env)?)?,
            Ok(Token::Delim('/')) => acc = div_nodes(acc, parse_value_node(p, env)?)?,
            _ => {
                p.reset(&state);
                return Ok(acc);
            }
        }
    }
}

fn parse_sum(p: &mut Parser<'_>, env: &Env) -> PResult<Node> {
    let mut acc = parse_product(p, env)?;
    loop {
        let state = p.state();
        match p.next() {
            Ok(Token::Delim('+')) => acc = add_nodes(acc, parse_product(p, env)?, 1.0)?,
            Ok(Token::Delim('-')) => acc = add_nodes(acc, parse_product(p, env)?, -1.0)?,
            _ => {
                p.reset(&state);
                return Ok(acc);
            }
        }
    }
}

/// A `<number>` (also `calc()` yielding a number).
pub(crate) fn number(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    let t = p.next()?.clone();
    match t {
        Token::Number { value, .. } => Ok(value),
        Token::Function(name) if is_math_fn(&name) => match math_function(p, &name, env)? {
            Node::Num(v) => Ok(v),
            Node::Len(_) | Node::Expr(_) => err(),
        },
        _ => err(),
    }
}

/// A `<number>` ≥ 0.
pub(crate) fn number_nonneg(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    let v = number(p, env)?;
    if v < 0.0 { err() } else { Ok(v) }
}

/// An `<integer>`.
pub(crate) fn integer(p: &mut Parser<'_>) -> PResult<i32> {
    Ok(p.expect_integer()?)
}

/// A `<number>` or `<percentage>` as a plain number (`50%` → 0.5).
pub(crate) fn number_or_percent(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    let state = p.state();
    if let Ok(Token::Percentage { unit_value, .. }) = p.next() {
        return Ok(*unit_value);
    }
    p.reset(&state);
    number(p, env)
}

/// A length or percentage as `px + pct`; a bare `0` is accepted. A `min()` or
/// `max()` whose result depends on the percentage basis is rejected: use
/// `len` where the basis is only known at layout, or `lp_against` where it is
/// known now.
pub(crate) fn lp(p: &mut Parser<'_>, env: &Env) -> PResult<LP> {
    match len(p, env)? {
        Len::Lin(l) => Ok(l),
        Len::Expr(_) => err(),
    }
}

/// A `<length-percentage>`, keeping a basis-dependent `min()`/`max()` whole.
pub(crate) fn len(p: &mut Parser<'_>, env: &Env) -> PResult<Len> {
    match parse_value_node(p, env)? {
        Node::Len(l) => Ok(Len::Lin(l)),
        Node::Expr(e) => Ok(Len::Expr(e)),
        Node::Num(v) if v == 0.0 => Ok(Len::Lin(LP::ZERO)),
        Node::Num(_) => err(),
    }
}

/// Like `lp`, with percentages of a basis known at parse time (`font-size`,
/// `line-height`): a basis-dependent `min()`/`max()` is evaluated against
/// `basis` and returned as px with `env` marked.
pub(crate) fn lp_against(p: &mut Parser<'_>, env: &Env, basis: f32) -> PResult<LP> {
    match len(p, env)? {
        Len::Lin(l) => Ok(l),
        Len::Expr(e) => {
            env.mark();
            Ok(LP {
                px: CalcId::intern(e).resolve(basis),
                pct: 0.0,
            })
        }
    }
}

/// A `<length>` (no percentage) in px.
pub(crate) fn length(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    let l = lp(p, env)?;
    if l.pct != 0.0 { err() } else { Ok(l.px) }
}

/// A `<length>` ≥ 0 in px.
pub(crate) fn length_nonneg(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    let v = length(p, env)?;
    if v < 0.0 { err() } else { Ok(v) }
}

/// `<length-percentage>`.
pub(crate) fn length_pct(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPct> {
    Ok(match len(p, env)? {
        Len::Lin(l) => l.to_length_pct(),
        Len::Expr(e) => LengthPct::Expr(CalcId::intern(e)),
    })
}

/// `<length-percentage>` ≥ 0. A negative literal or linear calc is invalid; a
/// basis-dependent `min()`/`max()` is clamped at 0 when resolved.
pub(crate) fn length_pct_nonneg(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPct> {
    match len(p, env)? {
        Len::Lin(l) if l.px < 0.0 || l.pct < 0.0 => err(),
        Len::Lin(l) => Ok(l.to_length_pct()),
        Len::Expr(e) => Ok(LengthPct::Expr(CalcId::intern(Expr::pick(
            LP::ZERO.expr(),
            e,
            true,
        )))),
    }
}

/// `auto | <length-percentage>`.
pub(crate) fn length_pct_auto(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPctAuto> {
    if p.try_parse(|p| p.expect_ident_matching("auto")).is_ok() {
        return Ok(LengthPctAuto::Auto);
    }
    Ok(auto_of(length_pct(p, env)?))
}

/// `auto | <length-percentage> ≥ 0`.
pub(crate) fn length_pct_auto_nonneg(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPctAuto> {
    if p.try_parse(|p| p.expect_ident_matching("auto")).is_ok() {
        return Ok(LengthPctAuto::Auto);
    }
    Ok(auto_of(length_pct_nonneg(p, env)?))
}

/// An `<angle>` in radians (`0` unitless is allowed).
pub(crate) fn angle(p: &mut Parser<'_>) -> PResult<f32> {
    let t = p.next()?.clone();
    match t {
        Token::Number { value, .. } if value == 0.0 => Ok(0.0),
        Token::Dimension { value, unit, .. } => {
            let u = unit.to_ascii_lowercase();
            match u.as_str() {
                "deg" => Ok(value.to_radians()),
                "rad" => Ok(value),
                "grad" => Ok(value * std::f32::consts::PI / 200.0),
                "turn" => Ok(value * std::f32::consts::TAU),
                _ => err(),
            }
        }
        _ => err(),
    }
}

/// A `<time>` in seconds.
pub(crate) fn time(p: &mut Parser<'_>) -> PResult<f32> {
    let t = p.next()?.clone();
    match t {
        Token::Dimension { value, unit, .. } => {
            let u = unit.to_ascii_lowercase();
            match u.as_str() {
                "s" => Ok(value),
                "ms" => Ok(value / 1000.0),
                _ => err(),
            }
        }
        _ => err(),
    }
}

// ---------------------------------------------------------------------------
// Keywords and small helpers

/// An identifier that matches (ASCII case-insensitively) one entry of `table`.
pub(crate) fn keyword<T: Copy>(p: &mut Parser<'_>, table: &[(&str, T)]) -> PResult<T> {
    let id = p.expect_ident()?;
    for (k, v) in table {
        if id.eq_ignore_ascii_case(k) {
            return Ok(*v);
        }
    }
    err()
}

/// Consumes the identifier `name` if it is next; true when it was.
pub(crate) fn try_ident(p: &mut Parser<'_>, name: &str) -> bool {
    p.try_parse(|p| p.expect_ident_matching(name)).is_ok()
}

/// Parses `item` separated by commas (each item sees a parser delimited at the comma).
pub(crate) fn comma_list<'i, T>(
    p: &mut Parser<'i>,
    mut item: impl FnMut(&mut Parser<'i>) -> PResult<T>,
) -> PResult<Vec<T>> {
    p.parse_comma_separated(|p| {
        let v = item(p)?;
        p.expect_exhausted()?;
        Ok(v)
    })
}

/// Parses a CSS `<easing-function>`: `linear ease ease-in ease-out ease-in-out
/// step-start step-end cubic-bezier() steps()` and the weft extension
/// `spring(<response> <damping>)` (comma also accepted; `response` in seconds
/// or ms, `damping` a number).
pub(crate) fn easing(p: &mut Parser<'_>) -> PResult<Easing> {
    let t = p.next()?.clone();
    match t {
        Token::Ident(id) => {
            let lower = id.to_ascii_lowercase();
            match lower.as_str() {
                "linear" => Ok(Easing::Linear),
                "ease" => Ok(Easing::EASE),
                "ease-in" => Ok(Easing::EASE_IN),
                "ease-out" => Ok(Easing::EASE_OUT),
                "ease-in-out" => Ok(Easing::EASE_IN_OUT),
                "step-start" => Ok(Easing::Steps {
                    count: 1,
                    jump: StepPosition::Start,
                }),
                "step-end" => Ok(Easing::Steps {
                    count: 1,
                    jump: StepPosition::End,
                }),
                _ => err(),
            }
        }
        Token::Function(name) => {
            let lower = name.to_ascii_lowercase();
            match lower.as_str() {
                "cubic-bezier" => p.parse_nested_block(|p| {
                    let mut v = [0.0f32; 4];
                    for (i, slot) in v.iter_mut().enumerate() {
                        if i > 0 {
                            p.expect_comma()?;
                        }
                        *slot = p.expect_number()?;
                    }
                    p.expect_exhausted()?;
                    if !(0.0..=1.0).contains(&v[0]) || !(0.0..=1.0).contains(&v[2]) {
                        return err();
                    }
                    Ok(Easing::CubicBezier(v[0], v[1], v[2], v[3]))
                }),
                "steps" => p.parse_nested_block(|p| {
                    let count = p.expect_integer()?;
                    let jump = if p.try_parse(|p| p.expect_comma()).is_ok() {
                        keyword(
                            p,
                            &[
                                ("jump-start", StepPosition::Start),
                                ("start", StepPosition::Start),
                                ("jump-end", StepPosition::End),
                                ("end", StepPosition::End),
                                ("jump-none", StepPosition::None),
                                ("jump-both", StepPosition::Both),
                            ],
                        )?
                    } else {
                        StepPosition::End
                    };
                    p.expect_exhausted()?;
                    let min = if jump == StepPosition::None { 2 } else { 1 };
                    if count < min {
                        return err();
                    }
                    Ok(Easing::Steps {
                        count: count as u32,
                        jump,
                    })
                }),
                "spring" => p.parse_nested_block(|p| {
                    let response = spring_response(p)?;
                    let _ = p.try_parse(|p| p.expect_comma());
                    let damping = p.expect_number()?;
                    p.expect_exhausted()?;
                    if response <= 0.0 || damping < 0.0 {
                        return err();
                    }
                    Ok(Easing::Spring { response, damping })
                }),
                _ => err(),
            }
        }
        _ => err(),
    }
}

/// The first spring argument: seconds (`0.4s`, `400ms`) or a bare number of seconds.
fn spring_response(p: &mut Parser<'_>) -> PResult<f32> {
    let state = p.state();
    if let Ok(t) = time(p) {
        return Ok(t);
    }
    p.reset(&state);
    Ok(p.expect_number()?)
}

/// `none` or a quoted/unquoted string or identifier text.
pub(crate) fn ident_or_string(p: &mut Parser<'_>) -> PResult<String> {
    Ok(p.expect_ident_or_string()?.to_string())
}
