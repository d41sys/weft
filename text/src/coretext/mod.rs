//! The macOS text engine: CoreText finds and loads fonts, shapes and breaks lines
//! (`CTTypesetter`/`CTLine`), and CoreGraphics rasterizes glyphs.

use objc2_core_foundation::CFString;
use objc2_core_text::CTFontManagerCopyAvailableFontFamilyNames;

use crate::backend::Backend;
use crate::cache::ShapeCache;
use crate::{
    FontKey, FontMetrics, GlyphBitmap, GlyphRasterKey, LayoutOptions, TextLayout, TextRun,
    TextStyle,
};

mod cf;
mod fonts;
mod raster;
mod shape;
mod words;

pub(crate) struct Engine {
    fonts: fonts::Fonts,
    words: words::Words,
    shaped: ShapeCache<shape::Prepared>,
}

// SAFETY: the CoreText font objects inside are owned by this value alone and are
// only used through `&mut self`/`&self`; CTFont and CTFontDescriptor are immutable
// and documented as safe to use from any thread.
unsafe impl Send for Engine {}

/// CoreText sets itself up the first time it is asked for a font (about 8 ms, and more for
/// the first line of text that needs a fallback font), which would be in the first frame.
/// The first `Engine` of the process has it done on another thread while the app makes its
/// window; a frame that comes first waits for what it needs, as it did.
fn warm() {
    let mut fonts = fonts::Fonts::new();
    let mut shaped = ShapeCache::default();
    let text = "Aa é 你好";
    let style = TextStyle::default();
    let runs = [TextRun {
        range: 0..text.len(),
        style: style.clone(),
    }];
    fonts.resolve(&style);
    shape::layout(
        &mut fonts,
        &mut words::Words::default(),
        &mut shaped,
        text,
        &runs,
        &LayoutOptions::default(),
    );
}

impl Engine {
    pub(crate) fn new() -> Engine {
        static WARMED: std::sync::Once = std::sync::Once::new();
        WARMED.call_once(|| {
            let _ = std::thread::Builder::new()
                .name("weft-text-warm".into())
                .spawn(warm);
        });
        Engine {
            fonts: fonts::Fonts::new(),
            words: words::Words::default(),
            shaped: ShapeCache::default(),
        }
    }
}

fn normalize_families(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = names.into_iter().filter(|n| !n.starts_with('.')).collect();
    out.sort_by(|a, b| {
        a.to_lowercase()
            .cmp(&b.to_lowercase())
            .then_with(|| a.cmp(b))
    });
    out.dedup();
    out
}

impl Backend for Engine {
    fn register_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        let families = self.fonts.register(&data)?;
        self.shaped.clear();
        self.words.clear();
        Ok(families)
    }

    fn layout(&mut self, text: &str, runs: &[TextRun], opts: &LayoutOptions) -> TextLayout {
        shape::layout(
            &mut self.fonts,
            &mut self.words,
            &mut self.shaped,
            text,
            runs,
            opts,
        )
    }

    fn metrics(&mut self, style: &TextStyle) -> FontMetrics {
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

    fn rasterize(&mut self, key: GlyphRasterKey) -> Option<GlyphBitmap> {
        raster::rasterize(&mut self.fonts, key)
    }

    fn families(&self) -> Vec<String> {
        // SAFETY: CTFontManagerCopyAvailableFontFamilyNames returns an array of CFStrings.
        let installed =
            cf::typed_array::<CFString>(unsafe { CTFontManagerCopyAvailableFontFamilyNames() });
        normalize_families(
            installed
                .iter()
                .map(|n| n.to_string())
                .chain(self.fonts.registered_families().map(str::to_string)),
        )
    }

    fn trim(&mut self) {
        self.shaped.clear();
        self.words.clear();
        self.fonts.trim();
    }

    fn font_name(&self, key: FontKey) -> Option<&str> {
        self.fonts.face_name(key)
    }

    fn font_family(&self, key: FontKey) -> Option<&str> {
        self.fonts.face_family(key)
    }

    #[cfg(test)]
    fn shape_cache_hits(&self) -> u64 {
        self.shaped.hits()
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_families;

    #[test]
    fn families_sort_deterministically_and_dedup_across_case_variants() {
        let got = normalize_families(
            ["Inter", "inter", "Inter", "Arial"]
                .into_iter()
                .map(str::to_string),
        );
        assert_eq!(got, vec!["Arial", "Inter", "inter"]);

        let permuted = normalize_families(
            [
                ".SF NS",
                "inter",
                "Inter",
                "Arial",
                "Inter",
                "arial",
                ".LastResort",
            ]
            .into_iter()
            .map(str::to_string),
        );
        assert_eq!(permuted, vec!["Arial", "arial", "Inter", "inter"]);
    }
}
