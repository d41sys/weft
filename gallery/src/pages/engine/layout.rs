//! Rows, columns, grow, gap, alignment and absolute placement.

use weft::{Align, Cx, Edges, Justify, Theme, col, el, row, text, wrap_row};

use super::parts::{View, caption, columns, samples, section, tag, tile, well};

/// A thin bar; one with no height stretches when its row stretches its children.
fn bar(color: weft::Color, h: Option<f32>) -> View {
    let b = el().w(18.0).radius(3.0).fill(color);
    match h {
        Some(h) => b.h(h),
        None => b,
    }
}

fn rows_and_columns(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let s = &t.spacing;
    let small = |v: View| v.pad(s.s2);
    let in_row = small(well(t)).child(
        row()
            .gap(s.s2)
            .child(tile(t, "1", c.accent).size(32.0, 32.0))
            .child(tile(t, "2", c.success).size(32.0, 32.0))
            .child(tile(t, "3", c.warning).size(32.0, 32.0)),
    );
    let in_col = small(well(t)).child(
        col()
            .gap(s.s2)
            .child(tile(t, "1", c.accent).size(32.0, 20.0))
            .child(tile(t, "2", c.success).size(32.0, 20.0))
            .child(tile(t, "3", c.warning).size(32.0, 20.0)),
    );
    let nested = small(well(t)).child(
        row()
            .gap(s.s2)
            .child(tile(t, "side", c.accent).size(32.0, 60.0))
            .child(
                col()
                    .gap(s.s2)
                    .child(tile(t, "top", c.success).size(56.0, 26.0))
                    .child(tile(t, "bottom", c.warning).size(56.0, 26.0)),
            ),
    );
    section(
        t,
        "Rows and columns",
        samples(cx)
            .gap(s.s4)
            .align(Align::Start)
            .child(col().gap(s.s2).child(in_row).child(tag(t, "row")))
            .child(col().gap(s.s2).child(in_col).child(tag(t, "col")))
            .child(col().gap(s.s2).child(nested).child(tag(t, "nested"))),
    )
}

fn grow(t: &Theme) -> View {
    let c = &t.colors;
    let s = &t.spacing;
    section(
        t,
        "Grow",
        col()
            .gap(s.s2)
            .child(
                well(t).child(
                    row()
                        .gap(s.s2)
                        .child(
                            tile(t, "72", c.line_strong)
                                .key("grow-fixed")
                                .w(72.0)
                                .h(40.0),
                        )
                        // A width of 0 to start from, so the free width is shared 1 to 2.
                        .child(
                            tile(t, "grow 1", c.accent)
                                .key("grow-1")
                                .w(0.0)
                                .grow(1.0)
                                .h(40.0),
                        )
                        .child(
                            tile(t, "grow 2", c.success)
                                .key("grow-2")
                                .w(0.0)
                                .grow(2.0)
                                .h(40.0),
                        ),
                ),
            )
            .child(caption(
                t,
                "The free width is shared 1 to 2 between the two that grow.",
            )),
    )
}

fn gaps(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let s = &t.spacing;
    let strip = |name: &str, gap: f32| {
        col()
            .gap(s.s1)
            .child(
                well(t).pad(s.s2).child(
                    row()
                        .gap(gap)
                        .child(el().size(20.0, 20.0).radius(4.0).fill(c.accent))
                        .child(el().size(20.0, 20.0).radius(4.0).fill(c.accent))
                        .child(el().size(20.0, 20.0).radius(4.0).fill(c.accent)),
                ),
            )
            .child(tag(t, format!("{name} = {gap}")))
    };
    section(
        t,
        "Gap",
        samples(cx)
            .gap(s.s3)
            .child(strip("s1", s.s1))
            .child(strip("s3", s.s3))
            .child(strip("s5", s.s5)),
    )
}

fn alignment(cx: &Cx) -> View {
    let t = cx.theme();
    let s = &t.spacing;
    let across = |name: &str, a: Align| {
        let c = &t.colors;
        let h = |v| (a != Align::Stretch).then_some(v);
        let (x, y, z) = (
            bar(c.accent, h(20.0)),
            bar(c.success, h(40.0)),
            bar(c.warning, h(28.0)),
        );
        col()
            .gap(s.s1)
            .child(
                well(t)
                    .key(format!("across-{name}"))
                    .w(84.0)
                    .h(84.0)
                    .pad(s.s2)
                    .child(row().h_full().gap(4.0).align(a).child(x).child(y).child(z)),
            )
            .child(tag(t, name))
    };
    let along = |name: &str, j: Justify| {
        col()
            .gap(s.s1)
            .child(
                well(t)
                    .key(format!("along-{name}"))
                    .w(84.0)
                    .h(52.0)
                    .pad(s.s2)
                    .child(
                        row()
                            .h_full()
                            .align(Align::Center)
                            .justify(j)
                            .child(el().size(12.0, 24.0).radius(3.0).fill(t.colors.accent))
                            .child(el().size(12.0, 24.0).radius(3.0).fill(t.colors.success))
                            .child(el().size(12.0, 24.0).radius(3.0).fill(t.colors.warning)),
                    ),
            )
            .child(tag(t, name))
    };
    section(
        t,
        "Alignment",
        col()
            .gap(s.s3)
            .child(
                samples(cx)
                    .gap(s.s2)
                    .child(across("start", Align::Start))
                    .child(across("center", Align::Center))
                    .child(across("end", Align::End))
                    .child(across("stretch", Align::Stretch)),
            )
            .child(
                samples(cx)
                    .gap(s.s2)
                    .child(along("start", Justify::Start))
                    .child(along("center", Justify::Center))
                    .child(along("end", Justify::End))
                    .child(along("between", Justify::SpaceBetween)),
            ),
    )
}

fn absolute(t: &Theme) -> View {
    let c = &t.colors;
    let s = &t.spacing;
    let corner = |name: &str, fill| {
        tile(t, name, fill)
            .key(format!("abs-{name}"))
            .size(40.0, 24.0)
            .absolute()
    };
    section(
        t,
        "Absolute",
        col()
            .gap(s.s2)
            .child(
                well(t)
                    .key("absolute-area")
                    .h(112.0)
                    .center()
                    .child(tag(t, "in the flow"))
                    .child(corner("tl", c.accent).left(8.0).top(8.0))
                    .child(corner("tr", c.success).right(8.0).top(8.0))
                    .child(corner("bl", c.warning).left(8.0).bottom(8.0))
                    .child(corner("br", c.danger).right(8.0).bottom(8.0)),
            )
            .child(caption(
                t,
                "Out of the flow; placed from the edges of the parent.",
            )),
    )
}

/// A column that fills its room up to a most, and stays in the middle of the room.
fn limits(t: &Theme) -> View {
    let c = &t.colors;
    let s = &t.spacing;
    section(
        t,
        "Most and least",
        col()
            .gap(s.s2)
            .child(
                well(t)
                    .key("limits-area")
                    .align(Align::Center)
                    .gap(s.s2)
                    .child(
                        tile(t, "full width, at most 240", c.accent)
                            .key("limit-max")
                            .w_full()
                            .max_w(240.0)
                            .h(32.0),
                    )
                    .child(
                        tile(t, "4 : 1", c.success)
                            .key("limit-aspect")
                            .w_full()
                            .max_w(160.0)
                            .aspect(4.0),
                    ),
            )
            .child(caption(
                t,
                "The parent puts what is narrower than its room in the middle.",
            )),
    )
}

/// Words that flow like text: each is as wide as its label, and a line ends where the next one
/// would not fit.
fn chips(t: &Theme, key: &str, width: Option<f32>) -> View {
    const WORDS: [&str; 11] = [
        "row", "column", "grow", "shrink", "gap", "wrap", "align", "justify", "absolute", "aspect",
        "pad",
    ];
    let c = &t.colors;
    let s = &t.spacing;
    let flow = wrap_row()
        .key(key)
        .gap(s.s2)
        .line_gap(s.s1)
        .children(WORDS.iter().map(|w| {
            row()
                .key(format!("{key}-{w}"))
                .pad_xy(s.s2, s.s1)
                .radius(t.radii.small)
                .fill(c.raised)
                .border(1.0, c.line_strong)
                .child(text(*w).font_size(t.text.xs.size).color(c.text_body))
        }));
    match width {
        Some(w) => flow.w(w),
        None => flow,
    }
}

fn wrapping(t: &Theme) -> View {
    let s = &t.spacing;
    section(
        t,
        "Wrapping row",
        col()
            .gap(s.s2)
            .child(well(t).key("wrap-area").child(chips(t, "wrap", None)))
            .child(well(t).child(chips(t, "wrap-narrow", Some(150.0))))
            .child(caption(
                t,
                "wrap_row: what does not fit goes to the next line; gap between items, line_gap between lines.",
            )),
    )
}

/// Room outside a box, a place of its own on the cross axis, and which of two overlapping boxes
/// is on top.
fn margins_and_stacking(cx: &Cx) -> View {
    let t = cx.theme();
    let c = &t.colors;
    let s = &t.spacing;
    let margins = well(t).key("margin-well").child(
        row()
            .align(Align::Start)
            .child(tile(t, "a", c.accent).key("margin-a").size(40.0, 32.0))
            .child(
                tile(t, "b", c.success)
                    .key("margin-b")
                    .size(40.0, 32.0)
                    .margin_edges(Edges {
                        top: 12.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 16.0,
                    }),
            )
            .child(
                tile(t, "c", c.warning)
                    .key("margin-c")
                    .size(40.0, 32.0)
                    .margin(8.0),
            ),
    );
    let selves = well(t).child(
        row()
            .key("self-row")
            .h(84.0)
            .gap(s.s2)
            .align(Align::Start)
            .child(
                tile(t, "start", c.accent)
                    .key("self-start")
                    .size(44.0, 24.0),
            )
            .child(
                tile(t, "mid", c.success)
                    .key("self-center")
                    .size(44.0, 24.0)
                    .align_self(Align::Center),
            )
            .child(
                tile(t, "end", c.warning)
                    .key("self-end")
                    .size(44.0, 24.0)
                    .align_self(Align::End),
            )
            .child(
                tile(t, "fill", c.line_strong)
                    .key("self-stretch")
                    .w(44.0)
                    .align_self(Align::Stretch),
            ),
    );
    // Three boxes that overlap by 24 px: the later is over the earlier, unless the first has a
    // higher z-index.
    let overlap = |key: &str, name: &str, fill, z: i32, first: bool| {
        let b = tile(t, name, fill)
            .key(key)
            .size(64.0, 48.0)
            .border(1.0, c.line_strong)
            .z_index(z);
        if first {
            b
        } else {
            b.margin_edges(Edges {
                left: -24.0,
                ..Edges::default()
            })
        }
    };
    let stacks = |prefix: &str, first_z: i32| {
        well(t).child(
            row()
                .key(format!("{prefix}-row"))
                .child(overlap(
                    &format!("{prefix}-a"),
                    "a",
                    c.accent,
                    first_z,
                    true,
                ))
                .child(overlap(&format!("{prefix}-b"), "b", c.success, 0, false))
                .child(overlap(&format!("{prefix}-c"), "c", c.warning, 0, false)),
        )
    };
    section(
        t,
        "Margin, self-alignment and stacking",
        col()
            .gap(s.s2)
            .child(margins)
            .child(tag(t, "margin: none, 12 above and 16 left, 8 all round"))
            .child(selves)
            .child(tag(t, "align_self: start, center, end, stretch"))
            .child(
                samples(cx)
                    .gap(s.s3)
                    .child(
                        col()
                            .gap(s.s1)
                            .child(stacks("stack", 0))
                            .child(tag(t, "later is over")),
                    )
                    .child(
                        col()
                            .gap(s.s1)
                            .child(stacks("lifted", 1))
                            .child(tag(t, "z_index(1) on a")),
                    ),
            )
            .child(caption(
                t,
                "A margin is room outside the box that its parent keeps; z_index orders siblings \
                 for drawing and for the pointer.",
            )),
    )
}

pub fn layout(cx: &Cx) -> View {
    let t = cx.theme();
    let s = &t.spacing;
    columns(
        cx,
        col()
            .w(0.0)
            .grow(1.0)
            .gap(s.s4)
            .child(rows_and_columns(cx))
            .child(grow(t))
            .child(gaps(cx))
            .child(limits(t)),
        col()
            .w(0.0)
            .grow(1.0)
            .gap(s.s4)
            .child(alignment(cx))
            .child(absolute(t))
            .child(wrapping(t))
            .child(margins_and_stacking(cx)),
    )
}
