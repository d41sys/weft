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
    /// The folder the panel opens in; the system's choice when `None`.
    pub start: Option<PathBuf>,
}

impl OpenOptions {
    pub fn new() -> OpenOptions {
        OpenOptions::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> OpenOptions {
        self.title = Some(title.into());
        self
    }

    pub fn multiple(mut self, on: bool) -> OpenOptions {
        self.multiple = on;
        self
    }

    pub fn directories(mut self, on: bool) -> OpenOptions {
        self.directories = on;
        self
    }

    pub fn extensions<I, T>(mut self, extensions: I) -> OpenOptions
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.extensions = extensions.into_iter().map(Into::into).collect();
        self
    }

    pub fn start(mut self, folder: impl Into<PathBuf>) -> OpenOptions {
        self.start = Some(folder.into());
        self
    }
}

/// What a save panel offers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveOptions {
    pub title: Option<String>,
    /// The file name the panel starts with.
    pub name: Option<String>,
    /// The extensions the file can have; the first is added to a name that has none.
    pub extensions: Vec<String>,
    pub start: Option<PathBuf>,
}

impl SaveOptions {
    pub fn new() -> SaveOptions {
        SaveOptions::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> SaveOptions {
        self.title = Some(title.into());
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> SaveOptions {
        self.name = Some(name.into());
        self
    }

    pub fn extensions<I, T>(mut self, extensions: I) -> SaveOptions
    where
        I: IntoIterator<Item = T>,
        T: Into<String>,
    {
        self.extensions = extensions.into_iter().map(Into::into).collect();
        self
    }

    pub fn start(mut self, folder: impl Into<PathBuf>) -> SaveOptions {
        self.start = Some(folder.into());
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

/// Whether `url` is one `open_url` will pass on: it has a scheme (`https:`, `mailto:`), has no
/// space or control character, and is not a `file:` address, which names something on this
/// machine and would start a program as readily as show a page.
pub fn url_is_openable(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    let scheme_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    scheme_ok
        && !scheme.eq_ignore_ascii_case("file")
        && !rest.is_empty()
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Opens `url` in the person's default handler for it (the browser for `https:`, the mail
/// program for `mailto:`). False when `url_is_openable` says no, or the system finds nothing
/// to open it with.
pub fn open_url(url: &str) -> bool {
    url_is_openable(url) && imp::open_url(url)
}

/// Where the pointer is in the window, in logical px from its top left, even while a drag from
/// another program is going on (the window gets no pointer events then).
pub(crate) fn pointer_in(window: &Window) -> Option<Point> {
    imp::pointer_in(window)
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send, msg_send_id};
    use objc2_foundation::{MainThreadMarker, NSArray, NSPoint, NSRect, NSString};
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
        unsafe { msg_send_id![class!(NSURL), fileURLWithPath: &*s] }
    }

    fn path_of_url(url: &AnyObject) -> Option<PathBuf> {
        // SAFETY: `path` of a file URL is a string or nil.
        let s: Option<Retained<NSString>> = unsafe { msg_send_id![url, path] };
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
        Some(NSArray::from_vec(items))
    }

    /// Shows `panel` as a sheet of the window that has the keyboard, or alone, and calls `then`
    /// with the response when it ends.
    fn show(panel: &Retained<AnyObject>, then: impl Fn(isize) + 'static) {
        let block = RcBlock::new(then);
        // SAFETY: AppKit calls with the application and the panel, on the main thread, which
        // the callers checked; the block is copied by the call and released after it runs.
        unsafe {
            let app: Retained<AnyObject> = msg_send_id![class!(NSApplication), sharedApplication];
            let key: Option<Retained<AnyObject>> = msg_send_id![&*app, keyWindow];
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

    pub fn open_panel(options: &OpenOptions, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
        if MainThreadMarker::new().is_none() {
            done(Vec::new());
            return;
        }
        // SAFETY: on the main thread; every call is a setter of the panel with the type it takes.
        let panel: Retained<AnyObject> = unsafe {
            let panel: Retained<AnyObject> = msg_send_id![class!(NSOpenPanel), openPanel];
            let _: () = msg_send![&*panel, setCanChooseFiles: Bool::new(!options.directories)];
            let _: () = msg_send![&*panel, setCanChooseDirectories: Bool::new(options.directories)];
            let _: () = msg_send![&*panel, setAllowsMultipleSelection: Bool::new(options.multiple)];
            if let Some(title) = &options.title {
                let _: () = msg_send![&*panel, setMessage: &*nsstring(title)];
            }
            if let Some(types) = extension_list(&options.extensions) {
                let _: () = msg_send![&*panel, setAllowedFileTypes: &*types];
            }
            if let Some(url) = options.start.as_deref().and_then(url_of_path) {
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
                    unsafe { msg_send_id![&*reader, URLs] };
                if let Some(urls) = urls {
                    paths.extend(urls.iter().filter_map(path_of_url));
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
            let panel: Retained<AnyObject> = msg_send_id![class!(NSSavePanel), savePanel];
            if let Some(title) = &options.title {
                let _: () = msg_send![&*panel, setMessage: &*nsstring(title)];
            }
            if let Some(name) = &options.name {
                let _: () = msg_send![&*panel, setNameFieldStringValue: &*nsstring(name)];
            }
            if let Some(types) = extension_list(&options.extensions) {
                let _: () = msg_send![&*panel, setAllowedFileTypes: &*types];
            }
            if let Some(url) = options.start.as_deref().and_then(url_of_path) {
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
                let url: Option<Retained<AnyObject>> = unsafe { msg_send_id![&*reader, URL] };
                path = url.and_then(|u| path_of_url(&u));
            }
            done(path);
        });
    }

    pub fn open_url(url: &str) -> bool {
        let s = nsstring(url);
        // SAFETY: a class method taking a string; a malformed address gives nil.
        let ns_url: Option<Retained<AnyObject>> =
            unsafe { msg_send_id![class!(NSURL), URLWithString: &*s] };
        let Some(ns_url) = ns_url else {
            return false;
        };
        // SAFETY: the shared workspace opens a URL in its default handler.
        unsafe {
            let workspace: Retained<AnyObject> = msg_send_id![class!(NSWorkspace), sharedWorkspace];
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
            let ns_window: Option<Retained<AnyObject>> = msg_send_id![view, window];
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

    use crate::desktop::{files, screens};

    pub(super) use files::{open_panel, open_url, save_panel};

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

    pub fn pointer_in(_: &Window) -> Option<Point> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_with_a_scheme_and_no_files_are_opened() {
        for ok in [
            "https://example.com/a?b=c#d",
            "http://localhost:8080",
            "mailto:me@example.com",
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
            "https://exa mple.com",
            "https://example.com\n",
            "1http://x",
            "https:",
            ":x",
        ] {
            assert!(!url_is_openable(bad), "{bad:?}");
        }
    }
}
