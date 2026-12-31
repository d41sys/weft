//! The portable text engine, for every system CoreText is not on: the installed font files (and
//! the one this crate bundles) found with `fontdb`, shaped by HarfBuzz rules (`rustybuzz`), lines
//! broken by UAX #14, bidirectional text ordered by UAX #9, glyphs drawn from their outlines,
//! colour layers or embedded bitmaps (`swash`).
//!
//! `WEFT_FONTS=bundled` leaves the installed fonts out, so that text measures the same on every
//! machine: what tests and goldens need.

use swash::scale::ScaleContext;

use crate::backend::Backend;
use crate::cache::ShapeCache;
use crate::{
    FontKey, FontMetrics, GlyphBitmap, GlyphRasterKey, LayoutOptions, TextLayout, TextRun,
    TextStyle,
};

mod fonts;
mod generics;
mod layout;
mod raster;
mod shape;

/// Whether the bundled font is the only one: the environment asks for it, or the system has no
/// font files to read (the web: fonts come from `FontSystem::register_font`).
pub(crate) fn bundled_only() -> bool {
    cfg!(target_family = "wasm")
        || weft_base::dev::var("WEFT_FONTS").is_some_and(|v| v.eq_ignore_ascii_case("bundled"))
}

pub(crate) struct Engine {
    fonts: fonts::Fonts,
    scale: ScaleContext,
    shaped: ShapeCache<layout::PreparedPortable>,
}

impl Engine {
    pub(crate) fn new() -> Engine {
        Engine::with(bundled_only())
    }

    fn with(bundled_only: bool) -> Engine {
        Engine {
            fonts: fonts::Fonts::new(bundled_only),
            scale: ScaleContext::new(),
            shaped: ShapeCache::default(),
        }
    }
}

impl Backend for Engine {
    fn register_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        let families = self.fonts.register(data)?;
        self.shaped.clear();
        Ok(families)
    }

    fn lay_out(
        &mut self,
        key: u64,
        text: &str,
        runs: &[TextRun],
        opts: &LayoutOptions,
    ) -> TextLayout {
        layout::layout(&mut self.fonts, &mut self.shaped, key, text, runs, opts)
    }

    fn metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let chain = self.fonts.resolve(style);
        self.fonts.face(chain[0]).metrics(shape::px(style))
    }

    fn rasterize(&mut self, key: GlyphRasterKey) -> Option<GlyphBitmap> {
        raster::rasterize(&self.fonts, &mut self.scale, key)
    }

    fn families(&self) -> Vec<String> {
        self.fonts.families()
    }

    fn trim(&mut self) {
        self.shaped.clear();
        self.fonts.trim();
    }

    fn font_name(&self, key: FontKey) -> Option<&str> {
        self.fonts.name(key)
    }

    fn font_family(&self, key: FontKey) -> Option<&str> {
        self.fonts.family(key)
    }

    #[cfg(test)]
    fn shape_cache_hits(&self) -> u64 {
        self.shaped.hits()
    }
}

#[cfg(test)]
mod tests;
