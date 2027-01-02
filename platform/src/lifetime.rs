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

/// Why the application is asked to quit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuitReason {
    /// The person quit the application (the Quit item, a chord), or the app asked to.
    User,
    /// The person is logging out.
    Logout,
    /// The machine is shutting down.
    Shutdown,
    /// The machine is restarting.
    Restart,
}

/// What is asked when the application is asked to quit: false keeps it running.
pub(crate) type QuitHook = std::rc::Rc<dyn Fn(QuitReason) -> bool>;

/// Sets what decides a request to quit that the system makes (macOS: the Quit item, Dock's Quit,
/// a logout or shutdown asking the application to end). Main thread only.
pub(crate) fn on_quit_request(hook: QuitHook) {
    imp::on_quit_request(hook);
}

/// The run is over: what decides a request to quit is let go of, with the scene it holds. Kept
/// until the thread's locals are destroyed, the scene would drop its textures when those the GPU
/// library needs for it are gone.
pub(crate) fn forget_quit_request() {
    #[cfg(target_os = "macos")]
    imp::forget_quit_request();
}

/// Gives the application's delegate the methods asked for before it was made.
pub(crate) fn flush_delegate() {
    #[cfg(target_os = "macos")]
    crate::delegate::flush();
}

/// The system asks the application to reopen (the Dock icon was clicked while it runs).
#[cfg(target_os = "macos")]
pub(crate) fn on_reopen(call: std::sync::Arc<dyn Fn() + Send + Sync>) {
    imp::on_reopen(call);
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn on_reopen(_: std::sync::Arc<dyn Fn() + Send + Sync>) {}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::QuitHook;

    /// Off macOS the host asks (`Host::request_quit`): the system sends no request of its own
    /// that the program can answer.
    pub(super) fn on_quit_request(_: QuitHook) {}
}

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::{Arc, Mutex};

    use std::cell::{Cell, RefCell};
    use std::time::{Duration, Instant};

    use objc2::encode::Encode;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, Sel};
    use objc2::{class, msg_send, sel};

    use super::{QuitHook, QuitReason};
    use crate::delegate::{self, Method};

    thread_local! {
        static QUIT: RefCell<Option<QuitHook>> = const { RefCell::new(None) };
        /// When the workspace last said that the machine powers off or the person logs out.
        static POWER_OFF: Cell<Option<Instant>> = const { Cell::new(None) };
    }

    /// How long that says why a quit with no reason of its own is asked for. Nothing says that
    /// the system gave it up, as it does when any program refuses.
    const POWER_OFF_HOLDS: Duration = Duration::from_secs(120);

    const NS_TERMINATE_CANCEL: usize = 0;
    const NS_TERMINATE_NOW: usize = 1;

    /// The code of the Apple event's reason for the quit (`kAEQuitReason`, `why?`), when the
    /// request came as one.
    fn quit_reason_code() -> Option<u32> {
        // SAFETY: plain getters of the event manager's current event, whose reason is read at
        // once.
        unsafe {
            let manager: Retained<AnyObject> =
                msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
            let event: Option<Retained<AnyObject>> = msg_send![&*manager, currentAppleEvent];
            let reason: Option<Retained<AnyObject>> =
                msg_send![&*event?, paramDescriptorForKeyword: 0x7768_793Fu32];
            Some(msg_send![&*reason?, enumCodeValue])
        }
    }

    /// Why a quit is asked for: the reason it came with, `code`, or else that the system said
    /// `since` ago that it powers off.
    fn reason(code: Option<u32>, since: Option<Duration>) -> QuitReason {
        match code.map(u32::to_be_bytes).as_ref().map(|c| &c[..]) {
            Some(b"logo" | b"rlgo") => QuitReason::Logout,
            Some(b"shut") => QuitReason::Shutdown,
            Some(b"rest") => QuitReason::Restart,
            _ if since.is_some_and(|d| d < POWER_OFF_HOLDS) => QuitReason::Shutdown,
            _ => QuitReason::User,
        }
    }

    /// `applicationShouldTerminate:`: the application is asked whether it may end.
    extern "C" fn should_terminate(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        let hook = QUIT.with(|q| q.borrow().clone());
        let since = POWER_OFF.get().map(|at| at.elapsed());
        match hook {
            Some(hook) if !hook(reason(quit_reason_code(), since)) => {
                // The system gives up what it was about: the next quit is not for that.
                POWER_OFF.set(None);
                NS_TERMINATE_CANCEL
            }
            _ => NS_TERMINATE_NOW,
        }
    }

    pub(super) fn on_quit_request(hook: QuitHook) {
        QUIT.with(|q| *q.borrow_mut() = Some(hook));
        crate::power::observe("NSWorkspaceWillPowerOffNotification", || {
            POWER_OFF.set(Some(Instant::now()));
        });
        // SAFETY: the function has the arguments and result of the selector.
        let imp: unsafe extern "C-unwind" fn() = unsafe {
            std::mem::transmute(
                should_terminate as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
            )
        };
        delegate::add(&[Method {
            sel: sel!(applicationShouldTerminate:),
            types: "Q@:@",
            imp,
        }]);
    }

    pub(super) fn forget_quit_request() {
        let hook = QUIT.with(|q| q.borrow_mut().take());
        drop(hook);
    }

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
        let types: &'static str =
            Box::leak(format!("{}@:@{}", Bool::ENCODING, Bool::ENCODING).into_boxed_str());
        // SAFETY: the function has the arguments and result of the selector.
        let imp: unsafe extern "C-unwind" fn() = unsafe {
            std::mem::transmute(
                should_handle_reopen
                    as extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, Bool) -> Bool,
            )
        };
        delegate::add(&[Method {
            sel: sel!(applicationShouldHandleReopen:hasVisibleWindows:),
            types,
            imp,
        }]);
    }

    #[cfg(test)]
    mod mac_tests {
        use super::*;

        #[test]
        fn a_quit_after_a_refused_one_is_not_for_the_same_shutdown() {
            let asked = std::rc::Rc::new(RefCell::new(Vec::new()));
            let heard = std::rc::Rc::clone(&asked);
            let hook: QuitHook = std::rc::Rc::new(move |reason| {
                heard.borrow_mut().push(reason);
                false
            });
            QUIT.with(|q| *q.borrow_mut() = Some(hook));
            POWER_OFF.set(Some(Instant::now()));
            for _ in 0..2 {
                let null = std::ptr::null_mut();
                let answer = should_terminate(null, sel!(applicationShouldTerminate:), null);
                assert_eq!(answer, NS_TERMINATE_CANCEL);
            }
            assert_eq!(*asked.borrow(), [QuitReason::Shutdown, QuitReason::User]);
        }

        #[test]
        fn a_shutdown_another_program_refused_is_forgotten() {
            let code = |c: &[u8; 4]| Some(u32::from_be_bytes(*c));
            let (soon, late) = (Duration::from_secs(5), POWER_OFF_HOLDS);
            assert_eq!(reason(None, Some(soon)), QuitReason::Shutdown);
            assert_eq!(reason(None, Some(late)), QuitReason::User);
            assert_eq!(reason(None, None), QuitReason::User);
            assert_eq!(reason(code(b"rest"), None), QuitReason::Restart);
            assert_eq!(reason(code(b"logo"), Some(soon)), QuitReason::Logout);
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
