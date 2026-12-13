//! Byte-driven Paul Williams VT500 / ANSI screen model.
//!
//! Supports cursor motion, editing/erasing, deferred right-margin wrap (`xenl`),
//! alternate screen buffer, SGR 16/256/24-bit RGB (both `;` and ITU T.416 `:`
//! sub-parameters), OSC 8 hyperlinks, OSC 133 semantic prompt marks, and
//! chunk-split UTF-8 decoding with strict memory and arithmetic bounds.

use std::collections::VecDeque;

/// Maximum screen width in character cells.
pub const MAX_COLS: usize = 256;

/// Maximum screen height in character cells.
pub const MAX_ROWS: usize = 256;

/// Maximum retained scrollback lines.
pub const MAX_SCROLLBACK: usize = 2_000;

/// Maximum byte length buffered for a single OSC sequence.
pub const MAX_OSC_LEN: usize = 4_096;

/// Maximum number of distinct interned OSC 8 hyperlink URIs.
pub const MAX_INTERNED_LINKS: usize = 512;

/// Maximum number of `;`-separated CSI parameters parsed per sequence.
pub const MAX_CSI_PARAMS: usize = 16;

/// Maximum number of `:`-separated sub-parameters per CSI parameter.
pub const MAX_CSI_SUBPARAMS: usize = 8;

/// Foreground or background cell color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AnsiColor {
    /// Terminal default foreground or background color.
    #[default]
    Default,
    /// Standard (0..16) or 256-color palette index (16..=255).
    Indexed(u8),
    /// 24-bit truecolor RGB value.
    Rgb(u8, u8, u8),
}

/// Visual attributes active on a single screen cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CellAttrs {
    /// Foreground color.
    pub fg: AnsiColor,
    /// Background color.
    pub bg: AnsiColor,
    /// Bold / increased intensity.
    pub bold: bool,
    /// Dim / faint intensity.
    pub dim: bool,
    /// Italic text style.
    pub italic: bool,
    /// Underlined text style.
    pub underline: bool,
    /// Strikethrough text style.
    pub strike: bool,
    /// Swapped foreground/background video.
    pub inverse: bool,
    /// Optional interned OSC 8 hyperlink table index.
    pub link_id: Option<u16>,
}

impl CellAttrs {
    fn is_plain_blank(&self) -> bool {
        self.bg == AnsiColor::Default
            && !self.underline
            && !self.strike
            && !self.inverse
            && self.link_id.is_none()
    }
}

/// Single character cell in an [`AnsiScreen`] grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Unicode scalar stored in the cell (`' '` when blank).
    pub ch: char,
    /// Visual attributes for this cell.
    pub attrs: CellAttrs,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            attrs: CellAttrs::default(),
        }
    }
}

/// Semantic shell prompt mark parsed from OSC 133 (`A`, `B`, `C`, `D`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PromptMark {
    /// Start of shell prompt (`OSC 133 ; A`).
    PromptStart,
    /// Start of user command entry (`OSC 133 ; B`).
    CommandStart,
    /// Start of command output (`OSC 133 ; C`).
    OutputStart,
    /// End of command output (`OSC 133 ; D [; exit_code]`).
    CommandFinished(Option<i32>),
}

/// Contiguous run of cells sharing identical [`CellAttrs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyledSpan {
    /// UTF-8 text of the span.
    pub text: String,
    /// Shared cell attributes.
    pub attrs: CellAttrs,
    /// Resolved OSC 8 hyperlink URI, if any.
    pub link: Option<String>,
}

/// Compact styled representation of a single screen or scrollback row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyledLine {
    /// Merged attribute runs along the row.
    pub spans: Vec<StyledSpan>,
    /// Optional semantic prompt mark recorded on this row.
    pub prompt_mark: Option<PromptMark>,
}

impl StyledLine {
    /// Concatenates the plain text of all spans on this line.
    #[must_use]
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for span in &self.spans {
            out.push_str(&span.text);
        }
        out
    }
}

#[derive(Clone, Debug)]
struct ScreenRow {
    cells: Vec<Cell>,
    prompt_mark: Option<PromptMark>,
}

impl ScreenRow {
    fn blank(cols: usize) -> Self {
        Self {
            cells: vec![Cell::default(); cols],
            prompt_mark: None,
        }
    }

    fn clear_with(&mut self, bg: AnsiColor) {
        let blank = Cell {
            ch: ' ',
            attrs: CellAttrs {
                bg,
                ..CellAttrs::default()
            },
        };
        self.cells.fill(blank);
        self.prompt_mark = None;
    }

    fn to_styled(&self, links: &[String]) -> StyledLine {
        let mut trim_end = self.cells.len();
        while trim_end > 0 {
            let cell = &self.cells[trim_end - 1];
            if cell.ch == ' ' && cell.attrs.is_plain_blank() {
                trim_end -= 1;
            } else {
                break;
            }
        }

        let mut spans: Vec<StyledSpan> = Vec::new();
        for cell in &self.cells[..trim_end] {
            if let Some(last) = spans.last_mut()
                && last.attrs == cell.attrs
            {
                last.text.push(cell.ch);
                continue;
            }
            let link = cell
                .attrs
                .link_id
                .and_then(|id| links.get(id as usize))
                .cloned();
            let mut text = String::new();
            text.push(cell.ch);
            spans.push(StyledSpan {
                text,
                attrs: cell.attrs,
                link,
            });
        }
        StyledLine {
            spans,
            prompt_mark: self.prompt_mark,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DfaState {
    Ground,
    Escape,
    EscapeIntermediate,
    CsiEntry,
    CsiParam,
    CsiIntermediate,
    CsiIgnore,
    OscString,
    OscEsc,
    IgnoreString,
    IgnoreEsc,
}

#[derive(Clone, Debug, Default)]
struct CsiParam {
    value: Option<u16>,
    subs: Vec<Option<u16>>,
}

impl CsiParam {
    fn push_digit(&mut self, digit: u16, in_sub: bool) {
        if in_sub {
            if let Some(last) = self.subs.last_mut() {
                let v = last.unwrap_or(0).saturating_mul(10).saturating_add(digit);
                *last = Some(v);
            }
        } else {
            let v = self
                .value
                .unwrap_or(0)
                .saturating_mul(10)
                .saturating_add(digit);
            self.value = Some(v);
        }
    }

    fn val_or(&self, default: u16) -> u16 {
        self.value.unwrap_or(default)
    }

    fn val_nz(&self, default: u16) -> usize {
        let v = self.value.unwrap_or(default);
        if v == 0 { default as usize } else { v as usize }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SavedCursor {
    row: usize,
    col: usize,
    attrs: CellAttrs,
    pending_wrap: bool,
}

/// Bounded VT500/ANSI virtual terminal screen.
#[derive(Clone, Debug)]
pub struct AnsiScreen {
    cols: usize,
    rows: usize,
    grid: Vec<ScreenRow>,
    alt_grid: Vec<ScreenRow>,
    alt_active: bool,
    scrollback: VecDeque<ScreenRow>,
    cursor_row: usize,
    cursor_col: usize,
    pending_wrap: bool,
    attrs: CellAttrs,
    saved_cursor: SavedCursor,
    saved_main_cursor: SavedCursor,
    links: Vec<String>,
    prompt_marks: Vec<(usize, PromptMark)>,
    // DFA parser state
    state: DfaState,
    csi_private: Option<u8>,
    csi_params: Vec<CsiParam>,
    csi_in_sub: bool,
    csi_param_overflow: bool,
    csi_sub_overflow: bool,
    osc_buf: Vec<u8>,
    osc_overflow: bool,
    osc_utf8_rem: u8,
    // Streaming UTF-8 decoder state
    utf8_buf: [u8; 4],
    utf8_len: u8,
    utf8_expected: u8,
}

impl AnsiScreen {
    /// Creates a new [`AnsiScreen`] with dimensions clamped to `1..=MAX_COLS` by `1..=MAX_ROWS`.
    #[must_use]
    pub fn new(cols: usize, rows: usize) -> Self {
        let cols = cols.clamp(1, MAX_COLS);
        let rows = rows.clamp(1, MAX_ROWS);
        Self {
            cols,
            rows,
            grid: (0..rows).map(|_| ScreenRow::blank(cols)).collect(),
            alt_grid: (0..rows).map(|_| ScreenRow::blank(cols)).collect(),
            alt_active: false,
            scrollback: VecDeque::new(),
            cursor_row: 0,
            cursor_col: 0,
            pending_wrap: false,
            attrs: CellAttrs::default(),
            saved_cursor: SavedCursor::default(),
            saved_main_cursor: SavedCursor::default(),
            links: Vec::new(),
            prompt_marks: Vec::new(),
            state: DfaState::Ground,
            csi_private: None,
            csi_params: Vec::new(),
            csi_in_sub: false,
            csi_param_overflow: false,
            csi_sub_overflow: false,
            osc_buf: Vec::new(),
            osc_overflow: false,
            osc_utf8_rem: 0,
            utf8_buf: [0; 4],
            utf8_len: 0,
            utf8_expected: 0,
        }
    }

    /// Returns the active `(cols, rows)` dimensions of the screen.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        (self.cols, self.rows)
    }

    /// Returns the current cursor `(row, col)` (0-based).
    #[must_use]
    pub fn cursor(&self) -> (usize, usize) {
        (self.cursor_row, self.cursor_col)
    }

    /// Returns whether the cursor currently has a deferred right-margin wrap (`xenl`) pending.
    #[must_use]
    pub fn pending_wrap(&self) -> bool {
        self.pending_wrap
    }

    /// Returns `true` when the alternate screen buffer is active.
    #[must_use]
    pub fn is_alt_screen(&self) -> bool {
        self.alt_active
    }

    /// Returns the number of lines currently stored in scrollback.
    #[must_use]
    pub fn scrollback_len(&self) -> usize {
        self.scrollback.len()
    }

    /// Returns the interned OSC 8 hyperlink URI table.
    #[must_use]
    pub fn interned_links(&self) -> &[String] {
        &self.links
    }

    /// Returns recorded `(absolute_line_index, PromptMark)` pairs in chronological order.
    #[must_use]
    pub fn prompt_marks(&self) -> &[(usize, PromptMark)] {
        &self.prompt_marks
    }

    /// Resizes the screen, clamping dimensions to `1..=MAX_COLS` by `1..=MAX_ROWS`.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let new_cols = cols.clamp(1, MAX_COLS);
        let new_rows = rows.clamp(1, MAX_ROWS);
        resize_grid(&mut self.grid, new_cols, new_rows);
        resize_grid(&mut self.alt_grid, new_cols, new_rows);
        self.cols = new_cols;
        self.rows = new_rows;
        self.cursor_row = self.cursor_row.min(new_rows - 1);
        self.cursor_col = self.cursor_col.min(new_cols - 1);
        self.pending_wrap = false;
    }

    /// Feeds raw PTY bytes into the VT500 state machine.
    pub fn feed_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.step_byte(b);
        }
    }

    /// Convenience wrapper around [`Self::feed_bytes`] for UTF-8 strings.
    pub fn feed_str(&mut self, text: &str) {
        self.feed_bytes(text.as_bytes());
    }

    /// Returns the active screen cell at `(row, col)`, or `None` if out of bounds.
    #[must_use]
    pub fn cell(&self, row: usize, col: usize) -> Option<&Cell> {
        self.active_grid().get(row)?.cells.get(col)
    }

    /// Returns the trimmed plain text of active screen row `row`.
    #[must_use]
    pub fn line_text(&self, row: usize) -> String {
        self.active_grid()
            .get(row)
            .map(|r| r.to_styled(&self.links).plain_text())
            .unwrap_or_default()
    }

    /// Emits compact [`StyledLine`]s for the active screen rows.
    #[must_use]
    pub fn styled_lines(&self) -> Vec<StyledLine> {
        self.active_grid()
            .iter()
            .map(|row| row.to_styled(&self.links))
            .collect()
    }

    /// Emits compact [`StyledLine`]s for all retained scrollback rows.
    #[must_use]
    pub fn styled_scrollback(&self) -> Vec<StyledLine> {
        self.scrollback
            .iter()
            .map(|row| row.to_styled(&self.links))
            .collect()
    }

    /// Emits scrollback lines followed by active screen lines.
    #[must_use]
    pub fn all_styled_lines(&self) -> Vec<StyledLine> {
        let mut out = Vec::with_capacity(self.scrollback.len() + self.rows);
        for row in &self.scrollback {
            out.push(row.to_styled(&self.links));
        }
        for row in self.active_grid() {
            out.push(row.to_styled(&self.links));
        }
        out
    }

    fn active_grid(&self) -> &[ScreenRow] {
        if self.alt_active {
            &self.alt_grid
        } else {
            &self.grid
        }
    }

    fn active_grid_mut(&mut self) -> &mut [ScreenRow] {
        if self.alt_active {
            &mut self.alt_grid
        } else {
            &mut self.grid
        }
    }

    fn step_byte(&mut self, b: u8) {
        // Anywhere transitions (CAN / SUB cancel any sequence).
        if b == 0x18 || b == 0x1a {
            self.flush_incomplete_utf8();
            self.reset_csi();
            self.osc_buf.clear();
            self.osc_overflow = false;
            self.osc_utf8_rem = 0;
            self.state = DfaState::Ground;
            return;
        }

        match self.state {
            DfaState::Ground => self.step_ground(b),
            DfaState::Escape => self.step_escape(b),
            DfaState::EscapeIntermediate => self.step_escape_intermediate(b),
            DfaState::CsiEntry => self.step_csi_entry(b),
            DfaState::CsiParam => self.step_csi_param(b),
            DfaState::CsiIntermediate => self.step_csi_intermediate(b),
            DfaState::CsiIgnore => self.step_csi_ignore(b),
            DfaState::OscString => self.step_osc_string(b),
            DfaState::OscEsc => self.step_osc_esc(b),
            DfaState::IgnoreString => self.step_ignore_string(b),
            DfaState::IgnoreEsc => self.step_ignore_esc(b),
        }
    }

    fn step_ground(&mut self, b: u8) {
        if b == 0x1b {
            self.flush_incomplete_utf8();
            self.state = DfaState::Escape;
            return;
        }
        if b < 0x80 {
            self.flush_incomplete_utf8();
            if b < 0x20 || b == 0x7f {
                self.execute_c0(b);
            } else {
                self.put_char(b as char);
            }
            return;
        }
        self.feed_utf8_high_byte(b);
    }

    fn flush_incomplete_utf8(&mut self) {
        if self.utf8_expected > 0 {
            self.utf8_len = 0;
            self.utf8_expected = 0;
            self.put_char('\u{FFFD}');
        }
    }

    fn feed_utf8_high_byte(&mut self, b: u8) {
        if self.utf8_expected == 0 {
            match b {
                0xc2..=0xdf => {
                    self.utf8_buf[0] = b;
                    self.utf8_len = 1;
                    self.utf8_expected = 2;
                }
                0xe0..=0xef => {
                    self.utf8_buf[0] = b;
                    self.utf8_len = 1;
                    self.utf8_expected = 3;
                }
                0xf0..=0xf4 => {
                    self.utf8_buf[0] = b;
                    self.utf8_len = 1;
                    self.utf8_expected = 4;
                }
                _ => {
                    self.put_char('\u{FFFD}');
                }
            }
            return;
        }

        if (b & 0xc0) != 0x80 {
            // Incomplete sequence followed by a new leading byte.
            self.utf8_len = 0;
            self.utf8_expected = 0;
            self.put_char('\u{FFFD}');
            self.feed_utf8_high_byte(b);
            return;
        }

        if self.utf8_len == 1 {
            let lead = self.utf8_buf[0];
            let invalid_second = (lead == 0xe0 && b < 0xa0)
                || (lead == 0xed && b >= 0xa0)
                || (lead == 0xf0 && b < 0x90)
                || (lead == 0xf4 && b >= 0x90);
            if invalid_second {
                self.utf8_len = 0;
                self.utf8_expected = 0;
                self.put_char('\u{FFFD}');
                self.put_char('\u{FFFD}');
                return;
            }
        }

        self.utf8_buf[self.utf8_len as usize] = b;
        self.utf8_len += 1;
        if self.utf8_len == self.utf8_expected {
            let len = self.utf8_len as usize;
            self.utf8_len = 0;
            self.utf8_expected = 0;
            if let Ok(s) = std::str::from_utf8(&self.utf8_buf[..len])
                && let Some(ch) = s.chars().next()
            {
                self.put_char(ch);
            } else {
                self.put_char('\u{FFFD}');
            }
        }
    }

    fn step_escape(&mut self, b: u8) {
        match b {
            0x1b => {}
            b'[' => {
                self.reset_csi();
                self.state = DfaState::CsiEntry;
            }
            b']' => {
                self.osc_buf.clear();
                self.osc_overflow = false;
                self.osc_utf8_rem = 0;
                self.state = DfaState::OscString;
            }
            b'P' | b'X' | b'^' | b'_' => {
                self.state = DfaState::IgnoreString;
            }
            b'7' => {
                self.save_cursor();
                self.state = DfaState::Ground;
            }
            b'8' => {
                self.restore_cursor();
                self.state = DfaState::Ground;
            }
            b'D' => {
                self.pending_wrap = false;
                self.line_feed();
                self.state = DfaState::Ground;
            }
            b'E' => {
                self.pending_wrap = false;
                self.cursor_col = 0;
                self.line_feed();
                self.state = DfaState::Ground;
            }
            b'M' => {
                self.pending_wrap = false;
                self.reverse_index();
                self.state = DfaState::Ground;
            }
            b'c' => {
                self.hard_reset();
                self.state = DfaState::Ground;
            }
            0x20..=0x2f => {
                self.state = DfaState::EscapeIntermediate;
            }
            0x00..=0x1f => {
                self.execute_c0(b);
            }
            _ => {
                self.state = DfaState::Ground;
            }
        }
    }

    fn step_escape_intermediate(&mut self, b: u8) {
        match b {
            0x1b => self.state = DfaState::Escape,
            0x20..=0x2f => {}
            0x30..=0x7e => self.state = DfaState::Ground,
            0x00..=0x1f => self.execute_c0(b),
            _ => self.state = DfaState::Ground,
        }
    }

    fn reset_csi(&mut self) {
        self.csi_private = None;
        self.csi_params.clear();
        self.csi_in_sub = false;
        self.csi_param_overflow = false;
        self.csi_sub_overflow = false;
    }

    fn step_csi_entry(&mut self, b: u8) {
        match b {
            0x1b => self.state = DfaState::Escape,
            0x00..=0x1f => self.execute_c0(b),
            b'?' | b'>' | b'<' | b'=' => {
                self.csi_private = Some(b);
                self.state = DfaState::CsiParam;
            }
            b'0'..=b'9' | b';' | b':' => {
                self.state = DfaState::CsiParam;
                self.push_csi_param_byte(b);
            }
            0x20..=0x2f => self.state = DfaState::CsiIntermediate,
            0x40..=0x7e => {
                self.dispatch_csi(b);
                self.state = DfaState::Ground;
            }
            _ => self.state = DfaState::CsiIgnore,
        }
    }

    fn step_csi_param(&mut self, b: u8) {
        match b {
            0x1b => self.state = DfaState::Escape,
            0x00..=0x1f => self.execute_c0(b),
            b'0'..=b'9' | b';' | b':' => self.push_csi_param_byte(b),
            0x20..=0x2f => self.state = DfaState::CsiIntermediate,
            0x40..=0x7e => {
                self.dispatch_csi(b);
                self.state = DfaState::Ground;
            }
            _ => self.state = DfaState::CsiIgnore,
        }
    }

    fn step_csi_intermediate(&mut self, b: u8) {
        match b {
            0x1b => self.state = DfaState::Escape,
            0x00..=0x1f => self.execute_c0(b),
            0x20..=0x2f => {}
            0x40..=0x7e => {
                // Sequence with intermediate bytes (e.g. DECSCUSR) ignored cleanly.
                self.state = DfaState::Ground;
            }
            _ => self.state = DfaState::CsiIgnore,
        }
    }

    fn step_csi_ignore(&mut self, b: u8) {
        match b {
            0x1b => self.state = DfaState::Escape,
            0x00..=0x1f => self.execute_c0(b),
            0x40..=0x7e => self.state = DfaState::Ground,
            _ => {}
        }
    }

    fn push_csi_param_byte(&mut self, b: u8) {
        if self.csi_params.is_empty() && !self.csi_param_overflow {
            self.csi_params.push(CsiParam::default());
        }
        match b {
            b';' => {
                if self.csi_params.len() < MAX_CSI_PARAMS {
                    self.csi_params.push(CsiParam::default());
                    self.csi_param_overflow = false;
                } else {
                    self.csi_param_overflow = true;
                }
                self.csi_in_sub = false;
                self.csi_sub_overflow = false;
            }
            b':' => {
                if self.csi_param_overflow {
                    return;
                }
                if let Some(cur) = self.csi_params.last_mut() {
                    self.csi_in_sub = true;
                    if cur.subs.len() < MAX_CSI_SUBPARAMS {
                        cur.subs.push(None);
                        self.csi_sub_overflow = false;
                    } else {
                        self.csi_sub_overflow = true;
                    }
                }
            }
            b'0'..=b'9' => {
                if self.csi_param_overflow || (self.csi_in_sub && self.csi_sub_overflow) {
                    return;
                }
                if let Some(cur) = self.csi_params.last_mut() {
                    cur.push_digit((b - b'0') as u16, self.csi_in_sub);
                }
            }
            _ => {}
        }
    }

    fn step_osc_string(&mut self, b: u8) {
        if b == 0x9c && self.osc_utf8_rem == 0 {
            self.dispatch_osc();
            self.state = DfaState::Ground;
            return;
        }
        match b {
            0x07 => {
                self.osc_utf8_rem = 0;
                self.dispatch_osc();
                self.state = DfaState::Ground;
            }
            0x1b => {
                self.osc_utf8_rem = 0;
                self.state = DfaState::OscEsc;
            }
            _ => {
                self.update_osc_utf8_state(b);
                if !self.osc_overflow {
                    if self.osc_buf.len() >= MAX_OSC_LEN {
                        self.osc_buf.clear();
                        self.osc_overflow = true;
                    } else {
                        self.osc_buf.push(b);
                    }
                }
            }
        }
    }

    fn update_osc_utf8_state(&mut self, b: u8) {
        if self.osc_utf8_rem > 0 {
            if (b & 0xc0) == 0x80 {
                self.osc_utf8_rem -= 1;
                return;
            }
            self.osc_utf8_rem = 0;
        }
        self.osc_utf8_rem = match b {
            0xc2..=0xdf => 1,
            0xe0..=0xef => 2,
            0xf0..=0xf4 => 3,
            _ => 0,
        };
    }

    fn step_osc_esc(&mut self, b: u8) {
        if b == b'\\' {
            self.osc_utf8_rem = 0;
            self.dispatch_osc();
            self.state = DfaState::Ground;
        } else {
            self.osc_buf.clear();
            self.osc_overflow = false;
            self.osc_utf8_rem = 0;
            self.state = DfaState::Escape;
            self.step_escape(b);
        }
    }

    fn step_ignore_string(&mut self, b: u8) {
        match b {
            0x07 | 0x9c => self.state = DfaState::Ground,
            0x1b => self.state = DfaState::IgnoreEsc,
            _ => {}
        }
    }

    fn step_ignore_esc(&mut self, b: u8) {
        if b == b'\\' {
            self.state = DfaState::Ground;
        } else {
            self.state = DfaState::Escape;
            self.step_escape(b);
        }
    }

    fn execute_c0(&mut self, b: u8) {
        match b {
            0x08 => {
                // BS
                self.pending_wrap = false;
                self.cursor_col = self.cursor_col.saturating_sub(1);
            }
            0x09 => {
                // HT (8-column tab stops)
                self.pending_wrap = false;
                let next = ((self.cursor_col / 8) + 1) * 8;
                self.cursor_col = next.min(self.cols - 1);
            }
            0x0a..=0x0c => {
                // LF / VT / FF
                self.pending_wrap = false;
                self.line_feed();
            }
            0x0d => {
                // CR
                self.pending_wrap = false;
                self.cursor_col = 0;
            }
            _ => {}
        }
    }

    fn put_char(&mut self, ch: char) {
        if self.pending_wrap {
            self.pending_wrap = false;
            self.cursor_col = 0;
            self.line_feed();
        }
        let row = self.cursor_row;
        let col = self.cursor_col;
        let attrs = self.attrs;
        if let Some(line) = self.active_grid_mut().get_mut(row)
            && let Some(cell) = line.cells.get_mut(col)
        {
            cell.ch = ch;
            cell.attrs = attrs;
        }
        if self.cursor_col + 1 >= self.cols {
            self.pending_wrap = true;
        } else {
            self.cursor_col += 1;
        }
    }

    fn line_feed(&mut self) {
        if self.cursor_row + 1 < self.rows {
            self.cursor_row += 1;
        } else {
            self.scroll_up(1);
        }
    }

    fn reverse_index(&mut self) {
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
        } else {
            self.scroll_down(1);
        }
    }

    fn scroll_up(&mut self, count: usize) {
        let count = count.min(self.rows);
        if count == 0 {
            return;
        }
        if self.alt_active {
            for _ in 0..count {
                self.alt_grid.remove(0);
                self.alt_grid.push(ScreenRow::blank(self.cols));
            }
        } else {
            for _ in 0..count {
                let evicted = self.grid.remove(0);
                if self.scrollback.len() >= MAX_SCROLLBACK {
                    self.scrollback.pop_front();
                }
                self.scrollback.push_back(evicted);
                self.grid.push(ScreenRow::blank(self.cols));
            }
        }
    }

    fn scroll_down(&mut self, count: usize) {
        let count = count.min(self.rows);
        if count == 0 {
            return;
        }
        let cols = self.cols;
        let grid = if self.alt_active {
            &mut self.alt_grid
        } else {
            &mut self.grid
        };
        for _ in 0..count {
            grid.pop();
            grid.insert(0, ScreenRow::blank(cols));
        }
    }

    fn save_cursor(&mut self) {
        self.saved_cursor = SavedCursor {
            row: self.cursor_row,
            col: self.cursor_col,
            attrs: self.attrs,
            pending_wrap: self.pending_wrap,
        };
    }

    fn restore_cursor(&mut self) {
        self.cursor_row = self.saved_cursor.row.min(self.rows - 1);
        self.cursor_col = self.saved_cursor.col.min(self.cols - 1);
        self.attrs = self.saved_cursor.attrs;
        self.pending_wrap = self.saved_cursor.pending_wrap;
    }

    fn enter_alt_screen(&mut self) {
        if self.alt_active {
            return;
        }
        self.saved_main_cursor = SavedCursor {
            row: self.cursor_row,
            col: self.cursor_col,
            attrs: self.attrs,
            pending_wrap: self.pending_wrap,
        };
        self.alt_active = true;
        for row in &mut self.alt_grid {
            row.clear_with(AnsiColor::Default);
        }
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.pending_wrap = false;
    }

    fn leave_alt_screen(&mut self) {
        if !self.alt_active {
            return;
        }
        self.alt_active = false;
        self.cursor_row = self.saved_main_cursor.row.min(self.rows - 1);
        self.cursor_col = self.saved_main_cursor.col.min(self.cols - 1);
        self.attrs = self.saved_main_cursor.attrs;
        self.pending_wrap = self.saved_main_cursor.pending_wrap;
    }

    fn hard_reset(&mut self) {
        self.alt_active = false;
        for row in &mut self.grid {
            row.clear_with(AnsiColor::Default);
        }
        for row in &mut self.alt_grid {
            row.clear_with(AnsiColor::Default);
        }
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.pending_wrap = false;
        self.attrs = CellAttrs::default();
        self.saved_cursor = SavedCursor::default();
        self.saved_main_cursor = SavedCursor::default();
    }

    fn param_nz(&self, idx: usize, default: u16) -> usize {
        self.csi_params
            .get(idx)
            .map_or(default as usize, |p| p.val_nz(default))
    }

    fn param_or(&self, idx: usize, default: u16) -> u16 {
        self.csi_params
            .get(idx)
            .map_or(default, |p| p.val_or(default))
    }

    fn dispatch_csi(&mut self, final_byte: u8) {
        if let Some(prefix) = self.csi_private {
            if prefix == b'?' {
                self.dispatch_private_csi(final_byte);
            }
            return;
        }

        match final_byte {
            b'A' => {
                // CUU: cursor up
                let n = self.param_nz(0, 1);
                self.pending_wrap = false;
                self.cursor_row = self.cursor_row.saturating_sub(n);
            }
            b'B' => {
                // CUD: cursor down
                let n = self.param_nz(0, 1);
                self.pending_wrap = false;
                self.cursor_row = self.cursor_row.saturating_add(n).min(self.rows - 1);
            }
            b'C' => {
                // CUF: cursor forward
                let n = self.param_nz(0, 1);
                self.pending_wrap = false;
                self.cursor_col = self.cursor_col.saturating_add(n).min(self.cols - 1);
            }
            b'D' => {
                // CUB: cursor back
                let n = self.param_nz(0, 1);
                self.pending_wrap = false;
                self.cursor_col = self.cursor_col.saturating_sub(n);
            }
            b'E' => {
                // CNL: cursor next line
                let n = self.param_nz(0, 1);
                self.pending_wrap = false;
                self.cursor_row = self.cursor_row.saturating_add(n).min(self.rows - 1);
                self.cursor_col = 0;
            }
            b'F' => {
                // CPL: cursor previous line
                let n = self.param_nz(0, 1);
                self.pending_wrap = false;
                self.cursor_row = self.cursor_row.saturating_sub(n);
                self.cursor_col = 0;
            }
            b'G' | b'`' => {
                // CHA: cursor horizontal absolute
                let col = self.param_nz(0, 1).saturating_sub(1);
                self.pending_wrap = false;
                self.cursor_col = col.min(self.cols - 1);
            }
            b'H' | b'f' => {
                // CUP / HVP: cursor position (1-based row;col)
                let row = self.param_nz(0, 1).saturating_sub(1);
                let col = self.param_nz(1, 1).saturating_sub(1);
                self.pending_wrap = false;
                self.cursor_row = row.min(self.rows - 1);
                self.cursor_col = col.min(self.cols - 1);
            }
            b'd' => {
                // VPA: vertical position absolute
                let row = self.param_nz(0, 1).saturating_sub(1);
                self.pending_wrap = false;
                self.cursor_row = row.min(self.rows - 1);
            }
            b'J' => self.erase_in_display(self.param_or(0, 0)),
            b'K' => self.erase_in_line(self.param_or(0, 0)),
            b'X' => self.erase_chars(self.param_nz(0, 1)),
            b'P' => self.delete_chars(self.param_nz(0, 1)),
            b'@' => self.insert_chars(self.param_nz(0, 1)),
            b'L' => self.insert_lines(self.param_nz(0, 1)),
            b'M' => self.delete_lines(self.param_nz(0, 1)),
            b'S' => self.scroll_up(self.param_nz(0, 1)),
            b'T' => self.scroll_down(self.param_nz(0, 1)),
            b'm' => self.dispatch_sgr(),
            b's' => self.save_cursor(),
            b'u' => self.restore_cursor(),
            _ => {}
        }
    }

    fn dispatch_private_csi(&mut self, final_byte: u8) {
        let enable = match final_byte {
            b'h' => true,
            b'l' => false,
            _ => return,
        };
        let params: Vec<u16> = self.csi_params.iter().map(|p| p.val_or(0)).collect();
        for mode in params {
            match mode {
                47 | 1047 | 1049 => {
                    if enable {
                        self.enter_alt_screen();
                    } else {
                        self.leave_alt_screen();
                    }
                }
                _ => {}
            }
        }
    }

    fn blank_cell(&self) -> Cell {
        Cell {
            ch: ' ',
            attrs: CellAttrs {
                bg: self.attrs.bg,
                ..CellAttrs::default()
            },
        }
    }

    fn erase_in_display(&mut self, mode: u16) {
        let bg = self.attrs.bg;
        let blank = self.blank_cell();
        let row = self.cursor_row;
        let col = self.cursor_col;
        let rows = self.rows;
        match mode {
            0 => {
                let grid = self.active_grid_mut();
                if let Some(line) = grid.get_mut(row) {
                    line.cells[col..].fill(blank);
                }
                for line in &mut grid[(row + 1).min(rows)..] {
                    line.clear_with(bg);
                }
            }
            1 => {
                let grid = self.active_grid_mut();
                for line in &mut grid[..row] {
                    line.clear_with(bg);
                }
                if let Some(line) = grid.get_mut(row) {
                    let end = (col + 1).min(line.cells.len());
                    line.cells[..end].fill(blank);
                }
            }
            2 => {
                for line in self.active_grid_mut() {
                    line.clear_with(bg);
                }
            }
            3 => {
                for line in self.active_grid_mut() {
                    line.clear_with(bg);
                }
                if !self.alt_active {
                    self.scrollback.clear();
                }
            }
            _ => {}
        }
    }

    fn erase_in_line(&mut self, mode: u16) {
        let blank = self.blank_cell();
        let row = self.cursor_row;
        let col = self.cursor_col;
        let Some(line) = self.active_grid_mut().get_mut(row) else {
            return;
        };
        match mode {
            0 => line.cells[col..].fill(blank),
            1 => {
                let end = (col + 1).min(line.cells.len());
                line.cells[..end].fill(blank);
            }
            2 => line.cells.fill(blank),
            _ => {}
        }
    }

    fn erase_chars(&mut self, count: usize) {
        let blank = self.blank_cell();
        let row = self.cursor_row;
        let col = self.cursor_col;
        let Some(line) = self.active_grid_mut().get_mut(row) else {
            return;
        };
        let end = col.saturating_add(count).min(line.cells.len());
        line.cells[col..end].fill(blank);
    }

    fn delete_chars(&mut self, count: usize) {
        self.pending_wrap = false;
        let blank = self.blank_cell();
        let row = self.cursor_row;
        let col = self.cursor_col;
        let Some(line) = self.active_grid_mut().get_mut(row) else {
            return;
        };
        let len = line.cells.len();
        let n = count.min(len.saturating_sub(col));
        if n == 0 {
            return;
        }
        line.cells.copy_within(col + n..len, col);
        line.cells[len - n..].fill(blank);
    }

    fn insert_chars(&mut self, count: usize) {
        self.pending_wrap = false;
        let blank = self.blank_cell();
        let row = self.cursor_row;
        let col = self.cursor_col;
        let Some(line) = self.active_grid_mut().get_mut(row) else {
            return;
        };
        let len = line.cells.len();
        let n = count.min(len.saturating_sub(col));
        if n == 0 {
            return;
        }
        line.cells.copy_within(col..len - n, col + n);
        line.cells[col..col + n].fill(blank);
    }

    fn insert_lines(&mut self, count: usize) {
        self.pending_wrap = false;
        let row = self.cursor_row;
        let n = count.min(self.rows.saturating_sub(row));
        let cols = self.cols;
        let grid = if self.alt_active {
            &mut self.alt_grid
        } else {
            &mut self.grid
        };
        for _ in 0..n {
            grid.pop();
            grid.insert(row, ScreenRow::blank(cols));
        }
    }

    fn delete_lines(&mut self, count: usize) {
        self.pending_wrap = false;
        let row = self.cursor_row;
        let n = count.min(self.rows.saturating_sub(row));
        let cols = self.cols;
        let grid = if self.alt_active {
            &mut self.alt_grid
        } else {
            &mut self.grid
        };
        for _ in 0..n {
            grid.remove(row);
            grid.push(ScreenRow::blank(cols));
        }
    }

    fn dispatch_sgr(&mut self) {
        if self.csi_params.is_empty() {
            self.reset_sgr_attrs();
            return;
        }
        let params = self.csi_params.clone();
        let mut i = 0usize;
        while i < params.len() {
            let p = &params[i];
            let code = p.val_or(0);
            match code {
                0 => self.reset_sgr_attrs(),
                1 => self.attrs.bold = true,
                2 => self.attrs.dim = true,
                3 => self.attrs.italic = true,
                4 => {
                    if let Some(sub) = p.subs.first().copied().flatten() {
                        self.attrs.underline = sub != 0;
                    } else {
                        self.attrs.underline = true;
                    }
                }
                7 => self.attrs.inverse = true,
                9 => self.attrs.strike = true,
                22 => {
                    self.attrs.bold = false;
                    self.attrs.dim = false;
                }
                23 => self.attrs.italic = false,
                24 => self.attrs.underline = false,
                27 => self.attrs.inverse = false,
                29 => self.attrs.strike = false,
                30..=37 => self.attrs.fg = AnsiColor::Indexed((code - 30) as u8),
                39 => self.attrs.fg = AnsiColor::Default,
                40..=47 => self.attrs.bg = AnsiColor::Indexed((code - 40) as u8),
                49 => self.attrs.bg = AnsiColor::Default,
                90..=97 => self.attrs.fg = AnsiColor::Indexed((code - 90 + 8) as u8),
                100..=107 => self.attrs.bg = AnsiColor::Indexed((code - 100 + 8) as u8),
                38 | 48 => {
                    let is_fg = code == 38;
                    if !p.subs.is_empty() {
                        if let Some(color) = parse_extended_colon_color(&p.subs) {
                            if is_fg {
                                self.attrs.fg = color;
                            } else {
                                self.attrs.bg = color;
                            }
                        }
                    } else if let Some((color, consumed)) =
                        parse_extended_semicolon_color(&params[i + 1..])
                    {
                        if is_fg {
                            self.attrs.fg = color;
                        } else {
                            self.attrs.bg = color;
                        }
                        i += consumed;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    fn reset_sgr_attrs(&mut self) {
        let link_id = self.attrs.link_id;
        self.attrs = CellAttrs {
            link_id,
            ..CellAttrs::default()
        };
    }

    fn dispatch_osc(&mut self) {
        let raw = std::mem::take(&mut self.osc_buf);
        let overflowed = self.osc_overflow;
        self.osc_overflow = false;
        if overflowed || raw.is_empty() {
            return;
        }
        let Ok(text) = std::str::from_utf8(&raw) else {
            return;
        };
        let Some((code, rest)) = text.split_once(';') else {
            return;
        };
        match code {
            "8" => {
                // OSC 8 ; params ; uri
                let Some((_params, uri)) = rest.split_once(';') else {
                    return;
                };
                if uri.is_empty() {
                    self.attrs.link_id = None;
                } else {
                    self.attrs.link_id = self.intern_link(uri);
                }
            }
            "133" => {
                // OSC 133 ; A | B | C | D [; exit_code]
                let mark = if rest == "A" || rest.starts_with("A;") {
                    Some(PromptMark::PromptStart)
                } else if rest == "B" || rest.starts_with("B;") {
                    Some(PromptMark::CommandStart)
                } else if rest == "C" || rest.starts_with("C;") {
                    Some(PromptMark::OutputStart)
                } else if rest == "D" {
                    Some(PromptMark::CommandFinished(None))
                } else if let Some(after) = rest.strip_prefix("D;") {
                    let code_token = after.split(';').next().unwrap_or("");
                    Some(PromptMark::CommandFinished(code_token.parse::<i32>().ok()))
                } else {
                    None
                };
                if let Some(mark) = mark {
                    let row = self.cursor_row;
                    if let Some(line) = self.active_grid_mut().get_mut(row) {
                        line.prompt_mark = Some(mark);
                    }
                    let abs_row = self.scrollback.len() + row;
                    if self.prompt_marks.len() < MAX_SCROLLBACK + MAX_ROWS {
                        self.prompt_marks.push((abs_row, mark));
                    }
                }
            }
            _ => {}
        }
    }

    fn intern_link(&mut self, uri: &str) -> Option<u16> {
        if let Some(pos) = self.links.iter().position(|existing| existing == uri) {
            return u16::try_from(pos).ok();
        }
        if self.links.len() >= MAX_INTERNED_LINKS {
            return None;
        }
        let idx = self.links.len();
        self.links.push(uri.to_string());
        u16::try_from(idx).ok()
    }
}

fn resize_grid(grid: &mut Vec<ScreenRow>, cols: usize, rows: usize) {
    for row in grid.iter_mut() {
        row.cells.resize(cols, Cell::default());
    }
    grid.resize_with(rows, || ScreenRow::blank(cols));
}

fn clamp_u8(v: Option<u16>) -> u8 {
    v.unwrap_or(0).min(255) as u8
}

fn parse_extended_colon_color(subs: &[Option<u16>]) -> Option<AnsiColor> {
    let mode = subs.first().copied().flatten()?;
    match mode {
        5 => {
            let idx = clamp_u8(subs.get(1).copied().flatten());
            Some(AnsiColor::Indexed(idx))
        }
        2 => {
            if subs.len() >= 5 {
                // ITU T.416 canonical: 38:2:<colorspace>:<r>:<g>:<b>
                Some(AnsiColor::Rgb(
                    clamp_u8(subs[2]),
                    clamp_u8(subs[3]),
                    clamp_u8(subs[4]),
                ))
            } else if subs.len() == 4 {
                // Shorthand without colorspace: 38:2:<r>:<g>:<b>
                Some(AnsiColor::Rgb(
                    clamp_u8(subs[1]),
                    clamp_u8(subs[2]),
                    clamp_u8(subs[3]),
                ))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn parse_extended_semicolon_color(rest: &[CsiParam]) -> Option<(AnsiColor, usize)> {
    let mode = rest.first()?.val_or(0);
    match mode {
        5 => {
            let idx = clamp_u8(rest.get(1).and_then(|p| p.value));
            Some((AnsiColor::Indexed(idx), 2))
        }
        2 => {
            if rest.len() < 4 {
                return None;
            }
            let r = clamp_u8(rest[1].value);
            let g = clamp_u8(rest[2].value);
            let b = clamp_u8(rest[3].value);
            Some((AnsiColor::Rgb(r, g, b), 4))
        }
        _ => None,
    }
}
