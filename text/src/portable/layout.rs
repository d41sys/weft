//! Paragraph layout: lines broken by UAX #14 over shaped clusters, CSS-style line boxes,
//! bidirectional reordering, justification, alignment, truncation.

use std::ops::Range;

use weft_base::{TextAlign, TextWrap};

use super::fonts::Fonts;
use super::shape::{self, Bidi, Cluster, Glyph, Para, Span};
use crate::{FontKey, GlyphPos, LayoutOptions, LineInfo, TextLayout, TextRun, TextStyle};

/// Slack (px) before a line counts as wider than its container.
const EPS: f32 = 0.01;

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

/// CSS inline box of a font: its content area plus half-leading, with integer ascent and
/// descent like browsers use so baselines land on whole pixels.
fn line_box(fonts: &Fonts, face: u32, size: f32, line_height: Option<f32>) -> LineBox {
    let (a, d, l) = fonts.face(face).vertical(size);
    let (a, d, l) = (a.round(), d.round(), l.round());
    let height = line_height.unwrap_or(a + d + l);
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
            total += c.advance;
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
            total += c.advance;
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
    line.push(Cluster {
        byte: at,
        end: at,
        ..token
    });
    line
}

struct Layouter<'a, 'b> {
    fonts: &'a mut Fonts,
    para: Para<'b>,
    store: Vec<Glyph>,
}

pub(crate) fn layout(
    fonts: &mut Fonts,
    text: &str,
    runs: &[TextRun],
    opts: &LayoutOptions,
) -> TextLayout {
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
        bidi: Bidi::new(text, opts.direction),
    };
    let mut l = Layouter {
        fonts,
        para,
        store: Vec::new(),
    };
    l.run(opts)
}

impl Layouter<'_, '_> {
    /// Line box from the styles of the text on the line (also for an empty line).
    fn intrinsic_box(&self, start: usize, end: usize) -> LineBox {
        let p = &self.para;
        let mut bx = LineBox::default();
        let first = p.spans.partition_point(|s| s.end <= start);
        let mut any = false;
        for i in first..p.spans.len() {
            if p.spans[i].start >= end.max(start + 1) {
                break;
            }
            let style = p.style_of_span(i);
            bx = bx.max(line_box(
                self.fonts,
                p.chains[i][0],
                shape::px(style),
                style.line_height,
            ));
            any = true;
        }
        if !any {
            let i = p.span_at(start).unwrap_or(0).min(p.chains.len() - 1);
            let style = if p.spans.is_empty() {
                p.runs.first().map_or(&p.default_style, |r| &r.style)
            } else {
                p.style_of_span(i)
            };
            bx = line_box(
                self.fonts,
                p.chains[i][0],
                shape::px(style),
                style.line_height,
            );
        }
        bx
    }

    /// The "…" ending a line whose text ends at `end` (or starts at `start` when empty), in the
    /// face of the text before it.
    fn token(&mut self, start: usize, end: usize, level: u8) -> Cluster {
        let p = &self.para;
        let at = if end > start { end - 1 } else { start };
        let span = p.span_at(at).unwrap_or(0).min(p.chains.len() - 1);
        let style = p.style_of_span(span).clone();
        let chain = p.chains[span].clone();
        let run = p.spans.get(span).map_or(0, |s| s.run) as u16;
        let font = shape::face_for(self.fonts, &chain, "\u{2026}", &style);
        let mut out = Vec::new();
        shape::shape_chars(
            self.fonts,
            &style,
            font,
            level & !1,
            unicode_script::Script::Common,
            &[(end as u32, '\u{2026}')],
            &mut self.store,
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
        });
        token.run = run;
        token
    }

    fn run(&mut self, opts: &LayoutOptions) -> TextLayout {
        let text = self.para.text;
        let mw = opts.max_width.map(|w| w.max(0.0));
        let (pieces, truncated) = self.build_pieces(opts, mw);

        let mut lines: Vec<LineInfo> = Vec::with_capacity(pieces.len());
        let mut glyphs: Vec<GlyphPos> = Vec::new();
        let mut y = 0.0f32;
        for piece in &pieces {
            let first = glyphs.len();
            let mut bx = self.intrinsic_box(piece.range.start, piece.range.end);
            for c in &piece.clusters {
                let span = self.para.span_at(c.byte as usize).unwrap_or(0);
                if !self.para.spans.is_empty()
                    && self.para.style_of_span(span).line_height.is_none()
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
            lines,
            glyphs,
            text_len: text.len(),
            truncated,
        }
    }

    fn build_pieces(&mut self, opts: &LayoutOptions, mw: Option<f32>) -> (Vec<Piece>, bool) {
        let text = self.para.text;
        let mut hard: Vec<Range<usize>> = Vec::new();
        let mut s = 0;
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                let e = if i > s && text.as_bytes()[i - 1] == b'\r' {
                    i - 1
                } else {
                    i
                };
                hard.push(s..e);
                s = i + 1;
            }
        }
        hard.push(s..text.len());

        let limit = opts.max_lines.map(|m| m.max(1) as usize);
        let wrapping = mw.is_some() && opts.wrap != TextWrap::None;
        let mut pieces: Vec<Piece> = Vec::new();
        let mut truncated = false;

        'outer: for (hi, hr) in hard.iter().enumerate() {
            let (hs, he) = (hr.start, hr.end);
            let clusters = shape::shape_line(self.fonts, &self.para, hs..he, &mut self.store);
            let mut opps = opportunities(&text[hs..he]);
            // A run that is kept whole is not broken inside, only at its edges.
            for r in self.para.runs.iter().filter(|r| r.style.no_break) {
                for at in r.range.start + 1..r.range.end {
                    if at > hs && at <= he {
                        opps[at - hs] = false;
                    }
                }
            }
            let breaker = Breaker {
                opps: &opps,
                base: hs,
                mode: opts.wrap,
            };
            let base_level = self.para.base_level(hs);
            let n = clusters.len();
            let mut pos = 0;
            loop {
                let end = if pos >= n {
                    n
                } else if wrapping {
                    let width = mw.unwrap_or(0.0);
                    breaker.end(&clusters, pos, width, opts.wrap != TextWrap::WordsOnly)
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
                let more = !last_in_hard || hi + 1 < hard.len();
                let line = clusters[pos.min(n)..end].to_vec();
                let mut piece = Piece {
                    range: start_b..end_b,
                    width: visible_width(&line),
                    clusters: line,
                    justify: None,
                    base_level,
                };

                if limit.is_some_and(|l| pieces.len() + 1 >= l) && more {
                    truncated = true;
                    if opts.ellipsis {
                        let rest = &clusters[pos.min(n)..];
                        let kept = mw.map(|m| (m - opts.end_reserve).max(0.0));
                        self.ellipsize_tail(&mut piece, he, kept, wrapping, rest);
                    }
                    pieces.push(piece);
                    break 'outer;
                }
                if opts.ellipsis && mw.is_some_and(|m| piece.width > m + EPS) {
                    let token = self.token(piece.range.start, piece.range.end, base_level);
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
        for &i in &order {
            let c = &cl[i];
            for g in &self.store[c.glyphs.0 as usize..c.glyphs.1 as usize] {
                out.push(GlyphPos {
                    font: FontKey(c.font),
                    size: c.size,
                    id: g.id,
                    x: pen + g.dx,
                    y: -g.dy,
                    advance: g.advance,
                    cluster: c.byte,
                    run: c.run,
                });
                pen += g.advance;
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
