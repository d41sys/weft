//! Deterministic property and boundary tests for clipboard HTML and RTF decoders.

#![forbid(unsafe_code)]

use weft_platform::{CLIPBOARD_LIMIT, ClipboardItem, html_to_text, rtf_to_text};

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

const HTML_TOKENS: &[&str] = &[
    "<p>",
    "</p>",
    "<div>",
    "</div>",
    "<h1>",
    "</h1>",
    "<ul>",
    "<li>",
    "</li>",
    "</ul>",
    "<table>",
    "<tr>",
    "<td>",
    "</td>",
    "<th>",
    "</th>",
    "</tr>",
    "</table>",
    "<br>",
    "<br/>",
    "<hr>",
    "<pre>",
    "</pre>",
    "<b>",
    "</b>",
    "<i>",
    "</i>",
    "<a href=\"https://example.com/?a=1&b=2\" title=\"x>y\">",
    "<a title='it's'>",
    "</a>",
    "<script>alert('<b>')</script>",
    "<SCRIPT/>hidden</SCRIPT>",
    "<style>body{color:red}</style>",
    "<head><title>T</title></head>",
    "<noscript>off</noscript>",
    "<svg><svg>inner</svg>mid</svg>",
    "<svg/>",
    "<template><template/>t</template>",
    "<!-- comment -->",
    "<!-- unclosed",
    "<!DOCTYPE html>",
    "<?xml version=\"1.0\"?>",
    "&amp;",
    "&lt;",
    "&gt;",
    "&quot;",
    "&apos;",
    "&nbsp;",
    "&euro;",
    "&hellip;",
    "&mdash;",
    "&#0;",
    "&#65;",
    "&#x1F600;",
    "&#xD800;",
    "&#1114112;",
    "&nosuch;",
    "&#xZZ;",
    "&",
    "<",
    "</",
    "<a",
    "hello",
    "world",
    "  \t\n ",
    "\u{a0}",
    "\0",
    "a\0b",
    "é",
    "€",
    "中",
    "😀",
    "𐍈",
];

const RTF_TOKENS: &[&str] = &[
    "{",
    "}",
    "{\\fonttbl{\\f0 Sans;}}",
    "{\\colortbl;\\red0\\green0\\blue0;}",
    "{\\*\\generator tool;}",
    "{\\pict deadbeef}",
    "{\\field{\\*\\fldinst HYPERLINK x}{\\fldrslt link}}",
    "\\par ",
    "\\line ",
    "\\tab ",
    "\\cell ",
    "\\row ",
    "\\b ",
    "\\b0 ",
    "\\emdash ",
    "\\endash ",
    "\\bullet ",
    "\\lquote ",
    "\\rquote ",
    "\\ldblquote ",
    "\\rdblquote ",
    "\\emspace ",
    "\\\\",
    "\\{",
    "\\}",
    "\\~",
    "\\_",
    "\\\n",
    "\\\r",
    "\\'00",
    "\\'80",
    "\\'93",
    "\\'94",
    "\\'e9",
    "\\'ff",
    "\\'",
    "\\'zz",
    "\\uc0 ",
    "\\uc1 ",
    "\\uc2 ",
    "\\uc999999 ",
    "\\uc-5 ",
    "\\u0?",
    "\\u65?",
    "\\u65536?",
    "\\u8212?",
    "\\u-10179?\\u-8704?",
    "\\u-10179?",
    "\\u-8704?",
    "\\u-2147483648?",
    "\\u2147483647?",
    "\\unknown123 ",
    "\\",
    "text",
    " ",
    "\n",
    "\r",
    "\0",
    "a\0b",
    "é",
    "€",
    "中",
    "😀",
];

fn gen_from_tokens(rng: &mut Rng, tokens: &[&str], prefix: &str, max_parts: usize) -> String {
    let mut s = String::from(prefix);
    let count = 1 + rng.range(max_parts);
    for _ in 0..count {
        s.push_str(rng.pick(tokens));
    }
    mutate_utf8(rng, s)
}

fn mutate_utf8(rng: &mut Rng, s: String) -> String {
    let mut bytes = s.into_bytes();
    let edits = rng.range(6);
    const SPECIALS: &[u8] = b"<>/&;\"'\\{}\0\n\r\t=";
    for _ in 0..edits {
        match rng.range(4) {
            0 if !bytes.is_empty() => {
                let idx = rng.range(bytes.len());
                bytes[idx] = rng.pick(SPECIALS);
            }
            1 if bytes.len() < 4096 => {
                let idx = rng.range(bytes.len() + 1);
                bytes.insert(idx, rng.pick(SPECIALS));
            }
            2 if bytes.len() > 2 => {
                let idx = rng.range(bytes.len());
                bytes.remove(idx);
            }
            3 if bytes.len() < 4096 => {
                let idx = rng.range(bytes.len() + 1);
                let chunk = rng.pick(&["\0", "😀", "€", "é", "<p>", "\\u0?"]);
                bytes.splice(idx..idx, chunk.bytes());
            }
            _ => {}
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn html_property_corpus_never_panics_emits_no_nul_and_stays_within_limit() {
    let mut rng = Rng::new(0x5745_4654_C11B_0001);
    for case in 0..600 {
        let html = gen_from_tokens(&mut rng, HTML_TOKENS, "", 40);
        let out = html_to_text(&html);
        assert!(
            out.len() <= CLIPBOARD_LIMIT,
            "case {case}: len {} > {CLIPBOARD_LIMIT}",
            out.len()
        );
        assert!(
            !out.contains('\0'),
            "case {case}: NUL emitted for input {html:?}"
        );

        let item = ClipboardItem {
            html: Some(html),
            ..ClipboardItem::default()
        };
        if let Some(plain) = item.plain_text() {
            assert!(plain.len() <= CLIPBOARD_LIMIT);
            assert!(!plain.contains('\0'));
        }
    }
}

#[test]
fn rtf_property_corpus_never_panics_emits_no_nul_and_stays_within_limit() {
    let mut rng = Rng::new(0x5745_4654_C11B_0002);
    for case in 0..600 {
        let prefix = if case % 12 == 0 { "" } else { "{\\rtf1 " };
        let mut rtf = gen_from_tokens(&mut rng, RTF_TOKENS, prefix, 40);
        if case % 17 == 0 {
            // Stress deep nesting around and past RTF_DEPTH (256).
            let depth = 250 + rng.range(30);
            rtf = format!(
                "{{\\rtf1{}a\0😀\\u-10179?\\u-8704?{}",
                "{".repeat(depth),
                "}".repeat(depth)
            );
        }
        let out = rtf_to_text(&rtf);
        assert!(
            out.len() <= CLIPBOARD_LIMIT,
            "case {case}: len {} > {CLIPBOARD_LIMIT}",
            out.len()
        );
        assert!(
            !out.contains('\0'),
            "case {case}: NUL emitted for input {rtf:?}"
        );
        assert!(
            !out.ends_with('\n'),
            "case {case}: trailing newline not trimmed"
        );

        let item = ClipboardItem {
            rtf: Some(rtf),
            ..ClipboardItem::default()
        };
        if let Some(plain) = item.plain_text() {
            assert!(plain.len() <= CLIPBOARD_LIMIT);
            assert!(!plain.contains('\0'));
        }
    }
}

#[test]
fn html_strips_literal_nul_without_breaking_gaps_or_pre() {
    assert_eq!(html_to_text("a\0b"), "ab");
    assert_eq!(html_to_text("\0\0\0"), "");
    assert_eq!(html_to_text("<pre>a\0b\0c</pre>"), "abc");
    assert_eq!(html_to_text("<p>a</p>\0<p>b</p>"), "a\n\nb");
    assert_eq!(html_to_text("a \0 b"), "a b");
    assert_eq!(
        html_to_text("<table><tr><td>a\0</td>\0<td>\0b</td></tr></table>"),
        "a\tb"
    );
    // Numeric NUL reference maps to U+FFFD, never literal NUL.
    let nul_ref = html_to_text("&#0;");
    assert_eq!(nul_ref, "\u{fffd}");
    assert!(!nul_ref.contains('\0'));
}

#[test]
fn html_and_rtf_exact_clipboard_limit_boundary_with_multibyte_and_nul() {
    // Exercise every byte offset in CLIPBOARD_LIMIT - 5 ..= CLIPBOARD_LIMIT + 5 for both HTML and
    // RTF, combining multi-byte UTF-8, separator gaps, Unicode escapes, and literal NUL bytes.
    let html_suffixes = [
        "<p>\0😀</p>",
        "<pre>\0€😀</pre>",
        "</td><td>\0é😀</td>",
        "\0😀€é",
    ];
    let rtf_suffixes = [
        "\0😀\\u-10179?\\u-8704?}",
        "\0\\'80\\'00€}",
        "\\u8212?\0😀}",
        "\0é€😀}",
    ];

    let mut buf = String::with_capacity(CLIPBOARD_LIMIT + 64);

    for (idx, delta) in (-5isize..=5).enumerate() {
        let target = (CLIPBOARD_LIMIT as isize + delta) as usize;
        let suffix = html_suffixes[idx % html_suffixes.len()];
        let pad = target.saturating_sub(suffix.len());
        buf.clear();
        buf.extend(std::iter::repeat_n('😀', pad / 4));
        buf.extend(std::iter::repeat_n('a', pad % 4));
        buf.push_str(suffix);
        assert_eq!(buf.len(), pad + suffix.len());

        let out = html_to_text(&buf);
        assert!(
            out.len() <= CLIPBOARD_LIMIT,
            "HTML delta={delta}: out.len()={} > {CLIPBOARD_LIMIT}",
            out.len()
        );
        assert!(!out.contains('\0'), "HTML delta={delta}: emitted NUL");
    }

    for (idx, delta) in (-5isize..=5).enumerate() {
        let target = (CLIPBOARD_LIMIT as isize + delta) as usize;
        let header = "{\\rtf1 ";
        let suffix = rtf_suffixes[idx % rtf_suffixes.len()];
        let pad = target.saturating_sub(header.len() + suffix.len());
        buf.clear();
        buf.push_str(header);
        buf.extend(std::iter::repeat_n('😀', pad / 4));
        buf.extend(std::iter::repeat_n('a', pad % 4));
        buf.push_str(suffix);
        assert_eq!(buf.len(), header.len() + pad + suffix.len());

        let out = rtf_to_text(&buf);
        assert!(
            out.len() <= CLIPBOARD_LIMIT,
            "RTF delta={delta}: out.len()={} > {CLIPBOARD_LIMIT}",
            out.len()
        );
        assert!(!out.contains('\0'), "RTF delta={delta}: emitted NUL");
    }
}
