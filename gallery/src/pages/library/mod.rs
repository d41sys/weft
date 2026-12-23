//! The pages of the parts that belong together by what they are made of rather than by the group
//! of the sidebar they are in: one file for each such module of the kit, with its models, its
//! pages and what they put over the window. A directory of pages that has none for an entry asks
//! here.

pub mod codes;
pub mod dates;
pub mod devices;
pub mod dials;
pub mod dissolves;
pub mod files;
pub mod gallery3d;
pub mod masked;
pub mod micro;
pub mod moving_icons;
pub mod pickers;
pub mod plots;
pub mod scroll_fx;
pub mod storefront;
pub mod text_motion;
pub mod values;

use weft::{Cx, El};

use crate::App;

/// The demo models of these pages: `App::library`.
#[derive(Default)]
pub struct State {
    pub codes: codes::State,
    pub dates: dates::State,
    pub devices: devices::State,
    pub dials: dials::State,
    pub dissolves: dissolves::State,
    pub files: files::State,
    pub gallery3d: gallery3d::State,
    pub masked: masked::State,
    pub micro: micro::State,
    pub moving_icons: moving_icons::State,
    pub pickers: pickers::State,
    pub plots: plots::State,
    pub scroll_fx: scroll_fx::State,
    pub storefront: storefront::State,
    pub text_motion: text_motion::State,
    pub values: values::State,
}

/// The page of the entry `id`, or `None` when no file here has it.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    [
        codes::page,
        dates::page,
        devices::page,
        dials::page,
        dissolves::page,
        files::page,
        gallery3d::page,
        masked::page,
        micro::page,
        moving_icons::page,
        pickers::page,
        plots::page,
        scroll_fx::page,
        storefront::page,
        text_motion::page,
        values::page,
    ]
    .into_iter()
    .find_map(|page| page(id, s, cx))
}

/// What the page of `id` puts over the window.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    [
        codes::overlays,
        dates::overlays,
        devices::overlays,
        dials::overlays,
        dissolves::overlays,
        files::overlays,
        gallery3d::overlays,
        masked::overlays,
        micro::overlays,
        moving_icons::overlays,
        pickers::overlays,
        plots::overlays,
        scroll_fx::overlays,
        storefront::overlays,
        text_motion::overlays,
        values::overlays,
    ]
    .into_iter()
    .flat_map(|over| over(id, s, cx))
    .collect()
}
