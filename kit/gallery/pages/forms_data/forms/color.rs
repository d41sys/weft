//! Colour and curve: ColorButton, ColorInput, ColorPicker, ColorWheel, SwatchPicker,
//! GradientEditor and CurveEditor.

use weft::{Color, Cx, El};
use weft_kit::{
    ButtonSize, ColorButton, ColorButtonModel, ColorInput, ColorInputModel, ColorPicker,
    ColorWheel, CubicBezier, CurveEditor, GradientEditor, GradientStop, Hsv, Swatch, SwatchPicker,
};

use super::{line, readout, stack};
use crate::App;
use crate::doc::{DocPage, Example};

const BRAND: [(&str, &str, (u8, u8, u8)); 6] = [
    ("indigo", "Indigo", (79, 70, 229)),
    ("sky", "Sky", (14, 165, 233)),
    ("teal", "Teal", (20, 184, 166)),
    ("lime", "Lime", (132, 204, 22)),
    ("amber", "Amber", (245, 158, 11)),
    ("rose", "Rose", (244, 63, 94)),
];

fn rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::rgba8(r, g, b, 255)
}

fn presets() -> impl Iterator<Item = Color> {
    BRAND.iter().map(|(_, _, c)| rgb(*c))
}

/// What the colour pages keep.
pub struct ColorState {
    pub button: Option<Hsv>,
    pub button_model: ColorButtonModel,
    pub committed: Option<Hsv>,
    pub input: Hsv,
    pub input_model: ColorInputModel,
    pub picker: Hsv,
    pub picker_alpha: Hsv,
    pub hue: f32,
    pub swatch: String,
    pub stops: Vec<GradientStop>,
    pub stop: usize,
    pub curve: CubicBezier,
}

impl Default for ColorState {
    fn default() -> ColorState {
        ColorState {
            button: None,
            button_model: ColorButtonModel::new(),
            committed: None,
            input: Hsv::from_color(rgb((14, 165, 233))),
            input_model: ColorInputModel::new(),
            picker: Hsv::from_color(rgb((79, 70, 229))),
            picker_alpha: Hsv::new(160.0, 0.8, 0.75, 0.6),
            hue: 210.0,
            swatch: "teal".into(),
            stops: vec![
                GradientStop::new(0.0, rgb((59, 130, 246))),
                GradientStop::new(0.55, rgb((20, 184, 166))),
                GradientStop::new(1.0, rgb((16, 185, 129))),
            ],
            stop: 0,
            curve: CubicBezier::new(0.25, 0.1, 0.25, 1.0),
        }
    }
}

fn co(s: &mut App) -> &mut ColorState {
    &mut s.forms_data.forms.color
}

fn hex(c: Option<Hsv>) -> String {
    c.map_or("none".to_string(), |c| c.to_hex())
}

pub fn color_button(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.color;
    DocPage::of("color-button")
        .once_ui("form-controls/colorButton")
        .example(
            Example::new(
                "color-button-basic",
                "Opens a picker",
                stack(
                    cx,
                    [
                        line(
                            cx,
                            [ColorButton::new("color-button-accent", "Accent colour", st.button)
                                .swatches(presets())
                                .bind(&st.button_model, |s: &mut App| &mut co(s).button_model)
                                .on_change(|s: &mut App, _, c| co(s).button = Some(c))
                                .on_commit(|s: &mut App, _, c| co(s).committed = Some(c))
                                .build(cx)],
                        ),
                        readout(
                            cx,
                            "color-button-readout",
                            format!("Live {} · committed {}", hex(st.button), hex(st.committed)),
                        ),
                    ],
                ),
            )
            .description("A swatch and the hex; before a colour is picked, its words and a swatch of every hue.")
            .code(
                r#"ColorButton::new("accent", "Accent colour", s.accent)
    .swatches(brand_colors)
    .bind(&s.model, |s: &mut App| &mut s.model)
    .on_change(|s: &mut App, _, c| s.accent = Some(c))
    .on_commit(|s: &mut App, _, c| save(s, c))
    .build(cx)"#,
            )
            .note("on_change hears every colour while the picker is open, for a live preview; on_commit hears it once, when the picker closes on a new one."),
        )
        .example(
            Example::new(
                "color-button-sizes",
                "Sizes and states",
                line(
                    cx,
                    [
                        ColorButton::new("color-button-small", "Small", Some(st.input))
                            .size(ButtonSize::Compact)
                            .build(cx),
                        ColorButton::new("color-button-swatch", "Swatch only", Some(st.picker))
                            .show_value(false)
                            .build(cx),
                        ColorButton::new("color-button-disabled", "Disabled", Some(st.picker))
                            .disabled(true)
                            .build(cx),
                    ],
                ),
            )
            .code(
                r#"ColorButton::new("k", "Small", Some(c)).size(ButtonSize::Compact).build(cx);
ColorButton::new("k", "Swatch only", Some(c)).show_value(false).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn color_input(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.color;
    DocPage::of("color-input")
        .once_ui("form-controls/colorInput")
        .example(
            Example::new(
                "color-input-basic",
                "Typed or picked",
                stack(
                    cx,
                    [
                        ColorInput::new("color-input-tint", "Accent tint", st.input)
                            .bind(&st.input_model, |s: &mut App| &mut co(s).input_model)
                            .on_change(|s: &mut App, _, c| co(s).input = c)
                            .build(cx)
                            .w(320.0),
                        readout(
                            cx,
                            "color-input-readout",
                            format!("Tint {}", st.input.to_hex()),
                        ),
                    ],
                ),
            )
            .description("Type a colour in HEX, RGB or HSL, or press the swatch for a picker.")
            .code(
                r#"ColorInput::new("tint", "Accent tint", s.tint)
    .bind(&s.model, |s: &mut App| &mut s.model)
    .on_change(|s: &mut App, _, c| s.tint = c)
    .build(cx)"#,
            )
            .note("The pill after the text cycles the format it is written in."),
        )
        .build(s, cx)
}

pub fn color_picker(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.color;
    DocPage::of("color-picker")
        .once_ui("form-controls/colorPicker")
        .example(
            Example::new(
                "color-picker-basic",
                "Area, hue and presets",
                stack(
                    cx,
                    [
                        ColorPicker::new("color-picker-brand", "Brand colour", st.picker)
                            .presets(presets())
                            .width(260.0)
                            .on_change(|s: &mut App, _, c| co(s).picker = c)
                            .build(cx),
                        readout(cx, "color-picker-readout", format!("Hex {}", st.picker.to_hex())),
                    ],
                ),
            )
            .description("Saturation and brightness in the area, hue on the track, the theme's colours under them.")
            .code(
                r#"ColorPicker::new("brand", "Brand colour", s.color)
    .presets(brand_colors)
    .width(260.0)
    .on_change(|s: &mut App, _, c| s.color = c)
    .build(cx)"#,
            )
            .note("The area and the tracks take the arrow keys as well as the pointer."),
        )
        .example(
            Example::new(
                "color-picker-alpha",
                "With opacity",
                ColorPicker::new("color-picker-overlay", "Overlay", st.picker_alpha)
                    .alpha(true)
                    .width(260.0)
                    .on_change(|s: &mut App, _, c| co(s).picker_alpha = c)
                    .build(cx),
            )
            .code(r#"ColorPicker::new("overlay", "Overlay", s.overlay).alpha(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn color_wheel(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.color;
    DocPage::of("color-wheel")
        .example(
            Example::new(
                "color-wheel-basic",
                "Hue ring",
                stack(
                    cx,
                    [
                        ColorWheel::new("color-wheel-hue", "Accent hue", st.hue)
                            .size(160.0)
                            .on_change(|s: &mut App, _, h| co(s).hue = h)
                            .build(cx),
                        readout(cx, "color-wheel-readout", format!("Hue {:.0}°", st.hue)),
                    ],
                ),
            )
            .description("Drag round the ring, or use the arrow keys, to pick a hue in degrees.")
            .code(
                r#"ColorWheel::new("hue", "Accent hue", s.hue)
    .size(160.0)
    .on_change(|s: &mut App, _, h| s.hue = h)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "color-wheel-variants",
                "Thickness and disabled",
                line(
                    cx,
                    [
                        ColorWheel::new("color-wheel-thin", "Thin ring", st.hue)
                            .size(120.0)
                            .thickness(8.0)
                            .on_change(|s: &mut App, _, h| co(s).hue = h)
                            .build(cx),
                        ColorWheel::new("color-wheel-off", "Disabled", 40.0)
                            .size(120.0)
                            .disabled(true)
                            .build(cx),
                    ],
                ),
            )
            .code(
                r#"ColorWheel::new("k", "Thin ring", hue).size(120.0).thickness(8.0).build(cx);
ColorWheel::new("k", "Disabled", hue).disabled(true).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn swatch_picker(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.color;
    let swatches = || {
        BRAND
            .iter()
            .map(|(id, label, c)| Swatch::new(*id, *label, rgb(*c)))
            .collect::<Vec<_>>()
    };
    let name = BRAND
        .iter()
        .find(|(id, _, _)| *id == st.swatch)
        .map_or("none", |(_, l, _)| *l);
    DocPage::of("swatch-picker")
        .example(
            Example::new(
                "swatch-picker-basic",
                "Basic",
                stack(
                    cx,
                    [
                        SwatchPicker::new(
                            "swatch-picker-accent",
                            "Accent",
                            swatches(),
                            Some(st.swatch.as_str()),
                        )
                        .on_select(|s: &mut App, _, id| co(s).swatch = id)
                        .build(cx),
                        readout(cx, "swatch-picker-readout", format!("Accent: {name}")),
                    ],
                ),
            )
            .description("One colour of a fixed set; the arrow keys move between them.")
            .code(
                r#"SwatchPicker::new("accent", "Accent", [
    Swatch::new("indigo", "Indigo", indigo),
    Swatch::new("teal", "Teal", teal),
], Some(s.accent.as_str()))
.on_select(|s: &mut App, _, id| s.accent = id)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "swatch-picker-large",
                "Larger swatches",
                SwatchPicker::new(
                    "swatch-picker-big",
                    "Accent",
                    swatches(),
                    Some(st.swatch.as_str()),
                )
                .size(36.0)
                .on_select(|s: &mut App, _, id| co(s).swatch = id)
                .build(cx),
            )
            .code(
                r#"SwatchPicker::new("accent", "Accent", swatches, selected).size(36.0).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn gradient_editor(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.color;
    DocPage::of("gradient-editor")
        .example(
            Example::new(
                "gradient-editor-basic",
                "Colour ramp",
                stack(
                    cx,
                    [
                        GradientEditor::new("gradient-editor-ramp", st.stops.clone())
                            .selected(st.stop)
                            .width(420.0)
                            .on_select(|s: &mut App, _, i| co(s).stop = i)
                            .on_change(|s: &mut App, _, stops| co(s).stops = stops)
                            .build(cx),
                        readout(
                            cx,
                            "gradient-editor-readout",
                            format!(
                                "Stop {} at {:.0}%",
                                st.stop + 1,
                                st.stops.get(st.stop).map_or(0.0, |g| g.pos * 100.0)
                            ),
                        ),
                    ],
                ),
            )
            .description("Drag a stop along the ramp, or select it and use the arrow keys; the chips load a preset.")
            .code(
                r#"GradientEditor::new("ramp", s.stops.clone())
    .selected(s.stop)
    .width(420.0)
    .on_select(|s: &mut App, _, i| s.stop = i)
    .on_change(|s: &mut App, _, stops| s.stops = stops)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn curve_editor(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.color;
    DocPage::of("curve-editor")
        .example(
            Example::new(
                "curve-editor-basic",
                "Easing curve",
                stack(
                    cx,
                    [
                        CurveEditor::new("curve-editor-ease", st.curve)
                            .size(340.0, 200.0)
                            .on_change(|s: &mut App, _, c| co(s).curve = c)
                            .build(cx),
                        readout(cx, "curve-editor-readout", st.curve.to_css()),
                    ],
                ),
            )
            .description(
                "Drag the two handles of a cubic Bézier, or pick a preset; it reads back as CSS.",
            )
            .code(
                r#"CurveEditor::new("ease", s.curve)
    .size(340.0, 200.0)
    .on_change(|s: &mut App, _, c| s.curve = c)
    .build(cx)"#,
            )
            .note(
                "CubicBezier::sample gives the eased value at a time, for a preview of the motion.",
            ),
        )
        .build(s, cx)
}
