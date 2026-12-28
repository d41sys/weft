//! The spinners that are bodies in three dimensions: a gyroscope, a globe, a cube, a coin, a
//! stack of layers and a planet. An element is turned in space by itself (`rotate_x`,
//! `rotate_y`), not with the ones round it, so each face is a part of its own, put where the
//! turned body has it and drawn from the farthest to the nearest.

use super::{Glides, at, turn, wave};
use std::f32::consts::{PI, TAU};
use weft::{Color, ColorExt, El, Path, Point, Rect, el, path};

/// `color` on a face that has `light` on it, 0 to 1. A colour near black has no darker side, so
/// it is lifted instead.
fn lit(color: Color, light: f32) -> Color {
    let (lo, hi) = if color.luminance() < 0.06 {
        (color.mix(Color::WHITE, 0.12), color.mix(Color::WHITE, 0.6))
    } else {
        (color.mix(Color::BLACK, 0.5), color.mix(Color::WHITE, 0.2))
    };
    lo.mix(hi, light.clamp(0.0, 1.0))
}

pub(super) fn gyro<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let sw = (s / 14.0).max(1.25);
    let core = s * 0.2;
    // Each ring turns about an axis of its own, none in time with another. Still, they stand
    // open at angles that show all three.
    let ring = |i: usize, size: f32, per_step: f32, still: f32| {
        let (deg, run) = turn(step, per_step);
        let deg = if step.is_some() { deg } else { still };
        let part = at(el(), (s - size) * 0.5, (s - size) * 0.5)
            .key(format!("{key}:gyro{i}:{run}"))
            .size(size, size)
            .radius(size * 0.5)
            .border(sw, color.with_alpha(1.0 - i as f32 * 0.25))
            .perspective(s * 4.0);
        let part = match i {
            0 => part.rotate_y(deg),
            1 => part.rotate_x(deg),
            _ => part.rotate(45.0).rotate_y(deg),
        };
        part.glide_on(step)
    };
    root.size(s, s)
        .child(ring(0, s, 10.8, 55.0))
        .child(ring(1, s * 0.78, 14.4, 60.0))
        .child(ring(2, s * 0.56, 18.0, 40.0))
        .child(
            at(el(), (s - core) * 0.5, (s - core) * 0.5)
                .size(core, core)
                .radius(core * 0.5)
                .fill(color),
        )
}

pub(super) fn globe<S>(root: El<S>, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// Steps of one turn, and the points on the ball.
    const TURN: u64 = 40;
    const DOTS: usize = 30;
    let dot = (s / 9.0).max(2.0);
    let r = (s - dot) * 0.5;
    let spin = step.map_or(0.0, |k| (k % TURN) as f32 / TURN as f32) * TAU;
    let (ts, tc) = 0.36_f32.sin_cos();
    root.size(s, s).children((0..DOTS).map(|i| {
        // Points spread evenly over a ball: equal steps down, a golden angle round.
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / DOTS as f32;
        let round = (1.0 - y * y).sqrt();
        let (sin, cos) = (i as f32 * 2.399_963 + spin).sin_cos();
        let (x, z) = (round * sin, round * cos);
        // The ball leans toward the eye.
        let (y, z) = (y * tc + z * ts, z * tc - y * ts);
        let near = 0.5 + 0.5 * z;
        at(el(), r, r)
            .size(dot, dot)
            .radius(dot * 0.5)
            .fill(color)
            .translate(x * r, y * r)
            .scale(0.4 + 0.6 * near)
            .opacity(0.12 + 0.88 * near * near)
            .glide_on(step)
    }))
}

pub(super) fn cube<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// How far the eye looks down on it, in degrees.
    const TILT: f32 = 26.0;
    let side = s * 0.66;
    let half = side * 0.5;
    let (sin_t, cos_t) = TILT.to_radians().sin_cos();
    let (deg, run) = turn(step, 9.0);
    let deg = if step.is_some() { deg } else { 30.0 };
    let mut faces: Vec<(f32, El<S>)> = (0..4)
        .map(|k| {
            let yaw = deg + 90.0 * k as f32;
            let (x, z) = yaw.to_radians().sin_cos();
            // A hair wider than the face, so that no line shows between two of them.
            let face = at(el(), s * 0.5 - half - 0.25, s * 0.5 - half)
                .key(format!("{key}:face{k}:{run}"))
                .size(side + 0.5, side)
                .fill(lit(color, 0.35 + 0.4 * z - 0.3 * x))
                .translate(half * x, half * z * sin_t)
                .rotate_x(-TILT)
                .rotate_y(yaw)
                .glide_on(step);
            (z, face)
        })
        .collect();
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    root.size(s, s)
        .children(faces.into_iter().map(|(_, face)| face))
        .child(
            at(el(), s * 0.5 - half, s * 0.5 - half)
                .size(side, side)
                .translate(0.0, -half * cos_t)
                .scale_xy(1.0, sin_t)
                .child(
                    el().key(format!("{key}:top:{run}"))
                        .size(side, side)
                        .fill(lit(color, 1.0))
                        .rotate(-deg)
                        .glide_on(step),
                ),
        )
}

pub(super) fn coin<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    let d = s * 0.88;
    let thick = s * 0.12;
    let inset = (s - d) * 0.5;
    let (deg, run) = turn(step, 14.4);
    let deg = if step.is_some() { deg } else { 32.0 };
    let (sin, cos) = deg.to_radians().sin_cos();
    let face = |name: &str, way: f32| {
        let mark = d * 0.56;
        at(el(), inset, inset)
            .key(format!("{key}:{name}:{run}"))
            .size(d, d)
            .radius(d * 0.5)
            .center()
            .fill(lit(color, 0.45 + 0.35 * cos * way))
            .child(
                el().size(mark, mark)
                    .radius(mark * 0.5)
                    .border((s / 16.0).max(1.0), lit(color, 1.0)),
            )
            .translate(way * thick * 0.5 * sin, 0.0)
            .rotate_y(deg)
            .glide_on(step)
    };
    // The side of the coin, as wide as the turn shows it.
    let edge = at(el(), (s - thick) * 0.5, inset)
        .size(thick, d)
        .fill(lit(color, 0.0))
        .scale_xy(sin.abs(), 1.0)
        .glide_on(step);
    let (heads, tails) = (face("heads", 1.0), face("tails", -1.0));
    let root = root.size(s, s);
    if cos >= 0.0 {
        root.child(tails).child(edge).child(heads)
    } else {
        root.child(heads).child(edge).child(tails)
    }
}

pub(super) fn layers<S>(root: El<S>, s: f32, color: Color, step: Option<u64>) -> El<S> {
    // A square on its corner, seen from above, is a flat diamond.
    let side = s * 0.62;
    let inset = (s - side) * 0.5;
    root.size(s, s).children((0..3u64).map(|i| {
        let up = wave(step, i * 3, 16);
        let rest = s * 0.17 * (1.0 - i as f32);
        at(el(), inset, inset)
            .size(side, side)
            .translate(0.0, rest + s * 0.09 * (1.0 - 2.0 * up))
            .scale_xy(1.0, 0.52)
            .glide_on(step)
            .child(
                el().size(side, side)
                    .radius(side * 0.14)
                    .fill(lit(color, 0.1 + 0.42 * i as f32))
                    .rotate(45.0),
            )
    }))
}

pub(super) fn planet<S>(root: El<S>, key: &str, s: f32, color: Color, step: Option<u64>) -> El<S> {
    /// Steps of one turn of the moon.
    const TURN: u64 = 20;
    /// How far the ring leans, in degrees.
    const LEAN: f32 = -20.0;
    let ball = s * 0.54;
    let moon = (s / 6.5).max(2.5);
    let (rx, ry) = ((s - moon) * 0.5, (s - moon) * 0.15);
    let mid = Point::new(s * 0.5, s * 0.5);
    let view = Rect::new(0.0, 0.0, s, s);
    // The half of the ring behind the ball and the half before it.
    let ring = |from: f32| {
        let mut p = Path::new();
        p.arc(mid, rx, ry, from, PI);
        at(path(p), 0.0, 0.0)
            .view_box(view)
            .size(s, s)
            .path_stroke(color.with_alpha(0.4), (s / 22.0).max(1.0))
            .rotate(LEAN)
    };
    let a = step.map_or(0.12, |k| (k % TURN) as f32 / TURN as f32) * TAU;
    let (sin, cos) = a.sin_cos();
    let (ls, lc) = LEAN.to_radians().sin_cos();
    let (x, y) = (rx * cos, ry * sin);
    let satellite = at(el(), mid.x - moon * 0.5, mid.y - moon * 0.5)
        .key(format!("{key}:moon"))
        .size(moon, moon)
        .radius(moon * 0.5)
        .fill(lit(color, 0.9))
        .translate(x * lc - y * ls, x * ls + y * lc)
        .scale(0.8 + 0.2 * sin)
        .glide_on(step);
    let body = at(el(), (s - ball) * 0.5, (s - ball) * 0.5)
        .size(ball, ball)
        .radius(ball * 0.5)
        .radial_gradient_at(
            0.32,
            0.28,
            [
                (0.0, lit(color, 1.0)),
                (0.45, lit(color, 0.6)),
                (1.0, lit(color, 0.0)),
            ],
        );
    let (behind, before) = if sin < 0.0 {
        (Some(satellite), None)
    } else {
        (None, Some(satellite))
    };
    root.size(s, s)
        .child(ring(PI))
        .children(behind)
        .child(body)
        .child(ring(0.0))
        .children(before)
}
