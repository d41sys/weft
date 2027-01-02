//! Paragraph layout: lines broken by UAX #14 over shaped clusters, CSS-style line boxes,
//! bidirectional reordering, justification, alignment, truncation.

use std::ops::Range;
use std::sync::Arc;

use weft_base::{Direction, TextAlign, TextWrap};

use super::fonts::Fonts;
use super::shape::{self, Bidi, Cluster, Glyph, Para, Span};
use crate::cache::ShapeCache;
use crate::{FontKey, GlyphPos, LayoutOptions, LineInfo, TextLayout, TextRun, TextStyle};

/// Slack (px) before a line counts as wider than its container.
const EPS: f32 = 0.01;

/// A tab ends at the next of the places this far apart (px) on its line, as with CoreText.
const TAB: f32 = 28.0;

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

/// CSS inline box of a font: its content area plus half-leading, with integer ascent and
/// descent like browsers use so baselines land on whole pixels.
fn line_box(fonts: &Fonts, face: u32, size: f32, line_height: Option<f32>) -> LineBox {
    let (a, d, l) = fonts.face(face).vertical(size);
    let (a, d, l) = (a.round(), d.round(), l.round());
    let height = valid_line_height(line_height).unwrap_or(a + d + l);
    let above = a + ((height - (a + d)) / 2.0).floor();
    LineBox {
        above,
        below: height - above,
    }
}

/// One visual line before its glyphs are placed.
struct Piece {
    /// The bytes of the paragraph the line stands for (a truncated line spans the dropped
    /// text too).
    range: Range<usize>,
    clusters: Vec<Cluster>,
    /// Without trailing white space.
    width: f32,
    /// The width to stretch the spaces to.
    justify: Option<f32>,
    base_level: u8,
    /// The span "…" is in the style of, when it is the last cluster.
    mark: Option<usize>,
}

/// How wide `c` is where it starts `x` from the start of its line.
fn advance(c: &Cluster, x: f32) -> f32 {
    if c.tab {
        (((x + EPS) / TAB).floor() + 1.0) * TAB - x
    } else {
        c.advance
    }
}

/// Gives the tabs of a line the width they have on it.
fn set_tabs(line: &mut [Cluster]) {
    let mut x = 0.0;
    for c in line {
        c.advance = advance(c, x);
        x += c.advance;
    }
}

/// The width of `clusters` without the white space that hangs past the end.
fn visible_width(clusters: &[Cluster]) -> f32 {
    let end = clusters.iter().rposition(|c| !c.space).map_or(0, |i| i + 1);
    clusters[..end].iter().map(|c| c.advance).sum()
}

/// Spans of the runs: contiguous, a gap absorbed into the next run and a tail into the last.
fn spans_of(text: &str, runs: &[TextRun]) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::with_capacity(runs.len().max(1));
    let mut cursor = 0;
    for (i, r) in runs.iter().enumerate() {
        let mut end = r.range.end.min(text.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        if end > cursor {
            spans.push(Span {
                start: cursor,
                end,
                run: i,
            });
            cursor = end;
        }
    }
    if cursor < text.len() {
        match spans.last_mut() {
            Some(last) => last.end = text.len(),
            None => spans.push(Span {
                start: 0,
                end: text.len(),
                run: 0,
            }),
        }
    }
    spans
}

/// Break opportunities of `line` as flags by byte offset: a break may come before that byte.
fn opportunities(line: &str) -> Vec<bool> {
    let mut flags = vec![false; line.len() + 1];
    for (at, _) in unicode_linebreak::linebreaks(line) {
        flags[at] = true;
    }
    flags
}

struct Breaker<'a> {
    /// Opportunities by byte offset from the start of the hard line.
    opps: &'a [bool],
    base: usize,
    mode: TextWrap,
}

impl Breaker<'_> {
    fn allowed(&self, c: &Cluster) -> bool {
        self.mode == TextWrap::Anywhere || self.opps[c.end as usize - self.base]
    }

    /// Where the line that starts at cluster `from` ends: at the last opportunity that fits
    /// `width`, else (unless the mode keeps words whole) between any two clusters.
    fn end(&self, clusters: &[Cluster], from: usize, width: f32, by_cluster: bool) -> usize {
        let n = clusters.len();
        let mut total = 0.0;
        let mut visible = 0.0;
        let mut last = None;
        for i in from..n {
            let c = &clusters[i];
            total += advance(c, total);
            if !c.space {
                visible = total;
            }
            if visible > width + EPS {
                if let Some(end) = last {
                    return end;
                }
                if by_cluster {
                    return i.max(from + 1);
                }
                // A word wider than the line stays whole.
                return (i + 1..n)
                    .find(|&k| self.allowed(&clusters[k - 1]))
                    .unwrap_or(n);
            }
            if i + 1 < n && self.allowed(c) {
                last = Some(i + 1);
            }
        }
        n
    }
}

/// `clusters` cut to leave room for `token`, which ends the line. The token is placed at the
/// byte where the text was cut.
fn truncate(clusters: &[Cluster], token: Cluster, width: Option<f32>) -> Vec<Cluster> {
    let mut keep = clusters.len();
    if let Some(w) = width {
        let mut total = 0.0;
        let mut fit = 0;
        let mut visible = 0.0;
        for (i, c) in clusters.iter().enumerate() {
            total += advance(c, total);
            if !c.space {
                visible = total;
            }
            if visible + token.advance > w + EPS {
                break;
            }
            fit = i + 1;
        }
        keep = fit;
    }
    // No white space between the text and the mark.
    while keep > 0 && clusters[keep - 1].space {
        keep -= 1;
    }
    let at = clusters
        .get(keep)
        .map_or(clusters.last().map_or(token.byte, |c| c.end), |c| c.byte);
    let mut line = clusters[..keep].to_vec();
    set_tabs(&mut line);
    line.push(Cluster {
        byte: at,
        end: at,
        ..token
    });
    line
}

/// One hard line after HarfBuzz shaping and UAX #14 break analysis (width-independent).
struct PreparedLine {
    range: Range<usize>,
    clusters: Vec<Cluster>,
    opps: Vec<bool>,
    base_level: u8,
}

/// Width-independent shaped portable paragraph cached in Tier-1 `ShapeCache`.
pub(crate) struct PreparedPortable {
    spans: Vec<Span>,
    chains: Vec<Arc<Vec<u32>>>,
    store: Vec<Glyph>,
    hard: Vec<PreparedLine>,
}

impl PreparedPortable {
    fn span_at(&self, byte: usize) -> Option<usize> {
        let i = self.spans.partition_point(|s| s.end <= byte);
        if i < self.spans.len() {
            Some(i)
        } else {
            self.spans.len().checked_sub(1)
        }
    }
}

fn prepare(
    fonts: &mut Fonts,
    text: &str,
    runs: &[TextRun],
    direction: Direction,
) -> PreparedPortable {
    let spans = spans_of(text, runs);
    let default_style = TextStyle::default();
    let mut chains = Vec::with_capacity(spans.len().max(1));
    for span in &spans {
        let style = runs.get(span.run).map_or(&default_style, |r| &r.style);
        chains.push(fonts.resolve(style));
    }
    if chains.is_empty() {
        let style = runs.first().map_or(&default_style, |r| &r.style);
        chains.push(fonts.resolve(style));
    }
    let para = Para {
        text,
        runs,
        default_style,
        spans,
        chains,
        bidi: Bidi::new(text, direction),
    };
    let mut hard_ranges: Vec<Range<usize>> = Vec::new();
    let mut s = 0;
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            let e = if i > s && text.as_bytes()[i - 1] == b'\r' {
                i - 1
            } else {
                i
            };
            hard_ranges.push(s..e);
            s = i + 1;
        }
    }
    hard_ranges.push(s..text.len());

    let mut store = Vec::new();
    let mut hard = Vec::with_capacity(hard_ranges.len());
    for hr in hard_ranges {
        let (hs, he) = (hr.start, hr.end);
        let clusters = shape::shape_line(fonts, &para, hs..he, &mut store);
        let mut opps = opportunities(&text[hs..he]);
        // A run that is kept whole is not broken inside, only at its edges.
        for r in para.runs.iter().filter(|r| r.style.no_break) {
            let lo = r.range.start.saturating_add(1).max(hs.saturating_add(1));
            let hi = r.range.end.min(he.saturating_add(1));
            for at in lo..hi {
                opps[at - hs] = false;
            }
        }
        let base_level = para.base_level(hs);
        hard.push(PreparedLine {
            range: hs..he,
            clusters,
            opps,
            base_level,
        });
    }
    PreparedPortable {
        spans: para.spans,
        chains: para.chains,
        store,
        hard,
    }
}

struct Layouter<'a, 'b> {
    fonts: &'a mut Fonts,
    prep: &'a PreparedPortable,
    text: &'b str,
    runs: &'b [TextRun],
    default_style: TextStyle,
    /// Additional glyphs produced only during truncation (e.g. ellipsis token).
    extra_store: Vec<Glyph>,
}

pub(crate) fn layout(
    fonts: &mut Fonts,
    cache: &mut ShapeCache<PreparedPortable>,
    key: u64,
    text: &str,
    runs: &[TextRun],
    opts: &LayoutOptions,
) -> TextLayout {
    if let Some(prep) = cache.get(key, text, runs, opts.direction) {
        return lay_out(fonts, prep, text, runs, opts);
    }
    let prep = prepare(fonts, text, runs, opts.direction);
    let prep = cache.insert(key, text, runs, opts.direction, prep);
    lay_out(fonts, prep, text, runs, opts)
}

fn lay_out(
    fonts: &mut Fonts,
    prep: &PreparedPortable,
    text: &str,
    runs: &[TextRun],
    opts: &LayoutOptions,
) -> TextLayout {
    let mut l = Layouter {
        fonts,
        prep,
        text,
        runs,
        default_style: TextStyle::default(),
        extra_store: Vec::new(),
    };
    l.run(opts)
}

impl Layouter<'_, '_> {
    fn style_of_span(&self, span: usize) -> &TextStyle {
        self.runs
            .get(self.prep.spans[span].run)
            .map_or(&self.default_style, |r| &r.style)
    }

    /// The line box of the style of span `i`, or of the text with no spans.
    fn span_box(&self, i: usize) -> LineBox {
        let p = self.prep;
        let style = if p.spans.is_empty() {
            self.runs.first().map_or(&self.default_style, |r| &r.style)
        } else {
            self.style_of_span(i)
        };
        line_box(
            self.fonts,
            p.chains[i][0],
            shape::px(style),
            style.line_height,
        )
    }

    /// Line box from the styles of the text on the line (also for empty line).
    fn intrinsic_box(&self, start: usize, end: usize) -> LineBox {
        let p = self.prep;
        let first = p.spans.partition_point(|s| s.end <= start);
        let on_line = p.spans[first..]
            .iter()
            .take_while(|s| s.start < end.max(start + 1))
            .count();
        if on_line == 0 {
            return self.span_box(p.span_at(start).unwrap_or(0).min(p.chains.len() - 1));
        }
        (first..first + on_line).fold(LineBox::default(), |bx, i| bx.max(self.span_box(i)))
    }

    /// The span whose style "…" has after the text in `start..end`.
    fn token_span(&self, start: usize, end: usize) -> usize {
        let p = self.prep;
        let at = if end > start { end - 1 } else { start };
        p.span_at(at).unwrap_or(0).min(p.chains.len() - 1)
    }

    /// The "…" ending a line whose text ends at `end` (or starts at `start` when empty), in the
    /// face of the text before it. It is of the paragraph, whose `level` it has: it stands where
    /// the paragraph's text goes on.
    fn token(&mut self, start: usize, end: usize, level: u8) -> Cluster {
        let p = self.prep;
        let span = self.token_span(start, end);
        let style = if p.spans.is_empty() {
            self.runs
                .first()
                .map_or(&self.default_style, |r| &r.style)
                .clone()
        } else {
            self.style_of_span(span).clone()
        };
        let chain = p.chains[span].clone();
        let run = p.spans.get(span).map_or(0, |s| s.run) as u16;
        let font = shape::face_for(self.fonts, &chain, "\u{2026}", &style);
        let base_idx = self.prep.store.len() as u32;
        let mut out = Vec::new();
        shape::shape_chars(
            self.fonts,
            &style,
            shape::ShapeSpec {
                font,
                level,
                script: unicode_script::Script::Common,
            },
            &[(end as u32, '\u{2026}')],
            &mut self.extra_store,
            &mut out,
        );
        let mut token = out.pop().unwrap_or(Cluster {
            byte: end as u32,
            end: end as u32,
            glyphs: (0, 0),
            advance: 0.0,
            level,
            font,
            size: shape::px(&style),
            run,
            space: false,
            tab: false,
        });
        token.glyphs = (token.glyphs.0 + base_idx, token.glyphs.1 + base_idx);
        token.run = run;
        token
    }

    fn run(&mut self, opts: &LayoutOptions) -> TextLayout {
        let text = self.text;
        let mw = opts.max_width.filter(|w| w.is_finite()).map(|w| w.max(0.0));
        let (pieces, truncated) = self.build_pieces(opts, mw);

        let mut lines: Vec<LineInfo> = Vec::with_capacity(pieces.len());
        let mut glyphs: Vec<GlyphPos> = Vec::new();
        let mut y = 0.0f32;
        for piece in &pieces {
            let first = glyphs.len();
            let (start, end) = (piece.range.start, piece.range.end);
            let mut bx = match piece.mark {
                // The text the mark stands for is not seen, and gives the line no height. The
                // mark is where that text starts.
                Some(mark) => {
                    let end = piece.clusters.last().map_or(start, |c| c.byte as usize);
                    self.intrinsic_box(start, end).max(self.span_box(mark))
                }
                None => self.intrinsic_box(start, end),
            };
            for c in &piece.clusters {
                let span = self.prep.span_at(c.byte as usize).unwrap_or(0);
                if !self.prep.spans.is_empty()
                    && valid_line_height(self.style_of_span(span).line_height).is_none()
                {
                    bx = bx.max(line_box(self.fonts, c.font, c.size, None));
                }
            }
            self.place(piece, &mut glyphs);
            let baseline = y + bx.above;
            for g in &mut glyphs[first..] {
                g.y += baseline;
            }
            let height = bx.above + bx.below;
            lines.push(LineInfo {
                range: piece.range.clone(),
                y,
                height,
                baseline,
                x: 0.0,
                width: piece.justify.unwrap_or(piece.width),
                rtl: piece.base_level % 2 == 1,
                glyphs: first..glyphs.len(),
            });
            y += height;
        }

        let widest = lines.iter().map(|l| l.width).fold(0.0f32, f32::max);
        crate::align::align_lines(&mut lines, &mut glyphs, widest, mw.map(f64::from), opts);

        TextLayout {
            size: weft_base::Size::new(widest, y),
            em: crate::em_of(&glyphs),
            fits: 0.0,
            lines,
            glyphs,
            text_len: text.len(),
            truncated,
        }
    }

    fn build_pieces(&mut self, opts: &LayoutOptions, mw: Option<f32>) -> (Vec<Piece>, bool) {
        let limit = opts.max_lines.map(|m| m.max(1) as usize);
        let wrapping = mw.is_some() && opts.wrap != TextWrap::None;
        let hard_len = self.prep.hard.len();
        let mut pieces: Vec<Piece> = Vec::with_capacity(hard_len);
        let mut truncated = false;

        'outer: for hi in 0..hard_len {
            let line_prep = &self.prep.hard[hi];
            let (hs, he) = (line_prep.range.start, line_prep.range.end);
            let clusters = &line_prep.clusters;
            let breaker = Breaker {
                opps: &line_prep.opps,
                base: hs,
                mode: opts.wrap,
            };
            let base_level = line_prep.base_level;
            let n = clusters.len();
            let mut pos = 0;
            loop {
                let end = if pos >= n {
                    n
                } else if wrapping {
                    let width = mw.unwrap_or(0.0);
                    breaker.end(clusters, pos, width, opts.wrap != TextWrap::WordsOnly)
                } else {
                    n
                };
                let start_b = if pos == 0 {
                    hs
                } else {
                    clusters[pos].byte as usize
                };
                let end_b = if end >= n {
                    he
                } else {
                    clusters[end].byte as usize
                };
                let last_in_hard = end >= n;
                let more = !last_in_hard || hi + 1 < hard_len;
                let mut line = clusters[pos.min(n)..end].to_vec();
                set_tabs(&mut line);
                let mut piece = Piece {
                    range: start_b..end_b,
                    width: visible_width(&line),
                    clusters: line,
                    justify: None,
                    base_level,
                    mark: None,
                };

                if limit.is_some_and(|l| pieces.len() + 1 >= l) && more {
                    truncated = true;
                    if opts.ellipsis {
                        let rest = &clusters[pos.min(n)..];
                        let end_reserve = if opts.end_reserve.is_finite() {
                            opts.end_reserve.max(0.0)
                        } else {
                            0.0
                        };
                        let kept = mw.map(|m| (m - end_reserve).max(0.0));
                        self.ellipsize_tail(&mut piece, he, kept, wrapping, rest);
                    }
                    pieces.push(piece);
                    break 'outer;
                }
                if opts.ellipsis && mw.is_some_and(|m| piece.width > m + EPS) {
                    let token = self.token(piece.range.start, piece.range.end, base_level);
                    piece.mark = Some(self.token_span(piece.range.start, piece.range.end));
                    piece.clusters = truncate(&piece.clusters, token, mw);
                    piece.width = visible_width(&piece.clusters);
                    truncated = true;
                } else if opts.align == TextAlign::Justify && !last_in_hard && wrapping {
                    let inner = piece.clusters.iter().position(|c| !c.space).and_then(|a| {
                        let b = piece.clusters.iter().rposition(|c| !c.space)?;
                        Some(piece.clusters[a..=b].iter().any(|c| c.space))
                    });
                    if inner == Some(true) && mw.is_some_and(|m| m > piece.width) {
                        piece.justify = mw;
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

    /// Ends the last kept line with "…" when more text follows it (`max_lines`). `he` is the end
    /// of the hard line the piece belongs to and `rest` its clusters from the piece's start.
    fn ellipsize_tail(
        &mut self,
        piece: &mut Piece,
        he: usize,
        mw: Option<f32>,
        wrapping: bool,
        rest: &[Cluster],
    ) {
        let token = self.token(piece.range.start, piece.range.end, piece.base_level);
        piece.mark = Some(self.token_span(piece.range.start, piece.range.end));
        let source: &[Cluster] = if piece.range.end < he && wrapping {
            // The rest of the hard line did not fit: cut it at the container width.
            piece.range.end = he;
            rest
        } else {
            &piece.clusters
        };
        let line = truncate(source, token, mw);
        piece.clusters = line;
        piece.width = visible_width(&piece.clusters);
    }

    /// Puts the glyphs of the line on the baseline, left to right in visual order.
    fn place(&self, piece: &Piece, out: &mut Vec<GlyphPos>) {
        let cl = &piece.clusters;
        // White space at the end of the line takes the paragraph's direction.
        let trailing = cl.iter().rev().take_while(|c| c.space).count();
        let levels: Vec<u8> = cl
            .iter()
            .enumerate()
            .map(|(i, c)| {
                if i >= cl.len() - trailing {
                    piece.base_level
                } else {
                    c.level
                }
            })
            .collect();
        let order = reorder(&levels);

        let mut extra = 0.0;
        let mut first_text = None;
        let mut last_text = None;
        if let Some(target) = piece.justify {
            first_text = cl.iter().position(|c| !c.space);
            last_text = cl.iter().rposition(|c| !c.space);
            let gaps = match (first_text, last_text) {
                (Some(a), Some(b)) => cl[a..=b].iter().filter(|c| c.space).count(),
                _ => 0,
            };
            if gaps > 0 && target > piece.width {
                extra = (target - piece.width) / gaps as f32;
            }
        }

        let hang: f32 = cl[cl.len() - trailing..].iter().map(|c| c.advance).sum();
        let mut pen = if piece.base_level % 2 == 1 {
            -hang
        } else {
            0.0
        };
        let base = self.prep.store.len();
        for &i in &order {
            let c = &cl[i];
            let (g0, g1) = (c.glyphs.0 as usize, c.glyphs.1 as usize);
            let slice = if g1 <= base {
                &self.prep.store[g0..g1]
            } else {
                &self.extra_store[g0 - base..g1 - base]
            };
            for g in slice {
                // A tab has one glyph.
                let advance = if c.tab { c.advance } else { g.advance };
                out.push(GlyphPos {
                    font: FontKey(c.font),
                    size: c.size,
                    id: g.id,
                    x: pen + g.dx,
                    y: -g.dy,
                    advance,
                    cluster: c.byte,
                    run: c.run,
                });
                pen += advance;
            }
            if extra > 0.0
                && c.space
                && matches!((first_text, last_text), (Some(a), Some(b)) if i > a && i < b)
            {
                pen += extra;
            }
        }
    }
}

/// Visual order of logical positions with these embedding levels (UAX #9, rule L2).
fn reorder(levels: &[u8]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..levels.len()).collect();
    let Some(&max) = levels.iter().max() else {
        return order;
    };
    let Some(min_odd) = levels.iter().copied().filter(|l| l % 2 == 1).min() else {
        return order;
    };
    for level in (min_odd..=max).rev() {
        let mut i = 0;
        while i < order.len() {
            if levels[order[i]] >= level {
                let mut j = i;
                while j < order.len() && levels[order[j]] >= level {
                    j += 1;
                }
                order[i..j].reverse();
                i = j;
            } else {
                i += 1;
            }
        }
    }
    order
}
