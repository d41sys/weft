//! Segmented keyboard-steppable [`TimeField`] and [`DateTimeField`] controls.

use std::fmt;
use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, Key, KeyEvent, Role, icon, row, text};

use crate::date_picker::DateValue;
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
    on_step: Option<Handler<S, i32>>,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mut seg = row()
        .key(key)
        .role(Role::Button)
        .pressed_scale(crate::look::PRESS_SCALE)
        .label(label.to_string())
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
    pressable(t, seg, false)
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
        let (h_disp, period) = match self.hour_cycle {
            HourCycle::H24 => (format!("{:02}", v.hour), None),
            HourCycle::H12 => {
                let h12 = match v.hour % 12 {
                    0 => 12,
                    n => n,
                };
                (
                    format!("{h12:02}"),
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
                as Rc<dyn Fn(&mut S, &mut weft::Act, i32)>
        });
        let min_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| cb(s, a, v.step_minute(d)))
                as Rc<dyn Fn(&mut S, &mut weft::Act, i32)>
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
                hour_cb,
            ))
            .child(colon())
            .child(segment(
                cx,
                format!("{}:mm", self.key),
                "Minute",
                format!("{:02}", v.minute),
                min_cb,
            ));

        if self.show_seconds {
            let sec_cb = self.on_change.as_ref().map(|cb| {
                let cb = Rc::clone(cb);
                Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| cb(s, a, v.step_second(d)))
                    as Rc<dyn Fn(&mut S, &mut weft::Act, i32)>
            });
            out = out.child(colon()).child(segment(
                cx,
                format!("{}:ss", self.key),
                "Second",
                format!("{:02}", v.second),
                sec_cb,
            ));
        }

        if let Some(p) = period {
            let per_cb = self.on_change.as_ref().map(|cb| {
                let cb = Rc::clone(cb);
                Rc::new(move |s: &mut S, a: &mut weft::Act, _: i32| cb(s, a, v.toggle_period()))
                    as Rc<dyn Fn(&mut S, &mut weft::Act, i32)>
            });
            out = out.child(segment(
                cx,
                format!("{}:ampm", self.key),
                "Period",
                p.to_string(),
                per_cb,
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

        let year_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| {
                let nd = DateValue::new(v.date.year + d, v.date.month, v.date.day);
                cb(s, a, DateTimeValue::new(nd, v.time));
            }) as Rc<dyn Fn(&mut S, &mut weft::Act, i32)>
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
            }) as Rc<dyn Fn(&mut S, &mut weft::Act, i32)>
        });
        let day_cb = self.on_change.as_ref().map(|cb| {
            let cb = Rc::clone(cb);
            Rc::new(move |s: &mut S, a: &mut weft::Act, d: i32| {
                cb(s, a, DateTimeValue::new(v.date.add_days(d), v.time));
            }) as Rc<dyn Fn(&mut S, &mut weft::Act, i32)>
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
                        year_cb,
                    ))
                    .child(dash())
                    .child(segment(
                        cx,
                        format!("{}:mo", self.key),
                        "Month",
                        format!("{:02}", v.date.month),
                        month_cb,
                    ))
                    .child(dash())
                    .child(segment(
                        cx,
                        format!("{}:dd", self.key),
                        "Day",
                        format!("{:02}", v.date.day),
                        day_cb,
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
