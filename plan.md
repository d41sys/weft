# Plan: Tern & OpenUI Reproduction in Weft (Rust)

Goal:
1. **Part I (Tern Parity):** Reproduce Tern's **agent-chat visual primitives** and **built-in terminal harness visualization** (Tern Surface Protocol v1, ANSI/VT100 screen, semantic `shell-viz`, interactive harness panes, and JSONL record/replay) natively in Weft so `weft-kit` and downstream apps like `penta/apps/desktop-weft` can visualize live coding-agent harnesses (`omp`, `pi`, `tern-sdk` CLIs, MCP tools) without Electron/xterm.js.
2. **Part II (OpenUI in Rust + Weft):** Research and reproduce [**OpenUI**](https://www.openui.com/) (`thesysdev/openui` — OpenUI Lang streaming DSL, reactive `$binding` runtime, typed schema & LLM system prompt generator, MCP/action wiring, and `openuiLibrary` / `openuiChatLibrary` renderer) natively in Rust and `weft-kit`, upgrading `GenUiRenderer` and `AgentChat` from a 4-block pipe DSL to full streaming Generative UI.

## Scope & Non-Goals

- **In scope:**
  1. Native Rust **Tern Surface Protocol (TSP) v1** host runtime (all **77 node kinds**, **17 protocol features**, **12 atomic ops**, SHA-256 blobs, CSS sheets, credit flow control, PTY APC framing, and JSONL recording/replay).
  2. Real **ANSI / VT100 terminal screen** model + GPU renderer (`ansi`, `rows`, SGR colors/attrs, cursor addressing, scrollback, follow-tail) replacing ANSI stripping in `weft-kit::Terminal`.
  3. **Semantic Shell Execution Visualizer** (`shell` / `shell-viz`): Raw ↔ Pseudo AST rows, 5 layers, live playhead + completion trail, inline variable watches, replay scrubber, and inspector.
  4. **Agent-chat & harness UI primitives** missing from `weft-kit` (`trace`, `stacktrace`, `questions`, `suggestions`, phased `checklist`, `attachment`, upgraded `tool` approvals & `agent` subagent rows, `effort`, `elapsed`, `rate`, `shimmer`, `picker`, `prefs`, `status`, annotated `image`, `doc` comments).
  5. **Render / replay harness upgrades** (`surface-play` JSONL replay, `--strip` contact sheets, `--at <t>` clock scrub, live-window replay hooks).
  6. **Penta `desktop-weft` integration** wiring `penta-pty` directly into Weft's `TerminalSurfaces` host.
- **Explicitly out of scope (do not touch):**
  - Existing `weft-kit` chart components (`BarChart`, `LineChart`, `PieChart`, `Heatmap`, `Sparkline`, `RadarChart`, `FunnelChart`, `CandlestickChart`, `StackedBarChart`, `GanttChart`, `BridgeWaterfall`, `SlopeChart`). TSP `chart` nodes only adapt onto existing `weft-kit` chart widgets without modifying them.
  - Infinite vector whiteboard (`WhiteboardCx`), embedded browser (`WKWebView`/`abkit`), Jupyter Python kernels (`NotebookCx`), and TUI/WebComponent drivers (`slab`).

---

## Architecture & Workspace Constraints

All changes obey `AGENTS.md` and `SECURITY.md`:

- **Downward crate graph:** Introduce one new pure-Rust library crate `tsp/` (`weft-tsp`), depending **only** on `weft-base` and `serde_json` (`#![forbid(unsafe_code)]`, zero new external dependencies — pure-Rust SHA-256 and base64 keep the native release closure well under the 250-crate limit).
- **UI layer in `weft-kit`:** New reusable agent-chat, terminal, and TSP host view components live in `kit/src/` (TSP host renderer gated behind optional Cargo feature `tsp`, forwarded by facade crate `weft`).
- **Untrusted input bounds & fuzzing:** PTY bytes, APC frames, JSON ops, ANSI escape sequences, ShellViz payloads, SHA-256 blobs, and allowlisted `el` HTML/CSS are untrusted input. Every decoder enforces hard limits before allocation and gets a dedicated fuzz target under `fuzz/fuzz_targets/` plus mutated-corpus smoke tests.
- **Zero English strings hardcoded in kit:** All UI chrome labels in `weft-kit` use caller-supplied word structs or `weft::strings::key`, passing `kit/tests/design_system.rs` (`kit_source_has_no_new_english` and `no_third_party_brand_names`).
- **Catalog & visual verification:** Every new public `weft-kit` component gets an entry in `kit/gallery/catalog.rs`, a gallery doc page, a `.weft` script, light/dark PNG/tree snapshots visually inspected, and a clean `make check` exit `0`.

```text
penta/apps/desktop-weft (or any Weft app)
  └─ weft (features = ["kit", "md", "tsp", "openui"])
       ├─ weft-kit      (agent-chat, AnsiTerminal, ShellViz, TerminalSurfaces, OpenUiView)
       │    ├─ weft-tsp     (APC framer, TSP v1 store/ops, ANSI VT100 grid, ShellViz model, JSONL recorder)
       │    ├─ weft-openui  (OpenUI Lang streaming parser, reactive $state store, prompt gen, action/MCP runtime)
       │    ├─ weft-md      (Markdown + Mermaid + TeX)
       │    └─ weft-core    (layout, runtime, text, a11y, scripts)
       └─ weft-base         (geometry, colour, dev vars)
```

---

## Phase 1 — `weft-tsp` Core Protocol, ANSI Screen & ShellViz Model

**Crate:** `tsp/` (`weft-tsp`, added to root `Cargo.toml` workspace members and `scripts/publish-crates.sh` as `weft-ui-tsp`).

### Deliverables

1. **APC Framing & Chunking (`tsp/src/apc.rs`)**
   - Streaming byte/UTF-8 state machine splitting `ESC _ tsp;<verb>;<params>;<body> ESC \` (and ST/BEL boundaries) cleanly out of raw PTY output, passing non-TSP bytes untouched to the terminal emulator.
   - Multi-chunk reassembly (`c=<id>/<idx>/<total>` or streaming chunk id), bounded at `TSP_APC_LIMIT = 65_536` bytes per chunk and max assembled message size (`4 MiB` JSON, `16 MiB` decoded blob).
   - Outbound encoder (`r` query replies, `e` user events, `hello` capability handshake) writing back to PTY stdin.
2. **Protocol Types & Retained Document Store (`tsp/src/protocol.rs`, `tsp/src/document.rs`)**
   - Full TSP v1 wire types:
     - Verbs: `q` (query), `o` (open surface: `inline` | `screen` | `flow`), `f` (atomic frame batch), `s` (install/replace/remove CSS sheet), `b` (SHA-256 content-addressed blob ≤16 MiB), `x` (close surface).
     - All **77 node kinds** (`kind::*`) and **17 capability flags** (`adopt`, `annotate`, `aside`, `blobs`, `dock`, `edit`, `flow`, `font`, `inline`, `pace`, `reduce-motion`, `scroll`, `send`, `settle`, `styles`, `undo`, `window`).
     - All **12 atomic ops**: `add`, `set`, `text` (`append` | `replace`), `splice`, `move`, `del`, `settle`, `focus`, `reveal` (`start` | `end` | `nearest`), `scroll` (`line-up` | `line-down` | `page-up` | `page-down` | `start` | `end`), `suspend`, `resume`.
     - Regions per surface (`main`, `dock`, `aside`, `layer`), credit flow control (`TSP_CREDITS = 2`), hard caps (`MAX_NODES = 4_000`, `MAX_DEPTH = 48`, `MAX_BLOBS_BYTES = 64 MiB`).
3. **Pure-Rust ANSI / VT100 Terminal Screen (`tsp/src/ansi.rs`)**
   - Stateful incremental VT100/ANSI emulator ported in spirit from Penta's `ansiScreen.ts`:
     - CSI cursor motion (`A`/`B`/`C`/`D`/`E`/`F`/`G`/`H`), erase (`J`/`K`/`X`/`P`/`@`), `\r`, `\n`, `\t`, backspace, alternate screen buffer, scrollback ring buffer (bounded, default 2,000 lines × 256 cols).
     - Full SGR styling: 16 ANSI colors, 256-color indexed palette, 24-bit RGB truecolor (`38;2;r;g;b` / `48;2;r;g;b`), bold, dim, italic, underline, strikethrough, inverse, and OSC 8 hyperlinks.
   - Emits compact `StyledLine` / `StyledSpan` slices ready for `weft::rich(..)`.
4. **Semantic ShellViz Model (`tsp/src/shell_viz.rs`)**
   - Typed Rust model for `ShellVizPresentation`: `Raw` ↔ `Pseudo` modes, 5 toggleable layers (`color`, `inline`, `idioms`, `effects`, `unwrap`), `ShellVizRow` tree with depth, `ShellVizSegment`, `ShellState` (`pending` | `running` | `ok` | `fail` | `skipped`), `ShellVizEffect` glyphs/explanations, `ShellVizWatch` (`‹ name = value ›`), playhead timeline state (`play`/`pause`/`step`/`reset`/`live`/`speed`/`seek`), 500 ms completion trail calculation, and inspector selection.
5. **JSONL Wire Recorder & Replayer (`tsp/src/record.rs`)**
   - `TERN_TSP_RECORD`-compatible JSONL format (`{"t":ms,"dir":"out"|"in","verb":"...","params":{...},"body":{...}}`) gated via `weft_base::dev::var` in debug builds and explicit API in library code.
   - Deterministic `ReplayTape` player for headless tests and `surface-play`.
6. **Fuzz Targets & Unit Tests**
   - `fuzz/fuzz_targets/tsp_apc.rs` (arbitrary bytes into APC splitter + frame applier).
   - `fuzz/fuzz_targets/ansi_screen.rs` (arbitrary escape sequences into ANSI grid).
   - Unit tests covering chunk splitting/reassembly, op invariants, duplicate ID rejection, blob hash verification, ANSI SGR/cursor edge cases, and ShellViz timeline stepping.

### Gate
`cargo test -p weft-tsp` passes; mutated-corpus smoke tests run in `make test`; `make check` exits `0`.

---

## Phase 2 — Agent Chat & Harness Visual Primitives in `weft-kit`

Build first-class, token-styled Weft components for every agent-chat and harness primitive that Tern adds beyond Weft's existing `agent_chat.rs` / `agent_ui.rs` / `ai_ops.rs` / `chat_ui.rs`.

### New Components (each registered in `kit/gallery/catalog.rs`)

| Component | Module | Tern Kind(s) | Key Capabilities |
|---|---|---|---|
| `TraceTimeline<S>` | `kit/src/agent_trace.rs` | `trace` | Collapsible agent step list: status icon/tone, title, summary, elapsed/took duration, expandable step lines, linked `sources` chips |
| `StacktraceView<S>` | `kit/src/stacktrace.rs` | `stacktrace` | Structured error header + clickable/activatable stack frames (`selected`, file/line/fn, language badge, copy frame) |
| `QuestionWizard<S>` | `kit/src/question_wizard.rs` | `questions` | Inline multi-step agent clarification form: single/multi-select options, free-text fallback, step indicator, answers summary, keyboard submit |
| `SuggestionChips<S>` | `kit/src/suggestions.rs` | `suggestions` | Wrap/scroll follow-up prompt chip strip with `activate` handler and keyboard navigation |
| `PhasedChecklist<S>` | `kit/src/checklist.rs` | `checklist` | Multi-phase task checklist (`phases`, compact/full `mode`, phase progress, optional `note`) |
| `AttachmentCard<S>` | `kit/src/attachment.rs` | `attachment` | Rich file/image/blob chip & card: extension/MIME icon, formatted size, upload `state`/`progress`/`error`, preview trigger, removable close button, hover actions |
| `EffortIndicator` | `kit/src/agent_telemetry.rs` | `effort` | 9 thinking-depth levels (`auto`, `off`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, `persistent`), optional interactive selector |
| `ElapsedTimer` | `kit/src/agent_telemetry.rs` | `elapsed` | Runtime-clocked live timer & negative countdown (`Short` `"1m 5s"` / `Clock` `"1:05"`, `stopped` freeze) |
| `RateCounter` | `kit/src/agent_telemetry.rs` | `rate` | Smoothly eased numeric counter (`Motion`) with tabular figures + unit label (e.g. `tok/s`, `req/s`) |
| `ShimmerText` | `kit/src/agent_telemetry.rs` | `shimmer` | Animated gradient sweep (`Classic` left→right, `Kitt` ping-pong, custom `ShimmerPalette`, static fallback under reduced motion) |
| `CatalogPicker<S>` | `kit/src/catalog_picker.rs` | `picker` | Virtualized windowed catalog picker: scopes, tabs, filterable chip strips, multi-column fact rows, group headers, confirm strip, action bar |
| `PrefsTree<S>` | `kit/src/prefs_tree.rs` | `prefs` | Keyboard-navigable sectioned preferences tree (inline toggle, choice, multi-choice, text/number editing) |
| `StatusBar<S>` | `kit/src/status_bar.rs` | `status` | Docked bottom status bar with left/right semantic segments, live indicators, and click actions |
| `AnnotatedImage<S>` | `kit/src/annotated_image.rs` | `image` | Image viewer with vector overlay annotations (`pen`, `marker`, `box`, `ellipse`, `arrow`, `redact`, numbered `step`, `text`) |
| `DocCommentsView<S>` | `kit/src/doc_comments.rs` | `doc` | Markdown/text document viewer with inline comment threads, heading outline jump (`jump`), and edit toggle |

### Upgrades to Existing `weft-kit` Agent Components (backwards-compatible builders)

1. **`ToolCallCard` (`kit/src/agent_ui.rs`)**:
   - Add inline approval panel (`ask`: prompt, `AskScope` session/once/always selector, `approved` state), `intent` subtitle, `target_kind` badge, `exit_code` pill, collapsed `preview` line clamp, nested child `sub_tools`, and hover action buttons (`copy`, `open`, `rerun`).
2. **`AgentHandoffCard` / `SubagentRow` (`kit/src/ai_ops.rs`)**:
   - Add nested `depth` indentation guide, 7 Tern statuses (`pending`, `running`, `done`, `failed`, `aborted`, `idle`, `parked`), live `thinking` line, active `current_tool` badge, `AgentStats` (tokens/calls/duration), `Retry` countdown, and collapsible child stream.
3. **`ChatMessage` & `AgentBody` (`kit/src/chat_ui.rs`, `kit/src/agent_chat.rs`)**:
   - Add `continued` compact grouping, emoji `reactions` pills, hover `actions` bar, `pending` / delivery status, and new `AgentBody` variants (`Trace`, `Stacktrace`, `Questions`, `Suggestions`, `Checklist`, `ShellViz`, `Subagent`) so `AgentChat` renders every harness block natively without custom glue.
4. **`Table` inline cells (`kit/src/table.rs`)**:
   - Add helper cell renderers matching Tern's `Cell` variants (`MeterCell` with stacked parts + thresholds, `SparkCell`, `TextCell` with status dot/icon, `BadgeCell`, `ButtonCell`) without touching chart internals.

### Gate
All new components registered in `kit/gallery/catalog.rs`, verified by `kit-gallery --page <id> --snap` (light + dark) and `.weft` interaction scripts; `make check` exits `0`.

---

## Phase 3 — Native ANSI Terminal & Semantic ShellViz in `weft-kit`

Upgrade `weft-kit`'s built-in terminal from a plain toned-line list to a full GPU-rendered terminal + harness execution visualizer.

### Deliverables

1. **`AnsiTerminal<S>` (`kit/src/ansi_terminal.rs`, extending `kit/src/terminal.rs`)**
   - Renders `weft_tsp::AnsiScreen` via virtualized `weft::list` rows of `rich(..)` styled spans (16/256/RGB colors mapped cleanly through light/dark theme contrast guards, bold/dim/italic/underline/strike, OSC 8 clickable links, cursor block/bar/underline).
   - Supports text selection + copy, `follow` tail pinning (`stick_to_end`), collapsed `preview(n)` mode with "Show more" disclosure, keyboard passthrough (`on_pty_input`), bracketed paste, and resize notification (`cols × rows`).
   - Keeps existing `Terminal` / `TerminalModel` API intact (or backed cleanly by the same renderer) so existing callers never break.
2. **`ShellViz<S>` (`kit/src/shell_viz.rs`)**
   - Renders `weft_tsp::ShellVizPresentation`:
     - Raw ↔ Pseudo toggle + 5 layer chips (`color`, `inline`, `idioms`, `effects`, `unwrap`).
     - Indented AST rows with gutter execution marks (live playhead on running leaf, `✓` ok, `×` fail, dimmed inactive/skipped spans, 500 ms completion trail animation on `weft::Motion`).
     - Inline `‹ name = value ›` variable watch annotations and effect glyph tooltips (`why`).
     - Playback transport bar (`play`/`pause`, `step`, `reset`, `live`, speed `0.5×`/`1×`/`2×`, timeline scrubber) + optional bottom/side `inspector` panel showing the selected command node's expanded args, env/watch values, and exit state.
     - Preview mode (`preview(n)`) for embedding compactly inside `ToolCallCard` or `AgentChat`.

### Gate
Gallery pages for `ansi-terminal` and `shell-viz` with light/dark visual snapshots and interactive playback `.weft` scripts; `make check` exits `0`.

---

## Phase 4 — Complete 77-Kind TSP Host Renderer (`TerminalSurfaces`)

Wire `weft-tsp`'s retained `Document` / `Surface` store to `weft-kit` so any Weft terminal pane can natively host TSP-speaking CLI programs and coding-agent harnesses.

### Complete 77-Kind Mapping Table

| Group | Tern TSP Kinds | Weft Target |
|---|---|---|
| **Layout (9)** | `col`, `row`, `card`, `section`, `rule`, `spacer`, `split`, `scroll`, `overlay` | `weft::col`, `row`, `Card`, `Section`, `Divider`, `Spacer`, `SplitPane`, `.scroll_y()`, `weft::overlay` |
| **Text & Docs (10)** | `text`, `md`, `code`, `diff`, `ansi`, `rows`, `math`, `doc`, `shell`, `el` | `rich`/`text`, `weft_md::Markdown`, `CodeBlock`, `Diff`, `AnsiTerminal`, `weft_md` math, `DocCommentsView`, `ShellViz`, allowlisted `El` HTML/CSS adapter |
| **Data & Media (11)** | `kv`, `table`, `tree`, `json`, `stats`, `image`, `media`, `attachment`, `carousel`, `chart`, `web` | `DescriptionList`, `Table`, `Tree`, `JsonViewer`, `StatCard`, `AnnotatedImage`, `video`/`MediaControls`, `AttachmentCard`, `Carousel`, existing `weft-kit` charts (read-only adapter), `web` fallback link/card (or host hook) |
| **Agent & Harness (10)** | `tool`, `agent`, `checklist`, `message`, `trace`, `stacktrace`, `questions`, `suggestions`, `picker`, `prefs` | Phase 2 `weft-kit` primitives (`ToolCallCard`, `SubagentRow`, `PhasedChecklist`, `ChatMessage`, `TraceTimeline`, `StacktraceView`, `QuestionWizard`, `SuggestionChips`, `CatalogPicker`, `PrefsTree`) |
| **Controls & Forms (14)** | `editor`, `input`, `button`, `buttons`, `select`, `switch`, `slider`, `field`, `otp`, `seg`, `calendar`, `date`, `list`, `item` | `TextArea`/`Composer`, `TextInput`, `Button`, `ButtonGroup`, `Select`, `Switch`, `Slider`, `Field`, `InputOtp`, `SegmentedControl`, `Calendar`, `DatePicker`, `List`/`ListItem` |
| **Chrome & Nav (13)** | `tabs`, `menu`, `menubar`, `nav`, `breadcrumb`, `pager`, `status`, `toast`, `badge`, `kbd`, `icon`, `avatar`, `avatars` | `Tabs`, `Menu`, `Menubar`, `Nav`, `Breadcrumb`, `Pagination`, `StatusBar`, `Toast`, `Badge`, `Kbd`, `Icon`, `Avatar`, `AvatarGroup` |
| **Progress & Motion (9)** | `spinner`, `shimmer`, `elapsed`, `rate`, `progress`, `meter`, `effort`, `empty`, `skeleton` | `Spinner`, `ShimmerText`, `ElapsedTimer`, `RateCounter`, `Progress`, `LinearGauge`/`Meter`, `EffortIndicator`, `EmptyState`, `Skeleton` |
| **Host Block (1)** | `block` | Host-provided slot callback (`on_block`) |

*(Total: 9 + 10 + 11 + 10 + 14 + 13 + 9 + 1 = **77 kinds**.)*

### Deliverables (`kit/src/tsp/`)

1. **`TspHostModel` (`kit/src/tsp/host.rs`)**: owns per-terminal `ApcParser`, active `Surface` map (`inline` | `screen` | `flow`), blob cache, CSS stylesheet map (`el` allowlist), local UI state (scroll/collapse/selection/form values), and outbound PTY event queue (`Vec<Vec<u8>>`).
2. **`TerminalSurfaces<S>` (`kit/src/tsp/view.rs`)**: renders `inline` surfaces inside the terminal transcript flow, `screen` surfaces taking over the pane with `dock` + `aside` + `layer` overlays, and `flow` surfaces streaming live.
3. **Allowlisted `el` + Scoped CSS Sheet Adapter (`kit/src/tsp/el.rs`)**: supports TSP's safe HTML element subset (`div`, `p`, `span`, `label`, `form`, `input`, `checkbox`, `radio`, `button`, `ul`/`ol`/`li`, `a`, `img`, `table`) with basic stylesheet property mapping (`display`, `flex`, `gap`, `padding`, `color`, `background`, `border`, `radius`, `font-*`) and form-value event bundling.
4. **Event Dispatch & Accessibility**: routes `click`, `change`, `submit`, `select`, `activate`, `toggle`, `action`, `menu`, `key`, `resize`, `scroll`, and `dismiss` back into encoded TSP `e` messages while preserving full AccessKit roles/labels and keyboard focus rules.

### Gate
- End-to-end headless `.weft` scripts feeding recorded TSP JSONL tapes (including `omp`-style tool + `shell-viz` + `agent` + `questions` + `picker` + `table` + `diff` sessions) into `TerminalSurfaces` and asserting element trees, event replies, and PNG snapshots.
- `make check` exits `0`.

---

## Phase 5 — Render & Replay Harness Upgrades (`weft-core` / `weft-cli`)

Close the headless verification & harness replay gap compared to Tern (`tern shot` / `surface-play`) and Rune (`--strip`, `--at`, `--window-script`):

1. **`surface-play` / TSP Tape Runner (`core/src/args.rs` + `cli/src/main.rs`)**:
   - Feed a recorded `TERN_TSP_RECORD` `.jsonl` file into any `TerminalSurfaces` showcase or app, stepping deterministically on the runtime clock.
2. **Visual Harness Flags (`core/src/args.rs`)**:
   - `--at <seconds>` to scrub and snap at an exact timestamp.
   - `--strip <out.png> --frames N --every K --cols C` contact-sheet capture for verifying animations (shimmer, shell-viz playhead trail, tool expand, approval transitions) in a single PNG.
   - `surface-step` / `tsp-feed <file.jsonl>` commands in `.weft` scripts.
3. **Debug Layout & A11y Diagnostics (`core/src/runtime/`)**:
   - Debug-only warnings (silenced via `WEFT_A11Y_WARN=0` / `WEFT_PERF_WARN=0` through `weft_base::dev::var`) for unnamed focusable inputs and 0-height scroll viewports inside flex containers.

### Gate
Unit + script tests for `--at`, `--strip`, and `tsp-feed`; `make check` exits `0`.

---

## Phase 6 — Penta `desktop-weft` Integration & End-to-End Verification

Wire the completed Weft stack into `penta/apps/desktop-weft`:

1. **Built-in Terminal Upgrade (`penta/apps/desktop-weft/src/panes/terminal.rs`)**:
   - Replace `AnsiLineBuffer` (escape stripper) with `weft_kit::tsp::TspHostModel` + `AnsiTerminal` + `TerminalSurfaces`.
   - Pipe raw `penta-pty` stdout chunks through `TspHostModel::feed_pty_bytes`, routing plain VT100 bytes to `AnsiScreen` and TSP APC frames to live surfaces; write outbound TSP `r`/`e` replies directly back to `PtySession` stdin.
   - Preserve existing `approval_gate::gate_command` policy gating, 16-session pool, and 128 KiB / bounded scrollback invariants.
2. **Agent Chat Upgrade (`penta/apps/desktop-weft/src/panes/agent/`)**:
   - Adopt `TraceTimeline`, `StacktraceView`, `QuestionWizard`, `SuggestionChips`, `PhasedChecklist`, `ShellViz`, `AttachmentCard`, and upgraded `ToolCallCard` approval panels + `SubagentRow`.
3. **Live Smoke Verification**:
   - Run a real `tern-sdk` Rust example (`dashboard` / `ask` / `print`) and an `omp`-format TSP stream inside `desktop-weft`'s built-in terminal pane; verify native surface rendering, interactive clicks/forms replying over PTY, ANSI truecolor output, and ShellViz live playhead in both light and dark themes.

---

## Part II — OpenUI (`openui.com`) Research & Native Rust + Weft Reproduction

### Research Findings (`https://www.openui.com/` & `thesysdev/openui`)

OpenUI (by Thesys) is a framework-agnostic Generative UI standard split into three layers:

1. **OpenUI Lang (`@openuidev/lang-core/parser`)** — a compact, line-oriented streaming UI language (`identifier = Expression`, ~67% fewer tokens than JSON) designed for token-by-token LLM output:
   - **Expressions:** positional component calls (`Card(header, body)` with `null` for omitted optional args), strings, numbers, booleans, `null`, arrays `[...]`, objects `{k: v}`, forward identifier references, reactive `$state` bindings, and `@Action(...)` / `@Builtin(...)` calls.
   - **Streaming-first materialization:** incremental statement parser (`lexer` → `statements` → `expressions` → `materialize` / `merge`) that auto-closes incomplete strings, arrays, objects, and calls so partial trees render smoothly as tokens arrive, plus library-aware schema validation and error enrichment.
   - **Prompt & signature compiler (`prompt.ts`, `signature.ts`):** generates compact LLM system prompts, component signatures, union rules, and few-shot examples directly from the registered component library.
2. **Reactive Runtime (`@openuidev/lang-core/runtime`)**:
   - Two-way reactive `$binding` state store (`store.ts`, `state-field.ts`) driving interactive generated forms, tabs, filters, sliders, switches, and editable tables without server round-trips.
   - Expression evaluator (`evaluator.ts`, `builtins.ts`, `renders-same.ts` memoization) + built-in form field validator (`field-validator.ts`).
   - Action & tool integration (`functions.ts`, `queryManager.ts`, `toolProvider.ts`, `mcp.ts`): `@ToAssistant(...)` follow-up triggers, `@OpenUrl(...)`, state mutations, and live MCP/tool queries.
3. **Component Libraries (`@openuidev/react-ui/src/genui-lib`)**:
   - ~55 components packaged as `openuiLibrary` (dashboards/pages) and `openuiChatLibrary` (chat-embedded UI): `Stack`, `Card`, `CardHeader`, `SectionBlock`, `SectionItem`, `Accordion`, `Tabs`, `Modal`, `Carousel`, `Separator`, `Text`, `BoldText`, `TextContent`, `InlineHeader`, `Label`, `MarkDownRenderer`, `CodeBlock`, `Callout`, `TextCallout`, `MetricIndicator`, `Tag`, `TagBlock`, `Chips`, `Icon`, `IconText`, `Image`, `ImageBlock`, `ImageGallery`, `ImageText`, `ImageTextLarge`, `ListBlock`, `ListItem`, `EntityList`, `Steps`, `Table`, `EditableTable`, `Form`, `FormControl`, `Input`, `TextArea`, `Select`, `DatePicker`, `Slider`, `CheckBoxGroup`, `RadioGroup`, `SwitchGroup`, `OptionCards`, `Button`, `IconButton`, `Buttons`, `FollowUpBlock`, `FollowUpItem`, `CompositeCardBlock`, `ContextCardBlock`, `OverviewCardBlock`, `SnippetCardBlock`, `VisualCardBlock`, plus chart bindings.
   - Also includes **A2UI** (`packages/a2ui`) adapter interop and multi-platform ports (`react-lang`, `vue-lang`, `svelte-lang`, `angular-lang`, `swift-lang`, `kotlin-lang`).

### Current State in Weft

[kit/src/agent_studio.rs](kit/src/agent_studio.rs) currently ships a 4-block prototype (`parse_genui_dsl` / `GenBlock::{Metric, Callout, Kv, Actions}` / `GenUiRenderer`). Reproducing OpenUI natively in Rust turns this into a full, schema-checked, streaming Generative UI engine with zero JS/Node dependencies.

---

## Phase 7 — Deep OpenUI Spec Audit & Reference Conformance Fixtures

Before writing Rust parser/runtime code, capture an exact, testable specification baseline from `thesysdev/openui`:

1. **Grammar & Edge-Case Inventory (`docs/openui-spec.md`)**:
   - Extract exact lexer tokens, operator precedence, escape sequences, positional vs named object props, forward-reference cycle rules, auto-closing rules for partial streams, `$binding` syntax, `@Action` / builtin function catalog (`builtins.ts`), and `a2ui` message mapping.
2. **Conformance Corpus (`openui/tests/fixtures/`)**:
   - Port representative valid, partial-streaming (prefix-sliced token-by-token), reactive `$state`, form-validation, and malformed/adversarial OpenUI Lang fixtures so Rust parser/evaluator parity is tested automatically.

### Gate
`docs/openui-spec.md` checked in with concrete grammar + builtin catalog and fixture suite ready.

---

## Phase 8 — `weft-openui` Pure-Rust Streaming Parser, Schema & Reactive Runtime

**Crate:** `openui/` (`weft-openui`, `#![forbid(unsafe_code)]`, depending only on `weft-base` + `serde_json`, added to workspace `Cargo.toml` and `scripts/publish-crates.sh` as `weft-ui-openui`).

### Deliverables

1. **Streaming Lexer, Parser & Materializer (`openui/src/lexer.rs`, `parser.rs`, `stream.rs`)**
   - Incremental line-oriented `identifier = Expression` parser supporting forward references, positional args, `null` skips, arrays/objects, `$binding` paths, and `@Fn(...)` / `@Action(...)` calls.
   - Streaming auto-close & partial-frame merger (`OpenUiStream::push_str(chunk)`) so every token chunk yields a valid, diffable `UiTree` without flickering or panicking.
   - Strict untrusted-input bounds (`MAX_SOURCE_BYTES = 256 KiB`, `MAX_STATEMENTS = 1_024`, `MAX_DEPTH = 32`, `MAX_NODES = 2_000`, cycle detection on identifier refs).
2. **Typed Rust Component Schema & Library Registry (`openui/src/schema.rs`, `library.rs`)**
   - Rust equivalent of `defineComponent` + `createLibrary` (no Zod/JS required): declarative `PropSchema` (`String`, `Number`, `Bool`, `Enum`, `Array`, `Object`, `Ref`, `Union`, `Reactive<T>`, `Action`, `Optional`), positional argument order, descriptions, and library validation.
   - **LLM System Prompt Generator (`openui/src/prompt.rs`)**: `Library::system_prompt(&PromptOptions)` emits compact OpenUI Lang grammar instructions, positional signatures, union definitions, action specs, and custom rules ready to pass to any LLM (including `penta-agent`).
   - **Serializer (`openui/src/serialize.rs`)**: deterministic AST → OpenUI Lang formatter for round-trip tests and prompt examples.
3. **Reactive Runtime, Builtins & Validation (`openui/src/store.rs`, `eval.rs`, `builtins.rs`, `validate.rs`)**
   - `$binding` state store with typed `StateField` reads/writes, form submission snapshots, and built-in validators (`required`, `email`, `url`, `min`, `max`, `min_len`, `max_len`, `pattern`).
   - Pure expression evaluator with OpenUI builtin functions (`@Percent`, `@Currency`, `@Number`, `@Date`, `@Concat`, `@If`, `@Eq`/`@Gt`/`@Lt`, `@Count`, `@Sum`, `@Map`, `@Filter`, `@ToAssistant`, `@OpenUrl`, `@Set`, `@CallTool`).
   - Async tool/query bridge (`ToolProvider` / MCP hook trait) returning results through Weft's `Proxy<S>` without blocking the UI thread.
4. **Fuzzing & Property Tests**
   - `fuzz/fuzz_targets/openui_lang.rs` (arbitrary bytes + prefix-sliced streaming chunks into parser + evaluator).
   - Streaming monotonicity tests: every UTF-8 prefix of every fixture parses without panic and converges to the final tree.

### Gate
`cargo test -p weft-openui` passes; fuzz smoke test passes; `make check` exits `0`.

---

## Phase 9 — OpenUI Standard Library & Streaming Renderer in `weft-kit`

**Module:** `kit/src/openui/` (gated behind Cargo feature `openui`, forwarded by `weft` facade).

### Deliverables

1. **Standard `openuiLibrary` & `openuiChatLibrary` Binding (`kit/src/openui/library.rs`)**
   - Maps all ~55 OpenUI standard components onto existing `weft-kit` primitives (again leaving existing `weft-kit` chart internals untouched — chart nodes bind read-only to existing `BarChart`, `LineChart`, `PieChart`, `RadarChart`, etc.):
     - **Layout & chrome:** `Stack`, `Card`, `CardHeader`, `SectionBlock`, `SectionItem`, `Accordion`, `Tabs`, `Modal`, `Carousel`, `Separator`, `CompositeCardBlock`, `ContextCardBlock`, `OverviewCardBlock`, `SnippetCardBlock`, `VisualCardBlock`.
     - **Content & media:** `Text`, `BoldText`, `TextContent`, `InlineHeader`, `Label`, `MarkDownRenderer` (`weft-md`), `CodeBlock`, `Callout`, `TextCallout`, `MetricIndicator`, `Tag`, `TagBlock`, `Chips`, `Icon`, `IconText`, `Image`, `ImageBlock`, `ImageGallery`, `ImageText`, `ImageTextLarge`.
     - **Lists, steps & tables:** `ListBlock`, `ListItem`, `EntityList`, `Steps`, `Table`, `EditableTable` (bound to `TableModel` inline editor).
     - **Interactive forms & actions:** `Form`, `FormControl`, `Input`, `TextArea`, `Select`, `DatePicker`, `Slider`, `CheckBoxGroup`, `RadioGroup`, `SwitchGroup`, `OptionCards`, `Button`, `IconButton`, `Buttons`, `FollowUpBlock`, `FollowUpItem` (`@ToAssistant` chips).
2. **`OpenUiRenderer<S>` & `AgentChat` Integration (`kit/src/openui/view.rs`, `kit/src/agent_chat.rs`, `kit/src/agent_studio.rs`)**
   - Stateful `OpenUiSession` holding the live `OpenUiStream`, reactive `$binding` store, form validation errors, and action/tool callbacks (`on_to_assistant`, `on_open_url`, `on_tool_call`).
   - Add `AgentBody::OpenUi(Box<OpenUiSession>)` to `AgentChat` so assistant replies can seamlessly mix Markdown prose, ` ```openui ` fenced generative UI blocks, tool cards, and `ShellViz` blocks.
   - Upgrade `kit/src/agent_studio.rs` `GenUiRenderer` to run real streaming OpenUI Lang side-by-side (token stream editor + live token-savings meter + GPU-rendered interactive preview + action event log), deprecating the 4-block pipe stub cleanly.
3. **Optional A2UI Interop Adapter (`openui/src/a2ui.rs`)**
   - Thin translator converting Google/OpenUI A2UI JSON surface messages into the same `weft-openui` `UiTree` so A2UI-emitting agents also render natively in Weft.

### Gate
- `kit-gallery` OpenUI Studio page (`openui-renderer`) + `.weft` streaming/form-interaction scripts + light/dark PNG/tree snapshots visually inspected.
- `make check` exits `0`.

---

## Phase 10 — Penta `desktop-weft` OpenUI Integration

1. **Agent Prompting (`penta/crates/penta-agent/`)**:
   - Export `weft_openui::openui_chat_library().system_prompt(..)` into `penta-agent` system prompts (opt-in mode / tool output renderer) so Penta's security agents can stream interactive findings cards, remediation checklists, PoC parameter forms, and follow-up actions in ` ```openui ` blocks.
2. **Action Loop (`penta/apps/desktop-weft/src/panes/agent/`)**:
   - Wire `@ToAssistant` directly into Penta's chat submit loop, `@CallTool` into Penta's policy-gated tool runner (`approval_gate`), and `@OpenUrl` into safe link handling.

---

## Execution Order & Milestones

| Milestone | Scope | Key Proof |
|---|---|---|
| **M1** | Phase 1 (`weft-tsp` crate + ANSI screen + ShellViz model + fuzzers) | `cargo test -p weft-tsp` + fuzz smoke tests + `make check` |
| **M2** | Phase 2 (15 new agent/harness `weft-kit` components + 4 upgrades) | `kit-gallery` visual PNGs (light/dark) + `.weft` scripts + `make check` |
| **M3** | Phase 3 (`AnsiTerminal` + `ShellViz` GPU views in `weft-kit`) | `kit-gallery` snapshots + interactive playback script + `make check` |
| **M4** | Phase 4 (77-kind `TerminalSurfaces` TSP host renderer) | Recorded TSP JSONL tape tests + PNG/tree snapshots + `make check` |
| **M5** | Phase 5 (`--at`, `--strip`, `tsp-feed`, debug diagnostics) | Contact-sheet PNG verification + `make check` |
| **M6** | Phase 6 (`penta/apps/desktop-weft` PTY + agent chat cutover) | Live `tern-sdk` / harness rendering inside `desktop-weft` terminal |
| **M7** | Phase 7 (OpenUI spec audit + conformance corpus) | `docs/openui-spec.md` + prefix-streaming fixtures |
| **M8** | Phase 8 (`weft-openui` streaming parser, schema, `$state`, prompt gen, fuzzer) | `cargo test -p weft-openui` + fuzz smoke test + `make check` |
| **M9** | Phase 9 (`weft-kit` OpenUI ~55-component library, `OpenUiRenderer`, `AgentChat` + A2UI) | `kit-gallery` OpenUI Studio light/dark snapshots + `.weft` scripts + `make check` |
| **M10** | Phase 10 (`penta-agent` + `desktop-weft` live OpenUI streaming) | Live LLM ` ```openui ` interactive form/card rendering in `desktop-weft` |
