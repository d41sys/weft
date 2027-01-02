//! What runs by itself: the timers of `El::on_interval`, the steps of `Cx::phase`, and the
//! handlers of `El::on_focus_change`. Time is the runtime's clock, which only `advance` moves.
//!
//! What only moves what is drawn (a motion that repeats for ever, the steps of `Cx::phased`, the
//! timers of `El::on_visible_interval_with`) is held while its node cannot be seen: out of the
//! window, or cut off by what clips around it. Whether it can is found again after every layout
//! and scroll (`see`).

use std::collections::HashMap;

use weft_base::Rect;

use super::RuntimeCore;
use crate::act::{Act, Later};
use crate::cx::PhaseAsk;
use crate::el::{Interval, Key};
use crate::keep::{Node, NodeId};
use crate::motion::Held;
use crate::paint::carried_around;

/// The least width and height a node is judged by when it is found whether it can be seen, in
/// px: one with no area is where it is all the same.
const MIN_SIDE: f32 = 1.0;

/// What `Act::after` asked for, and when on the runtime's clock it is due.
pub(super) struct Delay {
    due: f64,
    /// Counts what was asked for, so that what is asked for while others run waits its turn.
    seq: u64,
    later: Later,
}

impl Delay {
    /// Puts off what was asked for after the `asked`th by the time of the step it was asked in.
    pub(super) fn put_off(&mut self, asked: u64, seconds: f32) {
        if self.seq > asked {
            self.due += f64::from(seconds);
        }
    }

    pub(super) fn is(&self, name: &Key) -> bool {
        self.later.name == *name
    }
}

/// The step a clock that steps every `period` seconds is at.
fn step_of(clock: f64, period: f32) -> u64 {
    (clock / f64::from(period)).floor().max(0.0) as u64
}

/// The repeating motions of a node that are not played: all of them in a hidden window, those
/// that repeat for ever on a node that cannot be seen.
pub(super) fn held(hidden: bool, unseen: bool) -> Held {
    if hidden {
        Held::Loops
    } else if unseen {
        Held::Forever
    } else {
        Held::None
    }
}

/// Whether the node is a `shader` or a `mesh` whose time runs, or has an `effect` whose does.
fn plays(n: &Node) -> bool {
    n.props.drawn.as_ref().is_some_and(|d| d.plays)
        || n.props.effect.as_ref().is_some_and(|e| e.plays)
}

/// Whether what is on the node only moves what is drawn, and so waits while it cannot be seen.
fn only_drawn(n: &Node) -> bool {
    n.props.phased.is_some()
        || plays(n)
        || n.props.interval.as_ref().is_some_and(|t| t.seen_only)
        || n.anim.as_ref().is_some_and(|a| a.plays_forever())
}

impl RuntimeCore {
    /// The timer of node `i` that runs: none while it or what it is in leaves, nor while it is
    /// out of sight and only moves what is drawn.
    fn ticking(&self, i: usize) -> Option<&Interval> {
        let n = &self.nodes[i];
        n.props
            .interval
            .as_ref()
            .filter(|t| !(t.seen_only && n.unseen || self.is_leaving(i)))
    }

    /// Whether a motion is still to be played, with what is held held.
    pub(super) fn any_moving(&self) -> bool {
        let hidden = self.hidden;
        self.glowing
            || self.lively.iter().any(|&i| {
                let n = &self.nodes[i];
                n.anim
                    .as_ref()
                    .is_some_and(|a| a.moving(held(hidden, n.unseen)))
            })
    }

    /// Whether a `shader` or a `mesh` that can be seen plays.
    pub(super) fn drawings_playing(&self) -> bool {
        !self.reduced && !self.hidden && !self.drawings.is_empty()
    }

    /// Plays them `seconds` on. The view does not run for it.
    pub(super) fn advance_drawings(&mut self, seconds: f32) {
        if !self.drawings_playing() {
            return;
        }
        for at in 0..self.drawings.len() {
            let i = self.drawings[at];
            if let Some(n) = self.nodes.get_mut(i) {
                n.played += f64::from(seconds);
                crate::keep::invalidate_paint(&mut self.nodes, i);
            }
        }
        self.list = None;
    }

    /// Takes them back to the start, where reduced motion holds them.
    pub(super) fn rewind_drawings(&mut self) {
        for i in 0..self.nodes.len() {
            if self.nodes[i].played != 0.0 {
                self.nodes[i].played = 0.0;
                crate::keep::invalidate_paint(&mut self.nodes, i);
            }
        }
    }

    /// Finds again which nodes with something that only moves what is drawn can be seen, after
    /// a layout or a scroll. A motion that repeats for ever on a node that came into sight plays
    /// on from where it was held, and a `Cx::phased` step that went by while every element
    /// drawn from it was out of sight makes the view run again.
    pub(super) fn see(&mut self) {
        let mut came = false;
        self.drawings.clear();
        // For each ask, of the view or of a row, by its id: whether an element is drawn from
        // it, and whether one that is can be seen.
        let mut drawn: HashMap<u64, (bool, bool)> = self
            .phase_asks
            .iter()
            .chain(self.row_asks.iter().map(|r| &r.ask))
            .map(|a| (a.id, (false, false)))
            .collect();
        for &i in &self.lively {
            let n = &self.nodes[i];
            let unseen = only_drawn(n) && !n.leaving && !self.can_be_seen(i);
            let n = &mut self.nodes[i];
            came |= n.unseen && !unseen;
            n.unseen = unseen;
            if !unseen && plays(n) {
                self.drawings.push(i);
            }
            // A node kept from an earlier run (`memo`) can carry the id of an ask that is gone.
            if let Some(d) = n.props.phased.and_then(|id| drawn.get_mut(&id)) {
                *d = (true, d.1 || !unseen);
            }
        }
        if came && !self.animating {
            self.animating = self.any_moving();
        }
        let held = |a: &PhaseAsk| {
            let (marked, seen) = drawn[&a.id];
            a.local && marked && !seen
        };
        for a in &mut self.phase_asks {
            a.held = held(a);
        }
        for r in &mut self.row_asks {
            r.ask.held = held(&r.ask);
        }
        let clock = self.clock;
        if self
            .phase_asks
            .iter()
            .any(|a| !a.held && step_of(clock, a.period) != a.step)
        {
            self.view_asked();
        }
        self.redo_stepped_rows();
    }

    /// The rows that asked a step that is over, and is not held, are built again: the rest of
    /// their list stays, and the view is not run for it.
    fn redo_stepped_rows(&mut self) {
        let clock = self.clock;
        let stepped: Vec<_> = self
            .row_asks
            .iter()
            .filter(|r| !r.ask.held && step_of(clock, r.ask.period) != r.ask.step)
            .map(|r| (r.list, r.row))
            .collect();
        if stepped.is_empty() {
            return;
        }
        self.rows_redo.extend(stepped);
        self.rows_wanted = true;
        self.layout_stale = true;
        self.list = None;
        self.app.stale = true;
    }

    /// Whether any of node `i` is where it is drawn: in the window and not cut off by what
    /// clips around it, as the pointer finds it (`descend`). Its own box counts every place a
    /// motion that repeats for ever takes it (`Anim::roamed`), so that a loop that carries it out
    /// of its clip and back (a drop falling through a clipped stage) is not held where it went
    /// out. A node the pointer holds is drawn over everything, where the pointer has it: only
    /// the window cuts it. A node with no area counts as a point (`MIN_SIDE`).
    fn can_be_seen(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        let (rect, xf) = n.shape();
        let mut r = if xf.is_identity() {
            rect
        } else {
            xf.map_rect(&rect)
        };
        if let Some(a) = &n.anim {
            r = a.roamed(r);
        }
        // A box with no width or height (a line before its first letter, a part scaled from
        // nothing) is seen where it is, as a point is.
        r = Rect::new(r.x, r.y, r.w.max(MIN_SIDE), r.h.max(MIN_SIDE));
        let mut at = i;
        loop {
            if self.nodes[at].lift.is_some() {
                let (dx, dy) = carried_around(&self.nodes, at);
                r = Rect::new(r.x + dx as f32, r.y + dy as f32, r.w, r.h);
                break;
            }
            let Some(p) = self.frame_parent(at) else {
                break;
            };
            let n = &self.nodes[p];
            let (dx, dy) = n.shift;
            r = Rect::new(r.x + dx as f32, r.y + dy as f32, r.w, r.h);
            let (rect, xf) = n.shape();
            if n.clips() {
                r = r.intersect(&rect);
                if r.w <= 0.0 || r.h <= 0.0 {
                    return false;
                }
            }
            if !xf.is_identity() {
                r = xf.map_rect(&r);
            }
            at = p;
        }
        let window = Rect::new(0.0, 0.0, self.size.0, self.size.1);
        let r = r.intersect(&window);
        r.w > 0.0 && r.h > 0.0
    }

    /// The timers that came with what woke the window start at the end of the step of `seconds`
    /// that is about to be made: it went by before they were there.
    pub(super) fn start_new_timers(&self, seconds: f32) {
        let start = self.clock + f64::from(seconds);
        for &i in &self.lively {
            let timer = &self.nodes[i].timer;
            if timer.get().is_none() && self.ticking(i).is_some() {
                timer.set(Some(start));
            }
        }
    }

    /// The clock moved from `before` to `self.clock`: the view runs again if a step that it
    /// read (`Cx::phase`) is over, and every timer that is due runs once (a timer that fell
    /// several periods behind runs once, not once for each).
    pub(super) fn timers_tick(&mut self, before: f64) {
        let clock = self.clock;
        if self
            .phase_asks
            .iter()
            .any(|a| !a.held && step_of(clock, a.period) != a.step)
        {
            self.state_changed();
        }
        self.redo_stepped_rows();
        let mut due = Vec::new();
        for &i in &self.lively {
            let n = &self.nodes[i];
            let Some(t) = self.ticking(i) else {
                // A timer out of sight starts its wait again when it comes back.
                n.timer.set(None);
                continue;
            };
            let period = f64::from(t.seconds);
            let last = n.timer.get().unwrap_or(before);
            if clock - last >= period {
                let periods = ((clock - last) / period).floor();
                n.timer.set(Some(last + periods * period));
                due.push((t.handler.clone(), (periods * period) as f32));
            } else {
                n.timer.set(Some(last));
            }
        }
        for (h, elapsed) in due {
            let mut act = Act::timed(elapsed);
            h(&mut *self.state, &mut act);
            if !act.take_kept() {
                self.state_changed();
            }
            self.apply(act);
        }
        self.run_delays();
    }

    /// Keeps what `Act::after` asked for, in place of what waited under its name.
    pub(super) fn delay(&mut self, later: Later) {
        self.delays.retain(|d| !d.is(&later.name));
        let seconds = if later.seconds.is_finite() {
            later.seconds.max(0.0)
        } else {
            0.0
        };
        // A frame is asked for even when the handler changed nothing on screen: the host starts
        // to count time at it, so what it slept before now is not taken for a part of the wait.
        self.list = None;
        self.delays_asked += 1;
        self.delays.push(Delay {
            due: self.clock + f64::from(seconds),
            seq: self.delays_asked,
            later,
        });
    }

    /// Runs what has waited long enough, the longest due first. What one of them asks for waits
    /// for the next step of the clock, however short its wait, and takes the place of one under
    /// its name that is due now.
    fn run_delays(&mut self) {
        let (clock, last) = (self.clock, self.delays_asked);
        loop {
            let ripe = |d: &Delay| d.due <= clock && d.seq <= last;
            let next = (0..self.delays.len())
                .filter(|&i| ripe(&self.delays[i]))
                .min_by(|&a, &b| {
                    let at = |i: usize| (self.delays[i].due, self.delays[i].seq);
                    at(a).0.total_cmp(&at(b).0).then(at(a).1.cmp(&at(b).1))
                });
            let Some(i) = next else {
                return;
            };
            let run = self.delays.remove(i).later.run;
            let mut act = Act::new();
            run(&mut *self.state, &mut act);
            if !act.take_kept() {
                self.state_changed();
            }
            self.apply(act);
        }
    }

    /// Seconds until the next timer is due or the next step of a `Cx::phase` begins; `None`
    /// when nothing waits for time. The window wakes then and calls `advance`.
    pub fn timer_delay(&self) -> Option<f32> {
        let clock = self.clock;
        let mut least: Option<f64> = None;
        let mut note = |left: f64| least = Some(least.map_or(left, |l| l.min(left)));
        for &i in &self.lively {
            let n = &self.nodes[i];
            let Some(t) = self.ticking(i) else {
                continue;
            };
            let last = n.timer.get().unwrap_or_else(|| {
                n.timer.set(Some(clock));
                clock
            });
            note((last + f64::from(t.seconds) - clock).max(0.0));
        }
        for d in &self.delays {
            note((d.due - clock).max(0.0));
        }
        let rows = self.row_asks.iter().map(|r| &r.ask);
        for a in self.phase_asks.iter().chain(rows).filter(|a| !a.held) {
            let next = (step_of(clock, a.period) + 1) as f64 * f64::from(a.period);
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
