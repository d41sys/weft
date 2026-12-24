//! [`ScrollToTop`]: a button that shows once a page is scrolled down and takes it back up.

use std::f32::consts::{FRAC_PI_2, TAU};

use weft::{Builtin, Cx, El, Key, Path, Point, Rect, Role, el, icon, path, row};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::look::{hover_surface, popover_enter, popover_exit, pressable};

/// A button that appears once the scroll area keyed `scroll` is further down than
/// [`ScrollToTop::offset`], and brings the element keyed `top` (the first thing on the page)
/// back into view on a glide when pressed. It is an icon button named by its label, or the
/// label with the icon given [`ScrollToTop::show_label`]. Place it where it floats (at the end
/// of a stack, `absolute` at a corner); while hidden it takes no room and tools do not hear it.
pub struct ScrollToTop {
    key: Key,
    label: String,
    scroll: String,
    top: Key,
    offset: f32,
    show_label: bool,
    ring: bool,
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
            ring: false,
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

    /// A round button with a ring that fills as the end nears, in place of an icon button; it is
    /// 40 px and shows no label.
    pub fn ring(mut self, on: bool) -> Self {
        self.ring = on;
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
        let Some(state) = cx.scroll(&self.scroll).filter(|_| self.visible(cx)) else {
            return el().a11y_hidden(true);
        };
        let t = cx.theme();
        let top = self.top;
        let go = move |_: &mut S, a: &mut weft::Act| a.glide_into_view(top.clone());
        let b = if self.ring {
            let run = (state.content.h - state.viewport.h).max(1.0);
            let share = (state.offset.y / run).clamp(0.0, 1.0);
            round(cx, self.key, self.label, share).on_press_with(go)
        } else if self.show_label {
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

/// A round button with an arrow, in a ring filled up to `share`.
fn round<S: 'static>(cx: &Cx, key: Key, label: String, share: f32) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let side = 40.0;
    let ring = |share: f32, ink| {
        let width = 2.0;
        let r = (side - width) * 0.5;
        let mut circle = Path::new();
        circle.arc(Point::new(side * 0.5, side * 0.5), r, r, -FRAC_PI_2, TAU);
        path(circle)
            .view_box(Rect::new(0.0, 0.0, side, side))
            .size(side, side)
            .path_stroke(ink, width)
            .trim(0.0, share)
            .absolute()
            .left(-1.0)
            .top(-1.0)
            .a11y_hidden(true)
    };
    pressable(t, row(), false)
        .key(key)
        .size(side, side)
        .center()
        .radius(t.radii.pill)
        .fill(c.overlay)
        .border(1.0, c.line)
        .hover_fill(hover_surface(t, c.overlay))
        .role(Role::Button)
        .label(label)
        .value_text(cx.percent(f64::from(share), 0))
        .child(ring(1.0, c.line))
        .child(ring(share, c.accent))
        .child(
            icon(Builtin::ArrowUp)
                .size(18.0)
                .color(c.text_strong)
                .into(),
        )
}
