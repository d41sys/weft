//! [`Arrow`]: the cue that a link or a card goes somewhere, a chevron whose shaft grows in.

use weft::{Builtin, Color, Cx, El, el, icon};

use crate::look::quick;

/// A decorative arrow: a chevron at rest whose shaft grows in and whose head moves forward
/// while the link, button or card around it is reached.
///
/// Without [`Arrow::active`] the shaft shows while the pointer is over the element around the
/// arrow, or something in it has the focus. With it, the app says when (from a
/// [`HoverModel`](crate::HoverModel), say), and the head moves too. Tools do not hear it.
#[derive(Clone, Copy, Debug)]
pub struct Arrow {
    scale: f32,
    color: Option<Color>,
    active: Option<bool>,
}

impl Default for Arrow {
    fn default() -> Self {
        Arrow::new()
    }
}

impl Arrow {
    /// A 16 px arrow in the colour of the words around it.
    pub fn new() -> Arrow {
        Arrow {
            scale: 1.0,
            color: None,
            active: None,
        }
    }

    /// The size, as a multiple of 16 px.
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale.max(0.25);
        self
    }

    /// The colour, for an arrow on a solid surface.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Draws the arrow reached (`true`) or at rest (`false`), in place of following the pointer.
    pub fn active(mut self, on: bool) -> Self {
        self.active = Some(on);
        self
    }

    /// The side of the arrow's box.
    pub fn side(&self) -> f32 {
        16.0 * self.scale
    }

    /// Builds the arrow.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let side = self.side();
        let ink = self.color.unwrap_or(t.colors.text_body);
        let motion = quick(t);
        // In the chevron's 24 px grid: its tip at x 15, its stroke 1.5 wide. The shaft is drawn
        // with the same stroke from x 5 to the tip, so the two read as one arrow. Right to left
        // the chevron is mirrored, so the shaft is placed from the start edge and the head steps
        // the other way.
        let unit = side / 24.0;
        let stroke = 1.5 * unit;
        let (start, tip) = (5.0 * unit, 15.0 * unit);
        let mut head = icon(Builtin::ChevronRight).size(side).color(ink).el();
        let mut shaft = el()
            .absolute()
            .start(start)
            .top((side - stroke) / 2.0)
            .h(stroke)
            .radius(stroke / 2.0)
            .fill(ink)
            .animate(motion);
        match self.active {
            Some(on) => {
                // Reached, the head steps forward and the shaft grows in behind it.
                let ahead = if cx.direction() == Some(weft::Direction::Rtl) {
                    -1.0
                } else {
                    1.0
                };
                let nudge = 3.0 * unit;
                head = head
                    .translate(if on { ahead * nudge } else { 0.0 }, 0.0)
                    .animate(motion);
                shaft = shaft
                    .w(if on { tip + nudge - start } else { 0.0 })
                    .opacity(if on { 1.0 } else { 0.0 });
            }
            None => shaft = shaft.w(tip - start).show_on_hover(),
        }
        el().size(side, side)
            .shrink(0.0)
            .a11y_hidden(true)
            .child(head)
            .child(shaft)
    }
}
