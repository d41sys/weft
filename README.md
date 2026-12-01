# weft

A small engine that draws a native app on the GPU, on macOS, Windows and Linux (X11 and Wayland). A screen is Rust code: a function from the app's state to a tree of elements, styled by the tokens of a theme.

```mermaid
flowchart TB
  APP["App (gallery)"] --> CO["weft<br/>elements, view, runtime: keys, flex layout, input, focus, tokens, motion, scripts"]
  CO --> PF["weft-platform<br/>winit window · wgpu surface · offscreen pictures"]
  CO --> TX["weft-text<br/>fonts, shaping, line breaking, glyph raster: CoreText on macOS, a portable engine elsewhere"]
  CO --> GX["weft-gfx<br/>wgpu renderer: SDF shapes, shadows, gradients, glyph atlas, layers, filters, backdrop blur, damage"]
  CO --> AN["weft-anim<br/>easing, springs"]
  PF --> GX
  TX & GX & AN & ED["weft-edit<br/>text editing model"] --> BS["weft-base<br/>geometry, colour, transform, filter, easing"]
```

| Crate | Role |
|---|---|
| `weft-base` | Shared value types |
| `weft-text` | Fonts and text: CoreText on macOS; elsewhere (and on macOS with the `portable` feature) system font files, HarfBuzz shaping, bidi and line breaking in Rust, and a bundled font |
| `weft-gfx` | `DisplayList` → pixels with wgpu (Metal, DX12 or Vulkan); redraws only the changed region |
| `weft-anim` | Timing functions and springs |
| `weft-edit` | Caret, selection, undo and IME model for text fields |
| `weft-platform` | Runs a scene in a window, or draws a display list offscreen |
| `weft` | Elements, the view, the runtime, the theme, motion and scripts |
| `weft-md` | Markdown as elements: finished blocks kept, the open one repaired, tables, coloured code |
| `weft-gallery` | A page for each thing `weft` can do, with a script for each |

## Run

```sh
cargo run -p weft-gallery                                   # a window
cargo run -p weft-gallery -- --snap out.png --size 1100x760 # a picture, no window; add --dark
cargo run -p weft-gallery -- --tree                         # the elements as JSON
cargo run -p weft-gallery -- --script gallery/scripts/layout.weft   # a script, no window
cargo test --workspace                                      # runs every script against its snapshots
```

A script is a text file of steps (`press`, `key`, `type`, `tick`, `expect`, `snapshot`, …); the first line that is not true stops it with its file and line. The commands are listed in the `script` module of `weft`. `WEFT_UPDATE_SNAPSHOTS=1` writes the snapshots a script compares with; `WEFT_NO_GPU=1` compares trees alone. `WEFT_FONTS=bundled` sets all text with the font that ships with `weft-text` and none of the system's, which is what makes text the same on every machine: the trees of the portable engine in `tests/snapshots/portable` are made that way, and CI runs Linux and Windows with it. A script line may begin with `coretext:` or `portable:` to run on that text engine only, for the places that depend on how text is set.

## Writing an app

The state is a plain struct and the view is a function from it to elements. A handler gets `&mut State`; the runtime runs the view again when the state changed. The view's second argument carries the theme, the window's size, the display scale and reduced motion.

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

A handler that needs the window takes a second argument, an `Act`, through the `_with` form of the handler (`on_press_with`, `on_hover_with`, `on_drag_with`, `on_wheel_with`, `on_key_with`). It can move the focus, choose the scheme or the theme, turn reduced motion on or off, copy text, ask for an element, the end of a scroll view or a row of a long list to be scrolled into view, and ask for a frame:

```rust
text("Dark")
    .key("dark")
    .focusable()
    .on_press_with(|_: &mut Counter, a| {
        a.set_scheme(weft::Scheme::Dark); // holds when the system's appearance changes
        a.focus("dark");
    })
```

The window follows the system's light or dark appearance and its reduced-motion setting until the app chooses for itself; `a.set_scheme(weft::SchemeChoice::System)` follows the system again. `Act::copy` writes to the system's pasteboard in a window, and to a clipboard in memory (`Runtime::clipboard`) in tests and scripts.

A paragraph of several runs is `rich([span("plain "), span("bold").weight(700), span("docs").link(url)])`: one text that wraps as a whole, shaped once. A run can have a weight, slant, colour, size, the theme's monospace family, an underline, a strike and a highlight behind it. A link is hit where its letters are (on each line it wraps to), takes Tab and Enter, shows a pointer and an underline under the pointer, and is a child of the paragraph in the tree. What it does is the paragraph's `on_link(|state, act, url| ..)`; with none, nothing happens. Every text element, `text()` too, takes `line_height`, `text_align`, `max_lines` (the last line ends in "…") and `wrap(false)`.

A box that scrolls says so: `.scroll_y()`, `.scroll_x()` or `.scroll()` on a box with a size of its own, and `.stick_to_end()` for a log that follows what is added. The offset belongs to the kept node, so it survives the view being built again; the wheel, a trackpad, the keys and the overlay bars (sized and coloured by `theme.scrollbar`) move it, and what is being read stays where it is when something above it changes height. A long list is `list(key, count, row_key, row)`: the view says how many rows there are and how to make row `i`, and only the rows in and around the view are built, measured and kept, so ten thousand rows cost a few hundred elements (`Runtime::stats()` counts `rows_built` and `elements_alive`). `Act::scroll_to_row` brings a row that is not built into view.

Where a scroll view is: `.on_scroll(|state, scroll| ..)` (on a scroll view or a list's scroller; `on_scroll_with` takes an `Act` too) runs once when the layout first settles and again whenever the offset, the content, the viewport or whether it is at its end changes, with a `ScrollState { offset, content, viewport, at_end }`; `cx.scroll(key)` gives the view the same numbers (it runs again only when the answer changed) and `Runtime::scroll_state(key)` gives them to a test. `Act::scroll_to_row(list, index, Align::Start | Center | End)` puts a row at the start, the middle or the end of the view (`Align::Stretch` moves the least that shows it). A text field's caret is placed by the app with `Act::set_caret(key, byte)` and `Act::set_selection(key, from, to)`, after the view has run with the text set in the same handler and without moving the focus (ask for that with `act.focus(key)`).

A box that grows while a reply streams into it says `.ease_height(motion)`: when the height its content asks for changes it takes the new one over the motion, a log that sticks to its end stays on it through every frame of the growth, a reader who scrolled up is not moved, and a width that changes (a resize) or the first height it has is taken at once. `weft-md` does it for each `Markdown` message with the theme's gentle spring (`Markdown::ease(false)` turns it off). The runtime draws a frame only while something moves, so a window with the reply between two pieces draws none. `Runtime::trace_frames(Some(sink))`, or the environment variable `WEFT_FRAME_TRACE` (`1` for stderr, else a file to append to), writes a line of JSON for each frame with the milliseconds of its phases (`view`, `rows`, `place`, `solve`, `collect`, `settle`, `targets`, `paint`, `advance`) and what it did (`views`, `layouts`, `texts_shaped`, `rows_built`).

Per-corner radius is `.radius_corners([top left, top right, bottom right, bottom left])` (`.radius(r)` is all four, and each animates); `.letter_spacing(px)` adds room after each letter of a text or a run; `Family::Serif` (`.family(..)`, `span(..).serif()`) sets text in the theme's `family_serif`, the system's serif. A tooltip wraps at 280 px or at `.tooltip_max_width(px)` and shows on a disabled element too.

Room outside a box is `.margin(px)`, `.margin_xy(x, y)` or `.margin_edges(Edges { .. })`, and `.align_self(Align)` puts one child on the cross axis where it likes whatever its parent's `.align` says. `.z_index(n)` orders siblings for drawing and for the pointer (the later one is on top when the numbers are equal). `.rotate(degrees)` and `.scale(f)` / `.scale_xy(x, y)` turn and scale a box about its centre when it is drawn: layout does not see them, a press lands where the box is drawn, and the bounds in the tree are those of the drawn box. A background can be `.linear_gradient(angle, stops)` (the angle turns clockwise from up: 0 is up, 90 to the right), `.radial_gradient(stops)` or `.radial_gradient_at(x, y, stops)`, `.blend(BlendMode)` mixes a box with what is behind it, and `.backdrop_blur(radius)` blurs what is behind it inside its rounded corners (under a fill with some transparency it is frosted glass; a turned box blurs its bounding box).

More than one window: `Window::new(title, size, state, view)` is a second runtime with its own state and view; `Act::open_window(&window)` opens it on the same event loop, `Act::close_window(window.id())` or `Act::close()` (from its own handler) closes it, `window.is_open()` says whether it is, and the app ends when the last window closes. A runtime with no window keeps what it opens in memory. `Runtime::register_hotkey("ctrl+alt+cmd+k", |state, act| ..)` registers a chord of the system that works in any program (macOS; `Err` when the chord is taken or the platform has none), delivered through the same queue as a `Proxy`; `unregister_hotkey` gives it back. A menu item that shows a chord, and the chord pressed, go to the window that has the keys when that window (not the first) has a shortcut for the chord (`Scene::shortcut_chosen`), and to the first window otherwise; the application's menu has the system's Services submenu (`Standard::Services`). `Act::bring_window_forward(id)` brings a window forward when it is open but behind the windows of other programs or minimised (out of the Dock, in front with the keys, the application made active unless the window is `non_activating`), and `Act::show_main_window()` does the same for the first window, opening it again if it was closed. `WindowPlace::PointerScreenAnchored { anchor, x, y }` puts the `anchor` point of a window (`Anchor::TOP` is the middle of its top edge) at `x` and `y` of the visible frame of the screen the pointer is on: `Anchor::TOP, 0.5, 1.0 / 6.0` is a launcher whose top edge is a sixth of the way down, centred.

Rows of columns are `el().grid([Track::Auto, Track::Fr(1.0)])`: a column of text is as wide as its text, shrinks towards its longest word when the room is short, and a row is as tall as its tallest cell.

Limits: `.min_w`, `.max_w`, `.min_h`, `.max_h` and `.aspect(w / h)` bound a size; a box that fills its room up to a most is `.w_full().max_w(720.0)`, and its parent's `align(Align::Center)` puts it in the middle. An element can have several shadows, `.shadows([high, ring])` (the first is on top); `.shadow(s)` is one. `.show_on_hover()` draws an element only while the pointer is over its parent or the focus is in it. A row whose children flow to the next line when they do not fit is `wrap_row()`: `.gap(g)` is between items and between lines, and `.line_gap(g)` sets the space between lines alone; the row is as tall as its lines, and each line as tall as its tallest item.

Another thread can change the state: `Runtime::proxy()` gives a `Proxy<State>` (`Send + Clone`) whose `send(|state, act| ..)` queues a change for the window's thread and wakes the window; nothing polls, and a window that is not sent to draws no frames. `weft::run_with(title, size, state, view, |rt| ..)` runs a window after setting up its runtime: `rt.set_themes(light, dark)` gives the theme of each appearance (the system's changes, `set_dark`, `set_scheme` and a script's `dark on` pick from them), `rt.proxy()` and `rt.on_key_window(|state, act, key| ..)`, which hears the keys that nothing in the window took, with a focused element or none.

`Motion::ease(0.9).repeat(Repeat::Forever, true)` plays a motion again and again (`Repeat::Times(n)` ends at the view's value; the second argument runs it back and forth). Under reduced motion it does not play, it holds the middle of its two values, and a window that is hidden does not draw it. The root of a view takes `on_key` as any element does, and hears keys while nothing has the focus. `cx.is_focused(key)` and `cx.focus_within(key)` say where the focus is; the view runs again for a change of focus only if it asked, and only if the answer it was given changed. A script's `settle` does not wait for a motion that repeats for ever: it leaves it going and the next step sees it at the moment the rest came to rest (`Runtime::is_settling` is `is_moving` without them).

`weft-md` draws Markdown. `Markdown::new()` keeps the text; `push_str` adds to it as a reply streams, and `view(cx)` returns the elements. A block that is finished is parsed once and built through `memo`, so adding text parses and shapes only the last block. What has not been closed is drawn as if it were: `**bold`, a half link, an open fence, a table row still being typed. Code is coloured by a tokeniser for each of eighteen languages, one line at a time, from the theme's `code` colours. A table is a grid; its box clips what does not fit. Everything is styled from theme tokens (`prose`, `code`), and `on_link` decides what a link does, in a paragraph, a heading, a list, a quote or a table. A picture that is a paragraph of its own (`![alt](address)`) is its description as text until the app sets `Markdown::on_image`, which gets the address as written and returns the `Picture` to show (a screen reader hears the alt text) or `None`; nothing is fetched by the message, and `image_max_height` caps how tall it is drawn. `Markdown::style(MdStyle { .. })` picks between looks: a quote with a bar or on a soft panel (`Quote`), a block of code with or without a line round it (`code_border`) and a strip that is always there, shown on hover or left out (`CodeHeader`), and a table ruled all round or only under its header (`TableRules`). The `prose` tokens set the margins and the letter spacing of headings (`heading_tracking` by level, `heading_trackings(px)` for all), the margin round rules, the room in quotes, code and table cells, a quote's text colour and the type of a cell; `Markdown::prose(..)` gives one message tokens of its own.
A text field is `text_field(key)` (one line) or `text_area(key)` (many). The app owns the text: `.value(&state.text)` says what it is and `.on_change(|state, act, new_text| ..)` hears every change a person makes; the caret, the selection, the undo history, the scroll and a composition in progress live on the kept node. A value the view sets that differs from the node's replaces it, with the caret kept where it was. The look is the view's (`pad`, `fill`, `border`, `radius`, `font_size`); the core draws the text, the caret (it blinks on the motion clock, and a focused field is the only thing that keeps the window drawing, once per blink), the selection from `theme.colors.selection`, a `placeholder` in the muted colour and the focus ring. Options: `read_only`, `max_len` (graphemes), `on_submit`, `min_rows` and `max_rows` (an area grows between them, then scrolls), `submit_on_enter` and `select_all_on_focus`. Enter submits a field; in an area it starts a line, and Cmd+Enter submits (`submit_on_enter` swaps them, with Shift+Enter for the line). Editing follows the Mac: Alt moves and deletes by word, Cmd by line and to the ends of the text, Shift extends, Cmd+Z and Shift+Cmd+Z undo and redo (typing is grouped by the runtime clock, so a pause starts a new step), Cmd+C, X, V and A use the same clipboard as `Act::copy`, a double click selects a word and a triple click a paragraph, and a drag grows the selection by that unit. An emoji with a skin tone or a letter with combining marks is one step and one delete. An input method composes through `Runtime::ime_preedit`, `ime_commit` and `ime_cancel` (the window forwards its events and tells the system where the caret is with `ime_cursor_rect`); the composition is underlined at the caret, is not part of the value, and does not call `on_change` until it is committed. Scripts have `type`, `paste`, `select-all`, `dblclick`, `tripleclick`, `shift-click`, `ime-preedit`, `ime-commit` and `ime-cancel`, and `expect` reads a field's `value`, `placeholder`, `selection`, `caret` and `preedit`. A secret is a `text_field(key).masked(true)`: it draws one dot for each character; Cmd+C and Cmd+X do nothing (what is on the clipboard stays), a double click and Alt+arrow take all of the text, no spelling is checked, no input method is given the field (`ime_cursor_rect` is `None`, so the window turns the system's input methods off, as a secure field does), and an assistive tool is told it is a password field (`Role::Password`) with no value and no text. The app owns the show toggle: `.masked(!state.show)`. The tree dump says `masked` and `length` in place of `value`; scripts `expect` them. A text area cannot be masked.

Spelling: an area is checked for misspelled words, a field of one line when it says `.spellcheck(true)` (`.spell_lang("vi")` names the language; none lets the checker choose). Once typing has paused for `SPELL_PAUSE` (0.4 s of the runtime clock) the text goes to a `Speller` off the main thread, and the words it says are wrong get a dotted wavy line in `theme.colors.misspelled`; the answer is used only if the text is still what was checked, the marks follow later edits, the word the caret is in is left alone until it leaves, and a composition is never checked. A window has the system's checker (`NSSpellChecker`); `Runtime::use_speller` takes a `WordList` for tests and scripts (`speller en: the cat | vi: xin chào`, `expect-misspelled`, `expect-clean`). `Runtime::suggestions_at` and `Act::replace_word` are what a menu on a word needs. The accessibility tree does not carry the marks yet: accesskit flags a whole node, and a node is a line.

Text that is not in a field is selected where an element says `.selectable()` (a page, a `Markdown` view, a list): a press and a drag run from any selectable text to any other, in the order of the tree; two clicks select a word, three a paragraph, Shift+click grows it, a press elsewhere clears it, and a drag at the edge of a scroller scrolls it on the runtime clock. The selection is an anchor and a focus, each a path of keys and a count of graphemes, so it survives rows being unbuilt and built again; the highlight is drawn for what is built. Cmd+C (or `Act::copy_selection`) copies plain text that follows the structure: a blank line between paragraphs, list marks, tabs between table cells, link text. `Act::copy_selection_markdown` copies the Markdown the blocks were written in (`Markdown` tells each block where its source is). A list copies the text of rows that are not built through `.row_text(|state, i| ..)`; without it only what is built is copied. Cmd+A selects all in the scroller that has the focus, or in the window.

An overlay is `overlay()` written where it belongs in the view, usually beside the element it opens from: `.anchor(key)` places it against that element, on `.side(Side::Bottom)` and flipped to the other side when the room is short, kept inside the window and made no taller than the room (`place` is the pure function behind it). The runtime draws it above everything, not cut by any scroll view or clip it was written in, in a row of a `list` or a `memo` part too (in a row it is gone with the row when a long scroll leaves it unbuilt, and its `.on_dismiss(..)` runs); what is under it does not hear the pointer, Tab stays inside it, a press outside it and Escape call its `.on_dismiss(..)` (which closes it by changing the state), the focus moves in when it opens (`.initial_focus(key)`, else the first thing that can take it) and goes back to what had it when it is gone. Roles `Dialog`, `Menu`, `MenuItem`, `ListBox`, `Option`, `ComboBox` and `Tooltip` reach assistive tools. `menu(cx, key, anchor, items, close)` and `select(..)` are built on it with `.arrow_nav(Nav::Vertical)`, which makes any group of focusable elements move by the arrow keys, Home and End and find an item by typing its first letters (a second's pause starts the word again); a menu item shows the chord of an app shortcut in its right column. `.tooltip("text")` on an element shows a hint after the pointer has rested on it for `theme.motion.tooltip_delay` (0.5 s); a press, a key or the wheel hides it, and reduced motion only takes its fade away.

A secondary press (the right button, Ctrl and the primary button on macOS, the Menu key, Shift+F10) runs the `.on_context_menu(|state, ev| ..)` of the innermost element that has one, from the element under the pointer outward or, for a key, from the focus outward; `ev.at` is the pointer (for a key the lower left corner of the focused element, or the caret in a field) and `ev.keyboard` says which. The handler changes state that makes the view show `context_menu(cx, key, ev.at, items, close)`, a `menu` that opens with its top left corner at the point. A text field with no handler around it has a menu of its own: Cut, Copy, Paste and Select All, which are disabled when the field cannot do them. A script does it with `secondary-press-at x y`, `key ContextMenu` or `key F10 shift`.

`Act::open_panel(tag, OpenOptions)` and `Act::save_panel(tag, SaveOptions)` show the system's panels (a sheet on the window) and return at once; what was chosen, or that the person cancelled, comes to the function given to `Runtime::on_file_choice`, on the main thread through the same queue as a `Proxy`. Files dragged onto the window come to `.on_drop(..)` as `Enter`, `Leave` and `Drop` with their paths and the pointer's place; the window has no drag position from the system, so the pointer is looked at every 33 ms while a drag is over it. A runtime with no window keeps panel requests (`pending_panels`, `answer_panel`) and links (`opened_urls`), and scripts say `drop-hover`, `drop-leave`, `drop`, `expect-panel`, `panel-pick`, `panel-cancel` and `expect-opened`. `Act::open_url(url)` hands a link to the default handler; an address with no scheme or a `file:` one is not opened. `Runtime::set_shortcuts(Shortcuts::new().bind("mod+k", "palette", |s, act| ..))` makes a chord run its action when no focused element took the key; `mod` is Command, and `Cx::shortcut("palette")` gives the chord as a menu shows it (`⌘K`).

An element with `.draggable(payload)` is carried by the pointer after a 4 px move and dropped on an element with `.on_item_drop(..)`, which hears the payload and where in the target the pointer was (`ItemDrop`, with `after_y` and `after_x` for the half it was in); Escape cancels it. `Reorder::new(key, len, on_move)` and `.item(cx, index, label, el)` make a list that is reordered by it, with a 2 px insertion line keyed `<item>:line`, and by Alt with the arrows, Home and End on the focused item; `move_item` moves an element of a `Vec`. `Cx::drag()` tells the view what is held and over what. `on_double_click` runs after the press handler of a second press close to the first, and `Act::clicks()` is the count. `Shadow::inset` draws inside the box over its fill. A field's caret and selection come to `.on_select(..)` and to `Cx::selection(key)` as byte positions (`FieldSelection`; a masked field reports none), and `Runtime::selection_of(key)` reads them in tests. `SelectOption::new(label).disabled(true)` in `select` is skipped by the keys and takes no press; an `overlay().no_focus()` leaves the focus in the field it is against and is dismissed by Escape or a press away from the field. `Role::Alert` and `Role::Status` are live regions told to assistive tools when they appear or change, `disclosure(cx, key, summary, open, on_toggle, body)` is a summary that shows its body with the expanded state in the tree, and `disclosure_with(key, summary_row, open, on_toggle, body)` does the same under a row of the app's own, with its own chevron, which keeps the key `{key}/summary`, the focus, Enter and Space and the expanded state, `text_area(..).resizable(min, max)` has a corner handle, and `.sticky_top()` or `.sticky_rows(n)` keeps a header at the top of the scroll view while its parent is in view (inside a virtualised `list` a sticky row is not kept once it leaves the built rows). `Type` has `menu`, `select` and `tooltip` sizes. `image(&Picture)` shows PNG, JPEG, GIF, WebP or HEIC bytes (`Picture::from_bytes`) or a file (`Picture::from_file`; HEIC is read by the system decoder, on macOS only): it is decoded on three worker threads (a picture over 100 million pixels is refused from its header; JPEG and WebP turned upright by their EXIF orientation, anything over 4096 px on a side reduced; the colours of an embedded matrix and curve profile, such as Display P3, converted to sRGB), kept with half-size copies so that a picture drawn small is drawn from the copy nearest its size, kept by its source (the ones no view shows stay until `Runtime::set_picture_cache_limit`, 256 MiB at first, is passed, the longest unshown going first), and placed by `ImageFit::{Contain, Cover, Fill}`; `Cx::picture` and `Runtime::picture_state` say whether it is loading, ready or failed, `Runtime::wait_for_pictures` waits for them in tests, and a script's `settle` does. A GIF or WebP that moves plays for the delay of each frame (a delay under 20 ms is 100 ms) while a view shows it, stops while `set_hidden(true)`, and holds its first frame under reduced motion; `Runtime::is_animating` is true while one plays, `is_settling` is not, and `frame_delay` says when the next frame is due.

`core/examples/hello.rs` and `tokens.rs` are small apps with scripts; `core/examples/long.rs` is a log of thousands of wrapped rows and `md/examples/conversation.rs` a conversation of Markdown messages in a long list, each with a headless `--bench` and a headless `--stream` that plays a reply into the last message at a rate; `gallery/` is a larger one.

A window that has drawn nothing for two seconds gives back the layer textures a busy one keeps for its next frame (the event loop is told when to wake for it, and does not poll) and makes them again when a layer next draws. `Renderer::usage()` says what is held.

## Systems

macOS is the reference. Windows and Linux use the same engine, runtime and renderer; what the window library gives (windows, resize, display scale, drag and drop, input methods, accessibility) works on all of them, and what only macOS has is marked. "No" answers with nothing (`None`, `false`, an empty list) or an `Err` that says why. Hazards and what a new host must answer: [PORTING.md](PORTING.md).

| | macOS | Windows | Linux (X11 / Wayland) |
|---|---|---|---|
| GPU | Metal | DX12 (Vulkan) | Vulkan (GLES) |
| Text engine | CoreText | portable | portable |
| Window, frame, resize, display scale | yes | yes | yes (Wayland: fractional scale as the compositor gives it) |
| Input methods | full (marked text, replacement ranges) | preedit and commit from `Ime` events; no replacement ranges | as Windows |
| Shortcut key | Command | Control | Control |
| Accessibility | yes | yes (UI Automation) | yes (AT-SPI) |
| Clipboard text, HTML | yes | yes | yes (Wayland: needs the data-control protocol, else XWayland) |
| Clipboard picture, files | yes | yes (one form, with its text) | yes (as Windows) |
| Clipboard RTF | read | no | no |
| File dialogs | sheet | common dialogs, not tied to the window | desktop portal, not tied to the window |
| Files dropped on the window | yes | yes | X11 yes; Wayland no (not in the window library) |
| Pointer during an outside drag | yes | yes | no (the last known place) |
| Open a link | yes | yes | yes (`xdg-open`) |
| Reduce motion | yes | yes | GNOME setting (`gsettings`) |
| Menu bar | native | native window menu; chords handled by the host | none; chords handled by the host |
| Window level, borderless, placement | yes | always-on-top, borderless, placement | X11 yes; Wayland: the compositor places and stacks |
| Window that does not take the keys | yes (panel) | no: only not activated when opened | no: as Windows |
| Status item, Dock badge | yes | no | no |
| System-wide hot keys | yes | no (`Err`) | no (`Err`) |
| Spell checking | yes | no | no |
| Self-drive (`WEFT_SELF_DRIVE`) | yes | refused | refused |

Not run on real Windows or Linux sessions yet: the window-library and system paths in this table beyond what builds and the headless tests cover; see PORTING.md.

## Status

Early. A screen is elements built in code, styled by the tokens of a theme ([ROADMAP.md](ROADMAP.md), phase 0). The markup and stylesheet front it replaced is gone. Scrolling, long lists, text fields, selecting and copying text, overlays, menus, selects, tooltips, file panels and dropped files are in.

## Licence

Apache-2.0. See [LICENSE](LICENSE).
