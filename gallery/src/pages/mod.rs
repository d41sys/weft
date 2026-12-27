//! The gallery's pages. A directory holds the pages that were written together and share their demo
//! models; the group of the sidebar a page is listed in is the catalog's alone, so a page moves to
//! another group by its entry. Each directory has a `mod.rs` with its `State` (a field of `App`),
//! `page` (the doc page of one of its entries, `None` for an id it does not own), `overlays`,
//! `shortcuts` and `setup`; this module asks them in turn and knows no page itself.

pub mod engine;
pub mod forms_data;
pub mod foundation_layout;
pub mod library;
pub mod modules_blocks;
pub mod motion_effects_theming;
pub mod nav_overlay_status;

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;
use crate::catalog::Entry;

/// The page of `entry`: the first of the directories that has it. Every entry has one
/// (`every_entry_has_a_page`).
pub fn page(entry: &'static Entry, s: &App, cx: &Cx) -> El<App> {
    let id = entry.id;
    [
        foundation_layout::page,
        nav_overlay_status::page,
        motion_effects_theming::page,
        forms_data::page,
        modules_blocks::page,
        library::page,
        engine::page,
    ]
    .into_iter()
    .find_map(|page| page(id, s, cx))
    .unwrap_or_else(|| panic!("catalog entry `{id}` has no page"))
}

/// What `entry`'s page puts over the window (dialogs, sheets, toasts), as children of the root.
/// The pages of the engine put what they open beside what opens it.
pub fn overlays(entry: &'static Entry, s: &App, cx: &Cx) -> Vec<El<App>> {
    [
        foundation_layout::overlays,
        nav_overlay_status::overlays,
        motion_effects_theming::overlays,
        forms_data::overlays,
        modules_blocks::overlays,
        library::overlays,
    ]
    .into_iter()
    .flat_map(|over| over(entry.id, s, cx))
    .collect()
}

/// The window's shortcuts, with each directory's added.
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    let keys = foundation_layout::shortcuts(keys);
    let keys = nav_overlay_status::shortcuts(keys);
    let keys = motion_effects_theming::shortcuts(keys);
    let keys = forms_data::shortcuts(keys);
    let keys = modules_blocks::shortcuts(keys);
    engine::shortcuts(keys)
}

/// The runtime's hooks each directory sets (find, recording, files), once at start; `online`
/// lets the pages that can reach the network do so (see `main.rs`).
pub fn setup(rt: &mut Runtime<App>, online: bool) {
    foundation_layout::setup(rt);
    nav_overlay_status::setup(rt);
    motion_effects_theming::setup(rt);
    forms_data::setup(rt);
    modules_blocks::setup(rt, online);
    engine::setup(rt);
    // The runtime has one handler for the file panels of every page.
    rt.on_file_choice(|s: &mut App, _, choice| {
        if !forms_data::file_chosen(s, choice) {
            engine::file_chosen(s, choice);
        }
    });
}
