//! [`Calendar`]: timed events in a month grid, a week or a day of hours, or an agenda list.
//!
//! Events have a start and an end ([`CalendarTime`]: a date and a minute of the day). In the
//! week and day views they stand in an hour grid, side by side where they overlap
//! ([`interval_columns`]), and can be dragged to another time or day and resized from their
//! lower edge, in steps of 15 minutes ([`snap_minutes`]). In the month view each day lists its
//! first events and an event can be dragged to another day. Every word, month and weekday
//! names included, comes from the app's [`CalendarLabels`].

use std::cmp::Reverse;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cursor, Cx, DragEvent, DragPhase, Edges, El, Justify, Key, Path,
    Point, Rect, Role, col, el, path, row,
};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::date_picker::{CalendarLabels, DateValue, days_in_month};
use crate::divider::Divider;
use crate::look::{
    Handler, Press, Pressing, Travel, hover_surface, more_words, pressable, selection_mark,
    switch_in, tone_color, tone_tint,
};
use crate::segment_track::{Segment, SegmentTrack};
use crate::typography::{Heading, Text, TextInk, TypeSize, TypeWeight};

/// Words in the accent when `on` (today), else strong.
fn marked(words: Text, on: bool) -> Text {
    if on {
        words.tone(Tone::Accent)
    } else {
        words.ink(TextInk::Strong)
    }
}

/// Minutes in a day.
const DAY: i32 = 24 * 60;
/// The step drags snap to, in minutes.
pub const SNAP_MINUTES: i32 = 15;

/// Which way a [`Calendar`] shows its events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CalendarView {
    /// Six weeks of days.
    #[default]
    Month,
    /// Seven days of hours, Sunday first.
    Week,
    /// One day of hours.
    Day,
    /// A list of the coming days that have events.
    Agenda,
}

impl CalendarView {
    /// All four, in the order of [`CalendarLabels::views`].
    pub const ALL: [CalendarView; 4] = [
        CalendarView::Month,
        CalendarView::Week,
        CalendarView::Day,
        CalendarView::Agenda,
    ];

    fn index(self) -> usize {
        CalendarView::ALL
            .iter()
            .position(|v| *v == self)
            .unwrap_or(0)
    }
}

/// Days since 1970-01-01 of a Gregorian date.
fn day_number(d: DateValue) -> i64 {
    let (m, y) = (
        i64::from(d.month),
        i64::from(d.year) - i64::from(d.month <= 2),
    );
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d.day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The number of days from `a` to `b` (negative when `b` is earlier).
pub fn days_between(a: DateValue, b: DateValue) -> i64 {
    day_number(b) - day_number(a)
}

/// A date and a minute of that day (`0..1440`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarTime {
    /// The day.
    pub date: DateValue,
    /// Minutes since midnight.
    pub minute: u16,
}

impl CalendarTime {
    /// `hour:minute` on `date`; past the end of the day runs into the next.
    pub fn new(date: DateValue, hour: u8, minute: u8) -> CalendarTime {
        CalendarTime { date, minute: 0 }.add_minutes(i32::from(hour) * 60 + i32::from(minute))
    }

    /// This time moved by `minutes` (negative goes back), across days as needed.
    pub fn add_minutes(self, minutes: i32) -> CalendarTime {
        let total = i32::from(self.minute) + minutes;
        CalendarTime {
            date: self.date.add_days(total.div_euclid(DAY)),
            minute: total.rem_euclid(DAY) as u16,
        }
    }

    /// Minutes from `self` to `later` (negative when it is earlier).
    pub fn minutes_to(self, later: CalendarTime) -> i64 {
        days_between(self.date, later.date) * i64::from(DAY) + i64::from(later.minute)
            - i64::from(self.minute)
    }

    /// `HH:MM`.
    pub fn clock(self) -> String {
        format!("{:02}:{:02}", self.minute / 60, self.minute % 60)
    }
}

/// One event on a [`Calendar`].
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEntry {
    /// Stable id, unique on the calendar.
    pub id: String,
    /// What it is called.
    pub title: String,
    /// When it starts.
    pub start: CalendarTime,
    /// When it ends (after `start`).
    pub end: CalendarTime,
    /// Its colour.
    pub tone: Tone,
}

impl CalendarEntry {
    /// An event from `start` to `end` (at least a snap step long).
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        start: CalendarTime,
        end: CalendarTime,
    ) -> CalendarEntry {
        let end = if start.minutes_to(end) < i64::from(SNAP_MINUTES) {
            start.add_minutes(SNAP_MINUTES)
        } else {
            end
        };
        CalendarEntry {
            id: id.into(),
            title: title.into(),
            start,
            end,
            tone: Tone::Accent,
        }
    }

    /// Its colour.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The minutes of `day` it covers, `start..end` within `0..=1440`, or `None` when it does
    /// not touch that day.
    pub fn span_on(&self, day: DateValue) -> Option<(u16, u16)> {
        if self.start.date > day || self.end.date < day {
            return None;
        }
        let from = if self.start.date == day {
            self.start.minute
        } else {
            0
        };
        let to = if self.end.date == day {
            self.end.minute
        } else {
            DAY as u16
        };
        (to > from).then_some((from, to))
    }
}

/// `minutes` rounded to the nearest multiple of `step`.
pub fn snap_minutes(minutes: f32, step: i32) -> i32 {
    let step = step.max(1) as f32;
    if minutes.is_finite() {
        ((minutes / step).round() * step) as i32
    } else {
        0
    }
}

/// Side-by-side places for intervals that overlap: for each `(start, end)` its column and how
/// many columns its group of overlapping intervals needs. An interval takes the leftmost column
/// free at its start; a group ends where no interval reaches past the next start.
pub fn interval_columns(spans: &[(u32, u32)]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| (spans[i].0, Reverse(spans[i].1)));
    let mut out = vec![(0, 1); spans.len()];
    let mut group: Vec<usize> = Vec::new();
    let mut ends: Vec<u32> = Vec::new();
    let mut group_end = 0;
    let close = |group: &mut Vec<usize>, ends: &mut Vec<u32>, out: &mut Vec<(usize, usize)>| {
        for &i in group.iter() {
            out[i].1 = ends.len().max(1);
        }
        group.clear();
        ends.clear();
    };
    for i in order {
        let (s, e) = spans[i];
        let e = e.max(s + 1);
        if !group.is_empty() && s >= group_end {
            close(&mut group, &mut ends, &mut out);
            group_end = 0;
        }
        let c = match ends.iter().position(|&end| end <= s) {
            Some(c) => c,
            None => {
                ends.push(0);
                ends.len() - 1
            }
        };
        ends[c] = e;
        out[i].0 = c;
        group.push(i);
        group_end = group_end.max(e);
    }
    close(&mut group, &mut ends, &mut out);
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    Move,
    Resize,
}

#[derive(Clone, Debug, PartialEq)]
struct EventDrag {
    id: String,
    grip: Grip,
    start: CalendarTime,
    end: CalendarTime,
}

/// What a [`Calendar`] keeps: the view, the day it is about, the events, and a drag.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarModel {
    /// How it shows the events.
    pub view: CalendarView,
    /// The day it is about: its month, week or day, or where the agenda starts.
    pub anchor: DateValue,
    /// The events.
    pub events: Vec<CalendarEntry>,
    drag: Option<EventDrag>,
    /// Which way the last step went (`-1`, `0`, `1`), for the side the new period comes from.
    step: i32,
}

impl CalendarModel {
    /// A month view about `anchor`, of `events`.
    pub fn new(anchor: DateValue, events: Vec<CalendarEntry>) -> CalendarModel {
        CalendarModel {
            view: CalendarView::Month,
            anchor,
            events,
            drag: None,
            step: 0,
        }
    }

    /// Shows `view`; the period comes in without a side.
    pub fn set_view(&mut self, view: CalendarView) {
        self.view = view;
        self.step = 0;
    }

    /// Makes `day` the one the calendar is about; the new period comes in from the side it
    /// lies on.
    pub fn jump(&mut self, day: DateValue) {
        self.step = days_between(self.anchor, day).signum() as i32;
        self.anchor = day;
    }

    /// Moves the day it is about by `days` (negative goes back).
    pub fn go_days(&mut self, days: i32) {
        self.jump(self.anchor.add_days(days));
    }

    /// Steps `by` periods of the view: months, weeks, days, or the agenda's `agenda_days`.
    pub fn go(&mut self, by: i32, agenda_days: u16) {
        self.step = by.signum();
        self.anchor = match self.view {
            CalendarView::Month => {
                let mut d = self.anchor;
                for _ in 0..by.unsigned_abs() {
                    d = if by > 0 {
                        d.next_month()
                    } else {
                        d.prev_month()
                    };
                }
                d
            }
            CalendarView::Week => self.anchor.add_days(7 * by),
            CalendarView::Day => self.anchor.add_days(by),
            CalendarView::Agenda => self.anchor.add_days(i32::from(agenda_days.max(1)) * by),
        };
    }

    /// The days the week or day view shows.
    pub fn visible_days(&self) -> Vec<DateValue> {
        match self.view {
            CalendarView::Day => vec![self.anchor],
            _ => {
                let sunday = self.anchor.add_days(-i32::from(self.anchor.weekday()));
                (0..7).map(|i| sunday.add_days(i)).collect()
            }
        }
    }

    /// The events touching `day`, by start.
    pub fn events_on(&self, day: DateValue) -> Vec<&CalendarEntry> {
        let mut v: Vec<&CalendarEntry> = self
            .events
            .iter()
            .filter(|e| e.span_on(day).is_some())
            .collect();
        v.sort_by_key(|e| (e.start, e.end));
        v
    }

    /// Moves event `id` by `minutes`, keeping its length.
    pub fn move_event(&mut self, id: &str, minutes: i32) {
        if let Some(e) = self.events.iter_mut().find(|e| e.id == id) {
            e.start = e.start.add_minutes(minutes);
            e.end = e.end.add_minutes(minutes);
        }
    }

    /// Moves the end of event `id` by `minutes`, keeping it at least a snap step long.
    pub fn resize_event(&mut self, id: &str, minutes: i32) {
        if let Some(e) = self.events.iter_mut().find(|e| e.id == id) {
            let end = e.end.add_minutes(minutes);
            e.end = if e.start.minutes_to(end) < i64::from(SNAP_MINUTES) {
                e.start.add_minutes(SNAP_MINUTES)
            } else {
                end
            };
        }
    }

    /// Follows a drag of event `id` by `grip`: `minutes_per_px` down the hours, and
    /// `days_per_px` (or a week a row, in the month) across. Returns true when it ended.
    fn drag_event(&mut self, id: &str, grip: Grip, ev: DragEvent, step: (f32, f32, i32)) -> bool {
        let (minutes_per_px, px_per_day, row_days) = step;
        match ev.phase {
            DragPhase::Start => {
                if let Some(e) = self.events.iter().find(|e| e.id == id) {
                    self.drag = Some(EventDrag {
                        id: id.to_string(),
                        grip,
                        start: e.start,
                        end: e.end,
                    });
                }
            }
            DragPhase::Move => {
                let Some(d) = self.drag.clone() else {
                    return false;
                };
                let across = if px_per_day > 0.0 {
                    (ev.dx / px_per_day).round() as i32
                } else {
                    0
                };
                let (days, minutes) = if row_days > 0 {
                    // The month: across is days, down is weeks.
                    let down = (ev.dy / minutes_per_px.max(1.0)).round() as i32;
                    (across + down * row_days, 0)
                } else {
                    (across, snap_minutes(ev.dy * minutes_per_px, SNAP_MINUTES))
                };
                if let Some(e) = self.events.iter_mut().find(|e| e.id == d.id) {
                    match d.grip {
                        Grip::Move => {
                            let by = days * DAY + minutes;
                            e.start = d.start.add_minutes(by);
                            e.end = d.end.add_minutes(by);
                        }
                        Grip::Resize => {
                            let end = d.end.add_minutes(minutes);
                            e.end = if e.start.minutes_to(end) < i64::from(SNAP_MINUTES) {
                                e.start.add_minutes(SNAP_MINUTES)
                            } else {
                                end
                            };
                        }
                    }
                }
            }
            DragPhase::End => return self.drag.take().is_some(),
        }
        false
    }
}

/// An event over more than one day, as a bar across shown days `first` to `last` in lane
/// `lane`; `starts` when it starts on one of them.
#[derive(Clone, Debug, PartialEq)]
struct WeekBar {
    id: String,
    first: usize,
    last: usize,
    lane: usize,
    starts: bool,
}

/// The bars over `days` (in a row, in order): each event a day long or longer, in the first
/// lane free on its first day; longer ones first. One shorter that runs past midnight (22:00
/// to 01:00) keeps its hours in each day it touches.
fn span_bars(m: &CalendarModel, days: &[DateValue]) -> Vec<WeekBar> {
    let mut bars: Vec<WeekBar> = m
        .events
        .iter()
        .filter(|e| e.start.minutes_to(e.end) >= i64::from(DAY))
        .filter_map(|e| {
            let on: Vec<usize> = (0..days.len())
                .filter(|&d| e.span_on(days[d]).is_some())
                .collect();
            Some(WeekBar {
                id: e.id.clone(),
                first: *on.first()?,
                last: *on.last()?,
                lane: 0,
                starts: e.start.date >= *days.first()?,
            })
        })
        .collect();
    bars.sort_by_key(|b| (b.first, Reverse(b.last)));
    let mut ends: Vec<usize> = Vec::new();
    for b in &mut bars {
        b.lane = match ends.iter().position(|&end| end < b.first) {
            Some(l) => l,
            None => {
                ends.push(0);
                ends.len() - 1
            }
        };
        ends[b.lane] = b.last;
    }
    bars
}

type DateWords = Rc<dyn Fn(DateValue) -> String>;

/// A calendar of timed events in a month, week, day or agenda view.
///
/// A toolbar has the previous and next buttons (`{key}:prev`, `{key}:next`), today
/// (`{key}:today`, given [`Calendar::today`]), the period's title and a switch of views
/// (`{key}:view:{0..3}`). Days of the month are `{key}:day:{YYYY-MM-DD}`, events
/// `{key}:event:{id}` (additional timed segments append `:{YYYY-MM-DD}`) and their resize edges
/// in the hour grid `{key}:event:{id}:end`. After a drag moved or resized an event,
/// [`Calendar::on_change`] runs with its id.
pub struct Calendar<S> {
    key: Key,
    labels: CalendarLabels,
    model: CalendarModel,
    get: fn(&mut S) -> &mut CalendarModel,
    today: Option<DateValue>,
    now: Option<CalendarTime>,
    width: f32,
    height: f32,
    hour_px: f32,
    agenda_days: u16,
    format_date: Option<DateWords>,
    on_change: Option<Handler<S, String>>,
    on_open: Option<Handler<S, String>>,
}

impl<S: 'static> Calendar<S> {
    /// A calendar showing `model`, which `get` finds in the state, in the words of `labels`.
    pub fn new(
        key: impl Into<Key>,
        labels: &CalendarLabels,
        model: &CalendarModel,
        get: fn(&mut S) -> &mut CalendarModel,
    ) -> Calendar<S> {
        Calendar {
            key: key.into(),
            labels: labels.clone(),
            model: model.clone(),
            get,
            today: None,
            now: None,
            width: 720.0,
            height: 520.0,
            hour_px: 44.0,
            agenda_days: 14,
            format_date: None,
            on_change: None,
            on_open: None,
        }
    }

    /// Marks `day` and shows the button back to it.
    pub fn today(mut self, day: DateValue) -> Self {
        self.today = Some(day);
        self
    }

    /// The time it is: a line across today's hours in the week and day views.
    pub fn now(mut self, at: CalendarTime) -> Self {
        self.now = Some(at);
        self
    }

    /// The width and height in px (`720 x 520` unless set); the hours scroll within it. Below
    /// [`Calendar::COMPACT`] wide, the month is a grid of numbers with dots over the chosen
    /// day's events, and the week shows three days from the chosen one.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.width = width.max(280.0);
            self.height = height.max(200.0);
        }
        self
    }

    /// The height of an hour in the week and day views (44 px unless set).
    pub fn hour_height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.hour_px = px.clamp(16.0, 160.0);
        }
        self
    }

    /// How many days the agenda covers (14 unless set).
    pub fn agenda_days(mut self, days: u16) -> Self {
        self.agenda_days = days.max(1);
        self
    }

    /// How a date is written in the agenda and the day view's title (`"{day} {month}"` from the
    /// labels unless set).
    pub fn format_date(mut self, f: impl Fn(DateValue) -> String + 'static) -> Self {
        self.format_date = Some(Rc::new(f));
        self
    }

    /// Runs with an event's id after a drag moved or resized it.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Runs with an event's id when it is pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// The width below which the calendar takes its narrow form.
    pub const COMPACT: f32 = 640.0;

    fn compact(&self) -> bool {
        self.width < Self::COMPACT
    }

    /// The days the hour grid shows: the model's week or day, or three days from the chosen
    /// one in a narrow week.
    fn days_shown(&self) -> Vec<DateValue> {
        let m = &self.model;
        if self.compact() && m.view == CalendarView::Week {
            (0..3).map(|i| m.anchor.add_days(i)).collect()
        } else {
            m.visible_days()
        }
    }

    fn date_words(&self, d: DateValue) -> String {
        match &self.format_date {
            Some(f) => f(d),
            None => format!("{} {}", d.day, self.labels.month(d.month)),
        }
    }

    /// Builds the calendar.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_string();
        let get = self.get;
        let m = &self.model;
        let agenda_days = self.agenda_days;

        // The toolbar.
        let title = match m.view {
            CalendarView::Day => format!("{} {}", self.date_words(m.anchor), m.anchor.year),
            _ => format!("{} {}", self.labels.month(m.anchor.month), m.anchor.year),
        };
        let three = self.compact() && m.view == CalendarView::Week;
        let step = |suffix: &str, label: &str, glyph: Builtin, by: i32| {
            IconButton::new(format!("{k}:{suffix}"), label, glyph)
                .size(ButtonSize::Compact)
                .on_press(move |s, _| {
                    if three {
                        get(s).go_days(3 * by);
                    } else {
                        get(s).go(by, agenda_days);
                    }
                })
                .build(cx)
        };
        let mut bar = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(step(
                "prev",
                &self.labels.previous,
                Builtin::ChevronLeft,
                -1,
            ))
            .child(step("next", &self.labels.next, Builtin::ChevronRight, 1));
        if let Some(today) = self.today {
            bar = bar.child(
                Button::new(format!("{k}:today"), self.labels.today.clone())
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small)
                    .on_press(move |s, _| get(s).jump(today))
                    .build(cx),
            );
        }
        bar = bar.child(
            el().grow(1.0).pad_start(t.spacing.s2).child(
                Heading::new(title)
                    .size(TypeSize::Md)
                    .weight(TypeWeight::Semibold)
                    .build(cx),
            ),
        );
        let mut views = SegmentTrack::new(format!("{k}:views"), self.labels.calendar.clone())
            .size(ButtonSize::Small)
            // On a line of its own the switch fills it, and its segments share it.
            .equal(self.compact())
            .selected(Some(m.view.index()));
        for words in &self.labels.views {
            views = views.segment(Segment::new(words.clone()));
        }
        let views = views.build_with(cx, |i, cell| {
            let view = CalendarView::ALL[i];
            cell.key(format!("{k}:view:{i}"))
                .role(Role::Radio)
                .label(self.labels.views[i].clone())
                .checked(m.view == view)
                .focusable()
                .on_press_with(move |s, _| get(s).set_view(view))
        });
        // Narrow, the switch of views takes a line of its own under the rest.
        let bar = if self.compact() {
            col().w_full().gap(t.spacing.s2).child(bar).child(views)
        } else {
            bar.child(views)
        };

        let body = match m.view {
            CalendarView::Month => self.month(cx),
            CalendarView::Week | CalendarView::Day => self.hours(cx),
            CalendarView::Agenda => self.agenda(cx),
        };
        // A new period slides in from the side the step went; a new view fades in.
        let period = match m.view {
            CalendarView::Month => format!("{}-{}", m.anchor.year, m.anchor.month),
            CalendarView::Week => self.days_shown()[0].to_iso(),
            CalendarView::Day | CalendarView::Agenda => m.anchor.to_iso(),
        };
        let body = switch_in(
            format!("{k}:period:{}:{period}", m.view.index()),
            Travel::between(Some(1), (1 + m.step) as usize),
            t,
            el().w_full().child(body),
        );

        card_frame(t, CardStyle::Panel, col())
            .key(k)
            .role(Role::Group)
            .label(self.labels.calendar.clone())
            .w(self.width)
            .shrink(0.0)
            .pad(t.spacing.s3)
            .gap(t.spacing.s3)
            .child(bar)
            .child(body)
    }

    fn weekday_row(&self, cx: &Cx, days: &[DateValue], numbered: bool, gutter: f32) -> El<S> {
        let mut line = row().w_full().child(el().w(gutter).shrink(0.0));
        for &d in days {
            let mut cell = row()
                .w(0.0)
                .grow(1.0)
                .justify(Justify::Center)
                .gap(4.0)
                .pad_xy(0.0, 4.0);
            if self.labels.has_weekdays() {
                cell = cell.child(
                    Text::new(self.labels.weekday(d.weekday()))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                );
            }
            if numbered {
                let today = self.today == Some(d);
                cell = cell.child(
                    marked(
                        Text::new(d.day.to_string())
                            .size(TypeSize::Sm)
                            .weight(TypeWeight::Semibold),
                        today,
                    )
                    .build(cx),
                );
            }
            line = line.child(cell);
        }
        line
    }

    fn event_press(&self, id: &str) -> Option<impl Fn(&mut S, &mut Act) + 'static> {
        let f = self.on_open.clone()?;
        let id = id.to_string();
        Some(move |s: &mut S, a: &mut Act| f(s, a, id.clone()))
    }

    fn month(&self, cx: &Cx) -> El<S> {
        if self.compact() {
            return self.month_compact(cx);
        }
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str();
        let get = self.get;
        let m = &self.model;
        let first = DateValue::new(m.anchor.year, m.anchor.month, 1);
        let start = first.add_days(-i32::from(first.weekday()));
        let weeks = (usize::from(first.weekday())
            + usize::from(days_in_month(first.year, first.month)))
        .div_ceil(7);
        let col_w = self.width - 2.0 * t.spacing.s3;
        // Cells stand 1 px apart on the line colour, inside a 1 px border.
        let cell_w = (col_w - 8.0) / 7.0;
        let header_h = 28.0;
        let cell_h = ((self.height - 96.0 - header_h) / weeks as f32).max(56.0);
        // The number takes the top of a cell; each event below it a line.
        let (head, line_h) = (26.0, 20.0);

        let days: Vec<DateValue> = (0..7).map(|i| start.add_days(i)).collect();
        let mut grid = col()
            .w_full()
            .border(1.0, c.line)
            .fill(c.line)
            .gap(1.0)
            .radius(t.radii.medium)
            .clip()
            .child(self.weekday_row(cx, &days, false, 0.0).fill(c.raised));
        for w in 0..weeks {
            let week = start.add_days((w * 7) as i32);
            let row_days: Vec<DateValue> = (0..7).map(|d| week.add_days(d)).collect();
            let bars = span_bars(m, &row_days);
            // The lanes the bars over a day take; a day no bar crosses keeps its top lines for
            // its own events.
            let lanes_on = |d: usize| {
                bars.iter()
                    .filter(|b| b.first <= d && d <= b.last)
                    .map(|b| b.lane + 1)
                    .max()
                    .unwrap_or(0)
            };
            let room = (((cell_h - head) / line_h).floor() as usize).max(1);
            let mut line = row().w_full().gap(1.0);
            for d in 0..7 {
                let day = week.add_days(d);
                let in_month = day.month == first.month;
                let chosen = day == m.anchor;
                let mut cell = col()
                    .key(format!("{k}:day:{}", day.to_iso()))
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(self.date_words(day))
                    .selected(chosen)
                    .w(cell_w)
                    .h(cell_h)
                    .pad(4.0)
                    .gap(2.0)
                    .fill(if in_month { c.raised } else { c.sunken })
                    .hover_fill(hover_surface(t, if in_month { c.raised } else { c.sunken }))
                    .on_press_with(move |s, _| get(s).jump(day))
                    .child(self.day_number(cx, day, in_month, chosen));
                if chosen {
                    cell = cell.child(selection_mark(
                        format!("{k}:chosen"),
                        el().key(format!("{k}:chosen:{}", day.to_iso()))
                            .absolute()
                            .start(0.0)
                            .end(0.0)
                            .top(0.0)
                            .bottom(0.0)
                            .radius(t.radii.small)
                            .border(1.5, c.accent)
                            .a11y_hidden(true),
                    ));
                }
                let lanes = lanes_on(d as usize);
                if lanes > 0 {
                    cell = cell.child(el().h(lanes as f32 * line_h - 2.0).shrink(0.0));
                }
                let events: Vec<&CalendarEntry> = m
                    .events_on(day)
                    .into_iter()
                    .filter(|e| !bars.iter().any(|b| b.id == e.id))
                    .collect();
                let free = room.saturating_sub(lanes);
                let shown = if events.len() > free {
                    free.saturating_sub(1)
                } else {
                    events.len()
                };
                for e in &events[..shown] {
                    let chip = self
                        .event_chip(cx, e, true)
                        .key(format!("{k}:event:{}:{}", e.id, day.to_iso()))
                        .w_full();
                    cell = cell.child(self.month_event(chip, &e.id, (cell_h, cell_w, 7)));
                }
                if shown < events.len() {
                    cell = cell.child(
                        Text::new(more_words(cx, events.len() - shown))
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    );
                }
                line = line.child(cell);
            }
            // An event over more days is one bar across them, in a lane of its own.
            let mut week_el = el().w_full().child(line);
            for b in &bars {
                let Some(e) = m.events.iter().find(|e| e.id == b.id) else {
                    continue;
                };
                let across = (b.last - b.first + 1) as f32;
                let bar = self
                    .event_chip(cx, e, b.starts)
                    .key(format!("{k}:event:{}:{}", e.id, week.to_iso()))
                    .absolute()
                    .start(b.first as f32 * (cell_w + 1.0) + 4.0)
                    .top(4.0 + head - 4.0 + b.lane as f32 * line_h)
                    .w(across * (cell_w + 1.0) - 9.0);
                week_el = week_el.child(self.month_event(bar, &e.id, (cell_h, cell_w, 7)));
            }
            grid = grid.child(week_el);
        }
        grid
    }

    /// An event in the month: a tinted line, its tone in a bar at its start when it starts
    /// there (`starts`), with its title.
    fn event_chip(&self, cx: &Cx, e: &CalendarEntry, starts: bool) -> El<S> {
        let t = cx.theme();
        let mut chip = row()
            .role(Role::Button)
            // An event drags: held, it sinks where it is and follows the pointer at once.
            .press_in_place(Press::Standard)
            .label(e.title.clone())
            .h(18.0)
            .pad_edges(Edges {
                top: 0.0,
                right: 4.0,
                bottom: 0.0,
                left: 7.0,
            })
            .align(Align::Center)
            .radius(t.radii.small)
            .clip()
            .fill(tone_tint(t, e.tone))
            .cursor(Cursor::Grab);
        if starts {
            chip = chip.child(
                el().absolute()
                    .start(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .w(3.0)
                    .fill(tone_color(t, e.tone)),
            );
        }
        chip.child(
            Text::new(e.title.clone())
                .size(TypeSize::Xs)
                .weight(TypeWeight::Medium)
                .ink(TextInk::Strong)
                .max_lines(1)
                .build(cx)
                .tooltip_when_cut()
                .min_w(0.0)
                .grow(1.0),
        )
    }

    /// A month event that drags by days and weeks and opens when pressed.
    fn month_event(&self, chip: El<S>, id: &str, step: (f32, f32, i32)) -> El<S> {
        let mut chip = self.tell_after_drag(chip, id, Grip::Move, step);
        if let Some(f) = self.event_press(id) {
            chip = chip.on_press_with(f);
        }
        chip
    }

    /// The number of a day of the month: on the accent today, strong when chosen, faint
    /// outside the month.
    fn day_number(&self, cx: &Cx, day: DateValue, in_month: bool, chosen: bool) -> El<S> {
        let t = cx.theme();
        let today = self.today == Some(day);
        row().child(
            el().min_w(20.0)
                .h(20.0)
                .pad_xy(4.0, 0.0)
                .radius(t.radii.pill)
                .center()
                .fill(if today {
                    t.colors.accent
                } else {
                    Color::TRANSPARENT
                })
                .child(
                    Text::new(day.day.to_string())
                        .size(TypeSize::Xs)
                        .weight(if chosen || today {
                            TypeWeight::Semibold
                        } else {
                            TypeWeight::Regular
                        })
                        .ink(if today {
                            TextInk::OnAccent
                        } else if chosen {
                            TextInk::Strong
                        } else if in_month {
                            TextInk::Body
                        } else {
                            TextInk::Faint
                        })
                        .build(cx),
                ),
        )
    }

    /// The month where it is narrow: a grid of numbers with a dot for each event (up to
    /// three), and under it the chosen day's events.
    fn month_compact(&self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str();
        let get = self.get;
        let m = &self.model;
        let first = DateValue::new(m.anchor.year, m.anchor.month, 1);
        let start = first.add_days(-i32::from(first.weekday()));
        let weeks = (usize::from(first.weekday())
            + usize::from(days_in_month(first.year, first.month)))
        .div_ceil(7);
        let days: Vec<DateValue> = (0..7).map(|i| start.add_days(i)).collect();
        let mut grid = col()
            .w_full()
            .gap(2.0)
            .child(self.weekday_row(cx, &days, false, 0.0));
        for w in 0..weeks {
            let mut line = row().w_full().gap(2.0);
            for d in 0..7 {
                let day = start.add_days((w * 7 + d) as i32);
                let in_month = day.month == first.month;
                let today = self.today == Some(day);
                let chosen = day == m.anchor;
                let mut dots = row().h(6.0).gap(3.0).justify(Justify::Center);
                for e in m.events_on(day).into_iter().take(3) {
                    dots = dots.child(el().size(5.0, 5.0).radius(2.5).fill(tone_color(t, e.tone)));
                }
                let mut disc = el()
                    .size(30.0, 30.0)
                    .radius(15.0)
                    .center()
                    .fill(if today { c.accent } else { Color::TRANSPARENT })
                    .child(
                        Text::new(day.day.to_string())
                            .size(TypeSize::Sm)
                            .weight(if chosen || today {
                                TypeWeight::Semibold
                            } else {
                                TypeWeight::Regular
                            })
                            .ink(if today {
                                TextInk::OnAccent
                            } else if chosen {
                                TextInk::Strong
                            } else if in_month {
                                TextInk::Body
                            } else {
                                TextInk::Faint
                            })
                            .build(cx),
                    );
                if chosen {
                    disc = disc.child(selection_mark(
                        format!("{k}:chosen"),
                        el().key(format!("{k}:chosen:{}", day.to_iso()))
                            .absolute()
                            .start(0.0)
                            .end(0.0)
                            .top(0.0)
                            .bottom(0.0)
                            .radius(15.0)
                            .border(1.5, c.accent)
                            .a11y_hidden(true),
                    ));
                }
                line = line.child(
                    col()
                        .key(format!("{k}:day:{}", day.to_iso()))
                        .role(Role::Button)
                        .press(t, Press::Standard)
                        .label(self.date_words(day))
                        .selected(chosen)
                        .w(0.0)
                        .grow(1.0)
                        .pad_xy(0.0, 3.0)
                        .gap(2.0)
                        .align(Align::Center)
                        .radius(t.radii.small)
                        .hover_fill(hover_surface(t, c.raised))
                        .on_press_with(move |s, _| get(s).jump(day))
                        .child(disc)
                        .child(dots),
                );
            }
            grid = grid.child(line);
        }

        let mut list = col().w_full().gap(2.0).child(
            row()
                .gap(t.spacing.s2)
                .align(Align::Center)
                .pad_xy(t.spacing.s2, 0.0)
                .child(
                    Text::new(self.labels.weekday(m.anchor.weekday()))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                )
                .child(
                    marked(
                        Text::new(self.date_words(m.anchor))
                            .size(TypeSize::Sm)
                            .weight(TypeWeight::Semibold),
                        self.today == Some(m.anchor),
                    )
                    .build(cx),
                ),
        );
        let events = m.events_on(m.anchor);
        if events.is_empty() {
            list = list.child(
                el().pad_xy(t.spacing.s2, 6.0).child(
                    Text::new(self.labels.no_events.clone())
                        .size(TypeSize::Sm)
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
            );
        }
        for e in events {
            list = list.child(self.agenda_line(cx, e, m.anchor));
        }
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(grid)
            .child(Divider::horizontal().build(cx))
            .child(switch_in(
                format!("{k}:day-list:{}", m.anchor.to_iso()),
                Travel::between(Some(1), (1 + m.step) as usize),
                t,
                list,
            ))
    }

    /// `el` with a drag of event `id` by `grip`, telling [`Calendar::on_change`] at its end.
    fn tell_after_drag(&self, el: El<S>, id: &str, grip: Grip, step: (f32, f32, i32)) -> El<S> {
        let get = self.get;
        let id = id.to_string();
        let tell = self.on_change.clone();
        // The event moves to another day's cell as it is dragged: the handler of the press hears it
        // to the end.
        el.on_drag_from_press(move |s, a, ev| {
            if get(s).drag_event(&id, grip, ev, step)
                && let Some(f) = &tell
            {
                f(s, a, id.clone());
            }
        })
    }

    fn hours(&self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str();
        let m = &self.model;
        let days = self.days_shown();
        let gutter = 48.0;
        let inner_w = self.width - 2.0 * t.spacing.s3;
        let col_w = (inner_w - gutter) / days.len() as f32;
        let hour = self.hour_px;
        let grid_h = hour * 24.0;
        let per_px = 60.0 / hour;
        let across = if days.len() > 1 { col_w } else { 0.0 };

        // Hour lines across the whole grid, one path.
        let mut lines = Path::new();
        for h in 1..24 {
            let y = h as f32 * hour;
            lines.move_to(Point::new(0.0, y));
            lines.line_to(Point::new(inner_w - gutter, y));
        }
        for d in 1..days.len() {
            let x = d as f32 * col_w;
            lines.move_to(Point::new(x, 0.0));
            lines.line_to(Point::new(x, grid_h));
        }

        let mut gutter_col = el().w(gutter).h(grid_h).shrink(0.0);
        for h in 1..24 {
            gutter_col = gutter_col.child(
                el().absolute().top(h as f32 * hour - 7.0).end(6.0).child(
                    Text::new(format!("{h:02}:00"))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Faint)
                        .mono(true)
                        .build(cx),
                ),
            );
        }

        let mut stage = el()
            .key(format!("{k}:grid"))
            .w(inner_w - gutter)
            .h(grid_h)
            .child(
                path(lines)
                    .view_box(Rect::new(0.0, 0.0, inner_w - gutter, grid_h))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(inner_w - gutter, grid_h)
                    .path_stroke(c.line, 1.0)
                    .a11y_hidden(true),
            );
        // Events over more days are bars in a strip over the hours, not columns of 24 hours.
        let bars = span_bars(m, &days);
        let lanes = bars.iter().map(|b| b.lane + 1).max().unwrap_or(0);
        let mut strip = el().w_full().h(if lanes > 0 {
            lanes as f32 * 20.0 + 4.0
        } else {
            0.0
        });
        for b in &bars {
            let Some(e) = m.events.iter().find(|e| e.id == b.id) else {
                continue;
            };
            let bar = self
                .event_chip(cx, e, b.starts)
                .key(format!("{k}:event:{}", e.id))
                .absolute()
                .start(gutter + b.first as f32 * col_w + 2.0)
                .top(2.0 + b.lane as f32 * 20.0)
                .w((b.last - b.first + 1) as f32 * col_w - 4.0);
            strip = strip.child(self.month_event(bar, &e.id, (0.0, across, 0)));
        }
        let mut now_line = None;
        for (di, &day) in days.iter().enumerate() {
            if self.today == Some(day) {
                stage = stage.child(
                    el().absolute()
                        .left(di as f32 * col_w)
                        .top(0.0)
                        .size(col_w, grid_h)
                        .fill(
                            c.accent
                                .with_alpha(if t.scheme.is_dark() { 0.06 } else { 0.05 }),
                        )
                        .a11y_hidden(true),
                );
            }
            if let Some(now) = self.now.filter(|n| n.date == day) {
                // Now: a line across the day with a dot where it starts, over its events.
                let y = f32::from(now.minute) / 60.0 * hour;
                now_line = Some(
                    el().key(format!("{k}:now"))
                        .absolute()
                        .left(di as f32 * col_w)
                        .top(y - 1.0)
                        .size(col_w, 2.0)
                        .fill(c.accent)
                        .a11y_hidden(true)
                        .child(
                            el().absolute()
                                .start(-4.0)
                                .top(-3.0)
                                .size(8.0, 8.0)
                                .radius(4.0)
                                .fill(c.accent),
                        ),
                );
            }
            let events: Vec<&CalendarEntry> = m
                .events_on(day)
                .into_iter()
                .filter(|e| !bars.iter().any(|b| b.id == e.id))
                .collect();
            let spans: Vec<(u32, u32)> = events
                .iter()
                .filter_map(|e| e.span_on(day))
                .map(|(a, b)| (u32::from(a), u32::from(b)))
                .collect();
            let cols = interval_columns(&spans);
            for ((e, &(from, to)), &(place, of)) in events.iter().zip(&spans).zip(&cols) {
                let lane = (col_w - 4.0) / of as f32;
                let top = from as f32 / 60.0 * hour;
                let h = ((to - from) as f32 / 60.0 * hour - 2.0).max(14.0);
                let key = if di > 0 && e.start.date < day {
                    format!("{k}:event:{}:{}", e.id, day.to_iso())
                } else {
                    format!("{k}:event:{}", e.id)
                };
                let mut block = col()
                    .key(key)
                    .role(Role::Button)
                    .press_in_place(Press::Standard)
                    .label(e.title.clone())
                    .value_text(format!("{}–{}", e.start.clock(), e.end.clock()))
                    .absolute()
                    .left(di as f32 * col_w + 2.0 + place as f32 * lane)
                    .top(top + 1.0)
                    .size(lane - 2.0, h)
                    .clip()
                    .pad_edges(Edges {
                        top: 2.0,
                        right: 4.0,
                        bottom: 2.0,
                        left: 7.0,
                    })
                    .radius(t.radii.small)
                    .fill(tone_tint(t, e.tone))
                    .cursor(Cursor::Grab)
                    .child(
                        el().absolute()
                            .left(0.0)
                            .top(0.0)
                            .bottom(0.0)
                            .w(3.0)
                            .fill(tone_color(t, e.tone)),
                    )
                    .child(
                        Text::new(e.title.clone())
                            .size(TypeSize::Xs)
                            .weight(TypeWeight::Medium)
                            .ink(TextInk::Strong)
                            .max_lines(1)
                            .build(cx)
                            .tooltip_when_cut(),
                    );
                if h >= 30.0 {
                    block = block.child(
                        Text::new(format!("{}–{}", e.start.clock(), e.end.clock()))
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .mono(true)
                            .build(cx),
                    );
                }
                block = self.tell_after_drag(block, &e.id, Grip::Move, (per_px, across, 0));
                if let Some(f) = self.event_press(&e.id) {
                    block = block.on_press_with(f);
                }
                if e.end.date == day {
                    let edge = el()
                        .key(format!("{k}:event:{}:end", e.id))
                        .absolute()
                        .left(0.0)
                        .end(0.0)
                        .bottom(0.0)
                        .h(6.0)
                        .cursor(Cursor::ResizeY)
                        .a11y_hidden(true);
                    block = block.child(self.tell_after_drag(
                        edge,
                        &e.id,
                        Grip::Resize,
                        (per_px, 0.0, 0),
                    ));
                }
                stage = stage.child(block);
            }
        }

        if let Some(line) = now_line {
            stage = stage.child(line);
        }
        col()
            .w_full()
            .child(self.weekday_row(cx, &days, true, gutter))
            .child(strip)
            .child(
                el().w_full()
                    .h((self.height - 120.0).max(120.0))
                    .scroll_y()
                    .child(row().w_full().child(gutter_col).child(stage)),
            )
    }

    /// An event of `day` in a list: its tone, its hours that day and its title.
    fn agenda_line(&self, cx: &Cx, e: &CalendarEntry, day: DateValue) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str();
        let (from, to) = e.span_on(day).unwrap_or((0, 0));
        let clock = |m: u16| format!("{:02}:{:02}", m / 60, m % 60);
        let mut line = row()
            .key(format!("{k}:event:{}:{}", e.id, day.to_iso()))
            .role(Role::Button)
            .label(e.title.clone())
            .w_full()
            .gap(t.spacing.s3)
            .pad_xy(t.spacing.s2, 6.0)
            .align(Align::Center)
            .radius(t.radii.small)
            .hover_fill(hover_surface(t, t.colors.raised))
            .child(el().size(8.0, 8.0).radius(4.0).fill(tone_color(t, e.tone)))
            .child(
                Text::new(format!("{}–{}", clock(from), clock(to)))
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .mono(true)
                    .build(cx)
                    .w(92.0)
                    .shrink(0.0),
            )
            .child(
                Text::new(e.title.clone())
                    .size(TypeSize::Sm)
                    .ink(TextInk::Strong)
                    .build(cx)
                    .min_w(0.0)
                    .grow(1.0),
            );
        if let Some(f) = self.event_press(&e.id) {
            line = pressable(t, line.on_press_with(f), false);
        }
        line
    }

    fn agenda(&self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let m = &self.model;
        let mut list = col().w_full().gap(t.spacing.s3);
        let mut any = false;
        for i in 0..i32::from(self.agenda_days) {
            let day = m.anchor.add_days(i);
            let events = m.events_on(day);
            if events.is_empty() {
                continue;
            }
            any = true;
            let mut group = col().w_full().gap(4.0).child(
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        Text::new(self.labels.weekday(day.weekday()))
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    )
                    .child(
                        marked(
                            Text::new(self.date_words(day))
                                .size(TypeSize::Sm)
                                .weight(TypeWeight::Semibold),
                            self.today == Some(day),
                        )
                        .build(cx),
                    ),
            );
            for e in events {
                group = group.child(self.agenda_line(cx, e, day));
            }
            list = list.child(group);
        }
        if !any {
            list = list.child(
                row()
                    .w_full()
                    .justify(Justify::Center)
                    .pad_xy(0.0, 24.0)
                    .child(
                        Text::new(self.labels.no_events.clone())
                            .size(TypeSize::Sm)
                            .ink(TextInk::Muted)
                            .build(cx),
                    ),
            );
        }
        el().w_full()
            .h((self.height - 96.0).max(120.0))
            .scroll_y()
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_over_days_is_one_bar_per_row_of_days_in_a_free_lane() {
        let sunday = DateValue::new(2026, 12, 13);
        let at = |d: i32, h: u8| CalendarTime::new(sunday.add_days(d), h, 0);
        let mut m = CalendarModel::new(sunday, Vec::new());
        m.events = vec![
            CalendarEntry::new("off", "Offsite", at(2, 9), at(4, 17)),
            CalendarEntry::new("conf", "Conference", at(6, 9), at(9, 17)),
            CalendarEntry::new("trip", "Trip", at(3, 9), at(5, 17)),
            CalendarEntry::new("one", "One day", at(1, 9), at(1, 17)),
            // Ends at midnight: touches its first day only.
            CalendarEntry::new("late", "Late", at(5, 20), at(6, 0)),
            // Past midnight but less than a day: its hours in each day, not a bar.
            CalendarEntry::new("night", "Night shift", at(4, 22), at(5, 1)),
        ];
        let week = |from: DateValue| (0..7).map(|d| from.add_days(d)).collect::<Vec<_>>();
        let bars = span_bars(&m, &week(sunday));
        let got: Vec<_> = bars
            .iter()
            .map(|b| (b.id.as_str(), b.first, b.last, b.lane, b.starts))
            .collect();
        assert_eq!(
            got,
            [
                ("off", 2, 4, 0, true),
                ("trip", 3, 5, 1, true),
                ("conf", 6, 6, 0, true)
            ]
        );
        // The next week the conference carries on, not starting there.
        let next = span_bars(&m, &week(sunday.add_days(7)));
        assert_eq!(
            next.iter()
                .map(|b| (b.id.as_str(), b.first, b.last, b.starts))
                .collect::<Vec<_>>(),
            [("conf", 0, 2, false)]
        );
    }

    #[test]
    fn a_step_remembers_its_way_and_a_new_view_has_none() {
        let mut m = CalendarModel::new(DateValue::new(2026, 12, 8), Vec::new());
        m.go(-1, 14);
        assert_eq!(m.step, -1);
        m.jump(DateValue::new(2026, 12, 20));
        assert_eq!(m.step, 1);
        m.set_view(CalendarView::Week);
        assert_eq!(m.step, 0);
    }

    #[test]
    fn overlapping_intervals_stand_side_by_side_and_groups_stay_apart() {
        // A and B overlap; C starts when A ends and fits under it; D stands alone.
        let spans = [(60, 120), (90, 180), (120, 150), (300, 360)];
        assert_eq!(interval_columns(&spans), [(0, 2), (1, 2), (0, 2), (0, 1)]);
        // Three at once need three columns; order of input does not matter.
        let spans = [(10, 50), (0, 100), (20, 30)];
        assert_eq!(interval_columns(&spans), [(1, 3), (0, 3), (2, 3)]);
        // An empty interval still takes a place; of two that start together the longer is left.
        assert_eq!(interval_columns(&[(5, 5), (5, 6)]), [(1, 2), (0, 2)]);
        assert!(interval_columns(&[]).is_empty());
    }

    #[test]
    fn minutes_snap_to_the_quarter_hour() {
        assert_eq!(snap_minutes(7.4, 15), 0);
        assert_eq!(snap_minutes(7.6, 15), 15);
        assert_eq!(snap_minutes(-23.0, 15), -30);
        assert_eq!(snap_minutes(f32::NAN, 15), 0);
    }

    #[test]
    fn times_cross_midnight_and_months() {
        let d = DateValue::new(2026, 12, 31);
        let t = CalendarTime::new(d, 23, 30).add_minutes(45);
        assert_eq!(
            (t.date, t.clock()),
            (DateValue::new(2027, 1, 1), "00:15".to_string())
        );
        assert_eq!(CalendarTime::new(d, 23, 30).minutes_to(t), 45);
        assert_eq!(
            days_between(DateValue::new(2024, 2, 28), DateValue::new(2024, 3, 1)),
            2
        );
        assert_eq!(day_number(DateValue::new(1970, 1, 1)), 0);
    }

    #[test]
    fn an_event_spans_each_day_it_touches() {
        let d = DateValue::new(2026, 3, 9);
        let e = CalendarEntry::new(
            "x",
            "X",
            CalendarTime::new(d, 22, 0),
            CalendarTime::new(d.add_days(1), 2, 0),
        );
        assert_eq!(e.span_on(d), Some((22 * 60, 1440)));
        assert_eq!(e.span_on(d.add_days(1)), Some((0, 120)));
        assert_eq!(e.span_on(d.add_days(2)), None);
        // Too short an event is a snap step long.
        let s = CalendarEntry::new(
            "y",
            "Y",
            CalendarTime::new(d, 9, 0),
            CalendarTime::new(d, 8, 0),
        );
        assert_eq!(s.start.minutes_to(s.end), 15);
    }

    #[test]
    fn the_model_steps_by_its_view_and_shows_a_sunday_first_week() {
        let mut m = CalendarModel::new(DateValue::new(2026, 1, 31), Vec::new());
        m.go(1, 14);
        assert_eq!(m.anchor, DateValue::new(2026, 2, 28));
        m.view = CalendarView::Week;
        m.go(-1, 14);
        assert_eq!(m.anchor, DateValue::new(2026, 2, 21));
        let days = m.visible_days();
        assert_eq!(
            (days[0], days[6]),
            (DateValue::new(2026, 2, 15), DateValue::new(2026, 2, 21))
        );
        m.view = CalendarView::Agenda;
        m.go(1, 10);
        assert_eq!(m.anchor, DateValue::new(2026, 3, 3));
    }
}
