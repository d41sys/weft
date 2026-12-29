//! [`CountdownFx`]: days, hours, minutes and seconds to a moment, on wheels.

use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use weft::motion::Motion;
use weft::{Act, Align, Color, Cx, El, Family, Key, Role, col, el, row, text};

use crate::RollingText;
use crate::choice::Tone;
use crate::look::tone_ink;

/// Splits whole seconds into `(days, hours, minutes, seconds)`.
pub fn split_countdown(total_secs: u64) -> (u64, u64, u64, u64) {
    let days = total_secs / 86_400;
    let rem = total_secs % 86_400;
    (days, rem / 3_600, (rem % 3_600) / 60, rem % 60)
}

/// The time a [`CountdownFx`] has left. Keep one in the state and bind the countdown to it: it
/// ticks once a second while time is left, and never after.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CountdownModel {
    remaining: f64,
}

impl CountdownModel {
    /// `seconds` left.
    pub fn new(seconds: f64) -> CountdownModel {
        CountdownModel {
            remaining: if seconds.is_finite() {
                seconds.max(0.0)
            } else {
                0.0
            },
        }
    }

    /// The time left until `target`, read from the system clock now (none when it is past).
    pub fn until(target: SystemTime) -> CountdownModel {
        // Both as the time since 1970: in a browser `web_time` has the clock, in a type of its own.
        let now = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .unwrap_or(Duration::ZERO);
        let target = target.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
        CountdownModel::new(target.saturating_sub(now).as_secs_f64())
    }

    /// Seconds left, with their fraction.
    pub fn remaining(&self) -> f64 {
        self.remaining
    }

    /// Whole seconds shown: a second that has begun counts until it is over.
    pub fn seconds(&self) -> u64 {
        self.remaining.ceil() as u64
    }

    /// Whether the time is up.
    pub fn is_done(&self) -> bool {
        self.remaining <= 0.0
    }

    /// Sets the time left.
    pub fn set(&mut self, seconds: f64) {
        *self = CountdownModel::new(seconds);
    }

    /// Lets `seconds` go by; true when this took it to zero.
    pub(crate) fn tick(&mut self, seconds: f64) -> bool {
        let was = self.remaining > 0.0;
        self.remaining = (self.remaining - seconds.max(0.0)).max(0.0);
        was && self.remaining <= 0.0
    }
}

/// Labels of the four units, in the app's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountdownLabels {
    /// Under the days.
    pub days: String,
    /// Under the hours.
    pub hours: String,
    /// Under the minutes.
    pub minutes: String,
    /// Under the seconds.
    pub seconds: String,
}

/// How a countdown ends.
type Done<S> = Rc<dyn Fn(&mut S, &mut Act)>;

/// Days, hours, minutes and seconds to a moment, each pair of figures
/// on wheels that roll to the next, in tiles with a seam across the middle as a split-flap
/// board has; the colons beat with the seconds. Bound to a [`CountdownModel`] it ticks once a
/// second until the time is up, then runs `on_complete` and stops; unbound it shows the time it
/// was given. The days show while there is a day or more left, or when `days(true)` asks for
/// them.
///
/// Under reduced motion the wheels turn without rolling; the time still counts.
pub struct CountdownFx<S> {
    key: Key,
    label: String,
    model: CountdownModel,
    get: Option<fn(&mut S) -> &mut CountdownModel>,
    done: Option<Done<S>>,
    days: Option<bool>,
    wheel: bool,
    labels: Option<CountdownLabels>,
    font_size: Option<f32>,
    tone: Option<Tone>,
}

impl<S: 'static> CountdownFx<S> {
    /// A countdown named `label` for assistive tools, showing `seconds` left.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, seconds: f64) -> CountdownFx<S> {
        CountdownFx {
            key: key.into(),
            label: label.into(),
            model: CountdownModel::new(seconds),
            get: None,
            done: None,
            days: None,
            wheel: true,
            labels: None,
            font_size: None,
            tone: None,
        }
    }

    /// Counts down the model `get` finds in the state.
    pub fn bind(mut self, model: &CountdownModel, get: fn(&mut S) -> &mut CountdownModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Runs once when the time is up.
    pub fn on_complete(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.done = Some(Rc::new(f));
        self
    }

    /// Always (`true`) or never (`false`) shows the days; by default only while a day is left.
    pub fn days(mut self, show: bool) -> Self {
        self.days = Some(show);
        self
    }

    /// Rolls the figures on wheels (`true`, the default) or swaps them.
    pub fn wheel(mut self, on: bool) -> Self {
        self.wheel = on;
        self
    }

    /// Words under each unit; none by default.
    pub fn labels(mut self, labels: CountdownLabels) -> Self {
        self.labels = Some(labels);
        self
    }

    /// The size of the figures in logical px (default the theme's `xl`).
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px.max(10.0));
        self
    }

    /// Colours the figures with a tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Builds the countdown.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let sz = self.font_size.unwrap_or(t.text.xl.size);
        let color = self.tone.map_or(c.text_strong, |tone| tone_ink(t, tone));
        let k = self.key.as_str().to_owned();
        let (d, h, m, s) = split_countdown(self.model.seconds());
        let show_days = self.days.unwrap_or(d > 0);
        let names = self
            .labels
            .as_ref()
            .map(|l| [&l.days, &l.hours, &l.minutes, &l.seconds]);
        let units = [(d, "d", 0), (h, "h", 1), (m, "m", 2), (s, "s", 3)];
        let running = self.get.is_some() && !self.model.is_done() && !cx.reduced_motion();
        let cell = (sz * 1.3).round();
        let pad_y = t.spacing.s1;
        let sheen = if t.scheme.is_dark() {
            Color::WHITE.with_alpha(0.035)
        } else {
            Color::WHITE.with_alpha(0.5)
        };

        let mut strip = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(Align::Start)
            .gap(t.spacing.s2);
        let mut first = true;
        for (value, unit, i) in units {
            if i == 0 && !show_days {
                continue;
            }
            if !first {
                // The colons beat with the seconds while it runs.
                strip = strip.child(
                    el().h(cell + pad_y * 2.0)
                        .center()
                        .opacity(if running && s % 2 == 1 { 0.3 } else { 1.0 })
                        .animate(Motion::ease_in_out(0.3))
                        .child(
                            text(":")
                                .font_size(sz)
                                .weight(t.text.weight.semibold)
                                .color(c.text_muted),
                        ),
                );
            }
            first = false;
            let figures = format!("{value:02}");
            let face: El<S> = if self.wheel {
                let mut roll = RollingText::new(format!("{k}:{unit}"), figures)
                    .font_size(sz)
                    .bold();
                if let Some(tone) = self.tone {
                    roll = roll.tone(tone);
                }
                roll.build(cx)
            } else {
                el().h(cell).center().child(
                    text(figures)
                        .font_size(sz)
                        .weight(t.text.weight.semibold)
                        .color(color)
                        .family(Family::Mono),
                )
            };
            // A tile with a lighter upper half and a seam across its middle, as a split-flap
            // tile has.
            let half = pad_y + cell / 2.0;
            let mut tile = col().align(Align::Center).gap(2.0).child(
                el().pad_xy(t.spacing.s2, pad_y)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .radius(t.radii.small)
                    .clip()
                    .child(
                        el().absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(0.0)
                            .h(half)
                            .fill(sheen),
                    )
                    .child(
                        el().absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(half.round())
                            .h(1.0)
                            .fill(c.line),
                    )
                    .child(face),
            );
            if let Some(names) = names {
                tile = tile.child(
                    text(names[i].clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            }
            strip = strip.child(tile);
        }

        if let Some(get) = self.get
            && !self.model.is_done()
        {
            let done = self.done;
            strip = strip.on_interval_with(1.0, move |s, a| {
                if get(s).tick(f64::from(a.elapsed()))
                    && let Some(f) = &done
                {
                    f(s, a);
                }
            });
        }
        strip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_splits_days_hours_minutes_seconds() {
        assert_eq!(split_countdown(90_061), (1, 1, 1, 1));
        assert_eq!(split_countdown(0), (0, 0, 0, 0));
        assert_eq!(split_countdown(185_429), (2, 3, 30, 29));
    }

    #[test]
    fn the_model_counts_whole_seconds_down_and_says_once_when_it_is_up() {
        let mut m = CountdownModel::new(2.5);
        assert_eq!(m.seconds(), 3, "a begun second shows until it is over");
        assert!(!m.tick(1.0));
        assert_eq!(m.seconds(), 2);
        assert!(!m.tick(1.0));
        assert_eq!(m.seconds(), 1);
        assert!(m.tick(1.0), "this tick took it to zero");
        assert!(m.is_done());
        assert_eq!(m.seconds(), 0);
        assert!(!m.tick(1.0), "done only once");
        assert_eq!(m.remaining(), 0.0);
    }

    #[test]
    fn bad_and_past_times_are_zero() {
        assert!(CountdownModel::new(-4.0).is_done());
        assert!(CountdownModel::new(f64::NAN).is_done());
        assert!(CountdownModel::until(UNIX_EPOCH).is_done());
        let before_1970 = UNIX_EPOCH - Duration::from_secs(60);
        assert!(CountdownModel::until(before_1970).is_done());
    }

    #[test]
    fn a_time_to_come_has_the_seconds_until_it_left() {
        let left = CountdownModel::until(SystemTime::now() + Duration::from_secs(3600)).remaining();
        assert!((3540.0..=3600.0).contains(&left), "{left}");
    }
}
