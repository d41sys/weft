//! [`TimeAgo`], [`FileSize`], [`DurationText`], [`MiddleTruncate`], [`HashAddress`] and
//! [`NameList`].

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Family, Key, Plural, Role, el, row, text, wrap_row};

use crate::button::{ButtonSize, CopyButton};
use crate::look::{Action, Travel, switch_in};
use crate::typography::TypeSize;

/// The forms of a counted phrase, `{n}` standing for the number (`"1 day"`, `"{n} days"`).
/// The form for a count follows the window's language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluralWords {
    forms: Vec<(Plural, String)>,
}

impl PluralWords {
    /// For a language with a form for one and a form for the rest.
    pub fn new(one: impl Into<String>, other: impl Into<String>) -> PluralWords {
        PluralWords {
            forms: vec![(Plural::One, one.into()), (Plural::Other, other.into())],
        }
    }

    /// Adds or replaces the words for `form`.
    pub fn form(mut self, form: Plural, words: impl Into<String>) -> PluralWords {
        let words = words.into();
        match self.forms.iter_mut().find(|(f, _)| *f == form) {
            Some(slot) => slot.1 = words,
            None => self.forms.push((form, words)),
        }
        self
    }

    /// The phrase for `n`, whose form is `form` and which is written `shown`.
    pub(super) fn pick(&self, form: Plural, shown: &str) -> String {
        self.forms
            .iter()
            .find(|(f, _)| *f == form)
            .or_else(|| self.forms.iter().find(|(f, _)| *f == Plural::Other))
            .map_or_else(String::new, |(_, words)| words.replace("{n}", shown))
    }

    /// The phrase for `n` in the window's language.
    pub(super) fn say(&self, cx: &Cx, n: u64) -> String {
        self.pick(cx.strings().form(n as f64), &cx.number(n as f64, 0))
    }
}

/// The unit a [`TimeAgo`] counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgoUnit {
    /// Under 45 seconds.
    Now,
    /// Minutes, up to an hour.
    Minutes,
    /// Hours, up to a day.
    Hours,
    /// Days, up to a week.
    Days,
    /// Weeks, up to 30 days.
    Weeks,
    /// Months of 30 days, up to a year.
    Months,
    /// Years of 365 days.
    Years,
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;
const MONTH: u64 = 30 * DAY;
const YEAR: u64 = 365 * DAY;

/// For a distance of `secs`: the unit and the count, and the first and the first-past-the-last
/// distance that read the same.
fn bucket(secs: u64) -> (AgoUnit, u64, u64, u64) {
    if secs < 45 {
        return (AgoUnit::Now, 0, 0, 45);
    }
    let (unit, size, from, to) = match secs {
        s if s < HOUR => (AgoUnit::Minutes, MINUTE, 45, HOUR),
        s if s < DAY => (AgoUnit::Hours, HOUR, HOUR, DAY),
        s if s < WEEK => (AgoUnit::Days, DAY, DAY, WEEK),
        s if s < MONTH => (AgoUnit::Weeks, WEEK, WEEK, MONTH),
        s if s < YEAR => (AgoUnit::Months, MONTH, MONTH, YEAR),
        _ => (AgoUnit::Years, YEAR, YEAR, u64::MAX),
    };
    let count = (secs / size).max(1);
    let low = if count == 1 {
        from
    } else {
        (count * size).max(from)
    };
    let high = (count + 1).saturating_mul(size).min(to);
    (unit, count, low, high)
}

/// How far `at` is from `now` (both in seconds since the same moment): the unit, the count, and
/// whether `at` is still to come.
pub fn time_ago(at: i64, now: i64) -> (AgoUnit, u64, bool) {
    let (unit, count, ..) = bucket(now.abs_diff(at));
    (unit, count, at > now && unit != AgoUnit::Now)
}

/// In how many seconds after `now` the words for `at` next change: tick then, not before.
pub fn time_ago_next_change(at: i64, now: i64) -> u64 {
    let secs = now.abs_diff(at);
    let (_, _, low, high) = bucket(secs);
    if at > now {
        // Coming closer. "Now" lasts through the moment itself and on the other side of it.
        if low == 0 {
            secs + high
        } else {
            secs - low + 1
        }
    } else {
        high - secs
    }
}

/// The words of a [`TimeAgo`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeAgoLabels {
    /// Under 45 seconds either way (`just now`).
    pub now: String,
    /// A time gone by, `{span}` standing for the distance (`{span} ago`).
    pub ago: String,
    /// A time to come (`in {span}`).
    pub ahead: String,
    /// Minutes.
    pub minutes: PluralWords,
    /// Hours.
    pub hours: PluralWords,
    /// Days.
    pub days: PluralWords,
    /// Weeks.
    pub weeks: PluralWords,
    /// Months.
    pub months: PluralWords,
    /// Years.
    pub years: PluralWords,
}

impl TimeAgoLabels {
    fn words(&self, cx: &Cx, at: i64, now: i64) -> String {
        let (unit, count, ahead) = time_ago(at, now);
        let span = match unit {
            AgoUnit::Now => return self.now.clone(),
            AgoUnit::Minutes => &self.minutes,
            AgoUnit::Hours => &self.hours,
            AgoUnit::Days => &self.days,
            AgoUnit::Weeks => &self.weeks,
            AgoUnit::Months => &self.months,
            AgoUnit::Years => &self.years,
        }
        .say(cx, count);
        if ahead { &self.ahead } else { &self.ago }.replace("{span}", &span)
    }
}

/// A line of quiet value text, `words`, that crosses over to the new words when they change.
/// The words are the name of the line.
pub(super) fn swapping<S: 'static>(cx: &Cx, key: Key, words: String, size: TypeSize) -> El<S> {
    let t = cx.theme();
    let name = words.clone();
    let inner = text(words.clone())
        .font_size(size.of(t).size)
        .color(t.colors.text_body)
        .tabular_nums()
        .wrap(false)
        .a11y_hidden(true);
    let slot = switch_in(format!("{}:{words}", key.as_str()), Travel::Swap, t, inner);
    row()
        .key(key)
        .role(Role::Text)
        .label(name)
        .shrink(0.0)
        .child(slot)
}

/// How long ago (or how soon) a moment is, from the `now` the app gives. The app gives a new
/// `now` when [`next_change`](Self::next_change) seconds have gone by.
pub struct TimeAgo {
    key: Key,
    at: i64,
    now: i64,
    labels: TimeAgoLabels,
    exact: Option<String>,
    size: TypeSize,
}

impl TimeAgo {
    /// The moment `at`, seen from `now`, both in seconds since the same moment.
    pub fn new(key: impl Into<Key>, at: i64, now: i64, labels: &TimeAgoLabels) -> TimeAgo {
        TimeAgo {
            key: key.into(),
            at,
            now,
            labels: labels.clone(),
            exact: None,
            size: TypeSize::Sm,
        }
    }

    /// The full date and time, shown on hover.
    pub fn exact(mut self, words: impl Into<String>) -> Self {
        self.exact = Some(words.into());
        self
    }

    /// The text size.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// In how many seconds the words change.
    pub fn next_change(&self) -> u64 {
        time_ago_next_change(self.at, self.now)
    }

    /// Builds the words.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let words = self.labels.words(cx, self.at, self.now);
        let line = swapping(cx, self.key, words, self.size);
        match self.exact {
            Some(exact) => line.tooltip(exact),
            None => line,
        }
    }
}

/// The words for the sizes of files, smallest first (`B`, `KB`, `MB`, `GB`, `TB`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileUnits(pub [String; 5]);

impl FileUnits {
    /// These words.
    pub fn new<U: Into<String>>(units: [U; 5]) -> FileUnits {
        FileUnits(units.map(Into::into))
    }

    /// `bytes` in the largest of these units it fills, steps of 1000 ("42.5 GB").
    pub fn words(&self, cx: &Cx, bytes: u64) -> String {
        let (value, unit, decimals) = file_size_parts(bytes, false);
        format!("{} {}", cx.number(value, decimals), self.0[unit])
    }
}

/// `bytes` as a number, the index of its unit and the decimals to write it with: one decimal
/// under 100, none for bytes. With `binary`, a step is 1024, else 1000.
pub fn file_size_parts(bytes: u64, binary: bool) -> (f64, usize, usize) {
    let step = if binary { 1024.0 } else { 1000.0 };
    let mut value = bytes as f64;
    let mut unit = 0;
    // What would round up to a whole step is written as one of the next unit.
    while unit < 4 && value >= step - 0.5 {
        value /= step;
        unit += 1;
    }
    let decimals = usize::from(unit > 0 && value < 99.95);
    (value, unit, decimals)
}

/// The size of a file in the largest unit that keeps it at one or more.
pub struct FileSize {
    key: Key,
    bytes: u64,
    units: FileUnits,
    binary: bool,
    size: TypeSize,
}

impl FileSize {
    /// `bytes` in the app's unit words.
    pub fn new(key: impl Into<Key>, bytes: u64, units: &FileUnits) -> FileSize {
        FileSize {
            key: key.into(),
            bytes,
            units: units.clone(),
            binary: false,
            size: TypeSize::Sm,
        }
    }

    /// Steps of 1024 instead of 1000.
    pub fn binary(mut self, on: bool) -> Self {
        self.binary = on;
        self
    }

    /// The text size.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Builds the words.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let (value, unit, decimals) = file_size_parts(self.bytes, self.binary);
        let words = format!("{} {}", cx.number(value, decimals), self.units.0[unit]);
        swapping(cx, self.key, words, self.size)
    }
}

/// The words for days, hours, minutes and seconds, written after their numbers (`d`, `h`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeUnits {
    /// Days.
    pub days: String,
    /// Hours.
    pub hours: String,
    /// Minutes.
    pub minutes: String,
    /// Seconds.
    pub seconds: String,
}

impl TimeUnits {
    /// These words.
    pub fn new(
        days: impl Into<String>,
        hours: impl Into<String>,
        minutes: impl Into<String>,
        seconds: impl Into<String>,
    ) -> TimeUnits {
        TimeUnits {
            days: days.into(),
            hours: hours.into(),
            minutes: minutes.into(),
            seconds: seconds.into(),
        }
    }
}

/// The two largest units of `seconds` that are not zero, as `(count, unit)`, unit `0` for
/// days to `3` for seconds; `0` seconds for nothing at all. A second unit is only taken when it
/// is the next one down.
pub fn duration_parts(seconds: u64) -> Vec<(u64, usize)> {
    let all = [
        seconds / DAY,
        seconds % DAY / HOUR,
        seconds % HOUR / MINUTE,
        seconds % MINUTE,
    ];
    let Some(first) = all.iter().position(|&n| n > 0) else {
        return vec![(0, 3)];
    };
    all.iter()
        .enumerate()
        .skip(first)
        .take(2)
        .filter(|(_, n)| **n > 0)
        .map(|(unit, &n)| (n, unit))
        .collect()
}

/// A length of time in words, its two largest units (`2d 4h`, `1h 24m`, `45s`).
pub struct DurationText {
    key: Key,
    seconds: u64,
    units: TimeUnits,
    size: TypeSize,
}

impl DurationText {
    /// `seconds` in the app's unit words.
    pub fn new(key: impl Into<Key>, seconds: u64, units: &TimeUnits) -> DurationText {
        DurationText {
            key: key.into(),
            seconds,
            units: units.clone(),
            size: TypeSize::Sm,
        }
    }

    /// The text size.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Builds the words.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let u = &self.units;
        let names = [&u.days, &u.hours, &u.minutes, &u.seconds];
        let words: Vec<String> = duration_parts(self.seconds)
            .into_iter()
            .map(|(n, unit)| format!("{}{}", cx.number(n as f64, 0), names[unit]))
            .collect();
        swapping(cx, self.key, words.join(" "), self.size)
    }
}

/// `value` with its middle cut out for an ellipsis, keeping `head` characters at the start and
/// `tail` at the end; unchanged when that would not be shorter.
pub fn shorten_middle(value: &str, head: usize, tail: usize) -> String {
    let n = value.chars().count();
    if n <= head.saturating_add(tail).saturating_add(1) {
        return value.to_owned();
    }
    let start: String = value.chars().take(head).collect();
    let end: String = value.chars().skip(n - tail).collect();
    format!("{start}…{end}")
}

/// A long value on one line that keeps its start and its end: as the box narrows, the middle
/// gives way. The whole value shows on hover and is what tools read.
pub struct MiddleTruncate {
    key: Key,
    value: String,
    keep: usize,
    mono: bool,
    size: TypeSize,
}

impl MiddleTruncate {
    /// The whole `value`.
    pub fn new(key: impl Into<Key>, value: impl Into<String>) -> MiddleTruncate {
        MiddleTruncate {
            key: key.into(),
            value: value.into(),
            keep: 8,
            mono: false,
            size: TypeSize::Sm,
        }
    }

    /// The characters at the end that are always shown (default `8`).
    pub fn keep_end(mut self, chars: usize) -> Self {
        self.keep = chars;
        self
    }

    /// Sets the value in the fixed width face.
    pub fn mono(mut self, on: bool) -> Self {
        self.mono = on;
        self
    }

    /// The text size.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Builds the line. It takes the width its parent gives it.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let chars = self.value.chars().count();
        let keep = self.keep.min(chars / 2);
        let cut = self
            .value
            .char_indices()
            .nth(chars - keep)
            .map_or(self.value.len(), |(i, _)| i);
        let (head, tail) = self.value.split_at(cut);
        let piece = |words: &str| {
            // A space beside the cut would be dropped at the end of a line.
            let e = text(words.replace(' ', "\u{a0}"))
                .font_size(self.size.of(t).size)
                .color(t.colors.text_body)
                .wrap(false)
                .a11y_hidden(true);
            if self.mono { e.family(Family::Mono) } else { e }
        };
        row()
            .key(self.key)
            .role(Role::Text)
            .label(self.value.clone())
            .tooltip(self.value.clone())
            .max_w(f32::MAX)
            .min_w(0.0)
            // Both ends of an address or a path read one way.
            .dir(weft::Direction::Ltr)
            // A head with no room left for its own dots is cut, never drawn over the tail.
            .clip()
            // The end comes right after the dots, wherever the line is cut.
            .child(
                piece(head)
                    .max_lines(1)
                    .min_w(0.0)
                    .shrink(1.0)
                    .trailing(piece(tail))
                    .trailing_close(),
            )
    }
}

/// A hash or an address shortened to its two ends, with a button that copies all of it.
pub struct HashAddress<S> {
    key: Key,
    value: String,
    copy_label: String,
    copied: bool,
    ends: (usize, usize),
    on_copy: Option<Action<S>>,
}

impl<S: 'static> HashAddress<S> {
    /// The whole `value`; `copy_label` names the button and `copied` shows its check.
    pub fn new(
        key: impl Into<Key>,
        value: impl Into<String>,
        copy_label: impl Into<String>,
        copied: bool,
    ) -> HashAddress<S> {
        HashAddress {
            key: key.into(),
            value: value.into(),
            copy_label: copy_label.into(),
            copied,
            ends: (6, 4),
            on_copy: None,
        }
    }

    /// The characters shown at the start and at the end (default `6` and `4`).
    pub fn ends(mut self, head: usize, tail: usize) -> Self {
        self.ends = (head, tail);
        self
    }

    /// Called after the value is copied.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the value and its button.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_owned();
        let shown = shorten_middle(&self.value, self.ends.0, self.ends.1);
        let mut copy = CopyButton::new(
            format!("{key}:copy"),
            self.copy_label,
            self.value.clone(),
            self.copied,
        )
        .size(ButtonSize::Compact);
        if let Some(f) = self.on_copy {
            copy = copy.on_copy(move |s, a| f(s, a));
        }
        row()
            .key(self.key)
            .align(Align::Center)
            .gap(t.spacing.s1)
            .shrink(0.0)
            .dir(weft::Direction::Ltr)
            .child(
                text(shown)
                    .key(format!("{key}:value"))
                    .label(self.value.clone())
                    .tooltip(self.value)
                    .family(Family::Mono)
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_body)
                    .wrap(false),
            )
            .child(copy.build(cx))
    }
}

/// The words that join the names of a [`NameList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameListLabels {
    /// Between two names (`", "`).
    pub comma: String,
    /// Before the last (`" and "`).
    pub and: String,
    /// The names not shown (`{n} others`).
    pub others: PluralWords,
}

/// `items` joined by the comma word, the last one by the and word.
pub fn join_names(items: &[String], comma: &str, and: &str) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{}{and}{last}", rest.join(comma)),
    }
}

/// Names in a sentence, the first few written and the rest counted: `Ana, Ben and 3 others`.
/// The count shows the other names on hover or focus, and tools read all of them.
pub struct NameList {
    key: Key,
    names: Vec<String>,
    labels: NameListLabels,
    max: usize,
    size: TypeSize,
}

impl NameList {
    /// These names, two of them written.
    pub fn new(
        key: impl Into<Key>,
        names: impl IntoIterator<Item = impl Into<String>>,
        labels: &NameListLabels,
    ) -> NameList {
        NameList {
            key: key.into(),
            names: names.into_iter().map(Into::into).collect(),
            labels: labels.clone(),
            max: 2,
            size: TypeSize::Sm,
        }
    }

    /// How many names are written before the rest are counted (default `2`, at least one). A
    /// lone name over is written too, not counted.
    pub fn max(mut self, n: usize) -> Self {
        self.max = n.max(1);
        self
    }

    /// The text size.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Builds the sentence.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let l = &self.labels;
        let all = join_names(&self.names, &l.comma, &l.and);
        let shown = if self.names.len() > self.max.saturating_add(1) {
            self.max
        } else {
            self.names.len()
        };
        let size = self.size.of(t).size;
        let words = |s: String| {
            text(s)
                .font_size(size)
                .color(t.colors.text_body)
                .wrap(false)
                .a11y_hidden(true)
        };
        let key = self.key.as_str().to_owned();
        let line = wrap_row()
            .key(self.key)
            .role(Role::Text)
            .label(all)
            .align(Align::Center);
        if shown == self.names.len() {
            return line.child(words(join_names(&self.names, &l.comma, &l.and)));
        }
        let rest = &self.names[shown..];
        let others = l.others.say(cx, rest.len() as u64);
        // A text's trailing space takes no room, so the gap before the count is its stand-in:
        // one space, less the room the count keeps for its ring.
        line.gap(if l.and.ends_with(char::is_whitespace) {
            size * 0.28 - 1.0
        } else {
            0.0
        })
        .child(words(format!(
            "{}{}",
            self.names[..shown].join(&l.comma),
            l.and
        )))
        .child(
            // The count is a stop of its own, so the keys reach the other names too.
            el().key(format!("{key}:others"))
                .role(Role::Text)
                .label(others.clone())
                .tooltip(rest.join(&l.comma))
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .radius(t.radii.small)
                // Room for the ring, clear of the words before it.
                .pad_xy(1.0, 0.0)
                .child(words(others).weight(t.text.weight.semibold)),
        )
    }
}
