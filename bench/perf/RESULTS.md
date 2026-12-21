# Weft against Tern's UI benchmark, 2026-12-21

Weft's app (`bench/perf/weft`, Weft `feat/bench`, from `aedf7ac`) was run through Tern's own harness (`bench.ts`, Tern's `SPEC.md`, six cases), and Penta's `fast` build was measured against `/Applications/Tern.app`. Numbers below are medians the harness or `app-compare.sh` wrote; the files they come from are in `results/`.

## Read this first: what is and is not comparable

| | Tern's published run | This run |
| --- | --- | --- |
| Machine | M4 **Max** (12P+4E), 128 GiB, 40-core GPU ("studio") | M4 **Pro** (8P+4E), 24 GiB, 16-core GPU, shared with other agents' builds |
| Display | LG 5120×2160 @ 165 Hz, **scale 1** | built-in 1512×982 @ **120 Hz**, **scale 2** (3024×1964 pixels, 4× the pixels of a scale-1 1280×800 window) |
| Pacing | `--unthrottled`: fps is throughput | **throttled**: Weft paces to the display; it has no unthrottled mode, so `--unthrottled` is refused |
| Frameworks | StencilKit, Electron, GPUI, Rune, 3 runs (5 for three StencilKit cases) | Weft only, 3 runs (5 for startup), 1 warmup |

- **fps is not comparable.** Weft's fps is capped by 120 Hz (110 fps is "at the display's rate"); the others are uncapped throughput. Only the cases where Weft is far under the cap (`list`, `text`, `anim`: 21–34 fps) say something about Weft's speed, and then as "it cannot reach 120".
- **CPU per frame** is the least pacing-dependent column, but Weft draws 4× the pixels (scale 2) on a weaker chip, and the other rows ran at 1×.
- **Launch → first frame and memory** depend on scale (framebuffer size) and machine; read them as order of magnitude. Idle memory in `startup` is the cleanest of them.
- **Noise.** The harness flags a run noisy when the rest of the host uses more than 3 cores. Tern's published rows are mostly flagged (their load was 9–38); so are most of Weft's (the machine was shared with other agents' builds; load average 3.9 before the animated cases, 5.1 after the startup runs). The "noisy runs" column says how many. Weft's `text` and `startup` were clean.
- Weft's launch → first frame is measured by the app's `Drawn`-stage frame hook (after the first frame was presented). The others report their own first-frame events through the same protocol.

### Harness changes and how the run was made

- `bench.ts` was copied to `/tmp/ui-bench` and edited in one place: the `first_frame` check required `scale == 1`; it now requires a number and 1280×800 logical (`retina-scale.patch`). The real scale (2) stays in each run's record. Tern's file is untouched.
- The window opens on the screen the pointer is on, and the pointer is normally on a scale-1 external display. To get a defined display for every run the pointer was pinned to the built-in screen by a loop that warps it every 0.3 s (`/tmp/pin-pointer.sh`, not in the repo). It moved the user's mouse during the run.
- Commands (cwd `bench/perf`):
  `bun bench.ts --frameworks weft --app weft=<abs>/ui-bench-weft --cases list,list-idiomatic,text,grid,anim --runs 3`
  `bun bench.ts --frameworks weft --app weft=<abs>/ui-bench-weft --cases startup --runs 5`
- The app is the thin-LTO release build, 13.5 MiB on disk (11.5 MiB stripped).
- `nodes` in `ready` is `null`: Weft builds its element tree in the first frame, so there is no count before it.

## Per case: Weft here, the other four from Tern's file

Tern's file: `_refs/tern/bench/perf/results/2026-12-19-studio-macos-unthrottled.{json,md}`. Weft: `results/weft/`. Tables are made by `tables.py` from those JSON files (`results/comparison-tables.md`). Memory is `phys_footprint` summed over the process tree: idle for `startup`, peak for the other cases.

#### `startup`

| framework | launch → first frame (ms) | idle memory (MiB) | idle CPU (% of a core) | noisy runs |
| --- | ---: | ---: | ---: | ---: |
| Weft | 262 | 69.3 | 0.87 | 0 of 5 |
| StencilKit | 264 | 73.2 | 1.37 | 3 of 3 |
| Electron | 449 | 100 | 1.40 | 2 of 3 |
| GPUI | 310 | 43.9 | 1.59 | 3 of 3 |
| Rune | 216 | 43.1 | 1.94 | 2 of 3 |

#### `list`

| framework | launch → first frame (ms) | peak memory (MiB) | fps | CPU / frame (ms) | noisy runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Weft | 1,115 | 1,762 | 22.1 | 45.99 | 2 of 3 |
| StencilKit | 604 | 1,041 | 1,528 | 0.47 | 3 of 3 |
| Electron | 799 | 1,029 | 516 | 2.91 | 2 of 3 |
| GPUI | 730 | 846 | 15.2 | 65.45 | 3 of 3 |
| Rune | 333 | 774 | 105 | 9.79 | 1 of 3 |

#### `list-idiomatic`

| framework | launch → first frame (ms) | peak memory (MiB) | fps | CPU / frame (ms) | noisy runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Weft | 269 | 300 | 110 | 3.22 | 3 of 3 |
| StencilKit | 306 | 507 | 1,715 | 0.46 | 5 of 5 |
| Electron | 422 | 605 | 2,153 | 0.89 | 2 of 3 |
| GPUI | 211 | 445 | 2,008 | 0.56 | 3 of 3 |
| Rune | 154 | 490 | 559 | 1.92 | 2 of 3 |

#### `text`

| framework | launch → first frame (ms) | peak memory (MiB) | fps | CPU / frame (ms) | noisy runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Weft | 263 | 373 | 33.5 | 29.85 | 0 of 3 |
| StencilKit | 292 | 370 | 495 | 2.20 | 5 of 5 |
| Electron | 369 | 862 | 163 | 8.13 | 1 of 3 |
| GPUI | 212 | 445 | 287 | 3.60 | 3 of 3 |
| Rune | 250 | 465 | 448 | 2.30 | 3 of 3 |

#### `grid`

| framework | launch → first frame (ms) | peak memory (MiB) | fps | CPU / frame (ms) | noisy runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Weft | 264 | 296 | 109 | 7.45 | 2 of 3 |
| StencilKit | 261 | 354 | 874 | 1.46 | 5 of 5 |
| Electron | 402 | 642 | 503 | 3.59 | 3 of 3 |
| GPUI | 196 | 440 | 519 | 2.01 | 3 of 3 |
| Rune | 136 | 477 | 696 | 1.51 | 3 of 3 |

#### `anim`

| framework | launch → first frame (ms) | peak memory (MiB) | fps | CPU / frame (ms) | noisy runs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Weft | 390 | 4,423 | 20.9 | 80.35 | 2 of 3 |
| StencilKit | 283 | 564 | 568 | 2.45 | 3 of 3 |
| Electron | 622 | 816 | 201 | 9.53 | 3 of 3 |
| GPUI | 225 | 453 | 221 | 4.68 | 3 of 3 |
| Rune | 210 | 643 | 39.6 | 26.37 | 3 of 3 |

#### Weft's CPU per frame against each framework's (× higher; both machines' numbers as measured)

| case | StencilKit | Electron | GPUI | Rune |
| --- | ---: | ---: | ---: | ---: |
| `list` | 97.4× | 15.8× | 0.7× | 4.7× |
| `list-idiomatic` | 7.0× | 3.6× | 5.7× | 1.7× |
| `text` | 13.6× | 3.7× | 8.3× | 13.0× |
| `grid` | 5.1× | 2.1× | 3.7× | 4.9× |
| `anim` | 32.8× | 8.4× | 17.2× | 3.0× |


Ratios use medians from two machines and two pacings; they show size, not precision.

## What the numbers say

- **Startup is on par** (262 ms to first frame, 69 MiB idle, 1 process, idle CPU 0.87 %), clean runs, but see the machine differences above.
- **`list-idiomatic`, `grid`** hold the display rate (110 fps, 3.2 and 7.5 ms CPU per frame): 4–7× more CPU per frame than StencilKit and GPUI, and 2–4× more than Electron. `grid` repaints 640 cells through per-cell `memo`.
- **`list`** (10,000 rows built as one tree) is the weak case: 1.1 s to first frame, 1.7 GiB peak, 22 fps, 46 ms CPU per frame, i.e. cost grows with the whole tree, not with what is visible. `list-idiomatic` (virtual list) is 14× cheaper per frame; this is the case for Weft's `list`.
- **`text`** (relayout of 360 paragraphs per frame): 30 ms CPU per frame, one core saturated; 33 fps.
- **`anim`** (1,000 translated, faded, shadowed cards): 80 ms CPU per frame, 21 fps, and a steady **3.7–4.4 GiB** footprint that is reached within the first 2 s and stays flat (sampled in `results/weft/animated-*.json`), not a leak. [INFERENCE] a per-card offscreen layer for `opacity` with shadow; not investigated.
- None of these were tuned beyond the idioms in `weft/README.md`; Weft's gate and code were not changed to make a case faster.

## After fixes (branch `perf/bench-findings`), same Mac, same session

Weft's three findings were traced to their causes and fixed in the framework (commits on `perf/bench-findings`); nothing was changed in the bench app except `--unthrottled`. Same machine and display as above (M4 Pro, built-in 1512×982 @ 120 Hz, scale 2), Tern's harness, 3 runs and 1 warmup per case, medians. "Before" is the old binary run again in the same session (load average 3–7), not the table above, so the two columns share their conditions. The pointer-pinning trick was **not** used: the window opened on the built-in screen (scale 2, recorded in each run's `first_frame`). Files: `results/weft-before-rerun/`, `results/weft-after/`, `results/weft-unthrottled/`.

| case | fps before → after | CPU / frame (ms) before → after | peak footprint (MiB) before → after |
| --- | ---: | ---: | ---: |
| `list` | 23.8 → 46.6 | 42.8 → 22.0 | 1,763 → 1,784 |
| `list-idiomatic` | 119 → 118 (display rate) | 4.63 → 4.23 | 291 → 307 |
| `text` | 34.6 → 106 | 29.0 → 8.32 | 371 → 376 |
| `grid` | 119 → 118 (display rate) | 7.20 → 5.20 | 296 → 308 |
| `anim` | 23.4 → 95.9 | 76.7 → 7.83 | 4,488 → 1,091 |

`--unthrottled` (new; vsync off, no cap, next frame right after the last submit), after the fixes:

| case | fps | CPU / frame (ms) | peak footprint (MiB) |
| --- | ---: | ---: | ---: |
| `list` | 47.1 | 21.8 | 1,784 |
| `list-idiomatic` | 184 | 2.59 | 310 |
| `text` | 117 | 8.19 | 377 |
| `grid` | 155 | 4.53 | 311 |
| `anim` | 148 | 7.67 | 1,130 |

### What each finding was

1. **`anim` memory and CPU.** Not the layer textures: the pool held 1,001 textures of 115 MB in total. The cost was one Metal render encoder per layer. Every card is a layer (`opacity` and `translate`), the planner made one render pass per layer, and the driver (AGX) allocates about 3 MiB of encoder state each: `vmmap` showed 2.3 GiB in 30,227 `IOAccelerator (graphics)` regions, `sample` showed the time in `renderCommandEncoderWithDescriptor`. The same 1,000 cards without a layer (`left`/`top`, no opacity) stood at 902 MiB, with opacity only at 3.9 GiB. Fix (`gfx/src/plan.rs`): small layers (up to half a 1024 px page, no filter, blend or backdrop) in a frame with 16 or more layers are drawn into shared pages, one per nesting depth, and their draws join one pass; the composite shader reads from the layer's offset. Pool: 1,002 → 26 textures; 4.4 GiB → 1.1 GiB; CPU / frame 77 → 7.8 ms. The 1.1 GiB that remains (about 0.6 GiB is freed large blocks the system allocator keeps) was not traced further; the other frameworks stand at 450–800 MiB.
2. **No unthrottled mode.** `Vsync::Off` only changed the present mode; `FrameClock::next_frame` still snapped each frame to the display's refresh grid. New `Pacing::paced` (default `true`): `false` makes the next frame due at once, with no cap, ceiling or grid. The bench app maps `--unthrottled` to `Vsync::Off, paced: false`. On macOS the compositor still hands back drawables at its own pace, so fps on a 120 Hz display is "as fast as drawables come" (184 fps for `list-idiomatic`), not pure CPU + GPU throughput. A bigger drawable count made it slower (125 fps), so it was not changed.
3. **CPU per frame.**
   - `text` (29 → 8.3 ms): the shaped-paragraph cache held 96 paragraphs; the page has 360 reflowed every frame, so the least-recently-used cache missed every paragraph every frame and `CTTypesetterCreateWithAttributedString` took 62 % of the main thread. The cache now holds up to 512 KiB of text (4,096 paragraphs). What is left is CoreText's line breaking (ICU `preceding`), once per paragraph per frame.
   - `list` (42.8 → 22.0 ms): every `ensure_layout` (several a frame: the frame, scrolling, each input-method query) walked all 70,000 nodes three times to report scrolls, rows and selections, and `sync_rows` did one more. They now iterate an index of the nodes that have a scroll, list or field state. What is left is the other whole-tree passes of a frame (`see`, `advance`, paint, damage tracking: 3–4 ms each); `list` keeps all 10,000 rows in the tree by the SPEC (rule 4), so its cost grows with the tree. A fix of those passes (indexing the nodes that can animate or move) is a larger change in the runtime and its owner's call. `list-idiomatic` stays the idiom for a long list and is 5× cheaper than `list`.
   - All windows: `Win::info` asked winit `is_maximized()` every frame, which on macOS makes a fixed-size window resizable and fixed again (a window-server round trip, 16 % of the main thread of `list-idiomatic`). A window that cannot be resized is not zoomed, so it is not asked now (`grid` 7.2 → 5.2 ms, `list-idiomatic` 4.6 → 4.2 ms).
   - `anim` CPU also fell 10× with the fix of 1 (the encoders were CPU time).

## App level: Penta (`fast` profile) against `/Applications/Tern.app`

`bench/perf/app-compare.sh` (helper `app-probe.swift`); raw runs `results/app-compare/raw.tsv`, medians `summary.md`, log `run.log`. One discarded warmup, then 3 runs per app, one app at a time, 10 s idle after 3 s of settling.

- Penta: `CARGO_TARGET_DIR=~/.cache/penta-run-target cargo build --profile fast -p penta --bin penta` (the profile has no LTO, 16 codegen units, no debuginfo), commit `704d615` of `feat/tern-practices`; 103.6 MiB on disk. It ran with `PENTA_HOME` pointing at an empty directory.
- Tern 1.0.1, started as a second instance with an empty `TERN_CONFIG_DIR` and its own `TERN_DAEMON_SOCKET`, so it neither joined the running Tern nor read its data. Only processes of those runs were stopped; the user's Tern (main, `remote serve`, tray) was never touched. A first attempt left two orphan Tern processes of the script's own state behind; they were identified by their socket path and stopped.
- "Launch → window" is the time to the first on-screen window of at least 400×300 (CGWindowList, polled every 2 ms), not to painted content. Penta's window shows an empty (first-run) workspace; Tern's, a first-run state.
- Footprint and CPU come from `proc_pid_rusage` (the numbers `footprint` and Activity Monitor show). `crosscheck.txt` shows the same Penta process read by the probe, `footprint`, `ps` and `top`: the footprint is identical to the byte (97,289,296 B). `/usr/bin/time -l` gave the "root peak" column.

| app | launch → window (ms) | CPU to window (ms) | idle CPU (% of a core) | footprint (MiB) | peak footprint (MiB) | root peak, time -l (MiB) | processes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| penta | 331 | 164 | 0.12 | 114.4 | 305.8 | 305.8 | 1 |
| tern | 517 | 484 | 0.14 | 478.2 | 669.1 | 639.9 | 4 |


Per run:

| app | run | window_ms | cpu_ms_window | idle_cpu_pct | footprint_mib | peak_mib | time_peak_mib | processes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| penta | 1 | 236 | 124 | 0.12 | 114.4 | 305.8 | 305.8 | 1 |
| tern | 1 | 424 | 484 | 0.29 | 478.2 | 659.5 | 589.4 | 5 |
| penta | 2 | 331 | 164 | 0.11 | 113.1 | 300.4 | 300.4 | 1 |
| tern | 2 | 517 | 471 | 0.14 | 542.7 | 761.1 | 731.6 | 4 |
| penta | 3 | 363 | 184 | 0.15 | 115.1 | 306.3 | 306.3 | 1 |
| tern | 3 | 592 | 491 | 0.13 | 466.6 | 669.1 | 639.9 | 4 |

- Penta starts its first window about 190 ms sooner, spends about a third of Tern's CPU to get there, and idles at about the same CPU (0.1 %).
- Tern's footprint is 4 processes (main, daemon and helpers), 478 MiB; Penta's is one process, 114 MiB. Tern's state here is empty; a Tern with sessions open uses more.
- Load average during these runs was 4–9 (30 at the end, after the last run). Runs of one app differ by up to 40 % in launch time (Penta 236–363 ms, Tern 424–592 ms), so the 190 ms gap is outside the spread but not by much.
- Both apps were closed afterwards; `pgrep` shows no `fast/penta` and only the user's three Tern processes.

## Left open

- ~~Weft has no unthrottled mode~~ Fixed on `perf/bench-findings` (see "After fixes"); the Tern rows above are still from another machine, so compare against Tern's with that in mind.
- A quiet-machine rerun of the noisy Weft cases (`list`, `list-idiomatic`, `grid`, `anim`) was not done.
- `anim`'s footprint and `list`'s per-frame cost: fixed in part, see "After fixes".
