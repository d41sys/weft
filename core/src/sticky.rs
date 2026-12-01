//! Elements that stay at the top of the scroll view they are in: the header of a table or a
//! list, while its rows go by under it.

use crate::el::El;

impl<S> El<S> {
    /// The element stays at the top of the scroll view around it, once the scrolling would take
    /// it out at the top, for as long as the element that holds it (its parent) is in view; it
    /// does not leave the parent's bottom. When the parent is the scroll view itself, it stays
    /// to the end. Its place in the layout does not change, so what follows it does not jump.
    ///
    /// It is drawn over what it passes (the rest of the parent's children, drawn before it), so
    /// it needs a fill of its own to hide them. A header row of a column of rows, or of a
    /// `list` that is laid out whole in a scroll view, is the use. An element that is not in
    /// a scroll view stays where it is.
    #[track_caller]
    pub fn sticky_top(mut self) -> Self {
        self.p().sticky = true;
        self
    }

    /// For a grid (a table): the cells of its first `rows` rows are `sticky_top`, so that a
    /// header stays while the rows of the table pass under it. The cells need a fill.
    #[track_caller]
    pub fn sticky_rows(mut self, rows: usize) -> Self {
        self.p().sticky_rows = rows;
        self
    }
}
