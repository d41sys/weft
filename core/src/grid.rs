//! Grid: an element whose children fill rows of columns, the way a table's cells do.
//!
//! `el().grid([Track::Auto, Track::Fr(1.0)])` places its children left to right in
//! two columns and starts a row when a row is full. Each row is as tall as its tallest cell.
//! Columns are sized from what is in them, so a column of text is as wide as its text, and a
//! row of cells that wraps measures the wrapped text.

use taffy::style::{
    self as tf, GridTemplateComponent, MaxTrackSizingFunction, MinTrackSizingFunction,
};

use crate::el::{El, Props};

/// How wide a column of a grid is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    /// A width in px.
    Px(f32),
    /// A share of what is left after the other columns (and the gaps) have their width.
    Fr(f32),
    /// As wide as the widest cell without a line break and, when the grid is too narrow for
    /// that, narrower down to its longest unbreakable word. Columns that cannot have all they
    /// want share what there is equally, each up to what it wants. When even the longest words
    /// do not fit, the grid is wider than its box (clip it or scroll it).
    Auto,
}

impl Track {
    fn function(self) -> GridTemplateComponent<String> {
        let (min, max) = match self {
            Track::Px(w) => (
                MinTrackSizingFunction::length(w),
                MaxTrackSizingFunction::length(w),
            ),
            Track::Fr(f) => (
                MinTrackSizingFunction::auto(),
                MaxTrackSizingFunction::fr(f),
            ),
            Track::Auto => (
                MinTrackSizingFunction::min_content(),
                MaxTrackSizingFunction::max_content(),
            ),
        };
        GridTemplateComponent::Single(tf::TrackSizingFunction { min, max })
    }
}

/// Makes `st` a grid when the element has columns.
pub(crate) fn style<S>(p: &Props<S>, st: &mut tf::Style) {
    let Some(columns) = &p.grid else { return };
    st.display = tf::Display::Grid;
    st.grid_template_columns = columns.iter().map(|t| t.function()).collect();
    st.grid_auto_rows = std::iter::once(tf::TrackSizingFunction {
        min: MinTrackSizingFunction::auto(),
        max: MaxTrackSizingFunction::auto(),
    })
    .collect();
}

impl<S> El<S> {
    /// Lays the children out in rows of these columns (see [`Track`]). `gap` is the space
    /// between rows and between columns. A cell stretches to its row and its column.
    #[track_caller]
    pub fn grid(mut self, columns: impl IntoIterator<Item = Track>) -> Self {
        self.p().grid = Some(columns.into_iter().collect());
        self
    }
}
