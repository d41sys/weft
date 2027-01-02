//! Text that is not finished is drawn as if it were: the same elements as the closed form, no
//! stray marks, and a half row or a line that may become something else does not show.

use crate::common;

use common::*;
use serde_json::Value;

fn tree(text: &str) -> Value {
    from_text(text, 500.0).tree()
}

fn same(open: &str, closed: &str) {
    assert_eq!(tree(open), tree(closed), "{open:?} against {closed:?}");
}

#[test]
fn an_unclosed_mark_draws_as_the_closed_form() {
    same("a **bold", "a **bold**");
    same("a *it", "a *it*");
    same("a _it", "a _it_");
    same("a ~~gone", "a ~~gone~~");
    same("a `code", "a `code`");
    same("a ``co`de", "a ``co`de``");
    same("***both", "***both***");
    same("a **b and *c", "a **b and *c***");
    same("# Head **bo", "# Head **bo**");
    same("- item **bo", "- item **bo**");
    same("> quote *it", "> quote *it*");
    same("text\n\nnext **bold", "text\n\nnext **bold**");
}

#[test]
fn an_unclosed_link_draws_as_the_closed_form() {
    same(
        "see [the docs](https://example.org/do",
        "see [the docs](https://example.org/do)",
    );
    same(
        "see [the docs](https://example.org \"ti",
        "see [the docs](https://example.org \"ti\")",
    );
    same("**[a](b", "**[a](b)**");
    let t = tree("see [the docs](https://example.org/do");
    let link = find(&t, "md/b1/link-0").expect("a link while it is being typed");
    assert_eq!(link["url"], "https://example.org/do");
}

#[test]
fn an_unclosed_fence_draws_as_the_closed_form() {
    same("```rust\nfn main() {", "```rust\nfn main() {\n```");
    same("intro\n\n```\ncode", "intro\n\n```\ncode\n```");
    // The closing line half typed is not shown, and when it is complete it is gone too.
    same("```rust\nfn x()\n``", "```rust\nfn x()\n```");
    same("```rust\nfn x()\n```", "```rust\nfn x()\n```\n");
    let t = tree("```rust\nlet a = **b;");
    assert!(
        texts(&t).contains(&"let a = **b;".to_string()),
        "no repair inside code"
    );
}

#[test]
fn a_mark_with_nothing_after_it_is_not_drawn() {
    same("a **", "a");
    same("a `", "a");
    same("a ~~", "a");
    same("a *", "a");
    same("a ~~gone~", "a ~~gone~~");
}

#[test]
fn a_half_row_of_a_table_waits() {
    let head = "| a | b |\n|---|---|\n| 1 | 2 |\n";
    for half in ["|", "| 3", "| 3 |", "| 3 | 4"] {
        same(&format!("{head}{half}"), head);
    }
    // The finished row comes in whole.
    let full = tree(&format!("{head}| 3 | 4 |\n"));
    let cells = texts(&full)
        .iter()
        .filter(|t| matches!(t.as_str(), "3" | "4"))
        .count();
    assert_eq!(cells, 2);
}

#[test]
fn a_table_that_has_not_got_its_second_line_waits_whole() {
    for part in [
        "|",
        "| a | b |",
        "| a | b |\n",
        "| a | b |\n|",
        "| a | b |\n|--",
        "| a | b |\n|---|--",
    ] {
        let t = tree(part);
        assert!(texts(&t).is_empty(), "{part:?} drew {:?}", texts(&t));
    }
    let t = tree("| a | b |\n|---|---|\n");
    assert!(
        all(&t)
            .iter()
            .any(|n| n["key"].as_str().is_some_and(|k| k.ends_with("/grid")))
    );
    // A paragraph that only began with a pipe is drawn once it is finished.
    let t = tree("| not a table\n\nnext");
    assert!(texts(&t).contains(&"| not a table".to_string()));
}

#[test]
fn a_line_that_may_become_a_heading_or_a_list_is_not_drawn_back_and_forth() {
    for (part, whole) in [
        ("Foo\n-", "Foo\n"),
        ("Foo\n--", "Foo\n"),
        ("Foo\n=", "Foo\n"),
        ("Foo\n1.", "Foo\n"),
        ("Foo\n##", "Foo\n"),
        ("Foo\n>", "Foo\n"),
        ("Foo\n*", "Foo\n"),
        ("Foo\n- [", "Foo\n"),
        ("Foo\n- [x", "Foo\n"),
        ("Foo\n``", "Foo\n"),
        ("Foo\n```ru", "Foo\n"),
    ] {
        same(part, whole);
    }
    // Once the line is more, it is what it is.
    let t = tree("Foo\n- bar");
    assert_eq!(by_role(&t, "list").len(), 1);
    let t = tree("Foo\n---\n");
    assert_eq!(
        by_role(&t, "heading").len(),
        1,
        "the underline of a heading, once complete"
    );
}

/// The text of a document, as it is drawn after each character of it has arrived.
fn every_prefix(doc: &str) -> Vec<Value> {
    doc.char_indices()
        .skip(1)
        .map(|(i, _)| i)
        .chain(std::iter::once(doc.len()))
        .map(|i| {
            let mut m = markdown();
            m.set(&doc[..i]);
            runtime(Doc::new(m), 500.0).tree()
        })
        .collect()
}

#[test]
fn no_stray_marks_flash_while_a_reply_streams() {
    let doc = "Here is **bold text** and *italic text* and ~~struck~~ and `some code` with a \
[link text](https://example.org/path) at the end.\n\n- first **item**\n- second *item* with `code`\n\n\
> a quote with **bold**\n\n## A heading with *emphasis*\n\n```rust\nlet x = 1;\n```\n\nDone.";
    for (i, t) in every_prefix(doc).iter().enumerate() {
        for text in texts(t) {
            if text.contains("let x") {
                continue;
            }
            for mark in ["**", "~~", "`", "]("] {
                assert!(!text.contains(mark), "prefix {i}: {mark:?} in {text:?}");
            }
            // A lone star or underscore: none in this document is meant to show.
            assert!(
                !text.contains('*') && !text.contains('_'),
                "prefix {i}: {text:?}"
            );
        }
    }
}

#[test]
fn text_does_not_jump_back_when_the_closer_arrives() {
    // The words that are shown only grow: what was drawn is a prefix of what is drawn next
    // (marks apart), so nothing is restyled and reflowed when a closer arrives.
    let doc =
        "A sentence with **strong words in it** and `code here` and [a link](http://x.y/z) end.";
    let mut last = String::new();
    for t in every_prefix(doc) {
        // The one jump there is: the brackets of `[a link]` show until its `(` comes.
        let now: String = texts(&t)
            .join("")
            .chars()
            .filter(|c| !matches!(c, '[' | ']'))
            .collect();
        assert!(now.starts_with(&last), "{now:?} does not extend {last:?}");
        last = now;
    }
}

#[test]
fn a_finished_text_holds_nothing_back() {
    let mut md = markdown();
    md.push_str("|x| is the absolute value");
    assert_eq!(md.plain_text(), "", "it may be a table that is on its way");
    md.finish();
    assert_eq!(md.plain_text(), "|x| is the absolute value");
    md.push_str(" and **more");
    md.finish();
    assert!(md.plain_text().contains("**more"), "{}", md.plain_text());
}
