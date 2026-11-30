//! Copying a selection in a Markdown message writes HTML built from its structure beside the
//! text, and Markdown copies write the Markdown as the text alone. No window: the runtime keeps
//! the copy in memory.

use weft::{Cx, El, KeyEvent, Runtime, col};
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

/// What a copy of everything writes: its plain text and its HTML.
fn copied(text: &str) -> (String, String) {
    let mut rt = page(text);
    assert!(rt.key_down(&KeyEvent::new("a").cmd()));
    assert!(rt.key_down(&KeyEvent::new("c").cmd()));
    let item = rt.clipboard_item();
    (item.text.expect("text"), item.html.expect("html"))
}

#[test]
fn a_copied_list_is_a_list_in_html() {
    let (text, html) = copied("Before\n\n- one\n- two **bold**\n  - nested\n\nAfter");
    assert_eq!(text, "Before\n\n- one\n- two bold\n  - nested\n\nAfter");
    assert!(html.starts_with("<meta charset=\"utf-8\">"), "{html}");
    assert!(html.contains("<p>Before</p>"), "{html}");
    assert!(
        html.contains("<ul>\n<li>one</li>\n<li>two <strong>bold</strong>"),
        "{html}"
    );
    assert!(html.contains("<ul>\n<li>nested</li>\n</ul>"), "{html}");
    assert!(html.contains("<p>After</p>"), "{html}");
}

#[test]
fn a_copied_numbered_list_is_ol_with_its_start() {
    let (_, html) = copied("3. three\n4. four\n");
    assert!(html.contains("<ol start=\"3\">"), "{html}");
}

#[test]
fn a_copied_table_is_a_table_in_html() {
    let (text, html) = copied("| name | n |\n|------|--:|\n| one | 1 |\n| two | 2 |\n");
    assert_eq!(text, "name\tn\none\t1\ntwo\t2");
    assert!(html.contains("<table>"), "{html}");
    assert!(
        html.contains("<th>name</th>") && html.contains("<th align=\"right\">n</th>"),
        "{html}"
    );
    assert!(
        html.contains("<td>one</td>") && html.contains("<td align=\"right\">2</td>"),
        "{html}"
    );
    assert_eq!(html.matches("<tr>").count(), 3, "{html}");
}

#[test]
fn copied_code_headings_and_links_keep_their_structure() {
    let (_, html) = copied(
        "# Title\n\n```rust\nlet a = 1 < 2;\n```\n\nSee [the docs](https://example.org/a?b=1&c=2) and `x`.",
    );
    assert!(html.contains("<h1>Title</h1>"), "{html}");
    assert!(
        html.contains("<pre><code class=\"language-rust\">let a = 1 &lt; 2;"),
        "{html}"
    );
    assert!(
        html.contains("<a href=\"https://example.org/a?b=1&amp;c=2\">the docs</a>"),
        "{html}"
    );
    assert!(html.contains("<code>x</code>"), "{html}");
}

#[test]
fn what_a_message_says_is_never_markup_in_what_is_copied() {
    let (_, html) = copied(
        "Text <script>alert(1)</script> and [click](javascript:alert(1)) and ![p](http://x/y.png)\n",
    );
    assert!(!html.contains("<script"), "{html}");
    assert!(!html.contains("javascript"), "{html}");
    assert!(!html.contains("<img"), "{html}");
    assert!(html.contains("&lt;script&gt;"), "{html}");
}

#[test]
fn copy_as_markdown_writes_the_markdown_as_plain_text_alone() {
    let mut rt = page("- one\n- two\n");
    assert!(rt.key_down(&KeyEvent::new("a").cmd()));
    assert!(rt.copy_selection_markdown());
    let item = rt.clipboard_item();
    assert_eq!(item.text.as_deref(), Some("- one\n- two"));
    assert!(item.html.is_none());
}

#[test]
fn a_drag_across_blocks_copies_the_html_of_the_blocks_it_touches_and_no_more() {
    let mut rt = page("Some **bold words** here\n\nSecond paragraph of *the* text\n\nThird block");
    let (a, b) = (rt.rect_of("md/b1").unwrap(), rt.rect_of("md/b2").unwrap());
    rt.pointer_down(a.x + a.w.min(120.0) * 0.5, a.y + a.h / 2.0);
    rt.pointer_move(b.x + 60.0, b.y + b.h / 2.0);
    rt.pointer_up(b.x + 60.0, b.y + b.h / 2.0);
    assert!(rt.copy_selection());
    let html = rt.clipboard_item().html.unwrap();
    assert!(html.contains("<strong>bold words</strong>"), "{html}");
    assert!(html.contains("<em>the</em>"), "{html}");
    assert!(!html.contains("Third"), "{html}");
}

#[test]
fn a_whole_code_block_is_pre_and_code() {
    let mut rt = page("Intro\n\n```rust\nfn main() {}\n```\n\nOutro");
    let r = rt.rect_of("md/b2/code").expect("the code is built");
    rt.pointer_down(r.x + 0.5, r.y + r.h / 2.0);
    rt.pointer_move(r.right() - 0.5, r.y + r.h / 2.0);
    rt.pointer_up(r.right() - 0.5, r.y + r.h / 2.0);
    assert!(rt.copy_selection());
    let item = rt.clipboard_item();
    assert_eq!(item.text.as_deref(), Some("fn main() {}"));
    assert!(
        item.html
            .unwrap()
            .contains("<pre><code class=\"language-rust\">fn main() {}\n</code></pre>")
    );
}
