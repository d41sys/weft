//! What runs by itself: the timers of `El::on_interval`, the steps of `Cx::phase`, and the
//! handlers of `El::on_focus_change`. Time is the runtime's clock, which only `advance` moves.

use super::RuntimeCore;
use crate::act::Act;
use crate::keep::NodeId;

/// The step a clock that steps every `period` seconds is at.
fn step_of(clock: f64, period: f32) -> u64 {
    (clock / f64::from(period)).floor().max(0.0) as u64
}

impl RuntimeCore {
    /// The clock moved from `before` to `self.clock`: the view runs again if a step that it
    /// read (`Cx::phase`) is over, and every timer that is due runs once (a timer that fell
    /// several periods behind runs once, not once for each).
    pub(super) fn timers_tick(&mut self, before: f64) {
        let clock = self.clock;
        if self.phase_asks.iter().any(|&(period, step)| {
            period.is_finite() && period > 0.0 && step_of(clock, period) != step
        }) {
            self.state_changed();
        }
        let mut due = Vec::new();
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            let Some((period, handler)) = n
                .props
                .interval
                .as_ref()
                .filter(|(p, _)| p.is_finite() && *p > 0.0 && !self.is_leaving(i))
            else {
                n.timer.set(None);
                continue;
            };
            let period = f64::from(*period);
            let last = n.timer.get().unwrap_or(before);
            if clock - last >= period {
                let periods = ((clock - last) / period).floor();
                let elapsed = periods * period;
                if elapsed.is_finite() {
                    n.timer.set(Some(last + elapsed));
                    due.push((handler.clone(), elapsed as f32));
                } else {
                    n.timer.set(Some(clock));
                }
            } else {
                n.timer.set(Some(last));
            }
        }
        for (h, elapsed) in due {
            let mut act = Act::timed(elapsed);
            h(&mut *self.state, &mut act);
            self.state_changed();
            self.apply(act);
        }
    }

    /// Seconds until the next timer is due or the next step of a `Cx::phase` begins; `None`
    /// when nothing waits for time. The window wakes then and calls `advance`.
    pub(crate) fn timer_delay(&self) -> Option<f32> {
        let clock = self.clock;
        let mut least: Option<f64> = None;
        let mut note = |left: f64| {
            if left.is_finite() {
                let left = left.max(0.0);
                if (left as f32).is_finite() {
                    least = Some(least.map_or(left, |l| l.min(left)));
                }
            }
        };
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            let Some((period, _)) = n
                .props
                .interval
                .as_ref()
                .filter(|(p, _)| p.is_finite() && *p > 0.0 && !self.is_leaving(i))
            else {
                continue;
            };
            let last = n.timer.get().unwrap_or_else(|| {
                n.timer.set(Some(clock));
                clock
            });
            note(last + f64::from(*period) - clock);
        }
        for &(period, _) in &self.phase_asks {
            if !period.is_finite() || period <= 0.0 {
                continue;
            }
            let Some(next_step) = step_of(clock, period).checked_add(1) else {
                continue;
            };
            let next = next_step as f64 * f64::from(period);
            note(next - clock);
        }
        least.map(|l| l as f32)
    }

    /// The focus went from `old` to `new`: the `on_focus_change` of what it left runs with
    /// `false`, then that of what it came into with `true`. An element it moved within runs
    /// neither.
    pub(super) fn focus_handlers(&mut self, old: Option<NodeId>, new: Option<NodeId>) {
        let chain = |rt: &Self, id: Option<NodeId>| {
            let mut out = Vec::new();
            let mut at = id.and_then(|id| rt.index_of(id));
            while let Some(i) = at {
                out.push(i);
                at = rt.nodes[i].parent;
            }
            out
        };
        let (from, to) = (chain(self, old), chain(self, new));
        let mut run = Vec::new();
        for &i in from.iter().filter(|i| !to.contains(i)) {
            if let Some(h) = self.nodes[i].props.on_focus.clone() {
                run.push((h, false));
            }
        }
        for &i in to.iter().filter(|i| !from.contains(i)) {
            if let Some(h) = self.nodes[i].props.on_focus.clone() {
                run.push((h, true));
            }
        }
        for (h, within) in run {
            self.act(|s, a| h(s, a, within));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use crate::{Cx, El, Runtime, col, el};

    type TimerHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut crate::act::Act)>;

    fn empty_view(_: &u32, _: &Cx) -> El<u32> {
        col().child(el().key("t"))
    }

    #[test]
    fn non_finite_non_positive_periods_and_step_overflow_are_skipped() {
        let mut rt = Runtime::new(0u32, empty_view, (100.0, 100.0), 1.0, false);
        rt.advance(0.0);

        // Huge clock where step_of(clock, 0.001) saturates to u64::MAX: step_of + 1 must not panic
        // or wrap to 0.
        rt.core.clock = 1e30;
        rt.core.phase_asks = vec![(0.001, 0)];
        assert_eq!(rt.core.timer_delay(), None);

        // Non-finite / non-positive phase periods are skipped in both timers_tick and timer_delay.
        rt.core.clock = 1.0;
        rt.core.phase_asks = vec![
            (f32::INFINITY, 0),
            (f32::NEG_INFINITY, 0),
            (f32::NAN, 0),
            (0.0, 0),
            (-1.0, 0),
        ];
        rt.core.timers_tick(0.0);
        assert_eq!(rt.core.timer_delay(), None);

        // Non-finite / non-positive interval periods are skipped and clear n.timer.
        let handler: TimerHandler = Rc::new(|_, _| panic!("invalid interval must not fire"));
        for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 0.0, -0.5] {
            rt.core.nodes[1].timer.set(Some(0.0));
            rt.core.nodes[1].props.interval = Some((bad, Rc::clone(&handler)));
            rt.core.timers_tick(0.0);
            assert_eq!(rt.core.nodes[1].timer.get(), None);
            assert_eq!(rt.core.timer_delay(), None);
        }

        // Delay that is finite in f64 but overflows f32::MAX to inf must not return Some(inf).
        rt.core.clock = 0.0;
        rt.core.nodes[1].props.interval = Some((f32::MAX, handler));
        rt.core.nodes[1].timer.set(Some(1e38));
        assert_eq!(rt.core.timer_delay(), None);
    }

    #[test]
    fn leaving_ancestor_clears_descendant_timer_and_skips_delay() {
        let mut rt = Runtime::new(0u32, empty_view, (100.0, 100.0), 1.0, false);
        rt.advance(0.0);

        let handler: TimerHandler =
            Rc::new(|_, _| panic!("leaving descendant timer must not fire"));
        rt.core.nodes[0].leaving = true;
        rt.core.nodes[1].leaving = false;
        rt.core.nodes[1].props.interval = Some((0.1, handler));
        rt.core.nodes[1].timer.set(Some(0.0));

        assert_eq!(rt.core.timer_delay(), None);
        rt.core.clock = 1.0;
        rt.core.timers_tick(0.0);
        assert_eq!(rt.core.nodes[1].timer.get(), None);
    }
}
