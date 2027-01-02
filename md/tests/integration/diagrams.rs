//! Fenced `mermaid` blocks: flowcharts and sequence diagrams as elements, the code block for
//! whatever is not read, and no change of one into the other while the fence is open.

use crate::common;

use common::*;
use serde_json::Value;

type B = (f32, f32, f32, f32);

fn fence(body: &str) -> String {
    format!("```mermaid\n{body}\n```\n")
}

fn tree_of(body: &str) -> Value {
    from_text(&fence(body), 900.0).tree()
}

fn el(tree: &Value, key: &str) -> B {
    bounds(find(tree, key).unwrap_or_else(|| panic!("{key} in {tree}")))
}

/// The words in the element with this key.
fn said(tree: &Value, key: &str) -> String {
    let node = find(tree, key).unwrap_or_else(|| panic!("{key} in {tree}"));
    texts(node).join(" ")
}

fn has(tree: &Value, key: &str) -> bool {
    find(tree, key).is_some()
}

fn right(b: B) -> f32 {
    b.0 + b.2
}
fn bottom(b: B) -> f32 {
    b.1 + b.3
}
fn cx(b: B) -> f32 {
    b.0 + b.2 / 2.0
}
fn cy(b: B) -> f32 {
    b.1 + b.3 / 2.0
}
fn inside(outer: B, inner: B) -> bool {
    inner.0 >= outer.0 - 0.5
        && inner.1 >= outer.1 - 0.5
        && right(inner) <= right(outer) + 0.5
        && bottom(inner) <= bottom(outer) + 0.5
}
fn meets(a: B, b: B) -> bool {
    a.0 < right(b) && b.0 < right(a) && a.1 < bottom(b) && b.1 < bottom(a)
}

/// Whether the source is drawn as a diagram, not as code.
fn drawn(src: &str) -> bool {
    let t = tree_of(src);
    has(&t, "md/b1/n0") || has(&t, "md/b1/p0")
}

#[test]
fn a_chain_of_nodes_runs_down_through_arrows_that_touch_them() {
    let t = tree_of("flowchart TD\n  A[Start] --> B[Middle] --> C[End]");
    let (a, b, c) = (el(&t, "md/b1/n0"), el(&t, "md/b1/n1"), el(&t, "md/b1/n2"));
    assert!(a.1 < b.1 && b.1 < c.1, "down: {a:?} {b:?} {c:?}");
    assert!(bottom(a) < b.1 && bottom(b) < c.1, "with room between");
    assert!(
        (cx(a) - cx(b)).abs() < 1.0 && (cx(b) - cx(c)).abs() < 1.0,
        "in a line"
    );
    // The head of each link ends at the top of its target.
    for (k, target) in [(0, b), (1, c)] {
        let head = el(&t, &format!("md/b1/e{k}/head"));
        assert!(
            (bottom(head) - target.1).abs() < 1.0,
            "head {head:?} at {target:?}"
        );
        assert!((cx(head) - cx(target)).abs() < 1.0);
    }
    assert_eq!(said(&t, "md/b1/n0/t"), "Start");
    // The box is as big as its text and no more: a wider label makes a wider box.
    let t2 = tree_of("flowchart TD\n  A[A label that is much longer than the other] --> B[B]");
    assert!(el(&t2, "md/b1/n0").2 > el(&t, "md/b1/n0").2 + 100.0);
}

#[test]
fn a_branch_puts_its_two_targets_side_by_side_under_it_with_their_labels() {
    let t = tree_of("flowchart TD\n  A{Ok?} -->|yes| B[Go]\n  A -->|no| C[Stop]");
    let (a, b, c) = (el(&t, "md/b1/n0"), el(&t, "md/b1/n1"), el(&t, "md/b1/n2"));
    assert!((b.1 - c.1).abs() < 1.0, "the same layer");
    assert!(b.0 < c.0, "in the order they were written: {b:?} {c:?}");
    assert!(cx(a) > cx(b) && cx(a) < cx(c), "the source is between them");
    assert_eq!(said(&t, "md/b1/e0/label"), "yes");
    let l0 = el(&t, "md/b1/e0/label");
    let l1 = el(&t, "md/b1/e1/label");
    assert!(
        l0.1 > bottom(a) - 1.0 && bottom(l0) < b.1 + 1.0,
        "label between the layers: {l0:?}"
    );
    assert!(cx(l0) < cx(l1));
    let texts = texts(&t);
    assert!(texts.contains(&"yes".to_string()) && texts.contains(&"no".to_string()));
    // The two links leave the diamond at two places, not one.
    let h0 = el(&t, "md/b1/e0/head");
    let h1 = el(&t, "md/b1/e1/head");
    assert!(cx(h0) < cx(a) && cx(h1) > cx(a));
}

#[test]
fn left_to_right_runs_across() {
    let t = tree_of("graph LR\n  A --> B --> C");
    let (a, b, c) = (el(&t, "md/b1/n0"), el(&t, "md/b1/n1"), el(&t, "md/b1/n2"));
    assert!(right(a) < b.0 && right(b) < c.0, "{a:?} {b:?} {c:?}");
    assert!((cy(a) - cy(b)).abs() < 1.0 && (cy(b) - cy(c)).abs() < 1.0);
    let head = el(&t, "md/b1/e0/head");
    assert!(
        (right(head) - b.0).abs() < 1.0,
        "the head ends at the left of its target"
    );
    // And right to left, and bottom up, run the other way.
    let t = tree_of("graph RL\n  A --> B");
    assert!(el(&t, "md/b1/n0").0 > el(&t, "md/b1/n1").0);
    let t = tree_of("graph BT\n  A --> B");
    assert!(el(&t, "md/b1/n0").1 > el(&t, "md/b1/n1").1);
}

#[test]
fn a_link_that_skips_a_layer_goes_round_the_node_between() {
    let t = tree_of("flowchart TD\n  A --> B --> C\n  A --> C");
    let (a, b, c) = (el(&t, "md/b1/n0"), el(&t, "md/b1/n1"), el(&t, "md/b1/n2"));
    assert!(a.1 < b.1 && b.1 < c.1);
    // Every piece of the link A to C (the third) is clear of B.
    let mut k = 0;
    while find(&t, &format!("md/b1/e2/s{k}")).is_some() {
        let seg = el(&t, &format!("md/b1/e2/s{k}"));
        assert!(!meets(seg, b), "segment {k} {seg:?} runs through B {b:?}");
        k += 1;
    }
    assert!(k >= 3, "it has bends: {k}");
    let head = el(&t, "md/b1/e2/head");
    assert!((bottom(head) - c.1).abs() < 1.0);
}

#[test]
fn a_link_that_closes_a_cycle_has_its_head_where_it_was_written() {
    let t = tree_of("flowchart TD\n  A --> B\n  B --> A");
    let (a, b) = (el(&t, "md/b1/n0"), el(&t, "md/b1/n1"));
    assert!(a.1 < b.1);
    let forward = el(&t, "md/b1/e0/head");
    assert!(
        (bottom(forward) - b.1).abs() < 1.0,
        "A to B ends at the top of B"
    );
    // B to A: its head is at A, at the bottom of A, pointing up.
    let back = el(&t, "md/b1/e1/tail");
    assert!((back.1 - bottom(a)).abs() < 1.0, "{back:?} at {a:?}");
    assert!(!has(&t, "md/b1/e1/head"));
}

#[test]
fn a_node_that_links_to_itself_has_a_loop() {
    let t = tree_of("flowchart TD\n  A --> A");
    let a = el(&t, "md/b1/n0");
    let head = el(&t, "md/b1/e0/head");
    assert!(head.0 >= right(a) - 0.5, "{head:?} {a:?}");
}

#[test]
fn nodes_take_their_shapes_and_labels() {
    let t = tree_of(
        "flowchart LR\n  a[Rect] --> b(Round)\n  b --> c([Stadium])\n  c --> d{Choice}\n  d --> e((Dot))\n  e --> f{{Hex}}\n  f --> g[[Sub]]",
    );
    let shown = texts(&t);
    for w in ["Rect", "Round", "Stadium", "Choice", "Dot", "Hex", "Sub"] {
        assert!(shown.contains(&w.to_string()), "{w}: {shown:?}");
    }
    // The diamond is as tall as it is wide, or wider, and bigger than its text.
    let d = el(&t, "md/b1/n3");
    let rect = el(&t, "md/b1/n0");
    assert!(
        d.3 > rect.3 * 1.5 && d.2 > d.3,
        "taller than a rectangle and wider than tall: {d:?} {rect:?}"
    );
    // The circle is round.
    let c = el(&t, "md/b1/n4");
    assert!((c.2 - c.3).abs() < 1.0);
    // The stadium is rounder than the rectangle.
    assert!(el(&t, "md/b1/n2").3 >= el(&t, "md/b1/n0").3 - 0.5);
}

#[test]
fn link_kinds_and_chains() {
    let t = tree_of(
        "flowchart TD\n  A --- B\n  B -.-> C\n  C ==> D\n  D <--> E\n  E -- some text --> F\n  F -.- G\n  A & B --> H & I",
    );
    // `---` has no head; `-.->` and `==>` do; `<-->` has both ends.
    assert!(!has(&t, "md/b1/e0/head") && !has(&t, "md/b1/e0/tail"));
    assert!(has(&t, "md/b1/e1/head") && has(&t, "md/b1/e2/head"));
    assert!(has(&t, "md/b1/e3/head") && has(&t, "md/b1/e3/tail"));
    assert_eq!(texts(&t).iter().filter(|s| *s == "some text").count(), 1);
    assert!(!has(&t, "md/b1/e5/head"));
    // `A & B --> H & I` is four links.
    for k in 6..10 {
        assert!(has(&t, &format!("md/b1/e{k}/head")), "e{k}");
    }
    assert!(!has(&t, "md/b1/e10/head"));
    // A thick link is thicker than a plain one; a dotted one is in pieces.
    let thin = el(&t, "md/b1/e1/s0");
    let thick = el(&t, "md/b1/e2/s0");
    assert!(
        thick.2.min(thick.3) > thin.2.min(thin.3),
        "{thick:?} {thin:?}"
    );
}

#[test]
fn a_subgraph_is_a_box_round_its_nodes_and_not_the_others() {
    let t = tree_of(
        "flowchart LR\n  subgraph one [Front]\n    A --> B\n  end\n  subgraph two\n    C --> D\n  end\n  B --> C\n  X --> A",
    );
    let (g0, g1) = (el(&t, "md/b1/g0"), el(&t, "md/b1/g1"));
    let n = |i: usize| el(&t, &format!("md/b1/n{i}"));
    // Node order of first mention: A B C D X.
    assert!(inside(g0, n(0)) && inside(g0, n(1)), "{g0:?}");
    assert!(inside(g1, n(2)) && inside(g1, n(3)), "{g1:?}");
    assert!(
        !meets(g0, n(2)) && !meets(g0, n(3)) && !meets(g0, n(4)),
        "A's box holds only A and B"
    );
    assert!(!meets(g1, n(0)) && !meets(g1, n(1)) && !meets(g1, n(4)));
    assert!(!meets(g0, g1), "the boxes are apart: {g0:?} {g1:?}");
    assert!(texts(&t).contains(&"Front".to_string()));
    assert!(texts(&t).contains(&"two".to_string()));
    // A box in a box.
    let t = tree_of(
        "flowchart TD\n  subgraph outer\n    subgraph inner\n      A --> B\n    end\n    C\n  end",
    );
    let (o, i) = (el(&t, "md/b1/g0"), el(&t, "md/b1/g1"));
    assert!(inside(o, i) && o.2 > i.2, "{o:?} {i:?}");
}

#[test]
fn the_diagram_is_named_by_its_source_and_scrolls_where_it_is_wider_than_the_message() {
    let src = "flowchart LR\n  A[Alpha alpha alpha] --> B[Beta beta beta] --> C[Gamma gamma gamma] --> D[Delta delta delta]";
    let mut rt = from_text(&fence(src), 300.0);
    let t = rt.tree();
    let whole = el(&t, "md/b1");
    assert_eq!(find(&t, "md/b1").unwrap()["role"], "image");
    assert_eq!(find(&t, "md/b1").unwrap()["label"], src);
    assert!(whole.2 <= 300.0, "{whole:?}");
    let last = el(&t, "md/b1/n3");
    assert!(
        right(last) > whole.0 + whole.2,
        "the last node is past the edge: {last:?}"
    );
}

// ---- Sequence diagrams ----

const SEQ: &str = "sequenceDiagram\n  participant A as Alice\n  actor B as Bob\n  A->>B: Hello\n  B-->>A: Hi back\n  Note over A,B: shared\n  loop Every minute\n    A->>A: think\n  end\n  alt ok\n    A-xB: no\n  else bad\n    B->A: yes\n  end";

#[test]
fn participants_are_in_a_row_with_lifelines_and_the_messages_between_them_in_order() {
    let t = tree_of(SEQ);
    let (a, b) = (el(&t, "md/b1/p0"), el(&t, "md/b1/p1"));
    assert!(right(a) < b.0 && (a.1 - b.1).abs() < 0.5);
    assert_eq!(said(&t, "md/b1/p0/t"), "Alice");
    // The same boxes at the foot.
    let (qa, qb) = (el(&t, "md/b1/q0"), el(&t, "md/b1/q1"));
    assert!((cx(qa) - cx(a)).abs() < 0.5 && qa.1 > a.1 + 100.0 && (qb.1 - qa.1).abs() < 0.5);
    let (la, lb) = (el(&t, "md/b1/life0"), el(&t, "md/b1/life1"));
    assert!((la.0 - cx(a)).abs() < 2.0 && (lb.0 - cx(b)).abs() < 2.0);
    // Hello goes from Alice's line to Bob's, with its head at Bob's.
    let m0 = el(&t, "md/b1/m0/line");
    let h0 = el(&t, "md/b1/m0/head");
    assert!(
        (m0.0 - cx(a)).abs() < 2.0 && right(h0) >= cx(b) - 1.0 && right(h0) <= cx(b) + 1.0,
        "{m0:?} {h0:?}"
    );
    // The reply goes back and is lower, drawn in dashes.
    let h1 = el(&t, "md/b1/m1/head");
    assert!(h1.1 > h0.1 && cx(h1) < cx(a) + 10.0);
    assert!(el(&t, "md/b1/m1/label").1 > bottom(h0) - 1.0);
    assert_eq!(texts(&t).iter().filter(|s| *s == "Hello").count(), 1);
    // The label is over its line, between the two lifelines.
    let l0 = el(&t, "md/b1/m0/label");
    assert!(bottom(l0) <= m0.1 + 1.0 && l0.0 >= cx(a) && right(l0) <= cx(b));
}

#[test]
fn notes_and_blocks_hold_what_is_in_them() {
    let t = tree_of(SEQ);
    let note = el(&t, "md/b1/note2");
    let (a, b) = (el(&t, "md/b1/p0"), el(&t, "md/b1/p1"));
    assert!(
        note.0 <= cx(a) + 1.0 && right(note) >= cx(b) - 1.0,
        "a note over both: {note:?}"
    );
    assert!(note.1 > el(&t, "md/b1/m1/line").1);
    // The loop's frame holds the self message and is under the note.
    let frame = el(&t, "md/b1/block0");
    let me = el(&t, "md/b1/m2/s0");
    assert!(
        inside(frame, me) || (me.0 >= frame.0 && me.1 >= frame.1),
        "{frame:?} {me:?}"
    );
    assert!(frame.1 > bottom(note));
    assert!(
        texts(&t).contains(&"loop".to_string())
            && texts(&t).contains(&"[Every minute]".to_string())
    );
    // The alt block has two parts and the else text.
    assert!(texts(&t).contains(&"[bad]".to_string()));
    let alt = el(&t, "md/b1/block1");
    assert!(alt.1 > bottom(frame));
    assert!(alt.3 > 3.0 * 20.0);
    // The self message has a head back at its own line.
    let head = el(&t, "md/b1/m2/head");
    assert!(head.0 >= cx(a) - 1.0 && head.0 < cx(a) + 12.0, "{head:?}");
}

#[test]
fn a_long_message_pushes_the_participants_apart() {
    let short = tree_of("sequenceDiagram\n  A->>B: hi");
    let long = tree_of("sequenceDiagram\n  A->>B: a message with a good many words in it");
    let d = |t: &Value| cx(el(t, "md/b1/p1")) - cx(el(t, "md/b1/p0"));
    assert!(d(&long) > d(&short) + 150.0, "{} {}", d(&long), d(&short));
    let l = el(&long, "md/b1/m0/label");
    assert!(l.0 >= cx(el(&long, "md/b1/p0")) && right(l) <= cx(el(&long, "md/b1/p1")));
}

#[test]
fn participants_are_made_by_what_is_said_and_autonumber_numbers_it() {
    let t = tree_of("sequenceDiagram\n  autonumber\n  X->>Y: first\n  Y->>Z: second");
    assert!(has(&t, "md/b1/p2"));
    assert_eq!(said(&t, "md/b1/p0/t"), "X");
    assert!(
        texts(&t).contains(&"1. first".to_string()) && texts(&t).contains(&"2. second".to_string())
    );
}

// ---- What is not a diagram ----

#[test]
fn text_that_is_not_read_stays_the_code_block() {
    for src in [
        "flowchart TD\n  A --> B\n  this is not a statement",
        "flowchart TD\n  A@{ shape: rect } --> B",
        "flowchart XX\n  A --> B",
        "sequenceDiagram\n  A->>B: hi\n  rect rgb(0,0,255)\n  B->>A: yo\n  end",
        "sequenceDiagram\n  A->>B: hi\n  end",
        "flowchart TD\n  subgraph s\n  A --> B",
        "",
        "flowchart TD",
    ] {
        let t = tree_of(src);
        assert!(has(&t, "md/b1/code"), "{src:?} is code: {t}");
        assert!(!has(&t, "md/b1/n0") && !has(&t, "md/b1/p0"), "{src:?}");
    }
    assert!(drawn("flowchart TD\n  A --> B"));
}

#[test]
fn too_big_a_diagram_is_code() {
    let big: String = (0..160)
        .map(|i| format!("  N{i} --> N{}\n", i + 1))
        .collect();
    assert!(!drawn(&format!("flowchart TD\n{big}")));
    let small: String = (0..30)
        .map(|i| format!("  N{i} --> N{}\n", i + 1))
        .collect();
    assert!(drawn(&format!("flowchart TD\n{small}")));
}

#[test]
fn a_fence_of_another_language_is_not_touched_and_neither_is_text_after_a_diagram() {
    let t = from_text(
        "```rust\nfn main() {}\n```\n\n```mermaid\nflowchart TD\n  A --> B\n```\n\nafter\n",
        700.0,
    )
    .tree();
    assert!(has(&t, "md/b1/code") && has(&t, "md/b2/n0") && !has(&t, "md/b2/code"));
    assert_eq!(find(&t, "md/b3").unwrap()["text"], "after");
}

#[test]
fn a_diagram_is_drawn_with_mermaid_in_any_case_and_with_a_longer_fence() {
    let t = from_text("````Mermaid\nflowchart TD\n  A --> B\n````\n", 700.0).tree();
    assert!(has(&t, "md/b1/n0"));
}

// ---- Streaming ----

#[test]
fn a_fence_that_is_open_is_code_until_it_closes() {
    let src = "text\n\n```mermaid\nflowchart TD\n  A[Start] --> B{Ok?}\n  B -->|yes| C[Done]\n  B -->|no| A\n```\n\nafter";
    let chunks: Vec<String> = src.chars().map(String::from).collect();
    let close = src.find("\n```\n\nafter").unwrap() + 4;
    let n = chunks.len();
    let mut rt = runtime(Doc::new(markdown()).with_chunks(chunks), 700.0);
    let mut typed = 0;
    for k in 0..n {
        assert!(rt.press_key("append"));
        typed += src[typed..].chars().next().unwrap().len_utf8();
        let t = rt.tree();
        let diagram = has(&t, "md/b2/n0");
        // The closing fence is whole at `close`; before that, code, never half a diagram.
        if typed < close {
            assert!(!diagram, "a diagram at {typed}: {:?}", &src[..typed]);
        } else {
            assert!(diagram, "no diagram at {typed}: {:?}", &src[..typed]);
            assert!(!has(&t, "md/b2/code"));
        }
        let _ = k;
    }
}

#[test]
fn a_diagram_that_is_closed_keeps_its_place_while_what_follows_streams() {
    let mut rt = runtime(
        Doc::new(markdown()).with_chunks([
            "```mermaid\nflowchart TD\n  A --> B\n```\n\n".to_string(),
            "after ".to_string(),
            "more words".to_string(),
        ]),
        700.0,
    );
    rt.press_key("append");
    let before = el(&rt.tree(), "md/b1/n1");
    rt.press_key("append");
    rt.press_key("append");
    let t = rt.tree();
    assert_eq!(el(&t, "md/b1/n1"), before);
    assert_eq!(find(&t, "md/b2").unwrap()["text"], "after more words");
}

// ---- Anything at all ----

/// A small deterministic generator of pieces of diagram text.
fn pieces(seed: u64, n: usize, alphabet: &[&str]) -> String {
    let mut x = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let mut out = String::new();
    for _ in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        out.push_str(alphabet[(x >> 33) as usize % alphabet.len()]);
    }
    out
}

#[test]
fn text_of_any_shape_is_drawn_or_is_code_and_never_fails() {
    let flow = [
        "A",
        "B",
        "C",
        " ",
        " ",
        "-->",
        "---",
        "-.->",
        "==>",
        "<-->",
        "--o",
        "-- t -->",
        "|x|",
        "[",
        "]",
        "(",
        ")",
        "{",
        "}",
        "((",
        "))",
        "[[",
        "]]",
        "&",
        ";",
        "\n",
        "\n  ",
        "subgraph ",
        "end",
        "\"",
        "é",
        "日本",
        "<br/>",
        ":::c",
        "%%",
        "style ",
        "@{",
    ];
    for seed in 0..120 {
        let body = format!(
            "flowchart {}\n{}",
            ["TD", "LR", "BT", "RL"][seed as usize % 4],
            pieces(seed, 40, &flow)
        );
        let t = tree_of(&body);
        assert!(has(&t, "md/b1"), "{body:?}");
    }
    let seq = [
        "A",
        "B",
        "Alice",
        " ",
        "->>",
        "-->>",
        "->",
        "-x",
        "-)",
        "+",
        "-",
        ": ",
        "hi",
        "\n",
        "\n  ",
        "participant ",
        "actor ",
        " as ",
        "Note over ",
        "Note left of ",
        ",",
        "loop ",
        "alt ",
        "else ",
        "end",
        "opt ",
        "autonumber",
        "é",
    ];
    for seed in 0..120 {
        let body = format!("sequenceDiagram\n{}", pieces(seed, 40, &seq));
        let t = tree_of(&body);
        assert!(has(&t, "md/b1"), "{body:?}");
    }
}

#[test]
fn a_chain_of_a_hundred_nodes_and_a_wide_fan_are_laid_out() {
    let chain: String = (0..100)
        .map(|i| format!("  N{i} --> N{}\n", i + 1))
        .collect();
    let t = tree_of(&format!("flowchart TD\n{chain}"));
    assert!(el(&t, "md/b1/n100").1 > el(&t, "md/b1/n0").1 + 1000.0);
    let fan: String = (0..60).map(|i| format!("  R --> L{i}\n")).collect();
    let t = tree_of(&format!("flowchart TD\n{fan}"));
    let (first, last) = (el(&t, "md/b1/n1"), el(&t, "md/b1/n60"));
    assert!((first.1 - last.1).abs() < 0.5 && last.0 > first.0 + 60.0 * 40.0);
}

#[test]
fn five_more_diagram_families_parse_and_place_native_elements() {
    for (src, label) in [
        (
            "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy: start",
            "Idle",
        ),
        (
            "classDiagram\n  class Animal {\n    +name: String\n  }\n  Animal <|-- Dog",
            "Animal",
        ),
        ("erDiagram\n  CUSTOMER ||--o{ ORDER : places", "CUSTOMER"),
        ("pie\n  title Pets\n  \"Dogs\" : 4\n  \"Cats\" : 2", "Dogs"),
        (
            "gantt\n  title Work\n  dateFormat YYYY-MM-DD\n  section Build\n  Task: 2026-01-01, 3d",
            "Task",
        ),
        ("timeline\n  title History\n  2026 : Released", "2026"),
    ] {
        let t = tree_of(src);
        assert!(!has(&t, "md/b1/code"), "{src}: {t}");
        assert!(
            texts(find(&t, "md/b1").unwrap()).join(" ").contains(label),
            "{src}: {t}"
        );
        let b = el(&t, "md/b1");
        assert!(b.2 > 0.0 && b.3 > 0.0, "{src}: {b:?}");
    }
}

#[test]
fn unsupported_or_incomplete_new_diagrams_remain_code() {
    for src in [
        "stateDiagram-v2\n  Idle -->",
        "classDiagram\n  class A {",
        "erDiagram\n  A ??? B : unknown",
        "pie\n  \"A\" : -1",
        "gantt\n  Task:",
        "timeline\n  2026 :",
    ] {
        let t = tree_of(src);
        assert!(has(&t, "md/b1/code"), "{src}: {t}");
    }
}

#[test]
fn extra_diagram_geometry_uses_values_dates_and_sequence() {
    let t =
        tree_of("gantt\n  dateFormat YYYY-MM-DD\n  Short: 2026-01-01, 2d\n  Later: 2026-01-05, 5d");
    let a = el(&t, "md/b1/bar0");
    let b = el(&t, "md/b1/bar1");
    assert!(
        b.0 > right(a) && b.2 > a.2,
        "date offset and duration: {a:?} {b:?}"
    );
    let t = tree_of("pie\n  A: 1\n  B: 3");
    assert!(has(&t, "md/b1/slice0") && has(&t, "md/b1/slice1"));
    let t = tree_of("timeline\n  2025: First\n  2026: Second");
    assert!(el(&t, "md/b1/marker1").0 > el(&t, "md/b1/marker0").0);
    let t = tree_of("stateDiagram-v2\n  A --> B: go");
    assert!(el(&t, "md/b1/node1").0 > el(&t, "md/b1/node0").0);
}

#[test]
fn extra_diagram_upward_cross_row_edge_legs_connect_source_to_target() {
    // 4 nodes in a 3-column grid puts A, B, C on row 0 and D on row 1.
    // D --> A is an upward cross-row edge (ay > by).
    let t = tree_of("classDiagram\n  class A\n  class B\n  class C\n  class D\n  D --> A");
    let a = el(&t, "md/b1/node0");
    let d = el(&t, "md/b1/node3");
    assert!(d.1 > a.1, "D is below A: d={d:?} a={a:?}");

    // Collect vertical connector legs (width == 2, height > 2) inside the diagram canvas.
    let diag = find(&t, "md/b1").unwrap();
    let mut vlegs: Vec<B> = all(diag)
        .into_iter()
        .filter(|n| n["role"] == "generic" && n["children"].as_array().is_none_or(Vec::is_empty))
        .map(bounds)
        .filter(|b| (b.2 - 2.0).abs() < 0.5 && b.3 > 4.0)
        .collect();
    vlegs.sort_by(|l, r| l.1.total_cmp(&r.1));
    assert_eq!(vlegs.len(), 2, "expected 2 vertical legs: {vlegs:?}");

    // The link runs from the top of D to the bottom of A, and through neither.
    let (upper, lower) = (vlegs[0], vlegs[1]);
    assert!((upper.1 - bottom(a)).abs() < 1.0, "{upper:?} under {a:?}");
    assert!((lower.1 - bottom(upper)).abs() < 1.0, "{upper:?} {lower:?}");
    assert!((bottom(lower) - d.1).abs() < 1.0, "{lower:?} over {d:?}");
}

/// The elements that say just this.
fn saying(tree: &Value, words: &str) -> Vec<B> {
    all(find(tree, "md/b1").unwrap())
        .into_iter()
        .filter(|n| n["text"] == words)
        .map(bounds)
        .collect()
}

#[test]
fn the_bars_of_a_schedule_begin_after_its_longest_name() {
    let t = tree_of(
        "gantt\n  section Implementation\n  Build the new settings page: 2026-01-01, 2d\n  Test: 2026-01-05, 5d",
    );
    let name = saying(&t, "Implementation · Build the new settings page")[0];
    for bar in ["md/b1/bar0", "md/b1/bar1"] {
        assert!(el(&t, bar).0 > right(name), "{bar} after {name:?}");
    }
}

#[test]
fn what_happened_at_one_time_does_not_run_into_the_next() {
    let t = tree_of(
        "timeline\n  2024 : Launched the new mobile application\n  2025 : Donaudampfschifffahrtsgesellschaft\n  2026 : Done",
    );
    let diagram = find(&t, "md/b1").unwrap();
    let said: Vec<B> = all(diagram)
        .into_iter()
        .filter(|n| n["text"].as_str().is_some_and(|s| !s.is_empty()))
        .map(bounds)
        .collect();
    assert!(said.len() > 7, "the long one is broken: {said:?}");
    for (i, a) in said.iter().enumerate() {
        for b in &said[i + 1..] {
            assert!(!meets(*a, *b), "{a:?} {b:?}");
        }
    }
}

#[test]
fn a_node_of_a_graph_is_as_wide_as_what_it_says() {
    let member = "+transferOwnership(from: Account, to: Account): Result";
    let t = tree_of(&format!(
        "classDiagram\n  class Bank {{\n    {member}\n  }}\n  Bank --> Log"
    ));
    let node = el(&t, "md/b1/node0");
    assert!(inside(node, saying(&t, member)[0]), "{node:?}");
    assert!(el(&t, "md/b1/node1").0 > right(node));
}

#[test]
fn a_link_of_a_graph_goes_round_the_nodes_between_its_ends() {
    let t = tree_of(
        "stateDiagram-v2\n  A --> B\n  B --> C\n  A --> C: skips the second\n  C --> D\n  D --> E\n  E --> F\n  F --> G\n  B --> G: far\n  G --> C: back",
    );
    let nodes: Vec<B> = (0..7).map(|i| el(&t, &format!("md/b1/node{i}"))).collect();
    let pieces: Vec<B> = all(find(&t, "md/b1").unwrap())
        .into_iter()
        .filter(|n| n["role"] == "generic" && n["children"].as_array().is_none_or(Vec::is_empty))
        .map(bounds)
        .filter(|b| (b.2 - 2.0).abs() < 0.5 || (b.3 - 2.0).abs() < 0.5)
        .collect();
    assert!(pieces.len() > 10, "{pieces:?}");
    for (i, n) in nodes.iter().enumerate() {
        // A line may touch the side it starts from.
        let within = (n.0 + 3.0, n.1 + 3.0, n.2 - 6.0, n.3 - 6.0);
        for p in &pieces {
            assert!(!meets(within, *p), "node {i} {n:?} under {p:?}");
        }
        for words in ["--> skips the second", "--> far", "--> back"] {
            assert!(!meets(*n, saying(&t, words)[0]), "{words} on node {i}");
        }
    }
}

#[test]
fn a_pie_says_its_numbers_as_they_are_written() {
    let t = tree_of("pie\n  \"Users\" : 123456789\n  \"Share\" : 0.1");
    let said = said(&t, "md/b1");
    assert!(said.contains("Users: 123456789 ("), "{said}");
    assert!(said.contains("Share: 0.1 ("), "{said}");
}

#[test]
fn a_link_of_a_node_to_itself_has_its_words_its_line_and_its_ends() {
    for dir in ["TD", "LR"] {
        let t = tree_of(&format!(
            "flowchart {dir}\n  A -->|try again| A\n  A --> B\n  C --- C\n  B --> C"
        ));
        let label = el(&t, "md/b1/e0/label");
        assert_eq!(said(&t, "md/b1/e0/label"), "try again");
        for n in ["md/b1/n0", "md/b1/n1", "md/b1/n2"] {
            assert!(!meets(label, el(&t, n)), "{dir}: {label:?} on {n}");
        }
        assert!(has(&t, "md/b1/e0/head"));
        assert!(has(&t, "md/b1/e2/s0"));
        assert!(!has(&t, "md/b1/e2/head"), "`---` has no head");
    }
}

#[test]
fn a_title_wider_than_its_group_is_all_there() {
    for dir in ["TD", "LR", "BT"] {
        let t = tree_of(&format!(
            "flowchart {dir}\n  subgraph g [Everything the customer sees first]\n    A\n  end\n  A --> B"
        ));
        assert_eq!(
            said(&t, "md/b1/g0/t"),
            "Everything the customer sees first",
            "{dir}"
        );
        let (group, node) = (el(&t, "md/b1/g0"), el(&t, "md/b1/n0"));
        let lines = all(find(&t, "md/b1/g0/t").unwrap());
        for line in lines.into_iter().filter(|n| n["text"].is_string()) {
            let line = bounds(line);
            assert!(inside(group, line), "{dir}: {line:?} in {group:?}");
            assert!(!meets(node, line), "{dir}: {line:?} on {node:?}");
        }
    }
}
