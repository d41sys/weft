# ui-bench: Weft

The six pages of [`../SPEC.md`](../SPEC.md) (Tern's UI benchmark contract, `SPEC.md` and `bench.ts` are Tern's) as ordinary Weft views over one state. Every string and every frame's state comes from `../shared/data.rs`, included with `#[path]` and byte-identical to Tern's; `shared/data.js` and `shared/bench.css` are Tern's files too, unchanged.

The crate has its own `[workspace]`, so Weft's gate never builds it.

## Build and run

```sh
cd bench/perf/weft
cargo build --release          # thin LTO, opt-level 3, 16 codegen units (SPEC rule 5)
target/release/ui-bench-weft --case list [--frames N] [--idle-ms MS] [--shot PATH]
bun ../bench.ts --frameworks weft --app weft=$PWD/target/release/ui-bench-weft --runs 3
```

`--shot PATH` draws the page as it boots (frame 0) offscreen at 1280×800, scale 1, through Weft's own `--snap` path, and exits.

## Protocol mapping

- `ready`: printed once the state (all strings of the case) is built and before the window opens. `checksum` is `data::checksum(case)`. `nodes` is `null`: Weft builds its element tree in the first frame, so no count exists before it.
- `first_frame`: the first frame was drawn and presented (`FrameStage::Drawn`, from `Runtime::on_frame`: the renderer's present returned). `scale`, `width`, `height` come from the live window (`FrameTick`).
- Frame callback: `Runtime::on_frame`, called once before each frame's view is built (`FrameStage::Before`), so the state it applies is in that frame. The call after `first_frame`'s frame applies frame 0 and prints `start`; each later call applies the next frame; the call after frame N-1 prints `done` and asks for no more frames. A call that repeats a frame the window could not draw applies nothing.
- `wall_ms`, `intervals_ms`: `Instant` at the start of each callback.
- `startup`: after `first_frame` nothing is drawn; a thread sleeps `--idle-ms` and prints `done` (`frames: 0`).
- `grid`'s `final` is `fnv1a` over the 640 cells' texts as the app holds them after the last frame.

## Pacing

By default the app sets `Pacing { vsync: On, unsteered_fps: None, max_fps: None, paced: true }`: Weft's default holds motion that no input steers to 60 frames a second (it is for spinners), which would make every case here 60 fps on a faster display; `None` lets frames follow the display's refresh like Electron's `requestAnimationFrame`.

`--unthrottled` sets `Pacing { vsync: Off, paced: false, .. }`: no vsync, no cap, and the window loop starts the next frame as soon as the last one is submitted (`FrameClock::next_frame` returns at once; `platform/src/frames.rs`). On macOS the compositor still hands drawables back at its own pace: measured on a 120 Hz built-in display, `list-idiomatic` ran at 160 fps unthrottled against 119 throttled, so unthrottled fps there is "as fast as the drawables come", not pure CPU+GPU throughput. Never put the two pacings in one table.

## Window

Content 1280×800 logical px, not resizable, titled `ui-bench weft <case>`, system frame, at the top left of the screen the pointer is on (`WindowPlace::PointerScreenAnchored`). Weft takes the display's scale: 2 on a Retina screen. Geist is registered as the theme's text family.

## Idioms used

- `startup`, `list`, `grid`, `anim`, `text`: plain builders (`col`, `row`, `text`, `rich`); one element tree rebuilt by Weft's view function when the state the frame changed is read by it.
- `list`: all 10,000 rows are children of one scroller. The scroll position is not view state: the callback asks `Act::scroll_to` and says `view_unchanged`, so the view does not run again and only the scroll offset moves.
- `list-idiomatic`: `weft::list` with a 56 px `estimate`: only rows near the view are built.
- `text`: the 360 paragraphs are built once inside `memo`; a frame changes only the width of the container, so every paragraph is wrapped again.
- `grid`: each cell is a `memo` keyed by its index, versioned by how often the frame loop wrote it, so only touched cells are built again.
- `anim`: cards are absolutely positioned boxes at `(0, 0)` moved by `.translate` (paint only; layout does not see it) with `.opacity`; Weft has no per-element layer, so every frame rebuilds and repaints the 1,000 cards.
- Nothing else: no cached pictures, no dirty tracking in the app.
