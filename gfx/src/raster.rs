//! Counts how much of each pixel the polygons of a path cover.
//!
//! The polygons are in pixels (y down). Each pixel row is sampled at `SUB` heights; at each the
//! edges that cross it are sorted along x, the winding rule says which stretches are inside, and
//! the stretches add their exact horizontal share to the pixels they touch. So an edge that
//! is vertical is exact, and one that is horizontal or slanted is exact to a sixteenth of a
//! pixel, whether or not the outline crosses itself.

use weft_base::Point;

use crate::FillRule;

/// Samples taken down each pixel.
const SUB: usize = 16;

/// An integer pixel rectangle, half-open: where a coverage is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    /// Inclusive left x coordinate.
    pub x0: i32,
    /// Inclusive top y coordinate.
    pub y0: i32,
    /// Exclusive right x coordinate.
    pub x1: i32,
    /// Exclusive bottom y coordinate.
    pub y1: i32,
}

impl PixelRect {
    /// Width in pixels (clamped at 0).
    pub fn w(&self) -> u32 {
        (i64::from(self.x1) - i64::from(self.x0)).max(0) as u32
    }

    /// Height in pixels (clamped at 0).
    pub fn h(&self) -> u32 {
        (i64::from(self.y1) - i64::from(self.y0)).max(0) as u32
    }

    /// Returns `true` if the rectangle has zero or negative width or height.
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }

    /// Returns the intersection of `self` and `o`.
    pub fn intersect(&self, o: &PixelRect) -> PixelRect {
        PixelRect {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        }
    }
}

/// How much of each pixel of `rect` a shape covers: 0 to 255, rows packed.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// Pixel bounds covered by `data`.
    pub rect: PixelRect,
    /// Row-major alpha coverage samples (`0..=255`) for `rect`.
    pub data: Vec<u8>,
}

impl Coverage {
    /// The coverage of the pixel at (`x`, `y`) in the pixel grid the rectangle is in; 0 outside.
    pub fn at(&self, x: i32, y: i32) -> u8 {
        let r = &self.rect;
        if x < r.x0 || x >= r.x1 || y < r.y0 || y >= r.y1 {
            return 0;
        }
        let dx = (i64::from(x) - i64::from(r.x0)) as u64;
        let dy = (i64::from(y) - i64::from(r.y0)) as u64;
        let w = u64::from(r.w());
        let Some(idx) = dy
            .checked_mul(w)
            .and_then(|row| row.checked_add(dx))
            .and_then(|i| usize::try_from(i).ok())
        else {
            return 0;
        };
        self.data.get(idx).copied().unwrap_or(0)
    }
}

struct Edge {
    /// x at `y0`.
    x: f64,
    dxdy: f64,
    y0: f64,
    y1: f64,
    /// +1 going down, -1 going up.
    dir: i32,
}

/// The box round the points, rounded out to whole pixels; `None` if there are none.
pub fn bounds_of(polys: &[Vec<Point>]) -> Option<PixelRect> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in polys.iter().flatten() {
        if !p.x.is_finite() || !p.y.is_finite() {
            continue;
        }
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    if x0 > x1 {
        return None;
    }
    // Far enough out to be clipped and not so far that the integers wrap.
    let c = |v: f32| v.clamp(-1.0e7, 1.0e7);
    Some(PixelRect {
        x0: c(x0).floor() as i32,
        y0: c(y0).floor() as i32,
        x1: c(x1).ceil() as i32,
        y1: c(y1).ceil() as i32,
    })
}

/// The coverage of `polys` inside `clip` (pixels), or `None` when nothing is there.
pub fn rasterize(polys: &[Vec<Point>], rule: FillRule, clip: PixelRect) -> Option<Coverage> {
    let rect = bounds_of(polys)?.intersect(&clip);
    if rect.is_empty() {
        return None;
    }
    let (w, h) = (rect.w() as usize, rect.h() as usize);
    let mut edges: Vec<Edge> = Vec::new();
    for poly in polys {
        let n = poly.len();
        if n < 3 {
            continue;
        }
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
                continue;
            }
            if a.y == b.y {
                continue;
            }
            let (top, bot, dir) = if a.y < b.y { (a, b, 1) } else { (b, a, -1) };
            let (top_x, top_y) = (f64::from(top.x), f64::from(top.y));
            let (bot_x, bot_y) = (f64::from(bot.x), f64::from(bot.y));
            if bot_y <= f64::from(rect.y0) || top_y >= f64::from(rect.y1) {
                continue;
            }
            let dxdy = (bot_x - top_x) / (bot_y - top_y);
            if !dxdy.is_finite() {
                continue;
            }
            edges.push(Edge {
                x: top_x,
                dxdy,
                y0: top_y,
                y1: bot_y,
                dir,
            });
        }
    }
    if edges.is_empty() {
        return None;
    }
    edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));

    let mut data = vec![0u8; w * h];
    let (x_lo, x_hi) = (f64::from(rect.x0), f64::from(rect.x1));
    // The share of each pixel of the row, by the pixel's own part and by a running difference for
    // the pixels a stretch covers whole.
    let mut part = vec![0.0f32; w + 1];
    let mut run = vec![0.0f32; w + 1];
    let mut active: Vec<usize> = Vec::new();
    let mut next = 0;
    let mut xs: Vec<(f64, i32)> = Vec::new();
    let unit = 1.0 / SUB as f32;
    let unit_f64 = 1.0 / SUB as f64;
    for row in 0..h {
        let y = f64::from(rect.y0) + row as f64;
        part.iter_mut().for_each(|v| *v = 0.0);
        run.iter_mut().for_each(|v| *v = 0.0);
        let mut touched = false;
        for sub in 0..SUB {
            let sy = y + (sub as f64 + 0.5) * unit_f64;
            while next < edges.len() && edges[next].y0 <= sy {
                active.push(next);
                next += 1;
            }
            active.retain(|&e| edges[e].y1 > sy);
            if active.is_empty() {
                continue;
            }
            xs.clear();
            for &e in &active {
                let ed = &edges[e];
                let x = ed.x + (sy - ed.y0) * ed.dxdy;
                if x.is_finite() {
                    xs.push((x, ed.dir));
                }
            }
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wind = 0;
            for k in 0..xs.len() {
                let was = inside(wind, rule);
                wind += xs[k].1;
                let now = inside(wind, rule);
                if was && !now {
                    // The stretch that began at the last crossing where the rule turned on.
                    continue;
                }
                if !was && now {
                    // Find where it ends: the next crossing after which it is outside.
                    let mut w2 = wind;
                    let mut end = None;
                    for &(x, d) in &xs[k + 1..] {
                        w2 += d;
                        if !inside(w2, rule) {
                            end = Some(x);
                            break;
                        }
                    }
                    let Some(end) = end else { continue };
                    let (a, b) = (xs[k].0.max(x_lo), end.min(x_hi));
                    if b > a {
                        let a_rel = (a - x_lo).clamp(0.0, w as f64);
                        let b_rel = (b - x_lo).clamp(0.0, w as f64);
                        if b_rel > a_rel {
                            touched = true;
                            span(a_rel, b_rel, unit, &mut part, &mut run);
                        }
                    }
                }
            }
        }
        if !touched {
            continue;
        }
        let mut acc = 0.0;
        let out = &mut data[row * w..(row + 1) * w];
        for (i, px) in out.iter_mut().enumerate() {
            acc += run[i];
            *px = ((part[i] + acc) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    Some(Coverage { rect, data })
}

fn inside(wind: i32, rule: FillRule) -> bool {
    match rule {
        FillRule::NonZero => wind != 0,
        FillRule::EvenOdd => wind & 1 != 0,
    }
}

/// Adds the stretch from `a` to `b` (relative to the row's first pixel) at weight `unit`.
fn span(a: f64, b: f64, unit: f32, part: &mut [f32], run: &mut [f32]) {
    let max_idx = part.len().min(run.len()).saturating_sub(1);
    if max_idx == 0 {
        return;
    }
    let max_x = max_idx as f64;
    let a = a.clamp(0.0, max_x);
    let b = b.clamp(0.0, max_x);
    if b <= a {
        return;
    }
    let ia = (a.floor() as usize).min(max_idx);
    let ib = (b.floor() as usize).min(max_idx);
    if ia == ib {
        part[ia] += (b - a) as f32 * unit;
        return;
    }
    part[ia] += (ia as f64 + 1.0 - a) as f32 * unit;
    // Pixels between are whole: a running sum from ia + 1 to ib - 1.
    run[ia + 1] += unit;
    run[ib] -= unit;
    part[ib] += (b - ib as f64) as f32 * unit;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    const BIG: PixelRect = PixelRect {
        x0: -100,
        y0: -100,
        x1: 100,
        y1: 100,
    };

    fn square(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Point> {
        vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
    }

    #[test]
    fn a_box_on_the_pixel_grid_covers_its_pixels_whole_and_none_beyond() {
        let c = rasterize(&[square(2.0, 3.0, 6.0, 5.0)], FillRule::NonZero, BIG).unwrap();
        assert_eq!(
            c.rect,
            PixelRect {
                x0: 2,
                y0: 3,
                x1: 6,
                y1: 5
            }
        );
        assert!(c.data.iter().all(|&v| v == 255));
        assert_eq!(c.at(1, 3), 0);
        assert_eq!(c.at(6, 3), 0);
    }

    #[test]
    fn the_edge_of_a_box_in_the_middle_of_a_pixel_covers_half_of_it() {
        let c = rasterize(&[square(2.5, 2.5, 6.5, 5.5)], FillRule::NonZero, BIG).unwrap();
        assert_eq!(c.at(2, 3), 128, "a side");
        assert_eq!(c.at(6, 3), 128, "the other side");
        assert_eq!(c.at(3, 2), 128, "the top");
        assert_eq!(c.at(3, 5), 128, "the bottom");
        assert_eq!(c.at(2, 2), 64, "a corner");
        assert_eq!(c.at(4, 4), 255, "inside");
    }

    #[test]
    fn a_diagonal_edge_covers_what_the_triangle_does() {
        // The right triangle with legs of 8: its area is 32, and the pixels on the diagonal are
        // half covered.
        let tri = vec![p(0.0, 0.0), p(8.0, 0.0), p(0.0, 8.0)];
        let c = rasterize(&[tri], FillRule::NonZero, BIG).unwrap();
        let sum: u32 = c.data.iter().map(|&v| u32::from(v)).sum();
        assert!(
            (sum as f32 / 255.0 - 32.0).abs() < 0.25,
            "{}",
            sum as f32 / 255.0
        );
        for i in 0..8 {
            let v = c.at(i, 7 - i);
            assert!((i32::from(v) - 128).abs() <= 6, "pixel {i}: {v}");
        }
    }

    #[test]
    fn even_odd_leaves_a_hole_where_non_zero_fills_it() {
        let polys = [square(0.0, 0.0, 10.0, 10.0), square(3.0, 3.0, 7.0, 7.0)];
        let eo = rasterize(&polys, FillRule::EvenOdd, BIG).unwrap();
        let nz = rasterize(&polys, FillRule::NonZero, BIG).unwrap();
        assert_eq!(eo.at(5, 5), 0);
        assert_eq!(nz.at(5, 5), 255);
        assert_eq!(eo.at(1, 5), 255);
    }

    #[test]
    fn a_clip_keeps_only_its_pixels_and_does_not_change_what_is_inside_it() {
        let clip = PixelRect {
            x0: 4,
            y0: 4,
            x1: 8,
            y1: 8,
        };
        let c = rasterize(&[square(2.5, 2.5, 6.5, 9.5)], FillRule::NonZero, clip).unwrap();
        assert_eq!(
            c.rect,
            PixelRect {
                x0: 4,
                y0: 4,
                x1: 7,
                y1: 8
            }
        );
        assert_eq!(c.at(4, 5), 255);
        assert_eq!(c.at(6, 5), 128);
    }

    #[test]
    fn nothing_in_the_clip_is_nothing() {
        let clip = PixelRect {
            x0: 50,
            y0: 50,
            x1: 60,
            y1: 60,
        };
        assert!(rasterize(&[square(0.0, 0.0, 10.0, 10.0)], FillRule::NonZero, clip).is_none());
    }

    #[test]
    fn wide_polygon_past_f32_mantissa_boundary_rasterizes_without_oob_panic() {
        // Repro #297: width = 16_777_219 > 2^24, where f32 `b - x_lo` rounds up to 16_777_220
        // (`w + 1`) and previously panicked in `span` at `run[ib] -= unit`.
        let clip = PixelRect {
            x0: -8_388_609,
            y0: 0,
            x1: 8_388_610,
            y1: 1,
        };
        let poly = square(-8_388_609.0, 0.0, 8_388_610.0, 1.0);
        let c = rasterize(&[poly], FillRule::NonZero, clip).expect("coverage");
        assert_eq!(c.rect, clip);
        assert_eq!(c.data.len(), 16_777_219);
        assert_eq!(c.at(-8_388_609, 0), 255);
        assert_eq!(c.at(0, 0), 255);
        assert_eq!(c.at(8_388_609, 0), 255);
        assert!(c.data.iter().all(|&v| v == 255));
    }

    #[test]
    fn pixel_rect_extents_and_coverage_at_do_not_overflow_i32() {
        let wide = PixelRect {
            x0: i32::MIN,
            y0: 0,
            x1: 1,
            y1: 1,
        };
        assert_eq!(wide.w(), 2_147_483_649);
        assert_eq!(wide.h(), 1);

        let tall = PixelRect {
            x0: 0,
            y0: i32::MIN,
            x1: 1,
            y1: 1,
        };
        assert_eq!(tall.w(), 1);
        assert_eq!(tall.h(), 2_147_483_649);

        let full = PixelRect {
            x0: i32::MIN,
            y0: i32::MIN,
            x1: i32::MAX,
            y1: i32::MAX,
        };
        assert_eq!(full.w(), u32::MAX);
        assert_eq!(full.h(), u32::MAX);

        let inverted = PixelRect {
            x0: 1,
            y0: 1,
            x1: i32::MIN,
            y1: i32::MIN,
        };
        assert_eq!(inverted.w(), 0);
        assert_eq!(inverted.h(), 0);

        // Coverage::at must not panic on i32::MIN coordinate subtraction or short backing data.
        let cov = Coverage {
            rect: PixelRect {
                x0: i32::MIN,
                y0: i32::MIN,
                x1: 1,
                y1: 1,
            },
            data: vec![77],
        };
        assert_eq!(cov.at(i32::MIN, i32::MIN), 77);
        assert_eq!(cov.at(0, 0), 0);
        assert_eq!(cov.at(1, 0), 0);
    }

    #[test]
    fn near_horizontal_huge_dx_edge_does_not_produce_nan_crossing() {
        // Repro #297: (0.0, 0.03125) -> (1e35, 0.03125_f32.next_up()) hits sub-sample 0 exactly
        // (`sy == 0.03125`), where f32 `dxdy = INF` previously produced `0.0 * INF = NaN`.
        let y_top = 0.03125_f32;
        let y_next = y_top.next_up();
        let clip = PixelRect {
            x0: 0,
            y0: 0,
            x1: 4,
            y1: 1,
        };

        // Degenerate sub-ULP sliver must have zero coverage (not corrupted by NaN sorting).
        let sliver = vec![p(0.0, y_top), p(1e35, y_next), p(0.0, y_next)];
        let c_sliver = rasterize(&[sliver], FillRule::NonZero, clip).expect("coverage");
        assert!(
            c_sliver.data.iter().all(|&v| v == 0),
            "unexpected sliver coverage: {:?}",
            c_sliver.data
        );

        // Polygon from y_top..1.0 covers sub-samples 1..16 (15/16 of the row = 239/255),
        // not 16/16 = 255 from a NaN crossing sorted past the right edge.
        let poly = vec![p(0.0, y_top), p(1e35, y_next), p(1e35, 1.0), p(0.0, 1.0)];
        let c = rasterize(&[poly], FillRule::NonZero, clip).expect("coverage");
        assert_eq!(c.data, vec![239, 239, 239, 239]);
    }
}
