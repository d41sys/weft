//! The pages of Modules and Blocks: one doc page per catalog entry of these groups. Only this directory
//! and `kit/scripts/modules_blocks-*.weft` (with their goldens) are edited by the agent of these groups.

mod modules_a;

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;

/// The demo models of these pages: `App::modules_blocks`. A page binds a part to one with
/// `|s: &mut App| &mut s.modules_blocks.<field>`.
#[derive(Default)]
pub struct State {
    pub modules_a: modules_a::ModulesAState,
}

/// The doc page of the entry `id`, or `None` while it is not built (the shell shows the
/// "not built yet" page).
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    if let Some(e) = modules_a::page(id, s, cx) {
        return Some(e);
    }
    let _ = (id, &s.modules_blocks, cx);
    None
}

/// What the page of `id` puts over the window: dialogs, sheets, toasts.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    let mut out = Vec::new();
    out.extend(modules_a::overlays(id, s, cx));
    let _ = (id, s, cx);
    out
}

/// Adds these pages' shortcuts.
#[allow(clippy::let_and_return)]
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    let keys = modules_a::shortcuts(keys);
    keys
}

/// Sets the runtime's hooks these pages need.
pub fn setup(rt: &mut Runtime<App>) {
    let _ = rt;
}
