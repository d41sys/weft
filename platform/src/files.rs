//! The system's open and save panels, the person's default handler for a link, and where the
//! pointer is while files are dragged over the window.
//!
//! A panel is asynchronous: it is shown (as a sheet on the window that has the keyboard, else
//! alone), the call returns at once, and the answer comes to `done` on the main thread when the
//! person has chosen or cancelled. `done` is `Send` so that it can hand the answer on to
//! whatever runs the app, which in weft is the runtime's proxy.

use std::path::{Path, PathBuf};

use weft_base::Point;
use winit::window::Window;

/// What an open panel offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenOptions {
    /// The panel's title, when it has one to show.
    pub title: Option<String>,
    /// More than one file or folder can be chosen.
    pub multiple: bool,
    /// Folders are chosen instead of files.
    pub directories: bool,
    /// The file name extensions that can be chosen (`"png"`, without a dot); none means any.
    pub extensions: Vec<String>,
    /// The name of the filter of `extensions`, as the panel shows it. The runtime fills it from
    /// its table of words when `None`; `None` given straight to the platform names it by its
    /// patterns. Ignored where the panel shows no filter name (macOS, a page).
    pub filter_name: Option<String>,
    /// The folder the panel opens in; the system's choice when `None`.
    pub start: Option<PathBuf>,
    /// The panel does not use the system's list of recent files: see `recent`.
    pub without_recent: bool,
}

impl OpenOptions {
    /// Creates default open-panel options.
    pub fn new() -> OpenOptions {
        OpenOptions::default()
    }

    /// Sets the panel title or prompt message.
    pub fn title(mut self, title: impl Into<String>) -> OpenOptions {
        self.title = Some(title.into());
        self
    }

    /// Sets whether multiple files or folders may be selected.
    pub fn multiple(mut self, on: bool) -> OpenOptions {
        self.multiple = on;
        self
    }

    /// Sets whether the panel selects folders instead of files.
    pub fn directories(mut self, on: bool) -> OpenOptions {
        self.directories = on;
        self
    }

    /// Sets the allowed file extensions (without leading dots).
    pub fn extensions<I, T>(mut self, extensions: I) -> OpenOptions
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.extensions = extensions.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the name of the filter of the extensions, over the runtime's table of words.
    pub fn filter_name(mut self, name: impl Into<String>) -> OpenOptions {
        self.filter_name = Some(name.into());
        self
    }

    /// Sets the initial directory the panel opens in.
    pub fn start(mut self, folder: impl Into<PathBuf>) -> OpenOptions {
        self.start = Some(folder.into());
        self
    }

    /// Whether the panel uses the system's list of recent files (on unless `false` is said). Off,
    /// what is chosen is not added to the list, and the panel opens in `start`, or the home
    /// folder, and not on the list. Windows keeps a choice out of the list; macOS has no switch
    /// for the list in the panel's sidebar, so there it is the starting place that changes; the
    /// desktop portal of a Linux desktop and a page have no such list to turn off.
    pub fn recent(mut self, on: bool) -> OpenOptions {
        self.without_recent = !on;
        self
    }
}

/// What a save panel offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveOptions {
    /// The panel's title, when it has one to show.
    pub title: Option<String>,
    /// The file name the panel starts with.
    pub name: Option<String>,
    /// The extensions the file can have; the first is added to a name that has none.
    pub extensions: Vec<String>,
    /// The name of the filter of `extensions`, as for `OpenOptions::filter_name`.
    pub filter_name: Option<String>,
    /// The folder the panel opens in; the system's choice when `None`.
    pub start: Option<PathBuf>,
    /// The panel does not use the system's list of recent files: see `recent`.
    pub without_recent: bool,
}

impl SaveOptions {
    /// Creates default save-panel options.
    pub fn new() -> SaveOptions {
        SaveOptions::default()
    }

    /// Sets the panel title or prompt message.
    pub fn title(mut self, title: impl Into<String>) -> SaveOptions {
        self.title = Some(title.into());
        self
    }

    /// Sets the suggested initial file name.
    pub fn name(mut self, name: impl Into<String>) -> SaveOptions {
        self.name = Some(name.into());
        self
    }

    /// Sets the allowed file extensions (without leading dots).
    pub fn extensions<I, T>(mut self, extensions: I) -> SaveOptions
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.extensions = extensions.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the name of the filter of the extensions, over the runtime's table of words.
    pub fn filter_name(mut self, name: impl Into<String>) -> SaveOptions {
        self.filter_name = Some(name.into());
        self
    }

    /// Sets the initial directory the panel opens in.
    pub fn start(mut self, folder: impl Into<PathBuf>) -> SaveOptions {
        self.start = Some(folder.into());
        self
    }

    /// As `OpenOptions::recent`: whether the panel uses the system's list of recent files.
    pub fn recent(mut self, on: bool) -> SaveOptions {
        self.without_recent = !on;
        self
    }
}

/// Shows the system's open panel; `done` gets what was chosen, or nothing when it was
/// cancelled. On macOS it must be called on the main thread (anywhere else `done` gets nothing at once);
/// elsewhere the dialog runs on a thread of its own and `done` is called from it.
pub fn open_panel(options: &OpenOptions, done: impl FnOnce(Vec<PathBuf>) + Send + 'static) {
    imp::open_panel(options, Box::new(done));
}

/// Shows the system's save panel; `done` gets the place chosen, or `None` when it was
/// cancelled. Threads as for `open_panel`.
pub fn save_panel(options: &SaveOptions, done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    imp::save_panel(options, Box::new(done));
}

/// The bytes of the file at `path`. A page has no file system: there it is a file the person gave
/// it (by an open panel or by dropping it on the window), which is held in memory for as long as
/// the page keeps it, and an `Err` for any other path.
pub fn read_file(path: &Path) -> std::io::Result<Vec<u8>> {
    #[cfg(target_family = "wasm")]
    {
        crate::web::files::read(path)
    }
    #[cfg(not(target_family = "wasm"))]
    {
        std::fs::read(path)
    }
}

/// Schemes refused by `url_is_openable`: local-filesystem access (`file:`) and scriptable or
/// inline-payload schemes that execute code or bypass origin isolation when passed to a handler.
const BLOCKED_SCHEMES: &[&str] = &["file", "javascript", "data", "vbscript", "blob"];

/// Whether `url` is one `open_url` will pass on: it has a scheme (`https:`, `mailto:`), has no
/// space or control character, and is not a `file:`, `javascript:`, `data:`, `vbscript:`, or
/// `blob:` address.
pub fn url_is_openable(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    let scheme_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let blocked = BLOCKED_SCHEMES
        .iter()
        .any(|s| scheme.eq_ignore_ascii_case(s));
    scheme_ok
        && !blocked
        && !rest.is_empty()
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Whether `url`, a link in text the app did not write, may be opened when the app has not said
/// what its links do: `url_is_openable` says yes and it is an `http:`, `https:` or `mailto:`
/// address. Any other scheme starts whichever program claims it.
pub fn link_is_openable(url: &str) -> bool {
    url_is_openable(url)
        && url.split_once(':').is_some_and(|(scheme, _)| {
            ["http", "https", "mailto"]
                .iter()
                .any(|s| scheme.eq_ignore_ascii_case(s))
        })
}

/// Normalizes a filesystem path before passing it as a CLI argument so a relative path beginning
/// with `-` cannot be interpreted as a command-line option by tools such as `/usr/bin/open` or
/// `/usr/bin/qlmanage`.
#[cfg(any(target_os = "macos", all(test, unix)))]
fn safe_cli_path(path: &Path) -> std::ffi::OsString {
    if path.is_relative() && path.as_os_str().as_encoded_bytes().starts_with(b"-") {
        let mut out = std::ffi::OsString::from("./");
        out.push(path.as_os_str());
        out
    } else {
        path.as_os_str().to_os_string()
    }
}

/// Opens `url` in the person's default handler for it (the browser for `https:`, the mail
/// program for `mailto:`). False when `url_is_openable` says no, or the system finds nothing
/// to open it with.
pub fn open_url(url: &str) -> bool {
    url_is_openable(url) && imp::open_url(url)
}

/// Shows the system's share sheet for `text` (a phone's: the person picks where it goes). False
/// where there is none (a desktop, a page), or the system could not show it.
pub fn share_text(text: &str) -> bool {
    #[cfg(mobile)]
    {
        crate::mobile::share(&crate::mobile::Share::text(text))
    }
    #[cfg(not(mobile))]
    {
        let _ = text;
        false
    }
}

/// Whether `share_text` has a share sheet to show: a phone has one.
pub fn can_share() -> bool {
    cfg!(mobile)
}

/// Looks `text` up in the system's dictionary: on macOS the Dictionary program opens on it. False
/// where there is none (`can_look_up`), or the system could not show it.
pub fn look_up(text: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let word: String = text
            .trim()
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    char::from(b).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect();
        !word.is_empty() && open_url(&format!("dict://{word}"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = text;
        false
    }
}

/// Whether `look_up` has a dictionary to ask: macOS has one.
pub fn can_look_up() -> bool {
    cfg!(target_os = "macos")
}

/// Shows the file or folder at `path` in the system's file manager, selected in the folder that
/// holds it. False when the system has no file manager to ask (a page) or it could not be started.
pub fn reveal_in_file_manager(path: &Path) -> bool {
    imp::reveal_in_file_manager(path)
}

/// Opens the folder at `path` in the system's file manager. False as `reveal_in_file_manager`.
pub fn open_folder(path: &Path) -> bool {
    imp::open_folder(path)
}

/// Shows the file at `path` in the system's preview (Quick Look on macOS; Sushi, where it is
/// installed, on a Linux desktop). False where the system has none: Windows has no preview a
/// program can ask for, and a page has no files.
pub fn preview_file(path: &Path) -> bool {
    imp::preview_file(path)
}

/// The icon the system shows for the file or folder at `path`, as the bytes of a PNG about `side`
/// px square. `None` where the system has none to give (a Linux desktop, a page) or the path
/// has no icon.
pub fn file_icon(path: &Path, side: u32) -> Option<Vec<u8>> {
    imp::file_icon(path, side)
}

/// Where the pointer is in the window, in logical px from its top left, even while a drag from
/// another program is going on (the window gets no pointer events then).
pub(crate) fn pointer_in(window: &Window) -> Option<Point> {
    imp::pointer_in(window)
}

/// An explicit folder wins; a panel kept off recents otherwise opens in the home folder.
#[cfg(any(target_os = "macos", test))]
fn start_folder(
    start: Option<&Path>,
    without_recent: bool,
    home: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    start
        .map(Path::to_path_buf)
        .or_else(|| if without_recent { home() } else { None })
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::{MainThreadMarker, NSArray, NSPoint, NSRect, NSSize, NSString};
    use weft_base::Point;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use super::{OpenOptions, SaveOptions};

    /// What `NSModalResponseOK` is.
    const OK: isize = 1;

    fn nsstring(s: &str) -> Retained<NSString> {
        NSString::from_str(s)
    }

    fn url_of_path(path: &std::path::Path) -> Option<Retained<AnyObject>> {
        let s = nsstring(&path.to_string_lossy());
        // SAFETY: a class method taking a string, returning a URL or nil.
        unsafe { msg_send![class!(NSURL), fileURLWithPath: &*s] }
    }

    fn path_of_url(url: &AnyObject) -> Option<PathBuf> {
        // SAFETY: `path` of a file URL is a string or nil.
        let s: Option<Retained<NSString>> = unsafe { msg_send![url, path] };
        s.map(|s| PathBuf::from(s.to_string()))
    }

    fn extension_list(extensions: &[String]) -> Option<Retained<NSArray<NSString>>> {
        if extensions.is_empty() {
            return None;
        }
        let items: Vec<Retained<NSString>> = extensions
            .iter()
            .map(|e| nsstring(e.trim_start_matches('.')))
            .collect();
        Some(NSArray::from_retained_slice(&items))
    }

    /// Shows `panel` as a sheet of the window that has the keyboard, or alone, and calls `then`
    /// with the response when it ends.
    fn show(panel: &Retained<AnyObject>, then: impl Fn(isize) + 'static) {
        let block = RcBlock::new(then);
        // SAFETY: AppKit calls with the application and the panel, on the main thread, which
        // the callers checked; the block is copied by the call and released after it runs.
        unsafe {
            let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
            let key: Option<Retained<AnyObject>> = msg_send![&*app, keyWindow];
            match key {
                Some(window) => {
                    let _: () = msg_send![
                        &**panel,
                        beginSheetModalForWindow: &*window,
                        completionHandler: &*block
                    ];
                }
                None => {
                    let _: () = msg_send![&**panel, beginWithCompletionHandler: &*block];
                }
            }
        }
    }

    fn home_folder() -> Option<PathBuf> {
        std::env::var_os("HOME").map(PathBuf::from)
    }

    pub fn open_panel(options: &OpenOptions, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
        if MainThreadMarker::new().is_none() {
            done(Vec::new());
            return;
        }
        // SAFETY: on the main thread; every call is a setter of the panel with the type it takes.
        let panel: Retained<AnyObject> = unsafe {
            let panel: Retained<AnyObject> = msg_send![class!(NSOpenPanel), openPanel];
            let _: () = msg_send![&*panel, setCanChooseFiles: Bool::new(!options.directories)];
            let _: () = msg_send![&*panel, setCanChooseDirectories: Bool::new(options.directories)];
            let _: () = msg_send![&*panel, setAllowsMultipleSelection: Bool::new(options.multiple)];
            if let Some(title) = &options.title {
                let _: () = msg_send![&*panel, setMessage: &*nsstring(title)];
            }
            if let Some(types) = extension_list(&options.extensions) {
                let _: () = msg_send![&*panel, setAllowedFileTypes: &*types];
            }
            if let Some(url) = super::start_folder(
                options.start.as_deref(),
                options.without_recent,
                home_folder,
            )
            .as_deref()
            .and_then(url_of_path)
            {
                let _: () = msg_send![&*panel, setDirectoryURL: &*url];
            }
            panel
        };
        let done = RefCell::new(Some(done));
        let reader = Retained::clone(&panel);
        show(&panel, move |response| {
            let Some(done) = done.borrow_mut().take() else {
                return;
            };
            let mut paths = Vec::new();
            if response == OK {
                // SAFETY: `URLs` of an open panel is an array of URLs.
                let urls: Option<Retained<NSArray<AnyObject>>> =
                    unsafe { msg_send![&*reader, URLs] };
                if let Some(urls) = urls {
                    paths.extend(urls.iter().filter_map(|u| path_of_url(&u)));
                }
            }
            done(paths);
        });
    }

    pub fn save_panel(options: &SaveOptions, done: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
        if MainThreadMarker::new().is_none() {
            done(None);
            return;
        }
        // SAFETY: on the main thread; every call is a setter of the panel with the type it takes.
        let panel: Retained<AnyObject> = unsafe {
            let panel: Retained<AnyObject> = msg_send![class!(NSSavePanel), savePanel];
            if let Some(title) = &options.title {
                let _: () = msg_send![&*panel, setMessage: &*nsstring(title)];
            }
            if let Some(name) = &options.name {
                let _: () = msg_send![&*panel, setNameFieldStringValue: &*nsstring(name)];
            }
            if let Some(types) = extension_list(&options.extensions) {
                let _: () = msg_send![&*panel, setAllowedFileTypes: &*types];
            }
            if let Some(url) = super::start_folder(
                options.start.as_deref(),
                options.without_recent,
                home_folder,
            )
            .as_deref()
            .and_then(url_of_path)
            {
                let _: () = msg_send![&*panel, setDirectoryURL: &*url];
            }
            panel
        };
        let done = RefCell::new(Some(done));
        let reader = Retained::clone(&panel);
        show(&panel, move |response| {
            let Some(done) = done.borrow_mut().take() else {
                return;
            };
            let mut path = None;
            if response == OK {
                // SAFETY: `URL` of a save panel is a URL or nil.
                let url: Option<Retained<AnyObject>> = unsafe { msg_send![&*reader, URL] };
                path = url.and_then(|u| path_of_url(&u));
            }
            done(path);
        });
    }

    fn run(program: &str, args: &[&std::ffi::OsStr]) -> bool {
        std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
    }

    pub fn reveal_in_file_manager(path: &std::path::Path) -> bool {
        let arg = super::safe_cli_path(path);
        run("/usr/bin/open", &["-R".as_ref(), arg.as_os_str()])
    }

    pub fn open_folder(path: &std::path::Path) -> bool {
        let arg = super::safe_cli_path(path);
        run("/usr/bin/open", &[arg.as_os_str()])
    }

    pub fn preview_file(path: &std::path::Path) -> bool {
        let arg = super::safe_cli_path(path);
        run("/usr/bin/qlmanage", &["-p".as_ref(), arg.as_os_str()])
    }

    pub fn file_icon(path: &std::path::Path, side: u32) -> Option<Vec<u8>> {
        objc2::rc::autoreleasepool(|_| {
            let ns_path = nsstring(&path.to_string_lossy());
            let side = f64::from(side);
            // SAFETY: plain getters and a bitmap's encoder, with the types the methods take; the
            // icon is made and encoded here and kept by nothing. The image is not drawn, so
            // this is no work for the main thread.
            unsafe {
                let workspace: Retained<AnyObject> =
                    msg_send![class!(NSWorkspace), sharedWorkspace];
                let image: Option<Retained<AnyObject>> =
                    msg_send![&*workspace, iconForFile: &*ns_path];
                let image = image?;
                let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(side, side));
                let cg: *mut std::ffi::c_void = msg_send![
                    &*image,
                    CGImageForProposedRect: &mut rect,
                    context: None::<&AnyObject>,
                    hints: None::<&AnyObject>
                ];
                if cg.is_null() {
                    return None;
                }
                let alloc: objc2::rc::Allocated<AnyObject> =
                    msg_send![class!(NSBitmapImageRep), alloc];
                let rep: Option<Retained<AnyObject>> = msg_send![alloc, initWithCGImage: cg];
                let rep = rep?;
                let props: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionary];
                // 4 is `NSBitmapImageFileTypePNG`.
                let data: Option<Retained<AnyObject>> =
                    msg_send![&*rep, representationUsingType: 4usize, properties: &*props];
                let data = data?;
                let len: usize = msg_send![&*data, length];
                let bytes: *const u8 = msg_send![&*data, bytes];
                (!bytes.is_null() && len > 0)
                    .then(|| std::slice::from_raw_parts(bytes, len).to_vec())
            }
        })
    }

    pub fn open_url(url: &str) -> bool {
        let s = nsstring(url);
        // SAFETY: a class method taking a string; a malformed address gives nil.
        let ns_url: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(NSURL), URLWithString: &*s] };
        let Some(ns_url) = ns_url else {
            return false;
        };
        // SAFETY: the shared workspace opens a URL in its default handler.
        unsafe {
            let workspace: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
            let ok: Bool = msg_send![&*workspace, openURL: &*ns_url];
            ok.as_bool()
        }
    }

    pub fn pointer_in(window: &Window) -> Option<Point> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(h) = handle.as_raw() else {
            return None;
        };
        // SAFETY: the handle's view is the window's content view, alive as long as the window.
        let view: &AnyObject = unsafe { h.ns_view.cast::<AnyObject>().as_ref() };
        // SAFETY: plain reads of the view's window and geometry, on the main thread.
        unsafe {
            let ns_window: Option<Retained<AnyObject>> = msg_send![view, window];
            let ns_window = ns_window?;
            let in_window: NSPoint = msg_send![&*ns_window, mouseLocationOutsideOfEventStream];
            let in_view: NSPoint =
                msg_send![view, convertPoint: in_window, fromView: None::<&AnyObject>];
            let bounds: NSRect = msg_send![view, bounds];
            let flipped: Bool = msg_send![view, isFlipped];
            let y = if flipped.as_bool() {
                in_view.y
            } else {
                bounds.size.height - in_view.y
            };
            Some(Point::new(in_view.x as f32, y as f32))
        }
    }
}

#[cfg(not(any(target_os = "macos", target_family = "wasm")))]
mod imp {
    use weft_base::Point;
    use winit::window::Window;

    use crate::host::{files, screens};

    pub(super) use files::{
        file_icon, open_folder, open_panel, open_url, preview_file, reveal_in_file_manager,
        save_panel,
    };

    pub fn pointer_in(window: &Window) -> Option<Point> {
        screens::pointer_in(window)
    }
}

/// A page has no panels but the input element of a file open, no way to say where a file is saved
/// (a save panel is cancelled at once), and no pointer to look at beyond the events it is given.
#[cfg(target_family = "wasm")]
mod imp {
    use std::path::PathBuf;

    use weft_base::Point;
    use winit::window::Window;

    use super::{OpenOptions, SaveOptions};
    use crate::web;

    pub(super) fn open_panel(options: &OpenOptions, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
        web::files::open_panel(options, done);
    }

    pub(super) fn save_panel(_: &SaveOptions, done: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
        done(None);
    }

    pub(super) fn open_url(url: &str) -> bool {
        web::open_url(url)
    }

    // A page has no file manager and no files of its own to show in one.
    pub(super) fn reveal_in_file_manager(_: &std::path::Path) -> bool {
        false
    }

    pub(super) fn open_folder(_: &std::path::Path) -> bool {
        false
    }

    pub(super) fn preview_file(_: &std::path::Path) -> bool {
        false
    }

    pub(super) fn file_icon(_: &std::path::Path, _: u32) -> Option<Vec<u8>> {
        None
    }

    pub fn pointer_in(_: &Window) -> Option<Point> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_panel_recents_default_to_on_and_can_be_turned_back_on() {
        let open = OpenOptions::new();
        assert!(!open.without_recent);
        let open = open.recent(false);
        assert!(open.without_recent);
        assert!(!open.recent(true).without_recent);
    }

    #[test]
    fn save_panel_recents_default_to_on_and_can_be_turned_back_on() {
        let save = SaveOptions::new();
        assert!(!save.without_recent);
        let save = save.recent(false);
        assert!(save.without_recent);
        assert!(!save.recent(true).without_recent);
    }

    #[test]
    fn a_panel_without_recents_starts_at_home_unless_given_a_folder() {
        let chosen = Path::new("chosen");
        let home = || Some(PathBuf::from("home"));
        for without_recent in [false, true] {
            assert_eq!(
                start_folder(Some(chosen), without_recent, home).as_deref(),
                Some(chosen)
            );
        }
        assert_eq!(
            start_folder(None, true, home).as_deref(),
            Some(Path::new("home"))
        );
        assert_eq!(start_folder(None, true, || None), None);
        assert_eq!(start_folder(None, false, home), None);
    }

    #[test]
    fn only_addresses_with_a_scheme_and_no_files_are_opened() {
        for ok in [
            "https://example.com/a?b=c#d",
            "http://localhost:8080",
            "mailto:me@example.com",
            "tel:+15551234567",
            "dict://weft",
            "x-apple.systempreferences:com.apple.preference.security",
        ] {
            assert!(url_is_openable(ok), "{ok}");
        }
        for bad in [
            "",
            "example.com",
            "/Applications/Calculator.app",
            "file:///Applications/Calculator.app",
            "FILE:///etc/passwd",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "JAVASCRIPT:void(0)",
            "data:text/html,<script>alert(1)</script>",
            "DATA:text/plain,hi",
            "vbscript:msgbox(1)",
            "VbScript:x",
            "blob:https://example.com/123",
            "BLOB:null/123",
            "https://exa mple.com",
            "https://example.com\n",
            "https://example.com/\0",
            "https://example.com/\t",
            "1http://x",
            "https:",
            ":x",
        ] {
            assert!(!url_is_openable(bad), "{bad:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn safe_cli_path_prefixes_leading_dash_relative_paths() {
        use std::ffi::OsStr;

        for (input, expected) in [
            ("-a", "./-a"),
            ("-R", "./-R"),
            ("--args", "./--args"),
            ("-", "./-"),
            ("-dir/file.txt", "./-dir/file.txt"),
            ("/-a", "/-a"),
            ("/tmp/-a", "/tmp/-a"),
            ("./-a", "./-a"),
            ("normal.txt", "normal.txt"),
            ("dir/-a", "dir/-a"),
        ] {
            assert_eq!(
                safe_cli_path(Path::new(input)),
                OsStr::new(expected),
                "input={input:?}"
            );
        }
    }
}
