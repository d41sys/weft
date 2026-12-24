//! A reply that streams: what each frame parses, shapes and keeps.

use crate::common;

use common::*;
use weft_md::Markdown;

fn paragraphs(n: usize) -> String {
    (0..n)
        .map(|i| format!("Paragraph number {i} has a few words in it, some **bold** and `code`."))
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[test]
fn finished_blocks_are_not_parsed_again_when_text_is_added() {
    let mut md: Markdown<()> = Markdown::new();
    md.push_str("# Title\n\nFirst paragraph.\n\nSecond");
    assert_eq!(md.finished_blocks(), 2);
    let before = md.blocks_parsed();
    for (k, word) in [" paragraph", " keeps", " growing"].iter().enumerate() {
        md.push_str(word);
        assert_eq!(md.blocks_parsed(), before + k as u64 + 1, "{word}");
    }
    assert_eq!(md.finished_blocks(), 2);
}

#[test]
fn each_append_parses_one_block() {
    let mut md: Markdown<()> = Markdown::new();
    md.push_str("one\n\ntwo\n\nthree");
    let base = md.blocks_parsed();
    for i in 1..=20 {
        md.push_str(" more");
        assert_eq!(md.blocks_parsed(), base + i);
    }
    // A blank line and the start of the next paragraph: the open one is finished and the new
    // one is parsed with it, once.
    md.push_str("\n\nfour");
    assert_eq!(md.blocks_parsed(), base + 20 + 2);
    assert_eq!(md.finished_blocks(), 3);
    md.push_str(" and");
    assert_eq!(md.blocks_parsed(), base + 20 + 3);
}

#[test]
fn a_document_of_500_paragraphs_then_200_appends_shapes_one_text_and_parses_one_block_a_frame() {
    let mut md = markdown();
    md.set(&paragraphs(500));
    assert_eq!(md.finished_blocks(), 499);
    let chunks: Vec<String> = (0..200).map(|i| format!(" word{i}")).collect();
    let mut rt = runtime(Doc::new(md).with_chunks(chunks), 700.0);
    // The first frame places and shapes everything once.
    let tree = rt.tree();
    assert!(by_role(&tree, "text").len() >= 500);
    let shaped0 = rt.stats().texts_shaped;
    assert!(shaped0 >= 500, "{shaped0}");
    assert_eq!(rt.state().md.blocks_parsed(), 500);
    for n in 1..=200u64 {
        let (s0, parsed0, built0) = (
            rt.stats().texts_shaped,
            rt.state().md.blocks_parsed(),
            rt.stats().memos_run,
        );
        assert!(rt.press_key("append"));
        rt.tree();
        let s = rt.stats();
        assert_eq!(s.texts_shaped - s0, 1, "frame {n}: one text shaped");
        assert_eq!(
            rt.state().md.blocks_parsed() - parsed0,
            1,
            "frame {n}: one block parsed"
        );
        assert_eq!(s.memos_run - built0, 1, "frame {n}: one block built");
    }
    assert_eq!(rt.state().md.finished_blocks(), 499);
    let tree = rt.tree();
    let last = texts(&tree).pop().unwrap();
    assert!(last.ends_with("word199"), "{last}");
}

#[test]
fn a_new_paragraph_shapes_it_alone() {
    let mut md = markdown();
    md.set(&paragraphs(50));
    let chunks = vec!["\n\n".to_string(), "Next".to_string(), " one".to_string()];
    let mut rt = runtime(Doc::new(md).with_chunks(chunks), 700.0);
    rt.tree();
    for _ in 0..3 {
        let s0 = rt.stats().texts_shaped;
        rt.press_key("append");
        rt.tree();
        let d = rt.stats().texts_shaped - s0;
        assert!(d <= 1, "{d} texts shaped");
    }
    assert_eq!(rt.state().md.finished_blocks(), 50);
}

#[test]
fn a_change_of_theme_builds_every_block_again_once() {
    let mut md = markdown();
    md.set(&paragraphs(20));
    let mut rt = runtime(Doc::new(md), 700.0);
    rt.tree();
    let m0 = rt.stats().memos_run;
    rt.set_dark(true);
    rt.tree();
    assert_eq!(rt.stats().memos_run - m0, 20);
    rt.tree();
    assert_eq!(rt.stats().memos_run - m0, 20, "and not again");
}

#[test]
fn two_messages_in_one_view_do_not_share_keys() {
    let mut a = Markdown::new().key("a");
    a.set("one\n\ntwo");
    let mut b = Markdown::new().key("b");
    b.set("three\n\nfour");
    let mut doc = Doc::new(a);
    doc.other = Some(b);
    let mut rt = runtime(doc, 400.0);
    let tree = rt.tree();
    for k in ["a", "a/b1", "a/b2", "b", "b/b1", "b/b2"] {
        assert!(find(&tree, k).is_some(), "{k}");
    }
}

/// What streaming 60 pieces into the end of a message of `paras` paragraphs costs, a frame at a
/// time on a clock of 60 frames a second: the texts shaped and the layout nodes changed in all,
/// the most texts any frame shaped, the heights of the message after each frame, and the frames
/// that shaped something with no piece to cause it.
struct Run {
    shaped: u64,
    changed: u64,
    most_shaped: u64,
    heights: Vec<f32>,
    shaped_with_no_piece: u64,
}

fn stream(paras: usize, ease: bool) -> Run {
    let mut md = Markdown::new()
        .on_link(|s: &mut Doc, _, url| s.followed.push(url.to_string()))
        .ease(ease);
    md.set(&paragraphs(paras));
    let chunks: Vec<String> = (0..60)
        .map(|i| format!(" lantern{i} drifts past"))
        .collect();
    let mut rt = runtime(Doc::new(md).with_chunks(chunks), 300.0);
    rt.tree();
    let frame = 1.0 / 60.0;
    let mut run = Run {
        shaped: 0,
        changed: 0,
        most_shaped: 0,
        heights: Vec::new(),
        shaped_with_no_piece: 0,
    };
    // A piece every 4th frame, then frames until it has all settled.
    for tick in 0..400 {
        let (s0, c0) = (rt.stats().texts_shaped, rt.stats().layout_nodes_changed);
        let piece = tick % 4 == 0 && tick / 4 < 60;
        if piece {
            assert!(rt.press_key("append"));
        } else if !rt.is_animating() && tick / 4 >= 60 {
            break;
        } else {
            rt.advance(frame);
        }
        rt.frame();
        let s = rt.stats();
        run.shaped += s.texts_shaped - s0;
        run.changed += s.layout_nodes_changed - c0;
        run.most_shaped = run.most_shaped.max(s.texts_shaped - s0);
        if !piece {
            run.shaped_with_no_piece += s.texts_shaped - s0;
        }
        run.heights.push(rt.rect_of("md").unwrap().h);
    }
    assert!(!rt.is_animating(), "it came to rest");
    run
}

#[test]
fn a_reply_that_streams_eases_its_height_and_shapes_and_places_only_its_tail() {
    let short = stream(10, true);
    let long = stream(400, true);
    let at_once = stream(400, false);
    // The same height in the end, and the steps on the way are smaller than a line.
    assert_eq!(long.heights.last(), at_once.heights.last());
    let step = |h: &[f32]| {
        h.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    };
    assert!(
        step(&at_once.heights) > 20.0,
        "a line is a jump without it: {}",
        step(&at_once.heights)
    );
    assert!(
        step(&long.heights) < 12.0,
        "and a few px of a frame with it: {}",
        step(&long.heights)
    );
    // Only the tail is shaped: no frame shaped more than one text, none shaped without a piece,
    // and the number of texts and of layout nodes touched does not depend on the length.
    assert!(long.most_shaped <= 1, "{}", long.most_shaped);
    assert_eq!(long.shaped_with_no_piece, 0);
    assert_eq!(long.shaped, short.shaped);
    // (a node or two may differ with where a line happens to break; 390 more paragraphs would
    // be hundreds)
    assert!(
        long.changed.abs_diff(short.changed) <= 4,
        "{} {}",
        long.changed,
        short.changed
    );
    assert_eq!(long.shaped, at_once.shaped);
}

#[test]
fn streaming_a_thematic_break_does_not_duplicate_preceding_blocks() {
    let chunks = vec!["Hello\n\n---\n\n".to_string(), "World".to_string()];
    let mut rt = runtime(Doc::new(markdown()).with_chunks(chunks), 600.0);
    rt.tree();
    assert!(rt.press_key("append"));
    let tree = rt.tree();
    assert_eq!(rt.state().md.finished_blocks(), 1);
    assert_eq!(texts(&tree), ["Hello"]);

    assert!(rt.press_key("append"));
    let tree = rt.tree();
    assert_eq!(rt.state().md.finished_blocks(), 2);
    assert_eq!(texts(&tree), ["Hello", "World"]);
}

#[test]
fn streaming_display_math_in_a_paragraph_never_duplicates_blocks() {
    // Multiline paragraph split by display math
    let chunks = vec!["Before\n$$x^2$$\n".to_string(), "After".to_string()];
    let mut rt = runtime(Doc::new(markdown()).with_chunks(chunks), 600.0);
    rt.tree();
    assert!(rt.press_key("append"));
    rt.tree();
    assert!(rt.press_key("append"));
    let tree = rt.tree();
    let got = texts(&tree);
    assert_eq!(
        got.iter().filter(|t| t.as_str() == "Before").count(),
        1,
        "{got:?}"
    );
    assert_eq!(
        got.iter().filter(|t| t.as_str() == "After").count(),
        1,
        "{got:?}"
    );
    assert_eq!(by_role(&tree, "image").len(), 1, "{tree}");

    // Same-line paragraph split by display math
    let chunks = vec![
        "Before $$x^2$$".to_string(),
        " After".to_string(),
        " more".to_string(),
    ];
    let mut rt = runtime(Doc::new(markdown()).with_chunks(chunks), 600.0);
    rt.tree();
    for _ in 0..3 {
        assert!(rt.press_key("append"));
        rt.tree();
    }
    let tree = rt.tree();
    let got = texts(&tree);
    assert_eq!(
        got.iter().filter(|t| t.as_str() == "Before").count(),
        1,
        "{got:?}"
    );
    assert_eq!(
        got.iter().filter(|t| t.as_str() == "After more").count(),
        1,
        "{got:?}"
    );
    assert_eq!(by_role(&tree, "image").len(), 1, "{tree}");

    // Character-by-character streaming of multiline display math
    let src = "Before\n$$x^2$$\nAfter\n\nTail";
    let chunks: Vec<String> = src.chars().map(String::from).collect();
    let n = chunks.len();
    let mut rt = runtime(Doc::new(markdown()).with_chunks(chunks), 600.0);
    for _ in 0..n {
        assert!(rt.press_key("append"));
        rt.tree();
    }
    let tree = rt.tree();
    let got = texts(&tree);
    assert_eq!(
        got.iter().filter(|t| t.as_str() == "Before").count(),
        1,
        "{got:?}"
    );
    assert_eq!(
        got.iter().filter(|t| t.as_str() == "After").count(),
        1,
        "{got:?}"
    );
    assert_eq!(
        got.iter().filter(|t| t.as_str() == "Tail").count(),
        1,
        "{got:?}"
    );
    assert_eq!(by_role(&tree, "image").len(), 1, "{tree}");
}
