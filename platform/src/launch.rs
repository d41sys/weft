//! What is handed to the application to open: a link of a scheme it claims, or files it was
//! chosen to open.
//!
//! On macOS the system hands them to the running application (and to one that is just starting,
//! before its first window) through the application's delegate; on Windows and Linux they are
//! the arguments of the launch (the first launch's own, and, with `instance`, the second's). The
//! scene hears all of them as `OpenTarget`s through one function, `on_open`, and `targets_from_args`
//! is how an argument list becomes them.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What was handed to the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenTarget {
    /// A link of a scheme the application claims.
    Url(String),
    /// A file the application was asked to open.
    File(PathBuf),
}

/// What is called with the targets the system hands the application.
pub(crate) type OpenCall = Arc<dyn Fn(Vec<OpenTarget>) + Send + Sync>;

static OPEN: Mutex<Option<OpenCall>> = Mutex::new(None);

/// Whether `text` begins with a scheme (`bate:`), which is at least two letters so that a drive
/// (`C:\`) is not one.
fn scheme_of(text: &str) -> Option<&str> {
    let (scheme, rest) = text.split_once(':')?;
    let mut chars = scheme.chars();
    let first = chars.next()?;
    let valid = first.is_ascii_alphabetic()
        && scheme.len() >= 2
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    (valid && !rest.is_empty()).then_some(scheme)
}

fn hex(b: u8) -> Option<u8> {
    char::from(b).to_digit(16).map(|d| d as u8)
}

/// The path a `file:` link names, parsed per RFC 8089 with its percent escapes undone.
///
/// Only local `file://` links with an empty host (`file:///...`) or `localhost`
/// (`file://localhost/...`, case-insensitive) are accepted. Bare `file:...` links without `//`,
/// remote hosts, leading `//` or `/\` (UNC/network) paths, and NUL bytes (literal or `%00`) are
/// rejected. Any `?query` or `#fragment` is stripped before percent-decoding.
fn path_of_file_link(link: &str) -> Option<PathBuf> {
    if link.contains('\0') {
        return None;
    }
    let (scheme, rest) = link.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("file") {
        return None;
    }
    let after_slashes = rest.strip_prefix("//")?;
    let before_qf = match after_slashes.find(['?', '#']) {
        Some(i) => &after_slashes[..i],
        None => after_slashes,
    };
    let slash = before_qf.find('/')?;
    let host = &before_qf[..slash];
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return None;
    }
    let path = &before_qf[slash..];
    // RFC 8089 `path-absolute` cannot start with `//` (which would represent a UNC/network path
    // or malformed `file:////...`); `/\` also normalizes to a UNC path on Windows.
    if path.starts_with("//") || path.starts_with("/\\") {
        return None;
    }
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Some(v) = hex(bytes[i + 1])
                .zip(hex(bytes[i + 2]))
                .map(|(h, l)| h * 16 + l)
        {
            if v == 0 {
                return None;
            }
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let decoded = String::from_utf8(out).ok()?;
    if decoded.starts_with("//") || decoded.starts_with("/\\") {
        return None;
    }
    Some(PathBuf::from(decoded))
}

/// The targets an argument list hands over: an argument that begins with a scheme in `schemes`
/// (compared without case) is a link, a `file:` link and any other argument that is not an
/// option (it does not begin with `-`) is a file. Empty arguments are dropped.
pub fn targets_from_args(args: &[String], schemes: &[String]) -> Vec<OpenTarget> {
    args.iter()
        .filter(|a| !a.is_empty() && !a.starts_with('-'))
        .filter_map(|arg| match scheme_of(arg) {
            Some(scheme) if scheme.eq_ignore_ascii_case("file") => {
                path_of_file_link(arg).map(OpenTarget::File)
            }
            Some(scheme) if schemes.iter().any(|s| s.eq_ignore_ascii_case(scheme)) => {
                Some(OpenTarget::Url(arg.clone()))
            }
            // A scheme the app does not claim is not for it; a path with a colon in it is.
            Some(_) if !std::path::Path::new(arg).exists() => None,
            _ => Some(OpenTarget::File(PathBuf::from(arg))),
        })
        .collect()
}

/// Sets what is called with the targets the system hands the application, from the loop of the
/// main thread: a link or file of the Dock or Finder (macOS), or what a second launch passes
/// when `instance` is used. Targets that came before this is set are not kept.
pub fn on_open(call: impl Fn(Vec<OpenTarget>) + Send + Sync + 'static) {
    *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(call));
    imp::install();
}

/// Hands `targets` to what `on_open` set.
#[cfg(target_os = "macos")]
pub(crate) fn deliver(targets: Vec<OpenTarget>) {
    if targets.is_empty() {
        return;
    }
    let call = OPEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(call) = call {
        call(targets);
    }
}

#[cfg(target_os = "macos")]
pub(crate) use imp::announce_launch;

/// How long a second launch waits for the system to hand it what it was opened with.
#[cfg(target_os = "macos")]
const PENDING_WAIT: std::time::Duration = std::time::Duration::from_millis(300);

/// What a second launch hands the running copy: its arguments, then what the system handed it
/// as it started, each once. macOS gives a starting application its links and files as events
/// (`application:openURLs:`), not as arguments, so they are waited for here, a short while.
pub fn handoff_args(args: &[String]) -> Vec<String> {
    #[cfg(target_os = "macos")]
    let pending = imp::pending(PENDING_WAIT);
    #[cfg(not(target_os = "macos"))]
    let pending = Vec::new();
    merge(args, pending)
}

/// `args`, then each of `targets` as an argument that `targets_from_args` reads back, when it
/// is not one of them already.
fn merge(args: &[String], targets: Vec<OpenTarget>) -> Vec<String> {
    let mut out = args.to_vec();
    for target in targets {
        let arg = match target {
            OpenTarget::Url(url) => url,
            OpenTarget::File(path) => path.to_string_lossy().into_owned(),
        };
        if !out.contains(&arg) {
            out.push(arg);
        }
    }
    out
}

/// Calls `step` with what is left of `wait`, a slice of it at a time, until it gives targets or
/// the time is up.
#[cfg(any(target_os = "macos", test))]
fn gather(
    wait: std::time::Duration,
    mut step: impl FnMut(std::time::Duration) -> Vec<OpenTarget>,
) -> Vec<OpenTarget> {
    const SLICE: std::time::Duration = std::time::Duration::from_millis(50);
    let until = std::time::Instant::now() + wait;
    loop {
        let left = until.saturating_duration_since(std::time::Instant::now());
        let got = step(left.min(SLICE));
        if !got.is_empty() || left.is_zero() {
            return got;
        }
    }
}

/// Validates `scheme` per RFC 3986 (`[a-zA-Z][a-zA-Z0-9+.-]*`).
fn check_scheme(scheme: &str) -> Result<(), String> {
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if valid {
        Ok(())
    } else {
        Err(format!(
            "{scheme:?} is not a valid URL scheme (ASCII letter followed by letters, digits, +, -, .)"
        ))
    }
}

/// Escapes `raw` for placement inside a double-quoted argument of a Freedesktop `.desktop`
/// `Exec=` key: first per the `Exec` quoting and field-code rules (`\`, `"`, `` ` ``, `$`
/// prefixed with `\`, `%` doubled to `%%`), then per the `.desktop` string-value rule (`\` -> `\\`).
#[cfg(any(desktop_unix, test))]
pub(crate) fn escape_desktop_exec(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\\\\\"),
            '"' => out.push_str("\\\\\""),
            '`' => out.push_str("\\\\`"),
            '$' => out.push_str("\\\\$"),
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out
}

/// Formats the Windows `shell\open\command` value for `exe`, refusing characters that would
/// break out of the double-quoted command string or inject control bytes.
#[cfg(any(target_os = "windows", test))]
fn windows_scheme_command(exe: &std::path::Path) -> Result<String, String> {
    let raw = exe.display().to_string();
    if raw.is_empty() || raw.contains(['"', '\r', '\n', '\0']) || raw.ends_with('\\') {
        return Err(format!(
            "{exe:?} cannot be placed in a Windows scheme command"
        ));
    }
    Ok(format!("\"{raw}\" \"%1\""))
}

/// Makes this application the one the system opens links of `scheme` with, where the program can
/// say so itself: Windows (the current user's registry) and Linux (a desktop entry and
/// `xdg-mime`). `exe` is what runs, `id` names the entry. On macOS a scheme is claimed in the
/// bundle's `Info.plist` (`CFBundleURLTypes`): `Ok` when the running bundle's has it, else `Err`
/// says so; a page has none.
pub fn claim_scheme(id: &str, scheme: &str, exe: &std::path::Path) -> Result<(), String> {
    crate::login::check_id(id)?;
    check_scheme(scheme)?;
    let raw_exe = exe.display().to_string();
    if raw_exe.is_empty() || raw_exe.contains(['\r', '\n', '\0']) {
        return Err(format!("{exe:?} cannot be registered as a scheme handler"));
    }
    imp::claim_scheme(id, scheme, exe)
}

/// The text of the desktop entry that claims `schemes` for `exe`.
#[cfg(any(desktop_unix, test))]
pub(crate) fn desktop_entry(
    name: &str,
    exe: &std::path::Path,
    schemes: &[&str],
) -> Result<String, String> {
    if name.is_empty() || name.contains(['\r', '\n', '\0']) {
        return Err(format!("{name:?} cannot be placed in a desktop entry Name"));
    }
    let raw_exe = exe.display().to_string();
    if raw_exe.is_empty() || raw_exe.contains(['\r', '\n', '\0']) {
        return Err(format!("{exe:?} cannot be placed in a desktop entry Exec"));
    }
    let mut mimes = String::new();
    for s in schemes {
        check_scheme(s)?;
        mimes.push_str("x-scheme-handler/");
        mimes.push_str(s);
        mimes.push(';');
    }
    let exec = escape_desktop_exec(&raw_exe);
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec=\"{exec}\" %U\nNoDisplay=true\nMimeType={mimes}\n"
    ))
}

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, LazyLock, Mutex};
    use std::time::Duration;

    use objc2::declare::ClassBuilder;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{MainThreadMarker, NSArray, NSBundle, NSDictionary, NSString, NSURL};

    use super::{OPEN, OpenTarget, deliver, gather};
    use crate::delegate::{self, Method};

    /// `application:openURLs:`: links and files of the system's open events.
    extern "C" fn open_urls(_: *mut AnyObject, _: Sel, _: *mut AnyObject, urls: *mut AnyObject) {
        // SAFETY: the system passes an array of URLs, valid for the call.
        let urls: Option<&NSArray<NSURL>> = unsafe { urls.cast::<NSArray<NSURL>>().as_ref() };
        let Some(urls) = urls else {
            return;
        };
        let targets = urls
            .iter()
            .filter_map(|url| {
                if url.isFileURL() {
                    url.path()
                        .map(|p| OpenTarget::File(std::path::PathBuf::from(p.to_string())))
                } else {
                    url.absoluteString().map(|s| OpenTarget::Url(s.to_string()))
                }
            })
            .collect();
        deliver(targets);
    }

    /// `application:openFiles:`: files, which the system then wants to be told were opened.
    extern "C" fn open_files(
        _: *mut AnyObject,
        _: Sel,
        app: *mut AnyObject,
        files: *mut AnyObject,
    ) {
        // SAFETY: the system passes an array of strings, valid for the call.
        let files: Option<&NSArray<NSString>> =
            unsafe { files.cast::<NSArray<NSString>>().as_ref() };
        if let Some(files) = files {
            deliver(
                files
                    .iter()
                    .map(|f| OpenTarget::File(std::path::PathBuf::from(f.to_string())))
                    .collect(),
            );
        }
        // 0 is `NSApplicationDelegateReplySuccess`.
        // SAFETY: `app` is the application, which the system gives to its delegate.
        unsafe {
            let _: () = objc2::msg_send![app, replyToOpenOrPrint: 0usize];
        }
    }

    /// The shape of the two delegate methods that hand the program links and files.
    type Open = extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject);

    pub(super) fn install() {
        // SAFETY: the functions have the arguments of their selectors.
        let (urls, files): (unsafe extern "C-unwind" fn(), unsafe extern "C-unwind" fn()) = unsafe {
            (
                std::mem::transmute::<Open, unsafe extern "C-unwind" fn()>(open_urls),
                std::mem::transmute::<Open, unsafe extern "C-unwind" fn()>(open_files),
            )
        };
        delegate::add(&[
            Method {
                sel: sel!(application:openURLs:),
                types: "v@:@@",
                imp: urls,
            },
            Method {
                sel: sel!(application:openFiles:),
                types: "v@:@@",
                imp: files,
            },
        ]);
    }

    /// An object that answers the two open methods, for a launch that has no delegate yet. It is
    /// made once and kept for the life of the program, as the application does not own its
    /// delegate.
    fn catcher() -> Option<&'static AnyObject> {
        static CATCHER: LazyLock<usize> = LazyLock::new(|| {
            let Some(mut builder) = ClassBuilder::new(c"WeftOpenCatcher", class!(NSObject)) else {
                return 0;
            };
            // SAFETY: the functions have the arguments and result their selectors' encodings say.
            unsafe {
                builder.add_method(sel!(application:openURLs:), open_urls as Open);
                builder.add_method(sel!(application:openFiles:), open_files as Open);
            }
            let class: &'static AnyClass = builder.register();
            // SAFETY: a plain `new` of an `NSObject` subclass; the object is leaked on purpose.
            let object: Retained<AnyObject> = unsafe { msg_send![class, new] };
            Retained::into_raw(object) as usize
        });
        let at = *CATCHER;
        // SAFETY: `at` is zero or a leaked, never freed object.
        (at != 0).then(|| unsafe { &*(at as *const AnyObject) })
    }

    /// Whether `pending` finished the application's launch, which its loop then does not again.
    static LAUNCHED: AtomicBool = AtomicBool::new(false);

    /// What the system hands a starting application as events, before its loop runs: the
    /// application finishes launching with a delegate that takes them, and its loop runs until
    /// they come or `wait` passes. The events are answered, which the launching program waits
    /// for. Off the main thread there is no application to ask, and nothing comes.
    pub(super) fn pending(wait: Duration) -> Vec<OpenTarget> {
        let Some(mtm) = MainThreadMarker::new() else {
            return Vec::new();
        };
        let Some(catcher) = catcher() else {
            return Vec::new();
        };
        let got: Arc<Mutex<Vec<OpenTarget>>> = Arc::default();
        let into = Arc::clone(&got);
        let before = OPEN
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Arc::new(move |targets: Vec<OpenTarget>| {
                into.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .extend(targets);
            }));
        let app = NSApplication::sharedApplication(mtm);
        let mode = NSString::from_str("kCFRunLoopDefaultMode");
        // SAFETY: setters and the documented way to run the loop by hand, on the main thread,
        // with the types the methods take. The delegate is kept for the life of the program.
        unsafe {
            let _: () = msg_send![&*app, setDelegate: catcher];
            let _: () = msg_send![&*app, finishLaunching];
            LAUNCHED.store(true, Ordering::Relaxed);
        }
        let found = gather(wait, |slice| {
            // SAFETY: as above; an event that comes is dispatched as the loop would.
            unsafe {
                let until: Retained<AnyObject> =
                    msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: slice.as_secs_f64()];
                let event: Option<Retained<AnyObject>> = msg_send![
                    &*app,
                    nextEventMatchingMask: usize::MAX,
                    untilDate: &*until,
                    inMode: &*mode,
                    dequeue: true
                ];
                if let Some(event) = event {
                    let _: () = msg_send![&*app, sendEvent: &*event];
                }
            }
            std::mem::take(&mut *got.lock().unwrap_or_else(|e| e.into_inner()))
        });
        // SAFETY: a setter of the application, on the main thread.
        unsafe {
            let none: *const AnyObject = std::ptr::null();
            let _: () = msg_send![&*app, setDelegate: none];
        }
        *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = before;
        found
    }

    /// Says again that the application finished launching, once its loop runs, when `pending`
    /// did it before the window library set its delegate: the running copy did not take the
    /// launch, and this one opens its own window. An application posts
    /// `applicationDidFinishLaunching:` once, on the first `finishLaunching`; `run` does not post
    /// it again, and the window library starts on it.
    pub(crate) fn announce_launch() {
        if !LAUNCHED.swap(false, Ordering::Relaxed) {
            return;
        }
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        let name = NSString::from_str("NSApplicationDidFinishLaunchingNotification");
        // SAFETY: plain constructors and a delayed post on the main thread's loop, with the
        // types the methods take; the loop keeps the notification until it is posted.
        unsafe {
            let note: Retained<AnyObject> =
                msg_send![class!(NSNotification), notificationWithName: &*name, object: &*app];
            let center: Retained<AnyObject> =
                msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![
                &*center,
                performSelector: sel!(postNotification:),
                withObject: &*note,
                afterDelay: 0.0f64
            ];
        }
    }

    /// A program cannot claim a scheme on macOS: the `Info.plist` of its bundle does, and this
    /// says whether it has.
    pub(super) fn claim_scheme(_: &str, scheme: &str, _: &std::path::Path) -> Result<(), String> {
        let bundle = NSBundle::mainBundle();
        let claimed = bundle
            .objectForInfoDictionaryKey(&NSString::from_str("CFBundleURLTypes"))
            .and_then(|types| types.downcast::<NSArray>().ok())
            .is_some_and(|types| {
                types.iter().any(|kind| {
                    kind.downcast_ref::<NSDictionary>()
                        .and_then(|kind| {
                            kind.objectForKey(&NSString::from_str("CFBundleURLSchemes"))
                        })
                        .and_then(|schemes| schemes.downcast::<NSArray>().ok())
                        .is_some_and(|schemes| {
                            schemes.iter().any(|s| {
                                s.downcast_ref::<NSString>()
                                    .is_some_and(|s| s.to_string().eq_ignore_ascii_case(scheme))
                            })
                        })
                })
            });
        if claimed {
            Ok(())
        } else {
            Err(format!(
                "a link scheme is claimed in the bundle's Info.plist (CFBundleURLTypes, `{scheme}`)"
            ))
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use crate::registry;

    pub(super) fn install() {}

    pub(super) fn claim_scheme(_: &str, scheme: &str, exe: &std::path::Path) -> Result<(), String> {
        let command = super::windows_scheme_command(exe)?;
        let root = format!("Software\\Classes\\{scheme}");
        registry::set_string(&root, "", &format!("URL:{scheme}"))?;
        registry::set_string(&root, "URL Protocol", "")?;
        registry::set_string(&format!("{root}\\shell\\open\\command"), "", &command)
    }
}

#[cfg(desktop_unix)]
mod imp {
    pub(super) fn install() {}

    pub(super) fn claim_scheme(
        id: &str,
        scheme: &str,
        exe: &std::path::Path,
    ) -> Result<(), String> {
        let home = std::env::var_os("XDG_DATA_HOME")
            .filter(|d| !d.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".local/share"))
            })
            .ok_or("no data directory to put a desktop entry in")?;
        let dir = home.join("applications");
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
        let file = format!("{id}.desktop");
        let path = dir.join(&file);
        let text = super::desktop_entry(id, exe, &[scheme])?;
        std::fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        let status = std::process::Command::new("xdg-mime")
            .args(["default", &file, &format!("x-scheme-handler/{scheme}")])
            .status()
            .map_err(|e| format!("cannot run xdg-mime: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("xdg-mime default exited with {status}"))
        }
    }
}

#[cfg(mobile)]
mod imp {
    pub(super) fn install() {}

    pub(super) fn claim_scheme(_: &str, _: &str, _: &std::path::Path) -> Result<(), String> {
        Err("a phone's app claims its link schemes in its manifest, not at run time".into())
    }
}

#[cfg(target_family = "wasm")]
mod imp {
    pub(super) fn install() {}

    pub(super) fn claim_scheme(_: &str, _: &str, _: &std::path::Path) -> Result<(), String> {
        Err("a page cannot claim a link scheme here (registerProtocolHandler is the page's)".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn a_handoff_is_the_arguments_then_what_came_as_events_each_once() {
        let merged = merge(
            &args(&["bate://chat/1", "--dark"]),
            vec![
                OpenTarget::Url("bate://chat/1".into()),
                OpenTarget::Url("bate://chat/2".into()),
                OpenTarget::File("/tmp/notes ü.txt".into()),
            ],
        );
        assert_eq!(
            merged,
            args(&[
                "bate://chat/1",
                "--dark",
                "bate://chat/2",
                "/tmp/notes ü.txt"
            ])
        );
        assert_eq!(
            targets_from_args(&merged, &["bate".into()])[1..],
            [
                OpenTarget::Url("bate://chat/2".into()),
                OpenTarget::File("/tmp/notes ü.txt".into())
            ]
        );
        assert_eq!(merge(&args(&["a"]), Vec::new()), args(&["a"]));
    }

    #[test]
    fn waiting_for_events_ends_with_what_came_or_with_nothing_when_the_time_is_up() {
        let wait = std::time::Duration::from_millis(60);
        let start = std::time::Instant::now();
        let mut steps = 0;
        let none = gather(wait, |slice| {
            assert!(slice <= wait);
            steps += 1;
            std::thread::sleep(slice);
            Vec::new()
        });
        assert!(none.is_empty());
        assert!(start.elapsed() >= wait);
        assert!(steps >= 2, "the wait is run in slices");

        let mut calls = 0;
        let got = gather(std::time::Duration::from_secs(10), |_| {
            calls += 1;
            if calls == 2 {
                vec![OpenTarget::Url("bate://x".into())]
            } else {
                Vec::new()
            }
        });
        assert_eq!(got, [OpenTarget::Url("bate://x".into())]);
        assert_eq!(calls, 2);
    }

    #[test]
    fn a_claimed_scheme_is_a_link_and_a_path_is_a_file() {
        let schemes = ["bate".to_string()];
        let got = targets_from_args(
            &args(&[
                "bate://chat/7?x=1",
                "BATE:open",
                "notes.txt",
                "C:\\docs\\a.md",
            ]),
            &schemes,
        );
        assert_eq!(
            got,
            [
                OpenTarget::Url("bate://chat/7?x=1".into()),
                OpenTarget::Url("BATE:open".into()),
                OpenTarget::File("notes.txt".into()),
                OpenTarget::File("C:\\docs\\a.md".into()),
            ]
        );
    }

    #[test]
    fn options_empty_arguments_and_foreign_schemes_are_not_targets() {
        let schemes = ["bate".to_string()];
        let got = targets_from_args(
            &args(&["--verbose", "-psn_0_1", "", "https://example.com", "a.txt"]),
            &schemes,
        );
        assert_eq!(got, [OpenTarget::File("a.txt".into())]);
    }

    #[test]
    fn a_file_link_is_the_file_it_names() {
        let got = targets_from_args(
            &args(&[
                "file:///tmp/a.txt",
                "file:///tmp/a%20b.txt",
                "file://localhost/x/y",
                "FILE://LOCALHOST/x/z",
                "file:///C:/Users/a.txt",
                "file:///C:/Users/a%20b.txt",
            ]),
            &[],
        );
        assert_eq!(
            got,
            [
                OpenTarget::File("/tmp/a.txt".into()),
                OpenTarget::File("/tmp/a b.txt".into()),
                OpenTarget::File("/x/y".into()),
                OpenTarget::File("/x/z".into()),
                OpenTarget::File("/C:/Users/a.txt".into()),
                OpenTarget::File("/C:/Users/a b.txt".into()),
            ]
        );
    }

    #[test]
    fn file_links_strip_query_and_fragment_before_percent_decoding() {
        assert_eq!(
            path_of_file_link("file:///tmp/a%20b.txt?foo=bar#sec"),
            Some(PathBuf::from("/tmp/a b.txt"))
        );
        assert_eq!(
            path_of_file_link("file:///tmp/a%3Fb%23c.txt?q=1#f"),
            Some(PathBuf::from("/tmp/a?b#c.txt"))
        );
        assert_eq!(
            path_of_file_link("file://localhost/x/y#frag?notquery"),
            Some(PathBuf::from("/x/y"))
        );
    }

    #[test]
    fn file_links_reject_remote_hosts_bare_paths_unc_and_nuls() {
        for bad in [
            "file://evil.com/etc/passwd",
            "file://127.0.0.1/etc/passwd",
            "file://user@localhost/etc/passwd",
            "file://localhost:80/etc/passwd",
            "file:relative/path",
            "file:/etc/passwd",
            "file://",
            "file://localhost",
            "file://localhost?q=/etc/passwd",
            "file:////tmp/a.txt",
            "file:////evil.com/share/a.txt",
            "file://localhost//tmp/a.txt",
            "file:///%2Ftmp/a.txt",
            "file://localhost/%2fevil.com/share/a.txt",
            "file:///%5Cevil.com/share/a.txt",
            "file:///%5cevil.com/share/a.txt",
            "file:///\\evil.com/share/a.txt",
            "file:///\\\\evil.com/share/a.txt",
            "file:///%5C%5Cevil.com/share/a.txt",
            "file://localhost/%5Cevil.com/share/a.txt",
            "file://localhost/\\evil.com/share/a.txt",
            "file://\\evil.com/share/a.txt",
            "file:///\\?\\C:\\Users\\a.txt",
            "file:///%5C.%5Cpipe%5Cevil",
            "file:///tmp/a%00b.txt",
            "file:///tmp/a\0b.txt",
            "http://localhost/etc/passwd",
        ] {
            assert_eq!(path_of_file_link(bad), None, "should reject {bad:?}");
        }
        // Foreign/invalid `file:` links are dropped rather than falling through as raw paths.
        assert!(
            targets_from_args(
                &args(&[
                    "file://evil.com/etc/passwd",
                    "file:////tmp/a.txt",
                    "file:///%5Cevil.com/share/a.txt",
                    "file:///\\evil.com/share/a.txt",
                    "file:relative/path",
                    "file:///tmp/a%00b.txt",
                ]),
                &[],
            )
            .is_empty()
        );
    }

    #[test]
    fn the_desktop_entry_claims_each_scheme_for_the_program() {
        let text = desktop_entry(
            "app.one",
            std::path::Path::new("/opt/my app/bin"),
            &["bate", "bt"],
        )
        .unwrap();
        assert!(text.contains("Exec=\"/opt/my app/bin\" %U\n"));
        assert!(text.contains("MimeType=x-scheme-handler/bate;x-scheme-handler/bt;\n"));
    }

    #[test]
    fn desktop_entry_escapes_exec_specials_and_rejects_injection() {
        let text = desktop_entry(
            "app.one",
            std::path::Path::new("/opt/a\"b`c$d%U\\e"),
            &["my+scheme-1.0"],
        )
        .unwrap();
        assert!(text.contains("Exec=\"/opt/a\\\\\"b\\\\`c\\\\$d%%U\\\\\\\\e\" %U\n"));

        // Reject control characters / INI injection in name, exe, and schemes.
        let ok_exe = std::path::Path::new("/opt/app/bin");
        assert!(desktop_entry("", ok_exe, &["bate"]).is_err());
        assert!(desktop_entry("app\nExec=evil", ok_exe, &["bate"]).is_err());
        assert!(desktop_entry("app\rExec=evil", ok_exe, &["bate"]).is_err());
        assert!(desktop_entry("app\0", ok_exe, &["bate"]).is_err());
        assert!(desktop_entry("app", std::path::Path::new("/opt/a\nb"), &["bate"]).is_err());
        assert!(desktop_entry("app", std::path::Path::new("/opt/a\rb"), &["bate"]).is_err());
        assert!(desktop_entry("app", std::path::Path::new("/opt/a\0b"), &["bate"]).is_err());
        assert!(desktop_entry("app", std::path::Path::new(""), &["bate"]).is_err());
        assert!(desktop_entry("app", ok_exe, &["bate\nExec=evil"]).is_err());
        assert!(desktop_entry("app", ok_exe, &["bate;text/plain"]).is_err());
    }

    #[test]
    fn claim_scheme_and_scheme_validation_reject_traversal_and_injection() {
        for bad_scheme in [
            "",
            "1abc",
            "-abc",
            ".abc",
            "+abc",
            "a\\..\\evil",
            "a/b",
            "a b",
            "a\nb",
            "a\rb",
            "a\0b",
            "a:b",
            "a;b",
        ] {
            assert!(
                check_scheme(bad_scheme).is_err(),
                "should reject scheme {bad_scheme:?}"
            );
        }
        for good_scheme in ["a", "bate", "my+app-1.0", "HTTP"] {
            assert!(
                check_scheme(good_scheme).is_ok(),
                "should accept scheme {good_scheme:?}"
            );
        }

        let ok_exe = std::path::Path::new("/opt/app/bin");
        assert!(claim_scheme("../../.config/autostart/evil", "bate", ok_exe).is_err());
        assert!(claim_scheme(".evil", "bate", ok_exe).is_err());
        assert!(claim_scheme("..", "bate", ok_exe).is_err());
        assert!(claim_scheme("app.one", "bad\\scheme", ok_exe).is_err());
        assert!(claim_scheme("app.one", "bate", std::path::Path::new("/opt/a\nb")).is_err());
    }

    #[test]
    fn windows_scheme_command_rejects_quotes_and_control_chars() {
        assert_eq!(
            windows_scheme_command(std::path::Path::new("C:\\Program Files\\App\\app.exe"))
                .unwrap(),
            "\"C:\\Program Files\\App\\app.exe\" \"%1\""
        );
        for bad in [
            "",
            "C:\\app\" /c calc.exe",
            "C:\\app\r\n.exe",
            "C:\\app\0.exe",
            "C:\\dir\\",
        ] {
            assert!(
                windows_scheme_command(std::path::Path::new(bad)).is_err(),
                "should reject {bad:?}"
            );
        }
    }
}
