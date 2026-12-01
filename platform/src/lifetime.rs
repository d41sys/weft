//! How long the application runs: until its last window closes, or until it is asked to quit.
//!
//! An application with a menu bar item, or a launcher panel, keeps running with no window on
//! the screen. It is brought back by the Dock (a click on its icon, which the system reports as a
//! request to reopen the application) or by the app itself, and it ends only when asked to quit:
//! by the system's Quit item, or by `Windows::quit`.
//!
//! `Life` is the host's account of that, kept apart from the event loop so that it can be checked
//! without one.

/// What ends the run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lifetime {
    /// The last window closing ends the run.
    #[default]
    QuitWithLastWindow,
    /// The run goes on with no window until the application is asked to quit.
    KeepRunning,
}

/// The state the decisions are made from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Life {
    policy: Lifetime,
    /// The first window has been opened: before that, no window is not the end of the run.
    started: bool,
    /// The application was asked to quit.
    quit: bool,
}

impl Life {
    pub(crate) fn new(policy: Lifetime) -> Life {
        Life {
            policy,
            ..Life::default()
        }
    }

    pub(crate) fn set_policy(&mut self, policy: Lifetime) {
        self.policy = policy;
    }

    /// The first window was opened.
    pub(crate) fn mark_started(&mut self) {
        self.started = true;
    }

    /// Whether the first window was opened.
    pub(crate) fn is_started(&self) -> bool {
        self.started
    }

    /// The application was asked to quit.
    pub(crate) fn quit(&mut self) {
        self.quit = true;
    }

    /// Whether the run is over, with `open` windows on the screen.
    pub(crate) fn should_exit(&self, open: usize) -> bool {
        self.quit || (self.started && open == 0 && self.policy == Lifetime::QuitWithLastWindow)
    }

    /// Whether the main window is to be opened again when the system asks the application to
    /// reopen (a click on its Dock icon), `main_open` being whether it is open now. An
    /// application that is quitting, or has not opened anything yet, is left alone.
    pub(crate) fn reopen_main(&self, main_open: bool) -> bool {
        self.started && !self.quit && !main_open
    }
}

/// The system asks the application to reopen (the Dock icon was clicked while it runs).
#[cfg(target_os = "macos")]
pub(crate) fn on_reopen(call: std::sync::Arc<dyn Fn() + Send + Sync>) {
    imp::on_reopen(call);
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn on_reopen(_: std::sync::Arc<dyn Fn() + Send + Sync>) {}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::CString;
    use std::sync::{Arc, Mutex};

    use objc2::encode::Encode;
    use objc2::ffi;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, Sel};
    use objc2::{msg_send, msg_send_id, sel};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::MainThreadMarker;

    static REOPEN: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);

    /// The delegate's answer to the system's request to reopen. The application's own reopen
    /// (unminimising a window) is left to the system.
    extern "C" fn should_handle_reopen(
        _: *mut AnyObject,
        _: Sel,
        _: *mut AnyObject,
        _: Bool,
    ) -> Bool {
        let call = REOPEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(call) = call {
            call();
        }
        Bool::YES
    }

    pub(super) fn on_reopen(call: Arc<dyn Fn() + Send + Sync>) {
        *REOPEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(call);
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: plain getters and setters of the application, on the main thread. The delegate
        // is the loop's, which keeps it alive.
        unsafe {
            let delegate: Option<Retained<AnyObject>> = msg_send_id![&*app, delegate];
            let Some(delegate) = delegate else {
                return;
            };
            let class = delegate.class();
            let action = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
            if class.instance_method(action).is_none() {
                let types = CString::new(format!("{}@:@{}", Bool::ENCODING, Bool::ENCODING))
                    .expect("an encoding has no zero byte");
                let imp: unsafe extern "C" fn() = std::mem::transmute(
                    should_handle_reopen
                        as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, Bool) -> Bool,
                );
                // The class is the loop's own, made at run time: a method may be added to it.
                let class_ptr = (class as *const objc2::runtime::AnyClass)
                    .cast::<ffi::objc_class>()
                    .cast_mut();
                ffi::class_addMethod(class_ptr, action.as_ptr(), Some(imp), types.as_ptr());
            }
            // The application asks what its delegate does when the delegate is set, so it is set
            // again for it to see the method.
            let none: *const AnyObject = std::ptr::null();
            let _: () = msg_send![&*app, setDelegate: none];
            let _: () = msg_send![&*app, setDelegate: &*delegate];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_has_not_opened_yet_does_not_end_the_run() {
        let life = Life::new(Lifetime::QuitWithLastWindow);
        assert!(!life.should_exit(0));
    }

    #[test]
    fn the_last_window_closing_ends_the_run_by_default() {
        let mut life = Life::default();
        life.mark_started();
        assert!(!life.should_exit(2));
        assert!(!life.should_exit(1));
        assert!(life.should_exit(0));
    }

    #[test]
    fn a_kept_run_goes_on_with_no_window() {
        let mut life = Life::new(Lifetime::KeepRunning);
        life.mark_started();
        assert!(!life.should_exit(0));
        assert!(!life.should_exit(3));
    }

    #[test]
    fn the_policy_can_change_while_running() {
        let mut life = Life::new(Lifetime::KeepRunning);
        life.mark_started();
        assert!(!life.should_exit(0));
        life.set_policy(Lifetime::QuitWithLastWindow);
        assert!(life.should_exit(0));
        life.set_policy(Lifetime::KeepRunning);
        assert!(!life.should_exit(0));
    }

    #[test]
    fn a_quit_ends_the_run_whatever_is_open() {
        let mut life = Life::new(Lifetime::KeepRunning);
        life.mark_started();
        life.quit();
        assert!(life.should_exit(0));
        assert!(life.should_exit(4));
        // Even before a window opened.
        let mut early = Life::new(Lifetime::KeepRunning);
        early.quit();
        assert!(early.should_exit(0));
    }

    #[test]
    fn the_main_window_comes_back_when_the_dock_asks_and_it_is_not_open() {
        let mut life = Life::new(Lifetime::KeepRunning);
        assert!(!life.reopen_main(false), "nothing was opened yet");
        life.mark_started();
        assert!(life.reopen_main(false));
        assert!(!life.reopen_main(true), "it is open: nothing to do");
        life.quit();
        assert!(
            !life.reopen_main(false),
            "a quitting application is left alone"
        );
    }
}
