//! What every chart shares and the app sets once: the series palette and what its hues mean,
//! how areas and bars are filled, the default height, which grid lines show, and how values and
//! dates are written. [`DataThemeProvider`] hands a [`DataTheme`] to every chart built inside
//! it; a chart's own `.data_theme(..)` wins over it, and with neither a chart uses
//! [`DataTheme::default`].

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use weft::{Color, ColorExt, Cx, Date, El, Gradient, GradientStop, Point, Theme};

use crate::color_picker::Hsv;

/// What the palette hues mean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DataMode {
    /// Distinct hues for things that have no order (channels, teams, products).
    #[default]
    Categorical,
    /// A run from the danger colour through the warning colour to the success colour, for
    /// values on either side of a midpoint.
    Divergent,
    /// Steps of the accent, for ordered things where more is more.
    Sequential,
}

/// How areas, bars and swatches are filled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DataVariant {
    /// A fill that fades away from the line or the bar's top.
    #[default]
    Gradient,
    /// One flat fill.
    Flat,
    /// The edge only, over a faint tint, which keeps overlapping series readable.
    Outline,
}

/// Which grid lines a chart draws behind its plot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridLines {
    /// No grid.
    None,
    /// Vertical lines at the x values.
    X,
    /// Horizontal lines at the value ticks.
    #[default]
    Y,
    /// Both.
    Both,
}

impl GridLines {
    /// Whether horizontal (value) lines are drawn.
    pub fn horizontal(self) -> bool {
        matches!(self, GridLines::Y | GridLines::Both)
    }

    /// Whether vertical (category) lines are drawn.
    pub fn vertical(self) -> bool {
        matches!(self, GridLines::X | GridLines::Both)
    }
}

/// How a chart writes its values: on the axis, in the readout and in what tools hear. The
/// numbers follow the window's number format (`Cx::number`), so the locale is the app's.
#[derive(Clone, Default)]
pub enum ValueFormat {
    /// Whole numbers plain, fractions with one or two places (`84`, `2.4`, `0.25`).
    #[default]
    Plain,
    /// Grouped digits with this many places (`1,240,000`).
    Number(usize),
    /// Big numbers shortened with K, M, B and T (`1.2M`).
    Compact,
    /// A fraction as a percentage with this many places (`0.42` is `42%`).
    Percent(usize),
    /// Money: the symbol before the grouped number with this many places (`€1,240.00`).
    Currency {
        /// The symbol written before the number, such as `"$"` or `"€"`.
        symbol: String,
        /// Places after the point.
        decimals: usize,
    },
    /// A grouped number with this many places and a unit after it, written as given
    /// (`" kg"`, `"%"`, `" ms"`).
    Unit {
        /// What follows the number, spaces included.
        suffix: String,
        /// Places after the point.
        decimals: usize,
    },
    /// The app writes the value.
    Custom(Rc<dyn Fn(f64) -> String>),
}

impl fmt::Debug for ValueFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValueFormat::Plain => f.write_str("Plain"),
            ValueFormat::Number(d) => write!(f, "Number({d})"),
            ValueFormat::Compact => f.write_str("Compact"),
            ValueFormat::Percent(d) => write!(f, "Percent({d})"),
            ValueFormat::Currency { symbol, decimals } => {
                write!(f, "Currency({symbol:?}, {decimals})")
            }
            ValueFormat::Unit { suffix, decimals } => write!(f, "Unit({suffix:?}, {decimals})"),
            ValueFormat::Custom(_) => f.write_str("Custom"),
        }
    }
}

impl ValueFormat {
    /// Money with `symbol` before the number and `decimals` places.
    pub fn currency(symbol: impl Into<String>, decimals: usize) -> ValueFormat {
        ValueFormat::Currency {
            symbol: symbol.into(),
            decimals,
        }
    }

    /// A number with `decimals` places and `suffix` after it.
    pub fn unit(suffix: impl Into<String>, decimals: usize) -> ValueFormat {
        ValueFormat::Unit {
            suffix: suffix.into(),
            decimals,
        }
    }

    /// The app writes each value with `f`.
    pub fn custom(f: impl Fn(f64) -> String + 'static) -> ValueFormat {
        ValueFormat::Custom(Rc::new(f))
    }

    /// Writes `v` in this format, with the window's number format.
    pub fn format(&self, cx: &Cx, v: f64) -> String {
        if !v.is_finite() {
            return String::new();
        }
        match self {
            ValueFormat::Plain => cx.number(v, plain_decimals(v)),
            ValueFormat::Number(d) => cx.number(v, *d),
            ValueFormat::Compact => {
                let (scaled, suffix) = compact_parts(v);
                let tenths = (scaled * 10.0).round() / 10.0;
                let decimals = usize::from(tenths.abs() < 10.0 && tenths.fract() != 0.0);
                format!("{}{suffix}", cx.number(scaled, decimals))
            }
            ValueFormat::Percent(d) => cx.percent(v, *d),
            ValueFormat::Currency { symbol, decimals } => {
                let n = cx.number(v.abs(), *decimals);
                if v < 0.0 {
                    format!("-{symbol}{n}")
                } else {
                    format!("{symbol}{n}")
                }
            }
            ValueFormat::Unit { suffix, decimals } => {
                format!("{}{suffix}", cx.number(v, *decimals))
            }
            ValueFormat::Custom(f) => f(v),
        }
    }
}

/// `v` scaled down to the largest of thousands, millions, billions and trillions it reaches
/// once rounded, with the letter that says which.
pub fn compact_parts(v: f64) -> (f64, &'static str) {
    let a = v.abs();
    for (step, suffix) in [(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "K")] {
        // From here on it would be written as 1000 of the step below.
        if a >= step * 0.9995 {
            return (v / step, suffix);
        }
    }
    (v, "")
}

/// The places of a plain number: none for a whole one, one or two for a fraction, and for one
/// under a hundredth as many as show its first digit, and a second where there is one.
fn plain_decimals(v: f64) -> usize {
    let size = v.abs();
    if (1e-6..0.01).contains(&size) {
        let first = (-size.log10()).ceil() as usize;
        let digit = size * 10f64.powi(first as i32);
        first + usize::from((digit - digit.round()).abs() > 0.05)
    } else if (v.round() - v).abs() < 1e-3 {
        0
    } else if (v * 10.0 - (v * 10.0).round()).abs() < 1e-2 {
        1
    } else {
        2
    }
}

/// How a chart writes the dates on its x axis and in its readout. The words follow the window's
/// language (`Cx::date`, `Cx::date_long`).
#[derive(Clone, Default)]
pub enum DateFormat {
    /// Numbers only, as the window writes a short date.
    #[default]
    Short,
    /// With the name of the month, as the window's language writes it.
    Long,
    /// The year alone.
    Year,
    /// The app writes the date.
    Custom(Rc<dyn Fn(Date) -> String>),
}

impl fmt::Debug for DateFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DateFormat::Short => "Short",
            DateFormat::Long => "Long",
            DateFormat::Year => "Year",
            DateFormat::Custom(_) => "Custom",
        })
    }
}

impl DateFormat {
    /// Writes `date` in this format.
    pub fn format(&self, cx: &Cx, date: Date) -> String {
        match self {
            DateFormat::Short => cx.date(date),
            DateFormat::Long => cx.date_long(date),
            DateFormat::Year => date.year.to_string(),
            DateFormat::Custom(f) => f(date),
        }
    }
}

/// The chart defaults: palette mode, fill variant, height, grid, tick marks, and the value and
/// date formats. Every field has a builder; what is not set keeps its default. A chart reads the
/// one in force with [`DataTheme::current`].
#[derive(Clone, Debug)]
pub struct DataTheme {
    /// What the palette hues mean.
    pub mode: DataMode,
    /// How areas, bars and swatches are filled.
    pub variant: DataVariant,
    /// The plot height of every chart, in px.
    pub height: f32,
    /// Which grid lines show.
    pub grid: GridLines,
    /// Whether the axes draw small tick marks at their labels.
    pub tick_marks: bool,
    /// How values are written.
    pub value_format: ValueFormat,
    /// How dates are written.
    pub date_format: DateFormat,
}

impl Default for DataTheme {
    fn default() -> DataTheme {
        DataTheme {
            mode: DataMode::Categorical,
            variant: DataVariant::Gradient,
            height: 180.0,
            grid: GridLines::Y,
            tick_marks: false,
            value_format: ValueFormat::Plain,
            date_format: DateFormat::Short,
        }
    }
}

thread_local! {
    static PROVIDED: RefCell<Vec<DataTheme>> = const { RefCell::new(Vec::new()) };
}

impl DataTheme {
    /// The defaults.
    pub fn new() -> DataTheme {
        DataTheme::default()
    }

    /// The theme a chart built now uses: the innermost [`DataThemeProvider`]'s, or the defaults.
    pub fn current() -> DataTheme {
        PROVIDED.with(|p| p.borrow().last().cloned().unwrap_or_default())
    }

    /// Sets the palette mode.
    pub fn mode(mut self, mode: DataMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the fill variant.
    pub fn variant(mut self, variant: DataVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the plot height in px (at least 60).
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.max(60.0);
        }
        self
    }

    /// Sets which grid lines show.
    pub fn grid(mut self, grid: GridLines) -> Self {
        self.grid = grid;
        self
    }

    /// Draws small tick marks at the axis labels.
    pub fn tick_marks(mut self, on: bool) -> Self {
        self.tick_marks = on;
        self
    }

    /// Sets how values are written.
    pub fn value_format(mut self, format: ValueFormat) -> Self {
        self.value_format = format;
        self
    }

    /// Sets how dates are written.
    pub fn date_format(mut self, format: DateFormat) -> Self {
        self.date_format = format;
        self
    }

    /// Writes `v` in the theme's value format.
    pub fn format_value(&self, cx: &Cx, v: f64) -> String {
        self.value_format.format(cx, v)
    }

    /// Writes `date` in the theme's date format.
    pub fn format_date(&self, cx: &Cx, date: Date) -> String {
        self.date_format.format(cx, date)
    }

    /// The colour of series `i` of `n` in this theme's mode, from the window theme's tokens.
    pub fn series_color(&self, t: &Theme, i: usize, n: usize) -> Color {
        series_color(t, self.mode, i, n)
    }

    /// The colours of `n` series in this theme's mode.
    pub fn palette(&self, t: &Theme, n: usize) -> Vec<Color> {
        (0..n).map(|i| self.series_color(t, i, n)).collect()
    }

    /// The colour of the axis lines.
    pub fn axis_color(&self, t: &Theme) -> Color {
        t.colors.line
    }

    /// The colour of the grid lines.
    pub fn grid_color(&self, t: &Theme) -> Color {
        t.colors.line.with_alpha(0.55)
    }

    /// The colour of the axis labels.
    pub fn tick_color(&self, t: &Theme) -> Color {
        t.colors.text_muted
    }

    /// The type size of the axis labels.
    pub fn tick_size(&self, t: &Theme) -> f32 {
        t.text.xs.size
    }

    /// How a bar or a swatch of `color` is filled in this variant: its fill, the colour at the
    /// far end of its gradient (when it fades) and its edge (when outlined).
    pub fn fill_of(&self, t: &Theme, color: Color) -> SeriesFill {
        let dark = t.scheme.is_dark();
        match self.variant {
            DataVariant::Gradient => SeriesFill {
                fill: color,
                // Where the theme's colours are gradients, it runs to the end of its colour's.
                fade: Some(match t.gradient_end(color) {
                    Some(end) => end.with_alpha(color.a * 0.85),
                    None => color.with_alpha(if dark { 0.45 } else { 0.55 }),
                }),
                edge: None,
            },
            DataVariant::Flat => SeriesFill {
                fill: color,
                fade: None,
                edge: None,
            },
            DataVariant::Outline => SeriesFill {
                fill: color.with_alpha(if dark { 0.16 } else { 0.12 }),
                fade: None,
                edge: Some(color),
            },
        }
    }

    /// [`DataTheme::fill_of`] for a shape with words on it: it fades by a fifth only, so the
    /// words read on all of it.
    pub(crate) fn fill_under_words(&self, t: &Theme, color: Color) -> SeriesFill {
        let mut fill = self.fill_of(t, color);
        fill.fade = fill.fade.map(|_| color.mix(t.colors.raised, 0.22));
        fill
    }

    /// `e` filled as a bar of `color` whose value ends where `tip` points, in degrees
    /// clockwise from up (0 for a bar that grows up): strongest at the tip, as this variant
    /// says.
    pub(crate) fn bar<S>(&self, t: &Theme, e: El<S>, color: Color, tip: f32) -> El<S> {
        self.fill_of(t, color).on(e, tip)
    }

    /// `e`, a path over the whole of a board, filled with `color` in this variant; `run` makes
    /// the gradient from the strong colour and the faded one.
    pub(crate) fn shape<S>(
        &self,
        e: El<S>,
        color: Color,
        run: impl FnOnce(Color, Color) -> Gradient,
    ) -> El<S> {
        match self.variant {
            DataVariant::Gradient => {
                e.path_fill_gradient(run(color, color.with_alpha(color.a * FADE)))
            }
            DataVariant::Flat => e.path_fill(color),
            DataVariant::Outline => e
                .path_fill(color.with_alpha(color.a * 0.2))
                .path_stroke(color, 1.5),
        }
    }

    /// The fill under a line in this variant: its colour at the top of the plot and at its
    /// foot. A fading fill is as strong as it is high on the axis, `0.25` at the top and a
    /// third of that at the foot, so equal heights fill alike.
    pub fn area_of(&self, color: Color) -> (Color, Color) {
        let top = color.with_alpha(0.25);
        match self.variant {
            DataVariant::Gradient => (top, color.with_alpha(0.25 * 0.35)),
            DataVariant::Flat => (top, top),
            DataVariant::Outline => (Color::TRANSPARENT, Color::TRANSPARENT),
        }
    }
}

/// How one series is filled (see [`DataTheme::fill_of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeriesFill {
    /// The solid fill, or the start of the gradient.
    pub fill: Color,
    /// Where the gradient ends, when the variant fades.
    pub fade: Option<Color>,
    /// The edge, when the variant outlines.
    pub edge: Option<Color>,
}

impl SeriesFill {
    /// `e` with this fill, strongest where `tip` points (degrees clockwise from up).
    pub(crate) fn on<S>(self, e: El<S>, tip: f32) -> El<S> {
        let e = match self.fade {
            // No fill under it: the gradient fades into what is behind, and a fill of the same
            // colour would show through and make it flat.
            Some(fade) => e.linear_gradient(tip + 180.0, [(0.0, self.fill), (1.0, fade)]),
            None => e.fill(self.fill),
        };
        match self.edge {
            Some(edge) => e.border(1.5, edge),
            None => e,
        }
    }
}

/// How much of its strength a shape keeps at the far end of its gradient.
const FADE: f32 = 0.4;

/// A gradient toward `angle` that is `from` until the share `a` of the box and `to` from `b`.
pub(crate) fn run_along(angle: f32, (a, from): (f32, Color), (b, to): (f32, Color)) -> Gradient {
    Gradient::Linear {
        angle,
        stops: Arc::from([
            GradientStop {
                offset: a.clamp(0.0, 1.0),
                color: from,
            },
            GradientStop {
                offset: b.clamp(0.0, 1.0),
                color: to,
            },
        ]),
    }
}

/// A gradient out from the middle of a round board: `inner` until `a` px, `outer` from `b` px.
pub(crate) fn run_outward((a, inner): (f32, Color), (b, outer): (f32, Color)) -> Gradient {
    let b = b.max(1.0);
    Gradient::RadialCircle {
        center: Point::new(0.5, 0.5),
        radius: Some(b),
        stops: Arc::from([
            GradientStop {
                offset: (a / b).clamp(0.0, 1.0),
                color: inner,
            },
            GradientStop {
                offset: 1.0,
                color: outer,
            },
        ]),
    }
}

/// Hands a [`DataTheme`] to every chart built inside [`DataThemeProvider::build`]. Providers
/// nest: the innermost wins. The app keeps the theme in its state and changes it there, which
/// redraws every chart under the provider.
pub struct DataThemeProvider {
    theme: DataTheme,
}

impl DataThemeProvider {
    /// A provider of `theme`.
    pub fn new(theme: DataTheme) -> DataThemeProvider {
        DataThemeProvider { theme }
    }

    /// Builds `content` with the theme in force, and returns what it built.
    pub fn build<R>(self, content: impl FnOnce() -> R) -> R {
        struct Pop;
        impl Drop for Pop {
            fn drop(&mut self) {
                PROVIDED.with(|p| p.borrow_mut().pop());
            }
        }
        PROVIDED.with(|p| p.borrow_mut().push(self.theme));
        let _pop = Pop;
        content()
    }
}

/// The colour of series `i` of `n` in `mode`, from the window theme's tokens.
///
/// Categorical: the accent, then the warning, success and danger colours (blue, orange, green and
/// red in the default theme), then hues turned from the accent by the golden angle. Divergent: a
/// run from the danger colour through the warning colour to the success colour. Sequential:
/// steps of the accent from faint to full.
pub fn series_color(t: &Theme, mode: DataMode, i: usize, n: usize) -> Color {
    let c = &t.colors;
    let n = n.max(1);
    match mode {
        DataMode::Categorical => {
            let base = [c.accent, c.warning, c.success, c.danger];
            if let Some(color) = base.get(i) {
                return *color;
            }
            let seed = Hsv::from_color(
                base.into_iter()
                    .find(|b| Hsv::from_color(*b).s > 0.2)
                    .unwrap_or(c.accent),
            );
            let turn = 137.508 * (i - base.len() + 1) as f32 + 22.0;
            Hsv::new(seed.h + turn, seed.s.max(0.45), seed.v.max(0.6), 1.0).to_color()
        }
        DataMode::Divergent => {
            if n == 1 {
                return c.warning;
            }
            let f = i as f32 / (n - 1) as f32;
            if f <= 0.5 {
                mix(c.danger, c.warning, f * 2.0)
            } else {
                mix(c.warning, c.success, (f - 0.5) * 2.0)
            }
        }
        DataMode::Sequential => {
            let f = (i + 1) as f32 / n as f32;
            mix(c.raised, c.accent, 0.3 + 0.7 * f)
        }
    }
}

/// `a` turned towards `b` by `f` (0 is `a`, 1 is `b`).
pub(crate) fn mix(a: Color, b: Color, f: f32) -> Color {
    let f = f.clamp(0.0, 1.0);
    // The ends are the colours themselves, not a rounding away from them.
    if f == 0.0 {
        return a;
    }
    if f == 1.0 {
        return b;
    }
    Color::new(
        a.r + (b.r - a.r) * f,
        a.g + (b.g - a.g) * f,
        a.b + (b.b - a.b) * f,
        a.a + (b.a - a.a) * f,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_parts_pick_the_largest_step_reached() {
        assert_eq!(compact_parts(1_240_000.0), (1.24, "M"));
        assert_eq!(compact_parts(-3_500.0), (-3.5, "K"));
        assert_eq!(compact_parts(999.0), (999.0, ""));
        assert_eq!(compact_parts(2e12).1, "T");
    }

    #[test]
    fn a_short_number_is_never_written_as_a_thousand_of_the_step_below() {
        let theme = Theme::light();
        let cx = Cx::new(&theme, (100.0, 100.0), 1.0, false);
        let short = |v: f64| ValueFormat::Compact.format(&cx, v);
        assert_eq!(short(999.4), "999");
        assert_eq!(short(999.6), "1K");
        assert_eq!(short(999_949.0), "1M");
        assert_eq!(short(-999_600_000.0), "-1B");
        // Nor with a place that says nothing.
        assert_eq!(short(9_960.0), "10K");
        assert_eq!(short(2_060.0), "2.1K");
    }

    #[test]
    fn a_small_plain_number_shows_its_first_figures() {
        let theme = Theme::light();
        let cx = Cx::new(&theme, (100.0, 100.0), 1.0, false);
        let plain = |v: f64| ValueFormat::Plain.format(&cx, v);
        assert_eq!(plain(0.004), "0.004");
        assert_eq!(plain(-0.0025), "-0.0025");
        assert_eq!(plain(0.0004), "0.0004");
        assert_eq!(plain(0.05), "0.05");
        assert_eq!(plain(1e-12), "0");
        assert_eq!(plain(0.0), "0");
    }

    #[test]
    fn value_formats_write_numbers_as_named() {
        let theme = Theme::light();
        let cx = Cx::new(&theme, (100.0, 100.0), 1.0, false);
        assert_eq!(ValueFormat::Plain.format(&cx, 84.0), "84");
        assert_eq!(ValueFormat::Plain.format(&cx, 2.39), "2.39");
        assert_eq!(ValueFormat::Compact.format(&cx, 1_240_000.0), "1.2M");
        assert_eq!(ValueFormat::Compact.format(&cx, 48_000.0), "48K");
        assert_eq!(ValueFormat::Percent(0).format(&cx, 0.42), "42%");
        assert_eq!(ValueFormat::currency("$", 0).format(&cx, -5.0), "-$5");
        assert_eq!(ValueFormat::unit(" ms", 1).format(&cx, 2.5), "2.5 ms");
        assert_eq!(
            ValueFormat::custom(|v| format!("{v} pts")).format(&cx, 3.0),
            "3 pts"
        );
        assert_eq!(ValueFormat::Plain.format(&cx, f64::NAN), "");
    }

    #[test]
    fn the_innermost_provider_wins_and_ends_with_its_build() {
        assert_eq!(DataTheme::current().mode, DataMode::Categorical);
        let seen = DataThemeProvider::new(DataTheme::new().mode(DataMode::Divergent)).build(|| {
            let outer = DataTheme::current().mode;
            let inner =
                DataThemeProvider::new(DataTheme::new().mode(DataMode::Sequential).height(300.0))
                    .build(DataTheme::current);
            (outer, inner.mode, inner.height, DataTheme::current().mode)
        });
        assert_eq!(
            seen,
            (
                DataMode::Divergent,
                DataMode::Sequential,
                300.0,
                DataMode::Divergent
            )
        );
        assert_eq!(DataTheme::current().mode, DataMode::Categorical);
    }

    #[test]
    fn categorical_palette_starts_on_the_theme_tokens_and_stays_distinct() {
        let t = Theme::light();
        let c = &t.colors;
        let p = DataTheme::new().palette(&t, 8);
        assert_eq!(&p[..4], &[c.accent, c.warning, c.success, c.danger]);
        for i in 0..p.len() {
            for j in i + 1..p.len() {
                assert_ne!(p[i], p[j], "series {i} and {j} share a colour");
            }
        }
    }

    #[test]
    fn divergent_runs_from_danger_to_success_and_sequential_grows_towards_the_accent() {
        let t = Theme::light();
        let c = &t.colors;
        let d = DataTheme::new().mode(DataMode::Divergent).palette(&t, 5);
        assert_eq!((d[0], d[2], d[4]), (c.danger, c.warning, c.success));
        let s = DataTheme::new().mode(DataMode::Sequential).palette(&t, 3);
        assert_eq!(s[2], c.accent);
        let dist = |x: Color| (x.r - c.accent.r).abs() + (x.g - c.accent.g).abs();
        assert!(dist(s[0]) > dist(s[1]));
    }
}
