//! [`LogoRotator`]: rows of marks in which one at a time gives way to another.

use weft::{Cx, El, Key, Role, el, wrap_row};

use crate::look::{Travel, scaled, switch_in};

/// Which marks a [`LogoRotator`] shows and where it changed last. Keep one in the state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RotatorModel {
    /// The mark in each place.
    shown: Vec<usize>,
    /// When each place last changed.
    changed: Vec<u64>,
    /// The place that changed last.
    at: usize,
    /// The next mark to look at.
    next: usize,
    turns: u64,
}

/// Whether two places of rows of `columns` are the same one or side by side, across or down.
fn touching(a: usize, b: usize, columns: usize) -> bool {
    let columns = columns.max(1);
    (a / columns).abs_diff(b / columns) + (a % columns).abs_diff(b % columns) <= 1
}

impl RotatorModel {
    /// The mark at place `i` of `slots`, of `marks` marks.
    pub fn mark(&self, i: usize, slots: usize, marks: usize) -> usize {
        match self.shown.get(i) {
            Some(&m) if self.shown.len() == slots && m < marks => m,
            _ => i % marks.max(1),
        }
    }

    /// Changes one mark: the place that has waited longest among those not beside the last one,
    /// for the next mark that is not on show. Nothing changes when every mark is on show.
    pub fn turn(&mut self, marks: usize, slots: usize, columns: usize) {
        if slots == 0 || marks <= slots {
            return;
        }
        if self.shown.len() != slots || self.shown.iter().any(|&m| m >= marks) {
            self.shown = (0..slots).collect();
            self.changed = vec![0; slots];
            self.at = slots - 1;
            self.next = slots;
            self.turns = 0;
        }
        self.turns += 1;
        // A stride through the places, so that the order does not read left to right.
        let order = |i: usize| (i * 7 + 3) % slots.max(1);
        let place = (0..slots)
            .filter(|&i| !touching(i, self.at, columns))
            .min_by_key(|&i| (self.changed[i], order(i), i))
            .unwrap_or((self.at + 1) % slots);
        while self.shown.contains(&(self.next % marks)) {
            self.next += 1;
        }
        self.shown[place] = self.next % marks;
        self.next += 1;
        self.changed[place] = self.turns;
        self.at = place;
    }
}

/// Rows of marks (of partners, of tools) with more of them than places: every few seconds one
/// place changes, never one beside the last. It stands still while the pointer is over it and
/// under reduced motion.
pub struct LogoRotator<S> {
    key: Key,
    label: String,
    marks: Vec<(String, El<S>)>,
    model: RotatorModel,
    get: fn(&mut S) -> &mut RotatorModel,
    columns: usize,
    rows: usize,
    every: f32,
    cell: (f32, f32),
}

impl<S: 'static> LogoRotator<S> {
    /// A rotator named `label` of `marks` (each a name and what is drawn), with the model `get`
    /// finds and `model` is now.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        marks: Vec<(String, El<S>)>,
        model: &RotatorModel,
        get: fn(&mut S) -> &mut RotatorModel,
    ) -> LogoRotator<S> {
        LogoRotator {
            key: key.into(),
            label: label.into(),
            marks,
            model: model.clone(),
            get,
            columns: 4,
            rows: 2,
            every: 2.0,
            cell: (128.0, 56.0),
        }
    }

    /// How many places across and down (4 by 2 unless set).
    pub fn grid(mut self, columns: usize, rows: usize) -> Self {
        self.columns = columns.clamp(1, 12);
        self.rows = rows.clamp(1, 12);
        self
    }

    /// Seconds between one change and the next (2 unless set).
    pub fn every(mut self, seconds: f32) -> Self {
        if seconds.is_finite() {
            self.every = seconds.max(0.5);
        }
        self
    }

    /// The size of each place.
    pub fn cell(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.cell = (width.max(24.0), height.max(24.0));
        }
        self
    }

    /// Builds the rows.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_owned();
        let (columns, get, marks) = (self.columns, self.get, self.marks.len());
        let slots = (columns * self.rows).min(marks);
        // The places grow with the text, so that a mark of words stays inside its own.
        let (w, h) = (scaled(t, self.cell.0), scaled(t, self.cell.1));
        let gap = t.spacing.s3;
        let mut left: Vec<Option<(String, El<S>)>> = self.marks.into_iter().map(Some).collect();
        let places: Vec<El<S>> = (0..slots)
            .map(|i| {
                let m = self.model.mark(i, slots, marks);
                let mut place = el()
                    .key(format!("{k}:place:{i}"))
                    .role(Role::Image)
                    .size(w, h)
                    .shrink(0.0);
                if let Some((name, mark)) = left.get_mut(m).and_then(Option::take) {
                    let face = el()
                        .absolute()
                        .left(0.0)
                        .top(0.0)
                        .size(w, h)
                        .center()
                        .a11y_hidden(true)
                        .child(mark);
                    place = place.label(name).child(switch_in(
                        format!("{k}:mark:{m}"),
                        Travel::Swap,
                        t,
                        face,
                    ));
                }
                place
            })
            .collect();
        let width = columns as f32 * (w + gap) - gap;
        // Where there is less room than the rows ask for, the places wrap.
        let mut view = wrap_row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .max_w(width)
            .justify(weft::Justify::Center)
            .gap(gap)
            .line_gap(gap)
            .children(places);
        if marks > slots && !cx.reduced_motion() {
            view = view.on_visible_interval_with(self.every, move |s, _| {
                get(s).turn(marks, slots, columns);
            });
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_place_changes_at_a_time_never_beside_the_last_and_no_mark_twice() {
        let mut m = RotatorModel::default();
        let (marks, slots, columns) = (11, 8, 4);
        let at = |m: &RotatorModel| {
            (0..slots)
                .map(|i| m.mark(i, slots, marks))
                .collect::<Vec<_>>()
        };
        let mut last: Option<usize> = None;
        let mut used = std::collections::HashSet::new();
        for _ in 0..60 {
            let before = at(&m);
            m.turn(marks, slots, columns);
            let after = at(&m);
            let changed: Vec<usize> = (0..slots).filter(|&i| before[i] != after[i]).collect();
            assert_eq!(changed.len(), 1);
            if let Some(last) = last {
                assert!(
                    !touching(changed[0], last, columns),
                    "{last} then {changed:?}"
                );
            }
            last = Some(changed[0]);
            used.insert(changed[0]);
            let mut sorted = after.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), slots);
        }
        assert_eq!(used.len(), slots, "every place has its turn");
        m.turn(3, 0, 0);
    }
}
