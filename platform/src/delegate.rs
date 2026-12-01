//! Methods the application's delegate answers that the window library's own does not: the
//! system calls them for a click on the Dock icon, a link or a file handed to the application,
//! a request to quit and the Dock menu.
//!
//! The delegate is the window library's, made before the loop runs. Its class is made at run
//! time, so a method may be added to it; the application asks what its delegate answers when
//! the delegate is set, so it is set again once the methods are in.

use std::ffi::CString;

use objc2::ffi;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{msg_send, msg_send_id};
use objc2_app_kit::NSApplication;
use objc2_foundation::MainThreadMarker;

thread_local! {
    /// What was asked to be added before the delegate was there.
    static PENDING: std::cell::RefCell<Vec<Method>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// One method to add: its selector, its type encoding (`v@:@@`), and the function.
#[derive(Clone, Copy)]
pub(crate) struct Method {
    pub sel: Sel,
    pub types: &'static str,
    pub imp: unsafe extern "C" fn(),
}

/// Adds each method the delegate does not answer yet, and sets the delegate again. Methods asked
/// for before the loop made its delegate wait for `flush`.
pub(crate) fn add(methods: &[Method]) {
    PENDING.with(|p| p.borrow_mut().extend_from_slice(methods));
    flush();
}

/// Adds the methods that wait, when the delegate is there.
pub(crate) fn flush() {
    let methods = PENDING.with(|p| p.borrow().clone());
    if methods.is_empty() {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: plain getters and setters of the application, on the main thread. The delegate
    // is the loop's, which keeps it alive; the functions have the arguments and results their
    // type encodings say.
    unsafe {
        let delegate: Option<Retained<AnyObject>> = msg_send_id![&*app, delegate];
        let Some(delegate) = delegate else {
            return;
        };
        PENDING.with(|p| p.borrow_mut().clear());
        let class: &AnyClass = delegate.class();
        let class_ptr = (class as *const AnyClass)
            .cast::<ffi::objc_class>()
            .cast_mut();
        let mut added = false;
        for method in &methods {
            if class.instance_method(method.sel).is_some() {
                continue;
            }
            added = true;
            let types = CString::new(method.types).expect("an encoding has no zero byte");
            ffi::class_addMethod(
                class_ptr,
                method.sel.as_ptr(),
                Some(method.imp),
                types.as_ptr(),
            );
        }
        if !added {
            return;
        }
        let none: *const AnyObject = std::ptr::null();
        let _: () = msg_send![&*app, setDelegate: none];
        let _: () = msg_send![&*app, setDelegate: &*delegate];
    }
}
