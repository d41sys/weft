//! Interactive before/after [`CompareSlider`] (inspired by Photoshop, Figma, and visual diff
//! tools): drags a vertical split divider across two overlaid surfaces (`before` and `after`) with
//! corner labels, circular handle, and Left/Right keyboard stepping.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Builtin, Color, Cursor, Cx, DragEvent, El, Key, KeyEvent, Role, el, icon,
    row, text,
};

use crate::look::{Handler, pressable};

/// Interactive before/after split comparison viewport.
pub struct CompareSlider<S> {
    key: Key,
    label: String,
    ratio: f32,
    width: f32,
    height: f32,
    before_label: Option<String>,
    after_label: Option<String>,
    before: El<S>,
    after: El<S>,
    on_change: Option<Handler<S, f32>>,
}

impl<S: 'static> CompareSlider<S> {
    /// Creates a before/after comparator at split `ratio` (`0.0..=1.0`).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        ratio: f32,
        before: El<S>,
        after: El<S>,
    ) -> CompareSlider<S> {
        CompareSlider {
            key: key.into(),
            label: label.into(),
            ratio: ratio.clamp(0.05, 0.95),
            width: 360.0,
            height: 164.0,
            before_label: Some("Before".to_string()),
            after_label: Some("After".to_string()),
            before,
            after,
            on_change: None,
        }
    }

    /// Sets the viewport dimensions in logical px (default `360 × 164`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(160.0);
        self.height = height.max(96.0);
        self
    }

    /// Sets optional corner pill labels for the before and after layers.
    pub fn labels(mut self, before: impl Into<String>, after: impl Into<String>) -> Self {
        self.before_label = Some(before.into());
        self.after_label = Some(after.into());
        self
    }

    /// Called with the updated split ratio (`0.05..=0.95`).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the before/after comparison element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let w = self.width;
        let h = self.height;
        let split_x = (self.ratio * w).round();

        let badge = |words: String| {
            row()
                .h(20.0)
                .pad_xy(7.0, 0.0)
                .align(Align::Center)
                .radius(4.0)
                .fill(c.raised.with_alpha(0.88))
                .border(1.0, c.line)
                .child(
                    text(words)
                        .font_size(11.0)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
        };

        let after_layer = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(w, h)
            .child(self.after);

        let before_clip = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(split_x, h)
            .clip()
            .child(el().size(w, h).child(self.before));

        let divider = el()
            .absolute()
            .left(split_x - 1.0)
            .top(0.0)
            .size(2.0, h)
            .fill(Color::WHITE.with_alpha(0.9));

        let handle = row()
            .absolute()
            .left(split_x - 14.0)
            .top((h - 28.0) * 0.5)
            .size(28.0, 28.0)
            .radius(14.0)
            .fill(c.raised)
            .border(1.5, c.text_strong)
            .center()
            .gap(0.0)
            .child(
                icon(Builtin::ChevronLeft)
                    .size(10.0)
                    .color(c.text_strong)
                    .el(),
            )
            .child(
                icon(Builtin::ChevronRight)
                    .size(10.0)
                    .color(c.text_strong)
                    .el(),
            );

        let mut frame = el()
            .key(self.key)
            .role(Role::Slider)
            .label(self.label)
            .range(f64::from(self.ratio), 0.05, 0.95, 0.05)
            .value_text(format!("{:.0}%", self.ratio * 100.0))
            .size(w, h)
            .shrink(0.0)
            .radius(t.radii.medium)
            .border(1.0, c.line)
            .clip()
            .cursor(Cursor::ResizeX)
            .child(after_layer)
            .child(before_clip)
            .child(divider)
            .child(handle);

        if let Some(bl) = self.before_label {
            frame = frame.child(badge(bl).absolute().left(10.0).top(10.0));
        }
        if let Some(al) = self.after_label {
            frame = frame.child(badge(al).absolute().right(10.0).top(10.0));
        }

        if let Some(cb) = self.on_change {
            let cb_d = Rc::clone(&cb);
            let cb_adj = Rc::clone(&cb);
            let cur = self.ratio;
            frame = frame
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let r = (ev.at.x / ev.size.w.max(1.0)).clamp(0.05, 0.95);
                    cb_d(s, a, r);
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let step = if ev.mods.shift { 0.1 } else { 0.05 };
                    let next = match ev.key.as_str() {
                        "ArrowRight" => (cur + step).clamp(0.05, 0.95),
                        "ArrowLeft" => (cur - step).clamp(0.05, 0.95),
                        "Home" => 0.05,
                        "End" => 0.95,
                        _ => return false,
                    };
                    cb(s, a, next);
                    true
                })
                .on_adjust_with(move |s, a, adjust| {
                    let next = match adjust {
                        Adjust::Increment => (cur + 0.05).clamp(0.05, 0.95),
                        Adjust::Decrement => (cur - 0.05).clamp(0.05, 0.95),
                        Adjust::Set(v) if v.is_finite() => (v as f32).clamp(0.05, 0.95),
                        Adjust::Set(_) => return,
                    };
                    cb_adj(s, a, next);
                });
        }

        pressable(t, frame, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_slider_clamps_ratio() {
        let lo = CompareSlider::<()>::new("c", "Compare", -1.0, el(), el());
        assert_eq!(lo.ratio, 0.05);
        let hi = CompareSlider::<()>::new("c", "Compare", 2.0, el(), el());
        assert_eq!(hi.ratio, 0.95);
    }
}
