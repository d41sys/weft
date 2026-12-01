# Putting weft on another system

`core`, `gfx`, `edit`, `md`, `anim` and `base` know no system. Two crates do: `weft-platform` (the window and what surrounds it) and `weft-text` (fonts and text). A test (`core/tests/boundary.rs`) fails when any other crate names `objc2`, `core_text` or `target_os`. Each has one module per system behind `cfg(target_os)`: `weft-text` puts a `Backend` trait in front of its engines (`coretext/`, `portable/`); `weft-platform` keeps macOS in `cfg(target_os = "macos")` modules and the other systems' in `desktop/` and `input/ime.rs`, and a page in `web/` behind `cfg(target_family = "wasm")` (its mapping from the page's events, `browser.rs`, is plain Rust built everywhere, so the tests run on the desktop).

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
| Notifications | `notify::post`, `request_permission`, `on_response` | `Err(Unsupported)`; the badge still works |
| Credentials | `credentials::set/get/delete` (blocking: call off the main thread) | `Err(CredentialError::Unsupported)` |
| Single instance, links and files opened with the app | `instance::acquire`, `launch::on_open`, `claim_scheme` | `Err` that says why; the program runs alone |
| Close request, quit request and its reason | `Scene::close_requested`, `quit_requested(reason)`, `lifetime::on_quit_request` | the window closes; a quit is a `User` quit |
| Sleep and wake | `power::on_power` | returns `false`: no handler |
| Launch at login | `login::set_launch_at_login` | `Err` that says why |
| Dock menu, Window menu | `Scene::dock_menu`, `menu::Entry::Windows` | not shown |
| Materials, title bar, traffic lights | `Scene::materials`, `window_options`, `drag_region_at`, `chrome_sys` | options ignored; the theme colour is drawn |
| Size limits, aspect, remembered place, state | `Scene::limits`, `window_info`, `chrome::load/store` | the window is not limited; the state stays at its default |
| Input method | `Scene::ime_*`, `input` | keys are keys |
| Accessibility | `Scene::a11y_*`, `a11y::Tool` | no tree is built |
| Spelling | `spell` | no speller |
| Fonts | `weft_text::Backend` | the bundled font |
| Menu bar, hot keys, file panels, links, reduced motion | `menu`, `hotkey`, `files`, `system` | see the README |
| Fonts the system has no files for | `Scene::add_font` | the bundled font |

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

## The web

`weft-platform` builds for `wasm32-unknown-unknown`, where `run_scene` draws on a `<canvas>` of the page. The window library's web backend gives the canvas, pointer, wheel and key events and the display scale; the GPU is requested before the loop starts (WebGPU if the page has it, else WebGL2), so `run_scene` returns at once and the scene runs from the page's events. What the host answers there differs from a desktop in these ways:

| Item | On a page |
|---|---|
| Window | one: the page's `<canvas id="weft">` (made to fill the page if there is none); `size` and `window_options` are ignored, and a second window is an `Err` |
| Resize, display scale | the canvas's size in device pixels, and `devicePixelRatio`, from the window library's observers |
| Fonts | no system font files: the bundled font, and the TTF or OTF files the canvas's `data-fonts` names (fetched before the window opens, handed to `Scene::add_font`; `Runtime::register_font` does the same for an app that fetches its own) |
| Input method | a hidden `<textarea>` placed at the caret takes the focus while a text field has it: its composition events become marked text and a commit (`browser::composition_update`, `composition_end`), its `input` events text from a virtual keyboard; keys the input method has (`isComposing`, key code 229) are not keys |
| Clipboard | the page's asynchronous clipboard API, which cannot be asked for an answer at once: the host keeps the last it knows (from a copy, a completed read or a paste event) and refreshes it on a paste chord, which is held back until the read has been answered, so a paste is whole. A read the scene makes at any other time answers with what is known and refreshes in the background; a menu paste may need a second try. A copy is done inside the key event, as the browser demands. Text, HTML and PNG; the person's leave may be asked |
| Files | a file chosen in the chooser or dropped is read into memory (up to 256 MB held) and has the path `/browser-files/<n>/<name>`, which `weft_platform::read_file` opens (and the pictures do); there is no save panel (`save_panel` answers `None` at once) and no file system |
| Pictures | decoded on the thread that asks, when a thread cannot be started |
| Links | `open_url` opens a new tab; a pop-up blocker can stop one that is not made by a key or a click |
| Colour scheme, reduced motion | `prefers-color-scheme` and `prefers-reduced-motion`, watched for changes |
| Tray, badge, hot keys, menu bar, panels, spelling | the answers of Windows and Linux (`Unsupported`, `Err`, no speller) |
| Accessibility | the window library has no adapter for a page, so `web/a11y.rs` carries out what `mirror.rs` (plain Rust, tested natively) makes of each `TreeUpdate`: a container after the canvas, placed over it, that cannot be seen and takes no pointer, holding an element for each node (role and ARIA attributes, name, state, places in px) and two live regions for announcements. It is made when the window opens and filled when a screen reader presses the first button in it (`data-a11y="on"` on the canvas fills it at once, `"off"` leaves it out). A click, a focus or a custom action's button on an element is an `ActionRequest`; a key typed with the page's focus on an element is sent on to the canvas |

Hazards:

| Hazard | What the code does | Guard |
|---|---|---|
| The browser's own paste needs the key event not stopped | a capture listener on the page takes the paste chord before the canvas's handler, which would stop the key | none (needs a browser) |
| A key typed while an input method composes | `DomKey::composing` keeps it from the scene | `browser.rs` tests |
| The canvas is drawn at its device-pixel size, which the observers report after the first frame | the scene is told the size and the scale that came with the window | none |
| WebGL2 has no storage buffers | clip sets and gradient stops are in textures read by `textureLoad` on every GPU API | the gallery's pictures, compared on the desktop GPU |
| A page that loses the focus may find another clipboard | the known clipboard is dropped when the page is blurred | none |
| A panic ends the scene without a trace | a hook writes the message to the console | none |
| A screen reader's focus on an element takes the page's focus from the canvas | the key events of the element are copied to the canvas, and the element's focus is not sent back as a request when the host itself gave it (a flag, set before `focus()`) | `mirror::tests` for the requests; not heard on a real reader |
| A text field's text is read from an element, but the keyboard is in the page's text input | the input is named by the field while the field is focused and hidden from readers otherwise; its content is empty, so the text of the field is read from the field's element | none: a person has to check it with a screen reader |
| The tree is updated for each frame that changes it | `Tree::apply` gives only the operations for what differs: nodes sent unchanged make none, a moved node is moved and not made again | `mirror::tests` |

The gallery is the example: `scripts/build-web.sh` builds it and runs `wasm-bindgen`; `gallery/web/index.html` is the page. For an app of your own, build the `wasm32-unknown-unknown` binary, run `wasm-bindgen --target web --no-typescript`, and load the module from a page that has a `<canvas id="weft">` sized by its style and calls the module's default export. `main` runs when the module is initialised, and `std::env::args` is empty.

Not run: a browser on Windows or Linux, a touch screen, an input method of a real keyboard (composition events were sent by script), a real drag from outside the browser (drag events were sent by script), and WebGPU on any GPU but the one of a Mac.
