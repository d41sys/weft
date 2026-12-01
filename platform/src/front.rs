//! Bringing a window forward: what to do to a window that is open but out of sight, so that the
//! person sees it and it has the keys.
//!
//! A window can be hidden by other windows of the application, by the windows of other programs
//! (the application is not the active one), or be minimised to the Dock. Each takes a step to
//! undo: `Unminiaturise`, `OrderFront` (above the others, with the keys) and `Activate` (the
//! application becomes the active one, which is what puts it above the windows of other
//! programs). `steps` says which of them a window in a given state needs, in the order they are
//! done; the system part (`apply`) does them. The steps are kept apart from the system so that
//! they can be checked without a display.

use winit::window::Window;

/// What is known of a window that is to be brought forward.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowState {
    /// The window is open (not closed, not yet opened).
    pub open: bool,
    /// The window is minimised to the Dock.
    pub minimised: bool,
    /// The application is the active one: the program in front is this one.
    pub app_active: bool,
    /// The window has the keys.
    pub key: bool,
    /// Showing the window makes the application the active one (`WindowOptions::activating`):
    /// a panel that does not leaves the application as it is.
    pub activating: bool,
}

/// One thing done to a window to bring it forward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The window is closed: it is opened, which shows it in front.
    Open,
    /// The window comes out of the Dock.
    Unminiaturise,
    /// The window goes above the others of its level and takes the keys.
    OrderFront,
    /// The application becomes the active one, over the programs that were.
    Activate,
}

/// The steps that bring a window in `state` forward, in order; none when it is in front and has
/// the keys already. A closed window is opened, which is all it needs.
pub fn steps(state: WindowState) -> Vec<Step> {
    if !state.open {
        return vec![Step::Open];
    }
    let mut out = Vec::new();
    if state.minimised {
        out.push(Step::Unminiaturise);
    }
    let in_front = state.key && state.app_active && !state.minimised;
    if !in_front {
        out.push(Step::OrderFront);
    }
    if state.activating && !state.app_active {
        out.push(Step::Activate);
    }
    out
}

/// Whether the application is the active one now.
pub(crate) fn app_active() -> bool {
    imp::app_active()
}

/// Does `steps` to `window` (`Open` is left to the host, which has the window's scene).
pub(crate) fn apply(window: &Window, steps: &[Step]) {
    imp::apply(window, steps);
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::MainThreadMarker;
    use winit::window::Window;

    use super::Step;

    pub(super) fn app_active() -> bool {
        // SAFETY: a plain getter, on the main thread (checked by the marker).
        MainThreadMarker::new()
            .is_some_and(|mtm| unsafe { NSApplication::sharedApplication(mtm).isActive() })
    }

    pub(super) fn apply(window: &Window, steps: &[Step]) {
        let Some(win) = crate::panel::ns_window(window) else {
            return;
        };
        for step in steps {
            // SAFETY: plain actions of the window and the application, on the main thread
            // (the host calls this from its event loop).
            unsafe {
                match step {
                    Step::Open => {}
                    Step::Unminiaturise => {
                        let _: () = msg_send![&*win, deminiaturize: std::ptr::null::<AnyObject>()];
                    }
                    Step::OrderFront => {
                        let _: () =
                            msg_send![&*win, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
                    }
                    Step::Activate => {
                        if let Some(mtm) = MainThreadMarker::new() {
                            #[allow(deprecated)]
                            NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use winit::window::Window;

    use super::Step;

    pub(super) fn app_active() -> bool {
        true
    }

    pub(super) fn apply(window: &Window, steps: &[Step]) {
        for step in steps {
            match step {
                Step::Unminiaturise => window.set_minimized(false),
                Step::OrderFront | Step::Activate => window.focus_window(),
                Step::Open => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window that is open, with the application active and the keys, in front.
    fn front() -> WindowState {
        WindowState {
            open: true,
            minimised: false,
            app_active: true,
            key: true,
            activating: true,
        }
    }

    #[test]
    fn a_window_in_front_with_the_keys_needs_nothing() {
        assert!(steps(front()).is_empty());
    }

    #[test]
    fn a_closed_window_is_opened_and_nothing_else() {
        let closed = WindowState {
            open: false,
            ..WindowState::default()
        };
        assert_eq!(steps(closed), [Step::Open]);
        // Whatever else the state says about a window that is not there.
        assert_eq!(
            steps(WindowState {
                minimised: true,
                key: true,
                app_active: true,
                activating: true,
                ..closed
            }),
            [Step::Open]
        );
    }

    #[test]
    fn a_window_behind_the_windows_of_the_application_is_ordered_front() {
        let behind = WindowState {
            key: false,
            ..front()
        };
        assert_eq!(steps(behind), [Step::OrderFront]);
    }

    #[test]
    fn a_window_behind_other_programs_is_ordered_front_and_the_application_activated() {
        let behind = WindowState {
            app_active: false,
            key: false,
            ..front()
        };
        assert_eq!(steps(behind), [Step::OrderFront, Step::Activate]);
        // It had the keys when the person left: the application still has to come back.
        let left = WindowState {
            app_active: false,
            ..front()
        };
        assert_eq!(steps(left), [Step::OrderFront, Step::Activate]);
    }

    #[test]
    fn a_minimised_window_comes_out_of_the_dock_before_it_is_ordered_front() {
        let minimised = WindowState {
            minimised: true,
            key: false,
            ..front()
        };
        assert_eq!(steps(minimised), [Step::Unminiaturise, Step::OrderFront]);
        let and_away = WindowState {
            app_active: false,
            ..minimised
        };
        assert_eq!(
            steps(and_away),
            [Step::Unminiaturise, Step::OrderFront, Step::Activate]
        );
        // Even one that is minimised with the application active and the keys said to be its.
        let odd = WindowState {
            key: true,
            ..minimised
        };
        assert_eq!(steps(odd), [Step::Unminiaturise, Step::OrderFront]);
    }

    #[test]
    fn a_panel_that_does_not_activate_leaves_the_application_as_it_is() {
        let panel = WindowState {
            activating: false,
            app_active: false,
            key: false,
            ..front()
        };
        assert_eq!(steps(panel), [Step::OrderFront]);
        let minimised = WindowState {
            minimised: true,
            ..panel
        };
        assert_eq!(steps(minimised), [Step::Unminiaturise, Step::OrderFront]);
    }

    #[test]
    fn the_steps_are_the_same_whenever_they_are_asked() {
        // A state machine of the facts alone: asking twice, or after a step, gives what the
        // state says. Once the steps are done the state is the one that needs none.
        let start = WindowState {
            minimised: true,
            app_active: false,
            key: false,
            ..front()
        };
        assert_eq!(steps(start), steps(start));
        let mut now = start;
        for step in steps(start) {
            match step {
                Step::Open => now.open = true,
                Step::Unminiaturise => now.minimised = false,
                Step::OrderFront => now.key = true,
                Step::Activate => now.app_active = true,
            }
        }
        assert_eq!(now, front());
        assert!(steps(now).is_empty());
    }
}
