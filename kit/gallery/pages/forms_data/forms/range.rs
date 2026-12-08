//! Values on a scale: Slider, RangeSlider, AngleSlider, Knob, WaveSlider, WheelPicker and
//! Rating.

use weft::{Cx, El};
use weft_kit::{
    AngleSlider, Knob, KnobModel, RangeSlider, RangeSliderModel, Rating, Slider, SliderModel,
    WaveSlider, WheelPicker,
};

use super::{line, readout, stack};
use crate::App;
use crate::doc::{DocPage, Example};

const SIZES: [&str; 6] = ["XS", "S", "M", "L", "XL", "XXL"];

/// What the scale pages keep.
pub struct RangeState {
    pub volume: SliderModel,
    pub opacity: SliderModel,
    pub price: RangeSliderModel,
    pub angle: f32,
    pub gain: f64,
    pub gain_model: KnobModel,
    pub cutoff: f64,
    pub cutoff_model: KnobModel,
    pub wave: f32,
    pub size: usize,
    pub stars: u8,
    pub score: u8,
}

impl Default for RangeState {
    fn default() -> RangeState {
        RangeState {
            volume: SliderModel::new(40.0),
            opacity: SliderModel::new(0.8),
            price: RangeSliderModel::new(200.0, 650.0),
            angle: 45.0,
            gain: 0.0,
            gain_model: KnobModel::new(),
            cutoff: 1200.0,
            cutoff_model: KnobModel::new(),
            wave: 0.35,
            size: 2,
            stars: 3,
            score: 7,
        }
    }
}

fn rs(s: &mut App) -> &mut RangeState {
    &mut s.forms_data.forms.range
}

pub fn slider(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.range;
    DocPage::of("slider")
        .once_ui("components/slider")
        .example(
            Example::new(
                "slider-basic",
                "Basic",
                stack(
                    cx,
                    [
                        Slider::new("slider-volume", "Volume")
                            .range(0.0, 100.0)
                            .step(1.0)
                            .value_text(format!("{:.0}%", st.volume.value()))
                            .bind(&st.volume, |s: &mut App| &mut rs(s).volume)
                            .build(cx)
                            .w(360.0),
                        readout(cx, "slider-readout", format!("Volume {:.0}%", st.volume.value())),
                    ],
                ),
            )
            .description("Drag the thumb or press the track; the arrow keys step, Home and End go to the ends, Escape puts a drag back.")
            .code(
                r#"Slider::new("volume", "Volume")
    .range(0.0, 100.0)
    .step(1.0)
    .value_text(format!("{:.0}%", s.volume.value()))
    .bind(&s.volume, |s: &mut App| &mut s.volume)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "slider-fine",
                "Fine steps and disabled",
                stack(
                    cx,
                    [
                        Slider::new("slider-opacity", "Opacity")
                            .range(0.0, 1.0)
                            .step(0.05)
                            .value_text(format!("{:.2}", st.opacity.value()))
                            .bind(&st.opacity, |s: &mut App| &mut rs(s).opacity)
                            .build(cx)
                            .w(360.0),
                        Slider::new("slider-disabled", "Disabled")
                            .range(0.0, 100.0)
                            .value(60.0)
                            .disabled(true)
                            .build(cx)
                            .w(360.0),
                    ],
                ),
            )
            .code(
                r#"Slider::new("opacity", "Opacity").range(0.0, 1.0).step(0.05).bind(&s.opacity, get).build(cx);
Slider::new("k", "Disabled").value(60.0).disabled(true).build(cx)"#,
            )
            .note("value_text is what a screen reader says for the value: give it the unit."),
        )
        .build(s, cx)
}

pub fn range_slider(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.range;
    DocPage::of("range-slider")
        .once_ui("components/rangeSlider")
        .example(
            Example::new(
                "range-slider-basic",
                "Price range",
                stack(
                    cx,
                    [
                        RangeSlider::new("range-slider-price", "Price")
                            .range(0.0, 1000.0)
                            .step(10.0)
                            .bind(&st.price, |s: &mut App| &mut rs(s).price)
                            .build(cx)
                            .w(360.0),
                        readout(
                            cx,
                            "range-slider-readout",
                            format!("${:.0} – ${:.0}", st.price.start(), st.price.end()),
                        ),
                    ],
                ),
            )
            .description("Two thumbs that cannot cross; each takes the keys of a slider.")
            .code(
                r#"RangeSlider::new("price", "Price")
    .range(0.0, 1000.0)
    .step(10.0)
    .bind(&s.price, |s: &mut App| &mut s.price)
    .build(cx)"#,
            )
            .note("Once UI 3.0 folds RangeSlider into Slider."),
        )
        .example(
            Example::new(
                "range-slider-disabled",
                "Disabled",
                RangeSlider::new("range-slider-off", "Hours")
                    .range(0.0, 24.0)
                    .values(9.0, 17.0)
                    .disabled(true)
                    .build(cx)
                    .w(360.0),
            )
            .code(r#"RangeSlider::new("hours", "Hours").range(0.0, 24.0).values(9.0, 17.0).disabled(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn angle_slider(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.range;
    DocPage::of("angle-slider")
        .example(
            Example::new(
                "angle-slider-basic",
                "Direction",
                stack(
                    cx,
                    [
                        AngleSlider::new("angle-slider-light", "Light direction", st.angle)
                            .on_change(|s: &mut App, _, a| rs(s).angle = a)
                            .build(cx),
                        readout(cx, "angle-slider-readout", format!("{:.0}°", st.angle)),
                    ],
                ),
            )
            .description("A dial for an angle from 0° (right) clockwise; drag it round or use the arrow keys.")
            .code(
                r#"AngleSlider::new("light", "Light direction", s.angle)
    .on_change(|s: &mut App, _, a| s.angle = a)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "angle-slider-sizes",
                "Sizes and disabled",
                line(
                    cx,
                    [
                        AngleSlider::new("angle-slider-small", "Small", st.angle)
                            .size(56.0)
                            .on_change(|s: &mut App, _, a| rs(s).angle = a)
                            .build(cx),
                        AngleSlider::new("angle-slider-large", "Large", st.angle)
                            .size(120.0)
                            .on_change(|s: &mut App, _, a| rs(s).angle = a)
                            .build(cx),
                        AngleSlider::new("angle-slider-off", "Disabled", 270.0)
                            .disabled(true)
                            .build(cx),
                    ],
                ),
            )
            .code(r#"AngleSlider::new("k", "Large", angle).size(120.0).build(cx)"#),
        )
        .build(s, cx)
}

pub fn knob(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.range;
    DocPage::of("knob")
        .example(
            Example::new(
                "knob-basic",
                "Rotary dials",
                stack(
                    cx,
                    [
                        line(
                            cx,
                            [
                                Knob::new("knob-gain", "Gain", st.gain)
                                    .range(-12.0, 12.0)
                                    .step(0.5)
                                    .decimals(1)
                                    .unit("dB")
                                    .bind(&st.gain_model, |s: &mut App| &mut rs(s).gain_model)
                                    .on_change(|s: &mut App, _, v| rs(s).gain = v)
                                    .build(cx),
                                Knob::new("knob-cutoff", "Cutoff", st.cutoff)
                                    .range(20.0, 20000.0)
                                    .step(10.0)
                                    .unit("Hz")
                                    .size(72.0)
                                    .bind(&st.cutoff_model, |s: &mut App| &mut rs(s).cutoff_model)
                                    .on_change(|s: &mut App, _, v| rs(s).cutoff = v)
                                    .build(cx),
                                Knob::new("knob-off", "Mix", 50.0)
                                    .range(0.0, 100.0)
                                    .unit("%")
                                    .disabled(true)
                                    .build(cx),
                            ],
                        ),
                        readout(
                            cx,
                            "knob-readout",
                            format!("Gain {:.1} dB · cutoff {:.0} Hz", st.gain, st.cutoff),
                        ),
                    ],
                ),
            )
            .description("A 270° dial: drag up and down, or use the arrow keys, Home and End.")
            .code(
                r#"Knob::new("gain", "Gain", s.gain)
    .range(-12.0, 12.0)
    .step(0.5)
    .decimals(1)
    .unit("dB")
    .bind(&s.drag, |s: &mut App| &mut s.drag)
    .on_change(|s: &mut App, _, v| s.gain = v)
    .build(cx)"#,
            )
            .note("Escape during a drag puts the value back."),
        )
        .build(s, cx)
}

pub fn wave_slider(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.range;
    DocPage::of("wave-slider")
        .example(
            Example::new(
                "wave-slider-basic",
                "Wave",
                stack(
                    cx,
                    [
                        WaveSlider::new("wave-slider-intensity", "Intensity", st.wave)
                            .on_change(|s: &mut App, _, v| rs(s).wave = v)
                            .build(cx)
                            .w(360.0),
                        readout(
                            cx,
                            "wave-slider-readout",
                            format!("Intensity {:.0}%", st.wave * 100.0),
                        ),
                    ],
                ),
            )
            .description("A slider whose filled part ripples; its detents can be pressed.")
            .code(
                r#"WaveSlider::new("intensity", "Intensity", s.wave)
    .on_change(|s: &mut App, _, v| s.wave = v)
    .build(cx)"#,
            )
            .note("The value is from 0 to 1."),
        )
        .build(s, cx)
}

pub fn wheel_picker(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.range;
    DocPage::of("wheel-picker")
        .example(
            Example::new(
                "wheel-picker-basic",
                "Drum",
                stack(
                    cx,
                    [
                        WheelPicker::new("wheel-picker-size", "Size", SIZES, st.size)
                            .on_select(|s: &mut App, _, i| rs(s).size = i)
                            .build(cx)
                            .w(220.0),
                        readout(cx, "wheel-picker-readout", format!("Size {}", SIZES[st.size])),
                    ],
                ),
            )
            .description("The choice in the middle of a drum, its neighbours fading above and below; press one to step to it.")
            .code(
                r#"WheelPicker::new("size", "Size", ["XS", "S", "M", "L", "XL", "XXL"], s.size)
    .on_select(|s: &mut App, _, i| s.size = i)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn rating(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.range;
    DocPage::of("rating")
        .example(
            Example::new(
                "rating-basic",
                "Stars",
                stack(
                    cx,
                    [
                        Rating::new("rating-stars", "Your rating", st.stars)
                            .on_change(|s: &mut App, _, v| rs(s).stars = v)
                            .build(cx),
                        readout(cx, "rating-readout", format!("{} of 5", st.stars)),
                    ],
                ),
            )
            .description("Press a star, or use Left and Right.")
            .code(
                r#"Rating::new("stars", "Your rating", s.stars)
    .on_change(|s: &mut App, _, v| s.stars = v)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "rating-max",
                "Out of ten",
                Rating::new("rating-score", "Score", st.score)
                    .max(10)
                    .on_change(|s: &mut App, _, v| rs(s).score = v)
                    .build(cx),
            )
            .code(r#"Rating::new("score", "Score", s.score).max(10).build(cx)"#),
        )
        .build(s, cx)
}
