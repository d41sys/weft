# ui-bench 2026-12-21 on MacBook-Pro-5.local: macOS, M4 Pro, 120 Hz

Median [p25–p75] over the valid measured runs; warmups excluded. Memory is phys_footprint summed over the process tree. See README.md (macOS) for definitions.

- Machine: Apple M4 Pro (8P + 4E), 24 GiB, macOS 27.2.1 (26B131), kernel 27.2.0; power: AC Power, low power mode ?
- Apps unpinned (macOS has no CPU affinity) at default QoS; the harness's sampler at utility QoS
- Display: main Color LCD: 1512 x 982 @ 120.00Hz (3024 x 1964 pixels); every app paces to its 120 Hz
- GPU: Apple M4 Pro, 16-core GPU, metal4
- StencilKit: unknown; GPUI: not found; Rune: not found; Electron: not installed
- Load before: 4.42 5.42 7.58; runs: 3, startup 3, warmup 1

## list

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 46.6 [46.5–46.8] | 22.0 [22.0–22.1] | 103 [103–103] | 21.4 [21.3–21.5] | 22.3 [22.2–22.4] | 23.2 [22.9–23.6] | 31.3 [31.2–35.9] | 39.2 [38.6–39.3] | 0 [0–0.17] | 0.67 [0.50–0.67] | 99.8 [99.8–99.8] | 1784 [1782–1786] | 1063 [1060–1067] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## list-idiomatic

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 118 [118–118] | 4.23 [4.22–4.30] | 49.9 [49.7–50.8] | 8.32 [8.31–8.33] | 10.1 [10.1–10.1] | 13.9 [12.9–15.0] | 25.1 [24.4–27.3] | 56.3 [55.5–57.1] | 1.50 [1.25–1.83] | 0.17 [0.08–0.17] | 1.50 [1.25–1.83] | 307 [307–307] | 255 [251–260] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## text

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 106 [105–106] | 8.32 [8.31–8.34] | 88.0 [87.9–88.0] | 8.79 [8.71–9.13] | 11.8 [11.8–12.0] | 13.3 [13.2–13.4] | 27.8 [25.0–28.0] | 48 [46.1–48.5] | 1.11 [0.97–1.25] | 0.28 [0.14–0.42] | 3.06 [2.78–3.19] | 376 [376–376] | 276 [273–278] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## grid

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 118 [118–118] | 5.20 [5.20–5.25] | 61.4 [61.4–62.1] | 8.33 [8.33–8.33] | 10.3 [10.3–10.4] | 12.1 [11.9–12.7] | 26.4 [23.3–26.7] | 56.3 [53.3–57.3] | 0.83 [0.67–1.08] | 0.17 [0.08–0.17] | 0.83 [0.67–1.08] | 308 [308–308] | 237 [226–240] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## anim

| framework | fps | CPU / frame (ms) | CPU (% of a core) | interval p50 (ms) | p95 (ms) | p99 (ms) | max (ms) | GPU busy (%) | > 1.5× p50 (%) | > 25 ms (%) | > 12.5 ms, 1.5 refreshes (%) | peak phys_footprint (MiB) | launch → first frame (ms) | processes | threads | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 95.9 [85.0–105] | 7.83 [7.73–8.03] | 75.1 [68.0–80.8] | 8.40 [8.37–12.4] | 16.9 [15.4–17.0] | 17.2 [17.0–17.3] | 29.1 [28.2–33.5] | 67.3 [67.3–68.8] | 5.50 [2.83–15.1] | 0.17 [0.17–0.17] | 24.8 [15.2–43.3] | 1091 [1090–1094] | 250 [249–253] | 1 [1–1] | 16 [16–16] | 3 / 3 | 0 |

## Footprint

| framework | on disk (MiB) | main binary (MiB) | stripped (MiB) | contents |
| --- | ---: | ---: | ---: | --- |
| weft | 13.5 | 13.5 | 11.5 | ../../../tmp/ui-bench-weft-after 13.5 |
