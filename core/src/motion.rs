//! Motion: how a value of a kept node gets from where it was to where the view now says it
//! should be. Springs and easings step in seconds the caller hands to `Runtime::advance`;
//! nothing here reads a clock.

use std::sync::Arc;
use weft_anim::{Spring, ease, spring_duration};

use weft_base::{Color, Easing, Point, Size, Transform};
use weft_gfx::Path;

/// Reduced motion fades no longer than this.
const REDUCED_FADE: f32 = 0.12;
/// A spring that has not settled by now (an undamped one never does) is put at its target.
const SPRING_LIMIT: f32 = 10.0;
/// A step longer than this is cut: a spring or an easing is over by then anyway.
pub(crate) const MAX_STEP: f32 = 60.0;

/// Settling distance in px, and for unit-less values (scale, opacity, colour channels).
const EPS_PX: f32 = 0.01;
const EPS_UNIT: f32 = 0.001;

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
        match self.kind {
            Kind::Ease { seconds, easing } => {
                let dur = if fade_cap {
                    seconds.min(REDUCED_FADE)
                } else {
                    seconds
                };
                (dur > 0.0 && dur.is_finite()).then_some(Run::Ease {
                    from,
                    t: -wait,
                    dur,
                    easing,
                })
            }
            Kind::Spring { stiffness, damping } => {
                if stiffness.is_nan() || stiffness <= 0.0 || !stiffness.is_finite() {
                    return None;
                }
                let omega = stiffness.sqrt();
                let response = std::f32::consts::TAU / omega;
                let ratio = if damping.is_finite() {
                    (damping / (2.0 * omega)).max(0.0)
                } else {
                    1.0
                };
                if fade_cap {
                    let dur = spring_duration(response, ratio).min(REDUCED_FADE);
                    return (dur > 0.0).then_some(Run::Ease {
                        from,
                        t: 0.0,
                        dur,
                        easing: Easing::CubicBezier(0.2, 0.0, 0.0, 1.0),
                    });
                }
                Some(Run::Spring {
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

impl Chan {
    fn new(value: f32, eps: f32) -> Chan {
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
            self.value = (l.home + self.target) * 0.5;
        }
        self.vel = 0.0;
        self.run = None;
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
        if let Some(Run::Ease { from, .. }) = &mut self.run {
            *from += by;
        }
    }

    /// Aims at `to`, from the value and speed it has now. `motion` `None` jumps.
    fn go(&mut self, to: f32, motion: Option<Motion>, class: Class, reduced: bool) {
        if !to.is_finite() {
            return;
        }
        let repeating = motion.filter(|m| m.loops());
        if to == self.target {
            // Held at the middle while motion was reduced, and it no longer is: it plays again,
            // or, with no repeating motion any more, goes to its target.
            if let (Some(mut l), None, false) = (self.lp.as_deref().copied(), self.run, reduced) {
                if repeating.is_none() {
                    self.snap(to);
                    return;
                }
                l.back = false;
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
            let (home, value) = (self.value, (self.value + to) * 0.5);
            self.target = to;
            self.lp = Some(Box::new(Loop {
                motion: m,
                home,
                plays: None,
                alternate: true,
                back: false,
            }));
            self.value = value;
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
                self.lp = repeating.and_then(|m| {
                    let (times, alternate) = m.repeat?;
                    Some(Box::new(Loop {
                        motion: m,
                        home,
                        plays: match times {
                            Repeat::Forever => None,
                            Repeat::Times(n) => Some(n),
                        },
                        alternate,
                        back: false,
                    }))
                });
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
        if self.run.is_some() {
            if self.lp.is_some() {
                self.hold();
                return;
            }
            self.run = Some(Run::Ease {
                from: self.value,
                t: 0.0,
                dur: REDUCED_FADE,
                easing: Easing::CubicBezier(0.2, 0.0, 0.0, 1.0),
            });
        }
    }

    /// Moves `dt` seconds on; true while it is still moving.
    fn step(&mut self, dt: f32) -> bool {
        match self.run {
            None => false,
            Some(Run::Ease {
                from,
                mut t,
                dur,
                easing,
            }) => {
                t += dt;
                if t >= dur {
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
                self.value = from + (self.dest() - from) * ease(&easing, t / dur);
                self.vel = (self.value - before) / dt;
                self.run = Some(Run::Ease {
                    from,
                    t,
                    dur,
                    easing,
                });
                true
            }
            Some(Run::Spring {
                response,
                damping,
                age,
            }) => {
                if age < 0.0 {
                    // Still waiting out its delay.
                    self.vel = 0.0;
                    self.run = Some(Run::Spring {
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
                    || s.is_settled(self.eps)
                    || age >= SPRING_LIMIT
                {
                    return self.play_over();
                }
                self.value = s.value;
                self.vel = s.velocity;
                self.run = Some(Run::Spring {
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
    /// the height that follows from it is taken at once.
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

/// A colour that may be absent: four numbers and whether it is meant to be there. A colour
/// that goes fades out, and one that comes fades in from nothing, in its own hue.
#[derive(Clone, Debug)]
struct ColorChan {
    c: [Chan; 4],
    on: bool,
}

impl ColorChan {
    fn new(to: Option<Color>) -> ColorChan {
        let c = to.unwrap_or(Color::TRANSPARENT);
        ColorChan {
            c: [
                Chan::new(c.r, EPS_UNIT),
                Chan::new(c.g, EPS_UNIT),
                Chan::new(c.b, EPS_UNIT),
                Chan::new(c.a, EPS_UNIT),
            ],
            on: to.is_some(),
        }
    }

    fn go(&mut self, to: Option<Color>, motion: Option<Motion>, reduced: bool) {
        match to {
            Some(c) => {
                if !self.on && self.c[3].value <= EPS_UNIT {
                    self.c[0].snap(c.r);
                    self.c[1].snap(c.g);
                    self.c[2].snap(c.b);
                }
                self.on = true;
                for (ch, v) in self.c.iter_mut().zip([c.r, c.g, c.b, c.a]) {
                    ch.go(v, motion, Class::Fade, reduced);
                }
            }
            None => {
                self.on = false;
                self.c[3].go(0.0, motion, Class::Fade, reduced);
            }
        }
    }

    fn get(&self) -> Option<Color> {
        let [r, g, b, a] = std::array::from_fn(|i| self.c[i].value.clamp(0.0, 1.0));
        (self.on || a > 0.0).then_some(Color::new(r, g, b, a))
    }
}

/// What the view and the layout say a node should look like now.
pub(crate) struct Targets {
    /// Where the node is, from its parent's top left.
    pub pos: Point,
    pub size: Size,
    pub translate: Point,
    pub scale: Point,
    /// Radians, clockwise.
    pub rotate: f32,
    pub opacity: f32,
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
}

impl Away {
    pub const PRESENT: Away = Away {
        opacity: 1.0,
        offset: Point::ZERO,
        scale: 1.0,
        draw: 1.0,
        turn: 0.0,
        sweep: 1.0,
    };

    /// The look `t` names, for an element laid out right to left when `rtl`. Under reduced
    /// motion only the fade is kept: an element that comes or goes stays where it is, at its
    /// size, with its line drawn whole.
    pub fn of(t: &Transition, reduced: bool, rtl: bool) -> Away {
        let flip = if t.along_line && rtl { -1.0 } else { 1.0 };
        Away {
            opacity: t.opacity.clamp(0.0, 1.0),
            offset: if reduced {
                Point::ZERO
            } else {
                Point::new(t.offset.x * flip, t.offset.y)
            },
            scale: if reduced { 1.0 } else { t.scale.max(0.0) },
            draw: if reduced { 1.0 } else { t.draw.clamp(0.0, 1.0) },
            turn: if reduced { 0.0 } else { t.turn },
            sweep: if reduced { 1.0 } else { t.sweep },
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
    sx: Chan,
    sy: Chan,
    rot: Chan,
    opacity: Chan,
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
            sx: Chan::new(t.scale.x, EPS_UNIT),
            sy: Chan::new(t.scale.y, EPS_UNIT),
            rot: Chan::new(t.rotate, EPS_UNIT),
            opacity: Chan::new(t.opacity, EPS_UNIT),
            radius: t.radius.map(|r| Chan::new(r, EPS_PX)),
            fill: ColorChan::new(t.fill),
            border: ColorChan::new(t.border),
            text: ColorChan::new(t.text),
            trim_start: Chan::new(t.trim.0, EPS_UNIT),
            trim_end: Chan::new(t.trim.1, EPS_UNIT),
            morph: Chan::new(1.0, EPS_UNIT),
            path_from: None,
            path_to: t.path.as_ref().map(|(p, _)| Arc::clone(p)),
            path_token: t.path.as_ref().and_then(|(_, k)| *k),
            away_opacity: Chan::new(away.opacity, EPS_UNIT),
            away_dx: Chan::new(away.offset.x, EPS_PX),
            away_dy: Chan::new(away.offset.y, EPS_PX),
            away_scale: Chan::new(away.scale, EPS_UNIT),
            away_draw: Chan::new(away.draw, EPS_UNIT),
            away_turn: Chan::new(away.turn, EPS_UNIT),
            away_sweep: Chan::new(away.sweep, EPS_UNIT),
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
        self.ty.go(t.translate.y, motion, Move, reduced);
        self.sx.go(t.scale.x, motion, Move, reduced);
        self.sy.go(t.scale.y, motion, Move, reduced);
        self.rot.go(t.rotate, motion, Move, reduced);
        for (c, r) in self.radius.iter_mut().zip(t.radius) {
            c.go(r, motion, Move, reduced);
        }
        self.opacity.go(t.opacity, motion, Fade, reduced);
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

    /// Moves the look of being away from the screen toward `away`.
    pub fn go_away(&mut self, away: &Away, motion: Option<Motion>, reduced: bool) {
        use Class::{Fade, Move};
        self.away_opacity.go(away.opacity, motion, Fade, reduced);
        self.away_dx.go(away.offset.x, motion, Move, reduced);
        self.away_dy.go(away.offset.y, motion, Move, reduced);
        self.away_scale.go(away.scale, motion, Move, reduced);
        self.away_draw.go(away.draw, motion, Fade, reduced);
        self.away_turn.go(away.turn, motion, Move, reduced);
        self.away_sweep.go(away.sweep, motion, Move, reduced);
    }

    /// Reduced motion was switched on: what moves jumps, what fades is shortened.
    pub fn reduce(&mut self) {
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
            &mut self.away_dx,
            &mut self.away_dy,
            &mut self.away_scale,
            &mut self.away_turn,
            &mut self.away_sweep,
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
            &self.opacity,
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
        ]
        .iter()
        .any(|c| c.running())
    }

    /// The box as drawn, at `at` (its top left from the layout), and the transform that
    /// carries it, and what is in it, to where it shows.
    pub fn shape(&self, at: Point) -> (weft_base::Rect, Transform) {
        let r = weft_base::Rect::new(at.x, at.y, self.w.value.max(0.0), self.h.value.max(0.0));
        let dx = self.x.value - self.x.target;
        let dy = self.y.value - self.y.target;
        let t = Point::new(
            self.tx.value + dx + self.away_dx.value,
            self.ty.value + dy + self.away_dy.value,
        );
        let s = self.away_scale.value;
        let scale = Point::new((self.sx.value * s).max(0.0), (self.sy.value * s).max(0.0));
        (
            r,
            transform(r, t, scale, self.rot.value + self.away_turn.value),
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
        (self.opacity.value * self.away_opacity.value).clamp(0.0, 1.0)
    }

    /// The corner radii as drawn: top left, top right, bottom right, bottom left.
    pub fn radius(&self) -> [f32; 4] {
        self.radius.each_ref().map(|c| c.value.max(0.0))
    }

    pub fn fill(&self) -> Option<Color> {
        self.fill.get()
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

/// Scales about the centre of `r`, turns about it (`rotate` in radians, clockwise on the
/// screen), then moves by `t`.
pub(crate) fn transform(r: weft_base::Rect, t: Point, scale: Point, rotate: f32) -> Transform {
    let flat = scale.x == 1.0 && scale.y == 1.0 && rotate == 0.0;
    if flat {
        if t == Point::ZERO {
            return Transform::IDENTITY;
        }
        return Transform::translate(t.x, t.y);
    }
    let c = r.center();
    let mut xf = Transform::translate(-c.x, -c.y).then(&Transform::scale(scale.x, scale.y));
    if rotate != 0.0 {
        xf = xf.then(&Transform::rotate(rotate));
    }
    xf.then(&Transform::translate(c.x + t.x, c.y + t.y))
}
