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

use std::cell::OnceCell;
use std::ops::{Deref, DerefMut};

use weft::{Cx, El};

use crate::App;

/// The state of a file's pages, made when one of them first asks for it. Some draw pictures or
/// work out colours, which a launch that never opens them should not wait for.
#[derive(Default)]
pub struct Late<T>(OnceCell<T>);

impl<T: Default> Deref for Late<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0.get_or_init(T::default)
    }
}

impl<T: Default> DerefMut for Late<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0.get_or_init(T::default);
        self.0.get_mut().expect("it was just made")
    }
}

/// The demo models of these pages: `App::library`.
#[derive(Default)]
pub struct State {
    pub codes: Late<codes::State>,
    pub dates: Late<dates::State>,
    pub devices: Late<devices::State>,
    pub dials: Late<dials::State>,
    pub dissolves: Late<dissolves::State>,
    pub files: Late<files::State>,
    pub gallery3d: Late<gallery3d::State>,
    pub masked: Late<masked::State>,
    pub micro: Late<micro::State>,
    pub moving_icons: Late<moving_icons::State>,
    pub pickers: Late<pickers::State>,
    pub plots: Late<plots::State>,
    pub scroll_fx: Late<scroll_fx::State>,
    pub storefront: Late<storefront::State>,
    pub text_motion: Late<text_motion::State>,
    pub values: Late<values::State>,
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
