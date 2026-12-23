//! The gallery's pages, one directory per group of directories of the catalog (see
//! `crate::catalog::Dir`). Each directory has a `mod.rs` with its `State` (a field of `App`),
//! `page` (the doc page of one of its entries, `None` for an id it does not own), `overlays`,
//! `shortcuts` and `setup`; this module dispatches to them by the entry's group and knows no
//! page itself.

pub mod engine;
pub mod forms_data;
pub mod foundation_layout;
pub mod library;
pub mod modules_blocks;
pub mod motion_effects_theming;
pub mod nav_overlay_status;

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;
use crate::catalog::{Dir, Entry};

/// The page of `entry`, from its directory. Every entry has one (`every_entry_has_a_page`).
pub fn page(entry: &'static Entry, s: &App, cx: &Cx) -> El<App> {
    let id = entry.id;
    match entry.group.dir() {
        Dir::FoundationLayout => foundation_layout::page(id, s, cx),
        Dir::NavOverlayStatus => nav_overlay_status::page(id, s, cx),
        Dir::MotionEffectsTheming => motion_effects_theming::page(id, s, cx),
        Dir::FormsData => forms_data::page(id, s, cx),
        Dir::ModulesBlocks => modules_blocks::page(id, s, cx),
        Dir::Engine => engine::page(id, s, cx),
    }
    .or_else(|| library::page(id, s, cx))
    .unwrap_or_else(|| panic!("catalog entry `{id}` has no page"))
}

/// What `entry`'s page puts over the window (dialogs, sheets, toasts), as children of the root.
pub fn overlays(entry: &'static Entry, s: &App, cx: &Cx) -> Vec<El<App>> {
    let id = entry.id;
    let mut over = match entry.group.dir() {
        Dir::FoundationLayout => foundation_layout::overlays(id, s, cx),
        Dir::NavOverlayStatus => nav_overlay_status::overlays(id, s, cx),
        Dir::MotionEffectsTheming => motion_effects_theming::overlays(id, s, cx),
        Dir::FormsData => forms_data::overlays(id, s, cx),
        Dir::ModulesBlocks => modules_blocks::overlays(id, s, cx),
        // These pages put what they open beside what opens it.
        Dir::Engine => Vec::new(),
    };
    over.extend(library::overlays(id, s, cx));
    over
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
