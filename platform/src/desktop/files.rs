//! File panels and links, through the system's dialogs (`rfd`: the common dialogs of Windows, the
//! desktop portal on Linux) and the default handler (`open`).

use std::path::PathBuf;

use crate::files::{OpenOptions, SaveOptions};

/// Runs the dialog on a thread of its own: the call returns at once, as the macOS sheet does, and
/// `done` is called from that thread when the person has chosen.
pub(crate) fn open_panel(options: &OpenOptions, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
    let options = options.clone();
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = &options.title {
            dialog = dialog.set_title(title);
        }
        if let Some(start) = &options.start {
            dialog = dialog.set_directory(start);
        }
        if !options.extensions.is_empty() && !options.directories {
            dialog = dialog.add_filter("Files", &options.extensions);
        }
        let chosen = match (options.directories, options.multiple) {
            (true, true) => dialog.pick_folders(),
            (true, false) => dialog.pick_folder().map(|p| vec![p]),
            (false, true) => dialog.pick_files(),
            (false, false) => dialog.pick_file().map(|p| vec![p]),
        };
        done(chosen.unwrap_or_default());
    });
}

pub(crate) fn save_panel(options: &SaveOptions, done: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
    let options = options.clone();
    std::thread::spawn(move || {
        let mut dialog = rfd::FileDialog::new();
        if let Some(title) = &options.title {
            dialog = dialog.set_title(title);
        }
        if let Some(start) = &options.start {
            dialog = dialog.set_directory(start);
        }
        if let Some(name) = &options.name {
            dialog = dialog.set_file_name(name);
        }
        if !options.extensions.is_empty() {
            dialog = dialog.add_filter("Files", &options.extensions);
        }
        let chosen = dialog
            .save_file()
            .map(|path| with_default_extension(path, &options.extensions));
        done(chosen);
    });
}

/// `path` with the first of `extensions` added when it has none.
fn with_default_extension(path: PathBuf, extensions: &[String]) -> PathBuf {
    match extensions.first() {
        Some(ext) if path.extension().is_none() => path.with_extension(ext),
        _ => path,
    }
}

pub(crate) fn open_url(url: &str) -> bool {
    open::that_detached(url).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_no_extension_gets_the_first() {
        let exts = ["png".to_string(), "jpg".to_string()];
        assert_eq!(
            with_default_extension(PathBuf::from("/a/b"), &exts),
            PathBuf::from("/a/b.png")
        );
        assert_eq!(
            with_default_extension(PathBuf::from("/a/b.txt"), &exts),
            PathBuf::from("/a/b.txt")
        );
        assert_eq!(
            with_default_extension(PathBuf::from("/a/b"), &[]),
            PathBuf::from("/a/b")
        );
    }
}
