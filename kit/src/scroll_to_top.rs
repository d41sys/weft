//! [`ScrollToTop`]: a button that shows once a page is scrolled down and takes it back up.

use weft::{Builtin, Cx, El, Key, el};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::look::{popover_enter, popover_exit};

/// A button that appears once the scroll area keyed `scroll` is further down than
/// [`ScrollToTop::offset`], and brings the element keyed `top` (the first thing on the page)
/// back into view on a glide when pressed. It is an icon button named by its label, or the label with
/// the icon given [`ScrollToTop::show_label`]. Place it where it floats (at the end of a
/// stack, `absolute` at a corner); while hidden it takes no room and tools do not hear it.
pub struct ScrollToTop {
    key: Key,
    label: String,
    scroll: String,
    top: Key,
    offset: f32,
    show_label: bool,
    size: ButtonSize,
}

impl ScrollToTop {
    /// A button keyed `key`, named `label` ("Back to top"), for the scroll area keyed
    /// `scroll`, that brings the element keyed `top` back into view.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        scroll: impl Into<String>,
        top: impl Into<Key>,
    ) -> ScrollToTop {
        ScrollToTop {
            key: key.into(),
            label: label.into(),
            scroll: scroll.into(),
            top: top.into(),
            offset: 300.0,
            show_label: false,
            size: ButtonSize::Medium,
        }
    }

    /// How far down, in px, the area is scrolled before the button shows (300 by default).
    pub fn offset(mut self, px: f32) -> Self {
        self.offset = px;
        self
    }

    /// Shows the label beside the arrow.
    pub fn show_label(mut self, on: bool) -> Self {
        self.show_label = on;
        self
    }

    /// The size of the button.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Whether the button shows for this window: the area is scrolled past the offset.
    pub fn visible(&self, cx: &Cx) -> bool {
        cx.scroll(&self.scroll)
            .is_some_and(|s| s.offset.y > self.offset)
    }

    /// Builds the button, or an empty element while the area is near the top.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        if !self.visible(cx) {
            return el().a11y_hidden(true);
        }
        let t = cx.theme();
        let top = self.top;
        let go = move |_: &mut S, a: &mut weft::Act| a.glide_into_view(top.clone());
        let b = if self.show_label {
            Button::new(self.key, self.label)
                .variant(ButtonVariant::Outline)
                .size(self.size)
                .icon(Builtin::ArrowUp)
                .on_press(go)
                .build(cx)
        } else {
            IconButton::new(self.key, self.label, Builtin::ArrowUp)
                .variant(ButtonVariant::Outline)
                .size(self.size)
                .on_press(go)
                .build(cx)
        };
        b.enter(popover_enter(t)).exit(popover_exit(t))
    }
}
