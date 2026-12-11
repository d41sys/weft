//! Segmented keyboard-steppable [`TimeField`] and [`DateTimeField`] controls.

use std::fmt;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, row};

use crate::date_picker::{
    CalendarLabels, CalendarPopover, DateOrder, DatePickerModel, DateValue, Dated,
    date_from_numbers, date_segments, separator,
};
use crate::input_shell::{InputShell, InputSize};
use crate::segments::{Parse, Seg, SegmentedModel, Segments, getter, pasted_numbers};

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

impl Dated for DateTimeValue {
    fn date(self) -> DateValue {
        self.date
    }

    fn with_date(self, date: DateValue) -> DateTimeValue {
        DateTimeValue { date, ..self }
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

/// The time `nums` spell (hours and minutes, and seconds when there are three), on a 12-hour
/// clock when `pm` says which half of the day; `None` for a time that does not exist.
fn time_from_numbers(nums: &[u32], pm: Option<bool>) -> Option<TimeValue> {
    let (h, m, sec) = match *nums {
        [h, m] => (h, m, 0),
        [h, m, sec] => (h, m, sec),
        _ => return None,
    };
    let hour = match pm {
        Some(pm) if (1..=12).contains(&h) => h % 12 + if pm { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    (hour < 24 && m < 60 && sec < 60).then(|| TimeValue::new(hour as u8, m as u8, sec as u8))
}

/// Reads a whole time pasted into a field: `14:30`, `2:30 PM`, `14:30:15`.
fn paste_time() -> Parse<TimeValue> {
    Rc::new(|_, words| {
        let (nums, pm) = pasted_numbers(words)?;
        time_from_numbers(&nums, pm)
    })
}

/// Reads a whole date and time pasted into a field (`2026-03-20 14:00`,
/// `2026-03-20T14:00:00`), or a date alone, which keeps the time.
fn paste_date_time() -> Parse<DateTimeValue> {
    Rc::new(|now: DateTimeValue, words| {
        let (nums, pm) = pasted_numbers(words)?;
        let (date, time) = nums.split_at_checked(3)?;
        let date = date_from_numbers(date, DateOrder::Ymd)?;
        let time = if time.is_empty() {
            now.time
        } else {
            time_from_numbers(time, pm)?
        };
        Some(DateTimeValue { date, time })
    })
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
/// fill a segment and move on when it is complete (or at a `:` typed after them), Backspace
/// drops a digit, `a` and `p` set the period. Arrow Up/Down step a segment; Arrow Left/Right
/// move between segments, mirrored right to left. A whole time pasted (`14:30`, `2:30 PM`) is
/// taken at once, and every time is held between [`TimeField::bounds`].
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
        let mut segments = Segments::new(value);
        segments.parse = Some(paste_time());
        TimeField {
            key: key.into(),
            label: label.into(),
            segments,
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
        self.segments.bind(model, getter(get));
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

    /// The earliest and the latest time the field takes (`None`: no bound); a time typed,
    /// stepped or pasted past one is held to it.
    pub fn bounds(mut self, min: Option<TimeValue>, max: Option<TimeValue>) -> Self {
        self.segments.bounds = (min, max);
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.segments.disabled = on;
        self
    }

    /// Called with each new time: a step, an adjustment, a paste, or a segment typed in.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, TimeValue) + 'static) -> Self {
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
        let disabled = self.segments.disabled;
        let shell = InputShell::new()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .focused(!disabled && cx.focus_within(self.key.as_str()))
            .inner_focus(true)
            .disabled(disabled)
            .gap(2.0)
            .size(size)
            .pad_x(10.0, size.inset(cx.theme()).pad(1.0))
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
/// segments over two frames. Typing, stepping and Left/Right run across both, and a whole
/// date and time (or a date alone) can be pasted. Bound to a [`DatePickerModel`], the date
/// frame ends in a button that opens a [`CalendarMonth`](crate::CalendarMonth) with its months
/// and years levels, as a [`DatePicker`](crate::DatePicker) does: a day picked there keeps the
/// time.
pub struct DateTimeField<S> {
    key: Key,
    label: String,
    segments: Segments<S, DateTimeValue>,
    hour_cycle: HourCycle,
    picker: Option<(DatePickerModel<DateTimeValue>, PickerGet<S>)>,
    labels: CalendarLabels,
    today: Option<DateValue>,
}

/// Where a [`DateTimeField`] keeps its model.
type PickerGet<S> = fn(&mut S) -> &mut DatePickerModel<DateTimeValue>;

impl<S: 'static> DateTimeField<S> {
    /// Creates a date-time field displaying `value`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: DateTimeValue,
    ) -> DateTimeField<S> {
        let mut segments = Segments::new(value);
        segments.parse = Some(paste_date_time());
        DateTimeField {
            key: key.into(),
            label: label.into(),
            segments,
            hour_cycle: HourCycle::H24,
            picker: None,
            labels: CalendarLabels::default(),
            today: None,
        }
    }

    /// Shows `model` and keeps it: the value, what is typed, and the calendar the date frame
    /// opens. [`DateTimeField::on_change`] still hears every new value.
    pub fn bind(mut self, model: &DatePickerModel<DateTimeValue>, get: PickerGet<S>) -> Self {
        self.segments.value = model.value();
        self.picker = Some((*model, get));
        self
    }

    /// Sets 12-hour or 24-hour clock format.
    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.hour_cycle = cycle;
        self
    }

    /// The earliest and the latest value the field takes (`None`: no bound); a value typed,
    /// stepped, pasted or picked past one is held to it, and the calendar dims the days past
    /// them.
    pub fn bounds(mut self, min: Option<DateTimeValue>, max: Option<DateTimeValue>) -> Self {
        self.segments.bounds = (min, max);
        self
    }

    /// The month and weekday names and button names of its calendar;
    /// [`CalendarLabels::calendar`] names the button that opens it.
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
        self
    }

    /// Marks `today` on the calendar.
    pub fn today(mut self, date: DateValue) -> Self {
        self.today = Some(date);
        self
    }

    /// Called with each new value: a step, an adjustment, a paste, a segment typed in, or a
    /// day picked.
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
        let mut segments = self.segments;
        let v = segments.value;
        let key = self.key.as_str();
        let date_key = format!("{key}:date");
        let time_key = format!("{key}:time");
        let size = InputSize::Medium;
        let (lo, hi) = segments.bounds;
        let popover = self.picker.as_ref().map(|(model, get)| {
            let get = getter(*get);
            CalendarPopover {
                key,
                anchor: date_key.clone(),
                model,
                get: Some(get),
                labels: &self.labels,
                today: self.today,
                bounds: (lo.map(|x| x.date), hi.map(|x| x.date)),
                size,
                disabled: segments.disabled,
                on_change: segments.on_change.clone(),
            }
        });
        if let (Some((model, _)), Some(p)) = (&self.picker, &popover) {
            let get = p.get.clone().expect("a bound field has its model");
            segments.bind(model.field(), getter(move |s| get(s).field_mut()));
            segments.on_change = p.follow();
        }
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
        let mut pills = segments.pills(cx, segs, size);
        let time_pills = pills.split_off(3);

        let mut date = InputShell::new()
            .focused(cx.focus_within(&date_key))
            .inner_focus(true)
            .gap(2.0)
            .size(size)
            .pad_x(10.0, size.inset(t).pad(1.0));
        if popover.is_none() {
            date = date.leading_icon(Builtin::CalendarClock);
        }
        for (i, pill) in pills.into_iter().enumerate() {
            if i > 0 {
                date = date.child(separator(t, "-"));
            }
            date = date.child(pill);
        }
        let mut ov = None;
        if let Some(p) = &popover {
            let (button, o) = p.build(cx);
            date = date.trailing(button);
            ov = o;
        }
        let mut date = date.build(cx).key(date_key.as_str());
        if let Some(p) = &popover {
            date = p.field_keys(date);
        }
        let time = InputShell::new()
            .key(time_key.clone())
            .role(Role::Group)
            .label("Time")
            .focused(cx.focus_within(&time_key))
            .inner_focus(true)
            .gap(2.0)
            .size(size)
            .pad_x(10.0, size.inset(t).pad(1.0))
            .leading_icon(Builtin::Clock);

        let field = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .shrink(0.0)
            .child(date)
            .child(
                time_shell(cx, time, time_pills, self.hour_cycle)
                    .build(cx)
                    .shrink(0.0),
            );
        match ov {
            Some(ov) => field.child(ov),
            None => field,
        }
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

    #[test]
    fn a_pasted_time_reads_a_12_hour_period_and_refuses_what_is_no_time() {
        let read = |text: &str| {
            let (nums, pm) = crate::segments::pasted_numbers(text)?;
            time_from_numbers(&nums, pm)
        };
        assert_eq!(read("14:30"), Some(TimeValue::new(14, 30, 0)));
        assert_eq!(read("2:30 PM"), Some(TimeValue::new(14, 30, 0)));
        assert_eq!(read("12:05am"), Some(TimeValue::new(0, 5, 0)));
        assert_eq!(read("09:15:45"), Some(TimeValue::new(9, 15, 45)));
        assert_eq!(read("13:00 PM"), None);
        assert_eq!(read("24:00"), None);
        assert_eq!(read("9"), None);
    }
}
