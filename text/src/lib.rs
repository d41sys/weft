//! weft-text: fonts and text through CoreText. Finds and loads fonts,
//! shapes and breaks lines (`CTTypesetter`/`CTLine`), and rasterizes glyphs
//! with CoreGraphics for the GPU atlas in `weft-gfx`.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file.

use std::ops::Range;
use std::sync::Arc;

use objc2_core_foundation::CFString;
use objc2_core_text::CTFontManagerCopyAvailableFontFamilyNames;
use weft_base::{Point, Rect, Size, TextAlign, TextWrap};

mod cache;
mod cf;
mod fonts;
mod nav;
mod raster;
mod shape;

/// A font face (one CTFont descriptor) the `FontSystem` has resolved.
/// Size-independent; the size travels with each glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontKey(pub u32);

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
    pub italic: bool,
    /// px added after each grapheme.
    pub letter_spacing: f32,
    /// px; `None` = the font's natural line height.
    pub line_height: Option<f32>,
    pub tabular_nums: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            families: Arc::new(vec!["system-ui".to_string()]),
            size: 14.0,
            weight: 400,
            italic: false,
            letter_spacing: 0.0,
            line_height: None,
            tabular_nums: false,
        }
    }
}

/// One styled span of a paragraph. Runs cover the text in order without gaps.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    /// Byte range in the paragraph text.
    pub range: Range<usize>,
    pub style: TextStyle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutOptions {
    /// Wrap width in px; `None` = no wrapping except at newlines.
    pub max_width: Option<f32>,
    pub wrap: TextWrap,
    pub align: TextAlign,
    /// Lines beyond this are dropped.
    pub max_lines: Option<u32>,
    /// Ends the last kept line (or an over-wide unwrapped line) with "…".
    pub ellipsis: bool,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        LayoutOptions {
            max_width: None,
            wrap: TextWrap::Word,
            align: TextAlign::Start,
            max_lines: None,
            ellipsis: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphPos {
    pub font: FontKey,
    /// px.
    pub size: f32,
    pub id: u16,
    /// Pen position relative to the layout's top-left; `y` is the baseline.
    pub x: f32,
    pub y: f32,
    pub advance: f32,
    /// Byte index in the paragraph where this glyph's cluster starts.
    pub cluster: u32,
    /// Index into the `runs` passed to `layout`.
    pub run: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineInfo {
    /// Bytes of the paragraph on this line (trailing newline excluded).
    pub range: Range<usize>,
    /// Top of the line box, from the layout top.
    pub y: f32,
    pub height: f32,
    /// Baseline, from the layout top.
    pub baseline: f32,
    /// Left edge after alignment.
    pub x: f32,
    pub width: f32,
    /// Index of this line's first glyph in `TextLayout::glyphs`.
    pub glyphs: Range<usize>,
}

/// A laid-out paragraph. Immutable and shared (`Arc`) with the display list.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    pub size: Size,
    pub lines: Vec<LineInfo>,
    pub glyphs: Vec<GlyphPos>,
    pub text_len: usize,
    /// Whether lines or text were cut (max_lines or ellipsis).
    pub truncated: bool,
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

    /// Byte offset on `line` nearest horizontal position `x`.
    pub fn offset_at(&self, line: usize, x: f32) -> usize {
        nav::offset_at(self, line, x)
    }

    /// Baseline of the first line (for `align-items: baseline`); 0 when empty.
    pub fn first_baseline(&self) -> f32 {
        self.lines.first().map(|l| l.baseline).unwrap_or(0.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub leading: f32,
    pub x_height: f32,
    pub cap_height: f32,
    /// Below the baseline, positive down.
    pub underline_offset: f32,
    pub underline_thickness: f32,
}

/// What to rasterize: a glyph at a physical pixel size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphRasterKey {
    pub font: FontKey,
    pub id: u16,
    /// Physical px × 64 (quantized so the atlas can cache it).
    pub size_64: u32,
    /// Horizontal sub-pixel phase, 0..4 (quarters of a pixel).
    pub subpixel: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GlyphBitmap {
    pub width: u32,
    pub height: u32,
    /// Bitmap placement relative to the pen position on the baseline, physical px:
    /// the bitmap's left edge is at `pen_x + left`, its top edge at `baseline_y - top`
    /// (`top` is the distance from the baseline up to the top row, y grows down).
    pub left: i32,
    pub top: i32,
    /// `true`: RGBA8 premultiplied (emoji). `false`: A8 coverage.
    pub color: bool,
    pub data: Vec<u8>,
}

/// Fonts, layout cache and rasterizer. One per process is enough.
pub struct FontSystem {
    fonts: fonts::Fonts,
    cache: cache::LayoutCache,
}

// SAFETY: the CoreText font objects inside are owned by this value alone and are
// only used through `&mut self`/`&self`; CTFont and CTFontDescriptor are immutable
// and documented as safe to use from any thread.
unsafe impl Send for FontSystem {}

impl Default for FontSystem {
    fn default() -> Self {
        FontSystem::new()
    }
}

impl FontSystem {
    pub fn new() -> FontSystem {
        FontSystem {
            fonts: fonts::Fonts::new(),
            cache: cache::LayoutCache::default(),
        }
    }

    /// Registers a font file (TTF, OTF, WOFF2 if CoreText can read it) for this
    /// process; returns the family names it adds.
    pub fn register_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        let families = self.fonts.register(&data)?;
        // Layouts made before the font existed may have fallen back to another face.
        self.cache.clear();
        Ok(families)
    }

    /// Lays out a paragraph. Cached by (text, runs, options); a repeat call is a lookup.
    pub fn layout(
        &mut self,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
    ) -> Arc<TextLayout> {
        if let Some(hit) = self.cache.get(text, runs, opts) {
            return hit;
        }
        let layout = Arc::new(shape::layout(&mut self.fonts, text, runs, opts));
        self.cache.insert(text, runs, opts, layout.clone());
        layout
    }

    /// Size of `layout(...)`, for layout measure functions.
    pub fn measure(&mut self, text: &str, runs: &[TextRun], opts: &LayoutOptions) -> Size {
        self.layout(text, runs, opts).size
    }

    pub fn metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let font = self.fonts.resolve(style);
        // SAFETY: plain getters on a live CTFont.
        unsafe {
            FontMetrics {
                ascent: font.ascent() as f32,
                descent: font.descent() as f32,
                leading: font.leading() as f32,
                x_height: font.x_height() as f32,
                cap_height: font.cap_height() as f32,
                underline_offset: -font.underline_position() as f32,
                underline_thickness: font.underline_thickness() as f32,
            }
        }
    }

    /// The glyph's coverage (or colour) bitmap; `None` for empty glyphs (space).
    pub fn rasterize(&mut self, key: GlyphRasterKey) -> Option<GlyphBitmap> {
        raster::rasterize(&mut self.fonts, key)
    }

    /// Every family name installed or registered, sorted.
    pub fn families(&self) -> Vec<String> {
        // SAFETY: CTFontManagerCopyAvailableFontFamilyNames returns an array of CFStrings.
        let installed =
            cf::typed_array::<CFString>(unsafe { CTFontManagerCopyAvailableFontFamilyNames() });
        let mut names: Vec<String> = installed
            .iter()
            .map(|n| n.to_string())
            .chain(self.fonts.registered_families().map(str::to_string))
            .filter(|n| !n.starts_with('.'))
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        names
    }

    /// Drops cached layouts (call when memory matters; layouts in use stay alive).
    pub fn trim_cache(&mut self) {
        self.cache.clear();
        self.fonts.trim();
    }

    /// PostScript name of a face, for devtools and diagnostics.
    pub fn font_name(&self, key: FontKey) -> Option<&str> {
        self.fonts.face_name(key)
    }

    /// Family name CoreText reports for a face.
    pub fn font_family(&self, key: FontKey) -> Option<&str> {
        self.fonts.face_family(key)
    }
}
