//! Computed style → CSS text, and `PropertyId` ↔ CSS property names.
//!
//! The text follows what `getComputedStyle` prints in Chrome: `rgb()`/`rgba()`
//! colours, `px` lengths without trailing zeros, `none`/`auto` keywords.

use std::fmt::Write;

use weft_base::{BlendMode, Color, Cursor, Easing, Filter, StepPosition, TextAlign};

use crate::computed::{
    AlignItems, AnimationDirection, AppRegion, BgImage, BgSize, BorderStyle, BoxShadow, BoxSizing,
    ColorStop, ComputedStyle, ContentAlign, Display, FillMode, FlexDirection, FlexWrap,
    GridAutoFlow, GridLine, LengthPct, LengthPctAuto, LineHeight, Overflow, OverflowWrap,
    PointerEvents, Position, PropertyId, RadialShape, RepeatCount, ScrollbarWidth, TextOverflow,
    TextTransform, TrackBreadth, TrackListItem, TrackSize, TransformOp, TransitionProperty,
    UserSelect, Visibility, WhiteSpace,
};

// ---------------------------------------------------------------------------
// Number and value formatting
// ---------------------------------------------------------------------------

/// Appends `v` rounded to `decimals` places with trailing zeros trimmed and
/// never in exponent notation. Non-finite values print as `0`.
fn push_num(out: &mut String, v: f64, decimals: usize) {
    let start = out.len();
    let v = if v.is_finite() { v } else { 0.0 };
    let _ = write!(out, "{v:.decimals$}");
    if out[start..].contains('.') {
        let len = out.trim_end_matches('0').trim_end_matches('.').len();
        out.truncate(len);
    }
    if &out[start..] == "-0" {
        out.truncate(start);
        out.push('0');
    }
}

fn push_f32(out: &mut String, v: f32) {
    push_num(out, v as f64, 4);
}

fn push_px(out: &mut String, v: f32) {
    push_f32(out, v);
    out.push_str("px");
}

/// `frac` is a fraction (0.5 = 50 %).
fn push_pct(out: &mut String, frac: f32) {
    push_num(out, frac as f64 * 100.0, 4);
    out.push('%');
}

fn push_calc(out: &mut String, px: f32, pct: f32) {
    out.push_str("calc(");
    push_px(out, px);
    if pct < 0.0 {
        out.push_str(" - ");
        push_pct(out, -pct);
    } else {
        out.push_str(" + ");
        push_pct(out, pct);
    }
    out.push(')');
}

fn push_lengthpct(out: &mut String, v: LengthPct) {
    match v {
        LengthPct::Px(px) => push_px(out, px),
        LengthPct::Percent(p) => push_pct(out, p),
        LengthPct::Calc { px, pct } => push_calc(out, px, pct),
        LengthPct::Expr(e) => out.push_str(&e.to_css()),
    }
}

fn push_lengthpctauto(out: &mut String, v: LengthPctAuto) {
    match v {
        LengthPctAuto::Auto => out.push_str("auto"),
        LengthPctAuto::Px(px) => push_px(out, px),
        LengthPctAuto::Percent(p) => push_pct(out, p),
        LengthPctAuto::Calc { px, pct } => push_calc(out, px, pct),
        LengthPctAuto::Expr(e) => out.push_str(&e.to_css()),
    }
}

fn push_color(out: &mut String, c: Color) {
    let [r, g, b, _] = c.to_rgba8();
    let a = ((c.a.clamp(0.0, 1.0) as f64) * 1000.0).round() / 1000.0;
    if a >= 1.0 {
        let _ = write!(out, "rgb({r}, {g}, {b})");
    } else {
        let _ = write!(out, "rgba({r}, {g}, {b}, ");
        push_num(out, a, 3);
        out.push(')');
    }
}

/// An angle stored in radians, printed in degrees to 2 decimals.
fn push_deg(out: &mut String, radians: f32) {
    push_num(out, (radians as f64).to_degrees(), 2);
    out.push_str("deg");
}

fn push_secs(out: &mut String, s: f32) {
    push_f32(out, s);
    out.push('s');
}

fn push_easing(out: &mut String, e: Easing) {
    if e == Easing::EASE {
        return out.push_str("ease");
    }
    if e == Easing::EASE_IN {
        return out.push_str("ease-in");
    }
    if e == Easing::EASE_OUT {
        return out.push_str("ease-out");
    }
    if e == Easing::EASE_IN_OUT {
        return out.push_str("ease-in-out");
    }
    match e {
        Easing::Linear => out.push_str("linear"),
        Easing::CubicBezier(a, b, c, d) => {
            out.push_str("cubic-bezier(");
            for (i, v) in [a, b, c, d].into_iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                push_f32(out, v);
            }
            out.push(')');
        }
        Easing::Steps { count, jump } => {
            let _ = write!(
                out,
                "steps({count}, {})",
                match jump {
                    StepPosition::Start => "jump-start",
                    StepPosition::End => "jump-end",
                    StepPosition::None => "jump-none",
                    StepPosition::Both => "jump-both",
                }
            );
        }
        Easing::Spring { response, damping } => {
            out.push_str("spring(");
            push_f32(out, response);
            out.push(' ');
            push_f32(out, damping);
            out.push(')');
        }
    }
}

/// A CSS string literal in double quotes.
fn push_quoted(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\a "),
            _ => out.push(ch),
        }
    }
    out.push('"');
}

/// A colour as CSS text (`rgb(1, 2, 3)` / `rgba(1, 2, 3, 0.5)`).
pub(crate) fn color_css(c: Color) -> String {
    let mut s = String::new();
    push_color(&mut s, c);
    s
}

pub(crate) fn lengthpct_css(v: LengthPct) -> String {
    let mut s = String::new();
    push_lengthpct(&mut s, v);
    s
}

pub(crate) fn lengthpctauto_css(v: LengthPctAuto) -> String {
    let mut s = String::new();
    push_lengthpctauto(&mut s, v);
    s
}

pub(crate) fn easing_css(e: Easing) -> String {
    let mut s = String::new();
    push_easing(&mut s, e);
    s
}

fn px_css(v: f32) -> String {
    let mut s = String::new();
    push_px(&mut s, v);
    s
}

fn num_css(v: f32) -> String {
    let mut s = String::new();
    push_f32(&mut s, v);
    s
}

/// Joins `items` with `sep`; `empty` when there are none.
fn join<T>(items: &[T], sep: &str, empty: &str, f: impl Fn(&mut String, &T)) -> String {
    if items.is_empty() {
        return empty.to_string();
    }
    let mut s = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            s.push_str(sep);
        }
        f(&mut s, item);
    }
    s
}

// ---------------------------------------------------------------------------
// Keyword enums
// ---------------------------------------------------------------------------

fn display_name(v: Display) -> &'static str {
    match v {
        Display::None => "none",
        Display::Inline => "inline",
        Display::Block => "block",
        Display::InlineBlock => "inline-block",
        Display::Flex => "flex",
        Display::InlineFlex => "inline-flex",
        Display::Grid => "grid",
        Display::InlineGrid => "inline-grid",
        Display::Contents => "contents",
    }
}

fn position_name(v: Position) -> &'static str {
    match v {
        Position::Static => "static",
        Position::Relative => "relative",
        Position::Absolute => "absolute",
        Position::Fixed => "fixed",
        Position::Sticky => "sticky",
    }
}

fn box_sizing_name(v: BoxSizing) -> &'static str {
    match v {
        BoxSizing::ContentBox => "content-box",
        BoxSizing::BorderBox => "border-box",
    }
}

fn border_style_name(v: BorderStyle) -> &'static str {
    match v {
        BorderStyle::None => "none",
        BorderStyle::Solid => "solid",
        BorderStyle::Dashed => "dashed",
        BorderStyle::Dotted => "dotted",
        BorderStyle::Double => "double",
        BorderStyle::Hidden => "hidden",
    }
}

fn flex_direction_name(v: FlexDirection) -> &'static str {
    match v {
        FlexDirection::Row => "row",
        FlexDirection::RowReverse => "row-reverse",
        FlexDirection::Column => "column",
        FlexDirection::ColumnReverse => "column-reverse",
    }
}

fn flex_wrap_name(v: FlexWrap) -> &'static str {
    match v {
        FlexWrap::NoWrap => "nowrap",
        FlexWrap::Wrap => "wrap",
        FlexWrap::WrapReverse => "wrap-reverse",
    }
}

fn align_name(v: AlignItems) -> &'static str {
    match v {
        AlignItems::Normal => "normal",
        AlignItems::Start => "start",
        AlignItems::End => "end",
        AlignItems::FlexStart => "flex-start",
        AlignItems::FlexEnd => "flex-end",
        AlignItems::Center => "center",
        AlignItems::Baseline => "baseline",
        AlignItems::Stretch => "stretch",
    }
}

fn content_align_name(v: ContentAlign) -> &'static str {
    match v {
        ContentAlign::Normal => "normal",
        ContentAlign::Start => "start",
        ContentAlign::End => "end",
        ContentAlign::FlexStart => "flex-start",
        ContentAlign::FlexEnd => "flex-end",
        ContentAlign::Center => "center",
        ContentAlign::SpaceBetween => "space-between",
        ContentAlign::SpaceAround => "space-around",
        ContentAlign::SpaceEvenly => "space-evenly",
        ContentAlign::Stretch => "stretch",
    }
}

fn grid_auto_flow_name(v: GridAutoFlow) -> &'static str {
    match v {
        GridAutoFlow::Row => "row",
        GridAutoFlow::Column => "column",
        GridAutoFlow::RowDense => "row dense",
        GridAutoFlow::ColumnDense => "column dense",
    }
}

fn overflow_name(v: Overflow) -> &'static str {
    match v {
        Overflow::Visible => "visible",
        Overflow::Hidden => "hidden",
        Overflow::Clip => "clip",
        Overflow::Scroll => "scroll",
        Overflow::Auto => "auto",
    }
}

fn scrollbar_width_name(v: ScrollbarWidth) -> &'static str {
    match v {
        ScrollbarWidth::Auto => "auto",
        ScrollbarWidth::Thin => "thin",
        ScrollbarWidth::None => "none",
    }
}

fn visibility_name(v: Visibility) -> &'static str {
    match v {
        Visibility::Visible => "visible",
        Visibility::Hidden => "hidden",
    }
}

fn blend_name(v: BlendMode) -> &'static str {
    match v {
        BlendMode::Normal => "normal",
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
        BlendMode::Overlay => "overlay",
        BlendMode::Darken => "darken",
        BlendMode::Lighten => "lighten",
        BlendMode::Plus => "plus-lighter",
        BlendMode::DestinationOut => "destination-out",
        BlendMode::DestinationIn => "destination-in",
    }
}

fn text_align_name(v: TextAlign) -> &'static str {
    match v {
        TextAlign::Start => "start",
        TextAlign::End => "end",
        TextAlign::Left => "left",
        TextAlign::Right => "right",
        TextAlign::Center => "center",
        TextAlign::Justify => "justify",
    }
}

fn white_space_name(v: WhiteSpace) -> &'static str {
    match v {
        WhiteSpace::Normal => "normal",
        WhiteSpace::NoWrap => "nowrap",
        WhiteSpace::Pre => "pre",
        WhiteSpace::PreWrap => "pre-wrap",
        WhiteSpace::PreLine => "pre-line",
    }
}

fn overflow_wrap_name(v: OverflowWrap) -> &'static str {
    match v {
        OverflowWrap::Normal => "normal",
        OverflowWrap::Anywhere => "anywhere",
        OverflowWrap::BreakWord => "break-word",
    }
}

fn text_transform_name(v: TextTransform) -> &'static str {
    match v {
        TextTransform::None => "none",
        TextTransform::Uppercase => "uppercase",
        TextTransform::Lowercase => "lowercase",
        TextTransform::Capitalize => "capitalize",
    }
}

fn text_overflow_name(v: TextOverflow) -> &'static str {
    match v {
        TextOverflow::Clip => "clip",
        TextOverflow::Ellipsis => "ellipsis",
    }
}

fn cursor_name(v: Cursor) -> &'static str {
    match v {
        Cursor::Default => "default",
        Cursor::Pointer => "pointer",
        Cursor::Text => "text",
        Cursor::Move => "move",
        Cursor::Grab => "grab",
        Cursor::Grabbing => "grabbing",
        Cursor::NotAllowed => "not-allowed",
        Cursor::Wait => "wait",
        Cursor::Progress => "progress",
        Cursor::Crosshair => "crosshair",
        Cursor::EwResize => "ew-resize",
        Cursor::NsResize => "ns-resize",
        Cursor::NeswResize => "nesw-resize",
        Cursor::NwseResize => "nwse-resize",
        Cursor::ColResize => "col-resize",
        Cursor::RowResize => "row-resize",
    }
}

fn pointer_events_name(v: PointerEvents) -> &'static str {
    match v {
        PointerEvents::Auto => "auto",
        PointerEvents::None => "none",
    }
}

fn user_select_name(v: UserSelect) -> &'static str {
    match v {
        UserSelect::Auto => "auto",
        UserSelect::None => "none",
        UserSelect::Text => "text",
        UserSelect::All => "all",
    }
}

fn app_region_name(v: AppRegion) -> &'static str {
    match v {
        AppRegion::None => "none",
        AppRegion::Drag => "drag",
        AppRegion::NoDrag => "no-drag",
    }
}

fn direction_name(v: AnimationDirection) -> &'static str {
    match v {
        AnimationDirection::Normal => "normal",
        AnimationDirection::Reverse => "reverse",
        AnimationDirection::Alternate => "alternate",
        AnimationDirection::AlternateReverse => "alternate-reverse",
    }
}

fn fill_mode_name(v: FillMode) -> &'static str {
    match v {
        FillMode::None => "none",
        FillMode::Forwards => "forwards",
        FillMode::Backwards => "backwards",
        FillMode::Both => "both",
    }
}

// ---------------------------------------------------------------------------
// Compound values
// ---------------------------------------------------------------------------

fn push_breadth(out: &mut String, b: TrackBreadth) {
    match b {
        TrackBreadth::Auto => out.push_str("auto"),
        TrackBreadth::Px(v) => push_px(out, v),
        TrackBreadth::Percent(p) => push_pct(out, p),
        TrackBreadth::Fr(f) => {
            push_f32(out, f);
            out.push_str("fr");
        }
        TrackBreadth::MinContent => out.push_str("min-content"),
        TrackBreadth::MaxContent => out.push_str("max-content"),
    }
}

fn push_track(out: &mut String, t: &TrackSize) {
    match *t {
        TrackSize::Breadth(b) => push_breadth(out, b),
        TrackSize::MinMax(min, max) => {
            out.push_str("minmax(");
            push_breadth(out, min);
            out.push_str(", ");
            push_breadth(out, max);
            out.push(')');
        }
        TrackSize::FitContent(l) => {
            out.push_str("fit-content(");
            push_lengthpct(out, l);
            out.push(')');
        }
    }
}

fn push_track_item(out: &mut String, item: &TrackListItem) {
    match item {
        TrackListItem::Single(t) => push_track(out, t),
        TrackListItem::Repeat(count, tracks) => {
            out.push_str("repeat(");
            match count {
                RepeatCount::Count(n) => {
                    let _ = write!(out, "{n}");
                }
                RepeatCount::AutoFill => out.push_str("auto-fill"),
                RepeatCount::AutoFit => out.push_str("auto-fit"),
            }
            out.push_str(", ");
            out.push_str(&join(tracks, " ", "", push_track));
            out.push(')');
        }
    }
}

fn grid_line_css(l: GridLine) -> String {
    match l {
        GridLine::Auto => "auto".to_string(),
        GridLine::Line(n) => n.to_string(),
        GridLine::Span(n) => format!("span {n}"),
    }
}

fn push_stops(out: &mut String, stops: &[ColorStop]) {
    for s in stops {
        out.push_str(", ");
        push_color(out, s.color);
        if let Some(p) = s.pos {
            out.push(' ');
            push_lengthpct(out, p);
        }
    }
}

fn push_bg_image(out: &mut String, img: &BgImage) {
    match img {
        BgImage::Linear {
            angle,
            stops,
            repeating,
        } => {
            if *repeating {
                out.push_str("repeating-");
            }
            out.push_str("linear-gradient(");
            push_deg(out, *angle);
            push_stops(out, stops);
            out.push(')');
        }
        BgImage::Radial {
            shape,
            at,
            stops,
            repeating,
        } => {
            if *repeating {
                out.push_str("repeating-");
            }
            out.push_str(match shape {
                RadialShape::Circle => "radial-gradient(circle at ",
                RadialShape::Ellipse => "radial-gradient(ellipse at ",
            });
            push_lengthpct(out, at.0);
            out.push(' ');
            push_lengthpct(out, at.1);
            push_stops(out, stops);
            out.push(')');
        }
        BgImage::Url(u) => {
            out.push_str("url(");
            push_quoted(out, u);
            out.push(')');
        }
    }
}

fn push_shadow(out: &mut String, s: &BoxShadow) {
    if s.inset {
        out.push_str("inset ");
    }
    push_px(out, s.x);
    out.push(' ');
    push_px(out, s.y);
    out.push(' ');
    push_px(out, s.blur);
    out.push(' ');
    push_px(out, s.spread);
    out.push(' ');
    push_color(out, s.color);
}

fn push_transform_op(out: &mut String, op: &TransformOp) {
    match *op {
        TransformOp::Translate(x, y) => {
            out.push_str("translate(");
            push_lengthpct(out, x);
            out.push_str(", ");
            push_lengthpct(out, y);
            out.push(')');
        }
        TransformOp::Scale(x, y) => {
            out.push_str("scale(");
            push_f32(out, x);
            out.push_str(", ");
            push_f32(out, y);
            out.push(')');
        }
        TransformOp::Rotate(r) => {
            out.push_str("rotate(");
            push_deg(out, r);
            out.push(')');
        }
        TransformOp::Skew(x, y) => {
            out.push_str("skew(");
            push_deg(out, x);
            out.push_str(", ");
            push_deg(out, y);
            out.push(')');
        }
        TransformOp::Matrix(m) => {
            out.push_str("matrix(");
            for (i, v) in m.into_iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                push_f32(out, v);
            }
            out.push(')');
        }
    }
}

fn push_filter(out: &mut String, f: &Filter) {
    let simple = |out: &mut String, name: &str, v: f32| {
        out.push_str(name);
        out.push('(');
        push_f32(out, v);
        out.push(')');
    };
    match *f {
        Filter::Blur(v) => {
            out.push_str("blur(");
            push_px(out, v);
            out.push(')');
        }
        Filter::Brightness(v) => simple(out, "brightness", v),
        Filter::Contrast(v) => simple(out, "contrast", v),
        Filter::Saturate(v) => simple(out, "saturate", v),
        Filter::Grayscale(v) => simple(out, "grayscale", v),
        Filter::Sepia(v) => simple(out, "sepia", v),
        Filter::Invert(v) => simple(out, "invert", v),
        Filter::Opacity(v) => simple(out, "opacity", v),
        Filter::HueRotate(r) => {
            out.push_str("hue-rotate(");
            push_deg(out, r);
            out.push(')');
        }
        Filter::DropShadow { x, y, blur, color } => {
            out.push_str("drop-shadow(");
            push_px(out, x);
            out.push(' ');
            push_px(out, y);
            out.push(' ');
            push_px(out, blur);
            out.push(' ');
            push_color(out, color);
            out.push(')');
        }
    }
}

/// Whether a family name must be quoted: anything that is not a plain identifier.
fn family_needs_quotes(name: &str) -> bool {
    name.is_empty()
        || name.starts_with(|c: char| c.is_ascii_digit())
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

fn push_family(out: &mut String, name: &String) {
    if family_needs_quotes(name) {
        push_quoted(out, name);
    } else {
        out.push_str(name);
    }
}

fn line_height_css(v: LineHeight) -> String {
    match v {
        LineHeight::Normal => "normal".to_string(),
        LineHeight::Number(n) => num_css(n),
        LineHeight::Px(px) => px_css(px),
    }
}

fn decoration_line_css(d: crate::computed::TextDecorationLine) -> String {
    let mut parts: Vec<&str> = Vec::with_capacity(3);
    if d.underline {
        parts.push("underline");
    }
    if d.overline {
        parts.push("overline");
    }
    if d.line_through {
        parts.push("line-through");
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(" ")
    }
}

fn push_transition(out: &mut String, t: &crate::computed::Transition) {
    match t.property {
        TransitionProperty::All => out.push_str("all"),
        TransitionProperty::Prop(p) => out.push_str(p.name()),
        TransitionProperty::None => out.push_str("none"),
    }
    out.push(' ');
    push_secs(out, t.duration);
    out.push(' ');
    out.push_str(&easing_css(t.easing));
    out.push(' ');
    push_secs(out, t.delay);
}

fn push_animation(out: &mut String, a: &crate::computed::Animation) {
    out.push_str(&a.name);
    out.push(' ');
    push_secs(out, a.duration);
    out.push(' ');
    out.push_str(&easing_css(a.easing));
    out.push(' ');
    push_secs(out, a.delay);
    out.push(' ');
    if a.iterations == f32::INFINITY {
        out.push_str("infinite");
    } else {
        push_f32(out, a.iterations);
    }
    out.push(' ');
    out.push_str(direction_name(a.direction));
    out.push(' ');
    out.push_str(fill_mode_name(a.fill_mode));
    out.push(' ');
    out.push_str(if a.running { "running" } else { "paused" });
}

fn tracks_css(items: &[TrackListItem]) -> String {
    join(items, " ", "none", push_track_item)
}

fn auto_tracks_css(items: &[TrackSize]) -> String {
    join(items, " ", "auto", push_track)
}

fn filters_css(items: &[Filter]) -> String {
    join(items, " ", "none", push_filter)
}

// ---------------------------------------------------------------------------
// ComputedStyle::to_css_pairs
// ---------------------------------------------------------------------------

impl ComputedStyle {
    /// `(css name, value text)` for every longhand property, in a stable order.
    /// Custom properties are not included (their names are not `'static`); read
    /// them from `custom`.
    pub fn to_css_pairs(&self) -> Vec<(&'static str, String)> {
        let mut p: Vec<(&'static str, String)> = Vec::with_capacity(128);
        let kw = |s: &'static str| s.to_string();

        p.push(("display", kw(display_name(self.display))));
        p.push(("position", kw(position_name(self.position))));
        p.push(("box-sizing", kw(box_sizing_name(self.box_sizing))));
        p.push(("top", lengthpctauto_css(self.inset.top)));
        p.push(("right", lengthpctauto_css(self.inset.right)));
        p.push(("bottom", lengthpctauto_css(self.inset.bottom)));
        p.push(("left", lengthpctauto_css(self.inset.left)));
        p.push(("width", lengthpctauto_css(self.width)));
        p.push(("height", lengthpctauto_css(self.height)));
        p.push(("min-width", lengthpctauto_css(self.min_width)));
        p.push(("min-height", lengthpctauto_css(self.min_height)));
        let max = |v: LengthPctAuto| {
            if v.is_auto() {
                kw("none")
            } else {
                lengthpctauto_css(v)
            }
        };
        p.push(("max-width", max(self.max_width)));
        p.push(("max-height", max(self.max_height)));
        p.push((
            "aspect-ratio",
            self.aspect_ratio.map_or_else(|| kw("auto"), num_css),
        ));

        p.push(("margin-top", lengthpctauto_css(self.margin.top)));
        p.push(("margin-right", lengthpctauto_css(self.margin.right)));
        p.push(("margin-bottom", lengthpctauto_css(self.margin.bottom)));
        p.push(("margin-left", lengthpctauto_css(self.margin.left)));
        p.push(("padding-top", lengthpct_css(self.padding.top)));
        p.push(("padding-right", lengthpct_css(self.padding.right)));
        p.push(("padding-bottom", lengthpct_css(self.padding.bottom)));
        p.push(("padding-left", lengthpct_css(self.padding.left)));
        p.push(("border-top-width", px_css(self.border_width.top)));
        p.push(("border-right-width", px_css(self.border_width.right)));
        p.push(("border-bottom-width", px_css(self.border_width.bottom)));
        p.push(("border-left-width", px_css(self.border_width.left)));
        p.push((
            "border-top-style",
            kw(border_style_name(self.border_style.top)),
        ));
        p.push((
            "border-right-style",
            kw(border_style_name(self.border_style.right)),
        ));
        p.push((
            "border-bottom-style",
            kw(border_style_name(self.border_style.bottom)),
        ));
        p.push((
            "border-left-style",
            kw(border_style_name(self.border_style.left)),
        ));
        p.push(("border-top-color", color_css(self.border_color.top)));
        p.push(("border-right-color", color_css(self.border_color.right)));
        p.push(("border-bottom-color", color_css(self.border_color.bottom)));
        p.push(("border-left-color", color_css(self.border_color.left)));
        p.push((
            "border-top-left-radius",
            lengthpct_css(self.border_radius[0]),
        ));
        p.push((
            "border-top-right-radius",
            lengthpct_css(self.border_radius[1]),
        ));
        p.push((
            "border-bottom-right-radius",
            lengthpct_css(self.border_radius[2]),
        ));
        p.push((
            "border-bottom-left-radius",
            lengthpct_css(self.border_radius[3]),
        ));
        p.push(("outline-width", px_css(self.outline_width)));
        p.push(("outline-style", kw(border_style_name(self.outline_style))));
        p.push(("outline-color", color_css(self.outline_color)));
        p.push(("outline-offset", px_css(self.outline_offset)));

        p.push((
            "flex-direction",
            kw(flex_direction_name(self.flex_direction)),
        ));
        p.push(("flex-wrap", kw(flex_wrap_name(self.flex_wrap))));
        p.push((
            "justify-content",
            kw(content_align_name(self.justify_content)),
        ));
        p.push(("align-content", kw(content_align_name(self.align_content))));
        p.push(("align-items", kw(align_name(self.align_items))));
        p.push(("align-self", kw(self.align_self.map_or("auto", align_name))));
        p.push(("justify-items", kw(align_name(self.justify_items))));
        p.push((
            "justify-self",
            kw(self.justify_self.map_or("auto", align_name)),
        ));
        p.push(("flex-grow", num_css(self.flex_grow)));
        p.push(("flex-shrink", num_css(self.flex_shrink)));
        p.push(("flex-basis", lengthpctauto_css(self.flex_basis)));
        p.push(("row-gap", lengthpct_css(self.row_gap)));
        p.push(("column-gap", lengthpct_css(self.column_gap)));
        p.push(("order", self.order.to_string()));
        p.push((
            "grid-template-columns",
            tracks_css(&self.grid_template_columns),
        ));
        p.push(("grid-template-rows", tracks_css(&self.grid_template_rows)));
        p.push((
            "grid-auto-columns",
            auto_tracks_css(&self.grid_auto_columns),
        ));
        p.push(("grid-auto-rows", auto_tracks_css(&self.grid_auto_rows)));
        p.push((
            "grid-auto-flow",
            kw(grid_auto_flow_name(self.grid_auto_flow)),
        ));
        p.push(("grid-column-start", grid_line_css(self.grid_column.start)));
        p.push(("grid-column-end", grid_line_css(self.grid_column.end)));
        p.push(("grid-row-start", grid_line_css(self.grid_row.start)));
        p.push(("grid-row-end", grid_line_css(self.grid_row.end)));

        p.push(("overflow-x", kw(overflow_name(self.overflow_x))));
        p.push(("overflow-y", kw(overflow_name(self.overflow_y))));
        p.push((
            "scrollbar-width",
            kw(scrollbar_width_name(self.scrollbar_width)),
        ));
        p.push((
            "scrollbar-color",
            match self.scrollbar_color {
                Some((thumb, track)) => format!("{} {}", color_css(thumb), color_css(track)),
                None => kw("auto"),
            },
        ));
        p.push((
            "z-index",
            self.z_index.map_or_else(|| kw("auto"), |z| z.to_string()),
        ));
        p.push(("visibility", kw(visibility_name(self.visibility))));
        p.push(("opacity", num_css(self.opacity)));

        p.push(("background-color", color_css(self.background_color)));
        p.push((
            "background-image",
            join(&self.background_image, ", ", "none", push_bg_image),
        ));
        p.push((
            "background-size",
            kw(match self.background_size {
                BgSize::Auto => "auto",
                BgSize::Cover => "cover",
                BgSize::Contain => "contain",
            }),
        ));
        p.push((
            "box-shadow",
            join(&self.box_shadow, ", ", "none", push_shadow),
        ));
        p.push((
            "transform",
            join(&self.transform, " ", "none", push_transform_op),
        ));
        p.push((
            "transform-origin",
            format!(
                "{} {}",
                lengthpct_css(self.transform_origin.0),
                lengthpct_css(self.transform_origin.1)
            ),
        ));
        p.push(("filter", filters_css(&self.filter)));
        p.push(("backdrop-filter", filters_css(&self.backdrop_filter)));
        p.push(("mix-blend-mode", kw(blend_name(self.mix_blend_mode))));

        p.push(("color", color_css(self.color)));
        p.push((
            "font-family",
            join(self.font_family.as_slice(), ", ", "", push_family),
        ));
        p.push(("font-size", px_css(self.font_size)));
        p.push(("font-weight", self.font_weight.to_string()));
        p.push((
            "font-style",
            kw(if self.font_italic { "italic" } else { "normal" }),
        ));
        p.push(("line-height", line_height_css(self.line_height)));
        p.push(("letter-spacing", px_css(self.letter_spacing)));
        p.push(("text-align", kw(text_align_name(self.text_align))));
        p.push(("white-space", kw(white_space_name(self.white_space))));
        p.push(("overflow-wrap", kw(overflow_wrap_name(self.overflow_wrap))));
        p.push((
            "text-transform",
            kw(text_transform_name(self.text_transform)),
        ));
        p.push((
            "font-variant-numeric",
            kw(if self.tabular_nums {
                "tabular-nums"
            } else {
                "normal"
            }),
        ));
        p.push((
            "caret-color",
            self.caret_color.map_or_else(|| kw("auto"), color_css),
        ));
        p.push(("text-overflow", kw(text_overflow_name(self.text_overflow))));
        p.push((
            "line-clamp",
            self.line_clamp
                .map_or_else(|| kw("none"), |n| n.to_string()),
        ));
        p.push((
            "text-decoration-line",
            decoration_line_css(self.text_decoration_line),
        ));
        p.push((
            "text-decoration-color",
            self.text_decoration_color
                .map_or_else(|| kw("currentcolor"), color_css),
        ));

        p.push(("cursor", kw(cursor_name(self.cursor))));
        p.push((
            "pointer-events",
            kw(pointer_events_name(self.pointer_events)),
        ));
        p.push(("user-select", kw(user_select_name(self.user_select))));
        p.push(("app-region", kw(app_region_name(self.app_region))));

        p.push((
            "transition",
            join(&self.transitions, ", ", "none", push_transition),
        ));
        p.push((
            "animation",
            join(&self.animations, ", ", "none", push_animation),
        ));
        p.push((
            "content",
            match &self.content {
                Some(s) => {
                    let mut out = String::with_capacity(s.len() + 2);
                    push_quoted(&mut out, s);
                    out
                }
                None => kw("none"),
            },
        ));
        p
    }
}

// ---------------------------------------------------------------------------
// PropertyId names
// ---------------------------------------------------------------------------

impl PropertyId {
    /// The CSS property name of this id.
    pub fn name(&self) -> &'static str {
        match self {
            PropertyId::Opacity => "opacity",
            PropertyId::Color => "color",
            PropertyId::BackgroundColor => "background-color",
            PropertyId::BackgroundImage => "background-image",
            PropertyId::BorderColor => "border-color",
            PropertyId::BorderWidth => "border-width",
            PropertyId::BorderRadius => "border-radius",
            PropertyId::OutlineColor => "outline-color",
            PropertyId::OutlineWidth => "outline-width",
            PropertyId::OutlineOffset => "outline-offset",
            PropertyId::BoxShadow => "box-shadow",
            PropertyId::Width => "width",
            PropertyId::Height => "height",
            PropertyId::MinWidth => "min-width",
            PropertyId::MinHeight => "min-height",
            PropertyId::MaxWidth => "max-width",
            PropertyId::MaxHeight => "max-height",
            PropertyId::Top => "top",
            PropertyId::Right => "right",
            PropertyId::Bottom => "bottom",
            PropertyId::Left => "left",
            PropertyId::Margin => "margin",
            PropertyId::Padding => "padding",
            PropertyId::Gap => "gap",
            PropertyId::FlexGrow => "flex-grow",
            PropertyId::FlexShrink => "flex-shrink",
            PropertyId::FlexBasis => "flex-basis",
            PropertyId::Transform => "transform",
            PropertyId::TransformOrigin => "transform-origin",
            PropertyId::Filter => "filter",
            PropertyId::BackdropFilter => "backdrop-filter",
            PropertyId::FontSize => "font-size",
            PropertyId::FontWeight => "font-weight",
            PropertyId::LetterSpacing => "letter-spacing",
            PropertyId::LineHeight => "line-height",
            PropertyId::Visibility => "visibility",
            PropertyId::ZIndex => "z-index",
            PropertyId::GridTemplateColumns => "grid-template-columns",
            PropertyId::GridTemplateRows => "grid-template-rows",
        }
    }

    /// The id whose own name is `name` (ASCII case-insensitive). Shorthands and
    /// longhands that have no id of their own give `None`; use [`PropertyId::expand`].
    pub fn from_name(name: &str) -> Option<PropertyId> {
        if name.eq_ignore_ascii_case("-webkit-backdrop-filter") {
            return Some(PropertyId::BackdropFilter);
        }
        PropertyId::ALL
            .iter()
            .copied()
            .find(|id| id.name().eq_ignore_ascii_case(name))
    }

    /// Every id a CSS property name (shorthand or longhand) covers; empty when
    /// the name is unknown or no id covers it.
    pub fn expand(name: &str) -> Vec<PropertyId> {
        use PropertyId::*;
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "all" => PropertyId::ALL.to_vec(),
            "border" | "border-top" | "border-right" | "border-bottom" | "border-left" => {
                vec![BorderWidth, BorderColor]
            }
            "border-top-width"
            | "border-right-width"
            | "border-bottom-width"
            | "border-left-width" => {
                vec![BorderWidth]
            }
            "border-top-color"
            | "border-right-color"
            | "border-bottom-color"
            | "border-left-color" => {
                vec![BorderColor]
            }
            "border-top-left-radius"
            | "border-top-right-radius"
            | "border-bottom-right-radius"
            | "border-bottom-left-radius" => vec![BorderRadius],
            "outline" => vec![OutlineWidth, OutlineColor],
            "margin-top" | "margin-right" | "margin-bottom" | "margin-left" => vec![Margin],
            "padding-top" | "padding-right" | "padding-bottom" | "padding-left" => vec![Padding],
            "gap" | "row-gap" | "column-gap" | "grid-gap" => vec![Gap],
            "inset" => vec![Top, Right, Bottom, Left],
            "flex" => vec![FlexGrow, FlexShrink, FlexBasis],
            "background" => vec![BackgroundColor, BackgroundImage],
            "font" => vec![FontSize, FontWeight, LineHeight],
            "grid-template" => vec![GridTemplateColumns, GridTemplateRows],
            _ => PropertyId::from_name(&lower).into_iter().collect(),
        }
    }
}
