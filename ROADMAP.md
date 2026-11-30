# Roadmap

weft is a small engine that draws a native macOS app from HTML-like markup and CSS on the GPU. This file says what it can do, what is missing, and the order the missing parts are built in.

The first app it has to carry is a chat app for bots: long conversations with Markdown, tables and code; a sidebar; forms and settings; dialogs; a message box that works with every keyboard. The order below is by what that app needs per day of work. Days are estimates for one person.

## What weft is for

- **The look is a stylesheet.** Colours, sizes, spacing and motion are CSS, with custom properties as tokens and `prefers-color-scheme` for light and dark. A change of look is a rule, not a new function in the engine.
- **The tree is kept.** The app changes nodes in place; nothing rebuilds a whole view. What did not change is not styled, laid out or measured again.
- **Meaning comes from the markup.** Roles, names and states for assistive tools come from tags and `aria-*`; copying text follows the blocks, lists and tables of the document.
- **Every screen can be checked without a display.** A script clicks, types and takes pictures; a test fails on the first line that is not true.
- **Small, and macOS first.** One platform done properly before a second.

## Where it stands (2026-11-30)

| Area | Has | Missing |
|---|---|---|
| Styles | Own cascade: layers, media queries, keyframes, nesting, `:has()`, `calc()` with percentages, `color-mix`, `oklch`, `light-dark()` | Logical properties (`margin-inline` …), `lh` and container units, container queries, masks, `attr()` in `content`, relative colours |
| Layout | Flex and grid, absolute and fixed boxes, scrolling with overlay bars | Tables, inline boxes inside lines, skipping what is off screen, lists that build only the rows in view |
| Drawing | Rounded boxes, borders, shadows, gradients, layers, clips, blend modes, backdrop blur, redraw of the changed region only | Vector paths, tinted icons, image formats beyond PNG and SVG, mip levels, reuse of unchanged paint |
| Text | System fonts with fallback, emoji, shaping and line breaking, a glyph atlas | Selecting text outside a field, text decoration styles, font features, direction per paragraph |
| Input | Fields and text areas with caret, selection, undo, clipboard (text) | Input methods that rewrite earlier letters, rich clipboard, spelling |
| Structure | Buttons, links, inputs, select, checkbox, radio, range, progress | `details`, `dialog`, popovers, menus, tooltips, anchored placement, focus traps |
| Assistive tools | A tree with roles, names, bounds and actions | Text runs in fields, live regions, expanded/selected/modal states, a test with VoiceOver |
| Platform | One window, transparent title bar, materials, pasteboard | Native menus, file panels, drag and drop of typed data, more than one window |
| Tools | Headless mode, 31 script commands, a control socket, an inspector | Script events for input methods, paste and drop; picture and tree snapshots as tests |
| Tests | One test file | Everything else |

## Order of work

### 0. A floor to stand on (5 days)

Nothing after this can be trusted without it.

| # | What | Days |
|---|---|---|
| 0.1 | Script events: input-method preedit and commit, paste (text, HTML, picture), drop, a tree dump with roles | 3 |
| 0.2 | Tests: the editing model; picture and tree snapshots of the gallery in light and dark; the gate runs them on every pull request | 2 |
| 0.3 | A document cannot crash the engine: a depth limit and a size limit for markup, with a test for each | 1 |

### 1. A conversation (about 4 weeks)

| # | What | How | Days |
|---|---|---|---|
| 1.1 | The stylesheet of a real app loads with no rule refused | Logical properties, `lh`, `min-content`/`max-content`, `text-wrap`, line clamp, masks accepted, container queries with `cqw` | 3–5 |
| 1.2 | Icons | Inline `<svg>` styled by CSS, drawn at the exact device size and tinted with `currentColor`; `mask-image` with a colour behind it. No new GPU primitive | 2–3 |
| 1.3 | The end of a conversation is followed | A scroller stays at its end while content grows, lets go when the person scrolls away, takes hold again at the end; `overflow-anchor` keeps what is read in place | 2–3 |
| 1.4 | Long conversations | A list host: spacers above and below, rows for the view and a margin around it, heights measured as rows are built and estimated from their text before; the app is told which range to build. The work of a frame does not depend on how long the conversation is | 5–7 |
| 1.5 | Cost of a frame | The tree for assistive tools is built only when one is listening, and only for what changed; no pass over all nodes in a frame | 1–2 |
| 1.6 | `details` and `summary` | Open and close with pointer and keys; expanded state for assistive tools | 0.5 |
| 1.7 | Markdown | A parser crate, written as elements: finished blocks are added once and never touched; only the last block is parsed again while a reply streams. Unfinished marks are drawn as finished; a half row of a table waits | 3–4 |
| 1.8 | Tables | `table` laid out as a grid whose rows are `display: contents`; a wrapper scrolls a wide one | 1 |
| 1.9 | Code colours | A maintained highlighting crate that writes classes; the stylesheet colours them in light and dark | 1.5 |
| 1.10 | Text of a streaming reply | Layout kept per paragraph; new text lays out the last paragraph only | 2–3 |
| 1.11 | Selecting and copying text | `user-select` honoured; a selection from any text to any text in document order; copy follows blocks, list marks and table cells; Cmd+A and Cmd+C with no field in focus; copy as Markdown from a reply | 6–8 |

**Done when:** a conversation of 6,000 messages opens, scrolls to both ends and streams a reply with memory and frame time that do not grow with its length; a picture of it matches the same markup in a browser to within a set margin; text from two messages can be selected and pasted elsewhere.

### 2. Typing in any language, and assistive tools (about 3 weeks)

| # | What | How | Days |
|---|---|---|---|
| 2.1 | Input methods | The view answers the system's text input protocol itself: surrounding text, replacement ranges, clause marks; a composition replaces the selection. Scripts for Vietnamese (Telex), Chinese (Pinyin) and Japanese run in the gate | 5–8 |
| 2.2 | VoiceOver | Text runs and the selection in fields; a paragraph as one node; streamed text announced; expanded, selected, current and modal states; set size and position for rows of a long list. Checked by hand with VoiceOver, then held by tree snapshots | 6–8 |
| 2.3 | Rich clipboard | HTML, RTF, pictures and files in and out; what comes in is cleaned | 3–4 |
| 2.4 | Spelling | The system's checker off the main thread; marks and suggestions | 3 |

**Done when:** a sentence typed with Telex, including the space that ends a word, is exactly what was meant; a conversation can be read and answered with VoiceOver alone.

### 3. A whole app (about 6 weeks)

| # | What | How | Days |
|---|---|---|---|
| 3.1 | Shortcuts | `mod+k` style chords, for the window or for the subtree in focus | 2 |
| 3.2 | Anchored placement | A box placed beside another, flipped and kept inside the window, sized to the room there is | 3–4 |
| 3.3 | `dialog`, `popover`, `inert` | A top layer with a backdrop; focus held inside and given back; Escape and a press outside close it | 4–5 |
| 3.4 | Menus, lists, tabs, trees | Arrow keys move inside a group; typing selects | 3 |
| 3.5 | Tooltips | `attr()` in `content`, a delay on hover | 1 |
| 3.6 | Switch, checkbox, radio drawn by the stylesheet | `appearance: none` and generated content on inputs | 1–2 |
| 3.7 | Pictures | JPEG, WebP, HEIC and GIF through the system, colour managed, decoded off the main thread; mip levels | 2–3 |
| 3.8 | Native menus | App and Edit menus, a context menu, key equivalents | 4–5 |
| 3.9 | Files | Open and save panels; typed drag in, drag out | 5–6 |
| 3.10 | Events as in a document | Listeners with capture and bubble; `focusin`/`focusout`, `dblclick`, `wheel`, `transitionend` | 6–8 |
| 3.11 | Leaving with a transition; reduced motion keeps fades | | 2 |
| 3.12 | Find in text | Matches wrapped in `mark` | 1.5 |
| 3.13 | A field that offers choices | A text field with a filtered list under it: fuzzy match, arrow keys, no choice taken while an input method composes. The same list serves `@` and `/` in a message box | 3 |
| 3.14 | More than one window; a panel that does not take focus | A table of windows that share the GPU and the fonts, each with a document of its own | 5–8 |
| 3.15 | The system around the app | Notifications with an answer when one is clicked; an item in the menu bar; a shortcut that works from any app; one running copy; links that open the app | 5–6 |
| 3.16 | Secret fields | `type=password`: dots, no copy, the text wiped from memory when the field goes | 1 |

**Done when:** every screen of the first app exists on weft and is driven by a script in the gate.

### 4. Polish and reach (after the first app ships on it)

- Frame clock from the display, with a vsync choice; recovery when the GPU is lost.
- Reuse of unchanged paint; several damage rectangles.
- `content-visibility: auto`.
- A GPU path primitive: `clip-path`, masks, animated strokes.
- Text: decoration styles, font features, direction per paragraph, dithered and conic gradients.
- Words in other languages: message catalogs checked when the app is built, plurals, numbers and lists by locale, right-to-left layout.
- What the person set in the system: larger text, less transparency, more contrast, the accent colour; wide colour.
- Moving through text that is not in a field with the caret and the keyboard.
- A file watcher that reloads stylesheets and markup while the app runs.
- A record of frames: what each cost and why; a film of a script.
- A diff view; a split view; a tree and a table of data that build only the rows in view; rows and tabs reordered by dragging.
- Small components as behaviour: a notice that leaves by itself, a card on hover, a number field, a segmented choice.
- Marks inside a field: a mention or an attached file as one unit in the text.
- Animated pictures; trackpad gestures (pinch, rotate).
- A second platform.

## Measures weft is held to

Each is measured in the gate or written in the pull request that changes it.

| Measure | Goal |
|---|---|
| Memory with a 6,000-message conversation open | under 100 MB |
| Slowest frame while scrolling it | under 4 ms of CPU |
| Elements alive for it | a few hundred, whatever its length |
| A stylesheet edit seen in the running app | under 1 second, no rebuild |
| A release binary of the first app | under 15 MB |
| Rules of the first app's stylesheet refused | 0 |
| Lines of the engine | under 60,000 |
| Screens with a script in the gate | all |

## What weft will not build

- A second text stack: fonts, shaping and line breaking stay the system's.
- Pixel parity with a browser's rasteriser beyond a set margin.
- A view-rebuilding layer with memoisation: the tree is the state.
- A component library with a look of its own: components are behaviour; the look is the app's stylesheet.
- A scripting runtime, a diagram renderer, a maths renderer, effects for show.
- Sound and video players.
- Changing the app's Rust code while it runs: a stylesheet and markup reload instead.
- A page of static HTML written out from a running app.
- A colour picker, a shortcut recorder, a graph editor.
- Windows, Linux, web and mobile hosts before the first app is done on macOS.

## Rules for this work

- Built from public specifications (CSS, HTML, ARIA, Apple's documentation) and open-source crates.
- Ideas may come from anywhere; code is written here.
- A capability comes with the script and the test that show it.
