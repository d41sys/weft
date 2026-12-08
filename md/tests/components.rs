//! Components written in the text (MDX) are drawn by the app's hook; headings are keyed by their
//! anchor.

mod common;

use common::*;
use weft::{Runtime, text};
use weft_md::Markdown;

fn with_hook(src: &str) -> Runtime<Doc> {
    let mut md: Markdown<Doc> = markdown().on_component(|_, c| match c.name.as_str() {
        "Badge" => Some(
            text(c.attr("label").unwrap_or_default().to_string()).key(format!("{}/badge", c.key)),
        ),
        "Note" => Some(text(c.body.clone()).key(format!("{}/note", c.key))),
        _ => None,
    });
    md.set(src);
    runtime(Doc::new(md), 400.0)
}

#[test]
fn a_component_block_is_drawn_by_the_hook_and_keyed_under_its_block() {
    let mut rt = with_hook("Intro\n\n<Badge label=\"New\" />\n\n<Note>\nRead me\n</Note>\n\nEnd");
    let tree = rt.tree();
    let badge = find(&tree, "md/b2/badge").expect("the badge");
    assert_eq!(badge["text"], "New");
    let t = texts(&tree);
    assert!(t.contains(&"Read me".to_string()), "{t:?}");
    // Not the source as written.
    assert!(!t.iter().any(|s| s.contains("<Badge")), "{t:?}");
}

#[test]
fn a_component_the_hook_declines_and_plain_html_are_drawn_as_written() {
    let mut rt = with_hook("<Chart kind=\"pie\" />\n\n<div>raw</div>");
    let t = texts(&rt.tree());
    assert!(t.iter().any(|s| s.contains("<Chart")), "{t:?}");
    assert!(t.iter().any(|s| s.contains("<div>")), "{t:?}");
}

#[test]
fn without_a_hook_a_component_is_its_source() {
    let mut rt = from_text("<Badge label=\"New\" />", 400.0);
    let t = texts(&rt.tree());
    assert!(t.iter().any(|s| s.contains("<Badge")), "{t:?}");
}

#[test]
fn headings_are_keyed_by_a_unique_slug_and_listed() {
    let mut md: Markdown<Doc> = markdown();
    md.set("# Getting started\n\ntext\n\n## Install\n\n## Install\n");
    let heads = md.headings();
    let slugs: Vec<_> = heads.iter().map(|h| h.slug.as_str()).collect();
    assert_eq!(slugs, ["getting-started", "install", "install-1"]);
    assert_eq!(heads[1].level, 2);
    assert_eq!(heads[2].key.to_string(), "md#install-1");
    let mut rt = runtime(Doc::new(md), 400.0);
    let tree = rt.tree();
    for h in &heads {
        assert!(
            find(&tree, &h.key.to_string()).is_some(),
            "{} in {tree}",
            h.key
        );
    }
}
