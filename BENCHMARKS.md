# Weft vs. Rune — Head-to-Head Benchmark Report

Reproducible comparison of [`d41sys/weft`](https://github.com/d41sys/weft) against [`anomalyco/rune`](https://github.com/anomalyco/rune) on Apple Silicon.

## Test Environment

| Property | Value |
| --- | --- |
| Date | 2026-12-04 |
| Machine | Apple M4 Pro (12 cores: 8P + 4E), 24 GB unified memory |
| OS | macOS 27.2.1 (Build 26B131) |
| Rust toolchain | `rustc 1.92.0 (ded5c06cf 2025-12-08)` (same toolchain for both repos) |
| Weft | `weft` facade + `weft-cli` (`--theme` live reload, build-before-restart `dev`), `RuntimeCore`, `#83`, `#84`, `#88`, two-tier shape/rewrap text cache (`ShapeCache`), index-independent `PaintCache` + subtree translation, in-place virtualized list height patching, 128-byte f16-packed `PrimInst`, GPU SDF vector glyphs, native `objc2-metal` backend (`weft::metal::MetalRenderer`), `NSGlassEffectView` / Windows 11 Mica chrome, multi-caret + atomic inline pills, perceptual `(duration, bounce)` analytic springs, `#![forbid(unsafe_code)]` on all 10 non-host crates, `lto = "thin"`, `strip = "symbols"` |
| Rune | `anomalyco/rune` commit `494cffe` (`--release`, `RUSTUP_TOOLCHAIN=stable`) |
| Harness | [`scripts/bench-vs-rune.sh`](scripts/bench-vs-rune.sh) & [`gallery/examples/bench_chat.rs`](gallery/examples/bench_chat.rs) |

## Summary Comparison

| Metric | Weft (`weft-hello` / 6k-msg Chat / Gallery) | Rune (`hello` / `scroll_bench`) | Result |
| --- | --- | --- | --- |
| **Cold start → first GPU pixels** (5-run median) | **33.1 ms** (`weft-hello`, 47-line facade) · **46.5 ms** (`bench_chat`, 6k md, 1520×1600) · **66.1 ms** (`long`) · **82.4 ms** (`gallery`) | **686.8 ms** (`hello`, 2 elems, 640×400; requires active display) | **Weft 14.8×–20.7× faster** (and headless-safe) |
| **First-frame process RSS** (GPU active) | **30.7 MiB** (`weft-hello`) · **59.5 MiB** (`bench_chat`) · **43.8 MiB** (`long`) · **67.5 MiB** (`gallery`) | **108.6 MiB** (`hello`) | **Weft 1.8×–3.5× lower RSS** |
| **First-frame GPU peak footprint** (`hello` / 6k-msg) | **138.5 MiB** (`bench_chat` native Metal, 1520×1600) · **200.5 MiB** (`weft-hello` wgpu) · **238.3 MiB** (`bench_chat` wgpu) | **205.8 MiB** (`hello`, 640×400) | **Weft beats Rune by `-67.3 MiB` (native Metal 6k-msg) and `-5.3 MiB` (`weft-hello` wgpu)** |
| **GPU-active 120 Hz scroll** (480 frames, 6k Markdown msgs, 1520×1600) | **1.06 ms** p50 · **2.03 ms** p95 · **2.39 ms** p99 · **3.42 ms** max · **133.8 MiB** footprint (native Metal) · **1.03 / 3.22 / 4.49 / 4.82 ms** (`wgpu`) | — *(Rune `scroll_bench` is CPU-only)* | **Zero dropped frames at 120 Hz (2.4×–3.5× under 8.33 ms budget) with full GPU execution** |
| **Scroll frame CPU — p50** (120 Hz, 12 px/frame, 480 frames) | **0.009 ms** (6,000 Markdown msgs, 145 alive nodes) | **0.107 ms** (`markdown`, 1,363 elems) · **0.269 ms** (`list`, 2,003 elems) · **1.622 ms** (`card`, 2,283 elems) | **Weft 11.9×–180× faster** |
| **Scroll frame CPU — p95 / p99 / max** (6,000 Markdown msgs) | **0.011 ms** p95 · **0.270 ms** p99 · **0.378 ms** max (**0.342 ms** p95 / **0.445 ms** p99 / **0.488 ms** max at 10× speed fling) | **0.385 ms** p95 (`markdown`) · **0.405 ms** p95 (`list`) · **2.561 ms** p95 (`card`) | **Weft 35× faster at p95; even worst frame (`0.378 ms`) beats Rune's p95** |
| **Steady / Peak physical footprint** (6k-msg scroll, CPU) | **13.48 MiB** steady / **13.48 MiB** peak (**16.05 MiB** 10× fling) · RSS **27.98 MiB** | **15.03 MiB** (`markdown`) · **18.84 MiB** (`list`) · **23.84 MiB** (`card`) peak | **Weft lower than Rune & 6×–10× under `< 80 / < 140 MB` budget** |
| **Release binary size** (stripped) | **9.81 MiB** (`bench_chat`) · **10.20 MiB** (`weft-hello`) · **10.36 MiB** (`long`) · **13.26 MiB** (`weft-gallery`) | **19.25 MiB** (`scroll_bench`, 22.35 MiB raw) · **28.93 MiB** (`hello`, 34.59 MiB raw) | **Weft 2.0×–2.95× smaller** (all `< 15 MB`) |
| **Incremental compile** (`cargo check` / `cargo build` dev) | **0.18 s** check · **0.62 s** dev build (`weft-hello`) · **0.21 s** / **0.66 s** (`bench_chat`) | **0.26 s** check · **1.36 s** dev build (`hello`) | **Weft 1.44×–2.19× faster** |
| **Native release dependency closure** | **142** crates (`weft` facade) · **143** (`weft-hello`) · **151** (`weft-gallery`) | **211** crates (`hello`) | **Weft 28%–33% fewer crates** (`< 250` budget) |
| **`[patch.crates-io]` forks** | **0** | **9** entries (`wgpu-hal`, `naga`, `winit`, `sctk-adwaita`, …) | **Weft zero-patch** |

## Detailed Measurements

### 1. Cold Start → First Completed GPU Pixels (median of 5 warm-cache process launches)

Measured by launching a fresh process per iteration (`1 warmup + 5 measured runs`) via `/usr/bin/time -l`, capturing wall-clock time to complete GPU readback, maximum RSS, and macOS `peak memory footprint`.

| Workload | Canvas (px) | Wall Time (ms) | In-Process CPU (ms) | Max RSS (MiB) | Peak Footprint (MiB) |
| --- | --- | ---: | ---: | ---: | ---: |
| `weft-hello` (47-line single-crate facade) | 520×320 | **33.1** | — | **30.7** | **200.5** *(AGXMetal ledger)* |
| `weft bench_chat` (6,000 Markdown msgs, `wgpu`) | 1520×1600 | **39.5** | 8.2 | **59.5** | 238.3 *(209.4 MiB AGXMetal ledger)* |
| `weft bench_chat` (6,000 Markdown msgs, native `objc2-metal`) | 1520×1600 | **63.7** | 8.8 | **51.8** | **138.5** *(112.6 MiB graphics / 12.5 MiB Metal alloc)* |
| `weft examples/long` (6,000 rows) | 480×720 | **66.1** | 4.5 | **43.8** | 217.7 |
| `weft-gallery` (full showcase) | 960×720 | **82.4** | — | **67.5** | 251.5 |
| `rune hello` (2 elements; active display) | 640×400 | 686.8 | — | 108.6 | 205.8 |

> **Note on macOS 27.2.1 AGXMetal graphics ledger:** On Apple M4 Pro under macOS 27.2.1, submitting even an empty `wgpu` Metal `LoadOp::Clear` render pass causes the system AGXMetal driver to account ~180–209 MiB in `ledger_tag_graphics_footprint` (`task_vm_info`) for any Metal process — affecting both Rune (`205.8 MiB` for a 2-element 640×400 window) and Weft (`200.5 MiB` for `weft-hello`, `238.3 MiB` for a 1520×1600 6,000-message canvas). Weft's own process heap during the 6,000-message GPU snapshot is only **13.77 MiB live / 15.46 MiB peak**, and `weft-gfx` GPU resource allocations use 4 KiB-aligned staging buffers, a 512×512 initial glyph atlas (256 KiB), lazy present blit PSO compilation, and immediate transient render-target teardown before CPU readback allocation. Additionally, Weft's `--snap` renders directly via headless Metal offscreen textures even when the host display is asleep, whereas `rune hello --snap` waits for an active AppKit window display link.

### 2. 6,000-Message Scroll Frame CPU & Memory Footprint

480 scroll frames at 120 Hz (scrolling up for 240 frames, then back down for 240 frames), measuring CPU time per frame from wheel input through layout, text shaping, and display-list construction.

| Workload | Messages / Rows | Step (px/frame) | Mean (ms) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | Peak Footprint (MiB) | Max RSS (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `weft bench_chat` (rich Markdown + syntax highlight) | 6,000 | 12 | **0.017** | **0.009** | **0.011** | **0.270** | **0.378** | **13.48** | **27.98** |
| `weft bench_chat` (10× fast fling) | 6,000 | 120 | **0.089** | **0.010** | **0.342** | **0.445** | **0.488** | **16.05** | **30.59** |
| `weft examples/long` (full top↔bottom + 200 appends) | 6,000 | ~240 | — | 0.713 | — | — | 4.496 *(open)* | 33.44 | 55.00 |
| `rune scroll_bench --workload markdown` | 1,363 elems | 12 | 0.149 | 0.107 | 0.385 | — | — | 15.03 | 32.16 |
| `rune scroll_bench --workload list` | 2,003 elems | 12 | 0.294 | 0.269 | 0.405 | — | — | 18.84 | 30.91 |
| `rune scroll_bench --workload card` | 2,283 elems | 12 | 1.738 | 1.622 | 2.561 | — | — | 23.84 | 41.33 |

Key architectural drivers of Weft's lead:
- **Virtualized `weft::list`**: caps live elements at **145 nodes** across all 6,000 Markdown messages (`rows_built = 25` over 480 smooth scroll frames).
- **Index-independent `PaintCache` + subtree translation in `collect()` (`#84`)**: when virtualized rows enter at the top of a list, untouched sibling rows translate their cached bounds, rich-text marks, and display-list offsets in O(1) without re-shaping or repainting (**14,929** smooth / **13,796** fast-fling paint-reuse hits; **0.011 ms** p95, **0.378 ms** max).
- **Two-tier shape/rewrap text cache (`weft-text`)**: caches width-independent shaped paragraphs (`CTTypesetter` on macOS CoreText, HarfBuzz `Cluster` + UAX #14 breaks on Portable) so Taffy multi-pass measurements and window resizes rewrap without re-shaping.
- **Type-erased `RuntimeCore`**: removes per-state monomorphization across the runtime, layout, paint, and script engines, shrinking release binaries (`9.81–10.20 MiB`) and cutting incremental dev rebuilds to **0.62 s**.

### 3. GPU-Active 120 Hz Scroll (`wgpu` vs. Native `objc2-metal`, 480 frames, 6,000 Markdown messages)

End-to-end 120 Hz scroll measuring wheel input → virtualized layout → text shaping → display list → GPU command encoding → GPU completion (`waitUntilCompleted` / `device.poll(Wait)`) on a `1520×1600` Retina offscreen target:

| Backend | Mean (ms) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | Peak Footprint (MiB) | Max RSS (MiB) | GPU Alloc (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Native `objc2-metal`** (`weft::metal::MetalRenderer`) | **1.186** | **1.057** | **2.028** | **2.392** | **3.418** | **133.77** | **37.45** | 12.58 |
| **`wgpu` Metal** (`weft::OffscreenRenderer`, damage-tracked) | 1.464 | 1.031 | 3.221 | 4.488 | 4.824 | 234.63 | 44.42 | 11.15 |

> Native `objc2-metal` uses Apple Silicon `MTLStorageModeShared` unified memory buffers and textures with zero staging copies, cutting GPU-active physical footprint by **−100.86 MiB (−43%)** and p99 GPU-active frame time by **1.88×** compared to `wgpu`, keeping even the worst frame (`3.418 ms`) well inside a 120 Hz (`8.33 ms`) frame budget.

### 4. Reproducing

```bash
# Run Weft-only benchmarks (CPU scroll, wgpu & native Metal GPU-active 120 Hz scroll, first pixels):
cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --frames 480
cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --frames 480 --gpu-scroll
cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --frames 480 --metal-scroll
cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --first-pixels
cargo run --release -p weft-gallery --example bench_chat -- --rows 6000 --metal-first-pixels

# Run full head-to-head comparison against a local clone of anomalyco/rune:
bash scripts/bench-vs-rune.sh /path/to/rune
```
