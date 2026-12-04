# Weft vs. Rune — Head-to-Head Benchmark Report

Reproducible comparison of [`d41sys/weft`](https://github.com/d41sys/weft) against [`anomalyco/rune`](https://github.com/anomalyco/rune) on Apple Silicon.

## Test Environment

| Property | Value |
| --- | --- |
| Date | 2026-12-04 |
| Machine | Apple M4 Pro (12 cores: 8P + 4E), 24 GB unified memory |
| OS | macOS 27.2.1 (Build 26B131) |
| Rust toolchain | `rustc 1.92.0 (ded5c06cf 2025-12-08)` (same toolchain for both repos) |
| Weft | `phase-2-performance` (`weft` with `RuntimeCore`, `#83`, `#84`, off-UI GPU prewarm + reusable staging buffers, `lto = "thin"`, `strip = "symbols"`) |
| Rune | `anomalyco/rune` commit `494cffe` (`--release`, `RUSTUP_TOOLCHAIN=stable`) |
| Harness | [`scripts/bench-vs-rune.sh`](scripts/bench-vs-rune.sh) & [`gallery/examples/bench_chat.rs`](gallery/examples/bench_chat.rs) |

## Summary Comparison

| Metric | Weft (6k-msg Markdown Chat / Full Gallery) | Rune (`hello` / `scroll_bench`) | Result |
| --- | --- | --- | --- |
| **Cold start → first GPU pixels** (5-run median) | **49.4 ms** (`bench_chat`, 6k md, 1520×1600) · **67.4 ms** (`long`) · **87.5 ms** (`gallery`) | **686.8 ms** (`hello`, 2 elems, 640×400) | **Weft 13.9× faster** |
| **First-frame process RSS** (GPU active) | **59.2 MiB** (`bench_chat`) · **43.6 MiB** (`long`) · **67.3 MiB** (`gallery`) | **108.6 MiB** (`hello`) | **Weft 1.8×–2.5× lower RSS** |
| **Scroll frame CPU — p50** (120 Hz, 12 px/frame, 480 frames) | **0.009 ms** (6,000 Markdown msgs, 145 alive nodes) | **0.096 ms** (`markdown`, 80 sections) · **0.248 ms** (`list`, 1k rows) · **1.188 ms** (`card`, 60 cards) | **Weft 10.6×–132× faster** |
| **Scroll frame CPU — p95 / p99** (6,000 Markdown msgs) | **0.012 ms** p95 · **0.309 ms** p99 (0.521 ms p99 at 120 px/frame fling) | **0.111 ms** p95 (`markdown`) · **0.285 ms** p95 (`list`) · **1.684 ms** p95 (`card`) | **Weft 6.5× under 2 ms p99 budget** |
| **Steady / Peak physical footprint** (6k-msg scroll, CPU) | **12.55 MiB** steady / **12.55 MiB** peak (18.98 MiB fast fling) · RSS **27.09 MiB** | **14.62 MiB** (`markdown`) · **19.20 MiB** (`list`) · **23.83 MiB** (`card`) peak | **Weft beats `< 80 MB` steady & `< 140 MB` peak by 6×–11×** |
| **Release binary size** (stripped) | **9.79 MiB** (`bench_chat`) · **10.35 MiB** (`long`) · **13.24 MiB** (`weft-gallery`) | **19.25 MiB** (`scroll_bench`, 22.35 MiB raw) · **28.93 MiB** (`hello`, 34.59 MiB raw) | **Weft 2.0×–3.0× smaller** (all `< 15 MB`) |
| **Incremental compile** (`cargo check` / `cargo build` dev) | **0.19 s** check · **0.72 s** dev build | **0.26 s** check · **1.36 s** dev build | **Weft 1.37×–1.89× faster** |
| **Native release dependency closure** | **145** crates (`weft`) · **150** crates (`weft-gallery`) | **211** crates (`hello`) | **Weft 29%–31% fewer crates** (`< 250` budget) |
| **`[patch.crates-io]` forks** | **0** | **4** (`wgpu-hal`, `naga`, `winit`, `sctk-adwaita`) | **Weft zero-patch** |

## Detailed Measurements

### 1. Cold Start → First Completed GPU Pixels (median of 5 warm-cache process launches)

Measured by launching a fresh process per iteration (`1 warmup + 5 measured runs`) via `/usr/bin/time -l`, capturing wall-clock time to complete GPU readback, maximum RSS, and macOS `peak memory footprint`.

| Workload | Canvas (px) | Wall Time (ms) | In-Process CPU (ms) | Max RSS (MiB) | Peak Footprint (MiB) |
| --- | --- | ---: | ---: | ---: | ---: |
| `weft bench_chat` (6,000 Markdown msgs) | 1520×1600 | **49.4** | 8.6 | **59.2** | 246.0 *(217.5 MiB AGXMetal ledger)* |
| `weft examples/long` (6,000 rows) | 480×720 | **67.4** | 5.5 | **43.6** | 221.2 |
| `weft-gallery` (full showcase) | 960×720 | **87.5** | — | **67.3** | 255.3 |
| `rune hello` (2 elements) | 640×400 | 686.8 | — | 108.6 | 205.8 |

> **Note on macOS 27.2.1 AGXMetal graphics ledger:** On Apple M4 Pro under macOS 27.2.1, submitting even an empty `wgpu` Metal `LoadOp::Clear` render pass causes the system AGXMetal driver to account ~180–217 MiB in `ledger_tag_graphics_footprint` (`task_vm_info`) for any Metal process — affecting both Rune (`205.8 MiB` for a 2-element 640×400 window) and Weft (`221.2–246.0 MiB` for 6,000-row apps). Weft's own process heap during the 6,000-message GPU snapshot is only **13.75 MiB live / 15.44 MiB peak**, and `weft-gfx` GPU resource allocations (`Renderer::usage()`) are **< 12 MiB** for the 1520×1600 offscreen target + glyph atlas + reusable staging buffer.

### 2. 6,000-Message Scroll Frame CPU & Memory Footprint

480 scroll frames at 120 Hz (scrolling up for 240 frames, then back down for 240 frames), measuring CPU time per frame from wheel input through layout, text shaping, and display-list construction.

| Workload | Messages / Rows | Step (px/frame) | Mean (ms) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | Peak Footprint (MiB) | Max RSS (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `weft bench_chat` (rich Markdown + syntax highlight) | 6,000 | 12 | **0.018** | **0.009** | **0.012** | **0.309** | **0.421** | **12.55** | **27.09** |
| `weft bench_chat` (fast fling) | 6,000 | 120 | **0.102** | **0.010** | **0.382** | **0.521** | **0.654** | **18.98** | **33.55** |
| `weft examples/long` (full top↔bottom + 200 appends) | 6,000 | ~240 | — | 0.715 | — | — | 5.469 *(open)* | 33.44 | 46.50 |
| `rune scroll_bench --workload markdown` | 80 sections | 12 | 0.098 | 0.096 | 0.111 | — | — | 14.62 | 31.75 |
| `rune scroll_bench --workload list` | 1,000 | 12 | 0.254 | 0.248 | 0.285 | — | — | 19.20 | 31.27 |
| `rune scroll_bench --workload card` | 60 cards | 12 | 1.259 | 1.188 | 1.684 | — | — | 23.83 | 41.30 |

Key architectural drivers of Weft's lead:
- **Virtualized `weft::list`**: caps live elements at **145 nodes** across all 6,000 Markdown messages (`rows_built = 25` over 480 smooth scroll frames).
- **Subtree paint reuse + O(cmds) shift translation (`#84`)**: achieves **14,470** subtree paint cache hits over 480 frames (`p50 = 9 µs`, `p99 = 309 µs`).
- **Type-erased `RuntimeCore`**: removes per-state monomorphization across the runtime, layout, paint, and script engines, shrinking release binaries and cutting incremental dev rebuilds to **0.72 s**.

### 3. Reproducing

```bash
# Run Weft-only benchmarks:
cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --frames 480
cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --first-pixels

# Run full head-to-head comparison against a local clone of anomalyco/rune:
bash scripts/bench-vs-rune.sh /path/to/rune
```
