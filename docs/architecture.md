# Architecture

Weft is organized as a strict downward dependency graph: `weft-base` depends on no other workspace crate, and nothing below `weft-core` depends on `weft-kit`, `weft-md`, or an application.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/architecture-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/architecture-light.svg">
  <img alt="Weft workspace crate architecture" src="assets/architecture-light.svg" width="100%">
</picture>

## Workspace crates

### Library crates

| Crate | Path | Role |
|---|---|---|
| `weft` | `weft/` | Single-crate facade re-exporting `weft-core`, with optional `kit`, `md`, `media`, and `full` Cargo features. |
| `weft-kit` | `kit/` | 334+ UI components, form controls, data views (`Table`, `Tree`, `Diff`), charts, overlays, and shell parts over core primitives, styled only by theme tokens. |
| `weft-md` | `md/` | Incremental Markdown to elements: finished blocks are cached via `memo`, open blocks are repaired live, with syntax highlighting for 49 languages, TeX math, tables, and Mermaid flowcharts/sequence diagrams. |
| `weft-core` | `core/` | Elements, flex and grid layout, input handling, focus management, theme tokens, motion, accessibility tree, and headless script runner. |
| `weft-platform` | `platform/` | Native host integration: `winit` windows, `wgpu` surfaces, offscreen picture rendering, clipboard, file dialogs, IME, drag and drop, notifications, credentials, and media. |
| `weft-gfx` | `gfx/` | `DisplayList` to pixels on `wgpu` (Metal, DX12, Vulkan, WebGPU, WebGL2): SDF shapes, shadows, gradients, glyph atlas, offscreen layers, filters, backdrop blur, and damage-rect redraws. |
| `weft-text` | `text/` | Fonts, shaping, bidi, line breaking, and glyph rasterisation: CoreText on macOS/iOS, or a portable Rust stack (`fontdb`, `rustybuzz`, `swash`, `unicode-bidi`, `unicode-linebreak`) elsewhere and under the `portable` feature. |
| `weft-anim` | `anim/` | Timing functions and spring physics. |
| `weft-edit` | `edit/` | Pure text editing model: caret, selection, grapheme/word navigation, undo/redo history, and IME composition state. |
| `weft-catalog` | `catalog/` | JSON message catalogs: runtime lookup, pluralisation, and build-time key checking. |
| `weft-base` | `base/` | Shared leaf value types (geometry, colour, transforms, filters) and `weft_base::dev::var` for debug-only environment variables. |

### Applications and developer tools

| Crate | Path | Role |
|---|---|---|
| `weft-cli` | `cli/` | Developer CLI (`weft` binary) for project scaffolding and checks (`new`, `dev`, `snap`, `check`). |
| `weft-gallery` | `gallery/` | The gallery: a page for each kit component and, in its Engine group, for each core capability, with their `.weft` scripts. |
| `weft-mobile` | `mobile/` | Mobile sample covering safe areas, soft keyboard insets, touch gestures, back button, and share sheet. |
| `weft-hello` | `examples/hello/` | Minimal sub-50-line app with a spring-animated switch and `--snap`/`--tree` support. |

## Facade Cargo features

Applications normally depend on the `weft` facade crate (staged as `weft-ui` for crates.io):

| Feature | Enables |
|---|---|
| *(default)* | `weft-core` (elements, layout, runtime, themes, scripts) |
| `kit` | `weft-kit` component library |
| `md` | `weft-md` streaming Markdown renderer |
| `media` | `weft-core/media` (video, sound, microphone recording) |
| `full` | `kit`, `md`, and `media` |

## GPU memory and idle release

A window that has drawn nothing for two seconds releases the intermediate layer textures kept for active frames and recreates them when a layer next draws. The event loop schedules a single wake timer rather than polling. Inspect live GPU allocations with `Renderer::usage()` or `--trace` (see [Tooling](tooling.md)).

## Further reading

- [App Developer Guide](guide.md) — APIs for state, layout, text, Markdown, kit components, and system integration
- [Tooling and Testing](tooling.md) — scripts, snapshots, frame traces, live tokens, and release bundles
- [Platform Support Matrix](platforms.md) and [PORTING.md](../PORTING.md) — per-OS behavior and porting notes
