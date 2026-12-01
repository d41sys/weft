//! Files dragged over the window from outside, and dropped on it.

use std::path::PathBuf;

use weft_base::Point;

use crate::el::El;

/// Which part of a file drag an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPhase {
    /// Files being dragged came over the element (or something in it).
    Enter,
    /// They left it, were dropped elsewhere, or the drag was cancelled.
    Leave,
    /// They were let go over it.
    Drop,
}

/// Files being dragged over the window, or dropped on it.
#[derive(Clone, Debug, PartialEq)]
pub struct DropEvent {
    pub phase: DropPhase,
    /// The files, as the system names them.
    pub paths: Vec<PathBuf>,
    /// Where the pointer is, in logical px from the window's top left.
    pub at: Point,
}

impl<S> El<S> {
    /// Runs when files are dragged over the element or something in it (`Enter`, with their
    /// paths and where the pointer is), when they leave (`Leave`: the drag went elsewhere, was
    /// cancelled, or ended in a drop), and when they are let go on it (`Drop`). `Enter` and
    /// `Leave` go to every element with a handler that the pointer is in, as `on_hover` does;
    /// `Drop` goes to the deepest one, and is followed by `Leave` for all that had `Enter`.
    /// The files are only named: nothing is opened or read.
    #[track_caller]
    pub fn on_drop(self, handler: impl Fn(&mut S, &DropEvent) + 'static) -> Self {
        self.on_drop_with(move |s, _, ev| handler(s, ev))
    }

    /// `on_drop`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_drop_with(
        mut self,
        handler: impl Fn(&mut S, &mut crate::Act, &DropEvent) + 'static,
    ) -> Self {
        self.p().on_drop = Some(std::rc::Rc::new(handler));
        self
    }
}
