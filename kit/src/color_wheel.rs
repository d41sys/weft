//! Circular GPU vector [`ColorWheel`] hue ring: smooth 36-segment hue ring, pointer drag around
//! the circumference,
//! keyboard Left/Right hue stepping, and centered live swatch readout.

use std::f32::consts::TAU;
use std::rc::Rc;

use weft::{
    Act, Adjust, Cap, Color, Cursor, Cx, DragEvent, El, Family, Key, KeyEvent, Path, Point, Rect,
    Role, col, el, path, text,
};

use crate::color_picker::Hsv;
use crate::look::{Handler, pressable};

/// Computes hue angle in degrees `[0.0, 360.0)` from pointer point `pt` inside a box of `size`.
pub fn angle_from_point(pt: Point, w: f32, h: f32) -> f32 {
    let dx = pt.x - w * 0.5;
    let dy = pt.y - h * 0.5;
    dy.atan2(dx).to_degrees().rem_euclid(360.0)
}

/// Interactive circular hue color wheel (`0..360°`) with drag scrubbing and keyboard stepping.
pub struct ColorWheel<S> {
    key: Key,
    label: String,
    hue: f32,
    size: f32,
    thickness: f32,
    disabled: bool,
    on_change: Option<Handler<S, f32>>,
}

impl<S: 'static> ColorWheel<S> {
    /// Creates a color wheel initialized to `hue` degrees (`0.0..360.0`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, hue: f32) -> ColorWheel<S> {
        ColorWheel {
            key: key.into(),
            label: label.into(),
            hue: hue.rem_euclid(360.0),
            size: 136.0,
            thickness: 16.0,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the outer diameter in logical px (default `136.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(84.0, 240.0);
        self
    }

    /// Sets the ring thickness in logical px (default `16.0`).
    pub fn thickness(mut self, px: f32) -> Self {
        self.thickness = px.clamp(10.0, 28.0);
        self
    }

    /// Disables pointer and keyboard interaction when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called whenever the user drags or steps to a new hue angle in degrees `[0, 360)`.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the circular hue wheel element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let sz = self.size;
        let center = sz * 0.5;
        let radius = (sz - self.thickness - 6.0) * 0.5;
        let view = Rect::new(0.0, 0.0, sz, sz);
        let pure = Hsv::new(self.hue, 1.0, 1.0, 1.0).to_color();

        let mut wheel = el()
            .key(self.key)
            .role(Role::Slider)
            .label(self.label)
            .range(f64::from(self.hue), 0.0, 360.0, 5.0)
            .value_text(format!("{:.0}°", self.hue))
            .size(sz, sz)
            .shrink(0.0)
            .radius(sz * 0.5);

        // 36 overlapping 11.5° arc segments for a seamless GPU hue wheel
        let segments = 36;
        let step_deg = 360.0 / segments as f32;
        let overlap_rad = (step_deg + 2.0).to_radians();
        for i in 0..segments {
            let deg = i as f32 * step_deg;
            let start_rad = deg.to_radians();
            let seg_col = Hsv::new(deg + step_deg * 0.5, 1.0, 1.0, 1.0).to_color();
            let mut p = Path::new();
            p.arc(
                Point::new(center, center),
                radius,
                radius,
                start_rad,
                overlap_rad,
            );
            wheel = wheel.child(
                path(p)
                    .view_box(view)
                    .path_stroke(seg_col, self.thickness)
                    .stroke_cap(Cap::Butt)
                    .size(sz, sz)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            );
        }

        // Center live swatch & degree readout
        let inner_d = (sz - self.thickness * 2.0 - 18.0).max(40.0);
        wheel = wheel.child(
            col()
                .absolute()
                .left((sz - inner_d) * 0.5)
                .top((sz - inner_d) * 0.5)
                .size(inner_d, inner_d)
                .radius(inner_d * 0.5)
                .fill(c.sunken)
                .border(1.0, c.line)
                .center()
                .gap(3.0)
                .child(
                    el().size(18.0, 18.0)
                        .radius(9.0)
                        .fill(pure)
                        .border(1.0, c.line),
                )
                .child(
                    text(format!("{:.0}°", self.hue))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                ),
        );

        // Circumference thumb
        let rad = (self.hue / 360.0) * TAU;
        let thumb_sz = (self.thickness + 2.0).clamp(14.0, 22.0);
        let tx = center + radius * rad.cos() - thumb_sz * 0.5;
        let ty = center + radius * rad.sin() - thumb_sz * 0.5;
        wheel = wheel.child(
            el().absolute()
                .left(tx)
                .top(ty)
                .size(thumb_sz, thumb_sz)
                .radius(thumb_sz * 0.5)
                .fill(pure)
                .border(2.5, Color::WHITE),
        );

        if !self.disabled
            && let Some(cb) = self.on_change
        {
            let cb_drag = Rc::clone(&cb);
            let cb_adj = Rc::clone(&cb);
            let cur_hue = self.hue;
            wheel = wheel
                .cursor(Cursor::Pointer)
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let deg = angle_from_point(ev.at, ev.size.w.max(1.0), ev.size.h.max(1.0));
                    cb_drag(s, a, deg);
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let step = if ev.mods.shift { 15.0 } else { 5.0 };
                    let next = match ev.key.as_str() {
                        "ArrowRight" | "ArrowUp" => (cur_hue + step).rem_euclid(360.0),
                        "ArrowLeft" | "ArrowDown" => (cur_hue - step).rem_euclid(360.0),
                        _ => return false,
                    };
                    cb(s, a, next);
                    true
                })
                .on_adjust_with(move |s, a, adjust| {
                    let next = match adjust {
                        Adjust::Increment => (cur_hue + 5.0).rem_euclid(360.0),
                        Adjust::Decrement => (cur_hue - 5.0).rem_euclid(360.0),
                        Adjust::Set(v) if v.is_finite() => {
                            (v.rem_euclid(360.0) as f32).rem_euclid(360.0)
                        }
                        Adjust::Set(_) => return,
                    };
                    cb_adj(s, a, next);
                });
        }

        pressable(t, wheel, self.disabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_from_point_maps_cardinal_directions() {
        assert!((angle_from_point(Point::new(100.0, 50.0), 100.0, 100.0) - 0.0).abs() < 1e-3);
        assert!((angle_from_point(Point::new(50.0, 100.0), 100.0, 100.0) - 90.0).abs() < 1e-3);
        assert!((angle_from_point(Point::new(0.0, 50.0), 100.0, 100.0) - 180.0).abs() < 1e-3);
        assert!((angle_from_point(Point::new(50.0, 0.0), 100.0, 100.0) - 270.0).abs() < 1e-3);
    }
}
