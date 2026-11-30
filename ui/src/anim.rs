//! CSS transitions and keyframe animations.
//!
//! OWNER: anim agent. Runs after `restyle`: consumes `style_st.changes` to
//! start transitions and keyframe animations, then writes the animated
//! result to `NodeStyle::used` (the only writer of that field). Layout-affecting
//! animated properties call `layout_style_changed(node)`; paint-only ones set
//! `dirty.paint`.
//!
//! Evaluation order per node: base computed style, then transitions, then
//! keyframe animations (animations win). `AnimState::active` lists the nodes
//! that need attention each frame; idle documents have an empty list, so
//! `animate` returns immediately.

use std::sync::Arc;
use std::time::{Duration, Instant};

use weft_base::Easing;
use weft_style::{
    AnimationDirection, ComputedStyle, Display, FillMode, Keyframes, PropertyId, StyleContext,
    StyleEngine, Transition, TransitionProperty,
};

use crate::{NodeId, Ui};

/// A running transition of one property.
struct RunningTransition {
    prop: PropertyId,
    /// Style holding the start value of `prop`.
    from: Arc<ComputedStyle>,
    /// Style holding the end value of `prop` (the computed style at the start).
    to: Arc<ComputedStyle>,
    start: Instant,
    /// Seconds.
    duration: f32,
    delay: f32,
    easing: Easing,
}

/// A keyframe animation attached to an element (kept after it ends while the
/// style still names it, so it does not restart on every restyle).
struct RunningAnimation {
    name: String,
    start: Instant,
    duration: f32,
    delay: f32,
    easing: Easing,
    iterations: f32,
    direction: AnimationDirection,
    fill: FillMode,
    running: bool,
    /// Time the animation was paused (`running == false`).
    paused_at: Option<Instant>,
    finished: bool,
}

/// Per-element animation state (field of `Element::anim`, `None` when idle).
#[derive(Default)]
pub(crate) struct NodeAnim {
    transitions: Vec<RunningTransition>,
    animations: Vec<RunningAnimation>,
    /// The node is in `AnimState::active`.
    in_active: bool,
    /// Its animations changed and must be evaluated even when nothing is live.
    needs_eval: bool,
}

impl NodeAnim {
    /// Something here advances with time.
    fn is_live(&self) -> bool {
        !self.transitions.is_empty() || self.animations.iter().any(|a| a.running && !a.finished)
    }

    fn is_empty(&self) -> bool {
        self.transitions.is_empty() && self.animations.is_empty()
    }
}

/// Global animation state (field `Ui::anim_st`).
#[derive(Default)]
pub(crate) struct AnimState {
    pub frozen: bool,
    pub motion_time: Option<Duration>,
    /// Nodes with running animations or held end values.
    active: Vec<NodeId>,
    /// When animations were frozen.
    frozen_at: Option<Instant>,
    /// Re-evaluate every active node on the next `animate` (time model changed).
    force: bool,
}

/// How far a transition or animation has progressed.
struct Sample {
    /// Animation: whether it affects the style at all (delay without `backwards`, or
    /// an ended animation without `forwards`, do not).
    applies: bool,
    /// Transition: eased progress. Animation: directed progress 0..=1 inside the iteration.
    t: f32,
    finished: bool,
}

impl Ui {
    /// Starts transitions/animations for `style_st.changes` (draining it), then
    /// advances every running one to `now` and updates `used` styles.
    /// Must be cheap when nothing animates.
    pub(crate) fn animate(&mut self, now: Instant) {
        let changes = std::mem::take(&mut self.style_st.changes);
        let st = &self.anim_st;
        let static_time = st.frozen || st.motion_time.is_some();
        if changes.is_empty() && (st.active.is_empty() || (static_time && !st.force)) {
            return;
        }
        let force = std::mem::take(&mut self.anim_st.force);
        let now = if self.anim_st.frozen {
            self.anim_st.frozen_at.unwrap_or(now)
        } else {
            now
        };
        let motion = self.anim_st.motion_time;
        let reduced = self.cx.reduce_motion;

        for change in changes {
            self.start_animations(
                change.node,
                change.old.as_ref(),
                change.inherit_only,
                now,
                motion,
                reduced,
            );
        }

        let active = std::mem::take(&mut self.anim_st.active);
        let mut keep = Vec::with_capacity(active.len());
        for node in active {
            self.advance_node(node, now, motion, reduced, force, &mut keep);
        }
        self.anim_st.active = keep;
    }

    /// Soonest time a running transition or keyframe animation needs a new frame.
    pub(crate) fn anim_next_due(&self, now: Instant) -> Option<Instant> {
        if self.anim_st.frozen || self.anim_st.motion_time.is_some() {
            return None;
        }
        let mut delayed: Option<Instant> = None;
        let mut note = |start: Instant, delay: f32| -> bool {
            if now.saturating_duration_since(start).as_secs_f32() >= delay {
                return true;
            }
            let due = start + Duration::from_secs_f32(delay);
            delayed = Some(delayed.map_or(due, |d| d.min(due)));
            false
        };
        for &node in &self.anim_st.active {
            let Some(anim) = self.dom.element(node).and_then(|e| e.anim.as_deref()) else {
                continue;
            };
            for t in &anim.transitions {
                if note(t.start, t.delay) {
                    return Some(now + FRAME);
                }
            }
            for a in anim.animations.iter().filter(|a| a.running && !a.finished) {
                if note(a.start, a.delay) {
                    return Some(now + FRAME);
                }
            }
        }
        delayed
    }

    /// Number of running transitions + keyframe animations (for `UiStats::animations`).
    pub(crate) fn anim_count(&self) -> u32 {
        let mut n = 0;
        for &node in &self.anim_st.active {
            if let Some(anim) = self.dom.element(node).and_then(|e| e.anim.as_deref()) {
                n += anim.transitions.len()
                    + anim
                        .animations
                        .iter()
                        .filter(|a| a.running && !a.finished)
                        .count();
            }
        }
        n as u32
    }

    /// A node was freed.
    pub(crate) fn anim_node_freed(&mut self, node: NodeId) {
        if self
            .dom
            .element(node)
            .is_some_and(|e| e.anim.as_ref().is_some_and(|a| a.in_active))
        {
            self.anim_st.active.retain(|&n| n != node);
        }
    }

    // ---- public API owned by this module ----

    /// `prefers-reduced-motion`; also shortens transitions to 0.
    pub fn set_reduce_motion(&mut self, on: bool) {
        if self.cx.reduce_motion == on {
            return;
        }
        self.cx.reduce_motion = on;
        self.anim_st.force = true;
        self.style_dirty_all();
    }

    /// Freezes animation time (harness `freeze-anims`): running transitions and
    /// keyframes stay where they are; transitions started while frozen show their
    /// end value (or the `motion-at` time when set); carets stop blinking.
    pub fn set_animations_frozen(&mut self, frozen: bool) {
        let st = &mut self.anim_st;
        if st.frozen == frozen {
            return;
        }
        st.frozen = frozen;
        if frozen {
            st.frozen_at = Some(self.now);
            return;
        }
        let Some(since) = st.frozen_at.take() else {
            return;
        };
        // Time stood still: move every start so elapsed time excludes the freeze.
        // Transitions that began while frozen were shown at their end: finish them.
        let paused = self.now.saturating_duration_since(since);
        self.anim_st.force = true;
        let active = std::mem::take(&mut self.anim_st.active);
        for &node in &active {
            let Some(anim) = self
                .dom
                .element_mut(node)
                .and_then(|e| e.anim.as_deref_mut())
            else {
                continue;
            };
            anim.transitions.retain(|t| t.start < since);
            for t in &mut anim.transitions {
                t.start += paused;
            }
            for a in &mut anim.animations {
                a.start += paused;
                if let Some(p) = &mut a.paused_at {
                    *p += paused;
                }
            }
        }
        self.anim_st.active = active;
    }

    /// Shows every animation as it is `t` after it started (harness `motion-at`); `None` = live.
    pub fn set_motion_time(&mut self, t: Option<Duration>) {
        if self.anim_st.motion_time == t {
            return;
        }
        self.anim_st.motion_time = t;
        self.anim_st.force = true;
    }

    /// Whether neither `node` nor an ancestor is `display: none` (CSS: elements
    /// outside the rendered tree run no animations).
    fn in_rendered_tree(&self, node: NodeId) -> bool {
        let mut cur = Some(node);
        while let Some(id) = cur {
            if self
                .dom
                .element(id)
                .and_then(|e| e.style.computed.as_deref())
                .is_some_and(|s| s.display == Display::None)
            {
                return false;
            }
            cur = self.dom.parent(id);
        }
        true
    }

    /// `node`'s `display` switched to or from `none`. Hiding cancels every
    /// animation and transition below it; showing restarts the descendants'
    /// keyframe animations from their beginning.
    pub(crate) fn anim_display_changed(&mut self, node: NodeId, hidden: bool) {
        let mut stack: Vec<NodeId> = self.dom.children(node).to_vec();
        while let Some(id) = stack.pop() {
            stack.extend_from_slice(self.dom.children(id));
            let Some(el) = self.dom.element_mut(id) else {
                continue;
            };
            if hidden {
                if el.anim.take().is_some() {
                    el.style.used = None;
                }
            } else if el
                .style
                .computed
                .as_ref()
                .is_some_and(|s| !s.animations.is_empty())
            {
                self.style_st.changes.push(crate::style::StyleChange {
                    node: id,
                    old: None,
                    inherit_only: false,
                });
            }
        }
    }

    // ---- internals ----

    /// Registers transitions and keyframe animations for one changed element and
    /// marks it for evaluation.
    fn start_animations(
        &mut self,
        node: NodeId,
        old: Option<&Arc<ComputedStyle>>,
        inherit_only: bool,
        now: Instant,
        motion: Option<Duration>,
        reduced: bool,
    ) {
        let Some(el) = self.dom.element(node) else {
            return;
        };
        let Some(new) = el.style.computed.clone() else {
            return;
        };
        if el.anim.is_none() && new.transitions.is_empty() && new.animations.is_empty() {
            return;
        }
        let mut anim = self
            .dom
            .element_mut(node)
            .and_then(|e| e.anim.take())
            .unwrap_or_default();

        if !self.in_rendered_tree(node) {
            anim.transitions.clear();
            anim.animations.clear();
        } else {
            if reduced {
                // Reduced motion: values jump to their end.
                anim.transitions.clear();
            } else if let Some(old) = old.filter(|o| !inherit_only && o.display != Display::None) {
                start_transitions(&mut anim, old, &new, now, motion);
            }
            sync_animations(&mut anim, &new, &self.styles, now);
        }
        anim.needs_eval = true;

        let in_active = anim.in_active;
        if anim.is_empty() && !in_active {
            // `used` may still hold a value of an animation that was just removed.
            self.commit_used(node, None);
            return;
        }
        if !in_active {
            anim.in_active = true;
            self.anim_st.active.push(node);
        }
        if let Some(el) = self.dom.element_mut(node) {
            el.anim = Some(anim);
        }
    }

    /// Evaluates one active node at `now`, writes its `used` style and pushes it
    /// onto `keep` when it still needs attention.
    fn advance_node(
        &mut self,
        node: NodeId,
        now: Instant,
        motion: Option<Duration>,
        reduced: bool,
        force: bool,
        keep: &mut Vec<NodeId>,
    ) {
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        let Some(mut anim) = el.anim.take() else {
            return;
        };
        let Some(base) = el.style.computed.clone() else {
            return;
        };

        if !anim.needs_eval && !force && !anim.is_live() {
            // Holding an end value: nothing to recompute.
            el.anim = Some(anim);
            keep.push(node);
            return;
        }
        anim.needs_eval = false;

        if !self.in_rendered_tree(node) {
            anim.transitions.clear();
            anim.animations.clear();
        }

        let parent = self
            .dom
            .parent(node)
            .and_then(|p| self.style_arc(p))
            .cloned();
        let mut style = (*base).clone();
        let mut applied = false;
        // Frozen without `motion-at`: a new style shows at once, but the transition
        // stays registered so `motion-at` can still sample it.
        let hold_since = if self.anim_st.frozen && motion.is_none() && !reduced {
            self.anim_st.frozen_at
        } else {
            None
        };

        anim.transitions.retain(|tr| {
            let s = if hold_since.is_some_and(|since| tr.start >= since) {
                Sample {
                    applies: true,
                    t: 1.0,
                    finished: false,
                }
            } else {
                sample_transition(tr, now, motion, reduced)
            };
            style.interpolate(tr.prop, &tr.from, &tr.to, s.t);
            applied |= !s.finished;
            !s.finished
        });

        for a in &mut anim.animations {
            let s = sample_animation(a, now, motion, reduced);
            a.finished = s.finished;
            if !s.applies {
                continue;
            }
            if let Some(kf) = self.styles.keyframes(&a.name) {
                applied |= apply_keyframes(
                    &self.styles,
                    kf,
                    &base,
                    parent.as_deref(),
                    &self.cx,
                    a.easing,
                    s.t,
                    &mut style,
                );
            }
        }

        let holding = applied;
        let in_active = anim.is_live() || holding;
        anim.in_active = in_active;
        let empty = anim.is_empty();
        if !empty && let Some(el) = self.dom.element_mut(node) {
            el.anim = Some(anim);
        }
        self.commit_used(node, holding.then(|| Arc::new(style)));
        if in_active && !empty {
            keep.push(node);
        }
    }

    /// Stores a new `used` style and raises the invalidations it implies.
    fn commit_used(&mut self, node: NodeId, new: Option<Arc<ComputedStyle>>) {
        let Some(el) = self.dom.element_mut(node) else {
            return;
        };
        let Some(computed) = el.style.computed.clone() else {
            el.style.used = None;
            return;
        };
        if el.style.used == new {
            return;
        }
        let old = std::mem::replace(&mut el.style.used, new.clone());
        let old: &ComputedStyle = old.as_deref().unwrap_or(&computed);
        let cur: &ComputedStyle = new.as_deref().unwrap_or(&computed);
        let layout = Ui::layout_differs(old, cur);
        let inherited = inherited_differs(old, cur);
        if layout {
            self.layout_style_changed(node);
        }
        self.dirty.paint = true;
        if inherited {
            self.style_inherit_changed(node);
        }
    }
}

/// Frame interval requested while something animates (~120 Hz vsync).
const FRAME: Duration = Duration::from_millis(8);

/// The transition of `new.transitions` that covers `prop` (the last one wins).
fn transition_for(transitions: &[Transition], prop: PropertyId) -> Option<&Transition> {
    transitions.iter().rev().find(|t| match t.property {
        TransitionProperty::All => true,
        TransitionProperty::Prop(p) => p == prop,
        TransitionProperty::None => false,
    })
}

/// Starts, retargets or cancels transitions after `old` changed to `new`.
fn start_transitions(
    anim: &mut NodeAnim,
    old: &Arc<ComputedStyle>,
    new: &Arc<ComputedStyle>,
    now: Instant,
    motion: Option<Duration>,
) {
    for &prop in PropertyId::ALL {
        let running = anim.transitions.iter().position(|t| t.prop == prop);
        let Some(spec) = transition_for(&new.transitions, prop) else {
            if let Some(i) = running {
                anim.transitions.swap_remove(i);
            }
            continue;
        };
        if !old.differs(new, prop) {
            continue;
        }
        let duration = match spec.easing {
            Easing::Spring { response, damping } => weft_anim::spring_duration(response, damping),
            _ => spec.duration.max(0.0),
        };
        let previous = running.map(|i| anim.transitions.swap_remove(i));
        if duration <= 0.0 && spec.delay <= 0.0 {
            continue;
        }
        // A reversed or retargeted transition starts from the value it showed.
        let from = match previous {
            Some(p) => {
                let s = sample_transition(&p, now, motion, false);
                let mut shown = (**new).clone();
                shown.interpolate(prop, &p.from, &p.to, s.t);
                Arc::new(shown)
            }
            None => old.clone(),
        };
        if !from.differs(new, prop) {
            continue;
        }
        anim.transitions.push(RunningTransition {
            prop,
            from,
            to: new.clone(),
            start: now,
            duration,
            delay: spec.delay,
            easing: spec.easing,
        });
    }
}

/// Matches the node's animations to `new.animations` by name: new names start,
/// missing ones drop, kept ones take the new timing and play state.
fn sync_animations(anim: &mut NodeAnim, new: &ComputedStyle, styles: &StyleEngine, now: Instant) {
    let mut old = std::mem::take(&mut anim.animations);
    for def in &new.animations {
        if def.name.is_empty() || styles.keyframes(&def.name).is_none() {
            continue;
        }
        if anim.animations.iter().any(|a| a.name == def.name) {
            continue;
        }
        match old.iter().position(|a| a.name == def.name) {
            Some(i) => {
                let mut a = old.swap_remove(i);
                a.duration = def.duration;
                a.delay = def.delay;
                a.easing = def.easing;
                a.iterations = def.iterations;
                a.direction = def.direction;
                a.fill = def.fill_mode;
                if def.running != a.running {
                    if def.running {
                        if let Some(p) = a.paused_at.take() {
                            // Resuming: the paused span does not count.
                            a.start += now.saturating_duration_since(p);
                        }
                    } else {
                        a.paused_at = Some(now);
                    }
                    a.running = def.running;
                }
                anim.animations.push(a);
            }
            None => anim.animations.push(RunningAnimation {
                name: def.name.clone(),
                start: now,
                duration: def.duration,
                delay: def.delay,
                easing: def.easing,
                iterations: def.iterations,
                direction: def.direction,
                fill: def.fill_mode,
                running: def.running,
                paused_at: (!def.running).then_some(now),
                finished: false,
            }),
        }
    }
}

fn sample_transition(
    tr: &RunningTransition,
    now: Instant,
    motion: Option<Duration>,
    reduced: bool,
) -> Sample {
    let elapsed = if reduced {
        f32::INFINITY
    } else if let Some(m) = motion {
        m.as_secs_f32()
    } else {
        now.saturating_duration_since(tr.start).as_secs_f32()
    };
    if elapsed < tr.delay {
        return Sample {
            applies: true,
            t: 0.0,
            finished: false,
        };
    }
    let active = elapsed - tr.delay;
    if tr.duration <= 0.0 || active >= tr.duration {
        return Sample {
            applies: true,
            t: 1.0,
            finished: true,
        };
    }
    Sample {
        applies: true,
        t: weft_anim::ease(&tr.easing, active / tr.duration),
        finished: false,
    }
}

/// Progress of the iteration `idx` at `prog` (0..=1) under `direction`.
fn directed(direction: AnimationDirection, idx: u64, prog: f32) -> f32 {
    let odd = idx % 2 == 1;
    let reversed = match direction {
        AnimationDirection::Normal => false,
        AnimationDirection::Reverse => true,
        AnimationDirection::Alternate => odd,
        AnimationDirection::AlternateReverse => !odd,
    };
    if reversed { 1.0 - prog } else { prog }
}

fn sample_animation(
    a: &RunningAnimation,
    now: Instant,
    motion: Option<Duration>,
    reduced: bool,
) -> Sample {
    let backwards = matches!(a.fill, FillMode::Backwards | FillMode::Both);
    let forwards = matches!(a.fill, FillMode::Forwards | FillMode::Both);
    let elapsed = if reduced {
        f32::INFINITY
    } else if let Some(m) = motion {
        m.as_secs_f32()
    } else {
        a.paused_at
            .unwrap_or(now)
            .saturating_duration_since(a.start)
            .as_secs_f32()
    };
    if elapsed < a.delay {
        return Sample {
            applies: backwards,
            t: directed(a.direction, 0, 0.0),
            finished: false,
        };
    }
    let active = elapsed - a.delay;
    let duration = a.duration.max(0.0);
    // Infinite animations never end, except when they have no duration or motion is reduced.
    let iterations = if a.iterations.is_infinite() {
        (duration <= 0.0 || reduced).then_some(1.0)
    } else {
        Some(a.iterations.max(0.0))
    };
    if let Some(iters) = iterations
        && active >= duration * iters
    {
        let (idx, prog) = if iters <= 0.0 {
            (0, 0.0)
        } else if iters.fract() == 0.0 {
            (iters as u64 - 1, 1.0)
        } else {
            (iters as u64, iters.fract())
        };
        return Sample {
            applies: forwards,
            t: directed(a.direction, idx, prog),
            finished: true,
        };
    }
    let cycles = active / duration;
    let idx = cycles.floor();
    Sample {
        applies: true,
        t: directed(a.direction, idx as u64, cycles - idx),
        finished: false,
    }
}

/// The style of the keyframe group at `frames[idx]` on top of `base` (`None` = the base itself).
fn frame_style(
    engine: &StyleEngine,
    kf: &Keyframes,
    idx: Option<usize>,
    base: &ComputedStyle,
    parent: Option<&ComputedStyle>,
    cx: &StyleContext,
) -> ComputedStyle {
    let mut style = base.clone();
    if let Some(i) = idx {
        let offset = kf.frames[i].offset;
        for f in kf.frames.iter().filter(|f| f.offset == offset) {
            engine.apply_block(&mut style, &f.block, parent, cx);
        }
    }
    style
}

/// Writes the keyframe value at directed progress `p` into `target` for every
/// property the surrounding frames animate. Returns whether the keyframes had frames.
#[allow(clippy::too_many_arguments)]
fn apply_keyframes(
    engine: &StyleEngine,
    kf: &Keyframes,
    base: &ComputedStyle,
    parent: Option<&ComputedStyle>,
    cx: &StyleContext,
    anim_easing: Easing,
    p: f32,
    target: &mut ComputedStyle,
) -> bool {
    if kf.frames.is_empty() {
        return false;
    }
    let p = p.clamp(0.0, 1.0);
    let lo = kf.frames.iter().rposition(|f| f.offset <= p);
    let hi = kf.frames.iter().position(|f| f.offset > p);
    // A missing 0% / 100% frame is the element's base style.
    let o_from = lo.map_or(0.0, |i| kf.frames[i].offset);
    let o_to = hi.map_or(1.0, |i| kf.frames[i].offset);
    let local = if o_to > o_from {
        ((p - o_from) / (o_to - o_from)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let easing = lo.and_then(|i| kf.frames[i].easing).unwrap_or(anim_easing);
    let t = weft_anim::ease(&easing, local);

    let from = frame_style(engine, kf, lo, base, parent, cx);
    let to = frame_style(engine, kf, hi, base, parent, cx);
    for &prop in PropertyId::ALL {
        if from.differs(&to, prop) || from.differs(base, prop) {
            target.interpolate(prop, &from, &to, t);
        }
    }
    true
}

/// A property that children inherit differs.
fn inherited_differs(a: &ComputedStyle, b: &ComputedStyle) -> bool {
    a.color != b.color
        || a.font_size != b.font_size
        || a.font_weight != b.font_weight
        || a.letter_spacing != b.letter_spacing
        || a.line_height != b.line_height
        || a.visibility != b.visibility
}
