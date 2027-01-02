//! Selecting and copying text outside fields in the runtime: what a press and a drag select,
//! what the selection is made of while rows come and go, what Cmd+C and Cmd+A do, and the scroll
//! at the edge of a view while a selection is dragged. See `select` for the model.
//!
//! The selection is kept as two positions (`Pos`) on the runtime, not on nodes. After each frame
//! that changed the tree (`refresh_selection`) the positions are found again in it, which brings
//! their places up to date, and the part of each built text the selection covers is noted on the
//! node for `paint` to draw. A row of a list that is not built has no nodes: a position in it is
//! kept as it is, and found again when the row is built.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use serde_json::{Value, json};
use weft_base::Point;
use weft_edit::{EditBuffer, grapheme_start};

use super::{Press, RuntimeCore};
use crate::el::Mods;
use crate::field::{Grain, Part};
use crate::keep::NodeId;
use crate::list::{ListSpec, ListState};
use crate::select::{
    CopySep, END, Pos, RowChars, Seg, Selection, align, byte_of_grapheme, graphemes_before,
    paragraph_html,
};
use weft_platform::ClipboardItem;

/// How near the edge of a view the pointer has to be, in px, for a selection being dragged to
/// scroll it.
const AUTOSCROLL_EDGE: f32 = 28.0;

/// How fast, in px a second, a view scrolls with the pointer at its edge; it is up to three times
/// that far out.
const AUTOSCROLL_SPEED: f32 = 700.0;

/// A selection a pressed button is making.
pub(super) struct SelPress {
    grain: Grain,
    /// What the press selected, which a drag grows from: the start and the end of it.
    origin: (Pos, Pos),
    /// The view that scrolls up and down around where the press began.
    scroller: Option<NodeId>,
    /// The pointer has moved on from what the press selected: what it points at is to stay
    /// under it.
    dragged: bool,
    /// Content was added under the pointer near the end of `scroller`, which let go of it: the
    /// pointer has to move before it scrolls the view down.
    waits: bool,
}

/// Which nodes hold selectable text.
pub(super) struct Flags {
    /// The node is selectable, by itself or from what is around it.
    pub ok: Vec<bool>,
    /// The node is a text whose text can be selected.
    pub unit: Vec<bool>,
}

/// What a position names in the tree now.
pub(super) enum Resolved {
    /// A text.
    Unit(usize),
    /// A row of a list that is not built; `true` when the path goes on inside it.
    Row(usize, usize, bool),
    /// A node that is not a text: a row that is built, which the position is the start or the
    /// end of.
    Node(usize),
    Gone,
}

/// A place between texts, in the order of the tree.
#[derive(Clone, Debug)]
enum Cut {
    /// In text node `.0`, at byte `.1`.
    At(usize, usize),
    /// Before node `.0` and what is in it.
    Before(usize),
    /// After node `.0` and what is in it.
    After(usize),
    /// In a row of a list that is not built, at `chars` of its copied text.
    Row {
        list: usize,
        row: usize,
        chars: Option<RowChars>,
    },
}

/// Where a subtree is, against a cut.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rel {
    Before,
    After,
    Inside,
}

/// A part of what a copy takes, in order.
enum Item {
    /// Bytes `lo..hi` of the text of a node.
    Text { node: usize, lo: usize, hi: usize },
    /// Rows of a list that are not built, in a run; the first starts `from` graphemes in and the
    /// last ends `to` graphemes in, when it is not whole.
    Rows {
        list: usize,
        rows: Range<usize>,
        from: Option<usize>,
        to: Option<usize>,
    },
}

impl RuntimeCore {
    // ---- What there is ----

    pub(super) fn flags(&self) -> Flags {
        let n = self.nodes.len();
        let mut ok = vec![false; n];
        let mut unit = vec![false; n];
        let mut gone = vec![false; n];
        for i in 0..n {
            let node = &self.nodes[i];
            let (inherited, away) = node.parent.map_or((false, false), |p| (ok[p], gone[p]));
            // Caret browsing makes all of the window's text selectable.
            ok[i] = node
                .props
                .selectable
                .unwrap_or(inherited || (self.browse && node.parent.is_none()));
            // What a text has at its end is not part of what it says.
            let trailing = node.parent.is_some_and(|p| {
                self.nodes[p].props.trailing && self.nodes[p].children.last() == Some(&i)
            });
            gone[i] = away || node.leaving || trailing;
            unit[i] = ok[i]
                && !gone[i]
                && node.props.part == Part::None
                && node.props.text.as_deref().is_some_and(|t| !t.is_empty());
        }
        Flags { ok, unit }
    }

    /// The last node, in tree order, that is in the subtree of `i`.
    pub(super) fn subtree_end(&self, mut i: usize) -> usize {
        while let Some(&c) = self.nodes[i].children.last() {
            i = c;
        }
        i
    }

    /// The row of the list `li` that node `i`, which is in it, is in.
    fn row_of(&self, li: usize, mut i: usize) -> usize {
        while let Some(p) = self.nodes[i].parent {
            if p == li {
                let k = self.nodes[li].children.iter().position(|&c| c == i);
                let st = self.nodes[li].list.as_deref();
                return k.and_then(|k| st?.idx.get(k).copied()).unwrap_or(0);
            }
            i = p;
        }
        0
    }

    /// How many nodes are between the root and `i`, which is how long the path to it is.
    fn depth_of(&self, mut i: usize) -> usize {
        let mut d = 0;
        while let Some(p) = self.nodes[i].parent {
            d += 1;
            i = p;
        }
        d
    }

    /// The nearest node around `i` that scrolls up and down.
    pub(super) fn y_scroller_above(&self, mut i: usize) -> Option<usize> {
        loop {
            if self.nodes[i].scroll.is_some() && self.nodes[i].props.scroll.y {
                return Some(i);
            }
            i = self.nodes[i].parent?;
        }
    }

    // ---- Positions ----

    /// The position at `offset` graphemes into the text of node `i`.
    pub(super) fn pos_of(&self, i: usize, offset: usize) -> Pos {
        let mut path = Vec::new();
        let mut at = i;
        while let Some(p) = self.nodes[at].parent {
            let parent = &self.nodes[p];
            let key = self.nodes[at].props.key.clone();
            let k = parent.children.iter().position(|&c| c == at).unwrap_or(0);
            path.push(match parent.list.as_deref() {
                Some(st) => Seg {
                    key,
                    index: st.idx.get(k).copied().unwrap_or(0),
                    row: true,
                },
                None => Seg {
                    key,
                    index: parent.children[..k]
                        .iter()
                        .filter(|&&c| !self.nodes[c].leaving)
                        .count(),
                    row: false,
                },
            });
            at = p;
        }
        path.reverse();
        Pos {
            path,
            offset,
            chars: None,
        }
    }

    /// The start (or, with `end`, the end) of row `row` of the list `li`, built or not.
    pub(super) fn row_pos(&self, li: usize, row: usize, end: bool) -> Pos {
        let mut pos = self.pos_of(li, 0);
        let key = self.nodes[li].props.list.as_ref().map(|s| (s.key)(row));
        pos.path.push(Seg {
            key,
            index: row,
            row: true,
        });
        pos.offset = if end { END } else { 0 };
        pos
    }

    pub(super) fn resolve(&self, pos: &Pos) -> Resolved {
        if self.nodes.is_empty() {
            return Resolved::Gone;
        }
        let mut cur = 0;
        for (depth, seg) in pos.path.iter().enumerate() {
            let n = &self.nodes[cur];
            if seg.row {
                let Some(spec) = n.props.list.as_ref().filter(|_| n.list.is_some()) else {
                    return Resolved::Gone;
                };
                // A placeholder is a row that is not built: it has no text to find.
                let built = n.children.iter().copied().enumerate().find_map(|(k, c)| {
                    let found = seg.key.is_some()
                        && self.nodes[c].props.key == seg.key
                        && !self.nodes[c].leaving
                        && n.list.as_deref().is_some_and(|l| !l.is_placeholder(k));
                    found.then_some(c)
                });
                match built {
                    Some(c) => cur = c,
                    None if seg.index < spec.count => {
                        return Resolved::Row(cur, seg.index, depth + 1 < pos.path.len());
                    }
                    None => return Resolved::Gone,
                }
            } else {
                let mut kids = n
                    .children
                    .iter()
                    .copied()
                    .filter(|&c| !self.nodes[c].leaving);
                let next = match &seg.key {
                    Some(k) => kids.find(|&c| self.nodes[c].props.key.as_ref() == Some(k)),
                    None => kids.nth(seg.index),
                };
                match next {
                    Some(c) => cur = c,
                    None => return Resolved::Gone,
                }
            }
        }
        if self.nodes[cur].props.text.is_some() {
            Resolved::Unit(cur)
        } else {
            Resolved::Node(cur)
        }
    }

    fn cut_of(&self, pos: &Pos) -> Option<Cut> {
        Some(match self.resolve(pos) {
            Resolved::Unit(i) => {
                let text = self.nodes[i].props.text.as_deref().unwrap_or("");
                Cut::At(i, byte_of_grapheme(text, pos.offset))
            }
            Resolved::Row(list, row, deep) => Cut::Row {
                list,
                row,
                chars: if deep {
                    pos.chars
                } else {
                    let at = if pos.offset == END { END } else { 0 };
                    Some(RowChars { end: at, start: at })
                },
            },
            Resolved::Node(n) => {
                if pos.offset == 0 {
                    Cut::Before(n)
                } else {
                    Cut::After(n)
                }
            }
            Resolved::Gone => return None,
        })
    }

    /// `pos` as the tree is now: a text found by its way has its way written again, a row that was
    /// not built and is now has its start or end in a text. `None` when what it names is gone.
    fn renorm(&self, pos: &Pos, flags: &Flags) -> Option<Pos> {
        match self.resolve(pos) {
            Resolved::Unit(i) => {
                let text = self.nodes[i].props.text.as_deref().unwrap_or("");
                let mut fresh = self.pos_of(i, pos.offset.min(graphemes_before(text, text.len())));
                if pos.offset == END {
                    fresh.offset = END;
                }
                fresh.chars = self.row_chars(i, byte_of_grapheme(text, pos.offset));
                Some(fresh)
            }
            Resolved::Row(..) => Some(pos.clone()),
            Resolved::Node(n) => Some(
                self.edge(n, pos.offset != 0, flags)
                    .unwrap_or_else(|| pos.clone()),
            ),
            Resolved::Gone => None,
        }
    }

    /// Where byte `at` of the text of `i` is in the copied text of the row it is in (a row of the
    /// outermost list around it): what is known of a place when its row is not built. `None` when
    /// the text is not in a list, or the list has no `row_text`: nothing is copied of a row then.
    fn row_chars(&self, i: usize, at: usize) -> Option<RowChars> {
        let mut row = None;
        let mut node = i;
        while let Some(p) = self.nodes[node].parent {
            if self.nodes[p].list.is_some() {
                row = Some((p, node));
            }
            node = p;
        }
        let (list, row) = row?;
        self.nodes[list].props.list.as_ref()?.row_text.as_ref()?;
        let flags = self.flags();
        let mut items = Vec::new();
        self.collect(row, &Cut::Before(row), &Cut::At(i, at), &flags, &mut items);
        let text = self.plain_text(&items, &flags);
        let end = graphemes_before(&text, text.len());
        let mut start = end;
        let len = self.nodes[i].props.text.as_deref().map_or(0, str::len);
        // At an end of its text, the place has the break to the text before or after it next.
        if at == 0 || at >= len {
            let mut rest = Vec::new();
            self.collect(row, &Cut::At(i, at), &Cut::After(row), &flags, &mut rest);
            let says = |item: &&Item| !self.item_text(item).is_empty();
            let (prev, next) = (items.iter().rev().find(says), rest.iter().find(says));
            if let (Some(prev), Some(next)) = (prev, next) {
                start += self.sep(prev, next).as_str().len();
            }
        }
        Some(RowChars { end, start })
    }

    /// The first place in the text of `i`'s subtree (with `end`, the last), if any text in it is
    /// selectable. In a list, a row with no such text is passed over, and a row that is not built
    /// counts when its `row_text` says something.
    fn edge(&self, i: usize, end: bool, flags: &Flags) -> Option<Pos> {
        let n = &self.nodes[i];
        if n.leaving {
            return None;
        }
        if flags.unit[i] {
            return Some(self.pos_of(i, if end { END } else { 0 }));
        }
        if let (Some(spec), Some(st)) = (n.props.list.as_ref(), n.list.as_deref()) {
            if !self.list_ok(i, spec, st, flags) {
                return None;
            }
            let at = |k: usize| if end { spec.count - 1 - k } else { k };
            return (0..spec.count).map(at).find_map(|r| match st.child_of(r) {
                Some(k) => self.edge(n.children[k], end, flags),
                None => self.row_says(spec, r).then(|| self.row_pos(i, r, end)),
            });
        }
        let in_child = |&c: &usize| self.edge(c, end, flags);
        if end {
            n.children.iter().rev().find_map(in_child)
        } else {
            n.children.iter().find_map(in_child)
        }
    }

    /// Whether a copy of row `r`, not built, may have something in it.
    fn row_says(&self, spec: &ListSpec, r: usize) -> bool {
        spec.row_text
            .as_ref()
            .is_none_or(|text| !text(&*self.state, r).is_empty())
    }

    /// Whether the rows of the list `i` are selectable: it is, or there is selectable text in the
    /// rows that are built. When these have no words to copy at all (the tool calls of a chat),
    /// they do not tell, and `row_text` is there because the others have.
    fn list_ok(&self, i: usize, spec: &ListSpec, st: &ListState, flags: &Flags) -> bool {
        if flags.ok[i] || flags.unit[i..=self.subtree_end(i)].contains(&true) {
            return true;
        }
        let mut built = (0..st.idx.len())
            .filter(|&k| !st.is_placeholder(k) && !self.nodes[self.nodes[i].children[k]].leaving)
            .map(|k| st.idx[k])
            .peekable();
        spec.row_text.is_some()
            && built.peek().is_some()
            && built.all(|r| r >= spec.count || !self.row_says(spec, r))
    }

    // ---- Cuts ----

    fn rel(&self, cut: &Cut, i: usize) -> Rel {
        let end = self.subtree_end(i);
        match *cut {
            Cut::At(u, _) => {
                if u < i {
                    Rel::After
                } else if u > end {
                    Rel::Before
                } else {
                    Rel::Inside
                }
            }
            Cut::Before(n) => {
                if end < n {
                    Rel::Before
                } else if i >= n {
                    Rel::After
                } else {
                    Rel::Inside
                }
            }
            Cut::After(n) => {
                let e = self.subtree_end(n);
                if i > e {
                    Rel::After
                } else if end <= e {
                    Rel::Before
                } else {
                    Rel::Inside
                }
            }
            Cut::Row { list, row, .. } => {
                let le = self.subtree_end(list);
                if i > list && i <= le {
                    if self.row_of(list, i) < row {
                        Rel::Before
                    } else {
                        Rel::After
                    }
                } else if i <= list && end >= list {
                    Rel::Inside
                } else if end < list {
                    Rel::Before
                } else {
                    Rel::After
                }
            }
        }
    }

    /// The bytes of the text of `i` between the cuts, when there are any.
    fn unit_range(&self, i: usize, start: &Cut, end: &Cut) -> Option<Range<usize>> {
        let len = self.nodes[i].props.text.as_deref().map_or(0, str::len);
        let lo = match (self.rel(start, i), start) {
            (Rel::Before, _) => return None,
            (Rel::Inside, Cut::At(u, b)) if *u == i => *b,
            _ => 0,
        };
        let hi = match (self.rel(end, i), end) {
            (Rel::After, _) => return None,
            (Rel::Inside, Cut::At(u, b)) if *u == i => *b,
            _ => len,
        };
        (lo < hi).then_some(lo..hi)
    }

    /// The row of the list `li` that `cut` is in, when it is in the list; or its first or last row
    /// when it is before or after it. `None` when the cut is on the other side of the list
    /// from the part that counts (`is_end`: the cut ends the selection).
    fn row_bound(&self, cut: &Cut, li: usize, is_end: bool, count: usize) -> Option<usize> {
        let r = match self.rel(cut, li) {
            Rel::After => return (!is_end).then_some(0),
            Rel::Before => return is_end.then_some(count - 1),
            Rel::Inside => match *cut {
                Cut::At(u, _) => self.row_of(li, u),
                Cut::Before(n) | Cut::After(n) => self.row_of(li, n),
                Cut::Row { list, row, .. } if list == li => row,
                Cut::Row { list, .. } => self.row_of(li, list),
            },
        };
        Some(r.min(count - 1))
    }

    /// The parts of what is between the cuts that are in the subtree of `i`, in order.
    fn collect(&self, i: usize, start: &Cut, end: &Cut, flags: &Flags, out: &mut Vec<Item>) {
        let n = &self.nodes[i];
        if n.leaving || self.rel(start, i) == Rel::Before || self.rel(end, i) == Rel::After {
            return;
        }
        if flags.unit[i] {
            if let Some(r) = self.unit_range(i, start, end) {
                out.push(Item::Text {
                    node: i,
                    lo: r.start,
                    hi: r.end,
                });
            }
            return;
        }
        if let (Some(spec), Some(st)) = (n.props.list.as_ref(), n.list.as_deref()) {
            self.collect_rows(i, spec, st, (start, end), flags, out);
            return;
        }
        for &c in &n.children {
            self.collect(c, start, end, flags, out);
        }
    }

    fn collect_rows(
        &self,
        li: usize,
        spec: &ListSpec,
        st: &ListState,
        cuts: (&Cut, &Cut),
        flags: &Flags,
        out: &mut Vec<Item>,
    ) {
        let (start, end) = cuts;
        if spec.count == 0 {
            return;
        }
        let (Some(r0), Some(r1)) = (
            self.row_bound(start, li, false, spec.count),
            self.row_bound(end, li, true, spec.count),
        ) else {
            return;
        };
        if r0 > r1 {
            return;
        }
        let built: HashMap<usize, usize> = st
            .idx
            .iter()
            .copied()
            .zip(self.nodes[li].children.iter().copied())
            .filter(|(r, _)| !st.placeholders.contains(r))
            .collect();
        let chars = |cut: &Cut, row: usize| match *cut {
            Cut::Row {
                list,
                row: r,
                chars,
            } if list == li && r == row => chars,
            _ => None,
        };
        let mut run: Option<usize> = None;
        let flush = |run: &mut Option<usize>, upto: usize, out: &mut Vec<Item>| {
            if let Some(a) = run.take()
                && spec.row_text.is_some()
            {
                out.push(Item::Rows {
                    list: li,
                    rows: a..upto,
                    from: (a == r0)
                        .then(|| chars(start, a))
                        .flatten()
                        .map(|c| c.start),
                    to: (upto - 1 == r1)
                        .then(|| chars(end, r1))
                        .flatten()
                        .map(|c| c.end),
                });
            }
        };
        for r in r0..=r1 {
            match built.get(&r) {
                Some(&c) => {
                    flush(&mut run, r, out);
                    self.collect(c, start, end, flags, out);
                }
                None => {
                    run.get_or_insert(r);
                }
            }
        }
        flush(&mut run, r1 + 1, out);
    }

    // ---- Copy ----

    /// Whether node `a` is `b` or has it in its subtree.
    fn has_in_subtree(&self, a: usize, b: usize) -> bool {
        a <= b && b <= self.subtree_end(a)
    }

    /// The nearest node around `i` (the node itself too) that is around both `i` and `j`.
    fn lca(&self, i: usize, j: usize) -> usize {
        let mut up = vec![i];
        let mut at = i;
        while let Some(p) = self.nodes[at].parent {
            up.push(p);
            at = p;
        }
        let mut at = j;
        loop {
            if up.contains(&at) {
                return at;
            }
            match self.nodes[at].parent {
                Some(p) => at = p,
                None => return 0,
            }
        }
    }

    /// What goes between the rows of the list `li`: what its rows say, else a blank line.
    fn row_sep(&self, li: usize) -> CopySep {
        self.nodes[li]
            .children
            .iter()
            .find_map(|&c| self.nodes[c].props.copy_after)
            .unwrap_or(CopySep::Blank)
    }

    fn item_node(item: &Item) -> usize {
        match item {
            Item::Text { node, .. } => *node,
            Item::Rows { list, .. } => *list,
        }
    }

    /// What goes between two parts of a copy: what the outermost element that ends with the first
    /// text and does not hold the second says it wants, else a space inside a row and a blank
    /// line otherwise.
    fn sep(&self, prev: &Item, next: &Item) -> CopySep {
        let (a, b) = (Self::item_node(prev), Self::item_node(next));
        let lca = self.lca(a, b);
        if a == lca {
            return self.row_sep(a);
        }
        let mut said = None;
        let mut at = a;
        while at != lca {
            if let Some(s) = self.nodes[at].props.copy_after {
                said = Some(s);
            }
            match self.nodes[at].parent {
                Some(p) => at = p,
                None => break,
            }
        }
        said.unwrap_or(if self.nodes[lca].props.dir == crate::el::Dir::Row {
            CopySep::Space
        } else {
            CopySep::Blank
        })
    }

    /// The prefixes of the elements around text `node` that it is the first selectable text of,
    /// outermost first.
    fn prefixes(&self, node: usize, flags: &Flags) -> Vec<&str> {
        let mut around = vec![node];
        let mut at = node;
        while let Some(p) = self.nodes[at].parent {
            around.push(p);
            at = p;
        }
        around
            .iter()
            .rev()
            .filter_map(|&a| {
                let prefix = self.nodes[a].props.copy_prefix.as_deref()?;
                let first = (a..=self.subtree_end(a)).find(|&j| flags.unit[j]);
                (first == Some(node)).then_some(prefix)
            })
            .collect()
    }

    /// The text of rows `rows` of list `li` that are not built, with what the rows say between.
    fn rows_text(
        &self,
        li: usize,
        rows: &Range<usize>,
        from: Option<usize>,
        to: Option<usize>,
    ) -> String {
        let Some(row_text) = self.nodes[li]
            .props
            .list
            .as_ref()
            .and_then(|s| s.row_text.as_ref())
        else {
            return String::new();
        };
        let sep = self.row_sep(li).as_str();
        let mut out = String::new();
        for r in rows.clone() {
            let full = row_text(&*self.state, r);
            let lo = if r == rows.start {
                from.map_or(0, |c| byte_of_grapheme(&full, c))
            } else {
                0
            };
            let hi = if r + 1 == rows.end {
                to.map_or(full.len(), |c| byte_of_grapheme(&full, c))
            } else {
                full.len()
            };
            let piece = full.get(lo..hi.max(lo)).unwrap_or("");
            if piece.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push_str(sep);
            }
            out.push_str(piece);
        }
        out
    }

    fn item_text(&self, item: &Item) -> String {
        match item {
            Item::Text { node, lo, hi } => self.nodes[*node]
                .props
                .text
                .as_deref()
                .and_then(|t| t.get(*lo..*hi))
                .unwrap_or("")
                .replace(crate::rich::OBJECT, ""),
            Item::Rows {
                list,
                rows,
                from,
                to,
            } => self.rows_text(*list, rows, *from, *to),
        }
    }

    /// The plain text of the parts: what they say, with the breaks that follow their structure.
    fn plain_text(&self, items: &[Item], flags: &Flags) -> String {
        let mut out = String::new();
        let mut prev: Option<&Item> = None;
        for item in items {
            let piece = self.item_text(item);
            if piece.is_empty() {
                continue;
            }
            if let Some(p) = prev {
                out.push_str(self.sep(p, item).as_str());
            }
            if let Item::Text { node, lo: 0, .. } = item {
                for prefix in self.prefixes(*node, flags) {
                    out.push_str(prefix);
                }
            }
            out.push_str(&piece);
            prev = Some(item);
        }
        out
    }

    /// The Markdown of a block `b` that has a source, for the parts of its text that are
    /// selected: the source of the whole block when they are all of it, else the part of the
    /// source they are from when that is all the selection is, else whole lines of the source.
    fn block_markdown(&self, b: usize, items: &[Item], alone: bool, flags: &Flags) -> String {
        let Some(src) = self.nodes[b].props.source.as_deref() else {
            return String::new();
        };
        let whole_src = &*src.text;
        let units: Vec<usize> = (b..=self.subtree_end(b))
            .filter(|&j| flags.unit[j])
            .collect();
        let (
            Some(Item::Text {
                node: n0, lo: lo0, ..
            }),
            Some(Item::Text {
                node: n1, hi: hi1, ..
            }),
        ) = (items.first(), items.last())
        else {
            return String::new();
        };
        let len_of = |n: usize| self.nodes[n].props.text.as_deref().map_or(0, str::len);
        if units.first() == Some(n0) && units.last() == Some(n1) && *lo0 == 0 && *hi1 == len_of(*n1)
        {
            return whole_src.to_string();
        }
        // The text of the block in order, and where in it the selection is, in characters.
        // Leave out inline object placeholders (and a thin space directly after one, as emitted
        // beside a link favicon) so alignment against Markdown source stays in sync.
        let mut plain = String::new();
        let mut chars_before = HashMap::new();
        let mut count = 0;
        for &u in &units {
            chars_before.insert(u, count);
            let t = self.nodes[u].props.text.as_deref().unwrap_or("");
            let before = plain.len();
            plain.extend(align_chars(t));
            count += plain[before..].chars().count();
        }
        let char_at = |n: usize, byte: usize| {
            let t = self.nodes[n].props.text.as_deref().unwrap_or("");
            chars_before[&n] + align_chars(&t[..byte.min(t.len())]).count()
        };
        let (from, to) = (char_at(*n0, *lo0), char_at(*n1, *hi1));
        let at = align(whole_src, &plain);
        let s = at[from.min(at.len() - 1)];
        let e = if to > from {
            let last = at[to - 1];
            last + whole_src[last..].chars().next().map_or(0, char::len_utf8)
        } else {
            s
        };
        let (s, e) = if alone {
            (s, e)
        } else {
            (
                whole_src[..s].rfind('\n').map_or(0, |p| p + 1),
                whole_src[e..].find('\n').map_or(whole_src.len(), |p| e + p),
            )
        };
        whole_src.get(s..e.max(s)).unwrap_or("").to_string()
    }

    /// The nearest node around `i` (itself too) that was made from some Markdown.
    fn source_of(&self, mut i: usize) -> Option<usize> {
        loop {
            if self.nodes[i].props.source.is_some() {
                return Some(i);
            }
            i = self.nodes[i].parent?;
        }
    }

    /// The pieces of the selection as the blocks they are in: the source of a block that has one
    /// (as Markdown, or as the HTML of it when `html`), the text of the rest (as written, or as a
    /// paragraph of HTML).
    fn source_chunks(&self, items: &[Item], flags: &Flags, html: bool) -> Vec<String> {
        let mut chunks: Vec<String> = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let source = match &items[i] {
                Item::Text { node, .. } => self.source_of(*node),
                Item::Rows { .. } => None,
            };
            match source {
                Some(b) => {
                    let mut j = i;
                    while j < items.len()
                        && matches!(&items[j], Item::Text { node, .. } if self.has_in_subtree(b, *node))
                    {
                        j += 1;
                    }
                    let md = self.block_markdown(b, &items[i..j], items.len() == 1, flags);
                    chunks.push(match self.nodes[b].props.source.as_deref() {
                        Some(src) if html && !md.is_empty() => (src.html)(&md),
                        _ => md,
                    });
                    i = j;
                }
                None => {
                    let t = self.item_text(&items[i]);
                    chunks.push(if html && !t.is_empty() {
                        paragraph_html(&t)
                    } else {
                        t
                    });
                    i += 1;
                }
            }
        }
        chunks.retain(|c| !c.is_empty());
        chunks
    }

    /// The source of the blocks the parts are in, as Markdown, one blank line between pieces; the
    /// text of what has no source.
    fn markdown_text(&self, items: &[Item], flags: &Flags) -> String {
        self.source_chunks(items, flags, false).join("\n\n")
    }

    /// The parts as HTML built from their structure: a block made from Markdown as what that
    /// says (lists, tables, code, links), other text as paragraphs.
    fn selection_html(&self, items: &[Item], flags: &Flags) -> String {
        let body = self.source_chunks(items, flags, true).concat();
        if body.is_empty() {
            return body;
        }
        // The charset line is how a program that pastes knows the text is UTF-8.
        format!("<meta charset=\"utf-8\">{body}")
    }

    /// What is selected, cut into parts, with the flags that say which text can be copied.
    /// `None` when nothing is selected. Works on the tree as it is.
    fn selection_items(&self) -> Option<(Vec<Item>, Flags)> {
        let sel = self.selection.as_ref().filter(|s| !s.is_empty())?;
        let (a, f) = sel.ordered();
        let (start, end) = (self.cut_of(a)?, self.cut_of(f)?);
        let flags = self.flags();
        let mut items = Vec::new();
        self.collect(0, &start, &end, &flags, &mut items);
        Some((items, flags))
    }

    /// The selected text: plain, or as Markdown. `None` when nothing is selected. Works on the
    /// tree as it is, without bringing it up to date.
    pub(super) fn selection_string(&self, markdown: bool) -> Option<String> {
        let (items, flags) = self.selection_items()?;
        Some(if markdown {
            self.markdown_text(&items, &flags)
        } else {
            self.plain_text(&items, &flags)
        })
    }

    /// The innermost of the elements `path` whose `selection_action` is for what is selected, and
    /// the name of that: it holds all of the selection, and neither it nor what is on the way to
    /// it has a context menu of its own.
    pub(super) fn selection_action_over(&self, path: &[usize]) -> Option<(NodeId, String)> {
        let (items, _) = self.selection_items()?;
        path.iter()
            .rev()
            .copied()
            .take_while(|&i| self.nodes[i].props.on_context_menu.is_none())
            .find_map(|i| {
                let action = self.nodes[i].props.selection_action.as_ref()?;
                self.holds_all(i, &items)
                    .then(|| (self.nodes[i].id, action.label.clone()))
            })
    }

    /// Whether there are parts and all of them (they are in the order of the tree) are in the
    /// subtree of `i`.
    fn holds_all(&self, i: usize, items: &[Item]) -> bool {
        [items.first(), items.last()]
            .into_iter()
            .all(|item| item.is_some_and(|item| self.has_in_subtree(i, Self::item_node(item))))
    }

    /// Runs the `selection_action` of the element `id` with what is selected now, as plain
    /// text, when all of it is still in the element.
    pub(super) fn selection_action(&mut self, id: NodeId) {
        let Some(i) = self.index_of(id) else { return };
        let Some(action) = &self.nodes[i].props.selection_action else {
            return;
        };
        let handler = Rc::clone(&action.handler);
        let Some((items, flags)) = self.selection_items() else {
            return;
        };
        if !self.holds_all(i, &items) {
            return;
        }
        let text = self.plain_text(&items, &flags);
        if !text.is_empty() {
            self.act(|s, a| handler(s, a, &text));
        }
    }

    /// The text that is selected outside fields as Cmd+C would copy it. `None` when nothing is.
    pub fn selected_text(&mut self) -> Option<String> {
        self.build_selected();
        self.selection_string(false)
    }

    /// Copies the selection to the clipboard as plain text, as Cmd+C does with no field in
    /// focus. False when nothing is selected.
    pub fn copy_selection(&mut self) -> bool {
        self.build_selected();
        self.copy_selected(false)
    }

    /// Copies the selection to the clipboard as Markdown: the source of the blocks it covers.
    pub fn copy_selection_markdown(&mut self) -> bool {
        self.build_selected();
        self.copy_selected(true)
    }

    /// Brings the tree up to date for a copy. With something selected, rows that wait to be built
    /// are: the ones built say what goes between the others (`copy_after`).
    fn build_selected(&mut self) {
        self.ensure_layout();
        if self.rows_pending && self.selection.is_some() {
            self.finish_rows();
        }
    }

    /// Copies the selection: as Markdown the text alone; else the text and, beside it, the HTML
    /// built from the structure it was cut from. It reads the tree as it is: a handler may ask
    /// for it in the middle of input.
    pub(super) fn copy_selected(&mut self, markdown: bool) -> bool {
        let Some((items, flags)) = self.selection_items() else {
            return false;
        };
        if markdown {
            let text = self.markdown_text(&items, &flags);
            if text.is_empty() {
                return false;
            }
            self.copy(text);
        } else {
            let text = self.plain_text(&items, &flags);
            if text.is_empty() {
                return false;
            }
            let html = self.selection_html(&items, &flags);
            self.copy_item(ClipboardItem::text_and_html(text, html));
        }
        true
    }

    // ---- Selecting ----

    /// Selects all the selectable text in the scroll view that has the focus, else in the one the
    /// selection is in, else in the window. False when there is none.
    pub fn select_all_content(&mut self) -> bool {
        self.ensure_layout();
        if self.select_all_built() {
            return true;
        }
        // Rows that wait to be built do not tell whether they can be selected.
        self.rows_pending && {
            self.finish_rows();
            self.select_all_built()
        }
    }

    fn select_all_built(&mut self) -> bool {
        let flags = self.flags();
        let focused = self
            .focus
            .and_then(|id| self.index_of(id))
            .and_then(|i| self.y_scroller_above(i));
        let selected = || {
            let sel = self.selection.as_ref()?;
            let i = match self.resolve(&sel.anchor) {
                Resolved::Unit(i) | Resolved::Row(i, ..) | Resolved::Node(i) => i,
                Resolved::Gone => return None,
            };
            let mut outer = None;
            let mut at = Some(i);
            while let Some(j) = at {
                if self.nodes[j].scroll.is_some() && self.nodes[j].props.scroll.y {
                    outer = Some(j);
                }
                at = self.nodes[j].parent;
            }
            outer
        };
        let scope = focused.or_else(selected).unwrap_or(0);
        let (Some(first), Some(last)) = (
            self.edge(scope, false, &flags),
            self.edge(scope, true, &flags),
        ) else {
            return false;
        };
        self.set_selection(Some(Selection {
            anchor: first,
            focus: last,
        }));
        true
    }

    /// Takes the selection away.
    pub fn clear_selection(&mut self) {
        self.set_selection(None);
    }

    pub(super) fn set_selection(&mut self, sel: Option<Selection>) {
        if self.selection != sel {
            self.selection = sel;
            self.sel_stale = true;
            self.list = None;
        }
        if self.selection.is_none() {
            self.clear_marks();
            if let Some(p) = &mut self.press {
                p.select = None;
            }
        }
    }

    fn clear_marks(&mut self) {
        for n in &mut self.nodes {
            if n.selected.take().is_some() {
                self.list = None;
            }
        }
    }

    /// Rows of the list `li` may have come or gone (`shifts` as in `ListSpec::find_row`): the
    /// places in its rows go to where the rows now are. That goes for those in rows that are
    /// built too, which may not be any more when the places are next found.
    pub(super) fn selected_rows_follow(&mut self, li: usize, spec: &ListSpec, shifts: [usize; 2]) {
        let Some(mut sel) = self.selection.take() else {
            return;
        };
        let mut moved = false;
        let mut origin = self.drag_origin().cloned();
        let depth = self.depth_of(li);
        let from = origin.iter_mut().flat_map(|(a, b)| [a, b]);
        for pos in [&mut sel.anchor, &mut sel.focus].into_iter().chain(from) {
            let at = match self.resolve(pos) {
                Resolved::Unit(i) | Resolved::Row(i, ..) | Resolved::Node(i) => i,
                Resolved::Gone => continue,
            };
            if self.has_in_subtree(li, at)
                && let Some(seg) = pos.path.get_mut(depth)
            {
                let to = seg
                    .key
                    .as_ref()
                    .and_then(|key| spec.find_row(key, seg.index, shifts))
                    .unwrap_or(seg.index.wrapping_add(shifts[0]));
                moved |= to != seg.index;
                seg.index = to;
            }
        }
        self.selection = Some(sel);
        if moved {
            self.set_drag_origin(origin);
            self.sel_stale = true;
        }
    }

    /// Brings the selection up to date with the tree: its places are found again (and drop the
    /// selection when what they name is gone) and the part each built text is covered by is noted
    /// on it for painting.
    pub(super) fn refresh_selection(&mut self) {
        self.sel_stale = false;
        let Some(sel) = self.selection.clone() else {
            self.clear_marks();
            return;
        };
        let flags = self.flags();
        let (Some(anchor), Some(focus)) = (
            self.renorm(&sel.anchor, &flags),
            self.renorm(&sel.focus, &flags),
        ) else {
            self.set_selection(None);
            return;
        };
        // The drag goes on from where it began, whose row may not be built by then.
        if let Some((a, b)) = self.drag_origin()
            && let (Some(a), Some(b)) = (self.renorm(a, &flags), self.renorm(b, &flags))
        {
            self.set_drag_origin(Some((a, b)));
        }
        let sel = Selection { anchor, focus };
        let (a, f) = sel.ordered();
        let cuts = (self.cut_of(a), self.cut_of(f));
        let marks: Vec<Option<Range<usize>>> = match &cuts {
            (Some(start), Some(end)) if !sel.is_empty() => (0..self.nodes.len())
                .map(|i| {
                    flags.unit[i]
                        .then(|| self.unit_range(i, start, end))
                        .flatten()
                })
                .collect(),
            _ => vec![None; self.nodes.len()],
        };
        self.selection = Some(sel);
        // The caret of caret browsing is a mark with nothing in it.
        let mut marks = marks;
        if self.browse
            && self.selection.as_ref().is_some_and(Selection::is_empty)
            && let Some((i, b)) = self.caret_at(&flags)
        {
            marks[i] = Some(b..b);
        }
        let mut dirty = Vec::new();
        for (i, (n, m)) in self.nodes.iter_mut().zip(marks).enumerate() {
            if n.selected != m {
                n.selected = m;
                dirty.push(i);
                self.list = None;
            }
        }
        for i in dirty {
            crate::keep::invalidate_paint(&mut self.nodes, i);
        }
    }

    pub(super) fn selection_json(&self) -> Option<Value> {
        let sel = self.selection.as_ref()?;
        Some(json!({ "anchor": sel.anchor.json(), "focus": sel.focus.json() }))
    }

    // ---- Pointer ----

    /// The offset in the text of node `i` that the window point `p` is nearest, in bytes.
    pub(super) fn offset_in(&self, i: usize, p: Point) -> usize {
        let n = &self.nodes[i];
        let (Some(layout), Some(text)) = (n.text.as_ref(), n.props.text.as_deref()) else {
            return 0;
        };
        let o = self.text_origin(i);
        let at = layout
            .hit_test(Point::new(p.x - o.x, p.y - o.y))
            .min(text.len());
        grapheme_start(text, at)
    }

    /// The selectable text at `p` and the byte in it nearest. With `nearest`, the text nearest to
    /// `p` when none is under it.
    fn unit_hit(&self, p: Point, nearest: bool, flags: &Flags) -> Option<(usize, usize)> {
        let under = self
            .path_at(p)
            .into_iter()
            .rev()
            .find(|&i| flags.unit[i] && self.nodes[i].text.is_some());
        let i = match under {
            Some(i) => i,
            None if nearest => self.nearest_unit(p, flags)?,
            None => return None,
        };
        Some((i, self.offset_in(i, p)))
    }

    fn nearest_unit(&self, p: Point, flags: &Flags) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for i in 0..self.nodes.len() {
            if !flags.unit[i] || self.nodes[i].text.is_none() {
                continue;
            }
            let r = self.on_screen(i);
            let dx = (r.x - p.x).max(p.x - r.right()).max(0.0);
            let dy = (r.y - p.y).max(p.y - r.bottom()).max(0.0);
            // Going up and down is more telling than going along a line.
            let d = dy * dy * 4.0 + dx * dx;
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// The bytes of the text of `i` that a press at `at` selects, by its unit: none for a click, a
    /// word, a paragraph.
    fn grain_range(&self, i: usize, at: usize, grain: Grain) -> Range<usize> {
        let text = self.nodes[i].props.text.as_deref().unwrap_or("");
        let buf = EditBuffer::new(text, true);
        let ok = buf.text().len() == text.len();
        match grain {
            Grain::Char => at..at,
            _ if !ok => 0..text.len(),
            Grain::Word => buf.word_range_at(at),
            Grain::Paragraph => buf.paragraph_range_at(at),
        }
    }

    /// The primary button went down on `path`: selectable text there starts a selection (a
    /// click puts its end there, Shift grows the one there is, two clicks select a word and three
    /// a paragraph); a press anywhere else, or in a field, takes the selection away. A press on a
    /// control (an element with `on_press`) leaves it as it is.
    pub(super) fn select_press(
        &mut self,
        path: &[usize],
        p: Point,
        clicks: u8,
        mods: Mods,
        in_field: bool,
    ) {
        // A press on a control is for the control: a button that copies keeps what it copies.
        if path.iter().any(|&i| self.nodes[i].props.on_press.is_some()) && !in_field {
            return;
        }
        let flags = self.flags();
        let hit = if in_field {
            None
        } else {
            path.iter()
                .rev()
                .copied()
                .find(|&i| flags.unit[i] && self.nodes[i].text.is_some())
                .map(|i| (i, self.offset_in(i, p)))
        };
        let Some((i, at)) = hit else {
            self.set_selection(None);
            return;
        };
        let grain = match clicks {
            0 | 1 => Grain::Char,
            2 => Grain::Word,
            _ => Grain::Paragraph,
        };
        let text = self.nodes[i].props.text.as_deref().unwrap_or("");
        let range = self.grain_range(i, at, grain);
        let (lo, hi) = (
            self.pos_of(i, graphemes_before(text, range.start)),
            self.pos_of(i, graphemes_before(text, range.end)),
        );
        let (anchor, focus, origin) = match (&self.selection, grain, mods.shift) {
            (Some(sel), Grain::Char, true) => (
                sel.anchor.clone(),
                lo.clone(),
                (sel.anchor.clone(), sel.anchor.clone()),
            ),
            _ => (lo.clone(), hi.clone(), (lo, hi)),
        };
        let scroller = self.y_scroller_above(i).map(|s| self.nodes[s].id);
        self.set_selection(Some(Selection { anchor, focus }));
        if let Some(press) = &mut self.press {
            press.select = Some(SelPress {
                grain,
                origin,
                scroller,
                dragged: false,
                waits: false,
            });
        }
    }

    /// The pointer is at `p` with the button down: the focus of the selection that press began
    /// goes there, by the unit of the press.
    pub(super) fn select_drag(&mut self, p: Point) {
        let Some(sp) = self.press.as_ref().and_then(|pr| pr.select.as_ref()) else {
            return;
        };
        let (grain, (o0, o1)) = (sp.grain, sp.origin.clone());
        let flags = self.flags();
        let Some((i, at)) = self.unit_hit(p, true, &flags) else {
            return;
        };
        let text = self.nodes[i].props.text.as_deref().unwrap_or("");
        let range = self.grain_range(i, at, grain);
        let lo = self.pos_of(i, graphemes_before(text, range.start));
        let hi = self.pos_of(i, graphemes_before(text, range.end));
        let (anchor, focus) = match grain {
            Grain::Char => (o0, lo),
            _ => {
                if hi.order(&o1) == Ordering::Greater {
                    (o0, hi)
                } else if lo.order(&o0) == Ordering::Less {
                    (o1, lo)
                } else {
                    (o0, o1)
                }
            }
        };
        let sel = Selection { anchor, focus };
        if self.selection.as_ref().is_some_and(|s| {
            s.anchor.order(&sel.anchor) == Ordering::Equal
                && s.focus.order(&sel.focus) == Ordering::Equal
        }) {
            return;
        }
        let dragged = !sel.is_empty();
        self.set_selection(Some(sel));
        if dragged {
            let begins = self
                .press
                .as_mut()
                .and_then(|pr| pr.select.as_mut())
                .is_some_and(|sp| !std::mem::replace(&mut sp.dragged, true));
            // The next layout keeps in place what the drag is at now.
            let mut at = Some(i);
            while let Some(si) = at {
                // What is dragged over now is of more use than the end that was asked for before.
                if begins && let Some(sc) = self.nodes[si].scroll.as_deref_mut() {
                    sc.arriving = false;
                }
                if self.drag_holds(si) {
                    self.pick_anchor(si);
                }
                at = self.nodes[si].parent;
            }
            // A press that turned into a selection is not a click on what it began on.
            let target = self.press.as_mut().and_then(|pr| pr.target.take());
            if let Some(i) = target.and_then(|id| self.index_of(id)) {
                self.set_pressed(i, false);
            }
        }
    }

    /// What the press that is making a selection selected (`SelPress::origin`).
    fn drag_origin(&self) -> Option<&(Pos, Pos)> {
        Some(&self.press.as_ref()?.select.as_ref()?.origin)
    }

    fn set_drag_origin(&mut self, origin: Option<(Pos, Pos)>) {
        if let Some(origin) = origin
            && let Some(sp) = self.press.as_mut().and_then(|pr| pr.select.as_mut())
        {
            sp.origin = origin;
        }
    }

    /// The window lost the keys: the selection stays as it is and the pointer grows it no more.
    pub(super) fn end_select_drag(&mut self) {
        if let Some(press) = &mut self.press {
            press.select = None;
        }
    }

    /// Whether the view `si`, which sticks to its end, has in it the drag that selects text.
    /// What the drag is at must not move away from under the pointer then.
    pub(super) fn drag_holds(&self, si: usize) -> bool {
        self.nodes[si].scroll.is_some()
            && self.nodes[si].props.scroll.stick
            && self
                .press
                .as_ref()
                .and_then(|pr| pr.select.as_ref())
                .filter(|sp| sp.dragged)
                .and_then(|sp| self.index_of(sp.scroller?))
                .is_some_and(|i| self.has_in_subtree(si, i))
    }

    /// The element of the view `si` that a drag in it keeps in place, and where it is in the
    /// content: the text the selection has reached, or the view inside this one that it scrolls
    /// in. `None` when there is no such drag, or that is out of view.
    pub(super) fn drag_anchor(&self, si: usize) -> Option<(NodeId, f64)> {
        if !self.drag_holds(si) {
            return None;
        }
        let Resolved::Unit(unit) = self.resolve(&self.selection.as_ref()?.focus) else {
            return None;
        };
        let mut held = unit;
        let mut at = self.nodes[unit].parent?;
        while at != si {
            if self.nodes[at].scroll.is_some() {
                held = at;
            }
            at = self.nodes[at].parent?;
        }
        let y = self.content_pos(held, si).1;
        let sc = self.nodes[si].scroll.as_deref()?;
        let seen = y < sc.y + f64::from(sc.view.1) && y + f64::from(self.nodes[held].rect.h) > sc.y;
        seen.then_some((self.nodes[held].id, y))
    }

    /// The view `si` let go of its end under a drag. With the pointer still in the view, near
    /// its bottom, what came in there is not what the person reached for.
    pub(super) fn drag_let_go(&mut self, si: usize) {
        let (id, bottom) = (self.nodes[si].id, self.on_screen(si).bottom());
        let inside = self.pointer.is_some_and(|p| p.y <= bottom);
        if let Some(sp) = self.press.as_mut().and_then(|pr| pr.select.as_mut())
            && sp.scroller == Some(id)
        {
            sp.waits = inside;
        }
    }

    /// The pointer went to another place with the button down.
    pub(super) fn drag_moved(&mut self) {
        if let Some(sp) = self.press.as_mut().and_then(|pr| pr.select.as_mut()) {
            sp.waits = false;
        }
    }

    // ---- Auto-scroll ----

    /// How fast the view the press began in scrolls, in px a second (negative: up), for the
    /// pointer where it is; 0 when the pointer is not at an edge of it or it cannot go that way.
    fn autoscroll_speed(&self) -> Option<(usize, f32)> {
        let press: &Press = self.press.as_ref()?;
        let sp = press.select.as_ref()?;
        let si = self.index_of(sp.scroller?)?;
        let p = self.pointer?;
        let r = self.on_screen(si);
        // A button held still near an edge is a press and asks for nothing that is out of view.
        if !sp.dragged && p.y >= r.y && p.y <= r.bottom() {
            return None;
        }
        let sc = self.nodes[si].scroll.as_deref()?;
        let top = r.y + AUTOSCROLL_EDGE;
        let bottom = r.bottom() - AUTOSCROLL_EDGE;
        let speed = if p.y < top {
            -AUTOSCROLL_SPEED * ((top - p.y) / AUTOSCROLL_EDGE).min(3.0)
        } else if p.y > bottom && !sp.waits {
            AUTOSCROLL_SPEED * ((p.y - bottom) / AUTOSCROLL_EDGE).min(3.0)
        } else {
            return None;
        };
        let room = if speed < 0.0 { sc.y } else { sc.max_y - sc.y };
        (room > 1e-6).then_some((si, speed))
    }

    /// Whether a selection being dragged is scrolling a view.
    pub(super) fn is_autoscrolling(&self) -> bool {
        self.autoscroll_speed().is_some()
    }

    /// Scrolls the view at whose edge the pointer is `seconds` further, and takes the selection
    /// to where the pointer now is in what came into view.
    pub(super) fn autoscroll(&mut self, seconds: f32) {
        let Some((si, speed)) = self.autoscroll_speed() else {
            return;
        };
        let sc = self.nodes[si].scroll.as_deref().expect("a view");
        let (x, y) = (sc.x, sc.y);
        if self.set_offset(si, x, y + f64::from(speed * seconds)) {
            self.after_scroll();
            if let Some(p) = self.pointer {
                self.select_drag(p);
            }
        }
    }
}

/// The characters of `text` that Markdown source has: inline object placeholders (`OBJECT`, and
/// a thin space directly after one, as emitted beside a link favicon) are left out.
fn align_chars(text: &str) -> impl Iterator<Item = char> + '_ {
    let mut after_object = false;
    text.chars().filter(move |&c| {
        let object = c == crate::rich::OBJECT;
        let keep = !(object || after_object && c == '\u{2009}');
        after_object = object;
        keep
    })
}
