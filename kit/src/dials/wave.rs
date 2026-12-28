//! A slider whose filled part is a wave.

use std::f32::consts::PI;
use std::rc::Rc;

use weft::{Act, Align, Cursor, Cx, El, Family, Key, Path, Point, Rect, col, el, path, row, text};

use super::{Node, Scale, groove, slider_node};
use crate::look::{Handler, slip_spring};
use crate::slider::SliderEvent;

/// Generates GPU path vertices for a sine-wave active segment from `0.0..active_x`.
pub fn wave_track_points(active_x: f32, mid_y: f32, amplitude: f32, steps: usize) -> Vec<Point> {
    let steps = steps.max(4);
    let active_x = active_x.max(0.0);
    (0..=steps)
        .map(|i| {
            let u = i as f32 / steps as f32;
            let x = u * active_x;
            let env = (u * PI).sin().powf(0.45);
            let y = mid_y + (x * 0.19).sin() * amplitude * env;
            Point::new(x, y)
        })
        .collect()
}

/// A slider whose active track ripples as a smooth GPU vector sine
/// curve while the remaining track stays crisp and flat, with clickable detent steps.
pub struct WaveSlider<S> {
    key: Key,
    label: String,
    value: f32,
    on_change: Option<Handler<S, f32>>,
}

impl<S: 'static> WaveSlider<S> {
    /// Creates a wave slider with normalized `value` (`0.0..=1.0`).
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f32) -> WaveSlider<S> {
        WaveSlider {
            key: key.into(),
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            on_change: None,
        }
    }

    /// Called with the new normalized value (`0.0..=1.0`).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the wave slider element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let w = 260.0_f32;
        let h = 28.0_f32;
        let mid_y = h * 0.5;
        let active_x = (self.value * (w - 16.0) + 8.0).clamp(8.0, w - 8.0);

        let wave_pts = wave_track_points(active_x, mid_y, 5.2, 36);
        let mut wave_path = Path::new();
        if let Some(&first) = wave_pts.first() {
            wave_path.move_to(first);
            for &pt in &wave_pts[1..] {
                wave_path.line_to(pt);
            }
        }
        let mut flat_path = Path::new();
        flat_path.move_to(Point::new(active_x, mid_y));
        flat_path.line_to(Point::new(w, mid_y));

        let view = Rect::new(0.0, 0.0, w, h);
        let mut hit_strip = row().absolute().left(0.0).top(0.0).size(w, h);
        for i in 0..=10 {
            let v = i as f32 / 10.0;
            let mut seg = el()
                .key(format!("{}:s{i}", self.key))
                .grow(1.0)
                .h_full()
                .a11y_hidden(true);
            if let Some(cb) = &self.on_change {
                let f = Rc::clone(cb);
                seg = seg
                    .cursor(Cursor::Pointer)
                    .on_press_with(move |s, a| f(s, a, v));
            }
            hit_strip = hit_strip.child(seg);
        }

        let track = el()
            .size(w, h)
            .shrink(0.0)
            .child(
                path(flat_path)
                    .view_box(view)
                    .path_stroke(groove(t), 2.5)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                path(wave_path)
                    .view_box(view)
                    .path_stroke(c.accent, 2.5)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            )
            .child(
                el().absolute()
                    .left(active_x - 7.0)
                    .top(mid_y - 7.0)
                    .size(14.0, 14.0)
                    .radius(t.radii.pill)
                    .fill(c.raised)
                    .border(2.0, c.accent)
                    .animate(slip_spring()),
            )
            .child(hit_strip);

        let percent = format!("{}%", (self.value * 100.0).round() as u32);
        let emit = self.on_change.map(|f| {
            Rc::new(move |s: &mut S, a: &mut Act, ev: SliderEvent| {
                if let SliderEvent::Step(to) = ev {
                    f(s, a, (to / 100.0) as f32);
                }
            }) as Handler<S, SliderEvent>
        });
        // One stop for the keyboard; the words end where the track does.
        // The wave is drawn from the left in every script, so the keys and the strip are too.
        let root = col()
            .key(self.key)
            .dir(weft::Direction::Ltr)
            .w(w)
            .gap(6.0)
            .radius(t.radii.small);
        let slider = slider_node(
            t,
            root,
            self.label.clone(),
            Node {
                scale: Scale::new(0.0, 100.0, 10.0),
                value: f64::from(self.value * 100.0),
                words: percent.clone(),
                disabled: false,
                dragging: false,
                emit,
            },
        )
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .child(
                    text(self.label)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong)
                        .grow(1.0),
                )
                .child(
                    text(percent)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.accent),
                ),
        )
        .child(track);
        row().w_full().center().child(slider)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_track_points_span_from_zero_to_active_x() {
        let pts = wave_track_points(180.0, 14.0, 5.0, 20);
        assert_eq!(pts.len(), 21);
        assert!((pts[0].x - 0.0).abs() < 1e-3);
        assert!((pts[20].x - 180.0).abs() < 1e-3);
    }
}
