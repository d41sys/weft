# Putting weft on another system

`core`, `gfx`, `edit`, `md`, `anim` and `base` know no system. Two crates do: `weft-platform` (the window and what surrounds it) and `weft-text` (fonts and text). A test (`core/tests/boundary.rs`) fails when any other crate names `objc2`, `core_text` or `target_os`. Each has one module per system behind `cfg(target_os)`: `weft-text` puts a `Backend` trait in front of its engines (`coretext/`, `portable/`); `weft-platform` keeps macOS in `cfg(target_os = "macos")` modules and the other systems' in `desktop/` and `input/ime.rs`.

## What a host answers

Each item is a call on `Scene` or a function of `weft-platform`; a system that has no answer returns nothing or an `Err` that says so, and the support table in the README says which do.

| Item | Where | If the system has none |
|---|---|---|
| Window and frame | `Scene::window_options`, `panel::prepare` | options are ignored |
| Resize | `Scene::resize`, `Surf::resize` | |
| Display scale change | `Scene::resize` (scale), `ScaleFactorChanged` | |
| Clipboard | `system::clipboard_read/write` | empty item |
| Drag | `Scene::files_dropped`, `files_left`, `files::pointer_in` | `None`: the last known place |
| Tray | `menu::Tray`, `dock::StatusItem` | not shown |
| Notifications | not in `weft-platform` yet | |
| Credentials | not in `weft-platform` yet | |
| Input method | `Scene::ime_*`, `input` | keys are keys |
| Accessibility | `Scene::a11y_*`, `a11y::Tool` | no tree is built |
| Spelling | `spell` | no speller |
| Fonts | `weft_text::Backend` | the bundled font |
| Menu bar, hot keys, file panels, links, reduced motion | `menu`, `hotkey`, `files`, `system` | see the README |

## Scripts a host runs

`core/scripts/host/*.weft`, run by `core/tests/host.rs` on every system: a resize during an animation, a scale change, a dead key followed by a space, a composition ended by Enter, an idle window drawing no frames. Each says in its comments which events of a host become which lines. They run against the runtime, so they check what the runtime does with what a host sends; that a host sends it is for the host's author to check against each script.

## Hazards seen on Windows and Linux hosts

| Hazard | What the code does | Guard |
|---|---|---|
| Live resize (Windows runs its own loop while an edge is held) | `Resized` draws at once, in the event | `host.rs` `a_resize_during_an_animation`; the held loop itself is not tested |
| Caption theming | `sync_appearance` sets the window theme from the scene | none |
| Fractional scale (125 %, 150 %; Wayland) | scale is an `f32`, sizes stay logical | `host.rs` `a_change_of_scale` |
| Portal prompts (a dialog that waits on another process) | dialogs run on a thread of their own; `done` is called from it | none |
| Fallback fonts | per-script faces by a family list, then a whole-database scan, then the bundled font | `weft-text` portable tests (`unknown_families_fall_through…`); `rich.rs` `mixed_scripts_…` with system fonts in CI |
| Right-to-left text and caret movement | CoreText takes the paragraph's base direction from a paragraph style; the portable engine forces the bidi base level; carets move by `move_visual` on the layout's lines | `text/tests/direction.rs`; `core/tests/direction.rs`; `gallery/scripts/rtl.weft` (pictures on CoreText only, trees on both) |
| Double decorations (the compositor and the app both draw a frame) | `borderless` sets `with_decorations(false)`; the app draws its own | none |
| AltGr arrives as Control and Alt | `key_event` treats Control+Alt with a typed character as text | none (needs a winit event) |
| A dead key followed by a space | winit gives the accent as the key after it | `host.rs` `a_dead_key_and_a_space` |
| An input method that ends a composition with Enter | the host drops keys the method took (`Process`) | `host.rs` `a_composition_ended_by_enter` |

None of the Windows and Linux paths has been run on a real session by the author of this note; the guards above are headless.
