//! Agent and harness telemetry indicators: [`EffortIndicator`] (9-level reasoning effort gauge
//! and optional interactive selector), [`ElapsedTimer`] (live, stopped, and negative countdown
//! duration readout), and [`RateCounter`] (tabular throughput readout with eased rolling digits).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, Family, Key, KeyEvent, Role, col, el, icon, row, text, wrap_row,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::containers::RollingText;
use crate::look::{Handler, Press, Pressing, held, hover, pressable, tone_color, tone_ink};
use crate::status_indicator::{StatusIndicator, StatusSize};
use crate::tag::{Tag, TagSize};
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

// ---------------------------------------------------------------------------
// 1. EffortIndicator
// ---------------------------------------------------------------------------

/// Nine-step reasoning or compute effort level for [`EffortIndicator`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EffortLevel {
    /// Disabled / zero reasoning budget.
    Off,
    /// Minimal single-pass budget.
    Minimal,
    /// Low budget.
    Low,
    /// Balanced default budget.
    #[default]
    Normal,
    /// Moderate deliberation budget.
    Medium,
    /// High deliberation budget.
    High,
    /// Very high deliberation budget.
    VeryHigh,
    /// Maximum deliberation budget.
    Max,
    /// Automatically scales budget to task complexity.
    Adaptive,
}

impl EffortLevel {
    /// All nine effort levels in canonical order.
    pub const ALL: [EffortLevel; 9] = [
        EffortLevel::Off,
        EffortLevel::Minimal,
        EffortLevel::Low,
        EffortLevel::Normal,
        EffortLevel::Medium,
        EffortLevel::High,
        EffortLevel::VeryHigh,
        EffortLevel::Max,
        EffortLevel::Adaptive,
    ];

    /// Zero-based ordinal index in [`EffortLevel::ALL`].
    pub const fn index(self) -> usize {
        match self {
            EffortLevel::Off => 0,
            EffortLevel::Minimal => 1,
            EffortLevel::Low => 2,
            EffortLevel::Normal => 3,
            EffortLevel::Medium => 4,
            EffortLevel::High => 5,
            EffortLevel::VeryHigh => 6,
            EffortLevel::Max => 7,
            EffortLevel::Adaptive => 8,
        }
    }

    /// Converts an ordinal index back to an [`EffortLevel`], saturating at [`EffortLevel::Adaptive`].
    pub const fn from_index(index: usize) -> EffortLevel {
        match index {
            0 => EffortLevel::Off,
            1 => EffortLevel::Minimal,
            2 => EffortLevel::Low,
            3 => EffortLevel::Normal,
            4 => EffortLevel::Medium,
            5 => EffortLevel::High,
            6 => EffortLevel::VeryHigh,
            7 => EffortLevel::Max,
            _ => EffortLevel::Adaptive,
        }
    }

    /// Number of lit signal bars (`0..=5`) representing this effort level.
    pub const fn bars(self) -> u8 {
        match self {
            EffortLevel::Off => 0,
            EffortLevel::Minimal => 1,
            EffortLevel::Low => 2,
            EffortLevel::Normal => 2,
            EffortLevel::Medium => 3,
            EffortLevel::High => 4,
            EffortLevel::VeryHigh => 5,
            EffortLevel::Max => 5,
            EffortLevel::Adaptive => 4,
        }
    }

    /// Semantic [`Tone`] associated with this effort level.
    pub const fn tone(self) -> Tone {
        match self {
            EffortLevel::Off | EffortLevel::Minimal => Tone::Neutral,
            EffortLevel::Low | EffortLevel::Normal | EffortLevel::Medium => Tone::Accent,
            EffortLevel::High | EffortLevel::VeryHigh => Tone::Warning,
            EffortLevel::Max => Tone::Danger,
            EffortLevel::Adaptive => Tone::Success,
        }
    }
}

/// Caller-supplied names for [`EffortIndicator`] (zero hardcoded English in the kit).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffortLabels {
    /// Accessible control or group name.
    pub name: String,
    /// Display name for each of the nine [`EffortLevel`] variants in [`EffortLevel::ALL`] order.
    pub level_names: [String; 9],
}

impl EffortLabels {
    /// Creates labels with an accessible `name` and nine display labels matching
    /// [`EffortLevel::ALL`].
    pub fn new(name: impl Into<String>, level_names: [String; 9]) -> EffortLabels {
        EffortLabels {
            name: name.into(),
            level_names,
        }
    }

    /// Returns the display label configured for `level`.
    pub fn label_for(&self, level: EffortLevel) -> &str {
        &self.level_names[level.index()]
    }
}

/// Compact 5-bar effort indicator with optional interactive level selector and keyboard stepping.
pub struct EffortIndicator<S> {
    key: Key,
    level: EffortLevel,
    labels: EffortLabels,
    choices: Vec<EffortLevel>,
    selector: bool,
    on_change: Option<Handler<S, EffortLevel>>,
}

impl<S: 'static> EffortIndicator<S> {
    /// Creates an effort indicator showing `level` using `labels`.
    pub fn new(
        key: impl Into<Key>,
        level: EffortLevel,
        labels: EffortLabels,
    ) -> EffortIndicator<S> {
        EffortIndicator {
            key: key.into(),
            level,
            labels,
            choices: EffortLevel::ALL.to_vec(),
            selector: false,
            on_change: None,
        }
    }

    /// Restricts the selectable effort levels when interactive (defaults to all nine levels).
    pub fn choices(mut self, levels: impl IntoIterator<Item = EffortLevel>) -> Self {
        let list: Vec<EffortLevel> = levels.into_iter().collect();
        if !list.is_empty() {
            self.choices = list;
        }
        self
    }

    /// Shows an inline row of selectable level chips beneath the gauge when `true`.
    pub fn selector(mut self, on: bool) -> Self {
        self.selector = on;
        self
    }

    /// Makes the indicator interactive, firing `f` when a new [`EffortLevel`] is chosen or cycled.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, EffortLevel) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the effort indicator element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let tone = self.level.tone();
        let lit_bars = self.level.bars();
        let active_col = tone_color(t, tone);
        let dim_col = if t.scheme.is_dark() {
            c.line_strong
        } else {
            c.line
        };

        let mut glyph = row()
            .align(Align::End)
            .gap(t.spacing.s1 * 0.5)
            .h(t.text.xs.size + t.spacing.s1 * 0.5)
            .shrink(0.0);
        for i in 0..5u8 {
            let h = 4.0 + f32::from(i) * 2.2;
            let fill = if i < lit_bars { active_col } else { dim_col };
            glyph = glyph.child(el().w(3.0).h(h).radius(t.radii.pill).fill(fill));
        }

        let current_name = self.labels.label_for(self.level).to_string();
        let mut badge = row()
            .align(Align::Center)
            .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
            .pad_xy(t.spacing.s2, t.spacing.s1)
            .radius(t.radii.small)
            .child(glyph);

        if self.level == EffortLevel::Adaptive {
            badge = badge.child(
                icon(Builtin::Sparkle)
                    .size(12.0)
                    .color(tone_ink(t, tone))
                    .el()
                    .shrink(0.0),
            );
        }

        let mut label_el = Text::new(current_name.clone())
            .size(TypeSize::Xs)
            .weight(TypeWeight::Medium);
        label_el = if tone == Tone::Neutral {
            label_el.ink(TextInk::Muted)
        } else {
            label_el.tone(tone)
        };
        badge = badge.child(label_el.build(cx));

        if let Some(cb) = &self.on_change {
            let choices = self.choices.clone();
            let cur_pos = choices
                .iter()
                .position(|&lvl| lvl == self.level)
                .unwrap_or(0);
            let next_level = choices[(cur_pos + 1) % choices.len()];
            let f_press = Rc::clone(cb);
            let f_key = Rc::clone(cb);
            let choices_key = choices.clone();
            badge = pressable(
                t,
                badge
                    .key(format!("{key_str}:cycle"))
                    .role(Role::Button)
                    .label(format!("{}: {current_name}", self.labels.name))
                    .fill(c.sunken)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Standard)
                    .on_press_with(move |s, a| f_press(s, a, next_level))
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        let next = match ev.key.as_str() {
                            "ArrowRight" | "ArrowUp" => {
                                Some(choices_key[(cur_pos + 1) % choices_key.len()])
                            }
                            "ArrowLeft" | "ArrowDown" => {
                                let prev = if cur_pos == 0 {
                                    choices_key.len() - 1
                                } else {
                                    cur_pos - 1
                                };
                                Some(choices_key[prev])
                            }
                            "Home" => choices_key.first().copied(),
                            "End" => choices_key.last().copied(),
                            _ => None,
                        };
                        if let Some(lvl) = next {
                            f_key(s, a, lvl);
                            true
                        } else {
                            false
                        }
                    }),
                false,
            );
        } else {
            badge = badge.fill(c.sunken);
        }

        if !self.selector {
            return row()
                .key(self.key)
                .role(Role::Group)
                .label(self.labels.name)
                .align(Align::Center)
                .child(badge);
        }

        let mut chips = wrap_row().w_full().gap(t.spacing.s1).align(Align::Center);
        for lvl in self.choices {
            let selected = lvl == self.level;
            let mut chip = Tag::new(self.labels.label_for(lvl))
                .key(format!("{key_str}:opt:{}", lvl.index()))
                .size(TagSize::Small)
                .tone(if selected { lvl.tone() } else { Tone::Neutral })
                .selected(selected);
            if let Some(cb) = &self.on_change {
                let f = Rc::clone(cb);
                chip = chip.on_press(move |s, a| f(s, a, lvl));
            }
            chips = chips.child(chip.build(cx));
        }

        card_frame(
            t,
            CardStyle::Panel,
            col()
                .w_full()
                .pad(t.spacing.s3)
                .gap(t.spacing.s2)
                .child(
                    row()
                        .w_full()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(
                            Text::new(self.labels.name.clone())
                                .size(TypeSize::Xs)
                                .weight(TypeWeight::Semibold)
                                .ink(TextInk::Strong)
                                .build(cx)
                                .grow(1.0),
                        )
                        .child(badge),
                )
                .child(chips),
        )
        .key(self.key)
        .role(Role::Group)
        .label(self.labels.name)
    }
}

// ---------------------------------------------------------------------------
// 2. ElapsedTimer
// ---------------------------------------------------------------------------

/// Display formatting mode for [`ElapsedTimer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ElapsedFormat {
    /// Compact unit notation using caller-supplied suffixes (for example `1m 24s`).
    #[default]
    Short,
    /// Zero-padded clock notation (`MM:SS` or `H:MM:SS`).
    Clock,
}

/// Caller-supplied accessible label and unit suffixes for [`ElapsedTimer`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElapsedLabels {
    /// Accessible name of the timer.
    pub name: String,
    /// Seconds unit suffix for [`ElapsedFormat::Short`].
    pub seconds: String,
    /// Minutes unit suffix for [`ElapsedFormat::Short`].
    pub minutes: String,
    /// Hours unit suffix for [`ElapsedFormat::Short`].
    pub hours: String,
    /// Prefix shown before negative countdown durations (default `"-"`).
    pub negative_prefix: String,
}

impl Default for ElapsedLabels {
    fn default() -> ElapsedLabels {
        ElapsedLabels {
            name: String::new(),
            seconds: String::new(),
            minutes: String::new(),
            hours: String::new(),
            negative_prefix: "-".into(),
        }
    }
}

/// Formats `seconds` (positive, zero, or negative countdown) according to `format` and `labels`.
/// Non-finite inputs clamp safely to `0`.
pub fn format_elapsed(seconds: f64, format: ElapsedFormat, labels: &ElapsedLabels) -> String {
    let finite = if seconds.is_finite() { seconds } else { 0.0 };
    let neg = finite < 0.0;
    let total = finite.abs().floor().min(359_999_999.0) as u64;
    let hours = total / 3_600;
    let mins = (total % 3_600) / 60;
    let secs = total % 60;
    let sign = if neg {
        labels.negative_prefix.as_str()
    } else {
        ""
    };

    match format {
        ElapsedFormat::Clock => {
            if hours > 0 {
                format!("{sign}{hours}:{mins:02}:{secs:02}")
            } else {
                format!("{sign}{mins:02}:{secs:02}")
            }
        }
        ElapsedFormat::Short => {
            let uh = labels.hours.as_str();
            let um = labels.minutes.as_str();
            let us = labels.seconds.as_str();
            if hours > 0 {
                format!("{sign}{hours}{uh} {mins:02}{um}")
            } else if mins > 0 {
                format!("{sign}{mins}{um} {secs:02}{us}")
            } else {
                format!("{sign}{secs}{us}")
            }
        }
    }
}

/// Tabular-figure duration display supporting live, stopped, and negative countdown states.
pub struct ElapsedTimer {
    key: Key,
    seconds: f64,
    format: ElapsedFormat,
    live: bool,
    show_icon: bool,
    tone: Option<Tone>,
    labels: ElapsedLabels,
}

impl ElapsedTimer {
    /// Creates an elapsed timer showing `seconds` formatted with `labels`.
    pub fn new(key: impl Into<Key>, seconds: f64, labels: ElapsedLabels) -> ElapsedTimer {
        ElapsedTimer {
            key: key.into(),
            seconds,
            format: ElapsedFormat::Short,
            live: false,
            show_icon: true,
            tone: None,
            labels,
        }
    }

    /// Sets the formatting style ([`ElapsedFormat::Short`] or [`ElapsedFormat::Clock`]).
    pub fn format(mut self, format: ElapsedFormat) -> Self {
        self.format = format;
        self
    }

    /// Marks the timer as actively running (adds a live pulsing status dot when motion is allowed).
    pub fn live(mut self, on: bool) -> Self {
        self.live = on;
        self
    }

    /// Shows or hides the leading clock icon when stopped (default `true`).
    pub fn show_icon(mut self, on: bool) -> Self {
        self.show_icon = on;
        self
    }

    /// Overrides the semantic tone of the readout.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Builds the elapsed timer element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let formatted = format_elapsed(self.seconds, self.format, &self.labels);
        let negative = self.seconds.is_finite() && self.seconds < 0.0;
        let tone = self.tone.unwrap_or(if negative {
            Tone::Warning
        } else if self.live {
            Tone::Accent
        } else {
            Tone::Neutral
        });

        let ink = if tone == Tone::Neutral {
            c.text_muted
        } else {
            tone_ink(t, tone)
        };

        let mut out = row()
            .key(self.key)
            .role(Role::Status)
            .label(self.labels.name)
            .value_text(formatted.clone())
            .align(Align::Center)
            .gap((t.spacing.s1 + t.spacing.s2) * 0.5);

        if self.live {
            out = out.child(
                StatusIndicator::tone(tone)
                    .dot_only()
                    .size(StatusSize::Small)
                    .pulse(!cx.reduced_motion())
                    .build(cx)
                    .a11y_hidden(true),
            );
        } else if self.show_icon {
            out = out.child(icon(Builtin::Clock).size(12.0).color(ink).el().shrink(0.0));
        }

        out.child(
            text(formatted)
                .family(Family::Mono)
                .tabular_nums()
                .font_size(t.text.xs.size)
                .weight(if self.live || negative {
                    t.text.weight.medium
                } else {
                    t.text.weight.regular
                })
                .color(ink),
        )
    }
}

// ---------------------------------------------------------------------------
// 3. RateCounter
// ---------------------------------------------------------------------------

/// Formats a numeric rate with `decimals` fractional digits, clamping non-finite values to `0`.
pub fn format_rate(value: f64, decimals: usize) -> String {
    let v = if value.is_finite() { value } else { 0.0 };
    let d = decimals.min(4);
    format!("{v:.d$}")
}

/// Tabular-figure throughput counter (for example tokens/sec, requests/sec, frames/sec) with
/// caller-supplied unit label, optional trend direction, and eased rolling digits.
pub struct RateCounter {
    key: Key,
    value: f64,
    unit: String,
    label: Option<String>,
    decimals: usize,
    tone: Option<Tone>,
    trend: Option<f64>,
    rolling: bool,
    font_size: Option<f32>,
}

impl RateCounter {
    /// Creates a rate counter showing `value` alongside caller-supplied `unit`.
    pub fn new(key: impl Into<Key>, value: f64, unit: impl Into<String>) -> RateCounter {
        RateCounter {
            key: key.into(),
            value,
            unit: unit.into(),
            label: None,
            decimals: 1,
            tone: None,
            trend: None,
            rolling: true,
            font_size: None,
        }
    }

    /// Sets an accessible label (and optional caption prefix) describing the rate.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Sets fractional decimal places (`0..=4`, default `1`).
    pub fn decimals(mut self, count: usize) -> Self {
        self.decimals = count.min(4);
        self
    }

    /// Sets a semantic [`Tone`] for the numeric readout.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets a signed trend delta (positive displays an upward arrow, negative displays downward).
    pub fn trend(mut self, delta: Option<f64>) -> Self {
        self.trend = delta;
        self
    }

    /// Enables or disables eased rolling digit transitions (default `true`; honours
    /// `reduced_motion`).
    pub fn rolling(mut self, on: bool) -> Self {
        self.rolling = on;
        self
    }

    /// Sets the digit font size in logical px (defaults to `t.text.sm.size`).
    pub fn font_size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.font_size = Some(px.clamp(11.0, 36.0));
        }
        self
    }

    /// Builds the rate counter element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let num_str = format_rate(self.value, self.decimals);
        let full_val = if self.unit.is_empty() {
            num_str.clone()
        } else {
            format!("{num_str} {}", self.unit)
        };
        let sz = self.font_size.unwrap_or(t.text.sm.size);
        let num_col = self.tone.map_or(c.text_strong, |tone| tone_ink(t, tone));

        let digits = if self.rolling && !cx.reduced_motion() {
            let mut rt = RollingText::new(format!("{}:num", self.key.as_str()), num_str)
                .font_size(sz)
                .bold();
            if let Some(tone) = self.tone {
                rt = rt.tone(tone);
            }
            rt.build(cx)
        } else {
            text(num_str)
                .family(Family::Mono)
                .tabular_nums()
                .font_size(sz)
                .weight(t.text.weight.semibold)
                .color(num_col)
        };

        let mut out = row()
            .key(self.key)
            .role(Role::Status)
            .label(self.label.unwrap_or_else(|| self.unit.clone()))
            .value_text(full_val)
            .align(Align::Center)
            .gap(t.spacing.s1);

        if let Some(delta) = self.trend
            && delta.is_finite()
            && delta.abs() > f64::EPSILON
        {
            let (glyph, arrow_tone) = if delta > 0.0 {
                (Builtin::TrendingUp, Tone::Success)
            } else {
                (Builtin::TrendingDown, Tone::Danger)
            };
            out = out.child(
                icon(glyph)
                    .size(12.0)
                    .color(tone_ink(t, arrow_tone))
                    .el()
                    .shrink(0.0),
            );
        }

        out = out.child(digits);
        if !self.unit.is_empty() {
            out = out.child(
                text(self.unit)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_labels() -> ElapsedLabels {
        ElapsedLabels {
            name: "Elapsed".into(),
            seconds: "s".into(),
            minutes: "m".into(),
            hours: "h".into(),
            negative_prefix: "-".into(),
        }
    }

    #[test]
    fn effort_level_roundtrips_all_nine_variants() {
        assert_eq!(EffortLevel::ALL.len(), 9);
        for (i, lvl) in EffortLevel::ALL.iter().enumerate() {
            assert_eq!(lvl.index(), i);
            assert_eq!(EffortLevel::from_index(i), *lvl);
            assert!(lvl.bars() <= 5);
        }
    }

    #[test]
    fn format_elapsed_handles_short_clock_negative_and_nan() {
        let l = test_labels();
        assert_eq!(format_elapsed(42.0, ElapsedFormat::Short, &l), "42s");
        assert_eq!(format_elapsed(192.0, ElapsedFormat::Short, &l), "3m 12s");
        assert_eq!(format_elapsed(3845.0, ElapsedFormat::Short, &l), "1h 04m");
        assert_eq!(format_elapsed(-15.0, ElapsedFormat::Short, &l), "-15s");
        assert_eq!(format_elapsed(42.0, ElapsedFormat::Clock, &l), "00:42");
        assert_eq!(format_elapsed(3845.0, ElapsedFormat::Clock, &l), "1:04:05");
        assert_eq!(format_elapsed(-75.0, ElapsedFormat::Clock, &l), "-01:15");
        assert_eq!(format_elapsed(f64::NAN, ElapsedFormat::Clock, &l), "00:00");
        assert_eq!(
            format_elapsed(f64::INFINITY, ElapsedFormat::Short, &l),
            "0s"
        );
    }

    #[test]
    fn format_rate_sanitizes_non_finite() {
        assert_eq!(format_rate(48.26, 1), "48.3");
        assert_eq!(format_rate(120.0, 0), "120");
        assert_eq!(format_rate(f64::NAN, 2), "0.00");
        assert_eq!(format_rate(f64::NEG_INFINITY, 1), "0.0");
    }
}
