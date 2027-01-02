//! Paths: shapes with fills and strokes, dashes, joins and caps, a line that is drawn a part of
//! its length at a time, and a clip by a path. The sections are shown on the pages they belong
//! to: shapes with the icons, the trim with the motion, the clip with the surfaces.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use weft::motion::Motion;
use weft::{
    Act, Align, Cap, Color, Cx, FillRule, Gradient, GradientStop, Join, Path, Point, Rect, Theme,
    col, el, path, row, text,
};

use super::parts::{Kind, View, button, caption, samples, section, tag, well};
use crate::App;

fn pt(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// A pentagram in a box of 64: its points are 5 of the 5 corners, joined every other one.
fn pentagram() -> Path {
    let corner = |i: usize| {
        let a = -PI / 2.0 + TAU * (i * 2 % 5) as f32 / 5.0;
        pt(32.0 + 30.0 * a.cos(), 33.0 + 30.0 * a.sin())
    };
    let mut p = Path::new();
    p.move_to(corner(0));
    for i in 1..5 {
        p.line_to(corner(i));
    }
    p.close();
    p
}

/// A heart of two curves, in a box of 64 by 58.
fn heart() -> Path {
    let mut p = Path::new();
    p.move_to(pt(32.0, 56.0))
        .cubic_to(pt(6.0, 38.0), pt(0.0, 22.0), pt(8.0, 10.0))
        .cubic_to(pt(16.0, 0.0), pt(28.0, 2.0), pt(32.0, 14.0))
        .cubic_to(pt(36.0, 2.0), pt(48.0, 0.0), pt(56.0, 10.0))
        .cubic_to(pt(64.0, 22.0), pt(58.0, 38.0), pt(32.0, 56.0))
        .close();
    p
}

/// A wave of quadratic curves, 64 wide.
fn wave() -> Path {
    let mut p = Path::new();
    p.move_to(pt(2.0, 32.0))
        .quad_to(pt(18.0, -4.0), pt(32.0, 32.0))
        .quad_to(pt(46.0, 68.0), pt(62.0, 32.0));
    p
}

/// A gauge: three quarters of a circle, from the lower left round the top to the lower right.
fn gauge() -> Path {
    let mut p = Path::new();
    p.arc(pt(32.0, 32.0), 26.0, 26.0, PI * 0.75, PI * 1.5);
    p
}

/// A zigzag of two corners, for the joins.
fn zigzag() -> Path {
    Path::polyline(&[pt(6.0, 48.0), pt(32.0, 10.0), pt(58.0, 48.0)])
}

fn stops(list: &[(f32, Color)]) -> Arc<[GradientStop]> {
    list.iter()
        .map(|&(offset, color)| GradientStop { offset, color })
        .collect()
}

/// Fills and strokes of curves, arcs and corners; dashes, dots, joins and caps; a gradient
/// across a shape.
pub fn shapes(t: &Theme) -> View {
    let c = &t.colors;
    let line = c.text_strong;
    let fill = c.accent;
    // The units of the view box are the 64 the drawings are made on.
    let boxed = |key: &str, name: &str, e: View| {
        col()
            .gap(t.spacing.s1)
            .align(Align::Center)
            .child(
                well(t).pad(t.spacing.s1).child(
                    e.key(key)
                        .size(64.0, 64.0)
                        .view_box(Rect::new(0.0, 0.0, 64.0, 64.0)),
                ),
            )
            .child(tag(t, name))
    };
    let ring = |dash: &[f32], cap: Cap| {
        path(Path::circle(pt(32.0, 32.0), 26.0))
            .path_stroke(line, 5.0)
            .stroke_cap(cap)
            .stroke_dash(dash.to_vec())
    };
    let joined = |join: Join| zigzag_el(line, join);
    let capped = |cap: Cap| {
        path(Path::polyline(&[pt(18.0, 32.0), pt(46.0, 32.0)]))
            .path_stroke(line, 12.0)
            .stroke_cap(cap)
    };
    section(
        t,
        "Paths",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(boxed(
                        "path-nonzero",
                        "non-zero",
                        path(pentagram()).path_fill(fill),
                    ))
                    .child(boxed(
                        "path-evenodd",
                        "even-odd",
                        path(pentagram())
                            .path_fill(fill)
                            .fill_rule(FillRule::EvenOdd),
                    ))
                    .child(boxed(
                        "path-heart",
                        "cubic curves",
                        path(heart())
                            .path_fill(c.danger)
                            .path_stroke(c.line_strong, 2.0),
                    ))
                    .child(boxed(
                        "path-wave",
                        "quadratic",
                        path(wave())
                            .path_stroke(c.success, 5.0)
                            .stroke_cap(Cap::Round),
                    ))
                    .child(boxed(
                        "path-gauge",
                        "arc",
                        path(gauge())
                            .path_stroke(c.accent, 8.0)
                            .stroke_cap(Cap::Round),
                    ))
                    .child(boxed(
                        "path-gradient",
                        "gradient",
                        path(heart()).path_fill_gradient(Gradient::Conic {
                            center: pt(0.5, 0.5),
                            angle: 0.0,
                            stops: stops(&[
                                (0.0, c.accent),
                                (0.33, c.success),
                                (0.66, c.warning),
                                (1.0, c.accent),
                            ]),
                        }),
                    )),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(boxed(
                        "path-dashed",
                        "dashes",
                        ring(&[10.0, 6.0], Cap::Butt),
                    ))
                    .child(boxed("path-dotted", "dots", ring(&[0.0, 10.0], Cap::Round)))
                    .child(boxed("path-miter", "miter", joined(Join::Miter)))
                    .child(boxed("path-round", "round", joined(Join::Round)))
                    .child(boxed("path-bevel", "bevel", joined(Join::Bevel)))
                    .child(boxed("path-butt", "butt", capped(Cap::Butt)))
                    .child(boxed("path-cap-round", "round", capped(Cap::Round)))
                    .child(boxed("path-square", "square", capped(Cap::Square))),
            )
            .child(caption(
                t,
                "path(Path) is an element: filled with path_fill, drawn as a line with \
                 path_stroke, in the units of its view box fitted into its box, so a width is \
                 scaled with it. The two fills of the star differ where it crosses itself. A dash \
                 of no length with round caps is a dot.",
            )),
    )
}

fn zigzag_el(color: Color, join: Join) -> View {
    path(zigzag())
        .path_stroke(color, 9.0)
        .stroke_join(join)
        .stroke_miter_limit(8.0)
}

/// A ring that fills and a tick that draws itself, by a trim that moves with `animate`.
pub fn trims(s: &App, cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let motion = Motion::ease(0.6);
    let (end_ring, end_tick) = if s.engine.drawn {
        (0.75, 1.0)
    } else {
        (0.0, 0.0)
    };
    let mut tick = Path::new();
    tick.move_to(pt(10.0, 34.0))
        .line_to(pt(26.0, 50.0))
        .line_to(pt(54.0, 16.0));
    section(
        t,
        "Trim",
        row()
            .gap(t.spacing.s4)
            .align(Align::Center)
            .child(
                el().size(64.0, 64.0).shrink(0.0).child(
                    path({
                        let mut p = Path::new();
                        p.arc(pt(32.0, 32.0), 26.0, 26.0, -PI / 2.0, TAU);
                        p
                    })
                    .key("trim-ring")
                    .size(64.0, 64.0)
                    .view_box(Rect::new(0.0, 0.0, 64.0, 64.0))
                    .path_stroke(c.accent, 7.0)
                    .stroke_cap(Cap::Round)
                    .trim(0.0, end_ring)
                    .animate(motion),
                ),
            )
            .child(
                el().size(64.0, 64.0).shrink(0.0).child(
                    path(tick)
                        .key("trim-tick")
                        .size(64.0, 64.0)
                        .view_box(Rect::new(0.0, 0.0, 64.0, 64.0))
                        .path_stroke(c.success, 8.0)
                        .stroke_cap(Cap::Round)
                        .stroke_join(Join::Round)
                        .trim(0.0, end_tick)
                        .animate(motion),
                ),
            )
            .child(button(
                cx,
                "trim-draw",
                if s.engine.drawn { "Erase" } else { "Draw" },
                Kind::Primary,
                false,
                |s: &mut App, _: &mut Act| s.engine.drawn = !s.engine.drawn,
            ))
            .child(col().w(0.0).grow(1.0).child(caption(
                t,
                "trim(start, end) draws a part of the line's length. With animate the two \
                     move to their new values: the ring is a circle whose end is the progress, and \
                     the tick draws itself from nothing.",
            ))),
    )
}

/// An element cut to a path: its fill, its text and what it holds.
pub fn clips(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let backdrop = |key: &str| {
        el().key(key)
            .size(80.0, 80.0)
            .linear_gradient(135.0, [(0.0, c.accent), (1.0, c.warning)])
            .center()
            .child(
                text("Clipped")
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.bold)
                    .color(c.on_accent),
            )
    };
    let tag_of = |name: &str, e: View| {
        col()
            .gap(t.spacing.s1)
            .align(Align::Start)
            .child(e)
            .child(tag(t, name))
    };
    let hole = Path::circle(pt(40.0, 40.0), 22.0);
    let star_view = Rect::new(0.0, 0.0, 64.0, 64.0);
    section(
        t,
        "Clip by a path",
        col()
            .gap(t.spacing.s3)
            .child(
                samples(cx)
                    .gap(t.spacing.s3)
                    .child(tag_of(
                        "circle",
                        backdrop("clip-circle").clip_path(Path::circle(pt(40.0, 40.0), 38.0)),
                    ))
                    .child(tag_of(
                        "star, in view units",
                        backdrop("clip-star").clip_path_in(pentagram(), star_view),
                    ))
                    .child(tag_of(
                        "inverted",
                        backdrop("clip-hole").clip_path(hole).clip_path_inverted(),
                    ))
                    .child(tag_of(
                        "heart",
                        backdrop("clip-heart")
                            .clip_path_in(heart(), Rect::new(0.0, 0.0, 64.0, 58.0)),
                    )),
            )
            .child(caption(
                t,
                "clip_path(path) cuts the element and all that is in it, with an edge that is \
                 anti-aliased; clip_path_in takes the path in the units of a view box stretched \
                 over the element; clip_path_inverted keeps what is outside.",
            )),
    )
}
