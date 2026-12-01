# Roadmap

weft is a small engine that draws a native macOS app on the GPU. A screen is Rust code: a function from the app's state to a tree of elements. This file says what weft can do, what is missing, and the order the missing parts are built in.

The first app it has to carry is a chat app for bots: long conversations with Markdown, tables and code; a sidebar; forms and settings; dialogs; a message box that works with every keyboard. The order below is by what that app needs per day of work. Days are estimates for one person.

## The design

- **A screen is a function.** `view(&State, &Cx) -> El<State>` builds a tree of elements with builders (`row()`, `col()`, `text()`, `.fill()`, `.on_press()`). The app's state is plain Rust; a handler gets `&mut State`.
- **The tree is kept between frames.** Elements have keys. A new tree is matched to the old one by key, so what did not change is not laid out, shaped or painted again, and motion, scroll and focus live on.
- **The look is tokens.** Colours, sizes, radii, type and motion are values of a theme, light and dark, changed while the app runs. A component reads tokens; it has no colour of its own.
- **Meaning is said once.** An element's role, name and state serve assistive tools, tests and scripts alike.
- **Every screen can be checked without a display.** A script presses, types and takes pictures on a fixed clock; a test fails on the first line that is not true.
- **Small, and macOS first.** One platform done properly before a second.

## Where it stands (2026-11-30)

weft began as an engine that read markup and stylesheets. That front is replaced by the design above and deleted; the gallery runs on the new tree with a script for each page.

| Part | State |
|---|---|
| Drawing (`gfx`): rounded boxes, borders, shadows, gradients, layers, clips, blend modes, backdrop blur, redraw of the changed region | Done |
| Text (`text`): system fonts with fallback, emoji, shaping, line breaking, a glyph atlas | Done |
| Editing model (`edit`): caret, selection, words, undo, composition | Done; no field uses it yet (1.4) |
| Motion (`anim`): easing and springs | Done |
| Window (`platform`): a window, a Metal surface, offscreen pictures | Done |
| Window materials, title bar | Removed with the old front; written again when the new tree needs them (phases 2 and 3). The pasteboard (`Act::copy`) and opening links (`Act::open_url`) are back |
| Elements as code, state, keys, input, focus, tokens, motion on elements (`core`) | Done: 0.1 to 0.6 |
| Scripts and snapshots (`core`: `script`): press, type, keys, picture, expect | Done |
| The gallery (`gallery`): six pages and a script for each | Done: 0.7 |
| Markup, stylesheets, the cascade, the inspector | Deleted |

## Order of work

### 0. The core (about 3 weeks)

| # | What | How | Days |
|---|---|---|---|
| 0.1 | Elements and a view | Builders for boxes, rows, columns and text; size, grow, gap, padding, alignment, absolute placement; fill, border, radius, shadow, opacity, clip. A view function from state; a runtime that runs it when state changes, lays out with flex and grid, and paints through the drawing crate. A picture and a tree dump with no display | 5–6 |
| 0.2 | Keys and keeping | The new tree is matched to the old by key; layout and shaped text are reused for what did not change; a subtree can be marked as unchanged for a version | 3–4 |
| 0.3 | Pointer, focus and keys | Press, hover, drag, wheel; focus order, focus ring, a default action; keys to the focused element first, then outward | 3 |
| 0.4 | Tokens | A theme of colours, sizes, radii and type, light and dark, following the system and switchable while running | 1–2 |
| 0.5 | Motion on elements | A change of a value springs or eases; an element that leaves stays until its exit ends; reduced motion keeps fades | 3 |
| 0.6 | Scripts and tests | Script events for press, type, keys, wheel, composition and paste on a fixed clock; pictures and trees as snapshots; the gate runs them | 2–3 |
| 0.7 | The gallery again, then the old front goes | Every gallery page drawn by the new tree; `style`, the markup parser and the style panes removed | 3 |

**Done when:** the gallery runs on the new tree with a script for each page in the gate, and the old front is deleted. Reached.

### 1. A conversation (about 5 weeks)

| # | What | How | Days |
|---|---|---|---|
| 1.1 | Scrolling | A scroll view with momentum, overlay bars and keys; it can stay at its end while content grows, lets go when the person scrolls away and takes hold again at the end; what is being read stays in place when something above changes height | 3–4 |
| 1.2 | Long lists | Rows by count, key and builder: only rows in and around the view exist; heights measured as rows are built and estimated from their content before; the work of a frame does not depend on the length | 5–7 |
| 1.3 | Icons | Vector icons drawn at the exact device size and tinted with the text colour | 2–3 |
| 1.4 | Text fields | One line and many lines on the editing model: caret, selection, undo, clipboard, placeholder, growth with content | 4–5 |
| 1.5 | Rich text | Runs of weight, slant, colour, code and links in one paragraph; a link is pressed and focused | 2–3 |
| 1.6 | Markdown | A parser crate, written as elements: finished blocks are kept; only the last block is parsed again while a reply streams. Unfinished marks are drawn as finished; a half row of a table waits | 3–4 |
| 1.7 | Tables | Columns as wide as their content, shared out when there is room, shrunk to the longest word when there is not, then scrolled | 2–3 |
| 1.8 | Code colours | A maintained highlighting crate; colours are tokens | 1.5 |
| 1.9 | Text of a streaming reply | Layout kept per paragraph; new text lays out the last paragraph only | 2–3 |
| 1.10 | Selecting and copying text | Text marked selectable; a selection from any text to any text in order; copy follows paragraphs, list marks and table cells; Cmd+A and Cmd+C with no field in focus; copy as Markdown from a reply | 6–8 |

**Done when:** a conversation of 6,000 messages opens, scrolls to both ends and streams a reply with memory and frame time that do not grow with its length; text from two messages can be selected and pasted elsewhere.

### 2. Typing in any language, and assistive tools (about 3 weeks)

| # | What | How | Days |
|---|---|---|---|
| 2.1 | Input methods | The view answers the system's text input protocol itself: surrounding text, replacement ranges, clause marks; a composition replaces the selection. Scripts for Vietnamese (Telex), Chinese (Pinyin) and Japanese run in the gate | 5–8 |
| 2.2 | VoiceOver | Roles, names and states from elements; text runs and the selection in fields; a paragraph as one node; streamed text announced; set size and position for rows of a long list. The tree is built only while a tool listens. Checked by hand with VoiceOver, then held by tree snapshots | 6–8 |
| 2.3 | Rich clipboard | HTML, RTF, pictures and files in and out; what comes in is cleaned | 3–4 |
| 2.4 | Spelling | The system's checker off the main thread; marks and suggestions | 3 |

**Done when:** a sentence typed with Telex, including the space that ends a word, is exactly what was meant; a conversation can be read and answered with VoiceOver alone.

### 3. A whole app (about 7 weeks)

| # | What | How | Days |
|---|---|---|---|
| 3.1 | Shortcuts | `mod+k` style chords, for the window or for the subtree in focus | 2 |
| 3.2 | Anchored placement | An element placed beside another, flipped and kept inside the window, sized to the room there is | 3–4 |
| 3.3 | A layer above the window's content | Focus held inside and given back; what is under it does not answer; Escape and a press outside close it | 3–4 |
| 3.4 | Components, as behaviour over tokens | Button, switch, checkbox, radio, slider, select, tabs, tooltip, dialog, popover, menu, a section that folds; arrow keys inside a group; typing selects | 8–10 |
| 3.5 | A field that offers choices | A text field with a filtered list under it: fuzzy match, arrow keys, no choice taken while an input method composes. The same list serves `@` and `/` in a message box | 3 |
| 3.6 | Secret fields | Dots, no copy, the text wiped from memory when the field goes | 1 |
| 3.7 | Pictures | PNG, JPEG, WebP, HEIC and GIF through the system, colour managed, decoded off the main thread; mip levels | 2–3 |
| 3.8 | Native menus | App and Edit menus, a context menu, key equivalents | 4–5 |
| 3.9 | Files | Open and save panels; typed drag in, drag out | 5–6 |
| 3.10 | More than one window; a panel that does not take focus | Windows share the GPU and the fonts, each with a state and a tree of its own | 5–8 |
| 3.11 | The system around the app | Notifications with an answer when one is clicked; an item in the menu bar; a shortcut that works from any app; one running copy; links that open the app | 5–6 |
| 3.12 | Find in text | Matches marked without changing layout; the next one scrolled into view | 1.5 |

**Done when:** every screen of the first app exists on weft and is driven by a script in the gate.

### 4. Polish and reach (after the first app ships on it)

- Frame clock from the display, with a vsync choice; recovery when the GPU is lost.
- Reuse of unchanged paint; several damage rectangles.
- A GPU path primitive: clips and masks by a path, animated strokes.
- Text: decoration styles, font features, direction per paragraph, dithered and conic gradients.
- Words in other languages: message catalogs checked when the app is built, plurals, numbers and lists by locale, right-to-left layout.
- What the person set in the system: larger text, less transparency, more contrast, the accent colour; wide colour.
- Moving through text that is not in a field with the caret and the keyboard.
- Tokens and literal values changed while the app runs, with no rebuild.
- A record of frames: what each cost and why; a film of a script.
- A diff view; a split view; a tree and a table of data that build only the rows in view; dragging between windows and out of them.
- Small components: a notice that leaves by itself, a card on hover, a number field, a segmented choice.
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
| A release binary of the first app | under 15 MB |
| Crates in a release build of the first app | under 250 |
| Lines of the engine | under 60,000 |
| Screens with a script in the gate | all |

## What weft will not build

- A second text stack: fonts, shaping and line breaking stay the system's.
- Markup and stylesheets: a screen is code and the look is tokens.
- A scripting runtime, a diagram renderer, a maths renderer, effects for show.
- Sound and video players.
- A page of static HTML written out from a running app.
- A colour picker, a shortcut recorder, a graph editor.
- Windows, Linux, web and mobile hosts before the first app is done on macOS.

## Rules for this work

- Built from public documentation (Apple's, ARIA, Unicode) and open-source crates.
- Ideas may come from anywhere; code is written here.
- A capability comes with the script and the test that show it.
