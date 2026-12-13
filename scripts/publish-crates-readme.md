# weft-ui

Pre-release crate distribution of **Weft** (`d41sys/weft`), a native GPU-rendered Rust UI engine and component kit (`#![forbid(unsafe_code)]` across all non-host crates) with keyed element trees, Taffy layout, analytic springs, text shaping, Markdown, and headless scripted testing.

> **Package name note:** The bare `weft`, `weft-core`, and `weft-cli` names on crates.io belong to unrelated projects. This package (`weft-ui` and its `weft-ui-*` internal crates) is the Weft GPU UI toolkit from [d41sys/weft](https://github.com/d41sys/weft).

## Pre-release notice

This is a pre-release snapshot (`{{VERSION}}`, commit `{{REV}}`). Public APIs may change between pre-release versions; pin the exact version with `=`.

## Adding `weft-ui`

Weft uses zero `[patch.crates-io]` forks, so no workspace patch entries are required:

```toml
[dependencies]
weft-ui = { version = "={{VERSION}}", features = ["kit", "md"] }
```

The library target is named `weft`, so Rust code imports `use weft::...;` directly:

```rust
use weft::prelude::*;

struct App {
    on: bool,
}

fn view(s: &App, cx: &Cx) -> El<App> {
    let c = &cx.theme().colors;
    col()
        .fill(c.page)
        .align(Align::Center)
        .justify(Justify::Center)
        .gap(12.0)
        .child(text(if s.on { "On" } else { "Off" }).color(c.text_strong))
        .child(text("Toggle").key("toggle").on_press(|s: &mut App| s.on = !s.on))
}

fn main() -> Result<(), String> {
    weft::run("hello", (320.0, 200.0), App { on: false }, view)
}
```

### Features

- `kit`: accessible component kit (`weft::kit`).
- `md`: streaming Markdown, syntax highlighting, and diagrams (`weft::md`).
- `media`: native video/audio playback and recording.
- `full`: enables `kit`, `md`, and `media`.

If you also measure text directly with Weft's text engine, depend on `weft-ui-text = "={{VERSION}}"` (its library target is named `weft_text`).

- Repository: <https://github.com/d41sys/weft>
- Source revision: <https://github.com/d41sys/weft/tree/{{REV}}>
- License: Apache-2.0 (`weft-ui-text` is `Apache-2.0 AND OFL-1.1` for the bundled Inter subset font)
