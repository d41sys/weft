//! A text of many lines is laid out in pieces of some lines each, and the pieces are kept: a long
//! block of code that grows at its end (a reply that streams) lays out its last piece, not itself.

use std::ops::Range;
use std::sync::Arc;

use weft_base::{Direction, Size, TextAlign};

use crate::align::contains_rtl;
use crate::{LayoutOptions, LineInfo, TextLayout, TextRun};

/// How many lines a piece has.
const LINES: usize = 32;

/// The pieces of `text`, each without the newline it ends with, when it is long enough to have
/// some and its lines have nothing to do with each other: no line is counted, cut or placed by
/// the width of the others.
pub(crate) fn pieces(text: &str, opts: &LayoutOptions) -> Option<Vec<Range<usize>>> {
    if text.len() < 2 * LINES
        || opts.max_lines.is_some()
        || opts.ellipsis
        || opts.align != TextAlign::Start
        || opts.direction == Direction::Rtl
    {
        return None;
    }
    // Most texts are a paragraph: counted first, which is quicker than to look at each.
    if text.bytes().filter(|&b| b == b'\n').count() < LINES {
        return None;
    }
    let mut out = Vec::new();
    let mut start = 0;
    let ends = text.bytes().enumerate().filter(|&(_, b)| b == b'\n');
    for (end, _) in ends.skip(LINES - 1).step_by(LINES) {
        // An empty line at the end has no text to take its height from: it stays with the last piece.
        if end + 1 < text.len() {
            out.push(start..end);
            start = end + 1;
        }
    }
    if out.is_empty() || text.contains('\r') || contains_rtl(text) {
        return None;
    }
    out.push(start..text.len());
    Some(out)
}

/// The layout of a text from those of its `pieces`. `lay` lays one out with its own runs.
pub(crate) fn join(
    text: &str,
    runs: &[TextRun],
    pieces: Vec<Range<usize>>,
    mut lay: impl FnMut(&str, &[TextRun]) -> Arc<TextLayout>,
) -> TextLayout {
    let mut out = TextLayout {
        size: Size::new(0.0, 0.0),
        lines: Vec::new(),
        glyphs: Vec::with_capacity(text.len()),
        text_len: text.len(),
        truncated: false,
        em: 0.0,
        fits: f32::INFINITY,
    };
    let mut own: Vec<TextRun> = Vec::new();
    for piece in pieces {
        let first = runs.partition_point(|r| r.range.end <= piece.start);
        own.clear();
        own.extend(
            runs[first..]
                .iter()
                .take_while(|r| r.range.start < piece.end)
                .map(|r| TextRun {
                    range: r.range.start.max(piece.start) - piece.start
                        ..r.range.end.min(piece.end) - piece.start,
                    style: r.style.clone(),
                }),
        );
        let part = lay(&text[piece.clone()], &own);
        let (y, glyphs) = (out.size.h, out.glyphs.len());
        out.lines.extend(part.lines.iter().map(|l| LineInfo {
            range: l.range.start + piece.start..l.range.end + piece.start,
            y: l.y + y,
            baseline: l.baseline + y,
            glyphs: l.glyphs.start + glyphs..l.glyphs.end + glyphs,
            ..l.clone()
        }));
        out.glyphs
            .extend(part.glyphs.iter().map(|g| crate::GlyphPos {
                y: g.y + y,
                cluster: g.cluster + piece.start as u32,
                run: (usize::from(g.run) + first).min(usize::from(u16::MAX)) as u16,
                ..*g
            }));
        out.size.w = out.size.w.max(part.size.w);
        out.size.h += part.size.h;
        out.em = out.em.max(part.em);
        out.fits = out.fits.min(part.fits);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Backend as _;
    use crate::{FontSystem, TextStyle, TextWrap};

    /// Runs of changing size and weight over `text`, which do not end where its lines do.
    fn runs(text: &str) -> Vec<TextRun> {
        let mut cuts: Vec<usize> = (0..text.len())
            .step_by(37)
            .filter(|&i| text.is_char_boundary(i))
            .collect();
        cuts.push(text.len());
        cuts.windows(2)
            .enumerate()
            .map(|(i, w)| TextRun {
                range: w[0]..w[1],
                style: TextStyle {
                    size: [13.0, 13.0, 17.0][i % 3],
                    weight: [400, 700][i % 2],
                    line_height: [Some(20.0), None][(i / 40) % 2],
                    ..TextStyle::default()
                },
            })
            .collect()
    }

    fn code(lines: usize) -> String {
        (0..lines)
            .map(|i| match i % 7 {
                0 => String::new(),
                3 => format!("    \u{1ea4}n d\u{1eef} li\u{1ec7}u {i} \u{1f600}"),
                _ => format!("let value_{i} = compute(input, {i}).unwrap_or_default(); // {i}"),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_text_laid_out_in_pieces_is_as_one_laid_out_whole() {
        let mut texts: Vec<String> = [32, 33, 64, 65, 97, 150].map(code).into();
        texts.push(code(64) + "\n");
        texts.push(code(65) + "\n\n\n");
        texts.push("\n".repeat(100));
        for text in &texts {
            let runs = runs(text);
            for (max_width, wrap) in [
                (None, TextWrap::Word),
                (Some(180.0), TextWrap::Word),
                (Some(90.0), TextWrap::Anywhere),
                (Some(300.0), TextWrap::None),
            ] {
                let opts = LayoutOptions {
                    max_width,
                    wrap,
                    ..LayoutOptions::default()
                };
                let mut fonts = FontSystem::new();
                assert!(pieces(text, &opts).is_some() || text.lines().count() < 34);
                let whole = fonts.lock().engine.layout(text, &runs, &opts);
                assert_eq!(*fonts.layout(text, &runs, &opts), whole, "{max_width:?}");
            }
        }
    }

    #[test]
    fn a_text_whose_lines_depend_on_each_other_is_laid_out_whole() {
        let text = code(100);
        let plain = LayoutOptions::default();
        assert_eq!(pieces(&text, &plain).map(|p| p.len()), Some(4));
        for opts in [
            LayoutOptions {
                align: TextAlign::Center,
                ..plain.clone()
            },
            LayoutOptions {
                max_lines: Some(80),
                ..plain.clone()
            },
            LayoutOptions {
                ellipsis: true,
                ..plain.clone()
            },
            LayoutOptions {
                direction: Direction::Rtl,
                ..plain.clone()
            },
        ] {
            assert_eq!(pieces(&text, &opts), None);
        }
        assert_eq!(pieces(&(text.clone() + "\n\u{5e9}\u{5dc}"), &plain), None);
        assert_eq!(pieces(&text.replace('\n', "\r\n"), &plain), None);
        assert_eq!(pieces("one line", &plain), None);
    }
}
