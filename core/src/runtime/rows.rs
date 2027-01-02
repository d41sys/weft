//! Long lists in the runtime: which rows of a list are built, building them, and measuring them
//! once they are laid out. Nothing here visits every row: a frame looks at the rows built, and
//! asks the sums in `list::Heights` for the rest.

use std::collections::HashSet;

use foldhash::{HashMap, HashMapExt as _};

use super::RuntimeCore;
use super::scrolling::ReqKind;
use crate::cx::{Cx, PhaseAsk};
use crate::el::{Align, Dir, Justify, Key, Len, Props, RawEl, el};
use crate::keep::{self, NodeId};
use crate::list::{ListSpec, ListState, MAX_BUILT};
use crate::scroll::into_view;

/// What a row of a list asked of `Cx::phase` or `Cx::phased`, and which row of which list asked
/// it: a step of it builds that list's rows again, and the ask goes when the row does.
#[derive(Clone, Copy, Debug)]
pub(super) struct RowAsk {
    pub list: NodeId,
    pub row: usize,
    pub ask: PhaseAsk,
}

/// The most times `finish_rows` goes round: rows built and measured move the view, which asks
/// for others, but it holds still within a few.
const FINISH_ROUNDS: usize = 16;

/// Which rows of a list to build: `first` up to `last` (not including it) in a run, one
/// more outside it that is held (`held_row`), and the section header kept above the run.
struct Plan {
    id: NodeId,
    first: usize,
    last: usize,
    pinned: Option<usize>,
    /// The section header above the run that stays at the top of the view.
    header: Option<usize>,
}

/// Where what a drag keeps in place in a view is, against a list in the view.
enum Held {
    /// Nothing is kept in place by a drag.
    No,
    /// It is not in the list.
    Elsewhere,
    /// It is in row `row` of the list, which has this key and starts `top` px into it.
    Row { row: usize, key: Key, top: f64 },
}

impl Plan {
    /// The rows to build, in order.
    fn rows(&self) -> Vec<usize> {
        let mut rows = Vec::with_capacity(self.last - self.first + 2);
        if let Some(h) = self.header {
            rows.push(h);
        }
        if let Some(p) = self.pinned.filter(|&p| p < self.first) {
            rows.push(p);
        }
        rows.extend(self.first..self.last);
        if let Some(p) = self.pinned.filter(|&p| p >= self.last) {
            rows.push(p);
        }
        rows
    }
}

/// Whether a list gets the height of its whole length (it has none of its own, and is not a
/// scroll view itself): then its box, and the content of what it is in, is as long as the list.
pub(super) fn sized_by_rows(p: &Props) -> bool {
    p.list.is_some() && p.height == Len::Auto && !p.scroll.y
}

/// The section header that is to stay at the top of the view, when its row is not in the run
/// that starts at `first`: the one that governs the row at the top of the view (`v0`).
fn header_above(spec: &ListSpec, st: &ListState, first: usize, v0: f64) -> Option<usize> {
    let headers = spec.headers.as_deref()?;
    let row = headers.row_of(headers.governing(st.heights.row_at(v0))?);
    (row < first && row < spec.count).then_some(row)
}

fn covers(st: &ListState, count: usize, overscan: f32, v0: f64, v1: f64) -> bool {
    let half = f64::from(overscan) * 0.5;
    let lo = st.heights.row_at(v0 - half);
    let hi = st.heights.row_at(v1 + half);
    (st.first <= lo || st.first == 0) && (st.last > hi || st.last >= count)
}

/// The rows to build for a view from `v0` to `v1`: those in it and those near it, at most
/// `MAX_BUILT`, the ones in it first.
fn wanted(st: &ListState, count: usize, overscan: f32, v0: f64, v1: f64) -> (usize, usize) {
    let over = f64::from(overscan);
    let row_at = |y: f64| st.heights.row_at(y);
    let end = |y: f64| (row_at(y) + 1).min(count);
    let (first, last) = (row_at(v0 - over), end(v1 + over));
    if last.saturating_sub(first) <= MAX_BUILT {
        return (first, last);
    }
    let (seen, seen_end) = (row_at(v0), end(v1));
    let spare = MAX_BUILT.saturating_sub(seen_end.saturating_sub(seen));
    let first = first.max(seen.saturating_sub(spare / 2));
    (first, last.min(first + MAX_BUILT))
}

impl RuntimeCore {
    /// The list `li` has placeholders, and the frame can still afford to build rows for them.
    pub(super) fn wants_more_rows(&self, li: usize) -> bool {
        self.has_placeholders(li) && self.row_budget.allowance(self.stats.texts_shaped) > 0
    }

    /// Where row 0 of the list `li` starts, in the content of the scroll view `si` it is in
    /// (that is the list itself, or something around it).
    pub(super) fn stack_origin(&self, li: usize, si: usize) -> f64 {
        let n = &self.nodes[li];
        let mut y = f64::from(n.rect.y + n.border[0] + n.padding[0]);
        if si != li {
            let mut at = n.parent;
            while let Some(p) = at {
                if p == si {
                    break;
                }
                y += self.nodes[p].shift.1;
                at = self.nodes[p].parent;
            }
        }
        y - self.origin_of(si).1
    }

    /// The part of the list `li`, as a span of its length from the start of row 0, that shows.
    /// Before the view around it has a size, it is as much as fits the window.
    pub(super) fn view_span(&self, li: usize) -> (f64, f64) {
        let window = f64::from(self.size.1);
        match self.scroller_at_or_above(li) {
            Some(si) => {
                let sc = self.nodes[si].scroll.as_deref().expect("a view");
                if sc.view.1 > 0.0 {
                    let v0 = sc.y - self.stack_origin(li, si);
                    (v0, v0 + f64::from(sc.view.1))
                } else {
                    (sc.y, sc.y + window)
                }
            }
            None => {
                let n = &self.nodes[li];
                let top = f64::from(n.rect.y + n.border[0] + n.padding[0]);
                (-top, -top + window)
            }
        }
    }

    /// The row of the list `li` that stays built wherever the list is scrolled: the one that
    /// something in focus is in, else the one an open menu has the `selection_action` of.
    fn held_row(&self, li: usize) -> Option<usize> {
        let acted = || self.auto_menu.as_ref()?.action_of();
        self.focus
            .and_then(|id| self.row_with(li, id))
            .or_else(|| self.row_with(li, acted()?))
    }

    /// The row of the list `li` that the element `id` is in.
    fn row_with(&self, li: usize, id: NodeId) -> Option<usize> {
        let mut at = self.index_of(id)?;
        loop {
            let p = self.frame_parent(at)?;
            if p == li {
                let k = self.nodes[li].children.iter().position(|&c| c == at)?;
                return self.nodes[li].list.as_ref()?.idx.get(k).copied();
            }
            at = p;
        }
    }

    /// The list `li` has rows built for somewhere else than where the view is.
    pub(super) fn wants_rows(&self, li: usize) -> bool {
        let (Some(spec), Some(st)) = (&self.nodes[li].props.list, self.nodes[li].list.as_deref())
        else {
            return false;
        };
        if spec.count == 0 {
            return !st.idx.is_empty();
        }
        if st.last <= st.first {
            return true;
        }
        let (v0, v1) = self.view_span(li);
        if st.last - st.first >= MAX_BUILT {
            // As many as may be built: other ones only when the view is somewhere else.
            return wanted(st, spec.count, spec.overscan, v0, v1) != (st.first, st.last);
        }
        !covers(st, spec.count, spec.overscan, v0, v1)
            || header_above(spec, st, st.first, v0) != st.header
    }

    /// Brings what the list `li` remembers in line with its count: rows added before the first
    /// one built (found by its key) push the heights along, rows added or taken at the end grow
    /// or cut them. `ran`: the view ran, so rows may have come and gone anywhere in the list. True
    /// when the rows built are not the rows they were.
    fn sync_structure(&mut self, li: usize, spec: &ListSpec, ran: bool) -> bool {
        let held = self.drag_held(li);
        let gap = f64::from(self.nodes[li].props.gap);
        let node = &mut *self.nodes[li];
        let st = node.list.as_deref_mut().expect("a list");
        st.heights.gap = gap;
        let count = spec.count;
        let before = st.heights.len();
        let estimate = spec.estimate.as_deref();
        let mut moved = false;
        let mut change = None;
        if let Some(first_key) = st.first_key.clone().filter(|_| !st.idx.is_empty()) {
            let is_first = |i: usize| i < count && (spec.key)(i) == first_key;
            let first = st.first;
            // Where the first row built went: nowhere, or as far as rows were added or taken
            // before it, or (when the list was shuffled) wherever its key is now.
            let to = if is_first(first) {
                Some(first)
            } else if count > before && is_first(first + (count - before)) {
                Some(first + (count - before))
            } else if count < before
                && first >= before - count
                && is_first(first - (before - count))
            {
                Some(first - (before - count))
            } else {
                (0..count).find(|&i| is_first(i))
            };
            if let Some(to) = to.filter(|&to| to != first) {
                if to > first {
                    st.heights.prepend(to - first, estimate);
                    change = Some((to - first, st.heights.offset(to - first)));
                } else {
                    let gone = st.heights.offset(first - to);
                    st.heights.remove_front(first - to);
                    change = Some((to.wrapping_sub(first), -gone));
                }
                let along = |r: usize| -> Option<usize> {
                    if to > first {
                        r.checked_add(to - first).filter(|&nr| nr < count)
                    } else {
                        r.checked_sub(first - to).filter(|&nr| nr < count)
                    }
                };
                let last = if to > first {
                    st.last.saturating_add(to - first)
                } else {
                    st.last.saturating_sub(first - to)
                };
                st.first = to;
                st.last = last.min(count).max(to);
                st.pinned = st.pinned.and_then(along);
                if st.pinned.is_none() {
                    st.pinned_id = None;
                }
                st.header = st.header.and_then(along);
                if st.header.is_none() {
                    st.header_id = None;
                }
                // The rows built went along with their first: what they are keeps its place.
                // Rows removed from the front (`r + to < first`) are dropped rather than
                // saturating to `0` and colliding with row `first - to`.
                let mut keep = Vec::with_capacity(st.idx.len());
                let mut idx = Vec::with_capacity(st.idx.len());
                for &r in &st.idx {
                    if let Some(nr) = along(r) {
                        idx.push(nr);
                        keep.push(true);
                    } else {
                        keep.push(false);
                    }
                }
                st.idx = idx;
                st.placeholders = st.placeholders.iter().filter_map(|&r| along(r)).collect();
                if node.children.len() == keep.len() {
                    let mut it = keep.into_iter();
                    node.children.retain(|_| it.next().unwrap_or(false));
                }
                moved = true;
            }
        }
        st.heights.resize(count, estimate);
        st.count = count;
        let shifts = [change.map_or(0, |(by, _)| by), count.wrapping_sub(before)];
        if ran {
            self.selected_rows_follow(li, spec, shifts);
        }
        let change = match held {
            Held::No => change,
            // The layout moves what is held, and the view goes with it then.
            Held::Elsewhere => None,
            Held::Row { row, key, top } => match spec.find_row(&key, row, shifts) {
                Some(to) => {
                    let st = self.nodes[li].list.as_deref().expect("a list");
                    let amount = st.heights.offset(to) - top;
                    (to != row).then_some((to.wrapping_sub(row), amount))
                }
                None => change,
            },
        };
        if let Some((by, amount)) = change {
            self.readers_follow(li, by, amount);
        }
        moved
    }

    /// Where what a drag keeps in place in the view around the list `li` is, against the list.
    fn drag_held(&self, li: usize) -> Held {
        let Some(si) = self
            .scroller_at_or_above(li)
            .filter(|&si| self.drag_holds(si))
        else {
            return Held::No;
        };
        let anchor = self.nodes[si].scroll.as_deref().and_then(|sc| sc.anchor);
        let Some(mut at) = anchor.and_then(|a| self.index_of(a.id)) else {
            return Held::No;
        };
        while let Some(p) = self.nodes[at].parent {
            if p == li {
                let n = &self.nodes[li];
                let st = n.list.as_deref().expect("a list");
                let k = n.children.iter().position(|&c| c == at);
                let row = k.and_then(|k| st.idx.get(k).copied());
                return match (row, self.nodes[at].props.key.clone()) {
                    (Some(row), Some(key)) => Held::Row {
                        row,
                        key,
                        top: st.heights.offset(row),
                    },
                    _ => Held::No,
                };
            }
            at = p;
        }
        Held::Elsewhere
    }

    /// Rows came in front of what is being read in the list (`by` of them, as a number that wraps
    /// for rows taken away), `amount` px of content: it is `amount` further on.
    fn readers_follow(&mut self, li: usize, by: usize, amount: f64) {
        let id = self.nodes[li].id;
        let Some(si) = self.scroller_at_or_above(li) else {
            return;
        };
        let held = self.drag_holds(si);
        let sc = self.nodes[si].scroll.as_deref_mut().expect("a view");
        sc.y = (sc.y + amount).max(0.0);
        if let Some(a) = sc.anchor.as_mut() {
            let row = a.row.as_mut().filter(|(lid, _)| *lid == id);
            if held || row.is_some() {
                a.y += amount;
            }
            if let Some((_, row)) = row {
                *row = row.wrapping_add(by);
            }
        }
        self.list = None;
    }

    /// What to build for the list `li`, when it is not what is built. `more`: the frame can
    /// still afford rows, so placeholders left from before are to be built.
    fn plan_rows(&self, li: usize, spec: &ListSpec, force: bool, more: bool) -> Option<Plan> {
        let n = &self.nodes[li];
        let st = n.list.as_deref().expect("a list");
        let id = n.id;
        let count = spec.count;
        if count == 0 {
            return (force || !st.idx.is_empty()).then_some(Plan {
                id,
                first: 0,
                last: 0,
                pinned: None,
                header: None,
            });
        }
        let (v0, v1) = self.view_span(li);
        let built = st.last > st.first && st.first < count;
        let capped = st.last - st.first.min(st.last) >= MAX_BUILT;
        let want = wanted(st, count, spec.overscan, v0, v1);
        let covered = built && !capped && covers(st, count, spec.overscan, v0, v1);
        let (first, last) = if covered {
            (
                st.first,
                st.last.min(count).min(st.first.saturating_add(MAX_BUILT)),
            )
        } else {
            want
        };
        let header = header_above(spec, st, first, v0);
        let pinned = self
            .held_row(li)
            .filter(|&r| r < count && (r < first || r >= last) && Some(r) != header);
        let waiting = more && !st.placeholders.is_empty();
        let same = built
            && (first, last) == (st.first, st.last)
            && pinned == st.pinned
            && header == st.header
            && !waiting;
        (force || !same).then_some(Plan {
            id,
            first,
            last,
            pinned,
            header,
        })
    }

    /// Which of the rows `fresh`, none of them built, to build now: the `allow` nearest the
    /// middle of the view, those that show before those that are only near it.
    fn pick_rows(&self, li: usize, fresh: &[usize], allow: usize) -> HashSet<usize> {
        if fresh.len() <= allow {
            return fresh.iter().copied().collect();
        }
        let st = self.nodes[li].list.as_deref().expect("a list");
        let (v0, v1) = self.view_span(li);
        let mid = (v0 + v1) * 0.5;
        let mut ranked: Vec<(bool, f64, usize)> = fresh
            .iter()
            .map(|&r| {
                let (top, h) = (st.heights.offset(r), st.heights.height(r));
                let shows = top + h > v0 && top < v1;
                (!shows, (top + h * 0.5 - mid).abs(), r)
            })
            .collect();
        ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        ranked.into_iter().take(allow).map(|(_, _, r)| r).collect()
    }

    /// Which of `rows`, those in `real` aside, are built in another place, by their keys.
    fn built_elsewhere(
        &self,
        li: usize,
        spec: &ListSpec,
        rows: &[usize],
        real: &HashSet<usize>,
    ) -> HashSet<usize> {
        let n = &self.nodes[li];
        let st = n.list.as_deref().expect("a list");
        let mut keys: Option<HashSet<&Key>> = None;
        rows.iter()
            .copied()
            .filter(|r| {
                !real.contains(r)
                    && keys
                        .get_or_insert_with(|| {
                            n.children
                                .iter()
                                .enumerate()
                                .filter(|&(k, _)| !st.is_placeholder(k))
                                .filter_map(|(_, &c)| self.nodes[c].props.key.as_ref())
                                .collect()
                        })
                        .contains(&(spec.key)(*r))
            })
            .collect()
    }

    /// What shows where row `row` of the list `li` is not built yet: a quiet surface of the
    /// height the list guesses for it.
    fn placeholder(&self, li: usize, row: usize, key: Key) -> RawEl {
        let st = self.nodes[li].list.as_deref().expect("a list");
        let t = self.theme_at(li);
        el::<()>()
            .key(key)
            .h(st.heights.height(row) as f32)
            .fill(t.colors.sunken)
            .radius(t.radii.small)
            .into_raw()
    }

    /// Some list has rows that are placeholders.
    fn any_placeholders(&self) -> bool {
        self.stateful.iter().any(|&i| self.has_placeholders(i))
    }

    /// Whether `i` is a list with rows it still shows as placeholders.
    pub(super) fn has_placeholders(&self, i: usize) -> bool {
        self.nodes[i]
            .list
            .as_deref()
            .is_some_and(|l| !l.placeholders.is_empty())
    }

    /// Builds what the lists still show as placeholders, however many texts it takes: what a
    /// script waits for before it looks, and what a copy of rows needs.
    pub fn finish_rows(&mut self) {
        let texts = std::mem::replace(&mut self.row_budget.texts, usize::MAX);
        for _ in 0..FINISH_ROUNDS {
            self.ensure_layout();
            if !self.any_placeholders() {
                break;
            }
        }
        self.row_budget.texts = texts;
    }

    /// How many texts a frame may shape for rows that come into view (the runtime starts with a
    /// budget made for a few ms a frame). Rows that do not fit are placeholders until a later
    /// frame; a frame goes at most one batch of rows past the number. `usize::MAX` takes the
    /// limit away; a test sets it to see rows arrive a little at a time.
    pub fn set_row_budget(&mut self, texts: usize) {
        self.row_budget.texts = texts.max(1);
    }

    /// Builds the rows the lists need: the ones in view and around it, with the state and the
    /// theme as they are now, and puts them in as the children of the lists. A list whose rows
    /// are the ones in view and were not asked for again (`rows_force`: the view ran) is left
    /// alone. Rows that were not built before are built as the frame's budget allows, the ones
    /// nearest the middle of the view first; the others are placeholders for now. True when rows
    /// were built.
    pub(super) fn sync_rows(&mut self) -> bool {
        let force = std::mem::take(&mut self.rows_force);
        let redo = std::mem::take(&mut self.rows_redo);
        self.rows_wanted = false;
        let mut lists: Vec<NodeId> = self
            .stateful
            .iter()
            .map(|&i| &self.nodes[i])
            .filter(|n| n.list.is_some())
            .map(|n| n.id)
            .collect();
        // A list that is gone takes what its rows asked with it.
        let alive: HashSet<NodeId> = lists.iter().copied().collect();
        self.row_asks.retain(|a| alive.contains(&a.list));
        // A round for each level of lists in the rows of lists.
        let mut built = false;
        while !lists.is_empty() {
            let (some, inside) = self.sync_rows_of(&lists, force, &redo);
            built |= some;
            lists = inside;
        }
        self.rows_pending = self.any_placeholders();
        built
    }

    /// One round of `sync_rows`, for `lists`. Returns whether rows were built, and the lists that
    /// are in a row of one whose rows were: they are for the next round, with what their row, now
    /// built again, says of them.
    fn sync_rows_of(
        &mut self,
        lists: &[NodeId],
        force: bool,
        redo: &HashSet<(NodeId, usize)>,
    ) -> (bool, Vec<NodeId>) {
        let mut allow = self.row_budget.allowance(self.stats.texts_shaped);
        let mut plans: Vec<(ListSpec, Plan, bool, HashSet<usize>)> = Vec::new();
        let mut inside = Vec::new();
        let wanted: HashSet<NodeId> = lists.iter().copied().collect();
        for k in 0..self.stateful.len() {
            let li = self.stateful[k];
            if !wanted.contains(&self.nodes[li].id) {
                continue;
            }
            let Some(spec) = self.nodes[li].props.list.clone() else {
                continue;
            };
            let mut above = self.nodes[li].parent;
            while let Some(p) = above
                && !plans
                    .iter()
                    .any(|(_, plan, ..)| plan.id == self.nodes[p].id)
            {
                above = self.nodes[p].parent;
            }
            if above.is_some() {
                inside.push(self.nodes[li].id);
                continue;
            }
            let moved = self.sync_structure(li, &spec, force);
            let all = force || moved;
            // The rows a step of their own asks to build again; the list's other rows stay.
            let id = self.nodes[li].id;
            let again: HashSet<usize> = redo
                .iter()
                .filter(|&&(list, _)| list == id)
                .map(|&(_, row)| row)
                .collect();
            if let Some(plan) = self.plan_rows(li, &spec, all || !again.is_empty(), allow > 0) {
                plans.push((spec, plan, all, again));
            }
        }
        if plans.is_empty() {
            return (false, inside);
        }

        view_cx!(self, cx, _drag);
        // Which row asked which of the `Cx::phase` asks the rows made, by their place in them.
        let mut asked: Vec<(NodeId, usize, usize)> = Vec::new();
        let mut jobs: HashMap<NodeId, Vec<RawEl>> = HashMap::new();
        // The view ran: rows that are new beside rows already built came with the state, and
        // play their `enter`.
        let mut entering = HashSet::new();
        let mut keys: Vec<Vec<Key>> = Vec::new();
        let mut holders: Vec<HashSet<usize>> = Vec::new();
        for (spec, plan, all, again) in &plans {
            let rows = plan.rows();
            let li = self.index_of(plan.id);
            let theme = li.and_then(|li| keep::part_theme(&self.nodes, li).cloned());
            // The rows that are built, not placeholders.
            let real: HashSet<usize> = li
                .and_then(|li| self.nodes[li].list.as_deref())
                .map_or_else(HashSet::new, |l| {
                    l.idx
                        .iter()
                        .copied()
                        .filter(|r| !l.placeholders.contains(r))
                        .collect()
                });
            // Those that are in another place than they were, as rows came or went between the
            // rows built: what is on screen does not turn into a placeholder for that.
            let elsewhere = match li {
                Some(li) if *all => self.built_elsewhere(li, spec, &rows, &real),
                _ => HashSet::new(),
            };
            // The rows to build that were not built: as many as the budget leaves. A row with the
            // focus is built whatever it costs.
            let fresh: Vec<usize> = rows
                .iter()
                .copied()
                .filter(|r| {
                    !real.contains(r)
                        && !elsewhere.contains(r)
                        && plan.pinned != Some(*r)
                        && plan.header != Some(*r)
                })
                .collect();
            if force && !real.is_empty() {
                entering.insert(plan.id);
            }
            let chosen = match li {
                Some(li) => self.pick_rows(li, &fresh, allow),
                None => HashSet::new(),
            };
            allow = allow.saturating_sub(chosen.len());
            self.row_budget.built += chosen.len();
            let mut holder = HashSet::new();
            // The rows that stay built (kept or built again); what any other row asked goes.
            let mut standing = HashSet::new();
            let mut els = Vec::with_capacity(rows.len());
            let mut row_keys = Vec::with_capacity(rows.len());
            let mut built = 0;
            for idx in rows {
                let key = (spec.key)(idx);
                let is_real = real.contains(&idx);
                let el = if is_real && !all && !again.contains(&idx) {
                    // What the rows say has not changed: the rows that are built stay as they are.
                    standing.insert(idx);
                    keep::kept(key.clone())
                } else if is_real
                    || elsewhere.contains(&idx)
                    || chosen.contains(&idx)
                    || plan.pinned == Some(idx)
                    || plan.header == Some(idx)
                {
                    built += 1;
                    // The row holds its own asks: one it shared with a row before it would go
                    // when that row is built again or dropped, and leave this one still.
                    let from = cx.own_phases();
                    let mut el = match &theme {
                        Some(theme) => cx.with_theme(theme, |cx| (spec.row)(&*self.state, cx, idx)),
                        None => (spec.row)(&*self.state, &cx, idx),
                    };
                    el.set_key(key.clone());
                    // The row is built again: what it asked before is replaced by what it asks
                    // now.
                    self.row_asks
                        .retain(|a| !(a.list == plan.id && a.row == idx));
                    asked.extend((from..cx.phased_len()).map(|k| (plan.id, idx, k)));
                    el
                } else {
                    holder.insert(idx);
                    self.placeholder(li.expect("a list"), idx, key.clone())
                };
                if !holder.contains(&idx) {
                    standing.insert(idx);
                }
                els.push(el);
                row_keys.push(key);
            }
            self.stats.rows_built += built;
            self.row_asks
                .retain(|a| a.list != plan.id || standing.contains(&a.row));
            jobs.insert(plan.id, els);
            keys.push(row_keys);
            holders.push(holder);
        }
        let phased = cx.take_phased();
        self.next_ask += phased.len() as u64;
        for (list, row, k) in asked {
            self.row_asks.push(RowAsk {
                list,
                row,
                ask: phased[k],
            });
        }
        // What the rows asked of selections, compositions, pictures and media is answered as
        // the view's asks are, until the view runs again and asks them all anew.
        for ask in cx.take_selection_asked() {
            if !self.selection_asks.contains(&ask) {
                self.selection_asks.push(ask);
            }
        }
        for ask in cx.take_composition_asked() {
            if !self.composition_asks.contains(&ask) {
                self.composition_asks.push(ask);
            }
        }
        for ask in cx.take_picture_asked() {
            if !self.pictures.holds(ask.picture.key()) {
                self.layout_stale = true;
            }
            if !self.picture_asks.contains(&ask) {
                self.picture_asks.push(ask);
            }
        }
        for ask in cx.take_media_asked() {
            if !self.media.asks.contains(&ask) {
                self.media.asks.push(ask);
            }
        }
        self.view_reads |= cx.reads();
        for ask in cx.take_asked() {
            if !self.focus_asks.contains(&ask) {
                self.focus_asks.push(ask);
            }
        }
        for ask in cx.take_scroll_asked() {
            if !self.scroll_asks.contains(&ask) {
                self.scroll_asks.push(ask);
            }
        }

        let old = std::mem::take(&mut self.nodes);
        let (nodes, changed) =
            keep::reconcile_rows(old, jobs, &entering, &mut self.next_id, &mut self.stats);
        self.set_nodes(nodes);
        self.relight();
        self.sel_stale = true;
        self.layout_stale |= changed;
        self.settle_stale = true;
        self.targets_stale = true;
        self.list = None;
        self.prune();

        for (((_, plan, _, _), row_keys), holder) in plans.iter().zip(keys).zip(holders) {
            let Some(li) = self.index_of(plan.id) else {
                continue;
            };
            let rows = plan.rows();
            let pinned_id = plan
                .pinned
                .and_then(|p| rows.iter().position(|&r| r == p))
                .and_then(|k| self.nodes[li].children.get(k))
                .map(|&c| self.nodes[c].id);
            let header_id = plan
                .header
                .and_then(|h| rows.iter().position(|&r| r == h))
                .and_then(|k| self.nodes[li].children.get(k))
                .map(|&c| self.nodes[c].id);
            let first_key = rows
                .iter()
                .position(|&r| r == plan.first)
                .and_then(|k| row_keys.get(k).cloned());
            let st = self.nodes[li].list.as_deref_mut().expect("a list");
            st.first = plan.first;
            st.last = plan.last;
            st.pinned = plan.pinned;
            st.pinned_id = pinned_id;
            st.header = plan.header;
            st.header_id = header_id;
            st.idx = rows;
            st.placeholders = holder;
            st.first_key = first_key;
        }
        (true, inside)
    }

    /// Takes the heights of the rows of the list `li` from the layout. True when the length of
    /// the list is not what it was laid out with, so the layout is to be made again.
    pub(super) fn measure_rows(&mut self, li: usize) -> bool {
        let n = &self.nodes[li];
        let Some(st) = n.list.as_deref() else {
            return false;
        };
        let measured: Vec<(usize, f32, bool)> = n
            .children
            .iter()
            .zip(&st.idx)
            .map(|(&c, &idx)| (idx, self.nodes[c].rect.h, st.placeholders.contains(&idx)))
            .collect();
        let by_rows = sized_by_rows(&n.props);
        let st = self.nodes[li].list.as_deref_mut().expect("a list");
        for (idx, h, placeholder) in measured {
            if placeholder {
                st.heights.guess(idx, h);
            } else {
                st.heights.set(idx, h);
            }
        }
        let shift = st.heights.offset(st.first);
        let total = st.heights.total();
        let shift_changed = shift != st.shift;
        if shift_changed {
            st.shift = shift;
            self.list = None;
        }
        let no_placeholders = st.placeholders.is_empty();
        self.refresh_shift(li);
        let relayout = by_rows
            && (total - self.nodes[li].list.as_ref().expect("a list").laid_total).abs() > 0.01;
        if relayout {
            let can_patch_in_place = !shift_changed
                && no_placeholders
                && self.scroll_reqs.is_empty()
                && self.nodes[li].props.min_h.is_none()
                && self.nodes[li].props.max_h.is_none()
                && self.nodes[li].parent.is_some_and(|si| {
                    let parent = &self.nodes[si];
                    parent.props.scroll.y
                        && parent.props.dir == Dir::Col
                        && parent.props.grid.is_none()
                        && parent.props.justify.is_none_or(|j| j == Justify::Start)
                        && parent.children.iter().copied().rfind(|&c| {
                            !self.nodes[c].leaving && self.nodes[c].props.overlay.is_none()
                        }) == Some(li)
                });
            if can_patch_in_place {
                let n = &mut self.nodes[li];
                let edge = n.border[0] + n.border[2] + n.padding[0] + n.padding[2];
                n.rect.h = (total as f32) + edge;
                if let Some(st) = n.list.as_deref_mut() {
                    st.laid_total = total;
                }
                if n.props.fill.is_some() || n.props.border.is_some() || !n.props.shadows.is_empty()
                {
                    self.list = None;
                }
                // It ends elsewhere now than the column it is in was found to.
                if let Some(sc) = self.nodes[li]
                    .parent
                    .and_then(|si| self.nodes[si].scroll.as_deref_mut())
                {
                    sc.column = None;
                }
                return false;
            }
            self.layout_stale = true;
            self.probe_stale = true;
        }
        relayout
    }

    /// Notes the length each list is about to be laid out with.
    pub(super) fn stamp_lists(&mut self) {
        for &i in &self.stateful {
            if let Some(st) = self.nodes[i].list.as_deref_mut() {
                st.laid_total = st.heights.total();
            }
        }
    }

    /// One step toward showing row `row` of the list with this key: the view moves to where the
    /// row is, built or not. True when it is not built yet, so the step is to be made again once
    /// it is, with its true height.
    pub(super) fn scroll_to_row_step(&mut self, key: &Key, row: usize, align: Align) -> bool {
        let Some(li) = self
            .find_key(key.as_str())
            .filter(|&i| self.nodes[i].list.is_some())
        else {
            return false;
        };
        let Some(si) = self.scroller_at_or_above(li) else {
            return false;
        };
        let count = self.nodes[li].props.list.as_ref().map_or(0, |s| s.count);
        if count == 0 {
            return false;
        }
        let row = row.min(count - 1);
        let st = self.nodes[li].list.as_deref().expect("a list");
        let built = st.child_of(row).map(|k| self.nodes[li].children[k]);
        let top = self.stack_origin(li, si) + st.heights.offset(row);
        let h = built.map_or_else(
            || st.heights.height(row),
            |c| f64::from(self.nodes[c].rect.h),
        );
        let sc = self.nodes[si].scroll.as_deref().expect("a view");
        let margin = f64::from(self.theme.spacing.s2);
        // The header that stays at the top of the view covers the first rows it shows: a row that
        // is brought in must clear it, so the view is what is left under it.
        let cover = self.nodes[li]
            .props
            .list
            .as_ref()
            .and_then(|spec| spec.headers.as_deref())
            .filter(|hs| hs.governing(row).is_some_and(|k| hs.row_of(k) != row))
            .and_then(|hs| hs.governing(row).map(|k| st.heights.height(hs.row_of(k))))
            .unwrap_or(0.0);
        let view = f64::from(sc.view.1) - cover;
        // A row that is not built is far from the view: it comes in at the top, with the rows after
        // it to read. One that is built comes in by the least movement, as any element does. When
        // the place is named, the row goes there, from what its height is now: the step is made
        // again once it is built and measured.
        let y = match align {
            Align::Start => top - cover,
            Align::Center => top + h / 2.0 - view / 2.0 - cover,
            Align::End => top + h - view - cover,
            Align::Stretch if built.is_some() => {
                into_view(sc.y + cover, view, top, h, margin) - cover
            }
            Align::Stretch => top - margin - cover,
        };
        let x = sc.x;
        self.set_offset(si, x, y);
        match built {
            Some(c) => {
                if align == Align::Stretch {
                    self.bring_into_view(c, false);
                }
                false
            }
            None => true,
        }
    }

    /// Asks for row `row` of the list with this key to be shown (`Act::scroll_to_row`).
    pub(super) fn request_row(&mut self, key: Key, row: usize, align: Align) {
        self.request_scroll(ReqKind::Row(key, row, align, 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::Video;
    use crate::{El, Runtime, col, el, list, text};

    struct Clip(Video);

    /// Every row asks the same video and steps on a clock, so its rows are built again and again
    /// without the view running.
    fn view(_: &Clip, _: &Cx) -> El<Clip> {
        col().size(200.0, 200.0).child(
            list(
                "clips",
                4,
                |i| format!("c{i}"),
                |s: &Clip, cx: &Cx, _| {
                    cx.video(&s.0);
                    cx.phase(0.1);
                    el().h(40.0).w(200.0)
                },
            )
            .w(200.0)
            .estimate(|_| 40.0),
        )
    }

    #[test]
    fn rows_built_again_ask_a_video_once_between_view_runs() {
        let mut rt = Runtime::new(
            Clip(Video::from_bytes(vec![0; 4], "mp4")),
            view,
            (200.0, 200.0),
            1.0,
            false,
        );
        rt.frame();
        rt.frame();
        let views = rt.stats().views_run;
        for _ in 0..10 {
            rt.advance(0.1);
            rt.frame();
        }
        assert_eq!(rt.stats().views_run, views, "only the rows were built");
        assert_eq!(
            rt.core.media.asks.len(),
            1,
            "one question, however often the rows ask it"
        );
    }

    struct State {
        count: usize,
        origin: i64,
    }

    fn list_view(s: &State, _: &Cx) -> crate::el::El<State> {
        let origin = s.origin;
        let rows = list(
            "l",
            s.count,
            move |i| format!("r{}", i as i64 + origin),
            |s: &State, _: &Cx, i| {
                let id = i as i64 + s.origin;
                col().h(40.0).child(text(format!("row {id}")))
            },
        );
        col().child(col().key("sc").size(300.0, 400.0).scroll_y().child(rows))
    }

    fn make_spec(count: usize, origin: i64) -> ListSpec {
        let raw = list::<State, _>(
            "l",
            count,
            move |i| format!("r{}", i as i64 + origin),
            |_, _, _| el().h(40.0),
        )
        .into_raw();
        raw.props.list.clone().expect("a list spec")
    }

    #[test]
    fn sync_structure_front_removal_shifts_last_and_drops_removed_rows_without_zero_collision() {
        let mut rt = Runtime::new(
            State {
                count: 3000,
                origin: 0,
            },
            list_view,
            (400.0, 600.0),
            1.0,
            false,
        );
        rt.scroll_by("sc", 0.0, 60_000.0);
        rt.finish_rows();

        let li = rt.core.find_key("l").expect("list node");
        let (orig_first, orig_last, orig_span) = {
            let node = &mut *rt.core.nodes[li];
            let st = node.list.as_deref_mut().expect("list state");
            assert!(st.first > 1400, "scrolled past 1400: first={}", st.first);
            let span = st.last - st.first;
            // Inject a removed sticky header (row 0), a removed pinned row (row 5),
            // and both a removed placeholder (row 100) and a surviving placeholder (st.first + 2).
            st.header = Some(0);
            st.pinned = Some(5);
            let mut idx = vec![0, 5];
            idx.extend(st.idx.iter().copied());
            st.idx = idx;
            st.placeholders.insert(100);
            st.placeholders.insert(st.first + 2);
            let mut kids = vec![0, 0];
            kids.extend(node.children.iter().copied());
            node.children = kids;
            (st.first, st.last, span)
        };

        let removed = 1400;
        let new_count = 3000 - removed;
        let spec = make_spec(new_count, removed as i64);
        assert!(rt.core.sync_structure(li, &spec, true));

        let st = rt.core.nodes[li].list.as_deref().expect("list state");
        assert_eq!(st.first, orig_first - removed);
        assert_eq!(st.last, orig_last - removed);
        assert_eq!(st.last - st.first, orig_span);
        assert!(st.last - st.first <= MAX_BUILT);
        assert_eq!(
            st.pinned, None,
            "removed pinned row must become None, not 0"
        );
        assert_eq!(
            st.header, None,
            "removed header row must become None, not 0"
        );
        assert!(
            !st.idx.contains(&0),
            "removed rows must not saturate to 0: {:?}",
            &st.idx[..st.idx.len().min(5)]
        );
        assert_eq!(st.idx.first().copied(), Some(orig_first - removed));
        assert_eq!(
            st.idx.len(),
            rt.core.nodes[li].children.len(),
            "idx and children stay aligned"
        );
        assert!(
            !st.placeholders.contains(&0),
            "removed placeholder must not saturate to 0: {:?}",
            st.placeholders
        );
        assert!(st.placeholders.contains(&(orig_first + 2 - removed)));
    }

    #[test]
    fn sync_structure_front_removal_shifts_surviving_pinned_row() {
        let mut rt = Runtime::new(
            State {
                count: 3000,
                origin: 0,
            },
            list_view,
            (400.0, 600.0),
            1.0,
            false,
        );
        rt.scroll_by("sc", 0.0, 60_000.0);
        rt.finish_rows();

        let li = rt.core.find_key("l").expect("list node");
        {
            let st = rt.core.nodes[li].list.as_deref_mut().expect("list state");
            st.pinned = Some(1450);
            st.idx.insert(0, 1450);
            rt.core.nodes[li].children.insert(0, 0);
        }

        let removed = 1400;
        let spec = make_spec(3000 - removed, removed as i64);
        assert!(rt.core.sync_structure(li, &spec, true));

        let st = rt.core.nodes[li].list.as_deref().expect("list state");
        assert_eq!(st.pinned, Some(50));
        assert_eq!(st.idx.first().copied(), Some(50));
        assert_eq!(st.idx.len(), rt.core.nodes[li].children.len());
    }

    #[test]
    fn sync_structure_prepend_shifts_last_without_dropping_rows() {
        let mut rt = Runtime::new(
            State {
                count: 500,
                origin: 0,
            },
            list_view,
            (400.0, 600.0),
            1.0,
            false,
        );
        rt.scroll_by("sc", 0.0, 1_200.0);
        rt.finish_rows();

        let li = rt.core.find_key("l").expect("list node");
        let (orig_first, orig_last, orig_span) = {
            let st = rt.core.nodes[li].list.as_deref_mut().expect("list state");
            st.pinned = Some(2);
            st.placeholders.insert(st.first + 1);
            (st.first, st.last, st.last - st.first)
        };

        let prepended = 50;
        let spec = make_spec(500 + prepended, -(prepended as i64));
        assert!(rt.core.sync_structure(li, &spec, true));

        let st = rt.core.nodes[li].list.as_deref().expect("list state");
        assert_eq!(st.first, orig_first + prepended);
        assert_eq!(st.last, orig_last + prepended);
        assert_eq!(st.last - st.first, orig_span);
        assert!(st.last - st.first <= MAX_BUILT);
        assert_eq!(st.pinned, Some(2 + prepended));
        assert!(st.placeholders.contains(&(orig_first + 1 + prepended)));
    }
}
