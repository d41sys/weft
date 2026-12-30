//! Long lists: rows by count, key and builder. Only the rows in and around the view are built
//! as elements; the rest of the list is the space they would take. This file holds the builder
//! (`list`), what a kept list node remembers (`ListState`) and the sum of the row heights, which
//! answers "where does row `i` start" and "which row is at `y`" in time that does not depend on
//! the length of the list. The runtime builds the rows and measures them (`runtime/rows.rs`).
//!
//! A jump lands on rows never built, and building them all in one frame can stall it: a frame
//! builds as many as its budget of shaped texts allows, the ones nearest the middle of the view
//! first, and the rest are placeholders of their estimated height until the frames after it.
//!
//! The rows of a list sit in it one after the other from its top, as in any column, and the list
//! carries them by a shift to where they belong in the full length: the shift is the start of
//! the first row built. Nothing is laid out for the others, so what a frame costs does not
//! grow with the count, and a number that is millions of px (a long list) never takes part in a
//! layout, where `f32` would blur it.

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use crate::act::Act;
use crate::cx::Cx;
use crate::el::{El, Key, Role, col};
use crate::keep::NodeId;

/// The height a row is taken to have before any row is measured, in px.
const FIRST_ESTIMATE: f64 = 40.0;

/// The most rows built at once, whatever the heights say: rows that measure nothing must not
/// make a frame build the whole list.
pub(crate) const MAX_BUILT: usize = 1024;

/// How many texts a frame may shape for rows that come into view, unless the runtime is told
/// otherwise (`Runtime::set_row_budget`). Rows are built until the frame has shaped this many:
/// the one that crosses the line is finished, so a frame goes at most a batch past it. At the
/// cost of a text (about ten microseconds) this keeps what a jump adds to a frame to a few ms.
pub(crate) const ROW_BUDGET: usize = 48;

/// Rows built in the first batch of a frame, before the cost of a row is known.
const FIRST_BATCH: usize = 2;
/// The most rows in the first batch when it is known from an earlier frame: each batch is a
/// layout, and these may cost more than those did.
const KNOWN_BATCH: usize = 8;

/// What a frame has spent building rows that came into view, in texts shaped.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowBudget {
    /// The most texts a frame shapes for new rows (`usize::MAX`: no limit).
    pub texts: usize,
    /// `Stats::texts_shaped` when the frame began.
    pub mark: u64,
    /// Rows built so far in the frame that were not built before.
    pub built: usize,
    /// The texts a row took in the last frame that built any.
    each: Option<usize>,
}

impl RowBudget {
    pub fn new(texts: usize) -> RowBudget {
        RowBudget {
            texts: texts.max(1),
            mark: 0,
            built: 0,
            each: None,
        }
    }

    /// The texts a row took so far in this frame, when it built any.
    fn each(&self, shaped: u64) -> Option<usize> {
        let spent = self.spent(shaped);
        (self.built > 0).then(|| spent.div_ceil(self.built).max(1))
    }

    fn spent(&self, shaped: u64) -> usize {
        usize::try_from(shaped.saturating_sub(self.mark)).unwrap_or(usize::MAX)
    }

    /// A frame begins, with `shaped` texts shaped so far.
    pub fn begin(&mut self, shaped: u64) {
        self.each = self.each(shaped).or(self.each);
        self.mark = shaped;
        self.built = 0;
    }

    /// How many more rows to build now. The first batch of a frame is a few rows, whatever the
    /// budget, or up to `KNOWN_BATCH` when they are affordable at what a row cost before. After it
    /// the rows still affordable at what they cost so far (never more than twice the rows built,
    /// so rows that were cheap by luck do not bring a frame a lot more).
    pub fn allowance(&self, shaped: u64) -> usize {
        if self.texts == usize::MAX {
            return usize::MAX;
        }
        let Some(each) = self.each(shaped) else {
            let known = self.each.map_or(FIRST_BATCH, |each| self.texts / each);
            return known.clamp(FIRST_BATCH, KNOWN_BATCH);
        };
        (self.texts.saturating_sub(self.spent(shaped)) / each).min(self.built * 2)
    }
}

/// How far past the view rows are built, in px, unless the list says otherwise.
pub(crate) const OVERSCAN: f32 = 240.0;

/// Told which rows of a list are built (`El::on_visible_rows`).
pub(crate) type RowsHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, Range<usize>)>;

/// The rows of a list that are section headers (`El::sticky_header_rows`): how many there are,
/// and the row of each, in the order of the list.
pub(crate) struct Headers {
    pub count: usize,
    pub row: Rc<dyn Fn(usize) -> usize>,
}

impl Headers {
    /// The header (counted from 0) that governs `row`: the last one at or before it. `None`
    /// for the rows before the first header. Asks `O(log count)` rows of the app.
    pub fn governing(&self, row: usize) -> Option<usize> {
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if (self.row)(mid) <= row {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.checked_sub(1)
    }

    /// The row of header `k`.
    pub fn row_of(&self, k: usize) -> usize {
        (self.row)(k)
    }
}

pub(crate) type RowBuilder = Rc<dyn Fn(&crate::el::AnyState, &Cx, usize) -> crate::el::RawEl>;
pub(crate) type RowTextFn = Rc<dyn Fn(&crate::el::AnyState, usize) -> String>;
pub(crate) type ItemIndexFn = Rc<dyn Fn(usize) -> Option<usize>>;

/// What a `list` element asks for.
pub(crate) struct ListSpec {
    pub count: usize,
    pub key: Rc<dyn Fn(usize) -> Key>,
    pub row: RowBuilder,
    pub estimate: Option<Rc<dyn Fn(usize) -> f32>>,
    pub overscan: f32,
    /// The full text of row `i`, for a copy that takes in rows that are not built.
    pub row_text: Option<RowTextFn>,
    /// For assistive tools: how many of the rows are items, and which item (counted from 0)
    /// row `i` is, `None` for a row that is not one (a heading, a day's divider).
    pub items: Option<(usize, ItemIndexFn)>,
    /// Told the range of rows that are built, when it changes.
    pub on_rows: Option<RowsHandler>,
    /// Told the range of rows that show in the view, when it changes.
    pub on_shown: Option<RowsHandler>,
    /// The rows that stay at the top of the view while their section goes by.
    pub headers: Option<Rc<Headers>>,
}

/// How far to each side of where it should be a row is looked for by its key.
const FIND_REACH: usize = 1024;

impl ListSpec {
    /// Where the row with this key is now. It was row `row`; `shifts` are how far it may have
    /// gone, as numbers that wrap. Looks near the first of those when it is at none of them, and
    /// no further than `FIND_REACH`: a row that is gone must not cost a walk of the whole list.
    pub fn find_row(&self, key: &Key, row: usize, shifts: [usize; 2]) -> Option<usize> {
        let is = |&i: &usize| i < self.count && (self.key)(i) == *key;
        let near = row.wrapping_add(shifts[0]);
        [row, near, row.wrapping_add(shifts[1])]
            .into_iter()
            .find(is)
            .or_else(|| {
                (1..=FIND_REACH)
                    .flat_map(|d| [near.checked_add(d), near.checked_sub(d)])
                    .flatten()
                    .find(is)
            })
    }
}

impl Clone for ListSpec {
    fn clone(&self) -> Self {
        ListSpec {
            count: self.count,
            key: Rc::clone(&self.key),
            row: Rc::clone(&self.row),
            estimate: self.estimate.clone(),
            overscan: self.overscan,
            row_text: self.row_text.clone(),
            items: self.items.clone(),
            on_rows: self.on_rows.clone(),
            on_shown: self.on_shown.clone(),
            headers: self.headers.clone(),
        }
    }
}

/// Rows by count, key and builder.
///
/// `row_key(i)` names row `i` and must stay the same for the same row when rows come and go
/// before or after it: it is how a row that is built again is matched to the one it was, so its
/// shaped text, its focus and its motion carry on, and how the list tells that rows were added
/// above the one being read. `row(state, cx, i)` makes row `i`; it is called only for the rows in
/// and around the view, each time the view runs and when the view moves to rows not built yet,
/// so give it `memo` for a row that is costly. The row takes the key `row_key` gave.
///
/// The list is a column: put it in a vertical scroller (`.scroll_y()`) of its own height, or give
/// it `.scroll_y()` and a height itself. Rows are measured as they are built and remembered by
/// their place in the list; the height of one not built is `estimate(i)` when the list has one
/// (`.estimate(..)`) and the average of those measured until then. When a row above the view is
/// measured, what is in view stays where it is.
///
/// A row that has the focus stays built while it has. `Act::scroll_to_row` brings a row that is
/// not built into view.
///
/// When many rows come into view at once (a jump far down the list), a frame builds only as many
/// as its budget of shaped texts allows (see `Runtime::set_row_budget`), the ones nearest the
/// middle of the view first. The others show a quiet surface of the height the list guesses for
/// them, and are built in the frames that follow, without moving what is already shown.
///
/// ```
/// use weft_core::{Cx, El, col, list, text};
///
/// struct Log(Vec<String>);
///
/// fn view(s: &Log, _: &Cx) -> El<Log> {
///     col().h(300.0).scroll_y().child(list(
///         "log",
///         s.0.len(),
///         |i| i,
///         |s: &Log, _: &Cx, i| text(s.0[i].clone()),
///     ))
/// }
/// ```
#[track_caller]
pub fn list<S: 'static, K: Into<Key>>(
    key: impl Into<Key>,
    count: usize,
    row_key: impl Fn(usize) -> K + 'static,
    row: impl Fn(&S, &Cx, usize) -> El<S> + 'static,
) -> El<S> {
    let mut e = col().key(key).role(Role::List);
    e.raw.props.list = Some(ListSpec {
        count,
        key: Rc::new(move |i| row_key(i).into()),
        row: Rc::new(move |s, cx, i| row(crate::el::downcast_ref::<S>(s), cx, i).into_raw()),
        estimate: None,
        overscan: OVERSCAN,
        row_text: None,
        items: None,
        on_rows: None,
        on_shown: None,
        headers: None,
    });
    e
}

impl<S> El<S> {
    /// The height of row `i` of a `list` before it is built, in px (from its text, say). Without
    /// it a row not built is as tall as the average of those measured. It is asked once for each
    /// row, when the list first has the row, so it must be cheap.
    #[track_caller]
    pub fn estimate(mut self, estimate: impl Fn(usize) -> f32 + 'static) -> Self {
        self.list_spec().estimate = Some(Rc::new(estimate));
        self
    }

    /// How far past the view, in px, a `list` builds rows (240 by default).
    #[track_caller]
    pub fn overscan(mut self, px: f32) -> Self {
        self.list_spec().overscan = if px.is_finite() {
            px.max(0.0)
        } else {
            OVERSCAN
        };
        self
    }

    /// Which rows of a `list` are items, for assistive tools. A person who hears "message 12 of
    /// 400" must not hear a day's divider counted among the messages: `count` is how many
    /// items there are, and `index(row)` is the place (from 0) of row `row` among them, `None`
    /// when the row is not one. Rows that are not items are told with no place. Without it every
    /// row is an item and the list's length is the count of rows. Called for each row the tools
    /// ask about, so it must be cheap.
    #[track_caller]
    pub fn a11y_items(
        mut self,
        count: usize,
        index: impl Fn(usize) -> Option<usize> + 'static,
    ) -> Self {
        self.list_spec().items = Some((count, Rc::new(index)));
        self
    }

    /// Rows of a `list` that are section headers: `count` of them, `row(k)` the row of header
    /// `k`, rising with `k`. The header of the section at the top of the view stays at the top
    /// of the scroll view while the rows of its section go by, until the next header comes up
    /// and takes its place, the way `sticky_top` does for a header in a column that is built
    /// whole. The header is kept built when its row is far above the view (the list builds only
    /// the rows near it), so it stays in a list of any length. The row needs a fill of its own
    /// to hide what passes under it. `row` is asked `O(log count)` times a frame, so it must be
    /// cheap.
    #[track_caller]
    pub fn sticky_header_rows(
        mut self,
        count: usize,
        row: impl Fn(usize) -> usize + 'static,
    ) -> Self {
        self.list_spec().headers = Some(Rc::new(Headers {
            count,
            row: Rc::new(row),
        }));
        self
    }

    #[track_caller]
    fn list_spec(&mut self) -> &mut ListSpec {
        self.p()
            .list
            .as_mut()
            .expect("`estimate`, `overscan`, `row_text`, `a11y_items`, `on_visible_rows` and `sticky_header_rows` are for the element `list(..)` made")
    }
}

impl<S: 'static> El<S> {
    /// The whole text of row `i`, for copying: a selection that takes in rows that are not built
    /// (they have no elements to read) copies this for each of them, a line or a blank line apart
    /// as the rows say (`copy_after`). Without it a copy has what is built of the selection, and
    /// the rows between that are not built are left out. Give nothing for a row with no selectable
    /// text: Cmd+A begins and ends at rows that say something. Called when a copy, `find` or Cmd+A
    /// needs a row.
    #[track_caller]
    pub fn row_text(mut self, text: impl Fn(&S, usize) -> String + 'static) -> Self {
        self.list_spec().row_text = Some(Rc::new(move |s, i| {
            text(crate::el::downcast_ref::<S>(s), i)
        }));
        self
    }

    /// Runs with the range of rows a `list` has built (the rows in view and the overscan around
    /// them, `first..last`), when it is not the range it was last told: once the list has rows,
    /// and after each frame that moved them, by scrolling, a jump or rows coming and going. For
    /// a search that follows the conversation, a "jump to latest" button that hides when the
    /// last row is built, a count of what is read. The range is of rows, not of items
    /// (`a11y_items`); it is empty for a list with no rows.
    #[track_caller]
    pub fn on_visible_rows(self, handler: impl Fn(&mut S, Range<usize>) + 'static) -> Self {
        self.on_visible_rows_with(move |s, _, r| handler(s, r))
    }

    /// `on_visible_rows`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_visible_rows_with(
        mut self,
        handler: impl Fn(&mut S, &mut Act, Range<usize>) + 'static,
    ) -> Self {
        self.list_spec().on_rows = Some(Rc::new(move |s, a, r| {
            handler(crate::el::downcast_mut::<S>(s), a, r)
        }));
        self
    }

    /// Runs with the range of rows of a `list` that show in its view (`first..last`, each with
    /// at least a px of it in view, by where the rows are laid out), when it is not the range it
    /// was last told: once the list is laid out with rows, and after each frame that changed
    /// it. Not the rows built around them (`on_visible_rows`), and not every frame of a scroll
    /// (`on_scroll`): for content that plays as its row comes into view. Empty for a list with
    /// no rows.
    #[track_caller]
    pub fn on_rows_in_view(mut self, handler: impl Fn(&mut S, Range<usize>) + 'static) -> Self {
        self.list_spec().on_shown = Some(Rc::new(move |s, _, r| {
            handler(crate::el::downcast_mut::<S>(s), r)
        }));
        self
    }
}

/// How a row's height is known.
const UNSET: u8 = 0;
const GUESS: u8 = 1;
const MEASURED: u8 = 2;

/// The heights of the rows of a list, and the sums of them: a Fenwick tree over the heights that
/// are known, plus a count of the rows that have one, so the rows with none count as the average
/// of those measured without being visited. Every question costs `O(log n)`.
///
/// Sums are of `f64`: heights are added and taken away many times over a long list.
#[derive(Debug, Default)]
pub(crate) struct Heights {
    pub gap: f64,
    vals: Vec<f32>,
    kind: Vec<u8>,
    /// Fenwick trees, 1-based (`[0]` is unused): sums of `vals`, and counts of rows with a value.
    a: Vec<f64>,
    b: Vec<f64>,
    measured_sum: f64,
    measured_n: usize,
}

fn prefix(tree: &[f64], mut i: usize) -> f64 {
    let mut s = 0.0;
    while i > 0 {
        s += tree[i];
        i &= i - 1;
    }
    s
}

impl Heights {
    pub fn len(&self) -> usize {
        self.vals.len()
    }

    fn safe_gap(&self) -> f64 {
        if self.gap.is_finite() && self.gap >= 0.0 {
            self.gap
        } else {
            0.0
        }
    }

    /// What a row with no height of its own counts as.
    pub fn average(&self) -> f64 {
        if self.measured_n == 0 || !self.measured_sum.is_finite() {
            FIRST_ESTIMATE
        } else {
            (self.measured_sum / self.measured_n as f64).max(0.0)
        }
    }

    fn rebuild(&mut self) {
        let n = self.vals.len();
        self.a = vec![0.0; n + 1];
        self.b = vec![0.0; n + 1];
        for i in 1..=n {
            self.a[i] += f64::from(self.vals[i - 1]);
            if self.kind[i - 1] != UNSET {
                self.b[i] += 1.0;
            }
            let j = i + (i & i.wrapping_neg());
            if j <= n {
                let (a, b) = (self.a[i], self.b[i]);
                self.a[j] += a;
                self.b[j] += b;
            }
        }
    }

    fn push(&mut self, val: f32, kind: u8) {
        let (val, kind) = if val.is_finite() {
            (val.max(0.0), kind)
        } else {
            (0.0, UNSET)
        };
        let n = self.vals.len() + 1;
        let low = n & n.wrapping_neg();
        let flag = f64::from(u8::from(kind != UNSET));
        let a = f64::from(val) + prefix(&self.a, n - 1) - prefix(&self.a, n - low);
        let b = flag + prefix(&self.b, n - 1) - prefix(&self.b, n - low);
        if self.a.is_empty() {
            self.a.push(0.0);
            self.b.push(0.0);
        }
        self.a.push(a);
        self.b.push(b);
        self.vals.push(val);
        self.kind.push(kind);
        if kind == MEASURED {
            self.measured_sum += f64::from(val);
            self.measured_n += 1;
        }
    }

    /// Makes the list `count` rows long: rows are added at the end with the estimate (or none),
    /// or taken from it.
    pub fn resize(&mut self, count: usize, estimate: Option<&dyn Fn(usize) -> f32>) {
        let have = self.vals.len();
        if count < have {
            for i in count..have {
                if self.kind[i] == MEASURED {
                    self.measured_sum -= f64::from(self.vals[i]);
                    self.measured_n -= 1;
                }
            }
            if self.measured_n == 0 {
                self.measured_sum = 0.0;
            }
            self.vals.truncate(count);
            self.kind.truncate(count);
            self.a.truncate(count + 1);
            self.b.truncate(count + 1);
        } else if count - have > 64 {
            for i in have..count {
                match estimate {
                    Some(f) => {
                        let est = f(i);
                        if est.is_finite() {
                            self.vals.push(est.max(0.0));
                            self.kind.push(GUESS);
                        } else {
                            self.vals.push(0.0);
                            self.kind.push(UNSET);
                        }
                    }
                    None => {
                        self.vals.push(0.0);
                        self.kind.push(UNSET);
                    }
                }
            }
            self.rebuild();
        } else {
            for i in have..count {
                match estimate {
                    Some(f) => {
                        let est = f(i);
                        if est.is_finite() {
                            self.push(est.max(0.0), GUESS);
                        } else {
                            self.push(0.0, UNSET);
                        }
                    }
                    None => self.push(0.0, UNSET),
                }
            }
        }
        if self.a.is_empty() {
            self.rebuild();
        }
    }

    /// `k` rows were added before the first: they have no height yet.
    pub fn prepend(&mut self, k: usize, estimate: Option<&dyn Fn(usize) -> f32>) {
        let mut vals = Vec::with_capacity(k + self.vals.len());
        let mut kind = Vec::with_capacity(k + self.vals.len());
        for i in 0..k {
            match estimate {
                Some(f) => {
                    let est = f(i);
                    if est.is_finite() {
                        vals.push(est.max(0.0));
                        kind.push(GUESS);
                    } else {
                        vals.push(0.0);
                        kind.push(UNSET);
                    }
                }
                None => {
                    vals.push(0.0);
                    kind.push(UNSET);
                }
            }
        }
        vals.append(&mut self.vals);
        kind.append(&mut self.kind);
        self.vals = vals;
        self.kind = kind;
        self.rebuild();
    }

    /// The first `k` rows were taken away.
    pub fn remove_front(&mut self, k: usize) {
        let k = k.min(self.vals.len());
        for i in 0..k {
            if self.kind[i] == MEASURED {
                self.measured_sum -= f64::from(self.vals[i]);
                self.measured_n -= 1;
            }
        }
        if self.measured_n == 0 {
            self.measured_sum = 0.0;
        }
        self.vals.drain(..k);
        self.kind.drain(..k);
        self.rebuild();
    }

    /// Row `i` measured `h`. True when that is not what it was taken to be.
    pub fn set(&mut self, i: usize, h: f32) -> bool {
        if !h.is_finite() {
            return false;
        }
        let h = h.max(0.0);
        let Some(&old) = self.vals.get(i) else {
            return false;
        };
        let kind = self.kind[i];
        if kind == MEASURED && (old - h).abs() < 0.001 {
            return false;
        }
        let da = f64::from(h) - f64::from(old);
        let db = if kind == UNSET { 1.0 } else { 0.0 };
        if kind == MEASURED {
            self.measured_sum += da;
        } else {
            self.measured_sum += f64::from(h);
            self.measured_n += 1;
        }
        let n = self.vals.len();
        let mut j = i + 1;
        while j <= n {
            self.a[j] += da;
            self.b[j] += db;
            j += j & j.wrapping_neg();
        }
        self.vals[i] = h;
        self.kind[i] = MEASURED;
        true
    }

    /// Row `i` is laid out as a placeholder `h` tall: that is what it is taken to be until it is
    /// built, so that what the list says matches what is on screen when the average of the rows
    /// measured moves. It does not count as measured. A row that is measured is left alone.
    pub fn guess(&mut self, i: usize, h: f32) {
        if !h.is_finite() {
            return;
        }
        let h = h.max(0.0);
        let Some(&old) = self.vals.get(i) else {
            return;
        };
        let kind = self.kind[i];
        if kind == MEASURED {
            return;
        }
        let da = f64::from(h) - f64::from(old);
        let db = if kind == UNSET { 1.0 } else { 0.0 };
        if da == 0.0 && db == 0.0 {
            return;
        }
        let n = self.vals.len();
        let mut j = i + 1;
        while j <= n {
            self.a[j] += da;
            self.b[j] += db;
            j += j & j.wrapping_neg();
        }
        self.vals[i] = h;
        self.kind[i] = GUESS;
    }

    /// The height row `i` is taken to have.
    pub fn height(&self, i: usize) -> f64 {
        match self.kind.get(i) {
            Some(&UNSET) | None => self.average(),
            Some(_) => f64::from(self.vals[i]),
        }
    }

    /// Where row `i` starts, from the start of row 0, with the gap after each row before it.
    pub fn offset(&self, i: usize) -> f64 {
        let i = i.min(self.vals.len());
        if i == 0 {
            return 0.0;
        }
        let known = prefix(&self.b, i);
        (prefix(&self.a, i) + (i as f64 - known) * self.average() + i as f64 * self.safe_gap())
            .max(0.0)
    }

    /// The length of the whole list.
    pub fn total(&self) -> f64 {
        if self.vals.is_empty() {
            0.0
        } else {
            (self.offset(self.vals.len()) - self.safe_gap()).max(0.0)
        }
    }

    /// The row that is at `y` from the start (the last one past the end, the first before it).
    pub fn row_at(&self, y: f64) -> usize {
        let n = self.vals.len();
        if n == 0 || y.is_nan() || y <= 0.0 {
            return 0;
        }
        if !y.is_finite() {
            return n - 1;
        }
        let avg = self.average();
        let gap = self.safe_gap();
        let mut pos = 0usize;
        let mut rem = y;
        let mut step = 1usize << (usize::BITS - 1 - n.leading_zeros());
        while step > 0 {
            let next = pos + step;
            if next <= n {
                let w = self.a[next] + (step as f64 - self.b[next]) * avg + step as f64 * gap;
                if w <= rem {
                    pos = next;
                    rem -= w;
                }
            }
            step >>= 1;
        }
        pos.min(n - 1)
    }
}

/// What a kept `list` node remembers.
#[derive(Debug, Default)]
pub(crate) struct ListState {
    pub heights: Heights,
    /// The count the heights were made for.
    pub count: usize,
    /// The rows built in a run: from `first` to `last` (not including it).
    pub first: usize,
    pub last: usize,
    /// A row outside the run that is built because it has the focus, or an open menu is for it.
    pub pinned: Option<usize>,
    pub pinned_id: Option<NodeId>,
    /// The section header kept built above the run, so that it can stay at the top of the view
    /// (`sticky_header_rows`), and its node.
    pub header: Option<usize>,
    pub header_id: Option<NodeId>,
    /// The range of rows `on_visible_rows` was last told.
    pub told: Option<(usize, usize)>,
    /// The range of rows `on_rows_in_view` was last told.
    pub shown_told: Option<(usize, usize)>,
    /// The row of each child of the node, in order.
    pub idx: Vec<usize>,
    /// The rows among `idx` that are placeholders: they take the height the list guesses for them
    /// and have no content until they are built, a few at a time over the next frames.
    pub placeholders: HashSet<usize>,
    /// The key of row `first`, to tell where it went when rows are added or taken away.
    pub first_key: Option<Key>,
    /// The length of the list at the last layout, which is the height the list was given.
    pub laid_total: f64,
    /// Where row `first` starts in the list as of the last layout: what the rows are shifted by.
    pub shift: f64,
}

impl ListState {
    /// Row `i`'s place among the children of the node, if it is built (a placeholder is not).
    pub fn child_of(&self, i: usize) -> Option<usize> {
        if self.placeholders.contains(&i) {
            return None;
        }
        self.idx.iter().position(|&j| j == i)
    }

    /// Whether the child at place `k` is a placeholder.
    pub fn is_placeholder(&self, k: usize) -> bool {
        self.idx
            .get(k)
            .is_some_and(|r| self.placeholders.contains(r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first batch of a frame follows what a row cost in the last frame that built any, and
    /// is never large.
    #[test]
    fn the_first_batch_follows_what_a_row_cost_before() {
        let mut budget = RowBudget::new(48);
        budget.begin(0);
        assert_eq!(budget.allowance(0), FIRST_BATCH, "nothing is known");
        budget.built = 2;
        budget.begin(2);
        assert_eq!(budget.allowance(2), KNOWN_BATCH, "a text for a row");
        budget.begin(2);
        assert_eq!(budget.allowance(2), KNOWN_BATCH, "a frame without rows");
        budget.built = 2;
        budget.begin(22);
        assert_eq!(budget.allowance(22), 4, "ten texts for a row");
        budget.built = 1;
        budget.begin(122);
        assert_eq!(budget.allowance(122), FIRST_BATCH, "a row over the budget");
    }

    /// The slow way: every row visited.
    struct Naive {
        h: Vec<Option<f32>>,
        gap: f64,
    }

    impl Naive {
        fn avg(&self) -> f64 {
            let m: Vec<f64> = self.h.iter().flatten().map(|&v| f64::from(v)).collect();
            if m.is_empty() {
                FIRST_ESTIMATE
            } else {
                m.iter().sum::<f64>() / m.len() as f64
            }
        }

        fn offset(&self, i: usize) -> f64 {
            let avg = self.avg();
            self.h[..i]
                .iter()
                .map(|h| h.map_or(avg, f64::from) + self.gap)
                .sum()
        }
    }

    /// A small deterministic stream of numbers.
    fn next(seed: &mut u64) -> u64 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *seed >> 33
    }

    #[test]
    fn sums_and_searches_match_the_slow_way_through_every_change() {
        let mut seed = 7;
        let mut heights = Heights {
            gap: 3.0,
            ..Heights::default()
        };
        let mut naive = Naive {
            h: Vec::new(),
            gap: 3.0,
        };
        for round in 0..400 {
            match next(&mut seed) % 6 {
                0 => {
                    let n = (next(&mut seed) % 12) as usize + naive.h.len();
                    heights.resize(n, None);
                    naive.h.resize(n, None);
                }
                1 if !naive.h.is_empty() => {
                    let n = naive.h.len() - (next(&mut seed) as usize % naive.h.len().min(10));
                    heights.resize(n, None);
                    naive.h.truncate(n);
                }
                2 => {
                    let k = (next(&mut seed) % 5) as usize;
                    heights.prepend(k, None);
                    naive.h.splice(0..0, vec![None; k]);
                }
                3 if naive.h.len() > 3 => {
                    heights.remove_front(2);
                    naive.h.drain(..2);
                }
                _ => {
                    if !naive.h.is_empty() {
                        let i = next(&mut seed) as usize % naive.h.len();
                        let h = (next(&mut seed) % 200) as f32 + 0.5;
                        heights.set(i, h);
                        naive.h[i] = Some(h);
                    }
                }
            }
            assert_eq!(heights.len(), naive.h.len(), "round {round}");
            for i in 0..=naive.h.len() {
                let (a, b) = (heights.offset(i), naive.offset(i));
                assert!(
                    (a - b).abs() < 1e-6 * b.max(1.0),
                    "round {round}, offset({i})"
                );
            }
            if !naive.h.is_empty() {
                let total = naive.offset(naive.h.len());
                for _ in 0..20 {
                    let y = (next(&mut seed) % 1000) as f64 / 1000.0 * total;
                    let r = heights.row_at(y);
                    assert!(naive.offset(r) <= y + 1e-6, "round {round}, row_at({y})");
                    assert!(
                        r + 1 == naive.h.len() || y < naive.offset(r + 1) + 1e-6,
                        "round {round}, row_at({y}) = {r}"
                    );
                }
            }
        }
    }

    #[test]
    fn estimates_count_until_a_row_is_measured_and_a_gap_is_not_added_after_the_last() {
        let mut h = Heights {
            gap: 2.0,
            ..Heights::default()
        };
        h.resize(4, Some(&|i| 10.0 * (i + 1) as f32));
        assert_eq!(h.offset(2), 10.0 + 2.0 + 20.0 + 2.0);
        assert_eq!(h.total(), 10.0 + 20.0 + 30.0 + 40.0 + 3.0 * 2.0);
        assert!(h.set(3, 50.0));
        assert!(!h.set(3, 50.0));
        assert_eq!(h.total(), 10.0 + 20.0 + 30.0 + 50.0 + 3.0 * 2.0);
        assert_eq!(h.row_at(12.0), 1);
        assert_eq!(h.row_at(1e9), 3);
    }

    #[test]
    fn a_placeholder_height_holds_still_when_the_average_moves_and_is_not_a_measure() {
        let mut h = Heights::default();
        h.resize(6, None);
        h.set(0, 10.0);
        // Row 2 is laid out as a placeholder at the average, 10.
        assert_eq!(h.height(2), 10.0);
        h.guess(2, 10.0);
        // Rows are measured and the average moves; the placeholder does not.
        h.set(1, 90.0);
        assert_eq!(h.average(), 50.0);
        assert_eq!(h.height(2), 10.0);
        assert_eq!(h.offset(3), 10.0 + 90.0 + 10.0);
        assert_eq!(h.offset(6), 110.0 + 3.0 * 50.0);
        // Building it measures it; a measured row is not taken back to a guess.
        h.set(2, 30.0);
        assert_eq!(h.average(), (10.0 + 90.0 + 30.0) / 3.0);
        h.guess(2, 99.0);
        assert_eq!(h.height(2), 30.0);
    }

    #[test]
    fn non_finite_and_negative_heights_never_poison_the_fenwick_tree() {
        let mut h = Heights {
            gap: 4.0,
            ..Heights::default()
        };
        // Both small (<=64) and large (>64) resize paths with pathological estimates.
        let bad_est = |i: usize| match i % 5 {
            0 => f32::INFINITY,
            1 => f32::NEG_INFINITY,
            2 => f32::NAN,
            3 => -25.0,
            _ => 20.0,
        };
        h.resize(10, Some(&bad_est));
        h.resize(100, Some(&bad_est));
        h.prepend(5, Some(&bad_est));
        assert_eq!(h.len(), 105);

        // Attempt to poison via set() and guess().
        assert!(h.set(0, 30.0));
        assert!(!h.set(0, f32::NAN));
        assert!(!h.set(1, f32::INFINITY));
        assert!(!h.set(2, f32::NEG_INFINITY));
        assert!(h.set(3, -15.0)); // clamped to 0.0
        assert_eq!(h.height(3), 0.0);
        h.guess(4, f32::NAN);
        h.guess(5, f32::INFINITY);
        h.guess(6, -10.0);
        assert_eq!(h.height(6), 0.0);

        // Tree remains finite across all queries.
        assert!(h.average().is_finite() && h.average() >= 0.0);
        assert!(h.total().is_finite() && h.total() >= 0.0);
        for i in 0..=h.len() {
            let off = h.offset(i);
            assert!(off.is_finite() && off >= 0.0, "offset({i}) = {off}");
        }
        assert_eq!(h.row_at(f64::NAN), 0);
        assert_eq!(h.row_at(f64::NEG_INFINITY), 0);
        assert_eq!(h.row_at(f64::INFINITY), h.len() - 1);
        assert!(h.row_at(h.total() * 0.5) < h.len());

        // Even a corrupted gap stays finite.
        h.gap = f64::NAN;
        assert!(h.total().is_finite());
        assert!(h.offset(50).is_finite());
        h.gap = f64::INFINITY;
        assert!(h.total().is_finite());
        assert!(h.offset(50).is_finite());
    }
}
