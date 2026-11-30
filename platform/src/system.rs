//! What the system around the window says and holds: the person's wish for less motion, and
//! the general pasteboard as plain text.

/// Whether the person turned on "Reduce motion" in the system's accessibility settings.
/// Read now; ask again to see a change.
pub fn reduce_motion() -> bool {
    imp::reduce_motion()
}

/// The plain text on the general pasteboard; `None` when it holds none.
pub fn clipboard_read() -> Option<String> {
    imp::clipboard_read()
}

/// Replaces what the general pasteboard holds with `text`, as plain text.
pub fn clipboard_write(text: &str) {
    imp::clipboard_write(text);
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString, NSWorkspace};
    use objc2_foundation::NSString;

    pub fn reduce_motion() -> bool {
        // SAFETY: a plain property read of the shared workspace.
        unsafe { NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() }
    }

    pub fn clipboard_read() -> Option<String> {
        // SAFETY: the general pasteboard and its string type are always there; the string, if
        // any, is copied out before the pasteboard is touched again.
        unsafe {
            NSPasteboard::generalPasteboard()
                .stringForType(NSPasteboardTypeString)
                .map(|s| s.to_string())
        }
    }

    pub fn clipboard_write(text: &str) {
        let string = NSString::from_str(text);
        // SAFETY: as above; clearing first makes the string the only item.
        unsafe {
            let pasteboard = NSPasteboard::generalPasteboard();
            pasteboard.clearContents();
            pasteboard.setString_forType(&string, NSPasteboardTypeString);
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub fn reduce_motion() -> bool {
        false
    }

    pub fn clipboard_read() -> Option<String> {
        None
    }

    pub fn clipboard_write(_text: &str) {}
}
