//! Tables: a grid whose columns are as wide as their text, shrink towards their longest word
//! when the table is narrow, and, when even that is too wide, run past the box of the table,
//! which scrolls along x.
//!
//! The core has a grid for this (`El::grid`, `Track::Auto`): the layout that already measures
//! text finds the widths, so the crate needs no font of its own and no second pass, and a column
//! is re-measured when its text wraps differently. The box of the table sits in a row so that
//! it is as wide as its columns and no wider.

use weft::{CopySep, El, Track, col, el, row};

use crate::block::{Cell, MAX_TABLE_CELLS, Table};
use crate::style::TableRules;
use crate::view::{Ctx, align_of, runs_el};

/// How many columns and rows (without the header's) of a table are drawn.
pub(crate) fn grid_dims(tb: &Table) -> (usize, usize) {
    let max_row_len = tb.rows.iter().map(Vec::len).max().unwrap_or(0);
    let columns = tb
        .aligns
        .len()
        .max(tb.head.len())
        .max(max_row_len)
        .clamp(1, MAX_TABLE_CELLS);
    let max_body_rows = (MAX_TABLE_CELLS / columns).saturating_sub(1);
    let body_rows = tb.rows.len().min(max_body_rows);
    (columns, body_rows)
}

pub(crate) fn table<S: 'static>(tb: &Table, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let p = &t.prose;
    let c = &t.colors;
    let (columns, body_rows) = grid_dims(tb);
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
    let mut cells = Vec::with_capacity(columns.saturating_mul(body_rows + 1));
    for j in 0..columns {
        cells.push(cell(&tb.head, j, true, 0));
    }
    for (i, row) in tb.rows.iter().take(body_rows).enumerate() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{Align, Run};
    use crate::view::{Favicons, Opts, Pictures, Words};

    fn run(text: &str) -> Cell {
        vec![Run {
            text: text.to_string(),
            flags: 0,
            link: None,
        }]
    }

    #[test]
    fn grid_dims_caps_adversarial_columns_and_sparse_rows() {
        let wide = Table {
            aligns: vec![Align::Start; 250_000],
            head: vec![run("a"); 2],
            rows: vec![vec![run("x")]; 100],
        };
        let (cols, rows) = grid_dims(&wide);
        assert_eq!(cols, MAX_TABLE_CELLS);
        assert_eq!(rows, 0);
        assert!(cols * (rows + 1) <= MAX_TABLE_CELLS);

        let sparse = Table {
            aligns: vec![Align::Start; 10_000],
            head: vec![run("h"); 10_000],
            rows: vec![vec![run("x")]; 10_000],
        };
        let (cols, rows) = grid_dims(&sparse);
        assert_eq!(cols, 10_000);
        assert_eq!(rows, 1);
        assert_eq!(cols * (rows + 1), MAX_TABLE_CELLS);

        let empty_body = Table {
            aligns: vec![Align::Start; 4],
            head: Vec::new(),
            rows: Vec::new(),
        };
        assert_eq!(grid_dims(&empty_body), (4, 0));
    }

    #[test]
    fn adversarial_sparse_table_view_builds_within_cell_cap() {
        let sparse = Table {
            aligns: vec![Align::Start; 10_000],
            head: vec![run("h"); 10_000],
            rows: vec![vec![run("x")]; 10_000],
        };
        let theme = weft::Theme::light();
        let words = Words::default();
        let opts: Opts<()> = Opts {
            key: "md".to_string(),
            on_link: None,
            on_link_hover: None,
            on_task: None,
            on_image: None,
            on_favicon: None,
            image_max_height: None,
            wrap_code: false,
            code_max_height: None,
            readable_width: None,
            break_words: true,
            style: crate::style::MdStyle::default(),
            copied: Default::default(),
        };
        let pics = Pictures::new();
        let favicons = Favicons::new();
        let cx = Ctx::new(&theme, &words, &opts, 0, &pics, &favicons);
        let t0 = std::time::Instant::now();
        let _el = table(&sparse, "md/b1".to_string(), &cx);
        assert!(
            t0.elapsed().as_secs() < 2,
            "sparse table view took {:?}",
            t0.elapsed()
        );

        let wide = Table {
            aligns: vec![Align::Start; 250_000],
            head: vec![run("a"); 2],
            rows: vec![vec![run("x")]; 100],
        };
        let t1 = std::time::Instant::now();
        let _el = table(&wide, "md/b2".to_string(), &cx);
        assert!(
            t1.elapsed().as_secs() < 2,
            "250k-column table view took {:?}",
            t1.elapsed()
        );
    }
}
