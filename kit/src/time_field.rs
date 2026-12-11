//! Segmented keyboard-steppable [`TimeField`] and [`DateTimeField`] controls.

use std::fmt;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, row};

use crate::date_picker::{
    CalendarLabels, CalendarPopover, DATE_SEPARATOR, DateOrder, DatePickerModel, DateValue, Dated,
    date_from_numbers, date_segments, separator,
};
use crate::input_shell::{InputShell, InputSize};
use crate::look::Inset;
use crate::segments::{
    Parse, Seg, SegmentedModel, Segments, fit_between, getter, out_of, pasted_numbers,
};

/// The words of the two halves of a 12-hour day, morning first, from the app; `None` is a
/// 24-hour clock.
type Period = Option<[String; 2]>;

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

/// What tools call the segments and the group of a time field, all from the app; the kit has
/// none of its own. The words a 12-hour clock shows come with it
/// ([`TimeField::twelve_hour`], [`DateTimeField::twelve_hour`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimeLabels {
    /// The hour segment, for tools.
    pub hour: String,
    /// The minute segment, for tools.
    pub minute: String,
    /// The second segment, for tools.
    pub second: String,
    /// The segment of the half of the day, for tools.
    pub period: String,
    /// The time frame of a [`DateTimeField`], for tools.
    pub time: String,
}

impl TimeLabels {
    /// Names the segments for tools.
    pub fn segment_names(
        mut self,
        hour: impl Into<String>,
        minute: impl Into<String>,
        second: impl Into<String>,
        period: impl Into<String>,
    ) -> Self {
        self.hour = hour.into();
        self.minute = minute.into();
        self.second = second.into();
        self.period = period.into();
        self
    }

    /// Names the time frame of a [`DateTimeField`] for tools.
    pub fn time(mut self, words: impl Into<String>) -> Self {
        self.time = words.into();
        self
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

/// Reads a whole time pasted into a field: `14:30`, `2:30 PM`, `14:30:15`, or with the field's
/// own words for the half of the day.
fn paste_time(period: Period) -> Parse<TimeValue> {
    Rc::new(move |_, words| {
        let pasted = pasted_numbers(words)?;
        time_from_numbers(&pasted.nums, pasted.period(period.as_ref()))
    })
}

/// Reads a whole date and time pasted into a field of `order` (`2026-03-20 14:00`,
/// `2026-03-20T14:00:00`), a date alone, which keeps the time, or a time alone, which keeps the
/// date. Text that starts as a clock (`10:11:12`) is a time.
fn paste_date_time(order: DateOrder, period: Period) -> Parse<DateTimeValue> {
    Rc::new(move |now: DateTimeValue, words| {
        let pasted = pasted_numbers(words)?;
        let (nums, pm) = (&pasted.nums, pasted.period(period.as_ref()));
        if pasted.clock {
            let time = time_from_numbers(nums, pm)?;
            return Some(DateTimeValue { time, ..now });
        }
        if let Some((date, time)) = nums.split_at_checked(3)
            && let Some(date) = date_from_numbers(date, order)
        {
            let time = if time.is_empty() {
                now.time
            } else {
                time_from_numbers(time, pm)?
            };
            return Some(DateTimeValue { date, time });
        }
        let time = time_from_numbers(nums, pm)?;
        Some(DateTimeValue { time, ..now })
    })
}

/// The hour, minute, optional second and (12-hour) period segments of a field whose value `V`
/// holds a time (`get`/`put`), keyed `{prefix}:hh`, `:mm`, `:ss` and `:ampm`, named by
/// `labels`.
fn time_segments<V: Copy + 'static>(
    v: TimeValue,
    prefix: &str,
    (period, seconds): (&Period, bool),
    labels: &TimeLabels,
    get: fn(V) -> TimeValue,
    put: fn(V, TimeValue) -> V,
) -> Vec<Seg<V>> {
    let number = move |key: &str,
                       name: &String,
                       now: u32,
                       (min, max): (u32, u32),
                       set: Rc<dyn Fn(V, u32) -> V>,
                       step: fn(TimeValue, i32) -> TimeValue| Seg {
        key: format!("{prefix}:{key}"),
        name: name.clone(),
        width: 2,
        shown: format!("{now:02}"),
        now,
        min,
        max,
        cap: max,
        held: false,
        set,
        step: Rc::new(move |x: V, d| put(x, step(get(x), d))),
        letter: None,
    };
    let at =
        move |x: V, h: u32, m: u32, sec: u32| put(x, TimeValue::new(h as u8, m as u8, sec as u8));
    // A 12-hour clock shows 1..=12 and keeps the period when the hour is set.
    let h12 = period.is_some();
    let (hour, range) = match (h12, u32::from(v.hour) % 12) {
        (false, _) => (u32::from(v.hour), (0, 23)),
        (true, 0) => (12, (1, 12)),
        (true, h) => (h, (1, 12)),
    };
    let mut segs = vec![number(
        "hh",
        &labels.hour,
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
        &labels.minute,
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
            &labels.second,
            u32::from(v.second),
            (0, 59),
            Rc::new(move |x: V, n| {
                let t = get(x);
                at(x, u32::from(t.hour), u32::from(t.minute), n)
            }),
            TimeValue::step_second,
        ));
    }
    if let Some([am, pm]) = period {
        // The first letter of each half's word sets it, and `a` and `p` always do; when the two
        // words start alike, their letter flips it.
        let first = |w: &str| {
            w.chars()
                .next()
                .map(|c| c.to_lowercase().collect::<String>())
        };
        let (am_key, pm_key) = (first(am), first(pm));
        let alike = am_key == pm_key;
        segs.push(Seg {
            key: format!("{prefix}:ampm"),
            name: labels.period.clone(),
            width: 0,
            shown: if v.hour < 12 { am } else { pm }.clone(),
            now: 0,
            min: 0,
            max: 0,
            cap: 0,
            held: false,
            set: Rc::new(|x: V, _| x),
            step: Rc::new(move |x: V, _| put(x, get(x).toggle_period())),
            letter: Some(Rc::new(move |x: V, ch: char| {
                let t = get(x);
                let typed: String = ch.to_lowercase().collect();
                if alike && am_key.as_deref() == Some(typed.as_str()) {
                    return Some(put(x, t.toggle_period()));
                }
                let pm = if am_key.as_deref() == Some(typed.as_str()) || typed == "a" {
                    false
                } else if pm_key.as_deref() == Some(typed.as_str()) || typed == "p" {
                    true
                } else {
                    return None;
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
    twelve: bool,
) -> InputShell<S> {
    let t = cx.theme();
    let numbers = pills.len() - usize::from(twelve);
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
/// drops a digit, and on a 12-hour clock ([`TimeField::twelve_hour`]) the first letters of its
/// words (and `a` and `p`) set the half of the day. Arrow Up/Down step a segment; Arrow Left/Right move between
/// segments, mirrored right to left. A whole time pasted (`14:30`, `2:30 PM`) is taken at once.
/// A time typed or pasted past [`TimeField::bounds`] is kept and shown invalid; a step is held
/// to them.
pub struct TimeField<S> {
    key: Key,
    label: String,
    segments: Segments<S, TimeValue>,
    period: Period,
    show_seconds: bool,
    bounds: (Option<TimeValue>, Option<TimeValue>),
    labels: TimeLabels,
}

impl<S: 'static> TimeField<S> {
    /// Creates a time field displaying `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: TimeValue) -> TimeField<S> {
        TimeField {
            key: key.into(),
            label: label.into(),
            segments: Segments::new(value),
            period: None,
            show_seconds: false,
            bounds: (None, None),
            labels: TimeLabels::default(),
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

    /// A 12-hour clock (24-hour without), its halves of the day shown as `am` and `pm`: the
    /// period segment shows them, their first letters set them, and a pasted time may end
    /// with them.
    pub fn twelve_hour(mut self, am: impl Into<String>, pm: impl Into<String>) -> Self {
        self.period = Some([am.into(), pm.into()]);
        self
    }

    /// Shows or hides the seconds segment.
    pub fn show_seconds(mut self, on: bool) -> Self {
        self.show_seconds = on;
        self
    }

    /// The names of the segments, for tools.
    pub fn labels(mut self, labels: &TimeLabels) -> Self {
        self.labels = labels.clone();
        self
    }

    /// The earliest and the latest time the field takes (`None`: no bound). A time typed or
    /// pasted past one is kept and shown invalid; a step is held to it.
    pub fn bounds(mut self, min: Option<TimeValue>, max: Option<TimeValue>) -> Self {
        self.bounds = (min, max);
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
        let mut segments = self.segments;
        segments.fit = fit_between(self.bounds);
        segments.parse = Some(paste_time(self.period.clone()));
        let twelve = self.period.is_some();
        let segs = time_segments(
            segments.value,
            self.key.as_str(),
            (&self.period, self.show_seconds),
            &self.labels,
            |v| v,
            |_, t| t,
        );
        let size = InputSize::Medium;
        let disabled = segments.disabled;
        let shell = InputShell::new()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .focused(!disabled && cx.focus_within(self.key.as_str()))
            .inner_focus(true)
            .invalid(out_of(segments.value, self.bounds))
            .disabled(disabled)
            .gap(2.0)
            .size(size)
            .pad_x(
                Inset::of(cx.theme()).pad(1.0),
                Inset::of(cx.theme()).pad(1.0),
            )
            .leading_icon(Builtin::Clock);
        let (pills, group) = segments.pills(cx, segs, size);
        group
            .on(time_shell(cx, shell, pills, twelve).build(cx))
            .shrink(0.0)
            .align_self(Align::Start)
    }
}

/// Combined segmented date and time field (`YYYY/MM/DD  HH:MM`): one value, one row of
/// segments over two frames. Typing, stepping and Left/Right run across both, and a whole
/// date and time, a date alone or a time alone can be pasted. Bound to a [`DatePickerModel`],
/// the date frame ends in a button that opens a [`CalendarMonth`](crate::CalendarMonth) with
/// its months and years levels, as a [`DatePicker`](crate::DatePicker) does: a day picked
/// there keeps the time, held to the bounds.
pub struct DateTimeField<S> {
    key: Key,
    label: String,
    segments: Segments<S, DateTimeValue>,
    period: Period,
    order: DateOrder,
    bounds: (Option<DateTimeValue>, Option<DateTimeValue>),
    picker: Option<(DatePickerModel<DateTimeValue>, PickerGet<S>)>,
    labels: CalendarLabels,
    time_labels: TimeLabels,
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
        DateTimeField {
            key: key.into(),
            label: label.into(),
            segments: Segments::new(value),
            period: None,
            order: DateOrder::Ymd,
            bounds: (None, None),
            picker: None,
            labels: CalendarLabels::default(),
            time_labels: TimeLabels::default(),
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

    /// A 12-hour clock (24-hour without), its halves of the day shown as `am` and `pm`; see
    /// [`TimeField::twelve_hour`].
    pub fn twelve_hour(mut self, am: impl Into<String>, pm: impl Into<String>) -> Self {
        self.period = Some([am.into(), pm.into()]);
        self
    }

    /// Sets the order of the date's segments (`Ymd`, `Mdy`, or `Dmy`), which a pasted date is
    /// read in too.
    pub fn order(mut self, order: DateOrder) -> Self {
        self.order = order;
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.segments.disabled = on;
        self
    }

    /// The earliest and the latest value the field takes (`None`: no bound). A value typed or
    /// pasted past one is kept and shown invalid; a step or a day picked is held to it, and the
    /// calendar dims the days past them.
    pub fn bounds(mut self, min: Option<DateTimeValue>, max: Option<DateTimeValue>) -> Self {
        self.bounds = (min, max);
        self
    }

    /// The month and weekday names and button names of its calendar, and the names of the
    /// date's segments; [`CalendarLabels::calendar`] names the button that opens it (the field's
    /// label when empty).
    pub fn labels(mut self, labels: &CalendarLabels) -> Self {
        self.labels = labels.clone();
        self
    }

    /// The names of the time's segments and frame, for tools.
    pub fn time_labels(mut self, labels: &TimeLabels) -> Self {
        self.time_labels = labels.clone();
        self
    }

    /// Marks `today` on the calendar.
    pub fn today(mut self, date: DateValue) -> Self {
        self.today = Some(date);
        self
    }

    /// Called with each new value: a step, an adjustment, a paste, a segment typed in, or a
    /// day picked.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateTimeValue) + 'static) -> Self {
        self.segments.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the combined date-time field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let mut segments = self.segments;
        let v = segments.value;
        let disabled = segments.disabled;
        let key = self.key.as_str();
        let date_key = format!("{key}:date");
        let time_key = format!("{key}:time");
        let size = InputSize::Medium;
        segments.parse = Some(paste_date_time(self.order, self.period.clone()));
        segments.fit = fit_between(self.bounds);
        let invalid = out_of(v, self.bounds);
        let popover = self.picker.as_ref().map(|(model, get)| CalendarPopover {
            key,
            anchor: date_key.clone(),
            label: &self.label,
            model,
            get: Some(getter(*get)),
            labels: &self.labels,
            today: self.today,
            bounds: self.bounds,
            size,
            disabled,
            on_change: segments.on_change.clone(),
        });
        if let (Some((model, _)), Some(p)) = (&self.picker, &popover) {
            let get = p.get.clone().expect("a bound field has its model");
            segments.bind(model.field(), getter(move |s| get(s).field_mut()));
            segments.on_change = p.follow();
        }
        let mut segs = date_segments(
            v.date,
            self.order,
            ["yyyy", "mo", "dd"].map(|s| format!("{key}:{s}")),
            &self.labels.segments,
            |x: DateTimeValue| x.date,
            |x, date| DateTimeValue { date, ..x },
        );
        segs.extend(time_segments(
            v.time,
            &time_key,
            (&self.period, false),
            &self.time_labels,
            |x: DateTimeValue| x.time,
            |x, time| DateTimeValue { time, ..x },
        ));
        let (mut pills, group) = segments.pills(cx, segs, size);
        let time_pills = pills.split_off(3);

        let open = popover.as_ref().is_some_and(|p| p.model.is_open());
        let mut date = InputShell::new()
            .key(date_key.clone())
            .focused(!disabled && (open || cx.focus_within(&date_key)))
            .inner_focus(true)
            .invalid(invalid)
            .disabled(disabled)
            .gap(2.0)
            .size(size)
            .pad_x(Inset::of(t).pad(1.0), Inset::of(t).pad(1.0));
        if popover.is_none() {
            date = date.leading_icon(Builtin::CalendarClock);
        }
        for (i, pill) in pills.into_iter().enumerate() {
            if i > 0 {
                date = date.child(separator(t, DATE_SEPARATOR));
            }
            date = date.child(pill);
        }
        let mut ov = None;
        if let Some(p) = &popover {
            let (button, o) = p.build(cx);
            date = date.trailing(button);
            ov = o;
        }
        let date = date.build(cx).invalid(invalid);
        let time = InputShell::new()
            .key(time_key.clone())
            .role(Role::Group)
            .label(self.time_labels.time.clone())
            .focused(!disabled && cx.focus_within(&time_key))
            .inner_focus(true)
            .invalid(invalid)
            .disabled(disabled)
            .gap(2.0)
            .size(size)
            .pad_x(Inset::of(t).pad(1.0), Inset::of(t).pad(1.0))
            .leading_icon(Builtin::Clock);

        // Alt+Down opens the calendar from any segment, the time's too.
        let mut fields = row()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(date)
            .child(
                time_shell(cx, time, time_pills, self.period.is_some())
                    .build(cx)
                    .shrink(0.0),
            );
        if let Some(p) = &popover {
            fields = p.field_keys(fields);
        }
        let field = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align_self(Align::Start)
            .shrink(0.0)
            .child(fields);
        let field = group.on(field);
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
            let pasted = crate::segments::pasted_numbers(text)?;
            let words = ["午前".to_string(), "午後".to_string()];
            time_from_numbers(&pasted.nums, pasted.period(Some(&words)))
        };
        assert_eq!(read("14:30"), Some(TimeValue::new(14, 30, 0)));
        assert_eq!(read("2:30 PM"), Some(TimeValue::new(14, 30, 0)));
        assert_eq!(read("12:05am"), Some(TimeValue::new(0, 5, 0)));
        assert_eq!(read("09:15:45"), Some(TimeValue::new(9, 15, 45)));
        assert_eq!(read("2:30 午後"), Some(TimeValue::new(14, 30, 0)));
        assert_eq!(read("2:30 Europe/Paris"), Some(TimeValue::new(2, 30, 0)));
        assert_eq!(read("13:00 PM"), None);
        assert_eq!(read("24:00"), None);
        assert_eq!(read("9"), None);
    }
}
