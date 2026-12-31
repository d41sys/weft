//! File panels and links, through the system's dialogs (`rfd`: the desktop portal) and the default
//! handler (`open`).

use std::path::{Path, PathBuf};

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
            let name = filter_name(options.filter_name.as_deref(), &options.extensions);
            dialog = dialog.add_filter(name, &options.extensions);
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
            let name = filter_name(options.filter_name.as_deref(), &options.extensions);
            dialog = dialog.add_filter(name, &options.extensions);
        }
        let chosen = dialog
            .save_file()
            .map(|path| with_default_extension(path, &options.extensions));
        done(chosen);
    });
}

/// What the filter of `extensions` is called: `name`, which the runtime fills from its table of
/// words, or the patterns themselves when the options came without one.
fn filter_name(name: Option<&str>, extensions: &[String]) -> String {
    name.map_or_else(|| patterns(extensions), str::to_string)
}

/// The patterns of `extensions`, as the system's dialogs take them: `*.png;*.jpg`.
fn patterns(extensions: &[String]) -> String {
    extensions
        .iter()
        .map(|e| format!("*.{e}"))
        .collect::<Vec<_>>()
        .join(";")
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

fn spawn(mut command: std::process::Command) -> bool {
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}

/// Neutralizes a leading `-` on a relative path so CLI tools like `sushi` cannot parse it as an
/// option flag.
#[cfg(any(desktop_unix, all(test, unix)))]
fn sushi_arg(path: &Path) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStrExt;
    let bytes = path.as_os_str().as_bytes();
    if bytes.starts_with(b"-") {
        let mut out = std::ffi::OsString::with_capacity(bytes.len() + 2);
        out.push("./");
        out.push(path);
        out
    } else {
        path.as_os_str().to_os_string()
    }
}

/// The file manager with `path` selected, by its own D-Bus interface, and the folder that holds
/// it opened when there is none.
pub(crate) fn reveal_in_file_manager(path: &Path) -> bool {
    let url = format!("file://{}", percent_encode(&path.to_string_lossy()));
    let mut command = std::process::Command::new("dbus-send");
    command.args([
        "--session",
        "--print-reply",
        "--dest=org.freedesktop.FileManager1",
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1.ShowItems",
    ]);
    command.arg(format!("array:string:{url}")).arg("string:");
    let shown = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    shown || path.parent().is_some_and(open_folder)
}

pub(crate) fn open_folder(path: &Path) -> bool {
    open::that_detached(path).is_ok()
}

/// GNOME's Sushi, where it is installed.
pub(crate) fn preview_file(path: &Path) -> bool {
    let mut command = std::process::Command::new("sushi");
    command.arg(sushi_arg(path));
    spawn(command)
}

/// No icon theme is read on Linux: the picture fails and the app shows a symbol of its own.
pub(crate) fn file_icon(_: &Path, _: u32) -> Option<Vec<u8>> {
    None
}

/// `text` with what a `file:` address cannot hold written as `%XX`.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_made_into_the_address_the_file_manager_takes() {
        assert_eq!(percent_encode("/home/a b/ü.png"), "/home/a%20b/%C3%BC.png");
    }

    #[cfg(unix)]
    #[test]
    fn sushi_arg_prefixes_leading_dash_relative_paths() {
        assert_eq!(sushi_arg(Path::new("-rf")), std::ffi::OsStr::new("./-rf"));
        assert_eq!(
            sushi_arg(Path::new("--help")),
            std::ffi::OsStr::new("./--help")
        );
        assert_eq!(
            sushi_arg(Path::new("/tmp/-rf")),
            std::ffi::OsStr::new("/tmp/-rf")
        );
        assert_eq!(
            sushi_arg(Path::new("notes.txt")),
            std::ffi::OsStr::new("notes.txt")
        );
    }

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
