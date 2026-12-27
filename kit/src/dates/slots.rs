//! [`TimeSlots`], [`TimeZoneSelect`] and [`DurationInput`]: a time of a day, a place's time
//! and a length of time.

use std::rc::Rc;

use weft::{
    Act, Align, Cross, Cx, El, FieldList, Key, KeyEvent, ListAsk, Placement, Role, Side, col,
    overlay, row, span, text, text_field, wrap_row,
};

use crate::choice::Tone;
use crate::input_shell::InputShell;
use crate::look::{
    Handler, Press, Pressing, disclosure_body, hover, pressable, quick, scaled, tone_ink,
};
use crate::option_row::{OptionRow, menu_surface};
use crate::pickers::search_box;
use crate::time_field::TimeValue;

/// `time` as `14:05`, or with the app's words for the halves of the day as `2:05 pm`.
pub(super) fn clock_words(time: TimeValue, halves: Option<&[String; 2]>) -> String {
    match halves {
        None => format!("{:02}:{:02}", time.hour, time.minute),
        Some([am, pm]) => {
            let hour = match time.hour % 12 {
                0 => 12,
                h => h,
            };
            let half = if time.hour < 12 { am } else { pm };
            format!("{hour}:{:02} {half}", time.minute)
        }
    }
}

/// One start time of a day, free or taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSlot {
    /// When it starts.
    pub time: TimeValue,
    /// Someone has it: it is struck out and takes no press.
    pub taken: bool,
}

impl TimeSlot {
    /// A free slot at `hour:minute`.
    pub fn free(hour: u8, minute: u8) -> TimeSlot {
        TimeSlot {
            time: TimeValue::new(hour, minute, 0),
            taken: false,
        }
    }

    /// A taken slot at `hour:minute`.
    pub fn taken(hour: u8, minute: u8) -> TimeSlot {
        TimeSlot {
            taken: true,
            ..TimeSlot::free(hour, minute)
        }
    }
}

/// The slots under one heading (the morning, the afternoon).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotGroup {
    /// The heading.
    pub title: String,
    /// Its slots, earliest first.
    pub slots: Vec<TimeSlot>,
}

impl SlotGroup {
    /// The group named `title`.
    pub fn new(title: impl Into<String>, slots: impl IntoIterator<Item = TimeSlot>) -> SlotGroup {
        SlotGroup {
            title: title.into(),
            slots: slots.into_iter().collect(),
        }
    }
}

/// Where the arrow keys take the focus among the free slots, each at `(row, column)` in
/// reading order: left and right to the one before and after, up and down to the nearest
/// column of the row above or below that has a free one.
fn slot_step(at: &[(usize, usize)], from: usize, key: &str) -> Option<usize> {
    let (row, col) = *at.get(from)?;
    let nearest = |want: usize| {
        at.iter()
            .enumerate()
            .filter(|(_, p)| p.0 == want)
            .min_by_key(|(_, p)| p.1.abs_diff(col))
            .map(|(i, _)| i)
    };
    match key {
        "ArrowLeft" => from.checked_sub(1),
        "ArrowRight" => Some(from + 1).filter(|&i| i < at.len()),
        "ArrowUp" => at[..from]
            .iter()
            .rev()
            .find(|p| p.0 < row)
            .and_then(|p| nearest(p.0)),
        "ArrowDown" => at[from..]
            .iter()
            .find(|p| p.0 > row)
            .and_then(|p| nearest(p.0)),
        "Home" => Some(0),
        "End" => Some(at.len() - 1),
        _ => None,
    }
}

/// The start times of a day in groups, one of them chosen: free ones to press, taken ones
/// struck out, with the length of a meeting and the time zone the times are in shown above.
///
/// The arrows move among the free times, Home and End go to the first and the last, Enter or
/// Space chooses.
pub struct TimeSlots<S> {
    key: Key,
    label: String,
    groups: Vec<SlotGroup>,
    selected: Option<TimeValue>,
    length: Option<String>,
    zone: Option<String>,
    taken_words: String,
    empty: String,
    halves: Option<[String; 2]>,
    columns: usize,
    on_select: Option<Handler<S, TimeValue>>,
}

impl<S: 'static> TimeSlots<S> {
    /// The slots of a day, named `label`; `taken_words` is what tools hear on a taken one.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        groups: impl IntoIterator<Item = SlotGroup>,
        taken_words: impl Into<String>,
    ) -> TimeSlots<S> {
        TimeSlots {
            key: key.into(),
            label: label.into(),
            groups: groups.into_iter().collect(),
            selected: None,
            length: None,
            zone: None,
            taken_words: taken_words.into(),
            empty: String::new(),
            halves: None,
            columns: 4,
            on_select: None,
        }
    }

    /// Marks `time` as the one chosen.
    pub fn selected(mut self, time: Option<TimeValue>) -> Self {
        self.selected = time;
        self
    }

    /// How long a slot is, in the app's words (`30 min`).
    pub fn length(mut self, words: impl Into<String>) -> Self {
        self.length = Some(words.into());
        self
    }

    /// The time zone the times are in, in the app's words.
    pub fn zone(mut self, words: impl Into<String>) -> Self {
        self.zone = Some(words.into());
        self
    }

    /// What is said when there is no slot.
    pub fn empty(mut self, words: impl Into<String>) -> Self {
        self.empty = words.into();
        self
    }

    /// Writes the times on a twelve hour clock with these words for before and after noon.
    pub fn twelve_hour(mut self, am: impl Into<String>, pm: impl Into<String>) -> Self {
        self.halves = Some([am.into(), pm.into()]);
        self
    }

    /// Slots in a row (default `4`, held to `1..=8`).
    pub fn columns(mut self, n: usize) -> Self {
        self.columns = n.clamp(1, 8);
        self
    }

    /// Called with a free slot that is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, TimeValue) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the slots.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let columns = self.columns;
        let slot_key = {
            let key = key.clone();
            move |v: TimeValue| format!("{key}:slot:{:02}{:02}", v.hour, v.minute)
        };
        // The free slots with their places, rows counted across the groups.
        let mut places = Vec::new();
        let mut keys = Vec::new();
        let mut line = 0;
        for group in &self.groups {
            for chunk in group.slots.chunks(columns) {
                for (i, slot) in chunk.iter().enumerate() {
                    if !slot.taken {
                        places.push((line, i));
                        keys.push(slot_key(slot.time));
                    }
                }
                line += 1;
            }
        }
        let places = Rc::new(places);
        let keys = Rc::new(keys);

        let mut body = col()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label.clone())
            .w_full()
            .gap(t.spacing.s3);
        if self.length.is_some() || self.zone.is_some() {
            let mut head = wrap_row().w_full().gap(t.spacing.s3);
            for (name, words) in [("length", self.length), ("zone", self.zone)] {
                if let Some(words) = words {
                    head = head.child(
                        text(words)
                            .key(format!("{key}:{name}"))
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    );
                }
            }
            body = body.child(head);
        }
        if self.groups.iter().all(|g| g.slots.is_empty()) {
            return body.child(
                text(self.empty)
                    .key(format!("{key}:empty"))
                    .role(Role::Status)
                    .font_size(t.text.sm.size)
                    .color(c.text_muted),
            );
        }
        let mut free = 0;
        for (g, group) in self.groups.into_iter().enumerate() {
            if group.slots.is_empty() {
                continue;
            }
            let mut grid = col().w_full().gap(6.0);
            for chunk in group.slots.chunks(columns) {
                let mut r = row().w_full().gap(6.0);
                for slot in chunk {
                    let words = clock_words(slot.time, self.halves.as_ref());
                    let on = !slot.taken && self.selected == Some(slot.time);
                    let name = if slot.taken {
                        format!("{words}, {}", self.taken_words)
                    } else {
                        words.clone()
                    };
                    let shown = if slot.taken {
                        weft::rich([span(words).strikethrough()]).color(c.text_muted)
                    } else {
                        text(words)
                            .color(if on { c.on_accent } else { c.text_strong })
                            .weight(if on {
                                t.text.weight.semibold
                            } else {
                                t.text.weight.regular
                            })
                    };
                    let mut chip = row()
                        .key(slot_key(slot.time))
                        .role(Role::Button)
                        .press(t, Press::Standard)
                        .label(name)
                        .selected(on)
                        .w(0.0)
                        .grow(1.0)
                        .h(scaled(t, 32.0))
                        .center()
                        .align(Align::Center)
                        .radius(t.radii.small)
                        .animate(quick(t))
                        .child(
                            shown
                                .font_size(t.text.sm.size)
                                .tabular_nums()
                                .wrap(false)
                                .a11y_hidden(true),
                        );
                    chip = if on {
                        chip.fill(c.accent).hover_fill(c.accent_hover)
                    } else if slot.taken {
                        chip.fill(c.sunken)
                    } else {
                        chip.border(1.0, c.line_strong).hover_fill(hover(t))
                    };
                    if !slot.taken {
                        let at = free;
                        free += 1;
                        let (places, keys) = (Rc::clone(&places), Rc::clone(&keys));
                        chip = chip.on_key_with(move |_, a, ev: &KeyEvent| {
                            let name = match ev.key.as_str() {
                                "ArrowLeft" if a.rtl() => "ArrowRight",
                                "ArrowRight" if a.rtl() => "ArrowLeft",
                                k => k,
                            };
                            let Some(to) = slot_step(&places, at, name) else {
                                return false;
                            };
                            a.focus(keys[to].clone());
                            true
                        });
                        if let Some(f) = &self.on_select {
                            let (f, time) = (Rc::clone(f), slot.time);
                            chip = chip.on_press_with(move |s, a| f(s, a, time));
                        }
                    }
                    r = r.child(if slot.taken {
                        chip.disabled(true)
                    } else {
                        pressable(t, chip, false)
                    });
                }
                for _ in chunk.len()..columns {
                    r = r.child(row().w(0.0).grow(1.0));
                }
                grid = grid.child(r);
            }
            body = body.child(
                col()
                    .key(format!("{key}:group:{g}"))
                    .role(Role::Group)
                    .label(group.title.clone())
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        text(group.title)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_muted)
                            .a11y_hidden(true),
                    )
                    .child(grid),
            );
        }
        body
    }
}

/// A place and how far its clock is from universal time. The app passes them all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeZone {
    /// What the app knows it by.
    pub id: String,
    /// The city.
    pub city: String,
    /// The name of its zone, in the app's words.
    pub name: String,
    /// Minutes ahead of universal time (negative: behind), with daylight saving if the app
    /// applies it.
    pub offset_minutes: i16,
}

impl TimeZone {
    /// A zone.
    pub fn new(
        id: impl Into<String>,
        city: impl Into<String>,
        name: impl Into<String>,
        offset_minutes: i16,
    ) -> TimeZone {
        TimeZone {
            id: id.into(),
            city: city.into(),
            name: name.into(),
            offset_minutes,
        }
    }

    /// What the clock reads there when universal time is `utc`.
    pub fn local(&self, utc: TimeValue) -> TimeValue {
        let minutes =
            (i32::from(utc.hour) * 60 + i32::from(utc.minute) + i32::from(self.offset_minutes))
                .rem_euclid(24 * 60);
        TimeValue::new((minutes / 60) as u8, (minutes % 60) as u8, utc.second)
    }
}

/// An offset as `UTC+05:30`.
pub fn offset_words(minutes: i16) -> String {
    let m = i32::from(minutes).abs();
    let sign = if minutes < 0 { '-' } else { '+' };
    format!("UTC{sign}{:02}:{:02}", m / 60, m % 60)
}

/// An offset a person typed: `+7`, `-03:30`, `utc+5:45`, `gmt 2`. The minutes are `None`
/// when they gave only hours.
fn typed_offset(query: &str) -> Option<(i32, Option<i32>)> {
    let q: String = query.to_ascii_lowercase().replace(' ', "");
    let named = q.strip_prefix("utc").or_else(|| q.strip_prefix("gmt"));
    let q = named.unwrap_or(&q);
    let (sign, rest) = match q.as_bytes().first()? {
        b'+' => (1, &q[1..]),
        b'-' => (-1, &q[1..]),
        _ if named.is_some() => (1, q),
        _ => return None,
    };
    let (h, m) = match rest.split_once(':') {
        Some((h, m)) => (h, Some(m)),
        None => (rest, None),
    };
    let number = |s: &str| {
        (!s.is_empty() && s.len() <= 2 && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<i32>().ok())
            .flatten()
    };
    let hours = number(h)?;
    let minutes = match m {
        Some(m) => Some(number(m)?),
        None => None,
    };
    Some((sign * hours, minutes.map(|m| sign * m)))
}

/// The positions of the zones `query` finds: by city or zone name, or by offset. An empty
/// query finds all.
pub fn search_zones(zones: &[TimeZone], query: &str) -> Vec<usize> {
    let query = query.trim();
    if query.is_empty() {
        return (0..zones.len()).collect();
    }
    let offset = typed_offset(query);
    let want = query.to_lowercase();
    zones
        .iter()
        .enumerate()
        .filter(|(_, z)| match offset {
            Some((h, m)) => {
                let at = i32::from(z.offset_minutes);
                // `-0` hours is still behind universal time.
                let behind = query.contains('-');
                at / 60 == h
                    && (h != 0 || (at < 0) == behind || at == 0)
                    && m.is_none_or(|m| at % 60 == m)
            }
            None => z.city.to_lowercase().contains(&want) || z.name.to_lowercase().contains(&want),
        })
        .map(|(i, _)| i)
        .collect()
}

/// What a [`TimeZoneSelect`] keeps: the zone chosen, what is searched for, and the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimeZoneModel {
    value: Option<String>,
    query: String,
    open: bool,
    active: usize,
}

impl TimeZoneModel {
    /// With the zone `id` chosen.
    pub fn new(id: impl Into<String>) -> TimeZoneModel {
        TimeZoneModel {
            value: Some(id.into()),
            ..TimeZoneModel::default()
        }
    }

    /// The `id` of the zone chosen.
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.active = 0;
    }
}

/// A field that shows a time zone (its city, offset and the time there now) and opens a list
/// to search by city, zone name or offset.
///
/// Typing narrows the list, Up and Down walk it, Enter takes the zone lit, Escape closes.
pub struct TimeZoneSelect<S> {
    key: Key,
    label: String,
    zones: Vec<TimeZone>,
    model: TimeZoneModel,
    get: fn(&mut S) -> &mut TimeZoneModel,
    utc: TimeValue,
    search: String,
    empty: String,
    placeholder: String,
    halves: Option<[String; 2]>,
    on_change: Option<Handler<S, String>>,
}

impl<S: 'static> TimeZoneSelect<S> {
    /// The app's `zones`, their clocks read from `utc` (universal time now).
    /// `search` names the search field and `empty` is said when nothing matches.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        zones: impl IntoIterator<Item = TimeZone>,
        model: &TimeZoneModel,
        get: fn(&mut S) -> &mut TimeZoneModel,
        utc: TimeValue,
        (search, empty): (impl Into<String>, impl Into<String>),
    ) -> TimeZoneSelect<S> {
        TimeZoneSelect {
            key: key.into(),
            label: label.into(),
            zones: zones.into_iter().collect(),
            model: model.clone(),
            get,
            utc,
            search: search.into(),
            empty: empty.into(),
            placeholder: String::new(),
            halves: None,
            on_change: None,
        }
    }

    /// Said while no zone is chosen.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Writes the times on a twelve hour clock with these words for before and after noon.
    pub fn twelve_hour(mut self, am: impl Into<String>, pm: impl Into<String>) -> Self {
        self.halves = Some([am.into(), pm.into()]);
        self
    }

    /// Called with the `id` of a new zone.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the field and, while open, the list.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let get = self.get;
        let trigger = format!("{key}:trigger");
        let search_key = format!("{key}:search");
        let list_id = format!("{key}:list");
        let open = self.model.open;
        let halves = self.halves.as_ref();
        let detail = |z: &TimeZone| {
            format!(
                "{} · {}",
                offset_words(z.offset_minutes),
                clock_words(z.local(self.utc), halves)
            )
        };
        let chosen = self
            .model
            .value
            .as_deref()
            .and_then(|id| self.zones.iter().find(|z| z.id == id));
        let spoken = chosen.map_or_else(String::new, |z| format!("{}, {}", z.city, detail(z)));
        let mut field = InputShell::new()
            .key(trigger.clone())
            .role(Role::Button)
            .label(self.label.clone())
            .focused(open)
            .gap(t.spacing.s2)
            .child(
                text(chosen.map_or_else(|| self.placeholder.clone(), |z| z.city.clone()))
                    .grow(1.0)
                    .font_size(crate::look::input_font_size(t))
                    .color(if chosen.is_some() {
                        c.text_strong
                    } else {
                        c.text_muted
                    })
                    .wrap(false)
                    .max_lines(1),
            );
        if let Some(z) = chosen {
            field = field.child(
                text(detail(z))
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .tabular_nums()
                    .wrap(false),
            );
        }
        let opener = search_key.clone();
        let field = pressable(t, field.chevron().build(cx).w_full(), false)
            .expanded(open)
            .value_text(spoken)
            .on_press_with(move |s, a| {
                let m = get(s);
                if m.open {
                    m.close();
                } else {
                    m.open = true;
                    a.focus(opener.clone());
                }
            });
        let mut out = col().key(self.key.clone()).w_full().child(field);
        if !open {
            return out;
        }

        let shown = search_zones(&self.zones, &self.model.query);
        let active = self.model.active.min(shown.len().saturating_sub(1));
        let ids: Vec<String> = shown.iter().map(|&i| self.zones[i].id.clone()).collect();
        let row_key = format!("{key}:zone");
        let row_keys: Vec<String> = ids.iter().map(|id| format!("{row_key}:{id}")).collect();
        let app = self.on_change.clone();
        let was = self.model.value.clone();
        let back = trigger.clone();
        let walk = FieldList::new(search_key.clone(), list_id.clone(), ids.len(), move |i| {
            row_keys[i].clone()
        })
        .lit((!ids.is_empty()).then_some(active))
        .open(true)
        .on_ask(move |s: &mut S, a: &mut Act, ask| {
            match ask {
                ListAsk::Light(i) => get(s).active = i,
                ListAsk::Take(i) => {
                    let Some(id) = ids.get(i).cloned() else {
                        return true;
                    };
                    let m = get(s);
                    m.value = Some(id.clone());
                    m.close();
                    a.focus(back.clone());
                    if was.as_deref() != Some(id.as_str())
                        && let Some(f) = &app
                    {
                        f(s, a, id);
                    }
                }
                ListAsk::Close => {
                    get(s).close();
                    a.focus(back.clone());
                }
            }
            true
        });
        let search = walk.field(
            text_field(search_key)
                .label(self.search.clone())
                .placeholder(&self.search)
                .value(&self.model.query)
                .on_change(move |s: &mut S, _, v: &str| {
                    let m = get(s);
                    m.query = v.to_owned();
                    m.active = 0;
                }),
        );
        let mut rows = col().w_full().max_h(scaled(t, 240.0)).scroll_y();
        if shown.is_empty() {
            rows = rows.child(
                text(self.empty.clone())
                    .label(self.empty.clone())
                    .key(format!("{key}:empty"))
                    .role(Role::Status)
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .font_size(t.text.select)
                    .color(c.text_muted),
            );
        }
        for (pos, &i) in shown.iter().enumerate() {
            let z = &self.zones[i];
            let item = OptionRow::new(format!("{row_key}:{}", z.id), z.city.clone())
                .description(z.name.clone())
                .hint(detail(z))
                .selected(pos == active)
                .highlighted(pos == active)
                .chosen(self.model.value.as_deref() == Some(z.id.as_str()))
                .in_menu(true)
                .build(cx)
                .w_full();
            rows = rows.child(walk.row(pos, item));
        }
        let panel = menu_surface(t, overlay())
            .key(format!("{key}:ov"))
            .anchor(trigger)
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .match_anchor_width()
            .on_dismiss(move |s| get(s).close())
            .child(
                col()
                    .grow(1.0)
                    .gap(t.spacing.s1)
                    .child(search_box(cx, &key, search))
                    .child(
                        rows.hover_group()
                            .key(list_id)
                            .role(Role::ListBox)
                            .label(self.label),
                    ),
            );
        out = out.child(panel);
        out
    }
}

/// The words for the units of a length of time, as written after the number (`h`, `m`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DurationUnits {
    /// After the hours.
    pub hours: String,
    /// After the minutes.
    pub minutes: String,
}

impl DurationUnits {
    /// These words.
    pub fn new(hours: impl Into<String>, minutes: impl Into<String>) -> DurationUnits {
        DurationUnits {
            hours: hours.into(),
            minutes: minutes.into(),
        }
    }
}

/// Changes a [`DurationModel`] in the app's state and tells the app a new length.
type Edit<S> = Rc<dyn Fn(&mut S, &mut Act, &dyn Fn(&mut DurationModel))>;

/// The most minutes a length can be.
const MAX_MINUTES: u32 = 100_000 * 60;

/// Reads a length of time as a person types it, in minutes: `1h 30m`, `90m`, `1:30`, `1.5h`,
/// `1h30`, or a bare number of minutes; with the app's words for the units as well as `h` and
/// `m`. `None` for anything else.
pub fn parse_duration(words: &str, units: &DurationUnits) -> Option<u32> {
    let s = words.trim().to_lowercase();
    if let Some((h, m)) = s.split_once(':') {
        let plain = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
        if !plain(h) || !plain(m) || m.len() != 2 {
            return None;
        }
        let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
        return (m < 60)
            .then(|| h.checked_mul(60)?.checked_add(m))
            .flatten()
            .filter(|&v| v <= MAX_MINUTES);
    }
    let hours = [units.hours.to_lowercase(), "h".into()];
    let minutes = [units.minutes.to_lowercase(), "m".into()];
    let mut rest = s.as_str();
    let mut total = 0.0;
    // 0: nothing yet; 1: the hours are read; 2: the minutes are.
    let mut read = 0;
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
            .unwrap_or(rest.len());
        let value: f64 = rest[..end].replace(',', ".").parse().ok()?;
        rest = rest[end..].trim_start();
        // The longest word first, so that `min` is not read as `m` followed by `in`.
        let strip = |names: &[String; 2]| {
            names
                .iter()
                .filter(|n| !n.is_empty())
                .filter_map(|n| rest.strip_prefix(n.as_str()))
                .min_by_key(|r| r.len())
        };
        let (kind, after) = match (strip(&minutes), strip(&hours)) {
            (Some(m), Some(h)) if h.len() < m.len() => (1, h),
            (Some(m), _) => (2, m),
            (None, Some(h)) => (1, h),
            // A number with no unit is minutes, and ends the words.
            (None, None) if rest.is_empty() => (2, rest),
            (None, None) => return None,
        };
        if kind <= read {
            return None;
        }
        read = kind;
        total += if kind == 1 { value * 60.0 } else { value };
        rest = after.trim_start();
    }
    let total = f64::round(total);
    (read > 0 && total <= f64::from(MAX_MINUTES)).then_some(total as u32)
}

/// A length in minutes as `1h 30m`, `2h 00m` or `45m`, in the app's unit words.
pub fn format_duration(minutes: u32, units: &DurationUnits) -> String {
    match minutes / 60 {
        0 => format!("{minutes}{}", units.minutes),
        h => format!("{h}{} {:02}{}", units.hours, minutes % 60, units.minutes),
    }
}

/// What a [`DurationInput`] keeps: the length, what is being typed, and how often what was
/// typed could not be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DurationModel {
    minutes: u32,
    draft: Option<String>,
    invalid: bool,
    refused: u64,
}

impl DurationModel {
    /// Holding `minutes`.
    pub fn new(minutes: u32) -> DurationModel {
        DurationModel {
            minutes: minutes.min(MAX_MINUTES),
            ..DurationModel::default()
        }
    }

    /// The length in minutes.
    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    /// Whether what was typed could not be read.
    pub fn is_invalid(&self) -> bool {
        self.invalid
    }

    /// Sets the length and drops what was typed.
    pub fn set(&mut self, minutes: u32) {
        self.minutes = minutes.min(MAX_MINUTES);
        self.draft = None;
        self.invalid = false;
    }

    /// What is being typed.
    fn edit(&mut self, words: &str) {
        self.draft = Some(words.to_owned());
        self.invalid = false;
    }

    /// Reads what was typed: the new length, held to `bounds`, or a refusal that leaves the
    /// words to be put right.
    fn commit(&mut self, units: &DurationUnits, (min, max): (u32, u32)) {
        let Some(draft) = &self.draft else { return };
        match parse_duration(draft, units) {
            Some(v) => self.set(v.clamp(min, max)),
            None => {
                self.invalid = true;
                self.refused += 1;
            }
        }
    }
}

/// A field for a length of time, typed as `1h 30m`, `90m` or `1:30`. Enter or leaving the
/// field reads it; words it cannot read shake it and are said to be wrong.
///
/// Up and Down step the part the caret is in: the hours by one, the minutes by
/// [`step`](Self::step).
pub struct DurationInput<S> {
    key: Key,
    label: String,
    model: DurationModel,
    get: fn(&mut S) -> &mut DurationModel,
    units: DurationUnits,
    bounds: (u32, u32),
    step: u32,
    invalid_words: String,
    placeholder: Option<String>,
    on_change: Option<Handler<S, u32>>,
}

impl<S: 'static> DurationInput<S> {
    /// The length in `model`, in the app's unit words.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &DurationModel,
        get: fn(&mut S) -> &mut DurationModel,
        units: &DurationUnits,
    ) -> DurationInput<S> {
        DurationInput {
            key: key.into(),
            label: label.into(),
            model: model.clone(),
            get,
            units: units.clone(),
            bounds: (0, MAX_MINUTES),
            step: 5,
            invalid_words: String::new(),
            placeholder: None,
            on_change: None,
        }
    }

    /// The least and the most minutes.
    pub fn bounds(mut self, min: u32, max: u32) -> Self {
        self.bounds = (min.min(max).min(MAX_MINUTES), max.max(min).min(MAX_MINUTES));
        self
    }

    /// Minutes an arrow adds to the minute part (default `5`).
    pub fn step(mut self, minutes: u32) -> Self {
        self.step = minutes.clamp(1, 60);
        self
    }

    /// What is said when the words cannot be read.
    pub fn invalid_words(mut self, words: impl Into<String>) -> Self {
        self.invalid_words = words.into();
        self
    }

    /// Said while the field is empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    /// Called with each new length, in minutes.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, u32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the field.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_owned();
        let get = self.get;
        let field_key = format!("{key}:field");
        let shown = self
            .model
            .draft
            .clone()
            .unwrap_or_else(|| format_duration(self.model.minutes, &self.units));
        let (bounds, step, units) = (self.bounds, self.step, self.units.clone());
        let was = self.model.minutes;
        let app = self.on_change.clone();
        // Runs `change` on the model and tells the app if the length is another one.
        let apply: Edit<S> = Rc::new(move |s, a, change| {
            change(get(s));
            let now = get(s).minutes;
            if now != was
                && let Some(f) = &app
            {
                f(s, a, now);
            }
        });
        let mut field = text_field(field_key.clone())
            .label(self.label.clone())
            .value(&shown)
            .invalid(self.model.invalid)
            .focus_ring(weft::Color::TRANSPARENT)
            .grow(1.0)
            .h_full()
            .font_size(crate::look::input_font_size(t))
            .color(c.text_strong)
            .tabular_nums()
            .on_change(move |s: &mut S, _, v: &str| get(s).edit(v));
        if let Some(p) = &self.placeholder {
            field = field.placeholder(p);
        }
        let (submit, leave, keys) = (Rc::clone(&apply), Rc::clone(&apply), apply);
        let (u1, u2, u3) = (units.clone(), units.clone(), units);
        // The hours end where their unit does.
        let hours_end = shown
            .find(&u3.hours)
            .filter(|_| !u3.hours.is_empty())
            .map(|i| i + u3.hours.len());
        let caret = cx.selection(&field_key).map(|sel| sel.head);
        let select = field_key.clone();
        field = field
            .on_submit(move |s, a| submit(s, a, &|m| m.commit(&u1, bounds)))
            .on_focus_change_with(move |s, a, within| {
                if !within {
                    leave(s, a, &|m| m.commit(&u2, bounds));
                }
            })
            .on_key_with(move |s, a, ev: &KeyEvent| {
                let m = ev.mods;
                if m.cmd || m.ctrl || m.alt || m.shift {
                    return false;
                }
                let dir: i64 = match ev.key.as_str() {
                    "ArrowUp" => 1,
                    "ArrowDown" => -1,
                    _ => return false,
                };
                let hours = hours_end.is_some_and(|end| caret.is_some_and(|c| c <= end));
                let by = dir * if hours { 60 } else { i64::from(step) };
                keys(s, a, &|model| {
                    model.commit(&u3, bounds);
                    if !model.invalid {
                        let to = (i64::from(model.minutes) + by)
                            .clamp(i64::from(bounds.0), i64::from(bounds.1));
                        model.set(to as u32);
                    }
                });
                // The part stepped stays selected, so the next arrow steps it again.
                let words = format_duration(get(s).minutes, &u3);
                let number = |from: usize| {
                    let len = words[from..]
                        .find(|c: char| !c.is_ascii_digit())
                        .unwrap_or(words.len() - from);
                    (from, from + len)
                };
                let (from, to) = match words.find(' ') {
                    Some(at) if !hours => number(at + 1),
                    _ => number(0),
                };
                a.set_selection(select.clone(), from, to);
                true
            });
        let shell = InputShell::new()
            .key(format!("{key}:box"))
            .focused(cx.focus_within(&field_key))
            .invalid(self.model.invalid)
            .child(field)
            .build(cx)
            .w_full()
            .shake(self.model.refused);
        let error = (self.model.invalid && !self.invalid_words.is_empty()).then(|| {
            col()
                .pad_edges(weft::Edges {
                    top: t.spacing.s1,
                    ..weft::Edges::default()
                })
                .child(
                    text(self.invalid_words.clone())
                        .label(self.invalid_words)
                        .key(format!("{key}:error"))
                        .role(Role::Status)
                        .live(weft::Live::Polite)
                        .font_size(t.text.xs.size)
                        .color(tone_ink(t, Tone::Danger)),
                )
        });
        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .child(shell)
            .child(disclosure_body(format!("{key}:note"), t, error))
    }
}
