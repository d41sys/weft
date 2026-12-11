//! The lines under and through the letters of a run: their style (solid, double, dotted,
//! dashed, wavy), colour and thickness, and the shapes each style is drawn as.
//!
//! The shapes are worked out from the box of the plain line, `shapes`, with no text or window
//! in it; the paint turns them into rectangles, and a wavy line into a stroked path.

use std::sync::Arc;

use weft_base::{Color, Radii, Rect, Transform};
use weft_gfx::{Cap, Cmd, Join, Paint, Path, PathStroke, Stroke};

/// How a line is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineStyle {
    /// A single continuous line.
    #[default]
    Solid,
    /// Two lines with a gap of their own thickness between them.
    Double,
    /// Round dots, a thickness across and a thickness apart.
    Dotted,
    /// Dashes three times as long as they are thick, with gaps of twice the thickness.
    Dashed,
    /// A wave: the line that marks a mistake or a doubt.
    Wavy,
}

/// An underline or a strikethrough: its style, and its colour and thickness when they are not the
/// text's colour and the font's own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Line {
    /// The drawing style of the line.
    pub style: LineStyle,
    /// Optional line color overriding the text color.
    pub color: Option<Color>,
    /// px.
    pub thickness: Option<f32>,
}

impl Line {
    /// Creates a line with the given style and default color and thickness.
    pub fn new(style: LineStyle) -> Line {
        Line {
            style,
            color: None,
            thickness: None,
        }
    }

    /// Creates a solid line.
    pub fn solid() -> Line {
        Line::new(LineStyle::Solid)
    }

    /// Creates a double line.
    pub fn double() -> Line {
        Line::new(LineStyle::Double)
    }

    /// Creates a dotted line.
    pub fn dotted() -> Line {
        Line::new(LineStyle::Dotted)
    }

    /// Creates a dashed line.
    pub fn dashed() -> Line {
        Line::new(LineStyle::Dashed)
    }

    /// Creates a wavy line.
    pub fn wavy() -> Line {
        Line::new(LineStyle::Wavy)
    }

    /// The line's own colour, not that of the letters.
    pub fn color(mut self, color: Color) -> Line {
        self.color = Some(color);
        self
    }

    /// The line's thickness in px, not the font's.
    ///
    /// Non-finite or non-positive values are ignored and leave the thickness unset.
    pub fn thickness(mut self, px: f32) -> Line {
        self.thickness = (px.is_finite() && px > 0.0).then_some(px);
        self
    }
}

/// One piece of a drawn line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shape {
    /// A box with its corners rounded by `radius`.
    Box { rect: Rect, radius: f32 },
    /// A line of `thickness` along a wave from `x0` to `x1` about `y`: `crests` half waves,
    /// each `rise` high at its middle, the first going up.
    Wave {
        x0: f32,
        x1: f32,
        y: f32,
        crests: u32,
        rise: f32,
        thickness: f32,
    },
}

/// Half a wavelength of a wavy line, in thicknesses.
const WAVE_HALF: f32 = 2.5;
/// How far a wave rises from its middle, in thicknesses.
const WAVE_RISE: f32 = 1.25;
/// Upper bound on emitted dots, dashes, or wave crests for a single decoration span.
const MAX_SEGMENTS: u32 = 4096;

/// Clamps a raw segment count to `[1, MAX_SEGMENTS]`, handling `+Inf` overflow from tiny thicknesses.
fn clamp_segments(raw: f32) -> u32 {
    if raw.is_finite() {
        raw.clamp(1.0, MAX_SEGMENTS as f32) as u32
    } else if raw.is_sign_positive() {
        MAX_SEGMENTS
    } else {
        1
    }
}

/// The pieces of a line of `style` whose plain form is the box `rect` (its height is the
/// thickness). `down`: a second line of a double one goes below the first, as it does under
/// letters; otherwise the two are on either side of it, as through them.
pub(crate) fn shapes(style: LineStyle, rect: Rect, down: bool) -> Vec<Shape> {
    let t = rect.h;
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.w.is_finite()
        || !t.is_finite()
        || !rect.right().is_finite()
        || !rect.bottom().is_finite()
        || rect.w <= 0.0
        || t <= 0.0
    {
        return Vec::new();
    }
    match style {
        LineStyle::Solid => vec![Shape::Box { rect, radius: 0.0 }],
        LineStyle::Double => {
            let (a, b) = if down { (0.0, 2.0 * t) } else { (-t, t) };
            if !a.is_finite()
                || !b.is_finite()
                || !(rect.y + a).is_finite()
                || !(rect.y + b).is_finite()
            {
                return Vec::new();
            }
            [a, b]
                .into_iter()
                .map(|dy| Shape::Box {
                    rect: Rect::new(rect.x, rect.y + dy, rect.w, t),
                    radius: 0.0,
                })
                .collect()
        }
        LineStyle::Dotted => {
            // Whole dots, a thickness apart, spread so that the last ends where the line does.
            let pitch = 2.0 * t;
            let n = if pitch.is_finite() && pitch > 0.0 {
                let raw = if (rect.w + t).is_finite() {
                    (rect.w + t) / pitch
                } else {
                    rect.w / pitch + 0.5
                };
                clamp_segments(raw.floor())
            } else {
                1
            };
            let step = if n > 1 {
                (rect.w - t) / (n - 1) as f32
            } else {
                0.0
            };
            (0..n)
                .map(|i| Shape::Box {
                    rect: Rect::new(rect.x + step * i as f32, rect.y, t, t),
                    radius: t / 2.0,
                })
                .collect()
        }
        LineStyle::Dashed => {
            let (dash, gap) = (3.0 * t, 2.0 * t);
            let pitch = dash + gap;
            let n = if pitch.is_finite() && pitch > 0.0 {
                let raw = if (rect.w + gap).is_finite() {
                    (rect.w + gap) / pitch
                } else {
                    rect.w / pitch + 0.4
                };
                clamp_segments(raw.round())
            } else {
                1
            };
            let dash = if n > 1 {
                ((rect.w - (n - 1) as f32 * gap) / n as f32).max(0.0)
            } else {
                rect.w
            };
            let step = if n > 1 { dash + gap } else { 0.0 };
            (0..n)
                .map(|i| Shape::Box {
                    rect: Rect::new(rect.x + i as f32 * step, rect.y, dash, t),
                    radius: 0.0,
                })
                .collect()
        }
        LineStyle::Wavy => {
            let rise = WAVE_RISE * t;
            let y = rect.y + t / 2.0;
            if !rise.is_finite()
                || !y.is_finite()
                || !(y + 2.0 * rise).is_finite()
                || !(y - 2.0 * rise).is_finite()
            {
                return Vec::new();
            }
            let half = WAVE_HALF * t;
            let crests = if half.is_finite() && half > 0.0 {
                clamp_segments((rect.w / half).round())
            } else {
                1
            };
            vec![Shape::Wave {
                x0: rect.x,
                x1: rect.right(),
                y,
                crests,
                rise,
                thickness: t,
            }]
        }
    }
}

/// The path of a wave from `x0` to `x1` about `y`.
pub(crate) fn wave_path(x0: f32, x1: f32, y: f32, crests: u32, rise: f32) -> Path {
    use weft_base::Point;
    let w = x1 - x0;
    if crests == 0
        || !x0.is_finite()
        || !x1.is_finite()
        || !w.is_finite()
        || !y.is_finite()
        || !rise.is_finite()
        || w <= 0.0
    {
        return Path::new();
    }
    let crests = crests.min(MAX_SEGMENTS);
    let half = w / crests as f32;
    let amp = 2.0 * rise;
    if !half.is_finite() || !amp.is_finite() || !(y + amp).is_finite() || !(y - amp).is_finite() {
        return Path::new();
    }
    let mut p = Path::new();
    p.move_to(Point::new(x0, y));
    for i in 0..crests {
        // A quadratic curve's middle is half way to its control point.
        let up = if i % 2 == 0 { -1.0 } else { 1.0 };
        p.quad_to(
            Point::new(x0 + half * (i as f32 + 0.5), y + up * amp),
            Point::new(x0 + half * (i + 1) as f32, y),
        );
    }
    p
}

/// The commands that draw `shapes` in `color`, moved by `(dx, dy)`.
pub(crate) fn paint(shapes: &[Shape], color: Color, (dx, dy): (f32, f32), cmds: &mut Vec<Cmd>) {
    for s in shapes {
        match s {
            Shape::Box { rect, radius } => cmds.push(Cmd::Rect {
                rect: Rect::new(rect.x + dx, rect.y + dy, rect.w, rect.h),
                radii: if *radius > 0.0 {
                    Radii::all(*radius).clamp_to(rect.size())
                } else {
                    Radii::ZERO
                },
                paint: Paint::Solid(color),
            }),
            Shape::Wave {
                x0,
                x1,
                y,
                crests,
                rise,
                thickness,
            } => cmds.push(Cmd::Path {
                path: Arc::new(wave_path(*x0, *x1, *y, *crests, *rise)),
                transform: Transform::translate(dx, dy),
                fill: None,
                stroke: Some(PathStroke {
                    paint: Paint::Solid(color),
                    stroke: Stroke::new(*thickness).cap(Cap::Butt).join(Join::Round),
                }),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(w: f32, t: f32) -> Rect {
        Rect::new(10.0, 20.0, w, t)
    }

    fn boxes(s: &[Shape]) -> Vec<(Rect, f32)> {
        s.iter()
            .map(|s| match s {
                Shape::Box { rect, radius } => (*rect, *radius),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn a_solid_line_is_its_box() {
        let s = shapes(LineStyle::Solid, line(40.0, 2.0), true);
        assert_eq!(boxes(&s), vec![(line(40.0, 2.0), 0.0)]);
    }

    #[test]
    fn a_double_line_is_two_a_thickness_apart_below_or_either_side() {
        let under = boxes(&shapes(LineStyle::Double, line(40.0, 2.0), true));
        assert_eq!(under.len(), 2);
        assert_eq!(under[0].0.y, 20.0);
        assert_eq!(
            under[1].0.y, 24.0,
            "the second starts a thickness below the first ends"
        );
        assert_eq!(under[1].0.y - under[0].0.bottom(), 2.0);
        let through = boxes(&shapes(LineStyle::Double, line(40.0, 2.0), false));
        assert_eq!(through[0].0.y, 18.0);
        assert_eq!(through[1].0.y, 22.0);
        assert!(
            under
                .iter()
                .chain(&through)
                .all(|(r, _)| r.x == 10.0 && r.w == 40.0)
        );
    }

    #[test]
    fn dots_are_round_a_thickness_apart_and_end_with_the_line() {
        let dots = boxes(&shapes(LineStyle::Dotted, line(41.0, 2.0), true));
        assert!(dots.len() >= 10);
        assert!(
            dots.iter()
                .all(|(r, radius)| r.w == 2.0 && r.h == 2.0 && *radius == 1.0)
        );
        assert_eq!(dots[0].0.x, 10.0);
        assert!((dots.last().unwrap().0.right() - 51.0).abs() < 1e-4);
        for pair in dots.windows(2) {
            let gap = pair[1].0.x - pair[0].0.right();
            assert!((1.9..3.0).contains(&gap), "about a thickness: {gap}");
        }
    }

    #[test]
    fn dashes_are_about_three_thicknesses_long_with_gaps_of_two_and_fill_the_line() {
        let d = boxes(&shapes(LineStyle::Dashed, line(60.0, 2.0), true));
        assert_eq!(d.len(), 6, "{d:?}");
        assert_eq!(d[0].0.x, 10.0);
        assert!((d.last().unwrap().0.right() - 70.0).abs() < 1e-4);
        for (r, _) in &d {
            assert!(r.w > 5.0 && r.w < 7.0, "{r:?}");
        }
        for pair in d.windows(2) {
            assert!((pair[1].0.x - pair[0].0.right() - 4.0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_line_shorter_than_a_dash_or_a_dot_is_one() {
        assert_eq!(shapes(LineStyle::Dashed, line(3.0, 2.0), true).len(), 1);
        assert_eq!(shapes(LineStyle::Dotted, line(1.0, 2.0), true).len(), 1);
        assert!(shapes(LineStyle::Wavy, line(0.0, 2.0), true).is_empty());
    }

    #[test]
    fn a_wave_runs_the_whole_width_about_the_middle_of_the_line_and_stays_within_its_rise() {
        let s = shapes(LineStyle::Wavy, line(50.0, 2.0), true);
        let Shape::Wave {
            x0,
            x1,
            y,
            crests,
            rise,
            thickness,
        } = s[0]
        else {
            panic!("a wave")
        };
        assert_eq!((x0, x1, y, thickness), (10.0, 60.0, 21.0, 2.0));
        assert_eq!(crests, 10, "a half wave every 5 px");
        assert_eq!(rise, 2.5);
        // Each half wave is a quadratic curve; its middle is a quarter of each end and half
        // the control point.
        let path = wave_path(x0, x1, y, crests, rise);
        let mut at = None;
        let mut peaks = Vec::new();
        for seg in path.segments() {
            match *seg {
                weft_gfx::Seg::Move(p) => at = Some(p),
                weft_gfx::Seg::Quad(c, p) => {
                    let q = at.unwrap();
                    peaks.push((
                        0.25 * q.x + 0.5 * c.x + 0.25 * p.x,
                        0.25 * q.y + 0.5 * c.y + 0.25 * p.y,
                    ));
                    at = Some(p);
                }
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(peaks.len(), 10);
        assert_eq!(at.unwrap().x, 60.0, "it ends where the line does");
        for (i, (px, py)) in peaks.iter().enumerate() {
            let up = if i % 2 == 0 { -1.0 } else { 1.0 };
            assert!((px - (12.5 + 5.0 * i as f32)).abs() < 1e-3);
            assert!((py - (y + up * rise)).abs() < 1e-3, "{i}: {py}");
        }
    }

    fn all_finite(shapes: &[Shape]) -> bool {
        shapes.iter().all(|s| match *s {
            Shape::Box { rect, radius } => {
                rect.x.is_finite()
                    && rect.y.is_finite()
                    && rect.w.is_finite()
                    && rect.h.is_finite()
                    && radius.is_finite()
            }
            Shape::Wave {
                x0,
                x1,
                y,
                crests,
                rise,
                thickness,
            } => {
                x0.is_finite()
                    && x1.is_finite()
                    && y.is_finite()
                    && crests <= MAX_SEGMENTS
                    && rise.is_finite()
                    && thickness.is_finite()
            }
        })
    }

    #[test]
    fn line_thickness_ignores_non_finite_and_non_positive() {
        assert_eq!(Line::solid().thickness(2.5).thickness, Some(2.5));
        for bad in [0.0, -0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(Line::solid().thickness(bad).thickness, None, "{bad:?}");
            assert_eq!(
                Line::wavy().thickness(2.0).thickness(bad).thickness,
                None,
                "{bad:?}"
            );
        }
    }

    #[test]
    fn tiny_thickness_is_bounded_and_finite_for_all_styles() {
        let styles = [
            LineStyle::Solid,
            LineStyle::Double,
            LineStyle::Dotted,
            LineStyle::Dashed,
            LineStyle::Wavy,
        ];
        for style in styles {
            for t in [1e-20, f32::MIN_POSITIVE, 1e-45] {
                let s = shapes(style, Rect::new(0.0, 0.0, 100.0, t), true);
                assert!(!s.is_empty(), "{style:?} t={t}");
                assert!(
                    s.len() <= MAX_SEGMENTS as usize,
                    "{style:?} t={t} len={}",
                    s.len()
                );
                assert!(all_finite(&s), "{style:?} t={t} {s:?}");
                if let [
                    Shape::Wave {
                        x0,
                        x1,
                        y,
                        crests,
                        rise,
                        ..
                    },
                ] = s.as_slice()
                {
                    let p = wave_path(*x0, *x1, *y, *crests, *rise);
                    assert!(p.segments().len() <= MAX_SEGMENTS as usize + 1);
                    for seg in p.segments() {
                        match *seg {
                            weft_gfx::Seg::Move(pt) => {
                                assert!(pt.x.is_finite() && pt.y.is_finite());
                            }
                            weft_gfx::Seg::Quad(c, pt) => {
                                assert!(
                                    c.x.is_finite()
                                        && c.y.is_finite()
                                        && pt.x.is_finite()
                                        && pt.y.is_finite()
                                );
                            }
                            other => panic!("{other:?}"),
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn non_finite_or_degenerate_rects_emit_no_shapes() {
        let styles = [
            LineStyle::Solid,
            LineStyle::Double,
            LineStyle::Dotted,
            LineStyle::Dashed,
            LineStyle::Wavy,
        ];
        let bad_rects = [
            Rect::new(0.0, 0.0, f32::INFINITY, 1.0),
            Rect::new(0.0, 0.0, f32::NEG_INFINITY, 1.0),
            Rect::new(0.0, 0.0, f32::NAN, 1.0),
            Rect::new(0.0, 0.0, 100.0, f32::NAN),
            Rect::new(0.0, 0.0, 100.0, f32::INFINITY),
            Rect::new(f32::NAN, 0.0, 100.0, 1.0),
            Rect::new(0.0, f32::INFINITY, 100.0, 1.0),
            Rect::new(f32::MAX, 0.0, f32::MAX, 1.0),
            Rect::new(0.0, 0.0, 0.0, 1.0),
            Rect::new(0.0, 0.0, -10.0, 1.0),
            Rect::new(0.0, 0.0, 100.0, 0.0),
            Rect::new(0.0, 0.0, 100.0, -2.0),
        ];
        for style in styles {
            for rect in bad_rects {
                assert!(shapes(style, rect, true).is_empty(), "{style:?} {rect:?}");
            }
        }
    }

    #[test]
    fn huge_finite_thickness_stays_finite_for_all_styles() {
        let styles = [
            LineStyle::Solid,
            LineStyle::Double,
            LineStyle::Dotted,
            LineStyle::Dashed,
            LineStyle::Wavy,
        ];
        for style in styles {
            let s = shapes(style, Rect::new(0.0, 0.0, 100.0, f32::MAX), true);
            assert!(s.len() <= MAX_SEGMENTS as usize);
            assert!(all_finite(&s), "{style:?} {s:?}");
        }
    }

    #[test]
    fn wave_path_guards_zero_crests_and_non_finite_inputs() {
        for p in [
            wave_path(0.0, 100.0, 0.0, 0, 1.0),
            wave_path(100.0, 0.0, 0.0, 4, 1.0),
            wave_path(10.0, 10.0, 0.0, 4, 1.0),
            wave_path(f32::NAN, 100.0, 0.0, 4, 1.0),
            wave_path(0.0, f32::INFINITY, 0.0, 4, 1.0),
            wave_path(0.0, 100.0, f32::NAN, 4, 1.0),
            wave_path(0.0, 100.0, 0.0, 4, f32::INFINITY),
            wave_path(-f32::MAX, f32::MAX, 0.0, 4, 1.0),
        ] {
            assert!(p.segments().is_empty(), "{p:?}");
        }
        // Direct call with u32::MAX crests is also capped.
        let capped = wave_path(0.0, 100.0, 0.0, u32::MAX, 1.0);
        assert_eq!(capped.segments().len(), MAX_SEGMENTS as usize + 1);
    }
}
