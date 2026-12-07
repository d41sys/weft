//! Segmented keyboard-steppable [`TimeField`] and [`DateTimeField`] controls.

use std::fmt;
use std::rc::Rc;

use weft::{Adjust, Align, Builtin, Cx, El, Key, KeyEvent, Role, icon, row, text};

use crate::date_picker::{DateValue, days_in_month};
use crate::look::{Handler, held, hover, pressable, quick};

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

fn segment<S: 'static>(
    cx: &Cx,
    key: String,
    label: &str,
    display: String,
    range: Option<(f64, f64, f64)>,
    on_step: Option<Handler<S, i32>>,
    on_adjust: Option<Handler<S, Adjust>>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let role = if range.is_some() {
        Role::Slider
    } else {
        Role::Button
    };
    let mut seg = row()
        .key(key)
        .role(role)
        .pressed_scale(crate::look::PRESS_SCALE)
        .label(label.to_string())
        .value_text(display.clone())
        .h(24.0)
        .pad_xy(6.0, 0.0)
        .radius(t.radii.small)
        .hover_fill(hover(t))
        .pressed_fill(held(t))
        .animate(quick(t))
        .center()
        .child(
            text(display)
                .font_size(crate::look::input_font_size(t))
                .weight(t.text.weight.medium)
                .color(c.text_strong),
        );
    if let Some((now, min, max)) = range {
        seg = seg.range(now, min, max, 1.0);
    }
    if let Some(cb) = on_step {
        let click_cb = Rc::clone(&cb);
        seg = seg
            .on_press_with(move |s, a| click_cb(s, a, 1))
            .on_key_with(move |s, a, ev: &KeyEvent| match ev.key.as_str() {
                "ArrowUp" => {
                    cb(s, a, 1);
                    true
                }
                "ArrowDown" => {
                    cb(s, a, -1);
                    true
                }
                "PageUp" => {
                    cb(s, a, 5);
                    true
                }
                "PageDown" => {
                    cb(s, a, -5);
                    true
                }
                _ => false,
            });
    }
    if let Some(adj) = on_adjust {
        seg = seg.on_adjust_with(move |s, a, adjust| adj(s, a, adjust));
    }
    pressable(t, seg, false)
}

fn adjust_hour(v: TimeValue, cycle: HourCycle, adjust: Adjust) -> Option<TimeValue> {
    match adjust {
        Adjust::Increment => Some(v.step_hour(1)),
        Adjust::Decrement => Some(v.step_hour(-1)),
        Adjust::Set(raw) if raw.is_finite() => {
            let h = match cycle {
                HourCycle::H24 => raw.round().clamp(0.0, 23.0) as u8,
                HourCycle::H12 => {
                    let h12 = raw.round().clamp(1.0, 12.0) as u8;
                    if v.hour < 12 {
                        h12 % 12
                    } else {
                        12 + (h12 % 12)
                    }
                }
            };
            Some(TimeValue::new(h, v.minute, v.second))
        }
        Adjust::Set(_) => None,
    }
}

fn adjust_minute(v: TimeValue, adjust: Adjust) -> Option<TimeValue> {
    match adjust {
        Adjust::Increment => Some(v.step_minute(1)),
        Adjust::Decrement => Some(v.step_minute(-1)),
        Adjust::Set(raw) if raw.is_finite() => Some(TimeValue::new(
            v.hour,
            raw.round().clamp(0.0, 59.0) as u8,
            v.second,
        )),
        Adjust::Set(_) => None,
    }
}

fn adjust_second(v: TimeValue, adjust: Adjust) -> Option<TimeValue> {
    match adjust {
        Adjust::Increment => Some(v.step_second(1)),
        Adjust::Decrement => Some(v.step_second(-1)),
        Adjust::Set(raw) if raw.is_finite() => Some(TimeValue::new(
            v.hour,
            v.minute,
            raw.round().clamp(0.0, 59.0) as u8,
        )),
        Adjust::Set(_) => None,
    }
}

/// Segmented keyboard-steppable wall-clock time input (`HH:MM`, optional `:SS` and 12h AM/PM).
pub struct TimeField<S> {
    key: Key,
    label: String,
    value: TimeValue,
    hour_cycle: HourCycle,
    show_seconds: bool,
    on_change: Option<Handler<S, TimeValue>>,
}

impl<S: 'static> TimeField<S> {
    /// Creates a time field displaying `value`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, value: TimeValue) -> TimeField<S> {
        TimeField {
            key: key.into(),
            label: label.into(),
            value,
            hour_cycle: HourCycle::H24,
            show_seconds: false,
            on_change: None,
        }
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

    /// Called whenever any time segment changes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act, TimeValue) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the segmented time field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let v = self.value;
        let cycle = self.hour_cycle;
        let (h_disp, h_range, period) = match cycle {
            HourCycle::H24 => (
                format!("{:02}", v.hour),
                (f64::from(v.hour), 0.0, 23.0),
                None,
            ),
            HourCycle::H12 => {
                let h12 = match v.hour % 12 {
                    0 => 12,
                    n => n,
                };
                (
                    format!("{h12:02}"),
                    (f64::from(h12), 1.0, 12.0),
                    Some(if v.hour < 12 { "AM" } else { "PM" }),
                )
            }
        };

        let colon = || {
            text(":")
                .font_size(crate::look::input_font_size(t))
                .color(c.text_muted)
        };

        let hour_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| cb(s, a, v.step_hour(d)))
                as Handler<S, i32>
        });
        let hour_adj = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, adj: Adjust| {
                if let Some(next) = adjust_hour(v, cycle, adj) {
                    cb(s, a, next);
                }
            }) as Handler<S, Adjust>
        });
        let min_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| cb(s, a, v.step_minute(d)))
                as Handler<S, i32>
        });
        let min_adj = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, adj: Adjust| {
                if let Some(next) = adjust_minute(v, adj) {
                    cb(s, a, next);
                }
            }) as Handler<S, Adjust>
        });

        let mut out = row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .h(36.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 5.0,
                bottom: 0.0,
                left: 10.0,
            })
            .gap(2.0)
            .align(Align::Center)
            .radius(t.radii.medium)
            .fill(c.raised)
            .border(1.0, c.line)
            .hover_border(c.line_strong)
            .animate(quick(t))
            .shrink(0.0)
            .child(icon(Builtin::Clock).size(14.0).color(c.text_muted).el())
            .child(segment(
                cx,
                format!("{}:hh", self.key),
                "Hour",
                h_disp,
                Some(h_range),
                hour_cb,
                hour_adj,
            ))
            .child(colon())
            .child(segment(
                cx,
                format!("{}:mm", self.key),
                "Minute",
                format!("{:02}", v.minute),
                Some((f64::from(v.minute), 0.0, 59.0)),
                min_cb,
                min_adj,
            ));

        if self.show_seconds {
            let sec_cb = self.on_change.as_ref().map(|cb| {
                let cb = Rc::clone(cb);
                Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| cb(s, a, v.step_second(d)))
                    as Handler<S, i32>
            });
            let sec_adj = self.on_change.as_ref().map(|cb| {
                let cb = Rc::clone(cb);
                Rc::new(move |s: &mut S, a: &mut weft::Act, adj: Adjust| {
                    if let Some(next) = adjust_second(v, adj) {
                        cb(s, a, next);
                    }
                }) as Handler<S, Adjust>
            });
            out = out.child(colon()).child(segment(
                cx,
                format!("{}:ss", self.key),
                "Second",
                format!("{:02}", v.second),
                Some((f64::from(v.second), 0.0, 59.0)),
                sec_cb,
                sec_adj,
            ));
        }

        if let Some(p) = period {
            let per_cb = self.on_change.as_ref().map(|cb| {
                let cb = Rc::clone(cb);
                Rc::new(move |s: &mut S, a: &mut weft::Act, _: i32| cb(s, a, v.toggle_period()))
                    as Handler<S, i32>
            });
            out = out.child(segment(
                cx,
                format!("{}:ampm", self.key),
                "Period",
                p.to_string(),
                None,
                per_cb,
                None,
            ));
        }
        out
    }
}

/// Combined segmented date & time field (`YYYY-MM-DD  HH:MM`) with keyboard stepping per segment.
pub struct DateTimeField<S> {
    key: Key,
    label: String,
    value: DateTimeValue,
    hour_cycle: HourCycle,
    on_change: Option<Handler<S, DateTimeValue>>,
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
            value,
            hour_cycle: HourCycle::H24,
            on_change: None,
        }
    }

    /// Sets 12-hour or 24-hour clock format.
    pub fn hour_cycle(mut self, cycle: HourCycle) -> Self {
        self.hour_cycle = cycle;
        self
    }

    /// Called whenever any date or time segment changes.
    pub fn on_change(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, DateTimeValue) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the combined date-time field element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let v = self.value;
        let dash = || {
            text("-")
                .font_size(crate::look::input_font_size(t))
                .color(c.text_muted)
        };

        let max_day = f64::from(days_in_month(v.date.year, v.date.month));
        let year_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| {
                let nd = DateValue::new((v.date.year + d).clamp(1, 9999), v.date.month, v.date.day);
                cb(s, a, DateTimeValue::new(nd, v.time));
            }) as Handler<S, i32>
        });
        let year_adj = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, adj: Adjust| {
                let next_y = match adj {
                    Adjust::Increment => (v.date.year + 1).clamp(1, 9999),
                    Adjust::Decrement => (v.date.year - 1).clamp(1, 9999),
                    Adjust::Set(raw) if raw.is_finite() => raw.round().clamp(1.0, 9999.0) as i32,
                    Adjust::Set(_) => return,
                };
                let nd = DateValue::new(next_y, v.date.month, v.date.day);
                cb(s, a, DateTimeValue::new(nd, v.time));
            }) as Handler<S, Adjust>
        });
        let month_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| {
                let nd = if d >= 0 {
                    v.date.next_month()
                } else {
                    v.date.prev_month()
                };
                cb(s, a, DateTimeValue::new(nd, v.time));
            }) as Handler<S, i32>
        });
        let month_adj = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, adj: Adjust| {
                let nd = match adj {
                    Adjust::Increment => v.date.next_month(),
                    Adjust::Decrement => v.date.prev_month(),
                    Adjust::Set(raw) if raw.is_finite() => {
                        DateValue::new(v.date.year, raw.round().clamp(1.0, 12.0) as u8, v.date.day)
                    }
                    Adjust::Set(_) => return,
                };
                cb(s, a, DateTimeValue::new(nd, v.time));
            }) as Handler<S, Adjust>
        });
        let day_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| {
                cb(s, a, DateTimeValue::new(v.date.add_days(d), v.time));
            }) as Handler<S, i32>
        });
        let day_adj = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, adj: Adjust| {
                let nd = match adj {
                    Adjust::Increment => v.date.add_days(1),
                    Adjust::Decrement => v.date.add_days(-1),
                    Adjust::Set(raw) if raw.is_finite() => DateValue::new(
                        v.date.year,
                        v.date.month,
                        raw.round().clamp(1.0, max_day) as u8,
                    ),
                    Adjust::Set(_) => return,
                };
                cb(s, a, DateTimeValue::new(nd, v.time));
            }) as Handler<S, Adjust>
        });

        let mut tf = TimeField::new(format!("{}:time", self.key), "Time", v.time)
            .hour_cycle(self.hour_cycle);
        if let Some(cb) = self.on_change {
            tf = tf.on_change(move |s, a, nt| cb(s, a, DateTimeValue::new(v.date, nt)));
        }

        row()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .shrink(0.0)
            .child(
                row()
                    .h(36.0)
                    .pad_edges(weft::Edges {
                        top: 0.0,
                        right: 5.0,
                        bottom: 0.0,
                        left: 10.0,
                    })
                    .gap(2.0)
                    .align(Align::Center)
                    .radius(t.radii.medium)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .hover_border(c.line_strong)
                    .animate(quick(t))
                    .child(
                        icon(Builtin::CalendarClock)
                            .size(14.0)
                            .color(c.text_muted)
                            .el(),
                    )
                    .child(segment(
                        cx,
                        format!("{}:yyyy", self.key),
                        "Year",
                        format!("{:04}", v.date.year),
                        Some((f64::from(v.date.year), 1.0, 9999.0)),
                        year_cb,
                        year_adj,
                    ))
                    .child(dash())
                    .child(segment(
                        cx,
                        format!("{}:mo", self.key),
                        "Month",
                        format!("{:02}", v.date.month),
                        Some((f64::from(v.date.month), 1.0, 12.0)),
                        month_cb,
                        month_adj,
                    ))
                    .child(dash())
                    .child(segment(
                        cx,
                        format!("{}:dd", self.key),
                        "Day",
                        format!("{:02}", v.date.day),
                        Some((f64::from(v.date.day), 1.0, max_day)),
                        day_cb,
                        day_adj,
                    )),
            )
            .child(tf.build(cx))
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
