//! Pinch, rotate and smart zoom: what the trackpad of a Mac gives the window library, and what
//! two fingers on a touch screen (or a page) make of their positions.
//!
//! A gesture comes to the scene as a `Begin`, any number of `Update`s that each say the change
//! since the one before, and an `End`. A pinch says by what factor it grew (`scale`: 1.1 is a
//! tenth larger, spread fingers; below 1 is smaller), a rotation by how many degrees it turned
//! clockwise on the screen (`rotation`). Both are changes of this step, so a handler that
//! multiplies and adds them up follows the fingers however the steps are cut.

use weft_base::Point;
use winit::event::TouchPhase;

/// What a gesture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GestureKind {
    /// Two fingers moving apart or together.
    Pinch,
    /// Two fingers turning about each other.
    Rotate,
    /// The double tap with two fingers of a Mac's trackpad: zoom in on what is under the pointer,
    /// or back out. A single event: its phase is `End`.
    SmartZoom,
}

/// Which part of a gesture an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GesturePhase {
    /// The gesture has just started.
    Begin,
    /// The gesture is in progress with an incremental change.
    Update,
    /// The gesture has finished or was cancelled.
    End,
}

/// A step of a gesture, at a place in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GestureEvent {
    /// Kind of gesture represented by this event.
    pub kind: GestureKind,
    /// Lifecycle phase of the gesture.
    pub phase: GesturePhase,
    /// The pointer (for a trackpad) or the middle between the fingers, in logical px from the
    /// window's top left.
    pub at: Point,
    /// For a pinch: the factor of this step, 1 for no change. 1 for the others.
    pub scale: f32,
    /// For a rotation: the degrees of this step, clockwise on the screen. 0 for the others.
    pub rotation: f32,
}

impl GestureEvent {
    /// Creates a pinch gesture event at `at` with step factor `scale`.
    pub fn pinch(phase: GesturePhase, at: Point, scale: f32) -> GestureEvent {
        GestureEvent {
            kind: GestureKind::Pinch,
            phase,
            at,
            scale,
            rotation: 0.0,
        }
    }

    /// Creates a rotation gesture event at `at` with clockwise step `degrees`.
    pub fn rotate(phase: GesturePhase, at: Point, degrees: f32) -> GestureEvent {
        GestureEvent {
            kind: GestureKind::Rotate,
            phase,
            at,
            scale: 1.0,
            rotation: degrees,
        }
    }

    /// Creates a smart-zoom gesture event at `at`.
    pub fn smart_zoom(at: Point) -> GestureEvent {
        GestureEvent {
            kind: GestureKind::SmartZoom,
            phase: GesturePhase::End,
            at,
            scale: 1.0,
            rotation: 0.0,
        }
    }
}

/// The phase a window library names, as the part of a gesture it is; `None` for a step that is
/// not one.
pub(crate) fn phase(p: TouchPhase) -> GesturePhase {
    match p {
        TouchPhase::Started => GesturePhase::Begin,
        TouchPhase::Moved => GesturePhase::Update,
        TouchPhase::Ended | TouchPhase::Cancelled => GesturePhase::End,
    }
}

fn is_finite_point(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

/// The pinch of a Mac trackpad: its magnification is the fraction the size grew by.
pub(crate) fn trackpad_pinch(delta: f64, p: TouchPhase, at: Point) -> Option<GestureEvent> {
    if !delta.is_finite() || !is_finite_point(at) {
        return None;
    }
    let step = if p == TouchPhase::Moved || p == TouchPhase::Started {
        let raw = (1.0 + delta) as f32;
        if !raw.is_finite() {
            return None;
        }
        raw.max(0.01)
    } else {
        1.0
    };
    (step.is_finite() && step > 0.0).then(|| GestureEvent::pinch(phase(p), at, step))
}

/// The rotation of a Mac trackpad: degrees, counterclockwise when positive, which the screen
/// counts the other way.
pub(crate) fn trackpad_rotation(delta: f32, p: TouchPhase, at: Point) -> Option<GestureEvent> {
    if !delta.is_finite() || !is_finite_point(at) {
        return None;
    }
    let step = if p == TouchPhase::Moved || p == TouchPhase::Started {
        -delta
    } else {
        0.0
    };
    step.is_finite()
        .then(|| GestureEvent::rotate(phase(p), at, step))
}

/// The fingers on a touch screen: the first two make a pinch and a rotation, the way they
/// move apart, together and about each other.
#[derive(Default)]
pub(crate) struct Touches {
    points: Vec<(u64, Point)>,
    /// A gesture is going: the distance between the two fingers and the angle of the line
    /// through them (degrees, clockwise on the screen) as of the last step, and the middle.
    held: Option<(f32, f32, Point)>,
}

fn between(a: Point, b: Point) -> Option<(f32, f32, Point)> {
    let dx = f64::from(b.x) - f64::from(a.x);
    let dy = f64::from(b.y) - f64::from(a.y);
    let d = dx.hypot(dy) as f32;
    let angle = dy.atan2(dx).to_degrees() as f32;
    let mid = Point::new(
        (f64::from(a.x) * 0.5 + f64::from(b.x) * 0.5) as f32,
        (f64::from(a.y) * 0.5 + f64::from(b.y) * 0.5) as f32,
    );
    (d.is_finite() && angle.is_finite() && is_finite_point(mid)).then_some((d, angle, mid))
}

/// An angle taken to the way round that is shorter: -180 to 180.
fn short(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    let r = (f64::from(a) + 180.0).rem_euclid(360.0) - 180.0;
    let r = if r == -180.0 && a > 0.0 { 180.0 } else { r };
    r as f32
}

impl Touches {
    /// Whether no fingers are currently tracked.
    pub(crate) fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// A finger `id` did `phase` at `at`. What the pair of fingers did, if they are the first two.
    pub(crate) fn touch(&mut self, id: u64, phase: TouchPhase, at: Point) -> Vec<GestureEvent> {
        if !is_finite_point(at) {
            return Vec::new();
        }
        match phase {
            TouchPhase::Started => {
                if !self.points.iter().any(|&(k, _)| k == id) {
                    self.points.push((id, at));
                }
                if self.points.len() == 2 && self.held.is_none() {
                    let Some((d, a, mid)) = between(self.points[0].1, self.points[1].1) else {
                        return Vec::new();
                    };
                    self.held = Some((d, a, mid));
                    return vec![
                        GestureEvent::pinch(GesturePhase::Begin, mid, 1.0),
                        GestureEvent::rotate(GesturePhase::Begin, mid, 0.0),
                    ];
                }
                Vec::new()
            }
            TouchPhase::Moved => {
                let Some(slot) = self.points.iter().position(|&(k, _)| k == id) else {
                    return Vec::new();
                };
                self.points[slot].1 = at;
                let (Some((d0, a0, _)), true) = (self.held, slot < 2) else {
                    return Vec::new();
                };
                let Some((d, a, mid)) = between(self.points[0].1, self.points[1].1) else {
                    return Vec::new();
                };
                self.held = Some((d, a, mid));
                let scale = if d0 > 1e-6 && d.is_finite() && (d / d0).is_finite() {
                    d / d0
                } else {
                    1.0
                };
                vec![
                    GestureEvent::pinch(GesturePhase::Update, mid, scale),
                    GestureEvent::rotate(GesturePhase::Update, mid, short(a - a0)),
                ]
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(slot) = self.points.iter().position(|&(k, _)| k == id) else {
                    return Vec::new();
                };
                self.points.remove(slot);
                match self.held {
                    // One of the two fingers left: the gesture is over where it was.
                    Some((_, _, mid)) if slot < 2 => {
                        self.held = None;
                        vec![
                            GestureEvent::pinch(GesturePhase::End, mid, 1.0),
                            GestureEvent::rotate(GesturePhase::End, mid, 0.0),
                        ]
                    }
                    _ => Vec::new(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn two_fingers_moving_apart_pinch_out_by_the_ratio_of_their_distances() {
        let mut t = Touches::default();
        assert!(t.touch(1, TouchPhase::Started, p(100.0, 100.0)).is_empty());
        let begin = t.touch(2, TouchPhase::Started, p(200.0, 100.0));
        assert_eq!(begin.len(), 2);
        assert_eq!(begin[0].phase, GesturePhase::Begin);
        assert_eq!(begin[0].at, p(150.0, 100.0));
        // The second finger goes from 100 px to 150 px away.
        let step = t.touch(2, TouchPhase::Moved, p(250.0, 100.0));
        assert_eq!(step[0].kind, GestureKind::Pinch);
        assert!((step[0].scale - 1.5).abs() < 1e-5);
        assert!(
            step[1].rotation.abs() < 1e-4,
            "a pinch along a line turns nothing"
        );
        // Steps multiply: back to 100 px is a factor of 2/3.
        let back = t.touch(2, TouchPhase::Moved, p(200.0, 100.0));
        assert!((back[0].scale - 100.0 / 150.0).abs() < 1e-5);
    }

    #[test]
    fn fingers_turning_clockwise_on_the_screen_rotate_by_positive_degrees() {
        let mut t = Touches::default();
        t.touch(1, TouchPhase::Started, p(100.0, 100.0));
        t.touch(2, TouchPhase::Started, p(200.0, 100.0));
        // The right finger goes down: the line between them turns clockwise (y is down).
        let step = t.touch(2, TouchPhase::Moved, p(200.0, 200.0));
        let turn = step.iter().find(|e| e.kind == GestureKind::Rotate).unwrap();
        assert!((turn.rotation - 45.0).abs() < 1e-3, "{}", turn.rotation);
        // Across the half turn it goes the short way: from 170 to -170 degrees is 20 more.
        let mut t = Touches::default();
        t.touch(1, TouchPhase::Started, p(0.0, 0.0));
        t.touch(2, TouchPhase::Started, p(-100.0, 17.6327));
        let step = t.touch(2, TouchPhase::Moved, p(-100.0, -17.6327));
        let turn = step.iter().find(|e| e.kind == GestureKind::Rotate).unwrap();
        assert!((turn.rotation - 20.0).abs() < 0.05, "{}", turn.rotation);
    }

    #[test]
    fn a_gesture_ends_when_one_of_its_two_fingers_leaves_and_a_third_does_nothing() {
        let mut t = Touches::default();
        t.touch(1, TouchPhase::Started, p(0.0, 0.0));
        t.touch(2, TouchPhase::Started, p(10.0, 0.0));
        assert!(t.touch(3, TouchPhase::Started, p(50.0, 50.0)).is_empty());
        assert!(t.touch(3, TouchPhase::Moved, p(60.0, 60.0)).is_empty());
        assert!(t.touch(3, TouchPhase::Ended, p(60.0, 60.0)).is_empty());
        let end = t.touch(1, TouchPhase::Ended, p(0.0, 0.0));
        assert_eq!(end.len(), 2);
        assert!(end.iter().all(|e| e.phase == GesturePhase::End));
        // The finger that is left moves nothing; a new one begins a new gesture.
        assert!(t.touch(2, TouchPhase::Moved, p(30.0, 0.0)).is_empty());
        let again = t.touch(4, TouchPhase::Started, p(40.0, 0.0));
        assert_eq!(again[0].phase, GesturePhase::Begin);
    }

    #[test]
    fn a_trackpad_says_the_fraction_it_grew_by_and_the_other_way_round_for_turning() {
        let e = trackpad_pinch(0.25, TouchPhase::Moved, p(1.0, 2.0)).unwrap();
        assert_eq!((e.phase, e.scale), (GesturePhase::Update, 1.25));
        let e = trackpad_pinch(-0.5, TouchPhase::Moved, p(0.0, 0.0)).unwrap();
        assert_eq!(e.scale, 0.5);
        let e = trackpad_pinch(0.3, TouchPhase::Ended, p(0.0, 0.0)).unwrap();
        assert_eq!((e.phase, e.scale), (GesturePhase::End, 1.0));
        assert!(trackpad_pinch(f64::NAN, TouchPhase::Moved, p(0.0, 0.0)).is_none());
        // Counterclockwise is positive for the trackpad, clockwise for the screen.
        let e = trackpad_rotation(10.0, TouchPhase::Moved, p(0.0, 0.0)).unwrap();
        assert_eq!(e.rotation, -10.0);
    }

    #[test]
    fn short_terminates_for_non_finite_and_huge_angles() {
        assert_eq!(short(0.0), 0.0);
        assert_eq!(short(180.0), 180.0);
        assert_eq!(short(-180.0), -180.0);
        assert!((short(190.0) - (-170.0)).abs() < 1e-5);
        assert!((short(-190.0) - 170.0).abs() < 1e-5);
        assert_eq!(short(f32::INFINITY), 0.0);
        assert_eq!(short(f32::NEG_INFINITY), 0.0);
        assert_eq!(short(f32::NAN), 0.0);
        for huge in [1e30_f32, -1e30_f32, f32::MAX, f32::MIN] {
            let r = short(huge);
            assert!(
                r.is_finite() && (-180.0..=180.0).contains(&r),
                "short({huge}) = {r}"
            );
        }
    }

    #[test]
    fn touches_guards_tiny_initial_distance_and_non_finite_points() {
        let mut t = Touches::default();
        assert!(t.touch(1, TouchPhase::Started, p(0.0, 0.0)).is_empty());
        let begin = t.touch(2, TouchPhase::Started, p(1e-40, 0.0));
        assert_eq!(begin.len(), 2);
        let step = t.touch(2, TouchPhase::Moved, p(100.0, 0.0));
        assert_eq!(step.len(), 2);
        for ev in &step {
            assert!(ev.at.x.is_finite() && ev.at.y.is_finite());
            assert!(ev.scale.is_finite());
            assert!(ev.rotation.is_finite());
        }
        assert_eq!(step[0].scale, 1.0);

        // Non-finite points are ignored without poisoning the active gesture.
        assert!(t.touch(2, TouchPhase::Moved, p(f32::NAN, 10.0)).is_empty());
        assert!(
            t.touch(3, TouchPhase::Started, p(f32::INFINITY, 0.0))
                .is_empty()
        );
        let end = t.touch(2, TouchPhase::Ended, p(100.0, 0.0));
        assert_eq!(end.len(), 2);
        for ev in &end {
            assert!(ev.at.x.is_finite() && ev.at.y.is_finite());
            assert!(ev.scale.is_finite() && ev.rotation.is_finite());
        }

        // Extreme finite coordinates whose separation overflows f32 never emit non-finite events.
        let mut extreme = Touches::default();
        extreme.touch(1, TouchPhase::Started, p(-f32::MAX, 0.0));
        let evs = extreme.touch(2, TouchPhase::Started, p(f32::MAX, 0.0));
        for ev in &evs {
            assert!(ev.at.x.is_finite() && ev.at.y.is_finite());
            assert!(ev.scale.is_finite() && ev.rotation.is_finite());
        }
    }

    #[test]
    fn trackpad_pinch_and_rotation_reject_overflow_and_non_finite_inputs() {
        assert!(trackpad_pinch(1e300_f64, TouchPhase::Moved, p(0.0, 0.0)).is_none());
        assert!(trackpad_pinch(-1e300_f64, TouchPhase::Moved, p(0.0, 0.0)).is_none());
        assert!(trackpad_pinch(f64::INFINITY, TouchPhase::Moved, p(0.0, 0.0)).is_none());
        assert!(trackpad_pinch(f64::NEG_INFINITY, TouchPhase::Moved, p(0.0, 0.0)).is_none());
        assert!(trackpad_pinch(0.1, TouchPhase::Moved, p(f32::NAN, 0.0)).is_none());
        assert!(trackpad_rotation(f32::NAN, TouchPhase::Moved, p(0.0, 0.0)).is_none());
        assert!(trackpad_rotation(f32::INFINITY, TouchPhase::Moved, p(0.0, 0.0)).is_none());
        assert!(trackpad_rotation(5.0, TouchPhase::Moved, p(0.0, f32::INFINITY)).is_none());
    }
}
