//! The pages of Form controls and Data: one doc page per catalog entry of these groups. Only this directory
//! and `gallery/scripts/forms_data-*.weft` (with their goldens) are edited by the agent of these groups.

mod data;
mod forms;

use weft::{Cx, El, FileChoice, Runtime, Shortcuts};

use crate::App;

/// The demo models of these pages: `App::forms_data`. A page binds a part to one with
/// `|s: &mut App| &mut s.forms_data.<field>`.
#[derive(Default)]
pub struct State {
    pub forms: forms::FormsState,
    pub data: data::DataState,
}

/// The doc page of the entry `id`, or `None` if `id` is not one of this directory's entries.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    if let Some(e) = forms::page(id, s, cx) {
        return Some(e);
    }
    if let Some(e) = data::page(id, s, cx) {
        return Some(e);
    }
    let _ = (id, &s.forms_data, cx);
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

/// Takes the answer of a file panel these pages opened; `false` for another's.
pub fn file_chosen(s: &mut App, choice: &FileChoice) -> bool {
    forms::file_chosen(s, choice)
}
