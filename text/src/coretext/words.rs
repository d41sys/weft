//! Words that were shaped once. A line of letters and common marks is drawn as its words are, one
//! after the other: no letter changes for what is on the other side of a space, only the width of
//! the space may. So a line whose words are all known is put together from them, and CoreText is
//! asked only for the ones with a word it has not seen.

use std::collections::HashMap;
use std::ops::Range;

use foldhash::fast::RandomState;

use super::shape::{Drawn, LineBox};
use crate::cache::style_eq;
use crate::{GlyphPos, TextStyle};

/// Styles that words are kept in; the one not used for longest goes for another.
const STYLES: usize = 64;
/// How much is kept, in glyphs, a word taking `ENTRY` of them for itself.
const ROOM: usize = 1 << 17;
const ENTRY: usize = 4;
/// A longer word, in UTF-16 units, is not one that comes again.
const LONGEST: usize = 48;
/// Farther apart than this, a glyph is not where it was in another line.
const SAME: f64 = 1e-3;

const SPACE: u16 = 0x20;

/// A word, the spaces between two, or a letter of a number.
struct Part {
    /// The glyphs, their clusters from the start of the part.
    glyphs: Box<[(GlyphPos, f64)]>,
    /// As in `Drawn`: where the glyphs of a font end, and the box it needs.
    fonts: Box<[(usize, Option<LineBox>)]>,
    width: f64,
    used: u32,
}

type Parts = HashMap<Box<str>, Part, RandomState>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// By the word, with the space after it if there is one: a letter may stand closer to it.
    Word,
    /// By the spaces with the letters on their two sides.
    Gap,
    /// The first letter of a number, by it and the next.
    First,
    /// Another letter of a number, by it and the ones before and after.
    Figure,
}

/// Whether the numbers of a style are put together from their letters: they seldom come again as
/// a whole, and few fonts draw a figure for more than what is next to it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Figures {
    /// Not looked at yet, after so many numbers.
    Seen(u8),
    /// `PROBES` are being kept, to see if a figure is always drawn the same.
    Trying,
    Kept,
    Vary,
}

/// Numbers seen in a style before it is worth looking at its figures.
const NUMBERS: u8 = 32;
/// Figures in all the places of numbers of all lengths, for a font that groups them.
pub(super) const PROBES: [&str; 5] = [
    "1111111111111 111111111111 11111111111 0000 1111",
    "1234567890123 234567890123 34567890123 1234 12345",
    "0.1111111 11.11111 1,111,111.11 1111,1111 111.111",
    "12:34 1:23:45 11:11 00:00:00",
    "-12.34% +12.34% $12.34 $1,234.56 1,234.56 234.56%",
];

struct Style {
    style: TextStyle,
    used: u64,
    /// By `Kind`.
    parts: [Parts; 4],
    figures: Figures,
    /// The font draws a word differently from line to line: none is kept.
    varies: bool,
    /// How much of `ROOM` the parts take.
    taken: usize,
}

impl Style {
    fn drop_parts(&mut self, kinds: &[Kind]) {
        for kind in kinds {
            self.parts[*kind as usize].clear();
        }
        self.count();
    }

    fn count(&mut self) {
        let parts = self.parts.iter().flat_map(HashMap::values);
        self.taken = parts.map(|p| p.glyphs.len() + ENTRY).sum();
    }

    /// Keeps the part of `line` at `place`; false when it was drawn differently before, or has a
    /// glyph in common with what is before it.
    fn keep(
        &mut self,
        line: &Line<'_>,
        place: &Place,
        drawn: &Drawn,
        reach: f64,
        epoch: u32,
    ) -> bool {
        let Range { start, end } = place.range;
        let (from, to) = (line.byte_of[start], line.byte_of[end]);
        let first = drawn.glyphs.partition_point(|g| g.cluster < from);
        let last = first + drawn.glyphs[first..].partition_point(|g| g.cluster < to);
        if first == last || drawn.glyphs[first].cluster != from {
            return false;
        }
        let x = drawn.at[first];
        let width = (drawn.at.get(last).copied().unwrap_or(reach) - x).max(0.0);
        // The spaces at the end of a line are not in how far it reaches.
        let hangs = place.kind == Kind::Gap && last == drawn.glyphs.len();
        let glyphs = drawn.glyphs[first..last].iter().zip(&drawn.at[first..last]);
        let parts = &mut self.parts[place.kind as usize];
        if let Some(part) = parts.get(line.str(&place.key)) {
            return part.glyphs.len() == glyphs.len()
                && (hangs || (part.width - width).abs() < SAME)
                && part.glyphs.iter().zip(glyphs).all(|((p, was), (g, at))| {
                    p.id == g.id && p.font == g.font && (at - x - was).abs() < SAME
                });
        }
        let runs = drawn.fonts.partition_point(|(end, _)| *end <= first);
        let mut fonts = Vec::new();
        for (end, bx) in &drawn.fonts[runs..] {
            fonts.push(((*end).min(last) - first, *bx));
            if *end >= last {
                break;
            }
        }
        let part = Part {
            glyphs: glyphs
                .map(|(g, at)| {
                    let cluster = g.cluster - from;
                    (GlyphPos { cluster, ..*g }, at - x)
                })
                .collect(),
            fonts: fonts.into(),
            width,
            used: epoch,
        };
        parts.insert(line.str(&place.key).into(), part);
        self.taken += last - first + ENTRY;
        true
    }
}

/// A hard line to put together, or to take the words of.
pub(super) struct Line<'a> {
    pub(super) text: &'a str,
    pub(super) text16: &'a [u16],
    pub(super) byte_of: &'a [u32],
    pub(super) range: Range<usize>,
}

/// Where a part is on its line, in UTF-16 units.
struct Place {
    range: Range<usize>,
    /// With what is next to it that may change how wide it is.
    key: Range<usize>,
    kind: Kind,
}

impl Line<'_> {
    fn part_at(&self, i: usize) -> Place {
        let Range { start, end } = self.range;
        let gap = self.text16[i] == SPACE;
        let stop = self.text16[i..end]
            .iter()
            .position(|u| (*u == SPACE) != gap)
            .map_or(end, |n| i + n);
        Place {
            range: i..stop,
            key: if gap && i > start { i - 1 } else { i }..(stop + 1).min(end),
            kind: if gap { Kind::Gap } else { Kind::Word },
        }
    }

    /// Whether a word is a number: figures, and the marks that go with them.
    fn is_number(&self, word: &Place) -> bool {
        let units = &self.text16[word.range.clone()];
        let figure = |u: &u16| (0x30..=0x39).contains(u);
        let mark = |u: &u16| b".,:+-%$".iter().any(|m| u16::from(*m) == *u);
        word.kind == Kind::Word
            && units.len() <= LONGEST
            && units.iter().any(figure)
            && units.iter().all(|u| figure(u) || mark(u))
    }

    /// The letter at `i` of the number `word`.
    fn figure_at(&self, word: &Place, i: usize) -> Place {
        let first = i == word.range.start;
        Place {
            range: i..i + 1,
            key: if first { i } else { i - 1 }..(i + 2).min(word.key.end),
            kind: if first { Kind::First } else { Kind::Figure },
        }
    }

    fn str(&self, r: &Range<usize>) -> &str {
        &self.text[self.byte_of[r.start] as usize..self.byte_of[r.end] as usize]
    }
}

#[derive(Default)]
pub(super) struct Words {
    styles: Vec<Style>,
    taken: usize,
    tick: u64,
    epoch: u32,
}

impl Words {
    pub(super) fn clear(&mut self) {
        self.styles.clear();
        self.taken = 0;
    }

    fn style(&mut self, style: &TextStyle) -> &mut Style {
        self.tick += 1;
        let i = self.styles.iter().position(|s| style_eq(&s.style, style));
        let i = i.unwrap_or_else(|| {
            if self.styles.len() == STYLES {
                let oldest = (0..STYLES).min_by_key(|i| self.styles[*i].used);
                let gone = self.styles.swap_remove(oldest.unwrap_or(0));
                self.taken -= gone.taken;
            }
            self.styles.push(Style {
                style: style.clone(),
                used: 0,
                parts: std::array::from_fn(|_| Parts::default()),
                figures: Figures::Seen(0),
                varies: false,
                taken: 0,
            });
            self.styles.len() - 1
        });
        self.styles[i].used = self.tick;
        &mut self.styles[i]
    }

    /// The glyphs of `line`, and how far it reaches without the spaces at its end, when all its
    /// words are known. `span` is the style of the text at a place, its run, and where it ends.
    pub(super) fn draw<'s>(
        &mut self,
        line: &Line<'_>,
        mut span: impl FnMut(usize) -> (&'s TextStyle, u16, usize),
    ) -> Option<(Drawn, f64)> {
        let epoch = self.epoch;
        let mut out = Drawn::default();
        let n = line.range.len();
        out.glyphs.reserve(n);
        out.at.reserve(n);
        let (mut i, mut pen, mut reach) = (line.range.start, 0.0, 0.0);
        while i < line.range.end {
            let (style, run, end) = span(i);
            let kept = self.style(style);
            while i < end.min(line.range.end) {
                let place = line.part_at(i);
                // A part next to another style is not known on its own.
                if place.key.end > end || (place.key.start < i && span(place.key.start).2 != end) {
                    return None;
                }
                let mut put = |place: &Place| {
                    let parts = &mut kept.parts[place.kind as usize];
                    let part = parts.get_mut(line.str(&place.key))?;
                    part.used = epoch;
                    let (first, byte) = (out.glyphs.len(), line.byte_of[place.range.start]);
                    for (g, at) in &part.glyphs {
                        out.at.push(pen + at);
                        out.glyphs.push(GlyphPos {
                            cluster: g.cluster + byte,
                            run,
                            ..*g
                        });
                    }
                    for (end, bx) in &part.fonts {
                        match out.fonts.last_mut() {
                            Some(last) if last.1 == *bx => last.0 = first + end,
                            _ => out.fonts.push((first + end, *bx)),
                        }
                    }
                    pen += part.width;
                    Some(())
                };
                if kept.figures == Figures::Kept && line.is_number(&place) {
                    for i in place.range.clone() {
                        put(&line.figure_at(&place, i))?;
                    }
                } else {
                    put(&place)?;
                }
                if place.kind != Kind::Gap {
                    reach = pen;
                }
                i = place.range.end;
            }
        }
        Some((out, reach))
    }

    /// Keeps the words of `line`, which is drawn as `drawn`, its glyphs in the order of the text.
    pub(super) fn keep<'s>(
        &mut self,
        line: &Line<'_>,
        drawn: &Drawn,
        reach: f64,
        mut span: impl FnMut(usize) -> (&'s TextStyle, u16, usize),
    ) {
        self.make_room();
        let epoch = self.epoch;
        let mut i = line.range.start;
        while i < line.range.end {
            let place = line.part_at(i);
            let (style, _, end) = span(i);
            let alone = place.key.end <= end && span(place.key.start).2 == end;
            if alone && place.key.len() <= LONGEST {
                let kept = self.style(style);
                if kept.varies {
                    return;
                }
                let before = kept.taken;
                let number = line.is_number(&place);
                match &mut kept.figures {
                    Figures::Seen(n) if number => *n = n.saturating_add(1),
                    _ => {}
                }
                let figures = matches!(kept.figures, Figures::Trying | Figures::Kept);
                if number && figures {
                    let same = place.range.clone().all(|i| {
                        let place = line.figure_at(&place, i);
                        kept.keep(line, &place, drawn, reach, epoch)
                    });
                    if !same {
                        kept.figures = Figures::Vary;
                        kept.drop_parts(&[Kind::First, Kind::Figure]);
                    }
                } else if !kept.keep(line, &place, drawn, reach, epoch) {
                    kept.varies = true;
                    kept.drop_parts(&[Kind::Word, Kind::Gap, Kind::First, Kind::Figure]);
                }
                let after = kept.taken;
                self.taken = self.taken + after - before;
            }
            i = place.range.end;
        }
    }

    /// A style of `line` that has shown enough numbers for its figures to be tried: `PROBES` are
    /// to be kept next, and `tried` told.
    pub(super) fn untried<'s>(
        &mut self,
        line: &Line<'_>,
        mut span: impl FnMut(usize) -> (&'s TextStyle, u16, usize),
    ) -> Option<&'s TextStyle> {
        let mut i = line.range.start;
        while i < line.range.end {
            let (style, _, end) = span(i);
            let kept = self.style(style);
            if matches!(kept.figures, Figures::Seen(NUMBERS..)) && !kept.varies {
                kept.figures = Figures::Trying;
                return Some(style);
            }
            i = end;
        }
        None
    }

    pub(super) fn tried(&mut self, style: &TextStyle) {
        let kept = self.style(style);
        if kept.figures == Figures::Trying {
            kept.figures = Figures::Kept;
        }
    }

    /// Lets go of what was not used since the last time there was too much.
    fn make_room(&mut self) {
        if self.taken < ROOM {
            return;
        }
        let epoch = self.epoch;
        for s in &mut self.styles {
            for parts in &mut s.parts {
                parts.retain(|_, p| p.used == epoch);
            }
            s.count();
        }
        self.taken = self.styles.iter().map(|s| s.taken).sum();
        self.epoch = epoch.wrapping_add(1);
        if self.taken > ROOM / 2 {
            self.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FontKey;

    /// `text` as a font draws it that sets the figures of a number of more than five apart.
    fn grouped(text: &str) -> Drawn {
        let n = text.len();
        let glyph = |(i, c): (usize, u8)| GlyphPos {
            font: FontKey(0),
            size: 10.0,
            id: u16::from(c)
                + if n > 5 && (n - i).is_multiple_of(3) {
                    500
                } else {
                    0
                },
            x: 0.0,
            y: 0.0,
            advance: 6.0,
            cluster: i as u32,
            run: 0,
        };
        Drawn {
            glyphs: text.bytes().enumerate().map(glyph).collect(),
            at: (0..n).map(|i| i as f64 * 6.0).collect(),
            fonts: vec![(n, None)],
        }
    }

    #[test]
    fn numbers_are_not_put_together_for_a_font_that_groups_their_figures() {
        let style = TextStyle::default();
        let mut words = Words::default();
        let mut with = |text: &str, f: &mut dyn FnMut(&mut Words, &Line<'_>)| {
            let text16: Vec<u16> = text.encode_utf16().collect();
            let byte_of: Vec<u32> = (0..=text.len() as u32).collect();
            let line = Line {
                text,
                text16: &text16,
                byte_of: &byte_of,
                range: 0..text.len(),
            };
            f(&mut words, &line);
        };
        let span = |_: usize| (&style, 0, usize::MAX);
        let mut untried = false;
        for i in 0..40 {
            with(&format!("{}", 100 + i), &mut |words, line| {
                words.keep(
                    line,
                    &grouped(line.text),
                    line.text.len() as f64 * 6.0,
                    span,
                );
                untried |= words.untried(line, span).is_some();
            });
        }
        assert!(untried);
        for text in PROBES.iter().flat_map(|p| p.split(' ')) {
            with(text, &mut |words, line| {
                words.keep(line, &grouped(text), text.len() as f64 * 6.0, span);
            });
        }
        with("1111111", &mut |words, line| {
            words.tried(&style);
            // Known as a word of its own by now; one that never came is not made up.
            words.keep(line, &grouped("1111111"), 42.0, span);
            let (drawn, reach) = words.draw(line, span).expect("the word that was kept");
            assert_eq!(drawn.glyphs, grouped("1111111").glyphs);
            assert_eq!(reach, 42.0);
        });
        with("11111111", &mut |words, line| {
            assert!(words.draw(line, span).is_none());
        });
    }
}
