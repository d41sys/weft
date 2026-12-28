//! What the system around the window says and holds: the person's wish for less motion, and
//! the general pasteboard.

use crate::clipboard::ClipboardItem;

/// Whether the caller is on the thread the system's windows belong to. Only macOS has one that
/// can be told from the others; elsewhere the window library takes the thread it is given (a page
/// has one thread).
pub fn on_main_thread() -> bool {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        objc2_foundation::MainThreadMarker::new().is_some()
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios")))]
    {
        true
    }
}

/// Asks the system to run the calling thread as one a person is waiting on. An application in a
/// bundle has that from its launch; one started from a terminal keeps the terminal's priority,
/// which is that of a compiler, and loses the processor in the middle of a frame while a build
/// runs. Only macOS and iOS have classes of threads to ask for.
pub(crate) fn run_interactive() {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        /// `QOS_CLASS_USER_INTERACTIVE` of `sys/qos.h`.
        const USER_INTERACTIVE: std::ffi::c_uint = 0x21;
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(
                class: std::ffi::c_uint,
                relative: std::ffi::c_int,
            ) -> std::ffi::c_int;
        }
        // SAFETY: the call reads its two numbers and changes the calling thread's priority only;
        // a refusal leaves the thread as it was.
        let _ = unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
    }
}

/// The system's own setting for dark mode, for a system whose window library does not report one
/// (Android's); light elsewhere, where the window library says.
pub(crate) fn dark_fallback() -> bool {
    #[cfg(target_os = "android")]
    {
        crate::mobile::android::dark_mode()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Whether the person turned on "Reduce motion" in the system's accessibility settings.
/// Read now; ask again to see a change.
pub fn reduce_motion() -> bool {
    imp::reduce_motion()
}

/// Everything the general pasteboard holds that weft reads: plain text, HTML, RTF, a picture
/// (PNG, else TIFF) and files. A form over `CLIPBOARD_LIMIT` bytes is not read and the item is
/// marked `oversized`.
pub fn clipboard_read() -> ClipboardItem {
    imp::clipboard_read(true)
}

/// `clipboard_read` without the picture (left `None`, and not counted when it is too big): for a
/// paste into something that cannot take one, which should not read megabytes to drop them.
pub fn clipboard_read_without_picture() -> ClipboardItem {
    imp::clipboard_read(false)
}

/// The plain text on the general pasteboard; `None` when it holds none, or more than
/// `CLIPBOARD_LIMIT` bytes of it. Reads nothing else.
pub fn clipboard_read_text() -> Option<String> {
    imp::clipboard_read_text()
}

/// Replaces what the general pasteboard holds with `item`: its text, HTML, picture and files at
/// once, as one copy. Its RTF is not written.
pub fn clipboard_write(item: &ClipboardItem) {
    imp::clipboard_write(item);
}

/// A number that changes when the system clipboard changes, including in another application.
/// `None` where the platform cannot supply such a number. Compare values for equality; they
/// need not increase by one or persist across launches.
pub fn clipboard_change_count() -> Option<u64> {
    imp::clipboard_change_count()
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::runtime::ProtocolObject;
    use objc2_app_kit::{
        NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL, NSPasteboardTypeHTML,
        NSPasteboardTypePNG, NSPasteboardTypeRTF, NSPasteboardTypeString, NSPasteboardTypeTIFF,
        NSPasteboardWriting, NSWorkspace,
    };
    use objc2_foundation::{NSArray, NSData, NSString};

    use crate::clipboard::{
        CLIPBOARD_FILES, CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, ImageFormat,
        file_url_of_path, path_of_file_url,
    };

    pub fn reduce_motion() -> bool {
        NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }

    pub fn clipboard_change_count() -> Option<u64> {
        Some(NSPasteboard::generalPasteboard().changeCount() as u64)
    }

    pub fn clipboard_read_text() -> Option<String> {
        // SAFETY: the general pasteboard and its string type are always there; the bytes are
        // copied out, within the limit, before the pasteboard is touched again.
        let data = unsafe { NSPasteboard::generalPasteboard().dataForType(NSPasteboardTypeString) };
        bytes(data, &mut false).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    /// The bytes of a form, copied out, when it is there and within the limit.
    fn bytes(data: Option<objc2::rc::Retained<NSData>>, over: &mut bool) -> Option<Vec<u8>> {
        let data = data?;
        if data.len() > CLIPBOARD_LIMIT {
            *over = true;
            return None;
        }
        Some(data.to_vec())
    }

    pub fn clipboard_read(picture: bool) -> ClipboardItem {
        let mut item = ClipboardItem::default();
        // SAFETY: the general pasteboard and its types are always there; each form is copied
        // out, within the limit, before the pasteboard is touched again.
        unsafe {
            let pb = NSPasteboard::generalPasteboard();
            let text = |data: Option<_>, over: &mut bool| {
                bytes(data, over).map(|b| String::from_utf8_lossy(&b).into_owned())
            };
            let mut over = false;
            item.text = text(pb.dataForType(NSPasteboardTypeString), &mut over);
            item.html = text(pb.dataForType(NSPasteboardTypeHTML), &mut over);
            item.rtf = text(pb.dataForType(NSPasteboardTypeRTF), &mut over);
            item.image = if !picture {
                None
            } else {
                bytes(pb.dataForType(NSPasteboardTypePNG), &mut over)
                    .map(|data| ClipboardImage {
                        format: ImageFormat::Png,
                        data,
                    })
                    .or_else(|| {
                        bytes(pb.dataForType(NSPasteboardTypeTIFF), &mut over).map(|data| {
                            ClipboardImage {
                                format: ImageFormat::Tiff,
                                data,
                            }
                        })
                    })
            };
            if let Some(items) = pb.pasteboardItems() {
                for it in items.iter().take(CLIPBOARD_FILES) {
                    if let Some(path) = it
                        .stringForType(NSPasteboardTypeFileURL)
                        .and_then(|u| path_of_file_url(&u.to_string()))
                    {
                        item.files.push(path);
                    }
                }
            }
            item.oversized = over;
        }
        item
    }

    pub fn clipboard_write(item: &ClipboardItem) {
        // SAFETY: as above; the items written are made here and handed over whole.
        unsafe {
            let pb = NSPasteboard::generalPasteboard();
            pb.clearContents();
            let mut items: Vec<_> = Vec::new();
            let main = NSPasteboardItem::new();
            let mut any = false;
            if let Some(t) = &item.text {
                main.setString_forType(&NSString::from_str(t), NSPasteboardTypeString);
                any = true;
            }
            if let Some(h) = &item.html {
                main.setString_forType(&NSString::from_str(h), NSPasteboardTypeHTML);
                any = true;
            }
            if let Some(img) = &item.image {
                let ty = match img.format {
                    ImageFormat::Png => NSPasteboardTypePNG,
                    ImageFormat::Tiff => NSPasteboardTypeTIFF,
                };
                main.setData_forType(&NSData::with_bytes(&img.data), ty);
                any = true;
            }
            if any {
                if item.concealed {
                    // Mark concealed/transient pasteboard types so clipboard history managers
                    // and Universal Clipboard do not record sensitive values.
                    let empty = NSData::new();
                    main.setData_forType(
                        &empty,
                        &NSString::from_str("org.nspasteboard.TransientType"),
                    );
                    main.setData_forType(
                        &empty,
                        &NSString::from_str("org.nspasteboard.ConcealedType"),
                    );
                }
                items.push(ProtocolObject::<dyn NSPasteboardWriting>::from_retained(
                    main,
                ));
            }
            for f in item.files.iter().take(CLIPBOARD_FILES) {
                let it = NSPasteboardItem::new();
                it.setString_forType(
                    &NSString::from_str(&file_url_of_path(f)),
                    NSPasteboardTypeFileURL,
                );
                items.push(ProtocolObject::<dyn NSPasteboardWriting>::from_retained(it));
            }
            if !items.is_empty() {
                pb.writeObjects(&NSArray::from_retained_slice(&items));
            }
        }
    }
}

#[cfg(target_family = "wasm")]
mod imp {
    use super::ClipboardItem;
    use crate::web::{clipboard, media};

    pub fn reduce_motion() -> bool {
        media::read().reduced_motion
    }

    pub fn clipboard_change_count() -> Option<u64> {
        None
    }

    pub fn clipboard_read_text() -> Option<String> {
        clipboard::read_text()
    }

    pub fn clipboard_read(picture: bool) -> ClipboardItem {
        clipboard::read(picture)
    }

    pub fn clipboard_write(item: &ClipboardItem) {
        clipboard::write(item);
    }
}

#[cfg(not(any(target_os = "macos", target_family = "wasm")))]
mod imp {
    use super::ClipboardItem;
    use crate::host::{clipboard, motion};

    pub fn reduce_motion() -> bool {
        motion::reduce_motion()
    }

    pub fn clipboard_change_count() -> Option<u64> {
        #[cfg(target_os = "windows")]
        {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn GetClipboardSequenceNumber() -> u32;
            }
            // SAFETY: reads the system's clipboard sequence number; zero means unavailable.
            let n = unsafe { GetClipboardSequenceNumber() };
            (n != 0).then_some(u64::from(n))
        }
        #[cfg(not(target_os = "windows"))]
        {
            None
        }
    }

    pub fn clipboard_read_text() -> Option<String> {
        clipboard::read_text()
    }

    pub fn clipboard_read(picture: bool) -> ClipboardItem {
        clipboard::read(picture)
    }

    pub fn clipboard_write(item: &ClipboardItem) {
        clipboard::write(item);
    }
}
