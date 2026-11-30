//! Box model, borders, outline, flex/grid/alignment, overflow and stacking
//! properties: one `PropDef` per CSS property name.

use cssparser::{Parser, Token};
use weft_base::Color;
use weft_base::Edges;

use crate::color::color;
use crate::computed::*;
use crate::value::*;

// ---------------------------------------------------------------------------
// Entry macros

/// A longhand whose value is parsed by `$parse` and stored in `$field`.
macro_rules! field {
    ($name:literal, $field:ident, $parse:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| d.$field = s.$field.clone()),
            parse: |p, env| {
                let v = ($parse)(p, env)?;
                Ok(set(move |s| s.$field = v.clone()))
            },
        }
    };
}

/// A keyword longhand: `$table` maps identifiers to the field's enum.
macro_rules! kw {
    ($name:literal, $field:ident, $table:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| d.$field = s.$field),
            parse: |p, _| {
                let v = keyword(p, $table)?;
                Ok(set(move |s| s.$field = v))
            },
        }
    };
}

/// One side of an `Edges` field (`margin-top`, `border-left-color`, …).
macro_rules! edge {
    ($name:literal, $field:ident, $side:ident, $parse:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| d.$field.$side = s.$field.$side),
            parse: |p, env| {
                let v = ($parse)(p, env)?;
                Ok(set(move |s| s.$field.$side = v))
            },
        }
    };
}

/// A 1–4 value shorthand over an `Edges` field.
macro_rules! edges {
    ($name:literal, $field:ident, $parse:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| d.$field = s.$field),
            parse: |p, env| {
                let v = sides(p, |p| ($parse)(p, env))?;
                Ok(set(move |s| s.$field = v))
            },
        }
    };
}

/// `border-<side>` shorthand: width, style and colour of one edge.
macro_rules! border_side {
    ($name:literal, $side:ident) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| {
                d.border_width.$side = s.border_width.$side;
                d.border_style.$side = s.border_style.$side;
                d.border_color.$side = s.border_color.$side;
            }),
            parse: |p, env| {
                let (w, st, c) = line(p, env, border_style_val)?;
                Ok(set(move |s| {
                    s.border_width.$side = w;
                    s.border_style.$side = st;
                    s.border_color.$side = c;
                }))
            },
        }
    };
}

/// `border-*-radius`: one or two values, only the horizontal radius is kept.
macro_rules! corner {
    ($name:literal, $i:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| d.border_radius[$i] = s.border_radius[$i]),
            parse: |p, env| {
                let v = length_pct_nonneg(p, env)?;
                let _ = p.try_parse(|p| length_pct_nonneg(p, env));
                Ok(set(move |s| s.border_radius[$i] = v))
            },
        }
    };
}

/// `place-*` shorthand: first value for `$a`, second (default: the first) for `$b`.
macro_rules! place {
    ($name:literal, $a:ident, $b:ident, $parse:expr) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| {
                d.$a = s.$a;
                d.$b = s.$b;
            }),
            parse: |p, env| {
                let (a, b) = pair(p, |p| ($parse)(p, env))?;
                Ok(set(move |s| {
                    s.$a = a;
                    s.$b = b;
                }))
            },
        }
    };
}

/// One line of a grid placement (`grid-row-start`, …).
macro_rules! grid_line_prop {
    ($name:literal, $field:ident, $part:ident) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| d.$field.$part = s.$field.$part),
            parse: |p, env| {
                let v = grid_line(p, env)?;
                Ok(set(move |s| s.$field.$part = v))
            },
        }
    };
}

/// `grid-row` / `grid-column`: `<line> [/ <line>]`.
macro_rules! grid_placement {
    ($name:literal, $field:ident) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: Some(|d, s| d.$field = s.$field),
            parse: |p, env| {
                let l = grid_lines(p, env, 2)?;
                Ok(set(move |s| {
                    s.$field = GridPlacement {
                        start: l[0],
                        end: l[1],
                    }
                }))
            },
        }
    };
}

// ---------------------------------------------------------------------------
// Keyword tables

const DISPLAY: &[(&str, Display)] = &[
    ("none", Display::None),
    ("inline", Display::Inline),
    ("block", Display::Block),
    ("inline-block", Display::InlineBlock),
    ("flex", Display::Flex),
    ("inline-flex", Display::InlineFlex),
    ("grid", Display::Grid),
    ("inline-grid", Display::InlineGrid),
    ("contents", Display::Contents),
    ("flow-root", Display::Block),
    ("list-item", Display::Block),
    ("table", Display::Block),
    ("table-row-group", Display::Block),
    ("table-header-group", Display::Block),
    ("table-footer-group", Display::Block),
    ("table-row", Display::Block),
    ("table-cell", Display::Block),
    ("table-column-group", Display::Block),
    ("table-column", Display::Block),
    ("table-caption", Display::Block),
    ("inline-table", Display::InlineBlock),
];

const POSITION: &[(&str, Position)] = &[
    ("static", Position::Static),
    ("relative", Position::Relative),
    ("absolute", Position::Absolute),
    ("fixed", Position::Fixed),
    ("sticky", Position::Sticky),
];

const BOX_SIZING: &[(&str, BoxSizing)] = &[
    ("content-box", BoxSizing::ContentBox),
    ("border-box", BoxSizing::BorderBox),
];

const BORDER_STYLES: &[(&str, BorderStyle)] = &[
    ("none", BorderStyle::None),
    ("hidden", BorderStyle::Hidden),
    ("dotted", BorderStyle::Dotted),
    ("dashed", BorderStyle::Dashed),
    ("solid", BorderStyle::Solid),
    ("double", BorderStyle::Double),
    ("groove", BorderStyle::Solid),
    ("ridge", BorderStyle::Solid),
    ("inset", BorderStyle::Solid),
    ("outset", BorderStyle::Solid),
];

const BORDER_WIDTHS: &[(&str, f32)] = &[("thin", 1.0), ("medium", 3.0), ("thick", 5.0)];

const FLEX_DIRECTION: &[(&str, FlexDirection)] = &[
    ("row", FlexDirection::Row),
    ("row-reverse", FlexDirection::RowReverse),
    ("column", FlexDirection::Column),
    ("column-reverse", FlexDirection::ColumnReverse),
];

const FLEX_WRAP: &[(&str, FlexWrap)] = &[
    ("nowrap", FlexWrap::NoWrap),
    ("wrap", FlexWrap::Wrap),
    ("wrap-reverse", FlexWrap::WrapReverse),
];

const ALIGN: &[(&str, AlignItems)] = &[
    ("normal", AlignItems::Normal),
    ("start", AlignItems::Start),
    ("end", AlignItems::End),
    ("flex-start", AlignItems::FlexStart),
    ("flex-end", AlignItems::FlexEnd),
    ("self-start", AlignItems::Start),
    ("self-end", AlignItems::End),
    ("left", AlignItems::Start),
    ("right", AlignItems::End),
    ("center", AlignItems::Center),
    ("baseline", AlignItems::Baseline),
    ("stretch", AlignItems::Stretch),
];

const CONTENT: &[(&str, ContentAlign)] = &[
    ("normal", ContentAlign::Normal),
    ("start", ContentAlign::Start),
    ("end", ContentAlign::End),
    ("flex-start", ContentAlign::FlexStart),
    ("flex-end", ContentAlign::FlexEnd),
    ("left", ContentAlign::Start),
    ("right", ContentAlign::End),
    ("center", ContentAlign::Center),
    ("space-between", ContentAlign::SpaceBetween),
    ("space-around", ContentAlign::SpaceAround),
    ("space-evenly", ContentAlign::SpaceEvenly),
    ("stretch", ContentAlign::Stretch),
];

const OVERFLOW: &[(&str, Overflow)] = &[
    ("visible", Overflow::Visible),
    ("hidden", Overflow::Hidden),
    ("clip", Overflow::Clip),
    ("scroll", Overflow::Scroll),
    ("auto", Overflow::Auto),
    ("overlay", Overflow::Auto),
];

const SCROLLBAR_WIDTH: &[(&str, ScrollbarWidth)] = &[
    ("auto", ScrollbarWidth::Auto),
    ("thin", ScrollbarWidth::Thin),
    ("none", ScrollbarWidth::None),
];

const VISIBILITY: &[(&str, Visibility)] = &[
    ("visible", Visibility::Visible),
    ("hidden", Visibility::Hidden),
    ("collapse", Visibility::Hidden),
];

// ---------------------------------------------------------------------------
// Generic shapes

/// CSS 1–4 value box syntax: `a`, `a b`, `a b c`, `a b c d` → top, right, bottom, left.
fn sides<'i, T: Copy>(
    p: &mut Parser<'i>,
    mut one: impl FnMut(&mut Parser<'i>) -> PResult<T>,
) -> PResult<Edges<T>> {
    let top = one(p)?;
    let right = p.try_parse(&mut one).ok();
    let bottom = if right.is_some() {
        p.try_parse(&mut one).ok()
    } else {
        None
    };
    let left = if bottom.is_some() {
        p.try_parse(&mut one).ok()
    } else {
        None
    };
    let right = right.unwrap_or(top);
    Ok(Edges::new(
        top,
        right,
        bottom.unwrap_or(top),
        left.unwrap_or(right),
    ))
}

/// One or two values; the second defaults to the first.
fn pair<'i, T: Copy>(
    p: &mut Parser<'i>,
    mut one: impl FnMut(&mut Parser<'i>) -> PResult<T>,
) -> PResult<(T, T)> {
    let a = one(p)?;
    let b = p.try_parse(&mut one).unwrap_or(a);
    Ok((a, b))
}

// ---------------------------------------------------------------------------
// Box

/// `max-*`: `none | <length-percentage> ≥ 0`; `none` is stored as `Auto`.
fn size_max(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPctAuto> {
    if try_ident(p, "none") {
        return Ok(LengthPctAuto::Auto);
    }
    Ok(auto_of(length_pct_nonneg(p, env)?))
}

/// `auto | <number> [/ <number>]`; `auto <ratio>` keeps the ratio.
fn aspect(p: &mut Parser<'_>, env: &Env) -> PResult<Option<f32>> {
    let auto = try_ident(p, "auto");
    let ratio = p.try_parse(|p| -> PResult<f32> {
        let w = number(p, env)?;
        let h = if p.try_parse(|p| p.expect_delim('/')).is_ok() {
            number(p, env)?
        } else {
            1.0
        };
        if w <= 0.0 || h <= 0.0 {
            err()
        } else {
            Ok(w / h)
        }
    });
    match ratio {
        Ok(r) => Ok(Some(r)),
        Err(_) if auto => Ok(None),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// Borders and outline

/// `thin | medium | thick | <length> ≥ 0` in px.
fn border_w(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    if let Ok(v) = p.try_parse(|p| keyword(p, BORDER_WIDTHS)) {
        return Ok(v);
    }
    length_nonneg(p, env)
}

fn border_style_val(p: &mut Parser<'_>, _env: &Env) -> PResult<BorderStyle> {
    keyword(p, BORDER_STYLES)
}

/// Outline styles: the border styles plus `auto` (drawn as solid).
fn outline_style_val(p: &mut Parser<'_>, _env: &Env) -> PResult<BorderStyle> {
    if try_ident(p, "auto") {
        return Ok(BorderStyle::Solid);
    }
    keyword(p, BORDER_STYLES)
}

/// Width, style and colour in any order, each at most once and at least one given.
/// Missing parts take the CSS initial values (`medium`, `none`, `currentColor`).
fn line(
    p: &mut Parser<'_>,
    env: &Env,
    style: fn(&mut Parser<'_>, &Env) -> PResult<BorderStyle>,
) -> PResult<(f32, BorderStyle, Color)> {
    let (mut w, mut st, mut c) = (None, None, None);
    loop {
        if w.is_none()
            && let Ok(v) = p.try_parse(|p| border_w(p, env))
        {
            w = Some(v);
            continue;
        }
        if st.is_none()
            && let Ok(v) = p.try_parse(|p| style(p, env))
        {
            st = Some(v);
            continue;
        }
        if c.is_none()
            && let Ok(v) = p.try_parse(|p| color(p, env))
        {
            c = Some(v);
            continue;
        }
        break;
    }
    if w.is_none() && st.is_none() && c.is_none() {
        return err();
    }
    let c = match c {
        Some(c) => c,
        None => {
            env.mark();
            env.current
        }
    };
    Ok((w.unwrap_or(3.0), st.unwrap_or(BorderStyle::None), c))
}

fn border_all(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let (w, st, c) = line(p, env, border_style_val)?;
    Ok(set(move |s| {
        s.border_width = Edges::all(w);
        s.border_style = Edges::all(st);
        s.border_color = Edges::all(c);
    }))
}

fn radius_shorthand(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let r = sides(p, |p| length_pct_nonneg(p, env))?;
    if p.try_parse(|p| p.expect_delim('/')).is_ok() {
        sides(p, |p| length_pct_nonneg(p, env))?;
    }
    let radii = [r.top, r.right, r.bottom, r.left];
    Ok(set(move |s| s.border_radius = radii))
}

fn outline_shorthand(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let (w, st, c) = line(p, env, outline_style_val)?;
    Ok(set(move |s| {
        s.outline_width = w;
        s.outline_style = st;
        s.outline_color = c;
    }))
}

// ---------------------------------------------------------------------------
// Flex and alignment

fn flex_flow(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let (mut dir, mut wrap) = (None, None);
    loop {
        if dir.is_none()
            && let Ok(v) = p.try_parse(|p| keyword(p, FLEX_DIRECTION))
        {
            dir = Some(v);
            continue;
        }
        if wrap.is_none()
            && let Ok(v) = p.try_parse(|p| keyword(p, FLEX_WRAP))
        {
            wrap = Some(v);
            continue;
        }
        break;
    }
    if dir.is_none() && wrap.is_none() {
        return err();
    }
    let dir = dir.unwrap_or_default();
    let wrap = wrap.unwrap_or_default();
    Ok(set(move |s| {
        s.flex_direction = dir;
        s.flex_wrap = wrap;
    }))
}

/// `auto | content | <length-percentage> ≥ 0`.
fn flex_basis_val(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPctAuto> {
    if try_ident(p, "content") {
        return Ok(LengthPctAuto::Auto);
    }
    length_pct_auto_nonneg(p, env)
}

fn flex_shorthand(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let (grow, shrink, basis) = if try_ident(p, "none") {
        (0.0, 0.0, LengthPctAuto::Auto)
    } else if try_ident(p, "auto") {
        (1.0, 1.0, LengthPctAuto::Auto)
    } else {
        let (mut grow, mut shrink, mut basis) = (None, None, None);
        loop {
            // The number is tried first so that `flex: 0 1` is grow/shrink, not a basis of `0`.
            if grow.is_none()
                && let Ok(g) = p.try_parse(|p| number_nonneg(p, env))
            {
                grow = Some(g);
                shrink = p.try_parse(|p| number_nonneg(p, env)).ok();
                continue;
            }
            if basis.is_none()
                && let Ok(b) = p.try_parse(|p| flex_basis_val(p, env))
            {
                basis = Some(b);
                continue;
            }
            break;
        }
        if grow.is_none() && basis.is_none() {
            return err();
        }
        (
            grow.unwrap_or(1.0),
            shrink.unwrap_or(1.0),
            basis.unwrap_or(LengthPctAuto::Percent(0.0)),
        )
    };
    Ok(set(move |s| {
        s.flex_grow = grow;
        s.flex_shrink = shrink;
        s.flex_basis = basis;
    }))
}

/// `normal | <length-percentage> ≥ 0`.
fn gap_val(p: &mut Parser<'_>, env: &Env) -> PResult<LengthPct> {
    if try_ident(p, "normal") {
        return Ok(LengthPct::Px(0.0));
    }
    length_pct_nonneg(p, env)
}

fn gap_shorthand(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let (row, column) = pair(p, |p| gap_val(p, env))?;
    Ok(set(move |s| {
        s.row_gap = row;
        s.column_gap = column;
    }))
}

/// Alignment of items; leading `safe`/`unsafe` and `first`/`last` are accepted and ignored.
fn align_val(p: &mut Parser<'_>, _env: &Env) -> PResult<AlignItems> {
    let _ = try_ident(p, "safe") || try_ident(p, "unsafe");
    if try_ident(p, "first") || try_ident(p, "last") {
        p.expect_ident_matching("baseline")?;
        return Ok(AlignItems::Baseline);
    }
    keyword(p, ALIGN)
}

/// `auto | <align>`; `auto` is `None`.
fn align_self_val(p: &mut Parser<'_>, env: &Env) -> PResult<Option<AlignItems>> {
    if try_ident(p, "auto") {
        return Ok(None);
    }
    Ok(Some(align_val(p, env)?))
}

fn content_val(p: &mut Parser<'_>, _env: &Env) -> PResult<ContentAlign> {
    let _ = try_ident(p, "safe") || try_ident(p, "unsafe");
    keyword(p, CONTENT)
}

fn order_val(p: &mut Parser<'_>, _env: &Env) -> PResult<i32> {
    integer(p)
}

// ---------------------------------------------------------------------------
// Grid

/// `[name name]` line names, skipped.
fn line_names(p: &mut Parser<'_>) -> PResult<()> {
    p.expect_square_bracket_block()?;
    p.parse_nested_block(|p| {
        while !p.is_exhausted() {
            p.expect_ident()?;
        }
        Ok(())
    })
}

/// A track breadth. Mixed `calc()` of px and % is not representable and is rejected.
fn breadth(p: &mut Parser<'_>, env: &Env, allow_fr: bool) -> PResult<TrackBreadth> {
    let state = p.state();
    let t = p.next()?.clone();
    match &t {
        Token::Ident(id) if id.eq_ignore_ascii_case("auto") => return Ok(TrackBreadth::Auto),
        Token::Ident(id) if id.eq_ignore_ascii_case("min-content") => {
            return Ok(TrackBreadth::MinContent);
        }
        Token::Ident(id) if id.eq_ignore_ascii_case("max-content") => {
            return Ok(TrackBreadth::MaxContent);
        }
        Token::Dimension { value, unit, .. } if unit.eq_ignore_ascii_case("fr") => {
            return if allow_fr && *value >= 0.0 {
                Ok(TrackBreadth::Fr(*value))
            } else {
                err()
            };
        }
        _ => {}
    }
    p.reset(&state);
    let l = lp(p, env)?;
    if l.px < 0.0 || l.pct < 0.0 {
        return err();
    }
    match l.to_length_pct() {
        LengthPct::Px(v) => Ok(TrackBreadth::Px(v)),
        LengthPct::Percent(v) => Ok(TrackBreadth::Percent(v)),
        LengthPct::Calc { .. } | LengthPct::Expr(_) => err(),
    }
}

fn track_size(p: &mut Parser<'_>, env: &Env) -> PResult<TrackSize> {
    let state = p.state();
    let t = p.next()?.clone();
    if let Token::Function(name) = &t {
        if name.eq_ignore_ascii_case("minmax") {
            return p.parse_nested_block(|p| {
                let min = breadth(p, env, false)?;
                p.expect_comma()?;
                let max = breadth(p, env, true)?;
                p.expect_exhausted()?;
                Ok(TrackSize::MinMax(min, max))
            });
        }
        if name.eq_ignore_ascii_case("fit-content") {
            return p.parse_nested_block(|p| {
                let l = length_pct_nonneg(p, env)?;
                p.expect_exhausted()?;
                Ok(TrackSize::FitContent(l))
            });
        }
    }
    p.reset(&state);
    Ok(TrackSize::Breadth(breadth(p, env, true)?))
}

/// One or more track sizes (line names skipped).
fn track_sizes(p: &mut Parser<'_>, env: &Env) -> PResult<Vec<TrackSize>> {
    let mut out = Vec::new();
    while !p.is_exhausted() {
        if p.try_parse(line_names).is_ok() {
            continue;
        }
        out.push(track_size(p, env)?);
    }
    if out.is_empty() {
        return err();
    }
    Ok(out)
}

fn repeat(p: &mut Parser<'_>, env: &Env) -> PResult<TrackListItem> {
    p.expect_function_matching("repeat")?;
    p.parse_nested_block(|p| {
        let t = p.next()?.clone();
        let count = match &t {
            Token::Number {
                int_value: Some(n), ..
            } if *n >= 1 => RepeatCount::Count((*n).min(u16::MAX as i32) as u16),
            Token::Ident(id) if id.eq_ignore_ascii_case("auto-fill") => RepeatCount::AutoFill,
            Token::Ident(id) if id.eq_ignore_ascii_case("auto-fit") => RepeatCount::AutoFit,
            _ => return err(),
        };
        p.expect_comma()?;
        Ok(TrackListItem::Repeat(count, track_sizes(p, env)?))
    })
}

/// `none | [<track-size> | repeat() | [line names]]+`.
fn track_list(p: &mut Parser<'_>, env: &Env) -> PResult<Vec<TrackListItem>> {
    if try_ident(p, "none") {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    while !p.is_exhausted() {
        if p.try_parse(line_names).is_ok() {
            continue;
        }
        if let Ok(r) = p.try_parse(|p| repeat(p, env)) {
            out.push(r);
            continue;
        }
        out.push(TrackListItem::Single(track_size(p, env)?));
    }
    if out.is_empty() {
        return err();
    }
    Ok(out)
}

fn grid_auto_flow_val(p: &mut Parser<'_>, _env: &Env) -> PResult<GridAutoFlow> {
    let (mut column, mut dense) = (None, false);
    loop {
        if !dense && try_ident(p, "dense") {
            dense = true;
            continue;
        }
        if column.is_none() {
            if try_ident(p, "row") {
                column = Some(false);
                continue;
            }
            if try_ident(p, "column") {
                column = Some(true);
                continue;
            }
        }
        break;
    }
    if column.is_none() && !dense {
        return err();
    }
    Ok(match (column.unwrap_or(false), dense) {
        (false, false) => GridAutoFlow::Row,
        (true, false) => GridAutoFlow::Column,
        (false, true) => GridAutoFlow::RowDense,
        (true, true) => GridAutoFlow::ColumnDense,
    })
}

/// `auto | <integer> (non-zero) | span <integer> (positive)`.
fn grid_line(p: &mut Parser<'_>, _env: &Env) -> PResult<GridLine> {
    if try_ident(p, "auto") {
        return Ok(GridLine::Auto);
    }
    if try_ident(p, "span") {
        let n = p.expect_integer()?;
        if n < 1 {
            return err();
        }
        return Ok(GridLine::Span(n.min(u16::MAX as i32) as u16));
    }
    let n = p.expect_integer()?;
    if n == 0 {
        return err();
    }
    Ok(GridLine::Line(
        n.clamp(i16::MIN as i32, i16::MAX as i32) as i16
    ))
}

/// Up to `max` lines separated by `/`; omitted ones are `auto`.
fn grid_lines(p: &mut Parser<'_>, env: &Env, max: usize) -> PResult<[GridLine; 4]> {
    let mut out = [GridLine::Auto; 4];
    out[0] = grid_line(p, env)?;
    let mut i = 1;
    while i < max && p.try_parse(|p| p.expect_delim('/')).is_ok() {
        out[i] = grid_line(p, env)?;
        i += 1;
    }
    Ok(out)
}

/// `<row-start> / <column-start> / <row-end> / <column-end>`.
fn grid_area(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let l = grid_lines(p, env, 4)?;
    Ok(set(move |s| {
        s.grid_row = GridPlacement {
            start: l[0],
            end: l[2],
        };
        s.grid_column = GridPlacement {
            start: l[1],
            end: l[3],
        };
    }))
}

// ---------------------------------------------------------------------------
// Overflow and stacking

fn overflow_shorthand(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let (x, y) = pair(p, |p| keyword(p, OVERFLOW))?;
    Ok(set(move |s| {
        s.overflow_x = x;
        s.overflow_y = y;
    }))
}

fn scrollbar_color_val(p: &mut Parser<'_>, env: &Env) -> PResult<Option<(Color, Color)>> {
    if try_ident(p, "auto") {
        return Ok(None);
    }
    let thumb = color(p, env)?;
    let track = color(p, env)?;
    Ok(Some((thumb, track)))
}

fn z_index_val(p: &mut Parser<'_>, _env: &Env) -> PResult<Option<i32>> {
    if try_ident(p, "auto") {
        return Ok(None);
    }
    Ok(Some(integer(p)?))
}

fn opacity_val(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    Ok(number_or_percent(p, env)?.clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------

pub(crate) static PROPS: &[PropDef] = &[
    // Display and positioning
    kw!("display", display, DISPLAY),
    kw!("position", position, POSITION),
    kw!("box-sizing", box_sizing, BOX_SIZING),
    edge!("top", inset, top, length_pct_auto),
    edge!("right", inset, right, length_pct_auto),
    edge!("bottom", inset, bottom, length_pct_auto),
    edge!("left", inset, left, length_pct_auto),
    edges!("inset", inset, length_pct_auto),
    // Size
    field!("width", width, length_pct_auto_nonneg),
    field!("height", height, length_pct_auto_nonneg),
    field!("min-width", min_width, length_pct_auto_nonneg),
    field!("min-height", min_height, length_pct_auto_nonneg),
    field!("max-width", max_width, size_max),
    field!("max-height", max_height, size_max),
    field!("aspect-ratio", aspect_ratio, aspect),
    // Margin
    edges!("margin", margin, length_pct_auto),
    edge!("margin-top", margin, top, length_pct_auto),
    edge!("margin-right", margin, right, length_pct_auto),
    edge!("margin-bottom", margin, bottom, length_pct_auto),
    edge!("margin-left", margin, left, length_pct_auto),
    // Padding
    edges!("padding", padding, length_pct_nonneg),
    edge!("padding-top", padding, top, length_pct_nonneg),
    edge!("padding-right", padding, right, length_pct_nonneg),
    edge!("padding-bottom", padding, bottom, length_pct_nonneg),
    edge!("padding-left", padding, left, length_pct_nonneg),
    // Border width, style, colour
    edges!("border-width", border_width, border_w),
    edge!("border-top-width", border_width, top, border_w),
    edge!("border-right-width", border_width, right, border_w),
    edge!("border-bottom-width", border_width, bottom, border_w),
    edge!("border-left-width", border_width, left, border_w),
    edges!("border-style", border_style, border_style_val),
    edge!("border-top-style", border_style, top, border_style_val),
    edge!("border-right-style", border_style, right, border_style_val),
    edge!(
        "border-bottom-style",
        border_style,
        bottom,
        border_style_val
    ),
    edge!("border-left-style", border_style, left, border_style_val),
    edges!("border-color", border_color, color),
    edge!("border-top-color", border_color, top, color),
    edge!("border-right-color", border_color, right, color),
    edge!("border-bottom-color", border_color, bottom, color),
    edge!("border-left-color", border_color, left, color),
    // Border shorthands
    PropDef {
        name: "border",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.border_width = s.border_width;
            d.border_style = s.border_style;
            d.border_color = s.border_color;
        }),
        parse: border_all,
    },
    border_side!("border-top", top),
    border_side!("border-right", right),
    border_side!("border-bottom", bottom),
    border_side!("border-left", left),
    // Border radius
    PropDef {
        name: "border-radius",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| d.border_radius = s.border_radius),
        parse: radius_shorthand,
    },
    corner!("border-top-left-radius", 0),
    corner!("border-top-right-radius", 1),
    corner!("border-bottom-right-radius", 2),
    corner!("border-bottom-left-radius", 3),
    // Outline
    PropDef {
        name: "outline",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.outline_width = s.outline_width;
            d.outline_style = s.outline_style;
            d.outline_color = s.outline_color;
        }),
        parse: outline_shorthand,
    },
    field!("outline-width", outline_width, border_w),
    field!("outline-style", outline_style, outline_style_val),
    field!("outline-color", outline_color, color),
    field!("outline-offset", outline_offset, length),
    // Flex
    kw!("flex-direction", flex_direction, FLEX_DIRECTION),
    kw!("flex-wrap", flex_wrap, FLEX_WRAP),
    PropDef {
        name: "flex-flow",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.flex_direction = s.flex_direction;
            d.flex_wrap = s.flex_wrap;
        }),
        parse: flex_flow,
    },
    field!("flex-grow", flex_grow, number_nonneg),
    field!("flex-shrink", flex_shrink, number_nonneg),
    field!("flex-basis", flex_basis, flex_basis_val),
    PropDef {
        name: "flex",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.flex_grow = s.flex_grow;
            d.flex_shrink = s.flex_shrink;
            d.flex_basis = s.flex_basis;
        }),
        parse: flex_shorthand,
    },
    field!("order", order, order_val),
    // Gaps
    PropDef {
        name: "gap",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.row_gap = s.row_gap;
            d.column_gap = s.column_gap;
        }),
        parse: gap_shorthand,
    },
    PropDef {
        name: "grid-gap",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.row_gap = s.row_gap;
            d.column_gap = s.column_gap;
        }),
        parse: gap_shorthand,
    },
    field!("row-gap", row_gap, gap_val),
    field!("column-gap", column_gap, gap_val),
    field!("grid-row-gap", row_gap, gap_val),
    field!("grid-column-gap", column_gap, gap_val),
    // Alignment
    field!("justify-content", justify_content, content_val),
    field!("align-content", align_content, content_val),
    field!("align-items", align_items, align_val),
    field!("justify-items", justify_items, align_val),
    field!("align-self", align_self, align_self_val),
    field!("justify-self", justify_self, align_self_val),
    place!("place-items", align_items, justify_items, align_val),
    place!("place-content", align_content, justify_content, content_val),
    place!("place-self", align_self, justify_self, align_self_val),
    // Grid
    field!("grid-template-columns", grid_template_columns, track_list),
    field!("grid-template-rows", grid_template_rows, track_list),
    field!("grid-auto-columns", grid_auto_columns, track_sizes),
    field!("grid-auto-rows", grid_auto_rows, track_sizes),
    field!("grid-auto-flow", grid_auto_flow, grid_auto_flow_val),
    grid_line_prop!("grid-column-start", grid_column, start),
    grid_line_prop!("grid-column-end", grid_column, end),
    grid_line_prop!("grid-row-start", grid_row, start),
    grid_line_prop!("grid-row-end", grid_row, end),
    grid_placement!("grid-column", grid_column),
    grid_placement!("grid-row", grid_row),
    PropDef {
        name: "grid-area",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.grid_row = s.grid_row;
            d.grid_column = s.grid_column;
        }),
        parse: grid_area,
    },
    // Overflow and stacking
    PropDef {
        name: "overflow",
        inherited: false,
        copy_early: None,
        copy: Some(|d, s| {
            d.overflow_x = s.overflow_x;
            d.overflow_y = s.overflow_y;
        }),
        parse: overflow_shorthand,
    },
    kw!("overflow-x", overflow_x, OVERFLOW),
    kw!("overflow-y", overflow_y, OVERFLOW),
    kw!("scrollbar-width", scrollbar_width, SCROLLBAR_WIDTH),
    field!("scrollbar-color", scrollbar_color, scrollbar_color_val),
    field!("z-index", z_index, z_index_val),
    PropDef {
        name: "visibility",
        inherited: true,
        copy_early: None,
        copy: Some(|d, s| d.visibility = s.visibility),
        parse: |p, _| {
            let v = keyword(p, VISIBILITY)?;
            Ok(set(move |s| s.visibility = v))
        },
    },
    field!("opacity", opacity, opacity_val),
];
