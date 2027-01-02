# weft

A GPU-rendered Rust UI engine for macOS, Linux (X11 and Wayland), the web, Android, and iOS. Screens are Rust functions from application state to an element tree styled by theme tokens.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/gallery-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/gallery-light.png">
    <img alt="Weft Kit Gallery showing the DashboardBlock component in light and dark themes" src="docs/assets/gallery-light.png" width="100%">
  </picture>
</p>

<p align="center">
  <em><code>weft-gallery</code> — 591 token-styled components rendered on wgpu (<code>cargo run -p weft-gallery</code>).</em>
</p>

## Architecture

Dependencies point strictly downward from apps and the `weft` facade to `weft-base`. See [docs/architecture.md](docs/architecture.md) for the full crate breakdown and Cargo feature matrix.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/architecture-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/architecture-light.svg">
    <img alt="Weft workspace crate architecture" src="docs/assets/architecture-light.svg" width="100%">
  </picture>
</p>

| Crate | Role |
|---|---|
| `weft` | Single-crate facade re-exporting `weft-core` plus optional `kit`, `md`, and `media` features |
| `weft-kit` | 591 token-styled form controls, charts, data views (`Table`, `Tree`, `Diff`), overlays, and shell components |
| `weft-md` | Incremental Markdown renderer with syntax highlighting (49 languages), TeX math, tables, and Mermaid diagrams |
| `weft-core` | Elements, flex and grid layout, runtime, input, focus, theme tokens, motion, accessibility, and script runner |
| `weft-platform` | Windowing (`winit`), `wgpu` surfaces, offscreen pictures, IME, clipboard, file panels, drag and drop, and media |
| `weft-gfx` | `wgpu` renderer (Metal, Vulkan, WebGPU, WebGL2): SDF shapes, shadows, gradients, glyph atlas, layers, blur, damage rects |
| `weft-text` | Shaping, bidi, line breaking, and glyph rasterisation (CoreText on macOS/iOS, portable Rust engine elsewhere) |
| `weft-anim` / `weft-edit` / `weft-catalog` | Spring/easing motion, pure text editing model, and JSON message catalogs |
| `weft-base` | Shared leaf value types (geometry, colour, transforms, filters) and debug-only dev env vars |
| `weft-chat` | A chat with an AI agent on this computer, over the Agent Client Protocol (`omp acp`), built from `AgentChat` of the kit |
| `weft-cli` / `weft-gallery` / `weft-mobile` | Developer CLI (`weft`), the gallery (every kit component and engine feature, with `.weft` scripts), and mobile sample app |

## Quick start

Run the gallery or headless script verification directly from the workspace:

```sh
cargo run -p weft-gallery                                           # the gallery: 591 components and the engine
cargo run -p weft-gallery -- --snap out.png --size 1100x760         # headless PNG render (add --dark)
cargo run -p weft-gallery -- --script gallery/scripts/engine-layout.weft # run a script without a window
cargo run -p weft-chat                                              # chat with Claude through omp, which has to be installed
cargo test --workspace                                              # unit tests and script snapshots
scripts/build-web.sh                                                # build gallery for WebGPU / WebGL2
```

On the web, `#<id>` after the gallery's address opens the page of a component, so it can be linked to: `index.html#metric-card`.

A minimal Weft app is a state struct and a view function:

```rust
use weft::{Cx, El, col, text};

struct Counter(u32);

fn view(s: &Counter, _: &Cx) -> El<Counter> {
    col()
        .pad(16.0)
        .child(text(format!("{} presses", s.0)))
        .child(text("press me").key("press").on_press(|s: &mut Counter| s.0 += 1))
}

fn main() -> Result<(), String> {
    weft::run("counter", (320.0, 200.0), Counter(0), view)
}
```

See [examples/hello/src/main.rs](examples/hello/src/main.rs) for a runnable spring-animated switch example (`cargo run -p weft-hello`).

## Capabilities

- **Layout and virtualisation** — flex, CSS-style grid, wrapping rows, sticky headers, smooth streaming height easing, and virtualised `list` views for tens of thousands of rows ([docs/guide.md](docs/guide.md#layout-scrolling-and-virtualised-lists)).
- **Text, editing, and Markdown** — multi-run `rich` text, cross-element selection and find, IME composition, spell checking, structured `Mark`s, and incremental `weft-md` streaming ([docs/guide.md](docs/guide.md#rich-text-selection-and-find)).
- **Component kit** — `weft-kit` ships accessible buttons, inputs, forms, popovers, tabs, `Composer`/`Suggest`, `Table`, `Tree`/`FileTree`, `Diff`, charts, and layout blocks ([docs/guide.md](docs/guide.md#components-weft-kit)).
- **Accessibility and RTL** — native AccessKit trees, hidden ARIA mirror on the web, logical RTL layout, Unicode bidi, and locale-aware plurals/formatting ([docs/guide.md](docs/guide.md#accessibility)).
- **Headless testing and profiling** — deterministic `.weft` scripts, PNG/tree snapshots, `--trace` frame and GPU timing reports, performance `budget` assertions, `--film` captures, and live `--theme` hot reload ([docs/tooling.md](docs/tooling.md)).
- **Cross-platform host integration** — multi-window, clipboard, file panels, typed drag and drop, notifications, video/audio, and OS credential stores ([docs/platforms.md](docs/platforms.md)).

## Documentation

| Document | Contents |
|---|---|
| [docs/guide.md](docs/guide.md) | App developer guide: state, layout, styling, text fields, Markdown, `weft-kit`, overlays, a11y, RTL, and system APIs |
| [docs/architecture.md](docs/architecture.md) | Crate graph, responsibilities, facade features, and GPU layer memory lifecycle |
| [docs/tooling.md](docs/tooling.md) | Running galleries, `.weft` scripts, snapshots, `WEFT_*` dev vars, `--trace`, `--film`, live tokens, and release bundles |
| [docs/platforms.md](docs/platforms.md) | Platform feature matrix (macOS, Linux, Web, Android, iOS) and screen-reader verification checklist |
| [PORTING.md](PORTING.md) | Platform hazards, web hosting, and bring-up checklists |
| [ROADMAP.md](ROADMAP.md) | Current phase and planned milestones |
| [BENCHMARKS.md](BENCHMARKS.md) | Performance benchmarks and methodology |
| [SECURITY.md](SECURITY.md) | Security policy and decoder/dependency bounds |
| [CODEBASE-FIRST.md](CODEBASE-FIRST.md) | Layer-by-layer verification guide |

## Status

Early ([ROADMAP.md](ROADMAP.md), phase 0). macOS is the reference host; Android, iOS, and live Linux desktop sessions still have platform paths that have only been compiled and tested headlessly ([docs/platforms.md](docs/platforms.md#verification-status-notes)).

## License

Apache-2.0. See [LICENSE](LICENSE).
