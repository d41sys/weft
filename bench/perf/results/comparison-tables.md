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
