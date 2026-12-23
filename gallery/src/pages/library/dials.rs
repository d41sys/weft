//! The pages of the kit's `dials`: values set by hand: dials, pads, rulers, and colours.

use std::sync::LazyLock;

use weft::{Color, ColorExt, Cx, El, ImageFit, Picture, col, el, image, text};
use weft_kit::{
    AnglePicker, ArcSlider, BalanceSlider, BandsModel, Button, ButtonVariant, Chapter, ColorScale,
    Compass, ContrastCheck, ContrastLabels, CubicBezier, EasingEditor, EasingLabels, EasingModel,
    EqualizerBands, HistogramSlider, Hsv, ImagePalette, JoyPad, MainColor, MeterModel, NamedColor,
    NamedPalette, PadModel, PalettePicker, PeakMeter, RangeSliderModel, RulerModel, RulerSlider,
    ScrubSlider, ShadeModel, ShadeShape, ShadeWheel, SliderModel, StepSlider, StepStop, SwatchGrid,
    Thermostat, TimelineModel, TimelineScrubber, TrimSlider, VerticalFader, XyPad, main_colors,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, note, say, stack, stage_w};

/// The demo models of these pages.
pub struct State {
    price: RangeSliderModel,
    zoom: RulerModel,
    brightness: SliderModel,
    opacity: SliderModel,
    balance: SliderModel,
    tone: SliderModel,
    speed: SliderModel,
    volume: SliderModel,
    gain: SliderModel,
    bands: BandsModel,
    easing: EasingModel,
    xy: PadModel,
    stick: PadModel,
    angle: SliderModel,
    heading: RulerModel,
    tape: RulerModel,
    heat: SliderModel,
    arc: SliderModel,
    hours: RangeSliderModel,
    meter: MeterModel,
    beat: usize,
    film: TimelineModel,
    clip: RangeSliderModel,
    cut: RangeSliderModel,
    copied: Option<usize>,
    palette: String,
    swatch: usize,
    swapped: bool,
    picked: Vec<MainColor>,
    wheel: ShadeModel,
    disc: ShadeModel,
}

impl Default for State {
    fn default() -> State {
        State {
            price: RangeSliderModel::new(120.0, 420.0),
            zoom: RulerModel::new(42.0),
            brightness: SliderModel::new(62.0),
            opacity: SliderModel::new(35.0),
            balance: SliderModel::new(30.0),
            tone: SliderModel::new(0.0),
            speed: SliderModel::new(2.0),
            volume: SliderModel::new(70.0),
            gain: SliderModel::new(3.0),
            bands: BandsModel::new([4.0, 2.5, -1.0, -3.0, 0.0, 3.5]),
            easing: EasingModel::new(CubicBezier::EASE),
            xy: PadModel::new(64.0, 70.0),
            stick: PadModel::default(),
            angle: SliderModel::new(135.0),
            heading: RulerModel::new(42.0),
            tape: RulerModel::new(245.0),
            heat: SliderModel::new(21.5),
            arc: SliderModel::new(68.0),
            hours: RangeSliderModel::new(8.0, 18.0),
            meter: {
                let mut m = MeterModel::new();
                m.push([0.82, 0.64], 0.0);
                m.push([0.55, 0.42], 0.1);
                m
            },
            beat: 0,
            film: TimelineModel::new(154.0),
            clip: RangeSliderModel::new(12.0, 44.0),
            cut: RangeSliderModel::new(2.0, 9.0),
            copied: None,
            palette: "harbour".into(),
            swatch: 2,
            swapped: false,
            picked: main_colors(&scene_pixels(), 6),
            wheel: ShadeModel::new(Hsv::new(212.0, 0.72, 0.85, 1.0)),
            disc: ShadeModel::new(Hsv::new(24.0, 0.8, 0.9, 1.0)),
        }
    }
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.dials
}

/// A demo column of a fixed, readable width.
fn narrow(cx: &Cx, width: f32) -> El<App> {
    col().w(stage_w(cx, width)).gap(cx.theme().spacing.s4)
}

const SCENE: (u32, u32) = (160, 90);

/// A drawn evening landscape: sky, sun, two hills and water.
fn scene_pixels() -> Vec<u8> {
    let (w, h) = SCENE;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
            let hill = 0.62 - 0.12 * (fx * 5.0).sin();
            let near = 0.78 - 0.08 * (fx * 3.0 + 2.0).sin();
            let rgb = if fy > near {
                [26, 58, 66]
            } else if fy > hill {
                [54, 104, 96]
            } else if (fx - 0.7).hypot((fy - 0.34) * 0.56) < 0.09 {
                [248, 214, 140]
            } else if fy > 0.42 {
                [222, 132, 112]
            } else {
                [86, 98, 150]
            };
            out.extend([rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    out
}

static LANDSCAPE: LazyLock<Picture> =
    LazyLock::new(|| Picture::from_rgba(SCENE.0, SCENE.1, scene_pixels()));

/// Eight frames of a sun crossing a sky.
static FRAMES: LazyLock<Vec<Picture>> = LazyLock::new(|| {
    (0..8)
        .map(|i| {
            let (w, h) = (48u32, 32u32);
            let mut out = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let sun = (x as f32 - 6.0 - 5.0 * i as f32)
                        .hypot(y as f32 - 14.0 + (i as f32 * 0.45).sin() * 8.0);
                    let rgb = if sun < 5.0 {
                        [250, 215, 130]
                    } else if y > 24 {
                        [40, 80, 70]
                    } else {
                        [90 + i as u8 * 12, 110, 170 - i as u8 * 8]
                    };
                    out.extend([rgb[0], rgb[1], rgb[2], 255]);
                }
            }
            Picture::from_rgba(w, h, out)
        })
        .collect()
});

fn peaks() -> impl Iterator<Item = f32> {
    (0..240).map(|i| {
        let x = i as f32;
        (0.25
            + 0.6 * (x * 0.11).sin().abs() * (0.5 + 0.5 * (x * 0.037).cos())
            + (x * 1.7).sin() * 0.12)
            .clamp(0.05, 1.0)
    })
}

fn money(v: f64) -> String {
    format!("€{v:.0}")
}

fn percent(v: f64) -> String {
    format!("{v:.0}%")
}

fn degrees(v: f64) -> String {
    format!("{v:.1}°")
}

fn histogram(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials.price;
    let counts = (0..40).map(|i| {
        let x = i as f64;
        (30.0 * (-((x - 12.0) / 7.0).powi(2)).exp()
            + 16.0 * (-((x - 28.0) / 5.0).powi(2)).exp()
            + 2.0)
            .round()
    });
    let slider = HistogramSlider::new("price", "Lowest price", "Highest price", counts)
        .range(0.0, 600.0)
        .step(10.0)
        .format(money)
        .bind(m, |s: &mut App| &mut st(s).price)
        .build(cx);
    narrow(cx, 420.0).child(slider).child(
        text(format!(
            "Rooms from {} to {} a night",
            money(m.start()),
            money(m.end())
        ))
        .key("price-note")
        .font_size(cx.theme().text.sm.size)
        .color(cx.theme().colors.text_muted),
    )
}

fn ruler(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    narrow(cx, 420.0)
        .align(weft::Align::Center)
        .child(
            RulerSlider::new("zoom", "Weight")
                .range(0.0, 150.0)
                .step(1.0)
                .width(stage_w(cx, 360.0))
                .format(|v| format!("{v:.0} kg"))
                .bind(&m.zoom, |s: &mut App| &mut st(s).zoom)
                .build(cx),
        )
        .child(
            RulerSlider::<App>::new("zoom-off", "Height")
                .range(100.0, 220.0)
                .width(stage_w(cx, 360.0))
                .disabled(true)
                .build(cx),
        )
}

fn scrub(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    let width = stage_w(cx, 320.0);
    narrow(cx, 320.0)
        .child(
            ScrubSlider::new("brightness", "Brightness")
                .width(width)
                .format(percent)
                .bind(&m.brightness, |s: &mut App| &mut st(s).brightness)
                .build(cx),
        )
        .child(
            ScrubSlider::new("opacity", "Opacity")
                .width(width)
                .step(5.0)
                .ticks(10)
                .format(percent)
                .bind(&m.opacity, |s: &mut App| &mut st(s).opacity)
                .build(cx),
        )
        .child(
            ScrubSlider::<App>::new("locked", "Locked")
                .width(width)
                .value(50.0)
                .disabled(true)
                .build(cx),
        )
}

fn balance(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    narrow(cx, 340.0)
        .child(
            BalanceSlider::new("balance", "Balance")
                .ends("Left", "Right")
                .bind(&m.balance, |s: &mut App| &mut st(s).balance)
                .build(cx),
        )
        .child(
            BalanceSlider::new("tone", "Temperature")
                .range(-5.0, 5.0)
                .step(0.5)
                .ends("Cooler", "Warmer")
                .bind(&m.tone, |s: &mut App| &mut st(s).tone)
                .build(cx),
        )
}

fn steps(s: &App, cx: &Cx) -> El<App> {
    let stops = [
        StepStop::new("Draft").caption("Quick, with rough edges"),
        StepStop::new("Good").caption("Fine for a review"),
        StepStop::new("Sharp").caption("For printing small"),
        StepStop::new("Full").caption("Every pixel, takes a while"),
    ];
    narrow(cx, 380.0).child(
        StepSlider::new("speed", "Export quality", stops)
            .bind(&s.library.dials.speed, |s: &mut App| &mut st(s).speed)
            .build(cx),
    )
}

fn fader(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    demos(cx)
        .child(
            VerticalFader::new("volume", "Music")
                .format(percent)
                .bind(&m.volume, |s: &mut App| &mut st(s).volume)
                .build(cx),
        )
        .child(
            VerticalFader::new("gain", "Voice")
                .range(-12.0, 12.0)
                .origin(0.0)
                .format(|v| format!("{v:+.0} dB"))
                .bind(&m.gain, |s: &mut App| &mut st(s).gain)
                .build(cx),
        )
        .child(
            VerticalFader::<App>::new("muted", "Effects")
                .value(40.0)
                .disabled(true)
                .format(percent)
                .build(cx),
        )
}

fn bands(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let m = &s.library.dials.bands;
    let eq = EqualizerBands::new("eq", "Equalizer", ["60", "150", "400", "1k", "3k", "12k"])
        .spread(0.45)
        .format(|v| format!("{v:+.1}"))
        .bind(m, |s: &mut App| &mut st(s).bands)
        .build(cx);
    col()
        .align(weft::Align::Center)
        .gap(t.spacing.s4)
        .child(eq)
        .child(
            Button::new("eq-flat", "Flat")
                .variant(ButtonVariant::Secondary)
                .on_press(|s: &mut App, _| st(s).bands.set([0.0; 6]))
                .build(cx),
        )
}

fn easing(s: &App, cx: &Cx) -> El<App> {
    EasingEditor::new(
        "easing",
        EasingLabels {
            name: "Easing".into(),
            first: "First handle".into(),
            second: "Second handle".into(),
            preview: "Preview of the motion".into(),
        },
        CubicBezier::EASE,
    )
    .presets([
        ("Ease", CubicBezier::EASE),
        ("Out", CubicBezier::EASE_OUT),
        ("Overshoot", CubicBezier::SPRING),
        ("Linear", CubicBezier::LINEAR),
    ])
    .bind(&s.library.dials.easing, |s: &mut App| &mut st(s).easing)
    .build(cx)
}

fn xy(s: &App, cx: &Cx) -> El<App> {
    XyPad::new("xy", "Warmth", "Contrast")
        .bind(&s.library.dials.xy, |s: &mut App| &mut st(s).xy)
        .build(cx)
}

fn stick(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials.stick;
    let t = cx.theme();
    col()
        .align(weft::Align::Center)
        .gap(t.spacing.s3)
        .child(
            JoyPad::new("stick", "Camera")
                .bind(m, |s: &mut App| &mut st(s).stick)
                .build(cx),
        )
        .child(
            text(format!("Pan {:+.2}, tilt {:+.2}", m.x(), m.y()))
                .key("stick-note")
                .tabular_nums()
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted),
        )
}

fn angle(s: &App, cx: &Cx) -> El<App> {
    demos(cx)
        .child(
            AnglePicker::new("angle", "Light direction")
                .bind(&s.library.dials.angle, |s: &mut App| &mut st(s).angle)
                .build(cx),
        )
        .child(
            AnglePicker::<App>::new("angle-off", "Locked direction")
                .value(300.0)
                .disabled(true)
                .build(cx),
        )
}

fn compass(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    let points = ["N", "E", "S", "W"];
    let t = cx.theme();
    col()
        .align(weft::Align::Center)
        .gap(t.spacing.s5)
        .child(
            Compass::new("rose", "Heading", points)
                .bind(&m.heading, |s: &mut App| &mut st(s).heading)
                .build(cx),
        )
        .child(
            Compass::new("tape", "Course", points)
                .tape(true)
                .size(stage_w(cx, 340.0))
                .bind(&m.tape, |s: &mut App| &mut st(s).tape)
                .build(cx),
        )
}

fn thermostat(s: &App, cx: &Cx) -> El<App> {
    Thermostat::new("heat", "Living room")
        .current(18.5, "Now 18.5°")
        .format(degrees)
        .bind(&s.library.dials.heat, |s: &mut App| &mut st(s).heat)
        .build(cx)
}

fn arcs(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    demos(cx)
        .child(
            ArcSlider::new("charge", "Charge limit")
                .format(percent)
                .caption("charge limit")
                .bind(&m.arc, |s: &mut App| &mut st(s).arc)
                .build(cx),
        )
        .child(
            ArcSlider::between("hours", "Opens", "Closes")
                .range(0.0, 24.0)
                .format(|v| format!("{v:.0}:00"))
                .caption("open hours")
                .bind_range(&m.hours, |s: &mut App| &mut st(s).hours)
                .build(cx),
        )
}

fn meter(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let m = &s.library.dials.meter;
    col()
        .gap(t.spacing.s5)
        .align(weft::Align::Center)
        .child(PeakMeter::new("meter", ["L", "R"], m).build(cx))
        .child(
            PeakMeter::new("meter-up", ["L", "R"], m)
                .vertical(true)
                .length(120.0)
                .segments(16)
                .build(cx),
        )
        .child(
            Button::new("meter-feed", "Play a beat")
                .variant(ButtonVariant::Secondary)
                .on_press(|s: &mut App, _| {
                    let d = st(s);
                    const BEATS: [[f32; 2]; 4] =
                        [[0.97, 0.9], [0.4, 0.5], [0.66, 0.3], [0.2, 0.15]];
                    d.meter.push(BEATS[d.beat % 4], 0.4);
                    d.beat += 1;
                })
                .build(cx),
        )
}

fn timeline(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let m = &s.library.dials.film;
    let chapters = [
        Chapter::new(0.0, "Arrival"),
        Chapter::new(95.0, "The harbour"),
        Chapter::new(250.0, "Night market"),
        Chapter::new(420.0, "Way home"),
    ];
    let bar = TimelineScrubber::new("film", "Position", 540.0)
        .chapters(chapters)
        .buffered(330.0)
        .preview(|cx: &Cx, at: f64| {
            let frame = (at / 540.0 * 7.0).round() as usize;
            image(&FRAMES[frame.min(7)])
                .label("Frame at the pointer")
                .fit(ImageFit::Cover)
                .size(144.0, 80.0)
                .radius(cx.theme().radii.small)
        })
        .bind(m, |s: &mut App| &mut st(s).film)
        .build(cx);
    narrow(cx, 520.0)
        .child(el().h(128.0))
        .child(bar)
        .gap(t.spacing.s2)
}

fn trim(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    narrow(cx, 500.0)
        .child(
            TrimSlider::new("clip", "Clip start", "Clip end", 60.0)
                .peaks(peaks())
                .shortest(5.0)
                .playhead(21.0)
                .bind(&m.clip, |s: &mut App| &mut st(s).clip)
                .build(cx),
        )
        .child(
            TrimSlider::new("cut", "Film start", "Film end", 12.0)
                .frames(FRAMES.iter().cloned())
                .format(|v| format!("{v:.1} s"))
                .bind(&m.cut, |s: &mut App| &mut st(s).cut)
                .build(cx),
        )
}

fn scale(s: &App, cx: &Cx) -> El<App> {
    narrow(cx, 640.0)
        .child(
            ColorScale::new("scale", "Lagoon", Color::hex(0x0E8A8A))
                .copied(s.library.dials.copied)
                .on_copy(|s: &mut App, _, (i, hex)| {
                    st(s).copied = Some(i);
                    say(s, "color-scale", format!("Copied {hex}"));
                })
                .build(cx),
        )
        .child(note(s, cx, "color-scale", "Press a step to copy its hex"))
}

fn palettes(s: &App, cx: &Cx) -> El<App> {
    let p = |id: &str, name: &str, colors: [u32; 5]| {
        NamedPalette::new(id, name, colors.map(Color::hex))
    };
    narrow(cx, 320.0).child(
        PalettePicker::new(
            "palettes",
            "Chart palette",
            [
                p(
                    "harbour",
                    "Harbour",
                    [0x14324A, 0x1F6F8B, 0x5FB0B7, 0xF2D492, 0xE86A50],
                ),
                p(
                    "orchard",
                    "Orchard",
                    [0x3B5D3A, 0x8AA65B, 0xE8C547, 0xD9772B, 0x8C2F39],
                ),
                p(
                    "dusk",
                    "Dusk",
                    [0x2B2D5C, 0x5B4B8A, 0x9D6B9E, 0xD98F8F, 0xF4C7A1],
                ),
            ],
        )
        .selected(s.library.dials.palette.clone())
        .on_select(|s: &mut App, _, id| st(s).palette = id)
        .build(cx),
    )
}

fn swatches(s: &App, cx: &Cx) -> El<App> {
    let names: [(&str, u32); 16] = [
        ("Coral", 0xE86A50),
        ("Amber", 0xE8A53A),
        ("Lemon", 0xE8D547),
        ("Leaf", 0x6FA84F),
        ("Lagoon", 0x0E8A8A),
        ("Sky", 0x4A9BD9),
        ("Cobalt", 0x3457C4),
        ("Violet", 0x7A55C2),
        ("Plum", 0x9D3E82),
        ("Rose", 0xD9577A),
        ("Sand", 0xD8C3A0),
        ("Clay", 0xA5694F),
        ("Moss", 0x55683F),
        ("Slate", 0x5B6775),
        ("Ink", 0x1D2430),
        ("Chalk", 0xF2F0EA),
    ];
    SwatchGrid::new(
        "swatches",
        "Label colour",
        names.map(|(n, c)| NamedColor::new(n, Color::hex(c))),
    )
    .selected(s.library.dials.swatch)
    .on_select(|s: &mut App, _, i| st(s).swatch = i)
    .build(cx)
}

fn contrast(s: &App, cx: &Cx) -> El<App> {
    let swapped = s.library.dials.swapped;
    let (a, b) = (Color::hex(0x6B7A90), Color::hex(0xFFF9EC));
    let (ink, paper) = if swapped { (b, a) } else { (a, b) };
    narrow(cx, 420.0).child(
        ContrastCheck::new(
            "contrast",
            ContrastLabels {
                name: "Contrast".into(),
                sample: "The ferry leaves at a quarter past nine from the north pier.".into(),
                heading: "Timetable".into(),
                text: "Text".into(),
                background: "Background".into(),
                swap: "Swap colours".into(),
                pass: "Pass".into(),
                fail: "Fail".into(),
                levels: [
                    "AA text".into(),
                    "AAA text".into(),
                    "AA large".into(),
                    "AAA large".into(),
                ],
            },
            ink,
            paper,
        )
        .on_swap(|s: &mut App, _| {
            let d = st(s);
            d.swapped = !d.swapped;
        })
        .build(cx),
    )
}

fn image_palette(s: &App, cx: &Cx) -> El<App> {
    narrow(cx, 420.0)
        .child(
            ImagePalette::new(
                "picked",
                "Colours of the photo",
                s.library.dials.picked.clone(),
            )
            .picture(&LANDSCAPE, "An evening landscape")
            .on_copy(|s: &mut App, _, hex| say(s, "image-palette", format!("Copied {hex}")))
            .build(cx),
        )
        .child(note(
            s,
            cx,
            "image-palette",
            "Press a colour to copy its hex",
        ))
}

fn wheel(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.dials;
    demos(cx)
        .child(
            ShadeWheel::new("wheel", "Hue", "Saturation and brightness")
                .bind(&m.wheel, |s: &mut App| &mut st(s).wheel)
                .build(cx),
        )
        .child(
            ShadeWheel::new("disc", "Disc hue", "Disc saturation and brightness")
                .shape(ShadeShape::Disc)
                .bind(&m.disc, |s: &mut App| &mut st(s).disc)
                .build(cx),
        )
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let (key, title, demo, description, code): (&str, &str, El<App>, &str, &str) = match id {
        "histogram-slider" => (
            "price-example",
            "Price per night",
            histogram(s, cx),
            "A range picked over bars that say how many there are at each place.",
            r#"HistogramSlider::new("price", "Lowest price", "Highest price", counts)
    .range(0.0, 600.0)
    .step(10.0)
    .bind(&s.price, |s| &mut s.price)
    .build(cx)"#,
        ),
        "ruler-slider" => (
            "weight-example",
            "Weight",
            ruler(s, cx),
            "A ruler that slides under a needle, carries on when thrown and rests on a mark.",
            r#"RulerSlider::new("weight", "Weight")
    .range(0.0, 150.0)
    .bind(&s.weight, |s| &mut s.weight)
    .build(cx)"#,
        ),
        "scrub-slider" => (
            "adjust-example",
            "Adjustments",
            scrub(s, cx),
            "A wide pill with the label and value inside; the words change ink over the fill.",
            r#"ScrubSlider::new("brightness", "Brightness")
    .bind(&s.brightness, |s| &mut s.brightness)
    .build(cx)"#,
        ),
        "balance-slider" => (
            "balance-example",
            "From the middle",
            balance(s, cx),
            "Filled from the middle, which the handle snaps to.",
            r#"BalanceSlider::new("balance", "Balance")
    .ends("Left", "Right")
    .bind(&s.balance, |s| &mut s.balance)
    .build(cx)"#,
        ),
        "step-slider" => (
            "quality-example",
            "Named stops",
            steps(s, cx),
            "A few stops with names, and words for the chosen one.",
            r#"StepSlider::new("quality", "Export quality", [StepStop::new("Draft"), StepStop::new("Full")])
    .bind(&s.quality, |s| &mut s.quality)
    .build(cx)"#,
        ),
        "vertical-fader" => (
            "mix-example",
            "Faders",
            fader(s, cx),
            "Upright, filled from the bottom or from any point.",
            r#"VerticalFader::new("voice", "Voice")
    .range(-12.0, 12.0)
    .origin(0.0)
    .bind(&s.voice, |s| &mut s.voice)
    .build(cx)"#,
        ),
        "equalizer-bands" => (
            "eq-example",
            "Six bands",
            bands(s, cx),
            "Faders with the curve through them; a pulled band takes its neighbours along.",
            r#"EqualizerBands::new("eq", "Equalizer", ["60", "150", "400", "1k", "3k", "12k"])
    .spread(0.45)
    .bind(&s.bands, |s| &mut s.bands)
    .build(cx)"#,
        ),
        "easing-editor" => (
            "easing-example",
            "A curve and how it moves",
            easing(s, cx),
            "Drag a handle, or use the arrows on it; the dot below moves by the curve.",
            r#"EasingEditor::new("easing", labels, CubicBezier::EASE)
    .presets([("Ease", CubicBezier::EASE)])
    .bind(&s.easing, |s| &mut s.easing)
    .build(cx)"#,
        ),
        "xy-pad" => (
            "grade-example",
            "Two values at once",
            xy(s, cx),
            "A crosshair on a square, with both axes named.",
            r#"XyPad::new("grade", "Warmth", "Contrast")
    .bind(&s.grade, |s| &mut s.grade)
    .build(cx)"#,
        ),
        "joy-pad" => (
            "camera-example",
            "A stick",
            stick(s, cx),
            "Pushes while held and springs back to the middle when let go.",
            r#"JoyPad::new("camera", "Camera")
    .bind(&s.stick, |s| &mut s.stick)
    .build(cx)"#,
        ),
        "angle-picker" => (
            "light-example",
            "Direction",
            angle(s, cx),
            "An angle on a round face; a drag holds at every eighth of the turn.",
            r#"AnglePicker::new("light", "Light direction")
    .bind(&s.angle, |s| &mut s.angle)
    .build(cx)"#,
        ),
        "compass" => (
            "heading-example",
            "Round and tape",
            compass(s, cx),
            "A heading as a turning card or a sliding tape.",
            r#"Compass::new("heading", "Heading", ["N", "E", "S", "W"])
    .bind(&s.heading, |s| &mut s.heading)
    .build(cx)"#,
        ),
        "thermostat" => (
            "room-example",
            "A room",
            thermostat(s, cx),
            "The set point on an arc from cold to warm, lit between it and what is now.",
            r#"Thermostat::new("room", "Living room")
    .current(18.5, "Now 18.5°")
    .bind(&s.heat, |s| &mut s.heat)
    .build(cx)"#,
        ),
        "arc-slider" => (
            "arcs-example",
            "One handle or two",
            arcs(s, cx),
            "An arc with the value in the middle.",
            r#"ArcSlider::between("hours", "Opens", "Closes")
    .range(0.0, 24.0)
    .bind_range(&s.hours, |s| &mut s.hours)
    .build(cx)"#,
        ),
        "peak-meter" => (
            "output-example",
            "Output level",
            meter(s, cx),
            "Segments for each channel, the recent peak held for a moment.",
            r#"meter.push([left, right], seconds);
PeakMeter::new("output", ["L", "R"], &meter).build(cx)"#,
        ),
        "timeline-scrubber" => (
            "film-example",
            "A film",
            timeline(s, cx),
            "Chapters, what has loaded, and a card at the pointer with what is there.",
            r#"TimelineScrubber::new("film", "Position", 540.0)
    .chapters(chapters)
    .buffered(330.0)
    .preview(|cx, at| frame(at))
    .bind(&s.film, |s| &mut s.film)
    .build(cx)"#,
        ),
        "trim-slider" => (
            "trim-example",
            "Sound and film",
            trim(s, cx),
            "Two ends over a waveform or over frames, with a shortest part that can be kept.",
            r#"TrimSlider::new("clip", "Clip start", "Clip end", 60.0)
    .peaks(peaks)
    .shortest(5.0)
    .bind(&s.clip, |s| &mut s.clip)
    .build(cx)"#,
        ),
        "color-scale" => (
            "scale-example",
            "Tints and shades",
            scale(s, cx),
            "Eleven steps of one colour with the contrast of the words on each.",
            r#"ColorScale::new("scale", "Lagoon", Color::hex(0x0E8A8A))
    .on_copy(|s, act, (step, hex)| s.copied = Some(step))
    .build(cx)"#,
        ),
        "palette-picker" => (
            "palette-example",
            "Named palettes",
            palettes(s, cx),
            "One palette from a list of strips.",
            r#"PalettePicker::new("palettes", "Chart palette", palettes)
    .selected("harbour")
    .on_select(|s, act, id| s.palette = id)
    .build(cx)"#,
        ),
        "swatch-grid" => (
            "label-example",
            "A grid of colours",
            swatches(s, cx),
            "Arrows move in the grid; the chosen colour's name and hex are under it.",
            r#"SwatchGrid::new("label", "Label colour", colors)
    .selected(2)
    .on_select(|s, act, i| s.label = i)
    .build(cx)"#,
        ),
        "contrast-check" => (
            "pair-example",
            "Two colours",
            contrast(s, cx),
            "The ratio, and the four levels it reaches or does not.",
            r#"ContrastCheck::new("pair", labels, text, background)
    .on_swap(|s, act| s.swapped = !s.swapped)
    .build(cx)"#,
        ),
        "image-palette" => (
            "photo-example",
            "From a photo",
            image_palette(s, cx),
            "The main colours of a picture's pixels, in their shares.",
            r#"let colors = main_colors(&rgba, 6); // once, when the picture arrives
ImagePalette::new("photo", "Colours", colors).picture(&picture, "A landscape").build(cx)"#,
        ),
        "shade-wheel" => (
            "wheel-example",
            "Triangle and disc",
            wheel(s, cx),
            "A ring of hues round the hue's tints and shades.",
            r#"ShadeWheel::new("wheel", "Hue", "Saturation and brightness")
    .shape(ShadeShape::Triangle)
    .bind(&s.wheel, |s| &mut s.wheel)
    .build(cx)"#,
        ),
        _ => return None,
    };
    let example = Example::new(key, title, stack(cx, [demo]))
        .description(description)
        .code(code);
    Some(DocPage::of(id).example(example).build(s, cx))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}
