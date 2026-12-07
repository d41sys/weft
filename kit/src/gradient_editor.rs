//! Multi-stop [`GradientEditor`]:
//! renders a live GPU linear gradient bar with draggable stop pins along `0..100%`, active stop
//! selection, stop position readout, and palette presets.

use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Color, Cursor, Cx, DragEvent, El, Family, Key, KeyEvent, Role, col, el,
    row, text,
};

use crate::look::{Handler, held_surface, hover_surface, pressable, quick};

/// One color stop in a [`GradientEditor`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// Normalized position along the ramp (`0.0..=1.0`).
    pub pos: f32,
    /// sRGB stop color.
    pub color: Color,
}

impl GradientStop {
    /// Creates a gradient stop clamped to `0.0..=1.0`.
    pub fn new(pos: f32, color: Color) -> GradientStop {
        GradientStop {
            pos: pos.clamp(0.0, 1.0),
            color,
        }
    }
}

/// Interactive multi-stop gradient ramp editor.
pub struct GradientEditor<S> {
    key: Key,
    stops: Vec<GradientStop>,
    selected: usize,
    width: f32,
    on_change: Option<Handler<S, Vec<GradientStop>>>,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> GradientEditor<S> {
    /// Creates a gradient editor from `stops`.
    pub fn new(
        key: impl Into<Key>,
        stops: impl IntoIterator<Item = GradientStop>,
    ) -> GradientEditor<S> {
        GradientEditor {
            key: key.into(),
            stops: stops.into_iter().collect(),
            selected: 0,
            width: 300.0,
            on_change: None,
            on_select: None,
        }
    }

    /// Sets the active stop index.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// Sets the ramp width in logical px (default `300.0`).
    pub fn width(mut self, px: f32) -> Self {
        self.width = px.max(180.0);
        self
    }

    /// Called with the updated stop vector whenever a stop is dragged or a preset is applied.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Vec<GradientStop>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Called when the user selects a stop pin.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the gradient editor element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let w = self.width;
        let mut sorted: Vec<(f32, Color)> = self.stops.iter().map(|s| (s.pos, s.color)).collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
        if sorted.len() < 2 {
            sorted = vec![(0.0, c.accent), (1.0, c.success)];
        }

        let bar = el()
            .size(w, 28.0)
            .radius(t.radii.small)
            .border(1.0, c.line)
            .linear_gradient(90.0, sorted);

        // Movable stop pins track
        let pin_w = 14.0;
        let mut track = el().size(w, 22.0);
        let stops_orig = self.stops.clone();
        let sel_idx = self.selected.min(self.stops.len().saturating_sub(1));
        if let Some(cb) = &self.on_change {
            let cb = Rc::clone(cb);
            let stops_drag = stops_orig.clone();
            track = track
                .cursor(Cursor::ResizeX)
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let nx = (ev.at.x / ev.size.w.max(1.0)).clamp(0.0, 1.0);
                    let mut next = stops_drag.clone();
                    if let Some(st) = next.get_mut(sel_idx) {
                        st.pos = nx;
                    }
                    cb(s, a, next);
                });
        }
        for (i, st) in self.stops.iter().enumerate() {
            let active = i == sel_idx;
            let x = (st.pos * (w - pin_w)).clamp(0.0, w - pin_w);
            let mut pin = el()
                .key(format!("{key_str}:stop:{i}"))
                .role(Role::Slider)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(format!("Stop {} position", i + 1))
                .range(f64::from(st.pos), 0.0, 1.0, 0.05)
                .value_text(format!("{:.0}%", st.pos * 100.0))
                .absolute()
                .left(x)
                .top(3.0)
                .size(pin_w, 16.0)
                .radius(4.0)
                .fill(st.color)
                .border(
                    if active { 2.0 } else { 1.0 },
                    if active { c.accent } else { Color::WHITE },
                );
            if let Some(sel_cb) = &self.on_select {
                let sel_cb = Rc::clone(sel_cb);
                pin = pin.on_press_with(move |s, a| sel_cb(s, a, i));
            }
            if let Some(cb) = &self.on_change {
                let cb_key = Rc::clone(cb);
                let sel_key = self.on_select.clone();
                let stops_key = stops_orig.clone();
                let pos = st.pos;
                pin = pin.on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.mods.ctrl || ev.mods.alt || ev.mods.cmd {
                        return false;
                    }
                    let step = if ev.mods.shift { 0.01 } else { 0.05 };
                    let next_pos = match ev.key.as_str() {
                        "ArrowLeft" | "ArrowDown" => (pos - step).clamp(0.0, 1.0),
                        "ArrowRight" | "ArrowUp" => (pos + step).clamp(0.0, 1.0),
                        "Home" => 0.0,
                        "End" => 1.0,
                        _ => return false,
                    };
                    if let Some(sel) = &sel_key {
                        sel(s, a, i);
                    }
                    let mut next = stops_key.clone();
                    if let Some(stop) = next.get_mut(i) {
                        stop.pos = next_pos;
                    }
                    cb_key(s, a, next);
                    true
                });

                let cb_adj = Rc::clone(cb);
                let sel_adj = self.on_select.clone();
                let stops_adj = stops_orig.clone();
                pin = pin.on_adjust_with(move |s, a, adjust| {
                    let next_pos = match adjust {
                        Adjust::Increment => (pos + 0.05).clamp(0.0, 1.0),
                        Adjust::Decrement => (pos - 0.05).clamp(0.0, 1.0),
                        Adjust::Set(v) => {
                            if !v.is_finite() {
                                return;
                            }
                            (v as f32).clamp(0.0, 1.0)
                        }
                    };
                    if let Some(sel) = &sel_adj {
                        sel(s, a, i);
                    }
                    let mut next = stops_adj.clone();
                    if let Some(stop) = next.get_mut(i) {
                        stop.pos = next_pos;
                    }
                    cb_adj(s, a, next);
                });
            }
            track = track.child(pressable(t, pin, false));
        }

        let active_pct = self.stops.get(sel_idx).map_or(0.0, |st| st.pos * 100.0);

        let presets: [(&str, Vec<GradientStop>); 3] = [
            (
                "Ocean",
                vec![
                    GradientStop::new(0.0, Color::rgba8(59, 130, 246, 255)),
                    GradientStop::new(0.55, Color::rgba8(20, 184, 166, 255)),
                    GradientStop::new(1.0, Color::rgba8(16, 185, 129, 255)),
                ],
            ),
            (
                "Sunset",
                vec![
                    GradientStop::new(0.0, Color::rgba8(245, 158, 11, 255)),
                    GradientStop::new(0.5, Color::rgba8(234, 88, 12, 255)),
                    GradientStop::new(1.0, Color::rgba8(185, 28, 28, 255)),
                ],
            ),
            (
                "Noir",
                vec![
                    GradientStop::new(0.0, Color::rgba8(24, 24, 27, 255)),
                    GradientStop::new(0.6, Color::rgba8(113, 113, 122, 255)),
                    GradientStop::new(1.0, Color::rgba8(244, 244, 245, 255)),
                ],
            ),
        ];
        let mut preset_row = row().w_full().gap(6.0).align(Align::Center);
        for (i, (name, ramp)) in presets.into_iter().enumerate() {
            let mut chip = row()
                .key(format!("{key_str}:pre:{i}"))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE)
                .label(name)
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .align(Align::Center)
                .radius(4.0)
                .fill(c.sunken)
                .border(1.0, c.line)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .animate(quick(t))
                .child(
                    text(name)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_body)
                        .wrap(false),
                );
            if let Some(cb) = &self.on_change {
                let cb = Rc::clone(cb);
                chip = chip.on_press_with(move |s, a| cb(s, a, ramp.clone()));
            }
            preset_row = preset_row.child(pressable(t, chip, false));
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Gradient editor")
            .w(w)
            .gap(6.0)
            .child(bar)
            .child(track)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .child(
                        text(format!("Stop {} · {:.0}%", sel_idx + 1, active_pct))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .grow(1.0),
                    )
                    .child(
                        text(format!("{} stops", self.stops.len()))
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(preset_row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_stop_clamps_position() {
        assert_eq!(GradientStop::new(-0.2, Color::BLACK).pos, 0.0);
        assert_eq!(GradientStop::new(1.5, Color::WHITE).pos, 1.0);
    }
}
