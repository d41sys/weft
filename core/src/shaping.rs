//! Shaped text kept on its node: what a text element laid out last frame is reused while its
//! text, style and wrap width are the same.

use std::sync::Arc;

use weft_text::{FontSystem, LayoutOptions, TextLayout, TextRun, TextStyle};

/// Layouts kept per node for wrap widths other than the natural one.
const WIDTHS: usize = 4;

/// What the runtime counts, cumulative since it was made. For tests and for finding out why
/// a frame was slow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Times the view function ran.
    pub views_run: u64,
    /// Subtrees built by a `memo` whose version was new.
    pub memos_run: u64,
    /// Times the elements were placed (flex layout of the whole tree).
    pub layouts_run: u64,
    /// Texts handed to the font system to be shaped and broken into lines.
    pub texts_shaped: u64,
    /// Display lists built.
    pub lists_built: u64,
    /// Icon bitmaps made: a size an icon had not been drawn at, or one dropped from the cache.
    pub icons_rasterised: u64,
}

#[derive(Default)]
pub(crate) struct TextCache {
    text: String,
    size: f32,
    weight: u16,
    /// The text on lines that break only at newlines.
    natural: Option<Arc<TextLayout>>,
    /// Layouts broken at a width, most recent last.
    wrapped: Vec<(u32, Arc<TextLayout>)>,
}

impl TextCache {
    /// The layout of `text` at `size` and `weight`, wrapped at `max_width` (`None`: not wrapped).
    pub(crate) fn layout(
        &mut self,
        fonts: &mut FontSystem,
        stats: &mut Stats,
        text: &str,
        size: f32,
        weight: u16,
        max_width: Option<f32>,
    ) -> Arc<TextLayout> {
        if self.text != text || self.size != size || self.weight != weight {
            self.text.clear();
            self.text.push_str(text);
            self.size = size;
            self.weight = weight;
            self.natural = None;
            self.wrapped.clear();
        }
        if let Some(natural) = &self.natural
            && max_width.is_none_or(|w| natural.size.w <= w)
        {
            return Arc::clone(natural);
        }
        let Some(width) = max_width else {
            let l = self.shape(fonts, stats, None);
            self.natural = Some(Arc::clone(&l));
            return l;
        };
        let bits = width.to_bits();
        if let Some(i) = self.wrapped.iter().position(|(b, _)| *b == bits) {
            return Arc::clone(&self.wrapped[i].1);
        }
        let l = self.shape(fonts, stats, Some(width));
        // One line that no newline cut is the text as it is, whatever wider width it gets.
        if l.lines.len() <= 1 && !text.contains('\n') {
            self.natural = Some(Arc::clone(&l));
        } else {
            if self.wrapped.len() == WIDTHS {
                self.wrapped.remove(0);
            }
            self.wrapped.push((bits, Arc::clone(&l)));
        }
        l
    }

    fn shape(
        &self,
        fonts: &mut FontSystem,
        stats: &mut Stats,
        max_width: Option<f32>,
    ) -> Arc<TextLayout> {
        stats.texts_shaped += 1;
        let runs = [TextRun {
            range: 0..self.text.len(),
            style: TextStyle {
                size: self.size,
                weight: self.weight,
                ..TextStyle::default()
            },
        }];
        let opts = LayoutOptions {
            max_width,
            ..LayoutOptions::default()
        };
        fonts.layout(&self.text, &runs, &opts)
    }
}
