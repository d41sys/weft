//! Interactive cubic-Bézier easing [`CurveEditor`] (inspired by Blender F-Curves, After Effects
//! Graph Editor, and DevTools easing editor): 2D coordinate grid, smooth GPU vector curve,
//! tangent stems, draggable P1 / P2 control handles, and preset chips.

use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, Cursor, Cx, DragEvent, El, Family, Key, KeyEvent, Path, Point, Rect,
    Role, col, el, path, row, text,
};

use crate::look::{Handler, held_surface, hover_surface, pressable, quick};

/// Cubic-Bézier easing parameters `(x1, y1, x2, y2)` from `(0, 0)` to `(1, 1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    /// First control point X (`0.0..=1.0`).
    pub x1: f32,
    /// First control point Y (may overshoot outside `0.0..=1.0`).
    pub y1: f32,
    /// Second control point X (`0.0..=1.0`).
    pub x2: f32,
    /// Second control point Y (may overshoot outside `0.0..=1.0`).
    pub y2: f32,
}

impl CubicBezier {
    /// Creates a cubic-Bézier curve with clamped X handles.
    pub fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> CubicBezier {
        CubicBezier {
            x1: x1.clamp(0.0, 1.0),
            y1: y1.clamp(-0.35, 1.35),
            x2: x2.clamp(0.0, 1.0),
            y2: y2.clamp(-0.35, 1.35),
        }
    }

    /// Standard CSS `ease` (`0.25, 0.1, 0.25, 1.0`).
    pub const EASE: CubicBezier = CubicBezier {
        x1: 0.25,
        y1: 0.10,
        x2: 0.25,
        y2: 1.00,
    };

    /// Snappy `ease-out` (`0.16, 1.0, 0.3, 1.0`).
    pub const EASE_OUT: CubicBezier = CubicBezier {
        x1: 0.16,
        y1: 1.00,
        x2: 0.30,
        y2: 1.00,
    };

    /// Lively spring overshoot (`0.34, 1.30, 0.64, 1.0`).
    pub const SPRING: CubicBezier = CubicBezier {
        x1: 0.34,
        y1: 1.30,
        x2: 0.64,
        y2: 1.00,
    };

    /// Linear (`0.0, 0.0, 1.0, 1.0`).
    pub const LINEAR: CubicBezier = CubicBezier {
        x1: 0.0,
        y1: 0.0,
        x2: 1.0,
        y2: 1.0,
    };

    /// Evaluates the parametric point `(x(t), y(t))` at `t` in `0.0..=1.0`.
    pub fn sample(self, t: f32) -> (f32, f32) {
        let t = t.clamp(0.0, 1.0);
        let u = 1.0 - t;
        let tt = t * t;
        let uu = u * u;
        let x = 3.0 * uu * t * self.x1 + 3.0 * u * tt * self.x2 + tt * t;
        let y = 3.0 * uu * t * self.y1 + 3.0 * u * tt * self.y2 + tt * t;
        (x, y)
    }

    /// Formats as CSS `cubic-bezier(x1, y1, x2, y2)`.
    pub fn to_css(self) -> String {
        format!(
            "cubic-bezier({:.2}, {:.2}, {:.2}, {:.2})",
            self.x1, self.y1, self.x2, self.y2
        )
    }
}

/// Interactive cubic-Bézier curve graph with draggable P1 & P2 handles and easing presets.
pub struct CurveEditor<S> {
    key: Key,
    value: CubicBezier,
    width: f32,
    height: f32,
    on_change: Option<Handler<S, CubicBezier>>,
}

impl<S: 'static> CurveEditor<S> {
    /// Creates a curve editor displaying `value`.
    pub fn new(key: impl Into<Key>, value: CubicBezier) -> CurveEditor<S> {
        CurveEditor {
            key: key.into(),
            value,
            width: 280.0,
            height: 176.0,
            on_change: None,
        }
    }

    /// Sets the canvas dimensions in logical px (default `280 × 176`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(160.0);
        self.height = height.max(120.0);
        self
    }

    /// Called whenever either control handle is dragged or a preset is selected.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, CubicBezier) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the curve editor element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let w = self.width;
        let h = self.height;
        let pad_x = 24.0;
        let pad_y = 26.0;
        let inner_w = (w - pad_x * 2.0).max(40.0);
        let inner_h = (h - pad_y * 2.0).max(40.0);
        let view = Rect::new(0.0, 0.0, w, h);

        let to_pt =
            |nx: f32, ny: f32| Point::new(pad_x + nx * inner_w, pad_y + (1.0 - ny) * inner_h);
        let p0 = to_pt(0.0, 0.0);
        let p1 = to_pt(self.value.x1, self.value.y1);
        let p2 = to_pt(self.value.x2, self.value.y2);
        let p3 = to_pt(1.0, 1.0);

        // Background grid lines
        let mut grid_path = Path::new();
        for i in 0..=4 {
            let f = i as f32 / 4.0;
            let gx = pad_x + f * inner_w;
            let gy = pad_y + f * inner_h;
            grid_path.move_to(Point::new(gx, pad_y));
            grid_path.line_to(Point::new(gx, pad_y + inner_h));
            grid_path.move_to(Point::new(pad_x, gy));
            grid_path.line_to(Point::new(pad_x + inner_w, gy));
        }

        // Diagonal linear reference line
        let mut diag_path = Path::new();
        diag_path.move_to(p0);
        diag_path.line_to(p3);

        // Handle tangent stems
        let mut stems = Path::new();
        stems.move_to(p0);
        stems.line_to(p1);
        stems.move_to(p3);
        stems.line_to(p2);

        // Smooth 48-segment GPU cubic-Bézier curve
        let mut curve = Path::new();
        curve.move_to(p0);
        let steps = 48;
        for i in 1..=steps {
            let s = i as f32 / steps as f32;
            let (sx, sy) = self.value.sample(s);
            curve.line_to(to_pt(sx, sy));
        }

        let mut canvas = el()
            .key(format!("{key_str}:canvas"))
            .size(w, h)
            .shrink(0.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .child(
                path(grid_path)
                    .view_box(view)
                    .path_stroke(c.line.with_alpha(0.6), 1.0)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(diag_path)
                    .view_box(view)
                    .path_stroke(c.line_strong, 1.0)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(stems)
                    .view_box(view)
                    .path_stroke(c.text_muted.with_alpha(0.75), 1.25)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(curve)
                    .view_box(view)
                    .path_stroke(c.accent, 2.5)
                    .stroke_cap(Cap::Round)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            // Fixed endpoints P0 and P3
            .child(
                el().absolute()
                    .left(p0.x - 4.0)
                    .top(p0.y - 4.0)
                    .size(8.0, 8.0)
                    .radius(4.0)
                    .fill(c.raised)
                    .border(1.5, c.text_muted),
            )
            .child(
                el().absolute()
                    .left(p3.x - 4.0)
                    .top(p3.y - 4.0)
                    .size(8.0, 8.0)
                    .radius(4.0)
                    .fill(c.raised)
                    .border(1.5, c.text_muted),
            );

        // Draggable P1 and P2 handles (drag anywhere on canvas moves nearest handle)
        let cur = self.value;
        if let Some(cb) = &self.on_change {
            let cb = Rc::clone(cb);
            canvas = canvas
                .cursor(Cursor::Crosshair)
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let nx = ((ev.at.x - pad_x) / inner_w).clamp(0.0, 1.0);
                    let ny = (1.0 - (ev.at.y - pad_y) / inner_h).clamp(-0.35, 1.35);
                    let d1 = (nx - cur.x1).hypot(ny - cur.y1);
                    let d2 = (nx - cur.x2).hypot(ny - cur.y2);
                    let next = if d1 <= d2 {
                        CubicBezier::new(nx, ny, cur.x2, cur.y2)
                    } else {
                        CubicBezier::new(cur.x1, cur.y1, nx, ny)
                    };
                    cb(s, a, next);
                });
        }

        // Focusable, keyboard-operable handle dots P1 (success) and P2 (warning)
        let p1_key = format!("{key_str}:p1");
        let p2_key = format!("{key_str}:p2");
        let mut p1_dot = el()
            .key(p1_key.clone())
            .role(Role::Slider)
            .label("Control point 1")
            .value_text(format!("x {:.2}, y {:.2}", cur.x1, cur.y1))
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .absolute()
            .left(p1.x - 6.5)
            .top(p1.y - 6.5)
            .size(13.0, 13.0)
            .radius(6.5)
            .fill(c.success)
            .border(2.0, Color::WHITE);
        let mut p2_dot = el()
            .key(p2_key.clone())
            .role(Role::Slider)
            .label("Control point 2")
            .value_text(format!("x {:.2}, y {:.2}", cur.x2, cur.y2))
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .absolute()
            .left(p2.x - 6.5)
            .top(p2.y - 6.5)
            .size(13.0, 13.0)
            .radius(6.5)
            .fill(c.warning)
            .border(2.0, Color::WHITE);
        if let Some(cb) = &self.on_change {
            let p1_cb = Rc::clone(cb);
            let p2_target = p2_key;
            p1_dot = p1_dot.on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let step = if ev.mods.shift { 0.01 } else { 0.05 };
                let next = match ev.key.as_str() {
                    "ArrowLeft" => CubicBezier::new(cur.x1 - step, cur.y1, cur.x2, cur.y2),
                    "ArrowRight" => CubicBezier::new(cur.x1 + step, cur.y1, cur.x2, cur.y2),
                    "ArrowUp" => CubicBezier::new(cur.x1, cur.y1 + step, cur.x2, cur.y2),
                    "ArrowDown" => CubicBezier::new(cur.x1, cur.y1 - step, cur.x2, cur.y2),
                    "Home" => CubicBezier::new(0.0, 0.0, cur.x2, cur.y2),
                    "End" => CubicBezier::new(1.0, 1.0, cur.x2, cur.y2),
                    "2" => {
                        a.focus(p2_target.clone());
                        return true;
                    }
                    _ => return false,
                };
                p1_cb(s, a, next);
                true
            });

            let p2_cb = Rc::clone(cb);
            let p1_target = p1_key;
            p2_dot = p2_dot.on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let step = if ev.mods.shift { 0.01 } else { 0.05 };
                let next = match ev.key.as_str() {
                    "ArrowLeft" => CubicBezier::new(cur.x1, cur.y1, cur.x2 - step, cur.y2),
                    "ArrowRight" => CubicBezier::new(cur.x1, cur.y1, cur.x2 + step, cur.y2),
                    "ArrowUp" => CubicBezier::new(cur.x1, cur.y1, cur.x2, cur.y2 + step),
                    "ArrowDown" => CubicBezier::new(cur.x1, cur.y1, cur.x2, cur.y2 - step),
                    "Home" => CubicBezier::new(cur.x1, cur.y1, 0.0, 0.0),
                    "End" => CubicBezier::new(cur.x1, cur.y1, 1.0, 1.0),
                    "1" => {
                        a.focus(p1_target.clone());
                        return true;
                    }
                    _ => return false,
                };
                p2_cb(s, a, next);
                true
            });
        }
        canvas = canvas.child(p1_dot).child(p2_dot);

        let presets = [
            ("Ease", CubicBezier::EASE),
            ("Ease-out", CubicBezier::EASE_OUT),
            ("Spring", CubicBezier::SPRING),
            ("Linear", CubicBezier::LINEAR),
        ];
        let mut preset_row = row().w_full().gap(6.0);
        for (i, (name, bez)) in presets.into_iter().enumerate() {
            let active = (self.value.x1 - bez.x1).abs() < 0.02
                && (self.value.y1 - bez.y1).abs() < 0.02
                && (self.value.x2 - bez.x2).abs() < 0.02
                && (self.value.y2 - bez.y2).abs() < 0.02;
            let mut chip = row()
                .key(format!("{key_str}:pre:{i}"))
                .role(Role::Button)
                .label(name)
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .align(Align::Center)
                .radius(4.0)
                .fill(if active { c.accent } else { c.sunken })
                .border(1.0, if active { c.accent } else { c.line })
                .hover_fill(if active {
                    c.accent_hover
                } else {
                    hover_surface(t, c.sunken)
                })
                .pressed_fill(if active {
                    c.accent_hover
                } else {
                    held_surface(t, c.sunken)
                })
                .animate(quick(t))
                .child(
                    text(name)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if active { c.on_accent } else { c.text_body })
                        .wrap(false),
                );
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                chip = chip.on_press_with(move |s, a| cb(s, a, bez));
            }
            preset_row = preset_row.child(pressable(t, chip, false));
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Easing curve editor")
            .gap(8.0)
            .child(canvas)
            .child(
                text(self.value.to_css())
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            )
            .child(preset_row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubic_bezier_samples_endpoints_and_midpoint() {
        let lin = CubicBezier::LINEAR;
        assert_eq!(lin.sample(0.0), (0.0, 0.0));
        assert_eq!(lin.sample(1.0), (1.0, 1.0));
        let (mx, my) = lin.sample(0.5);
        assert!((mx - 0.5).abs() < 1e-5 && (my - 0.5).abs() < 1e-5);
        assert!(CubicBezier::SPRING.sample(0.5).1 > 0.5);
    }
}
