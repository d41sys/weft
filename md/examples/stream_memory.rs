//! What a long reply costs while it streams, with no window and no GPU: the heap that is alive
//! at the end, and the CPU time of a frame early and late in the reply.
//!
//! `cargo run -p weft-md --release --example stream_memory`

use std::time::Instant;

use weft::{Cx, El, Runtime, col, heap_use};
use weft_md::Markdown;

#[global_allocator]
static ALLOC: weft::CountingAlloc = weft::CountingAlloc;

struct App {
    reply: Markdown<App>,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    col().w(720.0).pad(16.0).child(s.reply.view(cx))
}

/// Paragraphs, lists and short code, as a reply has them.
fn prose(blocks: usize) -> String {
    (0..blocks)
        .map(|i| match i % 6 {
            0 => format!("## Part {i}\n\n"),
            3 => format!("- the first point of {i}\n- the second, with `code`\n\n"),
            5 => format!("```rust\nfn part_{i}() -> usize {{\n    {i}\n}}\n```\n\n"),
            _ => format!(
                "Paragraph {i} says **one thing** at some length, so that it takes more than a \
                 line of the column and has a [link](https://example.com/{i}) in it.\n\n"
            ),
        })
        .collect()
}

/// One block of code of this many lines.
fn code(lines: usize) -> String {
    let body: String = (0..lines)
        .map(|i| format!("    let value_{i} = compute(input, {i}).unwrap_or_default();\n"))
        .collect();
    format!("```rust\nfn long() {{\n{body}}}\n```\n")
}

fn live() -> usize {
    heap_use().map_or(0, |h| h.live as usize)
}

fn run(name: &str, text: &str, step: usize) {
    let mut rt = Runtime::new(
        App {
            reply: Markdown::new(),
        },
        view,
        (752.0, 900.0),
        2.0,
        true,
    );
    rt.frame();
    let before = live();
    let mut at = 0;
    let mut times = Vec::new();
    while at < text.len() {
        let mut to = (at + step).min(text.len());
        while !text.is_char_boundary(to) {
            to += 1;
        }
        let start = Instant::now();
        rt.update(|s, _| s.reply.push_str(&text[at..to]));
        rt.frame();
        times.push(start.elapsed().as_secs_f64() * 1e3);
        at = to;
    }
    let median = |t: &[f64]| {
        let mut t = t.to_vec();
        t.sort_by(f64::total_cmp);
        t[t.len() / 2]
    };
    let tenth = (times.len() / 10).max(1);
    println!(
        "{name}: {} KB in {} chunks, {} finished blocks",
        text.len() / 1024,
        times.len(),
        rt.state().reply.finished_blocks(),
    );
    println!(
        "  heap grew {:.1} MB; frame p50 {:.2} ms in the first tenth, {:.2} ms in the last; {:.2} s in all",
        live().saturating_sub(before) as f64 / 1e6,
        median(&times[..tenth]),
        median(&times[times.len() - tenth..]),
        times.iter().sum::<f64>() / 1e3,
    );
}

fn main() {
    run("prose", &prose(800), 48);
    run("code", &code(400), 48);
}
