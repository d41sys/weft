//! The pages of Basics, Layout, Surfaces and Content: one doc page per catalog entry of these
//! groups. Only this directory and `kit/scripts/foundation_layout-*.weft` (with their goldens)
//! are edited by the agent of these groups.

mod basics;
mod content;
mod layout;

use weft::{Cx, El, Runtime, Shortcuts};
use weft_kit::{TokenGroup, TokenVariable};

use crate::App;

/// The demo models of these pages: `App::foundation_layout`. A page binds a part to one with
/// `|s: &mut App| &mut s.foundation_layout.<field>`.
pub struct State {
    /// Structure: whether the disclosure example is open.
    pub disclosure_open: bool,
    /// Icons: the filter of the icon grid.
    pub icon_query: String,
    /// Tokens: the design system shown, the variables and their filter, and what was done last.
    pub token_system: usize,
    pub tokens: Vec<TokenVariable>,
    pub token_filter: Option<TokenGroup>,
    pub token_note: String,
    /// Layout and Surfaces: the demo models of their pages.
    pub layout: layout::State,
    /// Content: the demo models of the Content pages.
    pub content: content::ContentState,
}

impl Default for State {
    fn default() -> State {
        State {
            disclosure_open: false,
            icon_query: String::new(),
            token_system: 1,
            tokens: vec![
                TokenVariable::new(
                    "color.surface.raised",
                    TokenGroup::Color,
                    "#FFFFFF",
                    "#18181B",
                    true,
                ),
                TokenVariable::new(
                    "color.accent.primary",
                    TokenGroup::Color,
                    "#15803D",
                    "#22C55E",
                    true,
                ),
                TokenVariable::new("radius.control", TokenGroup::Radius, "6 px", "6 px", false),
                TokenVariable::new("spacing.panel", TokenGroup::Spacing, "16 px", "16 px", true),
                TokenVariable::new("text.body.md", TokenGroup::Type, "14 px", "14 px", true),
            ],
            token_filter: None,
            token_note: String::new(),
            layout: layout::State::default(),
            content: content::ContentState::default(),
        }
    }
}

/// The doc page of the entry `id`, or `None` while it is not built (the shell shows the
/// "not built yet" page).
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "structure" => basics::structure(s, cx),
        "color" => basics::color(s, cx),
        "spacing" => basics::spacing(s, cx),
        "typography" => basics::typography(s, cx),
        "border" => basics::border(s, cx),
        "icons" => basics::icons(s, cx),
        "breakpoints" => basics::breakpoints(s, cx),
        "tokens" => basics::tokens(s, cx),
        id if layout::IDS.contains(&id) => return layout::page(id, s, cx),
        "heading" => content::heading(s, cx),
        "text" => content::text(s, cx),
        "block-quote" => content::block_quote(s, cx),
        "inline-code" => content::inline_code(s, cx),
        "kbd" => content::kbd(s, cx),
        "list" => content::list(s, cx),
        "table" => content::table(s, cx),
        "tree" => content::tree(s, cx),
        "tree-table" => content::tree_table(s, cx),
        "check-tree" => content::check_tree(s, cx),
        "description-list" => content::description_list(s, cx),
        "timeline" => content::timeline(s, cx),
        "note" => content::note(s, cx),
        "media" => content::media(s, cx),
        "media-players" => content::media_players(s, cx),
        "compare-image" => content::compare_image(s, cx),
        "image-zoom" => content::image_zoom(s, cx),
        "photo-viewer" => content::photo_viewer(s, cx),
        "logo" => content::logo(s, cx),
        "logo-cloud" => content::logo_cloud(s, cx),
        "og-card" => content::og_card(s, cx),
        "spoiler" => content::spoiler(s, cx),
        _ => return None,
    })
}

/// What the page of `id` puts over the window: dialogs, sheets, toasts.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    match id {
        "photo-viewer" => content::photo_viewer_overlay(s, cx),
        _ => Vec::new(),
    }
}

/// Adds these pages' shortcuts.
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    keys
}

/// Sets the runtime's hooks these pages need.
pub fn setup(rt: &mut Runtime<App>) {
    let _ = rt;
}
