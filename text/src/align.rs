//! Line alignment and paragraph direction shared by the text engines.

use weft_base::{Direction, TextAlign};

use crate::{GlyphPos, LayoutOptions, LineInfo};

/// Whether `c` is a letter of a script written right to left.
pub(crate) fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// Whether any letter of `text` is of a script written right to left.
pub fn contains_rtl(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_alphabetic() && is_rtl_char(c) || c == '\u{200F}')
}

/// The direction of the first strong character of `text`: `Rtl` for a letter of a script written
/// right to left (or a right-to-left mark), `Ltr` for any other letter, `None` when there is none
/// (digits, spaces and punctuation have no direction of their own).
pub fn first_strong(text: &str) -> Option<Direction> {
    text.chars().find_map(|c| match c {
        '\u{200F}' | '\u{061C}' => Some(Direction::Rtl),
        '\u{200E}' => Some(Direction::Ltr),
        c if c.is_alphabetic() => Some(if is_rtl_char(c) {
            Direction::Rtl
        } else {
            Direction::Ltr
        }),
        _ => None,
    })
}

#[cfg(all(target_os = "macos", not(feature = "portable")))]
/// Whether the paragraph that starts at byte `start` of `text` is set right to left under `dir`.
pub(crate) fn paragraph_rtl(text: &str, start: usize, dir: Direction) -> bool {
    match dir {
        Direction::Ltr => false,
        Direction::Rtl => true,
        Direction::Auto => {
            let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
            first_strong(&text[start..end]) == Some(Direction::Rtl)
        }
    }
}

#[cfg(all(target_os = "macos", not(feature = "portable")))]
/// Sets `rtl` on every line from the direction of the paragraph it is in.
pub(crate) fn mark_directions(lines: &mut [LineInfo], text: &str, dir: Direction) {
    let mut last: Option<(usize, bool)> = None;
    for line in lines {
        let start = text[..line.range.start.min(text.len())]
            .rfind('\n')
            .map_or(0, |i| i + 1);
        line.rtl = match last {
            Some((s, rtl)) if s == start => rtl,
            _ => {
                let rtl = paragraph_rtl(text, start, dir);
                last = Some((start, rtl));
                rtl
            }
        };
    }
}

/// Places every line in its container (`max_width`, else the widest line) by `opts.align`, with
/// "start" and "end" following the direction of the line's paragraph (`LineInfo::rtl`). Moves the
/// glyphs of a line with it and sets `LineInfo::x`.
pub(crate) fn align_lines(
    lines: &mut [LineInfo],
    glyphs: &mut [GlyphPos],
    widest: f32,
    max_width: Option<f64>,
    opts: &LayoutOptions,
) {
    let container = max_width.map_or(widest, |m| m as f32);
    for line in lines {
        let align = match (opts.align, line.rtl) {
            (TextAlign::Start, false) | (TextAlign::End, true) | (TextAlign::Justify, false) => {
                TextAlign::Left
            }
            (TextAlign::Start, true) | (TextAlign::End, false) | (TextAlign::Justify, true) => {
                TextAlign::Right
            }
            (a, _) => a,
        };
        let free = (container - line.width).max(0.0);
        let x = match align {
            TextAlign::Right => free,
            TextAlign::Center => free * 0.5,
            _ => 0.0,
        };
        line.x = x;
        if x != 0.0 {
            for g in &mut glyphs[line.glyphs.clone()] {
                g.x += x;
            }
        }
    }
}
