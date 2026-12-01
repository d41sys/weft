//! The person's settings the page can see: its media queries (the colour scheme, the wish for
//! less motion), read now and watched for a change.

use std::rc::Rc;

use web_sys::{Event, MediaQueryList};

use super::{Listener, window};
use crate::browser::{DARK_QUERY, Media, REDUCED_MOTION_QUERY};

fn query(q: &str) -> Option<MediaQueryList> {
    window().match_media(q).ok().flatten()
}

/// What the media queries hold now.
pub(crate) fn read() -> Media {
    Media::read(|q| query(q).is_some_and(|m| m.matches()))
}

/// Calls `changed` when a query changes; the listeners end when they are dropped.
pub(crate) fn watch(changed: Rc<dyn Fn()>) -> Vec<Listener> {
    [DARK_QUERY, REDUCED_MOTION_QUERY]
        .into_iter()
        .filter_map(query)
        .map(|list| {
            let changed = Rc::clone(&changed);
            Listener::new(&list.into(), "change", false, move |_: Event| changed())
        })
        .collect()
}
