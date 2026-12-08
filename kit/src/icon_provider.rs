//! [`IconProvider`]: the app's own icons, by name, in place of or beside the built-in set.

use weft::{Builtin, Icon, named_icon, provide_icons};

/// The icons an app gives the kit by name. A name a [`Builtin`] has replaces that icon wherever
/// it is drawn, in the kit's own parts too (the close of a dialog, the chevron of a select);
/// any other name adds an icon that [`IconProvider::get`] finds.
///
/// [`IconProvider::install`] gives the whole set at once, in place of the one given before, so
/// installing an empty provider goes back to the built-ins. Install it before the first frame,
/// or when the app's theme of icons changes; the views that run after it draw the new icons.
#[derive(Clone, Default)]
pub struct IconProvider {
    icons: Vec<(String, Icon)>,
}

impl IconProvider {
    /// A provider with no icons of its own.
    pub fn new() -> IconProvider {
        IconProvider::default()
    }

    /// Gives `icon` under `name`.
    pub fn icon(mut self, name: impl Into<String>, icon: Icon) -> Self {
        self.icons.push((name.into(), icon));
        self
    }

    /// Draws `icon` wherever the built-in `glyph` would be drawn.
    pub fn replace(self, glyph: Builtin, icon: Icon) -> Self {
        self.icon(glyph.name(), icon)
    }

    /// Makes these the app's icons, in place of the ones installed before.
    pub fn install(self) {
        provide_icons(self.icons);
    }

    /// The icon called `name`: the app's own first, then the built-in of that name.
    pub fn get(name: &str) -> Option<Icon> {
        named_icon(name)
    }
}
