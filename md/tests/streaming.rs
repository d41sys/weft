//! A reply that streams: what each frame parses, shapes and keeps.

mod common;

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
