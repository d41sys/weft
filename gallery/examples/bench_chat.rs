//! Reproducible 6,000-message chat benchmark (virtualized `weft::list` + `weft_md::Markdown`).
//!
//! Measures cold start, 480 scroll frames (mean/p50/p95/p99/max CPU ms), steady and peak
//! physical footprint (`weft::process_memory`), heap usage (`weft::CountingAlloc`), and
//! optional first-frame GPU render (`--gpu`).
//!
//! ```text
//! cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --frames 480
//! cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --first-pixels
//! cargo run --release -p weft-gallery --example bench_chat -- --rows 2 --code-lines 2000 --gpu-scroll
//! ```

#![forbid(unsafe_code)]

use std::time::Instant;

use weft::{Align, CountingAlloc, Cx, El, Runtime, col, el, list, row, text};
use weft_md::Markdown;

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

struct Message {
    author: &'static str,
    timestamp: String,
    assistant: bool,
    markdown: String,
}

struct ChatState {
    messages: Vec<Message>,
    stream_tail: usize,
}

fn make_messages(count: usize) -> Vec<Message> {
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let assistant = i % 2 == 1;
        let markdown = if assistant {
            format!(
                "Checked the **lantern** build on `meadow-{i}`: the orchard step passes, \
                 and the harbor step settled cleanly.\n\n\
                 - Juniper kestrel lumen (`{i}`)\n\
                 - Nimbus opal prism with `copper::signal`\n\n\
                 ```rust\nfn lantern(meadow: u32) -> u32 {{\n    meadow.wrapping_mul({i}).wrapping_add(1)\n}}\n```"
            )
        } else {
            format!(
                "Message #{i}: Can you inspect the `meadow-{i}` pipeline latency and verify \
                 that **zero** frames drop under continuous 120 Hz scrolling?"
            )
        };
        out.push(Message {
            author: if assistant { "Assistant" } else { "Engineer" },
            timestamp: format!("{:02}:{:02}", 9 + (i / 60) % 12, i % 60),
            assistant,
            markdown,
        });
    }
    out
}

fn message_row(s: &ChatState, cx: &Cx, i: usize) -> El<ChatState> {
    let t = cx.theme();
    let c = &t.colors;
    let m = &s.messages[i];
    let mut md: Markdown<ChatState> = Markdown::new().key(format!("md-{i}")).ease(false);
    if i + 1 == s.messages.len() && s.stream_tail > 0 {
        let mut extended = m.markdown.clone();
        for k in 0..s.stream_tail {
            extended.push_str(&format!(" token{k}"));
        }
        md.push_str(&extended);
    } else {
        md.push_str(&m.markdown);
    }
    let header = row()
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(el().w(20.0).h(20.0).radius(10.0).fill(if m.assistant {
            c.accent
        } else {
            c.line_strong
        }))
        .child(
            text(m.author)
                .font_size(t.text.sm.size)
                .weight(600)
                .color(c.text_strong),
        )
        .child(
            text(m.timestamp.as_str())
                .font_size(t.text.xs.size)
                .color(c.text_muted),
        );
    col()
        .pad_xy(16.0, 10.0)
        .gap(6.0)
        .fill(if m.assistant { c.raised } else { c.page })
        .border(1.0, c.line)
        .radius(t.radii.medium)
        .child(header)
        .child(md.view(cx))
}

fn view(s: &ChatState, cx: &Cx) -> El<ChatState> {
    let t = cx.theme();
    let c = &t.colors;
    let count = s.messages.len();
    col()
        .fill(c.page)
        .child(
            row()
                .pad_xy(16.0, 10.0)
                .gap(12.0)
                .align(Align::Center)
                .fill(c.raised)
                .child(
                    text(format!("Weft Chat ({count} messages)"))
                        .font_size(t.text.md.size)
                        .weight(600)
                        .color(c.text_strong),
                ),
        )
        .child(
            col()
                .key("viewport")
                .grow(1.0)
                .scroll_y()
                .stick_to_end()
                .pad_xy(12.0, 8.0)
                .child(list("messages", count, |i| i, message_row).gap(8.0)),
        )
}

fn percentile(sorted: &[f64], pct: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = (((sorted.len() - 1) as f64) * pct).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn mb(bytes: u64) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0) * 100.0).round() / 100.0
}

fn ms(d: std::time::Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

fn main() -> Result<(), String> {
    let proc_start = Instant::now();
    let mut rows = 6_000usize;
    let mut frames = 480usize;
    let mut step = 12.0f32;
    let mut code_lines = 0usize;
    let mut first_pixels = false;
    let mut gpu_scroll = false;
    let mut metal_scroll = false;
    let mut metal_first_pixels = false;
    let mut mode = "markdown".to_string();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--rows" => {
                rows = it
                    .next()
                    .ok_or("--rows needs a value")?
                    .parse()
                    .map_err(|_| "--rows wants an integer")?;
            }
            "--frames" => {
                frames = it
                    .next()
                    .ok_or("--frames needs a value")?
                    .parse()
                    .map_err(|_| "--frames wants an integer")?;
            }
            "--step" => {
                step = it
                    .next()
                    .ok_or("--step needs a value")?
                    .parse()
                    .map_err(|_| "--step wants a number")?;
            }
            "--code-lines" => {
                code_lines = it
                    .next()
                    .ok_or("--code-lines needs a value")?
                    .parse()
                    .map_err(|_| "--code-lines wants an integer")?;
            }
            "--first-pixels" => first_pixels = true,
            "--gpu-scroll" => gpu_scroll = true,
            "--metal-scroll" => metal_scroll = true,
            "--metal-first-pixels" => metal_first_pixels = true,
            "--mode" => {
                mode = it.next().ok_or("--mode needs a value")?;
            }
            other => return Err(format!("unknown flag: {other}")),
        }
    }

    let mut messages = make_messages(rows);
    if code_lines > 0 {
        // The last message is one long block of code, and the scroll stays in it.
        let code: String = (0..code_lines)
            .map(|i| format!("    let value_{i} = compute(input, {i}).unwrap_or_default();\n"))
            .collect();
        messages.last_mut().ok_or("--rows must be over 0")?.markdown =
            format!("```rust\n{code}```");
    }
    let state = ChatState {
        messages,
        stream_tail: 0,
    };
    let size = (760.0, 800.0);
    let mut rt = Runtime::new(state, view, size, 2.0, true);
    rt.scroll_to_end("viewport");
    let _ = rt.frame();
    let cold_start_cpu_ms = ms(proc_start.elapsed());

    if first_pixels {
        let img = rt.snapshot()?;
        let first_pixels_ms = ms(proc_start.elapsed());
        let pm = weft::process_memory().unwrap_or_default();
        let heap = weft::heap_use().unwrap_or_default();
        println!(
            "{{\"mode\":\"{mode}\",\"rows\":{rows},\"width\":{},\"height\":{},\"cold_start_cpu_ms\":{cold_start_cpu_ms},\"first_pixels_ms\":{first_pixels_ms},\"footprint_mb\":{},\"peak_footprint_mb\":{},\"rss_mb\":{},\"graphics_mb\":{},\"heap_live_mb\":{},\"heap_peak_mb\":{}}}",
            img.width,
            img.height,
            mb(pm.footprint),
            mb(pm.footprint_peak),
            mb(pm.resident),
            mb(pm.graphics),
            mb(heap.live),
            mb(heap.peak),
        );
        return Ok(());
    }

    if metal_first_pixels {
        let mut metal = weft::metal::MetalRenderer::new()?;
        let (list, fonts) = rt.parts();
        let img = metal.render_image(list, fonts)?;
        let first_pixels_ms = ms(proc_start.elapsed());
        let pm = weft::process_memory().unwrap_or_default();
        let heap = weft::heap_use().unwrap_or_default();
        println!(
            "{{\"mode\":\"metal-first-pixels\",\"device\":\"{}\",\"rows\":{rows},\"width\":{},\"height\":{},\"cold_start_cpu_ms\":{cold_start_cpu_ms},\"first_pixels_ms\":{first_pixels_ms},\"footprint_mb\":{},\"peak_footprint_mb\":{},\"rss_mb\":{},\"graphics_mb\":{},\"metal_allocated_mb\":{},\"heap_live_mb\":{},\"heap_peak_mb\":{}}}",
            metal.device_name(),
            img.width,
            img.height,
            mb(pm.footprint),
            mb(pm.footprint_peak),
            mb(pm.resident),
            mb(pm.graphics),
            mb(metal.gpu_allocated_bytes()),
            mb(heap.live),
            mb(heap.peak),
        );
        return Ok(());
    }

    let mut wgpu_offscreen = if gpu_scroll {
        Some(weft::OffscreenRenderer::new()?)
    } else {
        None
    };
    let mut metal_offscreen = if metal_scroll {
        Some(weft::metal::MetalRenderer::new()?)
    } else {
        None
    };

    // Warmup a few frames so fonts and initial layout caches are settled.
    rt.pointer_move(380.0, 400.0);
    for _ in 0..16 {
        rt.advance(1.0 / 120.0);
        let (list, fonts) = rt.parts();
        if let Some(gpu) = wgpu_offscreen.as_mut() {
            let _ = gpu.render_frame(fonts, list);
        }
        if let Some(metal) = metal_offscreen.as_mut() {
            let _ = metal.render_list(list, fonts)?;
        }
    }

    let stats_before = rt.stats();
    let mut frame_ms = Vec::with_capacity(frames);
    let mut alive_max = 0u64;
    let mut peak_foot = 0u64;
    for i in 0..frames {
        let t0 = Instant::now();
        // Scroll up for the first half, then down for the second half at 120 Hz.
        let dy = if i < frames / 2 { step } else { -step };
        rt.wheel(380.0, 400.0, 0.0, dy);
        rt.advance(1.0 / 120.0);
        let (list, fonts) = rt.parts();
        if let Some(gpu) = wgpu_offscreen.as_mut() {
            let _ = gpu.render_frame(fonts, list);
        }
        if let Some(metal) = metal_offscreen.as_mut() {
            let _ = metal.render_list(list, fonts)?;
        }
        frame_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        alive_max = alive_max.max(rt.stats().elements_alive);
        if i % 30 == 0
            && let Some(pm) = weft::process_memory()
        {
            peak_foot = peak_foot.max(pm.footprint_peak);
        }
    }

    let stats_after = rt.stats();
    let pm = weft::process_memory().unwrap_or_default();
    let heap = weft::heap_use().unwrap_or_default();
    peak_foot = peak_foot.max(pm.footprint_peak);

    let mean_ms = frame_ms.iter().sum::<f64>() / frame_ms.len() as f64;
    frame_ms.sort_by(f64::total_cmp);
    let p50_ms = percentile(&frame_ms, 0.50);
    let p95_ms = percentile(&frame_ms, 0.95);
    let p99_ms = percentile(&frame_ms, 0.99);
    let max_ms = *frame_ms.last().unwrap_or(&0.0);

    let round3 = |v: f64| (v * 1000.0).round() / 1000.0;
    let gpu_label = if gpu_scroll {
        "wgpu"
    } else if metal_scroll {
        "metal"
    } else {
        "cpu"
    };
    let gpu_alloc_mb = if let Some(gpu) = &wgpu_offscreen {
        let u = gpu.usage();
        mb(u.pool_bytes + u.atlas_bytes + u.image_bytes + u.buffer_bytes)
    } else {
        metal_offscreen
            .as_ref()
            .map_or(0.0, |m| mb(m.gpu_allocated_bytes()))
    };
    println!(
        "{{\"mode\":\"{mode}\",\"backend\":\"{gpu_label}\",\"rows\":{rows},\"frames\":{frames},\"cold_start_cpu_ms\":{cold_start_cpu_ms},\"mean_ms\":{},\"p50_ms\":{},\"p95_ms\":{},\"p99_ms\":{},\"max_ms\":{},\"elements_alive_max\":{alive_max},\"rows_built\":{},\"texts_shaped\":{},\"paint_reused\":{},\"steady_footprint_mb\":{},\"peak_footprint_mb\":{},\"rss_mb\":{},\"gpu_alloc_mb\":{},\"heap_live_mb\":{},\"heap_peak_mb\":{}}}",
        round3(mean_ms),
        round3(p50_ms),
        round3(p95_ms),
        round3(p99_ms),
        round3(max_ms),
        stats_after.rows_built - stats_before.rows_built,
        stats_after.texts_shaped - stats_before.texts_shaped,
        stats_after.paint_reused - stats_before.paint_reused,
        mb(pm.footprint),
        mb(peak_foot),
        mb(pm.resident),
        gpu_alloc_mb,
        mb(heap.live),
        mb(heap.peak),
    );
    Ok(())
}
