//! Fingers on a phone's screen, as what a scene knows: a pointer, a wheel, a context click and a
//! gesture.
//!
//! A scene made for a mouse has no touch of its own, so a finger is turned into the events a
//! mouse would make, the way a phone's own toolkit reads it:
//!
//! - a **tap** is a move, a press and a release at the place, then the pointer leaves (a phone
//!   has no hover, and a highlight that stays under the last tap would be wrong). Taps close in
//!   time and place count up (`clicks`), so a double tap is a double click;
//! - a finger that moves more than `SLOP` before it has rested for `LONG_PRESS` is a **pan**: the
//!   content follows it as wheel steps of the finger's own distance (so a list scrolls the way a
//!   trackpad's does), and when the finger leaves at speed the content goes on, slowing, as a
//!   **fling** the host keeps stepping with `tick`;
//! - a finger that rests for `LONG_PRESS` is a **long press**: the scene gets a context click
//!   there (a menu), once, and the lift that follows is no tap;
//! - a press that begins on something a finger drags (a slider, a text field, a thing with a drag
//!   handler: `Scene::touch_drags`) is sent at once and the finger moves as the pointer, because
//!   waiting to see whether it scrolls would lose the first part of the drag;
//! - a second finger ends whatever one finger was doing and the two make a pinch and a rotation
//!   (`gesture::Touches`);
//! - a finger that goes down on a fling stops it, and that touch is no tap.
//!
//! Everything here is plain Rust on a clock the caller passes in, so the tests play whole touches
//! without a phone.

use weft_base::Point;
use winit::event::TouchPhase;

use crate::gesture::{GestureEvent, GesturePhase, Touches};

/// How far a finger may wander, in logical px, and still be a tap or a long press.
pub(crate) const SLOP: f32 = 10.0;
/// How long a finger rests before it is a long press, in seconds.
pub(crate) const LONG_PRESS: f64 = 0.5;
/// Two taps no further apart in time than this, and in place than `DOUBLE_TAP_DISTANCE`, are a
/// double tap.
pub(crate) const DOUBLE_TAP: f64 = 0.3;
pub(crate) const DOUBLE_TAP_DISTANCE: f32 = 30.0;
/// A finger leaving slower than this (px/s) leaves no fling.
const MIN_FLING: f32 = 80.0;
/// A fling slower than this (px/s) is over.
const STOP_SPEED: f32 = 12.0;
/// The time a fling takes to lose a factor of e of its speed, in seconds: it goes about
/// `speed × FRICTION` px in all.
pub(crate) const FRICTION: f32 = 0.35;
/// How far back the speed of a finger is measured, in seconds.
const VELOCITY_WINDOW: f64 = 0.1;
/// Minimum sample span (seconds) used to estimate fling velocity.
const MIN_VELOCITY_DT: f64 = 1e-6;
/// The fastest a fling may start, px/s: a flick of the whole screen is not a jump of the whole
/// list.
const MAX_FLING: f32 = 8000.0;

/// What a finger asks of the scene, in the order it is to be done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Action {
    /// `Scene::pointer_move`.
    Move(Point),
    /// `Scene::pointer_down` with the number of taps in a row.
    Down { at: Point, clicks: u8 },
    /// `Scene::pointer_up`.
    Up(Point),
    /// `Scene::pointer_leave`.
    Leave,
    /// `Scene::context_click`: a long press.
    Context(Point),
    /// `Scene::wheel_input` in px: the content moves with the finger.
    Scroll { at: Point, dx: f32, dy: f32 },
    /// `Scene::gesture`.
    Gesture(GestureEvent),
    /// The system's short tick under the finger, for a long press.
    Haptic,
}

#[derive(Clone, Debug)]
enum Mode {
    /// No finger, nothing moving.
    Idle,
    /// One finger is down and has not decided what it is. `stopped_fling`: it went down on a
    /// moving list, so it is no tap.
    Pending {
        id: u64,
        start: Point,
        since: f64,
        stopped_fling: bool,
    },
    /// One finger is pressing something it drags: the scene has the press and gets the moves.
    Dragging {
        id: u64,
        start: Point,
        since: f64,
        wandered: bool,
        clicks: u8,
    },
    /// One finger is moving the content.
    Panning {
        id: u64,
        at: Point,
        samples: Vec<(f64, Point)>,
    },
    /// A long press fired and the finger is still down.
    Held { id: u64 },
    /// Two fingers are a pinch; the gesture is over when one leaves.
    Gesture,
    /// The finger or fingers that are left do nothing until all are up.
    Spent,
    /// The content goes on after a finger left it.
    Fling {
        at: Point,
        vx: f32,
        vy: f32,
        last: f64,
    },
}

/// The fingers on the window.
pub(crate) struct Panel {
    mode: Mode,
    fingers: Touches,
    last_tap: Option<(f64, Point, u8)>,
}

impl Default for Panel {
    fn default() -> Panel {
        Panel {
            mode: Mode::Idle,
            fingers: Touches::default(),
            last_tap: None,
        }
    }
}

fn is_finite_point(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

fn distance(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

impl Panel {
    /// A finger `id` did `phase` at `at` (logical px) at time `now` (seconds on any steady clock).
    /// `drags` says, for a finger that goes down, whether what is under it takes a drag
    /// (`Scene::touch_drags`); it is asked only then.
    pub(crate) fn touch(
        &mut self,
        id: u64,
        phase: TouchPhase,
        at: Point,
        now: f64,
        drags: impl FnOnce(Point) -> bool,
    ) -> Vec<Action> {
        if !is_finite_point(at) || !now.is_finite() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let first = phase == TouchPhase::Started && self.fingers.is_empty();
        let pair = self.fingers.touch(id, phase, at);
        if pair.first().is_some_and(|e| e.phase == GesturePhase::Begin) {
            self.begin_gesture(&mut out);
        }
        if !pair.is_empty() {
            out.extend(pair.iter().copied().map(Action::Gesture));
            if pair.iter().any(|e| e.phase == GesturePhase::End) {
                self.mode = Mode::Spent;
            }
        }
        match phase {
            TouchPhase::Started if first => self.first_down(&mut out, id, at, now, drags),
            TouchPhase::Started => {}
            TouchPhase::Moved => self.moved(&mut out, id, at, now),
            TouchPhase::Ended => self.lifted(&mut out, id, at, now, true),
            TouchPhase::Cancelled => self.lifted(&mut out, id, at, now, false),
        }
        if self.fingers.is_empty() && matches!(self.mode, Mode::Spent | Mode::Gesture) {
            self.mode = Mode::Idle;
        }
        out
    }

    /// A second finger came: what one finger had is over.
    fn begin_gesture(&mut self, out: &mut Vec<Action>) {
        match std::mem::replace(&mut self.mode, Mode::Gesture) {
            Mode::Dragging { start, .. } => {
                // The press the scene holds is let go where it began, not under the pinch.
                out.push(Action::Up(start));
                out.push(Action::Leave);
            }
            Mode::Held { .. } | Mode::Pending { .. } | Mode::Panning { .. } => {}
            Mode::Fling { .. } | Mode::Idle | Mode::Spent | Mode::Gesture => {}
        }
    }

    fn first_down(
        &mut self,
        out: &mut Vec<Action>,
        id: u64,
        at: Point,
        now: f64,
        drags: impl FnOnce(Point) -> bool,
    ) {
        let stopped_fling = matches!(self.mode, Mode::Fling { .. });
        if !stopped_fling && drags(at) {
            let clicks = self.clicks(at, now);
            out.push(Action::Move(at));
            out.push(Action::Down { at, clicks });
            self.mode = Mode::Dragging {
                id,
                start: at,
                since: now,
                wandered: false,
                clicks,
            };
        } else {
            self.mode = Mode::Pending {
                id,
                start: at,
                since: now,
                stopped_fling,
            };
        }
    }

    /// How many taps in a row this one is.
    fn clicks(&mut self, at: Point, now: f64) -> u8 {
        match self.last_tap {
            Some((t, p, n))
                if now - t <= DOUBLE_TAP && distance(p, at) <= DOUBLE_TAP_DISTANCE && n < 3 =>
            {
                n + 1
            }
            _ => 1,
        }
    }

    fn moved(&mut self, out: &mut Vec<Action>, id: u64, at: Point, now: f64) {
        match &mut self.mode {
            Mode::Pending { id: i, start, .. } if *i == id => {
                if distance(*start, at) > SLOP {
                    let from = *start;
                    let (dx, dy) = (at.x - from.x, at.y - from.y);
                    if dx.is_finite() && dy.is_finite() {
                        self.mode = Mode::Panning {
                            id,
                            at,
                            samples: vec![(now, from), (now, at)],
                        };
                        out.push(Action::Scroll { at, dx, dy });
                    }
                }
            }
            Mode::Dragging {
                id: i,
                start,
                wandered,
                ..
            } if *i == id => {
                if distance(*start, at) > SLOP {
                    *wandered = true;
                }
                out.push(Action::Move(at));
            }
            Mode::Panning {
                id: i,
                at: last,
                samples,
            } if *i == id => {
                let (dx, dy) = (at.x - last.x, at.y - last.y);
                *last = at;
                samples.push((now, at));
                samples.retain(|(t, _)| now - t <= VELOCITY_WINDOW);
                if dx.is_finite() && dy.is_finite() && (dx != 0.0 || dy != 0.0) {
                    out.push(Action::Scroll { at, dx, dy });
                }
            }
            _ => {}
        }
    }

    fn lifted(&mut self, out: &mut Vec<Action>, id: u64, at: Point, now: f64, ended: bool) {
        match std::mem::replace(&mut self.mode, Mode::Idle) {
            Mode::Pending {
                id: i,
                start,
                stopped_fling,
                ..
            } if i == id => {
                if ended && !stopped_fling {
                    let clicks = self.clicks(start, now);
                    self.last_tap = Some((now, start, clicks));
                    out.push(Action::Move(start));
                    out.push(Action::Down { at: start, clicks });
                    out.push(Action::Up(start));
                }
                out.push(Action::Leave);
            }
            Mode::Dragging {
                id: i,
                start,
                wandered,
                clicks,
                ..
            } if i == id => {
                if ended {
                    if !wandered {
                        self.last_tap = Some((now, start, clicks));
                    }
                    out.push(Action::Up(at));
                } else {
                    out.push(Action::Up(start));
                }
                out.push(Action::Leave);
            }
            Mode::Panning {
                id: i,
                at: last,
                samples,
            } if i == id => {
                let (vx, vy) = if ended {
                    velocity(&samples, now)
                } else {
                    (0.0, 0.0)
                };
                let speed = vx.hypot(vy);
                if speed.is_finite() && speed >= MIN_FLING {
                    let k = if speed > MAX_FLING {
                        MAX_FLING / speed
                    } else {
                        1.0
                    };
                    let (vx, vy) = (vx * k, vy * k);
                    if vx.is_finite() && vy.is_finite() && vx.hypot(vy) >= STOP_SPEED {
                        self.mode = Mode::Fling {
                            at: last,
                            vx,
                            vy,
                            last: now,
                        };
                    } else {
                        out.push(Action::Leave);
                    }
                } else {
                    out.push(Action::Leave);
                }
            }
            Mode::Held { id: i } if i == id => out.push(Action::Leave),
            // Fingers other than the one the mode follows.
            other => self.mode = other,
        }
    }

    /// The clock moved on to `now`: a long press that is due, and the next step of a fling.
    pub(crate) fn tick(&mut self, now: f64) -> Vec<Action> {
        if !now.is_finite() {
            return Vec::new();
        }
        let mut out = Vec::new();
        match &mut self.mode {
            Mode::Pending {
                id,
                start,
                since,
                stopped_fling: false,
            } if now - *since >= LONG_PRESS => {
                let (id, at) = (*id, *start);
                self.mode = Mode::Held { id };
                out.push(Action::Move(at));
                out.push(Action::Context(at));
                out.push(Action::Haptic);
            }
            Mode::Dragging {
                id,
                start,
                since,
                wandered: false,
                ..
            } if now - *since >= LONG_PRESS => {
                // The press is let go where it began, then the menu opens: a long press on a
                // field is the menu of Cut, Copy and Paste.
                let (id, at) = (*id, *start);
                self.mode = Mode::Held { id };
                out.push(Action::Up(at));
                out.push(Action::Context(at));
                out.push(Action::Haptic);
            }
            Mode::Fling { at, vx, vy, last } => {
                let dt_f64 = now - *last;
                *last = now;
                if !vx.is_finite() || !vy.is_finite() || !dt_f64.is_finite() {
                    self.mode = Mode::Idle;
                    out.push(Action::Leave);
                } else {
                    let dt = dt_f64.max(0.0) as f32;
                    if !dt.is_finite() {
                        self.mode = Mode::Idle;
                        out.push(Action::Leave);
                    } else {
                        if dt > 0.0 {
                            // Exponential slowing: the step is the integral of the speed over `dt`, so
                            // frames of any length cover the same distance.
                            let decay = (-dt / FRICTION).exp();
                            let k = FRICTION * (1.0 - decay);
                            let (dx, dy) = (*vx * k, *vy * k);
                            *vx *= decay;
                            *vy *= decay;
                            if dx.is_finite() && dy.is_finite() {
                                out.push(Action::Scroll { at: *at, dx, dy });
                            }
                        }
                        let speed = vx.hypot(*vy);
                        if !vx.is_finite()
                            || !vy.is_finite()
                            || !speed.is_finite()
                            || speed < STOP_SPEED
                        {
                            self.mode = Mode::Idle;
                            out.push(Action::Leave);
                        }
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// Whether the panel wants the clock: a long press to time, or a fling to step. For a fling
    /// the next frame is due at once; for a long press when it is.
    pub(crate) fn wake(&self, now: f64) -> Option<f64> {
        if !now.is_finite() {
            return None;
        }
        match &self.mode {
            Mode::Pending {
                since,
                stopped_fling: false,
                ..
            }
            | Mode::Dragging {
                since,
                wandered: false,
                ..
            } => {
                let wait = since + LONG_PRESS - now;
                wait.is_finite().then(|| wait.max(0.0))
            }
            Mode::Fling { vx, vy, .. } => (vx.is_finite() && vy.is_finite()).then_some(0.0),
            _ => None,
        }
    }

    /// A fling is going: frames are wanted one after another.
    pub(crate) fn flinging(&self) -> bool {
        matches!(self.mode, Mode::Fling { .. })
    }

    /// Stops a fling (a scroll that reached its end, a window that was hidden).
    pub(crate) fn stop(&mut self) -> Vec<Action> {
        if matches!(self.mode, Mode::Fling { .. }) {
            self.mode = Mode::Idle;
            return vec![Action::Leave];
        }
        Vec::new()
    }
}

/// The velocity of a finger, px/s, from the steps of the last `VELOCITY_WINDOW`.
fn velocity(samples: &[(f64, Point)], now: f64) -> (f32, f32) {
    if !now.is_finite() {
        return (0.0, 0.0);
    }
    let recent: Vec<&(f64, Point)> = samples
        .iter()
        .filter(|(t, p)| {
            t.is_finite()
                && is_finite_point(*p)
                && (now - t).is_finite()
                && now - t <= VELOCITY_WINDOW
        })
        .collect();
    let (Some(first), Some(last)) = (recent.first(), recent.last()) else {
        return (0.0, 0.0);
    };
    let dt_f64 = last.0 - first.0;
    let since_last = now - last.0;
    // A finger that stopped before it lifted has no speed to leave with.
    if !dt_f64.is_finite()
        || dt_f64 < MIN_VELOCITY_DT
        || !since_last.is_finite()
        || since_last > VELOCITY_WINDOW / 2.0
    {
        return (0.0, 0.0);
    }
    let dx = f64::from(last.1.x) - f64::from(first.1.x);
    let dy = f64::from(last.1.y) - f64::from(first.1.y);
    if !dx.is_finite() || !dy.is_finite() {
        return (0.0, 0.0);
    }
    let vx = (dx / dt_f64) as f32;
    let vy = (dy / dt_f64) as f32;
    if !vx.is_finite() || !vy.is_finite() {
        return (0.0, 0.0);
    }
    (vx, vy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::{Ended, Moved, Started};

    fn p(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn plain(panel: &mut Panel, id: u64, phase: TouchPhase, at: Point, now: f64) -> Vec<Action> {
        panel.touch(id, phase, at, now, |_| false)
    }

    #[test]
    fn a_tap_is_a_move_a_press_and_a_release_and_the_pointer_leaves() {
        let mut t = Panel::default();
        assert!(plain(&mut t, 1, Started, p(40.0, 60.0), 0.0).is_empty());
        // A little shake is still a tap.
        assert!(plain(&mut t, 1, Moved, p(43.0, 62.0), 0.05).is_empty());
        let end = plain(&mut t, 1, Ended, p(43.0, 62.0), 0.1);
        assert_eq!(
            end,
            vec![
                Action::Move(p(40.0, 60.0)),
                Action::Down {
                    at: p(40.0, 60.0),
                    clicks: 1
                },
                Action::Up(p(40.0, 60.0)),
                Action::Leave
            ]
        );
        assert!(!t.flinging() && t.wake(0.2).is_none());
    }

    #[test]
    fn two_taps_close_together_are_a_double_tap_and_apart_in_time_or_place_are_not() {
        let clicks = |t: &mut Panel, at: Point, now: f64| -> u8 {
            plain(t, 1, Started, at, now);
            plain(t, 1, Ended, at, now + 0.05)
                .into_iter()
                .find_map(|a| match a {
                    Action::Down { clicks, .. } => Some(clicks),
                    _ => None,
                })
                .unwrap()
        };
        let mut t = Panel::default();
        assert_eq!(clicks(&mut t, p(10.0, 10.0), 0.0), 1);
        assert_eq!(clicks(&mut t, p(14.0, 12.0), 0.2), 2);
        assert_eq!(clicks(&mut t, p(14.0, 12.0), 0.4), 3);
        // A fourth does not count on: three is the most a scene counts.
        assert_eq!(clicks(&mut t, p(14.0, 12.0), 0.6), 1);
        let mut t = Panel::default();
        assert_eq!(clicks(&mut t, p(10.0, 10.0), 0.0), 1);
        assert_eq!(clicks(&mut t, p(10.0, 10.0), 0.9), 1, "too late");
        assert_eq!(clicks(&mut t, p(200.0, 10.0), 1.0), 1, "too far");
    }

    #[test]
    fn a_finger_that_goes_past_the_slop_scrolls_by_the_distance_it_moved() {
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(100.0, 300.0), 0.0);
        // Inside the slop nothing happens.
        assert!(plain(&mut t, 1, Moved, p(100.0, 306.0), 0.02).is_empty());
        // Past it: the content has all the distance from where the finger went down.
        let a = plain(&mut t, 1, Moved, p(100.0, 288.0), 0.04);
        assert_eq!(
            a,
            vec![Action::Scroll {
                at: p(100.0, 288.0),
                dx: 0.0,
                dy: -12.0
            }]
        );
        let b = plain(&mut t, 1, Moved, p(95.0, 270.0), 0.06);
        assert_eq!(
            b,
            vec![Action::Scroll {
                at: p(95.0, 270.0),
                dx: -5.0,
                dy: -18.0
            }]
        );
        // A pan that stops before the finger lifts leaves no fling and presses nothing.
        let end = plain(&mut t, 1, Ended, p(95.0, 270.0), 0.5);
        assert_eq!(end, vec![Action::Leave]);
        assert!(!t.flinging());
    }

    /// A finger dragged down the screen at `speed` px/s for a tenth of a second and lifted.
    fn flick(t: &mut Panel, speed: f32) -> Vec<Action> {
        plain(t, 1, Started, p(100.0, 100.0), 0.0);
        // Past the slop at once, so that the pan is on its way when the speed is measured.
        plain(t, 1, Moved, p(100.0, 120.0), 0.001);
        let mut y = 120.0;
        let mut now = 0.001;
        for _ in 0..10 {
            now += 0.016;
            y += speed * 0.016;
            plain(t, 1, Moved, p(100.0, y), now);
        }
        plain(t, 1, Ended, p(100.0, y), now + 0.004)
    }

    #[test]
    fn a_flick_goes_on_slowing_by_its_speed_times_the_friction_whatever_the_frame_rate() {
        for step in [1.0 / 120.0, 1.0 / 60.0, 0.05] {
            let mut t = Panel::default();
            let end = flick(&mut t, 1000.0);
            assert!(end.is_empty(), "the pointer stays until the fling is over");
            assert!(t.flinging());
            let mut now = 0.165;
            let mut total = 0.0;
            let mut left = false;
            for _ in 0..2000 {
                now += step;
                for a in t.tick(now) {
                    match a {
                        Action::Scroll { dx, dy, .. } => {
                            assert_eq!(dx, 0.0);
                            assert!(dy > 0.0, "{dy}");
                            total += dy;
                        }
                        Action::Leave => left = true,
                        other => panic!("{other:?}"),
                    }
                }
                if left {
                    break;
                }
            }
            assert!(left && !t.flinging());
            // About speed × friction, less what is left below the stopping speed.
            let want = 1000.0 * FRICTION;
            assert!(
                (total - want).abs() < 0.05 * want,
                "step {step}: went {total}, wanted about {want}"
            );
        }
    }

    #[test]
    fn a_slow_finger_leaves_no_fling_and_a_stopped_one_neither() {
        let mut t = Panel::default();
        let end = flick(&mut t, 40.0);
        assert_eq!(end, vec![Action::Leave]);
        assert!(!t.flinging());
        // A finger that rests before it lifts: no speed to leave with.
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(0.0, 0.0), 0.0);
        plain(&mut t, 1, Moved, p(0.0, 60.0), 0.05);
        plain(&mut t, 1, Moved, p(0.0, 120.0), 0.1);
        let end = plain(&mut t, 1, Ended, p(0.0, 120.0), 0.6);
        assert_eq!(end, vec![Action::Leave]);
    }

    #[test]
    fn a_touch_on_a_moving_list_stops_it_and_is_no_tap() {
        let mut t = Panel::default();
        flick(&mut t, 1500.0);
        assert!(t.flinging());
        // Down: the fling is the finger's now, and a list under it does not press.
        assert!(plain(&mut t, 2, Started, p(100.0, 400.0), 0.3).is_empty());
        assert!(!t.flinging() && t.tick(0.31).is_empty());
        let end = plain(&mut t, 2, Ended, p(100.0, 400.0), 0.35);
        assert_eq!(end, vec![Action::Leave]);
        // The next touch is an ordinary one.
        plain(&mut t, 3, Started, p(100.0, 400.0), 1.0);
        let end = plain(&mut t, 3, Ended, p(100.0, 400.0), 1.05);
        assert!(end.iter().any(|a| matches!(a, Action::Down { .. })));
    }

    #[test]
    fn a_finger_that_rests_opens_the_context_menu_once_and_its_lift_is_no_tap() {
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(50.0, 80.0), 0.0);
        assert_eq!(t.wake(0.1), Some(0.4));
        assert!(t.tick(0.4).is_empty());
        let at = t.tick(0.5);
        assert_eq!(
            at,
            vec![
                Action::Move(p(50.0, 80.0)),
                Action::Context(p(50.0, 80.0)),
                Action::Haptic
            ]
        );
        // Not again, whatever the clock does.
        assert!(t.tick(2.0).is_empty());
        assert!(t.wake(2.0).is_none());
        // It moves with the finger no more, and its lift only lets the pointer go.
        assert!(plain(&mut t, 1, Moved, p(90.0, 140.0), 2.1).is_empty());
        assert_eq!(
            plain(&mut t, 1, Ended, p(90.0, 140.0), 2.2),
            vec![Action::Leave]
        );
    }

    #[test]
    fn a_finger_that_moved_before_the_long_press_is_due_never_opens_the_menu() {
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(50.0, 80.0), 0.0);
        plain(&mut t, 1, Moved, p(50.0, 120.0), 0.3);
        assert!(t.tick(0.9).is_empty());
        assert!(t.wake(0.9).is_none());
    }

    #[test]
    fn what_a_finger_drags_is_pressed_at_once_and_follows_the_finger() {
        let mut t = Panel::default();
        let down = t.touch(1, Started, p(30.0, 30.0), 0.0, |at| {
            assert_eq!(at, p(30.0, 30.0));
            true
        });
        assert_eq!(
            down,
            vec![
                Action::Move(p(30.0, 30.0)),
                Action::Down {
                    at: p(30.0, 30.0),
                    clicks: 1
                }
            ]
        );
        assert_eq!(
            plain(&mut t, 1, Moved, p(80.0, 30.0), 0.1),
            vec![Action::Move(p(80.0, 30.0))]
        );
        assert_eq!(
            plain(&mut t, 1, Ended, p(120.0, 30.0), 0.2),
            vec![Action::Up(p(120.0, 30.0)), Action::Leave]
        );
        // A slider dragged for long is not a long press.
        assert!(t.tick(5.0).is_empty());
    }

    #[test]
    fn a_press_on_a_field_that_rests_is_let_go_and_opens_its_menu() {
        let mut t = Panel::default();
        t.touch(1, Started, p(30.0, 30.0), 0.0, |_| true);
        let a = t.tick(0.5);
        assert_eq!(
            a,
            vec![
                Action::Up(p(30.0, 30.0)),
                Action::Context(p(30.0, 30.0)),
                Action::Haptic
            ]
        );
        assert_eq!(
            plain(&mut t, 1, Ended, p(30.0, 30.0), 0.7),
            vec![Action::Leave]
        );
    }

    #[test]
    fn the_scene_is_asked_what_a_finger_drags_only_for_the_first_finger() {
        let mut t = Panel::default();
        t.touch(1, Started, p(0.0, 0.0), 0.0, |_| false);
        t.touch(2, Started, p(10.0, 0.0), 0.0, |_| {
            panic!("asked for a second finger")
        });
    }

    #[test]
    fn a_second_finger_makes_a_pinch_and_lets_go_of_a_press_held_for_a_drag() {
        let mut t = Panel::default();
        t.touch(1, Started, p(100.0, 100.0), 0.0, |_| true);
        let begin = plain(&mut t, 2, Started, p(200.0, 100.0), 0.05);
        // The press is released where it began, the pointer goes, and the pinch begins.
        assert_eq!(begin[0], Action::Up(p(100.0, 100.0)));
        assert_eq!(begin[1], Action::Leave);
        let g: Vec<_> = begin
            .iter()
            .filter_map(|a| match a {
                Action::Gesture(g) => Some(*g),
                _ => None,
            })
            .collect();
        assert_eq!(g.len(), 2);
        assert!(g.iter().all(|e| e.phase == GesturePhase::Begin));
        let step = plain(&mut t, 2, Moved, p(300.0, 100.0), 0.1);
        let pinch = step
            .iter()
            .find_map(|a| match a {
                Action::Gesture(g) if g.scale != 1.0 => Some(*g),
                _ => None,
            })
            .unwrap();
        // The fingers were 100 apart and are 200 apart.
        assert!((pinch.scale - 2.0).abs() < 1e-5);
        // Lifting one finger ends it, and the other finger neither taps nor scrolls.
        let end = plain(&mut t, 2, Ended, p(300.0, 100.0), 0.2);
        assert!(
            end.iter()
                .any(|a| matches!(a, Action::Gesture(g) if g.phase == GesturePhase::End))
        );
        assert!(plain(&mut t, 1, Moved, p(100.0, 400.0), 0.25).is_empty());
        assert!(plain(&mut t, 1, Ended, p(100.0, 400.0), 0.3).is_empty());
        // With every finger up the next touch is an ordinary tap.
        plain(&mut t, 5, Started, p(10.0, 10.0), 1.0);
        assert!(
            plain(&mut t, 5, Ended, p(10.0, 10.0), 1.05)
                .iter()
                .any(|a| matches!(a, Action::Down { .. }))
        );
    }

    #[test]
    fn a_pan_that_a_second_finger_joins_is_not_a_fling() {
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(100.0, 100.0), 0.0);
        for i in 1..=6 {
            plain(
                &mut t,
                1,
                Moved,
                p(100.0, 100.0 + 30.0 * i as f32),
                0.016 * i as f64,
            );
        }
        plain(&mut t, 2, Started, p(200.0, 280.0), 0.1);
        plain(&mut t, 2, Ended, p(200.0, 280.0), 0.12);
        plain(&mut t, 1, Ended, p(100.0, 280.0), 0.13);
        assert!(!t.flinging());
    }

    #[test]
    fn a_cancelled_touch_presses_nothing() {
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(5.0, 5.0), 0.0);
        let a = plain(&mut t, 1, TouchPhase::Cancelled, p(5.0, 5.0), 0.05);
        assert_eq!(a, vec![Action::Leave]);
        // A pressed drag is released where it began.
        t.touch(2, Started, p(9.0, 9.0), 1.0, |_| true);
        let a = plain(&mut t, 2, TouchPhase::Cancelled, p(70.0, 9.0), 1.1);
        assert_eq!(a, vec![Action::Up(p(9.0, 9.0)), Action::Leave]);
    }

    #[test]
    fn duplicate_started_and_unknown_lifts_never_lock_out_touch_input() {
        let mut t = Panel::default();
        // Duplicate Started for the same finger ID followed by a single Ended must return to 0 down.
        plain(&mut t, 1, Started, p(20.0, 20.0), 0.0);
        assert!(plain(&mut t, 1, Started, p(20.0, 20.0), 0.01).is_empty());
        let first_end = plain(&mut t, 1, Ended, p(20.0, 20.0), 0.05);
        assert!(first_end.iter().any(|a| matches!(a, Action::Down { .. })));

        // The next finger starts cleanly as first_down.
        plain(&mut t, 2, Started, p(30.0, 30.0), 0.5);
        let second_end = plain(&mut t, 2, Ended, p(30.0, 30.0), 0.55);
        assert!(second_end.iter().any(|a| matches!(a, Action::Down { .. })));

        // Duplicate Started during a pinch still clears Mode::Spent when all fingers lift.
        plain(&mut t, 10, Started, p(100.0, 100.0), 1.0);
        plain(&mut t, 11, Started, p(200.0, 100.0), 1.02);
        assert!(plain(&mut t, 11, Started, p(200.0, 100.0), 1.03).is_empty());
        let end_pinch = plain(&mut t, 11, Ended, p(200.0, 100.0), 1.05);
        assert!(
            end_pinch
                .iter()
                .any(|a| matches!(a, Action::Gesture(g) if g.phase == GesturePhase::End))
        );
        assert!(plain(&mut t, 10, Ended, p(100.0, 100.0), 1.08).is_empty());
        plain(&mut t, 12, Started, p(40.0, 40.0), 2.0);
        let after_pinch = plain(&mut t, 12, Ended, p(40.0, 40.0), 2.05);
        assert!(after_pinch.iter().any(|a| matches!(a, Action::Down { .. })));

        // Unknown Ended / Cancelled IDs neither underflow nor disturb an active finger.
        assert!(plain(&mut t, 99, Ended, p(0.0, 0.0), 2.5).is_empty());
        assert!(plain(&mut t, 99, TouchPhase::Cancelled, p(0.0, 0.0), 2.6).is_empty());
        plain(&mut t, 20, Started, p(50.0, 50.0), 3.0);
        assert!(plain(&mut t, 99, Ended, p(0.0, 0.0), 3.02).is_empty());
        let tap = plain(&mut t, 20, Ended, p(50.0, 50.0), 3.05);
        assert!(tap.iter().any(|a| matches!(a, Action::Down { .. })));
    }

    #[test]
    fn sub_microsecond_and_extreme_pans_never_enter_nan_fling_loop() {
        // Exact finite-input repro from #332: dt = 1e-40 previously produced vy = INF -> vy * 0 = NaN.
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(100.0, 100.0), 0.0);
        plain(&mut t, 1, Moved, p(100.0, 120.0), 0.0);
        plain(&mut t, 1, Moved, p(100.0, 140.0), 1e-40);
        let end = plain(&mut t, 1, Ended, p(100.0, 140.0), 1e-40);
        assert_eq!(end, vec![Action::Leave]);
        assert!(!t.flinging());
        assert_eq!(t.wake(1e-40), None);
        assert!(t.tick(1.0).is_empty());

        // Huge finite displacement over dt = 1e-5 where dy / dt overflows f32.
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(0.0, 0.0), 0.0);
        plain(&mut t, 1, Moved, p(0.0, 100.0), 0.0);
        plain(&mut t, 1, Moved, p(0.0, 1e36), 1e-5);
        let end = plain(&mut t, 1, Ended, p(0.0, 1e36), 1e-5);
        assert_eq!(end, vec![Action::Leave]);
        assert!(!t.flinging());
        assert_eq!(t.wake(1e-5), None);

        // Two finite components whose hypot overflows f32 to INFINITY.
        let mut t = Panel::default();
        plain(&mut t, 1, Started, p(0.0, 0.0), 0.0);
        plain(&mut t, 1, Moved, p(20.0, 20.0), 0.0);
        plain(&mut t, 1, Moved, p(3e33, 3e33), 1e-5);
        let end = plain(&mut t, 1, Ended, p(3e33, 3e33), 1e-5);
        assert_eq!(end, vec![Action::Leave]);
        assert!(!t.flinging());
        assert_eq!(t.wake(1e-5), None);
    }

    #[test]
    fn non_finite_inputs_are_rejected_and_corrupt_fling_settles_to_idle() {
        let mut t = Panel::default();
        for (at, now) in [
            (p(f32::NAN, 0.0), 0.0),
            (p(0.0, f32::INFINITY), 0.0),
            (p(0.0, f32::NEG_INFINITY), 0.0),
            (p(10.0, 10.0), f64::NAN),
            (p(10.0, 10.0), f64::INFINITY),
            (p(10.0, 10.0), f64::NEG_INFINITY),
        ] {
            let actions = t.touch(1, Started, at, now, |_| {
                panic!("drags must not be queried for non-finite input")
            });
            assert!(actions.is_empty());
        }
        assert!(t.tick(f64::NAN).is_empty());
        assert!(t.tick(f64::INFINITY).is_empty());
        assert_eq!(t.wake(f64::NAN), None);
        assert_eq!(t.wake(f64::INFINITY), None);

        // Defense in depth: even if Mode::Fling held non-finite velocity, wake() stays idle and
        // tick() immediately exits to Mode::Idle.
        t.mode = Mode::Fling {
            at: p(0.0, 0.0),
            vx: 0.0,
            vy: f32::NAN,
            last: 0.0,
        };
        assert_eq!(t.wake(0.1), None);
        assert_eq!(t.tick(0.1), vec![Action::Leave]);
        assert!(!t.flinging());
        assert_eq!(t.wake(0.2), None);
    }
}
