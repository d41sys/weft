//! Text, interaction, `content`, motion (`transition*` / `animation*`) properties,
//! and the properties that are accepted but have no effect in weft.
//!
//! Limits: `content` ignores `attr()` / `counter()` pieces (they need the element);
//! `font-weight: bolder | lighter` are absolute (700 / 300), not parent-relative.

use std::sync::Arc;

use cssparser::{Parser, Token};
use weft_base::{Cursor, Easing, TextAlign};

use crate::color::color as parse_color;
use crate::computed::*;
use crate::value::*;

// ---------------------------------------------------------------------------
// Table construction

/// A property with a plain second-pass copy of the listed fields.
macro_rules! prop {
    ($name:literal, $inh:expr, [$($f:ident),+], $parse:expr) => {
        PropDef {
            name: $name,
            inherited: $inh,
            copy_early: None,
            copy: Some(|d: &mut ComputedStyle, s: &ComputedStyle| {
                $(d.$f = s.$f.clone();)+
            }),
            parse: $parse,
        }
    };
}

/// A property that is accepted and has no effect.
macro_rules! ignored {
    ($name:literal) => {
        PropDef {
            name: $name,
            inherited: false,
            copy_early: None,
            copy: None,
            parse: p_ignore,
        }
    };
}

/// A property parsed by a single keyword table into one style field.
macro_rules! keyword_fn {
    ($fname:ident, $field:ident, $table:expr) => {
        fn $fname(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
            let v = keyword(p, $table)?;
            Ok(set(move |s| s.$field = v))
        }
    };
}

pub(crate) static PROPS: &[PropDef] = &[
    // Text
    PropDef {
        name: "color",
        inherited: true,
        copy_early: Some(|d: &mut ComputedStyle, s: &ComputedStyle| d.color = s.color),
        copy: None,
        parse: p_color,
    },
    prop!("font-family", true, [font_family], p_font_family),
    PropDef {
        name: "font-size",
        inherited: true,
        copy_early: Some(|d: &mut ComputedStyle, s: &ComputedStyle| d.font_size = s.font_size),
        copy: None,
        parse: p_font_size,
    },
    prop!("font-weight", true, [font_weight], p_font_weight),
    prop!("font-style", true, [font_italic], p_font_style),
    prop!(
        "font-variant-numeric",
        true,
        [tabular_nums],
        p_variant_numeric
    ),
    ignored!("font-variant"),
    ignored!("font-feature-settings"),
    PropDef {
        name: "font",
        inherited: true,
        copy_early: Some(|d: &mut ComputedStyle, s: &ComputedStyle| d.font_size = s.font_size),
        copy: Some(|d: &mut ComputedStyle, s: &ComputedStyle| {
            d.font_family = s.font_family.clone();
            d.font_weight = s.font_weight;
            d.font_italic = s.font_italic;
            d.line_height = s.line_height;
        }),
        parse: p_font,
    },
    prop!("line-height", true, [line_height], p_line_height),
    prop!("letter-spacing", true, [letter_spacing], p_letter_spacing),
    ignored!("word-spacing"),
    prop!("text-align", true, [text_align], p_text_align),
    prop!("white-space", true, [white_space], p_white_space),
    prop!("overflow-wrap", true, [overflow_wrap], p_overflow_wrap),
    prop!("word-wrap", true, [overflow_wrap], p_overflow_wrap),
    prop!("word-break", true, [overflow_wrap], p_word_break),
    prop!("text-transform", true, [text_transform], p_text_transform),
    prop!("caret-color", true, [caret_color], p_caret_color),
    prop!("text-overflow", false, [text_overflow], p_text_overflow),
    prop!("line-clamp", false, [line_clamp], p_line_clamp),
    prop!("-webkit-line-clamp", false, [line_clamp], p_line_clamp),
    prop!(
        "text-decoration-line",
        false,
        [text_decoration_line],
        p_decoration_line
    ),
    prop!(
        "text-decoration-color",
        false,
        [text_decoration_color],
        p_decoration_color
    ),
    ignored!("text-decoration-style"),
    ignored!("text-decoration-thickness"),
    ignored!("text-underline-offset"),
    ignored!("text-decoration-skip-ink"),
    prop!(
        "text-decoration",
        false,
        [text_decoration_line, text_decoration_color],
        p_text_decoration
    ),
    // Interaction
    prop!("cursor", true, [cursor], p_cursor),
    prop!("pointer-events", true, [pointer_events], p_pointer_events),
    prop!("user-select", true, [user_select], p_user_select),
    prop!("-webkit-user-select", true, [user_select], p_user_select),
    prop!("app-region", false, [app_region], p_app_region),
    prop!("-webkit-app-region", false, [app_region], p_app_region),
    // Generated content
    prop!("content", false, [content], p_content),
    // Motion
    prop!(
        "transition-property",
        false,
        [transitions],
        p_transition_property
    ),
    prop!(
        "transition-duration",
        false,
        [transitions],
        p_transition_duration
    ),
    prop!("transition-delay", false, [transitions], p_transition_delay),
    prop!(
        "transition-timing-function",
        false,
        [transitions],
        p_transition_easing
    ),
    ignored!("transition-behavior"),
    prop!("transition", false, [transitions], p_transition),
    prop!("animation-name", false, [animations], p_animation_name),
    prop!(
        "animation-duration",
        false,
        [animations],
        p_animation_duration
    ),
    prop!("animation-delay", false, [animations], p_animation_delay),
    prop!(
        "animation-timing-function",
        false,
        [animations],
        p_animation_easing
    ),
    prop!(
        "animation-iteration-count",
        false,
        [animations],
        p_animation_iterations
    ),
    prop!(
        "animation-direction",
        false,
        [animations],
        p_animation_direction
    ),
    prop!("animation-fill-mode", false, [animations], p_animation_fill),
    prop!(
        "animation-play-state",
        false,
        [animations],
        p_animation_play_state
    ),
    prop!("animation", false, [animations], p_animation),
    // Accepted, no effect
    ignored!("will-change"),
    ignored!("-webkit-font-smoothing"),
    ignored!("-moz-osx-font-smoothing"),
    ignored!("text-rendering"),
    ignored!("-webkit-tap-highlight-color"),
    ignored!("touch-action"),
    ignored!("contain"),
    ignored!("isolation"),
    ignored!("appearance"),
    ignored!("-webkit-appearance"),
    ignored!("resize"),
    ignored!("font-kerning"),
    ignored!("font-optical-sizing"),
    ignored!("tab-size"),
    ignored!("text-size-adjust"),
    ignored!("-webkit-text-size-adjust"),
    ignored!("color-scheme"),
    ignored!("accent-color"),
    ignored!("list-style"),
    ignored!("list-style-type"),
    ignored!("list-style-position"),
    ignored!("vertical-align"),
    ignored!("text-indent"),
    ignored!("hyphens"),
    ignored!("quotes"),
    ignored!("scroll-behavior"),
    ignored!("scroll-snap-type"),
    ignored!("scroll-snap-align"),
    ignored!("overscroll-behavior"),
    ignored!("overscroll-behavior-x"),
    ignored!("overscroll-behavior-y"),
    ignored!("object-fit"),
    ignored!("object-position"),
    ignored!("image-rendering"),
    ignored!("fill"),
    ignored!("stroke"),
    ignored!("stroke-width"),
    ignored!("clip-path"),
    ignored!("shape-rendering"),
    ignored!("forced-color-adjust"),
    ignored!("print-color-adjust"),
    ignored!("-webkit-print-color-adjust"),
    ignored!("user-drag"),
    ignored!("-webkit-user-drag"),
    ignored!("table-layout"),
    ignored!("border-collapse"),
    ignored!("border-spacing"),
    ignored!("caption-side"),
    ignored!("empty-cells"),
    ignored!("float"),
    ignored!("clear"),
    ignored!("clip"),
    ignored!("columns"),
    ignored!("column-count"),
    ignored!("column-width"),
    ignored!("perspective"),
    ignored!("backface-visibility"),
    ignored!("transform-style"),
    ignored!("transform-box"),
    ignored!("-webkit-text-fill-color"),
    ignored!("-webkit-box-orient"),
    ignored!("-webkit-box-pack"),
    ignored!("-webkit-box-align"),
    ignored!("container-type"),
    ignored!("container-name"),
    ignored!("content-visibility"),
];

// ---------------------------------------------------------------------------
// Shared helpers

/// Consumes every remaining token (nested blocks included); at least one is required.
fn p_ignore(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    p.next()?;
    while p.next().is_ok() {}
    Ok(nothing())
}

/// Consumes the body of a function whose name token was just read.
fn skip_block(p: &mut Parser<'_>) -> PResult<()> {
    p.parse_nested_block(|p| -> PResult<()> {
        while p.next().is_ok() {}
        Ok(())
    })
}

// ---------------------------------------------------------------------------
// Font

fn p_color(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let c = parse_color(p, env)?;
    Ok(set_early(move |s| s.color = c))
}

const GENERIC_FAMILIES: &[&str] = &[
    "system-ui",
    "sans-serif",
    "serif",
    "monospace",
    "ui-monospace",
    "ui-sans-serif",
    "ui-serif",
    "ui-rounded",
    "cursive",
    "fantasy",
    "math",
    "emoji",
    "fangsong",
    "-apple-system",
];

/// One `<family-name>`: a quoted string, or idents joined with single spaces.
fn family_item(p: &mut Parser<'_>) -> PResult<String> {
    let t = p.next()?.clone();
    match &t {
        Token::QuotedString(s) => Ok(s.to_string()),
        Token::Ident(first) => {
            let mut parts = vec![first.to_string()];
            while let Ok(id) = p.try_parse(|p| p.expect_ident_cloned()) {
                parts.push(id.to_string());
            }
            if parts.len() == 1 {
                let lower = parts[0].to_ascii_lowercase();
                if GENERIC_FAMILIES.contains(&lower.as_str()) {
                    return Ok(lower);
                }
            }
            Ok(parts.join(" "))
        }
        _ => err(),
    }
}

fn p_font_family(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = Arc::new(comma_list(p, family_item)?);
    Ok(set(move |s| s.font_family = list.clone()))
}

/// `<absolute-size> | larger | smaller | <length-percentage>`, in px. `em` and `%`
/// are relative to the parent's font size.
fn font_size_value(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    if let Ok(v) = p.try_parse(|p| {
        keyword(
            p,
            &[
                ("xx-small", 9.0f32),
                ("x-small", 10.0),
                ("small", 13.0),
                ("medium", 16.0),
                ("large", 18.0),
                ("x-large", 24.0),
                ("xx-large", 32.0),
                ("xxx-large", 48.0),
            ],
        )
    }) {
        return Ok(v);
    }
    if try_ident(p, "larger") {
        env.mark();
        return Ok(env.parent_font_size * 1.2);
    }
    if try_ident(p, "smaller") {
        env.mark();
        return Ok(env.parent_font_size / 1.2);
    }
    let e = env.with_em(env.parent_font_size);
    let l = lp_against(p, &e, env.parent_font_size)?;
    if l.px < 0.0 || l.pct < 0.0 {
        return err();
    }
    if l.pct != 0.0 {
        env.mark();
    }
    Ok(l.px + l.pct * env.parent_font_size)
}

fn p_font_size(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let v = font_size_value(p, env)?;
    Ok(set_early(move |s| s.font_size = v))
}

fn weight_value(p: &mut Parser<'_>, env: &Env) -> PResult<u16> {
    if let Ok(w) = p.try_parse(|p| {
        keyword(
            p,
            &[
                ("normal", 400u16),
                ("bold", 700),
                ("bolder", 700),
                ("lighter", 300),
            ],
        )
    }) {
        return Ok(w);
    }
    let n = number(p, env)?;
    if !(1.0..=1000.0).contains(&n) {
        return err();
    }
    Ok(n.round() as u16)
}

fn p_font_weight(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let w = weight_value(p, env)?;
    Ok(set(move |s| s.font_weight = w))
}

/// `normal | italic | oblique [<angle>]`: true for italic and oblique.
fn style_value(p: &mut Parser<'_>) -> PResult<bool> {
    match keyword(p, &[("normal", 0u8), ("italic", 1), ("oblique", 2)])? {
        0 => Ok(false),
        1 => Ok(true),
        _ => {
            let _ = p.try_parse(|p| angle(p));
            Ok(true)
        }
    }
}

fn p_font_style(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let v = style_value(p)?;
    Ok(set(move |s| s.font_italic = v))
}

fn p_variant_numeric(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    if try_ident(p, "normal") {
        return Ok(set(|s| s.tabular_nums = false));
    }
    let table = [
        ("tabular-nums", true),
        ("proportional-nums", false),
        ("lining-nums", false),
        ("oldstyle-nums", false),
        ("slashed-zero", false),
        ("ordinal", false),
        ("diagonal-fractions", false),
        ("stacked-fractions", false),
    ];
    let mut tabular = false;
    let mut n = 0;
    while let Ok(v) = p.try_parse(|p| keyword(p, &table)) {
        tabular |= v;
        n += 1;
    }
    if n == 0 {
        return err();
    }
    Ok(set(move |s| s.tabular_nums = tabular))
}

fn p_font(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let system = [
        ("caption", ()),
        ("icon", ()),
        ("menu", ()),
        ("message-box", ()),
        ("small-caption", ()),
        ("status-bar", ()),
    ];
    if p.try_parse(|p| keyword(p, &system)).is_ok() {
        let family = Arc::new(vec!["system-ui".to_string()]);
        return Ok(font_parsed(13.0, family, 400, false, LineHeight::Normal));
    }
    let stretch = [
        ("ultra-condensed", ()),
        ("extra-condensed", ()),
        ("condensed", ()),
        ("semi-condensed", ()),
        ("semi-expanded", ()),
        ("expanded", ()),
        ("extra-expanded", ()),
        ("ultra-expanded", ()),
    ];
    let mut weight = 400u16;
    let mut italic = false;
    loop {
        if try_ident(p, "normal") || try_ident(p, "small-caps") {
            continue;
        }
        if let Ok(it) = p.try_parse(|p| style_value(p)) {
            italic = it;
            continue;
        }
        if p.try_parse(|p| keyword(p, &stretch)).is_ok() {
            continue;
        }
        if let Ok(w) = p.try_parse(|p| weight_value(p, env)) {
            weight = w;
            continue;
        }
        break;
    }
    let size = font_size_value(p, env)?;
    let line_height = if p.try_parse(|p| p.expect_delim('/')).is_ok() {
        line_height_value(p, &env.with_em(size))?
    } else {
        LineHeight::Normal
    };
    let family = Arc::new(comma_list(p, family_item)?);
    Ok(font_parsed(size, family, weight, italic, line_height))
}

/// The `font` shorthand result: size in the early pass, the rest in the second.
fn font_parsed(
    size: f32,
    family: Arc<Vec<String>>,
    weight: u16,
    italic: bool,
    line_height: LineHeight,
) -> Parsed {
    let early: Setter = Arc::new(move |s: &mut ComputedStyle, _: &mut Motion| s.font_size = size);
    let rest: Setter = Arc::new(move |s: &mut ComputedStyle, _: &mut Motion| {
        s.font_family = family.clone();
        s.font_weight = weight;
        s.font_italic = italic;
        s.line_height = line_height;
    });
    Parsed {
        early: Some(early),
        rest: Some(rest),
    }
}

// ---------------------------------------------------------------------------
// Text layout

/// `normal | <number> | <percentage> | <length>`; percentages are of `env.em`.
fn line_height_value(p: &mut Parser<'_>, env: &Env) -> PResult<LineHeight> {
    if try_ident(p, "normal") {
        return Ok(LineHeight::Normal);
    }
    if let Ok(n) = p.try_parse(|p| number_nonneg(p, env)) {
        return Ok(LineHeight::Number(n));
    }
    let l = lp_against(p, env, env.em)?;
    if l.px < 0.0 || l.pct < 0.0 {
        return err();
    }
    if l.pct != 0.0 {
        env.mark();
    }
    Ok(LineHeight::Px(l.px + l.pct * env.em))
}

fn p_line_height(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let v = line_height_value(p, env)?;
    Ok(set(move |s| s.line_height = v))
}

fn p_letter_spacing(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let v = if try_ident(p, "normal") {
        0.0
    } else {
        length(p, env)?
    };
    Ok(set(move |s| s.letter_spacing = v))
}

keyword_fn!(
    p_text_align,
    text_align,
    &[
        ("start", TextAlign::Start),
        ("end", TextAlign::End),
        ("left", TextAlign::Left),
        ("right", TextAlign::Right),
        ("center", TextAlign::Center),
        ("justify", TextAlign::Justify),
        ("match-parent", TextAlign::Start),
        ("-webkit-center", TextAlign::Center),
        ("-webkit-left", TextAlign::Left),
        ("-webkit-right", TextAlign::Right),
    ]
);

keyword_fn!(
    p_white_space,
    white_space,
    &[
        ("normal", WhiteSpace::Normal),
        ("nowrap", WhiteSpace::NoWrap),
        ("pre", WhiteSpace::Pre),
        ("pre-wrap", WhiteSpace::PreWrap),
        ("pre-line", WhiteSpace::PreLine),
        ("break-spaces", WhiteSpace::PreWrap),
    ]
);

keyword_fn!(
    p_overflow_wrap,
    overflow_wrap,
    &[
        ("normal", OverflowWrap::Normal),
        ("anywhere", OverflowWrap::Anywhere),
        ("break-word", OverflowWrap::BreakWord),
    ]
);

keyword_fn!(
    p_text_transform,
    text_transform,
    &[
        ("none", TextTransform::None),
        ("uppercase", TextTransform::Uppercase),
        ("lowercase", TextTransform::Lowercase),
        ("capitalize", TextTransform::Capitalize),
    ]
);

keyword_fn!(
    p_text_overflow,
    text_overflow,
    &[
        ("clip", TextOverflow::Clip),
        ("ellipsis", TextOverflow::Ellipsis)
    ]
);

/// `word-break`: `break-word` and `break-all` set `overflow-wrap`; the rest leave it.
fn p_word_break(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let v = keyword(
        p,
        &[
            ("normal", None),
            ("keep-all", None),
            ("break-word", Some(OverflowWrap::BreakWord)),
            ("break-all", Some(OverflowWrap::Anywhere)),
        ],
    )?;
    Ok(set(move |s| {
        if let Some(w) = v {
            s.overflow_wrap = w;
        }
    }))
}

fn p_caret_color(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let v = if try_ident(p, "auto") {
        None
    } else {
        Some(parse_color(p, env)?)
    };
    Ok(set(move |s| s.caret_color = v))
}

fn p_line_clamp(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let v = if try_ident(p, "none") {
        None
    } else {
        let n = integer(p)?;
        if n < 1 {
            return err();
        }
        Some(n as u32)
    };
    Ok(set(move |s| s.line_clamp = v))
}

// ---------------------------------------------------------------------------
// Text decoration

/// One of `underline overline line-through blink` added to `line`.
fn decoration_keyword(p: &mut Parser<'_>, line: &mut TextDecorationLine) -> PResult<()> {
    match keyword(
        p,
        &[
            ("underline", 0u8),
            ("overline", 1),
            ("line-through", 2),
            ("blink", 3),
        ],
    )? {
        0 => line.underline = true,
        1 => line.overline = true,
        2 => line.line_through = true,
        _ => {}
    }
    Ok(())
}

fn p_decoration_line(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let mut line = TextDecorationLine::default();
    if !try_ident(p, "none") {
        decoration_keyword(p, &mut line)?;
        while p.try_parse(|p| decoration_keyword(p, &mut line)).is_ok() {}
    }
    Ok(set(move |s| s.text_decoration_line = line))
}

fn p_decoration_color(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let c = parse_color(p, env)?;
    Ok(set(move |s| s.text_decoration_color = Some(c)))
}

fn p_text_decoration(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let styles = [
        ("solid", ()),
        ("double", ()),
        ("dotted", ()),
        ("dashed", ()),
        ("wavy", ()),
    ];
    let mut line = TextDecorationLine::default();
    let mut color = None;
    let mut seen = 0;
    while !p.is_exhausted() {
        seen += 1;
        if p.try_parse(|p| decoration_keyword(p, &mut line)).is_ok()
            || try_ident(p, "none")
            || p.try_parse(|p| keyword(p, &styles)).is_ok()
            || try_ident(p, "auto")
            || try_ident(p, "from-font")
            || p.try_parse(|p| length_pct_nonneg(p, env)).is_ok()
        {
            continue;
        }
        if color.is_none()
            && let Ok(c) = p.try_parse(|p| parse_color(p, env))
        {
            color = Some(c);
            continue;
        }
        return err();
    }
    if seen == 0 {
        return err();
    }
    Ok(set(move |s| {
        s.text_decoration_line = line;
        s.text_decoration_color = color;
    }))
}

// ---------------------------------------------------------------------------
// Interaction

static CURSORS: &[(&str, Cursor)] = &[
    ("auto", Cursor::Default),
    ("default", Cursor::Default),
    ("none", Cursor::Default),
    ("context-menu", Cursor::Default),
    ("help", Cursor::Default),
    ("cell", Cursor::Default),
    ("alias", Cursor::Default),
    ("copy", Cursor::Default),
    ("zoom-in", Cursor::Default),
    ("zoom-out", Cursor::Default),
    ("all-scroll", Cursor::Default),
    ("text", Cursor::Text),
    ("vertical-text", Cursor::Text),
    ("pointer", Cursor::Pointer),
    ("move", Cursor::Move),
    ("grab", Cursor::Grab),
    ("grabbing", Cursor::Grabbing),
    ("not-allowed", Cursor::NotAllowed),
    ("no-drop", Cursor::NotAllowed),
    ("wait", Cursor::Wait),
    ("progress", Cursor::Progress),
    ("crosshair", Cursor::Crosshair),
    ("ew-resize", Cursor::EwResize),
    ("e-resize", Cursor::EwResize),
    ("w-resize", Cursor::EwResize),
    ("ns-resize", Cursor::NsResize),
    ("n-resize", Cursor::NsResize),
    ("s-resize", Cursor::NsResize),
    ("nesw-resize", Cursor::NeswResize),
    ("ne-resize", Cursor::NeswResize),
    ("sw-resize", Cursor::NeswResize),
    ("nwse-resize", Cursor::NwseResize),
    ("nw-resize", Cursor::NwseResize),
    ("se-resize", Cursor::NwseResize),
    ("col-resize", Cursor::ColResize),
    ("row-resize", Cursor::RowResize),
];

/// `url(...) [x y]` gives `None` (images are not supported); a keyword gives its cursor.
fn cursor_item(p: &mut Parser<'_>) -> PResult<Option<Cursor>> {
    let state = p.state();
    let t = p.next()?.clone();
    match &t {
        Token::UnquotedUrl(_) => {}
        Token::Function(f) if f.eq_ignore_ascii_case("url") => skip_block(p)?,
        Token::Ident(_) => {
            p.reset(&state);
            return Ok(Some(keyword(p, CURSORS)?));
        }
        _ => return err(),
    }
    while p.try_parse(|p| p.expect_number()).is_ok() {}
    Ok(None)
}

fn p_cursor(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, cursor_item)?;
    let Some(Some(c)) = list.last().copied() else {
        return err();
    };
    Ok(set(move |s| s.cursor = c))
}

keyword_fn!(
    p_pointer_events,
    pointer_events,
    &[
        ("auto", PointerEvents::Auto),
        ("none", PointerEvents::None),
        ("visiblepainted", PointerEvents::Auto),
        ("visiblefill", PointerEvents::Auto),
        ("visiblestroke", PointerEvents::Auto),
        ("visible", PointerEvents::Auto),
        ("painted", PointerEvents::Auto),
        ("fill", PointerEvents::Auto),
        ("stroke", PointerEvents::Auto),
        ("all", PointerEvents::Auto),
    ]
);

keyword_fn!(
    p_user_select,
    user_select,
    &[
        ("auto", UserSelect::Auto),
        ("none", UserSelect::None),
        ("text", UserSelect::Text),
        ("all", UserSelect::All),
        ("contain", UserSelect::Text),
    ]
);

keyword_fn!(
    p_app_region,
    app_region,
    &[
        ("none", AppRegion::None),
        ("drag", AppRegion::Drag),
        ("no-drag", AppRegion::NoDrag)
    ]
);

// ---------------------------------------------------------------------------
// content

/// `none | normal | [<string> | open-quote | close-quote | attr() | counter()]+`.
/// `attr()` and `counter()` need the element and contribute nothing.
fn p_content(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    if try_ident(p, "none") || try_ident(p, "normal") {
        return Ok(set(|s| s.content = None));
    }
    let mut out = String::new();
    let mut n = 0;
    while let Ok(t) = p.next().cloned() {
        match &t {
            Token::QuotedString(text) => out.push_str(text),
            Token::Ident(id) => {
                if id.eq_ignore_ascii_case("open-quote") || id.eq_ignore_ascii_case("close-quote") {
                    out.push('"');
                } else if !id.eq_ignore_ascii_case("no-open-quote")
                    && !id.eq_ignore_ascii_case("no-close-quote")
                {
                    return err();
                }
            }
            Token::Function(f)
                if f.eq_ignore_ascii_case("attr")
                    || f.eq_ignore_ascii_case("counter")
                    || f.eq_ignore_ascii_case("counters") =>
            {
                skip_block(p)?;
            }
            Token::Delim('/') if n > 0 => {
                while p.next().is_ok() {}
                break;
            }
            _ => return err(),
        }
        n += 1;
    }
    if n == 0 {
        return err();
    }
    Ok(set(move |s| s.content = Some(out.clone())))
}

// ---------------------------------------------------------------------------
// Transitions

/// The transition property entries a CSS property name stands for (none if unknown).
fn transition_names(name: &str) -> Vec<TransitionProperty> {
    let lower = name.to_ascii_lowercase();
    match lower.as_str() {
        "all" => vec![TransitionProperty::All],
        "none" => vec![TransitionProperty::None],
        _ => match PropertyId::from_name(&lower) {
            Some(id) => vec![TransitionProperty::Prop(id)],
            None => PropertyId::expand(&lower)
                .into_iter()
                .map(TransitionProperty::Prop)
                .collect(),
        },
    }
}

fn p_transition_property(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let names = comma_list(p, |p| Ok(p.expect_ident_cloned()?.to_string()))?;
    let mut list: Vec<TransitionProperty> =
        names.iter().flat_map(|n| transition_names(n)).collect();
    if list.is_empty() {
        list.push(TransitionProperty::None);
    }
    Ok(set_motion(move |m| m.t_property = Some(list.clone())))
}

fn time_nonneg(p: &mut Parser<'_>) -> PResult<f32> {
    let t = time(p)?;
    if t < 0.0 { err() } else { Ok(t) }
}

fn p_transition_duration(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, time_nonneg)?;
    Ok(set_motion(move |m| m.t_duration = Some(list.clone())))
}

fn p_transition_delay(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, time)?;
    Ok(set_motion(move |m| m.t_delay = Some(list.clone())))
}

fn p_transition_easing(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, easing)?;
    Ok(set_motion(move |m| m.t_easing = Some(list.clone())))
}

type TransitionEntry = (TransitionProperty, f32, f32, Easing);

/// One `transition` item; empty when its property name matches nothing.
fn transition_item(p: &mut Parser<'_>) -> PResult<Vec<TransitionEntry>> {
    let mut name: Option<String> = None;
    let mut duration: Option<f32> = None;
    let mut delay: Option<f32> = None;
    let mut ease: Option<Easing> = None;
    let mut seen = 0;
    while !p.is_exhausted() {
        seen += 1;
        if let Ok(t) = p.try_parse(|p| time(p)) {
            if duration.is_none() {
                if t < 0.0 {
                    return err();
                }
                duration = Some(t);
            } else if delay.is_none() {
                delay = Some(t);
            } else {
                return err();
            }
            continue;
        }
        if ease.is_none()
            && let Ok(e) = p.try_parse(|p| easing(p))
        {
            ease = Some(e);
            continue;
        }
        if name.is_none()
            && let Ok(id) = p.try_parse(|p| p.expect_ident_cloned())
        {
            name = Some(id.to_string());
            continue;
        }
        return err();
    }
    if seen == 0 {
        return err();
    }
    let props = match name {
        Some(n) => transition_names(&n),
        None => vec![TransitionProperty::All],
    };
    let (duration, delay, ease) = (
        duration.unwrap_or(0.0),
        delay.unwrap_or(0.0),
        ease.unwrap_or(Easing::EASE),
    );
    Ok(props
        .into_iter()
        .map(|pr| (pr, duration, delay, ease))
        .collect())
}

fn p_transition(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let entries: Vec<TransitionEntry> = comma_list(p, transition_item)?
        .into_iter()
        .flatten()
        .collect();
    let mut props: Vec<TransitionProperty> = entries.iter().map(|e| e.0).collect();
    if props.is_empty() {
        props.push(TransitionProperty::None);
    }
    let durations: Vec<f32> = entries.iter().map(|e| e.1).collect();
    let delays: Vec<f32> = entries.iter().map(|e| e.2).collect();
    let easings: Vec<Easing> = entries.iter().map(|e| e.3).collect();
    Ok(set_motion(move |m| {
        m.t_property = Some(props.clone());
        m.t_duration = Some(durations.clone());
        m.t_delay = Some(delays.clone());
        m.t_easing = Some(easings.clone());
    }))
}

// ---------------------------------------------------------------------------
// Animations

const DIRECTIONS: &[(&str, AnimationDirection)] = &[
    ("normal", AnimationDirection::Normal),
    ("reverse", AnimationDirection::Reverse),
    ("alternate", AnimationDirection::Alternate),
    ("alternate-reverse", AnimationDirection::AlternateReverse),
];

const FILLS: &[(&str, FillMode)] = &[
    ("none", FillMode::None),
    ("forwards", FillMode::Forwards),
    ("backwards", FillMode::Backwards),
    ("both", FillMode::Both),
];

const PLAY_STATES: &[(&str, bool)] = &[("running", true), ("paused", false)];

/// An animation name: `none` (and the empty result) means no animation.
fn animation_name(p: &mut Parser<'_>) -> PResult<String> {
    let t = p.next()?.clone();
    match &t {
        Token::Ident(id) if id.eq_ignore_ascii_case("none") => Ok(String::new()),
        Token::Ident(id) => Ok(id.to_string()),
        Token::QuotedString(s) => Ok(s.to_string()),
        _ => err(),
    }
}

fn iteration_count(p: &mut Parser<'_>, env: &Env) -> PResult<f32> {
    if try_ident(p, "infinite") {
        Ok(f32::INFINITY)
    } else {
        number_nonneg(p, env)
    }
}

fn p_animation_name(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, animation_name)?;
    Ok(set_motion(move |m| m.a_name = Some(list.clone())))
}

fn p_animation_duration(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, time_nonneg)?;
    Ok(set_motion(move |m| m.a_duration = Some(list.clone())))
}

fn p_animation_delay(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, time)?;
    Ok(set_motion(move |m| m.a_delay = Some(list.clone())))
}

fn p_animation_easing(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, easing)?;
    Ok(set_motion(move |m| m.a_easing = Some(list.clone())))
}

fn p_animation_iterations(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, |p| iteration_count(p, env))?;
    Ok(set_motion(move |m| m.a_iterations = Some(list.clone())))
}

fn p_animation_direction(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, |p| keyword(p, DIRECTIONS))?;
    Ok(set_motion(move |m| m.a_direction = Some(list.clone())))
}

fn p_animation_fill(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, |p| keyword(p, FILLS))?;
    Ok(set_motion(move |m| m.a_fill = Some(list.clone())))
}

fn p_animation_play_state(p: &mut Parser<'_>, _env: &Env) -> PResult<Parsed> {
    let list = comma_list(p, |p| keyword(p, PLAY_STATES))?;
    Ok(set_motion(move |m| m.a_running = Some(list.clone())))
}

/// One `animation` shorthand item with defaults filled in.
struct AnimationItem {
    name: String,
    duration: f32,
    delay: f32,
    easing: Easing,
    iterations: f32,
    direction: AnimationDirection,
    fill: FillMode,
    running: bool,
}

fn animation_item(p: &mut Parser<'_>, env: &Env) -> PResult<AnimationItem> {
    let mut name: Option<String> = None;
    let mut duration: Option<f32> = None;
    let mut delay: Option<f32> = None;
    let mut ease: Option<Easing> = None;
    let mut iterations: Option<f32> = None;
    let mut direction: Option<AnimationDirection> = None;
    let mut fill: Option<FillMode> = None;
    let mut running: Option<bool> = None;
    let mut seen = 0;
    // The fill-mode keywords without `none`, which is ambiguous with the name.
    let fills = &FILLS[1..];
    while !p.is_exhausted() {
        seen += 1;
        if let Ok(t) = p.try_parse(|p| time(p)) {
            if duration.is_none() {
                if t < 0.0 {
                    return err();
                }
                duration = Some(t);
            } else if delay.is_none() {
                delay = Some(t);
            } else {
                return err();
            }
            continue;
        }
        if ease.is_none()
            && let Ok(e) = p.try_parse(|p| easing(p))
        {
            ease = Some(e);
            continue;
        }
        if iterations.is_none()
            && let Ok(n) = p.try_parse(|p| iteration_count(p, env))
        {
            iterations = Some(n);
            continue;
        }
        if direction.is_none()
            && let Ok(d) = p.try_parse(|p| keyword(p, DIRECTIONS))
        {
            direction = Some(d);
            continue;
        }
        if fill.is_none()
            && let Ok(f) = p.try_parse(|p| keyword(p, fills))
        {
            fill = Some(f);
            continue;
        }
        if running.is_none()
            && let Ok(r) = p.try_parse(|p| keyword(p, PLAY_STATES))
        {
            running = Some(r);
            continue;
        }
        if try_ident(p, "none") {
            if name.is_none() {
                name = Some(String::new());
            } else if fill.is_none() {
                fill = Some(FillMode::None);
            } else {
                return err();
            }
            continue;
        }
        if name.is_none()
            && let Ok(n) = p.try_parse(|p| animation_name(p))
        {
            name = Some(n);
            continue;
        }
        return err();
    }
    if seen == 0 {
        return err();
    }
    Ok(AnimationItem {
        name: name.unwrap_or_default(),
        duration: duration.unwrap_or(0.0),
        delay: delay.unwrap_or(0.0),
        easing: ease.unwrap_or(Easing::EASE),
        iterations: iterations.unwrap_or(1.0),
        direction: direction.unwrap_or_default(),
        fill: fill.unwrap_or_default(),
        running: running.unwrap_or(true),
    })
}

fn p_animation(p: &mut Parser<'_>, env: &Env) -> PResult<Parsed> {
    let items = comma_list(p, |p| animation_item(p, env))?;
    let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
    let durations: Vec<f32> = items.iter().map(|i| i.duration).collect();
    let delays: Vec<f32> = items.iter().map(|i| i.delay).collect();
    let easings: Vec<Easing> = items.iter().map(|i| i.easing).collect();
    let iterations: Vec<f32> = items.iter().map(|i| i.iterations).collect();
    let directions: Vec<AnimationDirection> = items.iter().map(|i| i.direction).collect();
    let fills: Vec<FillMode> = items.iter().map(|i| i.fill).collect();
    let running: Vec<bool> = items.iter().map(|i| i.running).collect();
    Ok(set_motion(move |m| {
        m.a_name = Some(names.clone());
        m.a_duration = Some(durations.clone());
        m.a_delay = Some(delays.clone());
        m.a_easing = Some(easings.clone());
        m.a_iterations = Some(iterations.clone());
        m.a_direction = Some(directions.clone());
        m.a_fill = Some(fills.clone());
        m.a_running = Some(running.clone());
    }))
}
