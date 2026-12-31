# Codebase-first: weft

How this repository keeps a change correct without relying on whoever (or whatever) wrote it. Seven layers, strongest first. A rule belongs in the highest layer that can enforce it: something a type, a lint or a test can check does not belong in prose.

`AGENTS.md` is the short form an agent reads before every change. This file is the full picture: what each layer is made of here, how to run it, and what is still missing.

## The gate

```sh
make check
```

It runs `fmt`, `lint`, `security`, `test-land`, `test`, `portable` and `smoke`, in that order, and is what the `check` job of CI runs. Read the exit code of `make` itself (`make check > log 2>&1; echo $?`), not of a pipe behind it.

`make check` proves a change on macOS with CoreText and Metal. The `web` job of CI, on macOS too, runs `make web`: clippy for wasm, a debug build of the gallery, and every page of it opened in headless Chrome (`scripts/check-web.mjs`), which fails on a page that does not come up and on a warning or an error in the console. It does not look at the pictures, and WebGL2 is not run. Nothing checks Linux, Windows, iOS or Android: the code for them and the bundle scripts, but for the macOS one, are unverified until those jobs come back. Only the text engine they share is compared, on the Mac: `make portable` runs the scripts on it (see [Snapshots](#snapshots)).

## The seven layers

| # | Layer | What it is in weft | Enforced by |
|---|---|---|---|
| 1 | Codebase shape | 15 crates whose dependencies point down from the apps to `weft-base`; no dead code; no unconditional `#[allow(dead_code)]` | clippy `dead_code` under `-D warnings`; the crate table and diagram in `README.md` |
| 2 | Static analysis | rustfmt; clippy on every target with warnings as errors; toolchain pinned to 1.92.0 in `rust-toolchain.toml` | `make fmt`, `make lint` |
| 3 | Testing | Unit tests; scripts (`*.weft`) that drive each page and compare a tree and a picture with a golden, and the tree again on the portable text engine; mutated-corpus smoke tests of the decoders | `make test`, `make portable` |
| 4 | Formal methods | Four fuzz targets in `fuzz/` for the decoders of untrusted input: Markdown, pictures, SVG, clipboard | Run by hand on nightly; not in `make check` or CI |
| 5 | Runtime | `// SAFETY:` on every `unsafe` block; untrusted input bounded before it is decoded; `WEFT_*` development variables read only through `weft_base::dev::var`, so a release build ignores them | Review; `scripts/check-security.sh` for the dependency rules |
| 6 | Feedback loop | One command at the root; CI calls the same command; `Cargo.lock` committed and `--locked` everywhere; `cargo deny` for advisories, bans, licences and sources | `make check`, `make web`, `.github/workflows/ci.yml`, `deny.toml` |
| 7 | Agent judgment | `AGENTS.md`: the procedure, the targets, the rules a machine cannot check yet | Review of the diff |

## Every change: clean, check, verify, review

1. **Clean first.** Delete the dead code, stale API or outdated pattern in the area you touch before adding to it. Do not hide it with `allow`.
2. **Check.** `make check` exits 0.
3. **Verify the behaviour.** Run what you changed and look at it: a script (`cargo run -p weft-gallery -- --script gallery/scripts/<name>.weft`), a picture (`-- --snap out.png`), or the test for the new case. Old tests passing says nothing about new behaviour.
4. **Review the diff.** Every hunk is needed; no debug code; no loosened lint, limit or snapshot. Changes to `unsafe` code, to a decoder of untrusted input or to `deny.toml` get a second, independent reviewer.
5. **A mistake made twice is promoted**, in this order: architecture, type, lint (with an error that names the fix), test, and only then a line in `AGENTS.md`.

## Who decides on a merge

`main` takes only a pull request whose `check` and `web` jobs are green. `scripts/land.sh` merges it, and says first whether it may without the owner:

| Merged when CI is green | Waits for the owner |
|---|---|
| Documents, tests, and up to 200 changed lines of source that none of the kinds on the right are in | What can look or move differently; dependencies and manifests; the gate and the rules; `unsafe`; the reading of untrusted input; code that deletes files; fewer or ignored tests; a longer change |

What counts as each is in the lists at the top of the script. It cannot see everything: a change it lets through that can be seen or felt goes to the owner too.

## Snapshots

A script's `snapshot` line compares the tree of elements (text, one line per element) and the picture with the goldens in `tests/snapshots`. When one differs, the run writes `<name>.actual.tree` and `<name>.actual.png` next to the golden; both are ignored by git.

Regenerating a golden records whatever the code does now, right or wrong. So:

1. **Find the cause first.** For each failing snapshot, find the commit that changed the look (`git log -S`, or the diff since the golden was last written). An intended change means the golden is stale; no such commit means a regression, and the code is what gets fixed.
2. **The owner confirms the new look** before anything is regenerated.
3. **Regenerate one group at a time:**

   ```sh
   WEFT_UPDATE_SNAPSHOTS=1 cargo test -p weft-gallery --test scripts --locked
   WEFT_UPDATE_SNAPSHOTS=1 cargo test -p weft-mobile --test scripts --locked
   # The examples of weft-core are run directly: their tests remove the variable on purpose.
   cd core && WEFT_UPDATE_SNAPSHOTS=1 cargo run --locked -p weft-core --example hello -- --script scripts/hello.weft
   ```

4. **Read the tree diff** (`git diff -U0 -- '*.tree'`) and sort every changed line by cause. A line that fits no explained cause stops the work.
5. **Look at pictures** for each cause, at full size. A match judged from a scaled-down picture is not evidence; the tree is.
6. **Run the tests again without the variable.**

The goldens of the portable text engine are trees alone, in `portable/`. `make portable`, a part of `make check`, compares them on the Mac. A change of look writes them again too:

```sh
WEFT_UPDATE_SNAPSHOTS=1 make portable
```

A golden that no script names any more is deleted by hand. Such a tree has the elements and words of the CoreText one above it. Only what follows from the width of the text may differ: places, line breaks, a label that has no room, what the pointer is over.

A test that pins a private value (one colour, one constant) is rewritten to assert the behaviour instead. `core/tests/menu_items.rs` asserts that the focus fill leaves the first item and the danger tint appears on the last, not which grey the fill is.

## Design rules

`every_component_keeps_the_design_rules` (`gallery/src/looks.rs`, part of `make test`) opens every page of the gallery and the popups its buttons open, and measures what is drawn:

1. A button at the end or the start of a row is as far from that side as from the top and the bottom.
2. The line of an empty tick box stands 3:1 from what it is on.
3. A text that is cut has a tooltip that says all of it (`El::tooltip_when_cut`).

A new component is held to them by having a page. When the test fails, fix the component. `MEANT` in that file is for what is right as it is: the element, the one rule it may break, and the reason; a line there that is no longer needed fails the test too. It sees the light theme at 1100 by 900 and the states a page shows; look at the rest yourself.

`every_component_answers_a_hand_smoothly` (`gallery/src/feel.rs`) opens the same pages and popups, moves the pointer and presses what folds, and measures every frame:

1. As the pointer goes from one item to the next, neither shows a fill on the way that it has neither before nor after.
2. What is not under the pointer stays where it is.
3. What folds open or shut takes its room little by little.

It has a `MEANT` of its own. Its clock is its own too, so it says nothing of how long a frame takes to draw, and it does not look at pictures, gradients or words.

## When the gate is already red

1. Prove the failure was there before your change: read the CI log of the same commit (`gh run list --commit <sha>`), or run a clean worktree. Without that evidence, treat it as yours.
2. Get the whole picture before fixing, once: `cargo test --workspace --locked --no-fail-fast`. The default run stops at the first failing binary. Keep its output, then rerun only the tests that failed (`cargo test -p <crate> <name>`) until they pass.
3. A yanked or vulnerable crate turns the gate red with no change to the code. Update only those crates (`cargo update -p <crate>`), in a commit of its own.
4. A risk that is accepted is written in `deny.toml` with its reason, and approved by the owner. A whole class of checks is never switched off.
5. `No space left on device` says nothing about the code. Free the space, discard that run, and run again.

## Status

`make check` is green on macOS: 2031 tests, the dependency closure of `weft-gallery` at 151 crates (limit 250), `cargo deny` clean.

| # | Layer | State | Debt |
|---|---|---|---|
| 1 | Shape | Clippy clean with no dead code | `mod insets` and `mod softkeys` in `platform/src/lib.rs` and `Turn` in `platform/src/drive/mod.rs` carry an unconditional `#[allow(dead_code)]`; they are used on other systems, so each needs a `cfg_attr`. `core/src/runtime.rs` is 3951 lines |
| 2 | Static | rustfmt and clippy enforced | `[workspace.lints.clippy]` is empty: no lint beyond the defaults is turned on |
| 3 | Testing | Unit, script and snapshot tests | No property tests for the parsers and decoders (Markdown, SVG, pictures, clipboard) |
| 4 | Formal | Four fuzz targets | They never run automatically. No model of the stateful parts (focus, overlays, the frame loop) |
| 5 | Runtime | `SAFETY` comments on the `unsafe` blocks | Six `debug_assert`s outside tests; invariants are mostly unstated. Nothing checks that an `unsafe` block has its comment |
| 6 | Feedback | CI runs `make check`, with the same `cargo deny` as on the Mac, and `make web` | No job for Linux, Windows, iOS or Android. When they were removed the iOS and Android builds did not compile. `RUSTSEC-2026-0206` (`rustybuzz` unmaintained) is ignored in `deny.toml` until the shaper is replaced |
| 7 | Judgment | `AGENTS.md` | No skill for the recurring jobs (regenerating goldens, adding a decoder) |

## Next, in order

1. Give the three unconditional `#[allow(dead_code)]` a `cfg_attr`, checked on the targets that use the code.
2. Property tests for the Markdown, SVG, picture and clipboard decoders: no panic, and output within the stated bounds, for any input.
3. Run the fuzz targets on a schedule in CI.
4. A check that every `unsafe` block has a `// SAFETY:` comment, so that rule leaves `AGENTS.md`.
5. Before a job for another system comes back: make its build compile (`weft-platform` for iOS, `weft-mobile` for Android).
