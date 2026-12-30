//! Days at a glance: [`DatePresets`] beside a range calendar, [`WeekStrip`], [`DateTile`] and
//! [`YearInDays`].

use std::collections::HashMap;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, KeyEvent, Role, col, el, row, text, wrap_row};

use super::period::{DatePreset, week_start_of};
use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::date_picker::{CalendarLabels, CalendarMonth, DateValue};
use crate::date_range::DateRange;
use crate::date_range::DateRangeModel;
use crate::heatmap::{heat_cell, heat_scale, shade_of};
use crate::look::{
    Handler, Press, Pressing, Travel, hover, pressable, quick, scaled, selected_fill,
    selection_mark, solid_danger_fill, switch_in, tone_color,
};

/// The month, day and year of `d` in the app's words.
fn date_words(labels: &CalendarLabels, d: DateValue) -> String {
    format!("{} {} {}", d.day, labels.month(d.month), d.year)
}

/// Named ranges (today, the last 7 days, this month…) computed from a day the app gives, in a
/// list beside a range calendar: a press on a name picks its days and turns the calendar to
/// them; two presses in the calendar make a range of the person's own.
///
/// Up and Down move among the names, Enter or Space picks one; the calendar has its own keys.
pub struct DatePresets<S> {
    key: Key,
    label: String,
    model: DateRangeModel,
    get: fn(&mut S) -> &mut DateRangeModel,
    today: DateValue,
    first_weekday: u8,
    labels: CalendarLabels,
    presets: Vec<(DatePreset, String)>,
    on_change: Option<Handler<S, DateRange>>,
}

impl<S: 'static> DatePresets<S> {
    /// Ranges measured from `today`, keeping the choice in `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &DateRangeModel,
        get: fn(&mut S) -> &mut DateRangeModel,
        today: DateValue,
        labels: &CalendarLabels,
    ) -> DatePresets<S> {
        DatePresets {
            key: key.into(),
            label: label.into(),
            model: *model,
            get,
            today,
            first_weekday: 1,
            labels: labels.clone(),
            presets: Vec::new(),
            on_change: None,
        }
    }

    /// Adds a named range to the list, in the order they are added.
    pub fn preset(mut self, preset: DatePreset, name: impl Into<String>) -> Self {
        self.presets.push((preset, name.into()));
        self
    }

    /// The day weeks start on, for this week and last week (`0` = Sunday; default Monday).
    pub fn week_start(mut self, first_weekday: u8) -> Self {
        self.first_weekday = first_weekday % 7;
        self
    }

    /// Called with each new range, from the list or the calendar.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateRange) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let get = self.get;
        let value = self.model.value();
        let count = self.presets.len();
        let item_key = {
            let key = key.clone();
            move |i: usize| format!("{key}:preset:{i}")
        };
        // Two names can stand for the same days (this month, on its last day, and the last
        // 30): only the first is marked.
        let chosen = self
            .presets
            .iter()
            .position(|(p, _)| p.range(self.today, self.first_weekday) == value);
        let (list_w, cal_w) = (scaled(t, 132.0), scaled(t, 252.0));
        let mut list = col()
            .hover_group()
            .role(Role::Group)
            .label(self.label.clone())
            .w(list_w)
            .grow(1.0)
            .gap(2.0);
        for (i, (preset, name)) in self.presets.into_iter().enumerate() {
            let range = preset.range(self.today, self.first_weekday);
            let on = chosen == Some(i);
            let mut item = row()
                .key(item_key(i))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(name.clone())
                .selected(on)
                .h(scaled(t, 30.0))
                .shrink(0.0)
                .pad_xy(t.spacing.s2, 0.0)
                .align(Align::Center)
                .radius(t.radii.small)
                .animate(quick(t))
                // Under the mark too, which lets it through: a chosen row still answers.
                .hover_fill(hover(t));
            if on {
                item = item.child(selection_mark(
                    format!("{key}:mark"),
                    el().key(format!("{key}:mark"))
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .radius(t.radii.small)
                        .fill(selected_fill(t)),
                ));
            }
            item = item.child(
                text(name)
                    .font_size(t.text.sm.size)
                    .weight(if on {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.regular
                    })
                    .color(c.text_strong)
                    .wrap(false)
                    .max_lines(1)
                    .a11y_hidden(true),
            );
            let app = self.on_change.clone();
            item = item.on_press_with(move |s, a| {
                let m = get(s);
                let was = m.value();
                m.set(range);
                m.navigate(range.end.year, range.end.month);
                if range != was
                    && let Some(f) = &app
                {
                    f(s, a, range);
                }
            });
            let key_of = item_key.clone();
            item = item.on_key_with(move |_, a, ev: &KeyEvent| {
                let to = match ev.key.as_str() {
                    "ArrowDown" => (i + 1) % count,
                    "ArrowUp" => (i + count - 1) % count,
                    "Home" => 0,
                    "End" => count - 1,
                    _ => return false,
                };
                a.focus(key_of(to));
                true
            });
            list = list.child(pressable(t, item, false));
        }

        let (year, month) = self.model.visible();
        let mut cal = CalendarMonth::new(format!("{key}:cal"), year, month)
            .embedded(true)
            .labels(&self.labels)
            .today(Some(self.today))
            .level(self.model.level());
        cal = match self.model.pending() {
            Some(first) => cal.selected(Some(first)),
            None => cal.range(Some((value.start, value.end))),
        };
        let app = self.on_change.clone();
        cal = cal
            .on_select(move |s, a, day| {
                let was = get(s).value();
                if let Some(range) = get(s).pick_day(day)
                    && range != was
                    && let Some(f) = &app
                {
                    f(s, a, range);
                }
            })
            .on_navigate(move |s, _, (y, m)| get(s).navigate(y, m))
            .on_level(move |s, _, level| get(s).set_level(level));

        // Side by side where there is room, else the calendar under the names.
        card_frame(t, CardStyle::Panel, wrap_row())
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            // The two, the gap, the padding and the line.
            .max_w(list_w + cal_w + t.spacing.s3 * 3.0 + 2.0)
            .pad(t.spacing.s3)
            .gap(t.spacing.s3)
            .align(Align::Start)
            .child(list)
            .child(col().w(cal_w).shrink(0.0).child(cal.build(cx)))
    }
}

/// What a [`WeekStrip`] keeps: the day chosen and the week shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeekStripModel {
    selected: DateValue,
    shown: DateValue,
    turned: i8,
}

impl WeekStripModel {
    /// With `day` chosen, on its week.
    pub fn new(day: DateValue) -> WeekStripModel {
        WeekStripModel {
            selected: day,
            shown: day,
            turned: 0,
        }
    }

    /// The day chosen.
    pub fn selected(&self) -> DateValue {
        self.selected
    }

    /// A day of the week shown.
    pub fn shown(&self) -> DateValue {
        self.shown
    }

    /// Chooses `day` and shows its week.
    pub fn select(&mut self, day: DateValue) {
        self.selected = day;
        self.show(day);
    }

    /// Shows the week that holds `day`, sliding from the side it is on.
    pub fn show(&mut self, day: DateValue) {
        if day != self.shown {
            self.turned = if day > self.shown { 1 } else { -1 };
            self.shown = day;
        }
    }
}

/// A row of the seven days of a week, one of them chosen, that slides to the week before or
/// after. A dot marks the days the app names.
///
/// Left and Right choose the day before and after (into the next week), Page Up and Page Down
/// the same day a week on, Home and End the ends of the week.
pub struct WeekStrip<S> {
    key: Key,
    label: String,
    model: WeekStripModel,
    get: fn(&mut S) -> &mut WeekStripModel,
    labels: CalendarLabels,
    first_weekday: u8,
    today: Option<DateValue>,
    marked: Vec<DateValue>,
    on_change: Option<Handler<S, DateValue>>,
}

impl<S: 'static> WeekStrip<S> {
    /// The week of `model`, weeks starting on Monday.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &WeekStripModel,
        get: fn(&mut S) -> &mut WeekStripModel,
        labels: &CalendarLabels,
    ) -> WeekStrip<S> {
        WeekStrip {
            key: key.into(),
            label: label.into(),
            model: *model,
            get,
            labels: labels.clone(),
            first_weekday: 1,
            today: None,
            marked: Vec::new(),
            on_change: None,
        }
    }

    /// The day weeks start on (`0` = Sunday; default Monday).
    pub fn week_start(mut self, first_weekday: u8) -> Self {
        self.first_weekday = first_weekday % 7;
        self
    }

    /// Rings `day`.
    pub fn today(mut self, day: DateValue) -> Self {
        self.today = Some(day);
        self
    }

    /// The days that have something on them.
    pub fn marked(mut self, days: impl IntoIterator<Item = DateValue>) -> Self {
        self.marked = days.into_iter().collect();
        self
    }

    /// Called with each new day chosen.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateValue) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the strip.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let get = self.get;
        let first = week_start_of(self.model.shown, self.first_weekday);
        // The month most of the week is in.
        let middle = first.add_days(3);
        let title = format!("{} {}", self.labels.month(middle.month), middle.year);
        let nav = |name: &str, glyph: Builtin, label: &str, days: i32| {
            let to = self.model.shown.add_days(days);
            IconButton::new(format!("{key}:{name}"), label, glyph)
                .size(ButtonSize::Compact)
                .on_press(move |s, _| get(s).show(to))
                .build(cx)
        };
        let header = row()
            .w_full()
            .align(Align::Center)
            .child(
                text(title)
                    .key(format!("{key}:title"))
                    .grow(1.0)
                    .pad_xy(t.spacing.s2, 0.0)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(nav("prev", Builtin::ChevronLeft, &self.labels.previous, -7))
            .child(nav("next", Builtin::ChevronRight, &self.labels.next, 7));

        let mut days = row().w_full().gap(4.0).hover_group();
        for i in 0..7 {
            let day = first.add_days(i);
            let on = day == self.model.selected;
            let today = self.today == Some(day);
            let has = self.marked.contains(&day);
            let ink = if on { c.on_accent } else { c.text_strong };
            let soft = if on { c.on_accent } else { c.text_muted };
            let mut cell = col()
                .key(format!("{key}:day:{}", day.to_iso()))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(date_words(&self.labels, day))
                .selected(on)
                .w(0.0)
                .grow(1.0)
                .h(scaled(t, 56.0))
                .gap(2.0)
                .center()
                .align(Align::Center)
                .radius(t.radii.medium)
                .animate(quick(t));
            if on {
                cell = cell.child(selection_mark(
                    format!("{key}:mark"),
                    el().key(format!("{key}:mark"))
                        .absolute()
                        .left(0.0)
                        .right(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .radius(t.radii.medium)
                        .fill(c.accent),
                ));
            } else {
                cell = cell.hover_fill(hover(t));
                if today {
                    cell = cell.border(1.0, c.accent);
                }
            }
            cell = cell
                .child(
                    text(self.labels.weekday(day.weekday()).to_owned())
                        .font_size(t.text.xs.size)
                        .color(soft)
                        .wrap(false)
                        .a11y_hidden(true),
                )
                .child(
                    text(day.day.to_string())
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(ink)
                        .tabular_nums()
                        .a11y_hidden(true),
                )
                .child(el().size(4.0, 4.0).radius(2.0).fill(if has {
                    if on { c.on_accent } else { c.accent }
                } else {
                    weft::Color::TRANSPARENT
                }));
            let choose = |to: DateValue| {
                let app = self.on_change.clone();
                let was = self.model.selected;
                move |s: &mut S, a: &mut Act| {
                    get(s).select(to);
                    if to != was
                        && let Some(f) = &app
                    {
                        f(s, a, to);
                    }
                }
            };
            cell = cell.on_press_with(choose(day));
            let moves: [(&str, DateValue); 6] = [
                ("ArrowLeft", day.add_days(-1)),
                ("ArrowRight", day.add_days(1)),
                ("PageUp", day.add_days(-7)),
                ("PageDown", day.add_days(7)),
                ("Home", first),
                ("End", first.add_days(6)),
            ];
            let moves = moves.map(|(name, to)| (name, to, choose(to)));
            let base = key.clone();
            cell = cell.on_key_with(move |s, a, ev: &KeyEvent| {
                let name = match ev.key.as_str() {
                    "ArrowLeft" if a.rtl() => "ArrowRight",
                    "ArrowRight" if a.rtl() => "ArrowLeft",
                    k => k,
                };
                let Some((_, to, run)) = moves.iter().find(|m| m.0 == name) else {
                    return false;
                };
                run(s, a);
                a.focus(format!("{base}:day:{}", to.to_iso()));
                true
            });
            days = days.child(pressable(t, cell, false));
        }
        let week = super::page_in(
            format!("{key}:week:{}", first.to_iso()),
            self.model.turned,
            t,
            days,
        );
        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(t.spacing.s2)
            .child(header)
            // Cut only past the room a day's focus ring takes.
            .child(
                col()
                    .clip()
                    .pad(t.spacing.s1)
                    .margin(-t.spacing.s1)
                    .child(week),
            )
    }
}

/// A small tear-off calendar leaf of one day: its month on a band, its number large, and the
/// weekday under it when asked.
pub struct DateTile {
    key: Key,
    date: DateValue,
    labels: CalendarLabels,
    size: f32,
    weekday: bool,
}

impl DateTile {
    /// The leaf of `date`, in the app's month names.
    pub fn new(key: impl Into<Key>, date: DateValue, labels: &CalendarLabels) -> DateTile {
        DateTile {
            key: key.into(),
            date,
            labels: labels.clone(),
            size: 56.0,
            weekday: false,
        }
    }

    /// How wide it is, in px (default `56`, held to `40..=160`).
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.size = px.clamp(40.0, 160.0);
        }
        self
    }

    /// Writes the weekday under the number.
    pub fn weekday(mut self, on: bool) -> Self {
        self.weekday = on;
        self
    }

    /// Builds the tile.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let w = scaled(t, self.size);
        // The small words of a small leaf stop here.
        let least = scaled(t, 10.0);
        let d = self.date;
        let month = self.labels.month(d.month);
        // A band holds a short month: the first three letters of a longer name.
        let short: String = month.chars().take(3).collect();
        let mut name = date_words(&self.labels, d);
        if self.weekday && self.labels.has_weekdays() {
            name = format!("{} {name}", self.labels.weekday(d.weekday()));
        }
        let band = row()
            .w_full()
            .h((w * 0.34).round())
            .center()
            .align(Align::Center)
            .fill(solid_danger_fill(t))
            .child(
                text(short)
                    .font_size((w * 0.2).max(least))
                    .weight(t.text.weight.semibold)
                    .color(crate::look::ink_on_fill(solid_danger_fill(t)))
                    .wrap(false),
            );
        let mut body = col()
            .w_full()
            .center()
            .align(Align::Center)
            .pad_xy(0.0, 2.0)
            .child(
                text(d.day.to_string())
                    .font_size(w * 0.42)
                    .line_height((w * 0.5).round())
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .tabular_nums(),
            );
        if self.weekday {
            body = body.child(
                text(self.labels.weekday(d.weekday()).to_owned())
                    .font_size((w * 0.19).max(least))
                    .color(c.text_muted)
                    .wrap(false),
            );
        }
        let key = self.key.as_str().to_owned();
        // A new date turns the leaf.
        let leaf = switch_in(
            format!("{key}:leaf:{}", d.to_iso()),
            Travel::Swap,
            t,
            col().w_full().a11y_hidden(true).child(band).child(body),
        );
        col()
            .key(self.key)
            .role(Role::Image)
            .label(name)
            .w(w)
            .shrink(0.0)
            .radius(t.radii.medium)
            .clip()
            .fill(c.raised)
            .border(1.0, c.line)
            .child(leaf)
    }
}

/// What a day of a [`YearInDays`] says, from the day and its count.
type DayWords = Rc<dyn Fn(DateValue, u32) -> String>;

/// The days of one year, or of a [`span`](Self::span) such as the last twelve months, as a grid,
/// a column to a week, each shaded in five steps by its count against the busiest day, with the
/// months over it.
///
/// With [`on_change`](Self::on_change) it is one stop of the Tab key: Up and Down move a day,
/// Left and Right a week, Home and End to the first and last day shown, and a press
/// chooses a day.
pub struct YearInDays<S> {
    key: Key,
    label: String,
    days: DateRange,
    thresholds: Option<[u32; 4]>,
    labels: CalendarLabels,
    counts: HashMap<DateValue, u32>,
    first_weekday: u8,
    selected: Option<DateValue>,
    today: Option<DateValue>,
    tone: Tone,
    scale: Option<(String, String)>,
    words: Option<DayWords>,
    on_change: Option<Handler<S, DateValue>>,
}

impl<S: 'static> YearInDays<S> {
    /// The days of `year`, named `label` for assistive tools.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        year: i32,
        labels: &CalendarLabels,
    ) -> YearInDays<S> {
        let year = year.clamp(1, 9999);
        YearInDays {
            key: key.into(),
            label: label.into(),
            days: DateRange::new(DateValue::new(year, 1, 1), DateValue::new(year, 12, 31)),
            thresholds: None,
            labels: labels.clone(),
            counts: HashMap::new(),
            first_weekday: 1,
            selected: None,
            today: None,
            tone: Tone::Success,
            scale: None,
            words: None,
            on_change: None,
        }
    }

    /// The count of each day that has one.
    pub fn counts(mut self, counts: impl IntoIterator<Item = (DateValue, u32)>) -> Self {
        self.counts = counts.into_iter().collect();
        self
    }

    /// Shows these days in place of the whole year, and as many weeks as they take: the last
    /// twelve months, a quarter.
    pub fn span(mut self, days: DateRange) -> Self {
        self.days = days;
        self
    }

    /// The least count of each of the four shades, in place of quarters of the busiest day: the
    /// same count then has the same shade in every year. A count under the first is empty.
    pub fn thresholds(mut self, least: [u32; 4]) -> Self {
        self.thresholds = Some(least);
        self
    }

    /// The day weeks start on, the top row (`0` = Sunday; default Monday).
    pub fn week_start(mut self, first_weekday: u8) -> Self {
        self.first_weekday = first_weekday % 7;
        self
    }

    /// Outlines `day`.
    pub fn selected(mut self, day: Option<DateValue>) -> Self {
        self.selected = day;
        self
    }

    /// Rings `day`.
    pub fn today(mut self, day: DateValue) -> Self {
        self.today = Some(day);
        self
    }

    /// The colour of the shades (default the success tone).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Shows the five shades under the grid between these words.
    pub fn scale(mut self, less: impl Into<String>, more: impl Into<String>) -> Self {
        self.scale = Some((less.into(), more.into()));
        self
    }

    /// What a day says on hover and to tools; by default its date and count.
    pub fn day_words(mut self, f: impl Fn(DateValue, u32) -> String + 'static) -> Self {
        self.words = Some(Rc::new(f));
        self
    }

    /// Called with the day chosen by press or keys.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, DateValue) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let base = tone_color(t, self.tone);
        // A whole year, 53 columns of these, fits a card of a common width; they grow with the
        // words beside them.
        let (cell, gap) = (scaled(t, 10.0), scaled(t, 3.0));
        let pitch = cell + gap;
        let (first, last) = (self.days.start, self.days.end);
        let origin = week_start_of(first, self.first_weekday);
        let span = DateRange::new(origin, last).len_days() as i32;
        let weeks = (span + 6) / 7;
        let max = self
            .counts
            .iter()
            .filter(|(d, _)| self.days.contains(**d))
            .map(|(_, &n)| n)
            .max()
            .unwrap_or(0);
        let say = |d: DateValue| {
            let n = self.counts.get(&d).copied().unwrap_or(0);
            match &self.words {
                Some(f) => f(d, n),
                None => format!("{}: {n}", date_words(&self.labels, d)),
            }
        };

        let mut grid = row().gap(gap).align(Align::Start);
        let mut months = el().h(scaled(t, 16.0)).w(weeks as f32 * pitch - gap);
        for w in 0..weeks {
            let mut column = col().gap(gap).shrink(0.0);
            for i in 0..7 {
                let day = origin.add_days(w * 7 + i);
                if !self.days.contains(day) {
                    column = column.child(el().size(cell, cell));
                    continue;
                }
                // The month under way on the first day is named too, when the next one's name
                // leaves it room.
                if day.day == 1 || (day == first && day.day < 15) {
                    let name: String = self.labels.month(day.month).chars().take(3).collect();
                    months = months.child(
                        text(name)
                            .absolute()
                            .start(w as f32 * pitch)
                            .top(0.0)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .wrap(false),
                    );
                }
                let n = self.counts.get(&day).copied().unwrap_or(0);
                let lvl = shade_of(n, max, self.thresholds.as_ref());
                let words = say(day);
                let mut square = heat_cell::<S>(t, base, lvl, false)
                    .key(format!("{key}:day:{}", day.to_iso()))
                    .role(Role::Cell)
                    .label(words.clone())
                    .tooltip(words)
                    .size(cell, cell)
                    .radius(2.5);
                if self.selected == Some(day) {
                    square = square.border(2.0, c.text_strong);
                } else if self.today == Some(day) {
                    square = square.border(1.5, c.accent);
                }
                if let Some(f) = &self.on_change {
                    let (f, root) = (Rc::clone(f), key.clone());
                    square = square
                        .cursor(weft::Cursor::Pointer)
                        .on_press_with(move |s, a| {
                            a.focus(root.clone());
                            f(s, a, day);
                        });
                }
                column = column.child(square);
            }
            grid = grid.child(column);
        }

        // Every other row is named, so the words do not crowd.
        let mut side = col().gap(gap).shrink(0.0).a11y_hidden(true);
        // As high as the months and the room under them.
        side = side.child(el().h(scaled(t, 16.0) + 4.0 - gap));
        for i in 0..7u8 {
            let mut slot = row().h(cell).align(Align::Center);
            if i % 2 == 0 {
                slot = slot.child(
                    text(self.labels.weekday(self.first_weekday + i).to_owned())
                        .font_size(scaled(t, 10.0))
                        .color(c.text_muted)
                        .wrap(false),
                );
            }
            side = side.child(slot);
        }
        // As wide as the grid (and the scale at least), so the scale ends where the grid does.
        let grid_w = weeks as f32 * pitch - gap;
        let mut plot = col()
            .w(0.0)
            .grow(1.0)
            .max_w(grid_w.max(scaled(t, 160.0)))
            .gap(t.spacing.s2)
            .child(
                col()
                    .w_full()
                    .scroll_x()
                    .hide_bar_x()
                    .child(col().gap(4.0).shrink(0.0).child(months).child(grid)),
            );
        if let Some((less, more)) = &self.scale {
            plot = plot.child(heat_scale(cx, base, less, more));
        }
        let body = row()
            .w_full()
            .gap(t.spacing.s2)
            .align(Align::Start)
            .child(side)
            .child(plot);

        let cursor = self
            .selected
            .filter(|d| self.days.contains(*d))
            .or(self.today.filter(|d| self.days.contains(*d)))
            .unwrap_or(first);
        let mut root = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .value_text(say(cursor))
            .w_full()
            .child(body);
        if let Some(f) = self.on_change {
            let selected = self.selected;
            // The frame of the one stop stands off the words and the scale.
            root = root.pad(t.spacing.s2).radius(t.radii.medium);
            root = root.focusable().focus_ring(c.focus_ring).on_key_with(
                move |s, a, ev: &KeyEvent| {
                    let ahead = if a.rtl() { -1 } else { 1 };
                    let to = match ev.key.as_str() {
                        "ArrowUp" => cursor.add_days(-1),
                        "ArrowDown" => cursor.add_days(1),
                        "ArrowLeft" => cursor.add_days(-7 * ahead),
                        "ArrowRight" => cursor.add_days(7 * ahead),
                        "Home" => first,
                        "End" => last,
                        "Enter" | "Space" | " " => cursor,
                        _ => return false,
                    };
                    // The first key on a grid with no day chosen chooses where it stands.
                    let to = if selected.is_none() { cursor } else { to }.clamp(first, last);
                    a.scroll_into_view(format!("{key}:day:{}", to.to_iso()));
                    f(s, a, to);
                    true
                },
            );
        }
        root
    }
}
