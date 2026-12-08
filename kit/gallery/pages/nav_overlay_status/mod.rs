//! The pages of Navigation, Overlays, Status \& feedback and Identity: one doc page per catalog entry of these groups. Only this directory
//! and `kit/scripts/nav_overlay_status-*.weft` (with their goldens) are edited by the agent of these groups.

mod navigation;

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;

/// The demo models of these pages: `App::nav_overlay_status`. A page binds a part to one with
/// `|s: &mut App| &mut s.nav_overlay_status.<field>`.
#[derive(Default)]
pub struct State {
    pub navigation: navigation::NavigationState,
}

/// The doc page of the entry `id`, or `None` while it is not built (the shell shows the
/// "not built yet" page).
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let _ = (id, &s.nav_overlay_status, cx);
    if let Some(e) = navigation::page(id, s, cx) {
        return Some(e);
    }
    None
}

/// What the page of `id` puts over the window: dialogs, sheets, toasts.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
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
