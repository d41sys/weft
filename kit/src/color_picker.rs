//! Clean HSV color picker with 2D saturation-value pad, rainbow hue bar, optional alpha bar,
//! hex readout, and clickable preset swatches.

use std::rc::Rc;

use weft::{
    Adjust, Align, Color, Cursor, Cx, DragEvent, El, Key, KeyEvent, Role, col, el, row, text,
    wrap_row,
};

use crate::card::{CardStyle, card_frame};
use crate::look::{Handler, Inset, Press, Pressing, overlay_radius, pressable};

/// Color represented in Hue (`0..360`), Saturation (`0..=1`), Value (`0..=1`), and Alpha (`0..=1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    /// Hue in degrees (`0.0..360.0`).
    pub h: f32,
    /// Saturation (`0.0..=1.0`).
    pub s: f32,
    /// Value / brightness (`0.0..=1.0`).
    pub v: f32,
    /// Opacity (`0.0..=1.0`).
    pub a: f32,
}

impl Hsv {
    /// Creates an HSVA color, clamping components to valid ranges.
    pub fn new(h: f32, s: f32, v: f32, a: f32) -> Hsv {
        Hsv {
            h: h.rem_euclid(360.0),
            s: s.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
            a: a.clamp(0.0, 1.0),
        }
    }

    /// Converts an sRGB [`Color`] into [`Hsv`].
    pub fn from_color(c: Color) -> Hsv {
        let r = c.r.clamp(0.0, 1.0);
        let g = c.g.clamp(0.0, 1.0);
        let b = c.b.clamp(0.0, 1.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let h = if d <= 1e-6 {
            0.0
        } else if (max - r).abs() <= 1e-6 {
            60.0 * (((g - b) / d).rem_euclid(6.0))
        } else if (max - g).abs() <= 1e-6 {
            60.0 * (((b - r) / d) + 2.0)
        } else {
            60.0 * (((r - g) / d) + 4.0)
        };
        let s = if max <= 1e-6 { 0.0 } else { d / max };
        Hsv::new(h, s, max, c.a)
    }

    /// Converts this [`Hsv`] back to an sRGB [`Color`].
    pub fn to_color(self) -> Color {
        let c = self.v * self.s;
        let x = c * (1.0 - (((self.h / 60.0) % 2.0) - 1.0).abs());
        let m = self.v - c;
        let (r, g, b) = match (self.h / 60.0).floor() as i32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Color::new(r + m, g + m, b + m, self.a)
    }

    /// Formats the color as `#RRGGBB` (or `#RRGGBBAA` when `alpha < 1.0`).
    pub fn to_hex(self) -> String {
        let c = self.to_color();
        let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = (c.a.clamp(0.0, 1.0) * 255.0).round() as u8;
        if a == 255 {
            format!("#{r:02X}{g:02X}{b:02X}")
        } else {
            format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
        }
    }
}

/// Interactive color picker widget with 2D SV pad, hue slider, optional alpha slider, and presets.
pub struct ColorPicker<S> {
    key: Key,
    label: String,
    value: Hsv,
    show_alpha: bool,
    presets: Vec<Color>,
    width: f32,
    on_change: Option<Handler<S, Hsv>>,
    framed: bool,
}

/// The swatches a picker offers when the app gives none.
pub(crate) fn default_presets() -> Vec<Color> {
    vec![
        Color::rgba8(59, 130, 246, 255),
        Color::rgba8(16, 185, 129, 255),
        Color::rgba8(245, 158, 11, 255),
        Color::rgba8(239, 68, 68, 255),
        Color::rgba8(139, 92, 246, 255),
        Color::rgba8(236, 72, 153, 255),
        Color::rgba8(20, 184, 166, 255),
        Color::rgba8(100, 116, 139, 255),
    ]
}

impl<S: 'static> ColorPicker<S> {
    /// Creates a color picker initialized to `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: Hsv) -> ColorPicker<S> {
        ColorPicker {
            key: key.into(),
            label: label.into(),
            value,
            show_alpha: false,
            presets: default_presets(),
            width: 224.0,
            on_change: None,
            framed: true,
        }
    }

    /// `false` for a picker that is itself the body of a floating surface: no frame of its own
    /// (no border, no fill), only the surface's room round it, and the parts in its corners
    /// concentric with the surface's by [`Inset`].
    pub(crate) fn framed(mut self, on: bool) -> Self {
        self.framed = on;
        self
    }

    /// Shows or hides the opacity slider (hidden by default).
    pub fn alpha(mut self, on: bool) -> Self {
        self.show_alpha = on;
        self
    }

    /// Replaces the preset swatch palette.
    pub fn presets(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        self.presets = colors.into_iter().collect();
        self
    }

    /// Sets the picker width in logical px (minimum `180.0`).
    pub fn width(mut self, px: f32) -> Self {
        self.width = px.max(180.0);
        self
    }

    /// Called whenever the user picks or drags a new color.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act, Hsv) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the color picker element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let hsv = self.value;
        let pure_hue = Hsv::new(hsv.h, 1.0, 1.0, 1.0).to_color();
        let current = hsv.to_color();
        // Framed, the picker is a card of its own; in a floating surface the surface is its
        // frame, and the parts in its corners are concentric with it.
        let (pad, inner_r) = if self.framed {
            (t.spacing.s3, t.radii.small)
        } else {
            let pad = t.spacing.s2;
            (pad, Inset::at(overlay_radius(t), pad + 1.0).radius)
        };
        let pad_w = self.width - pad * 2.0;
        let pad_h = (pad_w * 0.65).round();

        // 2D Saturation-Value pad: white->hue horizontally, transparent->black vertically.
        let mut sv_pad = el()
            .key(format!("{}:sv", self.key))
            .role(Role::Slider)
            .label("Saturation and value")
            .value_text(format!("S {:.0}%, V {:.0}%", hsv.s * 100.0, hsv.v * 100.0))
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .size(pad_w, pad_h)
            .radius(inner_r)
            .clip()
            .cursor(Cursor::Crosshair)
            .linear_gradient(90.0, [(0.0, Color::WHITE), (1.0, pure_hue)])
            .child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(pad_w, pad_h)
                    .linear_gradient(180.0, [(0.0, Color::TRANSPARENT), (1.0, Color::BLACK)]),
            )
            .child(
                el().absolute()
                    .left((hsv.s * pad_w - 7.0).clamp(1.0, pad_w - 15.0))
                    .top(((1.0 - hsv.v) * pad_h - 7.0).clamp(1.0, pad_h - 15.0))
                    .size(14.0, 14.0)
                    .radius(7.0)
                    .fill(current.with_alpha(1.0))
                    .border(2.0, Color::WHITE),
            );
        if let Some(cb) = &self.on_change {
            let drag_cb = Rc::clone(cb);
            let key_cb = Rc::clone(cb);
            sv_pad = sv_pad
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let ns = (ev.at.x / ev.size.w.max(1.0)).clamp(0.0, 1.0);
                    let nv = 1.0 - (ev.at.y / ev.size.h.max(1.0)).clamp(0.0, 1.0);
                    drag_cb(s, a, Hsv::new(hsv.h, ns, nv, hsv.a));
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let step = if ev.mods.shift { 0.01 } else { 0.05 };
                    let (ns, nv) = match ev.key.as_str() {
                        "ArrowLeft" => (hsv.s - step, hsv.v),
                        "ArrowRight" => (hsv.s + step, hsv.v),
                        "ArrowUp" => (hsv.s, hsv.v + step),
                        "ArrowDown" => (hsv.s, hsv.v - step),
                        "Home" => (0.0, 0.0),
                        "End" => (1.0, 1.0),
                        _ => return false,
                    };
                    key_cb(s, a, Hsv::new(hsv.h, ns, nv, hsv.a));
                    true
                });
        }

        // Full-spectrum hue slider.
        let hue_stops = vec![
            (0.0 / 6.0, Color::new(1.0, 0.0, 0.0, 1.0)),
            (1.0 / 6.0, Color::new(1.0, 1.0, 0.0, 1.0)),
            (2.0 / 6.0, Color::new(0.0, 1.0, 0.0, 1.0)),
            (3.0 / 6.0, Color::new(0.0, 1.0, 1.0, 1.0)),
            (4.0 / 6.0, Color::new(0.0, 0.0, 1.0, 1.0)),
            (5.0 / 6.0, Color::new(1.0, 0.0, 1.0, 1.0)),
            (1.0, Color::new(1.0, 0.0, 0.0, 1.0)),
        ];
        let mut hue_bar = el()
            .key(format!("{}:hue", self.key))
            .role(Role::Slider)
            .label("Hue")
            .range(f64::from(hsv.h), 0.0, 360.0, 5.0)
            .value_text(format!("{:.0}°", hsv.h))
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .size(pad_w, 14.0)
            .radius(7.0)
            .cursor(Cursor::Pointer)
            .linear_gradient(90.0, hue_stops)
            .child(
                el().absolute()
                    .left(((hsv.h / 360.0) * pad_w - 7.0).clamp(0.0, pad_w - 14.0))
                    .top(0.0)
                    .size(14.0, 14.0)
                    .radius(7.0)
                    .fill(pure_hue)
                    .border(2.0, Color::WHITE),
            );
        if let Some(cb) = &self.on_change {
            let drag_cb = Rc::clone(cb);
            let key_cb = Rc::clone(cb);
            let adjust_cb = Rc::clone(cb);
            hue_bar = hue_bar
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let nh =
                        ((ev.at.x / ev.size.w.max(1.0)).clamp(0.0, 1.0) * 359.9).clamp(0.0, 359.9);
                    drag_cb(s, a, Hsv::new(nh, hsv.s, hsv.v, hsv.a));
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let nh = match ev.key.as_str() {
                        "ArrowRight" | "ArrowUp" => (hsv.h + 5.0).clamp(0.0, 359.9),
                        "ArrowLeft" | "ArrowDown" => (hsv.h - 5.0).clamp(0.0, 359.9),
                        "PageUp" => (hsv.h + 30.0).clamp(0.0, 359.9),
                        "PageDown" => (hsv.h - 30.0).clamp(0.0, 359.9),
                        "Home" => 0.0,
                        "End" => 359.9,
                        _ => return false,
                    };
                    key_cb(s, a, Hsv::new(nh, hsv.s, hsv.v, hsv.a));
                    true
                })
                .on_adjust_with(move |s, a, adjust: Adjust| {
                    let nh = match adjust {
                        Adjust::Increment => (hsv.h + 5.0).clamp(0.0, 359.9),
                        Adjust::Decrement => (hsv.h - 5.0).clamp(0.0, 359.9),
                        Adjust::Set(v) if v.is_finite() => (v as f32).clamp(0.0, 359.9),
                        Adjust::Set(_) => return,
                    };
                    adjust_cb(s, a, Hsv::new(nh, hsv.s, hsv.v, hsv.a));
                });
        }

        let body = col();
        let body = if self.framed {
            card_frame(t, CardStyle::Panel, body)
        } else {
            body
        };
        let mut card = body
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .w(self.width)
            .shrink(0.0)
            .pad(pad)
            .gap(t.spacing.s2 + 2.0)
            .child(sv_pad)
            .child(hue_bar);

        if self.show_alpha {
            let opaque = current.with_alpha(1.0);
            let mut alpha_bar = el()
                .key(format!("{}:alpha", self.key))
                .role(Role::Slider)
                .label("Alpha")
                .range(f64::from(hsv.a), 0.0, 1.0, 0.05)
                .value_text(format!("{:.0}%", hsv.a * 100.0))
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .size(pad_w, 14.0)
                .radius(7.0)
                .cursor(Cursor::Pointer)
                .child(
                    el().absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(pad_w, 14.0)
                        .radius(7.0)
                        .clip()
                        .fill(c.sunken)
                        .border(1.0, c.line)
                        .child(
                            el().absolute()
                                .left(0.0)
                                .top(0.0)
                                .size(pad_w, 14.0)
                                .linear_gradient(
                                    90.0,
                                    [(0.0, opaque.with_alpha(0.0)), (1.0, opaque)],
                                ),
                        ),
                )
                .child(
                    el().absolute()
                        .left((hsv.a * pad_w - 7.0).clamp(0.0, pad_w - 14.0))
                        .top(0.0)
                        .size(14.0, 14.0)
                        .radius(7.0)
                        .fill(current)
                        .border(2.0, Color::WHITE),
                );
            if let Some(cb) = &self.on_change {
                let drag_cb = Rc::clone(cb);
                let key_cb = Rc::clone(cb);
                let adjust_cb = Rc::clone(cb);
                alpha_bar = alpha_bar
                    .on_drag_with(move |s, a, ev: DragEvent| {
                        let na = (ev.at.x / ev.size.w.max(1.0)).clamp(0.0, 1.0);
                        drag_cb(s, a, Hsv::new(hsv.h, hsv.s, hsv.v, na));
                    })
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                            return false;
                        }
                        let na = match ev.key.as_str() {
                            "ArrowRight" | "ArrowUp" => (hsv.a + 0.05).clamp(0.0, 1.0),
                            "ArrowLeft" | "ArrowDown" => (hsv.a - 0.05).clamp(0.0, 1.0),
                            "PageUp" => (hsv.a + 0.2).clamp(0.0, 1.0),
                            "PageDown" => (hsv.a - 0.2).clamp(0.0, 1.0),
                            "Home" => 0.0,
                            "End" => 1.0,
                            _ => return false,
                        };
                        key_cb(s, a, Hsv::new(hsv.h, hsv.s, hsv.v, na));
                        true
                    })
                    .on_adjust_with(move |s, a, adjust: Adjust| {
                        let na = match adjust {
                            Adjust::Increment => (hsv.a + 0.05).clamp(0.0, 1.0),
                            Adjust::Decrement => (hsv.a - 0.05).clamp(0.0, 1.0),
                            Adjust::Set(v) if v.is_finite() => (v as f32).clamp(0.0, 1.0),
                            Adjust::Set(_) => return,
                        };
                        adjust_cb(s, a, Hsv::new(hsv.h, hsv.s, hsv.v, na));
                    });
            }
            card = card.child(alpha_bar);
        }

        // Swatch preview + Hex readout
        let readout = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                el().size(28.0, 28.0)
                    .shrink(0.0)
                    .radius(inner_r)
                    .fill(current)
                    .border(1.0, c.line),
            )
            .child({
                let field = card_frame(t, CardStyle::Panel, row())
                    .grow(1.0)
                    .h(28.0)
                    .pad_xy(t.spacing.s2, 0.0)
                    .align(Align::Center)
                    .child(
                        text(hsv.to_hex())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    );
                if self.framed {
                    field
                } else {
                    field.radius(inner_r)
                }
            });
        card = card.child(readout);

        if !self.presets.is_empty() {
            let mut swatches = wrap_row().w_full().gap(6.0);
            for (i, sw) in self.presets.into_iter().enumerate() {
                let mut dot = el()
                    .key(format!("{}:sw{i}", self.key))
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(Hsv::from_color(sw).to_hex())
                    .size(20.0, 20.0)
                    .shrink(0.0)
                    .radius(inner_r)
                    .fill(sw)
                    .border(1.0, c.line);
                if let Some(cb) = &self.on_change {
                    let cb = Rc::clone(cb);
                    dot = dot.on_press_with(move |s, a| cb(s, a, Hsv::from_color(sw)));
                }
                swatches = swatches.child(pressable(t, dot, false));
            }
            card = card.child(swatches);
        }
        card
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips_primary_colors_and_formats_hex() {
        let blue = Color::rgba8(59, 130, 246, 255);
        let hsv = Hsv::from_color(blue);
        assert_eq!(hsv.to_hex(), "#3B82F6");
        let back = hsv.to_color();
        assert!((back.r - blue.r).abs() < 1e-3);
        assert!((back.g - blue.g).abs() < 1e-3);
        assert!((back.b - blue.b).abs() < 1e-3);
    }
}
