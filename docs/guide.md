# App Developer Guide

How to build applications with Weft: state and views, layout, styling, text editing, streaming Markdown, `weft-kit` components, overlays, accessibility, internationalisation, and host integration.

## Contents

- [State, views, and actions](#state-views-and-actions)
- [Layout, scrolling, and virtualised lists](#layout-scrolling-and-virtualised-lists)
- [Styling, effects, and motion](#styling-effects-and-motion)
- [Rich text, selection, and find](#rich-text-selection-and-find)
- [Text fields, IME, spelling, and marks](#text-fields-ime-spelling-and-marks)
- [Markdown (`weft-md`)](#markdown-weft-md)
- [Components (`weft-kit`)](#components-weft-kit)
- [Overlays, menus, and tooltips](#overlays-menus-and-tooltips)
- [Files, drag and drop, shortcuts, and images](#files-drag-and-drop-shortcuts-and-images)
- [Accessibility](#accessibility)
- [Languages, RTL, and formatting](#languages-rtl-and-formatting)
- [System integration](#system-integration)
- [Examples](#examples)

---

## State, views, and actions

Application state is a plain Rust struct, and the view is a function from `(&State, &Cx)` to `El<State>`. Event handlers mutate `&mut State`; the runtime re-runs the view when state changes. `Cx` provides the active theme, window size, display scale, and reduced-motion preference.

```rust
use weft::{Cx, El, col, text};

struct Counter(u32);

fn view(s: &Counter, _: &Cx) -> El<Counter> {
    col()
        .pad(16.0)
        .child(text(format!("{} presses", s.0)))
        .child(text("press me").key("press").on_press(|s: &mut Counter| s.0 += 1))
}

fn main() -> Result<(), String> {
    weft::run("counter", (320.0, 200.0), Counter(0), view)
}
```

### Window actions (`Act`)

Handlers that interact with the runtime use the `_with` variants (`on_press_with`, `on_hover_with`, `on_drag_with`, `on_wheel_with`, `on_key_with`) and receive an `&mut Act`:

```rust
text("Dark")
    .key("dark")
    .focusable()
    .on_press_with(|_: &mut Counter, a| {
        a.set_scheme(weft::Scheme::Dark); // holds across OS appearance changes
        a.focus("dark");
    })
```

- `a.set_scheme(weft::SchemeChoice::System)` returns to following OS light/dark appearance.
- `Act::copy` writes to the OS pasteboard in a window and to an in-memory clipboard (`Runtime::clipboard`) in tests and scripts.
- `Act::mods()` reports held modifier keys during a press; `Act::clicks()` reports multi-click counts (`on_double_click` runs after the second press); `Act::apple_keys()` and `Runtime::set_apple_keys` control platform key habits.

### Background threads and runtime setup

Use `weft::run_with(title, size, state, view, |rt| ..)` to configure the runtime before opening the window:

- `rt.proxy()` returns a `Send + Clone` `Proxy<State>`. Calling `proxy.send(|state, act| ..)` queues a state update onto the UI thread and wakes the window without polling.
- `rt.set_themes(light, dark)` supplies custom light and dark themes.
- `rt.on_key_window(|state, act, key| ..)` handles keys not consumed by any element. The view root's `on_key` also receives keys when nothing is focused.

---

## Layout, scrolling, and virtualised lists

### Flex, grid, and wrapping rows

- `col()` and `row()` lay out flex children with `.gap(px)`, `.pad(..)`, `.margin(..)` / `.margin_xy` / `.margin_edges`, `.align(..)`, `.justify(..)`, and `.align_self(Align)`.
- `el().grid([Track::Auto, Track::Fr(1.0)])` builds CSS-style grids where text columns size to content, shrink toward their longest word when constrained, and rows match their tallest cell.
- `wrap_row()` flows children onto multiple lines with `.gap(g)` and `.line_gap(g)`.
- Size bounds: `.min_w`, `.max_w`, `.min_h`, `.max_h`, `.aspect(w / h)`, and `.w_full().max_w(720.0)`.
- `.z_index(n)` orders siblings for both paint and hit testing.

### Scrolling and virtualised lists

- Make any sized box scrollable with `.scroll_y()`, `.scroll_x()`, or `.scroll()`. Add `.stick_to_end()` for logs/chats that stay pinned to the bottom while content streams in without disturbing users who scrolled up.
- Scroll offsets persist on keyed nodes across view rebuilds, preserving reading position when content above changes height. Scrollbars read styling from `theme.scrollbar`.
- `.sticky_top()` and `.sticky_rows(n)` pin headers inside scroll views (within a virtualised `list`, sticky rows stay pinned while built).
- `list(key, count, row_key, row)` virtualises long collections: only rows in and near the viewport are built, measured, and retained (`Runtime::stats()` reports `rows_built` and `elements_alive`).
- `Act::scroll_to_row(list, index, Align::Start | Center | End | Stretch)` scrolls unbuilt rows into view.
- Observe scroll state with `.on_scroll(|state, scroll| ..)` / `on_scroll_with`, `cx.scroll(key)`, or `Runtime::scroll_state(key)` (`ScrollState { offset, content, viewport, at_end }`).

### Smooth streaming growth

`.ease_height(motion)` animates container height changes (such as streaming AI replies) while keeping `.stick_to_end()` anchored and applying resizes or initial heights immediately. `weft-md` enables this by default with `theme.motion.spring_gentle` (`Markdown::ease(false)` disables it).

---

## Styling, effects, and motion

- **Radii and shadows:** `.radius(r)` or `.radius_corners([tl, tr, br, bl])` (animatable); `.shadow(s)`, `.shadows([high, ring])`, and `Shadow::inset`.
- **Gradients and compositing:** `.linear_gradient(angle, stops)` (0° up, 90° right), `.radial_gradient(stops)`, `.radial_gradient_at(x, y, stops)`, `.blend(BlendMode)`, and `.backdrop_blur(radius)` (frosted glass clipped to rounded corners).
- **Transforms:** `.rotate(degrees)`, `.scale(f)`, and `.scale_xy(x, y)` transform around the element's centre during paint and hit testing without altering layout.
- **Hover visibility:** `.show_on_hover()` displays an element only while its parent is hovered or contains focus.
- **Repeating motion:** `Motion::ease(0.9).repeat(Repeat::Forever, true)` (or `Repeat::Times(n)`) loops or ping-pongs. Under reduced motion it holds the midpoint; hidden windows pause animation. Script `settle` waits for finite motions (`Runtime::is_settling`) without blocking on infinite repeats.
- **Focus queries:** `cx.is_focused(key)` and `cx.focus_within(key)` re-run the view only when their boolean result changes.

---

## Rich text, selection, and find

### Rich paragraphs and inline elements

`rich([span("plain "), span("bold").weight(700), span("docs").link(url)])` shapes and wraps multi-run text in one pass.

- Spans support weight, slant, colour, size, `.serif()` (`Family::Serif`), monospace, `.letter_spacing(px)`, underline, strikethrough, background highlight, and `Span::nowrap()`.
- Links hit-test per wrapped line, participate in Tab/Enter navigation, appear in the accessibility tree, and invoke `.on_link(|state, act, url| ..)`.
- All text elements support `line_height`, `text_align`, `max_lines` (with ellipsis), and `wrap(false)`.
- `.trailing(el)` on `text(..)`, `rich(..)`, or text fields places an element at the end of the last line if it fits, or aligned to the end beneath it (skipped by text selection/copy).
- `inline_box(w, h)` and `inline_image(&picture, w, h)` flow inline inside `rich(..)` runs.

### Non-field text selection

Mark any subtree `.selectable()` (pages, `Markdown`, or `list`s) to enable cross-element drag selection, double-click word selection, triple-click paragraph selection, Shift-click extension, and edge auto-scrolling.

- Selections store keyed anchor/focus paths and grapheme offsets, surviving virtualised row recycling.
- `Cmd+C` (`Act::copy_selection`) copies structured plain text (blank lines between paragraphs, list markers, tab-separated table cells); `Act::copy_selection_markdown` copies original Markdown source.
- Provide `.row_text(|state, i| ..)` on `list` so unbuilt rows participate in copy and find. `Cmd+A` selects all within the focused scroller or window.

### Find in page

- Search selectable text with `Runtime::find(query, &FindOptions)`, `find_next`, `find_prev`, `find_clear`, `find_status` (and matching `Act::find*` methods). `Runtime::on_find` reports total and current match indices.
- Default search folds case, accents, and character width (`FindOptions` toggles each). Matches inside unbuilt list rows are discovered via `row_text`, built on demand, and scrolled to centre.
- Bind `mod+f` via `Shortcuts` to open your find bar. Script steps: `find`, `find-next`, `find-prev`, `find-clear`, `expect-match-count`, `expect-match-current`.

---

## Text fields, IME, spelling, and marks

`text_field(key)` (single-line) and `text_area(key)` (multi-line) are controlled inputs: the app owns `.value(&state.text)` and receives edits in `.on_change(|state, act, new_text| ..)`, while caret, selection, undo history, scroll, and IME composition live on the retained node.

### Options and editing behaviour

- Options: `placeholder`, `read_only`, `max_len` (graphemes), `on_submit`, `min_rows` / `max_rows`, `submit_on_enter`, `select_all_on_focus`, `resizable(min, max)` (on `text_area`), `plain()`, `trailing(el)`.
- Callbacks: `on_blur`, `on_history` (can undo/redo), `on_select` / `Cx::selection(key)` (`FieldSelection`), `on_mouse_down`, `on_mouse_up`, `on_paste_text`.
- Programmatic selection: `Act::set_caret(key, byte)` and `Act::set_selection(key, from, to)`.
- Platform editing: word/line navigation, time-grouped undo/redo, grapheme-cluster deletion, double/triple-click selection, and clipboard integration.
- **Passwords:** `text_field(key).masked(true)` renders dots, blocks Copy/Cut, selects all on double-click/Alt+arrow, disables spellcheck and IME (`ime_cursor_rect` returns `None`), exposes `Role::Password` without text to assistive tools, and wipes memory on drop.
- **IME:** `Runtime::ime_preedit`, `ime_commit`, `ime_cancel`, and `ime_cursor_rect` handle active composition; field `on_key` is paused while composing.

### Spell checking

`text_area` enables spellcheck by default; opt in on `text_field` with `.spellcheck(true)` and optional `.spell_lang("vi")`. After `SPELL_PAUSE` (0.4 s), words are checked off the main thread via `NSSpellChecker` on macOS (or `WordList` via `Runtime::use_speller` in tests/scripts) and underlined in `theme.colors.misspelled`. Use `Runtime::suggestions_at` and `Act::replace_word` for context menus.

### Structured marks

`.marks(&[Mark])` with `.on_marks` turns byte ranges into atomic tokens (mentions, files, links):

- Caret, Backspace/Delete, word movement, and selection treat marks as single units.
- `Mark::new(range, kind, payload)` supports `.concealing(label)`, `.named(name)`, `.on_mark_press`, `.on_copy`, and `Act::insert_mark(key, text, mark)`.
- Anchor popovers at the text caret with `overlay().anchor_caret(key)`.

---

## Markdown (`weft-md`)

`Markdown::new()` holds streaming Markdown; append chunks with `push_str` and render with `view(cx)`:

- Completed blocks are memoized so streaming only re-parses and shapes the trailing open block, repairing unclosed syntax (`**bold`, partial links, open fences, partial table rows) cleanly.
- Syntax highlighting covers 49 languages using `theme.code` tokens.
- Supports inline/display TeX math (`$…$`, `$$…$$`), closed `mermaid` flowcharts and sequence diagrams, scrollable tables, task checkboxes (`on_task`), link clicks/hover (`on_link` or `open_links`, `on_link_hover`), and app-provided images (`on_image`, `image_max_height`).
- Links in text the app did not write open only `http:`, `https:`, and `mailto:` addresses by default (`Act::open_link`): in `Mdx`, with `open_links`, in the context menu of a link with no `on_link`, and through `Router::link_handler`. To open other schemes, set `on_link` and call `Act::open_url` for the ones you want.
- Customize appearance with `Markdown::style(MdStyle { .. })` (`Quote`, `code_border`, `CodeHeader`, `TableRules`) and `Markdown::prose(..)`.

---

## Components (`weft-kit`)

`weft-kit` provides 334+ accessible, token-styled components over `weft-core` (browse every one in `weft-gallery`):

- **Chat & composer:** `Composer` (auto-growing input, trailing send button, attachment strip, `paste_transform`, `before_send`) and `Suggest` (caret-anchored fuzzy-matched `@` / `/` command palette).
- **Controls & chrome:** `Button` and `IconButton` (`Primary`, `Secondary`, `Outline`, `Ghost`; 28 / 36 / 44 px heights; `.danger(true)`, `.disabled`, `.loading(true)`), `Popover`, grouped `Select`, `Page`, and scrollable/pinnable/closable `Tabs` (`TabsModel`).
- **Data views:**
  - `Table` (`TableModel`): virtualised rows, sticky header, stable sorting (`sort_rows`), column resize & reorder (pointer and keyboard), multi-select, inline cell `editor`, and full `Grid` accessibility.
  - `Tree` (`TreeModel`) and `FileTree`: keyboard navigation, type-ahead, lazy branch loading (`on_load` / `set_children`), drag-and-drop and keyboard reordering (`TreeMove` / `apply_move`), and `FileKind::of` icons.
  - `Diff` (`DiffModel`): Myers line + inline word diff, unified or split view, syntax highlighting via `weft-md`, folded unchanged hunks, and inline comments (`add_comment`, `on_comment`).
- **Media:** `MediaControls` (play/pause, scrubber, volume, full-window, keyboard shortcuts) and `LevelMeter`.

---

## Overlays, menus, and tooltips

- `overlay()` renders above all clips and scrollers (even from inside a `list` row or `memo`), placed via `.anchor(key)` and `.side(Side::Bottom)` with automatic flipping and viewport clamping. Manages focus trapping, `.initial_focus(key)`, `.no_focus()`, Escape/outside-click `.on_dismiss(..)`, and focus restoration.
- `menu(cx, key, anchor, items, close)` and `select(..)` add `.arrow_nav(Nav::Vertical)`, type-ahead, icons, badges, shortcut columns, checks, danger styling, headings/separators, `.press_through(bool)`, and hover/keyboard `.submenu(items)` with safe-triangle pointer crossing (`theme.motion.submenu_delay`).
- `.tooltip("text")` shows wrapped hints (default 280 px or `.tooltip_max_width(px)`) after `theme.motion.tooltip_delay` (0.5 s), including on disabled elements.
- `.tooltip_when_cut()` on a text with `max_lines` shows all of it in a tooltip, only while it is cut.
- `disclosure` and `disclosure_with` build accessible expandable sections.

### Context menus

Right-click, Ctrl+click (macOS), Menu key, or Shift+F10 triggers `.on_context_menu(|state, ev| ..)` from the target outward, opening `context_menu(cx, key, ev.at, items, close)`. Without a custom handler, Weft supplies default menus for text fields (including spellcheck suggestions), links, images (Copy / Save Image…), and selected text (Copy, Look Up, Share…).

`.selection_action("Quote", |state, act, markdown| ..)` adds an item to the menu of text selected inside that element. The handler gets the selection as Markdown, as `Act::copy_selection_markdown` would copy it, and the clipboard is left alone. The item shows only when the whole selection is in the element, and opens before an `.on_context_menu` of an element around it. Put it on each message of a conversation, not on the `list`: rows that are not built give their `row_text`.

---

## Files, drag and drop, shortcuts, and images

- **File panels & URLs:** `Act::open_panel(tag, OpenOptions)` and `Act::save_panel(tag, SaveOptions)` deliver results asynchronously to `Runtime::on_file_choice`. `Act::open_url(url)` opens an address in its default handler, refusing `file:` and script schemes; `Act::open_link(url)` opens only `http:`, `https:`, and `mailto:`, for links in text the app did not write. `Act::reveal_in_file_manager`, `open_folder`, `preview_file`, `Picture::file_icon`, and `OpenOptions::recent(false)` integrate with OS file managers.
- **External drag and drop:** `.accepts_drop(|payload| Some(DropAction::Copy))` filters `DropPayload::{Files, Text, Url, Picture}`, `.on_drop(..)` receives `Enter`/`Leave`/`Drop`, `Cx::drop_rejected(key)` flags refused targets, and `.draggable_file(path)` / `.draggable_image(&picture)` drag content out of the window.
- **Internal drag and reorder:** `.draggable(payload)` + `.on_item_drop(..)` (`ItemDrop` with `after_x`, `after_y`, `y_third()`) and `Reorder::new(key, len, on_move)` with `move_item` support pointer and Alt+arrow reordering.
- **Shortcuts:** `Runtime::set_shortcuts(Shortcuts::new().bind("mod+k", "palette", |s, act| ..))` binds app-level chords and formats them for menus via `Cx::shortcut("palette")`.
- **Images & gestures:** `image(&Picture)` decodes PNG, JPEG, GIF, WebP, and HEIC (macOS) asynchronously across three worker threads (refusing images over 100 MP, applying EXIF orientation, clamping >4096 px sides, converting embedded colour profiles, generating mip levels, and bounding cache via `Runtime::set_picture_cache_limit`, default 256 MiB). Animated GIF/WebP plays on frame delays and pauses when hidden or under reduced motion. `picture_view(&picture)` provides pinch/zoom/pan, and `.on_gesture(..)` exposes pinch, rotation, and smart zoom.

---

## Accessibility

Every element declares its accessibility semantics once: `.role(..)`, `.label(..)`, `.checked(..)`, `.expanded(..)`, `.selected(..)`, `.value_text(..)`, `.range(..)`, `.invalid(..)`, `.required(..)`, `.busy(..)`, `.current()`, `.vertical(..)`, `.describe(..)`. The tree is built only while an assistive tool or script (`a11y on`) is attached.

- **Structure & relations:** `.heading_level(1..=6)`, landmark roles (`Banner`, `Main`, `ContentInfo`, `Complementary`, `Region`, `Search`, `Form`, `Navigation`, `Feed`), `.role_description(..)`, `.has_popup(..)`, `.autocomplete(..)`, `.controls(key)`, `.labelled_by(key)`, `.described_by(key)`, `.a11y_hidden(true)`, `.focus_when_disabled()`, and `.a11y_action(name, handler)`.
- **Collections & grids:** `.a11y_items(count, |row| Option<usize>)` on virtualised lists; `Grid`, `TreeGrid`, `Tree`, `TreeItem`, `Row`, `Cell`, `ColumnHeader`, `RowHeader` with `.a11y_grid`, `.a11y_row_index`, `.a11y_column_index`, `.a11y_position`, `.tree_level`, `.sort_order`, `.multiselectable`, `.active_descendant`, and `.on_expand`.
- **Live announcements:** `Live::{Polite, Assertive, Off}` and `Act::announce(text, live)` / `Runtime::announce`.

---

## Languages, RTL, and formatting

- **Direction:** `Runtime::set_direction(Direction)` / `Act::set_direction` and `El::dir(..)` support `Ltr`, `Rtl`, and `Direction::Auto`. Logical insets (`pad_start`, `pad_end`, `margin_start`, `margin_end`, `start`, `end`), alignment, scrollbars, overlay `Side::Start`/`End`, `Icon::mirrorable()`, keyboard directions, and `DragEvent::rtl` mirror automatically while physical names (`left`, `right`, `pad_xy`) remain physical.
- **Bidi text:** Unicode bidirectional shaping runs in both CoreText and portable engines with visual caret movement (`Motion::VisualLeft` etc.) and multi-box selection across mixed runs.
- **Strings & formatting:** Override built-in toolkit phrases with `Runtime::set_strings(Strings)` (`weft::strings::key`, `Strings::with`, `with_plural`, `with_language`, `Cx::plural`) and customize number/date formatting with `Runtime::set_formats(Formats)` (`with_number`, `with_date`). Number fields accept Arabic-Indic digits. See `gallery/scripts/rtl.weft`.

---

## System integration

- **Multi-window & hotkeys:** Create secondary windows with `Window::new(title, size, state, view)` and manage them with `Act::open_window`, `close_window`, `close`, `bring_window_forward`, `show_main_window`, and `WindowPlace::PointerScreenAnchored`. Register global chords on macOS with `Runtime::register_hotkey` / `unregister_hotkey`.
- **Notifications:** `Act::notify` / `Act::notify_with(Notification)` support payloads, buttons, inline replies, and permission checks (`on_notification`, `on_notification_event`, `on_notification_permission`, `Act::set_badge`).
- **Shaders and 3D:** `shader(&Shader)` fills a box with a WGSL function of the app's own (`Shader::picture("fn paint(at: vec2f) -> vec4f { .. }")`), and `mesh(&Arc<GpuMesh>, MeshView)` draws triangles with a depth buffer and 4x multisampling, lit or with a `Shader::surface`. The source is checked when the shader is made, and a mistake is an error with its line. `.shader_values([..])` gives it numbers (`value(0)` to `value(63)`) and `.shader_plays(true)` runs `frame.time` without running the view. Corners, opacity, clips and transforms work as on a picture, and one that does not change is not drawn again. `weft_kit::Scene3D` adds a camera to drag. `Shader::effect` with `El::effect` draws an element again from its own picture (`content(at)`), and `Transition::effect(1.0)` in an `exit` takes it away with the shader (`progress()`). Do not make shaders of source you do not trust: a long loop can stall the GPU.
- **Video, sound, and recording:** `video(&Video)` plays files, URLs, or bytes with WebVTT `.captions`, `.poster`, and `Act::video_*` controls (auto-pausing when hidden; autoplay respects reduced motion). `Sound` preloads low-latency audio (`Act::sound_*`). `weft_kit::UiSounds` has 16 interface sounds (`sounds.play(UiSound::Success, act)`), replaceable one by one with `UiSounds::with`; nothing plays unless the app calls it. `Act::request_microphone` and `Act::record_start` record WAV audio (`Runtime::on_recording`, `Cx::recorder()`).
- **Credentials:** `Act::credential_set`, `credential_get`, and `credential_delete` access the OS keychain/credential store off the main thread (`Runtime::on_credential`), wrapping values in zeroizing `Secret`s.
- **App lifecycle:** `Runtime::set_app_id`, `single_instance`, `claim_scheme`, `on_open` (`OpenTarget::{Url, File}`), `on_close_request`, `on_quit` (`QuitReason`), `on_power` (sleep/wake), `Act::set_launch_at_login`, `set_dock_menu`, and `Menu::windows()`.
- **Page address (web):** `page_address()` reads the name after the `#` of the page's address (`None` off the web), `Act::show_address(name)` writes it when the app shows another screen, and `Runtime::on_address(|state, act, name| ..)` hears the browser's Back and Forward, a link and an address typed. The browser keeps the history, so on a page let `on_back` and `on_forward` call `Act::travel(-1)` and `Act::travel(1)`.
- **Fetching (web):** `page_fetch(url, limit, done)` gets the bytes of an address with the browser's own `fetch`; hand them to the state through a `Proxy`. It is there on the web alone: elsewhere a thread of the app can wait for a client of its choice.
- **Window chrome:** `WindowOptions::material(Material::{Sidebar, Content, Popover})` and `El::material`, `full_size_content()` + `Cx::titlebar_inset()` + `El::titlebar()`, `centered()`, `min_size` / `max_size`, `aspect`, `remember(name)`, `Act::minimise` / `toggle_zoom` / `set_full_screen` / `center`, and `Runtime::on_window_state`.

---

## Examples

| Example | Location | Highlights |
|---|---|---|
| Hello | `examples/hello/src/main.rs`, `core/examples/hello.rs` | Minimal spring-animated switch with script verification |
| Tokens | `core/examples/tokens.rs` | Live theme token inspection |
| Long log | `core/examples/long.rs` | Thousands of wrapped virtualised rows (`--bench`, `--stream`) |
| Conversation | `md/examples/conversation.rs` | Streaming Markdown chat log (`--bench`, `--stream`) |
| Gallery | `gallery/` (`weft-gallery`) | Interactive catalog of all 334 `weft-kit` components, and a page per core feature in its Engine group |
