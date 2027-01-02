//! Paragraph layout: attributed string, `CTTypesetter` line breaking, glyph
//! extraction, CSS-style line boxes, alignment, truncation.

use std::cell::OnceCell;
use std::ops::Range;
use std::ptr::{self, NonNull};

use objc2_core_foundation::*;
use objc2_core_text::*;
use weft_base::{Direction, Size, TextAlign, TextWrap};

use super::cf;
use super::fonts::Fonts;
use super::words::{Line, PROBES, Words};
use unicode_segmentation::UnicodeSegmentation;

use crate::align::{is_rtl_char, paragraph_rtl, strong};
use crate::cache::ShapeCache;
use crate::{FontKey, GlyphPos, LayoutOptions, LineInfo, TextLayout, TextRun, TextStyle};

/// Slack (px) before a line counts as wider than its container.
const EPS: f64 = 0.01;
/// Nearer than this to the width, CoreText decides what fits a line (`Shaper::cut_at`).
const NEAR: f64 = 0.05;

/// A longer text, in UTF-16 units, is given to CoreText in parts. Asked where a line ends,
/// CoreText looks at all of the text it was given, so each line of a long text costs as much as
/// the text.
const WHOLE: usize = 4 * 1024;
/// CoreText does not shape a longer text in full: no letter stands closer to another, and Arabic
/// ones do not join. A hard line with anything written right to left stays whole up to here: what
/// stands where in it may hang on letters and brackets that are any way off.
const SHAPED: usize = 10 * 1024;
/// A part starts at every this many units of a hard line.
const STEP: usize = 1024;
/// How many units a part has: a line that starts in its first `STEP` nearly always ends in it.
const PART: usize = 2 * STEP + AROUND;
/// The units a part has before and after a line taken from it, which may change how its first
/// and last letters are drawn.
const AROUND: usize = 64;
/// How far before and after a part the letter that gives the direction there is looked for: a
/// part is never longer than what is shaped in full.
const REACH: usize = (SHAPED - PART) / 2;

/// A style run as a UTF-16 range of the attributed string.
struct Span {
    start: usize,
    end: usize,
    /// Index into the caller's `runs` (0 when the caller passed none).
    run: usize,
}

/// Where the glyphs of a visual line come from.
enum Drawing<'a> {
    /// The line is empty.
    Nothing,
    Line(CFRetained<CTLine>),
    /// Some of the glyphs of the whole hard line.
    Cut(&'a Flow, Range<usize>),
    /// The first glyphs of what is left of a hard line, and the mark that it goes on.
    Short(Drawn),
}

/// One visual line before glyph extraction.
struct Piece<'a> {
    drawing: Drawing<'a>,
    /// UTF-16 range the line represents (a truncated line spans the dropped text too).
    start: usize,
    end: usize,
    /// Offset added to the line's CoreText string indices to get paragraph indices.
    base: usize,
    /// Width without trailing whitespace.
    width: f64,
    /// The span "…" is in the style of, when the line ends with it.
    mark: Option<usize>,
}

/// Distances from the baseline to the line box top and bottom.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct LineBox {
    above: f32,
    below: f32,
}

impl LineBox {
    fn max(self, o: LineBox) -> LineBox {
        LineBox {
            above: self.above.max(o.above),
            below: self.below.max(o.below),
        }
    }
}

fn valid_line_height(line_height: Option<f32>) -> Option<f32> {
    line_height.filter(|h| h.is_finite() && *h > 0.0)
}

/// The glyphs of a line, in the order they are drawn, `x` left at zero.
#[derive(Default)]
pub(super) struct Drawn {
    pub(super) glyphs: Vec<GlyphPos>,
    /// Where each glyph is from the start of the line.
    pub(super) at: Vec<f64>,
    /// The glyphs drawn with one font end here, and the box the font needs where its text asks
    /// for no height of its own.
    pub(super) fonts: Vec<(usize, Option<LineBox>)>,
}

impl Drawn {
    /// The box the fonts of the glyphs in `cut` need.
    fn fonts_box(&self, cut: &Range<usize>) -> LineBox {
        let first = self.fonts.partition_point(|(end, _)| *end <= cut.start);
        let mut bx = LineBox::default();
        let mut start = cut.start;
        for (end, font_box) in &self.fonts[first..] {
            if start >= cut.end {
                break;
            }
            bx = font_box.map_or(bx, |b| bx.max(b));
            start = *end;
        }
        bx
    }
}

/// A place in a hard line where a visual line may end.
struct Stop {
    /// UTF-16 index of what comes after it.
    at: usize,
    /// The glyph that comes after it.
    glyph: usize,
    /// How far the text before it reaches, the spaces before it left out.
    reach: f64,
    kind: StopKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StopKind {
    /// After a space, between two words: a line breaks here.
    Words,
    /// After a space, next to a mark that may forbid it: CoreText knows.
    Space,
    /// Inside a word, next to a mark that may allow it: CoreText knows.
    Mark,
}

/// A hard line shaped whole, and where it can be broken: the lines it makes at any width are
/// cut from it, which CoreText would find the places for and shape again at each width. Only for
/// text where a cut after a space changes no letter next to it (see `Shaper::flow`).
struct Flow {
    /// UTF-16 index of its first letter.
    start: usize,
    drawn: Drawn,
    stops: Vec<Stop>,
    /// How far the whole line reaches, the spaces at its end left out.
    reach: f64,
}

impl Flow {
    fn stop(&self, at: usize) -> Option<&Stop> {
        let i = self.stops.partition_point(|s| s.at < at);
        self.stops
            .get(i)
            .filter(|s| s.at == at && s.kind != StopKind::Mark)
    }

    /// Where the text at `pos` starts on the line, when a cut can start there.
    fn offset(&self, pos: usize) -> Option<f64> {
        if pos == self.start {
            return Some(0.0);
        }
        self.stop(pos).map(|s| self.drawn.at[s.glyph])
    }

    /// How wide the line of the text from `pos` on that ends at `end` has to be to end later.
    fn grows(&self, pos: usize, end: usize) -> Option<f64> {
        let next = self.stops.partition_point(|s| s.at <= end);
        let reach = self.stops.get(next).map_or(self.reach, |s| s.reach);
        Some(reach - self.offset(pos)?)
    }

    /// The glyphs of the text in `range` of a line that ends at `he`, and how wide they are.
    fn cut(&self, range: Range<usize>, he: usize) -> Option<(Drawing<'_>, f64)> {
        let from = self.offset(range.start)?;
        let first = self.stop(range.start).map_or(0, |s| s.glyph);
        let (last, reach) = if range.end == he {
            (self.drawn.glyphs.len(), self.reach)
        } else {
            let stop = self.stop(range.end)?;
            (stop.glyph, stop.reach)
        };
        Some((Drawing::Cut(self, first..last), (reach - from).max(0.0)))
    }
}

/// What a word is made of that no line breaks in.
fn is_letter(u: u16) -> bool {
    matches!(u, 0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A
        | 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0x24F | 0x1EA0..=0x1EF9
        | 0x388..=0x3FF | 0x400..=0x481 | 0x48A..=0x52F)
}

/// Whether `Flow` knows how text with `u` in it is drawn: a letter of its own, left to right.
fn flows(u: u16) -> bool {
    is_letter(u) || matches!(u, 0x20..=0x7E | 0x2013 | 0x2014 | 0x2018..=0x201D | 0x2026)
}

/// Whether a line can end between `a` and `b`, neither a space: `false` is certain.
fn may_break(a: u16, b: u16) -> bool {
    let stop = |u: u16| matches!(u, 0x2C | 0x2E | 0x3A | 0x3B);
    let before = is_letter(a) || stop(a);
    let after = is_letter(b) || stop(b);
    !(before && after)
}

/// CSS inline box of a font: its content area plus half-leading, with
/// integer ascent/descent like browsers use so baselines land on whole pixels.
fn line_box(font: &CTFont, line_height: Option<f32>) -> LineBox {
    // SAFETY: `font` is a valid retained `CTFont`; metric getters are read-only queries.
    let (a, d, l) = unsafe {
        (
            font.ascent().round(),
            font.descent().round(),
            font.leading().round(),
        )
    };
    let height = valid_line_height(line_height).map_or(a + d + l, f64::from);
    let above = a + ((height - (a + d)) / 2.0).floor();
    LineBox {
        above: above as f32,
        below: (height - above) as f32,
    }
}

/// Width-independent prepared CoreText paragraph: UTF-16 buffer, resolved span fonts,
/// attributed string, pre-shaped `CTTypesetter`, and hard-line boundaries.
pub(crate) struct Prepared {
    text16: Vec<u16>,
    /// Byte offset of each UTF-16 unit, plus the text length at the end.
    byte_of: Vec<u32>,
    spans: Vec<Span>,
    span_fonts: Vec<CFRetained<CTFont>>,
    /// The line box of each of `span_fonts` with the line height its text asks for.
    span_boxes: Vec<LineBox>,
    /// Made for the first line CoreText is asked for.
    attr: OnceCell<CFRetained<CFMutableAttributedString>>,
    /// Made for the first line that is not the whole text; not for one that has parts.
    ts: OnceCell<CFRetained<CTTypesetter>>,
    hard: Vec<(usize, usize)>,
    /// For a text longer than `WHOLE`: the parts of its hard lines, each made for the first line
    /// that is in it. Those of hard line `i` are from `first_part[i]` on: itself, then one for
    /// every `STEP`, unless it is short or stays whole.
    parts: Vec<Slot>,
    first_part: Vec<usize>,
    /// How many units the typesetters were made of and looked at, one for each time.
    #[cfg(test)]
    asked: std::cell::Cell<usize>,
    /// Each hard line shaped whole, once it was laid out; `None` for one that cannot be cut.
    flows: Vec<OnceCell<Option<Flow>>>,
    /// Whether the hard lines may be cut at all.
    cuts: bool,
}

// SAFETY: `Prepared` owns its retained CoreText/CoreFoundation objects and is only accessed
// via `&mut Engine` (never shared across threads concurrently).
unsafe impl Send for Prepared {}

/// A part of a hard line of a long text, as UTF-16 units of the text, once CoreText has it.
struct Slot {
    start: usize,
    end: usize,
    /// Its hard line may have something written right to left.
    turns: bool,
    ts: OnceCell<CFRetained<CTTypesetter>>,
}

/// Some of a hard line of a long text, as UTF-16 units of the text.
struct Part {
    start: usize,
    end: usize,
    ts: CFRetained<CTTypesetter>,
}

struct Shaper<'a> {
    fonts: &'a mut Fonts,
    words: &'a mut Words,
    text: &'a str,
    direction: Direction,
    runs: &'a [TextRun],
    default_style: TextStyle,
    prep: &'a Prepared,
    /// Faces seen in this layout, by CTFont identity (the font is held so the address stays valid).
    memo: Vec<(CFRetained<CTFont>, FontKey)>,
    ids: Vec<u16>,
    positions: Vec<CGPoint>,
    advances: Vec<CGSize>,
    indices: Vec<CFIndex>,
}

fn prepare(fonts: &mut Fonts, text: &str, runs: &[TextRun], direction: Direction) -> Prepared {
    prepare_past(fonts, text, runs, direction, SHAPED)
}

/// `prepare`, with the hard lines that may turn in parts when they are longer than `shaped`.
fn prepare_past(
    fonts: &mut Fonts,
    text: &str,
    runs: &[TextRun],
    direction: Direction,
    shaped: usize,
) -> Prepared {
    let (text16, byte_of) = if text.is_ascii() {
        let n = text.len();
        let text16: Vec<u16> = text.bytes().map(u16::from).collect();
        let byte_of: Vec<u32> = (0..=n as u32).collect();
        (text16, byte_of)
    } else {
        let text16: Vec<u16> = text.encode_utf16().collect();
        let mut byte_of: Vec<u32> = Vec::with_capacity(text16.len() + 1);
        for (b, ch) in text.char_indices() {
            for _ in 0..ch.len_utf16() {
                byte_of.push(b as u32);
            }
        }
        byte_of.push(text.len() as u32);
        (text16, byte_of)
    };
    let n16 = text16.len();

    // Runs are contiguous; map their byte ends to UTF-16 and absorb any gap into the next run.
    let mut spans: Vec<Span> = Vec::with_capacity(runs.len().max(1));
    let mut cursor = 0;
    for (i, r) in runs.iter().enumerate() {
        let end = byte_of
            .partition_point(|&x| (x as usize) < r.range.end.min(text.len()))
            .min(n16);
        if end > cursor {
            spans.push(Span {
                start: cursor,
                end,
                run: i,
            });
            cursor = end;
        }
    }
    if cursor < n16 {
        match spans.last_mut() {
            Some(last) => last.end = n16,
            None => spans.push(Span {
                start: 0,
                end: n16,
                run: 0,
            }),
        }
    }

    let default_style = TextStyle::default();
    let span_fonts: Vec<_> = if spans.is_empty() {
        vec![fonts.resolve(runs.first().map_or(&default_style, |r| &r.style))]
    } else {
        spans
            .iter()
            .map(|s| fonts.resolve(runs.get(s.run).map_or(&default_style, |r| &r.style)))
            .collect()
    };

    let span_boxes = span_fonts
        .iter()
        .enumerate()
        .map(|(i, font)| {
            let run = runs.get(spans.get(i).map_or(0, |s| s.run));
            line_box(font, run.and_then(|r| r.style.line_height))
        })
        .collect();

    let mut hard = Vec::new();
    let mut s = 0;
    for i in 0..n16 {
        if text16[i] == 0x0A {
            let e = if i > s && text16[i - 1] == 0x0D {
                i - 1
            } else {
                i
            };
            hard.push((s, e));
            s = i + 1;
        }
    }
    hard.push((s, n16));
    let cuts = direction != Direction::Rtl && !runs.iter().any(|r| r.style.no_break);
    let (mut first_part, mut parts) = (Vec::new(), Vec::new());
    if n16 > WHOLE {
        for &(s, e) in &hard {
            let line = &text[byte_of[s] as usize..byte_of[e] as usize];
            let turns = direction == Direction::Rtl || may_turn(line);
            let slot = |start, end| Slot {
                start,
                end,
                turns,
                ts: OnceCell::new(),
            };
            first_part.push(parts.len());
            parts.push(slot(s, e));
            if e - s <= PART || turns && (e - s <= shaped || line.contains(is_embedding)) {
                continue;
            }
            let mut start = s;
            for at in (s..=e).step_by(STEP) {
                let end = (at + PART).min(e);
                if turns {
                    start = strong_before(text, &byte_of, s, at)
                        .unwrap_or_else(|| whole_letter(&text16, start, at));
                    let to = e.min(end + REACH);
                    let end = strong_after(text, &byte_of, end, to).unwrap_or_else(|| {
                        if to == e {
                            e
                        } else {
                            whole_letter(&text16, at, end)
                        }
                    });
                    parts.push(slot(start, end));
                } else {
                    start = whole_letter(&text16, start, at);
                    parts.push(slot(start, end));
                }
            }
        }
    }
    Prepared {
        text16,
        byte_of,
        spans,
        span_fonts,
        span_boxes,
        attr: OnceCell::new(),
        ts: OnceCell::new(),
        flows: hard.iter().map(|_| OnceCell::new()).collect(),
        hard,
        cuts,
        parts,
        first_part,
        #[cfg(test)]
        asked: std::cell::Cell::default(),
    }
}

/// Whether any of `text` may stand right of what comes after it.
fn may_turn(text: &str) -> bool {
    let turns = |c| is_rtl_char(c) || is_embedding(c) || c == '\u{200F}';
    !text.is_ascii() && text.chars().any(turns)
}

/// Whether `c` gives a direction to all that is between it and another mark.
fn is_embedding(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Where the last letter with a direction of its own starts, in the units `from..at` and no more
/// than `REACH` before `at`; `from` when what is before `at` is that near and has none. The
/// numbers and marks after it may take their places from it. A mark on a letter has the letter's.
fn strong_before(text: &str, byte_of: &[u32], from: usize, at: usize) -> Option<usize> {
    let near = from.max(at.saturating_sub(REACH));
    let (first, last) = (byte_of[near] as usize, byte_of[at] as usize);
    let mut before = text[first..last].grapheme_indices(true).rev();
    let found = before.find(|(i, letter)| {
        // The first one may be marks whose letter is before them.
        (*i > 0 || near == from) && letter.chars().next().and_then(strong).is_some()
    });
    match found {
        Some((i, _)) => Some(byte_of.partition_point(|b| (*b as usize) < first + i)),
        None => (near == from).then_some(from),
    }
}

/// Where the first letter with a direction of its own in the units `at..to` ends, its marks with
/// it.
fn strong_after(text: &str, byte_of: &[u32], at: usize, to: usize) -> Option<usize> {
    let (first, last) = (byte_of[at] as usize, byte_of[to] as usize);
    let mut after = text[first..last].grapheme_indices(true);
    let (i, letter) = after.find(|(_, letter)| letter.chars().next().and_then(strong).is_some())?;
    Some(byte_of.partition_point(|b| (*b as usize) < first + i + letter.len()))
}

/// `at`, or the start of the letter it is inside, when `from` is the start of one before it. Of
/// flags next to each other, each is two letters of a kind.
fn whole_letter(text: &[u16], from: usize, at: usize) -> usize {
    let is = |i: usize, units: Range<u16>| text.get(i).is_some_and(|u| units.contains(u));
    let at = at - usize::from(at > from && is(at, 0xDC00..0xE000));
    let flag = |i: usize| is(i, 0xD83C..0xD83D) && is(i + 1, 0xDDE6..0xDE00);
    let mut first = at;
    while first >= from + 2 && flag(first) && flag(first - 2) {
        first -= 2;
    }
    at - (at - first) % 4
}

/// The style of a paragraph that is written right to left, or left to right.
fn written(rtl: bool) -> CFRetained<CTParagraphStyle> {
    let value = if rtl {
        CTWritingDirection::RightToLeft
    } else {
        CTWritingDirection::LeftToRight
    };
    let setting = CTParagraphStyleSetting {
        spec: CTParagraphStyleSpecifier::BaseWritingDirection,
        valueSize: std::mem::size_of::<CTWritingDirection>(),
        value: NonNull::from(&value).cast(),
    };
    // SAFETY: `setting` points to the live stack `value` of size `size_of::<CTWritingDirection>()`
    // for the duration of this 1-element `CTParagraphStyle::new` call.
    unsafe { CTParagraphStyle::new(&setting, 1) }
}

/// The text as CoreText takes it, with the fonts and spacing of its spans.
fn attributed(
    prep: &Prepared,
    text: &str,
    runs: &[TextRun],
    direction: Direction,
) -> CFRetained<CFMutableAttributedString> {
    let attr = CFMutableAttributedString::new(None, 0).expect("CFAttributedStringCreateMutable");
    // A run that is kept whole has no-break spaces for its spaces: the same length in UTF-16, so
    // everything that is counted in it is where it was, and the typesetter finds no place to
    // break inside it.
    let kept_whole;
    let typeset: &str = if runs.iter().any(|r| {
        if !r.style.no_break {
            return false;
        }
        let start = r.range.start.min(text.len());
        let end = r.range.end.min(text.len());
        start < end && text.as_bytes()[start..end].contains(&b' ')
    }) {
        kept_whole = text
            .char_indices()
            .map(|(i, c)| {
                let inside = runs
                    .iter()
                    .any(|r| r.style.no_break && r.range.contains(&i));
                if c == ' ' && inside { '\u{a0}' } else { c }
            })
            .collect::<String>();
        &kept_whole
    } else {
        text
    };
    let cf_text = CFString::from_str(typeset);
    // SAFETY: `attr` is a freshly created empty mutable attributed string so range (0, 0) is valid.
    unsafe {
        CFMutableAttributedString::replace_string(
            Some(&attr),
            CFRange {
                location: 0,
                length: 0,
            },
            Some(&cf_text),
        )
    };

    // The base writing direction of the paragraphs when the caller asks for one; otherwise each
    // takes the direction of its first strong letter.
    let paragraph = (direction != Direction::Auto).then(|| written(direction == Direction::Rtl));

    // SAFETY: CoreText attribute key globals are immutable framework statics.
    let (k_font, k_kern, k_liga, k_para) = unsafe {
        (
            kCTFontAttributeName,
            kCTKernAttributeName,
            kCTLigatureAttributeName,
            kCTParagraphStyleAttributeName,
        )
    };
    let no_ligatures = runs
        .iter()
        .any(|r| r.style.letter_spacing.is_finite() && r.style.letter_spacing != 0.0)
        .then(|| CFNumber::new_i32(0));
    let default_style = TextStyle::default();
    for (span, font) in prep.spans.iter().zip(&prep.span_fonts) {
        let style = runs.get(span.run).map_or(&default_style, |r| &r.style);
        let kern = (style.letter_spacing.is_finite() && style.letter_spacing != 0.0)
            .then(|| CFNumber::new_f64(f64::from(style.letter_spacing)));
        let mut entries: [(&CFString, &CFType); 4] = [(k_font, font.as_ref()); 4];
        let mut len = 1usize;
        if let (Some(k), Some(nl)) = (&kern, &no_ligatures) {
            entries[len] = (k_kern, k.as_ref());
            len += 1;
            entries[len] = (k_liga, nl.as_ref());
            len += 1;
        }
        if let Some(p) = &paragraph {
            entries[len] = (k_para, p.as_ref());
            len += 1;
        }
        let attrs = cf::dict(&entries[..len]);
        // SAFETY: `span.start..span.end` is within the text's UTF-16 length, which is `attr`'s.
        unsafe {
            CFMutableAttributedString::set_attributes(
                Some(&attr),
                CFRange {
                    location: span.start as CFIndex,
                    length: (span.end - span.start) as CFIndex,
                },
                Some(attrs.as_ref()),
                false,
            )
        };
    }
    // A part may not have the letter its paragraph takes its direction from.
    for (hi, &first) in prep.first_part.iter().enumerate() {
        let in_parts = prep.first_part.get(hi + 1).unwrap_or(&prep.parts.len()) - first > 1;
        let line = &prep.parts[first];
        if direction != Direction::Auto || !line.turns || !in_parts {
            continue;
        }
        let style = written(paragraph_rtl(
            text,
            prep.byte_of[line.start] as usize,
            direction,
        ));
        // SAFETY: a hard line is within the text's UTF-16 length, which is `attr`'s, and the
        // value is the `CTParagraphStyle` that the key takes.
        unsafe {
            CFMutableAttributedString::set_attribute(
                Some(&attr),
                CFRange {
                    location: line.start as CFIndex,
                    length: (line.end - line.start) as CFIndex,
                },
                Some(k_para),
                Some(style.as_ref()),
            )
        };
    }
    attr
}

pub(crate) fn layout(
    fonts: &mut Fonts,
    words: &mut Words,
    cache: &mut ShapeCache<Prepared>,
    key: u64,
    text: &str,
    runs: &[TextRun],
    opts: &LayoutOptions,
) -> TextLayout {
    /// A text this short that CoreText was not asked for is put together from its words again
    /// as soon as it is found.
    const SHORT: usize = 64;
    if let Some(prep) = cache.get(key, text, runs, opts.direction) {
        return lay_out(fonts, words, prep, text, runs, opts);
    }
    let prep = prepare(fonts, text, runs, opts.direction);
    let layout = lay_out(fonts, words, &prep, text, runs, opts);
    if prep.attr.get().is_some() || text.len() > SHORT {
        cache.insert(key, text, runs, opts.direction, prep);
    }
    layout
}

fn lay_out(
    fonts: &mut Fonts,
    words: &mut Words,
    prep: &Prepared,
    text: &str,
    runs: &[TextRun],
    opts: &LayoutOptions,
) -> TextLayout {
    let mut shaper = Shaper::new(fonts, words, prep, text, runs);
    shaper.direction = opts.direction;
    shaper.run(opts)
}

impl<'a> Shaper<'a> {
    fn new(
        fonts: &'a mut Fonts,
        words: &'a mut Words,
        prep: &'a Prepared,
        text: &'a str,
        runs: &'a [TextRun],
    ) -> Shaper<'a> {
        Shaper {
            fonts,
            words,
            text,
            direction: Direction::Auto,
            runs,
            default_style: TextStyle::default(),
            prep,
            memo: Vec::new(),
            ids: Vec::new(),
            positions: Vec::new(),
            advances: Vec::new(),
            indices: Vec::new(),
        }
    }

    fn run(&mut self, opts: &LayoutOptions) -> TextLayout {
        let text = self.text;
        let mw = opts
            .max_width
            .filter(|w| w.is_finite())
            .map(|w| f64::from(w.max(0.0)));
        let (pieces, truncated, fits) = self.build_pieces(opts, mw);

        let mut lines: Vec<LineInfo> = Vec::with_capacity(pieces.len());
        let cut = |p: &Piece| match &p.drawing {
            Drawing::Cut(_, cut) => cut.len(),
            _ => 0,
        };
        let mut glyphs: Vec<GlyphPos> = Vec::with_capacity(pieces.iter().map(cut).sum());
        let mut y = 0.0f32;
        for piece in &pieces {
            let first = glyphs.len();
            let whole;
            let (drawn, cut) = match &piece.drawing {
                Drawing::Nothing => (None, 0..0),
                Drawing::Line(line) => {
                    whole = self.drawn(line, piece.base);
                    (Some(&whole), 0..whole.glyphs.len())
                }
                Drawing::Cut(flow, cut) => (Some(&flow.drawn), cut.clone()),
                Drawing::Short(drawn) => (Some(drawn), 0..drawn.glyphs.len()),
            };
            let mut bx = match piece.mark {
                // The text the mark stands for is not seen, and gives the line no height. The
                // mark is where that text starts.
                Some(mark) => {
                    let glyphs =
                        drawn.and_then(|d| d.glyphs[cut.clone()].iter().max_by_key(|g| g.cluster));
                    let end = glyphs.map_or(piece.start, |g| {
                        self.prep.byte_of.partition_point(|b| *b < g.cluster)
                    });
                    let seen = self.intrinsic_box(piece.start, end);
                    seen.max(self.prep.span_boxes[mark])
                }
                None => self.intrinsic_box(piece.start, piece.end),
            };
            if let Some(drawn) = drawn {
                bx = bx.max(drawn.fonts_box(&cut));
            }
            let baseline = y + bx.above;
            if let Some(drawn) = drawn {
                // A cut starts where its first glyph is.
                let from = if cut.start > 0 {
                    drawn.at[cut.start]
                } else {
                    0.0
                };
                glyphs.extend(drawn.glyphs[cut.clone()].iter().zip(&drawn.at[cut]).map(
                    |(g, at)| GlyphPos {
                        x: (at - from) as f32,
                        y: g.y + baseline,
                        ..*g
                    },
                ));
            }
            let height = bx.above + bx.below;
            lines.push(LineInfo {
                range: self.prep.byte_of[piece.start] as usize
                    ..self.prep.byte_of[piece.end] as usize,
                y,
                height,
                baseline,
                x: 0.0,
                width: piece.width as f32,
                rtl: false,
                glyphs: first..glyphs.len(),
            });
            y += height;
        }

        let widest = lines.iter().map(|l| l.width).fold(0.0f32, f32::max);
        crate::align::mark_directions(&mut lines, text, opts.direction);
        crate::align::align_lines(&mut lines, &mut glyphs, widest, mw, opts);

        TextLayout {
            size: Size::new(widest, y),
            em: crate::em_of(&glyphs),
            fits,
            lines,
            glyphs,
            text_len: text.len(),
            truncated,
        }
    }

    fn span_at(&self, pos: usize) -> Option<usize> {
        let i = self.prep.spans.partition_point(|s| s.end <= pos);
        if i < self.prep.spans.len() {
            Some(i)
        } else {
            self.prep.spans.len().checked_sub(1)
        }
    }

    fn style_of_span(&self, span: usize) -> &TextStyle {
        self.runs
            .get(self.prep.spans[span].run)
            .map_or(&self.default_style, |r| &r.style)
    }

    /// Line box from the styles of the text on the line (also for empty lines).
    fn intrinsic_box(&self, start: usize, end: usize) -> LineBox {
        let first = self.prep.spans.partition_point(|s| s.end <= start);
        let on_line = self.prep.spans[first..]
            .iter()
            .take_while(|s| s.start < end.max(start + 1))
            .count();
        let boxes = &self.prep.span_boxes;
        if on_line == 0 {
            return boxes[self.span_at(start).unwrap_or(0).min(boxes.len() - 1)];
        }
        boxes[first..first + on_line]
            .iter()
            .fold(LineBox::default(), |a, b| a.max(*b))
    }

    /// The hard line `hi` shaped whole with the places it can be cut at, when the lines CoreText
    /// makes of it are cuts of it: letters, digits and common marks, left to right.
    fn flow(&mut self, hi: usize) -> Option<&'a Flow> {
        let prep = self.prep;
        let slot = &prep.flows[hi];
        if slot.get().is_none() {
            let made = self.make_flow(prep.hard[hi]);
            let _ = slot.set(made);
        }
        slot.get().and_then(Option::as_ref)
    }

    fn make_flow(&mut self, (hs, he): (usize, usize)) -> Option<Flow> {
        let prep = self.prep;
        let text = &prep.text16[..he];
        if !prep.cuts || hs == he || !text[hs..].iter().all(|u| flows(*u)) {
            return None;
        }
        let (drawn, reach) = if he - hs > WHOLE {
            self.line_of_chunks(hs..he)?
        } else {
            self.line_of_words(hs..he)?
        };
        let mut stops = Vec::new();
        let mut glyph = 0;
        let mut glyph_at = |i: usize| {
            let byte = prep.byte_of[i];
            while drawn.glyphs.get(glyph).is_some_and(|g| g.cluster < byte) {
                glyph += 1;
            }
            drawn
                .glyphs
                .get(glyph)
                .is_some_and(|g| g.cluster == byte)
                .then_some(glyph)
        };
        const SPACE: u16 = 0x20;
        let mut i = hs;
        while i < he {
            if text[i] == SPACE {
                let word_end = i;
                let reach = drawn.at[glyph_at(i)?];
                while i < he && text[i] == SPACE {
                    i += 1;
                }
                if i == he {
                    break;
                }
                let plain =
                    |u: u16| is_letter(u) || b",.;:!?)]%".iter().any(|m| u16::from(*m) == u);
                let words = word_end > hs && plain(text[word_end - 1]) && is_letter(text[i]);
                stops.push(Stop {
                    at: i,
                    glyph: glyph_at(i)?,
                    reach,
                    kind: if words {
                        StopKind::Words
                    } else {
                        StopKind::Space
                    },
                });
            } else if i > hs && text[i - 1] != SPACE && may_break(text[i - 1], text[i]) {
                let glyph = glyph_at(i)?;
                stops.push(Stop {
                    at: i,
                    glyph,
                    reach: drawn.at[glyph],
                    kind: StopKind::Mark,
                });
            }
            i += 1;
        }
        Some(Flow {
            start: hs,
            reach,
            drawn,
            stops,
        })
    }

    /// `line_of_words` of a long hard line, some words at a time: with a new word in it, CoreText
    /// is asked for that word and some around it. `None` for a line with no spaces as well: it is
    /// one of data, not of words.
    fn line_of_chunks(&mut self, line: Range<usize>) -> Option<(Drawn, f64)> {
        /// About what one has, in UTF-16 units: with the word before it and the one after, and
        /// what a part has around a line, it fits in a part wherever it starts.
        const CHUNK: usize = 768;
        const MOST: usize = PART - STEP - 2 * AROUND;
        let prep = self.prep;
        let text = &prep.text16[..line.end];
        let space = |i: &usize| text[*i] == 0x20;
        let word_after = |from: usize| {
            let gap = (from..line.end).find(space)?;
            (gap..line.end).find(|i| !space(i))
        };
        let mut out = Drawn::default();
        out.glyphs.reserve(line.len());
        out.at.reserve(line.len());
        // A letter may be drawn differently at the start or the end of a line: each chunk is
        // shaped with the word before it, from `lead` on, and the one after it.
        let (mut lead, mut from, mut pen) = (line.start, line.start, 0.0);
        loop {
            let cut = word_after(from + CHUNK.min(line.end - from));
            let to = cut.map_or(line.end, |c| (c..line.end).find(space).unwrap_or(line.end));
            if to - lead > MOST {
                return None;
            }
            let (drawn, reach) = self.line_of_words(lead..to)?;
            let glyph = |at: usize| {
                let byte = prep.byte_of[at];
                let i = drawn.glyphs.partition_point(|g| g.cluster < byte);
                drawn
                    .glyphs
                    .get(i)
                    .is_some_and(|g| g.cluster == byte)
                    .then_some(i)
            };
            let first = glyph(from)?;
            let last = match cut {
                Some(cut) => glyph(cut)?,
                None => drawn.glyphs.len(),
            };
            let (shift, before) = (pen - drawn.at[first], out.glyphs.len());
            out.glyphs.extend_from_slice(&drawn.glyphs[first..last]);
            out.at
                .extend(drawn.at[first..last].iter().map(|x| x + shift));
            let fonts = drawn.fonts.partition_point(|(end, _)| *end <= first);
            for (end, bx) in &drawn.fonts[fonts..] {
                let end = before + (*end).min(last) - first;
                match out.fonts.last_mut() {
                    Some(same) if same.1 == *bx => same.0 = end,
                    _ => out.fonts.push((end, *bx)),
                }
                if end == out.glyphs.len() {
                    break;
                }
            }
            let Some(cut) = cut else {
                return Some((out, reach + shift));
            };
            pen = drawn.at[last] + shift;
            // The last word of this chunk.
            let gap = (from..cut).rev().find(|i| !space(i))?;
            lead = (from..gap).rev().find(space).map_or(from, |i| i + 1);
            from = cut;
        }
    }

    /// The glyphs of a hard line and how far it reaches, from the words that are known, else from
    /// CoreText, which its words are then known from. `None` when they are not in the order of
    /// the text.
    fn line_of_words(&mut self, range: Range<usize>) -> Option<(Drawn, f64)> {
        let prep = self.prep;
        let (runs, default_style) = (self.runs, TextStyle::default());
        let span = |at: usize| {
            let i = prep.spans.partition_point(|s| s.end <= at);
            let s = &prep.spans[i.min(prep.spans.len() - 1)];
            let style = runs.get(s.run).map_or(&default_style, |r| &r.style);
            (style, s.run.min(u16::MAX as usize) as u16, s.end)
        };
        let line = Line {
            text: self.text,
            text16: &prep.text16,
            byte_of: &prep.byte_of,
            range: range.clone(),
        };
        if let Some(known) = self.words.draw(&line, span) {
            return Some(known);
        }
        let shaped = self.shape_words(&line, span);
        while let Some(style) = self.words.untried(&line, span) {
            self.try_figures(style);
        }
        shaped
    }

    /// Has CoreText make the hard line, and keeps its words.
    fn shape_words<'s>(
        &mut self,
        line: &Line<'_>,
        span: impl FnMut(usize) -> (&'s TextStyle, u16, usize),
    ) -> Option<(Drawn, f64)> {
        let (shaped, base) = self.make_line(line.range.start, line.range.end);
        let drawn = self.drawn(&shaped, base);
        // Each glyph after the one before it, in the text and on the line.
        let clusters = drawn
            .glyphs
            .windows(2)
            .all(|g| g[0].cluster <= g[1].cluster);
        if !clusters || !drawn.at.windows(2).all(|x| x[0] <= x[1]) {
            return None;
        }
        let reach = visible_width(&shaped);
        self.words.keep(line, &drawn, reach, span);
        Some((drawn, reach))
    }

    /// Sees whether the font draws a figure the same wherever it is in a number.
    fn try_figures(&mut self, style: &TextStyle) {
        for text in PROBES {
            let runs = [TextRun {
                range: 0..text.len(),
                style: style.clone(),
            }];
            let prep = prepare(self.fonts, text, &runs, Direction::Auto);
            let line = Line {
                text,
                text16: &prep.text16,
                byte_of: &prep.byte_of,
                range: 0..text.len(),
            };
            let mut shaper = Shaper::new(self.fonts, self.words, &prep, text, &runs);
            shaper.shape_words(&line, |_| (style, 0, text.len()));
        }
        self.words.tried(style);
    }

    fn attr(&self) -> &'a CFAttributedString {
        let prep = self.prep;
        prep.attr
            .get_or_init(|| attributed(prep, self.text, self.runs, self.direction))
            .as_ref()
    }

    fn typesetter(&self) -> &'a CTTypesetter {
        let prep = self.prep;
        // SAFETY: `attr` is a valid retained `CFAttributedString`.
        prep.ts
            .get_or_init(|| unsafe { CTTypesetter::with_attributed_string(self.attr()) })
    }

    /// The line of the text in `start..end`, and what its string indices are short of the
    /// paragraph's.
    fn make_line(&self, start: usize, end: usize) -> (CFRetained<CTLine>, usize) {
        let prep = self.prep;
        if !prep.parts.is_empty() {
            let part = self.part(start, end, 0);
            return (
                self.line_in(&part.ts, start - part.start, end - start),
                part.start,
            );
        }
        if (start, end) == (0, prep.text16.len()) && prep.ts.get().is_none() {
            // SAFETY: `attr` is a valid retained `CFAttributedString`.
            return (unsafe { CTLine::with_attributed_string(self.attr()) }, 0);
        }
        (self.line_in(self.typesetter(), start, end - start), 0)
    }

    fn line_in(&self, ts: &CTTypesetter, start: usize, len: usize) -> CFRetained<CTLine> {
        // SAFETY: `start..start + len` is a valid UTF-16 range within the typesetter's
        // attributed string.
        unsafe {
            ts.line(CFRange {
                location: start as CFIndex,
                length: len as CFIndex,
            })
        }
    }

    /// The part of a long text that has `start..end`, with `AROUND` more on both sides and
    /// `more` after it, as far as its hard line goes.
    fn part(&self, start: usize, end: usize, more: usize) -> Part {
        let prep = self.prep;
        let hi = prep.hard.partition_point(|(s, _)| *s <= start) - 1;
        let (hs, he) = prep.hard[hi];
        let first = prep.first_part[hi];
        let last = prep.first_part.get(hi + 1).copied();
        let (whole, parts) = prep.parts[first..last.unwrap_or(prep.parts.len())]
            .split_first()
            .expect("a hard line has a slot for itself");
        if parts.is_empty() || (start, end) == (hs, he) {
            return self.kept_part(whole);
        }
        let want = (end + AROUND + more).min(he);
        let slot = &parts[(start - hs).saturating_sub(AROUND) / STEP];
        if want <= slot.end {
            return self.kept_part(slot);
        }
        let want = if slot.turns {
            let to = he.min(want + REACH);
            let end = strong_after(self.text, &prep.byte_of, want, to);
            end.unwrap_or(if to == he { he } else { want })
        } else {
            want
        };
        self.new_part(slot.start, want)
    }

    fn kept_part(&self, slot: &Slot) -> Part {
        let new = || self.new_part(slot.start, slot.end).ts;
        Part {
            start: slot.start,
            end: slot.end,
            ts: slot.ts.get_or_init(new).clone(),
        }
    }

    fn new_part(&self, start: usize, end: usize) -> Part {
        #[cfg(test)]
        self.prep.asked.set(self.prep.asked.get() + end - start);
        // SAFETY: `start..end` is within the text's UTF-16 length, which is `attr`'s, and what is
        // made of it is a valid attributed string.
        let ts = unsafe {
            let text = CFAttributedString::with_substring(
                None,
                Some(self.attr()),
                CFRange {
                    location: start as CFIndex,
                    length: (end - start) as CFIndex,
                },
            )
            .expect("CFAttributedStringCreateWithSubstring");
            CTTypesetter::with_attributed_string(&text)
        };
        Part { start, end, ts }
    }

    /// Where the line starting at `pos` ends, never past `he` and never splitting a surrogate pair.
    fn break_at(&self, pos: usize, he: usize, width: f64, by_cluster: bool) -> usize {
        let mut end = if self.prep.parts.is_empty() {
            pos + suggested(self.typesetter(), pos, width, by_cluster)
        } else {
            let mut more = 0;
            loop {
                let part = self.part(pos, pos, more);
                #[cfg(test)]
                self.prep
                    .asked
                    .set(self.prep.asked.get() + part.end - part.start);
                let end = pos + suggested(&part.ts, pos - part.start, width, by_cluster);
                // What comes after a part may change where a line near its end breaks.
                if part.end == he || end + AROUND <= part.end {
                    break end;
                }
                more = 2 * (part.end - pos);
            }
        }
        .min(he);
        if end < he && (0xDC00..0xE000).contains(&self.prep.text16[end]) {
            end += 1;
        }
        end
    }

    /// Where the visual line starting at `pos` ends, as `words_to_fit` and `break_at` say, when
    /// `flow` is enough to know it.
    fn cut_at(
        &self,
        flow: &Flow,
        (pos, he): (usize, usize),
        width: f64,
        wrap: TextWrap,
    ) -> Option<usize> {
        if wrap == TextWrap::Anywhere {
            return None;
        }
        let from = flow.offset(pos)?;
        let later = &flow.stops[flow.stops.partition_point(|s| s.at <= pos)..];
        if wrap == TextWrap::WordsOnly {
            let fits = |reach: f64| reach - from <= width + EPS;
            if fits(flow.reach) {
                return Some(he);
            }
            let mut spaces = later.iter().filter(|s| s.kind != StopKind::Mark);
            let mut end = spaces.next().map_or(he, |s| s.at);
            for s in spaces {
                if !fits(s.reach) {
                    return Some(end);
                }
                end = s.at;
            }
            // What is left after the last space does not fit.
            return Some(end);
        }
        let room = |reach: f64| width - (reach - from);
        if room(flow.reach) >= NEAR {
            return Some(he);
        }
        let k = later.partition_point(|s| room(s.reach) >= NEAR);
        let next = later.get(k).map_or(flow.reach, |s| s.reach);
        let last = later[..k].last()?;
        (room(next) <= -NEAR && last.kind == StopKind::Words).then_some(last.at)
    }

    /// Where the word that starts at `pos` ends, with the spaces after it. A run of CJK
    /// characters is a word per character, as those scripts break between any two. Nothing ends
    /// next to a no-break space, which those of a run that is kept whole are (see `attributed`).
    fn word_end(&self, pos: usize, he: usize) -> usize {
        let t = &self.prep.text16;
        let wide = |u: u16| matches!(u, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF);
        let glue = |i: usize| {
            matches!(t[i], 0xA0 | 0x2007 | 0x202F)
                || t[i] == 0x20
                    && self
                        .span_at(i)
                        .is_some_and(|s| self.style_of_span(s).no_break)
        };
        let space = |i: usize| matches!(t[i], 0x20 | 0x09 | 0x2000..=0x200A | 0x3000) && !glue(i);
        let parts = |i: usize| (wide(t[i - 1]) || wide(t[i])) && !glue(i - 1) && !glue(i);
        let mut i = pos;
        while i < he && !space(i) && (i == pos || !parts(i)) {
            i += 1;
        }
        while i < he && space(i) {
            i += 1;
        }
        i.max((pos + 1).min(he))
    }

    /// The most whole words from `pos` that fit `width`, one at least, even when it does not.
    fn words_to_fit(&self, pos: usize, he: usize, width: f64) -> usize {
        let mut end = self.word_end(pos, he);
        while end < he {
            let next = self.word_end(end, he);
            if visible_width(&self.make_line(pos, next).0) > width + EPS {
                break;
            }
            end = next;
        }
        end
    }

    /// The span whose style "…" has after the text in `start..end`.
    fn token_span(&self, start: usize, end: usize) -> usize {
        let at = if end > start { end - 1 } else { start };
        let last = self.prep.span_fonts.len() - 1;
        self.span_at(at).unwrap_or(0).min(last)
    }

    fn token_string(&self, start: usize, end: usize) -> CFRetained<CFAttributedString> {
        let font = &self.prep.span_fonts[self.token_span(start, end)];
        // SAFETY: `kCTFontAttributeName` is an immutable CoreText framework static.
        let attrs = cf::dict(&[(unsafe { kCTFontAttributeName }, font.as_ref())]);
        let ellipsis = CFString::from_static_str("\u{2026}");
        // SAFETY: `ellipsis` and `attrs` are valid retained CoreFoundation objects.
        unsafe { CFAttributedString::new(None, Some(&ellipsis), Some(attrs.as_ref())) }
            .expect("CFAttributedStringCreate")
    }

    fn token_line(&self, start: usize, end: usize) -> CFRetained<CTLine> {
        // SAFETY: `token_string` returns a valid non-empty attributed string.
        unsafe { CTLine::with_attributed_string(&self.token_string(start, end)) }
    }

    /// The lines, whether some of the text is not in them, and `TextLayout::fits`.
    fn build_pieces(
        &mut self,
        opts: &LayoutOptions,
        mw: Option<f64>,
    ) -> (Vec<Piece<'a>>, bool, f32) {
        let hard = &self.prep.hard;
        let limit = opts.max_lines.map(|m| m.max(1) as usize);
        let wrap_at = mw.filter(|_| opts.wrap != TextWrap::None);
        let wrapping = wrap_at.is_some();
        let mut pieces: Vec<Piece> = Vec::with_capacity(hard.len());
        let mut truncated = false;
        let mut fits = f64::INFINITY;

        'outer: for (hi, &(hs, he)) in hard.iter().enumerate() {
            let flow = self.flow(hi);
            let mut pos = hs;
            loop {
                let mut end = he;
                let mut drawing = Drawing::Nothing;
                let mut width = 0.0;
                let mut base = 0;
                if pos < he {
                    let mut line = None;
                    if let Some(at) = wrap_at {
                        match flow.and_then(|f| self.cut_at(f, (pos, he), at, opts.wrap)) {
                            Some(cut) => end = cut,
                            None => {
                                let (e, l) = self.fit(pos, he, at, opts.wrap);
                                end = e;
                                line = Some(l);
                            }
                        }
                    }
                    (drawing, width) = match flow.and_then(|f| f.cut(pos..end, he)) {
                        Some(cut) => cut,
                        None => {
                            let (l, from) = line.unwrap_or_else(|| self.make_line(pos, end));
                            base = from;
                            let width = visible_width(&l);
                            (Drawing::Line(l), width)
                        }
                    };
                }
                let last_in_hard = end >= he;
                if !last_in_hard {
                    let grows = match drawing {
                        // Broken inside a word, a line takes more of the next one sooner.
                        Drawing::Cut(flow, _) if opts.wrap != TextWrap::Anywhere => {
                            flow.grows(pos, end)
                        }
                        _ => None,
                    };
                    fits = fits.min(grows.map_or(0.0, |w| w - NEAR));
                }
                let more = !last_in_hard || hi + 1 < hard.len();
                let mut piece = Piece {
                    drawing,
                    start: pos,
                    end,
                    base,
                    width,
                    mark: None,
                };

                if limit.is_some_and(|l| pieces.len() + 1 >= l) && more {
                    truncated = true;
                    if last_in_hard {
                        // The line may have room for the mark at a wider width.
                        fits = 0.0;
                    }
                    if opts.ellipsis {
                        let end_reserve = if opts.end_reserve.is_finite() {
                            opts.end_reserve.max(0.0)
                        } else {
                            0.0
                        };
                        let kept = mw.map(|m| (m - f64::from(end_reserve)).max(0.0));
                        self.ellipsize_tail(&mut piece, (flow, he), kept, wrapping);
                    }
                    pieces.push(piece);
                    break 'outer;
                }
                let over = mw.filter(|m| opts.ellipsis && piece.width > m + EPS);
                if over.is_some() {
                    fits = fits.min(piece.width - NEAR);
                }
                let short = over.filter(|_| (pos, end) == (hs, he));
                if let Some((drawn, width)) = short.and_then(|m| self.shortened(flow?, m)) {
                    piece.width = width;
                    piece.drawing = Drawing::Short(drawn);
                    piece.mark = Some(self.token_span(piece.start, piece.end));
                    truncated = true;
                } else if let Some(m) = over {
                    if let Some(line) = self.line_of(&piece)
                        && self.cut_line(&mut piece, &line, m)
                    {
                        piece.mark = Some(self.token_span(piece.start, piece.end));
                        truncated = true;
                    }
                } else if opts.align == TextAlign::Justify && !last_in_hard && wrapping {
                    // SAFETY: `l` is a valid retained `CTLine`.
                    let justified = self.line_of(&piece).and_then(|(l, base)| unsafe {
                        Some((l.justified_line(1.0, mw.unwrap_or(0.0))?, base))
                    });
                    if let Some((j, base)) = justified {
                        piece.base = base;
                        piece.width = visible_width(&j);
                        piece.drawing = Drawing::Line(j);
                    }
                }
                pieces.push(piece);
                if last_in_hard {
                    break;
                }
                pos = end;
            }
        }
        (pieces, truncated, fits as f32)
    }

    /// The text of `flow`, which is wider than `width`, cut to it with "…" at its end, and how
    /// wide it is then. `None` when CoreText is to cut it.
    fn shortened(&mut self, flow: &Flow, width: f64) -> Option<(Drawn, f64)> {
        let [span] = &self.prep.spans[..] else {
            return None;
        };
        let run = span.run.min(u16::MAX as usize) as u16;
        let style = self.style_of_span(0).clone();
        let Drawn { glyphs, at, fonts } = &flow.drawn;
        let text = self.text.as_bytes();
        let space = |g: &GlyphPos| text[g.cluster as usize] == b' ';
        // CoreText leaves as much too much as the spaces at the end of the text are wide.
        if style.letter_spacing != 0.0 || glyphs.last().is_none_or(space) {
            return None;
        }
        let (mark, mark_width) = self.ellipsis(&style)?;
        // Glyph `cut` is the first that is left out: the mark has just room where it starts.
        let room = |x: f64| width - mark_width - x;
        let cut = at.partition_point(|x| room(*x) >= NEAR).checked_sub(1)?;
        let next = at.get(cut + 1).copied().unwrap_or(flow.reach);
        if cut == 0 || room(next) > -NEAR || glyphs[cut - 1].cluster == glyphs[cut].cluster {
            return None;
        }
        // No space stands before the mark.
        let cut = glyphs[..cut].iter().rposition(|g| !space(g))? + 1;
        let end = at[cut];
        let mut out = Drawn {
            glyphs: Vec::with_capacity(cut + mark.glyphs.len()),
            at: Vec::with_capacity(cut + mark.glyphs.len()),
            fonts: Vec::with_capacity(fonts.len() + mark.fonts.len()),
        };
        out.glyphs.extend_from_slice(&glyphs[..cut]);
        out.at.extend_from_slice(&at[..cut]);
        for (last, bx) in fonts {
            out.fonts.push(((*last).min(cut), *bx));
            if *last >= cut {
                break;
            }
        }
        let cluster = glyphs[cut].cluster;
        let mark_glyphs = mark.glyphs.iter();
        out.glyphs
            .extend(mark_glyphs.map(|g| GlyphPos { cluster, run, ..*g }));
        out.at.extend(mark.at.iter().map(|x| end + x));
        let mark_fonts = mark.fonts.iter();
        out.fonts
            .extend(mark_fonts.map(|(last, bx)| (cut + last, *bx)));
        Some((out, end + mark_width))
    }

    /// "…" in `style`, and how wide it is.
    fn ellipsis(&mut self, style: &TextStyle) -> Option<(Drawn, f64)> {
        const TEXT: &str = "\u{2026}";
        let line = Line {
            text: TEXT,
            text16: &[0x2026],
            byte_of: &[0, TEXT.len() as u32],
            range: 0..1,
        };
        let span = |_| (style, 0, usize::MAX);
        if let Some(known) = self.words.draw(&line, span) {
            return Some(known);
        }
        let runs = [TextRun {
            range: 0..TEXT.len(),
            style: style.clone(),
        }];
        let prep = prepare(self.fonts, TEXT, &runs, Direction::Auto);
        Shaper::new(self.fonts, self.words, &prep, TEXT, &runs).shape_words(&line, span)
    }

    /// Makes `piece` of what fits `width` of `line`, with "…" at its end. CoreText makes no such
    /// line where the mark alone is wider: false, and the piece is as it was.
    fn cut_line(
        &self,
        piece: &mut Piece,
        (line, base): &(CFRetained<CTLine>, usize),
        width: f64,
    ) -> bool {
        let tok = self.token_line(piece.start, piece.end);
        // SAFETY: `line` and `tok` are valid retained `CTLine` objects.
        let cut = unsafe { line.truncated_line(width, CTLineTruncationType::End, Some(&tok)) };
        let Some(cut) = cut else { return false };
        piece.width = visible_width(&cut);
        piece.drawing = Drawing::Line(cut);
        piece.base = *base;
        true
    }

    /// The line of `piece` as CoreText has it.
    fn line_of(&self, piece: &Piece) -> Option<(CFRetained<CTLine>, usize)> {
        match &piece.drawing {
            Drawing::Nothing => None,
            Drawing::Line(line) => Some((line.clone(), piece.base)),
            Drawing::Cut(..) | Drawing::Short(_) => Some(self.make_line(piece.start, piece.end)),
        }
    }

    /// Where the visual line starting at `pos` ends when it is `width` wide, and the line.
    fn fit(
        &self,
        pos: usize,
        he: usize,
        width: f64,
        wrap: TextWrap,
    ) -> (usize, (CFRetained<CTLine>, usize)) {
        let end = match wrap {
            TextWrap::WordsOnly => self.words_to_fit(pos, he, width),
            _ => self.break_at(pos, he, width, wrap == TextWrap::Anywhere),
        };
        let line = self.make_line(pos, end);
        if wrap == TextWrap::Word && end - pos > 1 && visible_width(&line.0) > width + EPS {
            let narrower = self.break_at(pos, he, width, true);
            if narrower > pos && narrower < end {
                return (narrower, self.make_line(pos, narrower));
            }
        }
        (end, line)
    }

    /// The text from the start of `piece` on, to be cut to `width`: of a long one no more than is
    /// wider than that.
    fn rest_of_line(&self, piece: &Piece, he: usize, width: f64) -> (CFRetained<CTLine>, usize) {
        // CoreText leaves as much too much as the spaces at the end of the text are wide.
        let space = |i: &usize| {
            char::from_u32(self.prep.text16[*i].into()).is_some_and(char::is_whitespace)
        };
        let end = (piece.end + STEP).min(he - 1);
        let near = (piece.end..end).rev().find(|i| !space(i));
        if let Some(near) = near.filter(|_| !self.prep.parts.is_empty()) {
            let some = self.make_line(
                piece.start,
                whole_letter(&self.prep.text16, piece.start, near + 1),
            );
            // More than the widest mark beyond it.
            if visible_width(&some.0) > 2.0 * width + 200.0 {
                return some;
            }
        }
        self.make_line(piece.start, he)
    }

    /// Ends the last kept line with "…" when more text follows it (`max_lines`).
    /// `he` is the end of the hard line the piece belongs to.
    fn ellipsize_tail(
        &mut self,
        piece: &mut Piece,
        (flow, he): (Option<&Flow>, usize),
        mw: Option<f64>,
        wrapping: bool,
    ) {
        piece.mark = Some(self.token_span(piece.start, piece.end));
        let goes_on = piece.end < he && wrapping;
        if goes_on
            // Some fonts draw a letter differently where a line starts with it.
            && let Some(flow) = flow.filter(|f| f.start == piece.start)
            && let Some((drawn, width)) = self.shortened(flow, mw.unwrap_or(0.0))
        {
            piece.width = width;
            piece.drawing = Drawing::Short(drawn);
            piece.end = he;
            return;
        }
        if goes_on {
            // The rest of the hard line did not fit: cut it at the container width.
            let width = mw.unwrap_or(0.0);
            let rest = self.rest_of_line(piece, he, width);
            if !self.cut_line(piece, &rest, width) {
                let (line, base) = rest;
                piece.width = visible_width(&line);
                piece.drawing = Drawing::Line(line);
                piece.base = base;
            }
            piece.end = he;
            return;
        }
        // The line is complete; text hidden below it still needs the mark, so append it.
        if piece.start == piece.end {
            let tok = self.token_line(piece.start, piece.end);
            piece.width = visible_width(&tok);
            piece.drawing = Drawing::Line(tok);
            piece.base = piece.end;
            return;
        }
        let len = (piece.end - piece.start) as CFIndex;
        // SAFETY: `piece.start..piece.end` is within `self.prep.attr`'s UTF-16 range.
        let sub = unsafe {
            CFAttributedString::with_substring(
                None,
                Some(self.attr()),
                CFRange {
                    location: piece.start as CFIndex,
                    length: len,
                },
            )
        };
        // The line may not have the letter its paragraph takes its direction from.
        let at = self.prep.byte_of[piece.start] as usize;
        let paragraph = self.text[..at].rfind('\n').map_or(0, |i| i + 1);
        let style = written(paragraph_rtl(self.text, paragraph, self.direction));
        let combined = sub
            .and_then(|s| CFMutableAttributedString::new_copy(None, 0, Some(&s)))
            .map(|m| {
                let token = self.token_string(piece.start, piece.end);
                // SAFETY: `len` is the exact length of `m`, so inserting `token` at `(len, 0)` is
                // in bounds, and the one unit it has makes `len + 1`. The value is the
                // `CTParagraphStyle` that the key, an immutable framework static, takes, so `m`
                // is a valid attributed string for `CTLine`.
                unsafe {
                    CFMutableAttributedString::replace_attributed_string(
                        Some(&m),
                        CFRange {
                            location: len,
                            length: 0,
                        },
                        Some(&token),
                    );
                    CFMutableAttributedString::set_attribute(
                        Some(&m),
                        CFRange {
                            location: 0,
                            length: len + 1,
                        },
                        Some(kCTParagraphStyleAttributeName),
                        Some(style.as_ref()),
                    );
                    CTLine::with_attributed_string(m.as_ref())
                }
            });
        if let Some(line) = combined
            && mw.is_none_or(|m| visible_width(&line) <= m + EPS)
        {
            piece.width = visible_width(&line);
            piece.drawing = Drawing::Line(line);
            piece.base = piece.start;
            return;
        }
        if let (Some(full), Some(m)) = (self.line_of(piece), mw) {
            self.cut_line(piece, &full, m);
        }
    }

    fn key_of(&mut self, font: &CFRetained<CTFont>) -> FontKey {
        if let Some((_, key)) = self.memo.iter().find(|(f, _)| ptr::eq(&**f, &**font)) {
            return *key;
        }
        let key = self.fonts.key_for(font);
        self.memo.push((font.clone(), key));
        key
    }

    /// The glyphs of `line` (y from the baseline, up positive flipped to down), whose string
    /// indices are `base` short of the paragraph's.
    fn drawn(&mut self, line: &CTLine, base: usize) -> Drawn {
        let mut out = Drawn::default();
        // SAFETY: `line` is a live `CTLine`; `glyph_runs` returns an array of `CTRun`.
        let runs = cf::typed_array::<CTRun>(unsafe { line.glyph_runs() });
        let n16 = self.prep.text16.len();
        let single_span = self.prep.spans.len() <= 1;
        let only_run = self.prep.spans.first().map_or(0, |s| s.run);
        for run in runs.iter() {
            // SAFETY: `run` is a live `CTRun` owned by `runs`.
            let n = unsafe { run.glyph_count() }.max(0) as usize;
            if n == 0 {
                continue;
            }
            let all = CFRange {
                location: 0,
                length: 0,
            };
            self.ids.resize(n, 0);
            self.positions.resize(n, CGPoint::default());
            self.advances.resize(n, CGSize::default());
            self.indices.resize(n, 0);
            // SAFETY: each output `Vec` has length `n > 0` (matching `run.glyph_count()`), so its
            // mutable pointer is non-null and holds `n` writable elements for range `all` (0, 0).
            unsafe {
                run.glyphs(all, NonNull::new_unchecked(self.ids.as_mut_ptr()));
                run.positions(all, NonNull::new_unchecked(self.positions.as_mut_ptr()));
                run.advances(all, NonNull::new_unchecked(self.advances.as_mut_ptr()));
                run.string_indices(all, NonNull::new_unchecked(self.indices.as_mut_ptr()));
            }
            // SAFETY: `run` is live and `attributes` returns its string-keyed CFDictionary.
            let attrs = cf::string_keyed(unsafe { run.attributes() });
            let first = (base + self.indices[0].max(0) as usize).min(n16.saturating_sub(1));
            let first_span = self
                .span_at(first)
                .unwrap_or(0)
                .min(self.prep.span_fonts.len() - 1);
            // SAFETY: `kCTFontAttributeName` is an immutable CoreText framework static.
            let font = attrs
                .get(unsafe { kCTFontAttributeName })
                .and_then(|v| v.downcast::<CTFont>().ok())
                .unwrap_or_else(|| self.prep.span_fonts[first_span].clone());
            let own_height = self.prep.spans.is_empty()
                || valid_line_height(self.style_of_span(first_span).line_height).is_some();
            let font_box = (!own_height).then(|| line_box(&font, None));
            let key = self.key_of(&font);
            // SAFETY: `font` is a valid retained `CTFont`.
            let size = unsafe { font.size() } as f32;
            out.glyphs.reserve(n);
            out.at.reserve(n);
            for i in 0..n {
                let idx = (base + self.indices[i].max(0) as usize).min(n16);
                let run_index = if single_span {
                    only_run
                } else {
                    self.span_at(idx.min(n16.saturating_sub(1)))
                        .map_or(0, |s| self.prep.spans[s].run)
                };
                out.at.push(self.positions[i].x);
                out.glyphs.push(GlyphPos {
                    font: key,
                    size,
                    id: self.ids[i],
                    x: 0.0,
                    y: -self.positions[i].y as f32,
                    advance: self.advances[i].width as f32,
                    cluster: self.prep.byte_of[idx],
                    run: run_index.min(u16::MAX as usize) as u16,
                });
            }
            out.fonts.push((out.glyphs.len(), font_box));
        }
        out
    }
}

/// How many units of the text of `ts` from `pos` on the system puts on a line of this width.
fn suggested(ts: &CTTypesetter, pos: usize, width: f64, by_cluster: bool) -> usize {
    // SAFETY: `pos` is a valid UTF-16 index within the typesetter's string.
    let n = unsafe {
        if by_cluster {
            ts.suggest_cluster_break(pos as CFIndex, width)
        } else {
            ts.suggest_line_break(pos as CFIndex, width)
        }
    };
    n.max(1) as usize
}

/// Line width without trailing whitespace (which hangs past the edge).
fn visible_width(line: &CTLine) -> f64 {
    // SAFETY: `line` is a valid retained `CTLine`; null out-pointers ask CoreText to skip them.
    let total =
        unsafe { line.typographic_bounds(ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) };
    // SAFETY: `line` is a valid retained `CTLine`.
    (total - unsafe { line.trailing_whitespace_width() }).max(0.0)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::FontFeatures;

    /// Words, marks between and inside them, and letters that change next to each other.
    const TEXTS: &[&str] = &[
        "Fern lantern, orbit To. AV Ta Yo fi ffi office: quartz 3.14 and 1,000 left; Two Words",
        "well-known and/or (see note) e.g. \u{201c}quoted words\u{201d} don't \u{2018}so\u{2019} \u{2014} yes\u{2026} no",
        "  two  spaces   before    each word  ",
        "caf\u{e9} fa\u{e7}ade Ti\u{1ebf}ng Vi\u{1ec7}t \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{3b1}\u{3b2}\u{3b3} \u{3a9}",
        "a ! b ? c ) d ( e [ f ] g 50 % h $ 20 #tag @me x=1 y+2 100% -> => != /usr/local/bin ok",
        "https://example.com/a/very/long/path?with=query&and=more#end after Averyveryverylongwordthatfitsnowhere x",
        "one\ntwo words here\n\nT V A W Y, last line of it\r\nend ",
        "mixed \u{4f60}\u{597d} text \u{1f600} with \u{5e9}\u{5dc}\u{5d5}\u{5dd} others\nand a plain line",
        "x",
        "$1,234.56",
        "+12.5%",
        "12-34 a-b -5 5- \"q\" 'r' it's 10:30 a:b a.b a,b ... .. . , ;",
    ];

    fn style(name: &str, size: f32) -> TextStyle {
        TextStyle {
            families: Arc::new(vec![name.to_string()]),
            size,
            ..TextStyle::default()
        }
    }

    /// Runs over `text`, a new one every `every` letters.
    fn runs(text: &str, styles: &[TextStyle], every: usize) -> Vec<TextRun> {
        let mut ends: Vec<usize> = text.char_indices().map(|(i, _)| i).step_by(every).collect();
        ends.push(text.len());
        ends.windows(2)
            .enumerate()
            .map(|(i, e)| TextRun {
                range: e[0]..e[1],
                style: styles[i % styles.len()].clone(),
            })
            .collect()
    }

    /// Lines cut from the line shaped whole are the ones CoreText makes.
    #[test]
    fn cut_lines_are_the_lines_the_system_makes() {
        let spaced = TextStyle {
            letter_spacing: 1.3,
            ..style("Helvetica", 15.0)
        };
        let tall = TextStyle {
            line_height: Some(24.0),
            weight: 700,
            ..TextStyle::default()
        };
        let digits = TextStyle {
            features: FontFeatures {
                tabular_nums: true,
                ..FontFeatures::NONE
            },
            italic: true,
            ..TextStyle::default()
        };
        let sets: &[&[TextStyle]] = &[
            &[TextStyle::default()],
            &[style("Helvetica", 14.0)],
            &[style("Times New Roman", 17.0)],
            &[style("Menlo", 12.0)],
            &[spaced],
            &[TextStyle::default(), tall, digits, style("Georgia", 20.0)],
        ];
        let (mut fonts, mut words) = (Fonts::new(), Words::default());
        let (mut cut, mut all) = (0, 0);
        for text in TEXTS {
            for (styles, every) in sets.iter().flat_map(|s| [(*s, 1000), (*s, 7)]) {
                let runs = runs(text, styles, every);
                let kept = prepare(&mut fonts, text, &runs, Direction::Auto);
                let mut asked = prepare(&mut fonts, text, &runs, Direction::Auto);
                asked.cuts = false;
                let attr = attributed(&asked, text, &runs, Direction::Auto);
                // SAFETY: `attr` is a valid retained `CFAttributedString`.
                let ts = unsafe { CTTypesetter::with_attributed_string(attr.as_ref()) };
                let _ = asked.attr.set(attr);
                let _ = asked.ts.set(ts);
                for wrap in [
                    TextWrap::Word,
                    TextWrap::WordsOnly,
                    TextWrap::Anywhere,
                    TextWrap::None,
                ] {
                    for step in 0..60 {
                        let width = step as f32 * 7.3;
                        for (align, max_lines) in [
                            (TextAlign::Start, None),
                            (TextAlign::Justify, None),
                            (TextAlign::Center, Some(2)),
                        ] {
                            let opts = LayoutOptions {
                                max_width: Some(width),
                                wrap,
                                align,
                                max_lines,
                                ellipsis: max_lines.is_some(),
                                ..LayoutOptions::default()
                            };
                            let a = lay_out(&mut fonts, &mut words, &kept, text, &runs, &opts);
                            let mut b = lay_out(&mut fonts, &mut words, &asked, text, &runs, &opts);
                            // Known of cut lines only.
                            b.fits = a.fits;
                            let lines = |l: &TextLayout| -> Vec<_> {
                                l.lines.iter().map(|l| (l.range.clone(), l.width)).collect()
                            };
                            assert_eq!(lines(&a), lines(&b), "{text:?} {styles:?} {opts:?}");
                            assert_eq!(a, b, "{text:?} {styles:?} {opts:?}");
                        }
                    }
                }
                all += kept.flows.len();
                cut += kept
                    .flows
                    .iter()
                    .filter(|f| matches!(f.get(), Some(Some(_))))
                    .count();
            }
        }
        // Not all of them asked of CoreText.
        assert!(cut * 2 > all, "{cut} of {all}");
    }
    /// Whether two layouts are the same, but for the last digit of a sum made in another order.
    fn same(a: &TextLayout, b: &TextLayout) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
        let line = |l: &LineInfo| (l.range.clone(), l.glyphs.clone(), l.height, l.baseline);
        let glyph = |g: &GlyphPos| (g.font, g.size, g.id, g.y, g.cluster, g.run);
        a.lines.iter().map(line).eq(b.lines.iter().map(line))
            && a.glyphs.iter().map(glyph).eq(b.glyphs.iter().map(glyph))
            && near(a.size.w, b.size.w)
            && a.lines
                .iter()
                .zip(&b.lines)
                .all(|(a, b)| near(a.width, b.width))
            && a.glyphs
                .iter()
                .zip(&b.glyphs)
                .all(|(a, b)| near(a.x, b.x) && near(a.advance, b.advance))
    }

    /// `part` again and again, `len` letters of it.
    fn long(part: &str, len: usize) -> String {
        part.chars().cycle().take(len).collect()
    }

    /// Data with no space, marks between words, letters that change next to each other, two
    /// directions in one paragraph, scripts with no spaces, letters of two units and of several.
    const PARAGRAPHS: [&str; 11] = [
        "{\"id\":18273,\"name\":\"AV_To\",\"at\":-3.25e7,\"list\":[1,2,3],\"path\":\"/usr/x-y\"},",
        "Fern (lantern), orbit AV To fi ffi 3.14 \u{2014} well-known & Ti\u{1ebf}ng Vi\u{1ec7}t; ",
        "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645} (abc 12) 34, ",
        "abc \u{5e9}\u{5dc}\u{5d5}\u{5dd} 12-34 \u{5e2}\u{5d5}\u{5dc}\u{5dd} (x) end. ",
        "\u{6f22}\u{5b57}\u{304b}\u{306a}\u{4ea4}\u{3058}\u{308a}\u{6587}\u{3001}\u{9577}\u{3044}\u{3002}",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{1f600}e\u{301}\u{1f1fb}\u{1f1f3} ",
        "\u{939}\u{93f}\u{928}\u{94d}\u{926}\u{940} \u{92d}\u{93e}\u{937}\u{93e} ",
        "\u{e20}\u{e32}\u{e29}\u{e32}\u{e44}\u{e17}\u{e22}\u{e44}\u{e21}\u{e48}\u{e21}\u{e35}\u{e0a}\u{e48}\u{e2d}\u{e07}\u{e27}\u{e48}\u{e32}\u{e07}\u{e23}\u{e30}\u{e2b}\u{e27}\u{e48}\u{e32}\u{e07}\u{e04}\u{e33}",
        "a\tb\t\tlong soft\u{ad}hyph\u{ad}en\u{ad}ation,      many       spaces ",
        "\u{661}\u{662} - \u{663}\u{664} and \u{2067}a (b\u{2069}) c ",
        "abcdef ghi jkl mno pqr stu vwx yz ",
    ];

    /// Whether CoreText is given `text`, a long one, in parts.
    fn in_parts(prep: &Prepared) -> bool {
        prep.parts.len() > prep.hard.len()
    }

    /// The lines of a text given to CoreText in parts are those it makes of the whole.
    #[test]
    fn lines_of_parts_are_the_lines_of_the_whole() {
        let (mut fonts, mut words) = (Fonts::new(), Words::default());
        let plain = TextStyle::default();
        let spaced = TextStyle {
            letter_spacing: 1.5,
            ..TextStyle::default()
        };
        let mixed = [plain.clone(), style("Times New Roman", 19.0)];
        let plain = std::slice::from_ref(&plain);
        let numbers = "12-34 56-78 (9) ".repeat(40);
        let turned = format!("\u{645}\u{631}\u{62d}\u{628}\u{627} {numbers}abc {numbers}");
        // The last letter before the numbers has a mark on it, which has no direction of its own.
        // None of these ends in a space at the length below: CoreText shortens such a text to more
        // than the width.
        let hebrew = format!("abc \u{5e9}\u{5dc}\u{5d5}\u{5dd}\u{5b8} {numbers}{numbers}");
        let arabic = format!("ab \u{645}\u{631}\u{62d}\u{628}\u{627}\u{64b} {numbers}{numbers}");
        // More than a part has of flags, which are only told apart from the first one on.
        let flags = format!("ab {}", "\u{1f1fb}\u{1f1f3}\u{1f1eb}\u{1f1f7}".repeat(300));
        let mut cases: Vec<(&str, &[TextStyle], usize, Direction)> = vec![
            (&turned, plain, 10_000, Direction::Auto),
            (&hebrew, plain, 10_000, Direction::Auto),
            (&arabic, plain, 10_000, Direction::Auto),
            (&flags, plain, 10_000, Direction::Auto),
            (&flags[1..], plain, 10_000, Direction::Auto),
            (
                PARAGRAPHS[1],
                std::slice::from_ref(&spaced),
                10_000,
                Direction::Auto,
            ),
            (PARAGRAPHS[1], plain, 10_000, Direction::Ltr),
            (PARAGRAPHS[1], plain, 10_000, Direction::Rtl),
            (PARAGRAPHS[3], plain, 10_000, Direction::Ltr),
        ];
        for paragraph in PARAGRAPHS {
            cases.push((paragraph, plain, 10_000, Direction::Auto));
            cases.push((paragraph, &mixed, 700, Direction::Auto));
        }
        let mut of_words = 0;
        for (paragraph, styles, every, direction) in cases {
            let text = format!(
                "first\n{}\n\n{}",
                long(paragraph, 4_700),
                long(paragraph, 90)
            );
            let runs = runs(&text, styles, every);
            // What may turn is kept whole at this length, but for this test.
            let turns = direction == Direction::Rtl || may_turn(&text);
            let kept = prepare(&mut fonts, &text, &runs, direction);
            assert_eq!(in_parts(&kept), !turns, "{paragraph:?}");
            let parts = prepare_past(&mut fonts, &text, &runs, direction, 0);
            let embeds = text.contains(is_embedding);
            assert_eq!(in_parts(&parts), !embeds, "{paragraph:?}");
            let mut whole = prepare(&mut fonts, &text, &runs, direction);
            whole.parts.clear();
            whole.first_part.clear();
            whole.cuts = false;
            for (width, wrap, align, max_lines) in [
                (0.0, TextWrap::Word, TextAlign::Start, None),
                (97.0, TextWrap::Word, TextAlign::Center, None),
                (611.0, TextWrap::Word, TextAlign::Justify, None),
                (611.0, TextWrap::Anywhere, TextAlign::Start, None),
                (343.0, TextWrap::WordsOnly, TextAlign::Start, None),
                (20_000.0, TextWrap::Word, TextAlign::Start, None),
                (400.0, TextWrap::Word, TextAlign::Start, Some(4)),
                (400.0, TextWrap::None, TextAlign::Start, None),
                (400.0, TextWrap::None, TextAlign::Start, Some(2)),
            ] {
                let opts = LayoutOptions {
                    max_width: Some(width),
                    wrap,
                    align,
                    max_lines,
                    direction,
                    ellipsis: max_lines.is_some(),
                    ..LayoutOptions::default()
                };
                let a = lay_out(&mut fonts, &mut words, &parts, &text, &runs, &opts);
                let b = lay_out(&mut fonts, &mut words, &whole, &text, &runs, &opts);
                let ends = |l: &TextLayout| -> Vec<_> {
                    l.lines.iter().map(|l| (l.range.clone(), l.width)).collect()
                };
                assert_eq!(ends(&a), ends(&b), "{paragraph:?} {opts:?}");
                assert!(same(&a, &b), "{paragraph:?} {opts:?}");
                // Where the caret stands and what is selected, all along the text.
                let places = |l: &TextLayout| -> Vec<_> {
                    let at = text.char_indices().map(|(i, _)| i).step_by(97);
                    let boxes = at.flat_map(|i| {
                        let mut boxes =
                            crate::nav::selection_rects(l, i..(i + 150).min(text.len()));
                        boxes.push(crate::nav::caret_rect(l, i));
                        boxes
                    });
                    boxes
                        .flat_map(|r| [r.x, r.y, r.w, r.h])
                        .map(|v| (v * 100.0).round())
                        .collect()
                };
                let (a, b) = (places(&a), places(&b));
                assert!(
                    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= 1.0),
                    "{paragraph:?} {opts:?}"
                );
            }
            of_words += usize::from(matches!(parts.flows[1].get(), Some(Some(_))));
        }
        // Long lines are put together from known words, where there are any.
        assert!(of_words >= 4, "{of_words}");
    }

    /// CoreText does not join the letters of a text that is too long for it.
    #[test]
    fn letters_of_a_long_text_join_as_those_of_a_short_one() {
        let (mut fonts, mut words) = (Fonts::new(), Words::default());
        for paragraph in PARAGRAPHS.iter().filter(|p| !p.contains(is_embedding)) {
            let mut first = |len: usize| {
                let text = long(paragraph, len);
                let runs = runs(&text, &[TextStyle::default()], len);
                let prep = prepare(&mut fonts, &text, &runs, Direction::Auto);
                let opts = LayoutOptions {
                    max_width: Some(500.0),
                    ..LayoutOptions::default()
                };
                let all = lay_out(&mut fonts, &mut words, &prep, &text, &runs, &opts);
                let line = &all.lines[7];
                let glyphs: Vec<_> = all.glyphs[line.glyphs.clone()]
                    .iter()
                    .map(|g| (g.id, g.cluster))
                    .collect();
                (line.range.clone(), glyphs)
            };
            assert_eq!(first(1_500), first(24_000), "{paragraph:?}");
        }
    }

    /// Each line of a long text costs what one of a short text does, and what is kept of a text
    /// grows with it: also where nothing for a long way has a direction of its own.
    #[test]
    fn the_work_for_a_long_text_grows_with_its_length() {
        let (mut fonts, mut words) = (Fonts::new(), Words::default());
        let after = |more: &str| format!("\u{5e9}\u{5dc}\u{5d5}\u{5dd} {}", more.repeat(40_000));
        let (digits, faces) = (after("1234567890"), after("\u{1f600}"));
        for (paragraph, width) in PARAGRAPHS
            .into_iter()
            .filter(|p| !p.contains(is_embedding))
            .chain([digits.as_str(), faces.as_str()])
            .flat_map(|p| [(p, 600.0), (p, 0.0)])
        {
            let name: String = paragraph.chars().take(40).collect();
            let mut asked = |len: usize| {
                let text = long(paragraph, len);
                let runs = runs(&text, &[TextStyle::default()], len);
                let prep = prepare_past(&mut fonts, &text, &runs, Direction::Auto, 0);
                let opts = LayoutOptions {
                    max_width: Some(width),
                    ..LayoutOptions::default()
                };
                let all = lay_out(&mut fonts, &mut words, &prep, &text, &runs, &opts);
                assert!(all.lines.len() > len / 400);
                // The first slot is the hard line's own.
                let kept = prep.parts[1..].iter().map(|p| p.end - p.start);
                let (units, longest) = (kept.clone().sum::<usize>(), kept.max());
                assert!(longest <= Some(SHAPED), "{name:?}: {longest:?}");
                assert!(
                    units <= 3 * prep.text16.len() + 2 * SHAPED,
                    "{name:?}: {units}"
                );
                prep.asked.get()
            };
            let (short, long) = (asked(10_000), asked(40_000));
            assert!(
                long <= 5 * short + PART,
                "{name:?} at {width}: {short}, then {long}"
            );
        }
    }

    /// Lines cut short with "…" are the ones CoreText cuts.
    #[test]
    fn shortened_lines_are_the_lines_the_system_makes() {
        let (mut fonts, mut words) = (Fonts::new(), Words::default());
        let (mut made, mut all) = (0, 0);
        for of in [
            TextStyle::default(),
            TextStyle {
                size: 13.0,
                weight: 600,
                line_height: Some(18.0),
                ..TextStyle::default()
            },
            style("Times New Roman", 17.0),
            style("Hoefler Text", 16.0),
            style("Avenir Next", 15.0),
            style("Menlo", 12.0),
            style("Zapfino", 14.0),
        ] {
            for text in TEXTS {
                let runs = runs(text, std::slice::from_ref(&of), 1000);
                let mut asked = prepare(&mut fonts, text, &runs, Direction::Auto);
                asked.cuts = false;
                for step in 0..80 {
                    let width = step as f32 * 8.7;
                    for (wrap, max_lines) in [
                        (TextWrap::None, None),
                        (TextWrap::None, Some(1)),
                        (TextWrap::Word, Some(1)),
                        (TextWrap::Word, Some(2)),
                    ] {
                        let opts = LayoutOptions {
                            max_width: Some(width),
                            wrap,
                            max_lines,
                            ellipsis: true,
                            ..LayoutOptions::default()
                        };
                        let kept = prepare(&mut fonts, text, &runs, Direction::Auto);
                        let a = lay_out(&mut fonts, &mut words, &kept, text, &runs, &opts);
                        let b = lay_out(&mut fonts, &mut words, &asked, text, &runs, &opts);
                        assert!(
                            same(&a, &b) && a.truncated == b.truncated,
                            "{text:?} {of:?} {opts:?}\n{a:?}\n{b:?}"
                        );
                        if a.truncated {
                            all += 1;
                            made += usize::from(kept.attr.get().is_none());
                        }
                    }
                }
            }
        }
        // Not all of them asked of CoreText.
        assert!(made * 3 > all, "{made} of {all}");
    }

    /// Lines put together from words of other lines are the ones CoreText makes.
    #[test]
    fn lines_of_known_words_are_the_lines_the_system_makes() {
        let of = |name: &str, size| style(name, size);
        let styles = [
            TextStyle::default(),
            TextStyle {
                size: 13.0,
                weight: 600,
                line_height: Some(18.0),
                ..TextStyle::default()
            },
            TextStyle {
                letter_spacing: -0.3,
                ..of("Helvetica Neue", 13.5)
            },
            of("Times New Roman", 17.0),
            of("Hoefler Text", 16.0),
            of("Avenir Next", 15.0),
            of("Menlo", 12.0),
            of("ui-serif", 18.0),
        ];
        let words: Vec<&str> = TEXTS
            .iter()
            .flat_map(|t| t.split_whitespace())
            .filter(|w| w.encode_utf16().all(flows))
            .chain(["AVA", "T.", "Yo,", "P", "1", "11", "r", "f", "\u{201d}A"])
            .collect();
        let mut fonts = Fonts::new();
        let mut known = Words::default();
        let (mut seed, mut joined, mut all) = (7u64, 0, 0);
        let mut next = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        for i in 0..24_000 {
            let mut text = String::new();
            for _ in 0..1 + next(6) {
                if i % 3 == 0 {
                    let sign = ["", "", "$", "+", "-"][next(5)];
                    let of = [10, 1000, 1_000_000][next(3)];
                    let end = [".00", ",250", "%", ""][next(4)];
                    text.push_str(&format!("{sign}{}.{}{end}", next(of), next(100)));
                } else {
                    text.push_str(words[next(words.len())]);
                }
                text.push_str([" ", " ", " ", "  ", ""][next(5)]);
            }
            // Mostly one style, and at times two that meet in the text.
            let of = &styles[i % styles.len()..][..1 + usize::from(i % 7 == 0 && i % 8 < 7)];
            let runs = runs(&text, of, 9);
            let runs = if of.len() == 1 {
                vec![TextRun {
                    range: 0..text.len(),
                    style: of[0].clone(),
                }]
            } else {
                runs
            };
            let kept = prepare(&mut fonts, &text, &runs, Direction::Auto);
            let mut asked = prepare(&mut fonts, &text, &runs, Direction::Auto);
            asked.cuts = false;
            let opts = LayoutOptions::default();
            let a = lay_out(&mut fonts, &mut known, &kept, &text, &runs, &opts);
            let b = lay_out(&mut fonts, &mut known, &asked, &text, &runs, &opts);
            assert!(same(&a, &b), "{text:?} {of:?}\n{a:?}\n{b:?}");
            all += 1;
            joined += usize::from(kept.attr.get().is_none());
        }
        assert!(joined * 20 > all, "{joined} of {all}");
    }
}
