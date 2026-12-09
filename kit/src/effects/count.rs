//! [`CountFx`]: a number that counts to its value.

use weft::{Align, Cx, Direction, El, Key, Role, el, row, text};

use super::clock::{ClockGet, FRAME, FxClock, drive, ease_out_cubic};
use crate::RollingText;
use crate::choice::Tone;
use crate::containers::digit_wheel;
use crate::look::{quick, tone_ink};

/// How a [`CountFx`] moves to its value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CountEffect {
    /// The number runs from `from` to the value, fast at first and slowing into it, over the
    /// duration of a bound [`FxClock`], on wheels as an odometer turns: the last figure spins
    /// with the number and each one before it rolls on as the one after it carries. The places
    /// the count has not reached are dim zeros.
    #[default]
    Smooth,
    /// Each digit rolls on a wheel to its new figure whenever the value changes (the theme's
    /// spring; no clock is needed).
    Wheel,
}

/// The number shown `progress` (`0.0..=1.0`) of the way from `from` to `to`, eased out so it
/// slows into the value. A progress that is not a number shows the value.
pub fn count_value(from: f64, to: f64, progress: f32) -> f64 {
    let p = if progress.is_finite() { progress } else { 1.0 };
    if p >= 1.0 {
        return to;
    }
    from + (to - from) * f64::from(ease_out_cubic(p))
}

/// A number that counts to its value (Once UI's `CountFx`). [`CountEffect::Smooth`] runs the
/// figure from `from` over `duration` seconds of a bound [`FxClock`], and starts by itself on
/// its first frame; [`CountEffect::Wheel`] rolls each digit to its new figure when the value
/// changes. To count again from the old value to a new one, set `from` to the old one and
/// `start` the clock.
///
/// Assistive tools read the value, never the figures on the way. Under reduced motion the value
/// is shown at once, and once the count is over nothing wakes the window.
pub struct CountFx<S> {
    key: Key,
    value: f64,
    from: f64,
    duration: f32,
    decimals: usize,
    effect: CountEffect,
    prefix: String,
    suffix: String,
    font_size: Option<f32>,
    weight: Option<u16>,
    tone: Option<Tone>,
    clock: FxClock,
    get: Option<ClockGet<S>>,
}

impl<S: 'static> CountFx<S> {
    /// Counts to `value`.
    pub fn new(key: impl Into<Key>, value: f64) -> CountFx<S> {
        CountFx {
            key: key.into(),
            value,
            from: 0.0,
            duration: 1.2,
            decimals: 0,
            effect: CountEffect::Smooth,
            prefix: String::new(),
            suffix: String::new(),
            font_size: None,
            weight: None,
            tone: None,
            clock: FxClock::new(),
            get: None,
        }
    }

    /// Where a smooth count starts (default `0`).
    pub fn from(mut self, from: f64) -> Self {
        self.from = from;
        self
    }

    /// Seconds a smooth count takes (default `1.2`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.max(0.0);
        self
    }

    /// Figures after the decimal point (default `0`).
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals.min(6);
        self
    }

    /// How it moves (default [`CountEffect::Smooth`]).
    pub fn effect(mut self, effect: CountEffect) -> Self {
        self.effect = effect;
        self
    }

    /// Words before the number (`"$"`).
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into();
        self
    }

    /// Words after the number (`"%"`, `" users"`).
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }

    /// The size of the figures in logical px (default the theme's `xl`).
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px.max(8.0));
        self
    }

    /// The weight of the figures (default semibold).
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight.clamp(100, 900));
        self
    }

    /// Colours the figures with a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// A smooth count runs on the clock `get` finds in the state. Unbound, it shows the value.
    pub fn bind(mut self, clock: &FxClock, get: ClockGet<S>) -> Self {
        self.clock = *clock;
        self.get = Some(get);
        self
    }

    fn format(&self, cx: &Cx, v: f64) -> String {
        format!(
            "{}{}{}",
            self.prefix,
            cx.number(v, self.decimals),
            self.suffix
        )
    }

    /// Builds the number.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let sz = self.font_size.unwrap_or(t.text.xl.size);
        let final_text = self.format(cx, self.value);
        if self.effect == CountEffect::Wheel {
            let mut roll = RollingText::new(self.key.clone(), final_text).font_size(sz);
            if self.weight.is_none_or(|w| w >= t.text.weight.semibold) {
                roll = roll.bold();
            }
            if let Some(tone) = self.tone {
                roll = roll.tone(tone);
            }
            return roll.build(cx);
        }
        let counting = self.get.is_some() && !cx.reduced_motion() && !self.clock.is_done();
        let shown = if counting {
            count_value(self.from, self.value, self.clock.progress(self.duration))
        } else {
            self.value
        };
        let color = self
            .tone
            .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
        let weight = self.weight.unwrap_or(t.text.weight.semibold);
        let cell = (sz * 1.3).round();
        let glyph = |s: String| {
            text(s)
                .font_size(sz)
                .weight(weight)
                .color(color)
                .tabular_nums()
        };
        // While it counts, the figures are those of the longer of the two ends, so a count down
        // keeps the places it starts with.
        let widest = if counting {
            self.from.abs().max(self.value.abs())
        } else {
            self.value.abs()
        };
        let figures = cx.number(widest, self.decimals);
        // The sign is that of the value on screen; a count from below zero keeps a slot for it,
        // blank once the figures are not negative, so they hold still through the count and
        // at its end.
        let signed = self.value < 0.0 || self.from < 0.0;
        let scale = 10f64.powi(self.decimals as i32);
        let scaled = shown.abs() * scale;
        let k = self.key.as_str().to_owned();

        // Figures run left to right in any window.
        let mut body = row()
            .key(self.key.clone())
            .role(Role::Text)
            .label(final_text)
            .dir(Direction::Ltr)
            .align(Align::Center);
        if !self.prefix.is_empty() {
            body = body.child(glyph(self.prefix.clone()));
        }
        if signed {
            body = body.child(
                el().h(cell)
                    .center()
                    .opacity(if shown < 0.0 { 1.0 } else { 0.0 })
                    .child(glyph("-".into())),
            );
        }
        let mut place = figures.chars().filter(char::is_ascii_digit).count() as u32;
        for ch in figures.chars() {
            body = body.child(if ch.is_ascii_digit() {
                place -= 1;
                // A place the count has not reached yet is a dim zero.
                let ahead = place > self.decimals as u32 && scaled < 10f64.powi(place as i32);
                el().opacity(if ahead { 0.25 } else { 1.0 })
                    .animate(quick(t))
                    .child(digit_wheel(
                        format!("{k}:p{place}"),
                        odometer(scaled, place),
                        cell,
                        None,
                        &|d| glyph(d.to_string()),
                    ))
            } else {
                el().h(cell).center().child(glyph(ch.to_string()))
            });
        }
        if !self.suffix.is_empty() {
            body = body.child(glyph(self.suffix.clone()));
        }
        drive(
            body,
            cx,
            &self.clock,
            self.get,
            Some(self.duration),
            true,
            FRAME,
        )
    }
}

/// Where the wheel of the digit at `place` (0 the last) stands, `0.0..10.0`, for a number that
/// is `scaled` in units of its last digit, as on an odometer: the last wheel turns with the
/// number, and each one before it rolls to its next figure only as the one after it rolls over.
pub(crate) fn odometer(scaled: f64, place: u32) -> f32 {
    let q = scaled.abs() / 10f64.powi(place as i32);
    let figure = q.floor() % 10.0;
    let run = q.fract();
    let roll = if place == 0 {
        run
    } else {
        let r = ((run - 0.9) / 0.1).clamp(0.0, 1.0);
        r * r * (3.0 - 2.0 * r)
    };
    (figure + roll) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_count_starts_at_from_slows_into_the_value_and_lands_on_it() {
        assert_eq!(count_value(10.0, 110.0, 0.0), 10.0);
        assert_eq!(count_value(10.0, 110.0, 1.0), 110.0);
        assert_eq!(count_value(10.0, 110.0, f32::NAN), 110.0);
        let half = count_value(0.0, 100.0, 0.5);
        assert!(
            half > 50.0,
            "eased out: past halfway at half time, got {half}"
        );
        let mut last = 0.0;
        for i in 0..=20 {
            let v = count_value(0.0, 100.0, i as f32 / 20.0);
            assert!(v >= last, "never goes back");
            last = v;
        }
    }

    #[test]
    fn the_wheels_turn_as_an_odometer_does() {
        assert_eq!(odometer(1234.0, 0), 4.0);
        assert_eq!(odometer(1234.0, 2), 2.0);
        assert!(
            (odometer(1234.5, 0) - 4.5).abs() < 1e-4,
            "the last wheel turns with it"
        );
        assert_eq!(
            odometer(1234.5, 1),
            3.0,
            "the next one waits for the roll over"
        );
        let rolling = odometer(1239.5, 1);
        assert!(
            rolling > 3.0 && rolling < 4.0,
            "and rolls with it: {rolling}"
        );
        assert!(
            (odometer(1299.99, 2) - 3.0).abs() < 0.01,
            "a carry rolls every wheel it reaches"
        );
        assert!(
            odometer(1234.0, 5) < 1e-6,
            "a place past the number is zero"
        );
    }

    #[test]
    fn a_count_down_runs_the_other_way() {
        let v = count_value(100.0, 0.0, 0.25);
        assert!(v < 100.0 && v > 0.0);
    }
}
