# ui-bench 2026-12-21 on MacBook-Pro-5.local: macOS, M4 Pro, 120 Hz (unthrottled)

Median [p25–p75] over the valid measured runs; warmups excluded. Memory is phys_footprint summed over the process tree. See README.md (macOS) for definitions.

- Machine: Apple M4 Pro (8P + 4E), 24 GiB, macOS 27.2.1 (26B131), kernel 27.2.0; power: AC Power, low power mode ?
- Apps unpinned (macOS has no CPU affinity) at default QoS; the harness's sampler at utility QoS
- Display: main Color LCD: 1512 x 982 @ 120.00Hz (3024 x 1964 pixels); unthrottled: every app was asked to render without vsync, so fps is throughput, not pacing
- GPU: Apple M4 Pro, 16-core GPU, metal4
- StencilKit: unknown; GPUI: not found; Rune: not found; Electron: not installed
- Load before: 3.11 4.21 6.48; runs: 3, startup 3, warmup 1

## list

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 47.1 [46.7–47.1] | 21.8 [21.7–21.9] | 102 [102–102] | 21.2 [21.2–21.4] | 22.2 [22.1–22.3] | 22.7 [22.6–23.4] | 31.6 [30.2–33.2] | 38.7 [38.5–39.0] | 0 [0–0.08] | 0.50 [0.50–0.58] | 1784 [1783–1785] | 1051 [1043–1056] | 1 [1–1] | 15 [15–15] | 3 / 3 | 0 |

## list-idiomatic

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 184 [182–184] | 2.59 [2.57–2.63] | 47.8 [46.7–48.4] | 4.94 [4.92–5.01] | 9.08 [9.06–9.16] | 11.3 [10.9–11.3] | 28.5 [28.3–30.2] | 53 [52.9–54.1] | 14.5 [14.3–14.7] | 0.17 [0.17–0.17] | 310 [310–311] | 255 [247–256] | 1 [1–1] | 15 [15–15] | 3 / 3 | 0 |

## text

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 117 [117–118] | 8.19 [8.17–8.19] | 95.9 [95.9–96.1] | 7.84 [7.80–7.85] | 11.7 [11.6–11.8] | 13.7 [13.7–13.9] | 28.6 [24.7–28.7] | 52 [51.4–52] | 4.72 [4.58–5.28] | 0.28 [0.14–0.28] | 377 [377–378] | 272 [267–272] | 1 [1–1] | 15 [15–15] | 3 / 3 | 0 |

## grid

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 155 [155–156] | 4.53 [4.52–4.53] | 70.6 [70.4–70.6] | 6.03 [5.98–6.06] | 9.69 [9.61–9.83] | 11.4 [11.4–11.5] | 29.1 [28.7–29.7] | 58.3 [56.9–61] | 8.50 [7.50–8.50] | 0.17 [0.17–0.17] | 311 [310–311] | 248 [245–251] | 1 [1–1] | 15 [15–15] | 3 / 3 | 0 |

## anim

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 148 [147–149] | 7.67 [7.65–7.68] | 113 [113–114] | 6.13 [6.08–6.15] | 8.89 [8.88–9.05] | 12.4 [11.5–12.7] | 29.7 [29.7–30.1] | 79.7 [78.3–83.5] | 3.83 [3.58–4.08] | 0.17 [0.17–0.17] | 1130 [1125–1140] | 241 [238–248] | 1 [1–1] | 15 [15–15] | 3 / 3 | 0 |

## Footprint

| framework | on disk (MiB) | main binary (MiB) | stripped (MiB) | contents |
| --- | ---: | ---: | ---: | --- |
| weft | 13.5 | 13.5 | 11.5 | ../../../tmp/ui-bench-weft-after 13.5 |
