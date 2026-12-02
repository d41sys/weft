//! A change signal, not a read: observers need neither clipboard contents nor a timer.

use std::fmt;

use crate::scene::Waker;

/// Why a clipboard change listener could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardWatchError {
    /// No clipboard change signal is available on this host.
    Unsupported,
    /// The host could not start listening.
    Unavailable,
}

impl fmt::Display for ClipboardWatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unsupported => "clipboard change notifications are not supported",
            Self::Unavailable => "could not listen for clipboard changes",
        })
    }
}

impl std::error::Error for ClipboardWatchError {}

/// Keeps the clipboard listener installed until dropped. Keep it on the event loop's thread.
#[must_use = "dropping the watch stops clipboard notifications"]
pub struct ClipboardWatch(Option<Box<dyn FnOnce()>>);

impl ClipboardWatch {
    #[cfg(not(target_os = "macos"))]
    fn new(stop: impl FnOnce() + 'static) -> Self {
        Self(Some(Box::new(stop)))
    }
}

impl Drop for ClipboardWatch {
    fn drop(&mut self) {
        if let Some(stop) = self.0.take() {
            stop();
        }
    }
}

/// Calls `changed` when the host reports a change to the regular clipboard. It does not
/// report the initial contents, read the new contents, or poll for changes. The callback may
/// come from another thread; use it to wake your event loop. Call from the event loop's thread.
pub fn watch_clipboard_changes(changed: Waker) -> Result<ClipboardWatch, ClipboardWatchError> {
    imp::watch(changed)
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::DataExchange::{
        AddClipboardFormatListener, RemoveClipboardFormatListener,
    };
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, WM_CLIPBOARDUPDATE,
    };

    use super::{ClipboardWatch, ClipboardWatchError, Waker};

    unsafe extern "system" fn listener(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        data: usize,
    ) -> LRESULT {
        if message == WM_CLIPBOARDUPDATE {
            // SAFETY: the watch holds this box until after the subclassed window is destroyed.
            let callback = unsafe { &*(data as *const Waker) }.clone();
            callback();
            return 0;
        }
        // SAFETY: these are the arguments passed to this subclass procedure.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    pub(super) fn watch(changed: Waker) -> Result<ClipboardWatch, ClipboardWatchError> {
        let callback = Box::new(changed);
        // SAFETY: STATIC is a predefined class. This message-only window and its subclass live
        // on the event loop's thread, and the callback outlives the window.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            );
            if hwnd.is_null() {
                return Err(ClipboardWatchError::Unavailable);
            }
            if SetWindowSubclass(
                hwnd,
                Some(listener),
                0,
                (&*callback as *const Waker) as usize,
            ) == 0
                || AddClipboardFormatListener(hwnd) == 0
            {
                DestroyWindow(hwnd);
                return Err(ClipboardWatchError::Unavailable);
            }
            Ok(ClipboardWatch::new(move || {
                RemoveClipboardFormatListener(hwnd);
                DestroyWindow(hwnd);
                drop(callback);
            }))
        }
    }
}

#[cfg(target_os = "ios")]
mod imp {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSOperationQueue};
    use objc2_ui_kit::{UIPasteboard, UIPasteboardChangedNotification};

    use super::{ClipboardWatch, ClipboardWatchError, Waker};

    pub(super) fn watch(changed: Waker) -> Result<ClipboardWatch, ClipboardWatchError> {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| changed());
        // SAFETY: the block has the notification callback's signature. Restrict it to the
        // general pasteboard and remove it from the same centre when the watch ends.
        unsafe {
            let centre = NSNotificationCenter::defaultCenter();
            let pasteboard = UIPasteboard::generalPasteboard();
            let object: &AnyObject = pasteboard.as_ref();
            let token = centre.addObserverForName_object_queue_usingBlock(
                Some(UIPasteboardChangedNotification),
                Some(object),
                Some(&NSOperationQueue::mainQueue()),
                &block,
            );
            Ok(ClipboardWatch::new(move || centre.removeObserver(&token)))
        }
    }
}

#[cfg(target_family = "wasm")]
mod imp {
    use js_sys::Reflect;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{Event, EventTarget};

    use super::{ClipboardWatch, ClipboardWatchError, Waker};

    pub(super) fn watch(changed: Waker) -> Result<ClipboardWatch, ClipboardWatchError> {
        let clipboard = crate::web::window().navigator().clipboard();
        if !clipboard.is_object()
            || !Reflect::has(&clipboard, &JsValue::from_str("onclipboardchange")).unwrap_or(false)
        {
            return Err(ClipboardWatchError::Unsupported);
        }
        let listener = crate::web::Listener::new(
            clipboard.unchecked_ref::<EventTarget>(),
            "clipboardchange",
            false,
            move |_: Event| {
                crate::web::clipboard::forget();
                changed();
            },
        );
        Ok(ClipboardWatch::new(move || drop(listener)))
    }
}

#[cfg(desktop_unix)]
#[path = "desktop/clipboard_watch.rs"]
mod imp;

#[cfg(target_os = "android")]
#[path = "mobile/clipboard_watch.rs"]
mod imp;

#[cfg(target_os = "macos")]
mod imp {
    use super::{ClipboardWatch, ClipboardWatchError, Waker};

    pub(super) fn watch(_: Waker) -> Result<ClipboardWatch, ClipboardWatchError> {
        Err(ClipboardWatchError::Unsupported)
    }
}
