//! The pages of Layout (Flex, Grid, SplitView, Line, Mask, Section, AspectRatio, Page, Grip)
//! and Surfaces (Card, Background, Fade, Banner, Book, Accordion, Collapsible).

mod boxes;
mod surfaces;

use weft::{Cx, El};
use weft_kit::{BookModel, Card, CardStyle, FxPointer, SplitModel, Text, TextInk, TypeSize};

use crate::App;

/// The entries these pages document.
pub const IDS: [&str; 16] = [
    "flex",
    "grid",
    "split-view",
    "line",
    "mask",
    "section",
    "aspect-ratio",
    "page",
    "grip",
    "card",
    "background",
    "fade",
    "banner",
    "book",
    "accordion",
    "collapsible",
];

/// The demo models of the Layout and Surfaces pages: `App::foundation_layout.layout`.
pub struct State {
    /// Flex: the axis, the horizontal and vertical placement, and the width of the responsive box.
    pub flex_axis: usize,
    pub flex_horizontal: usize,
    pub flex_vertical: usize,
    pub flex_width: usize,
    /// Grid: the width the fitting grid has.
    pub grid_width: usize,
    /// SplitView: the pixel split, the nested ratios, the split that folds and how wide it is.
    pub split: SplitModel,
    pub split_ratio: f32,
    pub split_inner: f32,
    pub split_fold: SplitModel,
    pub split_narrow: bool,
    /// Mask: where the pointer is over the mask that follows it.
    pub mask_pointer: FxPointer,
    /// Section: the layout shown.
    pub section_layout: usize,
    /// AspectRatio: the ratio shown.
    pub aspect: usize,
    /// Page: what its toolbar did last.
    pub page_note: String,
    /// Card: presses of the pressable card, and the chosen plan.
    pub card_presses: u32,
    pub card_plan: usize,
    /// Background: whether the layers are masked.
    pub background_masked: bool,
    /// Fade: the edge it sits on.
    pub fade_edge: usize,
    /// Banner: whether the dismissible banner is closed, and what it did last.
    pub banner_closed: bool,
    pub banner_note: String,
    /// Book: the open spread.
    pub book: BookModel,
    /// Accordion: the open items of the free and of the one-at-a-time accordion.
    pub accordion_open: Vec<String>,
    pub accordion_single: Vec<String>,
    /// Collapsible: which of its examples are open.
    pub collapsible_basic: bool,
    pub collapsible_rich: bool,
    pub collapsible_bare: bool,
    pub disclosure_open: bool,
    pub disclosure_small: [bool; 2],
}

impl Default for State {
    fn default() -> State {
        State {
            flex_axis: 0,
            flex_horizontal: 0,
            flex_vertical: 1,
            flex_width: 0,
            grid_width: 0,
            split: SplitModel::new(180.0).range(80.0, 360.0),
            split_ratio: 0.4,
            split_inner: 0.5,
            split_fold: SplitModel::new(200.0).range(120.0, 320.0),
            split_narrow: false,
            mask_pointer: FxPointer::new(),
            section_layout: 1,
            aspect: 0,
            page_note: String::new(),
            card_presses: 0,
            card_plan: 1,
            background_masked: true,
            fade_edge: 1,
            banner_closed: false,
            banner_note: String::new(),
            book: BookModel::new(),
            accordion_open: vec!["install".to_string()],
            accordion_single: Vec::new(),
            collapsible_basic: false,
            collapsible_rich: true,
            collapsible_bare: false,
            disclosure_open: false,
            disclosure_small: [true, false],
        }
    }
}

/// The page of `id`, one of [`IDS`].
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "flex" => boxes::flex(s, cx),
        "grid" => boxes::grid(s, cx),
        "split-view" => boxes::split_view(s, cx),
        "line" => boxes::line(s, cx),
        "mask" => boxes::mask(s, cx),
        "section" => boxes::section(s, cx),
        "aspect-ratio" => boxes::aspect_ratio(s, cx),
        "page" => boxes::page(s, cx),
        "grip" => boxes::grip(s, cx),
        "card" => surfaces::card(s, cx),
        "background" => surfaces::background(s, cx),
        "fade" => surfaces::fade(s, cx),
        "banner" => surfaces::banner(s, cx),
        "book" => surfaces::book(s, cx),
        "accordion" => surfaces::accordion(s, cx),
        "collapsible" => surfaces::collapsible(s, cx),
        _ => return None,
    })
}

/// A sunken block holding `words`: the stand-in child of the layout demos.
fn cell(cx: &Cx, words: &str) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(CardStyle::Sunken)
        .pad(t.spacing.s3)
        .child(Text::new(words).ink(TextInk::Muted).build(cx))
        .build(cx)
}

/// A line of small mono words keyed `key` that says what a demo is doing now; scripts read it.
fn readout(cx: &Cx, key: &str, words: impl Into<String>) -> El<App> {
    Text::new(words)
        .size(TypeSize::Xs)
        .ink(TextInk::Muted)
        .mono(true)
        .build(cx)
        .key(key.to_string())
}

/// The state of these pages in the app's state.
fn st(s: &mut App) -> &mut State {
    &mut s.foundation_layout.layout
}
