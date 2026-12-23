//! The pages of the kit's `masked`: fields that shape what is typed: cards, phone numbers, account numbers, tokens.

use weft::{Cx, El};

use crate::App;

/// The demo models of these pages.
#[derive(Default)]
pub struct State {}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(_id: &str, _s: &App, _cx: &Cx) -> Option<El<App>> {
    None
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}
