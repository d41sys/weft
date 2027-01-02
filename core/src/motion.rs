//! Motion: how a value of a kept node gets from where it was to where the view now says it
//! should be. Springs and easings step in seconds the caller hands to `Runtime::advance`;
//! nothing here reads a clock.

use std::sync::Arc;
use weft_anim::{Spring, ease, spring_duration};

use weft_base::{Color, Easing, Point, Projective, Size};
use weft_gfx::Path;

use crate::el::RoundWay;

/// Reduced motion fades no longer than this.
const REDUCED_FADE: f32 = 0.12;

/// A shake (`El::shake`): a spring that starts at this many px a second and swings about three
/// times, the first one some 6 px out.
const SHAKE_VELOCITY: f32 = 400.0;
const SHAKE_RESPONSE: f32 = 0.14;
const SHAKE_DAMPING: f32 = 0.3;
/// A spring that has not settled by now (an undamped one never does) is put at its target.
const SPRING_LIMIT: f32 = 10.0;
/// A step longer than this is cut: a spring or an easing is over by then anyway.
pub(crate) const MAX_STEP: f32 = 60.0;

/// Settling distance in px, and for unit-less values (scale, opacity, colour channels).
const EPS_PX: f32 = 0.01;
const EPS_UNIT: f32 = 0.001;

fn finite_or(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

/// How a value moves to a new target: over a fixed time along an easing curve, or by a spring,
/// once or over and over (see `repeat`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    kind: Kind,
    repeat: Option<(Repeat, bool)>,
    /// Seconds it holds still before it moves, once.
    delay: f32,
}

/// How many times a repeating motion plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    /// This many plays in all: `Times(1)` is no repeat, and `Times(0)` the same.
    Times(u32),
    /// Until the target changes.
    Forever,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Ease { seconds: f32, easing: Easing },
    Spring { stiffness: f32, damping: f32 },
}

impl Motion {
    /// Over `seconds`, fast at first and slowing into the target.
    pub fn ease(seconds: f32) -> Motion {
        Motion::of(Kind::Ease {
            seconds,
            easing: Easing::CubicBezier(0.2, 0.0, 0.0, 1.0),
        })
    }

    /// Over `seconds`, slow out of the start and slow into the target. The motion of a value
    /// that goes back and forth on its own (`repeat` with `alternate`: a drift, a sway, a
    /// breath): it turns round gently instead of at full speed.
    pub fn ease_in_out(seconds: f32) -> Motion {
        Motion::of(Kind::Ease {
            seconds,
            easing: Easing::CubicBezier(0.45, 0.0, 0.55, 1.0),
        })
    }

    /// Over `seconds`, at a constant speed.
    pub fn linear(seconds: f32) -> Motion {
        Motion::of(Kind::Ease {
            seconds,
            easing: Easing::Linear,
        })
    }

    /// A spring of unit mass: the pull to the target is `stiffness` per px, the drag
    /// `damping` per px/s. The theme's `SpringSpec` values are these.
    pub fn spring(stiffness: f32, damping: f32) -> Motion {
        Motion::of(Kind::Spring { stiffness, damping })
    }

    /// An analytic spring parameterized perceptually by `duration` (seconds) and `bounce`
    /// (`0.0` = critically damped, `> 0.0` = bouncy, `< 0.0` = smooth/overdamped).
    pub fn spring_bouncy(duration: f32, bounce: f32) -> Motion {
        let spec = crate::theme::SpringSpec::from_duration_bounce(duration, bounce);
        Motion::spring(spec.stiffness, spec.damping)
    }

    fn of(kind: Kind) -> Motion {
        Motion {
            kind,
            repeat: None,
            delay: 0.0,
        }
    }

    /// Plays again after it ends, `times` plays in all. A value that is moved by it (an
    /// opacity, a scale, a place) runs from where it was to where the view puts it; with
    /// `alternate` it then runs back and forth between the two, so that a play that is not
    /// the first goes the other way, and the last one ends at the view's value; without it,
    /// every play starts again from where the first one started. A new target ends it.
    ///
    /// A dot that breathes is a value the view changes while something is going on, moved
    /// by `Motion::ease(0.9).repeat(Repeat::Forever, true)`. With reduced motion it is not
    /// played: the value holds the middle of the way, and the window is not kept drawing. It
    /// is not played either while the window is hidden, if the window says so
    /// (`Runtime::set_hidden`).
    pub fn repeat(mut self, times: Repeat, alternate: bool) -> Motion {
        self.repeat = match times {
            Repeat::Times(n) if n <= 1 => None,
            _ => Some((times, alternate)),
        };
        self
    }

    /// Holds the value where it is for `seconds` before it moves, the first play only: the
    /// pieces of a stagger (the words of a line, the items of a list that come in together)
    /// start one after another on the same motion. Reduced motion does not wait.
    pub fn delay(mut self, seconds: f32) -> Motion {
        self.delay = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        self
    }

    /// Whether it plays more than once.
    fn loops(self) -> bool {
        self.repeat.is_some()
    }

    /// Whether it plays until the target changes (`Repeat::Forever`).
    pub(crate) fn forever(self) -> bool {
        matches!(self.repeat, Some((Repeat::Forever, _)))
    }

    /// The motion at its start, `None` when there is nothing to move over (no time, or a
    /// spring that cannot be made sense of).
    fn start(self, from: f32, fade_cap: bool, wait: f32) -> Option<Run> {
        if !from.is_finite() {
            return None;
        }
        match self.kind {
            Kind::Ease { seconds, easing } => {
                if !seconds.is_finite() || seconds <= 0.0 {
                    return None;
                }
                let dur = if fade_cap {
                    seconds.min(REDUCED_FADE)
                } else {
                    seconds
                };
                Some(Run::Ease {
                    from,
                    t: -wait,
                    dur,
                    easing,
                })
            }
            Kind::Spring { stiffness, damping } => {
                if !stiffness.is_finite() || stiffness <= 0.0 {
                    return None;
                }
                let omega = stiffness.sqrt();
                let response = std::f32::consts::TAU / omega;
                if !response.is_finite() || response <= 0.0 {
                    return None;
                }
                let raw_ratio = damping / (2.0 * omega);
                let ratio = if damping.is_finite() && raw_ratio.is_finite() {
                    raw_ratio.max(0.0)
                } else {
                    1.0
                };
                if fade_cap {
                    let spring_dur = spring_duration(response, ratio);
                    if !spring_dur.is_finite() || spring_dur <= 0.0 {
                        return None;
                    }
                    let dur = spring_dur.min(REDUCED_FADE);
                    return Some(Run::Ease {
                        from,
                        t: 0.0,
                        dur,
                        easing: Easing::CubicBezier(0.2, 0.0, 0.0, 1.0),
                    });
                }
                Some(Run::Spring {
                    from,
                    response,
                    damping: ratio,
                    age: -wait,
                })
            }
        }
    }
}

impl From<crate::theme::SpringSpec> for Motion {
    fn from(s: crate::theme::SpringSpec) -> Motion {
        Motion::spring(s.stiffness, s.damping)
    }
}

/// How an element looks while it is not on the screen: before it comes in, after it goes out.
/// The look it has on the screen is its own. Defaults change nothing, so name what moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub(crate) motion: Motion,
    pub(crate) opacity: f32,
    pub(crate) offset: Point,
    pub(crate) scale: f32,
    pub(crate) along_line: bool,
    pub(crate) draw: f32,
    /// Radians, clockwise.
    pub(crate) turn: f32,
    pub(crate) sweep: f32,
    pub(crate) blur: f32,
    pub(crate) effect: f32,
}

impl Transition {
    /// Creates an identity transition using the given motion timing.
    pub fn new(motion: impl Into<Motion>) -> Transition {
        Transition {
            motion: motion.into(),
            opacity: 1.0,
            offset: Point::ZERO,
            scale: 1.0,
            along_line: false,
            draw: 1.0,
            turn: 0.0,
            sweep: 1.0,
            blur: 0.0,
            effect: 0.0,
        }
    }

    /// Fades from and to nothing.
    pub fn fade(motion: impl Into<Motion>) -> Transition {
        Transition::new(motion).opacity(0.0)
    }

    /// The opacity away from the screen, 0 to 1.
    pub fn opacity(mut self, opacity: f32) -> Transition {
        self.opacity = opacity;
        self
    }

    /// How far, in px, the element sits from its place while away.
    pub fn offset(mut self, x: f32, y: f32) -> Transition {
        self.offset = Point::new(x, y);
        self
    }

    /// The scale, about the centre, while away.
    pub fn scale(mut self, scale: f32) -> Transition {
        self.scale = scale;
        self
    }

    /// The x of the offset runs along the line, from the start side to the end side: an element
    /// laid out right to left is offset the other way (a slide from the end side comes from the
    /// left there).
    pub fn along_line(mut self) -> Transition {
        self.along_line = true;
        self
    }

    /// How much of a path's line is drawn while away, 0 to 1, from its start (see
    /// `El::trim`): an `enter` of `draw(0.0)` draws the line in as it comes, an `exit` of it
    /// takes the line back.
    pub fn draw(mut self, share: f32) -> Transition {
        self.draw = share;
        self
    }

    /// How far, in degrees clockwise, the element is turned about its centre while away. A
    /// turn of a whole `-360.0` on a motion that repeats for ever (`Motion::linear(…)
    /// .repeat(Repeat::Forever, false)`) spins the element at an even speed on the renderer's
    /// clock, with no view run. Under reduced motion the element is not turned.
    pub fn turn(mut self, degrees: f32) -> Transition {
        self.turn = degrees.to_radians();
        self
    }

    /// Where the band of a text's sheen (`El::text_sheen`) is while away: 0 just before the
    /// words' start, 1 just past their end, on the screen 1. An `enter` of `sweep(-0.5)` on a
    /// motion that repeats for ever (`Motion::linear(…).repeat(Repeat::Forever, false)`) runs
    /// the band along the words over and over on the renderer's clock, with no view run, and
    /// rests a third of each pass before the start. Under reduced motion it does not move.
    pub fn sweep(mut self, at: f32) -> Transition {
        self.sweep = at;
        self
    }

    /// How much the element is blurred while away, a standard deviation in px: a few px under a
    /// fade hide that two things are drawn at once while one takes the other's place. Under
    /// reduced motion it is not blurred.
    pub fn blur(mut self, radius: f32) -> Transition {
        self.blur = radius;
        self
    }

    /// What `progress()` gives the element's [`El::effect`](crate::El::effect) while away, 1
    /// for the whole of it: an `exit` of `effect(1.0)` takes the element away with its shader.
    /// Under reduced motion the element fades instead.
    pub fn effect(mut self, progress: f32) -> Transition {
        self.effect = progress;
        self
    }
}

#[derive(Clone, Copy, Debug)]
enum Run {
    Ease {
        from: f32,
        t: f32,
        dur: f32,
        easing: Easing,
    },
    Spring {
        from: f32,
        response: f32,
        damping: f32,
        age: f32,
    },
}

/// Whether a value is movement (snaps under reduced motion) or a fade (shortens).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Move,
    Fade,
}

/// One number on its way to a target.
#[derive(Clone, Debug)]
pub(crate) struct Chan {
    pub value: f32,
    vel: f32,
    target: f32,
    run: Option<Run>,
    eps: f32,
    /// A repeating motion moves it: it stays while the motion is held at the middle.
    /// Boxed: few chans repeat, and every kept node has a score of them.
    lp: Option<Box<Loop>>,
}

/// A repeating motion on its way. The chan's `target` is where the view put the value; the
/// plays go between it and `home`.
#[derive(Clone, Copy, Debug)]
struct Loop {
    motion: Motion,
    /// Where the value was when the first play began.
    home: f32,
    /// The plays toward the target not yet over, counting the one under way; `None` for ever.
    plays: Option<u32>,
    alternate: bool,
    /// The play under way goes back to `home`.
    back: bool,
}

impl Loop {
    fn new(motion: Motion, home: f32) -> Option<Box<Loop>> {
        let (times, alternate) = motion.repeat?;
        Some(Box::new(Loop {
            motion,
            home,
            plays: match times {
                Repeat::Forever => None,
                Repeat::Times(n) => Some(n),
            },
            alternate,
            back: false,
        }))
    }
}

impl Chan {
    fn new(value: f32, eps: f32) -> Chan {
        let value = finite_or(value, 0.0);
        Chan {
            value,
            vel: 0.0,
            target: value,
            run: None,
            eps,
            lp: None,
        }
    }

    /// Where the play under way ends.
    fn dest(&self) -> f32 {
        match self.lp.as_deref() {
            Some(l) if l.back => l.home,
            _ => self.target,
        }
    }

    /// It is on its way to or from a value below zero, or rests at one.
    fn below_zero(&self) -> bool {
        self.target < 0.0
            || matches!(self.run, Some(Run::Ease { from, .. } | Run::Spring { from, .. }) if from < 0.0)
    }

    /// A repeating motion moves it.
    fn looping(&self) -> bool {
        self.lp.is_some() && self.run.is_some()
    }

    /// A repeating motion that plays until the target changes.
    fn forever(&self) -> bool {
        self.lp.as_deref().is_some_and(|l| l.plays.is_none())
    }

    /// Reduced motion: no play; the value holds the middle of the way.
    fn hold(&mut self) {
        if let Some(l) = self.lp.as_deref() {
            self.value = l.home * 0.5 + self.target * 0.5;
        }
        self.vel = 0.0;
        self.run = None;
    }

    /// Reduced motion, for the movement of an element that comes or goes: no play; the value is
    /// at its target, and the loop is kept to play again.
    fn rest(&mut self) {
        if self.looping() {
            self.value = self.target;
            self.vel = 0.0;
            self.run = None;
        }
    }

    /// The play under way ended: the next one begins, or the value is at its target. True
    /// while it moves.
    fn play_over(&mut self) -> bool {
        let Some(mut l) = self.lp.as_deref().copied() else {
            self.snap(self.target);
            return false;
        };
        self.value = self.dest();
        if l.back {
            l.back = false;
        } else {
            if let Some(n) = l.plays {
                if n <= 1 {
                    self.snap(self.target);
                    return false;
                }
                l.plays = Some(n - 1);
            }
            if l.alternate {
                l.back = true;
            } else {
                self.value = l.home;
            }
        }
        self.vel = 0.0;
        match l.motion.start(self.value, false, 0.0) {
            Some(run) => {
                self.run = Some(run);
                self.lp = Some(Box::new(l));
                true
            }
            None => {
                self.snap(self.target);
                false
            }
        }
    }

    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    fn snap(&mut self, to: f32) {
        self.value = to;
        self.target = to;
        self.vel = 0.0;
        self.run = None;
        self.lp = None;
    }

    /// Moves the value, and the way it is going, by as much as its target moved to `to`: what
    /// it was doing it goes on doing from there. A repeating motion is left to `go`.
    fn carry(&mut self, to: f32) {
        let by = to - self.target;
        if by == 0.0 || !by.is_finite() || self.lp.is_some() {
            return;
        }
        self.value += by;
        self.target = to;
        if let Some(Run::Ease { from, .. } | Run::Spring { from, .. }) = &mut self.run {
            *from += by;
        }
    }

    /// What is measured in it is `by` times as large: it goes on from the same place of it.
    fn rescale(&mut self, by: f32) {
        if !by.is_finite() || self.lp.is_some() {
            return;
        }
        self.value *= by;
        self.target *= by;
        self.vel *= by;
        if let Some(Run::Ease { from, .. } | Run::Spring { from, .. }) = &mut self.run {
            *from *= by;
        }
    }

    /// Before it goes to `to`: puts the value as many turns of `period` on or back as leave it less
    /// than one turn to go, the way round that is asked for.
    fn turn(&mut self, to: f32, period: f32, way: RoundWay) {
        /// The share of a turn that is taken for no distance.
        const SAME: f32 = 1e-3;
        let turns = (to - self.value) / period;
        if (to - self.target).abs() < SAME * period || !turns.is_finite() {
            return;
        }
        self.value += period
            * match way {
                RoundWay::Nearest => (turns + 0.5).floor(),
                RoundWay::Up => (turns - SAME).ceil(),
                RoundWay::Down => (turns + SAME).floor(),
            };
    }

    /// Aims at `to`, from the value and speed it has now. `motion` `None` jumps.
    fn go(&mut self, to: f32, motion: Option<Motion>, class: Class, reduced: bool) {
        if !to.is_finite() {
            return;
        }
        let repeating = motion.filter(|m| m.loops());
        if to == self.target {
            // Held while motion was reduced, and it no longer is: it plays again, or, with no
            // repeating motion any more, goes to its target.
            if let (Some(mut l), None, false) = (self.lp.as_deref().copied(), self.run, reduced) {
                if repeating.is_none() {
                    self.snap(to);
                    return;
                }
                // From the target there is no way to play toward it: it plays back from there, or
                // starts where the first play did.
                l.back = self.value == to && l.alternate;
                if self.value == to && !l.alternate {
                    self.value = l.home;
                }
                match l.motion.start(self.value, false, 0.0) {
                    Some(run) => {
                        self.run = Some(run);
                        self.lp = Some(Box::new(l));
                    }
                    None => self.snap(to),
                }
            }
            return;
        }
        if let (Some(m), true) = (repeating, reduced) {
            // Not played: the value goes to the middle of the way and stays.
            let home = self.value;
            let value = home * 0.5 + to * 0.5;
            self.target = to;
            self.lp = Loop::new(m, home);
            self.value = finite_or(value, to);
            self.vel = 0.0;
            self.run = None;
            return;
        }
        let run = match (motion, class, reduced) {
            (None, ..) | (_, Class::Move, true) => None,
            (Some(m), class, reduced) => {
                let wait = if reduced { 0.0 } else { m.delay };
                m.start(self.value, reduced && class == Class::Fade, wait)
            }
        };
        match run {
            None => self.snap(to),
            Some(run) => {
                let home = self.value;
                self.target = to;
                self.run = Some(run);
                self.lp = repeating.and_then(|m| Loop::new(m, home));
            }
        }
    }

    /// Takes the movement of a running chan to its end, as reduced motion asks.
    fn finish(&mut self) {
        if self.run.is_some() {
            if self.lp.is_some() {
                self.hold();
            } else {
                self.snap(self.target);
            }
        }
    }

    /// Makes a running move end within the reduced-motion fade time.
    fn shorten(&mut self) {
        let Some(run) = self.run else { return };
        if self.lp.is_some() {
            self.hold();
            return;
        }
        if let Run::Ease { t, dur, .. } = run {
            let remaining = dur - t;
            if remaining.is_finite() && remaining <= REDUCED_FADE {
                if remaining <= 0.0 {
                    self.snap(self.target);
                }
                return;
            }
        }
        self.run = Some(Run::Ease {
            from: self.value,
            t: 0.0,
            dur: REDUCED_FADE,
            easing: Easing::CubicBezier(0.2, 0.0, 0.0, 1.0),
        });
    }

    /// Moves `dt` seconds on; true while it is still moving.
    fn step(&mut self, dt: f32) -> bool {
        if !dt.is_finite() || dt <= 0.0 {
            return self.run.is_some();
        }
        match self.run {
            None => false,
            Some(Run::Ease {
                from,
                mut t,
                dur,
                easing,
            }) => {
                t += dt;
                if !t.is_finite() || t >= dur {
                    return self.play_over();
                }
                if t < 0.0 {
                    // Still waiting out its delay.
                    self.vel = 0.0;
                    self.run = Some(Run::Ease {
                        from,
                        t,
                        dur,
                        easing,
                    });
                    return true;
                }
                let before = self.value;
                let next = from + (self.dest() - from) * ease(&easing, t / dur);
                if !next.is_finite() {
                    return self.play_over();
                }
                self.value = next;
                let vel = (self.value - before) / dt;
                self.vel = if vel.is_finite() { vel } else { 0.0 };
                self.run = Some(Run::Ease {
                    from,
                    t,
                    dur,
                    easing,
                });
                true
            }
            Some(Run::Spring {
                from,
                response,
                damping,
                age,
            }) => {
                if age < 0.0 {
                    // Still waiting out its delay.
                    self.vel = 0.0;
                    self.run = Some(Run::Spring {
                        from,
                        response,
                        damping,
                        age: age + dt,
                    });
                    return true;
                }
                let mut s = Spring {
                    value: self.value,
                    velocity: self.vel,
                    target: self.dest(),
                    response,
                    damping,
                };
                s.step(dt);
                let age = age + dt;
                if !s.value.is_finite()
                    || !s.velocity.is_finite()
                    || !age.is_finite()
                    || s.is_settled(self.eps)
                    || age >= SPRING_LIMIT
                {
                    return self.play_over();
                }
                self.value = s.value;
                self.vel = s.velocity;
                self.run = Some(Run::Spring {
                    from,
                    response,
                    damping,
                    age,
                });
                true
            }
        }
    }
}

/// The height an element with `ease_height` has in the layout, on its way to the height its
/// content asks for.
#[derive(Clone, Debug)]
pub(crate) struct Grow {
    chan: Chan,
    /// The layout is given `value` as the height (set while it moves, and for the layout that
    /// follows its end), and what the content asks for is read from what is in the element.
    pub forced: bool,
    /// The width the height was last known for: another width is another wrap of the text, and
    /// the height that follows from it is taken at once, unless the width eases too.
    pub width: f32,
}

impl Grow {
    pub fn at(height: f32, width: f32) -> Grow {
        Grow {
            chan: Chan::new(height, EPS_PX),
            forced: false,
            width,
        }
    }

    pub fn value(&self) -> f32 {
        self.chan.value
    }

    pub fn target(&self) -> f32 {
        self.chan.target
    }

    pub fn running(&self) -> bool {
        self.chan.running()
    }

    /// Aims at `to` from the height and the speed it has now. With reduced motion it is there at
    /// once.
    pub fn go(&mut self, to: f32, motion: Motion, reduced: bool) {
        self.chan.go(to, Some(motion), Class::Move, reduced);
    }

    pub fn snap(&mut self, to: f32) {
        self.chan.snap(to);
    }

    /// Moves `dt` seconds on; true while it moves.
    pub fn step(&mut self, dt: f32) -> bool {
        self.chan.step(dt)
    }
}

/// A colour that may be absent. It is moved with its red, green and blue as strong as it covers
/// (premultiplied), so that on the way from a faint black to a full grey no darker one shows
/// than either. A colour that goes fades out, and one that comes fades in, in its own hue.
#[derive(Clone, Debug)]
struct ColorChan {
    c: [Chan; 4],
    to: Option<Color>,
}

impl ColorChan {
    fn new(to: Option<Color>) -> ColorChan {
        ColorChan {
            c: Self::parts(to).map(|v| Chan::new(v, EPS_UNIT)),
            to,
        }
    }

    fn parts(c: Option<Color>) -> [f32; 4] {
        let c = c.unwrap_or(Color::TRANSPARENT);
        [c.r * c.a, c.g * c.a, c.b * c.a, c.a]
    }

    fn go(&mut self, to: Option<Color>, motion: Option<Motion>, reduced: bool) {
        self.to = to;
        for (ch, v) in self.c.iter_mut().zip(Self::parts(to)) {
            ch.go(v, motion, Class::Fade, reduced);
        }
    }

    fn get(&self) -> Option<Color> {
        // There, it is the very colour asked for.
        if self.c.iter().all(|c| !c.running() && c.value == c.target) {
            return self.to;
        }
        let [r, g, b, a] = self.c.each_ref().map(|c| finite_or(c.value, 0.0));
        let a = a.clamp(0.0, 1.0);
        let full = |v: f32| {
            if a > 0.0 {
                (v / a).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        (self.to.is_some() || a > 0.0).then_some(Color::new(full(r), full(g), full(b), a))
    }
}

/// The light of a hover group (`El::hover_group`) on its way from one item to the next: one box
/// that slides and stretches between them, drawn under the items in place of their own fills.
/// It is there only while it moves; where it comes to rest the item draws its fill itself.
pub(crate) struct Glow {
    /// Left, top, width and height, where the layout has the items.
    rect: [Chan; 4],
    radius: [Chan; 4],
    fill: ColorChan,
    /// The hover group it is the light of; `None` for items that are in no group.
    pub group: Option<u64>,
    /// The item it goes to; `None` while it fades out, as the pointer left the group.
    pub item: Option<u64>,
    /// The item it just set out from, until it is aimed again.
    pub from: Option<u64>,
    /// The last item it went to, also while it fades out.
    pub last: Option<u64>,
}

/// How a [`Glow`] slides: it follows the hand and does not swing past the item.
const GLOW_SLIDE: (f32, f32) = (0.19, 0.0);
/// How it goes out.
const GLOW_FADE: Motion = Motion {
    kind: Kind::Ease {
        seconds: 0.12,
        easing: Easing::CubicBezier(0.2, 0.0, 0.0, 1.0),
    },
    repeat: None,
    delay: 0.0,
};

fn edges(r: weft_base::Rect) -> [f32; 4] {
    [r.x, r.y, r.w, r.h]
}

impl Glow {
    /// At rest over an item of `group`.
    pub fn at(group: Option<u64>, rect: weft_base::Rect, radius: [f32; 4], fill: Color) -> Glow {
        Glow {
            rect: edges(rect).map(|v| Chan::new(v, EPS_PX)),
            radius: radius.map(|v| Chan::new(v, EPS_PX)),
            fill: ColorChan::new(Some(fill)),
            group,
            item: None,
            from: None,
            last: None,
        }
    }

    /// The item it goes to was placed elsewhere: it goes along.
    pub fn carry(&mut self, rect: weft_base::Rect) {
        for (c, v) in self.rect.iter_mut().zip(edges(rect)) {
            c.carry(v);
        }
    }

    /// Slides to an item, from where it is and as fast as it goes. It takes the item's colour by
    /// as much of the way as it has gone: sooner, and the item it leaves would show that colour.
    pub fn go(&mut self, rect: weft_base::Rect, radius: [f32; 4], fill: Option<Color>) {
        let slide = Some(Motion::spring_bouncy(GLOW_SLIDE.0, GLOW_SLIDE.1));
        for (c, v) in self.rect.iter_mut().zip(edges(rect)) {
            c.go(v, slide, Class::Move, false);
        }
        for (c, v) in self.radius.iter_mut().zip(radius) {
            c.go(v, slide, Class::Move, false);
        }
        self.fill.go(fill, slide, false);
    }

    /// Goes out where it is.
    pub fn fade(&mut self) {
        self.item = None;
        self.fill.go(None, Some(GLOW_FADE), false);
    }

    /// Moves `dt` seconds on; true while it moves.
    pub fn step(&mut self, dt: f32) -> bool {
        let mut any = false;
        for c in self
            .rect
            .iter_mut()
            .chain(&mut self.radius)
            .chain(&mut self.fill.c)
        {
            any |= c.step(dt);
        }
        any && (self.item.is_some() || self.fill.c[3].running())
    }

    /// The box as it is drawn now, its corners and its colour.
    pub fn look(&self) -> (weft_base::Rect, [f32; 4], Option<Color>) {
        let [x, y, w, h] = self.rect.each_ref().map(|c| c.value);
        (
            weft_base::Rect::new(x, y, w.max(0.0), h.max(0.0)),
            self.radius.each_ref().map(|c| c.value.max(0.0)),
            self.fill.get(),
        )
    }
}

/// What the view and the layout say a node should look like now.
pub(crate) struct Targets {
    /// Where the node is, from its parent's top left.
    pub pos: Point,
    pub size: Size,
    pub translate: Point,
    /// `translate` downwards goes round in this many px (`El::translate_round`).
    pub round: Option<(f32, RoundWay)>,
    pub scale: Point,
    /// Radians, clockwise.
    pub rotate: f32,
    /// Radians about horizontal X axis (CSS `rotateX`).
    pub rotate_x: f32,
    /// Radians about vertical Y axis (CSS `rotateY`).
    pub rotate_y: f32,
    /// Perspective distance in logical px (`<= 0.0` = orthographic).
    pub perspective: f32,
    /// Normalized transform pivot in element box coordinates (default `(0.5, 0.5)`).
    pub transform_origin: Point,
    pub opacity: f32,
    /// Standard deviation, in px.
    pub blur: f32,
    /// How far its shader has taken it, 0 to 1.
    pub effect: f32,
    /// Top left, top right, bottom right, bottom left.
    pub radius: [f32; 4],
    pub fill: Option<Color>,
    pub border: Option<Color>,
    pub text: Option<Color>,
    /// The part of the length of a path's line that is drawn: start and end, 0 to 1.
    pub trim: (f32, f32),
    /// The path a vector node draws, and the token it morphs under (`path_morph`).
    pub path: Option<(Arc<Path>, Option<u64>)>,
}

/// What a node looks like away from the screen, as numbers.
#[derive(Clone, Copy)]
pub(crate) struct Away {
    pub opacity: f32,
    pub offset: Point,
    pub scale: f32,
    /// The share of a path's line that is drawn.
    pub draw: f32,
    /// Radians, clockwise.
    pub turn: f32,
    /// Where a text's sheen band is.
    pub sweep: f32,
    /// Standard deviation, in px.
    pub blur: f32,
    /// How far its shader has taken it, 0 to 1.
    pub effect: f32,
}

impl Away {
    pub const PRESENT: Away = Away {
        opacity: 1.0,
        offset: Point::ZERO,
        scale: 1.0,
        draw: 1.0,
        turn: 0.0,
        sweep: 1.0,
        blur: 0.0,
        effect: 0.0,
    };

    /// The look `t` names, for an element laid out right to left when `rtl`. Under reduced
    /// motion only the fade is kept: an element that comes or goes stays where it is, at its
    /// size, with its line drawn whole.
    pub fn of(t: &Transition, reduced: bool, rtl: bool) -> Away {
        let flip = if t.along_line && rtl { -1.0 } else { 1.0 };
        Away {
            opacity: if reduced && t.effect > 0.0 {
                0.0
            } else {
                finite_or(t.opacity, 1.0).clamp(0.0, 1.0)
            },
            offset: if reduced {
                Point::ZERO
            } else {
                Point::new(
                    finite_or(t.offset.x, 0.0) * flip,
                    finite_or(t.offset.y, 0.0),
                )
            },
            scale: if reduced {
                1.0
            } else {
                finite_or(t.scale, 1.0).max(0.0)
            },
            draw: if reduced { 1.0 } else { t.draw.clamp(0.0, 1.0) },
            turn: if reduced { 0.0 } else { t.turn },
            sweep: if reduced { 1.0 } else { t.sweep },
            blur: if reduced {
                0.0
            } else {
                finite_or(t.blur, 0.0).max(0.0)
            },
            effect: if reduced {
                0.0
            } else {
                finite_or(t.effect, 0.0).clamp(0.0, 1.0)
            },
        }
    }
}

/// How an element looks until the element around it is reached, and while a press on that
/// element is held (`El::show_on_hover`, `El::until_reached`, `El::while_held`). The looks are
/// those a [`Transition`] names away from the screen, put on the element's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reveal {
    /// The look until it is reached.
    pub rest: Transition,
    /// The look while the press around it is held, if it has one.
    pub held: Option<Transition>,
    /// The motion between the looks: the element's own `animate` when `None`.
    pub motion: Option<Motion>,
}

/// The repeating motions of a node that are held where they are instead of played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// Every motion plays.
    None,
    /// The motions that repeat for ever, which never end: the node cannot be seen.
    Forever,
    /// Every repeating motion: the window is hidden.
    Loops,
}

impl Held {
    fn holds(self, c: &Chan) -> bool {
        match self {
            Held::None => false,
            Held::Forever => c.looping() && c.forever(),
            Held::Loops => c.looping(),
        }
    }
}

/// The values of one node that move: where the view put them is the target, what is drawn is
/// the value.
#[derive(Clone, Debug)]
pub(crate) struct Anim {
    x: Chan,
    y: Chan,
    w: Chan,
    h: Chan,
    tx: Chan,
    ty: Chan,
    /// How long a turn of `ty` is, for one that goes round; 0 for another.
    round: f32,
    sx: Chan,
    sy: Chan,
    rot: Chan,
    rot_x: Chan,
    rot_y: Chan,
    perspective: f32,
    origin: Point,
    opacity: Chan,
    blur: Chan,
    effect: Chan,
    /// How far aside a shake has it.
    shake: Chan,
    radius: [Chan; 4],
    fill: ColorChan,
    border: ColorChan,
    text: ColorChan,
    trim_start: Chan,
    trim_end: Chan,
    /// How far a path has morphed from `path_from` to `path_to`, 0 to 1.
    morph: Chan,
    path_from: Option<Arc<Path>>,
    path_to: Option<Arc<Path>>,
    path_token: Option<u64>,
    /// The look of being away from the screen, which a node entering or leaving moves between.
    away_opacity: Chan,
    away_dx: Chan,
    away_dy: Chan,
    away_scale: Chan,
    away_draw: Chan,
    away_turn: Chan,
    away_sweep: Chan,
    away_blur: Chan,
    away_effect: Chan,
}

impl Anim {
    /// A node as it is now, with nothing moving; `away` is where it starts from when it enters.
    pub fn at(t: &Targets, away: &Away) -> Anim {
        Anim {
            x: Chan::new(t.pos.x, EPS_PX),
            y: Chan::new(t.pos.y, EPS_PX),
            w: Chan::new(t.size.w, EPS_PX),
            h: Chan::new(t.size.h, EPS_PX),
            tx: Chan::new(t.translate.x, EPS_PX),
            ty: Chan::new(t.translate.y, EPS_PX),
            round: t.round.map_or(0.0, |(period, _)| period),
            sx: Chan::new(finite_or(t.scale.x, 1.0), EPS_UNIT),
            sy: Chan::new(finite_or(t.scale.y, 1.0), EPS_UNIT),
            rot: Chan::new(t.rotate, EPS_UNIT),
            rot_x: Chan::new(t.rotate_x, EPS_UNIT),
            rot_y: Chan::new(t.rotate_y, EPS_UNIT),
            perspective: finite_or(t.perspective, 0.0).max(0.0),
            origin: Point::new(
                finite_or(t.transform_origin.x, 0.5),
                finite_or(t.transform_origin.y, 0.5),
            ),
            opacity: Chan::new(finite_or(t.opacity, 1.0), EPS_UNIT),
            blur: Chan::new(t.blur, EPS_UNIT),
            effect: Chan::new(t.effect, EPS_UNIT),
            shake: Chan::new(0.0, EPS_PX),
            radius: t.radius.map(|r| Chan::new(r, EPS_PX)),
            fill: ColorChan::new(t.fill),
            border: ColorChan::new(t.border),
            text: ColorChan::new(t.text),
            trim_start: Chan::new(t.trim.0, EPS_UNIT),
            trim_end: Chan::new(finite_or(t.trim.1, 1.0), EPS_UNIT),
            morph: Chan::new(1.0, EPS_UNIT),
            path_from: None,
            path_to: t.path.as_ref().map(|(p, _)| Arc::clone(p)),
            path_token: t.path.as_ref().and_then(|(_, k)| *k),
            away_opacity: Chan::new(finite_or(away.opacity, 1.0), EPS_UNIT),
            away_dx: Chan::new(away.offset.x, EPS_PX),
            away_dy: Chan::new(away.offset.y, EPS_PX),
            away_scale: Chan::new(finite_or(away.scale, 1.0), EPS_UNIT),
            away_draw: Chan::new(away.draw, EPS_UNIT),
            away_turn: Chan::new(away.turn, EPS_UNIT),
            away_sweep: Chan::new(away.sweep, EPS_UNIT),
            away_blur: Chan::new(away.blur, EPS_UNIT),
            away_effect: Chan::new(away.effect, EPS_UNIT),
        }
    }

    /// The place and size the layout gives moved because sizes that ease moved on: they are
    /// taken as they are, and what was moving goes on from there, instead of chasing them.
    pub fn carry(&mut self, t: &Targets) {
        self.x.carry(t.pos.x);
        self.y.carry(t.pos.y);
        self.w.carry(t.size.w);
        self.h.carry(t.size.h);
    }

    /// Moves every value toward its target; `None` jumps to it.
    pub fn go(&mut self, t: &Targets, motion: Option<Motion>, reduced: bool) {
        use Class::{Fade, Move};
        self.x.go(t.pos.x, motion, Move, reduced);
        self.y.go(t.pos.y, motion, Move, reduced);
        self.w.go(t.size.w, motion, Move, reduced);
        self.h.go(t.size.h, motion, Move, reduced);
        self.tx.go(t.translate.x, motion, Move, reduced);
        let was = std::mem::replace(&mut self.round, t.round.map_or(0.0, |(period, _)| period));
        if let Some((period, way)) = t.round {
            // The figures of a wheel are another size when its text is.
            if was > 0.0 && was != period {
                self.ty.rescale(period / was);
            }
            self.ty.turn(t.translate.y, period, way);
        }
        self.ty.go(t.translate.y, motion, Move, reduced);
        self.sx.go(t.scale.x, motion, Move, reduced);
        self.sy.go(t.scale.y, motion, Move, reduced);
        self.rot.go(t.rotate, motion, Move, reduced);
        self.rot_x.go(t.rotate_x, motion, Move, reduced);
        self.rot_y.go(t.rotate_y, motion, Move, reduced);
        self.perspective = finite_or(t.perspective, 0.0).max(0.0);
        self.origin = Point::new(
            finite_or(t.transform_origin.x, 0.5),
            finite_or(t.transform_origin.y, 0.5),
        );
        for (c, r) in self.radius.iter_mut().zip(t.radius) {
            c.go(r, motion, Move, reduced);
        }
        self.opacity.go(t.opacity, motion, Fade, reduced);
        self.blur.go(t.blur, motion, Move, reduced);
        self.effect.go(t.effect, motion, Move, reduced);
        self.fill.go(t.fill, motion, reduced);
        self.border.go(t.border, motion, reduced);
        self.text.go(t.text, motion, reduced);
        self.trim_start.go(t.trim.0, motion, Fade, reduced);
        self.trim_end.go(t.trim.1, motion, Fade, reduced);
        self.go_path(t.path.as_ref(), motion, reduced);
    }

    /// A path whose points moved morphs to them from where it is drawn now, when it asks to
    /// (`path_morph`) with the token it had and is made of the same pieces (a line whose values
    /// changed); any other new path is drawn at once.
    fn go_path(
        &mut self,
        to: Option<&(Arc<Path>, Option<u64>)>,
        motion: Option<Motion>,
        reduced: bool,
    ) {
        let Some((to, token)) = to else {
            self.path_to = None;
            self.path_from = None;
            self.path_token = None;
            self.morph.snap(1.0);
            return;
        };
        let changed = self
            .path_to
            .as_ref()
            .is_some_and(|old| !Arc::ptr_eq(old, to) && old.segments() != to.segments());
        let same_token = token.is_some() && *token == self.path_token;
        self.path_token = *token;
        if changed {
            let drawn = self
                .morph_path()
                .map(Arc::new)
                .or_else(|| self.path_to.clone());
            match drawn.filter(|d| same_token && motion.is_some() && d.same_shape(to)) {
                Some(from) => {
                    self.path_from = Some(from);
                    self.morph.snap(0.0);
                    self.morph.go(1.0, motion, Class::Move, reduced);
                }
                None => {
                    self.path_from = None;
                    self.morph.snap(1.0);
                }
            }
        }
        self.path_to = Some(Arc::clone(to));
    }

    /// The path as drawn while it morphs; `None` when it is drawn as the view gave it.
    pub fn morph_path(&self) -> Option<Path> {
        let from = self.path_from.as_ref()?;
        if !self.morph.running() {
            return None;
        }
        from.lerp(self.path_to.as_ref()?, self.morph.value)
    }

    /// Swings the node aside and lets it settle.
    pub fn shake(&mut self) {
        self.shake.vel = SHAKE_VELOCITY;
        self.shake.run = Some(Run::Spring {
            from: 0.0,
            response: SHAKE_RESPONSE,
            damping: SHAKE_DAMPING,
            age: 0.0,
        });
    }

    /// Moves the look of being away from the screen toward `away`.
    pub fn go_away(&mut self, away: &Away, motion: Option<Motion>, reduced: bool) {
        use Class::{Fade, Move};
        self.away_opacity.go(away.opacity, motion, Fade, reduced);
        // Only the fade of a loop holds the middle; movement is at its target.
        let motion = motion.filter(|m| !(reduced && m.loops()));
        self.away_dx.go(away.offset.x, motion, Move, reduced);
        self.away_dy.go(away.offset.y, motion, Move, reduced);
        self.away_scale.go(away.scale, motion, Move, reduced);
        self.away_draw.go(away.draw, motion, Fade, reduced);
        self.away_turn.go(away.turn, motion, Move, reduced);
        self.away_sweep.go(away.sweep, motion, Move, reduced);
        self.away_blur.go(away.blur, motion, Move, reduced);
        self.away_effect.go(away.effect, motion, Move, reduced);
    }

    /// Reduced motion was switched on: what moves jumps, what fades is shortened.
    pub fn reduce(&mut self) {
        for c in [
            &mut self.away_dx,
            &mut self.away_dy,
            &mut self.away_scale,
            &mut self.away_draw,
            &mut self.away_turn,
            &mut self.away_sweep,
            &mut self.away_blur,
            &mut self.away_effect,
        ] {
            c.rest();
        }
        self.each_mut(|c, class| match class {
            Class::Move => c.finish(),
            Class::Fade => c.shorten(),
        });
    }

    fn each_mut(&mut self, mut f: impl FnMut(&mut Chan, Class)) {
        for c in [
            &mut self.x,
            &mut self.y,
            &mut self.w,
            &mut self.h,
            &mut self.tx,
            &mut self.ty,
            &mut self.sx,
            &mut self.sy,
            &mut self.rot,
            &mut self.rot_x,
            &mut self.rot_y,
            &mut self.away_dx,
            &mut self.away_dy,
            &mut self.away_scale,
            &mut self.away_turn,
            &mut self.away_sweep,
            &mut self.away_blur,
            &mut self.away_effect,
            &mut self.blur,
            &mut self.shake,
            &mut self.effect,
            &mut self.morph,
        ]
        .into_iter()
        .chain(&mut self.radius)
        {
            f(c, Class::Move);
        }
        for c in [
            &mut self.opacity,
            &mut self.away_opacity,
            &mut self.trim_start,
            &mut self.trim_end,
            &mut self.away_draw,
        ] {
            f(c, Class::Fade);
        }
        for c in [&mut self.fill, &mut self.border, &mut self.text] {
            for c in &mut c.c {
                f(c, Class::Fade);
            }
        }
    }

    /// Moves every value `dt` seconds on; true while any is still moving. A repeating motion
    /// that `held` holds does not move, and does not count.
    pub fn step(&mut self, dt: f32, held: Held) -> bool {
        let mut any = false;
        self.each_mut(|c, _| {
            if held.holds(c) {
                return;
            }
            any |= c.step(dt);
        });
        any
    }

    /// Whether anything moves that is not a repeating motion `held` holds.
    pub fn moving(&self, held: Held) -> bool {
        self.running_where(|c| !held.holds(c))
    }

    /// Whether anything moves that comes to an end: `moving` without the motions that repeat
    /// for ever, which never do.
    pub fn settling(&self) -> bool {
        self.running_where(|c| !c.forever())
    }

    /// Whether a motion that repeats for ever is playing: what is held while the node cannot
    /// be seen.
    pub fn plays_forever(&self) -> bool {
        self.running_where(|c| c.looping() && c.forever())
    }

    /// Whether any value that is moving is one `f` says yes to.
    fn running_where(&self, f: impl Fn(&Chan) -> bool) -> bool {
        let colours = [&self.fill, &self.border, &self.text]
            .into_iter()
            .flat_map(|c| c.c.iter());
        [
            &self.x,
            &self.y,
            &self.w,
            &self.h,
            &self.tx,
            &self.ty,
            &self.sx,
            &self.sy,
            &self.rot,
            &self.rot_x,
            &self.rot_y,
            &self.opacity,
            &self.blur,
            &self.shake,
            &self.effect,
            &self.trim_start,
            &self.trim_end,
            &self.morph,
            &self.away_opacity,
            &self.away_dx,
            &self.away_dy,
            &self.away_scale,
            &self.away_draw,
            &self.away_turn,
            &self.away_sweep,
            &self.away_blur,
            &self.away_effect,
        ]
        .into_iter()
        .chain(&self.radius)
        .chain(colours)
        .any(|c| c.running() && f(c))
    }

    /// The look of being away from the screen is still on its way.
    pub fn away_running(&self) -> bool {
        [
            &self.away_opacity,
            &self.away_dx,
            &self.away_dy,
            &self.away_scale,
            &self.away_draw,
            &self.away_turn,
            &self.away_sweep,
            &self.away_blur,
            &self.away_effect,
        ]
        .iter()
        .any(|c| c.running())
    }

    /// How far down it is drawn. One that goes round is on its strip, which is a turn long.
    fn ty_drawn(&self) -> f32 {
        let y = self.ty.value;
        if self.round > 0.0 && !(-self.round..=0.0).contains(&y) {
            y.rem_euclid(self.round) - self.round
        } else {
            y
        }
    }

    /// The box as drawn, at `at` (its top left from the layout), and the transform that
    /// carries it, and what is in it, to where it shows.
    pub fn shape(&self, at: Point) -> (weft_base::Rect, Projective) {
        let r = weft_base::Rect::new(
            finite_or(at.x, 0.0),
            finite_or(at.y, 0.0),
            finite_or(self.w.value, 0.0).max(0.0),
            finite_or(self.h.value, 0.0).max(0.0),
        );
        let dx = self.x.value - self.x.target;
        let dy = self.y.value - self.y.target;
        let t = Point::new(
            finite_or(
                self.tx.value + dx + self.away_dx.value + self.shake.value,
                0.0,
            ),
            finite_or(self.ty_drawn() + dy + self.away_dy.value, 0.0),
        );
        let s = finite_or(self.away_scale.value, 1.0).max(0.0);
        // A spring that overshoots zero does not turn the element over; one that is meant to be
        // mirrored (`El::scale_xy` with a negative side) is, and on its way there and back.
        let side = |c: &Chan| {
            let v = finite_or(c.value * s, 1.0);
            if c.below_zero() { v } else { v.max(0.0) }
        };
        let scale = Point::new(side(&self.sx), side(&self.sy));
        let rot = finite_or(self.rot.value + self.away_turn.value, 0.0);
        let rot_x = finite_or(self.rot_x.value, 0.0);
        let rot_y = finite_or(self.rot_y.value, 0.0);
        (
            r,
            transform(
                r,
                t,
                scale,
                rot,
                rot_x,
                rot_y,
                self.perspective,
                self.origin,
            ),
        )
    }

    /// `drawn`, the box as it is drawn now, grown to every place a motion that repeats for ever
    /// moves it to: a loop that takes it out of where it can be seen brings it back.
    pub fn roamed(&self, drawn: weft_base::Rect) -> weft_base::Rect {
        let span = |chans: [&Chan; 3]| {
            chans
                .iter()
                .fold((0.0f32, 0.0f32), |(lo, hi), c| match c.lp.as_deref() {
                    Some(l) if l.plays.is_none() => (
                        lo + (l.home.min(c.target) - c.value).min(0.0),
                        hi + (l.home.max(c.target) - c.value).max(0.0),
                    ),
                    _ => (lo, hi),
                })
        };
        let (left, right) = span([&self.x, &self.tx, &self.away_dx]);
        let (up, down) = span([&self.y, &self.ty, &self.away_dy]);
        weft_base::Rect::new(
            drawn.x + left,
            drawn.y + up,
            drawn.w + right - left,
            drawn.h + down - up,
        )
    }

    /// The box as it is drawn now, for a node laid out at `rect`, in the same space as `rect`.
    pub fn drawn(&self, rect: weft_base::Rect) -> weft_base::Rect {
        weft_base::Rect::new(
            rect.x + self.x.value - self.x.target,
            rect.y + self.y.value - self.y.target,
            self.w.value.max(0.0),
            self.h.value.max(0.0),
        )
    }

    pub fn opacity(&self) -> f32 {
        finite_or(self.opacity.value * self.away_opacity.value, 1.0).clamp(0.0, 1.0)
    }

    /// How much the element is blurred, a standard deviation in px.
    pub fn blur(&self) -> f32 {
        finite_or(self.blur.value + self.away_blur.value, 0.0).max(0.0)
    }

    /// How far its shader has taken the element, 0 to 1.
    pub fn effect(&self) -> f32 {
        finite_or(self.effect.value + self.away_effect.value, 0.0).clamp(0.0, 1.0)
    }

    /// The corner radii as drawn: top left, top right, bottom right, bottom left.
    pub fn radius(&self) -> [f32; 4] {
        self.radius
            .each_ref()
            .map(|c| finite_or(c.value, 0.0).max(0.0))
    }

    pub fn fill(&self) -> Option<Color> {
        self.fill.get()
    }

    /// Takes the fill `to` at once: a light that slides took it over, or gave it back.
    pub fn snap_fill(&mut self, to: Option<Color>) {
        self.fill = ColorChan::new(to);
    }

    pub fn border(&self) -> Option<Color> {
        self.border.get()
    }

    pub fn text(&self) -> Option<Color> {
        self.text.get()
    }

    /// The part of the length of a path's line that is drawn, as it is moving: the share an
    /// entering or leaving node has drawn is taken from its start.
    pub fn trim(&self) -> (f32, f32) {
        let (start, end) = (self.trim_start.value, self.trim_end.value);
        (start, start + (end - start) * self.away_draw.value)
    }

    /// Where a text's sheen band is, as it is moving (see `Transition::sweep`).
    pub fn sweep(&self) -> f32 {
        self.away_sweep.value
    }
}

/// Scales and turns about `origin` of `r` (normalized fractions of `r`, `(0.5, 0.5)` = centre;
/// `rotate`, `rotate_x`, `rotate_y` in radians, with optional `perspective` distance in logical
/// px), then moves by `t`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn transform(
    r: weft_base::Rect,
    t: Point,
    scale: Point,
    rotate: f32,
    rotate_x: f32,
    rotate_y: f32,
    perspective: f32,
    origin: Point,
) -> Projective {
    let flat =
        scale.x == 1.0 && scale.y == 1.0 && rotate == 0.0 && rotate_x == 0.0 && rotate_y == 0.0;
    if flat {
        if t == Point::ZERO {
            return Projective::IDENTITY;
        }
        return Projective::translate(t.x, t.y);
    }
    let ox = finite_or(origin.x, 0.5);
    let oy = finite_or(origin.y, 0.5);
    let c = Point::new(r.x + r.w * ox, r.y + r.h * oy);
    let xf = if rotate_x == 0.0 && rotate_y == 0.0 {
        let mut m = Projective::translate(-c.x, -c.y).then(&Projective::scale(scale.x, scale.y));
        if rotate != 0.0 {
            m = m.then(&Projective::rotate(rotate));
        }
        m
    } else {
        Projective::translate(-c.x, -c.y).then(&Projective::perspective_3d(
            scale,
            rotate_x,
            rotate_y,
            rotate,
            perspective,
        ))
    };
    xf.then(&Projective::translate(c.x + t.x, c.y + t.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_start_rejects_non_finite_and_non_positive_under_reduced_motion() {
        for bad in [
            Motion::ease(f32::NAN),
            Motion::ease(f32::INFINITY),
            Motion::ease(f32::NEG_INFINITY),
            Motion::ease(0.0),
            Motion::ease(-0.5),
            Motion::linear(f32::NAN),
            Motion::linear(f32::INFINITY),
            Motion::spring(f32::NAN, 10.0),
            Motion::spring(f32::INFINITY, 10.0),
            Motion::spring(f32::NEG_INFINITY, 10.0),
            Motion::spring(0.0, 10.0),
            Motion::spring(-10.0, 10.0),
        ] {
            assert!(
                bad.start(0.0, false, 0.0).is_none(),
                "{bad:?} should not start normally"
            );
            assert!(
                bad.start(0.0, true, 0.0).is_none(),
                "{bad:?} should not start under reduced motion"
            );
            let mut ch = Chan::new(0.0, EPS_UNIT);
            ch.go(1.0, Some(bad), Class::Fade, true);
            assert!(!ch.running(), "{bad:?} must snap immediately (0 Hz idle)");
            assert_eq!(ch.value, 1.0);
        }

        // Non-finite `from` is rejected rather than producing NaN.
        assert!(Motion::ease(0.2).start(f32::NAN, false, 0.0).is_none());
        assert!(Motion::ease(0.2).start(f32::INFINITY, true, 0.0).is_none());

        // Spring with non-finite damping still produces a bounded finite reduced-motion fade.
        for d in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let run = Motion::spring(200.0, d)
                .start(0.0, true, 0.0)
                .expect("finite stiffness starts a fade");
            match run {
                Run::Ease { dur, .. } => {
                    assert!(dur.is_finite() && dur > 0.0 && dur <= REDUCED_FADE);
                }
                Run::Spring { .. } => panic!("fade_cap should produce an ease"),
            }
        }
    }

    #[test]
    fn reduced_motion_loop_preserves_repeat_times_and_non_alternating() {
        let m = Motion::linear(1.0).repeat(Repeat::Times(2), false);
        let mut ch = Chan::new(1.0, EPS_UNIT);
        ch.go(0.2, Some(m), Class::Fade, true);
        assert!(!ch.running(), "held while reduced motion is on");
        assert!((ch.value - 0.6).abs() < 1e-6);
        let lp = ch.lp.as_deref().expect("loop metadata kept while held");
        assert_eq!(lp.plays, Some(2));
        assert!(!lp.alternate);

        // Toggling reduced motion off resumes the exact finite, non-alternating repeat.
        ch.go(0.2, Some(m), Class::Fade, false);
        assert!(ch.running());
        assert!(ch.step(0.5));
        assert!(ch.step(0.5), "play 1 ends and play 2 starts from home");
        assert!(
            (ch.value - 1.0).abs() < 1e-6,
            "non-alternating restarts at home, got {}",
            ch.value
        );
        let lp = ch.lp.as_deref().expect("one play remaining");
        assert_eq!(lp.plays, Some(1));
        assert!(!lp.back);
        assert!(!ch.step(1.0), "play 2 finishes and settles");
        assert!(!ch.running());
        assert!(ch.lp.is_none());
        assert!((ch.value - 0.2).abs() < 1e-6);

        // Forever non-alternating also keeps its settings.
        let forever = Motion::linear(1.0).repeat(Repeat::Forever, false);
        let mut ch2 = Chan::new(0.0, EPS_UNIT);
        ch2.go(1.0, Some(forever), Class::Fade, true);
        let lp2 = ch2.lp.as_deref().expect("loop metadata kept");
        assert_eq!(lp2.plays, None);
        assert!(!lp2.alternate);
    }

    #[test]
    fn away_of_and_anim_sanitize_non_finite_transition_values() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let t = Transition::new(Motion::ease(0.2))
                .opacity(bad)
                .offset(bad, bad)
                .scale(bad);
            let away = Away::of(&t, false, false);
            assert_eq!(away.opacity, 1.0);
            assert_eq!(away.offset, Point::ZERO);
            assert_eq!(away.scale, 1.0);

            let away_reduced = Away::of(&t, true, false);
            assert_eq!(away_reduced.opacity, 1.0);
            assert_eq!(away_reduced.offset, Point::ZERO);
            assert_eq!(away_reduced.scale, 1.0);
        }

        let neg = Away::of(
            &Transition::new(Motion::ease(0.2)).scale(-3.0),
            false,
            false,
        );
        assert_eq!(neg.scale, 0.0);

        let targets = Targets {
            pos: Point::new(f32::NAN, f32::INFINITY),
            size: Size::new(f32::NAN, 20.0),
            translate: Point::new(f32::INFINITY, f32::NEG_INFINITY),
            round: None,
            scale: Point::new(f32::NAN, f32::INFINITY),
            rotate: f32::NAN,
            rotate_x: f32::NAN,
            rotate_y: f32::INFINITY,
            perspective: f32::NAN,
            transform_origin: Point::new(f32::NAN, f32::INFINITY),
            opacity: f32::NAN,
            blur: f32::NAN,
            effect: f32::NAN,
            radius: [f32::NAN, f32::INFINITY, -5.0, 4.0],
            fill: Some(Color::new(f32::NAN, 0.5, f32::INFINITY, 1.0)),
            border: None,
            text: None,
            trim: (f32::NAN, f32::INFINITY),
            path: None,
        };
        let bad_away = Away {
            opacity: f32::NAN,
            offset: Point::new(f32::INFINITY, f32::NAN),
            scale: f32::NAN,
            draw: 1.0,
            turn: 0.0,
            sweep: 1.0,
            blur: f32::NAN,
            effect: f32::INFINITY,
        };
        let anim = Anim::at(&targets, &bad_away);
        let (rect, xf) = anim.shape(Point::new(10.0, 20.0));
        assert!(
            rect.x.is_finite() && rect.y.is_finite() && rect.w.is_finite() && rect.h.is_finite()
        );
        assert!(
            xf.m.iter().all(|v| v.is_finite()),
            "transform must be finite: {xf:?}"
        );
        let op = anim.opacity();
        assert!(op.is_finite() && (0.0..=1.0).contains(&op), "opacity: {op}");
        assert!(anim.radius().iter().all(|r| r.is_finite() && *r >= 0.0));
    }

    #[test]
    fn chan_step_ignores_non_finite_and_non_positive_dt() {
        for motion in [Motion::linear(1.0), Motion::spring(200.0, 20.0)] {
            let mut ch = Chan::new(0.0, EPS_UNIT);
            ch.go(10.0, Some(motion), Class::Move, false);
            assert!(ch.step(0.1));
            let snap_val = ch.value;
            let snap_vel = ch.vel;

            for bad_dt in [0.0, -0.0, -0.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                assert!(ch.step(bad_dt), "still running after invalid dt={bad_dt}");
                assert_eq!(ch.value, snap_val);
                assert_eq!(ch.vel, snap_vel);
                assert!(ch.value.is_finite() && ch.vel.is_finite());
            }

            // Still finishes cleanly once valid positive dt arrives.
            for _ in 0..40 {
                ch.step(0.1);
            }
            assert!(!ch.running());
            assert_eq!(ch.value, 10.0);
        }

        let mut idle = Chan::new(5.0, EPS_UNIT);
        for bad_dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(!idle.step(bad_dt));
            assert_eq!(idle.value, 5.0);
        }
    }

    #[test]
    fn chan_shorten_does_not_lengthen_short_ease() {
        // An ease shorter than REDUCED_FADE stays at its shorter duration.
        let mut short = Chan::new(0.0, EPS_UNIT);
        short.go(1.0, Some(Motion::linear(0.05)), Class::Fade, false);
        short.shorten();
        assert!(
            !short.step(0.05),
            "0.05s ease must not be lengthened to 0.12s"
        );
        assert_eq!(short.value, 1.0);

        // An ease whose remaining time (dur - t) is already <= REDUCED_FADE is not lengthened.
        let mut nearly_done = Chan::new(0.0, EPS_UNIT);
        nearly_done.go(1.0, Some(Motion::linear(0.20)), Class::Fade, false);
        assert!(nearly_done.step(0.15)); // 0.05s remaining
        nearly_done.shorten();
        assert!(
            !nearly_done.step(0.05),
            "remaining 0.05s must not be extended back to 0.12s"
        );
        assert_eq!(nearly_done.value, 1.0);

        // A long ease is shortened to REDUCED_FADE.
        let mut long = Chan::new(0.0, EPS_UNIT);
        long.go(1.0, Some(Motion::linear(1.0)), Class::Fade, false);
        assert!(long.step(0.1)); // 0.9s remaining
        long.shorten();
        assert!(long.step(0.05));
        assert!(
            !long.step(0.08),
            "shortened ease finishes within REDUCED_FADE"
        );
        assert_eq!(long.value, 1.0);
    }

    #[test]
    fn transform_origin_pins_pivot_corner_during_scale() {
        let r = weft_base::Rect::new(100.0, 50.0, 80.0, 40.0);
        let xf = transform(
            r,
            Point::ZERO,
            Point::new(2.0, 2.0),
            0.0,
            0.0,
            0.0,
            0.0,
            Point::new(0.0, 0.0),
        );
        let mapped = xf.map_rect(&r);
        assert!((mapped.x - 100.0).abs() < 1e-4, "top-left x pinned");
        assert!((mapped.y - 50.0).abs() < 1e-4, "top-left y pinned");
        assert!((mapped.w - 160.0).abs() < 1e-4);
        assert!((mapped.h - 80.0).abs() < 1e-4);

        // Bottom-right origin pins bottom-right corner and expands up-left.
        let xf_br = transform(
            r,
            Point::ZERO,
            Point::new(0.5, 0.5),
            0.0,
            0.0,
            0.0,
            0.0,
            Point::new(1.0, 1.0),
        );
        let mapped_br = xf_br.map_rect(&r);
        assert!((mapped_br.right() - r.right()).abs() < 1e-4);
        assert!((mapped_br.bottom() - r.bottom()).abs() < 1e-4);
    }
}
