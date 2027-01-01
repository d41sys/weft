//! [`CalendarSchedule`]: a day or a week of timed events on an hour grid.

use std::cell::Cell;
use std::rc::Rc;

use weft::{
    Act, Align, Color, ColorExt, Cursor, Cx, Direction, DragPhase, El, Family, Justify, Key, Role,
    TextAlign, col, el, row, text,
};

use crate::calendar::{CalendarEntry, SNAP_MINUTES, interval_columns, snap_minutes};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{
    Handler, Press, Pressing, hover_surface, pressable, solid_danger_fill, tone_color, tone_ink,
    tone_tint,
};

/// A column of a [`CalendarSchedule`]: one day, headed by its weekday and its date, both written
/// by the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleDay {
    /// The weekday, short (`"Mon"`).
    pub weekday: String,
    /// The date in the month (`"7"`).
    pub date: String,
    /// Whether this is today: its date is marked and its column tinted.
    pub today: bool,
}

impl ScheduleDay {
    /// A day headed `weekday` over `date`.
    pub fn new(weekday: impl Into<String>, date: impl Into<String>) -> ScheduleDay {
        ScheduleDay {
            weekday: weekday.into(),
            date: date.into(),
            today: false,
        }
    }

    /// Marks the day as today.
    pub fn today(mut self, on: bool) -> Self {
        self.today = on;
        self
    }
}

/// One timed event on a [`CalendarSchedule`].
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarEvent {
    /// What the app knows the event by; [`CalendarSchedule::on_select`] gives it back.
    pub id: String,
    /// The column of the event's day, from 0.
    pub day: usize,
    /// When it starts, in hours from midnight (`9.5` is 09:30).
    pub start: f32,
    /// When it ends, in hours from midnight.
    pub end: f32,
    /// Its title.
    pub title: String,
    /// A second line under the time (a room, a call link), when there is room for it.
    pub detail: Option<String>,
    /// The colour of its bar and its tint.
    pub tone: Tone,
}

impl CalendarEvent {
    /// An event `id` on column `day` from `start` to `end` (hours from midnight).
    pub fn new(
        id: impl Into<String>,
        day: usize,
        start: f32,
        end: f32,
        title: impl Into<String>,
    ) -> CalendarEvent {
        let start = if start.is_finite() {
            start.clamp(0.0, 24.0)
        } else {
            0.0
        };
        let end = if end.is_finite() {
            end.clamp(start, 24.0)
        } else {
            start
        };
        CalendarEvent {
            id: id.into(),
            day,
            start,
            end,
            title: title.into(),
            detail: None,
            tone: Tone::Accent,
        }
    }

    /// Sets the colour of the event.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the line under the time.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Converts a timed [`CalendarEntry`] (from [`Calendar`](crate::Calendar)) placed on column
    /// `day` into a [`CalendarEvent`], sharing the same time representation and tone.
    pub fn from_entry(day: usize, entry: &CalendarEntry) -> CalendarEvent {
        CalendarEvent::new(
            entry.id.clone(),
            day,
            f32::from(entry.start.minute) / 60.0,
            f32::from(entry.end.minute) / 60.0,
            entry.title.clone(),
        )
        .tone(entry.tone)
    }
}

/// Snaps `hours` (from midnight) to the shared 15-minute calendar grid (`snap_minutes`), clamped
/// to `[first, last]`.
pub fn snap_schedule_hour(hours: f32, first: f32, last: f32) -> f32 {
    if !hours.is_finite() {
        return first;
    }
    let mins = snap_minutes(hours * 60.0, SNAP_MINUTES);
    (mins as f32 / 60.0).clamp(first, last)
}

type MoveHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, usize, f32, f32)>;
type ResizeHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, f32, f32)>;
type SlotHandler<S> = Rc<dyn Fn(&mut S, &mut Act, usize, f32)>;

/// A time as a 24-hour clock writes it: `9.5` is `09:30`.
fn clock(hours: f32) -> String {
    let minutes = (hours * 60.0).round() as i32;
    format!(
        "{:02}:{:02}",
        minutes.div_euclid(60),
        minutes.rem_euclid(60)
    )
}

type TimeFormat = Rc<dyn Fn(f32) -> String>;

/// How wide the hour column is.
const GUTTER_W: f32 = 56.0;
/// The narrowest a day column gets before the days scroll sideways.
const MIN_DAY_W: f32 = 96.0;
/// The narrowest an event gets beside the others it overlaps: a day with more of them side by
/// side is wider, so their titles stay readable.
const MIN_LANE_W: f32 = 72.0;
/// Room above the first hour line, for its label.
const TOP_PAD: f32 = 10.0;

/// The events of each of the days, each with its lane and how many lanes its group has.
fn placed(
    events: &[CalendarEvent],
    days: usize,
    (first, last): (f32, f32),
) -> Vec<Vec<(&CalendarEvent, usize, usize)>> {
    (0..days)
        .map(|d| {
            let on_day: Vec<&CalendarEvent> = events
                .iter()
                .filter(|e| e.day == d && e.end > first && e.start < last)
                .collect();
            let spans: Vec<(u32, u32)> = on_day
                .iter()
                .map(|e| ((e.start * 60.0) as u32, (e.end * 60.0) as u32))
                .collect();
            on_day
                .into_iter()
                .zip(interval_columns(&spans))
                .map(|(e, (lane, lanes))| (e, lane, lanes))
                .collect()
        })
        .collect()
}

/// The widths of the days these events are on, in `room`: a day with events side by side gets
/// room for each.
fn widths_for(placed: &[Vec<(&CalendarEvent, usize, usize)>], room: f32) -> Vec<f32> {
    let least: Vec<f32> = placed
        .iter()
        .map(|p| {
            let lanes = p.iter().map(|&(_, _, n)| n).max().unwrap_or(1);
            (lanes as f32 * MIN_LANE_W).max(MIN_DAY_W)
        })
        .collect();
    day_widths(&least, room)
}

/// The day at `x` from the start of the first one when event `i` is on it: an event that leaves
/// a day or comes to one can change how wide it is, and so which day is at `x`.
fn day_under(
    events: &mut [CalendarEvent],
    i: usize,
    x: f32,
    days: usize,
    hours: (f32, f32),
    room: f32,
) -> usize {
    for _ in 0..days {
        let mut end = 0.0;
        let under = widths_for(&placed(events, days, hours), room)
            .iter()
            .position(|w| {
                end += w;
                x < end
            })
            .unwrap_or(days - 1);
        if under == events[i].day {
            break;
        }
        events[i].day = under;
    }
    events[i].day
}

/// What an event needs to know of the grid it is dragged on.
struct Grid {
    first: f32,
    last: f32,
    hour_h: f32,
    days: usize,
    /// How much room the days have together before they scroll.
    room: f32,
    /// All the events, when they can be moved.
    events: Option<Rc<[CalendarEvent]>>,
}

/// The widths of the days, from the least each needs: what the room has, shared as evenly as
/// those least widths let it be; the least widths when the room has less than they add up to.
fn day_widths(least: &[f32], room: f32) -> Vec<f32> {
    let mut wide = vec![false; least.len()];
    loop {
        let (mut left, mut free) = (room, 0usize);
        for (w, &is) in least.iter().zip(&wide) {
            if is {
                left -= w;
            } else {
                free += 1;
            }
        }
        if free == 0 {
            break;
        }
        let share = left / free as f32;
        let mut more = false;
        for (w, is) in least.iter().zip(wide.iter_mut()) {
            if !*is && *w > share {
                *is = true;
                more = true;
            }
        }
        if !more {
            return least
                .iter()
                .zip(&wide)
                .map(|(&w, &is)| if is { w } else { share.floor() })
                .collect();
        }
    }
    least.to_vec()
}

/// A day or a week of timed events on an hour grid: a column per day under a header of
/// weekdays and dates, the hours down the side, and each event a block from its start to its
/// end with a bar of its colour, its title and its time. Events that overlap sit side by side
/// ([`interval_columns`](crate::interval_columns)).
///
/// Compared with [`Calendar`](crate::Calendar) (the full stateful Month / Week / Day / Agenda
/// module with its own [`CalendarModel`](crate::CalendarModel)), `CalendarSchedule` is the
/// lighter controlled hour-grid primitive: callers own the days and events directly and wire
/// optional [`on_move`](Self::on_move), [`on_resize`](Self::on_resize), and
/// [`on_slot_press`](Self::on_slot_press) callbacks for direct manipulation.
pub struct CalendarSchedule<S> {
    key: Key,
    label: String,
    days: Vec<ScheduleDay>,
    events: Vec<CalendarEvent>,
    hours: (u8, u8),
    hour_h: f32,
    height: f32,
    now: Option<(usize, f32)>,
    selected: Option<String>,
    time_format: Option<TimeFormat>,
    on_select: Option<Handler<S, String>>,
    on_move: Option<MoveHandler<S>>,
    on_resize: Option<ResizeHandler<S>>,
    on_slot_press: Option<SlotHandler<S>>,
}

impl<S: 'static> CalendarSchedule<S> {
    /// A schedule named `label` (for tools) of `days`, with `events` placed on them.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        days: impl IntoIterator<Item = ScheduleDay>,
        events: impl IntoIterator<Item = CalendarEvent>,
    ) -> CalendarSchedule<S> {
        CalendarSchedule {
            key: key.into(),
            label: label.into(),
            days: days.into_iter().collect(),
            events: events.into_iter().collect(),
            hours: (8, 18),
            hour_h: 52.0,
            height: 440.0,
            now: None,
            selected: None,
            time_format: None,
            on_select: None,
            on_move: None,
            on_resize: None,
            on_slot_press: None,
        }
    }

    /// The hours shown, from `first` to `last` (`8, 18` unless told otherwise).
    pub fn hours(mut self, first: u8, last: u8) -> Self {
        let first = first.min(23);
        self.hours = (first, last.clamp(first + 1, 24));
        self
    }

    /// How tall an hour is, px (52 unless told otherwise).
    pub fn hour_height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.hour_h = px.clamp(24.0, 160.0);
        }
        self
    }

    /// How tall the schedule is, px; the hours scroll inside it (440 unless told otherwise).
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.max(160.0);
        }
        self
    }

    /// Draws the line of the time now across column `day`, at `hours` from midnight.
    pub fn now(mut self, day: usize, hours: f32) -> Self {
        self.now = hours.is_finite().then_some((day, hours));
        self
    }

    /// The event shown as selected.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// How a time is written (`09:30` unless told otherwise): `hours` is from midnight.
    pub fn time_format(mut self, f: impl Fn(f32) -> String + 'static) -> Self {
        self.time_format = Some(Rc::new(f));
        self
    }

    /// Runs with the id of an event when it is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Runs with `(id, new_day, new_start, new_end)` (snapped to 15-minute increments) when an
    /// event is dragged across hours or day columns.
    pub fn on_move(
        mut self,
        f: impl Fn(&mut S, &mut Act, String, usize, f32, f32) + 'static,
    ) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Runs with `(id, new_start, new_end)` (snapped to 15-minute increments) when an event's top
    /// or bottom edge is dragged.
    pub fn on_resize(mut self, f: impl Fn(&mut S, &mut Act, String, f32, f32) + 'static) -> Self {
        self.on_resize = Some(Rc::new(f));
        self
    }

    /// Runs with `(day, hour)` (snapped to 30-minute slots) when an empty hour slot is clicked.
    pub fn on_slot_press(mut self, f: impl Fn(&mut S, &mut Act, usize, f32) + 'static) -> Self {
        self.on_slot_press = Some(Rc::new(f));
        self
    }

    /// Builds the schedule element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let scroll_key = format!("{key}:scroll");
        let fmt = |h: f32| match &self.time_format {
            Some(f) => f(h),
            None => clock(h),
        };
        let (first, last) = (f32::from(self.hours.0), f32::from(self.hours.1));
        let hour_h = self.hour_h;
        let body_h = (last - first) * hour_h + TOP_PAD * 2.0;
        let y_of = |h: f32| TOP_PAD + (h.clamp(first, last) - first) * hour_h;
        // Where the events of each day go: their lane and how many lanes their group has.
        let placed = placed(&self.events, self.days.len(), (first, last));
        // The days share the width the view has, a day with events side by side getting room
        // for each, and scroll sideways under the hours, which stay at the start, when they do
        // not fit.
        let (offset, view_w) = cx.horizontal_viewport(&scroll_key).unwrap_or((0.0, 0.0));
        let grid = Grid {
            first,
            last,
            hour_h,
            days: self.days.len(),
            room: view_w - GUTTER_W,
            events: (self.on_move.as_ref()).map(|_| self.events.as_slice().into()),
        };
        let day_ws = widths_for(&placed, grid.room);
        let content_w = GUTTER_W + day_ws.iter().sum::<f32>();
        let pin = match cx.direction() {
            Some(Direction::Rtl) => -offset,
            _ => offset,
        };

        let surface = c.raised;
        let line = c.line;
        let soft_line = c.line.with_alpha(c.line.a * 0.5);

        // The header: a blank corner over the hours, then each day.
        let mut header = row()
            .key(format!("{key}:head"))
            .w(content_w)
            .h(48.0)
            .fill(surface)
            .child(
                el().w(GUTTER_W)
                    .h_full()
                    .shrink(0.0)
                    .fill(surface)
                    .translate(pin, 0.0)
                    .z_index(2),
            );
        for (i, day) in self.days.iter().enumerate() {
            let date = if day.today {
                row()
                    .h(24.0)
                    .min_w(24.0)
                    .pad_xy(6.0, 0.0)
                    .radius(t.radii.pill)
                    .fill(c.accent)
                    .center()
                    .child(
                        text(day.date.clone())
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(c.on_accent)
                            .tabular_nums(),
                    )
            } else {
                row().h(24.0).center().child(
                    text(day.date.clone())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .tabular_nums(),
                )
            };
            header = header.child(
                row()
                    .key(format!("{key}:day{i}"))
                    .w(day_ws[i])
                    .shrink(0.0)
                    .h_full()
                    .gap(6.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .child(
                        text(day.weekday.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(if day.today {
                                c.text_strong
                            } else {
                                c.text_muted
                            }),
                    )
                    .child(date),
            );
        }
        let header = col()
            .w(content_w)
            .sticky_top()
            .fill(surface)
            .child(header)
            .child(el().w_full().h(1.0).fill(line));

        // The hours down the side.
        let mut gutter = el()
            .w(GUTTER_W)
            .h(body_h)
            .shrink(0.0)
            .fill(surface)
            .translate(pin, 0.0)
            .z_index(1);
        for h in self.hours.0..=self.hours.1 {
            // The hour the time now covers is not written under it.
            if self
                .now
                .is_some_and(|(_, now)| (now - f32::from(h)).abs() < 0.3)
            {
                continue;
            }
            let y = y_of(f32::from(h));
            gutter = gutter.child(
                text(fmt(f32::from(h)))
                    .absolute()
                    .start(0.0)
                    .end(10.0)
                    .top(y - t.text.xs.line * 0.5)
                    .text_align(TextAlign::End)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .tabular_nums()
                    .unselectable(),
            );
        }

        // Each day: its column of lines, its events and, on its day, the line of now.
        let mut days = row().h(body_h);
        let mut day_start = 0.0;
        for (d, (day, placed)) in self.days.iter().zip(placed).enumerate() {
            let day_w = day_ws[d];
            let mut column = el().w(day_w).shrink(0.0).h_full();
            if day.today {
                column = column.fill(c.accent.with_alpha(0.035));
            }
            column = column.child(
                el().absolute()
                    .start(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .w(1.0)
                    .fill(line),
            );
            for h in self.hours.0..=self.hours.1 {
                let y = y_of(f32::from(h));
                column = column.child(el().absolute().start(0.0).end(0.0).top(y).h(1.0).fill(line));
                if h < self.hours.1 {
                    column = column.child(
                        el().absolute()
                            .start(0.0)
                            .end(0.0)
                            .top(y + hour_h * 0.5)
                            .h(1.0)
                            .fill(soft_line),
                    );
                    if let Some(cb) = &self.on_slot_press {
                        for half in 0..2 {
                            let slot_h = f32::from(h) + half as f32 * 0.5;
                            let cb = Rc::clone(cb);
                            column = column.child(
                                el().key(format!("{key}:slot:{d}:{h}:{half}"))
                                    .absolute()
                                    .start(1.0)
                                    .end(1.0)
                                    .top(y + half as f32 * hour_h * 0.5)
                                    .h(hour_h * 0.5)
                                    .animate(crate::look::quick(t))
                                    .hover_fill(c.accent.with_alpha(0.06))
                                    .cursor(Cursor::Pointer)
                                    .on_press_with(move |s, a| cb(s, a, d, slot_h)),
                            );
                        }
                    }
                }
            }
            for (ev, lane, lanes) in placed {
                let top = y_of(ev.start);
                let h = (y_of(ev.end) - top).max(18.0);
                // A block beside others has room for its title only.
                let narrow = lanes > 1 && day_w / (lanes as f32) < 84.0;
                // Its lane and no more of the day, so that what is beside it takes the pointer. 2 px
                // are between lanes, 2 before the first and 3 after the last.
                let lane_w = (day_w - 3.0) / lanes as f32;
                let start = 2.0 + lane as f32 * lane_w;
                let block = self.event(cx, &key, ev, h, narrow, &fmt, &grid, day_start + start);
                let slot = row()
                    .absolute()
                    .start(start)
                    .w((lane_w - 2.0).max(0.0))
                    .top(top + 1.0)
                    .h(h - 2.0)
                    .child(block);
                column = column.child(slot);
            }
            if let Some((now_day, now_h)) = self.now
                && now_day == d
                && now_h >= first
                && now_h <= last
            {
                let y = y_of(now_h);
                column = column
                    .child(
                        el().key(format!("{key}:now"))
                            .absolute()
                            .start(0.0)
                            .end(0.0)
                            .top(y - 1.0)
                            .h(2.0)
                            .fill(c.danger)
                            .z_index(1),
                    )
                    .child(
                        el().absolute()
                            .start(-5.0)
                            .top(y - 5.0)
                            .size(10.0, 10.0)
                            .radius(5.0)
                            .fill(c.danger)
                            .z_index(1),
                    );
            }
            days = days.child(column);
            day_start += day_w;
        }
        let mut body = row().w(content_w).h(body_h).child(gutter).child(days);
        if let Some((_, now_h)) = self.now
            && now_h >= first
            && now_h <= last
        {
            // The time now, in the hours, over the hour it falls in.
            body = body.child(
                row()
                    .absolute()
                    .start(offset)
                    .top(y_of(now_h) - 9.0)
                    .w(GUTTER_W - 4.0)
                    .h(18.0)
                    .justify(Justify::End)
                    .z_index(2)
                    .child(
                        row()
                            .h(18.0)
                            .pad_xy(5.0, 0.0)
                            .radius(t.radii.pill)
                            .fill(solid_danger_fill(t))
                            .center()
                            .child(
                                text(fmt(now_h))
                                    .family(Family::Mono)
                                    .font_size(t.text.xs.size)
                                    .weight(t.text.weight.semibold)
                                    .color(Color::WHITE)
                                    .tabular_nums()
                                    .unselectable(),
                            ),
                    ),
            );
        }

        let grid = col()
            .key(scroll_key)
            .w_full()
            .h(self.height)
            .scroll()
            .child(col().w(content_w).child(header).child(body));
        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(self.label)
            .w_full()
            .fill(surface)
            .clip()
            .child(grid)
    }

    /// The block of an event `h` px tall: a bar of its colour at its start, its title, and its
    /// time and detail when there is room (a `narrow` block, beside others, has only its title,
    /// on as many lines as it has room for).
    #[allow(clippy::too_many_arguments)]
    fn event(
        &self,
        cx: &Cx,
        key: &str,
        ev: &CalendarEvent,
        h: f32,
        narrow: bool,
        fmt: &dyn Fn(f32) -> String,
        grid: &Grid,
        // How far its block is from the start of the first day.
        left: f32,
    ) -> El<S> {
        let &Grid {
            first,
            last,
            hour_h,
            days,
            room,
            ..
        } = grid;
        let t = cx.theme();
        let c = &t.colors;
        let is_sel = self.selected.as_deref() == Some(ev.id.as_str());
        let tone = tone_color(t, ev.tone);
        let tint = c.raised.mix(
            tone_tint(t, ev.tone).with_alpha(1.0),
            tone_tint(t, ev.tone).a,
        );
        let fill = if is_sel { tint.mix(tone, 0.22) } else { tint };
        let when = format!("{}–{}", fmt(ev.start), fmt(ev.end));
        let line_h = t.text.xs.line;
        // Rows of text the block has room for, under 4 px of padding top and bottom.
        let rows = ((h - 8.0) / line_h).floor().max(1.0) as u32;
        let mut words = col().w(0.0).grow(1.0).min_w(0.0).gap(0.0).child(
            text(ev.title.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong)
                // A title breaks between its words, on the lines the block has room for.
                .max_lines(if narrow {
                    rows.min(3)
                } else if rows < 3 {
                    1
                } else {
                    2
                }),
        );
        if rows >= 2 && !narrow {
            words = words.child(
                text(when.clone())
                    .font_size(t.text.xs.size)
                    .color(tone_ink(t, ev.tone))
                    .tabular_nums()
                    .max_lines(1),
            );
        }
        if rows >= 4
            && !narrow
            && let Some(detail) = &ev.detail
        {
            words = words.child(
                text(detail.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .max_lines(1),
            );
        }
        let mut block = row()
            .key(format!("{key}:ev:{}", ev.id))
            .role(Role::Button)
            .label(format!("{}, {when}", ev.title))
            .selected(is_sel)
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .radius(t.radii.small)
            .fill(fill)
            .hover_fill(hover_surface(t, fill))
            .border(1.0, if is_sel { tone } else { tone.with_alpha(0.0) })
            .clip()
            .gap(if narrow { 4.0 } else { 6.0 })
            .pad_end(if narrow { 3.0 } else { 6.0 })
            .press(t, Press::Card)
            .child(el().w(3.0).h_full().shrink(0.0).fill(tone))
            .child(words.pad_xy(0.0, 3.0));
        let tip = match &ev.detail {
            Some(d) => format!("{} · {when} · {d}", ev.title),
            None => format!("{} · {when}", ev.title),
        };
        block = block.tooltip(tip);
        if let Some(f) = &self.on_select {
            let f = Rc::clone(f);
            let id = ev.id.clone();
            block = block.on_press_with(move |s, a| f(s, a, id.clone()));
        }
        if let Some((mv, events)) = self.on_move.as_ref().zip(grid.events.as_ref())
            && let Some(i) = events.iter().position(|e| e.id == ev.id)
        {
            let (mv, events) = (Rc::clone(mv), Rc::clone(events));
            let dur = (ev.end - ev.start).max(0.25);
            // Where the press was, from the start of the first day.
            let pressed = Cell::new(0.0);
            block = block
                .cursor(Cursor::Grab)
                .on_drag_from_press(move |s, a, drag| {
                    let (at, across) = if drag.rtl {
                        (drag.size.w - drag.at.x, -drag.dx)
                    } else {
                        (drag.at.x, drag.dx)
                    };
                    if drag.phase == DragPhase::Start {
                        pressed.set(left + at);
                        return;
                    }
                    let mut moved = events.to_vec();
                    let e = &mut moved[i];
                    let latest = (last - dur).max(first);
                    e.start = snap_schedule_hour(e.start + drag.dy / hour_h, first, latest);
                    e.end = (e.start + dur).min(last);
                    let (id, start, end) = (e.id.clone(), e.start, e.end);
                    let x = pressed.get() + across;
                    let day = day_under(&mut moved, i, x, days, (first, last), room);
                    mv(s, a, id, day, start, end);
                });
        }
        if let Some(rz) = &self.on_resize {
            let rz_top = Rc::clone(rz);
            let rz_bot = Rc::clone(rz);
            let id_top = ev.id.clone();
            let id_bot = ev.id.clone();
            let orig_start = ev.start;
            let orig_end = ev.end;
            let top_handle = el()
                .key(format!("{key}:ev:{}:resize-top", ev.id))
                .absolute()
                .left(0.0)
                .right(0.0)
                .top(0.0)
                .h(6.0)
                .cursor(Cursor::ResizeY)
                .a11y_hidden(true)
                .on_drag_from_press(move |s, a, drag| {
                    if !matches!(drag.phase, DragPhase::Move | DragPhase::End) {
                        return;
                    }
                    let next_start = snap_schedule_hour(
                        orig_start + drag.dy / hour_h,
                        first,
                        (orig_end - 0.25).max(first),
                    );
                    rz_top(s, a, id_top.clone(), next_start, orig_end);
                });
            let bot_handle = el()
                .key(format!("{key}:ev:{}:resize-bottom", ev.id))
                .absolute()
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .h(6.0)
                .cursor(Cursor::ResizeY)
                .a11y_hidden(true)
                .on_drag_from_press(move |s, a, drag| {
                    if !matches!(drag.phase, DragPhase::Move | DragPhase::End) {
                        return;
                    }
                    let next_end = snap_schedule_hour(
                        orig_end + drag.dy / hour_h,
                        (orig_start + 0.25).min(last),
                        last,
                    );
                    rz_bot(s, a, id_bot.clone(), orig_start, next_end);
                });
            block = block.child(top_handle).child(bot_handle);
        }
        pressable(t, block, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_writes_hours_and_minutes() {
        assert_eq!(clock(9.5), "09:30");
        assert_eq!(clock(13.25), "13:15");
        assert_eq!(clock(24.0), "24:00");
    }

    #[test]
    fn a_day_with_events_side_by_side_is_as_wide_as_their_lanes_need() {
        let least = [2.0 * MIN_LANE_W, MIN_DAY_W, MIN_DAY_W];
        // Room for more: the days without lanes share what the wide one leaves.
        let room = 2.0 * MIN_LANE_W + 200.0;
        assert_eq!(day_widths(&least, room), [2.0 * MIN_LANE_W, 100.0, 100.0]);
        // Room for every day to be equal and wider than it needs.
        assert_eq!(day_widths(&least, 600.0), [200.0, 200.0, 200.0]);
        // Too little room: each day at its least, and the days scroll.
        assert_eq!(day_widths(&least, 100.0), least);
    }

    #[test]
    fn a_drag_finds_the_day_it_is_over_when_days_change_their_width() {
        let event = |id: &str, day| CalendarEvent::new(id, day, 9.0, 10.0, id);
        // Two side by side on day 0, which is 144 wide for it; the others are 96.
        let week = [event("a", 0), event("b", 0), event("c", 3)];
        let day = |x: f32| {
            let mut events = week.to_vec();
            let day = day_under(&mut events, 0, x, 5, (8.0, 18.0), 0.0);
            // And what it gives is drawn under `x`.
            let widths = widths_for(&placed(&events, 5, (8.0, 18.0)), 0.0);
            let start: f32 = widths[..day].iter().sum();
            let inside = (start..start + widths[day]).contains(&x);
            assert!(inside || !(0.0..480.0).contains(&x), "{x}: {day}");
            day
        };
        for x in 0..600 {
            day(x as f32);
        }
        assert_eq!([10.0, 143.0, 145.0, 200.0, 300.0].map(day), [0, 0, 1, 2, 3]);
        assert_eq!([-50.0, 9_999.0].map(day), [0, 4]);
    }

    #[test]
    fn snap_schedule_hour_uses_15_min_increments_and_clamps() {
        assert_eq!(snap_schedule_hour(9.1, 8.0, 18.0), 9.0);
        assert_eq!(snap_schedule_hour(9.2, 8.0, 18.0), 9.25);
        assert_eq!(snap_schedule_hour(6.0, 8.0, 18.0), 8.0);
        assert_eq!(snap_schedule_hour(22.0, 8.0, 18.0), 18.0);
    }
}
