//! Headless interaction state machines for custom widgets: [`RovingFocus`], [`ListNav`], and
//! [`DisclosureState`].

/// Axis for keyboard roving focus navigation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RovingAxis {
    /// Left/Right arrows move focus.
    #[default]
    Horizontal,
    /// Up/Down arrows move focus.
    Vertical,
    /// Both horizontal and vertical arrows move focus.
    Both,
}

/// Outcome of a [`RovingFocus`] key step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RovingOutcome {
    /// Key was handled and focus should move to the returned index.
    Moved(usize),
    /// Key was not a navigation key for this axis.
    Ignored,
}

/// Keyboard roving-tabindex navigation helper supporting wraparound, Home/End, and disabled items.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RovingFocus {
    axis: RovingAxis,
    wrap: bool,
}

impl RovingFocus {
    /// Creates a roving focus helper for `axis` (wraps by default).
    pub fn new(axis: RovingAxis) -> RovingFocus {
        RovingFocus { axis, wrap: true }
    }

    /// Configures whether stepping past the ends wraps around.
    pub fn wrap(mut self, on: bool) -> Self {
        self.wrap = on;
        self
    }

    /// Computes the next enabled index from `current` on `key`, skipping items where `enabled(i)`
    /// is `false`.
    pub fn step(
        &self,
        key: &str,
        current: usize,
        count: usize,
        enabled: impl Fn(usize) -> bool,
    ) -> RovingOutcome {
        if count == 0 {
            return RovingOutcome::Ignored;
        }
        let dir: Option<isize> = match (self.axis, key) {
            (RovingAxis::Horizontal | RovingAxis::Both, "ArrowRight")
            | (RovingAxis::Vertical | RovingAxis::Both, "ArrowDown") => Some(1),
            (RovingAxis::Horizontal | RovingAxis::Both, "ArrowLeft")
            | (RovingAxis::Vertical | RovingAxis::Both, "ArrowUp") => Some(-1),
            (_, "Home") => {
                return (0..count)
                    .find(|&i| enabled(i))
                    .map_or(RovingOutcome::Ignored, RovingOutcome::Moved);
            }
            (_, "End") => {
                return (0..count)
                    .rev()
                    .find(|&i| enabled(i))
                    .map_or(RovingOutcome::Ignored, RovingOutcome::Moved);
            }
            _ => None,
        };
        let Some(delta) = dir else {
            return RovingOutcome::Ignored;
        };
        let mut idx = current as isize;
        for _ in 0..count {
            idx += delta;
            if self.wrap {
                idx = idx.rem_euclid(count as isize);
            } else if idx < 0 || idx >= count as isize {
                return RovingOutcome::Ignored;
            }
            if enabled(idx as usize) {
                return RovingOutcome::Moved(idx as usize);
            }
        }
        RovingOutcome::Ignored
    }
}

/// Active-item cursor for filtered popups, menus, and command palettes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListNav {
    active: Option<usize>,
}

impl ListNav {
    /// Creates a list navigation state with no active item.
    pub fn new() -> ListNav {
        ListNav { active: None }
    }

    /// Returns the currently highlighted index.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// Sets the active index directly (clamped to `count`).
    pub fn set(&mut self, idx: Option<usize>, count: usize) {
        self.active = idx.filter(|&i| i < count);
    }

    /// Steps the highlight up/down/Home/End across `count` items, skipping disabled indices. With
    /// nothing highlighted, Down goes to the first item and Up to the last.
    pub fn handle_key(&mut self, key: &str, count: usize, enabled: impl Fn(usize) -> bool) -> bool {
        if count == 0 {
            self.active = None;
            return false;
        }
        let key = match (self.active, key) {
            (None, "ArrowDown") => "Home",
            (None, "ArrowUp") => "End",
            _ => key,
        };
        let start = self.active.unwrap_or(0);
        let roving = RovingFocus::new(RovingAxis::Vertical);
        match roving.step(key, start, count, enabled) {
            RovingOutcome::Moved(next) => {
                self.active = Some(next);
                true
            }
            RovingOutcome::Ignored => false,
        }
    }
}

/// Open/closed disclosure state machine with toggle, open, and close transitions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisclosureState {
    open: bool,
}

impl DisclosureState {
    /// Creates a disclosure state initialized to `open`.
    pub fn new(open: bool) -> DisclosureState {
        DisclosureState { open }
    }

    /// Returns whether the disclosure is currently open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the disclosure.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Closes the disclosure.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Toggles the disclosure and returns the new state.
    pub fn toggle(&mut self) -> bool {
        self.open = !self.open;
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roving_focus_skips_disabled_and_wraps() {
        let rf = RovingFocus::new(RovingAxis::Vertical);
        assert_eq!(
            rf.step("ArrowDown", 0, 3, |i| i != 1),
            RovingOutcome::Moved(2)
        );
        assert_eq!(
            rf.step("ArrowDown", 2, 3, |i| i != 1),
            RovingOutcome::Moved(0)
        );
        assert_eq!(rf.step("End", 0, 3, |i| i != 2), RovingOutcome::Moved(1));
    }

    #[test]
    fn list_nav_first_step_lands_on_an_end() {
        let mut nav = ListNav::new();
        assert!(nav.handle_key("ArrowDown", 3, |_| true));
        assert_eq!(nav.active(), Some(0));

        let mut nav = ListNav::new();
        assert!(nav.handle_key("ArrowUp", 3, |_| true));
        assert_eq!(nav.active(), Some(2));

        // Disabled ends are skipped.
        let mut nav = ListNav::new();
        assert!(nav.handle_key("ArrowDown", 3, |i| i != 0));
        assert_eq!(nav.active(), Some(1));
        let mut nav = ListNav::new();
        assert!(nav.handle_key("ArrowUp", 3, |i| i != 2));
        assert_eq!(nav.active(), Some(1));

        // Once highlighted, Down steps on.
        assert!(nav.handle_key("ArrowDown", 3, |_| true));
        assert_eq!(nav.active(), Some(2));
    }
}
