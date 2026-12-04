//! A log of thousands of rows of wrapped text of every length, in a list that builds only the rows
//! in and around the view. It stays at the end as rows grow, and the buttons jump about.
//!
//! ```text
//! cargo run -p weft --release --example long                    # a window
//! cargo run -p weft --example long -- --rows 60000 --snap out.png
//! cargo run -p weft --release --example long -- --rows 60000 --bench
//! ```
//!
//! `--rows N` sets how many rows there are (6,000 by default). `--trailing` gives each row a time
//! at the end of its last line (`El::trailing`), which is the cost of that for each frame to
//! compare with the run without it. `--bench` runs with no window:
//! it opens at the end, scrolls to the top and back in 600 wheel steps, then adds a word to the
//! last row 200 times while it sticks to the end, and prints one line of JSON:
//!
//! - `peak_rss_mb`: the largest resident size of the process, sampled every 25 frames, MB.
//! - `elements_alive_max`: the most elements the runtime kept at the end of a frame.
//! - `slowest_frame_ms` and `median_frame_ms`: the time the CPU took from the wheel or the press
//!   to the display list (the view, the rows, the layout, the paint list), with no GPU.
//! - `open_frame_ms`: the first frame, which also loads the fonts.
//! - `rows_built`: how many times a row was built in all.
//!
//! The other flags are those of `weft_core::Args` (`--snap`, `--tree`, `--script`, ...).

use std::time::Instant;

use weft_core::{Align, Args, Cx, El, Role, Runtime, Theme, col, el, list, row, text};

struct Long {
    rows: usize,
    /// Each row has a time at the end of its last line.
    trailing: bool,
    /// How many words the last row has grown by.
    tail: usize,
}

const WORDS: [&str; 24] = [
    "an", "orchard", "of", "small", "grey", "lanterns", "hums", "while", "the", "river", "carries",
    "paper", "boats", "past", "quiet", "bridges", "and", "slow", "evening", "light", "settles",
    "on", "wet", "stone",
];

/// A number that is the same for the same input and looks unrelated to its neighbours.
fn hash(i: usize) -> usize {
    let mut x = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)) as usize
}

/// Row `i`: from 1 to 12 lines at the width of the window, the words always the same.
fn words(i: usize, extra: usize) -> String {
    let n = 2 + hash(i) % 70 + extra;
    let mut out = format!("{i}.");
    for k in 0..n {
        out.push(' ');
        out.push_str(WORDS[hash(i * 131 + k) % WORDS.len()]);
    }
    out
}

fn button(key: &str, label: &str, t: &Theme) -> El<Long> {
    let c = &t.colors;
    el().key(key)
        .role(Role::Button)
        .label(label)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .radius(t.radii.small)
        .fill(c.raised)
        .border(1.0, c.line)
        .hover_fill(c.line)
        .focusable()
        .focus_ring(c.focus_ring)
        .child(text(label).font_size(t.text.sm.size).color(c.text_strong))
}

fn view(s: &Long, cx: &Cx) -> El<Long> {
    let t = cx.theme();
    let c = &t.colors;
    let count = s.rows;
    let tail = s.tail;
    let trailing = s.trailing;
    let (even, odd) = (c.page, c.raised);
    col()
        .fill(c.page)
        .child(
            row()
                .gap(t.spacing.s2)
                .pad(t.spacing.s3)
                .align(Align::Center)
                .child(
                    button("top", "Top", t)
                        .on_press_with(|_, a| a.scroll_to_row("rows", 0, Align::Stretch)),
                )
                .child(
                    button("middle", "Middle", t).on_press_with(|s: &mut Long, a| {
                        a.scroll_to_row("rows", s.rows / 2, Align::Stretch)
                    }),
                )
                .child(button("end", "End", t).on_press_with(|_, a| a.scroll_to_end("log")))
                .child(button("append", "Add a word", t).on_press(|s: &mut Long| s.tail += 1))
                .child(
                    text(format!("{count} rows"))
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
        )
        .child(
            col()
                .key("log")
                .grow(1.0)
                .scroll_y()
                .stick_to_end()
                .child(list(
                    "rows",
                    count,
                    |i| i,
                    move |_: &Long, _: &Cx, i| {
                        let extra = if i + 1 == count { tail } else { 0 };
                        let mut body = text(words(i, extra)).font_size(15.0);
                        if trailing {
                            body = body.trailing(
                                text(format!("{}:{:02}", 9 + i % 12, i % 60))
                                    .font_size(11.0)
                                    .margin_start(8.0),
                            );
                        }
                        col()
                            .pad_xy(16.0, 10.0)
                            .fill(if i % 2 == 0 { even } else { odd })
                            .child(body)
                    },
                )),
        )
}

/// The resident size of this process now, MB, as `ps` reports it.
fn resident_mb() -> f64 {
    let pid = std::process::id().to_string();
    std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse::<f64>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

struct Bench {
    ms: Vec<f64>,
    alive_max: u64,
    peak_mb: f64,
}

impl Bench {
    /// Does `step`, then makes the frame, and notes what it took.
    fn frame(&mut self, rt: &mut Runtime<Long>, step: impl FnOnce(&mut Runtime<Long>)) {
        let t0 = Instant::now();
        step(rt);
        rt.frame();
        self.ms.push(t0.elapsed().as_secs_f64() * 1e3);
        self.alive_max = self.alive_max.max(rt.stats().elements_alive);
        if self.ms.len() % 25 == 1 {
            self.peak_mb = self.peak_mb.max(resident_mb());
        }
    }
}

fn bench(rows: usize, trailing: bool) {
    let (w, h) = (480.0, 720.0);
    let mut rt = Runtime::new(
        Long {
            rows,
            trailing,
            tail: 0,
        },
        view,
        (w, h),
        1.0,
        false,
    );
    let mut b = Bench {
        ms: Vec::new(),
        alive_max: 0,
        peak_mb: resident_mb(),
    };
    // Open at the end.
    b.frame(&mut rt, |rt| {
        rt.scroll_to_end("log");
    });
    let open_ms = b.ms[0];
    let (_, max) = rt.scroll_extent("log").expect("the log scrolls");
    let (x, y) = (w / 2.0, h / 2.0);
    // To the top and back: 300 steps each way, each of a 300th of the way as it is now.
    let step = (max / 300.0).ceil();
    for _ in 0..300 {
        b.frame(&mut rt, |rt| {
            rt.wheel(x, y, 0.0, step);
        });
    }
    for _ in 0..300 {
        b.frame(&mut rt, |rt| {
            rt.wheel(x, y, 0.0, -step);
        });
    }
    // Stay at the end while the last row grows.
    b.frame(&mut rt, |rt| {
        rt.scroll_to_end("log");
    });
    for _ in 0..200 {
        b.frame(&mut rt, |rt| {
            rt.press_key("append");
        });
    }
    let at_end = rt.scroll_extent("log").map(|(_, m)| m) == rt.scroll_offset("log").map(|(_, y)| y);
    b.peak_mb = b.peak_mb.max(resident_mb());
    let slowest = b.ms.iter().copied().fold(0.0, f64::max);
    b.ms.sort_by(f64::total_cmp);
    let median = b.ms[b.ms.len() / 2];
    let stats = rt.stats();
    println!(
        "{}",
        serde_json::json!({
            "rows": rows,
            "frames": b.ms.len(),
            "peak_rss_mb": (b.peak_mb * 10.0).round() / 10.0,
            "elements_alive_max": b.alive_max,
            "slowest_frame_ms": (slowest * 1000.0).round() / 1000.0,
            "median_frame_ms": (median * 1000.0).round() / 1000.0,
            "open_frame_ms": (open_ms * 1000.0).round() / 1000.0,
            "rows_built": stats.rows_built,
            "at_end": at_end,
        })
    );
}

fn main() -> Result<(), String> {
    let mut rows = 6_000;
    let mut bench_run = false;
    let mut trailing = false;
    let mut rest = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--rows" => {
                let v = it.next().ok_or("--rows needs a value")?;
                rows = v
                    .parse()
                    .map_err(|_| format!("--rows wants a number, got `{v}`"))?;
            }
            "--bench" => bench_run = true,
            "--trailing" => trailing = true,
            _ => rest.push(a),
        }
    }
    if bench_run {
        bench(rows, trailing);
        return Ok(());
    }
    let args = Args::parse(rest)?;
    args.launch(
        "weft long list",
        (480.0, 720.0),
        Long {
            rows,
            trailing,
            tail: 0,
        },
        view,
    )
}
