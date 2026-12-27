//! The drawings are kept as short path strings: `M L H V C S Q A Z`, capitals in the units of the
//! drawing, small letters from where the pen is; and three whole shapes of their own:
//! `O x y r` a circle, `E x y rx ry` an ellipse, `R x y w h r` a box with round corners.

use std::sync::Arc;

use weft::{Path, Point};

/// The path `d` spells. What it cannot read ends it.
pub(super) fn parse(d: &str) -> Arc<Path> {
    Arc::new(read(d).0)
}

/// The path, and whether all of `d` was read.
fn read(d: &str) -> (Path, bool) {
    let mut path = Path::new();
    let mut at = Point::new(0.0, 0.0);
    let mut start = at;
    let mut command = b' ';
    // The last curve's second handle, which `S` mirrors.
    let mut handle = None;
    let bytes = d.as_bytes();
    let mut i = 0;
    let number = |i: &mut usize| -> Option<f32> {
        while *i < bytes.len() && (bytes[*i] == b' ' || bytes[*i] == b',') {
            *i += 1;
        }
        let from = *i;
        if *i < bytes.len() && bytes[*i] == b'-' {
            *i += 1;
        }
        let mut dot = false;
        while *i < bytes.len() && (bytes[*i].is_ascii_digit() || (bytes[*i] == b'.' && !dot)) {
            dot |= bytes[*i] == b'.';
            *i += 1;
        }
        d[from..*i].parse().ok()
    };
    while i < bytes.len() {
        let c = bytes[i];
        if c == b' ' || c == b',' {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            command = c;
            i += 1;
            if command.eq_ignore_ascii_case(&b'z') {
                path.close();
                at = start;
                continue;
            }
        }
        let base = if command.is_ascii_lowercase() {
            at
        } else {
            Point::new(0.0, 0.0)
        };
        macro_rules! next {
            () => {
                match number(&mut i) {
                    Some(n) => n,
                    None => return (path, false),
                }
            };
        }
        macro_rules! point {
            () => {{
                let x = next!();
                let y = next!();
                Point::new(base.x + x, base.y + y)
            }};
        }
        let last = handle.take();
        match command.to_ascii_uppercase() {
            b'M' => {
                at = point!();
                start = at;
                path.move_to(at);
                // Numbers that follow are lines.
                command = if command == b'm' { b'l' } else { b'L' };
            }
            b'L' => {
                at = point!();
                path.line_to(at);
            }
            b'H' => {
                at.x = base.x + next!();
                path.line_to(at);
            }
            b'V' => {
                at.y = base.y + next!();
                path.line_to(at);
            }
            b'Q' => {
                let a = point!();
                at = point!();
                path.quad_to(a, at);
            }
            b'C' => {
                let a = point!();
                let b = point!();
                at = point!();
                path.cubic_to(a, b, at);
                handle = Some(b);
            }
            b'S' => {
                let a = last.map_or(at, |h: Point| {
                    Point::new(2.0 * at.x - h.x, 2.0 * at.y - h.y)
                });
                let b = point!();
                at = point!();
                path.cubic_to(a, b, at);
                handle = Some(b);
            }
            b'A' => {
                let (rx, ry, turn) = (next!(), next!(), next!());
                let (large, sweep) = (next!() != 0.0, next!() != 0.0);
                at = point!();
                path.arc_to(rx, ry, turn.to_radians(), large, sweep, at);
            }
            b'O' => {
                let c = point!();
                let r = next!();
                at = ellipse(&mut path, c, r, r);
                start = at;
            }
            b'E' => {
                let c = point!();
                let (rx, ry) = (next!(), next!());
                at = ellipse(&mut path, c, rx, ry);
                start = at;
            }
            b'R' => {
                let o = point!();
                let (w, h, r) = (next!(), next!(), next!());
                let r = r.min(w / 2.0).min(h / 2.0);
                at = Point::new(o.x + r, o.y);
                start = at;
                path.move_to(at);
                for (line, corner) in [
                    ((o.x + w - r, o.y), (o.x + w, o.y + r)),
                    ((o.x + w, o.y + h - r), (o.x + w - r, o.y + h)),
                    ((o.x + r, o.y + h), (o.x, o.y + h - r)),
                    ((o.x, o.y + r), (o.x + r, o.y)),
                ] {
                    path.line_to(Point::new(line.0, line.1));
                    path.arc_to(r, r, 0.0, false, true, Point::new(corner.0, corner.1));
                }
                path.close();
            }
            _ => return (path, false),
        }
    }
    (path, true)
}

/// A closed ellipse drawn clockwise from its right end; where the pen is left.
fn ellipse(path: &mut Path, c: Point, rx: f32, ry: f32) -> Point {
    let from = Point::new(c.x + rx, c.y);
    path.move_to(from);
    path.arc_to(rx, ry, 0.0, false, true, Point::new(c.x - rx, c.y));
    path.arc_to(rx, ry, 0.0, false, true, from);
    path.close();
    from
}

#[cfg(test)]
mod tests {
    use super::super::{MovingGlyph, data};
    use super::{parse, read};
    use weft::Rect;

    #[test]
    fn every_icon_is_read_to_its_end_and_stays_on_its_grid() {
        for &glyph in MovingGlyph::ALL {
            for part in data::spec(glyph).parts {
                for d in [Some(part.d), part.morph].into_iter().flatten() {
                    let (path, whole) = read(d);
                    assert!(whole && !path.is_empty(), "{glyph:?}: {d}");
                    let b = path.bounds();
                    assert!(
                        b.x >= 1.0 && b.y >= 1.0 && b.right() <= 23.0 && b.bottom() <= 23.0,
                        "{glyph:?} leaves the grid: {b:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn shapes_and_relative_commands_end_where_they_say() {
        let near = |a: Rect, b: Rect| {
            (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 0.4
        };
        assert!(near(
            parse("O12 12 4").bounds(),
            Rect::new(8.0, 8.0, 8.0, 8.0)
        ));
        assert!(near(
            parse("R2 3 10 8 2").bounds(),
            Rect::new(2.0, 3.0, 10.0, 8.0)
        ));
        assert!(near(
            parse("M2 2h4v4l-4 0z").bounds(),
            Rect::new(2.0, 2.0, 4.0, 4.0)
        ));
        assert!(parse("M nonsense").is_empty());
        assert_eq!(
            parse("M0 0C0 1 1 2 2 2S4 1 4 0").segments(),
            parse("M0 0C0 1 1 2 2 2C3 2 4 1 4 0").segments()
        );
    }
}
