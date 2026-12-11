//! What is dragged over the window from other programs and dropped on it, and what the person
//! takes out of the window to other programs.

use std::path::PathBuf;

use weft_base::Point;

use crate::el::El;
use crate::image::Picture;
use weft_platform::Dragged;
pub use weft_platform::DropAction;

/// Which part of a drag from outside the window an event is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPhase {
    /// The drag came over the element (or something in it).
    Enter,
    /// They left it, were dropped elsewhere, or the drag was cancelled.
    Leave,
    /// They were let go over it.
    Drop,
}

/// What a drag carries: the kinds a program can drag over the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    /// One or more file paths.
    Files,
    /// Plain text.
    Text,
    /// A URL.
    Url,
    /// An image/picture.
    Picture,
}

/// What is dragged over the window or dropped on it. Some hosts only give file paths.
#[derive(Clone, Debug, PartialEq)]
pub enum DropPayload {
    /// Files, as the system names them. Nothing is opened or read.
    Files(Vec<PathBuf>),
    /// Plain text dragged over the window.
    Text(String),
    /// An address (`https://...`).
    Url(String),
    /// A picture, ready to be shown with `image` or read with `Picture`.
    Picture(Picture),
}

impl DropPayload {
    /// Returns the kind of payload carried by this drag.
    pub fn kind(&self) -> DropKind {
        match self {
            DropPayload::Files(_) => DropKind::Files,
            DropPayload::Text(_) => DropKind::Text,
            DropPayload::Url(_) => DropKind::Url,
            DropPayload::Picture(_) => DropKind::Picture,
        }
    }

    pub(crate) fn from_dragged(d: Dragged) -> DropPayload {
        match d {
            Dragged::Files(p) => DropPayload::Files(p),
            Dragged::Text(t) => DropPayload::Text(t),
            Dragged::Url(u) => DropPayload::Url(u),
            Dragged::Image(bytes) => DropPayload::Picture(Picture::from_bytes(bytes)),
        }
    }

    pub(crate) fn matches_dragged(&self, d: &Dragged) -> bool {
        match (self, d) {
            (Self::Files(a), Dragged::Files(b)) => a == b,
            (Self::Text(a), Dragged::Text(b)) | (Self::Url(a), Dragged::Url(b)) => a == b,
            (Self::Picture(a), Dragged::Image(b)) => a.has_bytes(b),
            _ => false,
        }
    }
}

/// Something being dragged over the window, or dropped on it.
#[derive(Clone, Debug, PartialEq)]
pub struct DropEvent {
    /// The drag phase (enter, leave, or drop).
    pub phase: DropPhase,
    /// What is dragged. A page may only know the kind, not the content, until `Drop`.
    pub payload: DropPayload,
    /// What the element does with it: what `accepts_drop` said for this payload (`Copy` when the
    /// element does not say).
    pub action: DropAction,
    /// The files, when the payload is files; empty for the other kinds.
    pub paths: Vec<PathBuf>,
    /// Where the pointer is, in logical px from the window's top left.
    pub at: Point,
}

pub(crate) type AcceptFn = std::rc::Rc<dyn Fn(&DropPayload) -> Option<DropAction>>;

/// What an element carries out of the window to other programs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum OutSpec {
    File(PathBuf),
    Image(Picture),
}

impl<S: 'static> El<S> {
    /// Runs when a drag enters the element or something in it (`Enter`), when it leaves
    /// (`Leave`: it went elsewhere, was cancelled, or ended in a drop), and when it is let go
    /// (`Drop`). `Enter` and `Leave` go to the elements that take the drag, as `on_hover` does;
    /// `Drop` goes to the deepest one, then `Leave` goes to all that had `Enter`.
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
        self.p().on_drop = Some(std::rc::Rc::new(move |s, a, ev| {
            handler(crate::el::downcast_mut::<S>(s), a, ev)
        }));
        self
    }
}

impl<S> El<S> {
    /// Says what the element takes of a drag: `Some(action)` for the payloads it takes (the
    /// action is what the drop does, which `DropEvent::action` tells `on_drop`) and `None` for
    /// the ones it refuses. A drag the element refuses does not enter it, a drop on it is not
    /// taken, and the view can show the refusal with `Cx::drop_rejected`. An `on_drop` element
    /// that says nothing takes everything as a copy. Pure: it is
    /// asked at every move of the pointer.
    #[track_caller]
    pub fn accepts_drop(
        mut self,
        accepts: impl Fn(&DropPayload) -> Option<DropAction> + 'static,
    ) -> Self {
        self.p().drop_accepts = Some(std::rc::Rc::new(accepts));
        self
    }

    /// Lets the person drag the file at `path` out of the window to another program (the file
    /// manager, a mail, a chat), by pressing on the element and moving the pointer. Where the
    /// system has no such drag from this window (Linux, with the window library in use) the press
    /// does nothing more than it did.
    #[track_caller]
    pub fn draggable_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.p().drag_out = Some(Box::new(OutSpec::File(path.into())));
        self
    }

    /// Lets the person drag `picture` out of the window as a file of its own (a PNG; its
    /// own file when it is one) to another program, as `draggable_file` does.
    #[track_caller]
    pub fn draggable_image(mut self, picture: &Picture) -> Self {
        self.p().drag_out = Some(Box::new(OutSpec::Image(picture.clone())));
        self
    }
}
