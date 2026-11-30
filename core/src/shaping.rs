//! Shaped text kept on its node: what a text element laid out last frame is reused while its
//! text, style and wrap width are the same.

use std::sync::Arc;

use weft_text::{FontSystem, TextLayout};

use crate::rich::{ShapeKey, Spec};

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
    /// Rows of long lists made by their builders.
    pub rows_built: u64,
    /// Elements in the kept tree now (not cumulative: what is alive as of the last frame).
    pub elements_alive: u64,
}

#[derive(Default)]
pub(crate) struct TextCache {
    key: ShapeKey,
    /// The text on lines that break only at newlines.
    natural: Option<Arc<TextLayout>>,
    /// Layouts broken at a width, most recent last.
    wrapped: Vec<(u32, Arc<TextLayout>)>,
}

impl TextCache {
    /// The layout of `spec`, wrapped at `max_width` (`None`: not wrapped).
    pub(crate) fn layout(
        &mut self,
        fonts: &mut FontSystem,
        stats: &mut Stats,
        spec: &Spec,
        max_width: Option<f32>,
    ) -> Arc<TextLayout> {
        if !self.key.matches(spec) {
            self.key.set(spec);
            self.natural = None;
            self.wrapped.clear();
        }
        // Lines that sit at the middle or the end of the width are placed by the width.
        let free = self.key.width_free();
        if free
            && let Some(natural) = &self.natural
            && max_width.is_none_or(|w| natural.size.w <= w)
        {
            return Arc::clone(natural);
        }
        let Some(width) = max_width else {
            let l = Self::shape(fonts, stats, spec, None);
            self.natural = Some(Arc::clone(&l));
            return l;
        };
        let bits = width.to_bits();
        if let Some(i) = self.wrapped.iter().position(|(b, _)| *b == bits) {
            return Arc::clone(&self.wrapped[i].1);
        }
        let l = Self::shape(fonts, stats, spec, Some(width));
        // One line that no newline cut and nothing shortened is the text as it is, whatever
        // wider width it gets.
        if free && l.lines.len() <= 1 && !l.truncated && !spec.text.contains('\n') {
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
        fonts: &mut FontSystem,
        stats: &mut Stats,
        spec: &Spec,
        max_width: Option<f32>,
    ) -> Arc<TextLayout> {
        stats.texts_shaped += 1;
        fonts.layout(spec.text, &spec.runs(), &spec.options(max_width))
    }
}
