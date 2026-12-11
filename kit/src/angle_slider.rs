//! Directional [`AngleSlider`] dial: circular compass dial with rotating needle, pointer drag,
//! `Shift` 15° snap, and
//! keyboard stepping.

use std::f32::consts::TAU;
use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Cap, Cursor, Cx, DragEvent, El, Family, Key, KeyEvent, Path, Point, Rect,
    Role, col, el, path, text,
};

use crate::color_wheel::angle_from_point;
use crate::look::{Handler, pressable};

/// Interactive directional angle dial (`0°..360°`).
pub struct AngleSlider<S> {
    key: Key,
    label: String,
    angle: f32,
    size: f32,
    disabled: bool,
    on_change: Option<Handler<S, f32>>,
}

impl<S: 'static> AngleSlider<S> {
    /// Creates an angle slider at `angle` degrees (`0°` points right, increasing clockwise).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, angle: f32) -> AngleSlider<S> {
        AngleSlider {
            key: key.into(),
            label: label.into(),
            angle: angle.rem_euclid(360.0),
            size: 86.0,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the dial diameter in logical px (default `86.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(56.0, 160.0);
        self
    }

    /// Disables pointer and keyboard interaction when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new angle in degrees `[0.0, 360.0)`.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the angle slider element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let sz = self.size;
        let center = sz * 0.5;
        let r = center - 10.0;
        let rad = (self.angle / 360.0) * TAU;
        let tip = Point::new(center + r * rad.cos(), center + r * rad.sin());
        let view = Rect::new(0.0, 0.0, sz, sz);

        // Cardinal tick marks at 0°, 90°, 180°, 270°
        let mut ticks = Path::new();
        for deg in [0.0_f32, 90.0, 180.0, 270.0] {
            let a = deg.to_radians();
            let outer = center - 3.0;
            let inner = center - 8.0;
            ticks.move_to(Point::new(
                center + inner * a.cos(),
                center + inner * a.sin(),
            ));
            ticks.line_to(Point::new(
                center + outer * a.cos(),
                center + outer * a.sin(),
            ));
        }

        let mut needle = Path::new();
        needle.move_to(Point::new(center, center));
        needle.line_to(tip);

        let mut dial = el()
            .key(self.key)
            .role(Role::Slider)
            .label(self.label.clone())
            .range(f64::from(self.angle), 0.0, 360.0, 5.0)
            .value_text(format!("{:.0}°", self.angle))
            .size(sz, sz)
            .shrink(0.0)
            .radius(sz * 0.5)
            .fill(c.sunken)
            .border(1.0, c.line_strong)
            .child(
                path(ticks)
                    .view_box(view)
                    .path_stroke(c.text_faint, 1.2)
                    .stroke_cap(Cap::Round)
                    .size(sz, sz)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(needle)
                    .view_box(view)
                    .path_stroke(c.accent, 2.2)
                    .stroke_cap(Cap::Round)
                    .size(sz, sz)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                el().absolute()
                    .left(center - 3.0)
                    .top(center - 3.0)
                    .size(6.0, 6.0)
                    .radius(3.0)
                    .fill(c.accent),
            )
            .child(
                el().absolute()
                    .left(tip.x - 4.0)
                    .top(tip.y - 4.0)
                    .size(8.0, 8.0)
                    .radius(4.0)
                    .fill(c.accent),
            );

        if !self.disabled
            && let Some(cb) = self.on_change
        {
            let cb_drag = Rc::clone(&cb);
            let cb_adj = Rc::clone(&cb);
            let cur = self.angle;
            dial = dial
                .cursor(Cursor::Pointer)
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let deg = angle_from_point(ev.at, ev.size.w.max(1.0), ev.size.h.max(1.0));
                    cb_drag(s, a, deg.round().rem_euclid(360.0));
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let step = if ev.mods.shift { 15.0 } else { 5.0 };
                    let next = match ev.key.as_str() {
                        "ArrowRight" | "ArrowUp" => (cur + step).rem_euclid(360.0),
                        "ArrowLeft" | "ArrowDown" => (cur - step).rem_euclid(360.0),
                        _ => return false,
                    };
                    cb(s, a, next);
                    true
                })
                .on_adjust_with(move |s, a, adjust| {
                    let next = match adjust {
                        Adjust::Increment => (cur + 5.0).rem_euclid(360.0),
                        Adjust::Decrement => (cur - 5.0).rem_euclid(360.0),
                        Adjust::Set(v) if v.is_finite() => {
                            (v.rem_euclid(360.0) as f32).rem_euclid(360.0)
                        }
                        Adjust::Set(_) => return,
                    };
                    cb_adj(s, a, next);
                });
        }

        col()
            .align(Align::Center)
            .gap(6.0)
            .child(pressable(t, dial, self.disabled))
            .child(
                text(format!("{} · {:.0}°", self.label, self.angle))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_slider_normalizes_negative_and_overflow_degrees() {
        assert_eq!(AngleSlider::<()>::new("a", "Dir", -45.0).angle, 315.0);
        assert_eq!(AngleSlider::<()>::new("a", "Dir", 405.0).angle, 45.0);
    }
}
