//! Virtualized VT500/ANSI terminal view: [`AnsiTerminal`], [`AnsiTerminalModel`],
//! [`AnsiTerminalLabels`], and [`CursorStyle`].
//!
//! Renders [`weft_tsp::AnsiScreen`] scrollback and active screen rows through [`weft::list`] of
//! [`weft::rich`] styled runs so 2,000-line scrollbacks build only visible rows. Maps ANSI 16,
//! 256-color, and 24-bit RGB attributes with separate light/dark palettes and WCAG AA (`>= 4.5:1`)
//! foreground contrast guards, clickable OSC 8 hyperlinks restricted to safe schemes (`http`,
//! `https`, `mailto`), configurable cursor styles, copy action, tail-pinning (`stick_to_end`),
//! collapsed preview disclosure, keyboard PTY input encoding, bracketed paste, and viewport resize
//! reporting.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, CopySep, Cursor, Cx, El, Family, Justify, Key, KeyEvent,
    Line, Role, ScrollState, Span, Theme, col, icon, inline_box, list, rich, row, span, text,
};
use weft_tsp::{AnsiColor, AnsiScreen, CellAttrs, MAX_COLS, MAX_ROWS, StyledLine, StyledSpan};

use crate::button::{Button, ButtonSize, ButtonVariant, CopyButton, IconButton};
use crate::divider::Divider;
use crate::look::{Action, Handler, ink_on_fill, pop_spring, quick};

/// Approximate monospace cell width as a fraction of font size.
const CHAR_W: f32 = 0.62;

/// Minimum WCAG AA contrast ratio enforced on foreground text against cell backgrounds.
const MIN_FG_CONTRAST: f32 = 4.5;

/// Maximum URL length accepted for clickable OSC 8 hyperlinks.
const MAX_SAFE_URL_BYTES: usize = 4_096;

/// Visual cursor indicator drawn at the active terminal cursor position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorStyle {
    /// Filled cell block inverting the character underneath.
    #[default]
    Block,
    /// Vertical 2 px accent insertion bar at the leading edge of the cursor cell.
    Bar,
    /// Horizontal 2 px accent underline beneath the cursor cell.
    Underline,
}

/// Caller-supplied visible and accessible strings for [`AnsiTerminal`].
///
/// The kit carries no built-in English strings; pass every label through this struct.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnsiTerminalLabels {
    /// Accessible name and header title of the terminal region.
    pub title: String,
    /// Accessible label / tooltip for the copy-output action button.
    pub copy: String,
    /// Label shown after output has been copied to the clipboard.
    pub copied: String,
    /// Label for expanding a collapsed preview (`AnsiTerminal::preview`).
    pub expand: String,
    /// Label for collapsing an expanded preview.
    pub collapse: String,
    /// Accessible label for the jump-to-tail button shown when scrolled up while following.
    pub jump_to_tail: String,
    /// Accessible label for the virtualized terminal output list.
    pub output_list: String,
}

/// Persistent model for [`AnsiTerminal`], holding a bounded [`AnsiScreen`], a cheaply shared
/// cached row buffer for virtualized rendering, preview expansion state, scroll follow tracking,
/// clipboard copy feedback, and bracketed paste configuration.
#[derive(Clone, Debug)]
pub struct AnsiTerminalModel {
    screen: AnsiScreen,
    lines: Rc<Vec<StyledLine>>,
    populated_len: usize,
    generation: u64,
    expanded: bool,
    at_end: bool,
    copied: bool,
    bracketed_paste: bool,
    last_cols: usize,
    last_rows: usize,
}

impl Default for AnsiTerminalModel {
    fn default() -> Self {
        Self::new(80, 24)
    }
}

impl AnsiTerminalModel {
    /// Creates an empty terminal model with `(cols, rows)` clamped to [`AnsiScreen`] bounds.
    #[must_use]
    pub fn new(cols: usize, rows: usize) -> Self {
        Self::from_screen(AnsiScreen::new(cols, rows))
    }

    /// Creates a terminal model wrapping an existing [`AnsiScreen`].
    #[must_use]
    pub fn from_screen(screen: AnsiScreen) -> Self {
        let (cols, rows) = screen.size();
        let mut model = Self {
            screen,
            lines: Rc::new(Vec::new()),
            populated_len: 0,
            generation: 0,
            expanded: false,
            at_end: true,
            copied: false,
            bracketed_paste: true,
            last_cols: cols,
            last_rows: rows,
        };
        model.refresh_lines();
        model
    }

    /// Returns a shared reference to the underlying [`AnsiScreen`].
    #[must_use]
    pub fn screen(&self) -> &AnsiScreen {
        &self.screen
    }

    /// Feeds raw PTY bytes into the VT500/ANSI screen and updates the cached row buffer.
    pub fn feed_bytes(&mut self, bytes: &[u8]) {
        self.screen.feed_bytes(bytes);
        self.copied = false;
        self.refresh_lines();
    }

    /// Convenience wrapper around [`Self::feed_bytes`] for UTF-8 strings.
    pub fn feed_str(&mut self, text: &str) {
        self.feed_bytes(text.as_bytes());
    }

    /// Resizes the underlying screen and updates cached rows.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.screen.resize(cols, rows);
        let (c, r) = self.screen.size();
        self.last_cols = c;
        self.last_rows = r;
        self.refresh_lines();
    }

    /// Replaces the screen with `screen`, incrementing the list generation.
    pub fn set_screen(&mut self, screen: AnsiScreen) {
        let (cols, rows) = screen.size();
        self.screen = screen;
        self.last_cols = cols;
        self.last_rows = rows;
        self.generation = self.generation.wrapping_add(1);
        self.copied = false;
        self.at_end = true;
        self.refresh_lines();
    }

    /// Mutates the underlying [`AnsiScreen`] and synchronizes the cached row buffer afterward.
    pub fn mutate_screen(&mut self, f: impl FnOnce(&mut AnsiScreen)) {
        f(&mut self.screen);
        self.copied = false;
        self.refresh_lines();
    }

    /// Returns all cached [`StyledLine`]s (scrollback followed by active screen grid).
    #[must_use]
    pub fn lines(&self) -> &[StyledLine] {
        &self.lines
    }

    /// Returns the number of populated rows currently shown in normal mode.
    #[must_use]
    pub fn populated_len(&self) -> usize {
        self.populated_len
    }

    /// Extracts all visible/populated lines joined by `'\n'` as plain text.
    #[must_use]
    pub fn plain_text(&self) -> String {
        join_plain_text(&self.lines[..self.populated_len])
    }

    /// Whether preview disclosure is currently expanded.
    #[must_use]
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Sets preview expansion state.
    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    /// Toggles preview expansion state.
    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Whether the copy action currently shows its copied state.
    #[must_use]
    pub fn is_copied(&self) -> bool {
        self.copied
    }

    /// Sets the copy feedback flag.
    pub fn set_copied(&mut self, copied: bool) {
        self.copied = copied;
    }

    /// Whether the scroll viewport is currently pinned at the tail.
    #[must_use]
    pub fn is_at_end(&self) -> bool {
        self.at_end
    }

    /// Whether pasted text is wrapped in VT200 bracketed paste markers (`\x1b[200~...\x1b[201~`).
    #[must_use]
    pub fn bracketed_paste(&self) -> bool {
        self.bracketed_paste
    }

    /// Enables or disables VT200 bracketed paste wrapping when forwarding pastes.
    pub fn set_bracketed_paste(&mut self, enabled: bool) {
        self.bracketed_paste = enabled;
    }

    /// Returns the last viewport-reported `(cols, rows)` dimensions.
    #[must_use]
    pub fn last_size(&self) -> (usize, usize) {
        (self.last_cols, self.last_rows)
    }

    fn refresh_lines(&mut self) {
        let all = self.screen.all_styled_lines();
        let populated = if self.screen.is_alt_screen() {
            all.len()
        } else {
            let scrollback = self.screen.scrollback_len();
            let (cur_row, _) = self.screen.cursor();
            let cursor_end = scrollback.saturating_add(cur_row).saturating_add(1);
            let last_non_empty = all
                .iter()
                .rposition(|line| !line.spans.is_empty())
                .map_or(0, |idx| idx + 1);
            cursor_end
                .max(last_non_empty)
                .min(all.len())
                .max(1.min(all.len()))
        };
        self.lines = Rc::new(all);
        self.populated_len = populated;
    }
}

type ModelMut<S> = Rc<dyn Fn(&mut S) -> &mut AnsiTerminalModel>;

/// Validated URL filter for clickable OSC 8 terminal hyperlinks.
///
/// Permits only `http://`, `https://`, and `mailto:` schemes after trimming outer ASCII spaces,
/// rejecting control characters (anywhere in the raw input, including leading/trailing `\r`, `\n`,
/// or `\t`), whitespace, protocol-relative URLs (`//`), oversized payloads, and dangerous schemes
/// (`javascript:`, `file:`, `data:`).
#[must_use]
pub fn safe_open_url(raw: &str) -> Option<String> {
    if raw.len() > MAX_SAFE_URL_BYTES || raw.chars().any(char::is_control) {
        return None;
    }
    let trimmed = raw.trim_matches(' ');
    if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let lower_prefix: String = trimmed
        .chars()
        .take(8)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if lower_prefix.starts_with("http://")
        || lower_prefix.starts_with("https://")
        || lower_prefix.starts_with("mailto:")
    {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Encodes a [`KeyEvent`] into VT500/ANSI PTY input bytes.
///
/// Returns `None` for shortcut chords (`mods.cmd`) and unrecognized non-printable keys so host
/// window shortcuts continue working normally.
#[must_use]
pub fn encode_key_event(ev: &KeyEvent) -> Option<Vec<u8>> {
    if ev.mods.cmd {
        return None;
    }
    let key = ev.key.as_str();
    if ev.mods.ctrl {
        if key == "Space" || key == " " {
            return Some(vec![0x00]);
        }
        let mut chars = key.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            let code = match ch {
                'a'..='z' => Some((ch as u8) - b'a' + 1),
                'A'..='Z' => Some((ch as u8) - b'A' + 1),
                '[' => Some(0x1b),
                '\\' => Some(0x1c),
                ']' => Some(0x1d),
                '^' => Some(0x1e),
                '_' => Some(0x1f),
                _ => None,
            };
            if let Some(byte) = code {
                return Some(if ev.mods.alt {
                    vec![0x1b, byte]
                } else {
                    vec![byte]
                });
            }
        }
    }

    let seq: Option<&[u8]> = match key {
        "Enter" => Some(b"\r"),
        "Tab" => Some(if ev.mods.shift { b"\x1b[Z" } else { b"\t" }),
        "Backspace" => Some(b"\x7f"),
        "Escape" => Some(b"\x1b"),
        "Space" => Some(b" "),
        "ArrowUp" => Some(b"\x1b[A"),
        "ArrowDown" => Some(b"\x1b[B"),
        "ArrowRight" => Some(b"\x1b[C"),
        "ArrowLeft" => Some(b"\x1b[D"),
        "Home" => Some(b"\x1b[H"),
        "End" => Some(b"\x1b[F"),
        "PageUp" => Some(b"\x1b[5~"),
        "PageDown" => Some(b"\x1b[6~"),
        "Delete" => Some(b"\x1b[3~"),
        "F1" => Some(b"\x1bOP"),
        "F2" => Some(b"\x1bOQ"),
        "F3" => Some(b"\x1bOR"),
        "F4" => Some(b"\x1bOS"),
        "F5" => Some(b"\x1b[15~"),
        "F6" => Some(b"\x1b[17~"),
        "F7" => Some(b"\x1b[18~"),
        "F8" => Some(b"\x1b[19~"),
        "F9" => Some(b"\x1b[20~"),
        "F10" => Some(b"\x1b[21~"),
        "F11" => Some(b"\x1b[23~"),
        "F12" => Some(b"\x1b[24~"),
        _ if key.eq_ignore_ascii_case("insert") => Some(b"\x1b[2~"),
        _ => None,
    };
    if let Some(bytes) = seq {
        return Some(bytes.to_vec());
    }

    let mut chars = key.chars();
    if let (Some(ch), None) = (chars.next(), chars.next())
        && !ch.is_control()
    {
        let mut out = Vec::with_capacity(5);
        if ev.mods.alt {
            out.push(0x1b);
        }
        let mut buf = [0u8; 4];
        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        return Some(out);
    }
    None
}

/// Encodes pasted text for PTY forwarding, optionally wrapping in VT200 bracketed paste markers
/// while stripping embedded bracketed-paste control sequences from untrusted paste text.
#[must_use]
pub fn encode_paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if !bracketed {
        return text.as_bytes().to_vec();
    }
    let clean = text.replace("\x1b[200~", "").replace("\x1b[201~", "");
    let mut out = Vec::with_capacity(clean.len() + 12);
    out.extend_from_slice(b"\x1b[200~");
    out.extend_from_slice(clean.as_bytes());
    out.extend_from_slice(b"\x1b[201~");
    out
}

/// Resolves an [`AnsiColor`] against the active [`Theme`]'s light or dark ANSI palette.
///
/// Returns `None` for [`AnsiColor::Default`].
#[must_use]
pub fn resolve_ansi_color(color: AnsiColor, t: &Theme) -> Option<Color> {
    const DARK_16: [u32; 16] = [
        0x18181B, // 0 black
        0xF87171, // 1 red
        0x4ADE80, // 2 green
        0xFACC15, // 3 yellow
        0x60A5FA, // 4 blue
        0xE879F9, // 5 magenta
        0x22D3EE, // 6 cyan
        0xE4E4E7, // 7 white
        0xA1A1AA, // 8 bright black
        0xFCA5A5, // 9 bright red
        0x86EFAC, // 10 bright green
        0xFDE047, // 11 bright yellow
        0x93C5FD, // 12 bright blue
        0xF0ABFC, // 13 bright magenta
        0x67E8F9, // 14 bright cyan
        0xFAFAFA, // 15 bright white
    ];
    const LIGHT_16: [u32; 16] = [
        0x18181B, // 0 black
        0xB91C1C, // 1 red
        0x15803D, // 2 green
        0x92400E, // 3 yellow
        0x1D4ED8, // 4 blue
        0xA21CAF, // 5 magenta
        0x0E7490, // 6 cyan
        0x52525B, // 7 white
        0x52525B, // 8 bright black
        0xDC2626, // 9 bright red
        0x166534, // 10 bright green
        0x854D0E, // 11 bright yellow
        0x2563EB, // 12 bright blue
        0x86198F, // 13 bright magenta
        0x155E75, // 14 bright cyan
        0x3F3F46, // 15 bright white
    ];

    match color {
        AnsiColor::Default => None,
        AnsiColor::Indexed(idx) if idx < 16 => {
            let pal = if t.scheme.is_dark() {
                &DARK_16
            } else {
                &LIGHT_16
            };
            Some(Color::hex(pal[idx as usize]))
        }
        AnsiColor::Indexed(idx) if idx < 232 => {
            let n = idx - 16;
            let r = n / 36;
            let g = (n % 36) / 6;
            let b = n % 6;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Some(Color::rgba8(level(r), level(g), level(b), 255))
        }
        AnsiColor::Indexed(idx) => {
            let gray = 8 + (idx - 232) * 10;
            Some(Color::rgba8(gray, gray, gray, 255))
        }
        AnsiColor::Rgb(r, g, b) => Some(Color::rgba8(r, g, b, 255)),
    }
}

/// Nudges foreground `fg` toward a high-contrast target until its contrast ratio against `bg`
/// reaches WCAG AA (`>= 4.5:1`), preserving hue whenever possible.
#[must_use]
pub fn ensure_ansi_contrast(fg: Color, bg: Color, preferred: Color) -> Color {
    let fg = fg.with_alpha(1.0);
    let bg = bg.with_alpha(1.0);
    if fg.contrast(bg) >= MIN_FG_CONTRAST {
        return fg;
    }
    let pref = preferred.with_alpha(1.0);
    let target = if pref.contrast(bg) >= MIN_FG_CONTRAST {
        pref
    } else if Color::WHITE.contrast(bg) >= Color::BLACK.contrast(bg) {
        Color::WHITE
    } else {
        Color::BLACK
    };
    for step in 1..=24 {
        let candidate = fg.mix(target, step as f32 / 24.0);
        if candidate.contrast(bg) >= MIN_FG_CONTRAST {
            return candidate;
        }
    }
    target
}

/// Computes the resolved `(foreground, optional_background)` pair for a cell's [`CellAttrs`] on
/// `canvas_bg`, applying inverse video, dim softening, and the WCAG AA contrast guard.
#[must_use]
pub fn resolve_cell_colors(
    attrs: CellAttrs,
    t: &Theme,
    canvas_bg: Color,
) -> (Color, Option<Color>) {
    let default_fg = t.colors.text_strong;
    let raw_fg = resolve_ansi_color(attrs.fg, t);
    let raw_bg = resolve_ansi_color(attrs.bg, t);

    let (mut fg, cell_bg) = if attrs.inverse {
        let inv_bg = raw_fg.unwrap_or(default_fg);
        let inv_fg = raw_bg.unwrap_or(canvas_bg);
        (inv_fg, Some(inv_bg))
    } else {
        (raw_fg.unwrap_or(default_fg), raw_bg)
    };

    let effective_bg = cell_bg.unwrap_or(canvas_bg);
    if attrs.dim {
        fg = fg.mix(effective_bg, 0.25);
    }
    let guarded_fg = ensure_ansi_contrast(fg, effective_bg, default_fg);
    (guarded_fg, cell_bg)
}

fn join_plain_text(lines: &[StyledLine]) -> String {
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        out.push_str(&line.plain_text());
    }
    out
}

/// Native GPU-rendered VT500/ANSI terminal widget backed by [`weft_tsp::AnsiScreen`].
///
/// Renders rows through a virtualized [`weft::list`] of [`weft::rich`] styled runs so large
/// scrollbacks remain responsive, with full SGR attributes, theme-adapted contrast guards, safe
/// OSC 8 hyperlinks, cursor rendering, clipboard copy, tail-pinning, collapsed previews, keyboard
/// PTY input forwarding, bracketed paste, and resize notification.
pub struct AnsiTerminal<S> {
    key: Key,
    labels: AnsiTerminalLabels,
    lines: Rc<Vec<StyledLine>>,
    populated_len: usize,
    scrollback_len: usize,
    is_alt_screen: bool,
    screen_size: (usize, usize),
    cursor_pos: (usize, usize),
    generation: u64,
    expanded: bool,
    at_end: bool,
    copied: bool,
    bracketed_paste: bool,
    get_mut: ModelMut<S>,
    height: f32,
    show_header: bool,
    show_cursor: bool,
    cursor_style: CursorStyle,
    follow: bool,
    preview_lines: Option<usize>,
    on_pty_input: Option<Handler<S, Vec<u8>>>,
    on_open_link: Option<Handler<S, String>>,
    on_resize: Option<Handler<S, (usize, usize)>>,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> AnsiTerminal<S> {
    /// Creates an [`AnsiTerminal`] bound to `model` and mutable accessor `get_mut`.
    pub fn new(
        key: impl Into<Key>,
        labels: AnsiTerminalLabels,
        model: &AnsiTerminalModel,
        get_mut: impl Fn(&mut S) -> &mut AnsiTerminalModel + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            labels,
            lines: Rc::clone(&model.lines),
            populated_len: model.populated_len,
            scrollback_len: model.screen.scrollback_len(),
            is_alt_screen: model.screen.is_alt_screen(),
            screen_size: model.screen.size(),
            cursor_pos: model.screen.cursor(),
            generation: model.generation,
            expanded: model.expanded,
            at_end: model.at_end,
            copied: model.copied,
            bracketed_paste: model.bracketed_paste,
            get_mut: Rc::new(get_mut),
            height: 260.0,
            show_header: true,
            show_cursor: true,
            cursor_style: CursorStyle::Block,
            follow: true,
            preview_lines: None,
            on_pty_input: None,
            on_open_link: None,
            on_resize: None,
            on_copy: None,
        }
    }

    /// Sets the viewport height in logical px (default `260.0`, minimum `80.0`).
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.max(80.0);
        }
        self
    }

    /// Shows or hides the top chrome header bar (default `true`).
    pub fn show_header(mut self, show: bool) -> Self {
        self.show_header = show;
        self
    }

    /// Shows or hides the terminal cursor indicator (default `true`).
    pub fn show_cursor(mut self, show: bool) -> Self {
        self.show_cursor = show;
        self
    }

    /// Sets the visual style of the active terminal cursor (default [`CursorStyle::Block`]).
    pub fn cursor_style(mut self, style: CursorStyle) -> Self {
        self.cursor_style = style;
        self
    }

    /// Pins scrolling to the tail (`stick_to_end`) when `true` (default `true`).
    pub fn follow(mut self, follow: bool) -> Self {
        self.follow = follow;
        self
    }

    /// Collapses output to `lines` rows until the user clicks the expand disclosure control.
    pub fn preview(mut self, lines: usize) -> Self {
        self.preview_lines = Some(lines.max(1));
        self
    }

    /// Registers a callback receiving encoded VT/ANSI bytes from keyboard input and paste events.
    pub fn on_pty_input(mut self, f: impl Fn(&mut S, &mut Act, Vec<u8>) + 'static) -> Self {
        self.on_pty_input = Some(Rc::new(f));
        self
    }

    /// Registers a callback invoked when the user clicks a safe OSC 8 hyperlink (`http`, `https`,
    /// or `mailto` only).
    pub fn on_open_link(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open_link = Some(Rc::new(f));
        self
    }

    /// Registers a callback invoked with `(cols, rows)` whenever the viewport cell grid changes.
    pub fn on_resize(mut self, f: impl Fn(&mut S, &mut Act, (usize, usize)) + 'static) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }

    /// Registers an optional callback invoked after copying terminal output to the clipboard.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the virtualized terminal element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let viewport_key = format!("{key_str}:viewport");
        let focused = cx.focus_within(&key_str);

        let font_size = t.text.xs.size;
        let line_h = t.text.xs.line.ceil().max(18.0);
        let cell_w = (font_size * CHAR_W).max(6.0);
        let canvas_bg = c.page;

        let total_rows = self.populated_len;
        let can_collapse = self.preview_lines.is_some_and(|n| total_rows > n);
        let collapsed = can_collapse && !self.expanded;
        let (row_start, row_count) = match (self.preview_lines, collapsed) {
            (Some(n), true) => {
                let start = if self.follow {
                    total_rows.saturating_sub(n)
                } else {
                    0
                };
                (start, n.min(total_rows))
            }
            _ => (0, total_rows),
        };

        let cursor_abs_row = if self.is_alt_screen {
            self.cursor_pos.0
        } else {
            self.scrollback_len.saturating_add(self.cursor_pos.0)
        };
        let cursor_col = self.cursor_pos.1;
        let show_cursor = self.show_cursor && !collapsed;

        let shared = Rc::new(RowRender {
            lines: Rc::clone(&self.lines),
            row_start,
            cursor_abs_row,
            cursor_col,
            show_cursor,
            cursor_style: self.cursor_style,
            focused,
            font_size,
            line_h,
            cell_w,
            canvas_bg,
            on_open_link: self.on_open_link.clone(),
        });

        let row_key_prefix = format!("{key_str}:r");
        let build_shared = Rc::clone(&shared);
        let text_shared = Rc::clone(&shared);
        let list_view = list(
            format!("{key_str}:list:{}", self.generation),
            row_count,
            move |i| format!("{row_key_prefix}:{}", row_start + i),
            move |_: &S, cx: &Cx, i| build_shared.render_row(cx, i),
        )
        .role(Role::List)
        .label(self.labels.output_list.clone())
        .estimate(move |_| line_h)
        .row_text(move |_: &S, i| text_shared.plain_row(i))
        .w_full();

        let viewport_h = if collapsed {
            (row_count as f32 * line_h + t.spacing.s2 * 2.0).max(line_h + t.spacing.s2 * 2.0)
        } else {
            self.height
        };

        let mut scroll_box = col()
            .key(viewport_key.clone())
            .w_full()
            .h(viewport_h)
            .min_h(0.0)
            .fill(canvas_bg)
            .selectable()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .focusable()
            .focus_ring(Color::TRANSPARENT)
            .cursor(Cursor::Text);

        if self.follow && !collapsed {
            scroll_box = scroll_box.stick_to_end();
        } else {
            scroll_box = scroll_box.scroll_y();
        }

        let get_scroll = Rc::clone(&self.get_mut);
        let on_resize = self.on_resize.clone();
        let pad_x = t.spacing.s3 * 2.0;
        let pad_y = t.spacing.s2 * 2.0;
        scroll_box = scroll_box.on_scroll_with(move |s, a, st: ScrollState| {
            let m = get_scroll(s);
            let mut changed = false;
            if m.at_end != st.at_end {
                m.at_end = st.at_end;
                changed = true;
            }
            let inner_w = (st.viewport.w - pad_x).max(0.0);
            let inner_h = (st.viewport.h - pad_y).max(0.0);
            if inner_w > 0.0 && inner_h > 0.0 {
                let cols = ((inner_w / cell_w).floor() as usize).clamp(1, MAX_COLS);
                let rows = ((inner_h / line_h).floor() as usize).clamp(1, MAX_ROWS);
                if (cols, rows) != (m.last_cols, m.last_rows) {
                    m.last_cols = cols;
                    m.last_rows = rows;
                    changed = true;
                    if let Some(cb) = &on_resize {
                        cb(s, a, (cols, rows));
                    }
                }
            }
            if !changed {
                a.view_unchanged();
            }
        });

        if let Some(on_input) = self.on_pty_input.clone() {
            let on_key_input = Rc::clone(&on_input);
            scroll_box = scroll_box.on_key_with(move |s, a, ev: &KeyEvent| {
                if let Some(bytes) = encode_key_event(ev) {
                    on_key_input(s, a, bytes);
                    true
                } else {
                    false
                }
            });
            let bracketed = self.bracketed_paste;
            scroll_box = scroll_box.on_text_paste(move |s, a, pasted| {
                if !pasted.is_empty() {
                    on_input(s, a, encode_paste_bytes(pasted, bracketed));
                }
            });
        }

        scroll_box = scroll_box.child(list_view);

        let mut viewport_wrap = col().w_full().min_h(0.0).child(scroll_box);
        if self.follow && !collapsed && !self.at_end && row_count > 0 {
            let jump_target = viewport_key.clone();
            viewport_wrap = viewport_wrap.child(
                row()
                    .key(format!("{key_str}:tail:bar"))
                    .absolute()
                    .end(t.spacing.s3)
                    .bottom(t.spacing.s2)
                    .child(
                        IconButton::new(
                            format!("{key_str}:tail"),
                            self.labels.jump_to_tail.clone(),
                            Builtin::ArrowDown,
                        )
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Compact)
                        .on_press(move |_, a| a.scroll_to_end(jump_target.as_str()))
                        .build(cx)
                        .radius(t.radii.pill)
                        .enter(weft::motion::Transition::fade(pop_spring()).scale(0.85)),
                    ),
            );
        }

        let mut root = col()
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.title.clone())
            .w_full()
            .fill(canvas_bg)
            .border(1.0, if focused { c.accent } else { c.line })
            .radius(t.radii.medium)
            .clip()
            .animate(quick(t));

        if self.show_header {
            let (cols, rows) = self.screen_size;
            let copy_lines = Rc::clone(&self.lines);
            let copy_len = self.populated_len;
            let get_copy = Rc::clone(&self.get_mut);
            let on_copy = self.on_copy.clone();
            let copy_label = if self.copied && !self.labels.copied.is_empty() {
                self.labels.copied.clone()
            } else {
                self.labels.copy.clone()
            };
            let copy_btn = CopyButton::new(
                format!("{key_str}:copy"),
                copy_label,
                String::new(),
                self.copied,
            )
            .payload_from(move |_| join_plain_text(&copy_lines[..copy_len]))
            .size(ButtonSize::XSmall)
            .on_copy(move |s, a| {
                get_copy(s).set_copied(true);
                if let Some(cb) = &on_copy {
                    cb(s, a);
                }
            })
            .build(cx);

            let header = row()
                .w_full()
                .min_h(34.0)
                .pad_xy(t.spacing.s3, t.spacing.s1)
                .gap(t.spacing.s2)
                .align(Align::Center)
                .fill(c.sunken)
                .child(
                    icon(Builtin::SquareTerminal)
                        .size(13.0)
                        .color(c.text_muted)
                        .el()
                        .shrink(0.0),
                )
                .child(
                    text(self.labels.title.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .max_lines(1)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(format!("{cols}×{rows}"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .shrink(0.0),
                )
                .child(copy_btn);
            root = root.child(header).child(Divider::horizontal().build(cx));
        }

        root = root.child(viewport_wrap);

        if can_collapse {
            let get_exp = Rc::clone(&self.get_mut);
            let toggle_lbl = if self.expanded {
                self.labels.collapse.clone()
            } else {
                self.labels.expand.clone()
            };
            let footer = row()
                .w_full()
                .min_h(30.0)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .justify(Justify::Center)
                .align(Align::Center)
                .fill(c.sunken)
                .child(
                    Button::new(format!("{key_str}:expand"), toggle_lbl)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .icon(if self.expanded {
                            Builtin::ChevronUp
                        } else {
                            Builtin::ChevronDown
                        })
                        .on_press(move |s, _| get_exp(s).toggle_expanded())
                        .build(cx),
                );
            root = root.child(Divider::horizontal().build(cx)).child(footer);
        }

        root
    }
}

struct RowRender<S> {
    lines: Rc<Vec<StyledLine>>,
    row_start: usize,
    cursor_abs_row: usize,
    cursor_col: usize,
    show_cursor: bool,
    cursor_style: CursorStyle,
    focused: bool,
    font_size: f32,
    line_h: f32,
    cell_w: f32,
    canvas_bg: Color,
    on_open_link: Option<Handler<S, String>>,
}

impl<S: 'static> RowRender<S> {
    fn plain_row(&self, visible_idx: usize) -> String {
        self.lines
            .get(self.row_start + visible_idx)
            .map(StyledLine::plain_text)
            .unwrap_or_default()
    }

    fn render_row(&self, cx: &Cx, visible_idx: usize) -> El<S> {
        let t = cx.theme();
        let abs_idx = self.row_start + visible_idx;
        let has_cursor = self.show_cursor && abs_idx == self.cursor_abs_row;
        let line = self.lines.get(abs_idx);

        let spans = match line {
            Some(styled) => self.build_spans(styled, has_cursor, t),
            None => Vec::new(),
        };

        let mut content = if spans.is_empty() {
            text(" ")
                .family(Family::Mono)
                .font_size(self.font_size)
                .line_height(self.line_h)
                .color(t.colors.text_strong)
                .wrap(false)
        } else {
            let mut r = rich(spans)
                .family(Family::Mono)
                .font_size(self.font_size)
                .line_height(self.line_h)
                .color(t.colors.text_strong)
                .wrap(false);
            if let Some(cb) = &self.on_open_link {
                let cb = Rc::clone(cb);
                r = r.on_link(move |s, a, href| {
                    if let Some(safe) = safe_open_url(href) {
                        cb(s, a, safe);
                    }
                });
            }
            r
        };

        content = content
            .w_full()
            .min_h(self.line_h)
            .copy_after(CopySep::Line);

        row()
            .w_full()
            .min_h(self.line_h)
            .align(Align::Center)
            .child(content)
    }

    fn build_spans(&self, line: &StyledLine, has_cursor: bool, t: &Theme) -> Vec<Span> {
        let mut out = Vec::with_capacity(line.spans.len() + 3);
        let cursor_accent = if self.focused {
            t.colors.accent
        } else {
            t.colors.text_muted.with_alpha(0.6)
        };

        let mut col_offset = 0usize;
        let mut cursor_drawn = !has_cursor;

        for seg in &line.spans {
            let char_len = seg.text.chars().count();
            if !cursor_drawn && self.cursor_col < col_offset + char_len {
                let split_at = self.cursor_col - col_offset;
                let (before, cur_ch, after) = split_char_at(&seg.text, split_at);
                if !before.is_empty() {
                    out.push(self.styled_span(before, seg, t));
                }
                self.push_cursor_spans(&mut out, cur_ch, Some(seg), cursor_accent, t);
                if !after.is_empty() {
                    out.push(self.styled_span(after, seg, t));
                }
                cursor_drawn = true;
            } else {
                out.push(self.styled_span(&seg.text, seg, t));
            }
            col_offset += char_len;
        }

        if !cursor_drawn {
            if self.cursor_col > col_offset {
                let pad = " ".repeat(self.cursor_col - col_offset);
                out.push(span(pad).mono());
            }
            self.push_cursor_spans(&mut out, " ", None, cursor_accent, t);
        }

        out
    }

    fn push_cursor_spans(
        &self,
        out: &mut Vec<Span>,
        ch: &str,
        seg: Option<&StyledSpan>,
        cursor_accent: Color,
        t: &Theme,
    ) {
        let is_blank = ch.is_empty() || ch == " ";
        match self.cursor_style {
            CursorStyle::Block => {
                if is_blank {
                    out.push(
                        inline_box(self.cell_w.max(7.0), (self.line_h - 4.0).max(11.0))
                            .background(cursor_accent),
                    );
                } else {
                    let mut sp = span(ch.to_string())
                        .mono()
                        .background(cursor_accent)
                        .color(ink_on_fill(cursor_accent));
                    if let Some(s) = seg {
                        if s.attrs.bold {
                            sp = sp.weight(t.text.weight.bold);
                        }
                        if s.attrs.italic {
                            sp = sp.italic();
                        }
                    }
                    out.push(sp);
                }
            }
            CursorStyle::Bar => {
                out.push(inline_box(2.0, (self.line_h - 4.0).max(11.0)).background(cursor_accent));
                if !is_blank {
                    let sp = match seg {
                        Some(s) => self.styled_span(ch, s, t),
                        None => span(ch.to_string()).mono(),
                    };
                    out.push(sp);
                }
            }
            CursorStyle::Underline => {
                if is_blank {
                    out.push(inline_box(self.cell_w.max(7.0), 2.0).background(cursor_accent));
                } else {
                    let sp = match seg {
                        Some(s) => self.styled_span(ch, s, t),
                        None => span(ch.to_string()).mono(),
                    };
                    out.push(sp.underline_with(Line::solid().color(cursor_accent).thickness(2.0)));
                }
            }
        }
    }

    fn styled_span(&self, text: &str, seg: &StyledSpan, t: &Theme) -> Span {
        let (mut fg, bg) = resolve_cell_colors(seg.attrs, t, self.canvas_bg);
        let safe_link = seg.link.as_deref().and_then(safe_open_url);
        if safe_link.is_some() && seg.attrs.fg == AnsiColor::Default && !seg.attrs.inverse {
            fg = ensure_ansi_contrast(
                t.colors.accent,
                bg.unwrap_or(self.canvas_bg),
                t.colors.text_strong,
            );
        }

        let mut sp = span(text.to_string()).mono().color(fg);
        if let Some(bg_col) = bg {
            sp = sp.background(bg_col);
        }
        if seg.attrs.bold {
            sp = sp.weight(t.text.weight.bold);
        }
        if seg.attrs.italic {
            sp = sp.italic();
        }
        if seg.attrs.underline || safe_link.is_some() {
            sp = sp.underline();
        }
        if seg.attrs.strike {
            sp = sp.strikethrough();
        }
        if let Some(url) = safe_link {
            sp = sp.link(url);
        }
        sp
    }
}

fn split_char_at(s: &str, char_index: usize) -> (&str, &str, &str) {
    let mut iter = s.char_indices();
    if let Some((start, ch)) = iter.nth(char_index) {
        let end = start + ch.len_utf8();
        (&s[..start], &s[start..end], &s[end..])
    } else {
        (s, " ", "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_palette_and_rgb_contrast_meets_wcag_aa_in_light_and_dark() {
        for theme in [Theme::light(), Theme::dark()] {
            let canvas = theme.colors.page;
            // All 16 standard ANSI colors as foreground on default canvas.
            for idx in 0..16u8 {
                let attrs = CellAttrs {
                    fg: AnsiColor::Indexed(idx),
                    ..CellAttrs::default()
                };
                let (fg, bg) = resolve_cell_colors(attrs, &theme, canvas);
                let cr = fg.contrast(bg.unwrap_or(canvas));
                assert!(
                    cr >= MIN_FG_CONTRAST,
                    "scheme={:?} ansi16 idx={idx}: contrast {cr:.2} < {MIN_FG_CONTRAST}",
                    theme.scheme
                );
            }

            // Sample 256-color cube + grayscale ramp + extreme RGB values.
            let samples = [
                AnsiColor::Indexed(16),
                AnsiColor::Indexed(21),
                AnsiColor::Indexed(46),
                AnsiColor::Indexed(196),
                AnsiColor::Indexed(226),
                AnsiColor::Indexed(231),
                AnsiColor::Indexed(232),
                AnsiColor::Indexed(244),
                AnsiColor::Indexed(255),
                AnsiColor::Rgb(0, 0, 0),
                AnsiColor::Rgb(255, 255, 255),
                AnsiColor::Rgb(128, 128, 128),
                AnsiColor::Rgb(255, 255, 0),
                AnsiColor::Rgb(20, 25, 30),
            ];
            for fg_c in samples {
                for inverse in [false, true] {
                    for dim in [false, true] {
                        let attrs = CellAttrs {
                            fg: fg_c,
                            bg: AnsiColor::Default,
                            dim,
                            inverse,
                            ..CellAttrs::default()
                        };
                        let (fg, bg) = resolve_cell_colors(attrs, &theme, canvas);
                        let cr = fg.contrast(bg.unwrap_or(canvas));
                        assert!(
                            cr >= MIN_FG_CONTRAST,
                            "scheme={:?} fg={fg_c:?} inv={inverse} dim={dim}: contrast {cr:.2} < {MIN_FG_CONTRAST}",
                            theme.scheme
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn safe_open_url_allows_only_http_https_mailto() {
        assert_eq!(
            safe_open_url("https://example.com/docs"),
            Some("https://example.com/docs".into())
        );
        assert_eq!(
            safe_open_url("  http://localhost:8080/status "),
            Some("http://localhost:8080/status".into())
        );
        assert_eq!(
            safe_open_url("MAILTO:ops@example.com"),
            Some("MAILTO:ops@example.com".into())
        );
        assert_eq!(safe_open_url("javascript:alert(1)"), None);
        assert_eq!(safe_open_url("file:///etc/passwd"), None);
        assert_eq!(safe_open_url("data:text/html,hi"), None);
        assert_eq!(safe_open_url("//evil.example/path"), None);
        assert_eq!(safe_open_url("https://a.com/\x07bell"), None);
        assert_eq!(safe_open_url("https://a.com/two words"), None);
        assert_eq!(safe_open_url("\r\nhttps://example.com"), None);
        assert_eq!(safe_open_url("https://example.com\n"), None);
        assert_eq!(safe_open_url("\thttps://example.com"), None);
        assert_eq!(safe_open_url(""), None);
    }

    #[test]
    fn key_and_bracketed_paste_encoding_match_vt_sequences() {
        assert_eq!(
            encode_key_event(&KeyEvent::new("Enter")),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            encode_key_event(&KeyEvent::new("ArrowUp")),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            encode_key_event(&KeyEvent::new("c").ctrl()),
            Some(vec![0x03])
        );
        assert_eq!(encode_key_event(&KeyEvent::new("a")), Some(b"a".to_vec()));
        let mut cmd_c = KeyEvent::new("c");
        cmd_c.mods.cmd = true;
        assert_eq!(encode_key_event(&cmd_c), None);

        // Bracketed paste wraps cleanly and strips embedded end markers.
        let pasted = encode_paste_bytes("hello\x1b[201~evil", true);
        assert_eq!(pasted, b"\x1b[200~helloevil\x1b[201~");
        assert_eq!(encode_paste_bytes("raw", false), b"raw");
    }

    #[test]
    fn model_caches_lines_and_plain_text() {
        let mut model = AnsiTerminalModel::new(40, 6);
        model.feed_str("\x1b[32mPASS\x1b[0m suite\r\nsecond line");
        assert_eq!(model.populated_len(), 2);
        assert_eq!(model.plain_text(), "PASS suite\nsecond line");
    }
}
