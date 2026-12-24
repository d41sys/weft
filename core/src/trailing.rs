//! Where the element at the end of a paragraph goes (see `El::trailing`): on the last line when
//! it fits there, else on a line of its own below the text. The measure that gives the
//! paragraph its size and the placing of the element once the box has its width both ask here,
//! so they cannot disagree.

use weft_base::Point;
use weft_text::TextLayout;

/// Slack when a width is compared with the room: the text was laid out for the same number.
const EPS: f32 = 0.01;

/// What `place` says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    /// The size of the box the text and the element make together.
    pub size: (f32, f32),
    /// The top left of the element's box (its margins included) from the top left of the text,
    /// with the box as wide as `width` says, or as `size` when that is not known.
    pub at: Point,
    /// Whether the element is on the last line.
    pub inline: bool,
}

/// The place of an element `w` by `h` (its margins included) at the end of `layout`, in a box
/// `width` wide when that is known: at the end of the last line when that line and the element
/// fit in `width`, else below the text; at the end of the box either way, which is the right
/// edge, or the left when the line is set right to left. With `close` one on the last line is
/// right after the last letter instead.
pub(crate) fn place(
    layout: &TextLayout,
    (w, h): (f32, f32),
    width: Option<f32>,
    close: bool,
) -> Placed {
    let last = layout.lines.last();
    let rtl = last.is_some_and(|l| l.rtl);
    let (top, line_h, start, end) = last.map_or((0.0, 0.0, 0.0, 0.0), |l| {
        (l.y, l.height, l.x, l.x + l.width)
    });
    let fits = if rtl {
        start + EPS >= w
    } else {
        width.is_none_or(|room| end + w <= room + EPS)
    };
    if fits {
        let own = if rtl {
            layout.size.w.max(end)
        } else {
            layout.size.w.max(end + w)
        };
        // The bottom of the element on the bottom of the line; the line's top when it is taller.
        let y = (top + line_h - h).max(top);
        let box_w = width.map_or(own, |room| room.max(own));
        Placed {
            size: (own, layout.size.h.max(y + h)),
            at: Point::new(
                match (rtl, close) {
                    (true, true) => start - w,
                    (true, false) => 0.0,
                    (false, true) => end,
                    (false, false) => box_w - w,
                },
                y,
            ),
            inline: true,
        }
    } else {
        let own = layout.size.w.max(w);
        let box_w = width.map_or(own, |room| room.max(own));
        Placed {
            size: (own, layout.size.h + h),
            at: Point::new(if rtl { 0.0 } else { box_w - w }, layout.size.h),
            inline: false,
        }
    }
}
