//! [`Grid`]: children in equal columns whose count changes per [`Breakpoint`] or fits the room
//! (`min_column_width`), or packed into masonry columns that keep each child's own height.

use weft::{Align, Cx, El, Key, Role, Track, col, el, row};

use crate::breakpoint::{Breakpoint, Layout, Responsive};
use crate::flex::Space;

/// How many columns at least `min` px wide, with `gap` px between them, fit in `width` px.
/// Never fewer than one: a column narrower than the minimum is better than one that spills out.
pub fn auto_fit_columns(width: f32, min: f32, gap: f32) -> usize {
    if !(width.is_finite() && min.is_finite() && min > 0.0) {
        return 1;
    }
    (((width + gap) / (min + gap.max(0.0))).floor() as usize).max(1)
}

/// The children of a masonry of `columns` columns: each child, in order, goes to the column
/// that is shortest so far (the first of those that tie), and the column grows by its
/// `heights` (and `gap`). Returns the children of each column, top first.
pub fn masonry_columns(heights: &[f32], columns: usize, gap: f32) -> Vec<Vec<usize>> {
    let n = columns.max(1);
    let mut out = vec![Vec::new(); n];
    let mut tall = vec![0.0_f32; n];
    for (i, &h) in heights.iter().enumerate() {
        let shortest = (0..n)
            .min_by(|&a, &b| tall[a].total_cmp(&tall[b]))
            .unwrap_or(0);
        if !out[shortest].is_empty() {
            tall[shortest] += gap;
        }
        tall[shortest] += if h.is_finite() { h.max(0.0) } else { 0.0 };
        out[shortest].push(i);
    }
    out
}

/// Children laid out in two directions (Once UI's `Grid`): equal columns, as many as
/// [`Grid::columns`] says at the window's [`Breakpoint`], or as many as fit at
/// [`Grid::min_column_width`]; a breakpoint's own column count wins over that at its width.
///
/// With [`Grid::masonry`] the children are packed into the columns one at a time, each into the
/// shortest so far, and keep their own heights. The grid cannot measure a child before it is
/// laid out, so give each child its height with [`Grid::sized_child`]; children without one
/// count as equally tall (they go round the columns in turn).
pub struct Grid<S> {
    key: Option<Key>,
    role: Option<Role>,
    label: Option<String>,
    columns: Responsive<usize>,
    min_column_width: Option<f32>,
    width_hint: Option<f32>,
    gap: Responsive<Space>,
    masonry: bool,
    children: Vec<(El<S>, Option<f32>)>,
}

impl<S: 'static> Default for Grid<S> {
    fn default() -> Self {
        Grid::new()
    }
}

impl<S: 'static> Grid<S> {
    /// An empty grid of one column with a gap of [`Space::S3`].
    pub fn new() -> Grid<S> {
        Grid {
            key: None,
            role: None,
            label: None,
            columns: Responsive::new(1),
            min_column_width: None,
            width_hint: None,
            gap: Responsive::new(Space::S3),
            masonry: false,
            children: Vec::new(),
        }
    }

    /// Sets the element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The role tools hear the grid as (a list, a group; nothing by default).
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// The name tools hear for the grid.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// How many equal columns there are at every width.
    pub fn columns(mut self, count: usize) -> Self {
        self.columns = self.columns.at(Breakpoint::Xl, count.max(1));
        self
    }

    /// How many columns there are at `band` and narrower, until a narrower band names its own
    /// (`.columns(3).columns_at(Breakpoint::M, 2).columns_at(Breakpoint::S, 1)`).
    pub fn columns_at(mut self, band: Breakpoint, count: usize) -> Self {
        self.columns = self.columns.at(band, count.max(1));
        self
    }

    /// As many columns as fit, each at least `px` wide; wins over [`Grid::columns`], but not
    /// over a [`Grid::columns_at`] at its band.
    pub fn min_column_width(mut self, px: f32) -> Self {
        self.min_column_width = Some(px.max(1.0));
        self
    }

    /// The width the grid has, in logical px, for the breakpoints and for fitting columns: the
    /// window's by default, which is right for a grid that spans the page. Give the width of the
    /// pane a grid is in when it is narrower.
    pub fn width_hint(mut self, px: f32) -> Self {
        self.width_hint = Some(px.max(0.0));
        self
    }

    /// The room between the columns and the rows.
    pub fn gap(mut self, space: impl Into<Responsive<Space>>) -> Self {
        self.gap = space.into();
        self
    }

    /// Packs the children into columns that each keep their children's own heights.
    pub fn masonry(mut self, on: bool) -> Self {
        self.masonry = on;
        self
    }

    /// Appends a child.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push((child, None));
        self
    }

    /// Appends children.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children
            .extend(children.into_iter().map(|c| (c, None)));
        self
    }

    /// Appends a child `height` px tall, which a masonry packs by.
    pub fn sized_child(mut self, child: El<S>, height: f32) -> Self {
        self.children.push((child, Some(height)));
        self
    }

    /// The number of columns the grid has at `width` px with a gap of `gap` px.
    pub fn column_count(&self, width: f32, gap: f32) -> usize {
        let band = Breakpoint::of(width);
        if let Some(n) = self.columns.named(band) {
            return n;
        }
        match self.min_column_width {
            Some(min) => auto_fit_columns(width, min, gap),
            None => self.columns.resolve(band),
        }
    }

    /// Builds the grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let width = Layout::of_hint(cx, self.width_hint).width();
        let gap = self.gap.at_width(width).px(t);
        let n = self.column_count(width, gap);
        let mut out = if self.masonry {
            let heights: Vec<f32> = self
                .children
                .iter()
                .map(|(_, h)| h.unwrap_or(1.0))
                .collect();
            let mut items: Vec<Option<El<S>>> =
                self.children.into_iter().map(|(c, _)| Some(c)).collect();
            let mut lanes = row().w_full().align(Align::Start).gap(gap);
            for lane in masonry_columns(&heights, n, gap) {
                let mut column = col().w(0.0).grow(1.0).min_w(0.0).gap(gap);
                for i in lane {
                    if let Some(c) = items[i].take() {
                        column = column.child(c);
                    }
                }
                lanes = lanes.child(column);
            }
            lanes
        } else {
            el().w_full()
                .grid(vec![Track::Fr(1.0); n])
                .gap(gap)
                .children(self.children.into_iter().map(|(c, _)| c))
        };
        if let Some(k) = self.key {
            out = out.key(k);
        }
        if let Some(role) = self.role {
            out = out.role(role);
        }
        if let Some(words) = self.label {
            out = out.label(words);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_columns_fit_as_the_minimum_allows_and_never_none() {
        assert_eq!(auto_fit_columns(1000.0, 200.0, 0.0), 5);
        assert_eq!(auto_fit_columns(1000.0, 200.0, 12.0), 4);
        assert_eq!(auto_fit_columns(100.0, 200.0, 12.0), 1);
        assert_eq!(auto_fit_columns(f32::NAN, 200.0, 12.0), 1);
    }

    #[test]
    fn masonry_puts_each_child_in_the_shortest_column() {
        let lanes = masonry_columns(&[100.0, 40.0, 40.0, 40.0, 10.0], 2, 0.0);
        assert_eq!(lanes, vec![vec![0, 4], vec![1, 2, 3]]);
    }

    #[test]
    fn a_breakpoint_count_wins_over_fitting_at_its_width() {
        let g = Grid::<()>::new()
            .columns(4)
            .min_column_width(100.0)
            .columns_at(Breakpoint::S, 1);
        assert_eq!(g.column_count(1400.0, 0.0), 14, "fits by the minimum");
        assert_eq!(g.column_count(700.0, 0.0), 1, "s names its own");
        let g = Grid::<()>::new().columns(3).columns_at(Breakpoint::M, 2);
        assert_eq!(g.column_count(1300.0, 0.0), 3);
        assert_eq!(g.column_count(900.0, 0.0), 2);
        assert_eq!(g.column_count(400.0, 0.0), 2, "m cascades down");
    }
}
