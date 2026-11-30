//! weft-style: CSS for weft. Parses sheets (tokenizer: `cssparser`), matches
//! selectors, runs the cascade and produces a `ComputedStyle` per element.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file and in `computed.rs`. Implementation lives in private modules:
//! `value` (units, calc, easing), `calc` (`min()`/`max()` kept until layout
//! when they mix `%` with other units), `color`, `props_*` (property parsers),
//! `decl` (declarations, `var()`), `selector`, `media`, `sheet` (rules and
//! at-rules), `engine` (cascade), `animate`, `serialize`.

mod animate;
mod calc;
mod color;
mod computed;
mod decl;
mod engine;
mod media;
mod props_box;
mod props_paint;
mod props_text;
mod selector;
mod serialize;
mod sheet;
mod value;

pub use calc::CalcId;
pub use computed::*;
pub use engine::parse_inline;

use weft_base::{Size, ThemeMode};

/// Dynamic element state that selectors such as `:hover` read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ElementState(pub u16);

impl ElementState {
    pub const HOVER: ElementState = ElementState(1 << 0);
    pub const ACTIVE: ElementState = ElementState(1 << 1);
    pub const FOCUS: ElementState = ElementState(1 << 2);
    pub const FOCUS_VISIBLE: ElementState = ElementState(1 << 3);
    pub const FOCUS_WITHIN: ElementState = ElementState(1 << 4);
    pub const DISABLED: ElementState = ElementState(1 << 5);
    pub const CHECKED: ElementState = ElementState(1 << 6);
    /// `:placeholder-shown` (an empty input that has a placeholder).
    pub const PLACEHOLDER_SHOWN: ElementState = ElementState(1 << 7);
    /// The window is not key; matches `:window-inactive`.
    pub const WINDOW_INACTIVE: ElementState = ElementState(1 << 8);

    pub fn contains(self, o: ElementState) -> bool {
        self.0 & o.0 == o.0
    }
    pub fn set(&mut self, o: ElementState, on: bool) {
        if on { self.0 |= o.0 } else { self.0 &= !o.0 }
    }
}

impl std::ops::BitOr for ElementState {
    type Output = ElementState;
    fn bitor(self, o: ElementState) -> ElementState {
        ElementState(self.0 | o.0)
    }
}

/// What the matcher needs to know about an element. `weft-ui` implements it
/// on a cheap `Copy` handle into its tree.
pub trait StyleElement: Copy {
    /// Lower-case tag name (`div`).
    fn local_name(&self) -> &str;
    fn id(&self) -> Option<&str>;
    fn has_class(&self, class: &str) -> bool;
    fn attr(&self, name: &str) -> Option<&str>;
    fn parent_element(&self) -> Option<Self>;
    fn prev_sibling_element(&self) -> Option<Self>;
    fn next_sibling_element(&self) -> Option<Self>;
    /// Whether it has any child element or non-empty text (for `:empty`).
    fn has_children(&self) -> bool;
    fn state(&self) -> ElementState;
    /// First child element, for `:has()` descendant checks. Without it `:has(x)`
    /// and `:has(> x)` never match (sibling forms `:has(+ x)` / `:has(~ x)` still work).
    fn first_child_element(&self) -> Option<Self> {
        None
    }
    /// Whitespace-separated class names (the `class` attribute); rule matching
    /// reads it to find class-keyed rules. Override when classes are stored apart.
    fn class_list(&self) -> Option<&str> {
        self.attr("class")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PseudoElement {
    Before,
    After,
    Placeholder,
    Selection,
}

/// Environment that `@media`, `light-dark()` and viewport units read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StyleContext {
    pub viewport: Size,
    pub theme: ThemeMode,
    /// px; `rem` resolves against it.
    pub root_font_size: f32,
    pub reduce_motion: bool,
}

impl Default for StyleContext {
    fn default() -> Self {
        StyleContext {
            viewport: Size::new(800.0, 600.0),
            theme: ThemeMode::Dark,
            root_font_size: 16.0,
            reduce_motion: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetId(pub u32);

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub sheet: String,
    /// 1-based.
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// Parsed declarations of one rule, one `style=""` attribute or one keyframe.
#[derive(Clone, Debug, Default)]
pub struct DeclarationBlock {
    pub(crate) decls: std::sync::Arc<Vec<decl::Decl>>,
}

/// A parsed selector list (`a.b > c, d:hover`), for queries.
#[derive(Clone, Debug)]
pub struct SelectorList {
    pub(crate) set: selector::SelectorSet,
}

impl SelectorList {
    pub fn parse(text: &str) -> Result<SelectorList, String> {
        selector::SelectorSet::parse_str(text).map(|set| SelectorList { set })
    }
    pub fn matches<E: StyleElement>(&self, el: &E) -> bool {
        self.set.matches(el)
    }
}

#[derive(Clone, Debug)]
pub struct Keyframe {
    /// 0..=1.
    pub offset: f32,
    /// `animation-timing-function` set inside the keyframe.
    pub easing: Option<weft_base::Easing>,
    pub block: DeclarationBlock,
}

#[derive(Clone, Debug)]
pub struct Keyframes {
    pub name: String,
    /// Sorted by offset.
    pub frames: Vec<Keyframe>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FontSource {
    /// Path or URL text exactly as written in `url(...)`.
    Url(String),
    Local(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontFace {
    pub family: String,
    pub src: Vec<FontSource>,
    /// Inclusive range (a variable font may cover 100..=900).
    pub weight: (u16, u16),
    pub italic: bool,
}

/// One rule that matched an element, for inspectors.
#[derive(Clone, Debug)]
pub struct MatchedRule {
    pub sheet: String,
    pub selector: String,
    /// (ids, classes/attributes/pseudo-classes, types).
    pub specificity: (u32, u32, u32),
    pub layer: Option<String>,
    pub declarations: Vec<(String, String, bool)>,
}

/// All sheets, in cascade order, plus the built-in user-agent sheet.
pub struct StyleEngine {
    pub(crate) ua: engine::SheetEntry,
    pub(crate) sheets: Vec<engine::SheetEntry>,
    pub(crate) next_id: u32,
    pub(crate) generation: u64,
    pub(crate) index: engine::Index,
}

impl Default for StyleEngine {
    fn default() -> Self {
        StyleEngine::new()
    }
}

impl PropertyId {
    pub const ALL: &'static [PropertyId] = &[
        PropertyId::Opacity,
        PropertyId::Color,
        PropertyId::BackgroundColor,
        PropertyId::BackgroundImage,
        PropertyId::BorderColor,
        PropertyId::BorderWidth,
        PropertyId::BorderRadius,
        PropertyId::OutlineColor,
        PropertyId::OutlineWidth,
        PropertyId::OutlineOffset,
        PropertyId::BoxShadow,
        PropertyId::Width,
        PropertyId::Height,
        PropertyId::MinWidth,
        PropertyId::MinHeight,
        PropertyId::MaxWidth,
        PropertyId::MaxHeight,
        PropertyId::Top,
        PropertyId::Right,
        PropertyId::Bottom,
        PropertyId::Left,
        PropertyId::Margin,
        PropertyId::Padding,
        PropertyId::Gap,
        PropertyId::FlexGrow,
        PropertyId::FlexShrink,
        PropertyId::FlexBasis,
        PropertyId::Transform,
        PropertyId::TransformOrigin,
        PropertyId::Filter,
        PropertyId::BackdropFilter,
        PropertyId::FontSize,
        PropertyId::FontWeight,
        PropertyId::LetterSpacing,
        PropertyId::LineHeight,
        PropertyId::Visibility,
        PropertyId::ZIndex,
        PropertyId::GridTemplateColumns,
        PropertyId::GridTemplateRows,
    ];
}
