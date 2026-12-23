//! The pages of the kit's `storefront`: what a shop and a product page need: prices, cards,
//! receipts, reviews.

mod ai;
mod page_blocks;
mod pay;
mod shop;
mod voices;

use weft::{Cx, El};
use weft_kit::Money;

use crate::App;
use crate::doc::{DocPage, Example};

/// The demo models of these pages.
#[derive(Default)]
pub struct State {
    voices: voices::State,
    shop: shop::State,
    pay: pay::State,
    page: page_blocks::State,
    ai: ai::State,
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.storefront
}

fn money() -> Money {
    Money::new("$")
}

/// A page of one or more examples.
fn page_of(id: &str, s: &App, cx: &Cx, examples: Vec<Example>) -> El<App> {
    examples
        .into_iter()
        .fold(DocPage::of(id), DocPage::example)
        .build(s, cx)
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let examples = voices::examples(id, s, cx)
        .or_else(|| shop::examples(id, s, cx))
        .or_else(|| pay::examples(id, s, cx))
        .or_else(|| page_blocks::examples(id, s, cx))
        .or_else(|| ai::examples(id, s, cx))?;
    Some(page_of(id, s, cx, examples))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}
