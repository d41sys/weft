//! Turns the text of one hard line into clusters: a face chosen for each grapheme, bidirectional
//! levels, runs of one face, one script and one direction shaped by HarfBuzz.

use std::ops::Range;
use std::sync::Arc;

use rustybuzz::ttf_parser::Tag;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

use super::fonts::Fonts;
use crate::{Direction, TextRun, TextStyle};

/// A style run as a byte range of the paragraph.
pub(crate) struct Span {
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// Index into the caller's `runs` (0 when the caller passed none).
    pub(crate) run: usize,
}

/// One positioned glyph of a cluster, in px.
#[derive(Clone, Copy)]
pub(crate) struct Glyph {
    pub(crate) id: u16,
    pub(crate) advance: f32,
    /// Offset from the pen; `dy` is up.
    pub(crate) dx: f32,
    pub(crate) dy: f32,
}

/// The glyphs one or more characters make: what a caret can stand before.
#[derive(Clone, Copy)]
pub(crate) struct Cluster {
    /// The bytes of the paragraph it stands for.
    pub(crate) byte: u32,
    pub(crate) end: u32,
    /// Its glyphs in the shared store, left to right.
    pub(crate) glyphs: (u32, u32),
    pub(crate) advance: f32,
    /// UAX #9 embedding level.
    pub(crate) level: u8,
    pub(crate) font: u32,
    pub(crate) size: f32,
    pub(crate) run: u16,
    /// Only white space: it may hang past the end of a line.
    pub(crate) space: bool,
    /// A tab: how wide it is, the line it is on decides.
    pub(crate) tab: bool,
}

/// What shaping needs to know about a paragraph.
pub(crate) struct Para<'a> {
    pub(crate) text: &'a str,
    pub(crate) runs: &'a [TextRun],
    pub(crate) default_style: TextStyle,
    pub(crate) spans: Vec<Span>,
    /// The faces of each span's style (see `Fonts::resolve`); one entry when there are no spans.
    pub(crate) chains: Vec<Arc<Vec<u32>>>,
    /// `None` when the text has nothing right to left.
    pub(crate) bidi: Option<Bidi>,
}

/// UAX #9 resolved for the whole text.
pub(crate) struct Bidi {
    /// Embedding level of every byte.
    pub(crate) levels: Vec<u8>,
    /// Byte range and base level of each paragraph.
    pub(crate) paragraphs: Vec<(Range<usize>, u8)>,
    /// The base level of a place no paragraph holds (the empty line at the end of the text).
    pub(crate) fallback: u8,
}

impl Bidi {
    /// The levels of `text` under the direction asked for; `None` when every letter is at level
    /// 0, as with text with nothing right to left in a left-to-right paragraph.
    pub(crate) fn new(text: &str, direction: Direction) -> Option<Bidi> {
        let forced = match direction {
            Direction::Auto => None,
            Direction::Ltr => Some(unicode_bidi::Level::ltr()),
            Direction::Rtl => Some(unicode_bidi::Level::rtl()),
        };
        if direction != Direction::Rtl && text.is_ascii() {
            return None;
        }
        let info = unicode_bidi::BidiInfo::new(text, forced);
        if direction != Direction::Rtl && !info.has_rtl() {
            return None;
        }
        Some(Bidi {
            levels: info.levels.iter().map(|l| l.number()).collect(),
            paragraphs: info
                .paragraphs
                .iter()
                .map(|p| (p.range.clone(), p.level.number()))
                .collect(),
            fallback: u8::from(direction == Direction::Rtl),
        })
    }
}

impl Para<'_> {
    pub(crate) fn style_of_span(&self, span: usize) -> &TextStyle {
        self.spans
            .get(span)
            .and_then(|s| self.runs.get(s.run))
            .map_or(&self.default_style, |r| &r.style)
    }

    /// The span holding `byte`, the last for a place past the end.
    pub(crate) fn span_at(&self, byte: usize) -> Option<usize> {
        let i = self.spans.partition_point(|s| s.end <= byte);
        if i < self.spans.len() {
            Some(i)
        } else {
            self.spans.len().checked_sub(1)
        }
    }

    fn level_at(&self, byte: usize) -> u8 {
        self.bidi.as_ref().map_or(0, |b| b.levels[byte])
    }

    /// The base level of the paragraph holding `byte`.
    pub(crate) fn base_level(&self, byte: usize) -> u8 {
        self.bidi.as_ref().map_or(0, |b| {
            b.paragraphs
                .iter()
                .find(|(r, _)| r.contains(&byte))
                .map_or(b.fallback, |(_, l)| *l)
        })
    }
}

/// The size a style asks for, made drawable.
pub(crate) fn px(style: &TextStyle) -> f32 {
    if style.size.is_finite() && style.size > 0.0 {
        style.size
    } else {
        0.01
    }
}

/// Characters a face need not have a glyph for: they draw nothing. U+FFFC stands for an inline
/// box or picture the app draws itself: it takes the style's own face, so that no fallback face
/// with other metrics makes the line taller than the box needs.
fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c as u32,
            0x00AD | 0x034F | 0x061C | 0x115F..=0x1160 | 0x17B4..=0x17B5
            | 0x180B..=0x180F | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F
            | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0 | 0xFFFC | 0xE0000..=0xE0FFF)
}

/// Whether a grapheme is drawn as a picture by default.
fn emoji_presentation(g: &str) -> bool {
    g.contains('\u{FE0F}')
        || g.chars().next().is_some_and(|c| {
            matches!(c as u32, 0x1F300..=0x1FAFF | 0x1F1E6..=0x1F1FF | 0x231A..=0x231B | 0x23E9..=0x23F3 | 0x2B50 | 0x2B55)
        })
}

/// Whether the face has a glyph for every visible character of `g`.
fn covers(fonts: &Fonts, face: u32, g: &str) -> bool {
    g.chars()
        .filter(|c| !invisible(*c))
        .all(|c| fonts.face(face).has(c))
}

/// The face for a grapheme: the first of the style's faces with a glyph for all of it, else a
/// fallback for its first visible character, else the style's own.
pub(crate) fn face_for(fonts: &mut Fonts, chain: &[u32], g: &str, style: &TextStyle) -> u32 {
    let emoji = emoji_presentation(g);
    if !emoji && let Some(&f) = chain.iter().find(|&&f| covers(fonts, f, g)) {
        return f;
    }
    let Some(first) = g.chars().find(|c| !invisible(*c)) else {
        return chain[0];
    };
    if emoji
        && let Some(f) = fonts.fallback(first, style.weight, style.italic, true)
        && covers(fonts, f, g)
    {
        return f;
    }
    if let Some(&f) = chain.iter().find(|&&f| covers(fonts, f, g)) {
        return f;
    }
    if let Some(&f) = chain.iter().find(|&&f| fonts.face(f).has(first)) {
        return f;
    }
    fonts
        .fallback(first, style.weight, style.italic, false)
        .unwrap_or(chain[0])
}

/// A stretch of text shaped as one.
struct Item {
    range: Range<usize>,
    font: u32,
    span: usize,
    level: u8,
    script: Script,
    /// One control character, which fonts have no glyph for.
    control: bool,
}

fn is_real(s: Script) -> bool {
    !matches!(s, Script::Common | Script::Inherited | Script::Unknown)
}

/// Shapes `text[range]` (one hard line) into clusters in logical order, appending the glyphs to
/// `store`.
pub(crate) fn shape_line(
    fonts: &mut Fonts,
    para: &Para,
    range: Range<usize>,
    store: &mut Vec<Glyph>,
) -> Vec<Cluster> {
    let mut items: Vec<Item> = Vec::new();
    let mut script_carry = Script::Common;
    let mut span = para.span_at(range.start).unwrap_or(0);
    for (rel, g) in para.text[range.clone()].grapheme_indices(true) {
        let at = range.start + rel;
        while para.spans.get(span).is_some_and(|s| s.end <= at) {
            span += 1;
        }
        let span_i = span.min(para.spans.len().saturating_sub(1));
        let style = para.style_of_span(span_i);
        let font = face_for(fonts, &para.chains[span_i], g, style);
        let level = para.level_at(at);
        let script = g
            .chars()
            .map(|c| c.script())
            .find(|s| is_real(*s))
            .unwrap_or(Script::Common);
        let carried = if is_real(script) {
            script_carry = script;
            script
        } else {
            script_carry
        };
        let control = g.starts_with(char::is_control);
        let joins = items.last().is_some_and(|i| {
            !control
                && !i.control
                && i.font == font
                && i.span == span_i
                && i.level == level
                && (!is_real(script) || !is_real(i.script) || i.script == script)
        });
        match items.last_mut() {
            Some(last) if joins => {
                last.range.end = at + g.len();
                if !is_real(last.script) {
                    last.script = carried;
                }
            }
            _ => items.push(Item {
                range: at..at + g.len(),
                font,
                span: span_i,
                level,
                script: carried,
                control,
            }),
        }
    }

    let mut clusters = Vec::new();
    for item in &items {
        shape_item(fonts, para, item, store, &mut clusters);
    }
    clusters
}

fn shape_item(
    fonts: &Fonts,
    para: &Para,
    item: &Item,
    store: &mut Vec<Glyph>,
    out: &mut Vec<Cluster>,
) {
    let style = para.style_of_span(item.span);
    let run = para
        .spans
        .get(item.span)
        .map_or(0, |s| s.run)
        .min(usize::from(u16::MAX)) as u16;
    let size = px(style);
    if item.control {
        // Drawn as a space is, and no wider than nothing: only a tab gets a width, on its line.
        let text = &para.text[item.range.clone()];
        let space = fonts.face(item.font).hb().glyph_index(' ');
        let at = store.len() as u32;
        store.push(Glyph {
            id: space.map_or(0, |g| g.0),
            advance: 0.0,
            dx: 0.0,
            dy: 0.0,
        });
        out.push(Cluster {
            byte: item.range.start as u32,
            end: item.range.end as u32,
            glyphs: (at, at + 1),
            advance: 0.0,
            level: item.level,
            font: item.font,
            size,
            run,
            space: text.chars().all(char::is_whitespace),
            tab: text == "\t",
        });
        return;
    }
    let chars: Vec<(u32, char)> = para.text[item.range.clone()]
        .char_indices()
        .map(|(rel, c)| ((item.range.start + rel) as u32, c))
        .collect();
    let first = out.len();
    shape_chars(
        fonts,
        style,
        ShapeSpec {
            font: item.font,
            level: item.level,
            script: item.script,
        },
        &chars,
        store,
        out,
    );
    for c in &mut out[first..] {
        c.run = run;
        c.size = size;
    }
    let item_end = item.range.end as u32;
    for k in first..out.len() {
        let end = out.get(k + 1).map_or(item_end, |n| n.byte);
        out[k].end = end;
        out[k].space = para.text[out[k].byte as usize..end as usize]
            .chars()
            .all(char::is_whitespace);
    }
}

/// Resolved face, bidi embedding level, and script for a shaped character run.
#[derive(Clone, Copy)]
pub(crate) struct ShapeSpec {
    pub(crate) font: u32,
    pub(crate) level: u8,
    pub(crate) script: Script,
}

/// Shapes `chars` (each with the byte it comes from) in one face, appending glyphs to `store`
/// and clusters, in logical order, to `out`. `end` and `space` of the clusters are left for the
/// caller.
pub(crate) fn shape_chars(
    fonts: &Fonts,
    style: &TextStyle,
    spec: ShapeSpec,
    chars: &[(u32, char)],
    store: &mut Vec<Glyph>,
    out: &mut Vec<Cluster>,
) {
    let ShapeSpec {
        font,
        level,
        script,
    } = spec;
    let size = px(style);
    let face = fonts.face(font);
    let scale = size / face.units_per_em();
    let rtl = level % 2 == 1;

    let mut buffer = rustybuzz::UnicodeBuffer::new();
    for &(byte, c) in chars {
        buffer.add(c, byte);
    }
    buffer.set_direction(if rtl {
        rustybuzz::Direction::RightToLeft
    } else {
        rustybuzz::Direction::LeftToRight
    });
    if is_real(script)
        && let Some(script) =
            rustybuzz::Script::from_iso15924_tag(Tag::from_bytes(&four(script.short_name())))
    {
        buffer.set_script(script);
    }
    buffer.guess_segment_properties();
    let spaced = style.letter_spacing.is_finite() && style.letter_spacing != 0.0;
    let mut features: Vec<rustybuzz::Feature> = Vec::new();
    for s in style.features.settings(spaced) {
        features.push(rustybuzz::Feature::new(
            Tag::from_bytes(&s.tag),
            s.value,
            ..,
        ));
    }
    let shaped = rustybuzz::shape(face.hb(), &features, buffer);
    let infos = shaped.glyph_infos();
    let positions = shaped.glyph_positions();

    // Glyphs with one cluster value are one cluster; HarfBuzz lists them left to right, so a
    // right-to-left run's clusters come out last first.
    let first = out.len();
    let mut i = 0;
    while i < infos.len() {
        let value = infos[i].cluster;
        let mut j = i;
        let mut advance = 0.0;
        let start = store.len() as u32;
        while j < infos.len() && infos[j].cluster == value {
            let p = &positions[j];
            let a = p.x_advance as f32 * scale;
            store.push(Glyph {
                id: infos[j].glyph_id as u16,
                advance: a,
                dx: p.x_offset as f32 * scale,
                dy: p.y_offset as f32 * scale,
            });
            advance += a;
            j += 1;
        }
        if spaced && let Some(last) = store.last_mut() {
            last.advance += style.letter_spacing;
            advance += style.letter_spacing;
        }
        out.push(Cluster {
            byte: value,
            end: value,
            glyphs: (start, store.len() as u32),
            advance,
            level,
            font,
            size,
            run: 0,
            space: false,
            tab: false,
        });
        i = j;
    }
    if rtl {
        out[first..].reverse();
    }
}

/// An ISO 15924 code as the four bytes of its tag.
fn four(code: &str) -> [u8; 4] {
    let mut tag = *b"DFLT";
    for (slot, b) in tag.iter_mut().zip(code.bytes()) {
        *slot = b;
    }
    tag
}
