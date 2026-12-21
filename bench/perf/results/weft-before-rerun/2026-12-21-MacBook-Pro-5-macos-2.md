# ui-bench 2026-12-21 on MacBook-Pro-5.local: macOS, M4 Pro, 120 Hz

Median [p25–p75] over the valid measured runs; warmups excluded. Memory is phys_footprint summed over the process tree. See README.md (macOS) for definitions.

- Machine: Apple M4 Pro (8P + 4E), 24 GiB, macOS 27.2.1 (26B131), kernel 27.2.0; power: AC Power, low power mode ?
- Apps unpinned (macOS has no CPU affinity) at default QoS; the harness's sampler at utility QoS
- Display: main Color LCD: 1512 x 982 @ 120.00Hz (3024 x 1964 pixels); every app paces to its 120 Hz
- GPU: Apple M4 Pro, 16-core GPU, metal4
- StencilKit: unknown; GPUI: not found; Rune: not found; Electron: not installed
- Load before: 5.29 8.41 9.33; runs: 3, startup 3, warmup 1

## list

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 23.8 [23.8–23.8] | 42.8 [42.8–42.8] | 102 [102–102] | 41.9 [41.9–42.0] | 43.8 [43.7–43.8] | 45.6 [45.4–45.9] | 91.5 [76.5–96.8] | 32.4 [32.1–32.6] | 0.17 [0.08–0.17] | 100 [100–100] | 100 [100–100] | 1763 [1760–1767] | 1041 [1032–1068] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## list-idiomatic

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 119 [119–119] | 4.63 [4.63–4.63] | 55.2 [55.1–55.2] | 8.36 [8.36–8.38] | 11.8 [11.7–11.9] | 12.5 [12.5–12.6] | 29.4 [28.1–29.5] | 56.2 [55.8–56.9] | 0.83 [0.75–1.67] | 0.17 [0.17–0.17] | 1 [1–1.83] | 291 [291–303] | 278 [257–283] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## text

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 34.6 [34.5–34.6] | 29.0 [29.0–29.1] | 100 [100–100] | 28.1 [27.9–28.1] | 44.1 [44.0–44.2] | 45.9 [45.9–46.4] | 50.5 [49.7–52.0] | 34.1 [33.7–34.3] | 33.3 [32.9–35.4] | 61.9 [61.5–62.4] | 81.1 [81.1–81.3] | 371 [371–371] | 294 [289–294] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## grid

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 119 [119–119] | 7.20 [7.19–7.21] | 85.7 [85.7–85.8] | 8.34 [8.32–8.34] | 9.10 [9.09–9.13] | 10.0 [9.96–10.5] | 24.6 [24.4–25.1] | 41 [39.5–42.9] | 0.67 [0.58–0.67] | 0 [0–0.08] | 0.67 [0.58–0.67] | 296 [295–297] | 267 [260–270] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## anim

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 23.4 [23.3–23.4] | 76.7 [76.7–76.9] | 179 [179–180] | 42.1 [42.0–42.1] | 51.1 [50.9–51.2] | 52.6 [52.5–54.4] | 94.2 [92.9–95.9] | 67.8 [66.9–67.9] | 0.50 [0.42–0.50] | 99.8 [99.8–99.8] | 99.8 [99.8–99.9] | 4488 [4483–4499] | 375 [372–377] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## Footprint

| framework | on disk (MiB) | main binary (MiB) | stripped (MiB) | contents |
| --- | ---: | ---: | ---: | --- |
| weft | 13.5 | 13.5 | 11.5 | ../../../tmp/ui-bench/ui-bench-weft 13.5 |
