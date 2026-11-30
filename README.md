# weft

A small engine that draws a native macOS app on the GPU. A screen is Rust code: a function from the app's state to a tree of elements, styled by the tokens of a theme.

```mermaid
flowchart TB
  APP["App (gallery)"] --> PF["weft-platform<br/>winit window · Metal surface · AppKit blur/titlebar/pasteboard · AccessKit"]
  PF --> UI["weft-ui<br/>DOM · style resolve · Taffy layout + inline text · paint · events · forms · animations · a11y"]
  PF --> HN["weft-harness<br/>scripted input, screenshots, queries"]
  PF --> DT["weft-devtools<br/>inspector window"]
  UI --> ST["weft-style<br/>CSS parse (cssparser) · selectors · cascade · @layer/@media/@keyframes/@font-face"]
  UI --> TX["weft-text<br/>CoreText fonts, shaping, line breaking, glyph raster"]
  UI --> GX["weft-gfx<br/>wgpu renderer: SDF shapes, shadows, gradients, glyph atlas, layers, filters, backdrop blur, damage"]
  UI --> AN["weft-anim · weft-edit<br/>easing, springs · text editing model"]
  ST & TX & GX & AN --> BS["weft-base<br/>geometry, colour, transform, filter, easing"]
```

| Crate | Role |
|---|---|
| `weft-base` | Shared value types |
| `weft-style` | CSS sheets → `ComputedStyle` per element. Extensions: `spring(response damping)` easing, `app-region: drag \| no-drag` |
| `weft-text` | Fonts and text through CoreText |
| `weft-gfx` | `DisplayList` → pixels with wgpu (Metal); redraws only the changed region |
| `weft-anim` | CSS timing functions and springs |
| `weft-edit` | Caret, selection, undo and IME model for inputs |
| `weft-ui` | The document: element tree, layout, paint, events |
| `weft-harness` | Text commands that drive an app (`click`, `type`, `shot`, `expect`, …) |
| `weft-devtools` | Inspector: Elements, Styles, Layers, Performance, Sheets, Accessibility |
| `weft-platform` | Runs an `App` in a window, headless, or with a control socket |
| `weft-gallery` | Demo of every feature |

## Run

```sh
cargo run -p weft-gallery                                   # window
WEFT_DEVTOOLS=1 cargo run -p weft-gallery                   # with the inspector (also Cmd+Option+I)
WEFT_HEADLESS=1 WEFT_SCRIPT=gallery/scripts/smoke.weft cargo run -p weft-gallery   # no window
WEFT_CONTROL=/tmp/weft.sock cargo run -p weft-gallery       # then: echo tree | nc -U /tmp/weft.sock
```

Harness commands are listed by `help` and in `weft-harness/src/lib.rs` (`COMMANDS`).

## Writing an app

Implement `weft_platform::App`: build the document in `init` (`Ui::append_html`, `Ui::add_sheet`), react to `UiEvent`s in `event`, and update nodes in place (`set_text`, `set_class`, `set_attr`, `set_var`). An element with `data-action="x"`, or inside one, emits `UiEvent::Action { action: "x" }` when clicked or activated with Enter/Space. Areas with `app-region: drag` move the window; controls inside them need `app-region: no-drag`.

## Status

Early, and changing its front: weft began as an engine that read markup and stylesheets, which is what the crates and the gallery below still are. That front is being replaced by elements built in code ([ROADMAP.md](ROADMAP.md), phase 0); the drawing, text, editing, motion, window and script crates stay.

## Licence

Apache-2.0. See [LICENSE](LICENSE).
