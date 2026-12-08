//! The pages of Navigation, Overlays, Status \& feedback and Identity: one doc page per catalog entry of these groups. Only this directory
//! and `kit/scripts/nav_overlay_status-*.weft` (with their goldens) are edited by the agent of these groups.

mod overlays_status;

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;

/// The demo models of these pages: `App::nav_overlay_status`. A page binds a part to one with
/// `|s: &mut App| &mut s.nav_overlay_status.<field>`.
#[derive(Default)]
pub struct State {
    pub overlays_status: overlays_status::State,
}

/// The doc page of the entry `id`, or `None` while it is not built (the shell shows the
/// "not built yet" page).
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    if let Some(page) = overlays_status::page(id, s, cx) {
        return Some(page);
    }
    let _ = (id, &s.nav_overlay_status, cx);
    None
}

/// What the page of `id` puts over the window: dialogs, sheets, toasts.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    let mine = overlays_status::overlays(id, s, cx);
    if !mine.is_empty() {
        return mine;
    }
    let _ = (id, s, cx);
    Vec::new()
}

/// Adds these pages' shortcuts.
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    keys
}

/// Sets the runtime's hooks these pages need.
pub fn setup(rt: &mut Runtime<App>) {
    let _ = rt;
}
