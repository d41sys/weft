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
