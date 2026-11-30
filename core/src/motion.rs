//! Motion: how a value of a kept node gets from where it was to where the view now says it
//! should be. Springs and easings step in seconds the caller hands to `Runtime::advance`;
//! nothing here reads a clock.

use weft_anim::{Spring, ease, spring_duration};
use weft_base::{Color, Easing, Point, Size, Transform};

/// Reduced motion fades no longer than this.
const REDUCED_FADE: f32 = 0.12;
/// A spring that has not settled by now (an undamped one never does) is put at its target.
const SPRING_LIMIT: f32 = 10.0;
/// A step longer than this is cut: a spring or an easing is over by then anyway.
pub(crate) const MAX_STEP: f32 = 60.0;

/// Settling distance in px, and for unit-less values (scale, opacity, colour channels).
const EPS_PX: f32 = 0.01;
const EPS_UNIT: f32 = 0.001;

/// How a value moves to a new target: over a fixed time along an easing curve, or by a spring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion(Kind);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Ease { seconds: f32, easing: Easing },
    Spring { stiffness: f32, damping: f32 },
}

impl Motion {
    /// Over `seconds`, fast at first and slowing into the target.
    pub fn ease(seconds: f32) -> Motion {
        Motion(Kind::Ease {
            seconds,
            easing: Easing::CubicBezier(0.2, 0.0, 0.0, 1.0),
        })
    }

    /// Over `seconds`, at a constant speed.
    pub fn linear(seconds: f32) -> Motion {
        Motion(Kind::Ease {
            seconds,
            easing: Easing::Linear,
        })
    }

    /// A spring of unit mass: the pull to the target is `stiffness` per px, the drag
    /// `damping` per px/s. The theme's `SpringSpec` values are these.
    pub fn spring(stiffness: f32, damping: f32) -> Motion {
        Motion(Kind::Spring { stiffness, damping })
    }

    /// The motion at its start, `None` when there is nothing to move over (no time, or a
    /// spring that cannot be made sense of).
    fn start(self, from: f32, fade_cap: bool) -> Option<Run> {
        match self.0 {
            Kind::Ease { seconds, easing } => {
                let dur = if fade_cap {
                    seconds.min(REDUCED_FADE)
                } else {
                    seconds
                };
                (dur > 0.0 && dur.is_finite()).then_some(Run::Ease {
                    from,
                    t: 0.0,
                    dur,
                    easing,
                })
            }
            Kind::Spring { stiffness, damping } => {
                if !(stiffness > 0.0) || !stiffness.is_finite() {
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
                    age: 0.0,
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
}

impl Transition {
    pub fn new(motion: impl Into<Motion>) -> Transition {
        Transition {
            motion: motion.into(),
            opacity: 1.0,
            offset: Point::ZERO,
            scale: 1.0,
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
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chan {
    pub value: f32,
    vel: f32,
    target: f32,
    run: Option<Run>,
    eps: f32,
}

impl Chan {
    fn new(value: f32, eps: f32) -> Chan {
        Chan {
            value,
            vel: 0.0,
            target: value,
            run: None,
            eps,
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
    }

    /// Aims at `to`, from the value and speed it has now. `motion` `None` jumps.
    fn go(&mut self, to: f32, motion: Option<Motion>, class: Class, reduced: bool) {
        if !to.is_finite() || to == self.target {
            return;
        }
        let run = match (motion, class, reduced) {
            (None, ..) | (_, Class::Move, true) => None,
            (Some(m), class, reduced) => m.start(self.value, reduced && class == Class::Fade),
        };
        match run {
            None => self.snap(to),
            Some(run) => {
                self.target = to;
                self.run = Some(run);
            }
        }
    }

    /// Takes the movement of a running chan to its end, as reduced motion asks.
    fn finish(&mut self) {
        if self.run.is_some() {
            self.snap(self.target);
        }
    }

    /// Makes a running move end within the reduced-motion fade time.
    fn shorten(&mut self) {
        if self.run.is_some() {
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
                    self.snap(self.target);
                    return false;
                }
                let before = self.value;
                self.value = from + (self.target - from) * ease(&easing, t / dur);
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
                let mut s = Spring {
                    value: self.value,
                    velocity: self.vel,
                    target: self.target,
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
                    self.snap(self.target);
                    return false;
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

/// A colour that may be absent: four numbers and whether it is meant to be there. A colour
/// that goes fades out, and one that comes fades in from nothing, in its own hue.
#[derive(Clone, Copy, Debug)]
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
        let [r, g, b, a] = self.c.map(|c| c.value.clamp(0.0, 1.0));
        (self.on || a > 0.0).then_some(Color::new(r, g, b, a))
    }

    fn running(&self) -> bool {
        self.c.iter().any(Chan::running)
    }
}

/// What the view and the layout say a node should look like now.
pub(crate) struct Targets {
    /// Where the node is, from its parent's top left.
    pub pos: Point,
    pub size: Size,
    pub translate: Point,
    pub scale: f32,
    pub opacity: f32,
    pub radius: f32,
    pub fill: Option<Color>,
    pub border: Option<Color>,
    pub text: Option<Color>,
}

/// What a node looks like away from the screen, as numbers.
pub(crate) struct Away {
    pub opacity: f32,
    pub offset: Point,
    pub scale: f32,
}

impl Away {
    pub const PRESENT: Away = Away {
        opacity: 1.0,
        offset: Point::ZERO,
        scale: 1.0,
    };

    /// The look `t` names. Under reduced motion only the fade is kept: an element that comes
    /// or goes stays where it is, at its size.
    pub fn of(t: &Transition, reduced: bool) -> Away {
        Away {
            opacity: t.opacity.clamp(0.0, 1.0),
            offset: if reduced { Point::ZERO } else { t.offset },
            scale: if reduced { 1.0 } else { t.scale.max(0.0) },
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
    scale: Chan,
    opacity: Chan,
    radius: Chan,
    fill: ColorChan,
    border: ColorChan,
    text: ColorChan,
    /// The look of being away from the screen, which a node entering or leaving moves between.
    away_opacity: Chan,
    away_dx: Chan,
    away_dy: Chan,
    away_scale: Chan,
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
            scale: Chan::new(t.scale, EPS_UNIT),
            opacity: Chan::new(t.opacity, EPS_UNIT),
            radius: Chan::new(t.radius, EPS_PX),
            fill: ColorChan::new(t.fill),
            border: ColorChan::new(t.border),
            text: ColorChan::new(t.text),
            away_opacity: Chan::new(away.opacity, EPS_UNIT),
            away_dx: Chan::new(away.offset.x, EPS_PX),
            away_dy: Chan::new(away.offset.y, EPS_PX),
            away_scale: Chan::new(away.scale, EPS_UNIT),
        }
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
        self.scale.go(t.scale, motion, Move, reduced);
        self.radius.go(t.radius, motion, Move, reduced);
        self.opacity.go(t.opacity, motion, Fade, reduced);
        self.fill.go(t.fill, motion, reduced);
        self.border.go(t.border, motion, reduced);
        self.text.go(t.text, motion, reduced);
    }

    /// Moves the look of being away from the screen toward `away`.
    pub fn go_away(&mut self, away: &Away, motion: Option<Motion>, reduced: bool) {
        use Class::{Fade, Move};
        self.away_opacity.go(away.opacity, motion, Fade, reduced);
        self.away_dx.go(away.offset.x, motion, Move, reduced);
        self.away_dy.go(away.offset.y, motion, Move, reduced);
        self.away_scale.go(away.scale, motion, Move, reduced);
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
            &mut self.scale,
            &mut self.radius,
            &mut self.away_dx,
            &mut self.away_dy,
            &mut self.away_scale,
        ] {
            f(c, Class::Move);
        }
        for c in [&mut self.opacity, &mut self.away_opacity] {
            f(c, Class::Fade);
        }
        for c in [&mut self.fill, &mut self.border, &mut self.text] {
            for c in &mut c.c {
                f(c, Class::Fade);
            }
        }
    }

    /// Moves every value `dt` seconds on; true while any is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        let mut any = false;
        self.each_mut(|c, _| any |= c.step(dt));
        any
    }

    pub fn running(&self) -> bool {
        self.fill.running()
            || self.border.running()
            || self.text.running()
            || self.away_running()
            || [
                &self.x,
                &self.y,
                &self.w,
                &self.h,
                &self.tx,
                &self.ty,
                &self.scale,
                &self.radius,
                &self.opacity,
            ]
            .iter()
            .any(|c| c.running())
    }

    /// The look of being away from the screen is still on its way.
    pub fn away_running(&self) -> bool {
        [
            &self.away_opacity,
            &self.away_dx,
            &self.away_dy,
            &self.away_scale,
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
        let s = (self.scale.value * self.away_scale.value).max(0.0);
        (r, transform(r, t, s))
    }

    pub fn opacity(&self) -> f32 {
        (self.opacity.value * self.away_opacity.value).clamp(0.0, 1.0)
    }

    pub fn radius(&self) -> f32 {
        self.radius.value.max(0.0)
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
}

/// Scales about the centre of `r`, then moves by `t`.
pub(crate) fn transform(r: weft_base::Rect, t: Point, s: f32) -> Transform {
    if s == 1.0 {
        if t == Point::ZERO {
            return Transform::IDENTITY;
        }
        return Transform::translate(t.x, t.y);
    }
    let c = r.center();
    Transform::translate(-c.x, -c.y)
        .then(&Transform::scale(s, s))
        .then(&Transform::translate(c.x + t.x, c.y + t.y))
}
