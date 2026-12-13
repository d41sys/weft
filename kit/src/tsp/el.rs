//! Allowlisted safe HTML subset (`el`) and scoped CSS stylesheet parser and renderer.
//!
//! Enforces strict pre-allocation caps before constructing AST or stylesheet buffers, strips
//! disallowed tags and event attributes, guards `<a>` links with [`crate::safe_open_url`],
//! resolves `<img>` strictly through [`weft_tsp::BlobStore`] or an explicit host callback, and
//! bundles `<form>` field values into outbound [`weft_tsp::WireEvent::Submit`] payloads.

use std::collections::BTreeMap;
use std::rc::Rc;

use serde_json::{Map, Value};
use weft::{Act, Align, Color, Cx, El, ImageFit, Picture, Role, Theme, col, el, image, row, text};
use weft_tsp::WireEvent;

use crate::ansi_terminal::safe_open_url;
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::check::{Check, Checkbox, RadioButton};
use crate::link::Link;
use crate::text_input::TextInput;

use super::host::TspHostModel;

/// Maximum UTF-8 byte length accepted by [`parse_scoped_css`] (64 KiB).
pub const MAX_CSS_BYTES: usize = 64 * 1024;

/// Maximum number of CSS rules accepted in a single stylesheet.
pub const MAX_CSS_RULES: usize = 512;

/// Maximum number of CSS declarations accepted within a single rule or inline style.
pub const MAX_CSS_DECLS_PER_RULE: usize = 64;

/// Maximum UTF-8 byte length accepted by [`parse_el_tree`] (256 KiB).
pub const MAX_EL_BYTES: usize = 256 * 1024;

/// Maximum nesting depth permitted in an [`ElNode`] tree (root depth is `1`).
pub const MAX_EL_DEPTH: usize = 32;

/// Maximum direct children permitted on a single [`ElNode`].
pub const MAX_EL_CHILDREN: usize = 256;

/// Maximum total [`ElNode`] count permitted across one parsed `el` tree.
pub const MAX_EL_NODES: usize = 1_500;

/// Maximum attribute entries accepted on a single [`ElNode`].
pub const MAX_EL_ATTRS: usize = 32;

/// Allowlisted safe HTML element tags supported by the `el` adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ElTag {
    /// Generic block or flex container (`<div>`).
    Div,
    /// Paragraph text block (`<p>`).
    P,
    /// Inline text span (`<span>`).
    Span,
    /// Form control label (`<label>`).
    Label,
    /// Form container bundling descendant input values on submit (`<form>`).
    Form,
    /// Single-line text input (`<input>`).
    Input,
    /// Boolean checkbox control (`<checkbox>` or `<input type="checkbox">`).
    Checkbox,
    /// Radio option control (`<radio>` or `<input type="radio">`).
    Radio,
    /// Click or form-submit button (`<button>`).
    Button,
    /// Unordered bulleted list (`<ul>`).
    Ul,
    /// Ordered numbered list (`<ol>`).
    Ol,
    /// List item (`<li>`).
    Li,
    /// Guarded external/internal hyperlink (`<a>`).
    A,
    /// Blob- or callback-resolved image (`<img>`).
    Img,
    /// Structured data table (`<table>`).
    Table,
}

impl ElTag {
    /// All 15 allowlisted HTML tag variants in canonical order.
    pub const ALL: &'static [Self] = &[
        Self::Div,
        Self::P,
        Self::Span,
        Self::Label,
        Self::Form,
        Self::Input,
        Self::Checkbox,
        Self::Radio,
        Self::Button,
        Self::Ul,
        Self::Ol,
        Self::Li,
        Self::A,
        Self::Img,
        Self::Table,
    ];

    /// Canonical lowercase tag name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Div => "div",
            Self::P => "p",
            Self::Span => "span",
            Self::Label => "label",
            Self::Form => "form",
            Self::Input => "input",
            Self::Checkbox => "checkbox",
            Self::Radio => "radio",
            Self::Button => "button",
            Self::Ul => "ul",
            Self::Ol => "ol",
            Self::Li => "li",
            Self::A => "a",
            Self::Img => "img",
            Self::Table => "table",
        }
    }

    /// Parses an ASCII case-insensitive allowlisted tag name.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "div" => Some(Self::Div),
            "p" => Some(Self::P),
            "span" => Some(Self::Span),
            "label" => Some(Self::Label),
            "form" => Some(Self::Form),
            "input" => Some(Self::Input),
            "checkbox" => Some(Self::Checkbox),
            "radio" => Some(Self::Radio),
            "button" => Some(Self::Button),
            "ul" => Some(Self::Ul),
            "ol" => Some(Self::Ol),
            "li" => Some(Self::Li),
            "a" => Some(Self::A),
            "img" => Some(Self::Img),
            "table" => Some(Self::Table),
            _ => None,
        }
    }

    /// Whether this tag is an HTML void element (self-closing without a closing tag).
    #[must_use]
    pub const fn is_void(self) -> bool {
        matches!(self, Self::Input | Self::Img)
    }
}

/// Error returned by [`parse_scoped_css`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CssParseError {
    /// Input byte size exceeded [`MAX_CSS_BYTES`] before parsing.
    InputTooLarge {
        /// Actual UTF-8 byte length.
        bytes: usize,
        /// Configured byte limit.
        limit: usize,
    },
    /// Rule count exceeded [`MAX_CSS_RULES`].
    TooManyRules {
        /// Configured rule cap.
        limit: usize,
    },
    /// Declaration count inside a rule exceeded [`MAX_CSS_DECLS_PER_RULE`].
    TooManyDecls {
        /// Configured declaration cap.
        limit: usize,
    },
}

/// Error returned by [`parse_el_tree`] or [`parse_el_json`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElParseError {
    /// Input byte size exceeded [`MAX_EL_BYTES`] before parsing.
    InputTooLarge {
        /// Actual UTF-8 byte length.
        bytes: usize,
        /// Configured byte limit.
        limit: usize,
    },
    /// Input did not contain a valid allowlisted root element.
    EmptyOrInvalid,
    /// Element tag is not in [`ElTag::ALL`].
    DisallowedTag(String),
    /// Nesting depth exceeded [`MAX_EL_DEPTH`].
    MaxDepthExceeded {
        /// Configured depth limit.
        limit: usize,
    },
    /// Child count of one element exceeded [`MAX_EL_CHILDREN`].
    TooManyChildren {
        /// Configured child cap.
        limit: usize,
    },
    /// Total node count exceeded [`MAX_EL_NODES`].
    TooManyNodes {
        /// Configured total node cap.
        limit: usize,
    },
    /// Attribute count on one element exceeded [`MAX_EL_ATTRS`].
    TooManyAttrs {
        /// Configured attribute cap.
        limit: usize,
    },
}

/// Single simple selector supported by [`ScopedStyleSheet`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CssSelector {
    /// Matches all elements (`*`).
    Universal,
    /// Matches an element tag name (e.g. `div`, `button`).
    Tag(String),
    /// Matches a class token (e.g. `.card`).
    Class(String),
    /// Matches an element `id` (e.g. `#submit`).
    Id(String),
}

impl CssSelector {
    fn matches(&self, tag: &str, id: Option<&str>, classes: &[String]) -> bool {
        match self {
            Self::Universal => true,
            Self::Tag(t) => t.eq_ignore_ascii_case(tag),
            Self::Class(c) => classes.iter().any(|cls| cls == c),
            Self::Id(target) => id == Some(target.as_str()),
        }
    }

    fn specificity(&self) -> u8 {
        match self {
            Self::Universal => 0,
            Self::Tag(_) => 1,
            Self::Class(_) => 2,
            Self::Id(_) => 3,
        }
    }
}

/// One validated CSS property-value declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CssDecl {
    /// Normalized lowercase property name.
    pub property: String,
    /// Trimmed property value.
    pub value: String,
}

/// One CSS rule pairing a simple [`CssSelector`] with bounded declarations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CssRule {
    /// Selector matched against node tags, classes, and IDs.
    pub selector: CssSelector,
    /// Ordered declarations applied when the selector matches.
    pub decls: Vec<CssDecl>,
}

/// Parsed, sanitized, bounded scoped stylesheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScopedStyleSheet {
    /// Ordered rules parsed from stylesheet source.
    pub rules: Vec<CssRule>,
}

/// Supported CSS display layout modes mapped onto `weft` layout primitives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CssDisplay {
    /// Vertical block stack.
    Block,
    /// Horizontal flex row.
    FlexRow,
    /// Vertical flex column.
    FlexCol,
    /// Inline horizontal flow.
    Inline,
    /// Hidden element (renders an empty zero-size node).
    None,
}

/// Resolved visual properties produced by matching stylesheets and inline declarations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedCss {
    /// Layout display mode.
    pub display: Option<CssDisplay>,
    /// Flex grow factor (`flex: 1`).
    pub flex: Option<f32>,
    /// Gap between children in logical px.
    pub gap: Option<f32>,
    /// Uniform inner padding in logical px.
    pub padding: Option<f32>,
    /// Foreground text color.
    pub color: Option<Color>,
    /// Background fill color.
    pub background: Option<Color>,
    /// Border stroke width in logical px.
    pub border_width: Option<f32>,
    /// Border stroke color.
    pub border_color: Option<Color>,
    /// Corner radius in logical px.
    pub radius: Option<f32>,
    /// Font size in logical px.
    pub font_size: Option<f32>,
    /// Whether text should render bold (`font-weight: bold` / `>= 600`).
    pub font_weight_bold: Option<bool>,
}

/// Parsed allowlisted HTML element node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElNode {
    /// Allowlisted HTML tag.
    pub tag: ElTag,
    /// Optional `id` attribute.
    pub id: Option<String>,
    /// Space-separated class names from `class`.
    pub classes: Vec<String>,
    /// Sanitized attribute map (`on*` handlers stripped; unsafe `href` dropped).
    pub attrs: BTreeMap<String, String>,
    /// Optional inline `style` declaration string.
    pub style: Option<String>,
    /// Direct text content of this element.
    pub text: String,
    /// Ordered child elements (bounded by [`MAX_EL_CHILDREN`]).
    pub children: Vec<ElNode>,
}

impl ElNode {
    /// Creates an empty [`ElNode`] with `tag`.
    #[must_use]
    pub fn new(tag: ElTag) -> Self {
        Self {
            tag,
            id: None,
            classes: Vec::new(),
            attrs: BTreeMap::new(),
            style: None,
            text: String::new(),
            children: Vec::new(),
        }
    }
}

/// Parses a scoped CSS stylesheet with strict pre-allocation size, rule, and declaration caps.
///
/// Rejects `@`-rules, `url(...)`, and `expression(...)` declarations so untrusted stylesheets
/// cannot initiate network fetches or script execution.
pub fn parse_scoped_css(input: &str) -> Result<ScopedStyleSheet, CssParseError> {
    if input.len() > MAX_CSS_BYTES {
        return Err(CssParseError::InputTooLarge {
            bytes: input.len(),
            limit: MAX_CSS_BYTES,
        });
    }

    let cleaned = strip_css_comments(input);
    let mut rules = Vec::new();
    let bytes = cleaned.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        // Skip at-rules (`@import`, `@media`, `@font-face`, etc.) safely.
        if bytes[i] == b'@' {
            let mut depth = 0usize;
            while i < bytes.len() {
                match bytes[i] {
                    b'{' => depth += 1,
                    b'}' => {
                        if depth <= 1 {
                            i += 1;
                            break;
                        }
                        depth -= 1;
                    }
                    b';' if depth == 0 => {
                        i += 1;
                        break;
                    }
                    _ => {}
                }
                i += 1;
            }
            continue;
        }

        let sel_start = i;
        while i < bytes.len() && bytes[i] != b'{' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let sel_raw = cleaned[sel_start..i].trim();
        i += 1; // skip '{'

        let body_start = i;
        let mut depth = 1usize;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            if depth > 0 {
                i += 1;
            }
        }
        let body_raw = &cleaned[body_start..i];
        if i < bytes.len() && bytes[i] == b'}' {
            i += 1;
        }

        let decls = parse_inline_style(body_raw)?;
        if decls.is_empty() {
            continue;
        }

        for part in sel_raw.split(',') {
            let Some(selector) = parse_selector(part) else {
                continue;
            };
            if rules.len() >= MAX_CSS_RULES {
                return Err(CssParseError::TooManyRules {
                    limit: MAX_CSS_RULES,
                });
            }
            rules.push(CssRule {
                selector,
                decls: decls.clone(),
            });
        }
    }

    Ok(ScopedStyleSheet { rules })
}

/// Parses a semicolon-separated CSS declaration list (rule body or inline `style` attribute).
pub fn parse_inline_style(input: &str) -> Result<Vec<CssDecl>, CssParseError> {
    if input.len() > MAX_CSS_BYTES {
        return Err(CssParseError::InputTooLarge {
            bytes: input.len(),
            limit: MAX_CSS_BYTES,
        });
    }
    let mut decls = Vec::new();
    for raw_decl in input.split(';') {
        let trimmed = raw_decl.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((prop, val)) = trimmed.split_once(':') else {
            continue;
        };
        let prop_clean = prop.trim().to_ascii_lowercase();
        let val_clean = val.trim();
        if prop_clean.is_empty() || val_clean.is_empty() {
            continue;
        }
        let val_lower = val_clean.to_ascii_lowercase();
        if val_lower.contains("url(")
            || val_lower.contains("expression(")
            || val_lower.contains("javascript:")
            || val_clean.chars().any(char::is_control)
        {
            continue;
        }
        if !is_allowed_css_property(&prop_clean) {
            continue;
        }
        if decls.len() >= MAX_CSS_DECLS_PER_RULE {
            return Err(CssParseError::TooManyDecls {
                limit: MAX_CSS_DECLS_PER_RULE,
            });
        }
        decls.push(CssDecl {
            property: prop_clean,
            value: val_clean.to_string(),
        });
    }
    Ok(decls)
}

fn is_allowed_css_property(prop: &str) -> bool {
    matches!(
        prop,
        "display"
            | "flex"
            | "flex-direction"
            | "gap"
            | "padding"
            | "color"
            | "background"
            | "background-color"
            | "border"
            | "border-color"
            | "border-width"
            | "radius"
            | "border-radius"
            | "font-size"
            | "font-weight"
    )
}

fn strip_css_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(MAX_CSS_BYTES));
    let mut rest = input;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("*/") {
            rest = &after[end + 2..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn parse_selector(raw: &str) -> Option<CssSelector> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 128 {
        return None;
    }
    if s == "*" {
        return Some(CssSelector::Universal);
    }
    if let Some(cls) = s.strip_prefix('.') {
        if is_css_ident(cls) {
            return Some(CssSelector::Class(cls.to_string()));
        }
        return None;
    }
    if let Some(id) = s.strip_prefix('#') {
        if is_css_ident(id) {
            return Some(CssSelector::Id(id.to_string()));
        }
        return None;
    }
    if is_css_ident(s) {
        return Some(CssSelector::Tag(s.to_ascii_lowercase()));
    }
    None
}

fn is_css_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Resolves matching CSS declarations from `sheets` and optional `inline_style` into a
/// [`ResolvedCss`] style record using theme tokens from `theme`.
#[must_use]
pub fn resolve_el_css(
    tag: &str,
    id: Option<&str>,
    classes: &[String],
    inline_style: Option<&str>,
    sheets: &[&ScopedStyleSheet],
    theme: &Theme,
) -> ResolvedCss {
    let mut matched: Vec<(u8, usize, &CssDecl)> = Vec::new();
    let mut order = 0usize;
    for sheet in sheets {
        for rule in &sheet.rules {
            if rule.selector.matches(tag, id, classes) {
                let spec = rule.selector.specificity();
                for decl in &rule.decls {
                    matched.push((spec, order, decl));
                    order += 1;
                }
            }
        }
    }
    matched.sort_by_key(|(spec, ord, _)| (*spec, *ord));

    let mut out = ResolvedCss::default();
    for (_, _, decl) in matched {
        apply_css_decl(&mut out, &decl.property, &decl.value, theme);
    }
    if let Some(inline) = inline_style
        && let Ok(inline_decls) = parse_inline_style(inline)
    {
        for decl in &inline_decls {
            apply_css_decl(&mut out, &decl.property, &decl.value, theme);
        }
    }
    out
}

fn apply_css_decl(out: &mut ResolvedCss, prop: &str, val: &str, theme: &Theme) {
    let lower = val.trim().to_ascii_lowercase();
    match prop {
        "display" => {
            out.display = match lower.as_str() {
                "flex" | "inline-flex" | "row" => Some(CssDisplay::FlexRow),
                "col" | "column" | "flex-col" => Some(CssDisplay::FlexCol),
                "block" => Some(CssDisplay::Block),
                "inline" => Some(CssDisplay::Inline),
                "none" => Some(CssDisplay::None),
                _ => out.display,
            };
        }
        "flex-direction" => match lower.as_str() {
            "column" | "col" => out.display = Some(CssDisplay::FlexCol),
            "row" => out.display = Some(CssDisplay::FlexRow),
            _ => {}
        },
        "flex" => {
            if let Some(first) = lower.split_whitespace().next()
                && let Ok(v) = first.parse::<f32>()
                && v.is_finite()
            {
                out.flex = Some(v.clamp(0.0, 16.0));
            }
        }
        "gap" => {
            if let Some(px) = parse_px(val) {
                out.gap = Some(px.clamp(0.0, 128.0));
            }
        }
        "padding" => {
            if let Some(px) = parse_px(val) {
                out.padding = Some(px.clamp(0.0, 128.0));
            }
        }
        "color" => {
            if let Some(c) = parse_css_color(val, theme) {
                out.color = Some(c);
            }
        }
        "background" | "background-color" => {
            if let Some(c) = parse_css_color(val, theme) {
                out.background = Some(c);
            }
        }
        "border" => {
            for tok in val.split_whitespace() {
                if let Some(px) = parse_px(tok) {
                    out.border_width = Some(px.clamp(0.0, 16.0));
                } else if let Some(c) = parse_css_color(tok, theme) {
                    out.border_color = Some(c);
                }
            }
        }
        "border-width" => {
            if let Some(px) = parse_px(val) {
                out.border_width = Some(px.clamp(0.0, 16.0));
            }
        }
        "border-color" => {
            if let Some(c) = parse_css_color(val, theme) {
                out.border_color = Some(c);
            }
        }
        "radius" | "border-radius" => {
            if let Some(px) = parse_px(val) {
                out.radius = Some(px.clamp(0.0, 64.0));
            }
        }
        "font-size" => {
            if let Some(px) = parse_px(val) {
                out.font_size = Some(px.clamp(9.0, 48.0));
            }
        }
        "font-weight" => {
            out.font_weight_bold = match lower.as_str() {
                "bold" | "bolder" | "semibold" | "600" | "700" | "800" | "900" => Some(true),
                "normal" | "regular" | "400" | "300" => Some(false),
                _ => out.font_weight_bold,
            };
        }
        _ => {}
    }
}

fn parse_px(raw: &str) -> Option<f32> {
    let s = raw.trim().to_ascii_lowercase();
    let num = s
        .strip_suffix("px")
        .or_else(|| s.strip_suffix("rem"))
        .unwrap_or(&s);
    let parsed = num.trim().parse::<f32>().ok()?;
    if !parsed.is_finite() {
        return None;
    }
    if s.ends_with("rem") {
        Some(parsed * 16.0)
    } else {
        Some(parsed)
    }
}

/// Parses a CSS color literal (`#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, `rgba(...)`, or
/// safe theme tokens `var(--accent|danger|success|warning|muted|surface|raised|sunken|border)`).
#[must_use]
pub fn parse_css_color(raw: &str, theme: &Theme) -> Option<Color> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(hex) = s.strip_prefix('#') {
        return parse_hex_color(hex);
    }
    if let Some(inner) = s
        .strip_prefix("rgb(")
        .or_else(|| s.strip_prefix("rgba("))
        .and_then(|r| r.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 || parts.len() == 4 {
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            let a = if parts.len() == 4 {
                parts[3].parse::<f32>().ok()?.clamp(0.0, 1.0)
            } else {
                1.0
            };
            return Some(Color::new(
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                a,
            ));
        }
    }
    let c = &theme.colors;
    match s.as_str() {
        "var(--accent)" => Some(c.accent),
        "var(--danger)" => Some(c.danger),
        "var(--success)" => Some(c.success),
        "var(--warning)" => Some(c.warning),
        "var(--muted)" => Some(c.text_muted),
        "var(--body)" => Some(c.text_body),
        "var(--strong)" => Some(c.text_strong),
        "var(--surface)" | "var(--raised)" => Some(c.raised),
        "var(--sunken)" => Some(c.sunken),
        "var(--page)" => Some(c.page),
        "var(--border)" => Some(c.line),
        "transparent" => Some(Color::TRANSPARENT),
        _ => None,
    }
}

fn parse_hex_color(hex: &str) -> Option<Color> {
    if !hex.is_ascii() {
        return None;
    }
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some(Color::rgba8(r, g, b, 255))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Color::rgba8(r, g, b, 255))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Color::rgba8(r, g, b, a))
        }
        _ => None,
    }
}

/// Parses an allowlisted HTML subset tree from either HTML markup or a structured JSON object.
///
/// Enforces [`MAX_EL_BYTES`], [`MAX_EL_DEPTH`], [`MAX_EL_CHILDREN`], [`MAX_EL_NODES`], and
/// [`MAX_EL_ATTRS`] before allocating nested buffers. Strips disallowed tags (`<script>`,
/// `<style>`, `<iframe>`, etc.) and `on*` event attributes, and sanitizes `href` URLs through
/// [`safe_open_url`].
pub fn parse_el_tree(input: &str) -> Result<ElNode, ElParseError> {
    if input.len() > MAX_EL_BYTES {
        return Err(ElParseError::InputTooLarge {
            bytes: input.len(),
            limit: MAX_EL_BYTES,
        });
    }
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ElParseError::EmptyOrInvalid);
    }
    if trimmed.starts_with('{') {
        let val: Value = serde_json::from_str(trimmed).map_err(|_| ElParseError::EmptyOrInvalid)?;
        return parse_el_json(&val);
    }
    parse_el_html(trimmed)
}

/// Parses an allowlisted [`ElNode`] tree from a [`serde_json::Value`] object.
pub fn parse_el_json(value: &Value) -> Result<ElNode, ElParseError> {
    let mut total_nodes = 0usize;
    parse_el_json_inner(value, 1, &mut total_nodes)
}

fn parse_el_json_inner(
    value: &Value,
    depth: usize,
    total_nodes: &mut usize,
) -> Result<ElNode, ElParseError> {
    if depth > MAX_EL_DEPTH {
        return Err(ElParseError::MaxDepthExceeded {
            limit: MAX_EL_DEPTH,
        });
    }
    if *total_nodes >= MAX_EL_NODES {
        return Err(ElParseError::TooManyNodes {
            limit: MAX_EL_NODES,
        });
    }
    let obj = value.as_object().ok_or(ElParseError::EmptyOrInvalid)?;
    let raw_tag = obj
        .get("tag")
        .and_then(Value::as_str)
        .ok_or(ElParseError::EmptyOrInvalid)?;
    let mut tag =
        ElTag::parse(raw_tag).ok_or_else(|| ElParseError::DisallowedTag(raw_tag.to_string()))?;

    *total_nodes += 1;
    let mut node = ElNode::new(tag);

    if let Some(id) = obj.get("id").and_then(Value::as_str)
        && !id.is_empty()
    {
        node.id = Some(id.to_string());
    }
    if let Some(cls) = obj.get("class").and_then(Value::as_str) {
        node.classes = cls.split_whitespace().map(str::to_string).collect();
    }
    if let Some(style) = obj.get("style").and_then(Value::as_str) {
        node.style = Some(style.to_string());
    }
    if let Some(t) = obj.get("text").and_then(Value::as_str) {
        node.text = t.to_string();
    }
    if let Some(attrs) = obj.get("attrs").and_then(Value::as_object) {
        if attrs.len() > MAX_EL_ATTRS {
            return Err(ElParseError::TooManyAttrs {
                limit: MAX_EL_ATTRS,
            });
        }
        for (k, v) in attrs {
            let val_str = match v {
                Value::String(s) => s.clone(),
                Value::Bool(b) => {
                    if *b {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    }
                }
                Value::Number(n) => n.to_string(),
                _ => continue,
            };
            insert_sanitized_attr(&mut node, k, &val_str);
        }
    }
    // Map `<input type="checkbox|radio">` to the typed tag.
    if tag == ElTag::Input
        && let Some(kind) = node.attrs.get("type")
    {
        if kind.eq_ignore_ascii_case("checkbox") {
            tag = ElTag::Checkbox;
            node.tag = tag;
        } else if kind.eq_ignore_ascii_case("radio") {
            tag = ElTag::Radio;
            node.tag = tag;
        }
    }

    if let Some(children) = obj.get("children").and_then(Value::as_array) {
        if children.len() > MAX_EL_CHILDREN {
            return Err(ElParseError::TooManyChildren {
                limit: MAX_EL_CHILDREN,
            });
        }
        for child_val in children {
            if let Some(s) = child_val.as_str() {
                if !node.text.is_empty() {
                    node.text.push(' ');
                }
                node.text.push_str(s);
            } else {
                let child = parse_el_json_inner(child_val, depth + 1, total_nodes)?;
                node.children.push(child);
            }
        }
    }

    Ok(node)
}

fn insert_sanitized_attr(node: &mut ElNode, raw_key: &str, raw_val: &str) {
    let key = raw_key.trim().to_ascii_lowercase();
    if key.is_empty() || key.starts_with("on") || key.starts_with("srcdoc") {
        return;
    }
    match key.as_str() {
        "id" => {
            if !raw_val.trim().is_empty() {
                node.id = Some(raw_val.trim().to_string());
            }
        }
        "class" => {
            node.classes = raw_val.split_whitespace().map(str::to_string).collect();
        }
        "style" => {
            node.style = Some(raw_val.to_string());
        }
        "href" => {
            if let Some(safe) = safe_open_url(raw_val) {
                node.attrs.insert(key, safe);
            }
        }
        _ => {
            node.attrs.insert(key, raw_val.to_string());
        }
    }
}

fn is_drop_subtree_tag(tag_lower: &str) -> bool {
    matches!(
        tag_lower,
        "script" | "style" | "iframe" | "object" | "embed" | "template" | "svg"
    )
}

fn parse_el_html(input: &str) -> Result<ElNode, ElParseError> {
    let mut stack: Vec<ElNode> = Vec::new();
    let mut root: Option<ElNode> = None;
    let mut total_nodes = 0usize;
    let mut skip_tag: Option<String> = None;
    let mut skip_depth = 0usize;

    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            // HTML comment `<!-- ... -->`.
            if input[i..].starts_with("<!--") {
                if let Some(end) = input[i + 4..].find("-->") {
                    i = i + 4 + end + 3;
                    continue;
                } else {
                    break;
                }
            }
            let Some(rel_end) = input[i + 1..].find('>') else {
                break;
            };
            let tag_inner = input[i + 1..i + 1 + rel_end].trim();
            i = i + 1 + rel_end + 1;

            if tag_inner.is_empty() || tag_inner.starts_with('!') || tag_inner.starts_with('?') {
                continue;
            }

            if let Some(close_name_raw) = tag_inner.strip_prefix('/') {
                let close_name = close_name_raw
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if let Some(ref skipping) = skip_tag {
                    if *skipping == close_name {
                        skip_depth = skip_depth.saturating_sub(1);
                        if skip_depth == 0 {
                            skip_tag = None;
                        }
                    }
                    continue;
                }
                let Some(close_tag) = ElTag::parse(&close_name) else {
                    continue;
                };
                if let Some(pos) = stack.iter().rposition(|n| n.tag == close_tag) {
                    while stack.len() > pos {
                        let finished = stack.pop().expect("pos in bounds");
                        attach_finished(&mut stack, &mut root, finished)?;
                    }
                }
                continue;
            }

            let self_closing = tag_inner.ends_with('/');
            let body = tag_inner.strip_suffix('/').unwrap_or(tag_inner).trim();
            let (raw_name, attr_str) = split_tag_name_and_attrs(body);
            let name_lower = raw_name.to_ascii_lowercase();

            if let Some(ref skipping) = skip_tag {
                if *skipping == name_lower && !self_closing {
                    skip_depth += 1;
                }
                continue;
            }

            if is_drop_subtree_tag(&name_lower) {
                if !self_closing {
                    skip_tag = Some(name_lower);
                    skip_depth = 1;
                }
                continue;
            }

            let Some(mut tag) = ElTag::parse(&name_lower) else {
                // Unknown non-dangerous tag: ignore tag wrapper cleanly.
                continue;
            };

            let next_depth = stack.len() + 1;
            if next_depth > MAX_EL_DEPTH {
                return Err(ElParseError::MaxDepthExceeded {
                    limit: MAX_EL_DEPTH,
                });
            }
            if total_nodes >= MAX_EL_NODES {
                return Err(ElParseError::TooManyNodes {
                    limit: MAX_EL_NODES,
                });
            }
            total_nodes += 1;

            let void_el = tag.is_void();
            let mut node = ElNode::new(tag);
            parse_html_attrs(attr_str, &mut node)?;

            if tag == ElTag::Input
                && let Some(kind) = node.attrs.get("type")
            {
                if kind.eq_ignore_ascii_case("checkbox") {
                    tag = ElTag::Checkbox;
                    node.tag = tag;
                } else if kind.eq_ignore_ascii_case("radio") {
                    tag = ElTag::Radio;
                    node.tag = tag;
                }
            }

            if self_closing || void_el {
                attach_finished(&mut stack, &mut root, node)?;
            } else {
                stack.push(node);
            }
        } else {
            let text_start = i;
            while i < bytes.len() && bytes[i] != b'<' {
                i += 1;
            }
            if skip_tag.is_some() {
                continue;
            }
            let decoded = decode_html_entities(&input[text_start..i]);
            let trimmed = decoded.trim();
            if !trimmed.is_empty()
                && let Some(top) = stack.last_mut()
            {
                if !top.text.is_empty() {
                    top.text.push(' ');
                }
                top.text.push_str(trimmed);
            }
        }
    }

    while let Some(finished) = stack.pop() {
        attach_finished(&mut stack, &mut root, finished)?;
    }

    root.ok_or(ElParseError::EmptyOrInvalid)
}

fn attach_finished(
    stack: &mut [ElNode],
    root: &mut Option<ElNode>,
    finished: ElNode,
) -> Result<(), ElParseError> {
    if let Some(parent) = stack.last_mut() {
        if parent.children.len() >= MAX_EL_CHILDREN {
            return Err(ElParseError::TooManyChildren {
                limit: MAX_EL_CHILDREN,
            });
        }
        parent.children.push(finished);
    } else if root.is_none() {
        *root = Some(finished);
    } else if let Some(existing) = root.as_mut() {
        if existing.children.len() >= MAX_EL_CHILDREN {
            return Err(ElParseError::TooManyChildren {
                limit: MAX_EL_CHILDREN,
            });
        }
        existing.children.push(finished);
    }
    Ok(())
}

fn split_tag_name_and_attrs(body: &str) -> (&str, &str) {
    for (idx, ch) in body.char_indices() {
        if ch.is_ascii_whitespace() {
            return (&body[..idx], body[idx..].trim());
        }
    }
    (body, "")
}

fn parse_html_attrs(attr_str: &str, node: &mut ElNode) -> Result<(), ElParseError> {
    let bytes = attr_str.as_bytes();
    let mut i = 0usize;
    let mut count = 0usize;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let k_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key = &attr_str[k_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                let raw = &attr_str[v_start..i];
                if i < bytes.len() && bytes[i] == quote {
                    i += 1;
                }
                decode_html_entities(raw)
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                decode_html_entities(&attr_str[v_start..i])
            }
        } else {
            "true".to_string()
        };

        if !key.is_empty() {
            count += 1;
            if count > MAX_EL_ATTRS {
                return Err(ElParseError::TooManyAttrs {
                    limit: MAX_EL_ATTRS,
                });
            }
            insert_sanitized_attr(node, key, &val);
        }
    }
    Ok(())
}

fn decode_html_entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// Host callback signature for opening a validated URL (`http`, `https`, or `mailto`).
pub(crate) type OpenUrlFn<S> = Rc<dyn Fn(&mut S, &mut Act, String)>;

/// Host callback signature notified when an outbound [`WireEvent`] is emitted.
pub(crate) type OutboundFn<S> = Rc<dyn Fn(&mut S, &mut Act, String, WireEvent)>;

/// Host callback signature resolving an image key to a [`Picture`] without ambient FS/net I/O.
pub(crate) type ImageResolveFn = Rc<dyn Fn(&str) -> Option<Picture>>;

/// Rendering context shared across recursive [`render_el_tree`] calls.
pub(crate) struct ElRenderCtx<'a, S> {
    pub host: &'a TspHostModel,
    pub get_mut: Rc<dyn Fn(&mut S) -> &mut TspHostModel>,
    pub surface_id: String,
    pub host_node_id: String,
    pub key_prefix: String,
    pub sheets: Vec<&'a ScopedStyleSheet>,
    pub on_open_url: Option<OpenUrlFn<S>>,
    pub on_outbound: Option<OutboundFn<S>>,
    pub on_image: Option<ImageResolveFn>,
    pub image_missing_label: String,
    pub submit_label: String,
    pub table_label: String,
    pub budget: usize,
}

/// Renders an allowlisted [`ElNode`] tree into a `weft` element tree with scoped CSS styling,
/// guarded links, blob-only image resolution, and `<form>` value bundling.
pub(crate) fn render_el_tree<S: 'static>(
    node: &ElNode,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    render_el_node(node, None, "0", 1, ctx, cx)
}

fn render_el_node<S: 'static>(
    node: &ElNode,
    active_form_id: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    if depth > MAX_EL_DEPTH || ctx.budget == 0 {
        return el().w(0.0).h(0.0);
    }
    ctx.budget -= 1;

    let t = cx.theme();
    let css = resolve_el_css(
        node.tag.as_str(),
        node.id.as_deref(),
        &node.classes,
        node.style.as_deref(),
        &ctx.sheets,
        t,
    );
    if css.display == Some(CssDisplay::None) {
        return el().w(0.0).h(0.0);
    }

    let node_key = format!("{}:el:{path}", ctx.key_prefix);
    let wire_id = node
        .id
        .clone()
        .unwrap_or_else(|| format!("{}:el:{path}", ctx.host_node_id));

    let current_form = if node.tag == ElTag::Form {
        Some(wire_id.as_str())
    } else {
        active_form_id
    };

    let built = match node.tag {
        ElTag::Div => render_el_tag_div(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::P => render_el_tag_p(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Span => render_el_tag_span(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Label => render_el_tag_label(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Form => render_el_tag_form(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Input => render_el_tag_input(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Checkbox => render_el_tag_checkbox(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Radio => render_el_tag_radio(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Button => render_el_tag_button(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Ul | ElTag::Ol => render_el_tag_ul_ol(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Li => render_el_tag_li(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::A => render_el_tag_a(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Img => render_el_tag_img(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
        ElTag::Table => render_el_tag_table(
            node,
            &css,
            node_key,
            &wire_id,
            current_form,
            path,
            depth,
            ctx,
            cx,
        ),
    };

    if let Some(flex) = css.flex {
        built.grow(flex)
    } else {
        built
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_div<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let mut kids = render_children(node, current_form, path, depth, ctx, cx);
    if !node.text.is_empty() {
        kids.insert(0, styled_text(&node.text, css, t));
    }
    let box_el = match css.display {
        Some(CssDisplay::FlexRow) | Some(CssDisplay::Inline) => {
            row().gap(css.gap.unwrap_or(t.spacing.s2)).children(kids)
        }
        _ => col().gap(css.gap.unwrap_or(t.spacing.s2)).children(kids),
    };
    apply_box_css(box_el.key(node_key), css, t)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_p<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let mut kids = render_children(node, current_form, path, depth, ctx, cx);
    if !node.text.is_empty() {
        kids.insert(0, styled_text(&node.text, css, t).wrap(true));
    }
    apply_box_css(
        col()
            .key(node_key)
            .gap(css.gap.unwrap_or(t.spacing.s1))
            .children(kids),
        css,
        t,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_span<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let mut kids = render_children(node, current_form, path, depth, ctx, cx);
    if !node.text.is_empty() {
        kids.insert(0, styled_text(&node.text, css, t));
    }
    apply_box_css(
        row()
            .key(node_key)
            .gap(css.gap.unwrap_or(t.spacing.s1))
            .align(Align::Center)
            .children(kids),
        css,
        t,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_label<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let mut txt = text(&node.text)
        .font_size(css.font_size.unwrap_or(t.text.sm.size))
        .color(css.color.unwrap_or(t.colors.text_strong));
    if css.font_weight_bold.unwrap_or(true) {
        txt = txt.weight(t.text.weight.semibold);
    }
    if node.children.is_empty() {
        apply_box_css(el().key(node_key).child(txt), css, t)
    } else {
        let mut kids = vec![txt];
        kids.extend(render_children(node, current_form, path, depth, ctx, cx));
        apply_box_css(
            col()
                .key(node_key)
                .gap(css.gap.unwrap_or(t.spacing.s1))
                .children(kids),
            css,
            t,
        )
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_form<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    wire_id: &str,
    _current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(node, Some(wire_id), path, depth, ctx, cx);
    let form_el = col()
        .key(node_key)
        .role(Role::Form)
        .gap(css.gap.unwrap_or(t.spacing.s3))
        .children(kids);
    apply_box_css(form_el, css, t)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_input<S: 'static>(
    node: &ElNode,
    _css: &ResolvedCss,
    node_key: String,
    wire_id: &str,
    current_form: Option<&str>,
    _path: &str,
    _depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let field_name = node
        .attrs
        .get("name")
        .cloned()
        .unwrap_or_else(|| wire_id.to_string());
    let initial = node.attrs.get("value").cloned().unwrap_or_default();
    let current = ctx
        .host
        .get_state(&ctx.surface_id, wire_id)
        .and_then(|st| st.text_value.clone())
        .unwrap_or(initial);
    let placeholder = node.attrs.get("placeholder").cloned().unwrap_or_default();
    let aria_label = node
        .attrs
        .get("aria-label")
        .cloned()
        .unwrap_or_else(|| field_name.clone());
    let disabled = node.attrs.contains_key("disabled");

    let get_mut = Rc::clone(&ctx.get_mut);
    let surface_id = ctx.surface_id.clone();
    let wid = wire_id.to_string();
    let form_owner = current_form.map(str::to_string);
    let fname = field_name.clone();
    let on_out = ctx.on_outbound.clone();

    let get_mut_sub = Rc::clone(&ctx.get_mut);
    let surface_id_sub = ctx.surface_id.clone();
    let wid_sub = wire_id.to_string();
    let form_owner_sub = current_form.map(str::to_string);
    let on_out_sub = ctx.on_outbound.clone();

    TextInput::new(node_key, aria_label, current)
        .placeholder(placeholder)
        .disabled(disabled)
        .on_change(move |s, act, val| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &wid, |st| {
                st.text_value = Some(val.clone());
            });
            if let Some(ref fid) = form_owner {
                host.set_state(&surface_id, fid, |st| {
                    st.form_values
                        .insert(fname.clone(), Value::String(val.clone()));
                });
            }
            let ev = WireEvent::Change {
                id: wid.clone(),
                value: Value::String(val),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .on_submit(move |s, act| {
            let host = (get_mut_sub)(s);
            let (target_id, payload) = if let Some(ref fid) = form_owner_sub {
                (
                    fid.clone(),
                    Some(host.collect_el_form_values(&surface_id_sub, fid)),
                )
            } else {
                let v = host
                    .get_state(&surface_id_sub, &wid_sub)
                    .and_then(|st| st.text_value.clone())
                    .map(Value::String);
                (wid_sub.clone(), v)
            };
            let ev = WireEvent::Submit {
                id: target_id,
                value: payload,
            };
            host.emit_event(&surface_id_sub, ev.clone());
            if let Some(ref cb) = on_out_sub {
                cb(s, act, surface_id_sub.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_checkbox<S: 'static>(
    node: &ElNode,
    _css: &ResolvedCss,
    node_key: String,
    wire_id: &str,
    current_form: Option<&str>,
    _path: &str,
    _depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let field_name = node
        .attrs
        .get("name")
        .cloned()
        .unwrap_or_else(|| wire_id.to_string());
    let initial = node.attrs.contains_key("checked")
        && node.attrs.get("checked").map(String::as_str) != Some("false");
    let checked = ctx
        .host
        .get_state(&ctx.surface_id, wire_id)
        .and_then(|st| st.bool_value)
        .unwrap_or(initial);
    let label = if !node.text.is_empty() {
        node.text.clone()
    } else {
        node.attrs
            .get("aria-label")
            .cloned()
            .unwrap_or_else(|| field_name.clone())
    };
    let disabled = node.attrs.contains_key("disabled");

    let get_mut = Rc::clone(&ctx.get_mut);
    let surface_id = ctx.surface_id.clone();
    let wid = wire_id.to_string();
    let form_owner = current_form.map(str::to_string);
    let fname = field_name;
    let on_out = ctx.on_outbound.clone();

    Checkbox::new(node_key, label)
        .state(if checked { Check::On } else { Check::Off })
        .disabled(disabled)
        .on_change(move |s, act, next| {
            let on = next.is_on();
            let host = (get_mut)(s);
            host.set_state(&surface_id, &wid, |st| {
                st.bool_value = Some(on);
            });
            if let Some(ref fid) = form_owner {
                host.set_state(&surface_id, fid, |st| {
                    st.form_values.insert(fname.clone(), Value::Bool(on));
                });
            }
            let ev = WireEvent::Change {
                id: wid.clone(),
                value: Value::Bool(on),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_radio<S: 'static>(
    node: &ElNode,
    _css: &ResolvedCss,
    node_key: String,
    wire_id: &str,
    current_form: Option<&str>,
    _path: &str,
    _depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let group_name = node
        .attrs
        .get("name")
        .cloned()
        .unwrap_or_else(|| wire_id.to_string());
    let radio_val = node
        .attrs
        .get("value")
        .cloned()
        .unwrap_or_else(|| wire_id.to_string());
    let initial = node.attrs.contains_key("checked")
        && node.attrs.get("checked").map(String::as_str) != Some("false");
    let state_key = format!("radio:{group_name}");
    let checked = ctx
        .host
        .get_state(&ctx.surface_id, &state_key)
        .and_then(|st| st.selected.as_deref())
        .map_or(initial, |sel| sel == radio_val);
    let label = if !node.text.is_empty() {
        node.text.clone()
    } else {
        radio_val.clone()
    };
    let disabled = node.attrs.contains_key("disabled");

    let get_mut = Rc::clone(&ctx.get_mut);
    let surface_id = ctx.surface_id.clone();
    let wid = wire_id.to_string();
    let form_owner = current_form.map(str::to_string);
    let gname = group_name;
    let rval = radio_val;
    let on_out = ctx.on_outbound.clone();

    RadioButton::new(node_key, label)
        .checked(checked)
        .disabled(disabled)
        .on_change(move |s, act, _| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &state_key, |st| {
                st.selected = Some(rval.clone());
            });
            if let Some(ref fid) = form_owner {
                host.set_state(&surface_id, fid, |st| {
                    st.form_values
                        .insert(gname.clone(), Value::String(rval.clone()));
                });
            }
            let ev = WireEvent::Change {
                id: wid.clone(),
                value: Value::String(rval.clone()),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_button<S: 'static>(
    node: &ElNode,
    _css: &ResolvedCss,
    node_key: String,
    wire_id: &str,
    current_form: Option<&str>,
    _path: &str,
    _depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let label = if !node.text.is_empty() {
        node.text.clone()
    } else {
        node.attrs
            .get("aria-label")
            .cloned()
            .unwrap_or_else(|| ctx.submit_label.clone())
    };
    let is_submit = node
        .attrs
        .get("type")
        .is_some_and(|v| v.eq_ignore_ascii_case("submit"))
        || (current_form.is_some() && !node.attrs.contains_key("type"));
    let variant = match node.attrs.get("variant").map(String::as_str) {
        Some("secondary") => ButtonVariant::Secondary,
        Some("ghost") => ButtonVariant::Ghost,
        _ => {
            if is_submit {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            }
        }
    };
    let disabled = node.attrs.contains_key("disabled");

    let get_mut = Rc::clone(&ctx.get_mut);
    let surface_id = ctx.surface_id.clone();
    let wid = wire_id.to_string();
    let form_owner = current_form.map(str::to_string);
    let on_out = ctx.on_outbound.clone();

    Button::new(node_key, label)
        .variant(variant)
        .size(ButtonSize::Small)
        .disabled(disabled)
        .on_press(move |s, act| {
            let host = (get_mut)(s);
            let ev = if is_submit && let Some(ref fid) = form_owner {
                let bundled = host.collect_el_form_values(&surface_id, fid);
                WireEvent::Submit {
                    id: fid.clone(),
                    value: Some(bundled),
                }
            } else {
                WireEvent::Click { id: wid.clone() }
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_ul_ol<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let ordered = node.tag == ElTag::Ol;
    let mut rows = Vec::with_capacity(node.children.len());
    for (idx, child) in node.children.iter().enumerate() {
        let child_path = format!("{path}.{idx}");
        let marker = if ordered {
            format!("{}.", idx + 1)
        } else {
            "•".to_string()
        };
        let item_el = render_el_node(child, current_form, &child_path, depth + 1, ctx, cx);
        rows.push(
            row()
                .gap(t.spacing.s2)
                .align(Align::Start)
                .child(
                    text(marker)
                        .font_size(t.text.sm.size)
                        .color(t.colors.text_muted),
                )
                .child(el().grow(1.0).child(item_el)),
        );
    }
    apply_box_css(
        col()
            .key(node_key)
            .role(Role::List)
            .gap(css.gap.unwrap_or(t.spacing.s1))
            .children(rows),
        css,
        t,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_li<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let mut kids = render_children(node, current_form, path, depth, ctx, cx);
    if !node.text.is_empty() {
        kids.insert(0, styled_text(&node.text, css, t).wrap(true));
    }
    apply_box_css(
        col()
            .key(node_key)
            .role(Role::ListItem)
            .gap(css.gap.unwrap_or(t.spacing.s1))
            .children(kids),
        css,
        t,
    )
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_a<S: 'static>(
    node: &ElNode,
    _css: &ResolvedCss,
    node_key: String,
    wire_id: &str,
    _current_form: Option<&str>,
    _path: &str,
    _depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let safe_href = node.attrs.get("href").and_then(|h| safe_open_url(h));
    let label = if !node.text.is_empty() {
        node.text.clone()
    } else {
        safe_href.clone().unwrap_or_default()
    };
    let get_mut = Rc::clone(&ctx.get_mut);
    let surface_id = ctx.surface_id.clone();
    let wid = wire_id.to_string();
    let on_open = ctx.on_open_url.clone();
    let on_out = ctx.on_outbound.clone();

    let mut link = Link::new(node_key, label)
        .external(safe_href.is_some())
        .disabled(safe_href.is_none());
    if let Some(href) = safe_href {
        link = link.on_press(move |s, act| {
            if let Some(ref open) = on_open {
                open(s, act, href.clone());
            }
            let host = (get_mut)(s);
            let ev = WireEvent::Click { id: wid.clone() };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    }
    link.build(cx)
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_img<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    _current_form: Option<&str>,
    _path: &str,
    _depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let src = node.attrs.get("src").map(String::as_str).unwrap_or("");
    let alt = node
        .attrs
        .get("alt")
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| ctx.image_missing_label.clone());
    // Strictly resolve via BlobStore or caller-provided callback (ZERO FS/network I/O).
    let resolved = ctx
        .host
        .resolve_blob_picture(src)
        .or_else(|| ctx.on_image.as_ref().and_then(|f| f(src)));
    let w_px = node
        .attrs
        .get("width")
        .and_then(|v| parse_px(v))
        .unwrap_or(160.0)
        .clamp(16.0, 960.0);
    let h_px = node
        .attrs
        .get("height")
        .and_then(|v| parse_px(v))
        .unwrap_or(96.0)
        .clamp(16.0, 720.0);

    if let Some(pic) = resolved {
        apply_box_css(
            image(&pic)
                .key(node_key)
                .label(alt)
                .fit(ImageFit::Contain)
                .w(w_px)
                .h(h_px)
                .radius(css.radius.unwrap_or(t.radii.small)),
            css,
            t,
        )
    } else {
        apply_box_css(
            col()
                .key(node_key)
                .role(Role::Image)
                .label(alt.clone())
                .w(w_px)
                .h(h_px)
                .pad(t.spacing.s2)
                .fill(t.colors.sunken)
                .border(1.0, t.colors.line)
                .radius(css.radius.unwrap_or(t.radii.small))
                .align(Align::Center)
                .child(
                    text(alt)
                        .font_size(t.text.xs.size)
                        .color(t.colors.text_muted),
                ),
            css,
            t,
        )
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn render_el_tag_table<S: 'static>(
    node: &ElNode,
    css: &ResolvedCss,
    node_key: String,
    _wire_id: &str,
    current_form: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let mut rows = Vec::new();
    for (idx, child) in node.children.iter().enumerate() {
        let child_path = format!("{path}.{idx}");
        let row_el = render_el_node(child, current_form, &child_path, depth + 1, ctx, cx);
        rows.push(
            el().role(Role::Row)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .border(1.0, t.colors.line)
                .child(row_el),
        );
    }
    apply_box_css(
        col()
            .key(node_key)
            .role(Role::Grid)
            .label(
                node.attrs
                    .get("aria-label")
                    .cloned()
                    .unwrap_or_else(|| ctx.table_label.clone()),
            )
            .gap(t.spacing.s1)
            .radius(css.radius.unwrap_or(t.radii.small))
            .border(1.0, t.colors.line)
            .children(rows),
        css,
        t,
    )
}

fn render_children<S: 'static>(
    node: &ElNode,
    active_form_id: Option<&str>,
    path: &str,
    depth: usize,
    ctx: &mut ElRenderCtx<'_, S>,
    cx: &Cx,
) -> Vec<El<S>> {
    let mut out = Vec::with_capacity(node.children.len());
    for (idx, child) in node.children.iter().enumerate() {
        if ctx.budget == 0 {
            break;
        }
        let child_path = format!("{path}.{idx}");
        out.push(render_el_node(
            child,
            active_form_id,
            &child_path,
            depth + 1,
            ctx,
            cx,
        ));
    }
    out
}

fn styled_text<S>(content: &str, css: &ResolvedCss, t: &Theme) -> El<S> {
    let mut txt = text(content)
        .font_size(css.font_size.unwrap_or(t.text.sm.size))
        .color(css.color.unwrap_or(t.colors.text_body));
    if css.font_weight_bold == Some(true) {
        txt = txt.weight(t.text.weight.bold);
    }
    txt
}

fn apply_box_css<S>(mut e: El<S>, css: &ResolvedCss, t: &Theme) -> El<S> {
    if let Some(pad) = css.padding {
        e = e.pad(pad);
    }
    if let Some(bg) = css.background {
        e = e.fill(bg);
    }
    if let Some(bw) = css.border_width {
        if bw > 0.0 {
            e = e.border(bw, css.border_color.unwrap_or(t.colors.line));
        }
    } else if let Some(bc) = css.border_color {
        e = e.border(1.0, bc);
    }
    if let Some(r) = css.radius {
        e = e.radius(r);
    }
    e
}

/// Searches `node` for a `<form>` whose `id` matches `form_id` and collects its default field
/// values. Returns `true` when a matching `<form>` was found.
pub(crate) fn collect_el_defaults_for_form(
    node: &ElNode,
    form_id: &str,
    out: &mut Map<String, Value>,
    depth: usize,
) -> bool {
    if depth > MAX_EL_DEPTH {
        return false;
    }
    if node.tag == ElTag::Form && node.id.as_deref() == Some(form_id) {
        collect_el_defaults(node, out, depth);
        return true;
    }
    for child in &node.children {
        if collect_el_defaults_for_form(child, form_id, out, depth + 1) {
            return true;
        }
    }
    false
}

/// Collects default `<input>`/`<checkbox>`/`<radio>` field values declared inside an [`ElNode`]
/// tree so form submission includes untouched fields alongside edited values.
pub(crate) fn collect_el_defaults(node: &ElNode, out: &mut Map<String, Value>, depth: usize) {
    if depth > MAX_EL_DEPTH {
        return;
    }
    if let Some(name) = node.attrs.get("name") {
        match node.tag {
            ElTag::Input => {
                out.entry(name.clone()).or_insert_with(|| {
                    Value::String(node.attrs.get("value").cloned().unwrap_or_default())
                });
            }
            ElTag::Checkbox => {
                let checked = node.attrs.contains_key("checked")
                    && node.attrs.get("checked").map(String::as_str) != Some("false");
                out.entry(name.clone()).or_insert(Value::Bool(checked));
            }
            ElTag::Radio => {
                let checked = node.attrs.contains_key("checked")
                    && node.attrs.get("checked").map(String::as_str) != Some("false");
                if checked {
                    let val = node.attrs.get("value").cloned().unwrap_or_default();
                    out.entry(name.clone()).or_insert(Value::String(val));
                }
            }
            _ => {}
        }
    }
    for child in &node.children {
        collect_el_defaults(child, out, depth + 1);
    }
}
