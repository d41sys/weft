# Weft Fuzzing Harnesses

Standalone `cargo-fuzz` (`libfuzzer-sys`) targets covering every untrusted input boundary in Weft:

| Target | Entrypoint | Guards |
|---|---|---|
| `markdown` | `weft_md::Markdown::push_str` + `weft_md::to_html` | Nesting depth, byte bounds, math/diagram/table limits |
| `images` | `weft_core::Picture::validate_bytes` | PNG/JPEG/GIF/WebP/HEIC dimension, pixel, frame, and memory bombs |
| `svg` | `weft_core::Icon::from_svg` + `rasterize` | XML entity expansion, `<use>` exponential bombs, nesting depth, viewBox bounds |
| `clipboard` | `weft_platform::html_to_text` + `rtf_to_text` | Unbounded HTML/RTF clipboard payloads, deep nesting, malformed escapes |

## Running

```sh
cargo +nightly fuzz run markdown -- -max_total_time=60
cargo +nightly fuzz run images -- -max_total_time=60
cargo +nightly fuzz run svg -- -max_total_time=60
cargo +nightly fuzz run clipboard -- -max_total_time=60
```

Deterministic mutated corpus smoke tests covering all four boundaries also run automatically on every `cargo test --workspace` (see `core/tests/security.rs` and `md/tests/adversarial.rs`).
