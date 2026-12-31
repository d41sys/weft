//! Shaped text kept on its node: what a text element laid out last frame is reused while its
//! text, style and wrap width are the same.

use std::sync::Arc;

use weft_base::TextWrap;
use weft_text::{FontSystem, LayoutOptions, TextLayout, TextRun};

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
    /// Nodes of the flex layout made for kept nodes that had none: new ones.
    pub layout_nodes_built: u64,
    /// Nodes of the flex layout that were updated because their style, children or text were
    /// not what they had.
    pub layout_nodes_changed: u64,
    /// Existing layout nodes whose style computation was skipped because neither their layout
    /// props nor any parent or dynamic layout input changed.
    pub layout_styles_skipped: u64,
    /// Nodes of the flex layout dropped because their node was gone, or out of the layout.
    pub layout_nodes_dropped: u64,
    /// Texts handed to the font system to be shaped and broken into lines.
    pub texts_shaped: u64,
    /// Display lists built.
    pub lists_built: u64,
    /// Subtrees whose cached display commands were reused without re-painting.
    pub paint_reused: u64,
    /// Icon bitmaps made: a size an icon had not been drawn at, or one dropped from the cache.
    pub icons_rasterised: u64,
    /// Rows of long lists made by their builders.
    pub rows_built: u64,
    /// Elements in the kept tree now (not cumulative: what is alive as of the last frame).
    pub elements_alive: u64,
    /// Nodes of the accessibility tree sent to the attached tool.
    pub a11y_nodes_sent: u64,
    /// Times the accessibility tree was built from the kept nodes.
    pub a11y_walks: u64,
    /// Live-region announcements made.
    pub a11y_announced: u64,
}

#[derive(Default)]
pub(crate) struct TextCache {
    key: ShapeKey,
    /// The text on lines that break only at newlines.
    natural: Option<Arc<TextLayout>>,
    /// Layouts broken at a width, most recent last.
    wrapped: Vec<(u32, Arc<TextLayout>)>,
    /// The text at its narrowest: every word on a line of its own, none broken.
    narrowest: Option<Arc<TextLayout>>,
    /// The runs of a paragraph with spans, which is laid out again at each width it is given.
    runs: Vec<TextRun>,
}

/// Whether a layout broken at `at` has the lines it would have at `width`: it is asked for a
/// hair more than it was made for (the layout pass shapes at the width it measured, plus a
/// slack), or for a width every one of its lines already fits in, or for a wider one that has no
/// room for the next word of any. Greedy breaking at a width no narrower than its widest line puts
/// the same words on each line.
fn same_lines(at: f32, layout: &TextLayout, width: f32) -> bool {
    let most = (at + crate::runtime::WRAP_SLACK).max(layout.fits);
    !layout.truncated && width >= layout.size.w && width <= most
}

/// What a line may be cut at though it fits, `\n` aside: Core Text takes the first six for the end
/// of a line only when it is given a width, and leaves the space of the last out of that width.
const CUTS: [char; 7] = [
    '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}', '\u{a0}',
];

/// Whether `text` has surely no place to break: a word of ASCII letters and digits, or a number
/// with its sign, points and per cent, or a time. Its narrowest layout is the one it has on a line.
fn is_one_word(text: &str) -> bool {
    let word = text.strip_prefix(['+', '-', '$', '#']).unwrap_or(text);
    let word = word.strip_suffix('%').unwrap_or(word);
    let middle = |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b',' | b':');
    word.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && word.bytes().all(|b| middle(&b))
}

impl TextCache {
    /// Drops cached layouts so subsequent passes re-shape against the current `FontSystem`.
    pub(crate) fn clear(&mut self) {
        self.natural = None;
        self.wrapped.clear();
        self.narrowest = None;
        self.runs.clear();
    }

    /// The layouts this keeps.
    pub(crate) fn layouts(&self) -> impl Iterator<Item = &Arc<TextLayout>> {
        self.natural
            .iter()
            .chain(self.wrapped.iter().map(|(_, l)| l))
            .chain(self.narrowest.iter())
    }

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
            self.clear();
        }
        // Lines that sit at the middle or the end of the width are placed by the width.
        let free = self.key.width_free();
        // The one the box was measured with is the one it is drawn with, though what is a hair
        // too wide for it has room in the slack.
        if free
            && let Some(width) = max_width
            && let Some((_, l)) = self.wrapped.iter().find(|(at, l)| {
                let at = f32::from_bits(*at);
                // A text that was cut may have room for the whole of it in the slack.
                at <= width
                    && width <= at + crate::runtime::WRAP_SLACK
                    && (same_lines(at, l, width) || (l.truncated && width <= l.fits))
            })
        {
            return Arc::clone(l);
        }
        if let Some(natural) = &self.natural
            && max_width.is_none_or(|w| free && natural.size.w <= w)
        {
            return Arc::clone(natural);
        }
        let Some(width) = max_width else {
            let l = self.shape(fonts, stats, spec, &spec.options(None));
            self.natural = Some(Arc::clone(&l));
            return l;
        };
        let bits = width.to_bits();
        if let Some(i) = self
            .wrapped
            .iter()
            .position(|(b, l)| *b == bits || (free && same_lines(f32::from_bits(*b), l, width)))
        {
            return Arc::clone(&self.wrapped[i].1);
        }
        // A text that may be cut at a width it fits in is shaped at it.
        let moves = !free && !spec.text.contains(CUTS);
        let natural = self.natural.as_deref().filter(|_| moves);
        let l = match natural.and_then(|l| l.moved_to(width, spec.para.align)) {
            Some(moved) => Arc::new(moved),
            None => self.shape(fonts, stats, spec, &spec.options(Some(width))),
        };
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

    /// The layout of `spec` at its narrowest, for a box that sizes itself to the least room
    /// the text can do with: the width of its longest word.
    pub(crate) fn narrowest(
        &mut self,
        fonts: &mut FontSystem,
        stats: &mut Stats,
        spec: &Spec,
    ) -> Arc<TextLayout> {
        if !self.key.matches(spec) {
            self.key.set(spec);
            self.clear();
        }
        if let Some(l) = &self.narrowest {
            return Arc::clone(l);
        }
        let mut options = spec.options(Some(0.0));
        if options.max_lines.is_none() && is_one_word(spec.text) {
            let l = self.layout(fonts, stats, spec, None);
            self.narrowest = Some(Arc::clone(&l));
            return l;
        }
        if options.wrap == TextWrap::Word {
            options.wrap = TextWrap::WordsOnly;
        }
        let l = self.shape(fonts, stats, spec, &options);
        self.narrowest = Some(Arc::clone(&l));
        l
    }

    /// Lays out `spec`, which the key is of.
    fn shape(
        &mut self,
        fonts: &mut FontSystem,
        stats: &mut Stats,
        spec: &Spec,
        options: &LayoutOptions,
    ) -> Arc<TextLayout> {
        stats.texts_shaped += 1;
        if spec.para.spans.is_none() {
            let runs = spec.runs_fitted(fonts);
            return fonts.layout(spec.text, &runs, options);
        }
        if self.runs.is_empty() {
            self.runs = spec.runs_fitted(fonts);
        }
        fonts.layout(spec.text, &self.runs, options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box as wide as the text but for a hair, measured for two lines, is not given one.
    #[test]
    fn a_text_is_drawn_with_the_lines_it_was_measured_with() {
        let mut fonts = FontSystem::new();
        let mut stats = Stats::default();
        let props = crate::el::text::<()>("the layers of the kit").raw.props;
        let spec = Spec::of(&props, weft_text::Direction::Ltr, Default::default());
        let mut cache = TextCache::default();
        let mut at = |width| cache.layout(&mut fonts, &mut stats, &spec, width);
        let whole = at(None).size.w;
        let measured = at(Some(whole - 0.005));
        assert_eq!(measured.lines.len(), 2);
        let drawn = at(Some(whole - 0.005 + crate::runtime::WRAP_SLACK));
        assert_eq!(drawn.lines, measured.lines);
    }

    /// A line cut short is made once, for the measuring and the drawing.
    #[test]
    fn a_shortened_line_is_drawn_as_it_was_measured() {
        let mut fonts = FontSystem::new();
        let mut stats = Stats::default();
        let el = crate::el::text::<()>("more words than there is room for").max_lines(1);
        let props = el.raw.props;
        let spec = Spec::of(&props, weft_text::Direction::Ltr, Default::default());
        let mut cache = TextCache::default();
        let measured = cache.layout(&mut fonts, &mut stats, &spec, Some(100.0));
        assert!(measured.truncated);
        let slack = crate::runtime::WRAP_SLACK;
        let drawn = cache.layout(&mut fonts, &mut stats, &spec, Some(100.0 + slack));
        assert!(Arc::ptr_eq(&drawn, &measured));
        let wider = cache.layout(&mut fonts, &mut stats, &spec, Some(120.0));
        assert!(wider.lines[0].width > drawn.lines[0].width);
        assert_eq!(stats.texts_shaped, 2);
    }

    /// A box that is too narrow for its text by less than the slack makes up for shows all of it.
    #[test]
    fn a_text_that_fits_with_the_slack_is_not_cut() {
        let mut fonts = FontSystem::new();
        let mut stats = Stats::default();
        for (text, no_wrap) in [
            ("/compact", true),
            ("two words", true),
            ("one line\nand one that is hidden", true),
            ("one line\nand one that is hidden", false),
        ] {
            let mut props = crate::el::text::<()>(text).max_lines(1).raw.props;
            props.para.no_wrap = no_wrap;
            let spec = Spec::of(&props, weft_text::Direction::Ltr, Default::default());
            let whole = TextCache::default()
                .layout(&mut fonts, &mut stats, &spec, None)
                .size
                .w;
            let mut cache = TextCache::default();
            let measured = cache.layout(&mut fonts, &mut stats, &spec, Some(whole - 0.015));
            assert!(measured.size.w < whole - 0.5, "{text} {no_wrap}");
            let drawn = whole - 0.015 + crate::runtime::WRAP_SLACK;
            let drawn = cache.layout(&mut fonts, &mut stats, &spec, Some(drawn));
            assert!((drawn.size.w - whole).abs() < 1e-3, "{text} {no_wrap}");
        }
    }

    /// Text at the middle or the end of its width is moved, not shaped again, and is where
    /// shaping puts it.
    #[test]
    fn a_line_that_fits_is_moved_to_where_shaping_puts_it() {
        use weft_base::TextAlign::{Center, End, Justify, Right, Start};
        let mut fonts = FontSystem::new();
        for text in [
            "17:37",
            "two words",
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd} 12",
            "a\nb",
            "",
            "a\u{2028}b",
            "a\u{85}b",
            "a\rb",
            "a\u{a0}",
        ] {
            for align in [Start, Center, End, Right, Justify] {
                if align == Start && text.contains(CUTS) {
                    // At the left the layout of one line is kept for every width it fits.
                    continue;
                }
                let mut props = crate::el::text::<()>(text).raw.props;
                props.para.align = align;
                let spec = Spec::of(&props, weft_text::Direction::Auto, Default::default());
                let mut stats = Stats::default();
                let mut cache = TextCache::default();
                let whole = cache.layout(&mut fonts, &mut stats, &spec, None).size.w;
                for width in [
                    whole + 30.0,
                    whole + 30.01,
                    whole + 1.0,
                    whole + 0.02,
                    whole,
                    whole * 0.6,
                ] {
                    let kept = cache.layout(&mut fonts, &mut stats, &spec, Some(width));
                    let mut new = TextCache::default();
                    let shaped = new.layout(&mut fonts, &mut stats, &spec, Some(width));
                    let same = (&kept.lines, &kept.glyphs, kept.size);
                    let want = (&shaped.lines, &shaped.glyphs, shaped.size);
                    assert_eq!(same, want, "{text:?} {align:?} at {width}");
                }
            }
        }
    }

    #[test]
    fn one_word_is_never_broken() {
        let mut fonts = FontSystem::new();
        for text in [
            "Total",
            "3.14",
            "$1,234.56",
            "-12.5%",
            "#a1b2",
            "v1.2.3",
            "a,b.c",
            "17:37",
            "1:02:03.5",
            "x1",
        ] {
            assert!(is_one_word(text), "{text}");
            let run = [TextRun {
                range: 0..text.len(),
                style: Default::default(),
            }];
            let mut at = |max_width, wrap| {
                let options = LayoutOptions {
                    max_width,
                    wrap,
                    ..Default::default()
                };
                fonts.layout(text, &run, &options)
            };
            let narrowest = at(Some(0.0), TextWrap::WordsOnly);
            assert_eq!(narrowest.size, at(None, TextWrap::Word).size, "{text}");
        }
        for text in ["", "two words", "well-known", "a/b", "50%%", "é", "a\nb"] {
            assert!(!is_one_word(text), "{text}");
        }
    }
}
