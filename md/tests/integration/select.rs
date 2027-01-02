//! Selecting in a Markdown message and copying it: as plain text that follows the structure (list
//! marks, tabs between table cells, link text) and as the Markdown the blocks were written in.

use weft::{Cx, El, KeyEvent, Mods, Runtime, col};
use weft_md::Markdown;

struct Page {
    md: Markdown<Page>,
}

fn view(s: &Page, cx: &Cx) -> El<Page> {
    col().pad(8.0).child(s.md.view(cx).selectable())
}

fn page(text: &str) -> Runtime<Page> {
    let mut md = Markdown::new();
    md.set(text);
    Runtime::new(Page { md }, view, (600.0, 900.0), 1.0, false)
}

const CMD: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
    cmd: true,
};

fn select_all(rt: &mut Runtime<Page>) {
    assert!(rt.key_down(&KeyEvent {
        key: "a".into(),
        mods: CMD,
        repeat: false,
    }));
}

fn all_text(text: &str) -> String {
    let mut rt = page(text);
    select_all(&mut rt);
    rt.selected_text().expect("something is selected")
}

fn all_markdown(text: &str) -> String {
    let mut rt = page(text);
    select_all(&mut rt);
    assert!(rt.copy_selection_markdown());
    rt.clipboard().unwrap()
}

#[test]
fn a_copy_of_a_list_has_its_marks_and_the_paragraphs_around_it_are_a_blank_line_away() {
    let text = "Before the list\n\n- first item\n- second item\n  - nested one\n  - nested two\n- third\n\n1. one\n2. two\n\n- [x] done\n- [ ] not yet\n\nAfter";
    assert_eq!(
        all_text(text),
        "Before the list\n\n- first item\n- second item\n  - nested one\n  - nested two\n- third\n\n1. one\n2. two\n\n- [x] done\n- [ ] not yet\n\nAfter"
    );
}

#[test]
fn a_copy_of_a_table_has_tabs_between_cells_and_a_line_between_rows() {
    assert_eq!(
        all_text("Numbers:\n\n| name | n |\n|------|---|\n| one | 1 |\n| two | 2 |\n\nDone"),
        "Numbers:\n\nname\tn\none\t1\ntwo\t2\n\nDone"
    );
}

#[test]
fn a_copy_of_code_is_the_code_as_written_without_the_label_or_the_button() {
    let got =
        all_text("Run it:\n\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n\nThen stop.");
    assert_eq!(
        got,
        "Run it:\n\nfn main() {\n    println!(\"hi\");\n}\n\nThen stop."
    );
}

/// `Markdown::plain_text` stands for a message that is not built, so it is what a copy of the
/// built one gives, for every kind of block.
#[test]
fn the_plain_text_of_a_message_is_what_a_copy_of_all_of_it_gives() {
    for text in [
        "# Title\n\nSome *words*, `code`, $x^2$, a [link](https://example.com)[^1]\nand  \nlines.\n\n[^1]: The note.\n\n    More of it.",
        "- one\n- two\n\n  again\n\n  - deep\n    1. deeper\n- - in one line\n-\n- [x] done\n- [ ] not yet\n\n7. seven\n8. eight\n\nAfter",
        "> quoted\n>\n> - in a quote\n>\n> last\n\n> [!NOTE]\n> A note.\n>\n> | a | b |\n> |---|---|\n> | 1 | 2 |\n\nAfter",
        "- item\n\n  | a | b | c |\n  |---|---|---|\n  | 1 |  | 3 |\n  | 4 | 5 |  |\n  |  |  | 6 |\n\n  ```sh\n  ls\n\n  pwd\n  ```\n- next",
        "| a | b |\n|---|---|\n| `1` | |\n\nAfter\n\n```\n```\n\n---\n\n<div>\nraw\n</div>\n\nEnd",
        "![a cat](cat.png)\n\nWith ![](b.png) in it\n\n$$x^2 \\tag{1}$$\n\nEnd",
        "```mermaid\npie title Pets\n\"Dogs\" : 3\n\"Cats\" : 1\n```\n\n```mermaid\ngraph TD\nA-->B\n```\n\nEnd",
        "An open **bold\n\n```rust\nfn open() {",
        "One.\n\n| not | yet",
    ] {
        let mut md: Markdown<Page> = Markdown::new();
        md.set(text);
        let before = md.plain_text();
        assert_eq!(before, all_text(text), "{text}");
    }
}

#[test]
fn a_copy_of_a_link_is_its_text_not_its_address() {
    assert_eq!(
        all_text("See [the docs](https://example.com/guide) and **more** `code` here."),
        "See the docs and more code here."
    );
}

#[test]
fn a_copy_as_markdown_of_everything_is_the_source() {
    let text = "# Title\n\nSome *words* and a [link](https://example.com).\n\n- a\n- b\n\n| x | y |\n|---|---|\n| 1 | 2 |\n\n```py\nprint(1)\n```\n\n> quoted";
    assert_eq!(all_markdown(text), text);
}

#[test]
fn a_copy_as_markdown_of_a_whole_code_block_has_its_fence() {
    let text = "Intro\n\n```rust\nfn main() {}\n```\n\nOutro";
    let mut rt = page(text);
    let r = rt.rect_of("md/b2/code").expect("the code is built");
    rt.pointer_down(r.x + 0.5, r.y + r.h / 2.0);
    rt.pointer_move(r.right() - 0.5, r.y + r.h / 2.0);
    rt.pointer_up(r.right() - 0.5, r.y + r.h / 2.0);
    assert_eq!(rt.selected_text().as_deref(), Some("fn main() {}"));
    assert!(rt.copy_selection_markdown());
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("```rust\nfn main() {}\n```")
    );
    assert!(rt.copy_selection());
    assert_eq!(rt.clipboard().as_deref(), Some("fn main() {}"));
}

#[test]
fn a_copy_as_markdown_of_a_word_inside_a_paragraph_is_that_word_and_across_blocks_whole_lines() {
    let text = "Some **bold words** here\n\nSecond paragraph of *the* text";
    let mut rt = page(text);
    let r = rt.rect_of("md/b1").expect("a paragraph");
    // Two clicks near the start of "bold": the word.
    let mut found = None;
    for step in 0..40 {
        let x = r.x + 20.0 + step as f32 * 2.0;
        rt.press_at_with(x, r.y + r.h / 2.0, 2, Mods::default());
        if rt.selected_text().as_deref() == Some("bold") {
            found = Some(x);
            break;
        }
    }
    assert!(found.is_some(), "a point on the word bold");
    assert!(rt.copy_selection_markdown());
    assert_eq!(rt.clipboard().as_deref(), Some("bold"));

    // From the middle of the first paragraph to the middle of the second.
    let (a, b) = (rt.rect_of("md/b1").unwrap(), rt.rect_of("md/b2").unwrap());
    rt.pointer_down(a.x + a.w.min(120.0) * 0.5, a.y + a.h / 2.0);
    rt.pointer_move(b.x + 60.0, b.y + b.h / 2.0);
    rt.pointer_up(b.x + 60.0, b.y + b.h / 2.0);
    assert!(rt.copy_selection_markdown());
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("Some **bold words** here\n\nSecond paragraph of *the* text")
    );
    assert!(rt.copy_selection());
    let plain = rt.clipboard().unwrap();
    assert!(plain.contains("\n\n") && !plain.contains('*'), "{plain:?}");
}

#[test]
fn a_message_that_has_grown_since_a_block_was_built_still_copies_that_block_as_written() {
    let mut md: Markdown<Page> = Markdown::new();
    md.push_str("First block\n\n");
    md.push_str("Second block");
    let mut rt = Runtime::new(Page { md }, view, (600.0, 900.0), 1.0, false);
    select_all(&mut rt);
    assert!(rt.copy_selection_markdown());
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("First block\n\nSecond block")
    );
}

#[test]
fn copy_as_markdown_after_streaming_rule_or_display_math_matches_whole_parse() {
    for (chunks, whole) in [
        (&["Hello\n\n---\n\n", "World"][..], "Hello\n\n---\n\nWorld"),
        (
            &["Before\n$$x^2$$\n", "After"][..],
            "Before\n$$x^2$$\nAfter",
        ),
        (&["Before $$x^2$$", " After"][..], "Before $$x^2$$ After"),
    ] {
        let mut md: Markdown<Page> = Markdown::new();
        for chunk in chunks {
            md.push_str(chunk);
        }
        let mut rt = Runtime::new(Page { md }, view, (600.0, 900.0), 1.0, false);
        select_all(&mut rt);
        assert!(rt.copy_selection_markdown());
        assert_eq!(
            rt.clipboard().as_deref(),
            Some(all_markdown(whole).as_str()),
            "{chunks:?}"
        );
    }
}
