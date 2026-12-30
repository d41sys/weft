//! Caret, selection and hit-testing over a finished `TextLayout`, from glyph
//! clusters and advances.

use std::ops::Range;

use weft_base::{Point, Rect};

use crate::{GlyphPos, LineInfo, TextLayout};

/// Ascent and descent of a run's content area as fractions of its font size
/// (typical of system and text faces); used where only the glyph size is known.
const CONTENT_ASCENT_EM: f32 = 0.95;
const CONTENT_DESCENT_EM: f32 = 0.24;

/// Width of a selected line break, as a fraction of the line height.
const NEWLINE_SELECTION: f32 = 0.25;

/// A caret position: the byte offset and its horizontal place on the line.
#[derive(Clone, Copy)]
struct Stop {
    offset: usize,
    x: f32,
}

fn line_glyphs<'a>(layout: &'a TextLayout, line: &LineInfo) -> &'a [GlyphPos] {
    layout.glyphs.get(line.glyphs.clone()).unwrap_or(&[])
}

/// Whether each glyph (in visual order) belongs to a right-to-left run. Inside a run the
/// clusters that sit side by side are next to each other in the text too: they count up from
/// the left in a left-to-right run and down in a right-to-left one. Where one run ends and
/// another begins the clusters jump, and that jump says nothing of the glyph at either side of
/// it: the last letter of an English word before an Arabic one has a falling neighbour but is
/// not right to left. A glyph with no neighbour that is next to it in the text (a run of one)
/// goes by whether the clusters around it fall, or by `line_rtl` when the line has only one
/// cluster.
fn glyph_direction(glyphs: &[GlyphPos], line_rtl: bool) -> Vec<bool> {
    let mut ranked: Vec<u32> = glyphs.iter().map(|g| g.cluster).collect();
    ranked.sort_unstable();
    ranked.dedup();
    let rank = |c: u32| ranked.partition_point(|&k| k < c);
    (0..glyphs.len())
        .map(|i| {
            let c = glyphs[i].cluster;
            let before = glyphs[..i].iter().rev().find(|g| g.cluster != c);
            let after = glyphs[i + 1..].iter().find(|g| g.cluster != c);
            if before.is_none() && after.is_none() {
                return line_rtl;
            }
            let r = rank(c);
            let (mut up, mut down) = (false, false);
            if let Some(b) = before {
                let rb = rank(b.cluster);
                up |= rb + 1 == r;
                down |= rb == r + 1;
            }
            if let Some(a) = after {
                let ra = rank(a.cluster);
                up |= ra == r + 1;
                down |= ra + 1 == r;
            }
            match (up, down) {
                (true, false) => false,
                (false, true) => true,
                _ => before.is_some_and(|g| g.cluster > c) || after.is_some_and(|g| c > g.cluster),
            }
        })
        .collect()
}

/// Caret stops of a line in logical order: one per glyph cluster, plus the line end.
fn stops(layout: &TextLayout, line: &LineInfo) -> Vec<Stop> {
    let glyphs = line_glyphs(layout, line);
    if glyphs.is_empty() {
        let mut s = vec![Stop {
            offset: line.range.start,
            x: line.x,
        }];
        if line.range.end > line.range.start {
            s.push(Stop {
                offset: line.range.end,
                x: line.x,
            });
        }
        return s;
    }
    let rtl = glyph_direction(glyphs, line.rtl);
    let mut order: Vec<usize> = (0..glyphs.len()).collect();
    order.sort_by_key(|&i| glyphs[i].cluster);

    let leading = |i: usize| {
        if rtl[i] {
            glyphs[i].x + glyphs[i].advance
        } else {
            glyphs[i].x
        }
    };
    let trailing = |i: usize| {
        if rtl[i] {
            glyphs[i].x
        } else {
            glyphs[i].x + glyphs[i].advance
        }
    };

    let mut out: Vec<Stop> = Vec::with_capacity(glyphs.len() + 1);
    for &i in &order {
        let offset = glyphs[i].cluster as usize;
        let x = leading(i);
        match out.last_mut() {
            Some(last) if last.offset == offset => {
                if (rtl[i] && x > last.x) || (!rtl[i] && x < last.x) {
                    last.x = x;
                }
            }
            _ => out.push(Stop { offset, x }),
        }
    }
    let last_cluster = glyphs[*order.last().expect("non-empty")].cluster;
    let tail: Vec<usize> = order
        .iter()
        .rev()
        .take_while(|&&i| glyphs[i].cluster == last_cluster)
        .copied()
        .collect();
    let end_x = if rtl[tail[0]] {
        tail.iter()
            .map(|&i| trailing(i))
            .fold(f32::INFINITY, f32::min)
    } else {
        tail.iter()
            .map(|&i| trailing(i))
            .fold(f32::NEG_INFINITY, f32::max)
    };
    let end = line.range.end.max(last_cluster as usize);
    match out.last_mut() {
        Some(last) if last.offset == end => last.x = end_x,
        _ => out.push(Stop {
            offset: end,
            x: end_x,
        }),
    }
    out
}

fn x_at(stops: &[Stop], offset: usize) -> f32 {
    stops
        .iter()
        .rev()
        .find(|s| s.offset <= offset)
        .or(stops.first())
        .map_or(0.0, |s| s.x)
}

fn clamp_line(layout: &TextLayout, line: usize) -> usize {
    line.min(layout.lines.len().saturating_sub(1))
}

pub(crate) fn line_of(layout: &TextLayout, offset: usize) -> usize {
    layout
        .lines
        .partition_point(|l| l.range.start <= offset)
        .saturating_sub(1)
}

/// Where a click at `x` is when it is on a letter: before the letter or after it, whichever
/// edge of it is nearer, as the letter is drawn. The edge a letter starts at is its left one in
/// a left-to-right run and its right one in a right-to-left run, so the left half of an Arabic
/// letter is after it. This is what a click on the first or last letter of a run of the other
/// direction needs: the place before it (or after it) in the text is on the far side of the run
/// in the line, and the places the line's stops name (one for each offset) are the other ones.
/// `None` when `x` is on no letter (the line's margin, a gap).
fn offset_on_letter(layout: &TextLayout, line: &LineInfo, x: f32) -> Option<usize> {
    let glyphs = line_glyphs(layout, line);
    if glyphs.is_empty() {
        return None;
    }
    let rtl = glyph_direction(glyphs, line.rtl);
    let mut order: Vec<usize> = (0..glyphs.len()).collect();
    order.sort_by_key(|&i| glyphs[i].cluster);
    // The letters in the order of the text: where each starts in it, the box it fills, and
    // whether it runs right to left.
    let mut letters: Vec<(usize, f32, f32, bool)> = Vec::new();
    for &i in &order {
        let g = &glyphs[i];
        let (l, r) = (g.x.min(g.x + g.advance), g.x.max(g.x + g.advance));
        match letters.last_mut() {
            Some(last) if last.0 == g.cluster as usize => {
                last.1 = last.1.min(l);
                last.2 = last.2.max(r);
                last.3 |= rtl[i];
            }
            _ => letters.push((g.cluster as usize, l, r, rtl[i])),
        }
    }
    let end = line.range.end.max(letters.last()?.0);
    let k = letters
        .iter()
        .position(|&(_, l, r, _)| r > l && x >= l && x <= r)?;
    let (offset, l, r, back) = letters[k];
    let after = letters.get(k + 1).map_or(end, |n| n.0);
    let left_half = x < (l + r) / 2.0;
    Some(if left_half != back { offset } else { after })
}

/// Where a click is that is left of every letter of the line or right of all of them: the edge
/// of the paragraph on that side, which is its start or its end by the paragraph's direction
/// (the letters next to the edge may run the other way).
fn offset_past_letters(layout: &TextLayout, line: &LineInfo, x: f32) -> Option<usize> {
    let glyphs = line_glyphs(layout, line);
    if glyphs.is_empty() {
        return None;
    }
    let boxes = |g: &GlyphPos| (g.x.min(g.x + g.advance), g.x.max(g.x + g.advance));
    let left = glyphs
        .iter()
        .map(|g| boxes(g).0)
        .fold(f32::INFINITY, f32::min);
    let right = glyphs
        .iter()
        .map(|g| boxes(g).1)
        .fold(f32::NEG_INFINITY, f32::max);
    let last = glyphs.iter().map(|g| g.cluster as usize).max()?;
    let (start, end) = (line.range.start, line.range.end.max(last));
    if x < left {
        Some(if line.rtl { end } else { start })
    } else if x > right {
        Some(if line.rtl { start } else { end })
    } else {
        None
    }
}

pub(crate) fn offset_at(layout: &TextLayout, line: usize, x: f32) -> usize {
    let Some(info) = layout.lines.get(clamp_line(layout, line)) else {
        return 0;
    };
    if let Some(offset) = offset_on_letter(layout, info, x) {
        return offset;
    }
    if let Some(offset) = offset_past_letters(layout, info, x) {
        return offset;
    }
    let mut best: Option<(f32, usize)> = None;
    for s in stops(layout, info) {
        let d = (s.x - x).abs();
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, s.offset));
        }
    }
    best.map_or(info.range.start, |b| b.1)
}

pub(crate) fn hit_test(layout: &TextLayout, p: Point) -> usize {
    if layout.lines.is_empty() {
        return 0;
    }
    let line = layout
        .lines
        .iter()
        .position(|l| p.y < l.y + l.height)
        .unwrap_or(layout.lines.len() - 1);
    offset_at(layout, line, p.x)
}

/// The caret stops of a line in logical order: the byte offset and horizontal place of each
/// cluster's start, then of the line's end.
pub(crate) fn caret_stops(layout: &TextLayout, line: usize) -> Vec<(usize, f32)> {
    layout
        .lines
        .get(line)
        .map(|l| {
            stops(layout, l)
                .into_iter()
                .map(|s| (s.offset, s.x))
                .collect()
        })
        .unwrap_or_default()
}

/// The line's stops from left to right on the screen; stops at the same place keep the order
/// the paragraph reads them in.
fn visual_order(stops: &[Stop], rtl: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..stops.len()).collect();
    order.sort_by(|&a, &b| {
        stops[a]
            .x
            .total_cmp(&stops[b].x)
            .then(if rtl { b.cmp(&a) } else { a.cmp(&b) })
    });
    order
}

pub(crate) fn move_visual(layout: &TextLayout, offset: usize, right: bool) -> Option<usize> {
    let li = line_of(layout, offset);
    let line = layout.lines.get(li)?;
    let s = stops(layout, line);
    let at = s.iter().rposition(|st| st.offset <= offset).unwrap_or(0);
    let order = visual_order(&s, line.rtl);
    let p = order.iter().position(|&i| i == at)?;
    // The next place that is not where the caret is: the two sides of a change of direction
    // can be one place on the screen, and a key that moves nothing seen is no move.
    let mut next = if right { p + 1 } else { p.wrapping_sub(1) };
    while let Some(&i) = order.get(next) {
        if (s[i].x - s[at].x).abs() > 0.01 {
            return Some(s[i].offset);
        }
        next = if right {
            next + 1
        } else {
            next.wrapping_sub(1)
        };
    }
    // At the end of the line on that side: on to the line the paragraph reads next in that
    // direction (rightwards is forwards in a left-to-right paragraph, backwards in the other).
    let forwards = right != line.rtl;
    if forwards {
        let next = layout.lines.get(li + 1)?;
        let t = stops(layout, next);
        // A line that wrapped starts where this one ends: the place after its first letter.
        Some(
            t.iter()
                .map(|st| st.offset)
                .find(|&o| o > offset)
                .unwrap_or(next.range.start),
        )
    } else {
        let prev = layout.lines.get(li.checked_sub(1)?)?;
        let t = stops(layout, prev);
        t.iter().rev().map(|st| st.offset).find(|&o| o < offset)
    }
}

pub(crate) fn caret_rect(layout: &TextLayout, offset: usize) -> Rect {
    let Some(line) = layout.lines.get(line_of(layout, offset)) else {
        return Rect::new(0.0, 0.0, 1.0, 0.0);
    };
    Rect::new(x_at(&stops(layout, line), offset), line.y, 1.0, line.height)
}

pub(crate) fn selection_rects(layout: &TextLayout, range: Range<usize>) -> Vec<Rect> {
    let mut rects = Vec::new();
    if range.start >= range.end {
        return rects;
    }
    for (i, line) in layout.lines.iter().enumerate() {
        let lo = range.start.max(line.range.start);
        let hi = range.end.min(line.range.end);
        if lo > hi {
            continue;
        }
        let hard_break = layout
            .lines
            .get(i + 1)
            .is_some_and(|n| n.range.start > line.range.end);
        let covers_break =
            hard_break && range.end > line.range.end && range.start <= line.range.end;
        if lo == hi && !covers_break {
            continue;
        }
        let s = stops(layout, line);
        let glyphs = line_glyphs(layout, line);
        if line.rtl || glyph_direction(glyphs, line.rtl).iter().any(|&r| r) {
            // Right-to-left letters make a range of the text several pieces of the line:
            // the covered letters, side by side where they touch.
            let mut clusters: Vec<usize> = glyphs.iter().map(|g| g.cluster as usize).collect();
            clusters.sort_unstable();
            clusters.dedup();
            let mut spans: Vec<(f32, f32)> = glyphs
                .iter()
                .filter(|g| {
                    let c_start = g.cluster as usize;
                    let idx = clusters.partition_point(|&c| c < c_start);
                    let c_end = clusters
                        .get(idx + 1)
                        .copied()
                        .unwrap_or(line.range.end)
                        .max(c_start);
                    c_start < hi && c_end > lo
                })
                .map(|g| (g.x.min(g.x + g.advance), g.x.max(g.x + g.advance)))
                .collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f32, f32)> = Vec::new();
            for (l, r) in spans {
                match merged.last_mut() {
                    Some(last) if l <= last.1 + 0.5 => last.1 = last.1.max(r),
                    _ => merged.push((l, r)),
                }
            }
            if merged.is_empty() {
                let x = x_at(&s, lo);
                merged.push((x, x));
            }
            if covers_break {
                // The line break is at the end of the paragraph's reading order.
                let extra = line.height * NEWLINE_SELECTION;
                if line.rtl {
                    merged[0].0 -= extra;
                } else if let Some(last) = merged.last_mut() {
                    last.1 += extra;
                }
            }
            rects.extend(
                merged
                    .into_iter()
                    .map(|(l, r)| Rect::new(l, line.y, r - l, line.height)),
            );
            continue;
        }
        let (a, b) = (x_at(&s, lo), x_at(&s, hi));
        let mut w = (b - a).abs();
        if covers_break {
            w += line.height * NEWLINE_SELECTION;
        }
        rects.push(Rect::new(a.min(b), line.y, w, line.height));
    }
    rects
}

pub(crate) fn run_rects(layout: &TextLayout, run: u16) -> Vec<Rect> {
    let mut rects = Vec::new();
    for line in &layout.lines {
        let mut span: Option<(f32, f32, f32)> = None;
        for g in line_glyphs(layout, line).iter().filter(|g| g.run == run) {
            let (l, r) = (g.x.min(g.x + g.advance), g.x.max(g.x + g.advance));
            span = Some(match span {
                None => (l, r, g.size),
                Some((sl, sr, ss)) => (sl.min(l), sr.max(r), ss.max(g.size)),
            });
        }
        if let Some((l, r, size)) = span {
            let top = line.baseline - size * CONTENT_ASCENT_EM;
            let bottom = line.baseline + size * CONTENT_DESCENT_EM;
            rects.push(Rect::new(l, top, r - l, bottom - top));
        }
    }
    rects
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use weft_base::{Direction, Point, Size, TextAlign};

    use crate::{
        FontKey, FontSystem, GlyphPos, LayoutOptions, LineInfo, TextLayout, TextRun, TextStyle,
    };

    fn lay(text: &str, direction: Direction) -> Arc<TextLayout> {
        let mut fonts = FontSystem::new();
        let runs = [TextRun {
            range: 0..text.len(),
            style: TextStyle {
                size: 16.0,
                ..TextStyle::default()
            },
        }];
        let opts = LayoutOptions {
            direction,
            align: TextAlign::Start,
            ..LayoutOptions::default()
        };
        fonts.layout(text, &runs, &opts)
    }

    fn glyph(cluster: u32, x: f32, advance: f32) -> GlyphPos {
        GlyphPos {
            font: FontKey(0),
            size: 16.0,
            id: 1,
            x,
            y: 16.0,
            advance,
            cluster,
            run: 0,
        }
    }

    fn single_line_layout(
        range: std::ops::Range<usize>,
        rtl: bool,
        glyphs: Vec<GlyphPos>,
    ) -> TextLayout {
        let width = glyphs
            .iter()
            .map(|g| g.x + g.advance)
            .fold(0.0_f32, f32::max);
        let text_len = range.end;
        let line = LineInfo {
            range,
            y: 0.0,
            height: 20.0,
            baseline: 16.0,
            rtl,
            x: glyphs
                .iter()
                .map(|g| g.x)
                .fold(f32::INFINITY, f32::min)
                .min(width),
            width,
            glyphs: 0..glyphs.len(),
        };
        TextLayout {
            size: Size::new(width, 20.0),
            em: 16.0,
            fits: 0.0,
            lines: vec![line],
            glyphs,
            text_len,
            truncated: false,
        }
    }

    #[test]
    fn bidi_boundary_ltr_glyphs_keep_monotonic_stops_and_selection() {
        // "\u{5D0}\u{5D1} ab": RTL paragraph with trailing LTR word "ab" at bytes 5..7.
        let text = "\u{5D0}\u{5D1} ab";
        let layout = lay(text, Direction::Auto);
        assert!(layout.lines[0].rtl);
        let stops = layout.caret_stops(0);
        let x_of = |off: usize| {
            stops
                .iter()
                .find(|(o, _)| *o == off)
                .unwrap_or_else(|| panic!("missing stop {off} in {stops:?}"))
                .1
        };

        // Inside the LTR word "ab" (bytes 5, 6, 7), stops advance monotonically left-to-right.
        assert!(
            x_of(5) < x_of(6) && x_of(6) < x_of(7),
            "LTR boundary stops inverted: {stops:?}"
        );
        // Inside the RTL word (bytes 0, 2, 4), stops advance monotonically right-to-left.
        assert!(
            x_of(0) > x_of(2) && x_of(2) > x_of(4),
            "RTL stops inverted: {stops:?}"
        );

        // Walking visually right from the leftmost stop never steps left.
        let mut at = stops.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        let mut last_x = x_of(at);
        let mut steps = 0;
        while let Some(next) = layout.move_visual(at, true) {
            let x = x_of(next);
            assert!(
                x >= last_x - 0.01,
                "{at} -> {next} stepped left ({last_x} -> {x}) in {stops:?}"
            );
            last_x = x;
            at = next;
            steps += 1;
            assert!(steps < 16);
        }

        // Mixed line "ab \u{5D0}\u{5D1} cd" keeps both LTR boundary runs monotonic under LTR and RTL base directions.
        let mixed = "ab \u{5D0}\u{5D1} cd";
        let ltr = lay(mixed, Direction::Ltr);
        let s = ltr.caret_stops(0);
        let x = |off: usize| s.iter().find(|(o, _)| *o == off).unwrap().1;
        assert!(x(0) < x(1) && x(1) < x(2), "Ltr 'ab' stops: {s:?}");
        assert!(x(3) > x(5), "Ltr Hebrew stops: {s:?}");
        assert!(x(8) < x(9) && x(9) < x(10), "Ltr 'cd' stops: {s:?}");

        let rtl = lay(mixed, Direction::Rtl);
        let s = rtl.caret_stops(0);
        let x = |off: usize| s.iter().find(|(o, _)| *o == off).unwrap().1;
        // Under RTL base direction, space at byte 2 is RTL (left of 'a'), while 'a' (0) and 'b' (1)
        // form an LTR run on the right and 'c' (8), 'd' (9), end (10) form an LTR run on the left.
        assert!(x(0) < x(1), "Rtl 'ab' stops: {s:?}");
        assert!(x(3) > x(5), "Rtl Hebrew stops: {s:?}");
        assert!(x(8) < x(9) && x(9) < x(10), "Rtl 'cd' stops: {s:?}");

        let ab_rects = layout.selection_rects(5..7);
        assert_eq!(ab_rects.len(), 1);
        assert!(ab_rects[0].w > 0.0);

        // RTL paragraph with trailing ", hello world 123" (matching gallery/scripts/engine-rtl.weft):
        // '3' (last byte) is LTR, so End sits right of '3', ArrowLeft steps to '3', and
        // ArrowRight crosses into the RTL space between ',' and 'h'.
        let rtl_field = "مرحبا بالعالم, hello world 123";
        let layout = lay(rtl_field, Direction::Auto);
        assert!(layout.lines[0].rtl);
        let s = layout.caret_stops(0);
        let x = |off: usize| s.iter().find(|(o, _)| *o == off).unwrap().1;
        let end = rtl_field.len();
        let before_3 = end - 1;
        let before_2 = end - 2;
        let space_before_latin = rtl_field.find(", ").unwrap() + 1;
        assert!(
            x(before_2) < x(before_3) && x(before_3) < x(end) && x(end) < x(space_before_latin),
            "trailing LTR boundary stops: {s:?}"
        );
        assert_eq!(layout.move_visual(end, false), Some(before_3));
        assert_eq!(layout.move_visual(before_3, true), Some(end));
        assert_eq!(layout.move_visual(end, true), Some(space_before_latin));
        assert_eq!(layout.move_visual(space_before_latin, false), Some(end));
    }

    #[test]
    fn single_cluster_rtl_line_has_rtl_stops_hit_test_and_move_visual() {
        // Real single Hebrew and Arabic letters under Auto direction.
        for text in ["\u{5D0}", "\u{627}", "\u{644}\u{627}"] {
            let layout = lay(text, Direction::Auto);
            assert!(layout.lines[0].rtl, "{text:?} should be RTL");
            let stops = layout.caret_stops(0);
            assert!(stops.len() >= 2, "{text:?}: {stops:?}");
            let start_x = stops.first().unwrap().1;
            let end_x = stops.last().unwrap().1;
            assert!(
                start_x > end_x,
                "{text:?} start stop should be right of end stop: {stops:?}"
            );
            assert!(
                layout.move_visual(0, false).is_some(),
                "{text:?} move_visual(0, false) must not be trapped"
            );
            assert_eq!(layout.move_visual(0, true), None);
        }

        // Synthetic single-glyph RTL ligature (e.g. Lam-Alef 0..4 as one glyph).
        let rtl_lig = single_line_layout(0..4, true, vec![glyph(0, 10.0, 20.0)]);
        assert_eq!(rtl_lig.caret_stops(0), vec![(0, 30.0), (4, 10.0)]);
        assert_eq!(rtl_lig.move_visual(0, false), Some(4));
        assert_eq!(rtl_lig.move_visual(4, true), Some(0));
        assert_eq!(rtl_lig.move_visual(0, true), None);
        assert_eq!(rtl_lig.move_visual(4, false), None);
        assert_eq!(rtl_lig.offset_at(0, 12.0), 4);
        assert_eq!(rtl_lig.offset_at(0, 28.0), 0);
        assert_eq!(rtl_lig.hit_test(Point::new(12.0, 5.0)), 4);
        assert_eq!(rtl_lig.hit_test(Point::new(28.0, 5.0)), 0);

        // Single-glyph LTR line remains LTR.
        let ltr_one = single_line_layout(0..1, false, vec![glyph(0, 10.0, 20.0)]);
        assert_eq!(ltr_one.caret_stops(0), vec![(0, 10.0), (1, 30.0)]);
        assert_eq!(ltr_one.move_visual(0, true), Some(1));
        assert_eq!(ltr_one.offset_at(0, 12.0), 0);
        assert_eq!(ltr_one.offset_at(0, 28.0), 1);
    }

    #[test]
    fn malformed_line_glyph_ranges_never_panic() {
        #[allow(clippy::reversed_empty_ranges)]
        let layout = TextLayout {
            size: Size::new(100.0, 80.0),
            em: 16.0,
            fits: 0.0,
            lines: vec![
                LineInfo {
                    range: 0..2,
                    y: 0.0,
                    height: 20.0,
                    baseline: 16.0,
                    rtl: false,
                    x: 0.0,
                    width: 20.0,
                    glyphs: 0..10, // end out of bounds
                },
                LineInfo {
                    range: 3..5,
                    y: 20.0,
                    height: 20.0,
                    baseline: 36.0,
                    rtl: true,
                    x: 0.0,
                    width: 20.0,
                    glyphs: 5..8, // start and end out of bounds
                },
                LineInfo {
                    range: 6..8,
                    y: 40.0,
                    height: 20.0,
                    baseline: 56.0,
                    rtl: false,
                    x: 0.0,
                    width: 20.0,
                    glyphs: 1..0, // inverted range
                },
                LineInfo {
                    range: 9..11,
                    y: 60.0,
                    height: 20.0,
                    baseline: 76.0,
                    rtl: true,
                    x: 0.0,
                    width: 20.0,
                    glyphs: 10..2, // inverted and out of bounds
                },
            ],
            glyphs: vec![glyph(0, 0.0, 10.0)],
            text_len: 11,
            truncated: false,
        };

        for line in 0..layout.lines.len() {
            let _ = layout.caret_stops(line);
            let _ = layout.offset_at(line, 5.0);
        }
        for off in 0..=layout.text_len {
            let _ = layout.caret_rect(off);
            let _ = layout.move_visual(off, true);
            let _ = layout.move_visual(off, false);
        }
        for y in [5.0, 25.0, 45.0, 65.0] {
            let _ = layout.hit_test(Point::new(5.0, y));
        }
        let _ = layout.selection_rects(0..11);
        let _ = layout.run_rects(0);
    }

    #[test]
    fn mid_cluster_rtl_selection_rects_cover_the_cluster() {
        // Synthetic single-cluster RTL ligature spanning bytes 0..4.
        let lig = single_line_layout(0..4, true, vec![glyph(0, 10.0, 20.0)]);
        for range in [2..4, 0..2, 1..3] {
            let rects = lig.selection_rects(range.clone());
            assert_eq!(rects.len(), 1, "range {range:?}: {rects:?}");
            assert_eq!(rects[0].x, 10.0);
            assert_eq!(rects[0].w, 20.0);
        }

        // Multi-cluster RTL line: cluster 0 (0..4) sits on the right (20..40), cluster 4 (4..6) on the left (0..20).
        let two = single_line_layout(0..6, true, vec![glyph(4, 0.0, 20.0), glyph(0, 20.0, 20.0)]);
        let first = two.selection_rects(2..4);
        assert_eq!(first.len(), 1);
        assert_eq!((first[0].x, first[0].w), (20.0, 20.0));

        let second = two.selection_rects(4..5);
        assert_eq!(second.len(), 1);
        assert_eq!((second[0].x, second[0].w), (0.0, 20.0));

        let both = two.selection_rects(2..5);
        assert_eq!(both.len(), 1);
        assert_eq!((both[0].x, both[0].w), (0.0, 40.0));

        // Selecting only a hard break after an RTL cluster must not expand into the cluster.
        let two_lines = TextLayout {
            size: Size::new(40.0, 40.0),
            em: 16.0,
            fits: 0.0,
            lines: vec![
                LineInfo {
                    range: 0..4,
                    y: 0.0,
                    height: 20.0,
                    baseline: 16.0,
                    rtl: true,
                    x: 10.0,
                    width: 20.0,
                    glyphs: 0..1,
                },
                LineInfo {
                    range: 5..7,
                    y: 20.0,
                    height: 20.0,
                    baseline: 36.0,
                    rtl: true,
                    x: 10.0,
                    width: 20.0,
                    glyphs: 1..2,
                },
            ],
            glyphs: vec![glyph(0, 10.0, 20.0), glyph(5, 10.0, 20.0)],
            text_len: 7,
            truncated: false,
        };
        let break_only = two_lines.selection_rects(4..5);
        assert_eq!(break_only.len(), 1);
        assert!(
            (break_only[0].w - 20.0 * super::NEWLINE_SELECTION).abs() < 0.01,
            "expected newline-only width, got {break_only:?}"
        );

        // Real engine check on Arabic Lam-Alef ("\u{644}\u{627}", 4 bytes).
        let shaped = lay("\u{644}\u{627}", Direction::Auto);
        let rects = shaped.selection_rects(2..4);
        assert!(!rects.is_empty());
        assert!(rects.iter().all(|r| r.w > 0.0), "{rects:?}");
    }
}
