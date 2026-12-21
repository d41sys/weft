# ui-bench 2026-12-21 on MacBook-Pro-5.local: macOS, M4 Pro, 120 Hz

Median [p25–p75] over the valid measured runs; warmups excluded. Memory is phys_footprint summed over the process tree. See README.md (macOS) for definitions.

- Machine: Apple M4 Pro (8P + 4E), 24 GiB, macOS 27.2.1 (26B131), kernel 27.2.0; power: AC Power, low power mode ?
- Apps unpinned (macOS has no CPU affinity) at default QoS; the harness's sampler at utility QoS
- Display: main Color LCD: 1512 x 982 @ 120.00Hz (3024 x 1964 pixels); every app paces to its 120 Hz
- GPU: Apple M4 Pro, 16-core GPU, metal4
- StencilKit: unknown; GPUI: not found; Rune: not found; Electron: not installed
- Load before: 3.89 9.06 11.31; runs: 3, startup 3, warmup 1

## list

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 22.1 [20.1–22.4] | 46.0 [45.3–48.9] | 102 [97.8–102] | 44.7 [44.2–46.7] | 50.2 [48.4–70.3] | 56.5 [52.7–83.6] | 107 [86.7–129] | 39.1 [39.1–39.3] | 0.17 [0.08–7.08] | 100 [100–100] | 100 [100–100] | 1762 [1754–1768] | 1115 [1101–1209] | 1 [1–1] | 16 [16–16] | 3 / 3 | 2 |

## list-idiomatic

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 110 [110–110] | 3.22 [3.20–3.35] | 35.4 [35.2–36.9] | 8.36 [8.35–8.36] | 11.9 [11.6–12.0] | 29.7 [29.2–30.9] | 33.4 [32.6–33.9] | 53.8 [53.8–53.9] | 4.17 [4.00–4.25] | 2.50 [2.42–2.58] | 4.33 [4.17–4.33] | 300 [296–300] | 269 [251–274] | 1 [1–1] | 16 [16–16] | 3 / 3 | 3 |

## text

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 33.5 [33.5–33.7] | 29.9 [29.7–29.9] | 100.0 [99.9–100] | 28.6 [28.5–28.7] | 46.0 [45.5–46.0] | 47.5 [47.1–48.0] | 52.7 [51.7–52.8] | 40.3 [40.0–41.2] | 36.1 [35.7–37.5] | 65.3 [64.9–65.4] | 81.4 [81.3–81.7] | 373 [373–373] | 263 [255–283] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## grid

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 109 [100–109] | 7.45 [7.44–8.35] | 82.0 [81.4–83.7] | 8.42 [8.39–8.94] | 13.4 [12.8–15.1] | 28.1 [27.6–30.2] | 29.4 [29.2–33.0] | 53 [51.7–53.3] | 6.17 [5.42–9.67] | 2.67 [2.58–2.92] | 6.50 [5.58–14.8] | 296 [294–297] | 264 [257–376] | 1 [1–1] | 16 [16–16] | 3 / 3 | 2 |

## anim

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 20.9 [19.9–21.3] | 80.4 [79.1–81.7] | 168 [163–169] | 45.8 [44.2–47.4] | 63.2 [63.1–75.4] | 76.2 [74.1–92.2] | 97.8 [92.7–109] | 66.2 [65.8–67.3] | 4 [3.25–6.67] | 99.8 [99.8–99.8] | 100 [99.9–100] | 4423 [4079–4430] | 390 [368–424] | 1 [1–1] | 16 [16–16] | 3 / 3 | 2 |

## Footprint

| framework | on disk (MiB) | main binary (MiB) | stripped (MiB) | contents |
| --- | ---: | ---: | ---: | --- |
| weft | 13.5 | 13.5 | 11.5 | ../../../tmp/ui-bench/ui-bench-weft 13.5 |
