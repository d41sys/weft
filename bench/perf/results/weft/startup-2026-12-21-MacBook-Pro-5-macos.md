# ui-bench 2026-12-21 on MacBook-Pro-5.local: macOS, M4 Pro, 120 Hz

Median [p25–p75] over the valid measured runs; warmups excluded. Memory is phys_footprint summed over the process tree. See README.md (macOS) for definitions.

- Machine: Apple M4 Pro (8P + 4E), 24 GiB, macOS 27.2.1 (26B131), kernel 27.2.0; power: AC Power, low power mode ?
- Apps unpinned (macOS has no CPU affinity) at default QoS; the harness's sampler at utility QoS
- Display: main Color LCD: 1512 x 982 @ 120.00Hz (3024 x 1964 pixels); every app paces to its 120 Hz
- GPU: Apple M4 Pro, 16-core GPU, metal4
- StencilKit: unknown; GPUI: not found; Rune: not found; Electron: not installed
- Load before: 6.64 7.70 10.01; runs: 5, startup 5, warmup 1

## startup

| framework | launch → first frame (ms) | launch → ready (ms) | CPU to first frame (ms) | idle CPU (% of a core) | idle phys_footprint (MiB) | peak phys_footprint (MiB) | processes | threads | GPU busy, launch + idle (%) | valid / runs | noisy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| weft | 262 [258–277] | 119 [108–119] | 142 [137–142] | 0.87 [0.86–0.87] | 69.3 [69.3–69.7] | 256 [256–256] | 1 [1–1] | 16 [16–16] | 35.3 [34.3–37] | 5 / 5 | 0 |

## Footprint

| framework | on disk (MiB) | main binary (MiB) | stripped (MiB) | contents |
| --- | ---: | ---: | ---: | --- |
| weft | 13.5 | 13.5 | 11.5 | ../../../tmp/ui-bench/ui-bench-weft 13.5 |
