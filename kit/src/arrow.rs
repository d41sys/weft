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
        let mut head = icon(Builtin::ChevronRight).size(side).color(ink).el();
        let mut shaft = el()
            .absolute()
            .left(side * 0.2)
            .top(side * 0.5 - 0.75 * self.scale)
            .w(side * 0.5)
            .h(1.5 * self.scale)
            .radius(0.75 * self.scale)
            .fill(ink)
            .animate(motion);
        match self.active {
            Some(on) => {
                head = head
                    .translate(if on { side * 0.12 } else { 0.0 }, 0.0)
                    .animate(motion);
                shaft = shaft.opacity(if on { 1.0 } else { 0.0 });
            }
            None => shaft = shaft.show_on_hover(),
        }
        el().size(side, side)
            .shrink(0.0)
            .a11y_hidden(true)
            .child(head)
            .child(shaft)
    }
}
