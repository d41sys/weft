//! [`Measure`], [`Price`], [`Delta`], [`Countdown`] and [`StatNumber`].

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Color, Cx, Direction, Edges, El, Justify, Key, Role, col, icon, row, text,
    wrap_row,
};

use super::words::{TimeUnits, swapping};
use crate::choice::Tone;
use crate::containers::RollingText;
use crate::effects::{CountdownModel, split_countdown};
use crate::look::{
    Action, Travel, graphemes, quick, scaled, slip_spring, switch_in, tone_ink, tone_tint,
};
use crate::typography::TypeSize;

/// What a non-number is written as.
const NONE: &str = "–";

pub(crate) fn written(cx: &Cx, value: f64, decimals: usize) -> String {
    if value.is_finite() {
        cx.number(value, decimals)
    } else {
        NONE.to_owned()
    }
}

/// The figures of `ascii` in the window's own digits.
fn local_digits(cx: &Cx, ascii: &str) -> String {
    ascii
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => cx.number(f64::from(d), 0),
            None => c.to_string(),
        })
        .collect()
}

/// A margin under a box, to lift smaller words onto the line of larger ones.
fn below(px: f32) -> Edges {
    Edges {
        bottom: px,
        top: 0.0,
        right: 0.0,
        left: 0.0,
    }
}

/// How the glyphs of a rolling number look.
#[derive(Clone, Copy)]
pub(crate) struct Face {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
    /// The number went down: new figures come from above.
    pub falling: bool,
    /// The number is the one it was: nothing comes in, so nothing moves on first sight.
    pub still: bool,
}

/// `words` with each figure that changes rolling to the new one: it rises (or drops) into
/// place out of a blur while the old one leaves, the last figures a little after the others.
/// Figures are kept by their place from the end, so a number that gains a digit keeps the rest.
pub(crate) fn rolling<S>(cx: &Cx, key: &str, words: &str, face: Face) -> El<S> {
    let t = cx.theme();
    let cell = (face.size * 1.3).round();
    let drop = if face.falling { -1.0 } else { 1.0 } * cell * 0.55;
    let mut line = row()
        .key(key.to_owned())
        .dir(Direction::Ltr)
        .align(Align::Center)
        .shrink(0.0)
        .a11y_hidden(true);
    let letters: Vec<&str> = graphemes(words).collect();
    let is_figure = |g: &str| g.parse::<char>().is_ok_and(char::is_numeric);
    let mut digits_after = letters.iter().filter(|g| is_figure(g)).count();
    for (i, &ch) in letters.iter().enumerate() {
        let place = letters.len() - 1 - i;
        let delay = if is_figure(ch) {
            digits_after -= 1;
            match digits_after {
                0 => 0.08,
                1 => 0.04,
                _ => 0.0,
            }
        } else {
            0.0
        };
        let glyph = text(ch)
            .font_size(face.size)
            .line_height(cell)
            .weight(face.weight)
            .color(face.color)
            .tabular_nums()
            .wrap(false)
            .key(format!("{key}:{place}:{ch}"))
            .exit(
                Transition::fade(Motion::ease(t.motion.fast))
                    .offset(0.0, -drop)
                    .blur(3.0),
            );
        let glyph = if face.still {
            glyph
        } else {
            glyph.enter(
                Transition::fade(slip_spring().delay(delay))
                    .offset(0.0, drop)
                    .blur(3.0),
            )
        };
        let slot = row()
            .key(format!("{key}:slot:{place}"))
            .h(cell)
            .clip()
            .justify(Justify::Center)
            .child(glyph);
        // A space on its own is measured as nothing, so it is given its width.
        line = line.child(if ch == " " {
            slot.w((face.size * 0.28).round())
        } else {
            slot
        });
    }
    line
}

/// A number with its unit, the unit smaller and quieter.
pub struct Measure {
    key: Key,
    value: f64,
    decimals: usize,
    unit: String,
    size: TypeSize,
}

impl Measure {
    /// `value` of `unit`.
    pub fn new(key: impl Into<Key>, value: f64, unit: impl Into<String>) -> Measure {
        Measure {
            key: key.into(),
            value,
            decimals: 0,
            unit: unit.into(),
            size: TypeSize::Lg,
        }
    }

    /// Figures after the decimal point (default `0`, at most `6`).
    pub fn decimals(mut self, n: usize) -> Self {
        self.decimals = n.min(6);
        self
    }

    /// The size of the number (default [`TypeSize::Lg`]).
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Builds the pair.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let n = written(cx, self.value, self.decimals);
        let size = self.size.of(t).size;
        row()
            .key(self.key)
            .role(Role::Text)
            .label(format!("{n} {}", self.unit))
            .align(Align::End)
            .gap((size * 0.18).round())
            .shrink(0.0)
            .child(
                text(n)
                    .font_size(size)
                    .weight(t.text.weight.semibold)
                    .color(t.colors.text_strong)
                    .tabular_nums()
                    .wrap(false)
                    .a11y_hidden(true),
            )
            .child(
                text(self.unit)
                    .font_size((size * 0.7).max(t.text.xs.size))
                    .color(t.colors.text_muted)
                    .wrap(false)
                    .margin_edges(below((size * 0.08).round()))
                    .a11y_hidden(true),
            )
    }
}

/// An amount in minor units with `exponent` decimals: whether it is below zero, its whole part
/// and its minor part padded to the exponent (empty for none).
pub fn split_minor(amount: i64, exponent: u32) -> (bool, u64, String) {
    let exponent = exponent.min(6);
    let unit = 10u64.pow(exponent);
    let value = amount.unsigned_abs();
    let minor = match exponent {
        0 => String::new(),
        n => format!("{:0width$}", value % unit, width = n as usize),
    };
    (amount < 0, value / unit, minor)
}

/// The mark this window writes before the decimals.
fn point(cx: &Cx) -> char {
    cx.number(1.5, 1)
        .chars()
        .find(|c| !c.is_numeric())
        .unwrap_or('.')
}

/// A price: the whole part large, the minor part smaller, the price it had before struck out,
/// and the period it is for.
pub struct Price {
    key: Key,
    amount: i64,
    currency: String,
    exponent: u32,
    after: bool,
    was: Option<(i64, String)>,
    per: Option<String>,
    size: TypeSize,
}

impl Price {
    /// `amount` in the currency's smallest unit (cents), shown with the sign `currency`.
    pub fn new(key: impl Into<Key>, amount: i64, currency: impl Into<String>) -> Price {
        Price {
            key: key.into(),
            amount,
            currency: currency.into(),
            exponent: 2,
            after: false,
            was: None,
            per: None,
            size: TypeSize::Xl,
        }
    }

    /// The decimals of the currency (default `2`, `0` for one with no smaller unit).
    pub fn exponent(mut self, n: u32) -> Self {
        self.exponent = n.min(6);
        self
    }

    /// Writes the currency after the number.
    pub fn currency_after(mut self, on: bool) -> Self {
        self.after = on;
        self
    }

    /// The price before, struck out; `words` is what tools hear before it (`was`).
    pub fn was(mut self, amount: i64, words: impl Into<String>) -> Self {
        self.was = Some((amount, words.into()));
        self
    }

    /// The period it is for, as written after it (`/ month`).
    pub fn per(mut self, words: impl Into<String>) -> Self {
        self.per = Some(words.into());
        self
    }

    /// The size of the whole part (default [`TypeSize::Xl`]).
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// The whole part with the currency, and the minor part with its point.
    fn parts(&self, cx: &Cx, amount: i64) -> (String, String) {
        let (negative, whole, minor) = split_minor(amount, self.exponent);
        let sign = if negative { "-" } else { "" };
        let whole = cx.number(whole as f64, 0);
        let minor = if minor.is_empty() {
            minor
        } else {
            format!("{}{}", point(cx), local_digits(cx, &minor))
        };
        if self.after {
            (
                format!("{sign}{whole}"),
                format!("{minor} {}", self.currency),
            )
        } else {
            (format!("{sign}{}{whole}", self.currency), minor)
        }
    }

    /// Builds the price.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let size = self.size.of(t).size;
        let small = (size * 0.62).max(t.text.xs.size).round();
        let (whole, minor) = self.parts(cx, self.amount);
        let mut name = format!("{whole}{minor}");
        if let Some(per) = &self.per {
            name = format!("{name} {per}");
        }
        let old = self.was.as_ref().map(|(amount, words)| {
            let (a, b) = self.parts(cx, *amount);
            let shown = format!("{a}{b}");
            name = format!("{name}, {words} {shown}");
            shown
        });
        let piece = |s: String, px: f32, color: Color| {
            text(s)
                .font_size(px)
                .line_height((px * 1.3).round())
                .color(color)
                .tabular_nums()
                .wrap(false)
                .a11y_hidden(true)
        };
        // Sizes that differ sit on the line of the large one.
        let lift = ((size - small) * 0.2).round();
        let mut line = row()
            .key(self.key)
            .role(Role::Text)
            .label(name)
            .dir(Direction::Ltr)
            .align(Align::End)
            .shrink(0.0)
            .child(piece(whole, size, c.text_strong).weight(t.text.weight.semibold))
            .child(
                piece(minor, small, c.text_strong)
                    .weight(t.text.weight.semibold)
                    .margin_edges(below(lift)),
            );
        let small_lift = ((size - t.text.sm.size) * 0.22).round();
        if let Some(per) = self.per {
            line = line.child(
                piece(per, t.text.sm.size, c.text_muted)
                    .margin_edges(below(small_lift))
                    .margin_start(4.0),
            );
        }
        if let Some(old) = old {
            line = line.child(
                weft::rich([weft::span(old).strikethrough()])
                    .font_size(t.text.sm.size)
                    .color(c.text_muted)
                    .tabular_nums()
                    .wrap(false)
                    .a11y_hidden(true)
                    .margin_edges(below(small_lift))
                    .margin_start(t.spacing.s2),
            );
        }
        line
    }
}

/// Which way a value went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    /// Up.
    Up,
    /// Down.
    Down,
    /// Neither, or not a number.
    Flat,
}

impl Trend {
    /// The way of a change of `change`, flat when it rounds to zero at `decimals`.
    pub fn of(change: f64, decimals: usize) -> Trend {
        let least = 0.5 / 10f64.powi(decimals.min(6) as i32);
        if change >= least {
            Trend::Up
        } else if change <= -least {
            Trend::Down
        } else {
            Trend::Flat
        }
    }
}

/// What tools hear for the way a [`Delta`] went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeltaLabels {
    /// It rose.
    pub up: String,
    /// It fell.
    pub down: String,
    /// It did not change.
    pub flat: String,
}

impl DeltaLabels {
    /// These words.
    pub fn new(
        up: impl Into<String>,
        down: impl Into<String>,
        flat: impl Into<String>,
    ) -> DeltaLabels {
        DeltaLabels {
            up: up.into(),
            down: down.into(),
            flat: flat.into(),
        }
    }
}

/// A change since before: an arrow, the size of it, in the tone of whether it is good. A new
/// value rolls in.
pub struct Delta {
    key: Key,
    change: f64,
    labels: DeltaLabels,
    decimals: usize,
    suffix: String,
    down_is_good: bool,
}

impl Delta {
    /// A change of `change`.
    pub fn new(key: impl Into<Key>, change: f64, labels: &DeltaLabels) -> Delta {
        Delta {
            key: key.into(),
            change,
            labels: labels.clone(),
            decimals: 1,
            suffix: String::new(),
            down_is_good: false,
        }
    }

    /// Figures after the decimal point (default `1`).
    pub fn decimals(mut self, n: usize) -> Self {
        self.decimals = n.min(6);
        self
    }

    /// Written after the size (`%`).
    pub fn suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = words.into();
        self
    }

    /// A fall is the good way (costs, errors).
    pub fn down_is_good(mut self, on: bool) -> Self {
        self.down_is_good = on;
        self
    }

    /// Builds the change.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let trend = Trend::of(self.change, self.decimals);
        let good = (trend == Trend::Up) != self.down_is_good;
        let tone = match trend {
            Trend::Flat => Tone::Neutral,
            _ if good => Tone::Success,
            _ => Tone::Danger,
        };
        let size = match trend {
            _ if !self.change.is_finite() => NONE.to_owned(),
            Trend::Flat => written(cx, 0.0, self.decimals),
            _ => written(cx, self.change.abs(), self.decimals),
        };
        let words = format!("{size}{}", self.suffix);
        let (glyph, way) = match trend {
            Trend::Up => (Builtin::ArrowUp, &self.labels.up),
            Trend::Down => (Builtin::ArrowDown, &self.labels.down),
            Trend::Flat => (Builtin::Minus, &self.labels.flat),
        };
        let ink = tone_ink(t, tone);
        let key = self.key.as_str().to_owned();
        let face = Face {
            size: t.text.xs.size,
            weight: t.text.weight.semibold,
            color: ink,
            falling: trend == Trend::Down,
            still: false,
        };
        let arrow = switch_in(
            format!("{key}:arrow:{trend:?}"),
            Travel::Icon,
            t,
            row().child(icon(glyph).size(t.text.xs.size).color(ink).el()),
        );
        let fill = match trend {
            Trend::Flat => t.colors.sunken,
            _ => tone_tint(t, tone),
        };
        row()
            .key(self.key)
            .role(Role::Text)
            .label(format!("{way} {words}"))
            .align(Align::Center)
            .shrink(0.0)
            .gap(2.0)
            .pad_xy(6.0, 2.0)
            .radius(t.radii.small)
            .fill(fill)
            .animate(quick(t))
            .child(row().size(t.text.xs.size, t.text.xs.size).child(arrow))
            .child(rolling(cx, &format!("{key}:figures"), &words, face))
    }
}

/// Days, hours, minutes and seconds left, in figures that roll as they count down: one line, or
/// a box for each unit ([`Countdown::boxes`]).
/// Bound to a [`CountdownModel`] it ticks once a second while time is left.
pub struct Countdown<S> {
    key: Key,
    label: String,
    model: CountdownModel,
    units: TimeUnits,
    get: Option<fn(&mut S) -> &mut CountdownModel>,
    done: Option<Action<S>>,
    size: TypeSize,
    boxes: bool,
    ended: Option<String>,
}

impl<S: 'static> Countdown<S> {
    /// The time left in `model`, named `label`; of `units` the line writes only the word for
    /// days.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &CountdownModel,
        units: &TimeUnits,
    ) -> Countdown<S> {
        Countdown {
            key: key.into(),
            label: label.into(),
            model: *model,
            units: units.clone(),
            get: None,
            done: None,
            size: TypeSize::Lg,
            boxes: false,
            ended: None,
        }
    }

    /// Counts down the model `get` finds in the state.
    pub fn bind(mut self, get: fn(&mut S) -> &mut CountdownModel) -> Self {
        self.get = Some(get);
        self
    }

    /// Runs once when the time is up.
    pub fn on_complete(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.done = Some(Rc::new(f));
        self
    }

    /// The text size (default [`TypeSize::Lg`]).
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// The label at the start and a box for each unit at the end, with its word under it.
    pub fn boxes(mut self, on: bool) -> Self {
        self.boxes = on;
        self
    }

    /// Written in place of the figures once the time is up ("The sale is over").
    pub fn ended(mut self, words: impl Into<String>) -> Self {
        self.ended = Some(words.into());
        self
    }

    /// Builds the countdown.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (d, h, m, s) = split_countdown(self.model.seconds());
        let clock = local_digits(cx, &format!("{h:02}:{m:02}:{s:02}"));
        let words = if d > 0 {
            format!("{}{} {clock}", cx.number(d as f64, 0), self.units.days)
        } else {
            clock
        };
        let face = Face {
            size: self.size.of(t).size,
            weight: t.text.weight.semibold,
            color: if self.model.is_done() {
                t.colors.text_muted
            } else {
                t.colors.text_strong
            },
            falling: true,
            still: false,
        };
        let key = self.key.as_str().to_owned();
        let ended = self.ended.filter(|_| self.model.is_done());
        let said = match &ended {
            Some(ended) => ended.clone(),
            // The seconds are left out: a tool that reads each change would never stop.
            None if self.boxes => {
                let u = &self.units;
                format!("{d} {}, {h} {}, {m} {}", u.days, u.hours, u.minutes)
            }
            None => words.clone(),
        };
        let root = if self.boxes {
            wrap_row()
                .w_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .gap(t.spacing.s4)
                .child(
                    text(self.label.clone())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(t.colors.text_strong)
                        .a11y_hidden(true),
                )
        } else {
            row().shrink(0.0)
        };
        let figures = if let Some(ended) = ended {
            text(ended)
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted)
                .a11y_hidden(true)
        } else if self.boxes {
            let u = self.units;
            let mut boxes = row().gap(t.spacing.s2).a11y_hidden(true);
            for (i, (n, unit)) in [(d, u.days), (h, u.hours), (m, u.minutes), (s, u.seconds)]
                .into_iter()
                .enumerate()
            {
                boxes = boxes.child(
                    col()
                        .align(Align::Center)
                        .min_w(scaled(t, 54.0))
                        .pad(t.spacing.s2)
                        .radius(t.radii.medium)
                        .fill(t.colors.sunken)
                        .child(rolling(
                            cx,
                            &format!("{key}:{i}"),
                            &local_digits(cx, &format!("{n:02}")),
                            face,
                        ))
                        .child(
                            text(unit)
                                .font_size(t.text.xs.size)
                                .color(t.colors.text_muted),
                        ),
                );
            }
            boxes
        } else {
            rolling(cx, &format!("{key}:figures"), &words, face)
        };
        let mut line = root
            .key(self.key)
            .role(Role::Text)
            .label(format!("{}: {said}", self.label))
            .child(figures);
        if let Some(get) = self.get.filter(|_| !self.model.is_done()) {
            let done = self.done;
            line = line.on_interval_with(1.0, move |s, a| {
                if get(s).tick(a.elapsed().into())
                    && let Some(f) = &done
                {
                    f(s, a);
                }
            });
        }
        line
    }
}

/// A figure that matters: its name over a large rolling number, with its change and a caption.
pub struct StatNumber {
    key: Key,
    label: String,
    number: RollingText,
    delta: Option<Delta>,
    caption: Option<String>,
}

impl StatNumber {
    /// `value`, named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: f64) -> StatNumber {
        let key = key.into();
        let number =
            RollingText::number(format!("{}:value", key.as_str()), value).size(TypeSize::Xl);
        StatNumber {
            key,
            label: label.into(),
            number,
            delta: None,
            caption: None,
        }
    }

    /// Changes how the number is written (its decimals, prefix, suffix, tone, size).
    pub fn number(mut self, f: impl FnOnce(RollingText) -> RollingText) -> Self {
        self.number = f(self.number);
        self
    }

    /// The change since before, beside the number.
    pub fn delta(mut self, delta: Delta) -> Self {
        self.delta = Some(delta);
        self
    }

    /// A quiet line under the number (what it is compared with).
    pub fn caption(mut self, words: impl Into<String>) -> Self {
        self.caption = Some(words.into());
        self
    }

    /// Builds the figure.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let mut line = row().align(Align::Center).gap(t.spacing.s2);
        line = line.child(self.number.build(cx));
        if let Some(delta) = self.delta {
            line = line.child(delta.build(cx));
        }
        let mut out = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label.clone())
            .gap(2.0)
            .shrink(0.0)
            .child(
                text(self.label)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .a11y_hidden(true),
            )
            .child(line);
        if let Some(words) = self.caption {
            out = out.child(swapping(
                cx,
                Key::from(format!("{key}:caption")),
                words,
                TypeSize::Xs,
            ));
        }
        out
    }
}
