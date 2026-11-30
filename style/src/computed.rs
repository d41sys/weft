//! The computed style of one element: every value resolved to px, colours,
//! enums. `weft-ui` reads only this; it never sees CSS text.
//!
//! Lengths that depend on layout (percentages) stay as `LengthPct`.
//! `em`, `rem`, `vw`, `vh` and `var()` are resolved by the cascade.

use std::collections::HashMap;
use std::sync::Arc;

use weft_base::{BlendMode, Color, Cursor, Easing, Edges, Filter, TextAlign};

use crate::calc::CalcId;

/// A length or a percentage of the containing block. `Calc` is `px + pct·basis`;
/// `Expr` is a `min()`/`max()`/`clamp()` whose result depends on the basis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LengthPct {
    Px(f32),
    /// 0..=1 (50 % = 0.5).
    Percent(f32),
    Calc {
        px: f32,
        pct: f32,
    },
    Expr(CalcId),
}

impl Default for LengthPct {
    fn default() -> Self {
        LengthPct::Px(0.0)
    }
}

impl LengthPct {
    pub fn resolve(&self, basis: f32) -> f32 {
        match *self {
            LengthPct::Px(v) => v,
            LengthPct::Percent(p) => p * basis,
            LengthPct::Calc { px, pct } => px + pct * basis,
            LengthPct::Expr(e) => e.resolve(basis),
        }
    }
}

/// `LengthPct` or `auto` (for `max-*`, `Auto` means `none`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LengthPctAuto {
    #[default]
    Auto,
    Px(f32),
    Percent(f32),
    Calc {
        px: f32,
        pct: f32,
    },
    Expr(CalcId),
}

impl LengthPctAuto {
    pub fn is_auto(&self) -> bool {
        matches!(self, LengthPctAuto::Auto)
    }
    pub fn resolve(&self, basis: f32) -> Option<f32> {
        match *self {
            LengthPctAuto::Auto => None,
            LengthPctAuto::Px(v) => Some(v),
            LengthPctAuto::Percent(p) => Some(p * basis),
            LengthPctAuto::Calc { px, pct } => Some(px + pct * basis),
            LengthPctAuto::Expr(e) => Some(e.resolve(basis)),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Display {
    None,
    #[default]
    Inline,
    Block,
    InlineBlock,
    Flex,
    InlineFlex,
    Grid,
    InlineGrid,
    /// The element makes no box; its children take its place.
    Contents,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BorderStyle {
    #[default]
    None,
    Solid,
    Dashed,
    Dotted,
    Double,
    Hidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FlexDirection {
    #[default]
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

/// `align-items`, `align-self`, `justify-items`, `justify-self`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AlignItems {
    #[default]
    Normal,
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
    Stretch,
}

/// `justify-content`, `align-content`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContentAlign {
    #[default]
    Normal,
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackBreadth {
    Auto,
    Px(f32),
    Percent(f32),
    Fr(f32),
    MinContent,
    MaxContent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrackSize {
    Breadth(TrackBreadth),
    MinMax(TrackBreadth, TrackBreadth),
    FitContent(LengthPct),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RepeatCount {
    Count(u16),
    AutoFill,
    AutoFit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TrackListItem {
    Single(TrackSize),
    Repeat(RepeatCount, Vec<TrackSize>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridAutoFlow {
    #[default]
    Row,
    Column,
    RowDense,
    ColumnDense,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridLine {
    #[default]
    Auto,
    /// 1-based; negative counts from the end.
    Line(i16),
    Span(u16),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GridPlacement {
    pub start: GridLine,
    pub end: GridLine,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Clip,
    Scroll,
    Auto,
}

impl Overflow {
    /// Whether the box scrolls (shows or may show a scrollbar and takes wheel input).
    pub fn scrolls(&self) -> bool {
        matches!(self, Overflow::Scroll | Overflow::Auto)
    }
    pub fn clips(&self) -> bool {
        !matches!(self, Overflow::Visible)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorStop {
    pub color: Color,
    /// Position along the gradient line: `Percent` (0..=1) or px, resolved at paint
    /// against the line length; `None` = spread evenly (CSS rule).
    pub pos: Option<LengthPct>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RadialShape {
    Circle,
    #[default]
    Ellipse,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BgImage {
    /// `angle` in radians, CSS convention (0 = towards the top, π/2 = towards the right).
    Linear {
        angle: f32,
        stops: Vec<ColorStop>,
        repeating: bool,
    },
    Radial {
        shape: RadialShape,
        at: (LengthPct, LengthPct),
        stops: Vec<ColorStop>,
        repeating: bool,
    },
    Url(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BgSize {
    #[default]
    Auto,
    Cover,
    Contain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxShadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
    pub inset: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum LineHeight {
    #[default]
    Normal,
    /// Multiple of the font size.
    Number(f32),
    Px(f32),
}

impl LineHeight {
    /// Line height in px; `normal` is 1.2 × font size.
    pub fn resolve(&self, font_size: f32) -> f32 {
        match *self {
            LineHeight::Normal => font_size * 1.2,
            LineHeight::Number(n) => n * font_size,
            LineHeight::Px(px) => px,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WhiteSpace {
    #[default]
    Normal,
    NoWrap,
    Pre,
    PreWrap,
    PreLine,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextOverflow {
    #[default]
    Clip,
    Ellipsis,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextTransform {
    #[default]
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverflowWrap {
    #[default]
    Normal,
    Anywhere,
    BreakWord,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextDecorationLine {
    pub underline: bool,
    pub overline: bool,
    pub line_through: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PointerEvents {
    #[default]
    Auto,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UserSelect {
    #[default]
    Auto,
    None,
    Text,
    All,
}

/// `app-region` (Electron's `-webkit-app-region`): parts of the window that drag it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AppRegion {
    /// Inherit the decision from the nearest ancestor that sets one.
    #[default]
    None,
    Drag,
    NoDrag,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollbarWidth {
    #[default]
    Auto,
    Thin,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformOp {
    Translate(LengthPct, LengthPct),
    Scale(f32, f32),
    /// Radians.
    Rotate(f32),
    /// Radians.
    Skew(f32, f32),
    Matrix([f32; 6]),
}

/// A property that transitions and keyframes can animate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropertyId {
    Opacity,
    Color,
    BackgroundColor,
    BackgroundImage,
    BorderColor,
    BorderWidth,
    BorderRadius,
    OutlineColor,
    OutlineWidth,
    OutlineOffset,
    BoxShadow,
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    Top,
    Right,
    Bottom,
    Left,
    Margin,
    Padding,
    Gap,
    FlexGrow,
    FlexShrink,
    FlexBasis,
    Transform,
    TransformOrigin,
    Filter,
    BackdropFilter,
    FontSize,
    FontWeight,
    LetterSpacing,
    LineHeight,
    Visibility,
    ZIndex,
    GridTemplateColumns,
    GridTemplateRows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransitionProperty {
    All,
    Prop(PropertyId),
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub property: TransitionProperty,
    /// Seconds. Ignored when `easing` is a spring (the spring settles on its own).
    pub duration: f32,
    pub delay: f32,
    pub easing: Easing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AnimationDirection {
    #[default]
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FillMode {
    #[default]
    None,
    Forwards,
    Backwards,
    Both,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub name: String,
    /// Seconds.
    pub duration: f32,
    pub delay: f32,
    pub easing: Easing,
    /// `f32::INFINITY` for `infinite`.
    pub iterations: f32,
    pub direction: AnimationDirection,
    pub fill_mode: FillMode,
    pub running: bool,
}

/// Every computed value of one element (or pseudo-element).
#[derive(Clone, Debug, PartialEq)]
pub struct ComputedStyle {
    // Box
    pub display: Display,
    pub position: Position,
    pub box_sizing: BoxSizing,
    pub inset: Edges<LengthPctAuto>,
    pub width: LengthPctAuto,
    pub height: LengthPctAuto,
    pub min_width: LengthPctAuto,
    pub min_height: LengthPctAuto,
    /// `Auto` = `none`.
    pub max_width: LengthPctAuto,
    pub max_height: LengthPctAuto,
    pub aspect_ratio: Option<f32>,
    pub margin: Edges<LengthPctAuto>,
    pub padding: Edges<LengthPct>,
    pub border_width: Edges<f32>,
    pub border_style: Edges<BorderStyle>,
    pub border_color: Edges<Color>,
    /// Top-left, top-right, bottom-right, bottom-left.
    pub border_radius: [LengthPct; 4],
    pub outline_width: f32,
    pub outline_style: BorderStyle,
    pub outline_color: Color,
    pub outline_offset: f32,

    // Flex and grid
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub justify_content: ContentAlign,
    pub align_content: ContentAlign,
    pub align_items: AlignItems,
    /// `None` = `auto`.
    pub align_self: Option<AlignItems>,
    pub justify_items: AlignItems,
    pub justify_self: Option<AlignItems>,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: LengthPctAuto,
    pub row_gap: LengthPct,
    pub column_gap: LengthPct,
    pub order: i32,
    pub grid_template_columns: Vec<TrackListItem>,
    pub grid_template_rows: Vec<TrackListItem>,
    pub grid_auto_columns: Vec<TrackSize>,
    pub grid_auto_rows: Vec<TrackSize>,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_column: GridPlacement,
    pub grid_row: GridPlacement,

    // Overflow and stacking
    pub overflow_x: Overflow,
    pub overflow_y: Overflow,
    pub scrollbar_width: ScrollbarWidth,
    /// (thumb, track).
    pub scrollbar_color: Option<(Color, Color)>,
    /// `None` = `auto`.
    pub z_index: Option<i32>,
    pub visibility: Visibility,
    pub opacity: f32,

    // Paint
    pub background_color: Color,
    pub background_image: Vec<BgImage>,
    pub background_size: BgSize,
    pub box_shadow: Vec<BoxShadow>,
    pub transform: Vec<TransformOp>,
    /// Default 50 % 50 %.
    pub transform_origin: (LengthPct, LengthPct),
    pub filter: Vec<Filter>,
    pub backdrop_filter: Vec<Filter>,
    pub mix_blend_mode: BlendMode,

    // Text (inherited)
    pub color: Color,
    pub font_family: Arc<Vec<String>>,
    /// px.
    pub font_size: f32,
    /// 100..=900.
    pub font_weight: u16,
    pub font_italic: bool,
    pub line_height: LineHeight,
    pub letter_spacing: f32,
    pub text_align: TextAlign,
    pub white_space: WhiteSpace,
    pub overflow_wrap: OverflowWrap,
    pub text_transform: TextTransform,
    pub tabular_nums: bool,
    pub caret_color: Option<Color>,
    // Text (not inherited)
    pub text_overflow: TextOverflow,
    pub line_clamp: Option<u32>,
    pub text_decoration_line: TextDecorationLine,
    /// `None` = `currentColor`.
    pub text_decoration_color: Option<Color>,

    // Interaction
    pub cursor: Cursor,
    pub pointer_events: PointerEvents,
    pub user_select: UserSelect,
    pub app_region: AppRegion,

    // Motion
    pub transitions: Vec<Transition>,
    pub animations: Vec<Animation>,

    /// `content` of `::before` / `::after`; `None` = no box.
    pub content: Option<String>,
    /// Custom properties (`--name` → token text), inherited.
    pub custom: Arc<HashMap<String, String>>,
}

impl Default for ComputedStyle {
    /// CSS initial values.
    fn default() -> Self {
        ComputedStyle {
            display: Display::Inline,
            position: Position::Static,
            box_sizing: BoxSizing::ContentBox,
            inset: Edges::all(LengthPctAuto::Auto),
            width: LengthPctAuto::Auto,
            height: LengthPctAuto::Auto,
            min_width: LengthPctAuto::Auto,
            min_height: LengthPctAuto::Auto,
            max_width: LengthPctAuto::Auto,
            max_height: LengthPctAuto::Auto,
            aspect_ratio: None,
            margin: Edges::all(LengthPctAuto::Px(0.0)),
            padding: Edges::all(LengthPct::Px(0.0)),
            border_width: Edges::all(0.0),
            border_style: Edges::all(BorderStyle::None),
            border_color: Edges::all(Color::BLACK),
            border_radius: [LengthPct::Px(0.0); 4],
            outline_width: 0.0,
            outline_style: BorderStyle::None,
            outline_color: Color::BLACK,
            outline_offset: 0.0,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            justify_content: ContentAlign::Normal,
            align_content: ContentAlign::Normal,
            align_items: AlignItems::Normal,
            align_self: None,
            justify_items: AlignItems::Normal,
            justify_self: None,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: LengthPctAuto::Auto,
            row_gap: LengthPct::Px(0.0),
            column_gap: LengthPct::Px(0.0),
            order: 0,
            grid_template_columns: Vec::new(),
            grid_template_rows: Vec::new(),
            grid_auto_columns: Vec::new(),
            grid_auto_rows: Vec::new(),
            grid_auto_flow: GridAutoFlow::Row,
            grid_column: GridPlacement::default(),
            grid_row: GridPlacement::default(),
            overflow_x: Overflow::Visible,
            overflow_y: Overflow::Visible,
            scrollbar_width: ScrollbarWidth::Auto,
            scrollbar_color: None,
            z_index: None,
            visibility: Visibility::Visible,
            opacity: 1.0,
            background_color: Color::TRANSPARENT,
            background_image: Vec::new(),
            background_size: BgSize::Auto,
            box_shadow: Vec::new(),
            transform: Vec::new(),
            transform_origin: (LengthPct::Percent(0.5), LengthPct::Percent(0.5)),
            filter: Vec::new(),
            backdrop_filter: Vec::new(),
            mix_blend_mode: BlendMode::Normal,
            color: Color::BLACK,
            font_family: Arc::new(vec!["system-ui".to_string()]),
            font_size: 16.0,
            font_weight: 400,
            font_italic: false,
            line_height: LineHeight::Normal,
            letter_spacing: 0.0,
            text_align: TextAlign::Start,
            white_space: WhiteSpace::Normal,
            overflow_wrap: OverflowWrap::Normal,
            text_transform: TextTransform::None,
            tabular_nums: false,
            caret_color: None,
            text_overflow: TextOverflow::Clip,
            line_clamp: None,
            text_decoration_line: TextDecorationLine::default(),
            text_decoration_color: None,
            cursor: Cursor::Default,
            pointer_events: PointerEvents::Auto,
            user_select: UserSelect::Auto,
            app_region: AppRegion::None,
            transitions: Vec::new(),
            animations: Vec::new(),
            content: None,
            custom: Arc::new(HashMap::new()),
        }
    }
}
