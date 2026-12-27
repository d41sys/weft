//! Deterministic property and bounds tests for `weft-md` streaming parsing and HTML export.

#![forbid(unsafe_code)]

use weft_md::{MAX_HTML_BYTES, Markdown, to_html};

/// Matches `MAX_SOURCE_BYTES` in `weft_md::block` (16 MiB).
const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;
/// Matches `MAX_BLOCKS` in `weft_md::block`.
const MAX_BLOCKS: usize = 250_000;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn range(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }

    fn pick<T: Copy>(&mut self, slice: &[T]) -> T {
        slice[self.range(slice.len())]
    }
}

const BLOCK_SNIPPETS: &[&str] = &[
    "# Heading One\n",
    "## Heading \"Two\" & <Three>\n",
    "### Café € 😀 Heading\n",
    "Paragraph with **bold**, _italic_, ~~strike~~, and `inline <code & \"q\">`.\n",
    "Quotes \"\"\" and amps &&& and angles <<< >>> and apos '''.\n",
    "> [!NOTE]\n> Callout body with $x^2 + y^2$ and [safe](https://example.com/?a=1&b=\"2\").\n",
    "> [!WARNING]\n> Nested\n>> deeper quote\n",
    "- [x] completed task\n- [ ] pending task\n  - nested bullet\n",
    "1. first\n2. second\n3. third\n",
    "5. offset start\n6. next\n",
    "| col A | col B | col C |\n|:---|:---:|---:|\n| \"a\" | &b | 😀 |\n| `c` | $x_1$ | <d> |\n",
    "```rust\nfn demo() { let s = \"<>&'\"; }\n```\n",
    "```bad\"lang\nplain code\n```\n",
    "```mermaid\nflowchart TD\nA[Start] --> B[End]\n```\n",
    "```mermaid\nsequenceDiagram\nA->>B: hello\nB-->>A: ok\n```\n",
    "```mermaid\npie title Mix\n\"A\" : 40\n\"B\" : 60\n```\n",
    "$$\n\\frac{a + b}{\\sqrt{c^2 + d^2}}\n$$\n",
    "Inline math $\\alpha + \\beta = \\gamma$ and malformed $\\sqrt[\\hat{x}$.\n",
    "[web](https://example.org/p?x=1&y=2) [mail](mailto:a@b.example) [rel](docs/a.md#top)\n",
    "[js](javascript:alert(1)) [data](data:text/html,hi) [proto](//evil.example/x) [empty]()\n",
    "![image label \"&<>](https://example.com/pic.png)\n",
    "<div onclick=\"evil()\">raw html &amp;</div>\n",
    "<script>alert(1)</script>\n",
    "<Card title=\"demo\" />\n",
    "Body ref[^a&b].\n\n[^a&b]: Footnote \"text\" <here>\n",
    "---\n",
    "Line one  \nLine two\\\nLine three\n",
    "Unicode mix: é € 中 😀 𐍈 \0 nul\n",
];

fn generate_doc(rng: &mut Rng, max_blocks: usize, mutate: bool) -> String {
    let mut doc = String::new();
    let count = 1 + rng.range(max_blocks);
    for idx in 0..count {
        if idx > 0 {
            doc.push_str(if rng.range(4) == 0 { "\n" } else { "\n\n" });
        }
        doc.push_str(rng.pick(BLOCK_SNIPPETS));
    }
    if !mutate {
        return doc;
    }
    let mut bytes = doc.into_bytes();
    const SPECIALS: &[u8] = b"*_`~[]()<>#!$|\\{}\"'&\0\n\t";
    let edits = rng.range(10);
    for _ in 0..edits {
        match rng.range(4) {
            0 if !bytes.is_empty() => {
                let i = rng.range(bytes.len());
                bytes[i] = rng.pick(SPECIALS);
            }
            1 if bytes.len() < 4096 => {
                let i = rng.range(bytes.len() + 1);
                bytes.insert(i, rng.pick(SPECIALS));
            }
            2 if bytes.len() > 2 => {
                let i = rng.range(bytes.len());
                bytes.remove(i);
            }
            3 if bytes.len() < 4096 => {
                let i = rng.range(bytes.len() + 1);
                let chunk = rng.pick(&["\"\"\"", "```", "$$", "😀", "\0", "\\frac{", "> "]);
                bytes.splice(i..i, chunk.bytes());
            }
            _ => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn assert_no_truncated_entities(html: &str) {
    let bytes = html.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'&' {
            let tail = &html[i..];
            assert!(
                tail.starts_with("&amp;")
                    || tail.starts_with("&lt;")
                    || tail.starts_with("&gt;")
                    || tail.starts_with("&quot;")
                    || tail.starts_with("&#39;"),
                "truncated or unescaped entity at byte {i}: {:?}",
                &tail[..tail.len().min(16)]
            );
        }
    }
}

fn assert_no_unclosed_tags(html: &str) {
    let mut in_tag = false;
    for (i, b) in html.bytes().enumerate() {
        match b {
            b'<' => {
                assert!(!in_tag, "nested '<' at byte {i}");
                in_tag = true;
            }
            b'>' => {
                assert!(in_tag, "stray '>' at byte {i}");
                in_tag = false;
            }
            _ => {}
        }
    }
    assert!(!in_tag, "unclosed '<' tag at end of HTML output");
}

fn assert_no_unsafe_href(html: &str) {
    let lower = html.to_ascii_lowercase();
    for bad in [
        "href=\"javascript:",
        "href=\"vbscript:",
        "href=\"data:",
        "href=\"file:",
        "href=\"//",
        "href=\"\\\\",
        "href=\"/\\",
        "href=\"\\/",
    ] {
        assert!(!lower.contains(bad), "unsafe link emitted ({bad}): {html}");
    }
}

fn stream_into_markdown(rng: &mut Rng, text: &str) -> Markdown<()> {
    let mut md: Markdown<()> = Markdown::new();
    let chunks = 2 + rng.range(10);
    let mut at = 0;
    for step in 0..chunks {
        if at >= text.len() {
            break;
        }
        let next = if step + 1 == chunks {
            text.len()
        } else {
            let remaining = text.len() - at;
            let raw = at + 1 + rng.range(remaining);
            let mut end = raw.min(text.len());
            while end < text.len() && !text.is_char_boundary(end) {
                end += 1;
            }
            end
        };
        md.push_str(&text[at..next]);
        at = next;
    }
    md
}

#[test]
fn markdown_and_to_html_property_corpus_never_panics_and_preserves_invariants() {
    let mut rng = Rng::new(0x5745_4654_0D0C_0001);
    for case in 0..600 {
        let doc = generate_doc(&mut rng, 10, case % 3 != 0);

        let mut whole: Markdown<()> = Markdown::new();
        whole.set(&doc);
        let streamed = stream_into_markdown(&mut rng, &doc);

        assert_eq!(
            streamed.source(),
            whole.source(),
            "case {case}: source drift"
        );
        assert!(streamed.source().len() <= MAX_SOURCE_BYTES);
        assert!(whole.finished_blocks() <= MAX_BLOCKS);
        assert!(streamed.finished_blocks() <= MAX_BLOCKS);
        for h in whole.headings().iter().chain(streamed.headings().iter()) {
            assert!((1..=6).contains(&h.level), "case {case}: bad heading level");
        }

        let html = to_html(&doc);
        assert!(
            html.len() <= MAX_HTML_BYTES,
            "case {case}: html len {} > {MAX_HTML_BYTES}",
            html.len()
        );
        assert_no_truncated_entities(&html);
        assert_no_unclosed_tags(&html);
        assert_no_unsafe_href(&html);
    }
}

#[test]
fn streaming_and_set_preserve_headings_on_clean_documents() {
    let mut rng = Rng::new(0x5745_4654_0D0C_0002);
    for case in 0..120 {
        let doc = generate_doc(&mut rng, 8, false);
        let mut whole: Markdown<()> = Markdown::new();
        whole.set(&doc);
        let streamed = stream_into_markdown(&mut rng, &doc);

        let whole_h: Vec<_> = whole
            .headings()
            .into_iter()
            .map(|h| (h.level, h.text, h.slug))
            .collect();
        let streamed_h: Vec<_> = streamed
            .headings()
            .into_iter()
            .map(|h| (h.level, h.text, h.slug))
            .collect();
        assert_eq!(
            streamed_h, whole_h,
            "case {case}: streaming heading mismatch for doc:\n{doc}"
        );
    }
}

#[test]
fn to_html_six_x_quote_expansion_is_capped_cleanly_at_max_html_bytes() {
    // 6 MiB of `"` expands 6x to 36 MiB of `&quot;`, exceeding MAX_HTML_BYTES (32 MiB).
    let quotes = "\"".repeat(6 * 1024 * 1024);
    let html = to_html(&quotes);
    assert!(
        html.len() <= MAX_HTML_BYTES,
        "expanded HTML {} exceeded MAX_HTML_BYTES ({MAX_HTML_BYTES})",
        html.len()
    );
    assert!(
        html.len() > MAX_HTML_BYTES - 16,
        "expected output near cap, got {}",
        html.len()
    );
    assert!(html.starts_with("<p>&quot;"));
    assert!(
        html.ends_with("&quot;"),
        "expected clean entity boundary at end, got {:?}",
        &html[html.len().saturating_sub(16)..]
    );
    assert_no_truncated_entities(&html);
    assert_no_unclosed_tags(&html);
}

#[test]
fn to_html_clamps_oversized_multibyte_input_at_max_source_bytes() {
    // Shift by 1 ASCII byte so MAX_SOURCE_BYTES (16 MiB) lands inside a 4-byte emoji.
    let mut oversized = String::with_capacity(MAX_SOURCE_BYTES + 256);
    oversized.push('a');
    oversized.extend(std::iter::repeat_n('😀', MAX_SOURCE_BYTES / 4 + 32));
    assert!(oversized.len() > MAX_SOURCE_BYTES);

    let html = to_html(&oversized);
    assert!(html.len() <= MAX_HTML_BYTES);
    assert!(
        html.len() <= MAX_SOURCE_BYTES + 16,
        "input was not clamped at MAX_SOURCE_BYTES: html len = {}",
        html.len()
    );
    assert!(html.starts_with("<p>a😀"));
    assert!(html.ends_with("</p>\n"));
    assert_no_truncated_entities(&html);
    assert_no_unclosed_tags(&html);
}
