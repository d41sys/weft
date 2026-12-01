//! Moving the focus inside a group with the arrow keys, and finding an item by typing.

use crate::el::El;

/// Which arrow keys move the focus inside a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    /// Up and Down: the items of a menu or a list.
    Vertical,
    /// Left and Right: a row of tabs or buttons.
    Horizontal,
}

/// How long a pause ends the letters typed to find an item, in seconds of the runtime's clock.
pub(crate) const TYPE_AHEAD_PAUSE: f64 = 1.0;

impl<S> El<S> {
    /// Makes the element a group the keyboard moves through: while the focus is in it, the
    /// arrow keys of `nav` move it to the previous or next element that can take it (the last
    /// goes round to the first), Home and End to the first and the last, and typing letters
    /// moves it to the next one whose label starts with them (a pause of a second starts the
    /// word again). A key the focused element took, a field's for one, does not move it.
    /// Enter and Space press the item as they do anywhere. An item's label is its `label`, or
    /// its first text.
    #[track_caller]
    pub fn arrow_nav(mut self, nav: Nav) -> Self {
        self.p().nav = Some(nav);
        self
    }
}
