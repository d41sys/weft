//! Every kind of block and run, as the tree says it was drawn.

use crate::common;

use common::*;

const SAMPLE: &str = "# Title *here*

A paragraph with **bold**, *italic*, ~~gone~~, `code` and a [link](https://example.org/a).

- one
- two
  - nested
- [x] done
- [ ] todo

3. third
4. fourth

> quoted text
> more

```rust
fn main() {}
```

---

| a | b |
|---|---|
| 1 | 2 |

![alt text](http://example.org/y.png)

<div>raw html</div>
";

#[test]
fn every_kind_of_block_is_drawn() {
    let mut rt = from_text(SAMPLE, 600.0);
    let tree = rt.tree();
    let roles = |r: &str| by_role(&tree, r).len();
    assert_eq!(roles("heading"), 1);
    assert_eq!(
        roles("list"),
        3,
        "two bullet lists (one nested) and a numbered one"
    );
    assert_eq!(roles("listitem"), 7);
    assert_eq!(roles("checkbox"), 2);
    let t = texts(&tree);
    for want in [
        "Title here",
        "quoted text more",
        "fn main() {}",
        "Image: alt text",
        "<div>raw html</div>",
        "3.",
        "4.",
        "•",
        "◦",
    ] {
        assert!(t.iter().any(|x| x == want), "{want:?} in {t:?}");
    }
    // The table is there.
    assert!(
        all(&tree)
            .iter()
            .any(|n| n["key"].as_str().is_some_and(|k| k.ends_with("/grid")))
    );
}

#[test]
fn headings_step_down_in_size() {
    let mut rt = from_text(
        "# a\n\n## b\n\n### c\n\n#### d\n\n##### e\n\n###### f\n\nbody",
        600.0,
    );
    let tree = rt.tree();
    let heights: Vec<f32> = by_role(&tree, "heading")
        .iter()
        .map(|n| bounds(n).3)
        .collect();
    assert_eq!(heights.len(), 6);
    for w in heights.windows(2) {
        assert!(w[0] >= w[1], "{heights:?}");
    }
    assert!(heights[0] > heights[5]);
}

#[test]
fn spacing_between_blocks_is_the_themes() {
    let mut rt = from_text("one\n\ntwo\n\nthree", 600.0);
    let gap = rt.theme().prose.gap;
    let tree = rt.tree();
    let (b1, b2) = (
        bounds(find(&tree, "md/b1").unwrap()),
        bounds(find(&tree, "md/b2").unwrap()),
    );
    assert_eq!(b2.1 - (b1.1 + b1.3), gap);
}

#[test]
fn text_runs_keep_their_looks_and_breaks() {
    let mut rt = from_text("a *b* **c** ~~d~~ `e`  \nline two\nsoft", 600.0);
    let tree = rt.tree();
    let p = find(&tree, "md/b1").unwrap();
    assert_eq!(p["text"], "a b c d e\nline two soft");
}

#[test]
fn html_is_shown_as_written_and_never_interpreted() {
    let mut rt = from_text(
        "<script>alert(1)</script>\n\ninline <b>tag</b> and <img src=x onerror=y>\n\n<div>\n**not bold**\n</div>",
        600.0,
    );
    let tree = rt.tree();
    let t = texts(&tree).join("|");
    assert!(t.contains("<script>alert(1)</script>"), "{t}");
    assert!(
        t.contains("inline <b>tag</b> and <img src=x onerror=y>"),
        "{t}"
    );
    assert!(t.contains("<div>\n**not bold**\n</div>"), "{t}");
    assert!(by_role(&tree, "image").is_empty());
}

#[test]
fn an_image_is_a_labelled_stand_in_and_fetches_nothing() {
    let mut rt = from_text(
        "see ![a cat](http://example.org/cat.png) here\n\n![](x.png)",
        600.0,
    );
    let tree = rt.tree();
    let t = texts(&tree);
    assert!(t.contains(&"see Image: a cat here".to_string()), "{t:?}");
    assert!(t.contains(&"Image".to_string()), "{t:?}");
    let link = find(&tree, "md/b1/link-0").unwrap();
    assert_eq!(link["url"], "http://example.org/cat.png");
    assert!(by_role(&tree, "image").is_empty());
}

#[test]
fn a_link_calls_the_hook() {
    let mut rt = from_text("go [here](https://example.org/a) or [there](/b)", 600.0);
    rt.tree();
    assert!(rt.press_key("md/b1/link-0"));
    assert!(rt.press_key("md/b1/link-1"));
    assert_eq!(rt.state().followed, ["https://example.org/a", "/b"]);
}

#[test]
fn a_reference_link_finds_its_definition_in_an_earlier_block() {
    let mut rt = from_text(
        "[docs]: https://example.org/docs\n\nread the [docs] now",
        600.0,
    );
    let tree = rt.tree();
    let link = find(&tree, "md/b1/link-0").expect("a link");
    assert_eq!(link["url"], "https://example.org/docs");
}

#[test]
fn lists_nest_number_and_check() {
    let mut rt = from_text("3. a\n4. b\n   1. c\n\n- [x] done\n- [ ] todo", 600.0);
    let tree = rt.tree();
    let t = texts(&tree);
    for want in ["3.", "4.", "1."] {
        assert!(t.contains(&want.to_string()), "{want} in {t:?}");
    }
    let boxes = by_role(&tree, "checkbox");
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[0]["checked"], true);
    assert_eq!(boxes[1]["checked"], false);
    // The nested item is further in than its parent.
    let a = bounds(find(&tree, "md/b1/i0/0").unwrap()).0;
    let c = bounds(find(&tree, "md/b1/i1/1/i0/0").unwrap()).0;
    assert!(c > a + 10.0, "{c} > {a}");
}

#[test]
fn the_numbers_of_a_list_stay_on_one_line_in_large_text() {
    for first in [1, 9, 99, 999, 88_888] {
        for text_scale in [1.0, 1.5, 2.0, 3.0] {
            let mut rt = from_text(&format!("{first}. a\n{first}. b"), 600.0);
            rt.set_system(weft::SystemSettings {
                text_scale,
                ..weft::SystemSettings::default()
            });
            let tree = rt.tree();
            let mark = bounds(find(&tree, "md/b1/i1/m").unwrap());
            let word = bounds(find(&tree, "md/b1/i1/0").unwrap());
            assert_eq!(mark.3, word.3, "{first} at {text_scale}: {mark:?}");
        }
    }
}

#[test]
fn a_loose_list_is_spaced_more_than_a_tight_one() {
    let mut rt = from_text("- a\n- b\n\n\n- c\n\n---\n\n- x\n- y", 600.0);
    let tree = rt.tree();
    let step = |k1: &str, k2: &str| {
        let (a, b) = (
            bounds(find(&tree, k1).unwrap()),
            bounds(find(&tree, k2).unwrap()),
        );
        b.1 - (a.1 + a.3)
    };
    let loose = step("md/b1/i0", "md/b1/i1");
    let tight = step("md/b3/i0", "md/b3/i1");
    assert!(loose > tight, "{loose} > {tight}");
}

#[test]
fn a_quote_has_a_bar_and_muted_text() {
    let mut rt = from_text("> a quote\n>\n> - with a list", 600.0);
    let tree = rt.tree();
    let bar = bounds(find(&tree, "md/b1/bar").unwrap());
    let body = bounds(find(&tree, "md/b1").unwrap());
    assert_eq!(bar.3, body.3, "the bar is as tall as the quote");
    assert_eq!(bar.2, rt.theme().prose.quote_bar);
    assert!(find(&tree, "md/b1/1").is_some());
}

#[test]
fn indented_code_and_a_fence_without_a_language_are_code() {
    let mut rt = from_text("    indented\n\n```\nfenced\n```", 600.0);
    let tree = rt.tree();
    let t = texts(&tree);
    assert!(t.contains(&"indented".to_string()), "{t:?}");
    assert!(t.contains(&"fenced".to_string()), "{t:?}");
    assert!(
        t.contains(&"code".to_string()),
        "the label of a block with no language"
    );
}

#[test]
fn the_copy_button_puts_the_code_on_the_clipboard() {
    let mut rt = from_text("```py\nprint(1)\nprint(2)\n```", 600.0);
    rt.tree();
    assert!(rt.press_key("md/b1/copy"));
    assert_eq!(rt.clipboard().as_deref(), Some("print(1)\nprint(2)"));
}

#[test]
fn the_document_can_be_replaced_and_cleared() {
    let mut md = markdown();
    md.set("one\n\ntwo");
    assert_eq!(md.finished_blocks(), 1);
    md.set("one\n\ntwo\n\nthree");
    assert_eq!(
        md.finished_blocks(),
        2,
        "text that begins with the old is an append"
    );
    md.set("other");
    assert_eq!(md.finished_blocks(), 0);
    assert_eq!(md.source(), "other");
    md.clear();
    assert!(md.is_empty() && !md.has_open_block());
    let mut rt = runtime(Doc::new(md), 300.0);
    let tree = rt.tree();
    assert!(by_role(&tree, "text").is_empty());
}
