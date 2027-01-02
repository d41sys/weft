//! A table of data: columns that sort, resize and reorder, a header that stays, rows that are
//! chosen with the pointer and the keys, and a cell that is edited in place. Only rows and
//! columns near the viewport are built.
//!
//! The rows are the rows of a `list`, with the header as its first, sticky row, so a table of a
//! hundred thousand rows costs a few dozen elements. The table does not hold the data: the app
//! says how many rows there are, which id row `i` has and what its cell shows, and keeps a
//! [`TableModel`] for what the person changes (the widths, the order of the columns, the sort,
//! the choice, the row the keys are on, the cell being edited). Sorting is the app's too: the
//! model says by which column and which way, and [`sort_rows`] orders a list of row numbers by
//! it, keeping equal rows in the order they had in the data.
//!
//! Search, pages and the column menu are the table's chrome around the grid. The query and the
//! page are kept in the model; the app answers the query through [`Table::filter`], which is
//! asked while the view runs, so it can borrow the app's data.

use std::cmp::Ordering;
use std::ops::Range;
use std::rc::Rc;

use weft::{
    Act, Adjust, Align, Builtin, Color, ColorExt, Cursor, Cx, DragPhase, El, Key, KeyEvent, Mods,
    Reorder, Role, SortOrder, Theme, col, el, icon, list, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::choice::Tone;
use crate::context_menu::{MenuOption, dropdown_menu};
use crate::look::{Handler, hover, hover_selected, quick, selected_fill, snappy, tone_ink};
use crate::pagination::Pagination;
use crate::search::SearchBar;
use crate::selection::Selection;

/// A column: what it is called and how wide it may be.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    id: String,
    title: String,
    width: f32,
    min: f32,
    max: f32,
    sortable: bool,
    resizable: bool,
    editable: bool,
    numeric: bool,
}

impl Column {
    /// A column named `title` (the app's words), told apart by `id` (which is what its header is
    /// named by, so it stays with the column when the columns are reordered).
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Column {
        Column {
            id: id.into(),
            title: title.into(),
            width: 140.0,
            min: 48.0,
            max: 1200.0,
            sortable: true,
            resizable: true,
            editable: false,
            numeric: false,
        }
    }

    /// The width it starts with, and goes back to when its edge is pressed twice, in px.
    pub fn width(mut self, px: f32) -> Column {
        self.width = px;
        self
    }

    /// The least and most the person can make it, in px.
    pub fn range(mut self, min: f32, max: f32) -> Column {
        self.min = min;
        self.max = max.max(min);
        self
    }

    /// Whether a press on the header sorts by it (it does by default).
    pub fn sortable(mut self, on: bool) -> Column {
        self.sortable = on;
        self
    }

    /// Whether its edge can be dragged (it can by default).
    pub fn resizable(mut self, on: bool) -> Column {
        self.resizable = on;
        self
    }

    /// Whether its cells can be edited (see [`Table::editor`]).
    pub fn editable(mut self, on: bool) -> Column {
        self.editable = on;
        self
    }

    /// Numbers: the cells and the title are set at the end.
    pub fn numeric(mut self) -> Column {
        self.numeric = true;
        self
    }

    /// Stable identifier of this column.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Display header title of this column.
    pub fn title(&self) -> &str {
        &self.title
    }

    fn start_width(&self) -> f32 {
        self.width.clamp(self.min, self.max)
    }
}

/// What the table needs the app to keep. Keep one in the state and pass it to
/// [`Table::new`]. Columns are told apart by their place in the slice the model was made from
/// (`0..n`), whatever order they are shown in.
#[derive(Clone, Debug, PartialEq)]
pub struct TableModel {
    widths: Vec<f32>,
    starts: Vec<f32>,
    mins: Vec<f32>,
    maxs: Vec<f32>,
    /// The column shown at each place.
    order: Vec<usize>,
    /// Leading-edge positions in display order, followed by the total width.
    edges: Vec<f32>,
    sort: Option<(usize, SortOrder)>,
    selection: Selection<u64>,
    /// The row the keys are on: its place when it was last seen and its id.
    active: Option<(usize, u64)>,
    active_col: usize,
    editing: Option<(u64, usize)>,
    /// A drag of a column's edge: the column and how far along it the pointer took hold.
    grab: Option<(usize, f32)>,
    /// Counts the changes of the choice, so that a hook can tell whether one happened.
    revision: u64,
    /// Hidden columns, each with the place it was shown at, to go back to when shown again.
    hidden: Vec<(usize, usize)>,
    /// What the search field holds.
    query: String,
    /// The page shown, from 1.
    page: usize,
    /// Whether the column menu is open.
    columns_open: bool,
}

/// What a press or a key does to the choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// Choose this row alone.
    Replace,
    /// Choose the rows from the anchor to this one.
    Extend,
    /// Add this row, or take it away.
    Toggle,
    /// Move the keys to this row and change nothing chosen.
    Move,
}

/// The rows of the table as the keys and the pointer need them.
#[derive(Clone)]
struct Rows {
    count: usize,
    id: Rc<dyn Fn(usize) -> u64>,
}

impl Rows {
    /// Where the row with this id is now, trying `hint` first.
    fn find(&self, id: u64, hint: usize) -> Option<usize> {
        if hint < self.count && (self.id)(hint) == id {
            return Some(hint);
        }
        (0..self.count).find(|&p| (self.id)(p) == id)
    }
}

impl TableModel {
    /// A model for these columns, in this order, one choice at a time (`multi` lets the person
    /// choose many rows).
    pub fn new(columns: &[Column], multi: bool) -> TableModel {
        let mut model = TableModel {
            widths: columns.iter().map(Column::start_width).collect(),
            starts: columns.iter().map(Column::start_width).collect(),
            mins: columns.iter().map(|c| c.min).collect(),
            maxs: columns.iter().map(|c| c.max).collect(),
            order: (0..columns.len()).collect(),
            edges: Vec::with_capacity(columns.len() + 1),
            sort: None,
            selection: Selection::new(multi),
            active: None,
            active_col: 0,
            editing: None,
            grab: None,
            revision: 0,
            hidden: Vec::new(),
            query: String::new(),
            page: 1,
            columns_open: false,
        };
        model.update_edges();
        model
    }

    fn update_edges(&mut self) {
        self.edges.clear();
        self.edges.push(0.0);
        let mut x = 0.0;
        for &c in &self.order {
            x += self.widths[c];
            self.edges.push(x);
        }
    }

    /// Total number of columns in the table model.
    pub fn columns(&self) -> usize {
        self.widths.len()
    }

    /// The width of column `col`, px.
    pub fn width(&self, col: usize) -> f32 {
        self.widths[col]
    }

    /// Sets a width, kept between the column's least and most.
    pub fn set_width(&mut self, col: usize, px: f32) {
        if col < self.widths.len() && px.is_finite() {
            self.widths[col] = px.clamp(self.mins[col], self.maxs[col]);
            self.update_edges();
        }
    }

    /// Gives a column the width it started with.
    pub fn reset_width(&mut self, col: usize) {
        if col < self.widths.len() {
            self.widths[col] = self.starts[col];
            self.update_edges();
        }
    }

    /// The columns in the order they are shown.
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Moves the column shown at place `from` to place `to`. False when nothing moved.
    pub fn move_column(&mut self, from: usize, to: usize) -> bool {
        if !weft::move_item(&mut self.order, from, to) {
            return false;
        }
        self.update_edges();
        true
    }

    /// The column the rows are sorted by, and how.
    pub fn sort(&self) -> Option<(usize, SortOrder)> {
        self.sort
    }

    /// Sorts by `col`, or by none.
    pub fn set_sort(&mut self, sort: Option<(usize, SortOrder)>) {
        self.sort = sort;
    }

    /// What a press on the header of `col` does: ascending, then descending, then none; a
    /// press on another column starts it ascending. Returns the new sort.
    pub fn toggle_sort(&mut self, col: usize) -> Option<(usize, SortOrder)> {
        self.sort = match self.sort {
            Some((c, SortOrder::Ascending)) if c == col => Some((col, SortOrder::Descending)),
            Some((c, SortOrder::Descending)) if c == col => None,
            _ => Some((col, SortOrder::Ascending)),
        };
        self.sort
    }

    /// The rows chosen, by id.
    pub fn selection(&self) -> &Selection<u64> {
        &self.selection
    }

    /// Changes the choice (a delete takes a row out of it).
    pub fn selection_mut(&mut self) -> &mut Selection<u64> {
        self.revision += 1;
        &mut self.selection
    }

    /// The row the keys are on.
    pub fn active(&self) -> Option<u64> {
        self.active.map(|(_, id)| id)
    }

    /// The column the keys are on, for a table whose cells are walked (see [`Table::editor`]).
    pub fn active_column(&self) -> usize {
        self.active_col.min(self.widths.len().saturating_sub(1))
    }

    /// The cell being edited: its row's id and its column.
    pub fn editing(&self) -> Option<(u64, usize)> {
        self.editing
    }

    /// Puts the cell into editing. The app does it to start an edit its own way; F2 and a double
    /// press do it for the table.
    pub fn begin_edit(&mut self, row: u64, col: usize) {
        self.editing = Some((row, col));
    }

    /// Ends the edit, whether it was kept or not. The app calls it when the person has
    /// answered (and gives the focus back to the table).
    pub fn end_edit(&mut self) -> Option<(u64, usize)> {
        self.editing.take()
    }

    /// Whether a column's edge is held.
    pub fn is_resizing(&self) -> bool {
        self.grab.is_some()
    }

    /// The model keeps the row it was on when the rows change under it; the app calls this
    /// when it deletes the row, so the keys do not stay on what is not there.
    pub fn forget_row(&mut self, id: u64) {
        if self.active() == Some(id) {
            self.active = None;
        }
        self.selection.forget(&id);
        self.revision += 1;
    }

    /// Whether column `col` is shown.
    pub fn is_visible(&self, col: usize) -> bool {
        self.order.contains(&col)
    }

    /// How many columns are shown.
    pub fn visible(&self) -> usize {
        self.order.len()
    }

    /// Shows or hides column `col`. A hidden column goes back to the place it had when it is
    /// shown again; the last column shown cannot be hidden. False when nothing changed.
    pub fn set_visible(&mut self, col: usize, on: bool) -> bool {
        if col >= self.widths.len() || self.is_visible(col) == on {
            return false;
        }
        if on {
            let Some(i) = self.hidden.iter().position(|&(c, _)| c == col) else {
                return false;
            };
            let (_, place) = self.hidden.remove(i);
            self.order.insert(place.min(self.order.len()), col);
        } else {
            if self.order.len() == 1 {
                return false;
            }
            let place = self.order.iter().position(|&c| c == col).unwrap_or(0);
            self.order.remove(place);
            self.hidden.push((col, place));
            if self.active_col == col {
                self.active_col = self.order[place.min(self.order.len() - 1)];
            }
            if self.editing.is_some_and(|(_, c)| c == col) {
                self.editing = None;
            }
        }
        self.update_edges();
        true
    }

    /// What the search field holds.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Sets what the search field holds and goes back to the first page. False when nothing
    /// changed.
    pub fn set_query(&mut self, query: impl Into<String>) -> bool {
        let query = query.into();
        if query == self.query {
            return false;
        }
        self.query = query;
        self.page = 1;
        true
    }

    /// The page shown, from 1. The table keeps it within the pages there are.
    pub fn page(&self) -> usize {
        self.page
    }

    /// Shows page `page` (from 1).
    pub fn set_page(&mut self, page: usize) {
        self.page = page.max(1);
    }

    /// Whether the column menu is open.
    pub fn columns_menu_open(&self) -> bool {
        self.columns_open
    }

    /// Opens or closes the column menu.
    pub fn set_columns_menu(&mut self, open: bool) {
        self.columns_open = open;
    }

    fn resize(&mut self, col: usize, phase: DragPhase, at: f32) {
        match phase {
            DragPhase::Start => self.grab = Some((col, at)),
            DragPhase::Move => {
                if let Some((c, grab)) = self.grab {
                    // The edge is where the column ends, so how far the pointer is from where it
                    // took hold is how far the edge is to move.
                    self.set_width(c, self.widths[c] + at - grab);
                }
            }
            DragPhase::End => self.grab = None,
        }
    }

    fn activate_row(&mut self, rows: &Rows, pos: usize) {
        self.active = Some((pos, (rows.id)(pos)));
    }

    /// The key or the press `how` takes the keys to row `pos`.
    fn pick(&mut self, rows: &Rows, pos: usize, how: Pick) {
        if pos >= rows.count {
            return;
        }
        let id = (rows.id)(pos);
        let before = self.active;
        self.activate_row(rows, pos);
        match how {
            Pick::Move => return,
            Pick::Replace => self.selection.select_only(id),
            Pick::Toggle => self.selection.toggle(id),
            Pick::Extend => {
                let from = self
                    .selection
                    .anchor()
                    .and_then(|a| rows.find(*a, 0))
                    .or_else(|| before.and_then(|(h, a)| rows.find(a, h)))
                    .unwrap_or(pos);
                if self.selection.anchor().is_none() {
                    self.selection.set_anchor(Some((rows.id)(from)));
                }
                let (lo, hi) = (from.min(pos), from.max(pos));
                self.selection.set_range((lo..=hi).map(|p| (rows.id)(p)));
            }
        }
        self.revision += 1;
    }

    /// A press on row `pos` with these keys held.
    fn click(&mut self, rows: &Rows, pos: usize, mods: Mods) {
        let how = if mods.shift {
            Pick::Extend
        } else if mods.cmd || mods.ctrl {
            Pick::Toggle
        } else {
            Pick::Replace
        };
        self.pick(rows, pos, how);
    }
}

/// Orders `order`, the numbers of the rows as the table shows them, by the sort the model has:
/// `cmp(a, b, column)` compares rows `a` and `b` (numbers in the data) in a column. Rows that
/// compare equal stay in the order they have in the data, whichever way the sort goes and whatever
/// order the rows were in before, so sorting by another column and back gives the same rows. With
/// no sort the rows go back to the order of the data.
///
/// ```
/// use std::cmp::Ordering;
/// use weft::SortOrder;
/// use weft_kit::sort_rows;
///
/// let ages = [30, 25, 30, 41];
/// let mut order: Vec<usize> = (0..ages.len()).collect();
/// sort_rows(&mut order, Some((0, SortOrder::Descending)), |a, b, _| ages[a].cmp(&ages[b]));
/// assert_eq!(order, [3, 0, 2, 1]);
/// ```
pub fn sort_rows(
    order: &mut [usize],
    sort: Option<(usize, SortOrder)>,
    mut cmp: impl FnMut(usize, usize, usize) -> Ordering,
) {
    order.sort_unstable();
    let Some((col, how)) = sort else {
        return;
    };
    // `sort_by` keeps equal rows where they are, and they are in the order of the data.
    order.sort_by(|&a, &b| {
        let o = cmp(a, b, col);
        if how == SortOrder::Descending {
            o.reverse()
        } else {
            o
        }
    });
}

/// The rows of page `page` (from 1) of `count` rows, `size` to a page, and how many pages there
/// are (at least one). A page past the last shows the last.
///
/// ```
/// use weft_kit::page_rows;
///
/// assert_eq!(page_rows(25, 3, 10), (20..25, 3));
/// assert_eq!(page_rows(25, 9, 10), (20..25, 3));
/// assert_eq!(page_rows(0, 1, 10), (0..0, 1));
/// ```
pub fn page_rows(count: usize, page: usize, size: usize) -> (Range<usize>, usize) {
    let size = size.max(1);
    let pages = count.div_ceil(size).max(1);
    let start = (page.clamp(1, pages) - 1) * size;
    (start..(start + size).min(count), pages)
}

/// Which row of the app's a row of the grid is, when search or pages show some of them.
#[derive(Clone)]
enum RowMap {
    /// A page of the rows: the first is this one.
    Shift(usize),
    /// The rows the filter kept, on this page.
    Pick(Rc<[usize]>),
}

impl RowMap {
    fn at(&self, i: usize) -> usize {
        match self {
            RowMap::Shift(start) => start + i,
            RowMap::Pick(rows) => rows[i],
        }
    }
}

/// The search field, the column menu and the pages around the grid, and what the model said of
/// them when the view ran.
#[derive(Default)]
struct Chrome {
    query: String,
    page: usize,
    /// The columns the model hides.
    hidden: Vec<usize>,
    menu_open: bool,
    /// The rows the filter kept for the query, in the order the app shows.
    kept: Option<Vec<usize>>,
    search: Option<(String, String)>,
    page_size: Option<usize>,
    page_labels: Option<(String, String)>,
    column_menu: Option<String>,
    empty: Option<String>,
}

/// What the person did to a cell being edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableEdit {
    /// An edit began (F2, Enter on Apple systems, a double press): `row` is the row's id.
    Begin {
        /// Identifier of the row being edited.
        row: u64,
        /// Column index in the original column slice.
        column: usize,
    },
    /// Escape: the edit is dropped. The table has ended it and put the focus back.
    Cancel {
        /// Identifier of the row whose edit was cancelled.
        row: u64,
        /// Column index in the original column slice.
        column: usize,
    },
}

/// The cell an editor is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellEdit {
    /// Display row index in the current table order.
    pub row: usize,
    /// Stable identifier of the row being edited.
    pub id: u64,
    /// The column, as its place in the slice of columns.
    pub column: usize,
}

type CellFn<S> = Rc<dyn Fn(&S, &Cx, usize, usize) -> El<S>>;
type EditorFn<S> = Rc<dyn Fn(&S, &Cx, CellEdit) -> El<S>>;

/// What the closures that build a row share.
struct Shared<S> {
    key: String,
    rows: Rows,
    columns: Vec<Column>,
    row_h: f32,
    cell: CellFn<S>,
    editor: Option<EditorFn<S>>,
    get: fn(&S) -> &TableModel,
    get_mut: fn(&mut S) -> &mut TableModel,
    on_sort: Option<Handler<S, (usize, Option<SortOrder>)>>,
    on_select: Option<crate::look::Action<S>>,
    on_activate: Option<Handler<S, u64>>,
    on_edit: Option<Handler<S, TableEdit>>,
    resize_label: Option<String>,
    style: TableStyle,
    page: usize,
    viewport: (f32, f32),
    /// Whether the focus is on the table itself, not on something in it.
    focused: bool,
}

impl<S: 'static> Shared<S> {
    fn row_key(&self, id: u64) -> String {
        format!("{}:r{id}", self.key)
    }

    fn header_key(&self, col: usize) -> String {
        format!("{}:h:{}", self.key, self.columns[col].id)
    }

    fn column_slots(
        &self,
        m: &TableModel,
        retain: Option<usize>,
    ) -> impl Iterator<Item = (usize, usize)> + use<S> {
        let (offset, width) = self.viewport;
        let total = *m.edges.last().unwrap();
        let offset = offset.min((total - width).max(0.0));
        let n = m.order.len();
        let start = m.edges[1..]
            .partition_point(|&x| x <= offset)
            .saturating_sub(1);
        let end = (m.edges[..n].partition_point(|&x| x < offset + width) + 1).min(n);
        let extra = retain.and_then(|col| m.order.iter().position(|&i| i == col));
        extra
            .filter(|&d| d < start)
            .into_iter()
            .chain(start..end)
            .chain(extra.filter(|&d| d >= end))
            .scan(0, |prev, d| {
                let gap_from = *prev;
                *prev = d + 1;
                Some((d, gap_from))
            })
    }

    fn spacer(line: El<S>, width: f32) -> El<S> {
        if width > 0.0 {
            line.child(el().w(width).shrink(0.0).a11y_hidden(true))
        } else {
            line
        }
    }

    fn edit_key(&self) -> String {
        format!("{}:edit", self.key)
    }

    /// The column the keys are on, or the first that can be edited.
    fn editable_column(&self, m: &TableModel) -> Option<usize> {
        let c = m.active_column();
        if self.columns.get(c).is_some_and(|c| c.editable) {
            Some(c)
        } else {
            self.columns.iter().position(|c| c.editable)
        }
    }

    fn selection_changed(&self, s: &mut S, a: &mut Act, before: u64) {
        if (self.get)(s).revision != before
            && let Some(h) = &self.on_select
        {
            h(s, a);
        }
    }

    /// Begins an edit of the cell in column `col` of the row with this id.
    fn begin_edit(&self, s: &mut S, a: &mut Act, id: u64, col: usize) {
        if self.editor.is_none() {
            return;
        }
        let m = (self.get_mut)(s);
        m.begin_edit(id, col);
        if let Some(h) = &self.on_edit {
            h(
                s,
                a,
                TableEdit::Begin {
                    row: id,
                    column: col,
                },
            );
        }
        a.focus(self.edit_key());
        a.scroll_into_view(self.header_key(col));
    }

    fn scroll_to(&self, a: &mut Act, pos: usize) {
        // The header is the list's first row.
        a.scroll_to_row(self.key.as_str(), pos + 1, Align::Stretch);
    }

    /// A key on the table. True when it was one the table has a use for.
    fn key(&self, s: &mut S, a: &mut Act, ev: &KeyEvent) -> bool {
        let m = ev.mods;
        let rows = &self.rows;
        if (self.get)(s).editing.is_some() {
            // The editor has the keys; Escape that it did not take ends the edit.
            if ev.key == "Escape" && !m.shift && !m.cmd && !m.alt && !m.ctrl {
                let model = (self.get_mut)(s);
                if let Some((row, column)) = model.end_edit() {
                    if let Some(h) = &self.on_edit {
                        h(s, a, TableEdit::Cancel { row, column });
                    }
                    a.focus(self.key.as_str());
                    return true;
                }
            }
            return false;
        }
        if rows.count == 0 {
            return false;
        }
        let apple = a.apple_keys();
        let before = (self.get)(s).revision;
        let last = rows.count - 1;
        let model = (self.get)(s);
        let at = model.active.and_then(|(hint, id)| rows.find(id, hint));
        let multi = model.selection.is_multi();
        // Moving with the shortcut key held moves the keys and chooses nothing (Windows, Linux);
        // Shift grows the choice from the anchor.
        let how = if m.shift && multi {
            Pick::Extend
        } else if m.cmd && !apple {
            Pick::Move
        } else {
            Pick::Replace
        };
        let target = match ev.key.as_str() {
            "ArrowDown" if m.cmd && apple => Some(last),
            "ArrowUp" if m.cmd && apple => Some(0),
            "ArrowDown" => Some(at.map_or(0, |p| (p + 1).min(last))),
            "ArrowUp" => Some(at.map_or(0, |p| p.saturating_sub(1))),
            "PageDown" => Some(at.map_or(0, |p| (p + self.page).min(last))),
            "PageUp" => Some(at.map_or(0, |p| p.saturating_sub(self.page))),
            "Home" => Some(0),
            "End" => Some(last),
            _ => None,
        };
        if let Some(to) = target {
            if m.alt {
                return false;
            }
            (self.get_mut)(s).pick(rows, to, how);
            self.scroll_to(a, to);
            self.selection_changed(s, a, before);
            return true;
        }
        match ev.key.as_str() {
            "ArrowLeft" | "ArrowRight" if self.editor.is_some() && !m.alt && !m.cmd => {
                let forward = (ev.key == "ArrowRight") != a.rtl();
                let model = (self.get_mut)(s);
                if model.order.is_empty() {
                    return false;
                }
                let place = model
                    .order
                    .iter()
                    .position(|&c| c == model.active_col)
                    .unwrap_or(0);
                let to = if forward {
                    (place + 1).min(model.order.len().saturating_sub(1))
                } else {
                    place.saturating_sub(1)
                };
                model.active_col = model.order[to];
                if model.active.is_none() {
                    model.pick(rows, 0, Pick::Move);
                }
                a.scroll_into_view(self.header_key(model.active_col));
                true
            }
            // A header or a control in a cell has these keys for itself.
            "Space" | " " if !m.alt && self.focused => {
                let Some(p) = at else {
                    return false;
                };
                let how = if m.cmd {
                    Pick::Toggle
                } else if m.shift {
                    Pick::Extend
                } else {
                    Pick::Replace
                };
                (self.get_mut)(s).pick(rows, p, how);
                self.selection_changed(s, a, before);
                true
            }
            "a" | "A" if m.cmd && !m.alt && !m.shift => {
                let model = (self.get_mut)(s);
                if !model.selection.is_multi() {
                    return false;
                }
                model
                    .selection
                    .select_all((0..rows.count).map(|p| (rows.id)(p)));
                model.revision += 1;
                self.selection_changed(s, a, before);
                true
            }
            "F2" if self.focused => {
                let Some(p) = at else {
                    return false;
                };
                match self.editable_column((self.get)(s)) {
                    Some(c) => {
                        self.begin_edit(s, a, (rows.id)(p), c);
                        true
                    }
                    None => false,
                }
            }
            "Enter" if self.focused && !m.shift && !m.alt && !m.cmd => {
                let Some(p) = at else {
                    return false;
                };
                let id = (rows.id)(p);
                // Enter renames on Apple systems, where it is the way to; elsewhere it opens.
                if apple && let Some(c) = self.editable_column((self.get)(s)) {
                    self.begin_edit(s, a, id, c);
                    return true;
                }
                match &self.on_activate {
                    Some(h) => {
                        h(s, a, id);
                        true
                    }
                    None => false,
                }
            }
            _ => false,
        }
    }

    fn header(&self, cx: &Cx, m: &TableModel) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str();
        let cols = Reorder::new(format!("{key}:cols"), m.order.len(), {
            let get_mut = self.get_mut;
            move |s: &mut S, from, to| {
                get_mut(s).move_column(from, to);
            }
        })
        .horizontal();
        let look = self.style.look(t);
        let mut head = row()
            .key(format!("{key}:head"))
            .role(Role::Row)
            .w_full()
            .h(self.row_h)
            .min_w(*m.edges.last().unwrap())
            .fill(look.head)
            // The light of the heads stays in the head, that of the rows in the rows.
            .hover_group()
            .align(Align::Center);
        let keep = m
            .editing
            .map(|(_, c)| c)
            .or_else(|| self.editor.as_ref().map(|_| m.active_col));
        let mut end = 0;
        let last_col = m.order.len().saturating_sub(1);
        for (d, gap_from) in self.column_slots(m, keep) {
            head = Self::spacer(head, m.edges[d] - m.edges[gap_from]);
            end = d + 1;
            let ci = m.order[d];
            let column = &self.columns[ci];
            let width = m.widths[ci];
            let sorted = m.sort.filter(|(sc, _)| *sc == ci).map(|(_, o)| o);
            let mut label = row()
                .gap(t.spacing.s1)
                .align(Align::Center)
                .pad_xy(t.spacing.s3, 0.0)
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .child(
                    text(column.title.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if sorted.is_some() {
                            look.head_strong
                        } else {
                            look.head_ink
                        })
                        .max_lines(1)
                        .tooltip_when_cut()
                        .shrink(1.0),
                );
            if column.numeric {
                label = label.justify(weft::Justify::End);
            }
            if let Some(order) = sorted {
                label = label.child(
                    icon(if order == SortOrder::Ascending {
                        Builtin::ArrowUp
                    } else {
                        Builtin::ArrowDown
                    })
                    .size(12.0)
                    .color(look.head_strong)
                    .el()
                    .shrink(0.0),
                );
            }
            label = label
                .role(Role::ColumnHeader)
                .label(column.title.clone())
                .a11y_column_index(d)
                .animate(quick(t));
            if let Some(order) = sorted {
                label = label.sort_order(order);
            }
            if column.sortable {
                let (get_mut, on_sort) = (self.get_mut, self.on_sort.clone());
                label = label
                    .hover_fill(look.head_hover)
                    .cursor(Cursor::Pointer)
                    .on_press_with(move |s, a| {
                        let now = get_mut(s).toggle_sort(ci);
                        if let Some(h) = &on_sort {
                            h(s, a, (ci, now.map(|(_, o)| o)));
                        }
                    });
            }
            let item = cols
                .item(cx, d, format!("{key}:h:{}", column.id), label)
                .role(Role::ColumnHeader)
                .focus_ring(c.focus_ring);
            let mut cell = row()
                .key(format!("{key}:head-cell:{}", column.id))
                .w(width)
                .shrink(0.0)
                .h_full()
                .child(item);
            if column.resizable && d < last_col {
                cell = cell.child(self.resizer(cx, m, ci, column));
            } else if column.resizable {
                cell = cell.child(self.resizer_quiet(cx, m, ci, column));
            }
            if column.resizable {
                let (get_mut, rtl_step) = (self.get_mut, 16.0f32);
                cell = cell.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if !(m.alt && m.shift) || m.cmd || m.ctrl {
                        return false;
                    }
                    let grow = (ev.key == "ArrowRight") != a.rtl();
                    if ev.key != "ArrowLeft" && ev.key != "ArrowRight" {
                        return false;
                    }
                    let model = get_mut(s);
                    let to = model.width(ci) + if grow { rtl_step } else { -rtl_step };
                    model.set_width(ci, to);
                    true
                });
            }
            head = head.child(cell);
        }
        head = Self::spacer(head, m.edges[m.order.len()] - m.edges[end]);
        // The line under the header, which the rows pass under.
        head.child(
            el().absolute()
                .left(0.0)
                .right(0.0)
                .bottom(0.0)
                .h(1.0)
                .fill(look.head_line),
        )
    }

    /// The edge of a column's header, which is dragged to resize it.
    fn resizer(&self, cx: &Cx, m: &TableModel, ci: usize, column: &Column) -> El<S> {
        self.resizer_inner(cx, m, ci, column, true)
    }

    /// Resizer for the trailing column: keeps resize drag without a dangling right pipe.
    fn resizer_quiet(&self, cx: &Cx, m: &TableModel, ci: usize, column: &Column) -> El<S> {
        self.resizer_inner(cx, m, ci, column, false)
    }

    fn resizer_inner(
        &self,
        cx: &Cx,
        m: &TableModel,
        ci: usize,
        column: &Column,
        show_rule: bool,
    ) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let look = self.style.look(t);
        // A line between all the cells takes the place of the short one in the header.
        let show_rule = show_rule || look.columns;
        let ends = if look.columns { 0.0 } else { 8.0 };
        let name = match &self.resize_label {
            Some(w) => format!("{w} {}", column.title),
            None => column.title.clone(),
        };
        let (get_mut, min, max) = (self.get_mut, m.mins[ci], m.maxs[ci]);
        let held = m.grab.is_some_and(|(g, _)| g == ci);
        let mut handle = el()
            .key(format!("{}:h:{}:resize", self.key, column.id))
            .role(Role::Splitter)
            .label(name)
            .range(
                f64::from(m.widths[ci]),
                f64::from(min),
                f64::from(max),
                16.0,
            )
            .vertical(true)
            .w(7.0)
            .shrink(0.0)
            .h_full()
            .cursor(Cursor::ResizeX)
            .hover_fill(c.accent.with_alpha(0.12))
            .animate(quick(t));
        if show_rule || held {
            handle = handle.child(
                el().absolute()
                    .top(ends)
                    .bottom(ends)
                    .right(if look.columns { 0.0 } else { 3.0 })
                    .w(1.0)
                    .fill(if held {
                        look.head_strong
                    } else {
                        look.head_rule
                    }),
            );
        }
        handle
            .on_drag_with(move |s, _, ev| {
                let at = if ev.rtl { -ev.at.x } else { ev.at.x };
                get_mut(s).resize(ci, ev.phase, at);
            })
            .on_double_click_with(move |s, _| get_mut(s).reset_width(ci))
            .on_adjust_with(move |s, _, adjust| {
                let model = get_mut(s);
                let now = model.width(ci);
                model.set_width(
                    ci,
                    match adjust {
                        Adjust::Increment => now + 16.0,
                        Adjust::Decrement => now - 16.0,
                        Adjust::Set(v) => v as f32,
                    },
                );
            })
    }

    /// A ring inside a box, which marks where the keys are.
    fn ring(c: Color, radius: f32) -> El<S> {
        el().absolute()
            .left(0.0)
            .right(0.0)
            .top(0.0)
            .bottom(0.0)
            .border(2.0, c)
            .radius(radius)
    }

    /// The row at place `pos` of the data, as the table shows it.
    fn body_row(self: &Rc<Self>, s: &S, cx: &Cx, pos: usize) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let m = (self.get)(s);
        let id = (self.rows.id)(pos);
        let chosen = m.selection.contains(&id);
        let on = m.active.is_some_and(|(_, a)| a == id);
        let editing = m.editing.filter(|(r, _)| *r == id);
        let cells = self.editor.is_some();
        let look = self.style.look(t);
        let apart = look.apart;
        let mut line = row()
            .key(self.row_key(id))
            .role(Role::Row)
            .w_full()
            .h(self.row_h - apart)
            .min_w(*m.edges.last().unwrap())
            .align(Align::Center)
            .selected(chosen)
            // Known by its id, it glides to where a sort puts it; its light follows the keys
            // on the same quick spring.
            .animate(snappy(t))
            .hover_fill(if chosen { hover_selected(t) } else { hover(t) });
        if apart > 0.0 {
            // Each row a card of its own. Its fill says it is chosen, as in every other style.
            line = line
                // The room between two cards, above each, so the first clears the header. It is
                // the row's own margin: a box round the row would take the row's place in the
                // list, and a tool would be told of a row with no number and no name.
                .margin_edges(weft::Edges {
                    top: apart,
                    ..weft::Edges::default()
                })
                .radius(t.radii.medium)
                .border(1.0, c.line)
                .fill(c.raised)
                .clip();
        } else if let Some(stripe) = look.stripe.filter(|_| pos % 2 == 1) {
            line = line.fill(stripe);
        }
        if chosen {
            line = line.fill(selected_fill(t));
        }
        let keep = editing
            .map(|(_, c)| c)
            .or_else(|| (cells && on).then(|| m.active_column()));
        let mut end = 0;
        for (d, gap_from) in self.column_slots(m, keep) {
            line = Self::spacer(line, m.edges[d] - m.edges[gap_from]);
            end = d + 1;
            let ci = m.order[d];
            let column = &self.columns[ci];
            let mut inner = match (&self.editor, editing) {
                (Some(editor), Some((_, ec))) if ec == ci => editor(
                    s,
                    cx,
                    CellEdit {
                        row: pos,
                        id,
                        column: ci,
                    },
                )
                .key(self.edit_key()),
                _ => (self.cell)(s, cx, pos, ci),
            };
            inner = inner.min_w(0.0);
            let mut cell = row()
                .key(format!("{}:r{id}:cell:{}", self.key, column.id))
                .role(Role::Cell)
                .a11y_column_index(d)
                .w(m.widths[ci])
                .shrink(0.0)
                .h_full()
                .pad_xy(t.spacing.s3, 0.0)
                .align(Align::Center)
                .clip()
                .child(inner);
            if column.numeric {
                cell = cell.justify(weft::Justify::End);
            }
            if look.columns && d + 1 < m.order.len() {
                cell = cell.child(
                    el().absolute()
                        .top(0.0)
                        .bottom(0.0)
                        .right(0.0)
                        .w(1.0)
                        .fill(c.line),
                );
            }
            if cells
                && on
                && ci == m.active_column()
                && editing.is_none()
                && cx.is_focused(&self.key)
            {
                cell = cell.child(Self::ring(c.line_strong, 0.0));
            }
            line = line.child(cell);
        }
        line = Self::spacer(line, m.edges[m.order.len()] - m.edges[end]);
        if let Some(rule) = look.row_line {
            line = line.child(
                el().absolute()
                    .left(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .h(1.0)
                    .fill(rule),
            );
        }
        let this = Rc::clone(self);
        let double = Rc::clone(self);
        line.on_press_with(move |s, a| {
            let before = (this.get)(s).revision;
            let mods = a.mods();
            // A cell being edited keeps the focus; any other press brings it to the table.
            if (this.get)(s).editing.is_none() {
                a.focus(this.key.as_str());
            }
            (this.get_mut)(s).click(&this.rows, pos, mods);
            this.selection_changed(s, a, before);
        })
        .on_double_click_with(move |s, a| {
            let this = &double;
            if (this.get)(s).editing.is_some() {
                return;
            }
            // The second press of a double click chose the row already.
            match this.editable_column((this.get)(s)) {
                Some(c) if this.editor.is_some() => this.begin_edit(s, a, id, c),
                _ => {
                    if let Some(h) = &this.on_activate {
                        h(s, a, id);
                    }
                }
            }
        })
    }
}

/// How a [`Table`] is drawn: its frame, its header and what sets its rows apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TableStyle {
    /// A quiet header and a hairline under every row (default).
    #[default]
    Lines,
    /// Every second row a shade deeper, and no lines between them.
    Striped,
    /// A line round every cell, as in a spreadsheet.
    Grid,
    /// No frame and no fills: one line under the header, for a table inside a card.
    Plain,
    /// Each row a card of its own, with room between them.
    Cards,
    /// The header in a tint of the accent.
    Tinted,
    /// The header filled with the accent, the rows striped with a breath of it.
    Accent,
    /// The header in the ink of the text, the strongest of all.
    Contrast,
}

impl TableStyle {
    /// Every style, in the order they are listed.
    pub const ALL: [TableStyle; 8] = [
        TableStyle::Lines,
        TableStyle::Striped,
        TableStyle::Grid,
        TableStyle::Plain,
        TableStyle::Cards,
        TableStyle::Tinted,
        TableStyle::Accent,
        TableStyle::Contrast,
    ];

    pub(crate) fn look(self, t: &Theme) -> TableLook {
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let mut look = TableLook {
            framed: true,
            head: c.sunken,
            head_ink: c.text_muted,
            head_strong: c.text_strong,
            head_hover: if dark {
                c.overlay
            } else {
                c.line.with_alpha(0.55)
            },
            head_line: c.line,
            head_rule: c.line,
            row_line: Some(c.line.with_alpha(0.65)),
            stripe: None,
            columns: false,
            apart: 0.0,
        };
        // A header on a strong fill: its words, its lines and its light are all of one ink.
        let on_fill = |look: &mut TableLook, fill: Color, ink: Color| {
            look.head = fill;
            look.head_ink = ink;
            look.head_strong = ink;
            look.head_hover = ink.with_alpha(0.14);
            look.head_line = fill;
            look.head_rule = ink.with_alpha(0.3);
        };
        match self {
            TableStyle::Lines => {}
            TableStyle::Striped => {
                look.row_line = None;
                look.stripe = Some(c.text_strong.with_alpha(if dark { 0.045 } else { 0.035 }));
            }
            TableStyle::Grid => {
                look.columns = true;
                look.row_line = Some(c.line);
            }
            TableStyle::Plain => {
                look.framed = false;
                look.head = c.raised;
                look.head_line = c.line_strong;
                look.head_hover = crate::look::hover(t);
            }
            TableStyle::Cards => {
                look.framed = false;
                look.head = c.raised;
                look.head_line = Color::TRANSPARENT;
                look.head_hover = crate::look::hover(t);
                look.row_line = None;
                look.apart = 6.0;
            }
            TableStyle::Tinted => {
                let ink = tone_ink(t, Tone::Accent);
                // Solid, as the rows pass under it.
                look.head = c.raised.mix(c.accent, if dark { 0.20 } else { 0.10 });
                look.head_ink = ink;
                look.head_strong = ink;
                look.head_hover = c.accent.with_alpha(0.12);
                look.head_line = c.accent.with_alpha(0.35);
                look.head_rule = c.accent.with_alpha(0.3);
            }
            TableStyle::Accent => {
                on_fill(&mut look, c.accent, c.on_accent);
                look.row_line = None;
                look.stripe = Some(c.accent.with_alpha(if dark { 0.09 } else { 0.05 }));
            }
            TableStyle::Contrast => on_fill(&mut look, c.text_strong, c.raised),
        }
        look
    }
}

/// The colours and lines a [`TableStyle`] comes to in a theme.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TableLook {
    pub(crate) framed: bool,
    pub(crate) head: Color,
    pub(crate) head_ink: Color,
    pub(crate) head_strong: Color,
    pub(crate) head_hover: Color,
    pub(crate) head_line: Color,
    pub(crate) head_rule: Color,
    pub(crate) row_line: Option<Color>,
    pub(crate) stripe: Option<Color>,
    /// A line between the cells of a row.
    pub(crate) columns: bool,
    /// The room between two rows, px of the row's height.
    pub(crate) apart: f32,
}

/// A table of rows and columns. The cells are the app's: `cell(state, cx, row, column)` makes
/// what row `row` (its place in the order the app shows) has in column `column` (its place in
/// the slice of [`Column`]s), and is asked only for rows and columns near the viewport.
///
/// The table is one element that takes the focus. The arrow keys, Page Up and Page Down, Home and
/// End move the row the keys are on and choose it (Shift grows the choice from where it began;
/// the shortcut key with the arrows or Home and End moves without choosing, and on Apple systems
/// Command with Up and Down goes to the first or the last row); Space chooses the row, with the
/// shortcut key it adds or removes it; the shortcut key with A chooses all (a multiple choice).
/// Enter opens the row (`on_activate`) and F2 edits the cell (on Apple systems Enter does). A
/// press chooses a row, with Shift the range from the last one, with the shortcut key one more;
/// a double press opens the row, or edits the cell when there is an editor.
///
/// For tools it is a grid with a row for the header and one for each row of data, however many are
/// built, and each cell knows its column.
pub struct Table<S> {
    key: Key,
    label: String,
    columns: Vec<Column>,
    rows: usize,
    row_id: Rc<dyn Fn(usize) -> u64>,
    cell: CellFn<S>,
    /// What the model said when the view ran: whether many rows can be chosen, and the row the
    /// keys are on.
    multi: bool,
    active: Option<u64>,
    /// How many columns the model shows.
    visible: usize,
    get: fn(&S) -> &TableModel,
    get_mut: fn(&mut S) -> &mut TableModel,
    row_h: Option<f32>,
    height: Option<f32>,
    editor: Option<EditorFn<S>>,
    on_sort: Option<Handler<S, (usize, Option<SortOrder>)>>,
    on_select: Option<crate::look::Action<S>>,
    on_activate: Option<Handler<S, u64>>,
    on_edit: Option<Handler<S, TableEdit>>,
    resize_label: Option<String>,
    style: TableStyle,
    chrome: Chrome,
}

impl<S: 'static> Table<S> {
    /// A table named `label` (for tools) of `rows` rows. `row_id(i)` is a number that stays with
    /// the row it belongs to when the rows are sorted: what the choice and the keys remember it
    /// by (the row's number in the data will do). `model` is the app's [`TableModel`] as it is now,
    /// and `get` and `get_mut` find it in the state.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        columns: &[Column],
        rows: usize,
        row_id: impl Fn(usize) -> u64 + 'static,
        cell: impl Fn(&S, &Cx, usize, usize) -> El<S> + 'static,
        model: &TableModel,
        get: fn(&S) -> &TableModel,
        get_mut: fn(&mut S) -> &mut TableModel,
    ) -> Table<S> {
        Table {
            key: key.into(),
            label: label.into(),
            columns: columns.to_vec(),
            rows,
            row_id: Rc::new(row_id),
            cell: Rc::new(cell),
            multi: model.selection.is_multi(),
            active: model.active(),
            visible: model.visible(),
            get,
            get_mut,
            row_h: None,
            height: None,
            editor: None,
            on_sort: None,
            on_select: None,
            on_activate: None,
            on_edit: None,
            resize_label: None,
            style: TableStyle::default(),
            chrome: Chrome {
                query: model.query.clone(),
                page: model.page,
                hidden: model.hidden.iter().map(|&(c, _)| c).collect(),
                menu_open: model.columns_open,
                ..Chrome::default()
            },
        }
    }

    /// The height of a row and of the header, px (the theme's body line and a little air by
    /// default). Rows are all this tall, which is what lets the table know the length of the
    /// whole without building it.
    pub fn row_height(mut self, px: f32) -> Self {
        self.row_h = Some(px.max(16.0));
        self
    }

    /// How the table is drawn ([`TableStyle::Lines`] by default).
    pub fn style(mut self, style: TableStyle) -> Self {
        self.style = style;
        self
    }

    /// The height of the table, px. Without it the table takes the room it is given; the keys
    /// move a page by what the window holds.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px);
        self
    }

    /// Edits in place: while a cell is being edited (the model says which) this makes what is
    /// shown in it, a field usually, which the table gives the focus. The table ends an edit that
    /// Escape cancels; the app ends one it has the answer to with
    /// [`TableModel::end_edit`] and gives the focus back (`Act::focus` with the table's key).
    /// The arrow keys then also walk the cells.
    pub fn editor(mut self, editor: impl Fn(&S, &Cx, CellEdit) -> El<S> + 'static) -> Self {
        self.editor = Some(Rc::new(editor));
        self
    }

    /// Runs after the sort changed, with the column and how it is now sorted (`None`: not). The
    /// app orders its rows (see [`sort_rows`]).
    pub fn on_sort(
        mut self,
        f: impl Fn(&mut S, &mut Act, usize, Option<SortOrder>) + 'static,
    ) -> Self {
        self.on_sort = Some(Rc::new(move |s, a, (c, o)| f(s, a, c, o)));
        self
    }

    /// Runs after the choice changed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Runs with the id of a row that Enter or a double press opens.
    pub fn on_activate(mut self, f: impl Fn(&mut S, &mut Act, u64) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    /// Runs when an edit begins and when Escape drops it.
    pub fn on_edit(mut self, f: impl Fn(&mut S, &mut Act, TableEdit) + 'static) -> Self {
        self.on_edit = Some(Rc::new(f));
        self
    }

    /// The word before a column's title in the name of its edge for tools ("Resize Name").
    pub fn resize_label(mut self, word: impl Into<String>) -> Self {
        self.resize_label = Some(word.into());
        self
    }

    /// Answers the search: `keep(query)` gives the rows to show for what the field holds, as
    /// places in the order the app shows (what `cell` and `row_id` are asked with), in the
    /// order to show them. It is asked here, while the view runs, and not at all while the
    /// query is empty, when every row shows.
    pub fn filter(mut self, keep: impl FnOnce(&str) -> Vec<usize>) -> Self {
        if !self.chrome.query.is_empty() {
            let mut kept = keep(&self.chrome.query);
            kept.retain(|&r| r < self.rows);
            self.chrome.kept = Some(kept);
        }
        self
    }

    /// A search field above the table, keyed `{key}:search`, named `label` for tools. What it
    /// holds is the model's query ([`TableModel::query`]); [`Table::filter`] answers it.
    pub fn search(mut self, label: impl Into<String>, placeholder: impl Into<String>) -> Self {
        self.chrome.search = Some((label.into(), placeholder.into()));
        self
    }

    /// Shows `size` rows at a time, with a [`Pagination`] under the table keyed `{key}:pages`.
    /// The page is the model's ([`TableModel::page`]).
    pub fn paginate(mut self, size: usize) -> Self {
        self.chrome.page_size = Some(size.max(1));
        self
    }

    /// The words of the previous and next page buttons.
    pub fn page_labels(mut self, prev: impl Into<String>, next: impl Into<String>) -> Self {
        self.chrome.page_labels = Some((prev.into(), next.into()));
        self
    }

    /// A button above the table, keyed `{key}:columns`, that opens a menu with a check row for
    /// each column, to show or hide it (the last one shown cannot be hidden).
    pub fn column_menu(mut self, label: impl Into<String>) -> Self {
        self.chrome.column_menu = Some(label.into());
        self
    }

    /// What shows under the header when there are no rows to show (a search that finds none).
    pub fn empty_label(mut self, words: impl Into<String>) -> Self {
        self.chrome.empty = Some(words.into());
        self
    }

    /// Builds the data table element.
    pub fn build(mut self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let row_h = self
            .row_h
            .unwrap_or_else(|| (t.text.md.line + t.spacing.s2 * 2.0).round());
        let page = {
            let room = self.height.unwrap_or(cx.size().1 * 0.6);
            ((room / row_h) as usize).saturating_sub(1).max(1)
        };
        let key = self.key.as_str().to_string();
        let ncols = self.visible;
        let chrome = std::mem::take(&mut self.chrome);
        let total = chrome.kept.as_ref().map_or(self.rows, Vec::len);
        let (span, pages) = match chrome.page_size {
            Some(size) => page_rows(total, chrome.page, size),
            None => (0..total, 1),
        };
        let rows = span.len();
        let map = match &chrome.kept {
            Some(kept) => Some(RowMap::Pick(kept[span].into())),
            None if span.start > 0 => Some(RowMap::Shift(span.start)),
            None => None,
        };
        if let Some(map) = map {
            let (id_map, ids) = (map.clone(), Rc::clone(&self.row_id));
            self.row_id = Rc::new(move |i| ids(id_map.at(i)));
            let cell = Rc::clone(&self.cell);
            self.cell = Rc::new(move |s, cx, i, c| cell(s, cx, map.at(i), c));
        }
        let bar = (chrome.search.is_some() || chrome.column_menu.is_some())
            .then(|| toolbar(cx, &key, &chrome, &self.columns, self.get_mut));
        let shared = Rc::new(Shared {
            key: key.clone(),
            focused: cx.is_focused(&key),
            rows: Rows {
                count: rows,
                id: Rc::clone(&self.row_id),
            },
            columns: self.columns,
            row_h,
            cell: self.cell,
            editor: self.editor,
            get: self.get,
            get_mut: self.get_mut,
            on_sort: self.on_sort,
            on_select: self.on_select,
            on_activate: self.on_activate,
            on_edit: self.on_edit,
            resize_label: self.resize_label,
            style: self.style,
            page,
            viewport: cx
                .horizontal_viewport(&key)
                .unwrap_or_else(|| (0.0, cx.size().0)),
        });
        let (rows_shared, key_shared) = (Rc::clone(&shared), Rc::clone(&shared));
        let ids = Rc::clone(&self.row_id);
        let head_key = format!("{key}:head");
        let key_of = key.clone();
        let look = self.style.look(t);
        let mut grid = list(
            key.clone(),
            rows + 1,
            move |i| {
                if i == 0 {
                    head_key.clone()
                } else {
                    format!("{key_of}:r{}", ids(i - 1))
                }
            },
            move |s: &S, cx: &Cx, i| {
                if i == 0 {
                    rows_shared.header(cx, (rows_shared.get)(s))
                } else {
                    rows_shared.body_row(s, cx, i - 1)
                }
            },
        )
        .role(Role::Grid)
        .hover_group()
        .label(self.label)
        .a11y_grid(rows + 1, ncols)
        .estimate(move |_| row_h)
        .sticky_header_rows(1, |_| 0)
        .w_full()
        .scroll()
        .focusable()
        .focus_ring(t.colors.focus_ring)
        .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| key_shared.key(s, a, ev));
        if look.framed {
            grid = grid
                .fill(t.colors.raised)
                .border(1.0, t.colors.line)
                .radius(t.radii.medium);
        }
        if self.multi {
            grid = grid.multiselectable();
        }
        if let Some(id) = self.active {
            grid = grid.active_descendant(format!("{key}:r{id}"));
        }
        if let Some(h) = self.height {
            grid = grid.h(h);
        }
        let chromed = chrome.search.is_some()
            || chrome.column_menu.is_some()
            || chrome.page_size.is_some()
            || (rows == 0 && chrome.empty.is_some());
        if !chromed {
            return grid;
        }
        let mut frame = col().w_full().gap(t.spacing.s2);
        if let Some(bar) = bar {
            frame = frame.child(bar);
        }
        frame = frame.child(grid);
        if rows == 0
            && let Some(words) = chrome.empty
        {
            frame = frame.child(
                text(words)
                    .key(format!("{key}:empty"))
                    .role(Role::Status)
                    .w_full()
                    .align(Align::Center)
                    .pad_xy(t.spacing.s3, t.spacing.s4)
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_muted),
            );
        }
        if chrome.page_size.is_some() {
            let get_mut = self.get_mut;
            let mut pager = Pagination::new(format!("{key}:pages"), chrome.page, pages)
                .on_change(move |s, _, p| get_mut(s).set_page(p));
            if let Some((prev, next)) = chrome.page_labels {
                pager = pager.labels(prev, next);
            }
            frame = frame.child(
                row()
                    .w_full()
                    .justify(weft::Justify::End)
                    .child(pager.build(cx)),
            );
        }
        frame
    }
}

/// The row above a table: its search field and its column menu.
fn toolbar<S: 'static>(
    cx: &Cx,
    key: &str,
    chrome: &Chrome,
    columns: &[Column],
    get_mut: fn(&mut S) -> &mut TableModel,
) -> El<S> {
    let t = cx.theme();
    let mut bar = row().w_full().gap(t.spacing.s2).align(Align::Center);
    if let Some((label, placeholder)) = &chrome.search {
        let field = SearchBar::new(format!("{key}:search"), label.clone(), chrome.query.clone())
            .placeholder(placeholder.clone())
            .on_change(move |s, _, q| {
                get_mut(s).set_query(q);
            })
            .on_clear(move |s, _| {
                get_mut(s).set_query("");
            });
        bar = bar.child(field.build(cx).grow(1.0));
    } else {
        bar = bar.child(el().grow(1.0));
    }
    let Some(label) = &chrome.column_menu else {
        return bar;
    };
    let button_key = format!("{key}:columns");
    let open = chrome.menu_open;
    let mut button = Button::new(button_key.as_str(), label.clone())
        .icon(Builtin::ChevronDown)
        .variant(ButtonVariant::Secondary)
        .size(ButtonSize::Medium)
        .on_press(move |s, _| get_mut(s).set_columns_menu(!open))
        .build(cx)
        .has_popup(weft::Popup::Menu)
        .expanded(open);
    if open {
        let shown = columns.len() - chrome.hidden.len();
        let items = columns
            .iter()
            .enumerate()
            .map(|(c, column)| {
                let on = !chrome.hidden.contains(&c);
                MenuOption::new(column.title.clone())
                    .checked(on)
                    .disabled(on && shown == 1)
                    .on_press(move |s: &mut S, _| {
                        get_mut(s).set_visible(c, !on);
                    })
            })
            .collect();
        button = button.child(dropdown_menu(
            cx,
            &format!("{key}:columns:menu"),
            &button_key,
            items,
            Rc::new(move |s, _| get_mut(s).set_columns_menu(false)),
        ));
    }
    bar.child(button)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns() -> Vec<Column> {
        vec![
            Column::new("a", "A").width(100.0).range(60.0, 200.0),
            Column::new("b", "B"),
            Column::new("c", "C"),
        ]
    }

    #[test]
    fn a_width_stays_between_the_least_and_the_most() {
        let mut m = TableModel::new(&columns(), false);
        m.set_width(0, 10.0);
        assert_eq!(m.width(0), 60.0);
        m.set_width(0, 5000.0);
        assert_eq!(m.width(0), 200.0);
        m.resize(0, DragPhase::Start, 4.0);
        m.resize(0, DragPhase::Move, -400.0);
        assert_eq!(
            m.width(0),
            60.0,
            "a drag far to the left stops at the least"
        );
        m.resize(0, DragPhase::End, 0.0);
        m.reset_width(0);
        assert_eq!(m.width(0), 100.0);
    }

    #[test]
    fn a_sort_goes_ascending_then_descending_then_none() {
        let mut m = TableModel::new(&columns(), false);
        assert_eq!(m.toggle_sort(1), Some((1, SortOrder::Ascending)));
        assert_eq!(m.toggle_sort(1), Some((1, SortOrder::Descending)));
        assert_eq!(m.toggle_sort(1), None);
        m.toggle_sort(1);
        assert_eq!(m.toggle_sort(2), Some((2, SortOrder::Ascending)));
    }

    #[test]
    fn equal_rows_keep_the_order_of_the_data_whichever_way_the_sort_goes() {
        let key = [2, 1, 2, 1, 2];
        let mut order: Vec<usize> = (0..key.len()).collect();
        let by = |a: usize, b: usize, _| key[a].cmp(&key[b]);
        sort_rows(&mut order, Some((0, SortOrder::Ascending)), by);
        assert_eq!(order, [1, 3, 0, 2, 4]);
        sort_rows(&mut order, Some((0, SortOrder::Descending)), by);
        assert_eq!(order, [0, 2, 4, 1, 3], "ties are not turned round");
        sort_rows(&mut order, None, by);
        assert_eq!(order, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_hidden_column_comes_back_at_its_place_and_one_always_shows() {
        let mut m = TableModel::new(&columns(), false);
        assert!(m.set_visible(1, false));
        assert_eq!(m.order(), [0, 2]);
        assert!(!m.is_visible(1));
        assert!(m.set_visible(1, true));
        assert_eq!(m.order(), [0, 1, 2]);
        m.set_visible(0, false);
        m.set_visible(1, false);
        assert!(!m.set_visible(2, false), "the last column shown stays");
        assert_eq!(m.visible(), 1);
    }

    #[test]
    fn columns_move_by_place() {
        let mut m = TableModel::new(&columns(), false);
        assert!(m.move_column(0, 2));
        assert_eq!(m.order(), [1, 2, 0]);
        assert!(!m.move_column(1, 1));
    }
}
