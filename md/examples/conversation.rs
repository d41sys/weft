//! A conversation of thousands of messages, a person and a bot in turn, in a long list in a
//! scroller that sticks to its end. A bot's message is Markdown (paragraphs, lists, a table, code
//! in several languages of 1 to 40 lines), kept as a `Markdown` per message from the first time it
//! is built. All of it is selectable: drag from one message into another, double-click a word,
//! Cmd+C to copy.
//!
//! ```text
//! cargo run -p weft-md --release --example conversation                      # a window
//! cargo run -p weft-md --example conversation -- --messages 60000 --snap out.png
//! cargo run -p weft-md --release --example conversation -- --messages 60000 --bench
//! cargo run -p weft-md --release --example conversation -- --messages 6000 --stream
//! ```
//!
//! `--messages N` sets how many messages there are (6,000 by default; an even number, so that
//! the last is a bot's). `--bench` runs with no window: it opens at the end, scrolls to the top
//! and back in 600 wheel steps, then streams a 4,000-character reply into the last message in 200
//! appends while it sticks to the end, then selects text across two messages and copies it. It
//! prints one line of JSON:
//!
//! - `peak_rss_mb`: the largest resident size of the process, sampled every 25 frames, MB.
//! - `elements_alive_max`: the most elements the runtime kept at the end of a frame.
//! - `slowest_frame_ms` and `median_frame_ms`: the time the CPU took from the wheel or the press
//!   to the display list (the view, the rows, the layout, the paint list), with no GPU, for every
//!   frame but the first. `open_frame_ms` is the first, which also loads the fonts and builds the
//!   rows at the end; `slowest_frame_with_open_ms` is the slowest of all of them.
//! - `slowest_frame_index`: which frame that was (0 the first; 1 to 600 the wheel steps; then the
//!   appends, then the selection and the copy).
//! - `markdown_states`: how many messages had a `Markdown` made (only those that were built).
//! - `blocks_parsed`: the blocks parsed, summed over every message.
//! - `texts_shaped`: the texts the font system was handed, in all.
//! - `binary_mb`: the size of this program.
//! - `selection_ms` and `copy_ms`: the frame after the drag that selects across two messages, and
//!   the copy; `copied_chars` is the length of what was copied.
//!
//! `--stream` runs the reply as a person sees it instead: with no window, at the end of the log,
//! on a clock of 60 frames a second, a piece of the reply of 2 to 6 characters arrives
//! `--rate N` times a second (40 by default), and a frame is made only when a piece came or
//! something still moves, as a window makes it. It prints one line of JSON:
//!
//! - `pieces`, `drawn_frames` and `idle_ticks`: the pieces sent, the frames made, and the 60ths
//!   of a second in which nothing came and nothing moved, so that no frame was made.
//! - `piece_frame_ms_median`, `_p95` and `_max`: the CPU time of a frame in which a piece came
//!   (the view, the rows, the layout, the display list, with no GPU): the open message's frame.
//! - `motion_frame_ms_median` and `_max`: the same for a frame in which the height of the
//!   open message was still easing and nothing came.
//! - `rest_frames`: frames made after the last piece until nothing moved.
//! - `pin_gap_max_px`: the most the log was ever off its end after a frame, while it was at its
//!   end before the stream began; 0 means it held to its end through every frame.
//! - `height_steps_max_px`: the most the height of the open message changed from one frame to
//!   the next, and `height_steps_over_8px`, how many frames changed it by more than 8 px (a
//!   line of text is 22 px: a jump).
//!
//! `--no-ease` (with `--bench` or `--stream`, or in a window) makes the messages take their
//! height at once, as they did before it was eased.
//! `WEFT_FRAME_TRACE=path` writes the phases of every frame of any run to a file.
//!
//! The other flags are those of `weft::Args` (`--snap`, `--tree`, `--script`, ...).

use std::cell::RefCell;
use std::time::Instant;

use weft::{Align, Args, Cx, El, Justify, Runtime, col, list, row, text};
use weft_md::Markdown;

/// A bot's reply, as the app keeps it: the messages that were built have a `Markdown`.
struct Chat {
    count: usize,
    mds: RefCell<Vec<Option<Markdown<Chat>>>>,
    /// The reply that streams into the last message, and how much of it has come.
    reply: String,
    sent: usize,
    /// Messages take a new height over a motion (on), or at once.
    ease: bool,
}

impl Chat {
    fn new(count: usize) -> Chat {
        let mut mds = Vec::new();
        mds.resize_with(count, || None);
        Chat {
            count,
            mds: RefCell::new(mds),
            reply: stream_text(),
            sent: 0,
            ease: true,
        }
    }

    fn states(&self) -> usize {
        self.mds.borrow().iter().filter(|m| m.is_some()).count()
    }

    fn blocks_parsed(&self) -> u64 {
        self.mds
            .borrow()
            .iter()
            .flatten()
            .map(Markdown::blocks_parsed)
            .sum()
    }

    /// The next 2 to 6 characters of the reply, as the piece of a token stream.
    fn piece(&self) -> &str {
        let len = 2 + hash(self.sent) % 5;
        let end = (self.sent + len).min(self.reply.len());
        &self.reply[self.sent..end]
    }

    /// The next piece of the reply goes into the last message.
    fn push_piece(&mut self) {
        let piece = self.piece().to_string();
        self.sent += piece.len();
        let last = self.count - 1;
        if let Some(md) = self.mds.borrow_mut()[last].as_mut() {
            md.push_str(&piece);
        }
    }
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

fn sentence(seed: usize, words: usize) -> String {
    let mut out = String::new();
    for k in 0..words {
        if k > 0 {
            out.push(' ');
        }
        out.push_str(WORDS[hash(seed * 131 + k) % WORDS.len()]);
    }
    out
}

/// What the person at message `i` says: 4 to 33 words.
fn person(i: usize) -> String {
    format!("Question {i}: {}?", sentence(i, 4 + hash(i) % 30))
}

const LANGS: [&str; 5] = ["rust", "python", "json", "diff", "text"];

/// A fence of `lines` lines in `lang`.
fn fence(lang: &str, seed: usize, lines: usize) -> String {
    let mut out = format!("```{lang}\n");
    for k in 0..lines {
        let n = hash(seed + k) % 1000;
        out.push_str(&match lang {
            "rust" => format!(
                "    let value_{k} = compute({k}, {n}); // {}\n",
                WORDS[n % 24]
            ),
            "python" => format!("    total_{k} += step({k}, {n})  # {}\n", WORDS[n % 24]),
            "json" => format!("  \"{}_{k}\": [{n}, {}],\n", WORDS[n % 24], n * 3),
            "diff" => format!("{}line {k} of {n}\n", if k % 2 == 0 { "+" } else { "-" }),
            _ => format!("{} {k} {n}\n", WORDS[n % 24]),
        });
    }
    out.push_str("```");
    out
}

/// What the bot says at message `i`: a paragraph, then (by the number) a list with a list in it,
/// a table, a fence of 1 to 40 lines, and a closing paragraph.
fn bot(i: usize) -> String {
    let h = hash(i);
    let mut parts = vec![format!(
        "**{}**, {} with `{}` and [a link](https://example.org/{i}).",
        sentence(i, 3),
        sentence(i + 1, 6 + h % 20),
        WORDS[h % 24],
    )];
    if !h.is_multiple_of(3) {
        let items = 3 + h % 4;
        let mut list = String::new();
        for k in 0..items {
            list.push_str(&format!(
                "- *{}* {}\n",
                WORDS[hash(i + k) % 24],
                sentence(i + k, 5)
            ));
            if k == 1 {
                list.push_str(&format!(
                    "  - {}\n  - {}\n",
                    sentence(i + 90, 3),
                    sentence(i + 91, 4)
                ));
            }
        }
        parts.push(list.trim_end().to_string());
    }
    if h % 4 == 1 {
        let mut table = String::from("| name | count | note |\n|------|------:|------|\n");
        for k in 0..2 + h % 4 {
            table.push_str(&format!(
                "| {} | {} | {} |\n",
                WORDS[hash(i + k) % 24],
                hash(i * 7 + k) % 500,
                sentence(i + k, 3)
            ));
        }
        parts.push(table.trim_end().to_string());
    }
    if h.is_multiple_of(2) {
        parts.push(fence(LANGS[(h >> 8) % LANGS.len()], i, 1 + (h >> 12) % 40));
    }
    parts.push(sentence(i + 500, 8 + h % 12) + ".");
    parts.join("\n\n")
}

/// The reply that streams into the last message: 4,000 characters of the same kinds of blocks.
fn stream_text() -> String {
    let mut out = String::new();
    let mut k = 0;
    while out.len() < 4_000 {
        out.push_str(&bot(7_000_001 + k));
        out.push_str("\n\n");
        k += 1;
    }
    out.truncate(4_000);
    out
}

fn message(s: &Chat, cx: &Cx, i: usize) -> El<Chat> {
    let t = cx.theme();
    let c = &t.colors;
    if i.is_multiple_of(2) {
        return row().justify(Justify::End).pad_xy(16.0, 6.0).child(
            col()
                .w(380.0)
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .fill(c.sunken)
                .radius(t.radii.large)
                .child(
                    text(person(i))
                        .key(format!("p{i}"))
                        .font_size(15.0)
                        .color(c.text_body),
                ),
        );
    }
    let mut mds = s.mds.borrow_mut();
    let md = mds[i].get_or_insert_with(|| {
        let mut md = Markdown::new().key(format!("m{i}")).ease(s.ease);
        if i + 1 != s.count {
            md.set(&bot(i));
        }
        md
    });
    col().pad_xy(16.0, 6.0).child(md.view(cx))
}

fn view(s: &Chat, cx: &Cx) -> El<Chat> {
    let t = cx.theme();
    let c = &t.colors;
    let count = s.count;
    col()
        .fill(c.page)
        .child(
            row()
                .gap(t.spacing.s2)
                .pad(t.spacing.s3)
                .align(Align::Center)
                .child(
                    text(format!("{count} messages"))
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                )
                // The buttons the benchmark presses: add the next piece of the reply, and go to the
                // last person's message.
                .child(weft::el().key("append").absolute().size(1.0, 1.0).on_press(
                    |s: &mut Chat| {
                        let end = (s.sent + 20).min(s.reply.len());
                        let piece = s.reply[s.sent..end].to_string();
                        s.sent = end;
                        let last = s.count - 1;
                        if let Some(md) = s.mds.borrow_mut()[last].as_mut() {
                            md.push_str(&piece);
                        }
                    },
                ))
                .child(
                    weft::el()
                        .key("pair")
                        .absolute()
                        .size(1.0, 1.0)
                        .on_press_with(|s: &mut Chat, a| {
                            a.scroll_to_row("rows", s.count - 2, Align::Stretch)
                        }),
                ),
        )
        .child(
            col()
                .key("log")
                .grow(1.0)
                .scroll_y()
                .stick_to_end()
                .selectable()
                .child(
                    list(
                        "rows",
                        count,
                        |i| i,
                        |s: &Chat, cx: &Cx, i| message(s, cx, i),
                    )
                    // What a row says when it is not built, for a selection that reaches it: a
                    // person's words, a bot's Markdown as it was written.
                    .row_text(|s: &Chat, i| {
                        if i.is_multiple_of(2) {
                            person(i)
                        } else {
                            match s.mds.borrow()[i].as_ref() {
                                Some(md) => md.source().to_string(),
                                None => bot(i),
                            }
                        }
                    }),
                ),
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
    fn frame(&mut self, rt: &mut Runtime<Chat>, step: impl FnOnce(&mut Runtime<Chat>)) -> f64 {
        let t0 = Instant::now();
        step(rt);
        rt.frame();
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        self.ms.push(ms);
        self.alive_max = self.alive_max.max(rt.stats().elements_alive);
        if self.ms.len() % 25 == 1 {
            self.peak_mb = self.peak_mb.max(resident_mb());
        }
        ms
    }
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn bench(count: usize, ease: bool) {
    let (w, h) = (640.0, 720.0);
    let mut chat = Chat::new(count);
    chat.ease = ease;
    let mut rt = Runtime::new(chat, view, (w, h), 1.0, false);
    let mut b = Bench {
        ms: Vec::new(),
        alive_max: 0,
        peak_mb: resident_mb(),
    };
    // Open at the end.
    let open_ms = b.frame(&mut rt, |rt| {
        rt.scroll_to_end("log");
    });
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
    // Stay at the end while the last message streams in: 200 pieces of 20 characters.
    b.frame(&mut rt, |rt| {
        rt.scroll_to_end("log");
    });
    for _ in 0..200 {
        b.frame(&mut rt, |rt| {
            rt.press_key("append");
        });
    }
    let at_end = rt.scroll_extent("log").map(|(_, m)| m) == rt.scroll_offset("log").map(|(_, y)| y);
    // Select from the last person's message into the reply under it, and copy.
    b.frame(&mut rt, |rt| {
        rt.press_key("pair");
    });
    let person_key = format!("p{}", count - 2);
    let reply_key = format!("m{}/b1", count - 1);
    let (a, r) = (
        rt.rect_of(&person_key)
            .expect("the person's message is built"),
        rt.rect_of(&reply_key).expect("the reply is built"),
    );
    let selection_ms = b.frame(&mut rt, |rt| {
        rt.pointer_down(a.x + a.w * 0.5, a.y + a.h * 0.25);
        rt.pointer_move(r.x + r.w * 0.5, r.y + r.h * 0.5);
        rt.pointer_up(r.x + r.w * 0.5, r.y + r.h * 0.5);
    });
    let mut copied = false;
    let copy_ms = b.frame(&mut rt, |rt| {
        copied = rt.copy_selection();
    });
    let copied_chars = rt.clipboard().map_or(0, |t| t.chars().count());
    b.peak_mb = b.peak_mb.max(resident_mb());

    let slowest_with_open = b.ms.iter().copied().fold(0.0, f64::max);
    let mut rest: Vec<f64> = b.ms[1..].to_vec();
    let slowest = rest.iter().copied().fold(0.0, f64::max);
    let slowest_at = b.ms.iter().position(|&m| m == slowest).unwrap_or(0);
    rest.sort_by(f64::total_cmp);
    let median = rest[rest.len() / 2];
    let stats = rt.stats();
    let binary_mb = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::metadata(p).ok())
        .map_or(0.0, |m| m.len() as f64 / (1024.0 * 1024.0));
    let chat = rt.state();
    println!(
        "{}",
        serde_json::json!({
            "messages": count,
            "frames": b.ms.len(),
            "peak_rss_mb": (b.peak_mb * 10.0).round() / 10.0,
            "elements_alive_max": b.alive_max,
            "slowest_frame_ms": round(slowest),
            "slowest_frame_index": slowest_at,
            "median_frame_ms": round(median),
            "open_frame_ms": round(open_ms),
            "slowest_frame_with_open_ms": round(slowest_with_open),
            "markdown_states": chat.states(),
            "blocks_parsed": chat.blocks_parsed(),
            "texts_shaped": stats.texts_shaped,
            "rows_built": stats.rows_built,
            "binary_mb": (binary_mb * 100.0).round() / 100.0,
            "selection_ms": round(selection_ms),
            "copy_ms": round(copy_ms),
            "copied": copied,
            "copied_chars": copied_chars,
            "at_end": at_end,
        })
    );
}

/// The value `q` (0 to 1) of the way up a sorted list, 0 for none.
fn quantile(sorted: &[f64], q: f64) -> f64 {
    sorted
        .get(((sorted.len() as f64 - 1.0) * q).round().max(0.0) as usize)
        .copied()
        .unwrap_or(0.0)
}

/// The reply streams in at `rate` pieces a second into the open message at the end of the log,
/// on a clock of 60 frames a second, with a frame made only when a piece came or something moves.
fn stream(count: usize, rate: f64, ease: bool) {
    let (w, h) = (640.0, 720.0);
    let mut chat = Chat::new(count);
    chat.ease = ease;
    let mut rt = Runtime::new(chat, view, (w, h), 1.0, false);
    // Open at the end, and let what is built settle.
    rt.scroll_to_end("log");
    rt.frame();
    while rt.is_animating() {
        rt.advance(1.0 / 60.0);
        rt.frame();
    }
    let log_gap = |rt: &mut Runtime<Chat>| {
        let (max, y) = (
            rt.scroll_extent("log").map_or(0.0, |e| e.1),
            rt.scroll_offset("log").map_or(0.0, |o| o.1),
        );
        f64::from(max - y)
    };
    let at_end_before = log_gap(&mut rt) < 0.5;
    let key = format!("m{}", count - 1);
    let height = |rt: &mut Runtime<Chat>| rt.rect_of(&key).map_or(0.0, |r| f64::from(r.h));

    let dt = 1.0 / 60.0;
    let (mut clock, mut next) = (0.0_f64, 0.0_f64);
    let total = rt.state().reply.len();
    let (mut pieces, mut idle, mut rest) = (0, 0, 0);
    let (mut piece_ms, mut motion_ms) = (Vec::new(), Vec::new());
    let (mut pin_gap, mut step_max, mut jumps) = (0.0_f64, 0.0_f64, 0);
    let mut last_height = height(&mut rt);
    loop {
        clock += dt;
        let t0 = Instant::now();
        let mut came = false;
        while rt.state().sent < total && next <= clock {
            rt.update(|s, _| s.push_piece());
            next += 1.0 / rate;
            pieces += 1;
            came = true;
        }
        let moving = rt.is_animating();
        if !came && !moving && !rt.is_dirty() {
            if rt.state().sent >= total {
                break;
            }
            idle += 1;
            continue;
        }
        if moving {
            rt.advance(dt as f32);
        }
        rt.frame();
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        if came {
            piece_ms.push(ms);
        } else {
            motion_ms.push(ms);
        }
        if rt.state().sent >= total {
            rest += usize::from(!came);
        }
        pin_gap = pin_gap.max(log_gap(&mut rt));
        let now = height(&mut rt);
        let step = (now - last_height).abs();
        step_max = step_max.max(step);
        jumps += usize::from(step > 8.0);
        last_height = now;
    }
    piece_ms.sort_by(f64::total_cmp);
    motion_ms.sort_by(f64::total_cmp);
    println!(
        "{}",
        serde_json::json!({
            "messages": count,
            "ease": ease,
            "rate_per_s": rate,
            "pieces": pieces,
            "drawn_frames": piece_ms.len() + motion_ms.len(),
            "idle_ticks": idle,
            "piece_frame_ms_median": round(quantile(&piece_ms, 0.5)),
            "piece_frame_ms_p95": round(quantile(&piece_ms, 0.95)),
            "piece_frame_ms_max": round(quantile(&piece_ms, 1.0)),
            "motion_frames": motion_ms.len(),
            "motion_frame_ms_median": round(quantile(&motion_ms, 0.5)),
            "motion_frame_ms_max": round(quantile(&motion_ms, 1.0)),
            "rest_frames": rest,
            "at_end_before": at_end_before,
            "pin_gap_max_px": round(pin_gap),
            "height_steps_max_px": round(step_max),
            "height_steps_over_8px": jumps,
            "final_height_px": round(last_height),
            "texts_shaped": rt.stats().texts_shaped,
        })
    );
}

fn main() -> Result<(), String> {
    let mut count: usize = 6_000;
    let mut bench_run = false;
    let mut stream_run = false;
    let mut rate = 40.0_f64;
    let mut ease = true;
    let mut rest = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--messages" => {
                let v = it.next().ok_or("--messages needs a value")?;
                count = v
                    .parse()
                    .map_err(|_| format!("--messages wants a number, got `{v}`"))?;
                if count < 4 || !count.is_multiple_of(2) {
                    return Err("--messages wants an even number, 4 or more".into());
                }
            }
            "--bench" => bench_run = true,
            "--stream" => stream_run = true,
            "--no-ease" => ease = false,
            "--rate" => {
                let v = it.next().ok_or("--rate needs a value")?;
                rate = v
                    .parse()
                    .ok()
                    .filter(|r: &f64| *r > 0.0)
                    .ok_or(format!("--rate wants a positive number, got `{v}`"))?;
            }
            _ => rest.push(a),
        }
    }
    if bench_run {
        bench(count, ease);
        return Ok(());
    }
    if stream_run {
        stream(count, rate, ease);
        return Ok(());
    }
    let args = Args::parse(rest)?;
    let mut chat = Chat::new(count);
    chat.ease = ease;
    args.launch("weft conversation", (640.0, 720.0), chat, view)
}
