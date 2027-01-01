# Weft Fuzzing Harnesses

Standalone `cargo-fuzz` (`libfuzzer-sys`) targets covering every untrusted input boundary in Weft:

| Target | Entrypoint | Guards |
|---|---|---|
| `markdown` | `weft_md::Markdown::push_str` + `weft_md::to_html` | Nesting depth, byte bounds, math/diagram/table limits |
| `images` | `weft_core::Picture::validate_bytes` | PNG/JPEG/GIF/WebP/HEIC dimension, pixel, frame, and memory bombs |
| `svg` | `weft_core::Icon::from_svg` + `rasterize` | XML entity expansion, `<use>` exponential bombs, nesting depth, viewBox bounds, how far out and how large shapes are |
| `clipboard` | `weft_platform::html_to_text` + `rtf_to_text` | Unbounded HTML/RTF clipboard payloads, deep nesting, malformed escapes |

## Running

```sh
make fuzz                   # every target, 60 s each
make fuzz FUZZ_SECONDS=600
```

It needs `cargo install cargo-fuzz` and the nightly toolchain that `scripts/fuzz.sh` names. The script starts from real files of this repository and builds with the versions of the root `Cargo.lock`. The `fuzz` workflow runs it every Monday, ten minutes a target, and can be started by hand. It keeps its corpus from run to run, and uploads what broke a target as `fuzz-artifacts`.

## When a target fails

1. The input is in `fuzz/artifacts/<target>/`. Run it alone: `cargo +<nightly> fuzz run <target> <file>`, and make it smaller with `fuzz tmin`.
2. Bound the input before it is decoded, and add the small input to the tests of the decoder.
3. Fuzz that target again, longer: one fault hides the next.

Mutated inputs for all four boundaries also run on every `cargo test --workspace`: `core/tests/decoder_props.rs`, `core/tests/integration/security.rs`, `md/tests/decoder_props.rs`, `md/tests/integration/adversarial.rs` and `platform/tests/clipboard_props.rs`.
