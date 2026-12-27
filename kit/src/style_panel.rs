//! [`StylePanel`]: the live theme settings, and [`StyleSettings`], what
//! they are and the themes they make.

use std::fmt;
use std::rc::Rc;

use weft::{
    Act, Color, ColorExt, ControlShape, CornerStyle, Cx, El, Key, Role, Scheme, SchemeChoice,
    SpringSpec, Theme, col,
};

use crate::button::ButtonSize;
use crate::choice::Choice;
use crate::field::Field;
use crate::look::Action;
use crate::segmented::Segmented;
use crate::settings::{Swatch, SwatchPicker};
use crate::theme_switcher::ThemeSwitcher;

/// The accent: the theme's own, or one of a fixed palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccentColor {
    /// The accent of the base theme.
    #[default]
    Theme,
    /// Blue.
    Blue,
    /// Indigo.
    Indigo,
    /// Violet.
    Violet,
    /// Magenta.
    Magenta,
    /// Pink.
    Pink,
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Yellow.
    Yellow,
    /// Moss.
    Moss,
    /// Green.
    Green,
    /// Emerald.
    Emerald,
    /// Aqua.
    Aqua,
    /// Cyan.
    Cyan,
}

impl AccentColor {
    /// Every accent, in the order the panel shows them.
    pub const ALL: [AccentColor; 14] = [
        AccentColor::Theme,
        AccentColor::Blue,
        AccentColor::Indigo,
        AccentColor::Violet,
        AccentColor::Magenta,
        AccentColor::Pink,
        AccentColor::Red,
        AccentColor::Orange,
        AccentColor::Yellow,
        AccentColor::Moss,
        AccentColor::Green,
        AccentColor::Emerald,
        AccentColor::Aqua,
        AccentColor::Cyan,
    ];

    /// Its name, in English.
    pub fn name(self) -> &'static str {
        match self {
            AccentColor::Theme => "Theme",
            AccentColor::Blue => "Blue",
            AccentColor::Indigo => "Indigo",
            AccentColor::Violet => "Violet",
            AccentColor::Magenta => "Magenta",
            AccentColor::Pink => "Pink",
            AccentColor::Red => "Red",
            AccentColor::Orange => "Orange",
            AccentColor::Yellow => "Yellow",
            AccentColor::Moss => "Moss",
            AccentColor::Green => "Green",
            AccentColor::Emerald => "Emerald",
            AccentColor::Aqua => "Aqua",
            AccentColor::Cyan => "Cyan",
        }
    }

    /// The colour in `scheme` (deeper on light, brighter on dark); `None` for the theme's own.
    pub fn color(self, scheme: Scheme) -> Option<Color> {
        let (light, dark) = match self {
            AccentColor::Theme => return None,
            AccentColor::Blue => (0x2563EB, 0x4F8DF7),
            AccentColor::Indigo => (0x4F46E5, 0x818CF8),
            AccentColor::Violet => (0x7C3AED, 0xA78BFA),
            AccentColor::Magenta => (0xC026D3, 0xE879F9),
            AccentColor::Pink => (0xDB2777, 0xF472B6),
            AccentColor::Red => (0xDC2626, 0xF87171),
            AccentColor::Orange => (0xEA580C, 0xFB923C),
            AccentColor::Yellow => (0xCA8A04, 0xFACC15),
            AccentColor::Moss => (0x65A30D, 0xA3E635),
            AccentColor::Green => (0x16A34A, 0x4ADE80),
            AccentColor::Emerald => (0x059669, 0x34D399),
            AccentColor::Aqua => (0x0D9488, 0x2DD4BF),
            AccentColor::Cyan => (0x0891B2, 0x22D3EE),
        };
        Some(Color::hex(if scheme.is_dark() { dark } else { light }))
    }
}

/// Whether the colours of the theme are gradients: the accent's own, or one of a fixed set of
/// pairs, which take the place of the accent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GradientColor {
    /// One colour each.
    #[default]
    None,
    /// The accent, running to its neighbour on the colour wheel.
    Accent,
    /// Orange to pink.
    Sunset,
    /// Red to amber.
    Ember,
    /// Pink to violet.
    Candy,
    /// Indigo to magenta.
    Grape,
    /// Blue to cyan.
    Ocean,
    /// Teal to indigo.
    Aurora,
    /// Green to teal.
    Forest,
    /// Lime to emerald.
    Spring,
}

impl GradientColor {
    /// Every gradient, in the order the panel shows them.
    pub const ALL: [GradientColor; 10] = [
        GradientColor::None,
        GradientColor::Accent,
        GradientColor::Sunset,
        GradientColor::Ember,
        GradientColor::Candy,
        GradientColor::Grape,
        GradientColor::Ocean,
        GradientColor::Aurora,
        GradientColor::Forest,
        GradientColor::Spring,
    ];

    /// What a file of settings and the key of its swatch call it (`"sunset"`).
    pub fn name(self) -> &'static str {
        match self {
            GradientColor::None => "none",
            GradientColor::Accent => "accent",
            GradientColor::Sunset => "sunset",
            GradientColor::Ember => "ember",
            GradientColor::Candy => "candy",
            GradientColor::Grape => "grape",
            GradientColor::Ocean => "ocean",
            GradientColor::Aurora => "aurora",
            GradientColor::Forest => "forest",
            GradientColor::Spring => "spring",
        }
    }

    /// Its two colours in `scheme`; `None` for the ones that have none of their own.
    pub fn colors(self, scheme: Scheme) -> Option<(Color, Color)> {
        let (light, dark) = match self {
            GradientColor::None | GradientColor::Accent => return None,
            GradientColor::Sunset => ((0xC2410C, 0xDB2777), (0xFB923C, 0xF472B6)),
            GradientColor::Ember => ((0xDC2626, 0xB45309), (0xF87171, 0xFBBF24)),
            GradientColor::Candy => ((0xDB2777, 0x7C3AED), (0xF472B6, 0xA78BFA)),
            GradientColor::Grape => ((0x4F46E5, 0xC026D3), (0x818CF8, 0xE879F9)),
            GradientColor::Ocean => ((0x1D4ED8, 0x0E7490), (0x60A5FA, 0x22D3EE)),
            GradientColor::Aurora => ((0x0F766E, 0x4F46E5), (0x2DD4BF, 0x818CF8)),
            GradientColor::Forest => ((0x15803D, 0x0F766E), (0x4ADE80, 0x22D3EE)),
            GradientColor::Spring => ((0x4D7C0F, 0x047857), (0xBEF264, 0x34D399)),
        };
        let (from, to) = if scheme.is_dark() { dark } else { light };
        Some((Color::hex(from), Color::hex(to)))
    }
}

/// The tint of the greys: surfaces, text and lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NeutralColor {
    /// The base theme's greys.
    #[default]
    Gray,
    /// Cool, toward blue.
    Slate,
    /// Warm, toward sand.
    Sand,
}

impl NeutralColor {
    /// Every neutral, in the order the panel shows them.
    pub const ALL: [NeutralColor; 3] =
        [NeutralColor::Gray, NeutralColor::Slate, NeutralColor::Sand];

    /// Its name, in English.
    pub fn name(self) -> &'static str {
        match self {
            NeutralColor::Gray => "Gray",
            NeutralColor::Slate => "Slate",
            NeutralColor::Sand => "Sand",
        }
    }

    /// The colour the greys move toward; `None` for the theme's own.
    pub fn tint(self) -> Option<Color> {
        match self {
            NeutralColor::Gray => None,
            NeutralColor::Slate => Some(Color::hex(0x4F6A9A)),
            NeutralColor::Sand => Some(Color::hex(0x9A8360)),
        }
    }
}

/// How big everything is, from 90 to 110 percent: text, spacing and corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scaling {
    /// 90 %.
    S90,
    /// 95 %.
    S95,
    /// 100 %.
    #[default]
    S100,
    /// 105 %.
    S105,
    /// 110 %.
    S110,
}

impl Scaling {
    /// Every scaling, smallest first.
    pub const ALL: [Scaling; 5] = [
        Scaling::S90,
        Scaling::S95,
        Scaling::S100,
        Scaling::S105,
        Scaling::S110,
    ];

    /// The factor, 0.9 to 1.1.
    pub fn factor(self) -> f32 {
        match self {
            Scaling::S90 => 0.9,
            Scaling::S95 => 0.95,
            Scaling::S100 => 1.0,
            Scaling::S105 => 1.05,
            Scaling::S110 => 1.1,
        }
    }

    /// Its name, as a percentage.
    pub fn name(self) -> &'static str {
        match self {
            Scaling::S90 => "90",
            Scaling::S95 => "95",
            Scaling::S100 => "100",
            Scaling::S105 => "105",
            Scaling::S110 => "110",
        }
    }
}

/// How often motion that repeats on its own (a spinner, a shimmer) is drawn. Motion that follows
/// a hand or comes to rest is drawn at the display's rate whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoopRate {
    /// About 60 times a second, which spares the battery on a faster display.
    #[default]
    Saving,
    /// At each refresh of the display.
    Display,
}

impl LoopRate {
    /// Every setting, in the order the panel shows them.
    pub const ALL: [LoopRate; 2] = [LoopRate::Saving, LoopRate::Display];

    /// The most frames a second (`Act::set_unsteered_fps`); `None` is the display's rate.
    pub fn fps(self) -> Option<u16> {
        match self {
            LoopRate::Saving => Some(60),
            LoopRate::Display => None,
        }
    }
}

/// Which of the theme's motions play. Small ones are the quick time and the snappy spring
/// (presses, toggles); large ones the normal and slow times and the gentle and bouncy springs
/// (panels, sheets). Motions a part sets for itself rather than from the theme are not
/// changed; the person's reduced-motion setting still holds over all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transitions {
    /// Every motion.
    #[default]
    All,
    /// The small ones only.
    Micro,
    /// The large ones only.
    Macro,
    /// None of the theme's motions.
    None,
}

impl Transitions {
    /// Every setting, in the order the panel shows them.
    pub const ALL: [Transitions; 4] = [
        Transitions::All,
        Transitions::Micro,
        Transitions::Macro,
        Transitions::None,
    ];

    /// Its name, in English.
    pub fn name(self) -> &'static str {
        match self {
            Transitions::All => "All",
            Transitions::Micro => "Micro",
            Transitions::Macro => "Macro",
            Transitions::None => "None",
        }
    }
}

/// What a solid fill (a primary button, a checked box) is filled with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SolidStyle {
    /// The accent.
    #[default]
    Color,
    /// The strongest text colour: black on light, white on dark.
    Contrast,
}

impl SolidStyle {
    /// Every style, in the order the panel shows them.
    pub const ALL: [SolidStyle; 2] = [SolidStyle::Color, SolidStyle::Contrast];

    /// Its name, in English.
    pub fn name(self) -> &'static str {
        match self {
            SolidStyle::Color => "Color",
            SolidStyle::Contrast => "Contrast",
        }
    }
}

/// How strong the lines round cards, fields and dividers are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BorderStyle {
    /// Fainter than the theme's.
    Subtle,
    /// The theme's.
    #[default]
    Default,
    /// The theme's strong line everywhere.
    Strong,
}

impl BorderStyle {
    /// Every style, in the order the panel shows them.
    pub const ALL: [BorderStyle; 3] = [
        BorderStyle::Subtle,
        BorderStyle::Default,
        BorderStyle::Strong,
    ];

    /// Its name, in English.
    pub fn name(self) -> &'static str {
        match self {
            BorderStyle::Subtle => "Subtle",
            BorderStyle::Default => "Default",
            BorderStyle::Strong => "Strong",
        }
    }
}

/// The corner styles, in the order the panel shows them.
const CORNERS: [CornerStyle; 3] = [CornerStyle::Sharp, CornerStyle::Soft, CornerStyle::Round];

/// The control shapes, in the order the panel shows them.
const SHAPES: [ControlShape; 3] = [ControlShape::Default, ControlShape::Pill, ControlShape::Box];

// What a file of settings calls the ones that have no name of their own.

fn corner_name(c: CornerStyle) -> &'static str {
    match c {
        CornerStyle::Sharp => "sharp",
        CornerStyle::Soft => "soft",
        CornerStyle::Round => "round",
    }
}

fn shape_name(s: ControlShape) -> &'static str {
    match s {
        ControlShape::Default => "default",
        ControlShape::Pill => "pill",
        ControlShape::Box => "box",
    }
}

const SCHEMES: [SchemeChoice; 3] = [
    SchemeChoice::Light,
    SchemeChoice::Dark,
    SchemeChoice::System,
];

fn scheme_name(s: SchemeChoice) -> &'static str {
    match s {
        SchemeChoice::Light => "light",
        SchemeChoice::Dark => "dark",
        SchemeChoice::System => "system",
    }
}

fn loops_name(r: LoopRate) -> &'static str {
    match r {
        LoopRate::Saving => "saving",
        LoopRate::Display => "display",
    }
}

/// Everything a [`StylePanel`] sets. Keep one in the state; [`StyleSettings::install`] (or a
/// change in the panel) gives the window the themes it makes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleSettings {
    /// Light, dark or the system's.
    pub scheme: SchemeChoice,
    /// The accent.
    pub accent: AccentColor,
    /// Whether the colours are gradients.
    pub gradient: GradientColor,
    /// The tint of the greys.
    pub neutral: NeutralColor,
    /// The corners.
    pub radius: CornerStyle,
    /// Pill vs. non-pill shape on controls.
    pub shape: ControlShape,
    /// How big everything is.
    pub scaling: Scaling,
    /// Which motions play.
    pub transitions: Transitions,
    /// What solid fills are filled with.
    pub solid: SolidStyle,
    /// How strong lines are.
    pub border: BorderStyle,
    /// How often motion that repeats is drawn.
    pub loops: LoopRate,
}

/// A line for each setting, its name and what it is set to, for a file of the app's:
/// [`StyleSettings::read`] reads it back.
impl fmt::Display for StyleSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "scheme={}", scheme_name(self.scheme))?;
        writeln!(f, "accent={}", self.accent.name())?;
        writeln!(f, "gradient={}", self.gradient.name())?;
        writeln!(f, "neutral={}", self.neutral.name())?;
        writeln!(f, "radius={}", corner_name(self.radius))?;
        writeln!(f, "shape={}", shape_name(self.shape))?;
        writeln!(f, "scaling={}", self.scaling.name())?;
        writeln!(f, "transitions={}", self.transitions.name())?;
        writeln!(f, "solid={}", self.solid.name())?;
        writeln!(f, "border={}", self.border.name())?;
        writeln!(f, "loops={}", loops_name(self.loops))
    }
}

impl StyleSettings {
    /// The settings `text` holds, as `to_string` wrote them. What is missing or not known (the
    /// file of another version, or one cut short) is left at its default.
    pub fn read(text: &str) -> StyleSettings {
        fn take<T: Copy>(to: &mut T, all: &[T], name: fn(T) -> &'static str, word: &str) {
            if let Some(&v) = all.iter().find(|&&v| name(v).eq_ignore_ascii_case(word)) {
                *to = v;
            }
        }
        let mut st = StyleSettings::default();
        for (key, word) in text.lines().filter_map(|l| l.split_once('=')) {
            let word = word.trim();
            match key.trim() {
                "scheme" => take(&mut st.scheme, &SCHEMES, scheme_name, word),
                "accent" => take(&mut st.accent, &AccentColor::ALL, AccentColor::name, word),
                "gradient" => take(
                    &mut st.gradient,
                    &GradientColor::ALL,
                    GradientColor::name,
                    word,
                ),
                "neutral" => take(
                    &mut st.neutral,
                    &NeutralColor::ALL,
                    NeutralColor::name,
                    word,
                ),
                "radius" => take(&mut st.radius, &CORNERS, corner_name, word),
                "shape" => take(&mut st.shape, &SHAPES, shape_name, word),
                "scaling" => take(&mut st.scaling, &Scaling::ALL, Scaling::name, word),
                "transitions" => take(
                    &mut st.transitions,
                    &Transitions::ALL,
                    Transitions::name,
                    word,
                ),
                "solid" => take(&mut st.solid, &SolidStyle::ALL, SolidStyle::name, word),
                "border" => take(&mut st.border, &BorderStyle::ALL, BorderStyle::name, word),
                "loops" => take(&mut st.loops, &LoopRate::ALL, loops_name, word),
                _ => {}
            }
        }
        st
    }

    /// `base` with these settings on it (the scheme is the base's).
    pub fn apply(&self, base: Theme) -> Theme {
        let scheme = base.scheme;
        let mut t = base;
        if let Some(tint) = self.neutral.tint() {
            let (surface, ink, line) = if scheme.is_dark() {
                (0.10, 0.08, 0.16)
            } else {
                (0.05, 0.10, 0.14)
            };
            let c = &mut t.colors;
            for s in [&mut c.page, &mut c.raised, &mut c.sunken, &mut c.overlay] {
                *s = s.mix(tint, surface);
            }
            for s in [&mut c.text_body, &mut c.text_muted, &mut c.text_faint] {
                *s = s.mix(tint, ink);
            }
            for s in [&mut c.line, &mut c.line_strong] {
                let a = s.a;
                *s = s.with_alpha(1.0).mix(tint, line).with_alpha(a);
            }
        }
        if let Some(accent) = self.accent.color(scheme) {
            t = t.with_accent(accent);
        }
        if self.solid == SolidStyle::Contrast {
            let strong = t.colors.text_strong;
            t = t.with_accent(strong);
        }
        match self.gradient.colors(scheme) {
            // The strongest text colour is asked for, whatever the gradient.
            _ if self.gradient == GradientColor::None => {}
            Some((from, to)) if self.solid == SolidStyle::Color => {
                t = t.with_accent(from).with_gradient(Some(to));
            }
            _ => t = t.with_gradient(None),
        }
        match self.border {
            BorderStyle::Subtle => {
                let c = &mut t.colors;
                c.line = c.line.with_alpha(c.line.a * 0.6);
                c.line_strong = c.line_strong.with_alpha(c.line_strong.a * 0.7);
            }
            BorderStyle::Default => {}
            BorderStyle::Strong => {
                let c = &mut t.colors;
                c.line = c.line_strong;
                c.line_strong = c.line_strong.mix(c.text_muted, 0.35);
            }
        }
        t = t.with_corners(self.radius).with_control_shape(self.shape);
        let f = self.scaling.factor();
        if f != 1.0 {
            t = t.with_text_scale(f);
            let s = &mut t.spacing;
            for v in [
                &mut s.s1, &mut s.s2, &mut s.s3, &mut s.s4, &mut s.s5, &mut s.s6, &mut s.s7,
                &mut s.s8,
            ] {
                *v *= f;
            }
            let r = &mut t.radii;
            for v in [&mut r.small, &mut r.medium, &mut r.large] {
                *v *= f;
            }
        }
        let still = SpringSpec {
            stiffness: 0.0,
            damping: 0.0,
        };
        let m = &mut t.motion;
        if matches!(self.transitions, Transitions::Macro | Transitions::None) {
            m.fast = 0.0;
            m.spring_snappy = still;
        }
        if matches!(self.transitions, Transitions::Micro | Transitions::None) {
            m.normal = 0.0;
            m.slow = 0.0;
            m.spring_gentle = still;
            m.spring_bouncy = still;
        }
        t
    }

    /// The light and the dark theme these settings make from the default ones.
    pub fn themes(&self) -> (Theme, Theme) {
        self.themes_from(Theme::for_scheme)
    }

    /// The light and the dark theme these settings make from the ones `base` gives.
    pub fn themes_from(&self, base: fn(Scheme) -> Theme) -> (Theme, Theme) {
        (
            self.apply(base(Scheme::Light)),
            self.apply(base(Scheme::Dark)),
        )
    }

    /// Gives the window the scheme and the themes of these settings (from the default themes).
    pub fn install(&self, a: &mut Act) {
        self.install_from(Theme::for_scheme, a);
    }

    /// Gives the window the scheme and the themes of these settings, made from the ones `base`
    /// gives, and the rate of [`LoopRate::Display`] when they ask for it: the default leaves the
    /// pacing the app gave the window.
    pub fn install_from(&self, base: fn(Scheme) -> Theme, a: &mut Act) {
        let (light, dark) = self.themes_from(base);
        a.set_scheme(self.scheme);
        a.set_themes(light, dark);
        if self.loops == LoopRate::Display {
            a.set_unsteered_fps(self.loops.fps());
        }
    }
}

/// The words of a [`StylePanel`]: the name of each setting and of the scheme's choices.
/// `Default` is English; the names of the colours and styles are their `name()`.
#[derive(Clone, Debug, PartialEq)]
pub struct StyleWords {
    /// "Theme".
    pub scheme: String,
    /// "Light", "Dark" and "System".
    pub schemes: [String; 3],
    /// "Accent".
    pub accent: String,
    /// "Neutral".
    pub neutral: String,
    /// "Radius".
    pub radius: String,
    /// "Sharp", "Soft" and "Round".
    pub corners: [String; 3],
    /// "Scaling".
    pub scaling: String,
    /// "Transitions".
    pub transitions: String,
    /// "Solid style".
    pub solid: String,
    /// "Border style".
    pub border: String,
}

impl Default for StyleWords {
    fn default() -> StyleWords {
        let s = |w: &str| w.to_string();
        StyleWords {
            scheme: s("Theme"),
            schemes: [s("Light"), s("Dark"), s("System")],
            accent: s("Accent"),
            neutral: s("Neutral"),
            radius: s("Radius"),
            corners: [s("Sharp"), s("Soft"), s("Round")],
            scaling: s("Scaling"),
            transitions: s("Transitions"),
            solid: s("Solid style"),
            border: s("Border style"),
        }
    }
}

/// The live theme settings: the scheme, the accent, its gradient and the greys, the
/// corners, the scaling, the transitions, the solid style and the lines, each in a labelled
/// [`Field`] made of a [`ThemeSwitcher`], a [`SwatchPicker`] or a [`Segmented`]. A change is
/// written to the app's [`StyleSettings`] and the window is given the themes they make at once
/// (`Act::set_scheme`, `Act::set_themes`). Controls are keyed `<key>:scheme`, `<key>:accent`,
/// `<key>:gradient`, `<key>:neutral`, `<key>:radius`, `<key>:scaling`, `<key>:transitions`, `<key>:solid` and
/// `<key>:border`.
pub struct StylePanel<S> {
    key: Key,
    label: String,
    settings: StyleSettings,
    get: fn(&mut S) -> &mut StyleSettings,
    base: fn(Scheme) -> Theme,
    words: StyleWords,
    gradient_labels: Option<(String, [String; 10])>,
    shape_labels: Option<(String, [String; 3])>,
    loop_labels: Option<(String, [String; 2])>,
    on_change: Option<Action<S>>,
}

impl<S: 'static> StylePanel<S> {
    /// A panel named `label` for tools, showing `settings`, which `get` finds in the state.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        settings: &StyleSettings,
        get: fn(&mut S) -> &mut StyleSettings,
    ) -> Self {
        StylePanel {
            key: key.into(),
            label: label.into(),
            settings: settings.clone(),
            get,
            base: Theme::for_scheme,
            words: StyleWords::default(),
            gradient_labels: None,
            shape_labels: None,
            loop_labels: None,
            on_change: None,
        }
    }

    /// Shows a choice of gradients ([`GradientColor`]), keyed `<key>:gradient`, with the field
    /// title and the name of each, in the order of [`GradientColor::ALL`].
    pub fn gradient_labels(
        mut self,
        field: impl Into<String>,
        names: [impl Into<String>; 10],
    ) -> Self {
        self.gradient_labels = Some((field.into(), names.map(Into::into)));
        self
    }

    /// Shows a pill vs. non-pill [`ControlShape`] selector (`Default`, `Pill`, `Box`) using the
    /// caller-supplied field title and option labels.
    pub fn shape_labels(
        mut self,
        field: impl Into<String>,
        options: [impl Into<String>; 3],
    ) -> Self {
        self.shape_labels = Some((field.into(), options.map(Into::into)));
        self
    }

    /// Shows a choice of how often motion that repeats is drawn ([`LoopRate`]: about 60 times a
    /// second, or at the display's rate), keyed `<key>:loops`, with the field title and option
    /// labels given.
    pub fn loop_labels(
        mut self,
        field: impl Into<String>,
        options: [impl Into<String>; 2],
    ) -> Self {
        self.loop_labels = Some((field.into(), options.map(Into::into)));
        self
    }

    /// Runs after any setting was changed and the window has it: where the app writes the
    /// settings to a file, to start with them the next time ([`StyleSettings::read`],
    /// [`StyleSettings::install`]).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// The words it says ([`StyleWords::default`], English, unless told otherwise).
    pub fn words(mut self, words: StyleWords) -> Self {
        self.words = words;
        self
    }

    /// The themes the settings are put on (`Theme::for_scheme` unless told otherwise).
    pub fn base(mut self, base: fn(Scheme) -> Theme) -> Self {
        self.base = base;
        self
    }

    /// Builds the panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let st = self.settings;
        let get = self.get;
        let base = self.base;
        let w = self.words;
        let scheme = t.scheme;
        let on_change = self.on_change;
        let changed: Action<S> = Rc::new(move |s, a| {
            if let Some(f) = &on_change {
                f(s, a);
            }
        });
        // A change to one setting: write it, give the window the themes, then tell the app.
        fn change<S: 'static, V: 'static>(
            get: fn(&mut S) -> &mut StyleSettings,
            base: fn(Scheme) -> Theme,
            changed: &Action<S>,
            set: fn(&mut StyleSettings, V),
        ) -> impl Fn(&mut S, &mut Act, V) + use<S, V> {
            let changed = Rc::clone(changed);
            move |s, a, v| {
                let st = get(s);
                set(st, v);
                let (light, dark) = st.themes_from(base);
                a.set_themes(light, dark);
                changed(s, a);
            }
        }
        let segmented = |name: &str, label: &str, words: Vec<String>, at: usize| {
            Segmented::<S>::new(
                format!("{key}:{name}"),
                label,
                words.into_iter().map(Choice::new),
            )
            .size(ButtonSize::Small)
            .selected(Some(at))
        };
        let field = |name: &str, label: &str, control: El<S>| {
            Field::new(format!("{key}:{name}:field"), label, control).build(cx)
        };

        let scheme_row = ThemeSwitcher::new(
            format!("{key}:scheme"),
            &w.scheme,
            w.schemes.clone(),
            st.scheme,
        )
        .on_change({
            let changed = Rc::clone(&changed);
            move |s: &mut S, a, choice| {
                get(s).scheme = choice;
                changed(s, a);
            }
        })
        .build(cx);

        let theme_accent = (base)(scheme).colors.accent;
        let accents = AccentColor::ALL
            .map(|a| Swatch::new(a.name(), a.name(), a.color(scheme).unwrap_or(theme_accent)));
        let on_accent = change(get, base, &changed, |st, v: AccentColor| {
            st.accent = v;
            // A pair of its own would hide the accent just chosen: the gradient follows it.
            if st.gradient != GradientColor::None {
                st.gradient = GradientColor::Accent;
            }
        });
        let accent_row = SwatchPicker::new(
            format!("{key}:accent"),
            w.accent.clone(),
            accents,
            Some(st.accent.name()),
        )
        .size(16.0)
        .on_select(move |s, a, id: String| {
            if let Some(v) = AccentColor::ALL.into_iter().find(|c| c.name() == id) {
                on_accent(s, a, v);
            }
        })
        .build(cx);

        let neutrals = NeutralColor::ALL.map(|n| {
            let base_page = (base)(scheme).colors.text_muted;
            Swatch::new(n.name(), n.name(), n.tint().unwrap_or(base_page))
        });
        let on_neutral = change(get, base, &changed, |st, v: NeutralColor| st.neutral = v);
        let neutral_row = SwatchPicker::new(
            format!("{key}:neutral"),
            w.neutral.clone(),
            neutrals,
            Some(st.neutral.name()),
        )
        .size(16.0)
        .on_select(move |s, a, id: String| {
            if let Some(v) = NeutralColor::ALL.into_iter().find(|c| c.name() == id) {
                on_neutral(s, a, v);
            }
        })
        .build(cx);

        let on_radius = change(get, base, &changed, |st, i: usize| st.radius = CORNERS[i]);
        let radius_row = segmented(
            "radius",
            &w.radius,
            w.corners.to_vec(),
            CORNERS.iter().position(|&c| c == st.radius).unwrap_or(2),
        )
        .on_select(on_radius)
        .build(cx);

        let on_scaling = change(get, base, &changed, |st, i: usize| {
            st.scaling = Scaling::ALL[i]
        });
        let scaling_row = segmented(
            "scaling",
            &w.scaling,
            Scaling::ALL.iter().map(|s| s.name().to_string()).collect(),
            Scaling::ALL
                .iter()
                .position(|&s| s == st.scaling)
                .unwrap_or(2),
        )
        .on_select(on_scaling)
        .build(cx);

        let on_transitions = change(get, base, &changed, |st, i: usize| {
            st.transitions = Transitions::ALL[i]
        });
        let transitions_row = segmented(
            "transitions",
            &w.transitions,
            Transitions::ALL
                .iter()
                .map(|s| s.name().to_string())
                .collect(),
            Transitions::ALL
                .iter()
                .position(|&s| s == st.transitions)
                .unwrap_or(0),
        )
        .on_select(on_transitions)
        .build(cx);

        let on_solid = change(get, base, &changed, |st, i: usize| {
            st.solid = SolidStyle::ALL[i]
        });
        let solid_row = segmented(
            "solid",
            &w.solid,
            SolidStyle::ALL
                .iter()
                .map(|s| s.name().to_string())
                .collect(),
            SolidStyle::ALL
                .iter()
                .position(|&s| s == st.solid)
                .unwrap_or(0),
        )
        .on_select(on_solid)
        .build(cx);

        let on_border = change(get, base, &changed, |st, i: usize| {
            st.border = BorderStyle::ALL[i]
        });
        let border_row = segmented(
            "border",
            &w.border,
            BorderStyle::ALL
                .iter()
                .map(|s| s.name().to_string())
                .collect(),
            BorderStyle::ALL
                .iter()
                .position(|&s| s == st.border)
                .unwrap_or(1),
        )
        .on_select(on_border)
        .build(cx);

        let mut out = col()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .gap(t.spacing.s4)
            .child(field("scheme", &w.scheme, scheme_row))
            .child(field("accent", &w.accent, accent_row));
        if let Some((title, names)) = self.gradient_labels {
            // The accent alone and the accent's own gradient, as they would be; then the pairs.
            let own = (base)(scheme).with_accent(st.accent.color(scheme).unwrap_or(theme_accent));
            let own_end = own.clone().with_gradient(None).gradient.map(|g| g.accent);
            let gradients = GradientColor::ALL.into_iter().zip(names).map(|(g, label)| {
                let swatch = |from| Swatch::new(g.name(), label, from);
                match g.colors(scheme) {
                    Some((from, to)) => swatch(from).to(to),
                    None if g == GradientColor::None => swatch(own.colors.accent),
                    None => swatch(own.colors.accent).to(own_end.unwrap_or(own.colors.accent)),
                }
            });
            let on_gradient = change(get, base, &changed, |st, v: GradientColor| st.gradient = v);
            let gradient_row = SwatchPicker::new(
                format!("{key}:gradient"),
                title.clone(),
                gradients,
                Some(st.gradient.name()),
            )
            .size(16.0)
            .on_select(move |s, a, id: String| {
                if let Some(v) = GradientColor::ALL.into_iter().find(|c| c.name() == id) {
                    on_gradient(s, a, v);
                }
            })
            .build(cx);
            out = out.child(field("gradient", &title, gradient_row));
        }
        out = out
            .child(field("neutral", &w.neutral, neutral_row))
            .child(field("radius", &w.radius, radius_row));
        if let Some((shape_title, shape_opts)) = self.shape_labels {
            let on_shape = change(get, base, &changed, |st, i: usize| st.shape = SHAPES[i]);
            let shape_row = segmented(
                "shape",
                &shape_title,
                shape_opts.to_vec(),
                SHAPES.iter().position(|&c| c == st.shape).unwrap_or(0),
            )
            .on_select(on_shape)
            .build(cx);
            out = out.child(field("shape", &shape_title, shape_row));
        }
        out = out
            .child(field("scaling", &w.scaling, scaling_row))
            .child(field("transitions", &w.transitions, transitions_row));
        if let Some((title, options)) = self.loop_labels {
            let row = segmented(
                "loops",
                &title,
                options.to_vec(),
                LoopRate::ALL
                    .iter()
                    .position(|&r| r == st.loops)
                    .unwrap_or(0),
            )
            .on_select(move |s: &mut S, a: &mut Act, i: usize| {
                let rate = LoopRate::ALL[i];
                get(s).loops = rate;
                a.set_unsteered_fps(rate.fps());
                changed(s, a);
            })
            .build(cx);
            out = out.child(field("loops", &title, row));
        }
        out.child(field("solid", &w.solid, solid_row))
            .child(field("border", &w.border, border_row))
    }
}
