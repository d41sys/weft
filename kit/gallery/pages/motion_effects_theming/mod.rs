//! The pages of Scrolling, Motion, Theming, Behaviour and Effects: one doc page per catalog entry of these groups. Only this directory
//! and `kit/scripts/motion_effects_theming-*.weft` (with their goldens) are edited by the agent of these groups.

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;

/// The demo models of these pages: `App::motion_effects_theming`. A page binds a part to one with
/// `|s: &mut App| &mut s.motion_effects_theming.<field>`.
#[derive(Default)]
pub struct State {}

/// The doc page of the entry `id`, or `None` while it is not built (the shell shows the
/// "not built yet" page).
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let _ = (id, &s.motion_effects_theming, cx);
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
