//! Line alignment and paragraph direction shared by the text engines.

use weft_base::{Direction, TextAlign};

use crate::{GlyphPos, LayoutOptions, LineInfo};

/// Whether `c` is a letter of a script written right to left.
pub(crate) fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// Whether `text` contains any right-to-left letter or directional control.
pub fn contains_rtl(text: &str) -> bool {
    !text.is_ascii()
        && text.chars().any(|c| {
            c.is_alphabetic() && is_rtl_char(c)
                || matches!(
                    c,
                    '\u{061C}' | '\u{200F}' | '\u{202B}' | '\u{202E}' | '\u{2067}'
                )
        })
}

/// The direction of the first strong character of `text`: `Rtl` for a letter of a script written
/// right to left (or a right-to-left mark), `Ltr` for any other letter, `None` when there is none
/// (digits, spaces and punctuation have no direction of their own). What is isolated (from U+2066,
/// U+2067 or U+2068 to its U+2069, or to the end of the paragraph) says nothing of the text round
/// it, as in the Unicode bidirectional algorithm (P2).
pub fn first_strong(text: &str) -> Option<Direction> {
    let mut isolated = 0usize;
    text.chars().find_map(|c| {
        match c {
            '\u{2066}'..='\u{2068}' => isolated += 1,
            '\u{2069}' => isolated = isolated.saturating_sub(1),
            '\n' => isolated = 0,
            _ if isolated == 0 => return strong(c),
            _ => {}
        }
        None
    })
}

/// The direction `c` has of its own.
pub(crate) fn strong(c: char) -> Option<Direction> {
    match c {
        '\u{200F}' | '\u{061C}' => Some(Direction::Rtl),
        '\u{200E}' => Some(Direction::Ltr),
        c if c.is_alphabetic() => Some(if is_rtl_char(c) {
            Direction::Rtl
        } else {
            Direction::Ltr
        }),
        _ => None,
    }
}

#[cfg(all(coretext, not(feature = "portable")))]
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

#[cfg(all(coretext, not(feature = "portable")))]
/// Sets `rtl` on every line from the direction of the paragraph it is in.
pub(crate) fn mark_directions(lines: &mut [LineInfo], text: &str, dir: Direction) {
    // The last line's start, and the direction of its paragraph.
    let mut last: Option<(usize, bool)> = None;
    for line in lines {
        let at = line.range.start.min(text.len());
        line.rtl = match last {
            Some((from, rtl)) if from <= at && !text[from..at].contains('\n') => rtl,
            _ => {
                let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
                paragraph_rtl(text, start, dir)
            }
        };
        last = Some((at, line.rtl));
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
    let widest = if widest.is_finite() {
        widest.max(0.0)
    } else {
        0.0
    };
    let container = max_width
        .filter(|m| m.is_finite())
        .map(|m| (m as f32).max(0.0))
        .filter(|m| m.is_finite())
        .unwrap_or(widest);
    for line in lines {
        align_line(line, glyphs, container, opts.align);
    }
}

/// Places a line that is at the left in a container of this width.
pub(crate) fn align_line(
    line: &mut LineInfo,
    glyphs: &mut [GlyphPos],
    container: f32,
    align: TextAlign,
) {
    let align = match (align, line.rtl) {
        (TextAlign::Start, false) | (TextAlign::End, true) | (TextAlign::Justify, false) => {
            TextAlign::Left
        }
        (TextAlign::Start, true) | (TextAlign::End, false) | (TextAlign::Justify, true) => {
            TextAlign::Right
        }
        (a, _) => a,
    };
    let free = if line.width.is_finite() {
        let diff = (container - line.width).max(0.0);
        if diff.is_finite() { diff } else { 0.0 }
    } else {
        0.0
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FontKey;

    fn sample_line(width: f32, rtl: bool) -> (Vec<LineInfo>, Vec<GlyphPos>) {
        let lines = vec![LineInfo {
            range: 0..3,
            y: 0.0,
            height: 20.0,
            baseline: 16.0,
            rtl,
            x: 0.0,
            width,
            glyphs: 0..2,
        }];
        let glyphs = vec![
            GlyphPos {
                font: FontKey(0),
                size: 16.0,
                id: 1,
                x: 0.0,
                y: 16.0,
                advance: 10.0,
                cluster: 0,
                run: 0,
            },
            GlyphPos {
                font: FontKey(0),
                size: 16.0,
                id: 2,
                x: 10.0,
                y: 16.0,
                advance: 10.0,
                cluster: 1,
                run: 0,
            },
        ];
        (lines, glyphs)
    }

    #[test]
    fn align_lines_treats_non_finite_max_width_as_unconstrained() {
        let alignments = [
            (TextAlign::Center, false),
            (TextAlign::Right, false),
            (TextAlign::End, false),
            (TextAlign::Start, true),
        ];
        let bad_widths = [
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
            Some(f64::NAN),
            Some(1e300),
        ];
        for (align, rtl) in alignments {
            let opts = LayoutOptions {
                align,
                ..LayoutOptions::default()
            };
            let (mut expected_lines, mut expected_glyphs) = sample_line(20.0, rtl);
            align_lines(
                &mut expected_lines,
                &mut expected_glyphs,
                100.0,
                None,
                &opts,
            );
            for mw in bad_widths {
                let (mut lines, mut glyphs) = sample_line(20.0, rtl);
                align_lines(&mut lines, &mut glyphs, 100.0, mw, &opts);
                assert!(
                    lines[0].x.is_finite(),
                    "align={align:?} rtl={rtl} mw={mw:?}"
                );
                assert_eq!(lines[0].x, expected_lines[0].x);
                for (g, eg) in glyphs.iter().zip(&expected_glyphs) {
                    assert!(g.x.is_finite(), "align={align:?} rtl={rtl} mw={mw:?}");
                    assert_eq!(g.x, eg.x);
                }
            }
        }
    }

    #[test]
    fn align_lines_guards_non_finite_widest_and_line_width() {
        let opts = LayoutOptions {
            align: TextAlign::Center,
            ..LayoutOptions::default()
        };
        for widest in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let (mut lines, mut glyphs) = sample_line(20.0, false);
            align_lines(&mut lines, &mut glyphs, widest, None, &opts);
            assert!(lines[0].x.is_finite());
            assert!(glyphs.iter().all(|g| g.x.is_finite()));
        }
        for line_width in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let (mut lines, mut glyphs) = sample_line(line_width, true);
            align_lines(&mut lines, &mut glyphs, 100.0, Some(200.0), &opts);
            assert!(lines[0].x.is_finite());
            assert!(glyphs.iter().all(|g| g.x.is_finite()));
        }
    }

    #[test]
    fn contains_rtl_detects_alm_and_rtl_directional_controls() {
        assert_eq!(first_strong("\u{061C}123"), Some(Direction::Rtl));
        assert!(contains_rtl("\u{061C}123"));
        assert_eq!(first_strong("\u{200F}123"), Some(Direction::Rtl));
        let name = "\u{2068}abc \u{2066}d\u{2069} e\u{2069} \u{05D0}";
        assert_eq!(first_strong(name), Some(Direction::Rtl), "round a name");
        assert_eq!(first_strong("\u{2067}\u{05D0}"), None, "nothing round it");
        assert_eq!(
            first_strong("\u{2067}\u{05D0}\nabc"),
            Some(Direction::Ltr),
            "an isolate ends with its paragraph"
        );
        assert!(contains_rtl("\u{200F}123"));
        assert!(contains_rtl("\u{202B}a"));
        assert!(contains_rtl("\u{202E}a"));
        assert!(contains_rtl("\u{2067}a"));
        assert!(!contains_rtl("hello 123"));
        assert!(!contains_rtl("\u{200E}123"));
    }
}
