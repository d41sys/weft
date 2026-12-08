//! The gallery's pages, one directory per group of directories of the catalog (see
//! `crate::catalog::Dir`). Each directory has a `mod.rs` with its `State` (a field of `App`),
//! `page` (the doc page of one of its entries, or `None` while it is not built), `overlays`,
//! `shortcuts` and `setup`; this module dispatches to them by the entry's group and knows no
//! page itself.

pub mod forms_data;
pub mod foundation_layout;
pub mod modules_blocks;
pub mod motion_effects_theming;
pub mod nav_overlay_status;

use weft::{Cx, El, Runtime, Shortcuts};

use crate::App;
use crate::catalog::{Dir, Entry};

/// The page of `entry`: its directory's, or the "not built yet" page.
pub fn page(entry: &'static Entry, s: &App, cx: &Cx) -> El<App> {
    let id = entry.id;
    match entry.group.dir() {
        Dir::FoundationLayout => foundation_layout::page(id, s, cx),
        Dir::NavOverlayStatus => nav_overlay_status::page(id, s, cx),
        Dir::MotionEffectsTheming => motion_effects_theming::page(id, s, cx),
        Dir::FormsData => forms_data::page(id, s, cx),
        Dir::ModulesBlocks => modules_blocks::page(id, s, cx),
    }
    .unwrap_or_else(|| crate::doc::pending(entry, s, cx))
}

/// What `entry`'s page puts over the window (dialogs, sheets, toasts), as children of the root.
pub fn overlays(entry: &'static Entry, s: &App, cx: &Cx) -> Vec<El<App>> {
    let id = entry.id;
    match entry.group.dir() {
        Dir::FoundationLayout => foundation_layout::overlays(id, s, cx),
        Dir::NavOverlayStatus => nav_overlay_status::overlays(id, s, cx),
        Dir::MotionEffectsTheming => motion_effects_theming::overlays(id, s, cx),
        Dir::FormsData => forms_data::overlays(id, s, cx),
        Dir::ModulesBlocks => modules_blocks::overlays(id, s, cx),
    }
}

/// The window's shortcuts, with each directory's added.
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    let keys = foundation_layout::shortcuts(keys);
    let keys = nav_overlay_status::shortcuts(keys);
    let keys = motion_effects_theming::shortcuts(keys);
    let keys = forms_data::shortcuts(keys);
    modules_blocks::shortcuts(keys)
}

/// The runtime's hooks each directory sets (find, recording, files), once at start.
pub fn setup(rt: &mut Runtime<App>) {
    foundation_layout::setup(rt);
    nav_overlay_status::setup(rt);
    motion_effects_theming::setup(rt);
    forms_data::setup(rt);
    modules_blocks::setup(rt);
}

// The pages before the catalog: no longer linked from the shell, kept compiling so the group
// directories can copy their demos. They go once every group is ported.

mod legacy_helpers;
#[allow(unused_imports)]
pub use legacy_helpers::*;

#[allow(dead_code)]
mod actions;
#[allow(dead_code)]
mod agent_studio;
#[allow(dead_code)]
mod ai_ops;
#[allow(dead_code)]
mod ai_spatial;
#[allow(dead_code)]
mod app_patterns;
#[allow(dead_code)]
mod blocks;
#[allow(dead_code)]
mod chat;
#[allow(dead_code)]
mod commerce_nav;
#[allow(dead_code)]
mod controls;
#[allow(dead_code)]
mod controls_ext;
#[allow(dead_code)]
mod creative;
#[allow(dead_code)]
mod data;
#[allow(dead_code)]
mod data_chat;
#[allow(dead_code)]
mod dataviz;
#[allow(dead_code)]
mod desktop_pro;
#[allow(dead_code)]
mod devtools;
#[allow(dead_code)]
mod display;
#[allow(dead_code)]
mod enterprise;
#[allow(dead_code)]
mod feedback;
#[allow(dead_code)]
mod foundations;
#[allow(dead_code)]
mod inputs;
#[allow(dead_code)]
mod kinetic;
#[allow(dead_code)]
mod media;
#[allow(dead_code)]
mod motion_kit;
#[allow(dead_code)]
mod ops_alarms;
#[allow(dead_code)]
mod patterns;
#[allow(dead_code)]
mod pro;
#[allow(dead_code)]
mod shaders;
#[allow(dead_code)]
mod shell;
#[allow(dead_code)]
mod showcase_blocks;
#[allow(dead_code)]
mod studio;
#[allow(dead_code)]
mod studio_media;
#[allow(dead_code)]
mod systems;
#[allow(dead_code)]
mod tactile;
#[allow(dead_code)]
mod telemetry_deck;
#[allow(dead_code)]
mod templates;
#[allow(dead_code)]
mod tokens_suite;
#[allow(dead_code)]
mod workspace;

#[allow(unused_imports)]
pub use self::{
    actions::{actions, files},
    agent_studio::agent_studio,
    ai_ops::ai_ops,
    ai_spatial::ai_spatial,
    app_patterns::app_patterns,
    blocks::{blocks, blocks_overlays},
    chat::{Msg, chat, conversation, open_find},
    commerce_nav::commerce_nav,
    controls::controls,
    controls_ext::controls_ext,
    creative::creative,
    data::{DataState, data},
    data_chat::data_chat,
    dataviz::dataviz,
    desktop_pro::desktop_pro,
    devtools::devtools,
    display::display,
    enterprise::{editor_shortcuts, enterprise},
    feedback::{feedback, toasts},
    foundations::foundations,
    inputs::inputs,
    kinetic::kinetic,
    media::{full_window, media},
    motion_kit::motion_kit,
    ops_alarms::{ops_alarms, sample_ops_alarms},
    patterns::patterns,
    pro::pro,
    shaders::shaders,
    shell::{shell, shell_overlays},
    showcase_blocks::showcase_blocks,
    studio::studio,
    studio_media::{sample_peer_cursors, studio_media, studio_media_overlays},
    systems::systems,
    tactile::tactile,
    telemetry_deck::telemetry_deck,
    templates::templates,
    tokens_suite::tokens_suite,
    workspace::workspace,
};
