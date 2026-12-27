//! Adversarial regression tests for untrusted Markdown inputs in `weft-md`.

use weft::{Cx, El, Runtime};
use weft_md::Markdown;

struct State(Markdown<State>);

fn view(s: &State, cx: &Cx) -> El<State> {
    s.0.view(cx)
}

#[test]
fn deeply_nested_blockquotes_do_not_overflow_stack() {
    let input = format!("{}deep", "> ".repeat(2_000));
    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&input);
    let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
    let _ = rt.frame();
}

#[test]
fn deeply_nested_lists_do_not_overflow_stack() {
    let mut input = String::new();
    for i in 0..1_000 {
        for _ in 0..i.min(200) {
            input.push_str("  ");
        }
        input.push_str("- item\n");
    }
    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&input);
    let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
    let _ = rt.frame();
}

#[test]
fn pathological_emphasis_and_brackets_finish_quickly() {
    let t0 = std::time::Instant::now();
    let emphasis = "*a ".repeat(10_000);
    let brackets = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&emphasis);
    md.push_str("\n\n");
    md.push_str(&brackets);
    assert!(
        t0.elapsed().as_secs() < 5,
        "pathological Markdown took {:?}",
        t0.elapsed()
    );
}

#[test]
fn oversized_markdown_source_is_clamped_safely() {
    // 17 MiB input exceeds the 16 MiB MAX_SOURCE_BYTES limit and must be clamped on UTF-8 boundary.
    let huge = "héllo world\n\n".repeat(1_300_000);
    assert!(huge.len() > 16 * 1024 * 1024);
    let mut md: Markdown<()> = Markdown::new();
    md.push_str(&huge);
    assert!(md.source().len() <= 16 * 1024 * 1024);
    assert!(md.finished_blocks() <= 250_000);
}

#[test]
fn huge_table_is_bounded_and_does_not_oom() {
    let mut table = String::from("| a | b | c | d |\n|---|---|---|---|\n");
    for i in 0..8_000 {
        table.push_str(&format!("| {i} | x | y | z |\n"));
    }
    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&table);
    let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
    let _ = rt.frame();
}

#[test]
fn adversarial_math_and_diagram_fences_degrade_safely() {
    let huge_math = format!("$$\n{}\n$$\n", "\\frac{a}{b}+".repeat(2_000));
    let huge_diagram = format!(
        "```mermaid\nflowchart TD\n{}\n```\n",
        (0..500)
            .map(|i| format!("N{i} --> N{}\n", i + 1))
            .collect::<String>()
    );
    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&huge_math);
    md.push_str(&huge_diagram);
    let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
    let _ = rt.frame();
}

#[test]
fn deterministic_markdown_fuzz_corpus_never_panics() {
    let seeds = [
        "# Heading\n\n> [!NOTE]\n> Callout **bold** _italic_ `code` [link](https://example.com)\n",
        "| a | b | c |\n|---|:-:|---|\n| 1 | $x^2 + y^2$ | ~~del~~ |\n",
        "```rust\nfn main() { println!(\"hi\"); }\n```\n\n```mermaid\ngraph LR\nA-->B\n```\n",
        "- [x] task 1\n  - [ ] nested\n    1. ordered\n$$\\frac{1}{\\sqrt{2\\pi}}$$\n",
    ];
    let mut rng = 0x5745_4654_004D_4401u64;
    let next = |s: &mut u64| {
        let mut x = *s;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *s = x;
        x
    };
    for i in 0..256 {
        let mut bytes = seeds[i % seeds.len()].as_bytes().to_vec();
        for _ in 0..((next(&mut rng) % 8) + 1) {
            match next(&mut rng) % 3 {
                0 if !bytes.is_empty() => {
                    let idx = (next(&mut rng) as usize) % bytes.len();
                    bytes[idx] ^= (next(&mut rng) & 0x7f) as u8;
                }
                1 if bytes.len() < 2048 => {
                    let idx = (next(&mut rng) as usize) % (bytes.len() + 1);
                    let specials = b"*_`~[]()<>#!$|\\{}\n\t";
                    let ch = specials[(next(&mut rng) as usize) % specials.len()];
                    bytes.insert(idx, ch);
                }
                _ if bytes.len() > 2 => {
                    let idx = (next(&mut rng) as usize) % bytes.len();
                    bytes.remove(idx);
                }
                _ => {}
            }
        }
        let text = String::from_utf8_lossy(&bytes);
        let mut md: Markdown<State> = Markdown::new();
        let mid = text.floor_char_boundary(text.len() / 2);
        md.push_str(&text[..mid]);
        md.push_str(&text[mid..]);
        let _ = weft_md::to_html(&text);
    }
}

#[test]
fn adversarial_inline_and_display_math_nesting_and_matrices_finish_fast() {
    let t0 = std::time::Instant::now();
    let nested_scripts = format!("{}a{}", "a^{".repeat(14), "}".repeat(14));
    let combo_124 = format!(
        "\\sqrt[{}a{}]{{{}a{}}}",
        "a^{".repeat(13),
        "}".repeat(13),
        "a^{".repeat(13),
        "}".repeat(13)
    );
    let sqrt_spam = "\\sqrt[".repeat(1000);
    let hat_spam = "\\hat".repeat(1499);
    let frac_spam = "\\frac1".repeat(999);
    let matrix_oom = format!(
        "\\begin{{matrix}}{}{}",
        "&".repeat(2000),
        "\\\\".repeat(1990)
    );

    let doc = format!(
        "inline ${nested_scripts}$ and ${combo_124}$\n\n\
         $${sqrt_spam}$$\n\n\
         $${hat_spam}$$\n\n\
         $${frac_spam}$$\n\n\
         $${matrix_oom}$$\n"
    );
    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&doc);
    let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
    let _ = rt.frame();
    assert!(
        t0.elapsed().as_secs() < 2,
        "adversarial math took {:?}",
        t0.elapsed()
    );
}

#[test]
fn adversarial_wide_dashed_sequence_diagram_bounds_element_count() {
    let mut seq = format!("sequenceDiagram\nparticipant A as {}\n", "a".repeat(8_000));
    for _ in 0..390 {
        seq.push_str("A-->>B:x\n");
    }
    assert!(seq.len() <= 12_000, "len={}", seq.len());

    let t0 = std::time::Instant::now();
    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&format!("```mermaid\n{seq}```\n"));
    let mut rt = Runtime::new(State(md), view, (800.0, 600.0), 1.0, false);
    let tree = rt.tree();
    assert!(
        t0.elapsed().as_secs() < 2,
        "wide dashed sequence diagram took {:?}",
        t0.elapsed()
    );

    fn count_nodes(v: &serde_json::Value) -> usize {
        1 + v["children"]
            .as_array()
            .into_iter()
            .flatten()
            .map(count_nodes)
            .sum::<usize>()
    }
    let total = count_nodes(&tree);
    assert!(
        tree.to_string().contains("\"md/b1/p0\""),
        "wide sequence diagram must actually render as a diagram, not fall back to code"
    );
    assert!(
        total < 10_000,
        "dashed amplification exceeded bound: {total} elements"
    );
}

#[test]
fn adversarial_class_diagram_inline_members_fall_back_safely() {
    let mut src = String::from("```mermaid\nclassDiagram\n");
    for _ in 0..500 {
        src.push_str("  A: m\n");
    }
    src.push_str("```\n");

    let mut md: Markdown<State> = Markdown::new();
    md.push_str(&src);
    let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
    let tree = rt.tree();
    let json = tree.to_string();
    assert!(
        json.contains("\"md/b1/code\""),
        "oversized inline classDiagram should fall back to code block"
    );
}

fn find_key<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    if v["key"].as_str() == Some(key) {
        return Some(v);
    }
    v["children"]
        .as_array()?
        .iter()
        .find_map(|child| find_key(child, key))
}

#[test]
fn adversarial_streaming_tex_nesting_caps_depth_and_suffix_amplification() {
    let t0 = std::time::Instant::now();

    // 10,000+ char unclosed nested `\begin{aligned}`, long 24-byte env names, and `\left(`.
    let nested_envs_raw = "\\begin{aligned}".repeat(700);
    assert!(nested_envs_raw.len() > 10_000);
    let long_env_name = "a".repeat(24);
    let nested_long_envs_raw = format!("\\begin{{{long_env_name}}}").repeat(350);
    assert!(nested_long_envs_raw.len() > 10_000);
    let nested_lefts_raw = "\\left(".repeat(1_700);
    assert!(nested_lefts_raw.len() > 10_000);

    let long_closer = format!("\\end{{{long_env_name}}}");
    // Oversized (> MAX_LEN) streaming blocks fall back to plain mono text holding the repaired TeX.
    for (raw, closer, max_closers) in [
        (&nested_envs_raw, "\\end{aligned}", 14usize),
        (&nested_long_envs_raw, long_closer.as_str(), 8usize),
        (&nested_lefts_raw, "\\right.", 14usize),
    ] {
        let mut md: Markdown<State> = Markdown::new();
        md.push_str("$$\n");
        md.push_str(raw);
        let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
        let tree = rt.tree();
        let node = find_key(&tree, "md/b1").expect("display math block should render");
        let shown = node["text"]
            .as_str()
            .or_else(|| node["label"].as_str())
            .expect("repaired TeX text or label");
        let trimmed = shown.trim();
        let added = trimmed.len().saturating_sub(raw.len());
        assert!(
            added <= 256,
            "closing suffix amplified by {added} bytes (> 256) for closer {closer:?}"
        );
        let closers = trimmed.matches(closer).count();
        assert_eq!(
            closers, max_closers,
            "expected {max_closers} bounded closers for {closer:?}, got {closers}"
        );
    }

    // Under-MAX_LEN (~4.5 KB) streaming blocks typeset via `math::parse` and expose repaired TeX
    // in `Role::Image`'s `label`.
    let mid_envs = "\\begin{aligned}".repeat(300);
    let mut md: Markdown<State> = Markdown::new();
    md.push_str("$$\n");
    md.push_str(&mid_envs);
    let mut rt = Runtime::new(State(md), view, (600.0, 400.0), 1.0, false);
    let tree = rt.tree();
    let label = find_key(&tree, "md/b1")
        .and_then(|n| n["label"].as_str())
        .expect("typeset display math should carry repaired TeX label");
    assert!(label.len().saturating_sub(mid_envs.len()) <= 256);
    assert_eq!(label.matches("\\end{aligned}").count(), 14);

    assert!(
        t0.elapsed().as_secs() < 2,
        "adversarial streaming TeX repair took {:?}",
        t0.elapsed()
    );
}
