//! weft-anim: timing functions and springs.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file.

#![forbid(unsafe_code)]

use weft_base::{Easing, StepPosition};

/// Position tolerance that counts as settled for `spring_duration`.
const SETTLE_POSITION: f64 = 0.001;
/// Velocity (units per second) that counts as still for `spring_duration`.
const SETTLE_VELOCITY: f64 = 0.01;
/// Longest duration `spring_duration` reports (undamped springs never settle).
const MAX_SPRING_SECONDS: f64 = 10.0;

/// Progress curve value for `t` in 0..=1 (`t` is clamped). Cubic Béziers are
/// solved for x (Newton, then bisection); `Spring` uses the analytic damped
/// step response over `spring_duration`, so it may overshoot past 1.
pub fn ease(easing: &Easing, t: f32) -> f32 {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    match *easing {
        Easing::Linear => t,
        Easing::CubicBezier(x1, y1, x2, y2) => cubic_bezier(x1, y1, x2, y2, t),
        Easing::Steps { count, jump } => steps(count, jump, t),
        Easing::Spring { response, damping } => {
            if t >= 1.0 {
                return 1.0;
            }
            let Some((omega, zeta)) = spring_params(response, damping) else {
                return 1.0;
            };
            let duration = spring_duration(response, damping);
            if !duration.is_finite() || duration <= 0.0 {
                return 1.0;
            }
            let (d, _) = spring_state(-1.0, 0.0, omega, zeta, f64::from(t) * f64::from(duration));
            let out = (1.0 + d) as f32;
            if out.is_finite() { out } else { 1.0 }
        }
    }
}

/// `cubic-bezier(x1, y1, x2, y2)` with implicit endpoints (0,0) and (1,1).
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t.is_nan() || t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    if !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite() {
        return t;
    }
    let x1 = f64::from(x1.clamp(0.0, 1.0));
    let x2 = f64::from(x2.clamp(0.0, 1.0));
    let (y1, y2) = (f64::from(y1), f64::from(y2));
    let x = f64::from(t);

    // B(s) = ((a s + b) s + c) s
    let coeffs = |p1: f64, p2: f64| (1.0 + 3.0 * p1 - 3.0 * p2, 3.0 * p2 - 6.0 * p1, 3.0 * p1);
    let (ax, bx, cx) = coeffs(x1, x2);
    let sample_x = |s: f64| ((ax * s + bx) * s + cx) * s;
    let slope_x = |s: f64| (3.0 * ax * s + 2.0 * bx) * s + cx;

    let mut s = x;
    let mut solved = false;
    for _ in 0..8 {
        let err = sample_x(s) - x;
        if err.abs() < 1e-7 {
            solved = true;
            break;
        }
        let slope = slope_x(s);
        if slope.abs() < 1e-6 {
            break;
        }
        s -= err / slope;
        if !(0.0..=1.0).contains(&s) {
            break;
        }
    }
    if !solved {
        let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
        s = x;
        for _ in 0..64 {
            let err = sample_x(s) - x;
            if err.abs() < 1e-7 {
                break;
            }
            if err > 0.0 {
                hi = s;
            } else {
                lo = s;
            }
            s = 0.5 * (lo + hi);
        }
    }
    let u = 1.0 - s;
    let res = (3.0 * u * u * s * y1 + 3.0 * u * s * s * y2 + s * s * s) as f32;
    if res.is_finite() { res } else { t }
}

/// `steps(count, jump)` per CSS Easing Functions Level 1 (output progress
/// for an input progress in 0..=1, no direction flag).
fn steps(count: u32, jump: StepPosition, t: f32) -> f32 {
    let count = i64::from(count.max(1));
    let jumps = match jump {
        StepPosition::Start | StepPosition::End => count,
        StepPosition::None => count - 1,
        StepPosition::Both => count + 1,
    };
    if jumps == 0 {
        // `steps(1, jump-none)` is invalid CSS; behave as a hard switch at the end.
        return if t >= 1.0 { 1.0 } else { 0.0 };
    }
    let mut current = (f64::from(t) * count as f64).floor() as i64;
    if matches!(jump, StepPosition::Start | StepPosition::Both) {
        current += 1;
    }
    (current.clamp(0, jumps) as f64 / jumps as f64) as f32
}

/// Natural frequency (rad/s) and damping ratio, sanitised.
/// Returns `None` when `response` is non-finite or `<= 0.0` (instant snap).
fn spring_params(response: f32, damping: f32) -> Option<(f64, f64)> {
    if !response.is_finite() || response <= 0.0 {
        return None;
    }
    let omega = std::f64::consts::TAU / f64::from(response);
    if !omega.is_finite() || omega <= 0.0 {
        return None;
    }
    let zeta = if !damping.is_finite() {
        1.0
    } else {
        f64::from(damping).max(0.0)
    };
    Some((omega, zeta))
}

/// Closed-form damped oscillator: displacement `d0` from the target with
/// velocity `v0`, advanced `t` seconds. Returns (displacement, velocity).
fn spring_state(d0: f64, v0: f64, omega: f64, zeta: f64, t: f64) -> (f64, f64) {
    if (zeta - 1.0).abs() < 1e-4 {
        // Critically damped.
        let e = (-omega * t).exp();
        if e == 0.0 {
            return (0.0, 0.0);
        }
        let c = v0 + omega * d0;
        (e * (d0 + c * t), e * (c - omega * (d0 + c * t)))
    } else if zeta < 1.0 {
        let a = zeta * omega;
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        if !wd.is_finite() || wd <= 0.0 {
            return (0.0, 0.0);
        }
        let e = (-a * t).exp();
        if e == 0.0 {
            return (0.0, 0.0);
        }
        let b = (v0 + a * d0) / wd;
        let (s, c) = (wd * t).sin_cos();
        (
            e * (d0 * c + b * s),
            e * ((b * wd - a * d0) * c - (d0 * wd + a * b) * s),
        )
    } else {
        // Cancellation-free roots: r1 * r2 = omega^2, r1 + r2 = -2 * zeta * omega.
        let s = zeta + (zeta * zeta - 1.0).sqrt();
        let r2 = -omega * s;
        let r1 = -omega / s;
        let denom = r1 - r2;
        if !denom.is_finite() || denom == 0.0 {
            return (0.0, 0.0);
        }
        let c1 = (v0 - r2 * d0) / denom;
        let c2 = (r1 * d0 - v0) / denom;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        let p1 = if e1 == 0.0 { 0.0 } else { c1 * e1 };
        let p2 = if e2 == 0.0 { 0.0 } else { c2 * e2 };
        let v1 = if e1 == 0.0 { 0.0 } else { c1 * r1 * e1 };
        let v2 = if e2 == 0.0 { 0.0 } else { c2 * r2 * e2 };
        (p1 + p2, v1 + v2)
    }
}

/// Seconds until a spring from 0 to 1 stays within 0.1 % of 1 (and its
/// velocity is negligible). Transitions with spring easing use this as their duration.
pub fn spring_duration(response: f32, damping: f32) -> f32 {
    let Some((omega, zeta)) = spring_params(response, damping) else {
        return 0.0;
    };
    let response = f64::from(response);
    // Sample finely enough to resolve each oscillation; stop once the
    // spring has stayed settled for a full period (the envelope only decays).
    let dt = (response / 64.0).max(MAX_SPRING_SECONDS / 20_000.0);
    let mut last_unsettled = 0.0;
    let mut t = 0.0;
    while t < MAX_SPRING_SECONDS {
        t += dt;
        let (d, v) = spring_state(-1.0, 0.0, omega, zeta, t);
        if d.abs() >= SETTLE_POSITION || v.abs() >= SETTLE_VELOCITY {
            last_unsettled = t;
        } else if t - last_unsettled >= response {
            break;
        }
    }
    (last_unsettled + dt).min(MAX_SPRING_SECONDS) as f32
}

/// A one-dimensional spring stepped by real time (for values the app drives
/// directly, such as a dragged sheet snapping back).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Current position.
    pub value: f32,
    /// Current velocity (units per second).
    pub velocity: f32,
    /// Target position the spring pulls toward.
    pub target: f32,
    /// Period in seconds (SwiftUI's `response`).
    pub response: f32,
    /// Damping ratio; 1 = critical, < 1 bounces.
    pub damping: f32,
}

/// Converts perceptual SwiftUI-style `(duration, bounce)` spring parameters into
/// `(response, damping_ratio)` for [`Spring`] and [`Easing::Spring`].
///
/// `duration` is the perceptual response period in seconds; `bounce` in `-1.0..=0.95`
/// controls overshoot (`0.0` = critically damped, `> 0.0` = bouncy, `< 0.0` = overdamped).
pub fn spring_from_duration_bounce(duration: f32, bounce: f32) -> (f32, f32) {
    let response = if duration.is_nan() || !duration.is_finite() {
        0.0
    } else {
        duration.max(0.0)
    };
    let bounce = if bounce.is_nan() {
        0.0
    } else {
        bounce.clamp(-1.0, 0.95)
    };
    let damping_ratio = (1.0 - bounce).max(0.05);
    (response, damping_ratio)
}

impl Spring {
    /// Creates a spring at rest at `value` with the given `response` and `damping`.
    pub fn new(value: f32, response: f32, damping: f32) -> Spring {
        Spring {
            value,
            velocity: 0.0,
            target: value,
            response,
            damping,
        }
    }

    /// Creates an analytic spring at rest at `value` using perceptual `(duration, bounce)`
    /// parameters (`bounce = 0.0` is critically damped, `> 0.0` bounces, `< 0.0` is overdamped).
    pub fn with_duration_bounce(value: f32, duration: f32, bounce: f32) -> Spring {
        let (response, damping) = spring_from_duration_bounce(duration, bounce);
        Spring::new(value, response, damping)
    }

    /// Moves the target; velocity is kept so a retarget stays smooth.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Jumps to `value` at rest.
    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    /// Advances by `dt` seconds (stable for any dt: sub-steps or closed form).
    pub fn step(&mut self, dt: f32) {
        if !self.target.is_finite() {
            let fallback = if self.value.is_finite() {
                self.value
            } else {
                0.0
            };
            self.snap(fallback);
            return;
        }
        if !self.value.is_finite() {
            self.snap(self.target);
            return;
        }
        if !self.velocity.is_finite() {
            self.velocity = 0.0;
        }
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        if !dt.is_finite() {
            self.snap(self.target);
            return;
        }
        let Some((omega, zeta)) = spring_params(self.response, self.damping) else {
            self.snap(self.target);
            return;
        };
        let target = f64::from(self.target);
        let (d, v) = spring_state(
            f64::from(self.value) - target,
            f64::from(self.velocity),
            omega,
            zeta,
            f64::from(dt),
        );
        let next_value = (target + d) as f32;
        let next_velocity = v as f32;
        if !next_value.is_finite() || !next_velocity.is_finite() {
            self.snap(self.target);
            return;
        }
        self.value = next_value;
        self.velocity = next_velocity;
        if self.is_settled(SETTLE_POSITION as f32) {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }

    /// Within `epsilon` of the target and nearly still (speed below
    /// `10 * epsilon` per second). `step` snaps settled springs to the target
    /// so idle frames stop.
    pub fn is_settled(&self, epsilon: f32) -> bool {
        (self.value - self.target).abs() <= epsilon && self.velocity.abs() <= epsilon * 10.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perceptual_duration_bounce_springs_behave_analytically() {
        // Critically damped (bounce == 0.0): reaches target smoothly with no overshoot.
        let mut smooth = Spring::with_duration_bounce(0.0, 0.35, 0.0);
        smooth.set_target(1.0);
        let mut max_smooth = 0.0f32;
        for _ in 0..180 {
            smooth.step(1.0 / 120.0);
            max_smooth = max_smooth.max(smooth.value);
        }
        assert!((smooth.value - 1.0).abs() < 1e-3);
        assert!(max_smooth <= 1.001, "unexpected overshoot: {max_smooth}");

        // Underdamped (bounce > 0.0): overshoots past 1.0 then settles at 1.0.
        let mut bouncy = Spring::with_duration_bounce(0.0, 0.35, 0.35);
        bouncy.set_target(1.0);
        let mut max_bouncy = 0.0f32;
        for _ in 0..240 {
            bouncy.step(1.0 / 120.0);
            max_bouncy = max_bouncy.max(bouncy.value);
        }
        assert!(max_bouncy > 1.05, "expected overshoot: {max_bouncy}");
        assert!((bouncy.value - 1.0).abs() < 1e-3);

        // Overdamped (bounce < 0.0): approaches monotonically without overshoot.
        let mut gentle = Spring::with_duration_bounce(0.0, 0.35, -0.35);
        gentle.set_target(1.0);
        let mut max_gentle = 0.0f32;
        for _ in 0..360 {
            gentle.step(1.0 / 120.0);
            max_gentle = max_gentle.max(gentle.value);
        }
        assert!((gentle.value - 1.0).abs() < 1e-3);
        assert!(max_gentle <= 1.001, "unexpected overshoot: {max_gentle}");
    }

    #[test]
    fn cubic_bezier_sanitizes_non_finite_control_points() {
        let bad_cases = [
            (f32::NAN, 0.0, 1.0, 1.0),
            (0.0, 0.0, f32::NAN, 1.0),
            (0.0, f32::NAN, 1.0, 1.0),
            (0.0, 0.0, 1.0, f32::NAN),
            (0.25, f32::INFINITY, 0.75, 1.0),
            (0.25, f32::NEG_INFINITY, 0.75, 1.0),
            (0.25, 0.0, 0.75, f32::INFINITY),
            (0.25, 0.0, 0.75, f32::NEG_INFINITY),
            (f32::INFINITY, 0.0, f32::NEG_INFINITY, 1.0),
            (f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN),
        ];

        for (x1, y1, x2, y2) in bad_cases {
            let easing = Easing::CubicBezier(x1, y1, x2, y2);
            assert_eq!(ease(&easing, 0.0), 0.0);
            assert_eq!(ease(&easing, 1.0), 1.0);
            for t in [0.25_f32, 0.5, 0.75] {
                let y = ease(&easing, t);
                assert!(
                    y.is_finite(),
                    "non-finite output {y} for cubic_bezier({x1}, {y1}, {x2}, {y2}) at t={t}"
                );
                assert!(
                    (y - t).abs() < 1e-6,
                    "expected linear fallback {t}, got {y} for ({x1}, {y1}, {x2}, {y2})"
                );
            }
        }

        // Valid finite overshoot curve still evaluates properly.
        let overshoot = Easing::CubicBezier(0.34, 1.56, 0.64, 1.0);
        let mid = ease(&overshoot, 0.5);
        assert!(mid.is_finite() && mid > 0.7 && mid < 1.2, "mid={mid}");
    }

    #[test]
    fn ease_sanitizes_non_finite_t() {
        let easings = [
            Easing::Linear,
            Easing::CubicBezier(0.25, 0.1, 0.25, 1.0),
            Easing::Steps {
                count: 4,
                jump: StepPosition::End,
            },
            Easing::Spring {
                response: 0.35,
                damping: 1.0,
            },
        ];

        for easing in &easings {
            for t in [f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
                let y = ease(easing, t);
                assert!(y.is_finite(), "non-finite ease({easing:?}, {t}) = {y}");
            }
            assert_eq!(ease(easing, f32::INFINITY), 1.0);
            assert_eq!(ease(easing, f32::NEG_INFINITY), 0.0);
            assert_eq!(ease(easing, f32::NAN), 0.0);
        }
    }

    #[test]
    fn spring_sanitizes_non_finite_damping_and_response() {
        // Non-finite damping falls back to critically damped (never NaN/Inf).
        for damping in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            let dur = spring_duration(0.35, damping);
            assert!(
                dur.is_finite() && dur > 0.0,
                "spring_duration(0.35, {damping}) = {dur}"
            );

            let y = ease(
                &Easing::Spring {
                    response: 0.35,
                    damping,
                },
                0.5,
            );
            assert!(
                y.is_finite() && y > 0.0 && y < 1.1,
                "ease(Spring(0.35, {damping}), 0.5) = {y}"
            );

            let mut s = Spring::new(0.0, 0.35, damping);
            s.set_target(1.0);
            for _ in 0..180 {
                s.step(1.0 / 120.0);
                assert!(s.value.is_finite() && s.velocity.is_finite());
            }
            assert!(s.is_settled(SETTLE_POSITION as f32));
            assert_eq!(s.value, 1.0);
            assert_eq!(s.velocity, 0.0);
        }

        // Non-finite or non-positive response snaps cleanly to target.
        for response in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 0.0, -0.35] {
            assert_eq!(spring_duration(response, 1.0), 0.0);
            assert_eq!(
                ease(
                    &Easing::Spring {
                        response,
                        damping: 1.0
                    },
                    0.5
                ),
                1.0
            );

            let mut s = Spring::new(0.0, response, 1.0);
            s.set_target(42.0);
            s.step(1.0 / 60.0);
            assert_eq!(s.value, 42.0);
            assert_eq!(s.velocity, 0.0);
            assert!(s.is_settled(SETTLE_POSITION as f32));
        }
    }

    #[test]
    fn spring_step_guards_non_finite_dt_and_state() {
        // Non-positive or NaN dt does not mutate finite state.
        for dt in [f32::NAN, 0.0, -1.0, f32::NEG_INFINITY] {
            let mut s = Spring::new(0.25, 0.35, 1.0);
            s.velocity = 2.5;
            s.set_target(1.0);
            s.step(dt);
            assert_eq!(s.value, 0.25);
            assert_eq!(s.velocity, 2.5);
            assert_eq!(s.target, 1.0);
        }

        // Infinite dt snaps cleanly to target across all damping regimes.
        for damping in [0.0, 0.5, 1.0, 2.0, 1e8, f32::INFINITY] {
            let mut s = Spring::new(0.0, 0.35, damping);
            s.velocity = 10.0;
            s.set_target(7.0);
            s.step(f32::INFINITY);
            assert_eq!(s.value, 7.0, "damping={damping}");
            assert_eq!(s.velocity, 0.0, "damping={damping}");
            assert!(s.is_settled(SETTLE_POSITION as f32));
        }

        // Non-finite value with finite target snaps to target.
        for bad_val in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut s = Spring::new(bad_val, 0.35, 1.0);
            s.set_target(3.0);
            s.step(1.0 / 60.0);
            assert_eq!(s.value, 3.0);
            assert_eq!(s.velocity, 0.0);
        }

        // Non-finite target with finite value snaps to value; both non-finite snaps to 0.0.
        for bad_target in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut s = Spring::new(5.0, 0.35, 1.0);
            s.set_target(bad_target);
            s.step(1.0 / 60.0);
            assert_eq!(s.value, 5.0);
            assert_eq!(s.target, 5.0);
            assert_eq!(s.velocity, 0.0);

            let mut both_bad = Spring::new(f32::NAN, 0.35, 1.0);
            both_bad.set_target(bad_target);
            both_bad.step(f32::NAN);
            assert_eq!(both_bad.value, 0.0);
            assert_eq!(both_bad.target, 0.0);
            assert_eq!(both_bad.velocity, 0.0);
        }

        // Non-finite velocity is cleared and never poisons value/velocity.
        for bad_vel in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut s = Spring::new(0.0, 0.35, 1.0);
            s.velocity = bad_vel;
            s.set_target(1.0);
            s.step(1.0 / 60.0);
            assert!(s.value.is_finite() && s.velocity.is_finite());

            let mut s_noop_dt = Spring::new(0.0, 0.35, 1.0);
            s_noop_dt.velocity = bad_vel;
            s_noop_dt.set_target(1.0);
            s_noop_dt.step(-1.0);
            assert!(s_noop_dt.value.is_finite() && s_noop_dt.velocity == 0.0);
        }
    }

    #[test]
    fn overdamped_high_damping_progresses_and_settles_without_cancellation_freeze() {
        // Intermediate step: damping = 1e8 must move cleanly toward 1.0.
        let mut partial = Spring::new(0.0, 0.35, 1e8);
        partial.set_target(1.0);
        partial.step(1e7);
        assert!(
            partial.value.is_finite() && partial.value > 0.5 && partial.value < 0.7,
            "expected decay ~0.5925 at dt=1e7, got {}",
            partial.value
        );
        assert!(partial.velocity.is_finite() && partial.velocity > 0.0);

        // Large step: Spring::new(0.0, 0.35, 1e8) stepped by 1e8 settles cleanly to 1.0.
        let mut settled = Spring::new(0.0, 0.35, 1e8);
        settled.set_target(1.0);
        settled.step(1e8);
        assert!(settled.value.is_finite() && settled.velocity.is_finite());
        assert_eq!(settled.value, 1.0);
        assert_eq!(settled.velocity, 0.0);
        assert!(settled.is_settled(SETTLE_POSITION as f32));

        // Easing::Spring at damping = 1e8 returns finite non-zero progression in (0, 1).
        let eased = ease(
            &Easing::Spring {
                response: 0.35,
                damping: 1e8,
            },
            0.5,
        );
        assert!(
            eased.is_finite() && eased > 0.0 && eased < 1.0,
            "expected finite progression in (0, 1), got {eased}"
        );

        // Extreme finite damping and response remain finite without overflow/NaN.
        let mut extreme = Spring::new(0.0, f32::MIN_POSITIVE, f32::MAX);
        extreme.set_target(1.0);
        extreme.step(1.0);
        assert!(extreme.value.is_finite() && extreme.velocity.is_finite());

        let (d, v) = spring_state(-1.0, 0.0, f64::MAX, 1e8, 1.0);
        assert!(d.is_finite() && v.is_finite());
    }
}
