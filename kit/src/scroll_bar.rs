//! Thin macOS-style scroll indicator bound to a [`ScrollState`].

use weft::{Cx, El, Key, ScrollState, el};

use crate::look::quick;

/// A clean thin overlay scrollbar indicator (vertical by default, or horizontal).
pub struct ScrollBar {
    key: Key,
    state: ScrollState,
    horizontal: bool,
    thickness: f32,
}

impl ScrollBar {
    /// Creates a vertical scroll indicator from `state`.
    pub fn vertical(key: impl Into<Key>, state: ScrollState) -> ScrollBar {
        ScrollBar {
            key: key.into(),
            state,
            horizontal: false,
            thickness: 6.0,
        }
    }

    /// Creates a horizontal scroll indicator from `state`.
    pub fn horizontal(key: impl Into<Key>, state: ScrollState) -> ScrollBar {
        ScrollBar {
            key: key.into(),
            state,
            horizontal: true,
            thickness: 6.0,
        }
    }

    /// Sets the thumb thickness in logical px (default `6.0`).
    pub fn thickness(mut self, px: f32) -> Self {
        self.thickness = if px.is_finite() {
            px.clamp(3.0, 14.0)
        } else {
            6.0
        };
        self
    }

    /// Builds the scrollbar element. Returns an empty invisible box when the content does not
    /// overflow the viewport.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (view, content, offset) = if self.horizontal {
            (
                self.state.viewport.w,
                self.state.content.w,
                self.state.offset.x,
            )
        } else {
            (
                self.state.viewport.h,
                self.state.content.h,
                self.state.offset.y,
            )
        };
        if !view.is_finite()
            || !content.is_finite()
            || !offset.is_finite()
            || content <= view + 0.5
            || view <= 0.0
        {
            return el().key(self.key).a11y_hidden(true);
        }
        let max_scroll = (content - view).max(1.0);
        let frac = (view / content).clamp(0.08, 1.0);
        let thumb_len = (view * frac).max(24.0).min(view);
        let travel = (view - thumb_len).max(0.0);
        let pos = (offset.clamp(0.0, max_scroll) / max_scroll) * travel;
        let thumb_color = t.colors.text_muted.with_alpha(0.38);
        let thumb_hover = t.colors.text_muted.with_alpha(0.65);

        if self.horizontal {
            el().key(self.key)
                .a11y_hidden(true)
                .w(view)
                .h(self.thickness + 4.0)
                .shrink(0.0)
                .child(
                    el().absolute()
                        .left(pos)
                        .top(2.0)
                        .size(thumb_len, self.thickness)
                        .radius(self.thickness * 0.5)
                        .fill(thumb_color)
                        .hover_fill(thumb_hover)
                        .animate(quick(t)),
                )
        } else {
            el().key(self.key)
                .a11y_hidden(true)
                .w(self.thickness + 4.0)
                .h(view)
                .shrink(0.0)
                .child(
                    el().absolute()
                        .left(2.0)
                        .top(pos)
                        .size(self.thickness, thumb_len)
                        .radius(self.thickness * 0.5)
                        .fill(thumb_color)
                        .hover_fill(thumb_hover)
                        .animate(quick(t)),
                )
        }
    }
}
