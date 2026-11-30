//! When a window gives back what it holds only for frames that are coming.
//!
//! The renderer keeps the textures the layers drew into and the buffers of the last frame, so
//! that the next frame is quick. A window that has drawn nothing for a moment does not need
//! them, and a frame is what trims them otherwise, so an idle window would keep its peak. The
//! event loop does not poll for this: it is told the instant the window is due to trim
//! (`ControlFlow::WaitUntil`) and sleeps until then, or until something else wakes it.

use std::time::{Duration, Instant};

/// How long a window draws nothing before it trims.
pub(crate) const IDLE_TRIM: Duration = Duration::from_secs(2);

/// The instant a window trims, one `IDLE_TRIM` after its last frame.
#[derive(Default)]
pub(crate) struct IdleTrim {
    at: Option<Instant>,
}

impl IdleTrim {
    /// A frame was drawn at `now`: the trim is that long after it.
    pub(crate) fn drawn(&mut self, now: Instant) {
        self.at = Some(now + IDLE_TRIM);
    }

    /// When the window is due to trim; `None` when it has nothing to trim (no frame since the
    /// last trim).
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.at
    }

    /// Whether the window is due to trim at `now`. True once for each stretch of idleness.
    pub(crate) fn due(&mut self, now: Instant) -> bool {
        if self.at.is_some_and(|at| at <= now) {
            self.at = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_never_drew_has_nothing_to_trim() {
        let mut t = IdleTrim::default();
        assert_eq!(t.deadline(), None);
        assert!(!t.due(Instant::now() + Duration::from_secs(60)));
    }

    #[test]
    fn it_is_due_one_idle_period_after_the_last_frame_and_once() {
        let t0 = Instant::now();
        let mut t = IdleTrim::default();
        t.drawn(t0);
        assert_eq!(t.deadline(), Some(t0 + IDLE_TRIM));
        assert!(!t.due(t0 + IDLE_TRIM - Duration::from_millis(1)));
        assert!(t.due(t0 + IDLE_TRIM));
        assert!(
            !t.due(t0 + IDLE_TRIM * 2),
            "trimmed once: nothing more to give back"
        );
        assert_eq!(t.deadline(), None, "no wake-up is asked for while idle");
    }

    #[test]
    fn every_frame_pushes_the_moment_back() {
        let t0 = Instant::now();
        let mut t = IdleTrim::default();
        t.drawn(t0);
        t.drawn(t0 + Duration::from_millis(1500));
        assert!(!t.due(t0 + IDLE_TRIM));
        assert!(t.due(t0 + Duration::from_millis(3500)));
    }

    #[test]
    fn a_frame_after_a_trim_arms_it_again() {
        let t0 = Instant::now();
        let mut t = IdleTrim::default();
        t.drawn(t0);
        assert!(t.due(t0 + IDLE_TRIM));
        t.drawn(t0 + IDLE_TRIM);
        assert_eq!(t.deadline(), Some(t0 + IDLE_TRIM * 2));
    }
}
