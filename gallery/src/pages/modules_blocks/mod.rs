//! The pages of the larger parts, those made of several others: chat and agents, editors and maps,
//! the shell of an app, and the bands and screens of a site. Their scripts are
//! `gallery/scripts/modules_blocks-*.weft`.

mod modules_a;
mod modules_b;

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;

/// The demo models of these pages: `App::modules_blocks`. A page binds a part to one with
/// `|s: &mut App| &mut s.modules_blocks.<field>`.
#[derive(Default)]
pub struct State {
    pub modules_a: modules_a::ModulesAState,
    pub modules_b: modules_b::ModulesBState,
}

/// The doc page of the entry `id`, or `None` if `id` is not one of this directory's entries.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    if let Some(e) = modules_a::page(id, s, cx) {
        return Some(e);
    }
    if let Some(e) = modules_b::page(id, s, cx) {
        return Some(e);
    }
    None
}

/// What the page of `id` puts over the window: dialogs, sheets, toasts.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    modules_a::overlays(id, s, cx)
}

/// Adds these pages' shortcuts.
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    modules_a::shortcuts(keys)
}

/// Sets the runtime's hooks these pages need: online, the Map page fetches its tiles.
pub fn setup(rt: &mut Runtime<App>, online: bool) {
    if online {
        modules_a::go_online(rt);
    }
}
