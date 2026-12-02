//! The person's settings the page can see: its media queries (the colour scheme, the wish for
//! less motion), read now and watched for a change.

use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Event, MediaQueryList};

use super::{Listener, window};
use crate::browser::{
    CONTRAST_QUERY, DARK_QUERY, Media, REDUCED_MOTION_QUERY, TRANSPARENCY_QUERY, WIDE_GAMUT_QUERY,
};
use crate::settings::SystemSettings;

fn query(q: &str) -> Option<MediaQueryList> {
    window().match_media(q).ok().flatten()
}

/// What the media queries hold now.
pub(crate) fn read() -> Media {
    Media::read(|q| query(q).is_some_and(|m| m.matches()))
}

/// Calls `changed` when a query changes; the listeners end when they are dropped.
pub(crate) fn watch(changed: Rc<dyn Fn()>) -> Vec<Listener> {
    [
        DARK_QUERY,
        REDUCED_MOTION_QUERY,
        CONTRAST_QUERY,
        TRANSPARENCY_QUERY,
        WIDE_GAMUT_QUERY,
    ]
    .into_iter()
    .filter_map(query)
    .map(|list| {
        let changed = Rc::clone(&changed);
        Listener::new(&list.into(), "change", false, move |_: Event| changed())
    })
    // The person changed the languages of the browser.
    .chain(std::iter::once({
        let changed = Rc::clone(&changed);
        Listener::new(
            &window().into(),
            "languagechange",
            false,
            move |_: Event| changed(),
        )
    }))
    .collect()
}

/// The languages the browser says the person prefers (`navigator.languages`), most wanted first.
pub(crate) fn languages() -> Vec<String> {
    window()
        .navigator()
        .languages()
        .iter()
        .filter_map(|l| l.as_string())
        .collect()
}

/// The accent colour the browser says (`AccentColor`, which the page's own colours cannot
/// overrule), as the computed colour of an element that has it. `None` when the browser does
/// not know the keyword: the element then keeps the colour it had.
fn accent() -> Option<String> {
    const UNSET: &str = "rgb(1, 2, 3)";
    let doc = super::document()?;
    let body = doc.body()?;
    let probe = doc.create_element("div").ok()?;
    let style = probe.dyn_ref::<web_sys::HtmlElement>()?.style();
    style.set_property("color", UNSET).ok()?;
    style.set_property("color", "AccentColor").ok()?;
    body.append_child(&probe).ok()?;
    let color = window()
        .get_computed_style(&probe)
        .ok()
        .flatten()
        .and_then(|c| c.get_property_value("color").ok());
    let _ = body.remove_child(&probe);
    color.filter(|c| c != UNSET)
}

/// The root element's font size in px: larger than 16 when the person asked the browser for
/// larger text.
fn root_font_px() -> Option<f32> {
    let root = super::document()?.document_element()?;
    let size = window()
        .get_computed_style(&root)
        .ok()
        .flatten()?
        .get_property_value("font-size")
        .ok()?;
    size.trim().strip_suffix("px")?.parse().ok()
}

/// What the page can see of the system's settings.
pub(crate) fn settings() -> SystemSettings {
    read().settings(root_font_px(), accent().as_deref())
}
