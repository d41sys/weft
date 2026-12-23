//! When an input came in, kept until the frame that shows it is given to the display: the time
//! between the two is `DrawReport::input_ms`.

use std::cell::Cell;

use web_time::{Duration, Instant};

/// An event older than this waited for something else than the app (the machine slept, the
/// loop's last event is not the one being told): it counts from now.
#[cfg(target_os = "macos")]
const OLDEST: f64 = 2.0;

/// The first input the next frame is to show.
#[derive(Default)]
pub(crate) struct Arrival(Cell<Option<Instant>>);

impl Arrival {
    /// An input changed what is shown. The first since the last frame is the one that counts.
    pub(crate) fn note(&self) {
        if self.0.get().is_none() {
            let now = Instant::now();
            self.0.set(Some(now.checked_sub(age()).unwrap_or(now)));
        }
    }

    /// The input waiting for a frame, which is no longer waiting after it.
    pub(crate) fn take(&self) -> Option<Instant> {
        self.0.take()
    }

    /// Whether an input is waiting for a frame.
    #[cfg(target_os = "ios")]
    pub(crate) fn waits(&self) -> bool {
        self.0.get().is_some()
    }
}

/// How long ago the system made the event the app is handling.
#[cfg(target_os = "macos")]
fn age() -> Duration {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    if !crate::system::on_main_thread() {
        return Duration::ZERO;
    }
    // SAFETY: plain getters of the shared application and of the event it handles, on the main
    // thread, with the types they are documented to return.
    let (kind, at): (usize, f64) = unsafe {
        let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
        let event: Option<Retained<AnyObject>> = msg_send![&*app, currentEvent];
        let Some(event) = event else {
            return Duration::ZERO;
        };
        (msg_send![&*event, type], msg_send![&*event, timestamp])
    };
    // The buttons and moves (1 to 7), the keys (10 to 12), the wheel and the other buttons
    // (22, 25 to 27), the gestures (29 to 32). The rest is the system's or the app's own.
    if !matches!(kind, 1..=7 | 10..=12 | 22 | 25..=27 | 29..=32) {
        return Duration::ZERO;
    }
    let age = uptime() - at;
    if (0.0..OLDEST).contains(&age) {
        Duration::from_secs_f64(age)
    } else {
        Duration::ZERO
    }
}

/// The system's time of an event is not read here: it counts from when the app heard of it.
#[cfg(not(target_os = "macos"))]
fn age() -> Duration {
    Duration::ZERO
}

/// The clock of the system's events, in seconds.
#[cfg(target_os = "macos")]
pub(crate) fn uptime() -> f64 {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    // SAFETY: plain getters.
    unsafe {
        let info: Retained<AnyObject> = msg_send![class!(NSProcessInfo), processInfo];
        msg_send![&*info, systemUptime]
    }
}
