//! Gregorian calendar math, [`DateValue`], inline [`CalendarMonth`], and popover [`DatePicker`].

use std::fmt;
use std::rc::Rc;

use weft::{
    Align, Builtin, Cross, Cx, El, Key, Placement, Role, Side, col, el, icon, overlay, row, text,
};

use crate::look::{
    Handler, held, hover, popover_enter, popover_exit, popover_shadows, pressable, quick,
};

/// A calendar date (`year`, `month` in `1..=12`, `day` in `1..=31`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateValue {
    /// Four-digit Gregorian year.
    pub year: i32,
    /// Month (`1..=12`).
    pub month: u8,
    /// Day of month (`1..=days_in_month(year, month)`).
    pub day: u8,
}

impl DateValue {
    /// Creates a validated date, clamping `month` and `day` into range.
    pub fn new(year: i32, month: u8, day: u8) -> DateValue {
        let month = month.clamp(1, 12);
        let max_d = days_in_month(year, month);
        DateValue {
            year,
            month,
            day: day.clamp(1, max_d),
        }
    }

    /// Parses an ISO-8601 `YYYY-MM-DD` date string.
    pub fn parse_iso(s: &str) -> Option<DateValue> {
        let mut it = s.trim().split('-');
        let year: i32 = it.next()?.parse().ok()?;
        let month: u8 = it.next()?.parse().ok()?;
        let day: u8 = it.next()?.parse().ok()?;
        if it.next().is_some() || !(1..=12).contains(&month) {
            return None;
        }
        if day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(DateValue { year, month, day })
    }

    /// Formats as `YYYY-MM-DD`.
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Day of week (`0` = Sunday .. `6` = Saturday) via Sakamoto's algorithm.
    pub fn weekday(self) -> u8 {
        const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let mut y = self.year;
        let m = self.month as usize;
        if m < 3 {
            y -= 1;
        }
        ((y + y / 4 - y / 100 + y / 400 + T[m - 1] + i32::from(self.day)).rem_euclid(7)) as u8
    }

    /// Returns the same day clamped in the previous month.
    pub fn prev_month(self) -> DateValue {
        let (y, m) = if self.month == 1 {
            (self.year - 1, 12)
        } else {
            (self.year, self.month - 1)
        };
        DateValue::new(y, m, self.day)
    }

    /// Returns the same day clamped in the next month.
    pub fn next_month(self) -> DateValue {
        let (y, m) = if self.month == 12 {
            (self.year + 1, 1)
        } else {
            (self.year, self.month + 1)
        };
        DateValue::new(y, m, self.day)
    }

    /// Adds signed `days` to this date.
    pub fn add_days(self, days: i32) -> DateValue {
        let mut y = self.year;
        let mut m = self.month;
        let mut d = i32::from(self.day) + days;
        while d > i32::from(days_in_month(y, m)) {
            d -= i32::from(days_in_month(y, m));
            if m == 12 {
                m = 1;
                y += 1;
            } else {
                m += 1;
            }
        }
        while d <= 0 {
            if m == 1 {
                m = 12;
                y -= 1;
            } else {
                m -= 1;
            }
            d += i32::from(days_in_month(y, m));
        }
        DateValue {
            year: y,
            month: m,
            day: d as u8,
        }
    }
}

impl fmt::Display for DateValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Returns whether `year` is a Gregorian leap year.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Number of days in `(year, month)` (`1..=12`).
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn month_name(month: u8) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "",
    }
}

/// Inline single-month calendar grid with month navigation, today ring, and selected day pill.
pub struct CalendarMonth<S> {
    key: Key,
    visible_year: i32,
    visible_month: u8,
    selected: Option<DateValue>,
    today: Option<DateValue>,
    on_select: Option<Handler<S, DateValue>>,
    on_navigate: Option<Handler<S, (i32, u8)>>,
}

impl<S: 'static> CalendarMonth<S> {
    /// Creates a calendar grid showing `(year, month)`.
    pub fn new(key: impl Into<Key>, year: i32, month: u8) -> CalendarMonth<S> {
        CalendarMonth {
            key: key.into(),
            visible_year: year,
            visible_month: month.clamp(1, 12),
            selected: None,
            today: None,
            on_select: None,
            on_navigate: None,
        }
    }

    /// Highlights `date` as the selected day.
    pub fn selected(mut self, date: Option<DateValue>) -> Self {
        self.selected = date;
        self
    }

    /// Marks `date` with a subtle today ring.
    pub fn today(mut self, date: Option<DateValue>) -> Self {
        self.today = date;
        self
    }

    /// Called when the user selects a day.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut weft::Act, DateValue) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with `(next_year, next_month)` when prev/next month buttons are pressed.
    pub fn on_navigate(mut self, f: impl Fn(&mut S, &mut weft::Act, (i32, u8)) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(f));
        self
    }

    /// Builds the calendar month grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let first = DateValue::new(self.visible_year, self.visible_month, 1);
        let prev = first.prev_month();
        let next = first.next_month();
        let leading = usize::from(first.weekday());
        let days = days_in_month(self.visible_year, self.visible_month);
        let prev_days = days_in_month(prev.year, prev.month);

        let nav_btn = |suffix: &str, glyph: Builtin, label: &str, target: (i32, u8)| -> El<S> {
            let mut btn = el()
                .key(format!("{}:{suffix}", self.key))
                .role(Role::Button)
                .label(label.to_string())
                .size(28.0, 28.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .pressed_scale(0.94)
                .animate(quick(t))
                .center()
                .child(icon(glyph).size(14.0).color(c.text_strong).el());
            if let Some(cb) = &self.on_navigate {
                let cb = Rc::clone(cb);
                btn = btn.on_press_with(move |s, a| cb(s, a, target));
            }
            pressable(t, btn, false)
        };

        let header = row()
            .w_full()
            .align(Align::Center)
            .child(nav_btn(
                "prev",
                Builtin::ChevronLeft,
                "Previous month",
                (prev.year, prev.month),
            ))
            .child(
                row().grow(1.0).center().child(
                    text(format!(
                        "{} {}",
                        month_name(self.visible_month),
                        self.visible_year
                    ))
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
                ),
            )
            .child(nav_btn(
                "next",
                Builtin::ChevronRight,
                "Next month",
                (next.year, next.month),
            ));

        let mut weekdays = row().w_full().gap(2.0);
        for wd in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] {
            weekdays = weekdays.child(
                el().size(32.0, 24.0).center().child(
                    text(wd)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                ),
            );
        }

        let mut grid = col().gap(2.0);
        for week in 0..6usize {
            let mut line = row().gap(2.0);
            for col_i in 0..7usize {
                let cell_idx = week * 7 + col_i;
                let (date, in_month) = if cell_idx < leading {
                    let d = prev_days - (leading - cell_idx - 1) as u8;
                    (DateValue::new(prev.year, prev.month, d), false)
                } else if cell_idx < leading + usize::from(days) {
                    let d = (cell_idx - leading + 1) as u8;
                    (
                        DateValue::new(self.visible_year, self.visible_month, d),
                        true,
                    )
                } else {
                    let d = (cell_idx - leading - usize::from(days) + 1) as u8;
                    (DateValue::new(next.year, next.month, d), false)
                };

                let is_sel = self.selected == Some(date);
                let is_today = self.today == Some(date);
                let mut cell = el()
                    .key(format!("{}:{}", self.key, date.to_iso()))
                    .role(Role::Button)
                    .label(date.to_iso())
                    .selected(is_sel)
                    .size(32.0, 32.0)
                    .radius(t.radii.small)
                    .fill(if is_sel { c.accent } else { c.raised })
                    .hover_fill(if is_sel { c.accent } else { hover(t) })
                    .animate(quick(t))
                    .center()
                    .child(
                        text(date.day.to_string())
                            .font_size(t.text.xs.size)
                            .weight(if is_sel || is_today {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.regular
                            })
                            .color(if is_sel {
                                c.on_accent
                            } else if in_month {
                                c.text_strong
                            } else {
                                c.text_muted.with_alpha(0.45)
                            }),
                    );
                if is_today && !is_sel {
                    cell = cell.border(1.0, c.accent);
                }
                if let Some(cb) = &self.on_select {
                    let cb = Rc::clone(cb);
                    cell = cell.on_press_with(move |s, a| cb(s, a, date));
                }
                line = line.child(pressable(t, cell, false));
            }
            grid = grid.child(line);
        }

        col()
            .key(self.key)
            .role(Role::Group)
            .label("Calendar")
            .w(260.0)
            .shrink(0.0)
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(header)
            .child(weekdays)
            .child(grid)
    }
}

/// Persistent state for a popover [`DatePicker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DatePickerModel {
    selected: Option<DateValue>,
    visible_year: i32,
    visible_month: u8,
    open: bool,
}

impl DatePickerModel {
    /// Creates a date picker model initialized at `initial`.
    pub fn new(initial: DateValue) -> DatePickerModel {
        DatePickerModel {
            selected: Some(initial),
            visible_year: initial.year,
            visible_month: initial.month,
            open: false,
        }
    }

    /// Returns the currently selected date.
    pub fn selected(&self) -> Option<DateValue> {
        self.selected
    }

    /// Returns whether the calendar popover is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Sets the selected date and jumps the calendar month to it.
    pub fn select(&mut self, date: DateValue) {
        self.selected = Some(date);
        self.visible_year = date.year;
        self.visible_month = date.month;
        self.open = false;
    }

    /// Toggles the popover open/closed.
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    /// Closes the popover.
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Navigates the visible month to `(year, month)`.
    pub fn navigate(&mut self, year: i32, month: u8) {
        self.visible_year = year;
        self.visible_month = month.clamp(1, 12);
    }
}

/// A clean button-triggered popover calendar date picker.
pub struct DatePicker<S> {
    key: Key,
    label: String,
    placeholder: String,
    today: Option<DateValue>,
    model: DatePickerModel,
    get: Option<fn(&mut S) -> &mut DatePickerModel>,
}

impl<S: 'static> DatePicker<S> {
    /// Creates a date picker bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &DatePickerModel,
        get: fn(&mut S) -> &mut DatePickerModel,
    ) -> DatePicker<S> {
        DatePicker {
            key: key.into(),
            label: label.into(),
            placeholder: "Select date".to_string(),
            today: None,
            model: *model,
            get: Some(get),
        }
    }

    /// Sets placeholder text shown when no date is selected.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Marks `today` on the calendar grid.
    pub fn today(mut self, date: DateValue) -> Self {
        self.today = Some(date);
        self
    }

    /// Builds the date picker trigger and (when open) floating calendar popover.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let anchor = format!("{}:trigger", self.key);
        let display = self
            .model
            .selected
            .map_or_else(|| self.placeholder.clone(), DateValue::to_iso);
        let has_val = self.model.selected.is_some();

        let mut trig = row()
            .key(anchor.clone())
            .role(Role::Button)
            .label(format!("{}: {display}", self.label))
            .expanded(self.model.open)
            .min_w(168.0)
            .h(36.0)
            .pad_xy(t.spacing.s3, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .radius(t.radii.medium)
            .fill(c.raised)
            .border(1.0, if self.model.open { c.accent } else { c.line })
            .hover_border(c.line_strong)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .pressed_scale(0.99)
            .shadow(t.shadows.low)
            .animate(quick(t))
            .child(icon(Builtin::Calendar).size(14.0).color(c.text_muted).el())
            .child(
                text(display)
                    .font_size(t.text.sm.size)
                    .color(if has_val { c.text_strong } else { c.text_muted })
                    .grow(1.0),
            )
            .child(
                icon(Builtin::ChevronDown)
                    .size(12.0)
                    .color(c.text_muted)
                    .el(),
            );

        if let Some(get) = self.get {
            trig = trig.on_press_with(move |s, _| get(s).toggle());
        }
        let trig = pressable(t, trig, false);

        if !self.model.open {
            return trig;
        }

        let mut cal = CalendarMonth::new(
            format!("{}:cal", self.key),
            self.model.visible_year,
            self.model.visible_month,
        )
        .selected(self.model.selected)
        .today(self.today);
        if let Some(get) = self.get {
            cal = cal
                .on_select(move |s, _, d| get(s).select(d))
                .on_navigate(move |s, _, (y, m)| get(s).navigate(y, m));
        }

        let mut ov = overlay()
            .key(format!("{}:ov", self.key))
            .anchor(anchor)
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .shadows(popover_shadows(t))
            .enter(popover_enter(t))
            .exit(popover_exit(t))
            .child(cal.build(cx));
        if let Some(get) = self.get {
            ov = ov.on_dismiss(move |s| get(s).close());
        }

        row().key(self.key).child(trig).child(ov)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gregorian_calendar_math_handles_leap_years_and_navigation() {
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(1900));
        assert!(is_leap_year(2000));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);
        let d = DateValue::parse_iso("2026-12-04").unwrap();
        assert_eq!(d.to_iso(), "2026-12-04");
        assert_eq!(d.weekday(), 5); // Friday
        assert_eq!(d.next_month(), DateValue::new(2027, 1, 4));
        assert_eq!(d.add_days(30), DateValue::new(2027, 1, 3));
        assert_eq!(d.add_days(-4), DateValue::new(2026, 11, 30));
    }
}
