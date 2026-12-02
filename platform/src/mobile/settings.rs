//! What the person set in the system that a window follows.

use crate::settings::{Changed, SystemSettings};

pub(crate) fn read() -> SystemSettings {
    super::system::settings()
}

/// A phone says nothing when a setting changes while the app runs; the host reads them again when
/// the window gets the focus back (the person went to the settings and returned).
pub(crate) fn watch(_: Changed) {}
