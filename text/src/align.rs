//! Line alignment shared by the text engines.

use weft_base::TextAlign;

use crate::{GlyphPos, LayoutOptions, LineInfo};

/// Whether `c` is a letter of a script written right to left.
pub(crate) fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// Places every line in its container (`max_width`, else the widest line) by `opts.align`, with
/// "start" and "end" following the direction of the first letter of `text`. Moves the glyphs of a
/// line with it and sets `LineInfo::x`.
pub(crate) fn align_lines(
    lines: &mut [LineInfo],
    glyphs: &mut [GlyphPos],
    widest: f32,
    max_width: Option<f64>,
    opts: &LayoutOptions,
    text: &str,
) {
    let container = max_width.map_or(widest, |m| m as f32);
    let rtl = text
        .chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(is_rtl_char);
    let align = match (opts.align, rtl) {
        (TextAlign::Start, false) | (TextAlign::End, true) | (TextAlign::Justify, false) => {
            TextAlign::Left
        }
        (TextAlign::Start, true) | (TextAlign::End, false) | (TextAlign::Justify, true) => {
            TextAlign::Right
        }
        (a, _) => a,
    };
    for line in lines {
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
