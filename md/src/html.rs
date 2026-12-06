//! Markdown as HTML for the clipboard: what a copy of a selection writes beside its text, so a
//! program that pastes rich text gets lists as lists, tables as tables, code as code and links as
//! links.
//!
//! Only what the document says is written, and nothing in it is trusted: raw HTML in the source
//! is written as text (as the view shows it), a link keeps its address only when that is a web
//! or mail address or a relative one, and a picture is its label (nothing is fetched).

use pulldown_cmark::{Alignment, CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// The HTML of a piece of Markdown, as a fragment: no `html` or `body` around it.
pub fn to_html(markdown: &str) -> String {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    render_events(Parser::new_ext(markdown, options), markdown.len() * 2)
}

fn render_events<'a>(events: impl Iterator<Item = Event<'a>>, capacity: usize) -> String {
    let mut out = String::with_capacity(capacity);
    let mut aligns: Vec<Alignment> = Vec::new();
    let mut head = false;
    let mut in_tbody = false;
    let mut column = 0;
    for event in events {
        match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => out.push_str("<p>"),
                Tag::Heading { level, .. } => out.push_str(&format!("<h{}>", level as usize)),
                Tag::BlockQuote(_) => out.push_str("<blockquote>\n"),
                Tag::CodeBlock(kind) => {
                    out.push_str("<pre><code");
                    if let CodeBlockKind::Fenced(info) = kind {
                        let lang = info.split_whitespace().next().unwrap_or("");
                        if !lang.is_empty()
                            && lang
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || "+-_#.".contains(c))
                        {
                            out.push_str(&format!(" class=\"language-{lang}\""));
                        }
                    }
                    out.push('>');
                }
                Tag::HtmlBlock => out.push_str("<pre>"),
                Tag::List(None) => out.push_str("<ul>\n"),
                Tag::List(Some(1)) => out.push_str("<ol>\n"),
                Tag::List(Some(n)) => out.push_str(&format!("<ol start=\"{n}\">\n")),
                Tag::Item => out.push_str("<li>"),
                Tag::Table(a) => {
                    aligns = a;
                    in_tbody = false;
                    out.push_str("<table>\n");
                }
                Tag::TableHead => {
                    head = true;
                    column = 0;
                    out.push_str("<thead>\n<tr>\n");
                }
                Tag::TableRow => {
                    column = 0;
                    out.push_str("<tr>\n");
                }
                Tag::TableCell => {
                    out.push_str(if head { "<th" } else { "<td" });
                    match aligns.get(column) {
                        Some(Alignment::Left) => out.push_str(" align=\"left\""),
                        Some(Alignment::Center) => out.push_str(" align=\"center\""),
                        Some(Alignment::Right) => out.push_str(" align=\"right\""),
                        _ => {}
                    }
                    out.push('>');
                }
                Tag::Emphasis => out.push_str("<em>"),
                Tag::Strong => out.push_str("<strong>"),
                Tag::Strikethrough => out.push_str("<del>"),
                Tag::Link { dest_url, .. } => {
                    if safe_address(&dest_url) {
                        out.push_str("<a href=\"");
                        escape(&mut out, &dest_url);
                        out.push_str("\">");
                    } else {
                        out.push_str("<a>");
                    }
                }
                Tag::FootnoteDefinition(label) => {
                    out.push_str("<div><strong>[");
                    escape(&mut out, &label);
                    out.push_str("]</strong>\n");
                }
                // The label of a picture comes as its text events; the picture is not fetched.
                _ => {}
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => out.push_str("</p>\n"),
                TagEnd::Heading(level) => out.push_str(&format!("</h{}>\n", level as usize)),
                TagEnd::BlockQuote(_) => out.push_str("</blockquote>\n"),
                TagEnd::CodeBlock => out.push_str("</code></pre>\n"),
                TagEnd::HtmlBlock => out.push_str("</pre>\n"),
                TagEnd::List(ordered) => out.push_str(if ordered { "</ol>\n" } else { "</ul>\n" }),
                TagEnd::Item => out.push_str("</li>\n"),
                TagEnd::Table => {
                    if in_tbody {
                        out.push_str("</tbody>\n");
                        in_tbody = false;
                    }
                    out.push_str("</table>\n");
                }
                TagEnd::TableHead => {
                    head = false;
                    in_tbody = true;
                    out.push_str("</tr>\n</thead>\n<tbody>\n");
                }
                TagEnd::TableRow => out.push_str("</tr>\n"),
                TagEnd::TableCell => {
                    out.push_str(if head { "</th>\n" } else { "</td>\n" });
                    column += 1;
                }
                TagEnd::Emphasis => out.push_str("</em>"),
                TagEnd::Strong => out.push_str("</strong>"),
                TagEnd::Strikethrough => out.push_str("</del>"),
                TagEnd::Link => out.push_str("</a>"),
                TagEnd::FootnoteDefinition => out.push_str("</div>\n"),
                _ => {}
            },
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => escape(&mut out, &t),
            Event::Code(t) | Event::InlineMath(t) | Event::DisplayMath(t) => {
                out.push_str("<code>");
                escape(&mut out, &t);
                out.push_str("</code>");
            }
            Event::SoftBreak => out.push('\n'),
            Event::HardBreak => out.push_str("<br>\n"),
            Event::Rule => out.push_str("<hr>\n"),
            Event::TaskListMarker(done) => out.push_str(if done { "☑ " } else { "☐ " }),
            Event::FootnoteReference(label) => {
                out.push('[');
                escape(&mut out, &label);
                out.push(']');
            }
        }
    }
    out
}

/// Whether a link's address may be written: a web or mail address, or a non-empty relative or
/// same-page reference (never a protocol-relative `//`, `\\`, `/\`, or `\/` network-path URL).
/// The scheme is read as a browser reads it, with white space and control characters inside it
/// ignored and no regard for case.
fn safe_address(url: &str) -> bool {
    let cleaned: String = url
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.is_empty()
        || cleaned.starts_with("//")
        || cleaned.starts_with("\\\\")
        || cleaned.starts_with("/\\")
        || cleaned.starts_with("\\/")
    {
        return false;
    }
    match cleaned.find([':', '/', '\\', '?', '#']) {
        Some(p) if cleaned.as_bytes()[p] == b':' => {
            matches!(&cleaned[..p], "http" | "https" | "mailto")
        }
        _ => true,
    }
}

fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_a_list() {
        assert_eq!(
            to_html("- one\n- two **bold**\n"),
            "<ul>\n<li>one</li>\n<li>two <strong>bold</strong></li>\n</ul>\n"
        );
        assert_eq!(
            to_html("3. a\n4. b\n"),
            "<ol start=\"3\">\n<li>a</li>\n<li>b</li>\n</ol>\n"
        );
        assert!(to_html("1. a\n").starts_with("<ol>\n"));
        assert!(to_html("- [x] done\n- [ ] todo\n").contains("<li>☑ done</li>"));
    }

    #[test]
    fn a_table_is_a_table() {
        let h = to_html("| a | b |\n|:--|--:|\n| 1 | 2 |\n");
        assert_eq!(
            h,
            "<table>\n<thead>\n<tr>\n<th align=\"left\">a</th>\n<th align=\"right\">b</th>\n</tr>\n</thead>\n<tbody>\n<tr>\n<td align=\"left\">1</td>\n<td align=\"right\">2</td>\n</tr>\n</tbody>\n</table>\n"
        );
    }

    #[test]
    fn code_headings_quotes_and_rules() {
        assert_eq!(
            to_html("```rust\nlet a = 1 < 2;\n```\n"),
            "<pre><code class=\"language-rust\">let a = 1 &lt; 2;\n</code></pre>\n"
        );
        // A language that is not a plain word is not a class.
        assert!(to_html("```a\"b\nx\n```\n").starts_with("<pre><code>"));
        assert_eq!(to_html("## Title\n"), "<h2>Title</h2>\n");
        assert_eq!(
            to_html("> quoted\n"),
            "<blockquote>\n<p>quoted</p>\n</blockquote>\n"
        );
        assert_eq!(to_html("a `b<c` d"), "<p>a <code>b&lt;c</code> d</p>\n");
        assert!(to_html("---\n").contains("<hr>"));
        assert_eq!(to_html("~~gone~~"), "<p><del>gone</del></p>\n");
    }

    #[test]
    fn links_keep_only_safe_addresses_and_raw_html_is_text() {
        assert_eq!(
            to_html("[x](https://a.b/?q=1&r=\"2\")"),
            "<p><a href=\"https://a.b/?q=1&amp;r=&quot;2&quot;\">x</a></p>\n"
        );
        assert_eq!(
            to_html("[x](mailto:a@b.c)"),
            "<p><a href=\"mailto:a@b.c\">x</a></p>\n"
        );
        assert_eq!(
            to_html("[x](docs/a.md#top)"),
            "<p><a href=\"docs/a.md#top\">x</a></p>\n"
        );
        for bad in [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "java%0Ascript:x",
            "data:text/html,x",
            "vbscript:x",
            "file:///etc/passwd",
        ] {
            let h = to_html(&format!("[x]({bad})"));
            assert!(!h.contains("href"), "{bad}: {h}");
        }
        assert_eq!(
            to_html("a <b>c</b> <script>x</script>"),
            "<p>a &lt;b&gt;c&lt;/b&gt; &lt;script&gt;x&lt;/script&gt;</p>\n"
        );
        let h = to_html("<div onclick=\"x\">\nhi\n</div>\n");
        assert!(!h.contains("<div"), "{h}");
        // A picture is its label.
        assert_eq!(to_html("![a cat](http://x/cat.png)"), "<p>a cat</p>\n");
    }

    #[test]
    fn protocol_relative_and_empty_urls_are_blocked() {
        for bad in [
            "//evil.example/x",
            "\\\\evil.example/x",
            "/\\evil.example/x",
            "\\/evil.example/x",
            "  //evil.example/x",
            "/\t/evil.example/x",
            "",
            "   ",
        ] {
            assert!(
                !safe_address(bad),
                "expected safe_address({bad:?}) == false"
            );
        }
        for md in [
            "[x](//evil.example/x)",
            "[x](  //evil.example/x)",
            "[x](<\\\\\\\\evil.example/x>)",
            "[x](</\\\\evil.example/x>)",
            "[x](<\\\\/evil.example/x>)",
            "[x]()",
            "[x](   )",
        ] {
            let h = to_html(md);
            assert!(!h.contains("href"), "{md}: {h}");
            assert_eq!(h, "<p><a>x</a></p>\n", "{md}: {h}");
        }
    }

    #[test]
    fn legitimate_relative_and_allowed_scheme_urls_keep_href() {
        for good in [
            "/docs/guide.md",
            "docs/a.md#top",
            "#section",
            "./foo",
            "../bar",
            "http://example.com/a",
            "https://example.com/a",
            "mailto:user@example.com",
        ] {
            assert!(
                safe_address(good),
                "expected safe_address({good:?}) == true"
            );
            let h = to_html(&format!("[x]({good})"));
            assert_eq!(
                h,
                format!("<p><a href=\"{good}\">x</a></p>\n"),
                "{good}: {h}"
            );
        }
        // Backslash before colon acts as a path separator, not a scheme delimiter.
        assert!(safe_address("foo\\bar:baz"));
        assert!(!safe_address("javascript:alert(1)"));
        assert!(!safe_address("javascript:\\foo"));
    }

    #[test]
    fn footnote_definition_preserves_label_in_valid_html() {
        let h = to_html("Body[^1].\n\n[^1]: Footnote body\n");
        assert!(h.contains("<p>Body[1].</p>\n"), "{h}");
        assert!(
            h.contains("<div><strong>[1]</strong>\n<p>Footnote body</p>\n</div>\n"),
            "{h}"
        );
        assert!(!h.contains("<p><p>"), "{h}");

        let escaped = to_html("Ref[^a&b].\n\n[^a&b]: Note\n");
        assert!(
            escaped.contains("<div><strong>[a&amp;b]</strong>\n<p>Note</p>\n</div>\n"),
            "{escaped}"
        );
    }

    #[test]
    fn table_tbody_is_only_closed_when_opened() {
        let h = to_html("| a |\n|---|\n| 1 |\n\n| b |\n|---|\n| 2 |\n");
        assert_eq!(h.matches("<tbody>\n").count(), 2, "{h}");
        assert_eq!(h.matches("</tbody>\n").count(), 2, "{h}");

        let headless = render_events(
            [
                Event::Start(Tag::Table(Vec::new())),
                Event::Start(Tag::TableRow),
                Event::Start(Tag::TableCell),
                Event::Text("x".into()),
                Event::End(TagEnd::TableCell),
                Event::End(TagEnd::TableRow),
                Event::End(TagEnd::Table),
            ]
            .into_iter(),
            64,
        );
        assert!(!headless.contains("</tbody>"), "{headless}");
        assert_eq!(headless, "<table>\n<tr>\n<td>x</td>\n</tr>\n</table>\n");
    }
}
