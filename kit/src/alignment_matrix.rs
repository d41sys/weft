//! 3×3 spatial [`AlignmentMatrix`] control (inspired by Figma Desktop's Auto Layout alignment
//! grid): click any of the 9 anchor positions or step with arrow keys.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Key, KeyEvent, Role, col, el, row};

use crate::look::{Handler, held, hover, pressable, quick};

/// One of the 9 spatial positions in an [`AlignmentMatrix`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AlignPos {
    /// Top-left anchor (`(0, 0)`).
    TopLeft,
    /// Top-center anchor (`(1, 0)`).
    TopCenter,
    /// Top-right anchor (`(2, 0)`).
    TopRight,
    /// Center-left anchor (`(0, 1)`).
    CenterLeft,
    /// Exact center anchor (`(1, 1)`).
    #[default]
    Center,
    /// Center-right anchor (`(2, 1)`).
    CenterRight,
    /// Bottom-left anchor (`(0, 2)`).
    BottomLeft,
    /// Bottom-center anchor (`(1, 2)`).
    BottomCenter,
    /// Bottom-right anchor (`(2, 2)`).
    BottomRight,
}

impl AlignPos {
    /// All 9 positions in row-major order.
    pub const ALL: [AlignPos; 9] = [
        AlignPos::TopLeft,
        AlignPos::TopCenter,
        AlignPos::TopRight,
        AlignPos::CenterLeft,
        AlignPos::Center,
        AlignPos::CenterRight,
        AlignPos::BottomLeft,
        AlignPos::BottomCenter,
        AlignPos::BottomRight,
    ];

    /// `(col, row)` coordinates in `0..=2`.
    pub fn coords(self) -> (u8, u8) {
        match self {
            AlignPos::TopLeft => (0, 0),
            AlignPos::TopCenter => (1, 0),
            AlignPos::TopRight => (2, 0),
            AlignPos::CenterLeft => (0, 1),
            AlignPos::Center => (1, 1),
            AlignPos::CenterRight => (2, 1),
            AlignPos::BottomLeft => (0, 2),
            AlignPos::BottomCenter => (1, 2),
            AlignPos::BottomRight => (2, 2),
        }
    }

    /// Constructs an [`AlignPos`] from clamped `(col, row)` coordinates.
    pub fn from_coords(col: u8, row: u8) -> AlignPos {
        AlignPos::ALL[(row.min(2) as usize) * 3 + (col.min(2) as usize)]
    }

    /// Human-readable name (e.g. `"Top left"`, `"Center"`).
    pub fn label(self) -> &'static str {
        match self {
            AlignPos::TopLeft => "Top left",
            AlignPos::TopCenter => "Top center",
            AlignPos::TopRight => "Top right",
            AlignPos::CenterLeft => "Center left",
            AlignPos::Center => "Center",
            AlignPos::CenterRight => "Center right",
            AlignPos::BottomLeft => "Bottom left",
            AlignPos::BottomCenter => "Bottom center",
            AlignPos::BottomRight => "Bottom right",
        }
    }

    /// Steps in `(dc, dr)` clamped inside the 3×3 grid.
    pub fn step(self, dc: i8, dr: i8) -> AlignPos {
        let (c, r) = self.coords();
        let nc = (c as i8 + dc).clamp(0, 2) as u8;
        let nr = (r as i8 + dr).clamp(0, 2) as u8;
        AlignPos::from_coords(nc, nr)
    }
}

/// Interactive 3×3 layout alignment grid (Figma Auto Layout inspector style).
pub struct AlignmentMatrix<S> {
    key: Key,
    label: String,
    value: AlignPos,
    size: f32,
    disabled: bool,
    on_change: Option<Handler<S, AlignPos>>,
}

impl<S: 'static> AlignmentMatrix<S> {
    /// Creates an alignment matrix with current anchor `value`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: AlignPos,
    ) -> AlignmentMatrix<S> {
        AlignmentMatrix {
            key: key.into(),
            label: label.into(),
            value,
            size: 84.0,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the square side length in logical px (default `84.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(60.0, 144.0);
        self
    }

    /// Disables interaction when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called whenever a new alignment cell is chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, AlignPos) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the 3×3 alignment matrix element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let pad = 4.0;
        let cell_sz = ((self.size - pad * 2.0) / 3.0).floor();
        let mut grid = col()
            .key(self.key)
            .role(Role::RadioGroup)
            .label(self.label)
            .size(self.size, self.size)
            .shrink(0.0)
            .pad(pad)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium);

        for r in 0..3u8 {
            let mut r_el = row().w_full().grow(1.0);
            for col_i in 0..3u8 {
                let pos = AlignPos::from_coords(col_i, r);
                let active = pos == self.value;
                let glyph = if active {
                    // Figma-style triple horizontal alignment bars when active
                    let bar_align = match col_i {
                        0 => Align::Start,
                        1 => Align::Center,
                        _ => Align::End,
                    };
                    col()
                        .gap(2.0)
                        .align(bar_align)
                        .child(el().size(12.0, 2.0).radius(1.0).fill(c.accent))
                        .child(el().size(8.0, 2.0).radius(1.0).fill(c.accent))
                        .child(el().size(10.0, 2.0).radius(1.0).fill(c.accent))
                } else {
                    el().size(4.0, 4.0)
                        .radius(2.0)
                        .fill(c.text_muted.with_alpha(0.65))
                };

                let mut cell = row()
                    .key(format!("{key_str}:{col_i}-{r}"))
                    .role(Role::Radio)
                    .label(pos.label())
                    .checked(active)
                    .size(cell_sz, cell_sz)
                    .grow(1.0)
                    .radius(t.radii.small)
                    .fill(if active {
                        if t.scheme.is_dark() {
                            c.overlay
                        } else {
                            c.raised
                        }
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .center()
                    .child(glyph);

                if !self.disabled
                    && let Some(cb) = &self.on_change
                {
                    let cb_p = Rc::clone(cb);
                    let cb_k = Rc::clone(cb);
                    let k_root = key_str.clone();
                    cell = cell.on_press_with(move |s, a| cb_p(s, a, pos)).on_key_with(
                        move |s, a, ev: &KeyEvent| {
                            let m = ev.mods;
                            if m.ctrl || m.alt || m.cmd || m.shift {
                                return false;
                            }
                            let next = match ev.key.as_str() {
                                "ArrowLeft" => pos.step(-1, 0),
                                "ArrowRight" => pos.step(1, 0),
                                "ArrowUp" => pos.step(0, -1),
                                "ArrowDown" => pos.step(0, 1),
                                "Home" => AlignPos::TopLeft,
                                "End" => AlignPos::BottomRight,
                                _ => return false,
                            };
                            cb_k(s, a, next);
                            let (nc, nr) = next.coords();
                            a.focus(format!("{k_root}:{nc}-{nr}"));
                            true
                        },
                    );
                }
                r_el = r_el.child(pressable(t, cell, self.disabled));
            }
            grid = grid.child(r_el);
        }
        grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn align_pos_steps_and_clamps_in_grid() {
        assert_eq!(AlignPos::Center.step(-1, -1), AlignPos::TopLeft);
        assert_eq!(AlignPos::TopLeft.step(-1, -1), AlignPos::TopLeft);
        assert_eq!(AlignPos::BottomRight.step(1, 1), AlignPos::BottomRight);
        assert_eq!(AlignPos::from_coords(2, 1), AlignPos::CenterRight);
    }
}
