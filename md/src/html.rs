//! Markdown as HTML for the clipboard: what a copy of a selection writes beside its text, so a
//! program that pastes rich text gets lists as lists, tables as tables, code as code and links as
//! links.
//!
//! Only what the document says is written, and nothing in it is trusted: raw HTML in the source
//! is written as text (as the view shows it), a link keeps its address only when that is a web
//! or mail address or a relative one, and a picture is its label (nothing is fetched).

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Maximum byte length of HTML emitted by [`to_html`] (32 MiB, twice `MAX_SOURCE_BYTES`).
pub const MAX_HTML_BYTES: usize = 2 * crate::block::MAX_SOURCE_BYTES;

/// The HTML of a piece of Markdown, as a fragment: no `html` or `body` around it.
///
/// Inputs exceeding `MAX_SOURCE_BYTES` are clamped on a valid UTF-8 character boundary, and
/// output is capped at [`MAX_HTML_BYTES`] without splitting a UTF-8 character, HTML entity,
/// or tag.
pub fn to_html(markdown: &str) -> String {
    to_html_bounded(markdown, MAX_HTML_BYTES)
}

fn to_html_bounded(markdown: &str, max_bytes: usize) -> String {
    let clamped = crate::block::clamp_utf8(markdown, crate::block::MAX_SOURCE_BYTES);
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let mut out =
        String::with_capacity(clamped.len().saturating_mul(2).min(max_bytes).min(1 << 20));
    let mut aligns: Vec<Alignment> = Vec::new();
    let mut head = false;
    let mut column = 0;
    for event in Parser::new_ext(clamped, options) {
        let ok = match event {
            Event::Start(tag) => match tag {
                Tag::Paragraph => push_bounded(&mut out, "<p>", max_bytes),
                Tag::Heading { level, .. } => {
                    push_bounded(&mut out, heading_open(level), max_bytes)
                }
                Tag::BlockQuote(_) => push_bounded(&mut out, "<blockquote>\n", max_bytes),
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        CodeBlockKind::Fenced(ref info) => {
                            let l = info.split_whitespace().next().unwrap_or("");
                            if !l.is_empty()
                                && l.chars()
                                    .all(|c| c.is_ascii_alphanumeric() || "+-_#.".contains(c))
                            {
                                Some(l)
                            } else {
                                None
                            }
                        }
                        CodeBlockKind::Indented => None,
                    };
                    match lang {
                        Some(l) => {
                            let needed = "<pre><code class=\"language-\">"
                                .len()
                                .saturating_add(l.len());
                            if out.len().saturating_add(needed) > max_bytes {
                                false
                            } else {
                                out.push_str("<pre><code class=\"language-");
                                out.push_str(l);
                                out.push_str("\">");
                                true
                            }
                        }
                        None => push_bounded(&mut out, "<pre><code>", max_bytes),
                    }
                }
                Tag::HtmlBlock => push_bounded(&mut out, "<pre>", max_bytes),
                Tag::List(None) => push_bounded(&mut out, "<ul>\n", max_bytes),
                Tag::List(Some(1)) => push_bounded(&mut out, "<ol>\n", max_bytes),
                Tag::List(Some(n)) => {
                    let tag = format!("<ol start=\"{n}\">\n");
                    push_bounded(&mut out, &tag, max_bytes)
                }
                Tag::Item => push_bounded(&mut out, "<li>", max_bytes),
                Tag::Table(a) => {
                    aligns = a;
                    push_bounded(&mut out, "<table>\n", max_bytes)
                }
                Tag::TableHead => {
                    head = true;
                    column = 0;
                    push_bounded(&mut out, "<thead>\n<tr>\n", max_bytes)
                }
                Tag::TableRow => {
                    column = 0;
                    push_bounded(&mut out, "<tr>\n", max_bytes)
                }
                Tag::TableCell => {
                    let cell = match (head, aligns.get(column)) {
                        (true, Some(Alignment::Left)) => "<th align=\"left\">",
                        (true, Some(Alignment::Center)) => "<th align=\"center\">",
                        (true, Some(Alignment::Right)) => "<th align=\"right\">",
                        (true, _) => "<th>",
                        (false, Some(Alignment::Left)) => "<td align=\"left\">",
                        (false, Some(Alignment::Center)) => "<td align=\"center\">",
                        (false, Some(Alignment::Right)) => "<td align=\"right\">",
                        (false, _) => "<td>",
                    };
                    push_bounded(&mut out, cell, max_bytes)
                }
                Tag::Emphasis => push_bounded(&mut out, "<em>", max_bytes),
                Tag::Strong => push_bounded(&mut out, "<strong>", max_bytes),
                Tag::Strikethrough => push_bounded(&mut out, "<del>", max_bytes),
                Tag::Link { dest_url, .. } => {
                    if safe_address(&dest_url) {
                        let needed = "<a href=\"\">".len().saturating_add(escaped_len(&dest_url));
                        if out.len().saturating_add(needed) > max_bytes {
                            false
                        } else {
                            out.push_str("<a href=\"");
                            let ok = escape_bounded(&mut out, &dest_url, max_bytes);
                            debug_assert!(ok);
                            out.push_str("\">");
                            true
                        }
                    } else {
                        push_bounded(&mut out, "<a>", max_bytes)
                    }
                }
                Tag::FootnoteDefinition(label) => {
                    let needed = "<div><strong>[]</strong>\n"
                        .len()
                        .saturating_add(escaped_len(&label));
                    if out.len().saturating_add(needed) > max_bytes {
                        false
                    } else {
                        out.push_str("<div><strong>[");
                        let ok = escape_bounded(&mut out, &label, max_bytes);
                        debug_assert!(ok);
                        out.push_str("]</strong>\n");
                        true
                    }
                }
                // The label of a picture comes as its text events; the picture is not fetched.
                _ => true,
            },
            Event::End(tag) => match tag {
                TagEnd::Paragraph => push_bounded(&mut out, "</p>\n", max_bytes),
                TagEnd::Heading(level) => push_bounded(&mut out, heading_close(level), max_bytes),
                TagEnd::BlockQuote(_) => push_bounded(&mut out, "</blockquote>\n", max_bytes),
                TagEnd::CodeBlock => push_bounded(&mut out, "</code></pre>\n", max_bytes),
                TagEnd::HtmlBlock => push_bounded(&mut out, "</pre>\n", max_bytes),
                TagEnd::List(ordered) => push_bounded(
                    &mut out,
                    if ordered { "</ol>\n" } else { "</ul>\n" },
                    max_bytes,
                ),
                TagEnd::Item => push_bounded(&mut out, "</li>\n", max_bytes),
                TagEnd::Table => push_bounded(&mut out, "</tbody>\n</table>\n", max_bytes),
                TagEnd::TableHead => {
                    head = false;
                    push_bounded(&mut out, "</tr>\n</thead>\n<tbody>\n", max_bytes)
                }
                TagEnd::TableRow => push_bounded(&mut out, "</tr>\n", max_bytes),
                TagEnd::TableCell => {
                    column += 1;
                    push_bounded(
                        &mut out,
                        if head { "</th>\n" } else { "</td>\n" },
                        max_bytes,
                    )
                }
                TagEnd::Emphasis => push_bounded(&mut out, "</em>", max_bytes),
                TagEnd::Strong => push_bounded(&mut out, "</strong>", max_bytes),
                TagEnd::Strikethrough => push_bounded(&mut out, "</del>", max_bytes),
                TagEnd::Link => push_bounded(&mut out, "</a>", max_bytes),
                TagEnd::FootnoteDefinition => push_bounded(&mut out, "</div>\n", max_bytes),
                _ => true,
            },
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                escape_bounded(&mut out, &t, max_bytes)
            }
            Event::Code(t) | Event::InlineMath(t) | Event::DisplayMath(t) => {
                push_bounded(&mut out, "<code>", max_bytes)
                    && escape_bounded(&mut out, &t, max_bytes)
                    && push_bounded(&mut out, "</code>", max_bytes)
            }
            Event::SoftBreak => push_bounded(&mut out, "\n", max_bytes),
            Event::HardBreak => push_bounded(&mut out, "<br>\n", max_bytes),
            Event::Rule => push_bounded(&mut out, "<hr>\n", max_bytes),
            Event::TaskListMarker(done) => {
                push_bounded(&mut out, if done { "☑ " } else { "☐ " }, max_bytes)
            }
            Event::FootnoteReference(label) => {
                push_bounded(&mut out, "[", max_bytes)
                    && escape_bounded(&mut out, &label, max_bytes)
                    && push_bounded(&mut out, "]", max_bytes)
            }
        };
        if !ok {
            break;
        }
    }
    out
}

fn heading_open(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "<h1>",
        HeadingLevel::H2 => "<h2>",
        HeadingLevel::H3 => "<h3>",
        HeadingLevel::H4 => "<h4>",
        HeadingLevel::H5 => "<h5>",
        HeadingLevel::H6 => "<h6>",
    }
}

fn heading_close(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "</h1>\n",
        HeadingLevel::H2 => "</h2>\n",
        HeadingLevel::H3 => "</h3>\n",
        HeadingLevel::H4 => "</h4>\n",
        HeadingLevel::H5 => "</h5>\n",
        HeadingLevel::H6 => "</h6>\n",
    }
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

/// Appends `token` atomically if doing so stays within `max_bytes`; returns `false` once capped.
fn push_bounded(out: &mut String, token: &str, max_bytes: usize) -> bool {
    if out.len().saturating_add(token.len()) > max_bytes {
        return false;
    }
    out.push_str(token);
    true
}

/// Appends `c` atomically if doing so stays within `max_bytes`; returns `false` once capped.
fn push_char_bounded(out: &mut String, c: char, max_bytes: usize) -> bool {
    if out.len().saturating_add(c.len_utf8()) > max_bytes {
        return false;
    }
    out.push(c);
    true
}

/// Byte length of `text` after HTML escaping.
fn escaped_len(text: &str) -> usize {
    let mut total = 0usize;
    for c in text.chars() {
        let n = match c {
            '&' => 5,       // &amp;
            '<' | '>' => 4, // &lt; / &gt;
            '"' => 6,       // &quot;
            '\'' => 5,      // &#39;
            c => c.len_utf8(),
        };
        total = total.saturating_add(n);
    }
    total
}

/// Escapes `text` into `out` one atomic entity or character at a time; returns `false` once capped.
fn escape_bounded(out: &mut String, text: &str, max_bytes: usize) -> bool {
    for c in text.chars() {
        let ok = match c {
            '&' => push_bounded(out, "&amp;", max_bytes),
            '<' => push_bounded(out, "&lt;", max_bytes),
            '>' => push_bounded(out, "&gt;", max_bytes),
            '"' => push_bounded(out, "&quot;", max_bytes),
            '\'' => push_bounded(out, "&#39;", max_bytes),
            c => push_char_bounded(out, c, max_bytes),
        };
        if !ok {
            return false;
        }
    }
    true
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
    fn bounded_output_never_splits_entities_tags_or_utf8() {
        let inputs = [
            "\"&<>' a é € 😀",
            "[click](https://example.com/?a=1&b=\"2\")",
            "```rust\nlet x = \"<>&'\";\n```\n",
            "| a | b |\n|:--|--:|\n| \" | 😀 |\n",
            "Ref[^a&b].\n\n[^a&b]: \"note\"\n",
            "- [x] done\n- [ ] todo\n",
        ];
        for input in inputs {
            let full = to_html(input);
            for limit in 0..=full.len() + 4 {
                let capped = to_html_bounded(input, limit);
                assert!(
                    capped.len() <= limit,
                    "input={input:?} limit={limit} len={}",
                    capped.len()
                );
                assert!(
                    full.starts_with(&capped),
                    "input={input:?} limit={limit} capped={capped:?} not prefix of {full:?}"
                );
                // Every '&' must begin a complete entity.
                for (i, &b) in capped.as_bytes().iter().enumerate() {
                    if b == b'&' {
                        let tail = &capped[i..];
                        assert!(
                            tail.starts_with("&amp;")
                                || tail.starts_with("&lt;")
                                || tail.starts_with("&gt;")
                                || tail.starts_with("&quot;")
                                || tail.starts_with("&#39;"),
                            "split entity at {i} for limit={limit}: {capped:?}"
                        );
                    }
                }
                // Every '<' must be closed by '>' (no half-emitted tag).
                let mut in_tag = false;
                for b in capped.bytes() {
                    match b {
                        b'<' => {
                            assert!(!in_tag, "nested '<' for limit={limit}: {capped:?}");
                            in_tag = true;
                        }
                        b'>' => {
                            assert!(in_tag, "stray '>' for limit={limit}: {capped:?}");
                            in_tag = false;
                        }
                        _ => {}
                    }
                }
                assert!(!in_tag, "unclosed tag for limit={limit}: {capped:?}");
            }
        }
    }
}
