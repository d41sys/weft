# Security & `unsafe` Seam Inventory

## Memory-Safety Boundary

Every non-host crate in the workspace enforces `#![forbid(unsafe_code)]`:

- `weft-base` (`base/src/lib.rs`)
- `weft-anim` (`anim/src/lib.rs`)
- `weft-edit` (`edit/src/lib.rs`)
- `weft-catalog` (`catalog/src/lib.rs`)
- `weft-gfx` (`gfx/src/lib.rs`)
- `weft` (`core/src/lib.rs`)
- `weft-md` (`md/src/lib.rs`)
- `weft-kit` (`kit/src/lib.rs`)

This invariant is enforced both by the Rust compiler (`#![forbid(unsafe_code)]`) and by the
workspace boundary test (`core/tests/boundary.rs`).

Both host crates (`weft-platform` and `weft-text`) enforce
`#![deny(clippy::undocumented_unsafe_blocks)]`, requiring an explicit `// SAFETY:` justification
for every `unsafe` block and `unsafe impl`.

## Documented `unsafe` Seams

### `weft-platform` (OS & GPU Host FFI)

All Apple bindings are unified on `objc2` 0.6 / `objc2-*` 0.3 / `block2` 0.6.

- `platform/src/count.rs`: `CountingAlloc` implements `GlobalAlloc` by delegating directly to
  `std::alloc::System` while updating relaxed atomic byte counters.
- `platform/src/credentials.rs`: OS keychain / Credential Manager FFI (`Security.framework` on
  macOS, `CredReadW`/`CredWriteW`/`CredDeleteW` on Windows) and `wipe_bytes`/`wipe_string`
  volatile memory zeroization.
- `platform/src/heic.rs`: macOS ImageIO (`CGImageSource` + `CGBitmapContextCreate`) HEIC decode
  seam with pre-decode dimension and pixel-budget enforcement.
- `platform/src/media/{mac,win,web}.rs`: Native media playback/recording seams (`AVFoundation` /
  `CVMetalTextureCache` zero-copy Metal import on macOS, Media Foundation / WASAPI on Windows,
  `Send`/`Sync` single-threaded web wrappers on `wasm32`).
- `platform/src/input/{mac,ios}.rs`: Native IME (`NSTextInputClient` / `UITextInput`) view
  subclasses and responder hooks.
- `platform/src/{chrome_sys,delegate,dock,dragout,drive/mac,files,front,launch,lifetime,locale,menu,notify,panel,power,settings,spell,system}.rs`:
  AppKit / Foundation / UserNotifications / Win32 / UIKit host bridges (window chrome, menus,
  clipboard, drag-out, file dialogs, notifications, accessibility settings, spell checker).
- `platform/src/mobile/{ios,android}.rs`: UIKit and Android JNI host integration.

### `weft-text` (Text Shaping & Rasterization Host FFI)

- `text/src/coretext/{cf,fonts,mod,raster,shape}.rs`: macOS/iOS CoreText and CoreGraphics FFI
  (`CTFont`, `CTTypesetter`, `CTLine`, `CTRun`, `CGBitmapContextCreate`).
- `text/src/portable/fonts.rs`: Read-only `memmap2::Mmap` of system font files and self-referential
  lifetime extension of parsed font faces kept strictly within the owning struct.

## Untrusted Input Hardening

All untrusted parsers and decoders enforce strict byte, nesting depth, and pixel limits:

- **Markdown (`weft-md`)**: input byte budget, nesting depth limit, block count limit, table cell
  limit, math/diagram source limits.
- **SVG (`core/src/icon.rs`)**: byte limit, XML nesting depth limit, disallowed external
  references / entity expansion, bounded raster dimensions.
- **Images (`core/src/image/decode.rs`, `platform/src/heic.rs`)**: compressed byte limit, header
  dimension & pixel budget (`MAX_PIXELS`), output side cap (`MAX_SIDE`), animated total-pixel and
  frame-count limits across PNG, JPEG, GIF, WebP, and HEIC.
- **Clipboard HTML/RTF (`platform/src/clipboard.rs`)**: byte limit (`CLIPBOARD_LIMIT`), output cap,
  and bounded tag/group nesting depth.

## Secret-Field Hygiene (#76)

- `EditBuffer` in `weft-edit` marks secret fields as `secure` and zeroizes the full owned capacity
  of `text`, `undo`, `redo`, and `preedit` via `zeroize` on drop and wipe.
- Secret field values are masked to bullet glyphs in layout/rendering, blocked from copy/cut/drag,
  redacted in AccessKit accessibility trees, `--tree` JSON dumps, and `--trace` output, and never
  written to clipboard history.

## Supply-Chain Policy

- Zero `[patch.crates-io]` overrides in `Cargo.toml`.
- Native release dependency closure kept strictly under 250 crates.
- Enforced by `deny.toml` (`cargo deny check`) and `cargo audit` in CI.
