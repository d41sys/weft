//! Regression tests for Issue #288: `DiffModel` context overflow, `Diff` gutter/fold ARIA,
//! `ScrollBar` NaN/Inf layout guards & `a11y_hidden`, and orientation + set-position ARIA on
//! `RadioGroup`, `Segmented`, and `Toolbar`.

#![forbid(unsafe_code)]

mod common;

use std::collections::HashMap;

use accesskit::{Action, ActionRequest, Node, NodeId, Orientation, Role as AkRole, TreeId};
use common::{has, list, node};
use serde_json::Value;
use weft::{Align, Cx, El, Point, Rect, Runtime, ScrollState, Size, col};
use weft_kit::{
    Choice, Diff, DiffLabels, DiffMode, DiffModel, RadioGroup, ScrollBar, Segmented, Toolbar,
    ToolbarItem,
};

fn numbered(n: usize, change: &[usize]) -> String {
    (0..n)
        .map(|i| {
            if change.contains(&i) {
                format!("let value_{i} = changed({i});\n")
            } else {
                format!("let value_{i} = original({i});\n")
            }
        })
        .collect()
}

fn find_json<'a>(n: &'a Value, key: &str) -> Option<&'a Value> {
    if n["key"] == key {
        return Some(n);
    }
    n["children"]
        .as_array()?
        .iter()
        .find_map(|c| find_json(c, key))
}

/// Returns `(ak_nodes_by_id, ak_id_by_key)` from a fresh AccessKit tree snapshot.
fn ak_snapshot<S: 'static>(
    rt: &mut Runtime<S>,
) -> (HashMap<NodeId, Node>, HashMap<String, NodeId>) {
    rt.set_a11y_active(true);
    let tree_json = rt.a11y_json().expect("a11y tree json");
    let update = rt.a11y_tree_update();
    let nodes: HashMap<NodeId, Node> = update.nodes.into_iter().collect();

    fn collect_keys(v: &Value, out: &mut HashMap<String, NodeId>) {
        if let (Some(key), Some(id)) = (v["key"].as_str(), v["id"].as_u64()) {
            out.insert(key.to_string(), NodeId(id));
        }
        if let Some(children) = v["children"].as_array() {
            for child in children {
                collect_keys(child, out);
            }
        }
    }

    let mut keys = HashMap::new();
    collect_keys(&tree_json, &mut keys);
    (nodes, keys)
}

fn assert_rect_finite(r: Rect, label: &str) {
    assert!(
        r.x.is_finite() && r.y.is_finite() && r.w.is_finite() && r.h.is_finite(),
        "{label} had non-finite rect: {r:?}"
    );
}

fn settle_rows<S: 'static>(rt: &mut Runtime<S>) {
    for _ in 0..4 {
        rt.frame();
    }
}

#[test]
fn diff_set_context_usize_max_does_not_panic_and_exposes_all_rows() {
    struct Ui {
        diff: DiffModel,
    }
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        col().child(
            Diff::new("d", "Diff", &s.diff, |s: &mut Ui| &mut s.diff)
                .height(600.0)
                .build(cx),
        )
    }

    let (old, new) = (numbered(20, &[]), numbered(20, &[10]));
    let mut diff = DiffModel::new(&old, &new);
    // Before expanding context, lines far from line 10 are folded.
    diff.set_context(usize::MAX);
    assert_eq!(diff.context(), usize::MAX);

    let mut rt = Runtime::new(Ui { diff }, view, (700.0, 700.0), 1.0, false);
    settle_rows(&mut rt);

    assert!(
        rt.rect_of("d:fold0").is_none(),
        "usize::MAX context must expose all rows with no folds"
    );
    assert!(rt.rect_of("d:0.0").is_some(), "first row must be visible");
    assert!(rt.rect_of("d:19.19").is_some(), "last row must be visible");

    // Also verify Split mode with usize::MAX context does not overflow.
    rt.update(|s, _| s.diff.set_mode(DiffMode::Split));
    settle_rows(&mut rt);
    assert!(rt.rect_of("d:fold0").is_none());
    assert!(rt.rect_of("d:0.0").is_some());
    assert!(rt.rect_of("d:19.19").is_some());
}

#[test]
fn diff_view_gutter_comment_fallback_and_fold_disclosure_aria() {
    struct Ui {
        diff: DiffModel,
        custom_labels: bool,
    }
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        let mut d = Diff::new("d", "Changes", &s.diff, |s: &mut Ui| &mut s.diff)
            .height(500.0)
            .on_comment(|_: &mut Ui, _, _| {});
        if s.custom_labels {
            d = d.labels(DiffLabels {
                comment: std::rc::Rc::new(|n| format!("Add review note to line {n}")),
                ..DiffLabels::default()
            });
        }
        col().child(d.build(cx))
    }

    let (old, new) = (numbered(40, &[]), numbered(40, &[0, 35]));
    let ui = Ui {
        diff: DiffModel::new(&old, &new),
        custom_labels: false,
    };
    let mut rt = Runtime::new(ui, view, (700.0, 600.0), 1.0, false);
    settle_rows(&mut rt);

    // Default DiffLabels has empty `comment`: every gutter comment button is named by its number.
    let c1_old = node(&mut rt, "d:0.-:o");
    assert_eq!(c1_old["role"], "button");
    assert_eq!(c1_old["name"], "1");
    let c1_new = node(&mut rt, "d:-.0:n");
    assert_eq!(c1_new["role"], "button");
    assert_eq!(c1_new["name"], "1");
    let c2_old = node(&mut rt, "d:1.1:o");
    assert_eq!(c2_old["name"], "2");

    // Fold button exposes collapsed disclosure state and Action::Expand.
    let fold_json = node(&mut rt, "d:fold5");
    assert_eq!(fold_json["role"], "button");
    assert!(
        has(&fold_json, "collapsed"),
        "fold button must report collapsed state: {fold_json}"
    );
    assert!(
        list(&fold_json, "actions").iter().any(|a| a == "expand"),
        "fold button must expose expand action: {fold_json}"
    );

    let (ak_nodes, ak_keys) = ak_snapshot(&mut rt);
    let fold_id = ak_keys["d:fold5"];
    let fold_node = &ak_nodes[&fold_id];
    assert_eq!(fold_node.role(), AkRole::Button);
    assert_eq!(fold_node.is_expanded(), Some(false));
    assert!(fold_node.supports_action(Action::Expand));

    // A custom `labels.comment` names the button with the line.
    rt.update(|s, _| s.custom_labels = true);
    settle_rows(&mut rt);
    assert_eq!(
        node(&mut rt, "d:0.-:o")["name"],
        "Add review note to line 1"
    );
    assert_eq!(
        node(&mut rt, "d:-.0:n")["name"],
        "Add review note to line 1"
    );

    // Triggering AccessKit Action::Expand on the fold opens it.
    let (_, ak_keys) = ak_snapshot(&mut rt);
    let fold_id = ak_keys["d:fold5"];
    assert!(rt.a11y_action(ActionRequest {
        action: Action::Expand,
        target_tree: TreeId::ROOT,
        target_node: fold_id,
        data: None,
    }));
    settle_rows(&mut rt);
    assert!(rt.rect_of("d:fold5").is_none());
    assert!(rt.rect_of("d:10.10").is_some());
}

#[test]
fn scrollbar_guards_non_finite_inputs_and_is_a11y_hidden_across_all_branches() {
    struct Ui;
    fn view(_: &Ui, cx: &Cx) -> El<Ui> {
        let valid_v = ScrollState {
            offset: Point::new(0.0, 50.0),
            content: Size::new(200.0, 600.0),
            viewport: Size::new(200.0, 200.0),
            at_end: false,
        };
        let valid_h = ScrollState {
            offset: Point::new(40.0, 0.0),
            content: Size::new(600.0, 200.0),
            viewport: Size::new(200.0, 200.0),
            at_end: false,
        };
        let no_overflow = ScrollState {
            offset: Point::new(0.0, 0.0),
            content: Size::new(100.0, 100.0),
            viewport: Size::new(200.0, 200.0),
            at_end: true,
        };
        let nan_view = ScrollState {
            offset: Point::new(0.0, 10.0),
            content: Size::new(200.0, 600.0),
            viewport: Size::new(200.0, f32::NAN),
            at_end: false,
        };
        let inf_content = ScrollState {
            offset: Point::new(0.0, 10.0),
            content: Size::new(200.0, f32::INFINITY),
            viewport: Size::new(200.0, 200.0),
            at_end: false,
        };
        let nan_offset = ScrollState {
            offset: Point::new(f32::NAN, 0.0),
            content: Size::new(600.0, 200.0),
            viewport: Size::new(200.0, 200.0),
            at_end: false,
        };
        col()
            .key("root")
            .align(Align::Start)
            .child(
                ScrollBar::vertical("sb-nan-thick", valid_v)
                    .thickness(f32::NAN)
                    .build(cx),
            )
            .child(
                ScrollBar::horizontal("sb-inf-thick", valid_h)
                    .thickness(f32::INFINITY)
                    .build(cx),
            )
            .child(ScrollBar::vertical("sb-hidden", no_overflow).build(cx))
            .child(ScrollBar::vertical("sb-nan-view", nan_view).build(cx))
            .child(ScrollBar::vertical("sb-inf-content", inf_content).build(cx))
            .child(ScrollBar::horizontal("sb-nan-offset", nan_offset).build(cx))
    }

    let mut rt = Runtime::new(Ui, view, (400.0, 800.0), 1.0, false);
    rt.frame();

    let all_keys = [
        "sb-nan-thick",
        "sb-inf-thick",
        "sb-hidden",
        "sb-nan-view",
        "sb-inf-content",
        "sb-nan-offset",
    ];
    for k in all_keys {
        let r = rt
            .rect_of(k)
            .unwrap_or_else(|| panic!("expected rect for {k}"));
        assert_rect_finite(r, k);
    }

    // Non-finite thickness falls back to 6.0 (track width/height = 6.0 + 4.0 = 10.0).
    let rv = rt.rect_of("sb-nan-thick").unwrap();
    assert!((rv.w - 10.0).abs() < 0.01, "expected 10.0, got {}", rv.w);
    assert!((rv.h - 200.0).abs() < 0.01, "expected 200.0, got {}", rv.h);

    let rh = rt.rect_of("sb-inf-thick").unwrap();
    assert!((rh.w - 200.0).abs() < 0.01, "expected 200.0, got {}", rh.w);
    assert!((rh.h - 10.0).abs() < 0.01, "expected 10.0, got {}", rh.h);

    // Non-finite view/content/offset degrade to empty elements (0x0).
    for k in [
        "sb-hidden",
        "sb-nan-view",
        "sb-inf-content",
        "sb-nan-offset",
    ] {
        let r = rt.rect_of(k).unwrap();
        assert_eq!(r.w, 0.0, "{k} width should be 0");
        assert_eq!(r.h, 0.0, "{k} height should be 0");
    }

    // Every ScrollBar branch (hidden, horizontal, vertical) is marked a11y_hidden and omits
    // its decorative thumb children from the AccessKit tree.
    let (ak_nodes, ak_keys) = ak_snapshot(&mut rt);
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().expect("a11y tree");
    for k in all_keys {
        let j = find_json(&tree, k).unwrap_or_else(|| panic!("expected node {k} in a11y tree"));
        assert!(
            has(j, "hidden"),
            "ScrollBar `{k}` must carry `hidden` a11y state: {j}"
        );
        let ak = &ak_nodes[&ak_keys[k]];
        assert!(
            ak.is_hidden(),
            "ScrollBar `{k}` AccessKit node must be hidden"
        );
        assert!(
            ak.children().is_empty(),
            "ScrollBar `{k}` must not expose thumb children to assistive tools"
        );
    }
}

#[test]
fn radio_group_segmented_and_toolbar_emit_orientation_and_set_position_aria() {
    struct Ui;
    fn view(_: &Ui, cx: &Cx) -> El<Ui> {
        col()
            .key("root")
            .w(500.0)
            .gap(12.0)
            .child(
                RadioGroup::new("rg-v", "Vertical plan", ["Free", "Team", "Enterprise"])
                    .selected(Some(1))
                    .build(cx),
            )
            .child(
                RadioGroup::new(
                    "rg-h",
                    "Horizontal size",
                    [Choice::new("S"), Choice::new("M")],
                )
                .horizontal()
                .selected(Some(0))
                .build(cx),
            )
            .child(
                Segmented::new("seg", "Layout", ["List", "Grid", "Board"])
                    .selected(Some(2))
                    .build(cx),
            )
            .child(
                Toolbar::new(
                    "tb",
                    "Formatting",
                    [
                        ToolbarItem::button("tb-bold", "Bold"),
                        ToolbarItem::separator(),
                        ToolbarItem::button("tb-italic", "Italic"),
                    ],
                )
                .build(cx),
            )
    }

    let mut rt = Runtime::new(Ui, view, (600.0, 600.0), 1.0, false);
    rt.frame();

    let (ak_nodes, ak_keys) = ak_snapshot(&mut rt);

    // RadioGroup vertical.
    let rg_v = &ak_nodes[&ak_keys["rg-v"]];
    assert_eq!(rg_v.role(), AkRole::RadioGroup);
    assert_eq!(rg_v.orientation(), Some(Orientation::Vertical));
    for i in 0..3 {
        let r = &ak_nodes[&ak_keys[&format!("rg-v:{i}")]];
        assert_eq!(r.role(), AkRole::RadioButton);
        assert_eq!(r.position_in_set(), Some(i));
        assert_eq!(r.size_of_set(), Some(3));
        let j = node(&mut rt, &format!("rg-v:{i}"));
        assert_eq!(j["position"], i + 1);
        assert_eq!(j["set_size"], 3);
    }

    // RadioGroup horizontal.
    let rg_h = &ak_nodes[&ak_keys["rg-h"]];
    assert_eq!(rg_h.role(), AkRole::RadioGroup);
    assert_eq!(rg_h.orientation(), Some(Orientation::Horizontal));
    for i in 0..2 {
        let r = &ak_nodes[&ak_keys[&format!("rg-h:{i}")]];
        assert_eq!(r.role(), AkRole::RadioButton);
        assert_eq!(r.position_in_set(), Some(i));
        assert_eq!(r.size_of_set(), Some(2));
    }

    // Segmented.
    let seg = &ak_nodes[&ak_keys["seg"]];
    assert_eq!(seg.role(), AkRole::RadioGroup);
    assert_eq!(seg.orientation(), Some(Orientation::Horizontal));
    for i in 0..3 {
        let r = &ak_nodes[&ak_keys[&format!("seg:{i}")]];
        assert_eq!(r.role(), AkRole::RadioButton);
        assert_eq!(r.position_in_set(), Some(i));
        assert_eq!(r.size_of_set(), Some(3));
    }

    // Toolbar & Separator.
    let tb = &ak_nodes[&ak_keys["tb"]];
    assert_eq!(tb.role(), AkRole::Toolbar);
    assert_eq!(tb.orientation(), Some(Orientation::Horizontal));
    let separators: Vec<&Node> = tb
        .children()
        .iter()
        .filter_map(|id| ak_nodes.get(id))
        .filter(|n| n.role() == AkRole::Splitter)
        .collect();
    assert_eq!(
        separators.len(),
        1,
        "expected exactly one separator child in toolbar"
    );
    assert_eq!(separators[0].orientation(), Some(Orientation::Vertical));
}

#[test]
fn affected_widgets_settle_to_zero_hz_idle() {
    struct Ui {
        diff: DiffModel,
        plan: Option<usize>,
        seg: Option<usize>,
        bold: bool,
    }
    fn view(s: &Ui, cx: &Cx) -> El<Ui> {
        let sb_state = ScrollState {
            offset: Point::new(0.0, 40.0),
            content: Size::new(200.0, 500.0),
            viewport: Size::new(200.0, 150.0),
            at_end: false,
        };
        col()
            .key("root")
            .w(600.0)
            .gap(12.0)
            .child(
                Diff::new("d", "Changes", &s.diff, |s: &mut Ui| &mut s.diff)
                    .height(160.0)
                    .on_comment(|_: &mut Ui, _, _| {})
                    .build(cx),
            )
            .child(ScrollBar::vertical("sb-v", sb_state).build(cx))
            .child(
                RadioGroup::new("rg-v", "Plan", ["Free", "Team"])
                    .selected(s.plan)
                    .on_select(|s: &mut Ui, _, i| s.plan = Some(i))
                    .build(cx),
            )
            .child(
                RadioGroup::new("rg-h", "Mode", ["Fast", "Thorough"])
                    .horizontal()
                    .selected(s.plan)
                    .on_select(|s: &mut Ui, _, i| s.plan = Some(i))
                    .build(cx),
            )
            .child(
                Segmented::new("seg", "Layout", ["List", "Grid"])
                    .selected(s.seg)
                    .on_select(|s: &mut Ui, _, i| s.seg = Some(i))
                    .build(cx),
            )
            .child(
                Toolbar::new(
                    "tb",
                    "Actions",
                    [
                        ToolbarItem::button("tb-bold", "Bold")
                            .toggled(s.bold)
                            .on_press(|s: &mut Ui, _| s.bold = !s.bold),
                        ToolbarItem::separator(),
                        ToolbarItem::button("tb-copy", "Copy"),
                    ],
                )
                .build(cx),
            )
    }

    let ui = Ui {
        diff: DiffModel::new("a\nb\nc\n", "a\nB\nc\n"),
        plan: Some(0),
        seg: Some(0),
        bold: false,
    };
    let mut rt = Runtime::new(ui, view, (640.0, 700.0), 1.0, false);
    rt.frame();

    // Trigger interactions so springs and transitions start.
    assert!(rt.press_key("rg-v:1"));
    assert!(rt.press_key("seg:1"));
    assert!(rt.press_key("tb-bold"));
    rt.advance(1.0 / 60.0);
    rt.frame();

    // Settle all springs and confirm 0 Hz idle (no motion, no animation).
    for _ in 0..120 {
        rt.advance(1.0 / 60.0);
    }
    rt.frame();
    assert!(
        !rt.is_moving() && !rt.is_animating(),
        "all affected widgets must settle to 0 Hz idle"
    );
}
