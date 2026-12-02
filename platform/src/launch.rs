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

/// The path a `file:` link names, with its percent escapes undone.
fn path_of_file_link(link: &str) -> Option<PathBuf> {
    let rest = link.get(5..).filter(|_| scheme_of(link).is_some())?;
    let mut path = rest.trim_start_matches("//");
    // `file://host/path` and `file:///path`: the host, when there is one, is this machine's.
    if !path.starts_with('/')
        && let Some(slash) = path.find('/')
    {
        path = &path[slash..];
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
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok().map(PathBuf::from)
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

/// Makes this application the one the system opens links of `scheme` with, where the program can
/// say so itself: Windows (the current user's registry) and Linux (a desktop entry and
/// `xdg-mime`). `exe` is what runs, `id` names the entry. On macOS a scheme is claimed in the
/// bundle's `Info.plist` (`CFBundleURLTypes`) and `Err` says so; a page has none.
pub fn claim_scheme(id: &str, scheme: &str, exe: &std::path::Path) -> Result<(), String> {
    imp::claim_scheme(id, scheme, exe)
}

/// The text of the desktop entry that claims `schemes` for `exe`.
#[cfg(any(desktop_unix, test))]
pub(crate) fn desktop_entry(name: &str, exe: &std::path::Path, schemes: &[&str]) -> String {
    let mimes: String = schemes
        .iter()
        .map(|s| format!("x-scheme-handler/{s};"))
        .collect();
    let exec = exe
        .display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec=\"{exec}\" %U\nNoDisplay=true\nMimeType={mimes}\n"
    )
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::runtime::{AnyObject, Sel};
    use objc2::sel;
    use objc2_foundation::{NSArray, NSString, NSURL};

    use super::{OpenTarget, deliver};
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
                // SAFETY: plain getters of a URL.
                unsafe {
                    if url.isFileURL() {
                        url.path()
                            .map(|p| OpenTarget::File(std::path::PathBuf::from(p.to_string())))
                    } else {
                        url.absoluteString().map(|s| OpenTarget::Url(s.to_string()))
                    }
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
        let (urls, files): (unsafe extern "C" fn(), unsafe extern "C" fn()) = unsafe {
            (
                std::mem::transmute::<Open, unsafe extern "C" fn()>(open_urls),
                std::mem::transmute::<Open, unsafe extern "C" fn()>(open_files),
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

    pub(super) fn claim_scheme(_: &str, scheme: &str, _: &std::path::Path) -> Result<(), String> {
        Err(format!(
            "a link scheme is claimed in the bundle's Info.plist (CFBundleURLTypes, `{scheme}`)"
        ))
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use crate::registry;

    pub(super) fn install() {}

    pub(super) fn claim_scheme(_: &str, scheme: &str, exe: &std::path::Path) -> Result<(), String> {
        let root = format!("Software\\Classes\\{scheme}");
        registry::set_string(&root, "", &format!("URL:{scheme}"))?;
        registry::set_string(&root, "URL Protocol", "")?;
        registry::set_string(
            &format!("{root}\\shell\\open\\command"),
            "",
            &format!("\"{}\" \"%1\"", exe.display()),
        )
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
        std::fs::write(&path, super::desktop_entry(id, exe, &[scheme]))
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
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
            &args(&["file:///tmp/a%20b.txt", "file://localhost/x/y"]),
            &[],
        );
        assert_eq!(
            got,
            [
                OpenTarget::File("/tmp/a b.txt".into()),
                OpenTarget::File("/x/y".into())
            ]
        );
    }

    #[test]
    fn the_desktop_entry_claims_each_scheme_for_the_program() {
        let text = desktop_entry(
            "app.one",
            std::path::Path::new("/opt/my app/bin"),
            &["bate", "bt"],
        );
        assert!(text.contains("Exec=\"/opt/my app/bin\" %U\n"));
        assert!(text.contains("MimeType=x-scheme-handler/bate;x-scheme-handler/bt;\n"));
    }
}
