//! Files and links on a phone.
//!
//! A link is opened by the system (`ACTION_VIEW`, `openURL`). A file panel is a screen of another
//! program that answers through the activity's result, which this host does not receive, so a
//! panel is cancelled at once; the app's own files are where the system says (`app_dir`), and what
//! the person gives it comes through the share sheet or an intent that names a file. A phone has
//! no file manager to show a file in, no folder to open, and no preview or icon of a file.

use std::path::{Path, PathBuf};

use crate::files::{OpenOptions, SaveOptions};

pub(crate) fn open_panel(_: &OpenOptions, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
    done(Vec::new());
}

pub(crate) fn save_panel(_: &SaveOptions, done: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
    done(None);
}

pub(crate) fn open_url(url: &str) -> bool {
    super::system::open_url(url)
}

pub(crate) fn reveal_in_file_manager(_: &Path) -> bool {
    false
}

pub(crate) fn open_folder(_: &Path) -> bool {
    false
}

pub(crate) fn preview_file(_: &Path) -> bool {
    false
}

pub(crate) fn file_icon(_: &Path, _: u32) -> Option<Vec<u8>> {
    None
}
