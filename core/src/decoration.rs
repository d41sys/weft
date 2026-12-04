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
    pub fn thickness(mut self, px: f32) -> Line {
        self.thickness = Some(px);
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

/// The pieces of a line of `style` whose plain form is the box `rect` (its height is the
/// thickness). `down`: a second line of a double one goes below the first, as it does under
/// letters; otherwise the two are on either side of it, as through them.
pub(crate) fn shapes(style: LineStyle, rect: Rect, down: bool) -> Vec<Shape> {
    let t = rect.h;
    if rect.w <= 0.0 || t <= 0.0 {
        return Vec::new();
    }
    match style {
        LineStyle::Solid => vec![Shape::Box { rect, radius: 0.0 }],
        LineStyle::Double => {
            let (a, b) = if down { (0.0, 2.0 * t) } else { (-t, t) };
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
            let n = ((rect.w + t) / (2.0 * t)).floor().max(1.0) as u32;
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
            let n = ((rect.w + gap) / (dash + gap)).round().max(1.0) as u32;
            let dash = (rect.w - (n - 1) as f32 * gap) / n as f32;
            (0..n)
                .map(|i| Shape::Box {
                    rect: Rect::new(rect.x + i as f32 * (dash + gap), rect.y, dash, t),
                    radius: 0.0,
                })
                .collect()
        }
        LineStyle::Wavy => {
            let crests = (rect.w / (WAVE_HALF * t)).round().max(1.0) as u32;
            vec![Shape::Wave {
                x0: rect.x,
                x1: rect.right(),
                y: rect.y + t / 2.0,
                crests,
                rise: WAVE_RISE * t,
                thickness: t,
            }]
        }
    }
}

/// The path of a wave from `x0` to `x1` about `y`.
pub(crate) fn wave_path(x0: f32, x1: f32, y: f32, crests: u32, rise: f32) -> Path {
    use weft_base::Point;
    let half = (x1 - x0) / crests as f32;
    let mut p = Path::new();
    p.move_to(Point::new(x0, y));
    for i in 0..crests {
        // A quadratic curve's middle is half way to its control point.
        let up = if i % 2 == 0 { -1.0 } else { 1.0 };
        p.quad_to(
            Point::new(x0 + half * (i as f32 + 0.5), y + up * 2.0 * rise),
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
}
