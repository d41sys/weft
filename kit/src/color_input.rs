//! Compact form [`ColorInput`] with live color swatch, `HEX` / `RGB` / `HSL` [`ColorFormat`]
//! cycling, and an anchored popover [`ColorPicker`].

use std::rc::Rc;

use weft::{
    Act, Align, Color, Cross, Cx, El, Family, Key, Placement, Role, Side, col, el, overlay, row,
    text, text_field,
};

use crate::color_picker::{ColorPicker, Hsv};
use crate::look::{
    Handler, held_surface, hover_surface, popover_enter, popover_exit, pressable, quick,
};

/// Display & parse format for [`ColorInput`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorFormat {
    /// Six-digit uppercase `#RRGGBB`.
    #[default]
    Hex,
    /// CSS `rgb(r, g, b)`.
    Rgb,
    /// CSS `hsl(h, s%, l%)`.
    Hsl,
}

impl ColorFormat {
    /// Cycles `Hex → Rgb → Hsl → Hex`.
    pub fn next(self) -> ColorFormat {
        match self {
            ColorFormat::Hex => ColorFormat::Rgb,
            ColorFormat::Rgb => ColorFormat::Hsl,
            ColorFormat::Hsl => ColorFormat::Hex,
        }
    }

    /// Short uppercase pill tag (`"HEX"`, `"RGB"`, `"HSL"`).
    pub fn tag(self) -> &'static str {
        match self {
            ColorFormat::Hex => "HEX",
            ColorFormat::Rgb => "RGB",
            ColorFormat::Hsl => "HSL",
        }
    }

    /// Formats `hsv` according to this format.
    pub fn format(self, hsv: Hsv) -> String {
        let col = hsv.to_color();
        let r = (col.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (col.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (col.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        match self {
            ColorFormat::Hex => format!("#{r:02X}{g:02X}{b:02X}"),
            ColorFormat::Rgb => format!("rgb({r}, {g}, {b})"),
            ColorFormat::Hsl => {
                let (h, s, l) = rgb_to_hsl(r, g, b);
                format!("hsl({h}°, {s}%, {l}%)")
            }
        }
    }
}

/// Popover and format state for a [`ColorInput`] stored in application state `S`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColorInputModel {
    /// Whether the popover [`ColorPicker`] is open.
    pub open: bool,
    /// Active display format (`Hex`, `Rgb`, or `Hsl`).
    pub format: ColorFormat,
    draft: Option<String>,
}

impl ColorInputModel {
    /// Creates a closed color input model in `Hex` format.
    pub fn new() -> ColorInputModel {
        ColorInputModel::default()
    }

    /// Toggles the popover color picker.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Closes the popover color picker.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Cycles the display format (`Hex → Rgb → Hsl`) and drops any uncommitted draft.
    pub fn cycle_format(&mut self) {
        self.format = self.format.next();
        self.draft = None;
    }

    /// Updates free-typed text draft.
    pub fn edit(&mut self, text: &str) {
        self.draft = Some(text.to_string());
    }

    /// Clears any uncommitted draft.
    pub fn clear_draft(&mut self) {
        self.draft = None;
    }
}

/// Parses `#RRGGBB` or `rgb(r, g, b)` strings into [`Hsv`].
pub fn parse_color_text(input: &str) -> Option<Hsv> {
    let s = input.trim();
    if let Some(hex) = s.strip_prefix('#')
        && hex.len() == 6
    {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        return Some(Hsv::from_color(Color::rgba8(r, g, b, 255)));
    }
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|x| x.strip_suffix(')')) {
        let parts: Vec<u8> = inner
            .split(',')
            .map(|p| p.trim().parse::<u8>().ok())
            .collect::<Option<Vec<_>>>()?;
        if parts.len() == 3 {
            return Some(Hsv::from_color(Color::rgba8(
                parts[0], parts[1], parts[2], 255,
            )));
        }
    }
    None
}

type ColorInputGetter<S> = fn(&mut S) -> &mut ColorInputModel;

/// Compact form color input with clickable color swatch, live formatted text field, format cycle
/// pill (`HEX` / `RGB` / `HSL`), and anchored popover [`ColorPicker`].
pub struct ColorInput<S> {
    key: Key,
    label: String,
    value: Hsv,
    model: ColorInputModel,
    get: Option<ColorInputGetter<S>>,
    on_change: Option<Handler<S, Hsv>>,
}

impl<S: 'static> ColorInput<S> {
    /// Creates a compact color input displaying `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: Hsv) -> ColorInput<S> {
        ColorInput {
            key: key.into(),
            label: label.into(),
            value,
            model: ColorInputModel::new(),
            get: None,
            on_change: None,
        }
    }

    /// Binds popover and format state to a [`ColorInputModel`] in state `S`.
    pub fn bind(mut self, model: &ColorInputModel, get: ColorInputGetter<S>) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Called whenever the color changes via text entry or the popover picker.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Hsv) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the color input element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let anchor_key = format!("{}:shell", self.key);
        let focused = self.model.open || cx.focus_within(self.key.as_str());
        let shown = self
            .model
            .draft
            .clone()
            .unwrap_or_else(|| self.model.format.format(self.value));

        let mut swatch = el()
            .key(format!("{}:swatch", self.key))
            .role(Role::Button)
            .label("Open color picker")
            .size(22.0, 22.0)
            .shrink(0.0)
            .radius(t.radii.small)
            .fill(self.value.to_color())
            .border(1.0, c.line_strong)
            .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
            .animate(quick(t));
        if let Some(get) = self.get {
            swatch = swatch.on_press_with(move |s, _| get(s).toggle());
        }
        let swatch = pressable(t, swatch, false).focus_ring(Color::TRANSPARENT);

        let mut field = text_field(format!("{}:input", self.key))
            .label(self.label.clone())
            .value(&shown)
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .font_size(crate::look::input_font_size(t))
            .family(Family::Mono)
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);

        if let Some(get) = self.get {
            let on_change = self.on_change.clone();
            field = field.on_change(move |s, a, v| {
                get(s).edit(v);
                if let Some(parsed) = parse_color_text(v)
                    && let Some(ref f) = on_change
                {
                    f(s, a, parsed);
                }
            });
            field = field.on_submit(move |s, _| get(s).clear_draft());
        }

        let mut fmt_pill = row()
            .key(format!("{}:fmt", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label("Switch color format")
            .h(22.0)
            .pad_xy(6.0, 0.0)
            .shrink(0.0)
            .center()
            .radius(t.radii.small)
            .fill(c.sunken)
            .hover_fill(hover_surface(t, c.sunken))
            .pressed_fill(held_surface(t, c.sunken))
            .border(1.0, c.line)
            .animate(quick(t))
            .child(
                text(self.model.format.tag())
                    .font_size(11.0)
                    .family(Family::Mono)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted),
            );
        if let Some(get) = self.get {
            fmt_pill = fmt_pill.on_press_with(move |s, _| get(s).cycle_format());
        }
        let fmt_pill = pressable(t, fmt_pill, false).focus_ring(Color::TRANSPARENT);

        let shell = row()
            .key(anchor_key.clone())
            .w_full()
            .h(36.0)
            .align(Align::Center)
            .gap(8.0)
            .pad_xy(6.0, 0.0)
            .fill(c.raised)
            .border(1.0, if focused { c.accent } else { c.line })
            .hover_border(if focused { c.accent } else { c.line_strong })
            .radius(t.radii.medium)
            .animate(quick(t))
            .child(swatch)
            .child(field)
            .child(fmt_pill);

        if !self.model.open {
            return el().key(self.key).w_full().child(shell);
        }

        let mut picker = ColorPicker::new(format!("{}:picker", self.key), self.label, self.value);
        if let Some(on_change) = self.on_change {
            let get = self.get;
            picker = picker.on_change(move |s, a, next| {
                if let Some(get) = get {
                    get(s).clear_draft();
                }
                on_change(s, a, next);
            });
        }

        let panel = col()
            .pad(10.0)
            .fill(c.raised)
            .border(
                1.0,
                if t.scheme.is_dark() {
                    c.line_strong
                } else {
                    c.line
                },
            )
            .radius(t.radii.medium)
            .child(picker.build(cx));

        let mut ov = overlay()
            .key(format!("{}:ov", self.key))
            .anchor(anchor_key)
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .enter(popover_enter(t))
            .exit(popover_exit(t))
            .child(panel);
        if let Some(get) = self.get {
            ov = ov.on_dismiss(move |s| get(s).close());
        }

        el().key(self.key).w_full().child(shell).child(ov)
    }
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d.abs() < 1e-6 {
        return (0, 0, (l * 100.0).round() as u8);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h_raw = if (max - rf).abs() < 1e-6 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-6 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    (
        ((h_raw * 60.0).round() as u16) % 360,
        (s * 100.0).round() as u8,
        (l * 100.0).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::{ColorFormat, parse_color_text};

    #[test]
    fn color_input_parses_hex_and_rgb_and_formats_all_modes() {
        let hsv = parse_color_text("#3B82F6").unwrap();
        assert_eq!(ColorFormat::Hex.format(hsv), "#3B82F6");
        assert_eq!(ColorFormat::Rgb.format(hsv), "rgb(59, 130, 246)");
        assert!(ColorFormat::Hsl.format(hsv).starts_with("hsl("));
        let hsv2 = parse_color_text("rgb(59, 130, 246)").unwrap();
        assert_eq!(ColorFormat::Hex.format(hsv2), "#3B82F6");
    }
}
