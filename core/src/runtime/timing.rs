//! What runs by itself: the timers of `El::on_interval`, the steps of `Cx::phase`, and the
//! handlers of `El::on_focus_change`. Time is the runtime's clock, which only `advance` moves.

use super::Runtime;
use crate::act::Act;
use crate::keep::NodeId;

/// The step a clock that steps every `period` seconds is at.
fn step_of(clock: f64, period: f32) -> u64 {
    (clock / f64::from(period)).floor().max(0.0) as u64
}

impl<S: 'static> Runtime<S> {
    /// The clock moved from `before` to `self.clock`: the view runs again if a step that it
    /// read (`Cx::phase`) is over, and every timer that is due runs once (a timer that fell
    /// several periods behind runs once, not once for each).
    pub(super) fn timers_tick(&mut self, before: f64) {
        let clock = self.clock;
        if self
            .phase_asks
            .iter()
            .any(|&(period, step)| step_of(clock, period) != step)
        {
            self.state_changed();
        }
        let mut due = Vec::new();
        for n in &self.nodes {
            let Some((period, handler)) = n.props.interval.as_ref().filter(|_| !n.leaving) else {
                n.timer.set(None);
                continue;
            };
            let period = f64::from(*period);
            let last = n.timer.get().unwrap_or(before);
            if clock - last >= period {
                let periods = ((clock - last) / period).floor();
                n.timer.set(Some(last + periods * period));
                due.push((handler.clone(), (periods * period) as f32));
            } else {
                n.timer.set(Some(last));
            }
        }
        for (h, elapsed) in due {
            let mut act = Act::timed(elapsed);
            h(&mut self.state, &mut act);
            self.state_changed();
            self.apply(act);
        }
    }

    /// Seconds until the next timer is due or the next step of a `Cx::phase` begins; `None`
    /// when nothing waits for time. The window wakes then and calls `advance`.
    pub(crate) fn timer_delay(&self) -> Option<f32> {
        let clock = self.clock;
        let mut least: Option<f64> = None;
        let mut note = |left: f64| least = Some(least.map_or(left, |l| l.min(left)));
        for n in &self.nodes {
            let Some((period, _)) = n.props.interval.as_ref().filter(|_| !n.leaving) else {
                continue;
            };
            let last = n.timer.get().unwrap_or_else(|| {
                n.timer.set(Some(clock));
                clock
            });
            note((last + f64::from(*period) - clock).max(0.0));
        }
        for &(period, _) in &self.phase_asks {
            let next = (step_of(clock, period) + 1) as f64 * f64::from(period);
            note((next - clock).max(0.0));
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
