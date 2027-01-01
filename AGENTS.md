# weft: agent guide

The full picture of how this repository checks a change, layer by layer, with what is still missing, is in `CODEBASE-FIRST.md`. This file is the part to follow on every change.

## Every change: clean, check, verify, review

1. **Clean first.** Delete the dead code, stale API or outdated pattern in the area you touch before adding to it. A new `#[allow(dead_code)]` needs a `cfg` that says where the code is used (`#[cfg_attr(not(mobile), allow(dead_code))]`); an unconditional one means delete the code.
2. **Check.** While iterating, run only the tests for what you changed, naming the crate and the test (`cargo test -p weft-platform --lib frames`); a name without `-p` still builds more than you need. Run `make check` once, at the end; rerun it only after fixing a failure. It must exit 0. Read the exit code of `make` itself, not of a pipe behind it.
3. **Verify the behaviour.** Run what you changed: a script (`cargo run -p weft-gallery -- --script gallery/scripts/<name>.weft`), a picture (`-- --snap out.png`), or the test for the new case. Look at the picture. A snapshot you regenerated with `WEFT_UPDATE_SNAPSHOTS=1` proves nothing until you have read its diff.
4. **Review the diff** before reporting done: every hunk needed, no leftover debug code, no loosened lint, limit or snapshot. Changes to `unsafe` code, to the decoders of untrusted input (images, SVG, Markdown, clipboard) or to `deny.toml` get a second, independent reviewer.
5. **Merge** with `scripts/land.sh <PR>` from the main checkout, never with `gh pr merge`. It waits for CI, merges, and removes the worktree and the branch, here and on GitHub. When it says the pull request waits for the owner, give the owner its reasons and stop; `--owner-ok` is only for a yes to that pull request. Ask as well when the change can be seen or felt in a way the script does not notice, or publishes something.

A mistake made twice becomes a type, a lint or a test, not another line in this file.

## `make check`

It is the gate the `check` job of CI runs. Narrower targets while iterating:

| Target | Covers |
|---|---|
| `make fmt` | rustfmt |
| `make lint` | clippy `-D warnings`, all targets |
| `make security` | no `[patch.crates-io]`, dependency closure under 250 crates, `cargo deny` (required) |
| `make test-land` | `scripts/land.sh`, on throwaway repositories |
| `make test` | `cargo test --workspace`: unit tests, every script against its snapshots, the design rules on every page of the gallery (`gallery/src/looks.rs`), how each page answers the pointer and folds, frame by frame (`gallery/src/feel.rs`), mutated-corpus smoke tests |
| `make portable` | the scripts on the portable text engine, against the trees in `portable/` (`WEFT_UPDATE_SNAPSHOTS=1 make portable` writes them again) |
| `make smoke` | the `hello` example runs its script |

`make web` is the gate of the web job of CI and not a part of `make check`: clippy for wasm, a debug build, and every page of the gallery opened in headless Chrome with nothing in the console. Run it for a change to the web's code or to a shader; it needs the tools `scripts/build-web.sh` names, Node and Chrome.

`make fuzz` runs the fuzz targets and is not a part of `make check` either: the `fuzz` workflow runs it every week. Run it for a change to a decoder of untrusted input; `fuzz/README.md` says what it needs and what to do when a target fails.

A new gate goes in the `Makefile`, never only in `.github/workflows/ci.yml`. CI runs both on macOS only: a change under `platform/` or `text/` for Linux, iOS or Android is checked by nothing, here or there, so build it for that target yourself and say so in the pull request.

## Layout

The crate table and dependency diagram are at the top of `README.md`. Dependencies point down: `weft-base` depends on no other crate of the workspace, and nothing below `weft` depends on `weft-kit`, `weft-md` or an app.

## Rules

- The `// SAFETY:` comment of an `unsafe` block says why it is sound; that there is one, clippy checks.
- Untrusted input (pictures, SVG, Markdown, clipboard HTML and RTF) is bounded before it is decoded, and has a fuzz target in `fuzz/`. A new decoder gets both.
- No `[patch.crates-io]` and no new dependency that takes the closure to 250 crates; `scripts/check-security.sh` refuses both.
- Library code reads development variables (`WEFT_*`) only through `weft_base::dev::var`, so a release build ignores them.
- `docs/` and `.overnight/` are local notes. They may be stale; the code and tests are the source of truth.
