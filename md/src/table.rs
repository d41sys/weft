//! Tables: a grid whose columns are as wide as their text, shrink towards their longest word
//! when the table is narrow, and, when even that is too wide, run past the box of the table,
//! which scrolls along x.
//!
//! The core has a grid for this (`El::grid`, `Track::Auto`): the layout that already measures
//! text finds the widths, so the crate needs no font of its own and no second pass, and a column
//! is re-measured when its text wraps differently. The box of the table sits in a row so that
//! it is as wide as its columns and no wider.

use weft::{CopySep, El, Track, col, el, row};

use crate::block::{Cell, Table};
use crate::style::TableRules;
use crate::view::{Ctx, align_of, runs_el};

pub(crate) fn table<S: 'static>(tb: &Table, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let p = &t.prose;
    let c = &t.colors;
    let columns = tb
        .aligns
        .len()
        .max(tb.head.len())
        .max(tb.rows.iter().map(Vec::len).max().unwrap_or(0))
        .max(1);
    let size = p.cell_text.unwrap_or(t.text.sm);
    let rules = cx.opts.style.table_rules;
    let cell = |cells: &[Cell], j: usize, head: bool, row: usize| -> El<S> {
        let runs: &[_] = cells.get(j).map_or(&[], |c| c.as_slice());
        let align = tb
            .aligns
            .get(j)
            .copied()
            .unwrap_or(crate::block::Align::Start);
        let k = format!("{key}/r{row}c{j}");
        // The header's ink is the context's, so the faint words of a reply that is still
        // arriving are drawn from it.
        let ink = if head { c.text_strong } else { cx.ink };
        let at = crate::view::Ctx { ink, ..*cx };
        let mut text =
            runs_el(runs, size.size, size.line, &at, format!("{k}/t")).text_align(align_of(align));
        if head {
            text = text.weight(t.text.weight.semibold);
        }
        let mut cell = col()
            .key(k.clone())
            .copy_after(if j + 1 == columns {
                CopySep::Line
            } else {
                CopySep::Tab
            })
            .pad_edges(p.cell_pad);
        match rules {
            TableRules::Grid => cell = cell.fill(if head { c.sunken } else { c.raised }),
            // One line under the header, along the foot of each of its cells.
            TableRules::HeadLine if head => {
                cell = cell.child(
                    el().key(format!("{k}/rule"))
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .bottom(0.0)
                        .h(1.0)
                        .fill(c.line_strong),
                );
            }
            TableRules::HeadLine => {}
        }
        cell.child(text)
    };
    let mut cells = Vec::with_capacity(columns * (tb.rows.len() + 1));
    for j in 0..columns {
        cells.push(cell(&tb.head, j, true, 0));
    }
    for (i, row) in tb.rows.iter().enumerate() {
        for j in 0..columns {
            cells.push(cell(row, j, false, i + 1));
        }
    }
    let grid = col()
        .key(format!("{key}/grid"))
        .grid(vec![Track::Auto; columns])
        .children(cells);
    let grid = match rules {
        // The gaps show the colour behind the cells: lines.
        TableRules::Grid => grid.gap(1.0).fill(c.line),
        TableRules::HeadLine => grid,
    };
    // The table's box is as wide as its columns (a row gives it its width from its content and
    // lets it shrink to the room there is, never below its longest words); the column around it
    // is what scrolls.
    let boxed = col().key(format!("{key}/box"));
    let boxed = match rules {
        TableRules::Grid => boxed.border(1.0, c.line).radius(t.radii.medium).clip(),
        TableRules::HeadLine => boxed,
    };
    col()
        .key(key)
        .copy_after(CopySep::Blank)
        .scroll_x()
        .child(row().child(boxed.child(grid)))
}
