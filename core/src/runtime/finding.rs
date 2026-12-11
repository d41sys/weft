//! Finding text in the runtime: the search a person typed in the app's find field, the matches
//! it has in the selectable text of the tree (built or not), the one that is current, and what
//! is drawn for them. See `find` for what counts as a match.
//!
//! The matches are positions (see `select`), found by scanning the tree in order; the rows of a
//! list that has `row_text` are scanned by that text, built or not, so the count does not depend
//! on what is on the screen. The scan is made when a search is asked for, and again when the
//! state changes while a search is on, never for a frame that only scrolls. What is drawn is
//! found on the texts that are built, which is as much as is in view.

use std::ops::Range;
use std::rc::Rc;

use super::selecting::{Flags, Resolved};
use super::{Runtime, RuntimeCore, scrolling::ReqKind};
use crate::el::{Align, downcast_mut};
use crate::find::{FindOptions, Query};
use crate::select::{Pos, Seg, byte_of_grapheme, graphemes_before};

/// A match, named by the keys on the way to the text it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundMatch {
    /// The key of each element from the root to the text (`#n`, the place among its parent's
    /// children, for one with no key; `row#n` for a row of a long list with none).
    pub path: Vec<String>,
    /// Graphemes of that text. For a row of a list that is not built it is the row's text, as
    /// `row_text` gives it.
    pub range: Range<usize>,
}

/// What the search is now, for a find field to show ("3 of 12").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindStatus {
    /// Current search query text.
    pub query: String,
    /// Total number of matches found.
    pub count: usize,
    /// Which of the matches is the current one, counted from 0.
    pub current: Option<usize>,
}

/// What a handler asked of the search.
pub(crate) enum FindReq {
    Set(String, FindOptions),
    Next,
    Prev,
    Clear,
}

/// One match: where it starts, and how long it is.
#[derive(Clone, Debug)]
struct Hit {
    /// The text it is in, or the row of a list; `offset` is graphemes into it.
    pos: Pos,
    /// Graphemes.
    len: usize,
    /// For a hit found by the text of a row: which of the row's it is.
    ordinal: Option<usize>,
}

/// The search that is on.
pub(super) struct FindState {
    text: String,
    query: Query,
    hits: Vec<Hit>,
    cur: Option<usize>,
    /// The state changed since the hits were found.
    dirty: bool,
    /// What is drawn is to be found again.
    marks_stale: bool,
    told: Option<FindStatus>,
}

impl FindState {
    fn status(&self) -> FindStatus {
        FindStatus {
            query: self.text.clone(),
            count: self.hits.len(),
            current: self.cur,
        }
    }
}

fn path_of(pos: &Pos) -> Vec<String> {
    pos.path
        .iter()
        .map(|s| match (&s.key, s.row) {
            (Some(k), _) => k.to_string(),
            (None, true) => format!("row#{}", s.index),
            (None, false) => format!("#{}", s.index),
        })
        .collect()
}

fn same_way(a: &[Seg], b: &[Seg]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.index == y.index && x.row == y.row)
}

impl<S: 'static> Runtime<S> {
    /// Runs `handler` with the state and the status of the search each time that changes: the
    /// number of matches, or which is current. It is how a find field shows "3 of 12".
    pub fn on_find(&mut self, handler: impl Fn(&mut S, &FindStatus) + 'static) {
        self.core.find_handler = Some(Rc::new(move |s, status| {
            handler(downcast_mut::<S>(s), status)
        }));
    }
}

impl RuntimeCore {
    // ---- Asking ----

    /// Searches the selectable text for `query`, which becomes the current search: the matches
    /// are drawn, the first is the current one and is brought to the middle of the view that
    /// scrolls it. Returns every match, in order. Nothing is found for an empty query, and the
    /// search ends.
    pub fn find(&mut self, query: &str, options: &FindOptions) -> Vec<FoundMatch> {
        self.find_reqs
            .push(FindReq::Set(query.to_string(), *options));
        self.settle_stale = true;
        self.ensure_layout();
        self.find_matches()
    }

    /// Makes the next match the current one (the first after the last), and brings it to the
    /// middle of the view. Its place in the matches; `None` when there are none.
    pub fn find_next(&mut self) -> Option<usize> {
        self.find_reqs.push(FindReq::Next);
        self.settle_stale = true;
        self.ensure_layout();
        self.find.as_ref().and_then(|f| f.cur)
    }

    /// As `find_next`, backwards.
    pub fn find_prev(&mut self) -> Option<usize> {
        self.find_reqs.push(FindReq::Prev);
        self.settle_stale = true;
        self.ensure_layout();
        self.find.as_ref().and_then(|f| f.cur)
    }

    /// Ends the search: nothing is drawn for it.
    pub fn find_clear(&mut self) {
        self.find_reqs.push(FindReq::Clear);
        self.settle_stale = true;
        self.ensure_layout();
    }

    /// The matches of the search that is on, in order.
    pub fn find_matches(&mut self) -> Vec<FoundMatch> {
        self.ensure_layout();
        self.find.as_ref().map_or_else(Vec::new, |f| {
            f.hits
                .iter()
                .map(|h| FoundMatch {
                    path: path_of(&h.pos),
                    range: h.pos.offset..h.pos.offset + h.len,
                })
                .collect()
        })
    }

    /// The search that is on: its query, how many matches it has and which is current.
    pub fn find_status(&mut self) -> Option<FindStatus> {
        self.ensure_layout();
        self.find.as_ref().map(|f| f.status())
    }

    // ---- Doing it ----

    /// Does what was asked of the search, once the rows are built for where the view is.
    pub(super) fn run_find_reqs(&mut self) {
        for req in std::mem::take(&mut self.find_reqs) {
            match req {
                FindReq::Set(text, options) => {
                    let Some(query) = Query::new(&text, options) else {
                        self.end_find();
                        continue;
                    };
                    self.find = Some(Box::new(FindState {
                        text,
                        query,
                        hits: Vec::new(),
                        cur: None,
                        dirty: true,
                        marks_stale: true,
                        told: self.find.as_ref().and_then(|f| f.told.clone()),
                    }));
                    self.rescan_find();
                    if let Some(f) = self.find.as_mut() {
                        f.cur = (!f.hits.is_empty()).then_some(0);
                    }
                    self.reveal_match();
                }
                FindReq::Next | FindReq::Prev => {
                    self.rescan_if_dirty();
                    let Some(f) = self.find.as_mut().filter(|f| !f.hits.is_empty()) else {
                        continue;
                    };
                    let n = f.hits.len();
                    f.cur = Some(match (f.cur, matches!(req, FindReq::Next)) {
                        (None, true) => 0,
                        (None, false) => n - 1,
                        (Some(c), true) => (c + 1) % n,
                        (Some(c), false) => (c + n - 1) % n,
                    });
                    f.marks_stale = true;
                    self.reveal_match();
                }
                FindReq::Clear => self.end_find(),
            }
        }
    }

    fn end_find(&mut self) {
        if self.find.take().is_some() {
            let mut dirty = Vec::new();
            for (i, n) in self.nodes.iter_mut().enumerate() {
                if !n.found.is_empty() {
                    n.found.clear();
                    dirty.push(i);
                }
            }
            for i in dirty {
                crate::keep::invalidate_paint(&mut self.nodes, i);
            }
            self.list = None;
        }
        self.find_told_none = true;
    }

    fn rescan_if_dirty(&mut self) {
        if self.find.as_ref().is_some_and(|f| f.dirty) {
            self.rescan_find();
        }
    }

    /// Finds the matches again in the tree as it is, and keeps the current one where it was:
    /// the same match if it is still there, else the first after it.
    fn rescan_find(&mut self) {
        let Some(f) = self.find.as_deref() else {
            return;
        };
        let query = f.query.clone();
        let before = f.cur.and_then(|c| f.hits.get(c)).cloned();
        let flags = self.flags();
        let mut hits = Vec::new();
        if !self.nodes.is_empty() {
            self.find_scan(0, &query, &flags, &mut hits);
        }
        let cur = match before.as_ref() {
            Some(b) => {
                let same = |h: &Hit| {
                    same_way(&h.pos.path, &b.pos.path)
                        && match (h.ordinal, b.ordinal) {
                            (Some(x), Some(y)) => x == y,
                            _ => h.pos.offset == b.pos.offset,
                        }
                };
                hits.iter()
                    .position(same)
                    // The one it was is gone: the one that follows its place.
                    .or_else(|| {
                        hits.iter()
                            .position(|h| h.pos.order(&b.pos) != std::cmp::Ordering::Less)
                    })
                    .or(hits.len().checked_sub(1))
            }
            None => (!hits.is_empty()).then_some(0),
        };
        let Some(f) = self.find.as_deref_mut() else {
            return;
        };
        f.cur = cur;
        f.hits = hits;
        f.dirty = false;
        f.marks_stale = true;
    }

    /// The matches of the text under node `i`, in order, onto `out`.
    fn find_scan(&self, i: usize, q: &Query, flags: &Flags, out: &mut Vec<Hit>) {
        let n = &self.nodes[i];
        if n.leaving {
            return;
        }
        if flags.unit[i] {
            let text = n.props.text.as_deref().unwrap_or("");
            for r in q.search(text) {
                let from = graphemes_before(text, r.start);
                out.push(Hit {
                    pos: self.pos_of(i, from),
                    len: graphemes_before(text, r.end) - from,
                    ordinal: None,
                });
            }
            return;
        }
        if flags.ok[i]
            && let Some(row_text) = n
                .props
                .list
                .as_ref()
                .filter(|_| n.list.is_some())
                .and_then(|s| s.row_text.as_ref().map(|t| (t.clone(), s.count)))
        {
            // Every row by its text, built or not.
            let (row_text, count) = row_text;
            for row in 0..count {
                let text = row_text(&*self.state, row);
                for (k, r) in q.search(&text).into_iter().enumerate() {
                    let from = graphemes_before(&text, r.start);
                    let mut pos = self.row_pos(i, row, false);
                    pos.offset = from;
                    out.push(Hit {
                        pos,
                        len: graphemes_before(&text, r.end) - from,
                        ordinal: Some(k),
                    });
                }
            }
            return;
        }
        for &c in &n.children {
            self.find_scan(c, q, flags, out);
        }
    }

    // ---- What is drawn ----

    /// Notes on each built text where the search is found in it, and which of those is the
    /// current match. Called after a layout, for the texts that are built.
    pub(super) fn refresh_find(&mut self) {
        self.rescan_if_dirty();
        let Some(f) = self.find.as_deref_mut() else {
            return;
        };
        if !std::mem::take(&mut f.marks_stale) {
            return;
        }
        let query = f.query.clone();
        let current = f.cur.and_then(|c| f.hits.get(c)).cloned();
        let flags = self.flags();
        let mut marks: Vec<Vec<(Range<usize>, bool)>> = vec![Vec::new(); self.nodes.len()];
        for (i, m) in marks.iter_mut().enumerate() {
            if flags.unit[i] {
                let text = self.nodes[i].props.text.as_deref().unwrap_or("");
                *m = query.search(text).into_iter().map(|r| (r, false)).collect();
            }
        }
        // Which of them is current.
        if let Some(hit) = current {
            match hit.ordinal {
                None => {
                    if let Resolved::Unit(i) = self.resolve(&hit.pos) {
                        let text = self.nodes[i].props.text.as_deref().unwrap_or("");
                        if let Some(m) = marks[i]
                            .iter_mut()
                            .find(|(r, _)| graphemes_before(text, r.start) == hit.pos.offset)
                        {
                            m.1 = true;
                        }
                    }
                }
                Some(k) => {
                    let mut row = hit.pos.clone();
                    row.offset = 0;
                    if let Resolved::Node(c) = self.resolve(&row) {
                        let mut left = k;
                        let end = self.subtree_end(c);
                        'row: for row_marks in &mut marks[c..=end] {
                            for m in row_marks.iter_mut() {
                                if left == 0 {
                                    m.1 = true;
                                    break 'row;
                                }
                                left -= 1;
                            }
                        }
                    }
                }
            }
        }
        let mut dirty = Vec::new();
        for (i, (n, m)) in self.nodes.iter_mut().zip(marks).enumerate() {
            if n.found != m {
                n.found = m;
                dirty.push(i);
                self.list = None;
            }
        }
        for i in dirty {
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
    }

    /// Tells the handler of `on_find` where the search is now, when that is not what it was
    /// last told. True when it ran, which asks for another pass.
    pub(super) fn report_find(&mut self) -> bool {
        let now = self.find.as_ref().map(|f| f.status());
        let told = self.find.as_ref().map(|f| f.told.clone()).unwrap_or(None);
        let was_told_none = std::mem::take(&mut self.find_told_none);
        let (Some(h), Some(now)) = (self.find_handler.clone(), now) else {
            if was_told_none && let Some(h) = self.find_handler.clone() {
                let empty = FindStatus {
                    query: String::new(),
                    count: 0,
                    current: None,
                };
                self.act(|s, _| h(s, &empty));
                return true;
            }
            return false;
        };
        if told.as_ref() == Some(&now) {
            return false;
        }
        if let Some(f) = self.find.as_deref_mut() {
            f.told = Some(now.clone());
        }
        self.act(|s, _| h(s, &now));
        true
    }

    /// The state changed: the matches may be others.
    pub(super) fn find_state_changed(&mut self) {
        if let Some(f) = self.find.as_deref_mut() {
            f.dirty = true;
        }
    }

    /// The nodes were placed again, or made again: what is drawn is to be found again.
    pub(super) fn find_layout_changed(&mut self) {
        if let Some(f) = self.find.as_deref_mut() {
            f.marks_stale = true;
        }
    }

    // ---- Showing the current match ----

    /// Asks for the current match to be shown, in the middle of the view that scrolls it.
    fn reveal_match(&mut self) {
        if self.find.as_ref().is_some_and(|f| f.cur.is_some()) {
            self.scroll_reqs
                .retain(|r| !matches!(r.kind, ReqKind::Match(_)));
            self.request_scroll(ReqKind::Match(0));
        }
    }

    /// One step toward showing the current match in the middle of the views around it. `None`
    /// when its row is currently a placeholder waiting to be built on a later frame, `Some(true)`
    /// when a view moved or the list now wants rows built for the moved view, and `Some(false)`
    /// when it is settled or cannot be revealed further.
    pub(super) fn reveal_match_step(&mut self) -> Option<bool> {
        self.rescan_if_dirty();
        let Some(hit) = self
            .find
            .as_ref()
            .and_then(|f| f.cur.and_then(|c| f.hits.get(c)))
            .cloned()
        else {
            return Some(false);
        };
        let at = match hit.ordinal {
            None => self.resolve(&hit.pos),
            Some(_) => {
                let mut row = hit.pos.clone();
                row.offset = 0;
                self.resolve(&row)
            }
        };
        match at {
            Resolved::Row(li, row, _) => {
                let Some(key) = self.nodes[li].props.key.clone() else {
                    return Some(false);
                };
                self.scroll_to_row_step(&key, row, Align::Center);
                if self.nodes[li]
                    .list
                    .as_deref()
                    .is_some_and(|st| st.placeholders.contains(&row))
                {
                    None
                } else {
                    Some(self.wants_rows(li))
                }
            }
            Resolved::Unit(i) => {
                let text = self.nodes[i].props.text.as_deref().unwrap_or("");
                let r = byte_of_grapheme(text, hit.pos.offset)
                    ..byte_of_grapheme(text, hit.pos.offset + hit.len);
                Some(self.centre_range(i, r))
            }
            Resolved::Node(c) => {
                // A row that is built, by the text of its row: the k-th match inside it.
                let k = hit.ordinal.unwrap_or(0);
                let Some((i, r)) = self.nth_found_in(c, k) else {
                    return Some(false);
                };
                Some(self.centre_range(i, r))
            }
            Resolved::Gone => Some(false),
        }
    }

    /// The `k`th match of the search in the built texts under `c`.
    fn nth_found_in(&self, c: usize, k: usize) -> Option<(usize, Range<usize>)> {
        let flags = self.flags();
        let query = &self.find.as_ref()?.query;
        let mut left = k;
        let mut last = None;
        for i in c..=self.subtree_end(c) {
            if !flags.unit[i] {
                continue;
            }
            let text = self.nodes[i].props.text.as_deref().unwrap_or("");
            for r in query.search(text) {
                if left == 0 {
                    return Some((i, r));
                }
                left -= 1;
                last = Some((i, r));
            }
        }
        last
    }

    /// Scrolls the views around text `i` so that bytes `range` of it are in the middle of each.
    /// True when one moved.
    fn centre_range(&mut self, i: usize, range: Range<usize>) -> bool {
        let Some(layout) = self.nodes[i].text.clone() else {
            return false;
        };
        let rects = layout.selection_rects(range);
        let Some(first) = rects.first().copied() else {
            return false;
        };
        let (pad_x, pad_y) = (
            f64::from(self.nodes[i].padding[3] + self.nodes[i].border[3]),
            f64::from(self.nodes[i].padding[0] + self.nodes[i].border[0]),
        );
        let mut moved = false;
        let mut at = self.frame_parent(i);
        while let Some(si) = at {
            at = self.frame_parent(si);
            let props = self.nodes[si].props.scroll;
            let Some(sc) = self.nodes[si].scroll.as_deref() else {
                continue;
            };
            let (cx, cy) = self.content_pos(i, si);
            let (x, y) = (sc.x, sc.y);
            let ny = if props.y {
                let mid = cy + pad_y + f64::from(first.y) + f64::from(first.h) / 2.0;
                mid - f64::from(sc.view.1) / 2.0
            } else {
                y
            };
            let nx = if props.x {
                let mid = cx + pad_x + f64::from(first.x) + f64::from(first.w) / 2.0;
                mid - f64::from(sc.view.0) / 2.0
            } else {
                x
            };
            // A step too small to see is not one: layouts that only measure again settle it.
            if (nx - x).abs() > 0.5 || (ny - y).abs() > 0.5 {
                moved |= self.set_offset(si, nx, ny);
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cx, col, list, row, text};

    #[test]
    fn unkeyed_list_row_match_settles_without_retrying() {
        let mut rt = Runtime::new(
            (),
            |_: &(), _: &Cx| {
                col().w(300.0).h(200.0).selectable().child(
                    col()
                        .key("sc")
                        .w(300.0)
                        .h(200.0)
                        .scroll_y()
                        .align(Align::Start)
                        .child(
                            list(
                                "l",
                                2000,
                                |i| format!("r{i}"),
                                |_: &(), _: &Cx, i| row().h(30.0).child(text(format!("item {i}"))),
                            )
                            .row_text(|_: &(), i| {
                                if i == 1500 {
                                    "needle in unbuilt row".into()
                                } else {
                                    format!("item {i}")
                                }
                            }),
                        ),
                )
            },
            (300.0, 200.0),
            1.0,
            false,
        );
        rt.frame();
        // Strip the list node's key so `Resolved::Row` hits an unkeyed list.
        let li = rt.core.find_key("l").expect("virtual list node is present");
        rt.core.nodes[li].props.key = None;

        let found = rt.find("needle", &FindOptions::default());
        assert_eq!(found.len(), 1);
        assert_eq!(rt.core.reveal_match_step(), Some(false));
        assert!(
            rt.core.scroll_reqs.is_empty(),
            "match scroll request drained instead of re-queueing forever"
        );
        rt.frame();
        assert!(!rt.is_animating(), "runtime returns to 0 Hz idle");
    }
}
