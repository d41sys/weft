//! [`MonthPicker`], [`QuarterPicker`], [`YearPicker`] and [`WeekPicker`]: a page of periods to
//! pick one of, or a range of them, inline or in a popover under a field.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, Direction, El, Key, KeyEvent, Role, Theme, col, el, icon, row,
    text,
};

use super::period::{MonthValue, Period, QuarterValue, WeekValue, YearValue};
use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::date_picker::{CalendarLabels, DateValue, calendar_overlay};
use crate::input_shell::InputShell;
use crate::look::{Handler, Press, Pressing, hover, quick, scaled, tone_tint};

/// The words of the period pickers: the calendar's (months, weekdays, the buttons to the page
/// before and after, the calendar's name), and the names of the quarters and of a week. The kit
/// has none of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeriodLabels {
    /// Months, weekdays and button names.
    pub calendar: CalendarLabels,
    /// The four quarters, first to last.
    pub quarters: [String; 4],
    /// The word for a week, written before its number.
    pub week: String,
}

impl PeriodLabels {
    /// The calendar's words with the names of the quarters and the word for a week.
    pub fn new<Q: Into<String>>(
        calendar: CalendarLabels,
        quarters: [Q; 4],
        week: impl Into<String>,
    ) -> PeriodLabels {
        PeriodLabels {
            calendar,
            quarters: quarters.map(Into::into),
            week: week.into(),
        }
    }
}

/// How a period reads, in the app's words.
pub(super) trait Worded: Period {
    fn words(self, labels: &PeriodLabels) -> String;
}

impl Worded for MonthValue {
    fn words(self, l: &PeriodLabels) -> String {
        format!("{} {}", l.calendar.month(self.month), self.year)
    }
}

impl Worded for QuarterValue {
    fn words(self, l: &PeriodLabels) -> String {
        let name = &l.quarters[usize::from(self.quarter.clamp(1, 4) - 1)];
        format!("{name} {}", self.year)
    }
}

impl Worded for YearValue {
    fn words(self, _: &PeriodLabels) -> String {
        self.year.to_string()
    }
}

impl Worded for WeekValue {
    fn words(self, l: &PeriodLabels) -> String {
        format!("{} {}, {}", l.week, self.week, self.year)
    }
}

/// The first and the last period chosen; the same one twice when only one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeriodRange<P> {
    /// The first.
    pub start: P,
    /// The last, never before the first.
    pub end: P,
}

impl<P: Period> PeriodRange<P> {
    /// From `a` to `b`, the earlier one first.
    pub fn new(a: P, b: P) -> PeriodRange<P> {
        PeriodRange {
            start: a.min(b),
            end: a.max(b),
        }
    }

    /// Whether `p` is in it, ends included.
    pub fn contains(self, p: P) -> bool {
        p >= self.start && p <= self.end
    }

    /// Its first and last days.
    pub fn days(self) -> (DateValue, DateValue) {
        (self.start.first_day(), self.end.last_day())
    }
}

/// What a period picker keeps: what is chosen, the page shown, and whether its popover is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeriodModel<P> {
    value: Option<PeriodRange<P>>,
    pending: Option<P>,
    page: i32,
    turned: i8,
    open: bool,
}

impl<P: Period> PeriodModel<P> {
    /// With `value` chosen, on its page.
    pub fn new(value: P) -> PeriodModel<P> {
        PeriodModel {
            value: Some(PeriodRange::new(value, value)),
            ..PeriodModel::empty(value)
        }
    }

    /// With nothing chosen, on the page of `near`.
    pub fn empty(near: P) -> PeriodModel<P> {
        PeriodModel {
            value: None,
            pending: None,
            page: near.page(),
            turned: 0,
            open: false,
        }
    }

    /// What is chosen.
    pub fn value(&self) -> Option<PeriodRange<P>> {
        self.value
    }

    /// Chooses `value` (or nothing) and turns to its page.
    pub fn set(&mut self, value: Option<PeriodRange<P>>) {
        self.value = value;
        self.pending = None;
        if let Some(v) = value {
            self.show(v.start.page());
        }
    }

    /// The first end of a range whose other end has not been picked.
    pub fn pending(&self) -> Option<P> {
        self.pending
    }

    /// Whether the popover is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the popover; a half picked range is dropped.
    pub fn close(&mut self) {
        self.open = false;
        self.pending = None;
    }

    /// Opens the popover on the page of what is chosen, or closes it.
    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open = true;
            self.turned = 0;
            if let Some(v) = self.value {
                self.page = v.start.page();
            }
        }
    }

    /// A period pressed. With `range`, the first press starts a range and the second ends it;
    /// without, one press chooses. Returns what is now chosen when the choice is made.
    pub fn pick(&mut self, p: P, range: bool) -> Option<PeriodRange<P>> {
        let chosen = match (range, self.pending.take()) {
            (false, _) => PeriodRange::new(p, p),
            (true, Some(first)) => PeriodRange::new(first, p),
            (true, None) => {
                self.pending = Some(p);
                return None;
            }
        };
        self.value = Some(chosen);
        Some(chosen)
    }

    /// Turns to `page`, coming from the side it is on.
    fn show(&mut self, page: i32) {
        if page != self.page {
            self.turned = if page > self.page { 1 } else { -1 };
            self.page = page;
        }
    }
}

/// How a cell of a period grid is marked.
#[derive(Clone, Copy, Default)]
struct Mark {
    edge: bool,
    span: bool,
    start: bool,
    end: bool,
    today: bool,
    out: bool,
}

/// The corners of a cell in a row of a range, as the calendar's: a run is one bar, round at
/// its ends and, more gently, where a row breaks it.
fn run_corners(r: f32, mark: Mark, first: bool, last: bool, rtl: bool) -> [f32; 4] {
    let (lead, trail) = if !mark.span || (mark.start && mark.end) {
        (r, r)
    } else if mark.start {
        (r, 0.0)
    } else if mark.end {
        (0.0, r)
    } else {
        (
            if first { r * 0.5 } else { 0.0 },
            if last { r * 0.5 } else { 0.0 },
        )
    };
    let (left, right) = if rtl { (trail, lead) } else { (lead, trail) };
    [left, right, right, left]
}

/// A pressable cell of a grid: the accent for an end of the choice, its tint inside a range, a
/// ring for the period of today, dimmed past the bounds. The caller sizes it and fills it.
fn cell<S: 'static>(t: &Theme, key: String, label: String, mark: Mark) -> El<S> {
    let c = &t.colors;
    let fill = if mark.edge {
        c.accent
    } else if mark.span {
        tone_tint(t, Tone::Accent)
    } else {
        Color::TRANSPARENT
    };
    let e = el()
        .key(key)
        .role(Role::Button)
        .press(t, Press::Standard)
        .label(label)
        .selected(mark.edge)
        .fill(fill)
        .hover_fill(if mark.edge { c.accent_hover } else { hover(t) })
        .animate(quick(t))
        .radius(t.radii.small)
        .center();
    let e = if mark.today && !mark.edge {
        e.border(1.0, c.accent)
    } else {
        e
    };
    crate::look::pressable(t, e, mark.out)
}

fn words<S>(t: &Theme, s: String, size: f32, edge: bool, muted: bool) -> El<S> {
    let c = &t.colors;
    text(s)
        .font_size(size)
        .weight(if edge {
            t.text.weight.semibold
        } else {
            t.text.weight.regular
        })
        .color(if edge {
            c.on_accent
        } else if muted {
            c.text_muted
        } else {
            c.text_strong
        })
        .tabular_nums()
        .wrap(false)
        .a11y_hidden(true)
}

type Get<S, P> = fn(&mut S) -> &mut PeriodModel<P>;

/// Everything a period picker is, for any period; each picker is a name for one.
struct Picker<S, P> {
    key: Key,
    model: PeriodModel<P>,
    get: Get<S, P>,
    labels: PeriodLabels,
    today: Option<DateValue>,
    bounds: (Option<DateValue>, Option<DateValue>),
    range: bool,
    popup: Option<(String, String)>,
    disabled: bool,
    on_change: Option<Handler<S, PeriodRange<P>>>,
}

impl<S: 'static, P: Worded> Picker<S, P> {
    fn new(key: Key, model: &PeriodModel<P>, get: Get<S, P>, labels: &PeriodLabels) -> Self {
        Picker {
            key,
            model: *model,
            get,
            labels: labels.clone(),
            today: None,
            bounds: (None, None),
            range: false,
            popup: None,
            disabled: false,
            on_change: None,
        }
    }

    fn admits(&self, p: P) -> bool {
        self.bounds.0.is_none_or(|min| p.last_day() >= min)
            && self.bounds.1.is_none_or(|max| p.first_day() <= max)
    }

    fn mark(&self, p: P) -> Mark {
        let chosen = match self.model.pending {
            Some(first) => Some(PeriodRange::new(first, first)),
            None => self.model.value,
        };
        let start = chosen.is_some_and(|r| r.start == p);
        let end = chosen.is_some_and(|r| r.end == p);
        Mark {
            edge: start || end,
            span: chosen.is_some_and(|r| r.contains(p)),
            start,
            end,
            today: self.today.is_some_and(|d| P::of(d) == p),
            out: self.disabled || !self.admits(p),
        }
    }

    fn cell_key(key: &str, p: P) -> String {
        format!("{key}:cell:{}", p.id())
    }

    /// The press and the keys of the cell of `p`.
    fn wired(&self, cell: El<S>, p: P, out: bool) -> El<S> {
        let get = self.get;
        let key = self.key.as_str().to_owned();
        let range = self.range;
        let popup = self.popup.is_some();
        let on_change = self.on_change.clone();
        let was = self.model.value;
        let page = self.model.page;
        let bounds = self.bounds;
        let trigger = format!("{key}:trigger");
        let cell = if out {
            cell
        } else {
            cell.on_press_with(move |s, a| {
                let Some(chosen) = get(s).pick(p, range) else {
                    return;
                };
                if popup {
                    get(s).close();
                    a.focus(trigger.clone());
                }
                if Some(chosen) != was
                    && let Some(f) = &on_change
                {
                    f(s, a, chosen);
                }
            })
        };
        cell.on_key_with(move |s, a, ev: &KeyEvent| {
            let m = ev.mods;
            if m.ctrl || m.alt || m.cmd || m.shift {
                return false;
            }
            let ahead = if a.rtl() { -1 } else { 1 };
            let cols = P::COLUMNS as i32;
            let cells = P::page_cells(page);
            let at = cells.iter().position(|&c| c == p).unwrap_or(0);
            let to = match ev.key.as_str() {
                "ArrowLeft" => p.step(-ahead),
                "ArrowRight" => p.step(ahead),
                "ArrowUp" => p.step(-cols),
                "ArrowDown" => p.step(cols),
                "Home" => cells[0],
                "End" => cells[cells.len() - 1],
                k @ ("PageUp" | "PageDown") => {
                    let dir = if k == "PageUp" { -1 } else { 1 };
                    let next = P::page_cells(page.saturating_add(dir));
                    next[at.min(next.len() - 1)]
                }
                _ => return false,
            };
            let admits = bounds.0.is_none_or(|min| to.last_day() >= min)
                && bounds.1.is_none_or(|max| to.first_day() <= max);
            if admits {
                let paged = matches!(ev.key.as_str(), "PageUp" | "PageDown");
                if paged {
                    get(s).show(page.saturating_add(if ev.key == "PageUp" { -1 } else { 1 }));
                } else if !cells.contains(&to) {
                    get(s).show(to.page());
                }
                a.focus(Self::cell_key(&key, to));
            }
            true
        })
    }

    /// The header and the page of periods.
    fn panel(&self, cx: &Cx, body: impl Fn(&Self, &Cx, &[P]) -> El<S>, title: String) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str();
        let page = self.model.page;
        let get = self.get;
        let [previous, next] = [&self.labels.calendar.previous, &self.labels.calendar.next];
        let nav = |name: &str, glyph: Builtin, label: &str, dir: i32| {
            let to = page.saturating_add(dir);
            let reachable = P::page_cells(to)
                .iter()
                .any(|&p| p.page() == to && self.admits(p));
            IconButton::new(format!("{key}:{name}"), label, glyph)
                .size(ButtonSize::Compact)
                .disabled(self.disabled || !reachable)
                .on_press(move |s, _| get(s).show(to))
                .build(cx)
                .focus_when_disabled()
        };
        let header = row()
            .w_full()
            .align(Align::Center)
            .child(nav("prev", Builtin::ChevronLeft, previous, -1))
            .child(
                row().grow(1.0).center().child(
                    text(title)
                        .key(format!("{key}:title"))
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(t.colors.text_strong)
                        .tabular_nums(),
                ),
            )
            .child(nav("next", Builtin::ChevronRight, next, 1));
        let cells = P::page_cells(page);
        let grid = super::page_in(
            format!("{key}:page:{page}"),
            self.model.turned,
            t,
            body(self, cx, &cells).w_full(),
        );
        col()
            .w_full()
            .gap(t.spacing.s2)
            .child(header)
            // Cut only past the room a cell's focus ring takes.
            .child(
                col()
                    .clip()
                    .pad(t.spacing.s1)
                    .margin(-t.spacing.s1)
                    .child(grid),
            )
    }

    /// Cells of text, `COLUMNS` to a row.
    fn grid(
        &self,
        cx: &Cx,
        cells: &[P],
        height: f32,
        content: impl Fn(&Theme, P, Mark) -> El<S>,
    ) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str();
        let rtl = cx.direction() == Some(Direction::Rtl);
        let mut grid = col().w_full().gap(2.0);
        for line in cells.chunks(P::COLUMNS) {
            let mut r = row().w_full().gap(if self.range { 0.0 } else { 2.0 });
            for (i, &p) in line.iter().enumerate() {
                let mark = self.mark(p);
                let mut c = cell(t, Self::cell_key(key, p), p.words(&self.labels), mark)
                    .w(0.0)
                    .grow(1.0)
                    .h(scaled(t, height))
                    .child(content(t, p, mark));
                if self.range {
                    let last = i + 1 == line.len();
                    c = c.radius_corners(run_corners(t.radii.small, mark, i == 0, last, rtl));
                }
                r = r.child(self.wired(c, p, mark.out));
            }
            grid = grid.child(r);
        }
        grid
    }

    fn build(self, cx: &Cx, title: String, body: impl Fn(&Self, &Cx, &[P]) -> El<S>) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_owned();
        let name = self.labels.calendar.calendar.clone();
        let width = scaled(t, 260.0);
        let Some((label, placeholder)) = self.popup.clone() else {
            let panel = self.panel(cx, body, title);
            return card_frame(t, CardStyle::Panel, col())
                .key(self.key.clone())
                .role(Role::Group)
                .label(name)
                .w(width)
                .shrink(0.0)
                .pad(t.spacing.s3)
                .child(panel);
        };

        let get = self.get;
        let shown = self.model.value.map(|r| {
            if r.start == r.end {
                r.start.words(&self.labels)
            } else {
                format!(
                    "{} – {}",
                    r.start.words(&self.labels),
                    r.end.words(&self.labels)
                )
            }
        });
        let open = self.model.open && !self.disabled;
        let trigger = format!("{key}:trigger");
        // The keys go to what is chosen, or to the first period of the page.
        let first = self
            .model
            .value
            .map(|r| r.start)
            .or_else(|| P::page_cells(self.model.page).first().copied())
            .map(|p| Self::cell_key(&key, p));
        let mut field = InputShell::new()
            .key(trigger.clone())
            .role(Role::Button)
            .label(label.clone())
            .focused(open)
            .disabled(self.disabled)
            .gap(t.spacing.s2)
            .child(
                text(shown.clone().unwrap_or(placeholder))
                    .grow(1.0)
                    .font_size(crate::look::input_font_size(t))
                    .color(if shown.is_some() {
                        t.colors.text_strong
                    } else {
                        t.colors.text_muted
                    })
                    .tabular_nums()
                    .wrap(false)
                    .max_lines(1),
            )
            .child(
                icon(Builtin::Calendar)
                    .size(t.text.sm.size)
                    .color(t.colors.text_muted)
                    .el(),
            )
            .build(cx)
            .w_full()
            .expanded(open)
            .value_text(shown.unwrap_or_default());
        if !self.disabled {
            field = crate::look::pressable(t, field, false).on_press_with(move |s, a| {
                get(s).toggle();
                if get(s).is_open()
                    && let Some(cell) = &first
                {
                    a.focus(cell.clone());
                }
            });
        }
        let mut out = col()
            .key(self.key.clone())
            .w(width)
            .shrink(0.0)
            .child(field);
        if open {
            let panel = self.panel(cx, body, title).w(width).pad(t.spacing.s3);
            out = out.child(calendar_overlay(
                cx,
                format!("{key}:ov"),
                trigger,
                col()
                    .role(Role::Group)
                    .label(if name.is_empty() { label } else { name })
                    .child(panel),
                Some(Rc::new(move |s: &mut S| get(s).close())),
            ));
        }
        out
    }
}

macro_rules! period_picker {
    ($(#[$doc:meta])* $name:ident, $period:ty) => {
        $(#[$doc])*
        ///
        /// Inline unless [`popup`](Self::popup) puts it under a field. The arrows move among
        /// the cells and turn the page past its edge, Home and End go to the ends of the page,
        /// Page Up and Page Down turn it, Enter or Space picks and Escape closes the popover.
        pub struct $name<S>(Picker<S, $period>);

        impl<S: 'static> $name<S> {
            /// A picker bound to `model`, in the app's words.
            pub fn new(
                key: impl Into<Key>,
                model: &PeriodModel<$period>,
                get: fn(&mut S) -> &mut PeriodModel<$period>,
                labels: &PeriodLabels,
            ) -> Self {
                $name(Picker::new(key.into(), model, get, labels))
            }

            /// Rings the period that holds `day`.
            pub fn today(mut self, day: DateValue) -> Self {
                self.0.today = Some(day);
                self
            }

            /// A period with none of its days between these takes no press (`None`: no
            /// bound).
            pub fn bounds(mut self, min: Option<DateValue>, max: Option<DateValue>) -> Self {
                self.0.bounds = (min, max);
                self
            }

            /// Chooses a range: one press for its start, one for its end.
            pub fn range(mut self, on: bool) -> Self {
                self.0.range = on;
                self
            }

            /// Shows a field named `label`, saying `placeholder` while nothing is chosen, that
            /// opens the periods in a popover.
            pub fn popup(
                mut self,
                label: impl Into<String>,
                placeholder: impl Into<String>,
            ) -> Self {
                self.0.popup = Some((label.into(), placeholder.into()));
                self
            }

            /// Takes no press.
            pub fn disabled(mut self, on: bool) -> Self {
                self.0.disabled = on;
                self
            }

            /// Called with each new choice.
            pub fn on_change(
                mut self,
                f: impl Fn(&mut S, &mut Act, PeriodRange<$period>) + 'static,
            ) -> Self {
                self.0.on_change = Some(Rc::new(f));
                self
            }
        }
    };
}

period_picker!(
    /// The twelve months of a year, to pick one or a range.
    MonthPicker,
    MonthValue
);
period_picker!(
    /// The four quarters of a year, each with its months, to pick one or a range.
    QuarterPicker,
    QuarterValue
);
period_picker!(
    /// A page of twelve years, to pick one or a range.
    YearPicker,
    YearValue
);
period_picker!(
    /// The ISO weeks of a month, each with its number and days, to pick one or a range.
    WeekPicker,
    WeekValue
);

impl<S: 'static> MonthPicker<S> {
    /// Builds the picker.
    pub fn build(self, cx: &Cx) -> El<S> {
        let title = self.0.model.page.to_string();
        self.0.build(cx, title, |p, cx, cells| {
            p.grid(cx, cells, 36.0, |t, m: MonthValue, mark| {
                words(
                    t,
                    p.labels.calendar.month(m.month).to_owned(),
                    t.text.sm.size,
                    mark.edge,
                    false,
                )
            })
        })
    }
}

impl<S: 'static> QuarterPicker<S> {
    /// Builds the picker.
    pub fn build(self, cx: &Cx) -> El<S> {
        let title = self.0.model.page.to_string();
        self.0.build(cx, title, |p, cx, cells| {
            p.grid(cx, cells, 56.0, |t, q: QuarterValue, mark| {
                // Three letters of each, as a tile's band has: two long names overfill a cell.
                let month = |m| -> String { p.labels.calendar.month(m).chars().take(3).collect() };
                let months = format!("{} – {}", month(q.quarter * 3 - 2), month(q.quarter * 3));
                col()
                    .align(Align::Center)
                    .gap(2.0)
                    .child(words(
                        t,
                        p.labels.quarters[usize::from(q.quarter - 1)].clone(),
                        t.text.md.size,
                        mark.edge,
                        false,
                    ))
                    .child(words(t, months, t.text.xs.size, mark.edge, !mark.edge))
            })
        })
    }
}

impl<S: 'static> YearPicker<S> {
    /// Builds the picker.
    pub fn build(self, cx: &Cx) -> El<S> {
        let cells = YearValue::page_cells(self.0.model.page);
        let title = format!("{} – {}", cells[0].year, cells[cells.len() - 1].year);
        self.0.build(cx, title, |p, cx, cells| {
            p.grid(cx, cells, 36.0, |t, y: YearValue, mark| {
                words(t, y.year.to_string(), t.text.sm.size, mark.edge, false)
            })
        })
    }
}

impl<S: 'static> WeekPicker<S> {
    /// Builds the picker.
    pub fn build(self, cx: &Cx) -> El<S> {
        let shown = MonthValue::from_index(self.0.model.page);
        let title = shown.words(&self.0.labels);
        self.0.build(cx, title, move |p, cx, cells| {
            let t = cx.theme();
            let c = &t.colors;
            let size = t.text.xs.size;
            let number_w = scaled(t, 34.0);
            let slot = || el().w(0.0).grow(1.0).center();
            let mut head = row().w_full().h(scaled(t, 22.0)).align(Align::Center);
            head = head.child(el().w(number_w).shrink(0.0));
            // Monday first, as ISO weeks run.
            for day in [1, 2, 3, 4, 5, 6, 0] {
                head = head.child(
                    slot().child(
                        text(p.labels.calendar.weekday(day).to_owned())
                            .font_size(size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted)
                            .wrap(false),
                    ),
                );
            }
            let mut grid = col().w_full().gap(2.0).child(head.a11y_hidden(true));
            let month = MonthValue::from_index(p.model.page).month;
            for &week in cells {
                let mark = p.mark(week);
                let mut line = cell(
                    t,
                    Picker::<S, WeekValue>::cell_key(p.key.as_str(), week),
                    week.words(&p.labels),
                    mark,
                )
                .w_full()
                .h(scaled(t, 30.0));
                let mut days = row().w_full().h_full().align(Align::Center).child(
                    el().w(number_w).shrink(0.0).center().child(
                        words(t, week.week.to_string(), size, mark.edge, !mark.edge)
                            .weight(t.text.weight.semibold),
                    ),
                );
                for i in 0..7 {
                    let day = week.first_day().add_days(i);
                    days = days.child(slot().child(words(
                        t,
                        day.day.to_string(),
                        size,
                        mark.edge,
                        day.month != month,
                    )));
                }
                line = line.child(days);
                grid = grid.child(p.wired(line, week, mark.out));
            }
            grid
        })
    }
}
