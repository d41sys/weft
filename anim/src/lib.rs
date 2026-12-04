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
            let duration = spring_duration(response, damping);
            if duration <= 0.0 {
                return 1.0;
            }
            let (omega, zeta) = spring_params(response, damping);
            let (d, _) = spring_state(-1.0, 0.0, omega, zeta, f64::from(t) * f64::from(duration));
            (1.0 + d) as f32
        }
    }
}

/// `cubic-bezier(x1, y1, x2, y2)` with implicit endpoints (0,0) and (1,1).
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let x1 = f64::from(x1.clamp(0.0, 1.0));
    let x2 = f64::from(x2.clamp(0.0, 1.0));
    let (y1, y2) = (f64::from(y1), f64::from(y2));
    let x = f64::from(t);

    // B(s) = ((a s + b) s + c) s
    let coeffs = |p1: f64, p2: f64| (1.0 + 3.0 * p1 - 3.0 * p2, 3.0 * p2 - 6.0 * p1, 3.0 * p1);
    let (ax, bx, cx) = coeffs(x1, x2);
    let (ay, by, cy) = coeffs(y1, y2);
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
    (((ay * s + by) * s + cy) * s) as f32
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
fn spring_params(response: f32, damping: f32) -> (f64, f64) {
    let omega = std::f64::consts::TAU / f64::from(response);
    let zeta = if damping.is_nan() {
        1.0
    } else {
        f64::from(damping).max(0.0)
    };
    (omega, zeta)
}

/// Closed-form damped oscillator: displacement `d0` from the target with
/// velocity `v0`, advanced `t` seconds. Returns (displacement, velocity).
fn spring_state(d0: f64, v0: f64, omega: f64, zeta: f64, t: f64) -> (f64, f64) {
    if (zeta - 1.0).abs() < 1e-4 {
        // Critically damped.
        let e = (-omega * t).exp();
        let c = v0 + omega * d0;
        (e * (d0 + c * t), e * (c - omega * (d0 + c * t)))
    } else if zeta < 1.0 {
        let a = zeta * omega;
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        let b = (v0 + a * d0) / wd;
        let e = (-a * t).exp();
        let (s, c) = (wd * t).sin_cos();
        (
            e * (d0 * c + b * s),
            e * ((b * wd - a * d0) * c - (d0 * wd + a * b) * s),
        )
    } else {
        let q = omega * (zeta * zeta - 1.0).sqrt();
        let r1 = -zeta * omega + q;
        let r2 = -zeta * omega - q;
        let c1 = (v0 - r2 * d0) / (r1 - r2);
        let c2 = d0 - c1;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }
}

/// Seconds until a spring from 0 to 1 stays within 0.1 % of 1 (and its
/// velocity is negligible). Transitions with spring easing use this as their duration.
pub fn spring_duration(response: f32, damping: f32) -> f32 {
    if response.is_nan() || response <= 0.0 || !response.is_finite() {
        return 0.0;
    }
    let (omega, zeta) = spring_params(response, damping);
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
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        if self.response.is_nan() || self.response <= 0.0 {
            self.snap(self.target);
            return;
        }
        let (omega, zeta) = spring_params(self.response, self.damping);
        let target = f64::from(self.target);
        let (d, v) = spring_state(
            f64::from(self.value) - target,
            f64::from(self.velocity),
            omega,
            zeta,
            f64::from(dt),
        );
        self.value = (target + d) as f32;
        self.velocity = v as f32;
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
