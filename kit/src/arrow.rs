//! [`Arrow`]: the cue that a link or a card goes somewhere, in the motions of [`ArrowMotion`].

use weft::motion::{Motion, Transition};
use weft::{Cap, Color, Cx, El, Join, Path, Point, Rect, el, path};

use crate::look::quick;

/// How an [`Arrow`] moves while the link, button or card around it is reached, and while a press
/// on it is held. Each is drawn with the line of the kit's icons; under reduced motion none of
/// them moves (the arrow is drawn as it is reached, and only what fades in still fades).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArrowMotion {
    /// A chevron at rest; reached, it steps forward and the shaft fades in behind it.
    #[default]
    Slide,
    /// A whole arrow that nudges a little along its way.
    Nudge,
    /// A chevron at rest; reached, the shaft draws itself in from the tail.
    Draw,
    /// A chevron that tightens into an arrowhead as the shaft grows back out of its point.
    Morph,
    /// A whole arrow that leaves by its point as another comes in from behind: a "go".
    Loop,
    /// The slide on a spring that settles without a bounce, a step further.
    Spring,
}

/// A decorative arrow: a chevron or an arrow that moves, in an [`ArrowMotion`], while the
/// link, button or card around it is reached, and a step further while a press on it is held.
///
/// Without [`Arrow::active`] it follows the element around it: the pointer over it, or the focus
/// in it, and the renderer moves it alone. With it, the app says when (from a
/// [`HoverModel`](crate::HoverModel), say). It points to the end of the line, so it turns round
/// where the layout runs right to left. Tools do not hear it.
#[derive(Clone, Copy, Debug)]
pub struct Arrow {
    scale: f32,
    color: Option<Color>,
    active: Option<bool>,
    motion: ArrowMotion,
}

impl Default for Arrow {
    fn default() -> Self {
        Arrow::new()
    }
}

/// One stroke of an arrow, in the 24 px grid of the icons, pointing to the end, drawn where it is
/// reached: `rest` is how it differs until then, `held` how it differs while the press is held.
struct Stroke {
    /// The points of the line, from its first end; a `None` lifts the pen.
    points: &'static [Option<(f32, f32)>],
    /// The box the stroke is drawn in, as its start x, top y and side.
    frame: (f32, f32, f32),
    /// How far it has moved forward when reached.
    reach: f32,
    /// How it looks at rest: moved back, turned about the box's centre, drawn in part, faded.
    rest: Look,
    /// How far on it is while held, from where it is reached.
    held: f32,
}

/// How a stroke differs from its reached look.
#[derive(Clone, Copy)]
struct Look {
    back: f32,
    /// Degrees clockwise, pointing to the right. The points are drawn as at rest, so the look
    /// it has most of the time is drawn without a turn; reached it turns back by as much.
    turn: f32,
    draw: f32,
    opacity: f32,
}

const SAME: Look = Look {
    back: 0.0,
    turn: 0.0,
    draw: 1.0,
    opacity: 1.0,
};

/// The icons' chevron, its point at x 15.
const CHEVRON: &[Option<(f32, f32)>] = &[Some((9.0, 5.0)), Some((15.0, 12.0)), Some((9.0, 19.0))];
/// The arms of the chevron, each from its point at the middle of a box of side 18 so it turns
/// about the point; turned 7.4 degrees in they close to 42 degrees off the shaft, an arrowhead.
const ARM_UP: &[Option<(f32, f32)>] = &[Some((9.0, 9.0)), Some((3.0, 2.0))];
const ARM_DOWN: &[Option<(f32, f32)>] = &[Some((9.0, 9.0)), Some((3.0, 16.0))];
/// A whole arrow, centred.
const WHOLE: &[Option<(f32, f32)>] = &[
    Some((5.5, 12.0)),
    Some((17.5, 12.0)),
    None,
    Some((12.5, 7.0)),
    Some((17.5, 12.0)),
    Some((12.5, 17.0)),
];
/// A shaft from x 5 to 18, from its tail.
const SHAFT: &[Option<(f32, f32)>] = &[Some((5.0, 12.0)), Some((18.0, 12.0))];
/// The same shaft from its point.
const SHAFT_BACK: &[Option<(f32, f32)>] = &[Some((18.0, 12.0)), Some((5.0, 12.0))];

const FULL: (f32, f32, f32) = (0.0, 0.0, 24.0);

impl ArrowMotion {
    /// The strokes, and the motion they move by when reached.
    fn strokes(self) -> &'static [Stroke] {
        const HEAD_SLIDE: Stroke = Stroke {
            points: CHEVRON,
            frame: FULL,
            reach: 3.0,
            rest: Look { back: 3.0, ..SAME },
            held: 1.5,
        };
        const SHAFT_FADE: Stroke = Stroke {
            points: SHAFT,
            frame: FULL,
            reach: 0.0,
            rest: Look {
                opacity: 0.0,
                ..SAME
            },
            held: 1.5,
        };
        const SHAFT_DRAW: Stroke = Stroke {
            points: SHAFT,
            frame: FULL,
            reach: 0.0,
            rest: Look {
                draw: 0.0,
                opacity: 0.0,
                ..SAME
            },
            held: 1.5,
        };
        match self {
            ArrowMotion::Slide => &[SHAFT_FADE, HEAD_SLIDE],
            ArrowMotion::Nudge => &[Stroke {
                points: WHOLE,
                frame: FULL,
                reach: 2.5,
                rest: Look { back: 2.5, ..SAME },
                held: 1.5,
            }],
            ArrowMotion::Draw => &[SHAFT_DRAW, HEAD_SLIDE],
            ArrowMotion::Morph => &[
                Stroke {
                    points: SHAFT_BACK,
                    frame: FULL,
                    reach: 0.0,
                    rest: Look {
                        draw: 0.0,
                        opacity: 0.0,
                        ..SAME
                    },
                    held: 1.5,
                },
                // The point sits at x 15 at rest and at 18 reached, where the arms close in.
                Stroke {
                    points: ARM_UP,
                    frame: (6.0, 3.0, 18.0),
                    reach: 3.0,
                    rest: Look {
                        back: 3.0,
                        turn: 7.4,
                        ..SAME
                    },
                    held: 1.5,
                },
                Stroke {
                    points: ARM_DOWN,
                    frame: (6.0, 3.0, 18.0),
                    reach: 3.0,
                    rest: Look {
                        back: 3.0,
                        turn: -7.4,
                        ..SAME
                    },
                    held: 1.5,
                },
            ],
            ArrowMotion::Loop => &[
                // The arrow that leaves: at its place at rest, a box on when reached.
                Stroke {
                    points: WHOLE,
                    frame: FULL,
                    reach: 24.0,
                    rest: Look { back: 24.0, ..SAME },
                    held: 0.0,
                },
                // The arrow that comes: a box back at rest, at its place reached.
                Stroke {
                    points: WHOLE,
                    frame: FULL,
                    reach: 0.0,
                    rest: Look { back: 24.0, ..SAME },
                    held: 1.5,
                },
            ],
            ArrowMotion::Spring => &[
                SHAFT_FADE,
                Stroke {
                    held: 2.5,
                    ..HEAD_SLIDE
                },
            ],
        }
    }

    /// The motion between rest and reached.
    fn motion(self, cx: &Cx) -> Motion {
        let t = cx.theme();
        match self {
            ArrowMotion::Slide | ArrowMotion::Nudge => quick(t),
            ArrowMotion::Draw | ArrowMotion::Morph => Motion::ease(t.motion.normal),
            ArrowMotion::Loop => Motion::ease(t.motion.slow),
            // Critically damped: it settles without passing its place.
            ArrowMotion::Spring => Motion::spring_bouncy(t.motion.normal * 1.6, 0.0),
        }
    }
}

impl Arrow {
    /// A 16 px arrow in the colour of the words around it, in the [`ArrowMotion::Slide`].
    pub fn new() -> Arrow {
        Arrow {
            scale: 1.0,
            color: None,
            active: None,
            motion: ArrowMotion::Slide,
        }
    }

    /// The size, as a multiple of 16 px.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.25);
        self
    }

    /// The colour, for an arrow on a solid surface.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Draws the arrow reached (`true`) or at rest (`false`), in place of following the pointer.
    pub fn active(mut self, on: bool) -> Self {
        self.active = Some(on);
        self
    }

    /// How it moves ([`ArrowMotion::Slide`] unless told otherwise).
    pub fn motion(mut self, motion: ArrowMotion) -> Self {
        self.motion = motion;
        self
    }

    /// The side of the arrow's box.
    pub fn side(&self) -> f32 {
        16.0 * self.scale
    }

    /// Builds the arrow.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let side = self.side();
        let ink = self.color.unwrap_or(t.colors.text_body);
        let unit = side / 24.0;
        let rtl = cx.direction() == Some(weft::Direction::Rtl);
        // Forward is toward the end of the line.
        let ahead = if rtl { -1.0 } else { 1.0 };
        let motion = self.motion.motion(cx);
        let press = quick(t);
        let mut out = el().size(side, side).shrink(0.0).a11y_hidden(true);
        if self.motion == ArrowMotion::Loop {
            out = out.clip();
        }
        for s in self.motion.strokes() {
            let (x0, y0, box_side) = s.frame;
            // The stroke's own box, from the arrow's start edge (the points mirrored for a
            // layout right to left, whose start edge is on the right).
            let view = Rect::new(0.0, 0.0, box_side * unit, box_side * unit);
            let mut line = Path::new();
            let mut pen_up = true;
            for p in s.points {
                match p {
                    Some((x, y)) => {
                        let x = if rtl { box_side - x } else { *x };
                        let at = Point::new(x * unit, y * unit);
                        if pen_up {
                            line.move_to(at);
                        } else {
                            line.line_to(at);
                        }
                        pen_up = false;
                    }
                    None => pen_up = true,
                }
            }
            let start = if rtl { 24.0 - x0 - box_side } else { x0 };
            let mut part = path(line)
                .view_box(view)
                .size(box_side * unit, box_side * unit)
                .absolute()
                .left(start * unit)
                .top(y0 * unit)
                .path_stroke(ink, 1.5 * unit)
                .stroke_cap(Cap::Round)
                .stroke_join(Join::Round);
            let reach = s.reach * unit * ahead;
            let rest = s.rest;
            match self.active {
                Some(on) => {
                    // At rest, as the renderer draws a pose: under reduced motion it neither
                    // moves, turns nor draws, and only fades.
                    let still = on || cx.reduced_motion();
                    let (back, turn, draw) = if still {
                        (0.0, -rest.turn * ahead, 1.0)
                    } else {
                        (rest.back * unit * ahead, 0.0, rest.draw)
                    };
                    part = part
                        .translate(reach - back, 0.0)
                        .rotate(turn)
                        .trim(0.0, draw)
                        .opacity(if on { 1.0 } else { rest.opacity })
                        .animate(motion);
                }
                None => {
                    part = part
                        .translate(reach, 0.0)
                        .rotate(-rest.turn * ahead)
                        .until_reached(
                            Transition::new(motion)
                                .offset(-rest.back * unit, 0.0)
                                .along_line()
                                .turn(rest.turn * ahead)
                                .draw(rest.draw)
                                .opacity(rest.opacity),
                        );
                    if s.held != 0.0 {
                        part = part.while_held(
                            Transition::new(press)
                                .offset(s.held * unit, 0.0)
                                .along_line(),
                        );
                    }
                }
            }
            out = out.child(part);
        }
        out
    }
}
