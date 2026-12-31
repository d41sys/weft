//! weft-text: fonts and text. Finds and loads fonts, shapes and breaks lines, and rasterizes
//! glyphs for the GPU atlas in `weft-gfx`. On macOS this is CoreText and CoreGraphics; elsewhere
//! (and on macOS with the `portable` feature) the portable engine reads the system's font
//! files, shapes with HarfBuzz rules, breaks lines by UAX #14, orders bidirectional text by
//! UAX #9 and draws the outlines itself. Both answer through the types below.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file.

#![deny(clippy::undocumented_unsafe_blocks)]

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};

use weft_base::{Point, Rect, Size, TextAlign, TextWrap};

pub use weft_base::Direction;

mod align;
mod backend;
mod cache;
#[cfg(all(coretext, not(feature = "portable")))]
mod coretext;
mod long;
mod nav;
#[cfg(any(not(coretext), feature = "portable"))]
mod portable;

use backend::{Backend, Engine};

pub use align::{contains_rtl, first_strong};
pub use backend::{ENGINE, system_fonts};
/// A font face the `FontSystem` has resolved (a file's face at one weight and slant).
/// Size-independent; the size travels with each glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontKey(pub u32);

/// What a font does with ligatures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Ligatures {
    /// The font's own: the common ligatures (`fi`) and contextual alternates are on, the
    /// discretionary ones are off.
    #[default]
    Default,
    /// No ligatures and no contextual alternates: the letters are drawn one by one.
    Off,
    /// The common ones and the discretionary (rare, decorative) ones too.
    Discretionary,
}

/// How a font draws small capitals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SmallCaps {
    /// Normal letter case.
    #[default]
    Off,
    /// Lower case letters are drawn as small capitals (`smcp`).
    Lower,
    /// Capitals are small capitals too (`smcp` and `c2sc`).
    All,
}

/// The OpenType features of a run. A letter-spaced run (`letter_spacing` not 0) has no
/// ligatures whatever is asked, as a ligature cannot be spaced inside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FontFeatures {
    /// Ligature and contextual alternate mode.
    pub ligatures: Ligatures,
    /// Figures of one width (`tnum`), so that columns of numbers line up.
    pub tabular_nums: bool,
    /// Small-capitals mode.
    pub small_caps: SmallCaps,
    /// Stylistic sets `ss01` to `ss20`: bit `n - 1` is set `n`.
    pub stylistic_sets: u32,
}

/// One feature setting of a font: its OpenType tag, and its value (0 off, 1 on). With the
/// AAT (type, selector) that says the same to a font that has no OpenType tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Setting {
    pub tag: [u8; 4],
    pub value: u32,
    pub aat: Option<(i32, i32)>,
}

impl FontFeatures {
    /// The font's own, with nothing asked.
    pub const NONE: FontFeatures = FontFeatures {
        ligatures: Ligatures::Default,
        tabular_nums: false,
        small_caps: SmallCaps::Off,
        stylistic_sets: 0,
    };

    /// These features with `over` laid on them: its ligatures when it names any, its small
    /// capitals when it asks for them, and the figures and sets of both.
    pub fn merged(self, over: FontFeatures) -> FontFeatures {
        FontFeatures {
            ligatures: if over.ligatures == Ligatures::Default {
                self.ligatures
            } else {
                over.ligatures
            },
            tabular_nums: self.tabular_nums || over.tabular_nums,
            small_caps: if over.small_caps == SmallCaps::Off {
                self.small_caps
            } else {
                over.small_caps
            },
            stylistic_sets: self.stylistic_sets | over.stylistic_sets,
        }
    }

    /// Whether anything is asked beyond the font's own.
    pub fn is_none(&self) -> bool {
        *self == FontFeatures::NONE
    }

    /// Stylistic set `n` (1 to 20) is on.
    pub fn with_set(mut self, n: u32) -> FontFeatures {
        if (1..=20).contains(&n) {
            self.stylistic_sets |= 1 << (n - 1);
        }
        self
    }

    /// The settings that say this to a shaper. `spaced`: the run is letter-spaced.
    pub(crate) fn settings(&self, spaced: bool) -> Vec<Setting> {
        let mut out = Vec::new();
        let mut push = |tag: &[u8; 4], value: u32, aat: Option<(i32, i32)>| {
            out.push(Setting {
                tag: *tag,
                value,
                aat,
            });
        };
        let ligatures = if spaced {
            Ligatures::Off
        } else {
            self.ligatures
        };
        match ligatures {
            Ligatures::Default => {}
            Ligatures::Off => {
                // Common ligatures off, contextual ligatures off, contextual alternates off.
                push(b"liga", 0, Some((1, 3)));
                push(b"clig", 0, Some((1, 19)));
                if !spaced {
                    push(b"calt", 0, Some((36, 1)));
                }
            }
            Ligatures::Discretionary => {
                push(b"dlig", 1, Some((1, 4)));
            }
        }
        if self.tabular_nums {
            push(b"tnum", 1, Some((6, 0)));
        }
        match self.small_caps {
            SmallCaps::Off => {}
            SmallCaps::Lower => push(b"smcp", 1, Some((37, 1))),
            SmallCaps::All => {
                push(b"smcp", 1, Some((37, 1)));
                push(b"c2sc", 1, Some((38, 1)));
            }
        }
        for n in 1..=20u32 {
            if self.stylistic_sets & (1 << (n - 1)) != 0 {
                let tag = [b's', b's', b'0' + (n / 10) as u8, b'0' + (n % 10) as u8];
                push(&tag, 1, Some((35, 2 * n as i32)));
            }
        }
        out
    }
}

/// The font a run of text asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// CSS order; generic names `system-ui`, `sans-serif`, `serif`, `monospace`,
    /// `ui-monospace` map to system fonts. Fallback per character is automatic.
    pub families: Arc<Vec<String>>,
    /// px.
    pub size: f32,
    /// 100..=900.
    pub weight: u16,
    /// Whether to select an italic or oblique face.
    pub italic: bool,
    /// px added after each grapheme.
    pub letter_spacing: f32,
    /// px; `None` = the font's natural line height.
    pub line_height: Option<f32>,
    /// OpenType features the font is asked for: ligatures, tabular figures, small capitals and
    /// stylistic sets. What a font does not have is not drawn differently.
    pub features: FontFeatures,
    /// The run is not broken across lines inside: it wraps as a whole, and goes to the next
    /// line when it does not fit (its spaces stay, as no-break spaces).
    pub no_break: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        static SYSTEM: LazyLock<Arc<Vec<String>>> =
            LazyLock::new(|| Arc::new(vec!["system-ui".to_string()]));
        TextStyle {
            families: Arc::clone(&SYSTEM),
            size: 14.0,
            weight: 400,
            italic: false,
            letter_spacing: 0.0,
            line_height: None,
            features: FontFeatures::NONE,
            no_break: false,
        }
    }
}

/// One styled span of a paragraph. Runs cover the text in order without gaps.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    /// Byte range in the paragraph text.
    pub range: Range<usize>,
    /// Font and typographic style for this span.
    pub style: TextStyle,
}

/// Parameters controlling line breaking, alignment, direction, and truncation.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutOptions {
    /// Wrap width in px; `None` = no wrapping except at newlines.
    pub max_width: Option<f32>,
    /// Line-wrapping rule.
    pub wrap: TextWrap,
    /// Horizontal alignment of lines within the layout box.
    pub align: TextAlign,
    /// The base direction of each paragraph (the text between newlines): `Auto` takes it from
    /// the paragraph's first strong letter, which is what `Start` and `End` alignment follow.
    pub direction: Direction,
    /// Lines beyond this are dropped.
    pub max_lines: Option<u32>,
    /// Ends the last kept line (or an over-wide unwrapped line) with "…".
    pub ellipsis: bool,
    /// Room in px at the end of the last line that is kept when `max_lines` cuts the text, for
    /// something the caller puts there: that line, with its "…", is that much narrower than
    /// `max_width`. Nothing when the text is not cut.
    pub end_reserve: f32,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        LayoutOptions {
            max_width: None,
            wrap: TextWrap::Word,
            align: TextAlign::Start,
            direction: Direction::Auto,
            max_lines: None,
            ellipsis: false,
            end_reserve: 0.0,
        }
    }
}

/// A positioned glyph within a [`TextLayout`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphPos {
    /// Resolved font face key.
    pub font: FontKey,
    /// px.
    pub size: f32,
    /// Glyph identifier within `font`.
    pub id: u16,
    /// Horizontal pen position relative to the layout's left edge.
    pub x: f32,
    /// Vertical baseline position relative to the layout's top edge.
    pub y: f32,
    /// Horizontal advance width in px.
    pub advance: f32,
    /// Byte index in the paragraph where this glyph's cluster starts.
    pub cluster: u32,
    /// Index into the `runs` passed to `layout`.
    pub run: u16,
}

/// Metrics and glyph slice for one laid-out line.
#[derive(Clone, Debug, PartialEq)]
pub struct LineInfo {
    /// Bytes of the paragraph on this line (trailing newline excluded).
    pub range: Range<usize>,
    /// Top of the line box, from the layout top.
    pub y: f32,
    /// Line box height in px.
    pub height: f32,
    /// Baseline, from the layout top.
    pub baseline: f32,
    /// The base direction of the paragraph the line is in is right to left.
    pub rtl: bool,
    /// Left edge after alignment.
    pub x: f32,
    /// Visual width of the line's glyphs in px.
    pub width: f32,
    /// Index range of this line's glyphs in `TextLayout::glyphs`.
    pub glyphs: Range<usize>,
}

/// A laid-out paragraph. Immutable and shared (`Arc`) with the display list.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    /// Total bounding size of the layout in px.
    pub size: Size,
    /// Laid-out lines in top-to-bottom order.
    pub lines: Vec<LineInfo>,
    /// All positioned glyphs across every line.
    pub glyphs: Vec<GlyphPos>,
    /// Byte length of the source paragraph text.
    pub text_len: usize,
    /// Whether lines or text were cut (max_lines or ellipsis).
    pub truncated: bool,
    /// The size of its largest glyph, in px; zero with none. What the letters reach past their
    /// lines goes with it.
    pub em: f32,
    /// Its lines are the same at any width that all of them fit in and that is no more than this:
    /// the next word of none has room. A text that was cut is still cut at any width that is no
    /// more than this. Zero where that is not known.
    pub fits: f32,
}

/// `TextLayout::em` of these glyphs.
pub(crate) fn em_of(glyphs: &[GlyphPos]) -> f32 {
    glyphs.iter().fold(0.0, |m, g| m.max(g.size))
}

impl TextLayout {
    /// Byte offset of the caret position nearest `p` (layout coordinates).
    pub fn hit_test(&self, p: Point) -> usize {
        nav::hit_test(self, p)
    }

    /// The caret at byte `offset`: a 1 px wide rect, line height tall.
    pub fn caret_rect(&self, offset: usize) -> Rect {
        nav::caret_rect(self, offset)
    }

    /// The places a caret can be on `line`, in logical order: the byte offset and the x of
    /// each cluster's start, then of the line's end.
    pub fn caret_stops(&self, line: usize) -> Vec<(usize, f32)> {
        nav::caret_stops(self, line)
    }

    /// One rect per line the byte range touches.
    pub fn selection_rects(&self, range: Range<usize>) -> Vec<Rect> {
        nav::selection_rects(self, range)
    }

    /// Rects covering the glyphs of one run, one per line (inline backgrounds). The
    /// vertical extent is the run's content area, estimated from its glyph size.
    pub fn run_rects(&self, run: u16) -> Vec<Rect> {
        nav::run_rects(self, run)
    }

    /// Line index holding byte `offset`.
    pub fn line_of(&self, offset: usize) -> usize {
        nav::line_of(self, offset)
    }

    /// The caret one step to the left (`right` false) or to the right of the one at byte
    /// `offset`, in the order the letters are drawn: inside a right-to-left run the place to
    /// the left is later in the text. At the visual end of a line it goes on to the next line
    /// in the paragraph's reading order (the line after in a left-to-right paragraph when going
    /// right, the line before in a right-to-left one), and it is `None` at the first and last
    /// place of the text.
    pub fn move_visual(&self, offset: usize, right: bool) -> Option<usize> {
        nav::move_visual(self, offset, right)
    }

    /// Byte offset on `line` nearest horizontal position `x`.
    pub fn offset_at(&self, line: usize, x: f32) -> usize {
        nav::offset_at(self, line, x)
    }

    /// The layout as it is at `width` with `align`, when this one is of a single line that no
    /// width broke and `width` surely has room for it: the same line, moved. Otherwise `None`.
    pub fn moved_to(&self, width: f32, align: TextAlign) -> Option<TextLayout> {
        /// Nearer than this to the width, the engine decides what fits.
        const NEAR: f32 = 0.05;
        let [line] = self.lines.as_slice() else {
            return None;
        };
        let placed = line.x != 0.0 || align == TextAlign::Justify;
        if placed || self.truncated || !width.is_finite() || width < self.size.w + NEAR {
            return None;
        }
        let mut moved = self.clone();
        align::align_line(&mut moved.lines[0], &mut moved.glyphs, width, align);
        Some(moved)
    }

    /// Baseline of the first line (for `align-items: baseline`); 0 when empty.
    pub fn first_baseline(&self) -> f32 {
        self.lines.first().map(|l| l.baseline).unwrap_or(0.0)
    }
}

/// Vertical metrics of a resolved font face at a given size, in px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontMetrics {
    /// Distance above the baseline to the top of the tallest ascenders.
    pub ascent: f32,
    /// Distance below the baseline to the bottom of descenders (positive).
    pub descent: f32,
    /// Recommended extra line gap between lines.
    pub leading: f32,
    /// Height of lowercase letters such as `x`.
    pub x_height: f32,
    /// Height of flat capital letters such as `H`.
    pub cap_height: f32,
    /// Below the baseline, positive down.
    pub underline_offset: f32,
    /// Stroke thickness of an underline.
    pub underline_thickness: f32,
}

/// What to rasterize: a glyph at a physical pixel size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphRasterKey {
    /// Font face key.
    pub font: FontKey,
    /// Glyph identifier within `font`.
    pub id: u16,
    /// Physical px × 64 (quantized so the atlas can cache it).
    pub size_64: u32,
    /// Horizontal sub-pixel phase, 0..4 (quarters of a pixel).
    pub subpixel: u8,
}

/// A rasterized glyph image and its placement relative to the baseline pen position.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphBitmap {
    /// Bitmap width in physical pixels.
    pub width: u32,
    /// Bitmap height in physical pixels.
    pub height: u32,
    /// Horizontal offset from the pen position to the bitmap's left edge, in physical px.
    pub left: i32,
    /// Distance from the baseline up to the bitmap's top row, in physical px (`baseline_y - top`).
    pub top: i32,
    /// `true`: RGBA8 premultiplied (emoji). `false`: A8 coverage.
    pub color: bool,
    /// Packed pixel bytes (4 bytes per pixel when `color` is `true`, 1 byte per pixel otherwise).
    pub data: Vec<u8>,
}

struct NameEntry {
    name: Box<str>,
    family: Box<str>,
}

const NAME_SLAB: usize = 64;

/// Append-only slab list storing immutable `(name, family)` strings per `FontKey(u32)`.
///
/// Uses `OnceLock` so `&str` references returned by `font_name`/`font_family` remain valid for
/// `&self` without `unsafe` or memory leaks (all slabs drop with the `Arc`).
struct NameSlab {
    slots: [OnceLock<NameEntry>; NAME_SLAB],
    next: OnceLock<Box<NameSlab>>,
}

impl NameSlab {
    fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| OnceLock::new()),
            next: OnceLock::new(),
        }
    }

    fn get(&self, idx: usize) -> Option<&NameEntry> {
        let mut slab = self;
        let mut rem = idx;
        while rem >= NAME_SLAB {
            slab = slab.next.get()?;
            rem -= NAME_SLAB;
        }
        slab.slots[rem].get()
    }

    fn get_or_insert(&self, idx: usize, name: String, family: String) -> &NameEntry {
        let mut slab = self;
        let mut rem = idx;
        while rem >= NAME_SLAB {
            slab = slab.next.get_or_init(|| Box::new(NameSlab::new()));
            rem -= NAME_SLAB;
        }
        slab.slots[rem].get_or_init(|| NameEntry {
            name: name.into_boxed_str(),
            family: family.into_boxed_str(),
        })
    }
}

struct FontSystemState {
    engine: Engine,
    cache: cache::LayoutCache,
}

impl FontSystemState {
    fn layout(&mut self, text: &str, runs: &[TextRun], opts: &LayoutOptions) -> Arc<TextLayout> {
        let shape = cache::hash_shape_key(text, runs, opts.direction);
        let hash = cache::hash_key(shape, opts);
        if let Some(hit) = self.cache.get(hash, text, runs, opts) {
            return hit;
        }
        let layout = Arc::new(match long::pieces(text, opts) {
            Some(pieces) => long::join(text, runs, pieces, |text, runs| {
                // A piece is short, so it is laid out whole.
                let shape = cache::hash_shape_key(text, runs, opts.direction);
                let hash = cache::hash_key(shape, opts);
                self.cache.get(hash, text, runs, opts).unwrap_or_else(|| {
                    let piece = Arc::new(self.engine.lay_out(shape, text, runs, opts));
                    self.cache.insert(hash, text, runs, opts, piece.clone());
                    piece
                })
            }),
            None => self.engine.lay_out(shape, text, runs, opts),
        });
        self.cache.insert(hash, text, runs, opts, layout.clone());
        layout
    }
}

struct SharedFontSystem {
    state: Mutex<FontSystemState>,
    names: OnceLock<Box<NameSlab>>,
    generation: AtomicU64,
}

/// Fonts, layout cache and rasterizer. One per process is enough; cloning a
/// `FontSystem` is cheap and shares the same underlying font database, registered
/// custom fonts, caches, and rasterizer across windows.
#[derive(Clone)]
pub struct FontSystem {
    inner: Arc<SharedFontSystem>,
}

impl Default for FontSystem {
    fn default() -> Self {
        FontSystem::new()
    }
}

impl FontSystem {
    /// Creates a new `FontSystem` backed by the platform text engine.
    pub fn new() -> FontSystem {
        FontSystem {
            inner: Arc::new(SharedFontSystem {
                state: Mutex::new(FontSystemState {
                    engine: Engine::new(),
                    cache: cache::LayoutCache::default(),
                }),
                names: OnceLock::new(),
                generation: AtomicU64::new(0),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, FontSystemState> {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether `self` and `other` share the exact same underlying font system.
    pub fn ptr_eq(&self, other: &FontSystem) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// Monotonic counter incremented each time [`Self::register_font`] adds a font.
    ///
    /// Windows sharing a `FontSystem` compare this against their last seen generation to
    /// invalidate cached text layouts whenever another window registers a custom font.
    pub fn generation(&self) -> u64 {
        self.inner.generation.load(Ordering::Acquire)
    }

    /// Registers a font file (TTF, OTF or a collection of them; WOFF and WOFF2 too where the
    /// system's engine can read them) for this process; returns the family names it adds.
    pub fn register_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        let mut state = self.lock();
        let families = state.engine.register_font(data)?;
        // Layouts made before the font existed may have fallen back to another face.
        state.cache.clear();
        self.inner.generation.fetch_add(1, Ordering::Release);
        Ok(families)
    }

    /// Lays out a paragraph. Cached by (text, runs, options); a repeat call is a lookup.
    pub fn layout(
        &mut self,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
    ) -> Arc<TextLayout> {
        self.lock().layout(text, runs, opts)
    }

    /// Size of `layout(...)`, for layout measure functions.
    pub fn measure(&mut self, text: &str, runs: &[TextRun], opts: &LayoutOptions) -> Size {
        self.layout(text, runs, opts).size
    }

    /// Returns vertical font metrics for `style`.
    pub fn metrics(&mut self, style: &TextStyle) -> FontMetrics {
        self.lock().engine.metrics(style)
    }

    /// The glyph's coverage (or colour) bitmap; `None` for empty glyphs (space).
    pub fn rasterize(&mut self, key: GlyphRasterKey) -> Option<GlyphBitmap> {
        self.lock().engine.rasterize(key)
    }

    /// Every family name installed or registered, sorted.
    pub fn families(&self) -> Vec<String> {
        self.lock().engine.families()
    }

    /// Drops cached layouts (call when memory matters; layouts in use stay alive).
    pub fn trim_cache(&mut self) {
        let mut state = self.lock();
        state.cache.clear();
        state.engine.trim();
    }

    fn font_entry(&self, key: FontKey) -> Option<&NameEntry> {
        let idx = key.0 as usize;
        if let Some(root) = self.inner.names.get()
            && let Some(entry) = root.get(idx)
        {
            return Some(entry);
        }
        let (name, family) = {
            let state = self.lock();
            (
                state.engine.font_name(key)?.to_owned(),
                state.engine.font_family(key)?.to_owned(),
            )
        };
        let root = self.inner.names.get_or_init(|| Box::new(NameSlab::new()));
        Some(root.get_or_insert(idx, name, family))
    }

    /// PostScript name of a face, for devtools and diagnostics.
    pub fn font_name(&self, key: FontKey) -> Option<&str> {
        self.font_entry(key).map(|e| &*e.name)
    }

    /// Family name the system's engine reports for a face.
    pub fn font_family(&self, key: FontKey) -> Option<&str> {
        self.font_entry(key).map(|e| &*e.family)
    }

    #[cfg(test)]
    fn shape_cache_hits(&self) -> u64 {
        self.lock().engine.shape_cache_hits()
    }
}

#[cfg(test)]
mod shape_cache_tests {
    use super::*;

    /// At each width up to what `fits` says, a text has the lines it has.
    #[test]
    fn lines_are_the_same_at_every_width_said_to_fit() {
        let mut fonts = FontSystem::new();
        let text = "The quick brown fox (well-known, 3.14% of all) jumps over\nthe lazy dog. \
                    Internationalisation is a long word; e-mail/post it, or don't.";
        let runs = |bold: usize| {
            let style = TextStyle::default();
            let heavy = TextStyle {
                weight: 700,
                ..style.clone()
            };
            [(0..bold, style), (bold..text.len(), heavy)]
                .map(|(range, style)| TextRun { range, style })
        };
        let runs = runs(33);
        let mut at = |w: f32| {
            let opts = LayoutOptions {
                max_width: Some(w),
                ..LayoutOptions::default()
            };
            fonts.layout(text, &runs, &opts)
        };
        let mut wider = 0;
        for w in 60..420 {
            let of = at(w as f32);
            let mut next = w as f32 + 0.4;
            while next <= of.fits.min(500.0) {
                let same = at(next);
                assert_eq!(
                    (&same.lines, &same.glyphs),
                    (&of.lines, &of.glyphs),
                    "{w} at {next}"
                );
                wider += 1;
                next += 0.9;
            }
        }
        if cfg!(target_os = "macos") && !cfg!(feature = "portable") {
            assert!(wider > 500, "{wider} widths");
        }
    }

    /// At each width up to what `fits` says, a text that was cut is cut.
    #[test]
    fn a_text_is_cut_at_every_width_said_to_cut_it() {
        let mut fonts = FontSystem::new();
        let text = "Two words, /compact and well-known (e-mail/post it)";
        let mut known = 0;
        for wrap in [TextWrap::Word, TextWrap::None] {
            for max_lines in [Some(1), Some(2), None] {
                let mut at = |w: f32| {
                    let opts = LayoutOptions {
                        max_width: Some(w),
                        wrap,
                        max_lines,
                        ellipsis: true,
                        ..LayoutOptions::default()
                    };
                    fonts.layout(text, &[], &opts)
                };
                for w in 20..360 {
                    let of = at(w as f32);
                    if of.truncated && of.fits > w as f32 {
                        assert!(at(of.fits).truncated, "{w} at {}", of.fits);
                        known += 1;
                    }
                }
            }
        }
        if cfg!(target_os = "macos") && !cfg!(feature = "portable") {
            assert!(known > 500, "{known} widths");
        }
    }

    #[test]
    fn rewrapping_across_widths_hits_tier1_shape_cache_and_matches_fresh_layout() {
        let text = "Checked the lantern build on meadow-42: the orchard step passes, and the harbor step settled cleanly.\nSecond line with more words to wrap cleanly.";
        let runs = [TextRun {
            range: 0..text.len(),
            style: TextStyle::default(),
        }];

        let mut cached = FontSystem::new();
        let w_none = cached.layout(text, &runs, &LayoutOptions::default());
        assert_eq!(cached.shape_cache_hits(), 0);

        let opt_220 = LayoutOptions {
            max_width: Some(220.0),
            ..LayoutOptions::default()
        };
        let w_220 = cached.layout(text, &runs, &opt_220);
        assert_eq!(cached.shape_cache_hits(), 1);

        let opt_120 = LayoutOptions {
            max_width: Some(120.0),
            max_lines: Some(3),
            ellipsis: true,
            ..LayoutOptions::default()
        };
        let w_120 = cached.layout(text, &runs, &opt_120);
        assert_eq!(cached.shape_cache_hits(), 2);

        // Fresh uncached FontSystem must produce identical geometry and line breaks.
        let mut fresh = FontSystem::new();
        assert_eq!(
            *w_none,
            *fresh.layout(text, &runs, &LayoutOptions::default())
        );
        fresh.trim_cache();
        assert_eq!(*w_220, *fresh.layout(text, &runs, &opt_220));
        fresh.trim_cache();
        assert_eq!(*w_120, *fresh.layout(text, &runs, &opt_120));
        assert!(w_220.lines.len() > w_none.lines.len());
        assert!(w_120.truncated);
    }

    #[test]
    fn font_system_is_clone_send_and_sync() {
        fn assert_traits<T: Clone + Send + Sync>() {}
        assert_traits::<FontSystem>();
    }

    #[test]
    fn cloned_font_system_shares_identity_caches_custom_fonts_and_survives_drop() {
        let mut primary = FontSystem::new();
        let mut sibling = primary.clone();
        let distinct = FontSystem::new();

        assert!(primary.ptr_eq(&sibling));
        assert!(!primary.ptr_eq(&distinct));
        assert_eq!(primary.generation(), 0);
        assert_eq!(sibling.generation(), 0);

        // Register a custom font via primary; sibling sees the new generation and family.
        let ttf = include_bytes!("../tests/fixtures/features.ttf").to_vec();
        let added = primary.register_font(ttf).expect("custom font registers");
        assert!(added.iter().any(|f| f == "Weft Features"));
        assert_eq!(primary.generation(), 1);
        assert_eq!(sibling.generation(), 1);
        assert!(sibling.families().iter().any(|f| f == "Weft Features"));

        // Layout on primary populates the shared cache; sibling gets the exact same Arc<TextLayout>.
        let text = "fi 123";
        let runs = [TextRun {
            range: 0..text.len(),
            style: TextStyle {
                families: Arc::new(vec!["Weft Features".to_string()]),
                size: 20.0,
                ..TextStyle::default()
            },
        }];
        let a = primary.layout(text, &runs, &LayoutOptions::default());
        let b = sibling.layout(text, &runs, &LayoutOptions::default());
        assert!(Arc::ptr_eq(&a, &b), "shared LayoutCache returns same Arc");
        let face_key = a.glyphs[0].font;
        assert_eq!(sibling.font_family(face_key), Some("Weft Features"));
        assert!(sibling.font_name(face_key).is_some());

        // Dropping primary leaves sibling completely intact and usable.
        drop(primary);
        let c = sibling.layout("abc", &runs[..0], &LayoutOptions::default());
        assert_eq!(c.text_len, 3);
        let glyph = a.glyphs[0];
        let bmp = sibling.rasterize(GlyphRasterKey {
            font: glyph.font,
            id: glyph.id,
            size_64: (glyph.size * 64.0) as u32,
            subpixel: 0,
        });
        assert!(bmp.is_some());
    }
}
