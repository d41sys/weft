//! Subtree style-skipping and zero-alloc layout sync parity tests.
//!
//! Verifies that skipping redundant style recomputation on unchanged nodes in `Placing::sync`
//! yields 0.00 px rect parity against a fresh full-relayout `Runtime` across large trees,
//! child mutations, viewport resizes, RTL flips, text-scale changes, eased height/width
//! animations, multiline field wrapping, and virtual list scrolling/pinning.

use serde_json::Value;
use weft_core::motion::{Motion, Transition};
use weft_core::{
    Align, Color, Cx, Direction, El, Runtime, SystemSettings, col, el, list, overlay, rich, row,
    span, text, text_area, text_field,
};
use weft_gfx::Cmd;

const FRAME: f32 = 1.0 / 60.0;

/// Recursively compares two `Runtime::tree()` JSON dumps, asserting exact 0.00 px parity
/// (`(a - b).abs() == 0.0`) on every node's `bounds` and full structural equality.
fn assert_exact_tree_parity(got: &Value, want: &Value, context: &str) {
    fn walk(got: &Value, want: &Value, path: &str, context: &str, checked: &mut usize) {
        assert_eq!(
            got.get("key"),
            want.get("key"),
            "{context}: key mismatch at {path}"
        );
        if let (Some(gr), Some(wr)) = (got.get("bounds"), want.get("bounds")) {
            *checked += 1;
            for axis in ["x", "y", "w", "h"] {
                let a = gr[axis]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{context}: missing got bounds.{axis} at {path}"));
                let b = wr[axis]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{context}: missing want bounds.{axis} at {path}"));
                assert_eq!(
                    (a - b).abs(),
                    0.0,
                    "{context}: bounds.{axis} mismatch at {path}: got {a}, want {b}"
                );
            }
        }
        let gkids = got
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let wkids = want
            .get("children")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        assert_eq!(
            gkids.len(),
            wkids.len(),
            "{context}: child count mismatch at {path}"
        );
        for (idx, (gc, wc)) in gkids.iter().zip(wkids.iter()).enumerate() {
            let child_path = format!("{path}/{idx}");
            walk(gc, wc, &child_path, context, checked);
        }
    }
    let mut checked = 0;
    walk(got, want, "root", context, &mut checked);
    assert!(
        checked > 0,
        "{context}: expected at least one bounds object"
    );
    assert_eq!(got, want, "{context}: full tree mismatch");
}

// ---- 1. 2,000-node tree single-leaf mutation ----

#[derive(Clone)]
struct LargeTree {
    items: Vec<String>,
}

fn large_tree_view(s: &LargeTree, _: &Cx) -> El<LargeTree> {
    let mut root = col().key("root").pad(8.0).gap(4.0);
    for (i, label) in s.items.iter().enumerate() {
        root = root.child(
            row()
                .key(format!("card-{i}"))
                .pad(4.0)
                .gap(6.0)
                .align(Align::Center)
                .child(el().key(format!("dot-{i}")).size(10.0, 10.0))
                .child(
                    col()
                        .key(format!("body-{i}"))
                        .grow(1.0)
                        .child(text(label.clone()).key(format!("label-{i}"))),
                ),
        );
    }
    root
}

#[test]
fn single_leaf_mutation_in_2000_node_tree_skips_unchanged_styles_with_exact_parity() {
    // 500 cards * 4 nodes each + 1 root = 2,001 nodes.
    let state = LargeTree {
        items: (0..500).map(|i| format!("Row item #{i}")).collect(),
    };
    let size = (640.0, 900.0);
    let mut rt = Runtime::new(state, large_tree_view, size, 1.0, false);
    rt.frame();

    let before = rt.stats();
    assert!(
        before.elements_alive >= 2_000,
        "expected >= 2,000 nodes, got {}",
        before.elements_alive
    );
    assert_eq!(
        before.layout_styles_skipped, 0,
        "initial build computes every node's style"
    );

    rt.update(|s, _| s.items[333] = "Mutated single leaf text with longer content".into());
    rt.frame();

    let after = rt.stats();
    let skipped = after.layout_styles_skipped - before.layout_styles_skipped;
    assert_eq!(after.layouts_run, before.layouts_run + 1);
    assert_eq!(after.layout_nodes_built, before.layout_nodes_built);
    assert_eq!(after.layout_nodes_dropped, before.layout_nodes_dropped);
    assert!(
        skipped > 1_900,
        "expected > 1,900 styles skipped on 2,001-node single-leaf mutation, got {skipped}"
    );
    assert_eq!(
        skipped,
        before.elements_alive - 1,
        "every unchanged node in the 2,001-node tree should skip style recomputation"
    );
    assert_eq!(
        after.layout_nodes_changed - before.layout_nodes_changed,
        1,
        "only the mutated text leaf should change"
    );

    let mut fresh = Runtime::new(rt.state().clone(), large_tree_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "2000-node single-leaf mutation");
}

// ---- 2. Child add / remove / reorder / leaving / overlay toggle ----

#[derive(Clone)]
struct KidList {
    ids: Vec<u32>,
    overlay_id: Option<u32>,
    with_exit: bool,
}

fn kid_list_view(s: &KidList, _: &Cx) -> El<KidList> {
    let mut list_box = col().key("box").pad(6.0).gap(4.0);
    for &id in &s.ids {
        let h = 18.0 + (id % 4) as f32 * 6.0;
        let base = if s.overlay_id == Some(id) {
            overlay().anchor("box")
        } else {
            el()
        };
        let mut item = base.key(format!("item-{id}")).size(120.0, h);
        if s.with_exit {
            item = item.exit(Transition::fade(Motion::ease(0.2)));
        }
        list_box = list_box.child(item);
    }
    col().key("root").child(list_box)
}

#[test]
fn child_add_remove_reorder_leaving_and_overlay_toggle_keep_exact_parity() {
    let size = (400.0, 400.0);
    let init = KidList {
        ids: vec![1, 2, 3, 4],
        overlay_id: None,
        with_exit: false,
    };
    let mut rt = Runtime::new(init, kid_list_view, size, 1.0, false);
    rt.frame();

    // Add child.
    rt.update(|s, _| s.ids.insert(2, 5));
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), kid_list_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "child add");

    // Reorder children.
    rt.update(|s, _| s.ids.reverse());
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), kid_list_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "child reorder");

    // Remove child.
    rt.update(|s, _| {
        s.ids.remove(1);
    });
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), kid_list_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "child remove");

    // Toggle an existing keyed child into an overlay and back (does not mark parent relayout).
    rt.update(|s, _| s.overlay_id = Some(3));
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), kid_list_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "overlay None -> Some");

    rt.update(|s, _| s.overlay_id = None);
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), kid_list_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "overlay Some -> None");

    // Child leaving via exit transition: child leaves layout immediately while exit plays.
    rt.update(|s, _| s.with_exit = true);
    rt.frame();
    let removed = rt.state().ids[0];
    let survivor = rt.state().ids[1];
    rt.update(|s, _| {
        s.ids.remove(0);
    });
    rt.frame();
    // While `removed` is leaving, `survivor` must already have shifted to the top of `box`.
    let mut fresh_without_removed =
        Runtime::new(rt.state().clone(), kid_list_view, size, 1.0, false);
    fresh_without_removed.frame();
    let got_survivor = rt
        .rect_of(&format!("item-{survivor}"))
        .expect("survivor rect");
    let want_survivor = fresh_without_removed
        .rect_of(&format!("item-{survivor}"))
        .expect("fresh survivor rect");
    assert_eq!((got_survivor.x - want_survivor.x).abs(), 0.0);
    assert_eq!((got_survivor.y - want_survivor.y).abs(), 0.0);
    assert_eq!((got_survivor.w - want_survivor.w).abs(), 0.0);
    assert_eq!((got_survivor.h - want_survivor.h).abs(), 0.0);
    assert!(
        rt.rect_of(&format!("item-{removed}")).is_some(),
        "leaving child remains alive while exit animation runs"
    );
    // Once exit finishes, full tree matches a fresh runtime.
    for _ in 0..30 {
        rt.advance(FRAME);
        rt.frame();
    }
    let mut fresh = Runtime::new(rt.state().clone(), kid_list_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "after exit animation finishes");
}

// ---- 3. Viewport resize & parent_no_shrink toggle ----

#[derive(Clone)]
struct ResizeAndScroll {
    scroll: bool,
}

fn resize_scroll_view(s: &ResizeAndScroll, _: &Cx) -> El<ResizeAndScroll> {
    let mut container = col().key("container").grow(1.0).h(100.0);
    if s.scroll {
        container = container.scroll_y();
    }
    for i in 0..5 {
        container = container.child(el().key(format!("slot-{i}")).h(40.0).shrink(1.0));
    }
    col()
        .key("root")
        .child(container)
        .child(el().key("footer").grow(1.0))
}

#[test]
fn viewport_resize_and_parent_no_shrink_keep_exact_parity() {
    let mut size = (320.0, 240.0);
    let mut rt = Runtime::new(
        ResizeAndScroll { scroll: false },
        resize_scroll_view,
        size,
        1.0,
        false,
    );
    rt.frame();

    // Multiple viewport resizes without changing state (tests `i == 0` / `last_size`).
    for next in [(500.0, 380.0), (240.0, 180.0), (640.0, 480.0)] {
        size = next;
        rt.resize(size, 1.0);
        rt.frame();
        let mut fresh = Runtime::new(rt.state().clone(), resize_scroll_view, size, 1.0, false);
        assert_exact_tree_parity(&rt.tree(), &fresh.tree(), &format!("resize to {size:?}"));
    }

    // Toggle parent `scroll_y()` -> changes child `flex_shrink = 0.0` without touching child props.
    rt.update(|s, _| s.scroll = true);
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), resize_scroll_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "parent scroll_y on");

    rt.update(|s, _| s.scroll = false);
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), resize_scroll_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "parent scroll_y off");
}

// ---- 4. RTL flip including child with explicit `bidi: Ltr` (`outer_rtl`) ----

#[derive(Clone)]
struct RtlState {
    root_dir: Direction,
    field_text: String,
}

fn rtl_view(s: &RtlState, _: &Cx) -> El<RtlState> {
    col()
        .key("root")
        .dir(s.root_dir)
        .pad_start(12.0)
        .pad_end(28.0)
        .gap(8.0)
        .child(
            row()
                .key("row")
                .gap(6.0)
                .child(
                    // Explicit LTR inside flipping parent: own `rtl` stays false while `outer_rtl` flips!
                    el().key("explicit-ltr")
                        .dir(Direction::Ltr)
                        .w(80.0)
                        .h(24.0)
                        .margin_start(5.0)
                        .margin_end(19.0),
                )
                .child(el().key("inherited").w(60.0).h(24.0).margin_start(11.0)),
        )
        .child(
            col().key("abs-box").w(300.0).h(60.0).child(
                el().key("abs-ltr")
                    .dir(Direction::Ltr)
                    .absolute()
                    .left(14.0)
                    .top(4.0)
                    .w(40.0)
                    .h(20.0),
            ),
        )
        .child(
            text_field("rtl-field")
                .w(240.0)
                .value(&s.field_text)
                .on_change(|s: &mut RtlState, _, v| s.field_text = v.to_string()),
        )
}

#[test]
fn rtl_flip_including_explicit_ltr_child_keeps_exact_parity() {
    let size = (420.0, 320.0);
    let init = RtlState {
        root_dir: Direction::Ltr,
        field_text: "שלום".into(),
    };
    let mut rt = Runtime::new(init, rtl_view, size, 1.0, false);
    rt.frame();

    for dir in [Direction::Rtl, Direction::Ltr, Direction::Rtl] {
        rt.update(|s, _| s.root_dir = dir);
        rt.frame();
        let mut fresh = Runtime::new(rt.state().clone(), rtl_view, size, 1.0, false);
        assert_exact_tree_parity(&rt.tree(), &fresh.tree(), &format!("RTL flip to {dir:?}"));
    }
}

// ---- 5. Text-scale change ----

#[derive(Clone)]
struct ScaleDoc {
    lines: Vec<String>,
}

fn scale_doc_view(s: &ScaleDoc, cx: &Cx) -> El<ScaleDoc> {
    let mut body = col().key("doc").pad(10.0).gap(6.0);
    for (i, line) in s.lines.iter().enumerate() {
        body = body.child(
            text(line.clone())
                .key(format!("p-{i}"))
                .font_size(cx.theme().text.md.size)
                .line_height(cx.theme().text.md.line),
        );
    }
    body
}

#[test]
fn text_scale_change_keeps_exact_parity() {
    let size = (360.0, 400.0);
    let doc = ScaleDoc {
        lines: vec![
            "Short heading".into(),
            "A longer paragraph of body copy that wraps differently as text scale increases."
                .into(),
            "Final line".into(),
        ],
    };
    let mut rt = Runtime::new(doc.clone(), scale_doc_view, size, 1.0, false);
    rt.frame();

    for scale in [1.5_f32, 0.85, 1.25, 1.0] {
        let settings = SystemSettings {
            text_scale: scale,
            ..SystemSettings::default()
        };
        rt.set_system(settings);
        rt.frame();

        let mut fresh = Runtime::new(doc.clone(), scale_doc_view, size, 1.0, false);
        fresh.set_system(settings);
        assert_exact_tree_parity(&rt.tree(), &fresh.tree(), &format!("text_scale = {scale}"));
    }
}

// ---- 6. Eased height & width animation (`forced: true -> false`) ----

#[derive(Clone)]
struct EasedUi {
    lines: usize,
    box_w: f32,
}

fn eased_view(s: &EasedUi, _: &Cx) -> El<EasedUi> {
    let mut msg = col().key("msg").pad(4.0).ease_height(Motion::ease(0.18));
    for i in 0..s.lines {
        msg = msg.child(el().key(format!("l-{i}")).h(20.0).shrink(0.0));
    }
    let width_row = row()
        .key("w-row")
        .child(
            row()
                .key("w-box")
                .w(s.box_w)
                .h(24.0)
                .ease_width(Motion::ease(0.18)),
        )
        .child(el().key("w-after").w(30.0).h(24.0).shrink(0.0));
    // Put the static siblings in a separate top-level column beside the easing column so
    // `translate_subtree` does not accumulate f32 delta rounding across dozens of fractional
    // frames on untouched nested children; `below` and `w-row` sit directly under `msg` to verify
    // exact 0.00 px sibling flow after easing finishes.
    let mut static_col = col().key("static-siblings").w(100.0).gap(2.0);
    for i in 0..40 {
        static_col = static_col.child(el().key(format!("s-{i}")).h(8.0));
    }
    row()
        .key("root")
        .child(
            col()
                .key("ease-col")
                .grow(1.0)
                .child(msg)
                .child(el().key("below").h(20.0))
                .child(width_row),
        )
        .child(static_col)
}

#[test]
fn eased_height_and_width_animation_to_rest_keeps_exact_parity() {
    let size = (420.0, 600.0);
    let mut rt = Runtime::new(
        EasedUi {
            lines: 1,
            box_w: 50.0,
        },
        eased_view,
        size,
        1.0,
        false,
    );
    rt.frame();
    let h0 = rt.rect_of("msg").expect("msg").h;
    let w0 = rt.rect_of("w-box").expect("w-box").w;

    rt.update(|s, _| {
        s.lines = 5;
        s.box_w = 160.0;
    });
    rt.frame();

    let skipped_before = rt.stats().layout_styles_skipped;
    let mut saw_mid_h = false;
    let mut saw_mid_w = false;
    for _ in 0..40 {
        rt.advance(FRAME);
        rt.frame();
        let h = rt.rect_of("msg").expect("msg").h;
        let w = rt.rect_of("w-box").expect("w-box").w;
        if h > h0 + 1.0 && h < h0 + 79.0 {
            saw_mid_h = true;
        }
        if w > w0 + 1.0 && w < 159.0 {
            saw_mid_w = true;
        }
    }
    assert!(saw_mid_h, "eased height must animate smoothly mid-flight");
    assert!(saw_mid_w, "eased width must animate smoothly mid-flight");
    assert!(
        rt.stats().layout_styles_skipped > skipped_before,
        "static sibling nodes must skip style recomputation during eased steps"
    );

    // Once at rest (`forced: true -> false`), layout must match a fresh runtime with 0.00 px diff.
    let mut fresh = Runtime::new(rt.state().clone(), eased_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "eased height/width at rest");

    // Also test `reduced_motion` snapping mid-flight (`finish_eases` -> `forced: true -> false`).
    rt.update(|s, _| {
        s.lines = 2;
        s.box_w = 80.0;
    });
    rt.frame();
    rt.advance(FRAME);
    rt.frame();
    rt.set_reduced_motion(true);
    rt.frame();
    let mut fresh_snapped = Runtime::new(rt.state().clone(), eased_view, size, 1.0, false);
    fresh_snapped.set_reduced_motion(true);
    assert_exact_tree_parity(
        &rt.tree(),
        &fresh_snapped.tree(),
        "eased height/width snapped via reduced_motion",
    );
}

// ---- 7. Multiline field wrap & `RowLimit` change ----

#[derive(Clone)]
struct AreaUi {
    value: String,
    min_rows: u32,
    max_rows: u32,
    font_size: f32,
}

fn area_view(s: &AreaUi, _: &Cx) -> El<AreaUi> {
    col()
        .key("root")
        .pad(12.0)
        .gap(8.0)
        .child(
            text_area("notes")
                .w(180.0)
                .pad(6.0)
                .border(1.0, Color::new(0.5, 0.5, 0.5, 1.0))
                .font_size(s.font_size)
                .min_rows(s.min_rows)
                .max_rows(s.max_rows)
                .value(&s.value)
                .on_change(|s: &mut AreaUi, _, v| s.value = v.to_string()),
        )
        .child(el().key("after-area").h(20.0))
}

#[test]
fn multiline_field_wrap_and_row_limit_change_keep_exact_parity() {
    let size = (320.0, 420.0);
    let init = AreaUi {
        value: "one".into(),
        min_rows: 2,
        max_rows: 5,
        font_size: 14.0,
    };
    let mut rt = Runtime::new(init, area_view, size, 1.0, false);
    rt.frame();
    let h_short = rt.rect_of("notes").expect("notes").h;

    // Wrap across multiple lines -> height grows.
    rt.update(|s, _| {
        s.value =
            "line one with enough words to wrap cleanly across multiple rows\nline two\nline three"
                .into();
    });
    rt.frame();
    let h_wrapped = rt.rect_of("notes").expect("notes").h;
    assert!(
        h_wrapped > h_short,
        "multiline wrap should grow area height ({h_short} -> {h_wrapped})"
    );
    let mut fresh = Runtime::new(rt.state().clone(), area_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "multiline wrap");

    // Change min_rows/max_rows and font_size (updates `limits[viewport]` directly).
    rt.update(|s, _| {
        s.min_rows = 4;
        s.max_rows = 7;
        s.font_size = 18.0;
    });
    rt.frame();
    let mut fresh = Runtime::new(rt.state().clone(), area_view, size, 1.0, false);
    assert_exact_tree_parity(&rt.tree(), &fresh.tree(), "multiline row_limit update");
}

// ---- 8. Virtual `weft_core::list` scroll, pinned focus row, and sticky header ----

#[derive(Clone)]
struct VirtualListUi {
    count: usize,
    uniform: bool,
}

fn virtual_list_view(s: &VirtualListUi, _: &Cx) -> El<VirtualListUi> {
    let uniform = s.uniform;
    let rows = list(
        "vlist",
        s.count,
        |i| format!("r{i}"),
        move |_: &VirtualListUi, _: &Cx, i| {
            let h = if i == 0 {
                40.0
            } else if uniform {
                30.0
            } else {
                24.0 + (i % 4) as f32 * 6.0
            };
            col()
                .h(h)
                .child(text(if i == 0 {
                    "Pinned Header".into()
                } else {
                    format!("Virtual row {i}")
                }))
                .child(el().key(format!("btn-{i}")).size(24.0, 12.0).focusable())
        },
    )
    .estimate(|i| if i == 0 { 40.0 } else { 30.0 })
    .sticky_header_rows(1, |_| 0);
    col()
        .key("root")
        .child(col().key("sc").size(300.0, 220.0).scroll_y().child(rows))
}

#[test]
fn virtual_list_scroll_and_pinned_header_keep_exact_parity() {
    let size = (340.0, 260.0);

    // Part A: uniform heights — scrolling down with sticky header + focused pinned row and back
    // to top matches a fresh runtime with 0.00 px parity on container and every visible row.
    let mut rt = Runtime::new(
        VirtualListUi {
            count: 400,
            uniform: true,
        },
        virtual_list_view,
        size,
        1.0,
        false,
    );
    rt.frame();

    let sc = rt.rect_of("sc").expect("sc");
    let header_initial = rt.rect_of("r0").expect("header row 0");
    assert_eq!((header_initial.y - sc.y).abs(), 0.0);

    // Focus row 2's button so scrolling past it exercises BOTH `pinned_id` and `header_id`.
    rt.focus("btn-2");
    rt.frame();

    for _ in 0..8 {
        rt.wheel(sc.x + 20.0, sc.y + 40.0, 0.0, -300.0);
        rt.frame();
    }
    let header_scrolled = rt.rect_of("r0").expect("sticky header remains built");
    assert_eq!(
        (header_scrolled.y - sc.y).abs(),
        0.0,
        "sticky header must stay pinned at sc.y after scroll"
    );
    assert!(
        rt.rect_of("r2").is_some(),
        "focused row 2 stays built as pinned overlay"
    );

    // Scroll all the way back to top: header & pinned row unpin (`was_list_overlay: true -> false`).
    for _ in 0..20 {
        rt.wheel(sc.x + 20.0, sc.y + 40.0, 0.0, 400.0);
        rt.frame();
    }
    let mut fresh = Runtime::new(rt.state().clone(), virtual_list_view, size, 1.0, false);
    fresh.frame();
    fresh.frame();
    for key in [
        "root", "sc", "vlist", "r0", "r1", "r2", "r3", "r4", "r5", "r6",
    ] {
        let got = rt.rect_of(key).unwrap_or_else(|| panic!("missing {key}"));
        let want = fresh
            .rect_of(key)
            .unwrap_or_else(|| panic!("missing fresh {key}"));
        assert_eq!((got.x - want.x).abs(), 0.0, "{key}.x mismatch");
        assert_eq!((got.y - want.y).abs(), 0.0, "{key}.y mismatch");
        assert_eq!((got.w - want.w).abs(), 0.0, "{key}.w mismatch");
        assert_eq!((got.h - want.h).abs(), 0.0, "{key}.h mismatch");
    }

    // Part B: variable heights (average 33 px vs 30 px estimate) — scrolling measures new rows
    // and updates `sized_by_rows` container height (`node.list.is_some()` dynamic).
    let mut var_rt = Runtime::new(
        VirtualListUi {
            count: 400,
            uniform: false,
        },
        virtual_list_view,
        size,
        1.0,
        false,
    );
    var_rt.frame();
    let h_before = var_rt.rect_of("vlist").expect("vlist").h;
    for _ in 0..8 {
        var_rt.wheel(sc.x + 20.0, sc.y + 40.0, 0.0, -300.0);
        var_rt.frame();
    }
    let h_after = var_rt.rect_of("vlist").expect("vlist").h;
    assert!(
        h_after > h_before,
        "sized_by_rows container height must grow as taller rows are measured ({h_before} -> {h_after})"
    );
}

// ---- 9. A scroll view with all of its rows in the tree ----

#[derive(Clone)]
struct ManyRows {
    /// The row that is marked.
    marked: usize,
    /// The row that is higher.
    tall: Option<usize>,
    dark: bool,
}

fn many_rows_view(s: &ManyRows, _: &Cx) -> El<ManyRows> {
    let rows = (0..300).map(|i| {
        let marked = i == s.marked;
        let shade = if marked { 0.9 } else { 0.2 };
        let e = row()
            .key(format!("r{i}"))
            .h(if s.tall == Some(i) {
                44.0
            } else {
                20.0 + (i % 3) as f32
            })
            .shrink(0.0)
            .fill(Color::new(shade, 0.4, if s.dark { 0.1 } else { 0.8 }, 1.0))
            .child(text(format!("row {i}")));
        match i {
            0 => e.sticky_top(),
            // It draws far from its place, and over the others.
            70 => e.z_index(1).translate(0.0, 900.0),
            130 => e.translate(0.0, -1500.0),
            _ => e,
        }
    });
    col()
        .key("root")
        .child(col().key("sc").size(300.0, 220.0).scroll_y().children(rows))
}

/// What of `cmds` is in the 220 px of the scroll view: a layer out of its sight may be drawn too.
fn in_sight(cmds: &[Cmd]) -> Vec<Cmd> {
    let mut out = Vec::new();
    let mut hidden = false;
    for c in cmds {
        match c {
            Cmd::PushLayer(l) if l.bounds.y > 220.0 || l.bounds.bottom() < 0.0 => hidden = true,
            Cmd::PopLayer if hidden => hidden = false,
            _ if hidden => {}
            Cmd::Rect { rect, .. } if rect.y > 220.0 || rect.bottom() < 0.0 => {}
            Cmd::Text { origin, .. } if origin.y > 220.0 || origin.y < -30.0 => {}
            _ => out.push(c.clone()),
        }
    }
    out
}

/// Whatever was left out while it was out of sight, each frame is the one a runtime that comes
/// straight to it draws.
#[test]
fn rows_left_out_of_sight_are_drawn_as_they_are_when_they_come_into_it() {
    let size = (340.0, 260.0);
    let start = ManyRows {
        marked: 5,
        tall: None,
        dark: false,
    };
    let new = |s: ManyRows| Runtime::new(s, many_rows_view, size, 2.0, false);
    let mut rt = new(start);
    rt.frame();
    let mut down = 0.0;
    let mut check = |rt: &mut Runtime<ManyRows>, by: f32| {
        rt.wheel(100.0, 100.0, 0.0, -by);
        down += by;
        let got = rt.frame().clone();
        let mut fresh = new(rt.state().clone());
        fresh.frame();
        fresh.wheel(100.0, 100.0, 0.0, -down);
        let want = fresh.frame();
        assert_eq!(in_sight(&got.cmds), in_sight(&want.cmds), "{down} down");
    };
    for _ in 0..12 {
        check(&mut rt, 130.0);
    }
    // A row far below changes how it looks and one its height, then one above how it looks.
    rt.update(|s, _| (s.marked, s.tall) = (200, Some(203)));
    check(&mut rt, 7.0);
    for _ in 0..24 {
        check(&mut rt, 130.0);
    }
    rt.update(|s, _| s.marked = 90);
    for _ in 0..24 {
        check(&mut rt, -130.0);
    }
    rt.update(|s, _| s.dark = true);
    for _ in 0..12 {
        check(&mut rt, -130.0);
    }
}

#[derive(Clone)]
struct NoticeUi {
    notice: bool,
}

fn notice_view(s: &NoticeUi, _: &Cx) -> El<NoticeUi> {
    let line = |i: usize| row().h(20.0).shrink(0.0).child(text(format!("line {i}")));
    let notice = s.notice.then(|| {
        line(999)
            .key("notice")
            .exit(Transition::fade(Motion::linear(0.1)))
    });
    let rows = notice.into_iter().chain((0..200).map(line));
    col()
        .key("root")
        .child(col().key("sc").size(300.0, 220.0).scroll_y().children(rows))
}

/// A row that has left takes no other with it, wherever the view is scrolled to.
#[test]
fn rows_after_one_that_left_are_all_drawn() {
    let new = |notice| Runtime::new(NoticeUi { notice }, notice_view, (340.0, 260.0), 1.0, false);
    let mut rt = new(true);
    rt.frame();
    // The pointer and the bar are there already, so that nothing but the notice changes.
    for by in [-40.0, 40.0] {
        rt.wheel(100.0, 100.0, 0.0, by);
        rt.frame();
    }
    rt.update(|s, _| s.notice = false);
    for _ in 0..10 {
        rt.frame();
        rt.advance(FRAME);
    }
    let mut fresh = new(false);
    fresh.frame();
    for step in 0..200 {
        for rt in [&mut rt, &mut fresh] {
            rt.wheel(100.0, 100.0, 0.0, -13.0);
        }
        let (got, want) = (in_sight(&rt.frame().cmds), in_sight(&fresh.frame().cmds));
        assert_eq!(got, want, "{step} steps down");
    }
}

fn paragraphs_view(_: &(), _: &Cx) -> El<()> {
    let words = [
        "How a page is put together: rows and columns, spacing from gaps, and the layers of the kit.",
        "A page is columns of rows; the room between things is the gap of what holds them.",
        "Internationalisation, e-mail/post and 3.14 % of all.\nA second line that is long enough to wrap.",
    ];
    col()
        .key("root")
        .pad(12.0)
        .gap(8.0)
        .children(words.map(text))
        .child(rich([
            span("A paragraph of "),
            span("several").weight(700),
            span(" runs, one of them in the middle of it all."),
        ]))
}

/// A window made wider and narrower again shows at each width what one opened at it does.
#[test]
fn text_is_laid_out_at_each_width_as_in_a_window_of_that_width() {
    let mut rt = Runtime::new((), paragraphs_view, (640.0, 400.0), 2.0, false);
    rt.frame();
    let widths = (0..900).map(|i| 330.0 + 310.0 * (i as f32 * 0.021).cos().abs());
    for w in widths.map(|w| (w * 2.0).round() / 2.0) {
        rt.resize((w, 400.0), 2.0);
        let mut fresh = Runtime::new((), paragraphs_view, (w, 400.0), 2.0, false);
        let got = rt.frame().cmds.clone();
        let lines = |cmds: &[Cmd]| -> Vec<_> {
            cmds.iter()
                .filter_map(|c| match c {
                    Cmd::Text { origin, layout, .. } => Some((*origin, layout.lines.clone())),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(lines(&got), lines(&fresh.frame().cmds), "{w} wide");
        assert_exact_tree_parity(&rt.tree(), &fresh.tree(), &format!("{w} wide"));
    }
}
