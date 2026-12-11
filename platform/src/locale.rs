//! The languages the person prefers, most wanted first, as BCP 47 tags (`vi-VN`, `en-GB`).
//!
//! `preferred` reads them from the system and `watch` calls a function when they change, so that
//! a window that runs while the person changes the language follows it (the toolkit gives the
//! list to the scene, which says the words of the language it has a catalog for and writes
//! numbers, dates and lists as the first does). Each system says it its own way (see the table in
//! the README):
//!
//! | | where | a change while the app runs |
//! |---|---|---|
//! | macOS, iOS | `NSLocale.preferredLanguages` | the locale notification |
//! | Windows | the user's preferred UI languages | read again when a window gets the focus |
//! | Linux | `LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG` | none: the environment is fixed when the process starts |
//! | Android | the configuration's locale list | read again when the window gets the focus back |
//! | a page | `navigator.languages` | the `languagechange` event |
//!
//! An empty list is what a system that says nothing gives.

use std::sync::Arc;

/// A function the system's changes call, on a thread of its choosing.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// The languages the person prefers, most wanted first. Empty when the system does not say.
pub fn preferred() -> Vec<String> {
    clean(imp::preferred())
}

/// Has `changed` called when the list may have changed, on a thread of the system's choosing.
/// Call it once for the process.
pub fn watch(changed: Changed) {
    imp::watch(changed);
}

/// The tags written as BCP 47 has them (`_` is `-`, no encoding or modifier), without the empty
/// ones, the C locale and repeats.
fn clean(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag
            .split(['.', '@'])
            .next()
            .unwrap_or("")
            .trim()
            .replace('_', "-");
        if tag.is_empty()
            || tag == "C"
            || tag == "POSIX"
            || out.iter().any(|x| x.eq_ignore_ascii_case(&tag))
        {
            continue;
        }
        out.push(tag);
    }
    out
}

/// What the variables a Unix program is told its language by say, as the list of a person's
/// languages: the first set of `LC_ALL`, `LC_MESSAGES` and `LANG` is the language, and `LANGUAGE`
/// (a list with colons, which the C library honours unless the language is `C`) comes before it.
pub fn from_environment(
    language: Option<&str>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> Vec<String> {
    fn set(v: Option<&str>) -> Option<&str> {
        v.filter(|v| !v.is_empty())
    }
    let Some(main) = set(lc_all).or(set(lc_messages)).or(set(lang)) else {
        return Vec::new();
    };
    let main_base = main.split(['.', '@']).next().unwrap_or("").trim();
    if main_base == "C" || main_base == "POSIX" {
        return Vec::new();
    }
    let mut out: Vec<String> = set(language)
        .map(|l| l.split(':').map(str::to_string).collect())
        .unwrap_or_default();
    out.push(main.to_string());
    clean(out)
}

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod imp {
    use block2::RcBlock;
    use objc2::class;
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2_foundation::{NSArray, NSNotification, NSNotificationCenter, NSString};

    use super::Changed;

    pub(super) fn preferred() -> Vec<String> {
        // SAFETY: a class method that returns an array of strings, which is read at once.
        unsafe {
            let languages: Retained<NSArray<NSString>> =
                msg_send![class!(NSLocale), preferredLanguages];
            languages.iter().map(|s| s.to_string()).collect()
        }
    }

    pub(super) fn watch(changed: Changed) {
        let block = RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| changed());
        // SAFETY: the centre copies the block and keeps the observer for the life of the process.
        unsafe {
            let token = NSNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(&NSString::from_str("NSCurrentLocaleDidChangeNotification")),
                    None,
                    None,
                    &block,
                );
            std::mem::forget(token);
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    use super::Changed;

    pub(super) fn preferred() -> Vec<String> {
        let (mut count, mut len) = (0u32, 0u32);
        // SAFETY: the first call asks for the size of the buffer, which takes no buffer; the second
        // fills one of that many `u16`s, and the count and size are written through live pointers.
        unsafe {
            if GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                std::ptr::null_mut(),
                &mut len,
            ) == 0
                || len == 0
            {
                return Vec::new();
            }
            let mut buffer = vec![0u16; len as usize];
            if GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                buffer.as_mut_ptr(),
                &mut len,
            ) == 0
            {
                return Vec::new();
            }
            multi_string(&buffer)
        }
    }

    /// The strings of a buffer of strings that each end in a NUL and that ends in an empty one.
    fn multi_string(buffer: &[u16]) -> Vec<String> {
        buffer
            .split(|&c| c == 0)
            .take_while(|s| !s.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }

    /// Windows has a broadcast when the user's locale changes, but the window system the toolkit
    /// uses does not pass it on: the list is read again when a window gets the focus.
    pub(super) fn watch(_: Changed) {}

    #[cfg(test)]
    mod tests {
        #[test]
        fn a_multi_string_is_cut_at_its_empty_one() {
            let buffer: Vec<u16> = "vi-VN\0en-US\0\0".encode_utf16().collect();
            assert_eq!(super::multi_string(&buffer), ["vi-VN", "en-US"]);
        }
    }
}

#[cfg(desktop_unix)]
mod imp {
    use super::Changed;

    pub(super) fn preferred() -> Vec<String> {
        let var = |name: &str| std::env::var(name).ok();
        super::from_environment(
            var("LANGUAGE").as_deref(),
            var("LC_ALL").as_deref(),
            var("LC_MESSAGES").as_deref(),
            var("LANG").as_deref(),
        )
    }

    /// The environment of a process does not change after it starts.
    pub(super) fn watch(_: Changed) {}
}

#[cfg(target_os = "android")]
mod imp {
    use super::Changed;

    pub(super) fn preferred() -> Vec<String> {
        crate::mobile::android::locales()
    }

    /// The activity is told of a change of configuration when it comes back to the front; the
    /// list is read again when the window gets the focus.
    pub(super) fn watch(_: Changed) {}
}

#[cfg(target_family = "wasm")]
mod imp {
    use super::Changed;

    pub(super) fn preferred() -> Vec<String> {
        crate::web::media::languages()
    }

    /// The window's `languagechange` event has a listener of its own (`web::media::watch`).
    pub(super) fn watch(_: Changed) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_says_the_language_and_the_list_before_it() {
        assert_eq!(
            from_environment(Some("vi:en_GB"), None, None, Some("vi_VN.UTF-8")),
            ["vi", "en-GB", "vi-VN"]
        );
        // `LC_ALL` is over `LC_MESSAGES`, which is over `LANG`.
        assert_eq!(
            from_environment(None, Some("de_DE.UTF-8"), Some("fr_FR"), Some("en_US")),
            ["de-DE"]
        );
        assert_eq!(
            from_environment(None, None, Some("fr_FR@euro"), Some("en_US")),
            ["fr-FR"]
        );
    }

    #[test]
    fn the_c_locale_and_no_variables_say_nothing() {
        assert!(from_environment(Some("vi"), None, None, Some("C")).is_empty());
        assert!(from_environment(Some("vi"), Some("POSIX"), None, None).is_empty());
        assert!(from_environment(Some("vi:fr"), None, None, Some("C.UTF-8")).is_empty());
        assert!(from_environment(Some("vi"), Some("POSIX.UTF-8"), None, None).is_empty());
        assert!(from_environment(Some("vi"), None, Some("C@euro"), None).is_empty());
        assert!(from_environment(Some("vi"), None, None, Some(" C.UTF-8 ")).is_empty());
        assert!(from_environment(None, Some(""), None, None).is_empty());
    }

    #[test]
    fn a_tag_is_written_once() {
        assert_eq!(
            clean(vec![
                "en_US.UTF-8".into(),
                "en-US".into(),
                "en-us".into(),
                "EN_us@euro".into(),
                "C".into(),
                "C.UTF-8".into(),
                "POSIX.UTF-8".into(),
                "".into()
            ]),
            ["en-US"]
        );
    }
}
