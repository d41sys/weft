# Tooling and Testing

How to run Weft apps headlessly, verify UI with scripts and snapshots, trace frame timings, iterate with live theme tokens, and package release bundles.

## Running the gallery and examples

```sh
cargo run -p weft-gallery                                         # open the gallery: 334 components and the engine
cargo run -p weft-gallery -- --page dashboard-block               # open on a specific component page
cargo run -p weft-gallery -- --snap out.png --size 1100x760       # render PNG headlessly (add --dark)
cargo run -p weft-gallery -- --tree                               # dump element tree as JSON
cargo run -p weft-gallery -- --script gallery/scripts/engine-layout.weft # run a script headlessly
cargo test --workspace                                            # run unit tests and script snapshots
scripts/build-web.sh                                              # build gallery for WebGPU / WebGL2
```

`scripts/build-web.sh` outputs a static site under `target/web/gallery` (or `$CARGO_TARGET_DIR/web/gallery` when set). Serve it with any static file server, for example:

```sh
python3 -m http.server -d target/web/gallery
```

Web builds require `rustup target add wasm32-unknown-unknown` and the `wasm-bindgen` CLI version printed by the script when missing. For hosting your own web app, see [PORTING.md](../PORTING.md#the-web).

## Scripts and snapshots

A `.weft` script is a line-oriented sequence of test steps (`press`, `key`, `type`, `tick`, `settle`, `expect`, `snapshot`, and more); the first failing step exits with its file path and line number. The full command list lives in `weft`'s `script` module.

- Prefix a script line with `coretext:` or `portable:` to run it only on that text engine.
- `WEFT_UPDATE_SNAPSHOTS=1` updates expected snapshots instead of comparing against them.
- `WEFT_NO_GPU=1` skips GPU rendering and checks element trees only.
- `WEFT_FONTS=bundled` forces all text to use the font bundled in `weft-text`, producing deterministic layout across machines (used for `tests/snapshots/portable` and Linux/Windows CI).

### System settings in scripts

Scripts can simulate live OS accessibility and appearance settings:

- `accent #rrggbb` (or `accent off`)
- `contrast on|off`
- `transparency on|off`
- `text-scale <N>`

See `gallery/scripts/engine-settings.weft` and the gallery's System settings page for examples.

## Development environment variables

`WEFT_FONTS`, `WEFT_UPDATE_SNAPSHOTS`, `WEFT_NO_GPU`, `WEFT_FRAME_TRACE`, `WEFT_VSYNC`, `WEFT_FRAME_CAP`, `WEFT_MAX_FPS`, `WEFT_SELF_DRIVE`, and `WEFT_SELF_DRIVE_OUT` steer debug builds and are ignored in release builds.

Library code reads them exclusively through `weft_base::dev::var`, which returns `None` unless `debug_assertions` is active or the `weft-base/dev-env` feature is explicitly enabled:

```sh
cargo test --release --workspace --features weft-base/dev-env
```

## Frame tracing

Pass `--trace out.json` to any app launched via `Args::launch` to write a JSON report containing `frames`, `frames_total`, and `memory`:

```sh
cargo run -p weft-gallery -- --trace frames.json --script gallery/scripts/engine-settings.weft
```

Each frame record includes:

- Frame index, `total_ms`, and per-phase timings (`advance`, `view`, `rows`, `place`, `solve`, `collect`, `paint`, etc.).
- Work counters (`views`, `layouts`, `texts_shaped`, `rows_built`, `lists_built`).
- `why` the frame drew (`start`, `state`, `input`, `motion`, `resize`, `settings`, `tokens`, `pictures`, `events`).
- `awake` reasons keeping the loop active (`motion`, `placing`, `blink`, `autoscroll`, `glide`, `pictures`, `pending`; empty when sleeping).
- `at_ms` (when the window had drawn the frame, from the start of the record: the steps between frames show the ones that were missed; `null` in headless runs).
- `draw_ms` (window thread present time; `null` in headless runs), `wait_ms` (how much of it went to waiting for the display to hand over a picture to draw on) and `gpu_ms` (GPU timestamp span from first render pass to final blit; `null` when unavailable).
- `input_ms` (from the first input the frame shows to the frame being given to the display; `null` when no input changed it). On macOS it starts at the system's time of the event, elsewhere when the window hears of it. `scripts/key-smoke.sh typing` types into a real window and prints the median and the slowest.

The `memory` section breaks down bytes held by owner: `text` layouts, decoded `pictures` (plus `gpu_bytes` after a window draws), `elements`, glyph `atlas`, offscreen `layers`, vertex/uniform `buffers`, and `heap` (when `weft::CountingAlloc` is installed as `#[global_allocator]`, as in `weft-gallery`).

For streaming JSON-lines output without `--trace`, set `WEFT_FRAME_TRACE=1` (stderr) or a file path in debug builds. Programmatic APIs: `Runtime::trace_frames(sink)`, `Runtime::trace_document(sink)`, `finish_trace()`, and `Runtime::memory()`.

## Frame budgets and step films

- **Budgets:** `budget <ms>` inside a `.weft` script fails any step whose frame exceeds the threshold and reports the slowest phase (for example, `solve`). Lift it with `budget off`. Because timings depend on host speed, use budgets on machines with known performance (such as CI).
- **Films:** `--film out/` with `--script` saves a PNG after each step (`0001-press-switch.png`, …). Passing a path ending in `.png` or `.apng` writes a single animated PNG at 700 ms per step. Requires GPU rendering (cannot be combined with `WEFT_NO_GPU=1`).

## Element inspector

In a debug build, Command+Option+I (Ctrl+Alt+I off macOS) turns the inspector on and off in any window. `Runtime::set_inspecting(true)` and the script step `inspect on` do the same.

- The element under the pointer is outlined, with its padding tinted.
- The panel gives its role, key, size, padding and gap, the line of the source that made it, the line that put it in its parent (for a kit component, the app's line), and the elements around it.
- Arrow Up and Down go to the element around it and back.
- A press copies the app's line (`path:line`) and does not reach the element.
- Escape turns it off.

A release build records no source lines and does not answer the chord.

## Hot reload of views

The feature `hot-reload` lets a running debug build take new code as it is saved, and keep its state. It uses [Subsecond](https://crates.io/crates/subsecond) and its command line tool:

```sh
cargo binstall dioxus-cli
dx serve --hot-patch --platform desktop --features hot-reload
```

Run it in the folder of the app. The app's `Cargo.toml` passes the feature on, as the gallery's does:

```toml
[features]
hot-reload = ["weft/hot-reload"]
```

- Every window's view runs again after a save, `memo` parts too.
- Only the crate that has `main.rs` is patched. A change in a library, and in the kit, needs a restart.
- Restart after a change to the fields of a type the running state holds: the new code reads the old bytes with the new layout, which can crash.
- Startup code (`main`, the setup closure) does not run again.
- For a colour or a size alone, a watched theme file (below) is quicker and works in any debug build.

The feature is for development. It is off by default and adds about 50 crates.

## Live theme tokens

Pass `--theme look.theme` to override theme tokens at runtime (or use the `theme-file <path>` script step):

```ini
colors.accent = #7c3aed
spacing.s3 = 14
text.md.size = 16
radii.medium = 8

[light]
colors.page = #f4f4f6

[dark]
colors.page = #09090b

[tune]
card.w = 320
```

- In debug builds, saving the file hot-reloads tokens without restarting; syntax errors report their line number and leave the active theme unchanged. Release builds read the file once.
- Views read custom `[tune]` values via `cx.tune("card.w", 320.0)` and `cx.tune_color("card.fill", Color::WHITE)` (only views that read a tune key re-run when it changes).
- File tokens override the app theme and system accent; OS contrast and text-scale preferences still apply on top.

## Release bundles

Release packaging scripts output deliverables to `dist/`:

| Target | Script | Output | Signing and notes |
|---|---|---|---|
| macOS | `scripts/bundle-macos.sh` | `Weft Gallery.app` + `.zip` | Ad-hoc signed by default. Set `WEFT_SIGN_IDENTITY="Developer ID Application: Name (TEAMID)"` for hardened runtime signing and `WEFT_NOTARY_PROFILE=<keychain profile>` (configured with `xcrun notarytool store-credentials`) to notarize and staple. |
| Windows | `scripts/bundle-windows.ps1` | `weft-gallery-<version>-windows-x64.zip` | Embeds icon and DPI/long-path manifest via `gallery/build.rs`. Set `WEFT_SIGN_PFX` and `WEFT_SIGN_PASSWORD` to sign with `signtool`. |
| Linux | `scripts/bundle-linux.sh` | `.tar.gz` (+ AppImage if `appimagetool` is on `PATH`) | Includes `.desktop` entry (`dev.weft.gallery`), icon, and `install.sh`. |
| Web | `scripts/bundle-web.sh` | Static site folder | Same prerequisites as `scripts/build-web.sh`. |

Each bundle script builds with `--release --locked` and runs a smoke script with `WEFT_FRAME_TRACE` set, failing if a release binary emits a trace. Icons live in `gallery/assets/icon` (generated by `scripts/make-icon.py`).

## Publishing crates

To stage, dry-run, or publish the `weft-ui` crate set to crates.io, see [scripts/publish-crates-readme.md](../scripts/publish-crates-readme.md) and `scripts/publish-crates.sh`.
