//! Numbers for scrolling a hundred thousand rows: the time a frame takes (view, layout, build of
//! the rows that came into view) while the wheel turns, and how much is built. Ignored by default;
//!
//! ```text
//! cargo test -p weft-kit --release --test data_bench -- --ignored --nocapture
//! ```

use std::time::Instant;
use weft::{Cx, El, Runtime, col, text};
use weft_kit::{Column, Diff, DiffModel, Table, TableModel, Tree, TreeModel, TreeNode};

const N: usize = 100_000;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p) as usize]
}

/// Turns the wheel `steps` times by `dy` and times each frame; prints and returns (mean, p95, max) ms.
fn scroll<S: 'static>(name: &str, rt: &mut Runtime<S>, steps: usize, dy: f32) -> (f64, f64, f64) {
    // A few frames to warm the caches the way a window has.
    for _ in 0..20 {
        rt.wheel(100.0, 200.0, 0.0, -dy);
        rt.frame();
    }
    let mut ms = Vec::with_capacity(steps);
    let mut built = 0;
    for _ in 0..steps {
        let t = Instant::now();
        rt.wheel(100.0, 200.0, 0.0, -dy);
        rt.frame();
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
        built = built.max(rt.stats().elements_alive);
    }
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    let (p95, max) = (percentile(&ms, 0.95), *ms.last().unwrap());
    println!(
        "{name}: {steps} frames, {dy} px each: mean {mean:.3} ms, p95 {p95:.3} ms, max {max:.3} ms, elements alive at most {built}"
    );
    (mean, p95, max)
}

struct T {
    table: TableModel,
}

fn table_view(s: &T, cx: &Cx) -> El<T> {
    col().pad(8.0).child(
        Table::new(
            "t",
            "Items",
            &[
                Column::new("a", "A").width(160.0),
                Column::new("b", "B").width(120.0),
                Column::new("c", "C").width(120.0),
            ],
            N,
            |i| i as u64,
            |_: &T, _: &Cx, pos, c| text(format!("cell {pos}.{c}")),
            &s.table,
            |s| &s.table,
            |s| &mut s.table,
        )
        .height(400.0)
        .build(cx),
    )
}

#[test]
#[ignore = "a measurement, not a check"]
fn scrolling_a_table_of_a_hundred_thousand_rows() {
    let cols = [
        Column::new("a", "A"),
        Column::new("b", "B"),
        Column::new("c", "C"),
    ];
    let mut rt = Runtime::new(
        T {
            table: TableModel::new(&cols, true),
        },
        table_view,
        (700.0, 500.0),
        1.0,
        false,
    );
    let t = Instant::now();
    rt.frame();
    println!(
        "table: first frame {:.3} ms, {} rows built",
        t.elapsed().as_secs_f64() * 1000.0,
        rt.stats().rows_built
    );
    // A line at a time, and a flick of 3000 px (about 80 rows) that brings in a whole new screen.
    scroll("table, 40 px steps", &mut rt, 600, 40.0);
    scroll("table, 3000 px jumps", &mut rt, 300, 3000.0);
}

struct R {
    tree: TreeModel,
}

fn tree_view(s: &R, cx: &Cx) -> El<R> {
    col().pad(8.0).child(
        Tree::new(
            "tr",
            "Nodes",
            &s.tree,
            |s: &R| &s.tree,
            |s: &mut R| &mut s.tree,
        )
        .height(400.0)
        .build(cx),
    )
}

#[test]
#[ignore = "a measurement, not a check"]
fn scrolling_a_tree_of_a_hundred_thousand_open_items() {
    let mut tree = TreeModel::new(false);
    tree.set_roots([TreeNode::branch("root", "root")]);
    tree.set_children(
        "root",
        (0..N).map(|i| TreeNode::leaf(format!("n{i}"), format!("node {i}"))),
    );
    tree.expand("root");
    let mut rt = Runtime::new(R { tree }, tree_view, (700.0, 500.0), 1.0, false);
    rt.frame();
    scroll("tree, 40 px steps", &mut rt, 600, 40.0);
    scroll("tree, 3000 px jumps", &mut rt, 300, 3000.0);
}

struct D {
    diff: DiffModel,
}

fn diff_view(s: &D, cx: &Cx) -> El<D> {
    col().pad(8.0).child(
        Diff::new("d", "Changes", &s.diff, |s: &mut D| &mut s.diff)
            .height(400.0)
            .build(cx),
    )
}

#[test]
#[ignore = "a measurement, not a check"]
fn scrolling_a_diff_of_a_hundred_thousand_lines() {
    let line = |i: usize, changed: bool| {
        if changed {
            format!("let value_{i} = changed({i});\n")
        } else {
            format!("let value_{i} = original({i});\n")
        }
    };
    let old: String = (0..N).map(|i| line(i, false)).collect();
    let new: String = (0..N).map(|i| line(i, i % 3 == 0)).collect();
    let t = Instant::now();
    let diff = DiffModel::new(&old, &new).language("rs");
    println!(
        "diff: {N} lines compared in {:.1} ms ({} hunks)",
        t.elapsed().as_secs_f64() * 1000.0,
        diff.hunks().len()
    );
    let mut rt = Runtime::new(D { diff }, diff_view, (900.0, 500.0), 1.0, false);
    rt.frame();
    scroll("diff, 40 px steps", &mut rt, 600, 40.0);
    scroll("diff, 3000 px jumps", &mut rt, 300, 3000.0);
}
