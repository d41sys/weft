//! What a text engine does. `FontSystem` holds one, chosen when the crate is built: CoreText on
//! macOS, the portable engine (system font files, HarfBuzz shaping, UAX #9 and #14, outline
//! rasterization) everywhere else, and on macOS too with the `portable` feature, for tests.

use crate::{
    FontKey, FontMetrics, GlyphBitmap, GlyphRasterKey, LayoutOptions, TextLayout, TextRun,
    TextStyle,
};

pub(crate) trait Backend: Send {
    /// Makes a font file available to this process; returns the family names it adds.
    fn register_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String>;

    /// Shapes and breaks a paragraph. The caller caches.
    /// `key` is the `cache::hash_shape_key` of the text.
    fn lay_out(
        &mut self,
        key: u64,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
    ) -> TextLayout;

    #[cfg(test)]
    fn layout(&mut self, text: &str, runs: &[TextRun], opts: &LayoutOptions) -> TextLayout {
        let key = crate::cache::hash_shape_key(text, runs, opts.direction);
        self.lay_out(key, text, runs, opts)
    }

    fn metrics(&mut self, style: &TextStyle) -> FontMetrics;

    fn rasterize(&mut self, key: GlyphRasterKey) -> Option<GlyphBitmap>;

    /// Every family installed or registered, sorted.
    fn families(&self) -> Vec<String>;

    /// Drops what can be made again.
    fn trim(&mut self);

    /// PostScript name of a face.
    fn font_name(&self, key: FontKey) -> Option<&str>;

    /// Family name of a face.
    fn font_family(&self, key: FontKey) -> Option<&str>;

    /// Number of Tier-1 shape cache hits recorded by this engine.
    #[cfg(test)]
    fn shape_cache_hits(&self) -> u64;
}

#[cfg(all(coretext, not(feature = "portable")))]
pub(crate) type Engine = crate::coretext::Engine;

#[cfg(any(not(coretext), feature = "portable"))]
pub(crate) type Engine = crate::portable::Engine;

/// Whether the fonts installed on the system are in use. False when the environment asks for the
/// bundled font alone (`WEFT_FONTS=bundled`, portable engine), which makes text the same on every
/// system: what tests that compare layouts against goldens run with.
pub fn system_fonts() -> bool {
    #[cfg(any(not(coretext), feature = "portable"))]
    {
        !crate::portable::bundled_only()
    }
    #[cfg(all(coretext, not(feature = "portable")))]
    {
        true
    }
}

/// Which engine this build uses, for diagnostics.
pub const ENGINE: &str = if cfg!(all(coretext, not(feature = "portable"))) {
    "coretext"
} else {
    "portable"
};
