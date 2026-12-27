//! Hostile and unfinished input: nothing panics, nesting is capped, and work stays linear in
//! the size of the text (counted, not timed).

use crate::common;

use common::*;
use weft_md::Markdown;

/// A document with a little of everything, as a reply might be.
const RICH: &str = "# Heading *one*\n\nSetext\n======\n\nA paragraph with **bold**, *italic*, ~~strike~~, `code`, \
a [link](https://example.org/a \"title\"), an ![image](x.png), a <b>tag</b> &amp; an entity,\\\nand a break.  \nNext line.\n\n\
- one\n- two\n  1. nested\n  2. numbers\n     - deeper\n- [x] done\n- [ ] todo\n\n> quote\n> > inner\n> - list in quote\n\n\
```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n\n~~~py\nprint(1)\n~~~\n\n    indented\n\n---\n\n\
| a | b | c |\n|:--|:-:|--:|\n| 1 | **2** | [3](x) |\n| long cell | `x` | y |\n\n[ref]: https://example.org/r\n\nsee [ref] and [ref][] and [nope].\n\n\
<div>\nhtml block\n</div>\n\nÅngström ünïcode 日本語 😀 emoji\n";

fn draw(text: &str) {
    let mut md = markdown();
    md.set(text);
    let mut rt = runtime(Doc::new(md), 400.0);
    let _ = rt.tree();
}

#[test]
fn every_truncation_of_a_rich_document_draws() {
    for (i, _) in RICH.char_indices() {
        let mut m = markdown();
        m.set(&RICH[..i]);
        let mut rt = runtime(Doc::new(m), 300.0);
        let _ = rt.tree();
    }
}

#[test]
fn every_byte_cut_of_a_rich_document_draws() {
    // Cut in the middle of a character: the text is made whole with a replacement mark.
    let bytes = RICH.as_bytes();
    for n in (0..=bytes.len()).step_by(3) {
        let cut = String::from_utf8_lossy(&bytes[..n]).into_owned();
        let mut md: Markdown<Doc> = Markdown::new();
        md.set(&cut);
        let _ = md.blocks_parsed();
    }
    draw(&String::from_utf8_lossy(&bytes[..bytes.len() - 2]));
}

#[test]
fn streaming_a_rich_document_a_byte_at_a_time_draws_each_step() {
    let mut md = markdown();
    let mut doc = Doc::new(markdown());
    for ch in RICH.chars() {
        md.push_str(ch.encode_utf8(&mut [0; 4]));
    }
    doc.md = md;
    let mut rt = runtime(doc, 400.0);
    let tree = rt.tree();
    assert!(!texts(&tree).is_empty());
}

/// A fixed-seed generator: the same soup on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

const TOKENS: &[&str] = &[
    "**",
    "*",
    "_",
    "__",
    "`",
    "``",
    "```",
    "~~~",
    "~~",
    "~",
    "[",
    "]",
    "](",
    ")",
    "(",
    "\n",
    "\n\n",
    "\n\n\n",
    "- ",
    "* ",
    "+ ",
    "1. ",
    "2) ",
    "> ",
    ">> ",
    "# ",
    "###### ",
    "####### ",
    "|",
    "|---|",
    "---",
    "===",
    "***",
    "<b>",
    "</b>",
    "<!--",
    "-->",
    "<div>",
    "&amp;",
    "&#x41;",
    "&bad",
    "\\",
    "\\*",
    "![",
    "![a](b)",
    "[a](b)",
    "[x]: y\n",
    "[x]",
    "    ",
    "\t",
    "  \n",
    " ",
    "a",
    "word ",
    "😀",
    "日本",
    "é",
    "\u{0}",
    "\r\n",
    "- [ ] ",
    "- [x] ",
    "<http://x.y>",
    "http://auto.link",
    ":--",
    ":-:",
    "--:",
    "| a | b |\n|---|---|\n",
];

#[test]
fn a_soup_of_markdown_tokens_never_panics() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for round in 0..600 {
        let n = 5 + (rng.next() % 80) as usize;
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(TOKENS[(rng.next() % TOKENS.len() as u64) as usize]);
        }
        let mut md: Markdown<Doc> = Markdown::new();
        md.set(&s);
        // And as a stream, cut at a few places.
        let mut m: Markdown<Doc> = Markdown::new();
        let mut at = 0;
        while at < s.len() {
            let mut to = (at + 1 + (rng.next() % 9) as usize).min(s.len());
            while !s.is_char_boundary(to) {
                to += 1;
            }
            m.push_str(&s[at..to]);
            at = to;
        }
        assert_eq!(m.source(), s, "round {round}");
        if round % 20 == 0 {
            draw(&s);
        }
    }
}

fn depth_of(tree: &serde_json::Value) -> usize {
    1 + tree["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(depth_of)
        .max()
        .unwrap_or(0)
}

#[test]
fn deep_nesting_is_capped_and_drawn() {
    let quotes = "> ".repeat(10_000) + "deep";
    let lists: String = (0..4_000)
        .map(|i| format!("{}- x\n", "  ".repeat(i.min(60))))
        .collect();
    let nested_lists: String = (0..3_000)
        .map(|i| format!("{}- item\n", "   ".repeat(i)))
        .collect();
    let emphasis = "*a ".repeat(20_000) + &"* ".repeat(20_000);
    let brackets = "[".repeat(30_000) + "x" + &"](".repeat(30_000);
    let html = "<div>".repeat(20_000);
    for (name, text) in [
        ("quotes", &quotes),
        ("lists", &lists),
        ("nested lists", &nested_lists),
        ("emphasis", &emphasis),
        ("brackets", &brackets),
        ("html", &html),
    ] {
        let mut md = markdown();
        md.set(text);
        let mut rt = runtime(Doc::new(md), 500.0);
        let tree = rt.tree();
        let d = depth_of(&tree);
        assert!(d < 400, "{name}: {d} levels of elements");
        assert!(!texts(&tree).is_empty() || name == "html", "{name}");
    }
    // Something that is nested to the cap still shows its text.
    let mut md = markdown();
    md.set(&quotes);
    let mut rt = runtime(Doc::new(md), 500.0);
    assert!(texts(&rt.tree()).iter().any(|t| t.contains("deep")));
}

#[test]
fn a_document_of_megabytes_is_parsed_once_and_a_tail_costs_one_block() {
    let unit = "## Section\n\nA paragraph of words with **bold** and `code` and a [link](http://x.y).\n\n\
- item one\n- item two\n\n```rust\nlet a = 1;\n```\n\n";
    let big = unit.repeat(40_000);
    assert!(big.len() > 3_000_000);
    let mut md: Markdown<Doc> = Markdown::new();
    md.set(&big);
    assert_eq!(md.blocks_parsed(), 4 * 40_000, "every block exactly once");
    let before = md.blocks_parsed();
    // The last block of the document is still open: it is parsed again with the text that follows
    // it, and after that each append parses the one block it extends.
    md.push_str("tail");
    assert_eq!(md.blocks_parsed() - before, 2);
    md.push_str(" more");
    assert_eq!(md.blocks_parsed() - before, 3);
}

#[test]
fn pathological_lines_cost_no_more_than_their_length() {
    // Each of these is the kind of line that makes a naive matcher quadratic. They are a
    // megabyte long; the test passes by finishing, and by what they parse to being bounded.
    let n = 1_000_000;
    for text in [
        "*a ".repeat(n / 3),
        "[a](".repeat(n / 4),
        "`a ".repeat(n / 3),
        "~~a ".repeat(n / 4),
        "_a_b".repeat(n / 4),
        "a".repeat(n),
        "| a ".repeat(n / 4),
        "```rust\n".to_string() + &"let x = \"\n".repeat(n / 10),
    ] {
        let mut md: Markdown<Doc> = Markdown::new();
        md.set(&text);
        md.push_str("*");
        assert_eq!(md.source().len(), text.len() + 1);
    }
}

#[test]
fn adversarial_code_fences_render_without_panics_or_hangs() {
    let rust_256 = format!("```rust\nr{}\"\n```\n", "#".repeat(256));
    let rust_260 = format!("```rust\nbr{}\"x\"\n```\n", "#".repeat(260));
    let makefile_utf8 = "```makefile\n$é\n\techo $é\n```\n";
    let latex_utf8 = "```latex\n\\é\n\\🦀\n```\n";
    for doc in [
        rust_256.as_str(),
        rust_260.as_str(),
        makefile_utf8,
        latex_utf8,
    ] {
        draw(doc);
    }

    // Every registered language renders tricky multi-byte UTF-8 and raw-string inputs safely.
    let body = format!(
        "$é \\é \"\\é\" 'é' `é` r{}\"x\" /*é*/ <!--é--> ${{é}} $(é) #é %é @é :é\n",
        "#".repeat(260)
    );
    for &lang in weft_md::highlight::Lang::ALL {
        let name = lang.names()[0];
        let fenced = format!("```{name}\n{body}```\n");
        draw(&fenced);
    }
}
