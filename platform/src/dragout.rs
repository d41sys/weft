//! Taking files out of the window to other programs: the system's drag, begun from the event that
//! moved the pointer.
//!
//! macOS drags the files with an `NSDraggingSession` from the event being handled; Windows with
//! the shell's data object for them and `SHDoDragDrop`, which runs until the drag ends. Pictures are
//! written to files first (`materialize`). A Linux desktop has no way to start a drag through the
//! window library in use (it has no data offer for a drag from the window): `start` says false.
//! A page's drag is the browser's, begun from the canvas's own event (`web::dragout`).

#[cfg(not(target_family = "wasm"))]
pub(crate) use imp::start;

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::OnceLock;

    use objc2::declare::ClassBuilder;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use crate::drag::{DragOut, materialize};

    /// What the other program may do with the files: copy them or link to them, not take them
    /// from where they are.
    const COPY_OR_LINK: usize = 1 | 2;

    extern "C" fn source_mask(
        _: *mut AnyObject,
        _: Sel,
        _session: *mut AnyObject,
        _context: isize,
    ) -> usize {
        COPY_OR_LINK
    }

    /// The one object that is the source of every drag: a class of its own that answers the one
    /// method a source must. It is kept for the life of the program, as the session may outlive
    /// the call that began it.
    fn source() -> Option<&'static AnyObject> {
        static SOURCE: OnceLock<usize> = OnceLock::new();
        let at = *SOURCE.get_or_init(|| {
            let Some(mut builder) = ClassBuilder::new(c"WeftDragSource", class!(NSObject)) else {
                return 0;
            };
            // SAFETY: the function has the arguments and result the selector's encoding says.
            unsafe {
                builder.add_method(
                    sel!(draggingSession:sourceOperationMaskForDraggingContext:),
                    source_mask
                        as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, isize) -> usize,
                );
            }
            let class: &'static AnyClass = builder.register();
            // SAFETY: a plain `new` of an `NSObject` subclass; the object is leaked on purpose.
            let object: Retained<AnyObject> = unsafe { msg_send![class, new] };
            Retained::into_raw(object) as usize
        });
        // SAFETY: `at` is zero or a leaked, never freed object.
        (at != 0).then(|| unsafe { &*(at as *const AnyObject) })
    }

    fn nsstring(s: &str) -> Retained<NSString> {
        NSString::from_str(s)
    }

    /// Begins the system's drag of `out` from the event being handled. False when there is none
    /// to begin it from, or the files cannot be written.
    pub(crate) fn start(window: &Window, out: &DragOut, _scale: f32) -> bool {
        let Ok(paths) = materialize(&out.items) else {
            return false;
        };
        let Some(source) = source() else {
            return false;
        };
        let Ok(handle) = window.window_handle() else {
            return false;
        };
        let RawWindowHandle::AppKit(h) = handle.as_raw() else {
            return false;
        };
        // SAFETY: the handle's view is the window's content view, alive as long as the window.
        let view: &AnyObject = unsafe { h.ns_view.cast::<AnyObject>().as_ref() };
        // SAFETY: every call is a plain getter or the documented way to begin a drag, on the
        // main thread (the window library's events are delivered there), with the types the
        // methods take.
        unsafe {
            let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
            let event: Option<Retained<AnyObject>> = msg_send![&*app, currentEvent];
            let Some(event) = event else {
                return false;
            };
            // Only a mouse event that is a drag can begin one.
            let kind: usize = msg_send![&*event, type];
            if kind != 6 {
                return false;
            }
            let in_window: NSPoint = msg_send![&*event, locationInWindow];
            let at: NSPoint =
                msg_send![view, convertPoint: in_window, fromView: None::<&AnyObject>];
            let workspace: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
            let items: Retained<AnyObject> = msg_send![class!(NSMutableArray), array];
            let mut any = false;
            for (n, path) in paths.iter().enumerate() {
                let Some(item) = dragging_item(&workspace, path, at, n) else {
                    continue;
                };
                let _: () = msg_send![&*items, addObject: &*item];
                any = true;
            }
            if !any {
                return false;
            }
            let _session: Option<Retained<AnyObject>> = msg_send![
                view,
                beginDraggingSessionWithItems: &*items,
                event: &*event,
                source: source
            ];
            true
        }
    }

    /// One file as the item of a drag: the file's URL, with the file's icon where the pointer is
    /// (each after the first a little further along).
    ///
    /// # Safety
    /// On the main thread.
    unsafe fn dragging_item(
        workspace: &AnyObject,
        path: &std::path::Path,
        at: NSPoint,
        n: usize,
    ) -> Option<Retained<AnyObject>> {
        // SAFETY: caller guarantees main-thread execution; `workspace` is the shared NSWorkspace
        // and all selectors match AppKit's NSDraggingItem / NSURL signatures.
        unsafe {
            let ns_path = nsstring(&path.to_string_lossy());
            let url: Option<Retained<AnyObject>> =
                msg_send![class!(NSURL), fileURLWithPath: &*ns_path];
            let url = url?;
            let alloc: objc2::rc::Allocated<AnyObject> = msg_send![class!(NSDraggingItem), alloc];
            let item: Retained<AnyObject> = msg_send![alloc, initWithPasteboardWriter: &*url];
            let icon: Option<Retained<AnyObject>> = msg_send![workspace, iconForFile: &*ns_path];
            let shift = 8.0 * n as f64;
            let frame = NSRect::new(
                NSPoint::new(at.x - 24.0 + shift, at.y - 24.0 - shift),
                NSSize::new(48.0, 48.0),
            );
            let _: () = msg_send![&*item, setDraggingFrame: frame, contents: icon.as_deref()];
            Some(item)
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, IDropSource};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHCreateDataObject, SHDoDragDrop};
    use windows::core::PCWSTR;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use crate::drag::{DragOut, materialize};

    /// Begins the shell's drag of `out`, which returns when it is over. False when the files
    /// cannot be written or the shell has no data object for them.
    pub(crate) fn start(window: &Window, out: &DragOut, _scale: f32) -> bool {
        let Ok(paths) = materialize(&out.items) else {
            return false;
        };
        let Ok(handle) = window.window_handle() else {
            return false;
        };
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return false;
        };
        let hwnd = HWND(h.hwnd.get() as *mut core::ffi::c_void);
        let mut ids: Vec<*mut ITEMIDLIST> = Vec::new();
        for path in &paths {
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            // SAFETY: `wide` is a zero-ended string that lives through the call.
            let id = unsafe { ILCreateFromPathW(PCWSTR(wide.as_ptr())) };
            if !id.is_null() {
                ids.push(id);
            }
        }
        let started = if ids.is_empty() {
            false
        } else {
            let list: Vec<*const ITEMIDLIST> = ids.iter().map(|&p| p.cast_const()).collect();
            // SAFETY: the item ids are ones the shell made, freed below after the drag; the drag
            // is begun on the window's thread, which has initialised OLE for the window library's
            // own drops.
            unsafe {
                match SHCreateDataObject::<_, IDataObject>(None, Some(&list), None::<&IDataObject>)
                {
                    Ok(data) => SHDoDragDrop(
                        Some(hwnd),
                        &data,
                        None::<&IDropSource>,
                        DROPEFFECT_COPY | DROPEFFECT_LINK,
                    )
                    .is_ok(),
                    Err(_) => false,
                }
            }
        };
        for id in ids {
            // SAFETY: made by `ILCreateFromPathW`, freed once.
            unsafe { ILFree(Some(id.cast_const())) };
        }
        started
    }
}

/// A Linux desktop: the window library has no way to offer data for a drag that starts in the
/// window, so nothing is begun and the press does what it did.
#[cfg(not(any(target_os = "macos", target_os = "windows", target_family = "wasm")))]
mod imp {
    use winit::window::Window;

    use crate::drag::DragOut;

    pub(crate) fn start(_: &Window, _: &DragOut, _scale: f32) -> bool {
        false
    }
}
