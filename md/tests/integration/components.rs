//! Components written in the text (MDX) are drawn by the app's hook; headings are listed with
//! their anchors and keys.

use crate::common;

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
fn headings_are_listed_with_a_unique_slug_and_the_key_they_are_drawn_under() {
    let mut md: Markdown<Doc> = markdown();
    md.set("# Getting started\n\ntext\n\n## Install\n\n## Install\n");
    let heads = md.headings();
    let slugs: Vec<_> = heads.iter().map(|h| h.slug.as_str()).collect();
    assert_eq!(slugs, ["getting-started", "install", "install-1"]);
    assert_eq!(heads[1].level, 2);
    let keys: Vec<_> = heads.iter().map(|h| h.key.to_string()).collect();
    assert_eq!(keys, ["md/b1", "md/b3", "md/b4"]);
    let mut rt = runtime(Doc::new(md), 400.0);
    let tree = rt.tree();
    for h in &heads {
        assert_eq!(
            find(&tree, &h.key.to_string()).map(|n| n["role"].clone()),
            Some("heading".into()),
            "{} in {tree}",
            h.key
        );
    }
}

#[test]
fn many_headings_of_one_name_are_numbered_in_order() {
    // Were each numbered from the start again, this would take hours.
    let n = 200_000;
    let mut md: Markdown<()> = Markdown::new();
    md.set(&"# a\n".repeat(n));
    let heads = md.headings();
    assert_eq!(heads[1].slug, "a-1");
    assert_eq!(heads[n - 1].slug, format!("a-{}", n - 1));
}

#[test]
fn a_slug_with_a_suffix_another_heading_has_is_made_unlike_it() {
    let mut md: Markdown<Doc> = markdown();
    md.set("# Intro\n\n# Intro\n\n# Intro 1\n");
    let slugs: Vec<_> = md.headings().into_iter().map(|h| h.slug).collect();
    assert_eq!(slugs, ["intro", "intro-1", "intro-1-1"]);
}

#[test]
fn a_streamed_heading_keeps_its_key_while_its_words_come_in_and_after() {
    let md: Markdown<Doc> = markdown();
    let chunks = ["Intro\n\n## Get", "ting ", "started", "\n\nMore text"].map(String::from);
    let mut rt = runtime(Doc::new(md).with_chunks(chunks), 400.0);
    let mut keys = Vec::new();
    for _ in 0..4 {
        assert!(rt.press_key("append"));
        let key = rt.state().md.headings()[0].key.to_string();
        assert!(find(&rt.tree(), &key).is_some(), "{key}");
        keys.push(key);
    }
    assert!(keys.iter().all(|k| k == "md/b2"), "{keys:?}");
    assert_eq!(rt.state().md.headings()[0].slug, "getting-started");
}
