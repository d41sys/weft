//! Segmented keyboard-steppable [`TimeField`] and [`DateTimeField`] controls.

use std::fmt;
use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, Key, Role, row};

use crate::date_picker::{DateOrder, DateValue, date_segments, separator};
use crate::input_shell::{InputShell, InputSize};
use crate::look::Inset;
use crate::segments::{Seg, SegmentedModel, Segments};

/// 12-hour or 24-hour clock display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HourCycle {
    /// 24-hour (`00:00`–`23:59`).
    #[default]
    H24,
    /// 12-hour (`12:00 AM`–`11:59 PM`).
    H12,
}

/// Wall-clock time of day (`hour` `0..=23`, `minute` `0..=59`, `second` `0..=59`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeValue {
    /// Hour (`0..=23`).
    pub hour: u8,
    /// Minute (`0..=59`).
    pub minute: u8,
    /// Second (`0..=59`).
    pub second: u8,
}

impl TimeValue {
    /// Creates a clamped wall-clock time.
    pub fn new(hour: u8, minute: u8, second: u8) -> TimeValue {
        TimeValue {
            hour: hour.min(23),
            minute: minute.min(59),
            second: second.min(59),
        }
    }

    /// Parses `HH:MM` or `HH:MM:SS`.
    pub fn parse_iso(s: &str) -> Option<TimeValue> {
        let parts: Vec<&str> = s.trim().split(':').collect();
        if parts.len() != 2 && parts.len() != 3 {
            return None;
        }
        let h: u8 = parts[0].parse().ok()?;
        let m: u8 = parts[1].parse().ok()?;
        let sec: u8 = if parts.len() == 3 {
            parts[2].parse().ok()?
        } else {
            0
        };
        if h > 23 || m > 59 || sec > 59 {
            return None;
        }
        Some(TimeValue {
            hour: h,
            minute: m,
            second: sec,
        })
    }

    /// Steps hours by `delta`, wrapping `0..=23`.
    pub fn step_hour(self, delta: i32) -> TimeValue {
        TimeValue {
            hour: (i32::from(self.hour) + delta).rem_euclid(24) as u8,
            ..self
        }
    }

    /// Steps minutes by `delta`, wrapping `0..=59`.
    pub fn step_minute(self, delta: i32) -> TimeValue {
        TimeValue {
            minute: (i32::from(self.minute) + delta).rem_euclid(60) as u8,
            ..self
        }
    }

    /// Steps seconds by `delta`, wrapping `0..=59`.
    pub fn step_second(self, delta: i32) -> TimeValue {
        TimeValue {
            second: (i32::from(self.second) + delta).rem_euclid(60) as u8,
            ..self
        }
    }

    /// Toggles AM/PM by shifting 12 hours.
    pub fn toggle_period(self) -> TimeValue {
        self.step_hour(12)
    }
}

impl fmt::Display for TimeValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

/// Combined [`DateValue`] and [`TimeValue`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTimeValue {
    /// Calendar date.
    pub date: DateValue,
    /// Wall-clock time.
    pub time: TimeValue,
}

impl DateTimeValue {
    /// Creates a combined date-time value.
    pub fn new(date: DateValue, time: TimeValue) -> DateTimeValue {
        DateTimeValue { date, time }
    }
}

impl fmt::Display for DateTimeValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {:02}:{:02}",
            self.date, self.time.hour, self.time.minute
        )
    }
}

/// The hour, minute, optional second and (12-hour) period segments of a field whose value `V`
/// holds a time (`get`/`put`), keyed `{prefix}:hh`, `:mm`, `:ss` and `:ampm`.
fn time_segments<V: Copy + 'static>(
    v: TimeValue,
    prefix: &str,
    cycle: HourCycle,
    seconds: bool,
    get: fn(V) -> TimeValue,
    put: fn(V, TimeValue) -> V,
) -> Vec<Seg<V>> {
    let number = move |key: &str,
                       name: &'static str,
                       now: u32,
                       (min, max): (u32, u32),
                       set: Rc<dyn Fn(V, u32) -> V>,
                       step: fn(TimeValue, i32) -> TimeValue| Seg {
        key: format!("{prefix}:{key}"),
        name,
        width: 2,
        shown: format!("{now:02}"),
        now,
        min,
        max,
        cap: max,
        set,
        step: Rc::new(move |x: V, d| put(x, step(get(x), d))),
        letter: None,
    };
    let at =
        move |x: V, h: u32, m: u32, sec: u32| put(x, TimeValue::new(h as u8, m as u8, sec as u8));
    // A 12-hour clock shows 1..=12 and keeps the period when the hour is set.
    let h12 = cycle == HourCycle::H12;
    let (hour, range) = match (h12, u32::from(v.hour) % 12) {
        (false, _) => (u32::from(v.hour), (0, 23)),
        (true, 0) => (12, (1, 12)),
        (true, h) => (h, (1, 12)),
    };
    let mut segs = vec![number(
        "hh",
        "Hour",
        hour,
        range,
        Rc::new(move |x: V, n| {
            let t = get(x);
            let h = if h12 {
                n % 12 + if t.hour < 12 { 0 } else { 12 }
            } else {
                n
            };
            at(x, h, u32::from(t.minute), u32::from(t.second))
        }),
        TimeValue::step_hour,
    )];
    segs.push(number(
        "mm",
        "Minute",
        u32::from(v.minute),
        (0, 59),
        Rc::new(move |x: V, n| {
            let t = get(x);
            at(x, u32::from(t.hour), n, u32::from(t.second))
        }),
        TimeValue::step_minute,
    ));
    if seconds {
        segs.push(number(
            "ss",
            "Second",
            u32::from(v.second),
            (0, 59),
            Rc::new(move |x: V, n| {
                let t = get(x);
                at(x, u32::from(t.hour), u32::from(t.minute), n)
            }),
            TimeValue::step_second,
        ));
    }
    if cycle == HourCycle::H12 {
        segs.push(Seg {
            key: format!("{prefix}:ampm"),
            name: "Period",
            width: 0,
            shown: if v.hour < 12 { "AM" } else { "PM" }.to_string(),
            now: 0,
            min: 0,
            max: 0,
            cap: 0,
            set: Rc::new(|x: V, _| x),
            step: Rc::new(move |x: V, _| put(x, get(x).toggle_period())),
            // The period's own first letter: `a` for the morning, `p` for the afternoon.
            letter: Some(Rc::new(move |x: V, ch: char| {
                let t = get(x);
                let pm = match ch.to_ascii_lowercase() {
                    'a' => false,
                    'p' => true,
                    _ => return None,
                };
                Some(if pm == (t.hour >= 12) {
                    x
                } else {
                    put(x, t.toggle_period())
                })
            })),
        });
    }
    segs
}

/// Puts a time's segments into `shell`: a colon between the numbers, the 12-hour period after
/// them with none.
fn time_shell<S: 'static>(
    cx: &Cx,
    mut shell: InputShell<S>,
    pills: Vec<El<S>>,
    cycle: HourCycle,
) -> InputShell<S> {
    let t = cx.theme();
    let numbers = pills.len() - usize::from(cycle == HourCycle::H12);
    for (i, pill) in pills.into_iter().enumerate() {
        if i > 0 && i < numbers {
            shell = shell.child(separator(t, ":"));
        }
        shell = shell.child(pill);
    }
    shell
}

/// Segmented wall-clock time input (`HH:MM`, optional `:SS` and 12-hour AM/PM).
///
/// Bound to a [`SegmentedModel`], it is typed in like a [`DateField`](crate::DateField): digits
/// fill a segment and move on when it is complete, `a` and `p` set the period. Arrow Up/Down
/// step a segment; Arrow Left/Right move between segments.
pub struct TimeField<S> {
    key: Key,
    label: String,
    segments: Segments<S, TimeValue>,
    hour_cycle: HourCycle,
    show_seconds: bool,
}

impl<S: 'static> TimeField<S> {
    /// Creates a time field displaying `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: TimeValue) -> TimeField<S> {
        TimeField {
            key: key.into(),
            label: label.into(),
            segments: Segments::new(value),
            hour_cycle: HourCycle::H24,
            show_seconds: false,
        }
    }

    /// Shows `model` and keeps it: what is typed, and the time once a segment is complete.
    /// [`TimeField::on_change`] still hears every new time.
    pub fn bind(
        mut self,
        model: &SegmentedModel<TimeValue>,
        get: fn(&mut S) -> &mut SegmentedModel<TimeValue>,
    ) -> Self {
        self.segments.bind(model, get);
        self
    }

    /// Sets 12-hour or 24-hour display.
    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.hour_cycle = cycle;
        self
    }

    /// Shows or hides the seconds segment.
    pub fn show_seconds(mut self, on: bool) -> Self {
        self.show_seconds = on;
        self
    }

    /// Called with each new time: a step, an adjustment, or a segment typed in.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act, TimeValue) + 'static) -> Self {
        self.segments.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the segmented time field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let segs = time_segments(
            self.segments.value,
            self.key.as_str(),
            self.hour_cycle,
            self.show_seconds,
            |v| v,
            |_, t| t,
        );
        let size = InputSize::Medium;
        let shell = InputShell::new()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .focused(cx.focus_within(self.key.as_str()))
            .inner_focus(true)
            .gap(2.0)
            .size(size)
            .pad_x(10.0, Inset::of(cx.theme()).pad(1.0))
            .leading_icon(Builtin::Clock);
        time_shell(
            cx,
            shell,
            self.segments.pills(cx, segs, size),
            self.hour_cycle,
        )
        .build(cx)
        .shrink(0.0)
    }
}

/// Combined segmented date and time field (`YYYY-MM-DD  HH:MM`): one value, one row of
/// segments over two frames. Typing, stepping and Left/Right run across both.
pub struct DateTimeField<S> {
    key: Key,
    label: String,
    segments: Segments<S, DateTimeValue>,
    hour_cycle: HourCycle,
}

impl<S: 'static> DateTimeField<S> {
    /// Creates a date-time field displaying `value`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: DateTimeValue,
    ) -> DateTimeField<S> {
        DateTimeField {
            key: key.into(),
            label: label.into(),
            segments: Segments::new(value),
            hour_cycle: HourCycle::H24,
        }
    }

    /// Shows `model` and keeps it: what is typed, and the value once a segment is complete.
    /// [`DateTimeField::on_change`] still hears every new value.
    pub fn bind(
        mut self,
        model: &SegmentedModel<DateTimeValue>,
        get: fn(&mut S) -> &mut SegmentedModel<DateTimeValue>,
    ) -> Self {
        self.segments.bind(model, get);
        self
    }

    /// Sets 12-hour or 24-hour clock format.
    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.hour_cycle = cycle;
        self
    }

    /// Called with each new value: a step, an adjustment, or a segment typed in.
    pub fn on_change(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, DateTimeValue) + 'static,
    ) -> Self {
        self.segments.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the combined date-time field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let v = self.segments.value;
        let key = self.key.as_str();
        let date_key = format!("{key}:date");
        let time_key = format!("{key}:time");
        let mut segs = date_segments(
            v.date,
            DateOrder::Ymd,
            ["yyyy", "mo", "dd"].map(|s| format!("{key}:{s}")),
            |x: DateTimeValue| x.date,
            |x, date| DateTimeValue { date, ..x },
        );
        segs.extend(time_segments(
            v.time,
            &time_key,
            self.hour_cycle,
            false,
            |x: DateTimeValue| x.time,
            |x, time| DateTimeValue { time, ..x },
        ));
        let size = InputSize::Medium;
        let mut pills = self.segments.pills(cx, segs, size);
        let time_pills = pills.split_off(3);

        let mut date = InputShell::new()
            .focused(cx.focus_within(&date_key))
            .inner_focus(true)
            .gap(2.0)
            .size(size)
            .pad_x(10.0, Inset::of(cx.theme()).pad(1.0))
            .leading_icon(Builtin::CalendarClock);
        for (i, pill) in pills.into_iter().enumerate() {
            if i > 0 {
                date = date.child(separator(t, "-"));
            }
            date = date.child(pill);
        }
        let time = InputShell::new()
            .key(time_key.clone())
            .role(Role::Group)
            .label("Time")
            .focused(cx.focus_within(&time_key))
            .inner_focus(true)
            .gap(2.0)
            .size(size)
            .pad_x(10.0, Inset::of(cx.theme()).pad(1.0))
            .leading_icon(Builtin::Clock);

        row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .shrink(0.0)
            .child(date.build(cx).key(date_key.as_str()))
            .child(
                time_shell(cx, time, time_pills, self.hour_cycle)
                    .build(cx)
                    .shrink(0.0),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_value_parses_and_steps_with_wraparound() {
        let t = TimeValue::parse_iso("23:59").unwrap();
        assert_eq!(t.step_hour(1), TimeValue::new(0, 59, 0));
        assert_eq!(t.step_minute(1), TimeValue::new(23, 0, 0));
        assert_eq!(t.toggle_period(), TimeValue::new(11, 59, 0));
        assert!(TimeValue::parse_iso("25:00").is_none());
    }
}
