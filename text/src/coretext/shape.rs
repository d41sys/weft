//! Paragraph layout: attributed string, `CTTypesetter` line breaking, glyph
//! extraction, CSS-style line boxes, alignment, truncation.

use std::ptr::{self, NonNull};

use objc2_core_foundation::*;
use objc2_core_text::*;
use weft_base::{Direction, Size, TextAlign, TextWrap};

use super::cf;
use super::fonts::Fonts;
use crate::cache::ShapeCache;
use crate::{FontKey, GlyphPos, LayoutOptions, LineInfo, TextLayout, TextRun, TextStyle};

/// Slack (px) before a line counts as wider than its container.
const EPS: f64 = 0.01;

/// A style run as a UTF-16 range of the attributed string.
struct Span {
    start: usize,
    end: usize,
    /// Index into the caller's `runs` (0 when the caller passed none).
    run: usize,
}

/// One visual line before glyph extraction.
struct Piece {
    /// `None` for an empty line.
    line: Option<CFRetained<CTLine>>,
    /// UTF-16 range the line represents (a truncated line spans the dropped text too).
    start: usize,
    end: usize,
    /// Offset added to the line's CoreText string indices to get paragraph indices.
    base: usize,
    /// Width without trailing whitespace.
    width: f64,
}

/// Distances from the baseline to the line box top and bottom.
#[derive(Clone, Copy, Default)]
struct LineBox {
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
    attr: CFRetained<CFMutableAttributedString>,
    ts: Option<CFRetained<CTTypesetter>>,
    hard: Vec<(usize, usize)>,
}

// SAFETY: `Prepared` owns its retained CoreText/CoreFoundation objects and is only accessed
// via `&mut Engine` (never shared across threads concurrently).
unsafe impl Send for Prepared {}

struct Shaper<'a> {
    fonts: &'a mut Fonts,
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
    let paragraph = match direction {
        Direction::Auto => None,
        d => {
            let value = if d == Direction::Rtl {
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
            Some(unsafe { CTParagraphStyle::new(&setting, 1) })
        }
    };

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
    let mut span_fonts = Vec::with_capacity(spans.len().max(1));
    for span in &spans {
        let style = runs.get(span.run).map_or(&default_style, |r| &r.style);
        let font = fonts.resolve(style);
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
        // SAFETY: `span.start..span.end` is within `0..=n16`, matching `attr`'s UTF-16 length.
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
        span_fonts.push(font);
    }
    if span_fonts.is_empty() {
        let style = runs.first().map_or(&default_style, |r| &r.style);
        span_fonts.push(fonts.resolve(style));
    }

    // SAFETY: `attr` is a valid retained `CFAttributedString` with non-zero length.
    let ts = (n16 > 0).then(|| unsafe { CTTypesetter::with_attributed_string(attr.as_ref()) });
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
    Prepared {
        text16,
        byte_of,
        spans,
        span_fonts,
        attr,
        ts,
        hard,
    }
}

pub(crate) fn layout(
    fonts: &mut Fonts,
    cache: &mut ShapeCache<Prepared>,
    text: &str,
    runs: &[TextRun],
    opts: &LayoutOptions,
) -> TextLayout {
    let prep = cache.get_or_insert_with(text, runs, opts.direction, || {
        prepare(fonts, text, runs, opts.direction)
    });
    let mut shaper = Shaper {
        fonts,
        runs,
        default_style: TextStyle::default(),
        prep,
        memo: Vec::new(),
        ids: Vec::new(),
        positions: Vec::new(),
        advances: Vec::new(),
        indices: Vec::new(),
    };
    shaper.run(text, opts)
}

impl Shaper<'_> {
    fn run(&mut self, text: &str, opts: &LayoutOptions) -> TextLayout {
        let mw = opts
            .max_width
            .filter(|w| w.is_finite())
            .map(|w| f64::from(w.max(0.0)));
        let (pieces, truncated) = self.build_pieces(opts, mw);

        let mut lines: Vec<LineInfo> = Vec::with_capacity(pieces.len());
        let mut glyphs: Vec<GlyphPos> = Vec::new();
        let mut y = 0.0f32;
        for piece in &pieces {
            let first = glyphs.len();
            let mut bx = self.intrinsic_box(piece.start, piece.end);
            if let Some(line) = &piece.line {
                self.collect(line, piece, &mut glyphs, &mut bx);
            }
            let baseline = y + bx.above;
            for g in &mut glyphs[first..] {
                g.y += baseline;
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
        let mut bx = LineBox::default();
        let first = self.prep.spans.partition_point(|s| s.end <= start);
        let mut any = false;
        for i in first..self.prep.spans.len() {
            if self.prep.spans[i].start >= end.max(start + 1) {
                break;
            }
            bx = bx.max(line_box(
                &self.prep.span_fonts[i],
                self.style_of_span(i).line_height,
            ));
            any = true;
        }
        if !any {
            let i = self
                .span_at(start)
                .unwrap_or(0)
                .min(self.prep.span_fonts.len() - 1);
            let lh = if self.prep.spans.is_empty() {
                self.runs.first().and_then(|r| r.style.line_height)
            } else {
                self.style_of_span(i).line_height
            };
            bx = line_box(&self.prep.span_fonts[i], lh);
        }
        bx
    }

    fn make_line(&self, start: usize, end: usize) -> CFRetained<CTLine> {
        let ts = self
            .prep
            .ts
            .as_ref()
            .expect("typesetter for non-empty text");
        // SAFETY: `start..end` is a valid UTF-16 range within the typesetter's attributed string.
        unsafe {
            ts.line(CFRange {
                location: start as CFIndex,
                length: (end - start) as CFIndex,
            })
        }
    }

    /// Where the line starting at `pos` ends, never past `he` and never splitting a surrogate pair.
    fn break_at(&self, pos: usize, he: usize, width: f64, by_cluster: bool) -> usize {
        let ts = self
            .prep
            .ts
            .as_ref()
            .expect("typesetter for non-empty text");
        // SAFETY: `pos` is a valid UTF-16 index within the typesetter's string.
        let n = unsafe {
            if by_cluster {
                ts.suggest_cluster_break(pos as CFIndex, width)
            } else {
                ts.suggest_line_break(pos as CFIndex, width)
            }
        };
        let mut end = (pos + n.max(1) as usize).min(he);
        if end < he && (0xDC00..0xE000).contains(&self.prep.text16[end]) {
            end += 1;
        }
        end
    }

    /// Where the word that starts at `pos` ends, with the spaces after it. A run of CJK
    /// characters is a word per character, as those scripts break between any two.
    fn word_end(&self, pos: usize, he: usize) -> usize {
        let t = &self.prep.text16;
        let wide = |u: u16| matches!(u, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF);
        let space = |u: u16| matches!(u, 0x20 | 0x09 | 0xA0 | 0x2000..=0x200A | 0x3000);
        let mut i = pos;
        if i < he && wide(t[i]) {
            i += 1;
        } else {
            while i < he && !space(t[i]) && !wide(t[i]) {
                i += 1;
            }
        }
        while i < he && space(t[i]) {
            i += 1;
        }
        i.max((pos + 1).min(he))
    }

    /// The most whole words from `pos` that fit `width`, one at least, even when it does not.
    fn words_to_fit(&self, pos: usize, he: usize, width: f64) -> usize {
        let mut end = self.word_end(pos, he);
        while end < he {
            let next = self.word_end(end, he);
            if visible_width(&self.make_line(pos, next)) > width + EPS {
                break;
            }
            end = next;
        }
        end
    }

    fn token_string(&self, start: usize, end: usize) -> CFRetained<CFAttributedString> {
        let at = if end > start { end - 1 } else { start };
        let font = &self.prep.span_fonts[self
            .span_at(at)
            .unwrap_or(0)
            .min(self.prep.span_fonts.len() - 1)];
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

    fn build_pieces(&mut self, opts: &LayoutOptions, mw: Option<f64>) -> (Vec<Piece>, bool) {
        let hard = &self.prep.hard;
        let limit = opts.max_lines.map(|m| m.max(1) as usize);
        let wrapping = mw.is_some() && opts.wrap != TextWrap::None;
        let by_cluster = opts.wrap == TextWrap::Anywhere;
        let mut pieces: Vec<Piece> = Vec::with_capacity(hard.len());
        let mut truncated = false;

        'outer: for (hi, &(hs, he)) in hard.iter().enumerate() {
            let mut pos = hs;
            loop {
                let mut end = he;
                let mut line = None;
                if pos < he {
                    if wrapping {
                        let width = mw.unwrap_or(0.0);
                        end = if opts.wrap == TextWrap::WordsOnly {
                            self.words_to_fit(pos, he, width)
                        } else {
                            self.break_at(pos, he, width, by_cluster)
                        };
                        let mut l = self.make_line(pos, end);
                        if !by_cluster
                            && opts.wrap != TextWrap::WordsOnly
                            && end - pos > 1
                            && visible_width(&l) > width + EPS
                        {
                            let narrower = self.break_at(pos, he, width, true);
                            if narrower > pos && narrower < end {
                                end = narrower;
                                l = self.make_line(pos, end);
                            }
                        }
                        line = Some(l);
                    } else {
                        line = Some(self.make_line(pos, he));
                    }
                }
                let last_in_hard = end >= he;
                let more = !last_in_hard || hi + 1 < hard.len();
                let mut piece = Piece {
                    line,
                    start: pos,
                    end,
                    base: 0,
                    width: 0.0,
                };
                piece.width = piece.line.as_deref().map_or(0.0, visible_width);

                if limit.is_some_and(|l| pieces.len() + 1 >= l) && more {
                    truncated = true;
                    if opts.ellipsis {
                        let end_reserve = if opts.end_reserve.is_finite() {
                            opts.end_reserve.max(0.0)
                        } else {
                            0.0
                        };
                        let kept = mw.map(|m| (m - f64::from(end_reserve)).max(0.0));
                        self.ellipsize_tail(&mut piece, he, kept, wrapping);
                    }
                    pieces.push(piece);
                    break 'outer;
                }
                if opts.ellipsis && mw.is_some_and(|m| piece.width > m + EPS) {
                    let tok = self.token_line(piece.start, piece.end);
                    // SAFETY: `l` and `tok` are valid retained `CTLine` objects.
                    let cut = piece.line.as_deref().and_then(|l| unsafe {
                        l.truncated_line(mw.unwrap_or(0.0), CTLineTruncationType::End, Some(&tok))
                    });
                    if let Some(cut) = cut {
                        piece.width = visible_width(&cut);
                        piece.line = Some(cut);
                        truncated = true;
                    }
                } else if opts.align == TextAlign::Justify && !last_in_hard && wrapping {
                    // SAFETY: `l` is a valid retained `CTLine`.
                    let justified = piece
                        .line
                        .as_deref()
                        .and_then(|l| unsafe { l.justified_line(1.0, mw.unwrap_or(0.0)) });
                    if let Some(j) = justified {
                        piece.width = visible_width(&j);
                        piece.line = Some(j);
                    }
                }
                pieces.push(piece);
                if last_in_hard {
                    break;
                }
                pos = end;
            }
        }
        (pieces, truncated)
    }

    /// Ends the last kept line with "…" when more text follows it (`max_lines`).
    /// `he` is the end of the hard line the piece belongs to.
    fn ellipsize_tail(&mut self, piece: &mut Piece, he: usize, mw: Option<f64>, wrapping: bool) {
        let tok = self.token_line(piece.start, piece.end);
        if piece.end < he && wrapping {
            // The rest of the hard line did not fit: cut it at the container width.
            let rest = self.make_line(piece.start, he);
            // SAFETY: `rest` and `tok` are valid retained `CTLine` objects.
            let cut = unsafe {
                rest.truncated_line(mw.unwrap_or(0.0), CTLineTruncationType::End, Some(&tok))
            };
            piece.width = visible_width(cut.as_deref().unwrap_or(&rest));
            piece.line = Some(cut.unwrap_or(rest));
            piece.end = he;
            piece.base = 0;
            return;
        }
        // The line is complete; text hidden below it still needs the mark, so append it.
        if piece.start == piece.end {
            piece.width = visible_width(&tok);
            piece.line = Some(tok);
            piece.base = piece.end;
            return;
        }
        let len = (piece.end - piece.start) as CFIndex;
        // SAFETY: `piece.start..piece.end` is within `self.prep.attr`'s UTF-16 range.
        let sub = unsafe {
            CFAttributedString::with_substring(
                None,
                Some(self.prep.attr.as_ref()),
                CFRange {
                    location: piece.start as CFIndex,
                    length: len,
                },
            )
        };
        let combined = sub
            .and_then(|s| CFMutableAttributedString::new_copy(None, 0, Some(&s)))
            .map(|m| {
                let token = self.token_string(piece.start, piece.end);
                // SAFETY: `len` is the exact length of `m`, so inserting `token` at `(len, 0)` is
                // in bounds and produces a valid attributed string for `CTLine`.
                unsafe {
                    CFMutableAttributedString::replace_attributed_string(
                        Some(&m),
                        CFRange {
                            location: len,
                            length: 0,
                        },
                        Some(&token),
                    );
                    CTLine::with_attributed_string(m.as_ref())
                }
            });
        if let Some(line) = combined
            && mw.is_none_or(|m| visible_width(&line) <= m + EPS)
        {
            piece.width = visible_width(&line);
            piece.line = Some(line);
            piece.base = piece.start;
            return;
        }
        if let (Some(full), Some(m)) = (piece.line.as_deref(), mw)
            && let Some(cut) =
                // SAFETY: `full` and `tok` are valid retained `CTLine` objects.
                unsafe { full.truncated_line(m, CTLineTruncationType::End, Some(&tok)) }
        {
            piece.width = visible_width(&cut);
            piece.line = Some(cut);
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

    /// Appends the glyphs of `line` (x from the line start, y from the baseline, up positive
    /// flipped to down) and widens `bx` by fonts the line fell back to.
    fn collect(&mut self, line: &CTLine, piece: &Piece, out: &mut Vec<GlyphPos>, bx: &mut LineBox) {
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
            let first = (piece.base + self.indices[0].max(0) as usize).min(n16.saturating_sub(1));
            let first_span = self
                .span_at(first)
                .unwrap_or(0)
                .min(self.prep.span_fonts.len() - 1);
            // SAFETY: `kCTFontAttributeName` is an immutable CoreText framework static.
            let font = attrs
                .get(unsafe { kCTFontAttributeName })
                .and_then(|v| v.downcast::<CTFont>().ok())
                .unwrap_or_else(|| self.prep.span_fonts[first_span].clone());
            if !self.prep.spans.is_empty()
                && valid_line_height(self.style_of_span(first_span).line_height).is_none()
            {
                *bx = bx.max(line_box(&font, None));
            }
            let key = self.key_of(&font);
            // SAFETY: `font` is a valid retained `CTFont`.
            let size = unsafe { font.size() } as f32;
            out.reserve(n);
            for i in 0..n {
                let idx = (piece.base + self.indices[i].max(0) as usize).min(n16);
                let run_index = if single_span {
                    only_run
                } else {
                    self.span_at(idx.min(n16.saturating_sub(1)))
                        .map_or(0, |s| self.prep.spans[s].run)
                };
                out.push(GlyphPos {
                    font: key,
                    size,
                    id: self.ids[i],
                    x: self.positions[i].x as f32,
                    y: -self.positions[i].y as f32,
                    advance: self.advances[i].width as f32,
                    cluster: self.prep.byte_of[idx],
                    run: run_index.min(u16::MAX as usize) as u16,
                });
            }
        }
    }
}

/// Line width without trailing whitespace (which hangs past the edge).
fn visible_width(line: &CTLine) -> f64 {
    // SAFETY: `line` is a valid retained `CTLine`; null out-pointers ask CoreText to skip them.
    let total =
        unsafe { line.typographic_bounds(ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) };
    // SAFETY: `line` is a valid retained `CTLine`.
    (total - unsafe { line.trailing_whitespace_width() }).max(0.0)
}
