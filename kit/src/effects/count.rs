//! [`CountFx`]: a number that counts to its value.

use weft::{Cx, El, Key, Role, row, text};

use super::clock::{ClockGet, FxClock, drive, ease_out_cubic};
use crate::RollingText;
use crate::choice::Tone;
use crate::look::tone_ink;

/// How a [`CountFx`] moves to its value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CountEffect {
    /// The number runs from `from` to the value, fast at first and slowing into it, over the
    /// duration of a bound [`FxClock`].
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
        let shown = if self.get.is_none() || cx.reduced_motion() {
            self.value
        } else {
            count_value(self.from, self.value, self.clock.progress(self.duration))
        };
        let color = self
            .tone
            .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));
        let body = row()
            .key(self.key.clone())
            .role(Role::Text)
            .label(final_text)
            .child(
                text(self.format(cx, shown))
                    .font_size(sz)
                    .weight(self.weight.unwrap_or(t.text.weight.semibold))
                    .color(color),
            );
        drive(body, cx, &self.clock, self.get, Some(self.duration), true)
    }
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
    fn a_count_down_runs_the_other_way() {
        let v = count_value(100.0, 0.0, 0.25);
        assert!(v < 100.0 && v > 0.0);
    }
}
